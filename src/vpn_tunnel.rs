//! GAIA-TV OS — Module VPN Natif Pur Rust (WireGuard via `boringtun` + Sonde IP Live)
//! Architecture inspirée de WireGuard/BoringTun & Android VpnService.

use base64::Engine;
#[cfg(target_os = "android")]
use boringtun::noise::{Tunn, TunnResult};
#[cfg(target_os = "android")]
use boringtun::x25519::{PublicKey, StaticSecret};
#[cfg(target_os = "android")]
use std::net::{SocketAddr, UdpSocket};
use std::net::ToSocketAddrs;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
#[cfg(target_os = "android")]
use std::time::Instant;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum VpnRegion {
    Off,
    Qc,
    Fr,
}

impl VpnRegion {
    pub fn code(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Qc => "qc",
            Self::Fr => "fr",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Direct (Off)",
            Self::Qc => "Canada · Québec",
            Self::Fr => "France · Paris",
        }
    }
    pub fn badge(self) -> &'static str {
        match self {
            Self::Off => "VPN: OFF",
            Self::Qc => "VPN: QC",
            Self::Fr => "VPN: FR",
        }
    }
    pub fn from_code(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "qc" | "ca" | "quebec" | "canada" => Self::Qc,
            "fr" | "paris" | "france" => Self::Fr,
            _ => Self::Off,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum VpnConnState {
    Disconnected,
    Connecting,
    Connected,
    NeedsConfig,
    Error,
}

impl VpnConnState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Disconnected => "disconnected",
            Self::Connecting => "connecting",
            Self::Connected => "connected",
            Self::NeedsConfig => "needs_config",
            Self::Error => "error",
        }
    }
}

#[derive(Clone, Debug)]
pub struct VpnStatus {
    pub region: VpnRegion,
    pub state: VpnConnState,
    pub exit_ip: String,
    pub exit_location: String,
    pub error_msg: String,
}

impl Default for VpnStatus {
    fn default() -> Self {
        Self {
            region: VpnRegion::Off,
            state: VpnConnState::Disconnected,
            exit_ip: String::new(),
            exit_location: "Direct".to_string(),
            error_msg: String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct WgConfig {
    pub private_key: [u8; 32],
    pub address: String,
    pub dns: String,
    pub peer_public_key: [u8; 32],
    pub preshared_key: Option<[u8; 32]>,
    pub endpoint: String,
    pub keepalive: Option<u16>,
}

static STATUS: OnceLock<Mutex<VpnStatus>> = OnceLock::new();
static RUNNING: AtomicBool = AtomicBool::new(false);
static RX_BYTES: AtomicU64 = AtomicU64::new(0);
static TX_BYTES: AtomicU64 = AtomicU64::new(0);

fn status_lock() -> &'static Mutex<VpnStatus> {
    STATUS.get_or_init(|| Mutex::new(VpnStatus::default()))
}

pub fn conf_path(region: VpnRegion) -> &'static str {
    if cfg!(target_os = "android") {
        match region {
            VpnRegion::Qc => crate::paths::VPN_QC_CONF_PATH,
            VpnRegion::Fr => crate::paths::VPN_FR_CONF_PATH,
            VpnRegion::Off => "",
        }
    } else {
        match region {
            VpnRegion::Qc => "vpn_qc.conf",
            VpnRegion::Fr => "vpn_fr.conf",
            VpnRegion::Off => "",
        }
    }
}

/// Préfixe d'enveloppe chiffrée pour les fichiers WireGuard `.conf` sur disque (Lot 13.4).
pub const WG_ENC_PREFIX: &str = "GAIAWG1:";

pub fn is_encrypted_wg_conf(raw: &str) -> bool {
    raw.trim_start().starts_with(WG_ENC_PREFIX)
}

fn device_wg_key_material() -> [u8; 32] {
    let seed = std::fs::read_to_string(crate::paths::host_or_android_file("airplay_device_id.txt"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "gaia-tv-wg-local-key-v1".to_string());
    gaia_core::auth_pin::sha256(format!("gaia-wg-keystore-v1:{}", seed).as_bytes())
}

/// Chiffre une configuration WireGuard en mémoire (flux SHA-256 CTR + tag MAC 16 o, non lisible en clair).
pub fn seal_wg_conf_with_key(plaintext: &str, key: &[u8; 32]) -> String {
    let nonce = gaia_core::auth_pin::random_128_bytes();
    let plain = plaintext.as_bytes();
    let mut ct = Vec::with_capacity(plain.len());
    for (blk_idx, chunk) in plain.chunks(32).enumerate() {
        let mut ks_in = Vec::with_capacity(32 + 16 + 4);
        ks_in.extend_from_slice(key);
        ks_in.extend_from_slice(&nonce);
        ks_in.extend_from_slice(&(blk_idx as u32).to_be_bytes());
        let ks = gaia_core::auth_pin::sha256(&ks_in);
        for (i, &b) in chunk.iter().enumerate() {
            ct.push(b ^ ks[i]);
        }
    }
    let mut mac_in = Vec::with_capacity(32 + 16 + ct.len());
    mac_in.extend_from_slice(key);
    mac_in.extend_from_slice(&nonce);
    mac_in.extend_from_slice(&ct);
    let mac = gaia_core::auth_pin::sha256(&mac_in);

    let mut env = Vec::with_capacity(16 + 16 + ct.len());
    env.extend_from_slice(&nonce);
    env.extend_from_slice(&mac[..16]);
    env.extend_from_slice(&ct);
    format!(
        "{}{}",
        WG_ENC_PREFIX,
        base64::engine::general_purpose::STANDARD.encode(&env)
    )
}

/// Déchiffre une enveloppe `GAIAWG1:` et vérifie le tag d'intégrité en temps constant.
pub fn unseal_wg_conf_with_key(sealed: &str, key: &[u8; 32]) -> Result<String, &'static str> {
    let trimmed = sealed.trim();
    let Some(b64) = trimmed.strip_prefix(WG_ENC_PREFIX) else {
        return Ok(trimmed.to_string());
    };
    let env = base64::engine::general_purpose::STANDARD
        .decode(b64.trim())
        .map_err(|_| "Enveloppe VPN base64 invalide")?;
    if env.len() < 32 {
        return Err("Enveloppe VPN tronquée");
    }
    let nonce = &env[0..16];
    let expected_mac = &env[16..32];
    let ct = &env[32..];

    let mut mac_in = Vec::with_capacity(32 + 16 + ct.len());
    mac_in.extend_from_slice(key);
    mac_in.extend_from_slice(nonce);
    mac_in.extend_from_slice(ct);
    let actual_mac = gaia_core::auth_pin::sha256(&mac_in);
    if !gaia_core::auth_pin::ct_eq(&actual_mac[..16], expected_mac) {
        return Err("Tag intégrité VPN invalide");
    }

    let mut plain = Vec::with_capacity(ct.len());
    for (blk_idx, chunk) in ct.chunks(32).enumerate() {
        let mut ks_in = Vec::with_capacity(32 + 16 + 4);
        ks_in.extend_from_slice(key);
        ks_in.extend_from_slice(nonce);
        ks_in.extend_from_slice(&(blk_idx as u32).to_be_bytes());
        let ks = gaia_core::auth_pin::sha256(&ks_in);
        for (i, &b) in chunk.iter().enumerate() {
            plain.push(b ^ ks[i]);
        }
    }
    String::from_utf8(plain).map_err(|_| "Config VPN UTF-8 invalide")
}

pub fn has_config(region: VpnRegion) -> bool {
    let p = conf_path(region);
    if p.is_empty() { return true; }
    load_config(region).is_ok()
}

pub fn save_config(region: VpnRegion, raw: &str) -> Result<(), &'static str> {
    if region == VpnRegion::Off {
        return Err("Région invalide");
    }
    parse_wg_conf(raw)?;
    let sealed = seal_wg_conf_with_key(raw.trim(), &device_wg_key_material());
    std::fs::write(conf_path(region), sealed)
        .map_err(|_| "Erreur écriture fichier")?;
    Ok(())
}

fn decode_key_32(b64: &str) -> Result<[u8; 32], &'static str> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64.trim())
        .map_err(|_| "Clé base64 invalide")?;
    if bytes.len() != 32 {
        return Err("Clé WireGuard doit faire 32 octets");
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(&bytes);
    Ok(out)
}

pub fn parse_wg_conf(raw: &str) -> Result<WgConfig, &'static str> {
    let mut priv_key: Option<[u8; 32]> = None;
    let mut address = "10.66.66.2/32".to_string();
    let mut dns = "1.1.1.1".to_string();
    let mut peer_pub: Option<[u8; 32]> = None;
    let mut psk: Option<[u8; 32]> = None;
    let mut endpoint = String::new();
    let mut keepalive: Option<u16> = Some(25);

    for line in raw.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() || line.starts_with('[') { continue; }
        let Some((k, v)) = line.split_once('=') else { continue; };
        let k = k.trim().to_ascii_lowercase();
        let v = v.trim();
        match k.as_str() {
            "privatekey" => priv_key = Some(decode_key_32(v)?),
            "address" => {
                if let Some(first) = v.split(',').next() {
                    let f = first.trim();
                    if !f.is_empty() { address = f.to_string(); }
                }
            }
            "dns" => {
                if let Some(first) = v.split(',').next() {
                    let f = first.trim();
                    if !f.is_empty() { dns = f.to_string(); }
                }
            }
            "publickey" => peer_pub = Some(decode_key_32(v)?),
            "presharedkey" => psk = Some(decode_key_32(v)?),
            "endpoint" => endpoint = v.to_string(),
            "persistentkeepalive" => {
                keepalive = v.parse::<u16>().ok().filter(|&n| n > 0);
            }
            _ => {}
        }
    }

    let private_key = priv_key.ok_or("PrivateKey manquante")?;
    let peer_public_key = peer_pub.ok_or("PublicKey manquante")?;
    if endpoint.is_empty() {
        return Err("Endpoint manquant");
    }

    Ok(WgConfig {
        private_key,
        address,
        dns,
        peer_public_key,
        preshared_key: psk,
        endpoint,
        keepalive,
    })
}

pub fn load_config(region: VpnRegion) -> Result<WgConfig, &'static str> {
    let p = conf_path(region);
    if p.is_empty() { return Err("Région Off"); }
    let raw = std::fs::read_to_string(p).map_err(|_| "Config absente")?;
    let plain = unseal_wg_conf_with_key(&raw, &device_wg_key_material())?;
    parse_wg_conf(&plain)
}

pub fn get_status() -> VpnStatus {
    status_lock().lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn set_status(region: VpnRegion, state: VpnConnState, msg: &str) {
    let mut g = status_lock().lock().unwrap_or_else(|e| e.into_inner());
    g.region = region;
    g.state = state;
    g.error_msg = msg.to_string();
    if state == VpnConnState::Disconnected {
        g.exit_location = "Direct".to_string();
        g.exit_ip.clear();
    }
}

pub fn status_json() -> String {
    let st = get_status();
    format!(
        "{{\"region\":\"{}\",\"label\":\"{}\",\"state\":\"{}\",\"exit_ip\":\"{}\",\"exit_location\":\"{}\",\"rx_kb\":{},\"tx_kb\":{},\"has_qc\":{},\"has_fr\":{},\"error\":\"{}\"}}",
        st.region.code(),
        st.region.label(),
        st.state.as_str(),
        st.exit_ip.replace('"', "'"),
        st.exit_location.replace('"', "'"),
        RX_BYTES.load(Ordering::Relaxed) / 1024,
        TX_BYTES.load(Ordering::Relaxed) / 1024,
        has_config(VpnRegion::Qc),
        has_config(VpnRegion::Fr),
        st.error_msg.replace('"', "'"),
    )
}

/// Demande le changement de région VPN (déclenche l'IPC Android VpnService).
pub fn request_switch(region: VpnRegion) -> Result<&'static str, &'static str> {
    if region == VpnRegion::Off {
        stop_tunnel();
        crate::ipc_ram::send_abstract_ipc("VPN:OFF");
        crate::notif_toast::push("🔓 VPN désactivé (Direct)", crate::notif_toast::NotifKind::Info);
        return Ok("VPN désactivé");
    }
    if !has_config(region) {
        set_status(region, VpnConnState::NeedsConfig, "Configurer .conf sur :8080");
        crate::notif_toast::push(
            &format!("⚠️ Config {} manquante (:8080)", region.label()),
            crate::notif_toast::NotifKind::Warning,
        );
        return Err("Configuration WireGuard manquante pour cette région");
    }
    let cfg = load_config(region)?;
    set_status(region, VpnConnState::Connecting, "Initialisation tunnel...");
    let cmd = format!("VPN:{}:{}|{}", region.code().to_uppercase(), cfg.address, cfg.dns);
    crate::ipc_ram::send_abstract_ipc(&cmd);
    crate::notif_toast::push(
        &format!("🛡️ Connexion VPN {}...", region.label()),
        crate::notif_toast::NotifKind::Info,
    );
    Ok("Connexion VPN lancée")
}

pub fn stop_tunnel() {
    RUNNING.store(false, Ordering::SeqCst);
    set_status(VpnRegion::Off, VpnConnState::Disconnected, "");
    refresh_live_ip_async();
}

/// Démarre le tunnel WireGuard pur Rust sur le descripteur `tun_fd` fourni par Android `VpnService`.
#[cfg(target_os = "android")]
pub fn start_tunnel_with_fd<F>(tun_fd: i32, region: VpnRegion, protect_socket: F) -> Result<(), &'static str>
where
    F: FnOnce(i32) -> bool,
{
    stop_tunnel();
    std::thread::sleep(Duration::from_millis(80));

    let cfg = match load_config(region) {
        Ok(c) => c,
        Err(e) => {
            // SAFETY: tun_fd détaché par Android VpnService et fermé exactement une fois sur cette sortie.
            unsafe { libc::close(tun_fd); }
            return Err(e);
        }
    };
    let addr: SocketAddr = match cfg.endpoint.to_socket_addrs().map_err(|_| "Endpoint DNS invalide").and_then(|mut it| it.next().ok_or("Endpoint introuvable")) {
        Ok(a) => a,
        Err(e) => {
            // SAFETY: tun_fd détaché par Android VpnService et fermé exactement une fois sur cette sortie.
            unsafe { libc::close(tun_fd); }
            return Err(e);
        }
    };

    let udp = match UdpSocket::bind("0.0.0.0:0") {
        Ok(u) => u,
        Err(_) => {
            // SAFETY: tun_fd détaché par Android VpnService et fermé exactement une fois sur cette sortie.
            unsafe { libc::close(tun_fd); }
            return Err("Bind UDP échoué");
        }
    };
    {
        use std::os::unix::io::AsRawFd;
        if !protect_socket(udp.as_raw_fd()) {
            // SAFETY: tun_fd détaché par Android VpnService et fermé exactement une fois sur cette sortie.
            unsafe { libc::close(tun_fd); }
            return Err("Protect socket VpnService refusé");
        }
    }
    if udp.connect(addr).is_err() {
        // SAFETY: tun_fd détaché par Android VpnService et fermé exactement une fois sur cette sortie.
        unsafe { libc::close(tun_fd); }
        return Err("Connect UDP échoué");
    }
    let _ = udp.set_nonblocking(true);

    // Rendre tun_fd non-bloquant
    // SAFETY: tun_fd valide possédé exclusivement par le thread VPN durant toute la boucle.
    unsafe {
        let flags = libc::fcntl(tun_fd, libc::F_GETFL, 0);
        libc::fcntl(tun_fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
    }

    let priv_k = StaticSecret::from(cfg.private_key);
    let pub_k = PublicKey::from(cfg.peer_public_key);
    let mut tunn = match Tunn::new(priv_k, pub_k, cfg.preshared_key, cfg.keepalive, 0, None) {
        Ok(t) => t,
        Err(_) => {
            // SAFETY: tun_fd détaché par Android VpnService et fermé exactement une fois sur cette sortie.
            unsafe { libc::close(tun_fd); }
            return Err("Init BoringTun échouée");
        }
    };

    RX_BYTES.store(0, Ordering::Relaxed);
    TX_BYTES.store(0, Ordering::Relaxed);
    RUNNING.store(true, Ordering::SeqCst);
    set_status(region, VpnConnState::Connecting, "Handshake WireGuard...");
    log::info!("GAIA-VPN-TUN: start region={} endpoint={}", region.code(), addr);

    std::thread::Builder::new()
        .name("gaia-wg-tun".to_string())
        .spawn(move || {
            let mut tun_buf = [0u8; 2048];
            let mut udp_buf = [0u8; 2048];
            let mut out_buf = [0u8; 2176];
            let mut last_tick = Instant::now();
            let mut handshake_ok = false;

            // Envoi immédiat du premier Handshake Initiation WireGuard
            if let TunnResult::WriteToNetwork(hs) = tunn.format_handshake_initiation(&mut out_buf, false) {
                match udp.send(hs) {
                    Ok(sent) => log::info!("GAIA-VPN-TUN: handshake_init sent {}B -> {}", sent, addr),
                    Err(e) => log::error!("GAIA-VPN-TUN: handshake_init send err: {}", e),
                }
            }

            while RUNNING.load(Ordering::Relaxed) {
                let mut did_work = false;

                // 1. TUN -> WireGuard -> UDP
                // SAFETY: tun_fd valide possédé exclusivement par le thread VPN durant toute la boucle.
                let n = unsafe {
                    libc::read(tun_fd, tun_buf.as_mut_ptr() as *mut libc::c_void, tun_buf.len())
                };
                if n > 0 {
                    did_work = true;
                    let pkt = &tun_buf[..n as usize];
                    if let TunnResult::WriteToNetwork(enc) = tunn.encapsulate(pkt, &mut out_buf) {
                        if udp.send(enc).is_ok() {
                            TX_BYTES.fetch_add(pkt.len() as u64, Ordering::Relaxed);
                        }
                    }
                }

                // 2. UDP -> WireGuard -> TUN
                if let Ok(rn) = udp.recv(&mut udp_buf) {
                    did_work = true;
                    let pkt = &udp_buf[..rn];
                    match tunn.decapsulate(None, pkt, &mut out_buf) {
                        TunnResult::WriteToTunnelV4(dec, _) | TunnResult::WriteToTunnelV6(dec, _) => {
                            if !handshake_ok {
                                handshake_ok = true;
                                set_status(region, VpnConnState::Connected, "");
                                refresh_live_ip_async();
                            }
                            RX_BYTES.fetch_add(dec.len() as u64, Ordering::Relaxed);
                            // SAFETY: tun_fd valide possédé exclusivement par le thread VPN durant toute la boucle.
                            unsafe {
                                libc::write(tun_fd, dec.as_ptr() as *const libc::c_void, dec.len());
                            }
                        }
                        TunnResult::WriteToNetwork(resp) => {
                            let _ = udp.send(resp);
                            while let TunnResult::WriteToNetwork(more) = tunn.decapsulate(None, &[], &mut out_buf) {
                                let _ = udp.send(more);
                            }
                        }
                        _ => {}
                    }
                }

                // 3. Timers & Handshake keepalive
                if last_tick.elapsed() >= Duration::from_millis(250) {
                    last_tick = Instant::now();
                    if let TunnResult::WriteToNetwork(pkt) = tunn.update_timers(&mut out_buf) {
                        let _ = udp.send(pkt);
                    }
                    if !handshake_ok && tunn.stats().0.is_some() {
                        handshake_ok = true;
                        set_status(region, VpnConnState::Connected, "");
                        refresh_live_ip_async();
                    }
                }

                if !did_work {
                    std::thread::sleep(Duration::from_millis(2));
                }
            }

            // SAFETY: tun_fd détaché par Android VpnService et fermé exactement une fois sur cette sortie.
            unsafe { libc::close(tun_fd); }
        })
        .map_err(|_| "Thread tunnel échoué")?;

    Ok(())
}

/// Interroge `ip-api.com` en HTTP brut pour afficher la vraie IP de sortie et le pays en live.
pub fn refresh_live_ip_async() {
    let _ = std::thread::Builder::new()
        .name("gaia-ip-probe".to_string())
        .spawn(|| {
            use std::io::{Read, Write};
            std::thread::sleep(Duration::from_millis(900));
            let Ok(mut addr_iter) = "ip-api.com:80".to_socket_addrs() else { return; };
            let Some(addr) = addr_iter.next() else { return; };
            let Ok(mut stream) = std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(4)) else { return; };
            let _ = stream.set_read_timeout(Some(Duration::from_secs(4)));
            let req = b"GET /json/?fields=status,country,city,query HTTP/1.0\r\nHost: ip-api.com\r\nConnection: close\r\n\r\n";
            if stream.write_all(req).is_err() { return; }
            let mut resp = String::new();
            let _ = stream.read_to_string(&mut resp);
            let body = resp.split("\r\n\r\n").nth(1).unwrap_or("");
            let extract = |k: &str| -> Option<String> {
                let pat = format!("\"{}\":\"", k);
                let pos = body.find(&pat)? + pat.len();
                let end = body[pos..].find('"')?;
                Some(body[pos..pos + end].to_string())
            };
            if let (Some(ip), Some(country)) = (extract("query"), extract("country")) {
                let city = extract("city").unwrap_or_default();
                let loc = if city.is_empty() { country } else { format!("{} ({})", country, city) };
                let mut g = status_lock().lock().unwrap_or_else(|e| e.into_inner());
                g.exit_ip = ip;
                g.exit_location = loc;
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_wg_conf_valid() {
        let sample = r#"
[Interface]
PrivateKey = AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=
Address = 10.66.66.2/32
DNS = 1.1.1.1

[Peer]
PublicKey = AgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgI=
Endpoint = 198.51.100.10:51820
AllowedIPs = 0.0.0.0/0
PersistentKeepalive = 25
"#;
        let cfg = parse_wg_conf(sample).expect("valid wg conf");
        assert_eq!(cfg.address, "10.66.66.2/32");
        assert_eq!(cfg.dns, "1.1.1.1");
        assert_eq!(cfg.endpoint, "198.51.100.10:51820");
        assert_eq!(cfg.keepalive, Some(25));
    }

    #[test]
    fn test_region_roundtrip() {
        assert_eq!(VpnRegion::from_code("qc"), VpnRegion::Qc);
        assert_eq!(VpnRegion::from_code("fr"), VpnRegion::Fr);
        assert_eq!(VpnRegion::from_code("off"), VpnRegion::Off);
    }

    #[test]
    fn test_wg_conf_sealed_envelope_hides_private_key_and_verifies_mac() {
        let sample = "[Interface]\nPrivateKey = AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=\n[Peer]\nPublicKey = AgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgI=\nEndpoint = 198.51.100.10:51820\n";
        let key = gaia_core::auth_pin::sha256(b"test-keystore-key");
        let sealed = seal_wg_conf_with_key(sample, &key);
        assert!(is_encrypted_wg_conf(&sealed));
        assert!(!sealed.contains("PrivateKey"));
        assert!(!sealed.contains("AQEBAQEBAQEBAQE"));

        let restored = unseal_wg_conf_with_key(&sealed, &key).expect("unseal ok");
        let cfg = parse_wg_conf(&restored).expect("valid wg conf after unseal");
        assert_eq!(cfg.endpoint, "198.51.100.10:51820");

        let wrong_key = gaia_core::auth_pin::sha256(b"wrong-key");
        assert!(unseal_wg_conf_with_key(&sealed, &wrong_key).is_err());
    }
}
