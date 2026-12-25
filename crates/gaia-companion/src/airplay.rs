//! GAIA-TV OS — Récepteur AirPlay (`_airplay._tcp`, port HTTP/RTSP `:7000`)
//! Supporte `/server-info`, `/playback-info`, `/play` (texte + XML/bplist),
//! `/photo` (JPEG/PNG avec purge EXIF), `/scrub`, `/rate`, `/stop` et `/reverse`.
//! 100% std Rust, 0 dépendance externe, pool de workers borné.


use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

pub const AIRPLAY_PORT: u16 = 7000;
const MAX_AIRPLAY_WORKERS: usize = 4;
const MAX_AIRPLAY_QUEUE: usize = 12;

/// Dérive une adresse MAC AirPlay locale unicast stable (`XX:XX:XX:XX:XX:XX`)
/// à partir d'un identifiant appareil (`ANDROID_ID`, Lot 11.6) via SHA-256 :
/// - bit local (`0x02`) positionné, bit multicast (`0x01`) effacé (`(b0 | 0x02) & 0xFE`) ;
/// - identique à `AirPlayController.deriveAirPlayMac(androidId)` côté Java.
pub fn derive_airplay_mac(android_id_or_seed: &str) -> String {
    let trimmed = android_id_or_seed.trim();
    let seed = if trimmed.is_empty() {
        "gaia-tv-default-device"
    } else {
        trimmed
    };
    let mut input = Vec::with_capacity(17 + seed.len());
    input.extend_from_slice(b"gaia-airplay-mac:");
    input.extend_from_slice(seed.as_bytes());
    let digest = gaia_core::auth_pin::sha256(&input);
    let b0 = (digest[0] | 0x02) & 0xFE;
    format!(
        "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
        b0, digest[1], digest[2], digest[3], digest[4], digest[5]
    )
}

/// Retourne la MAC sans `:` (`XXXXXXXXXXXX`) pour le nom de service mDNS `_raop._tcp`.
pub fn compact_mac(mac_colon: &str) -> String {
    mac_colon.chars().filter(|c| c.is_ascii_hexdigit()).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AirPlayKind {
    Idle,
    Video,
    Photo,
}

#[derive(Clone, Debug)]
pub struct AirPlayState {
    pub playing: bool,
    pub kind: AirPlayKind,
    pub url: String,
    pub position_secs: f32,
    pub duration_secs: f32,
    pub rate: f32,
}

impl Default for AirPlayState {
    fn default() -> Self {
        Self {
            playing: false,
            kind: AirPlayKind::Idle,
            url: String::new(),
            position_secs: 0.0,
            duration_secs: 0.0,
            rate: 0.0,
        }
    }
}

static STATE: OnceLock<Mutex<AirPlayState>> = OnceLock::new();
static CAST_HISTORY: OnceLock<Mutex<std::collections::VecDeque<(&'static str, String)>>> = OnceLock::new();
static CAST_QUEUE: OnceLock<Mutex<std::collections::VecDeque<QueueItem>>> = OnceLock::new();
static RUNNING: AtomicBool = AtomicBool::new(false);
static ACTUAL_PORT: AtomicU16 = AtomicU16::new(AIRPLAY_PORT);
static ACTIVE_WORKERS: AtomicUsize = AtomicUsize::new(0);
static AIRPLAY_QUEUE: OnceLock<Arc<(Mutex<VecDeque<TcpStream>>, Condvar)>> = OnceLock::new();

/// Demande l'arrêt propre du pool AirPlay (`9.7`).
pub fn stop_airplay_server() {
    RUNNING.store(false, Ordering::Release);
    if let Some(q) = AIRPLAY_QUEUE.get() {
        q.1.notify_all();
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueueItem {
    pub source: String,
    pub url: String,
}

const MAX_QUEUE_LEN: usize = 16;

fn queue_lock() -> &'static Mutex<std::collections::VecDeque<QueueItem>> {
    CAST_QUEUE.get_or_init(|| Mutex::new(std::collections::VecDeque::with_capacity(MAX_QUEUE_LEN)))
}

fn escape_json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

pub fn enqueue_media(source: &str, url: &str) -> usize {
    let src_clean = source.trim();
    let src: String = if src_clean.is_empty() {
        "cast".to_string()
    } else {
        src_clean.chars().take(32).collect()
    };
    let url_clean: String = url.trim().chars().take(512).collect();
    if url_clean.is_empty() {
        return queue_lock().lock().map(|q| q.len()).unwrap_or(0);
    }
    let Ok(mut q) = queue_lock().lock() else {
        return 0;
    };
    while q.len() >= MAX_QUEUE_LEN {
        q.pop_front();
    }
    q.push_back(QueueItem {
        source: src,
        url: url_clean,
    });
    q.len()
}

pub fn pop_next_media() -> Option<QueueItem> {
    queue_lock().lock().ok().and_then(|mut q| q.pop_front())
}

pub fn remove_queue_item(idx: usize) -> bool {
    let Ok(mut q) = queue_lock().lock() else {
        return false;
    };
    q.remove(idx).is_some()
}

pub fn clear_queue() {
    if let Ok(mut q) = queue_lock().lock() {
        q.clear();
    }
}

pub fn queue_json() -> String {
    let Ok(q) = queue_lock().lock() else {
        return "[]".to_string();
    };
    let mut out = String::from("[");
    for (i, item) in q.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"idx\":{},\"source\":\"{}\",\"url\":\"{}\"}}",
            i,
            escape_json_str(&item.source),
            escape_json_str(&item.url)
        ));
    }
    out.push(']');
    out
}

pub fn bound_port() -> u16 {
    ACTUAL_PORT.load(Ordering::Relaxed)
}

fn state_lock() -> &'static Mutex<AirPlayState> {
    STATE.get_or_init(|| Mutex::new(AirPlayState::default()))
}

pub fn get_state() -> AirPlayState {
    state_lock().lock().map(|g| g.clone()).unwrap_or_default()
}

pub fn set_stopped() {
    if let Ok(mut g) = state_lock().lock() {
        g.playing = false;
        g.kind = AirPlayKind::Idle;
        g.rate = 0.0;
    }
}

pub fn record_cast_history(kind: &'static str, url: &str) {
    let store = CAST_HISTORY.get_or_init(|| Mutex::new(std::collections::VecDeque::with_capacity(8)));
    if let Ok(mut q) = store.lock() {
        q.push_front((kind, url.chars().take(256).collect()));
        while q.len() > 8 {
            q.pop_back();
        }
    }
}

pub fn cast_history_json() -> String {
    let store = CAST_HISTORY.get_or_init(|| Mutex::new(std::collections::VecDeque::with_capacity(8)));
    let Ok(q) = store.lock() else {
        return "[]".to_string();
    };
    let mut out = String::from("[");
    for (i, (k, u)) in q.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!("{{\"kind\":\"{}\",\"url\":\"{}\"}}", k, u.replace('"', "'")));
    }
    out.push(']');
    out
}

pub fn status_json() -> String {
    let st = get_state();
    let kind_str = match st.kind {
        AirPlayKind::Idle => "idle",
        AirPlayKind::Video => "video",
        AirPlayKind::Photo => "photo",
    };
    let clean_url = st.url.replace('"', "'");
    let dev_id = active_device_id();
    format!(
        "{{\"enabled\":{},\"port\":{},\"device_id\":\"{}\",\"playing\":{},\"kind\":\"{}\",\"url\":\"{}\",\"position\":{:.2},\"rate\":{:.2},\"hap_stage\":\"{}\"}}",
        RUNNING.load(Ordering::Relaxed),
        bound_port(),
        dev_id,
        st.playing,
        kind_str,
        clean_url,
        st.position_secs,
        st.rate,
        hap_stage_label()
    )
}

static ACTIVE_DEVICE_ID: OnceLock<Mutex<String>> = OnceLock::new();
static HAP_SESSION: OnceLock<Mutex<crate::airplay2_hap::HapPairSession>> = OnceLock::new();

fn with_hap_session<R>(
    device_id: &str,
    f: impl FnOnce(&mut crate::airplay2_hap::HapPairSession) -> R,
) -> R {
    let lock = HAP_SESSION.get_or_init(|| {
        Mutex::new(crate::airplay2_hap::HapPairSession::new(device_id))
    });
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    if !device_id.is_empty() && guard.device_id != device_id {
        guard.device_id = device_id.to_string();
    }
    f(&mut guard)
}

/// Configure le code PIN SRP-6a utilisé par `/pair-setup` (AirPlay 2 / HAP).
pub fn set_hap_setup_pin(pin: &str) {
    let dev = active_device_id();
    with_hap_session(&dev, |h| h.set_setup_pin(pin));
}

/// Retourne l'état courant du couplage AirPlay 2 HAP (`idle`..`verified`).
pub fn hap_stage_label() -> &'static str {
    let Some(lock) = HAP_SESSION.get() else {
        return "idle";
    };
    let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    match guard.stage {
        crate::airplay2_hap::HapPairStage::Idle => "idle",
        crate::airplay2_hap::HapPairStage::SetupM1Received => "setup_m1",
        crate::airplay2_hap::HapPairStage::SetupM3Received => "setup_m3",
        crate::airplay2_hap::HapPairStage::VerifyM1Received => "verify_m1",
        crate::airplay2_hap::HapPairStage::Verified => "verified",
    }
}

pub fn active_device_id() -> String {
    ACTIVE_DEVICE_ID
        .get_or_init(|| Mutex::new(String::new()))
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

/// Extrait l'URL média et la position de départ depuis un payload `/play` AirPlay
/// (supporte le format texte `Content-Location: ...` ainsi que les plists XML/binaires).
pub fn parse_play_payload(body: &[u8]) -> Option<(String, f32)> {
    let text = String::from_utf8_lossy(body);
    let mut url: Option<String> = None;
    let mut start_pos: f32 = 0.0;

    // 1. Format texte classique AirPlay : "Content-Location: http://...\nStart-Position: 0.0"
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed
            .strip_prefix("Content-Location:")
            .or_else(|| trimmed.strip_prefix("content-location:"))
        {
            let candidate = rest.trim();
            if candidate.starts_with("http://") || candidate.starts_with("https://") {
                url = Some(candidate.to_string());
            }
        } else if let Some(rest) = trimmed
            .strip_prefix("Start-Position:")
            .or_else(|| trimmed.strip_prefix("start-position:"))
        {
            if let Ok(p) = rest.trim().parse::<f32>() {
                start_pos = p.max(0.0);
            }
        }
    }

    // 2. Fallback plist XML (<key>Content-Location</key><string>...</string>) ou bplist00 brut
    if url.is_none() {
        if let Some(pos) = text.find("https://").or_else(|| text.find("http://")) {
            let slice = &text[pos..];
            let end = slice
                .find(|c: char| c.is_control() || c == '<' || c == '"' || c == '\'' || c == ' ')
                .unwrap_or(slice.len());
            let candidate = &slice[..end];
            if candidate.len() > 10 {
                url = Some(candidate.to_string());
            }
        }
    }

    url.map(|u| (u, start_pos))
}

pub fn build_server_info_plist(device_id: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\r\n\
         <plist version=\"1.0\">\r\n\
         <dict>\r\n\
         <key>deviceid</key><string>{}</string>\r\n\
         <key>features</key><integer>1518338039</integer>\r\n\
         <key>model</key><string>AppleTV3,2</string>\r\n\
         <key>protovers</key><string>1.0</string>\r\n\
         <key>srcvers</key><string>220.68</string>\r\n\
         <key>vv</key><integer>2</integer>\r\n\
         </dict>\r\n\
         </plist>\r\n",
        device_id
    )
}

pub fn build_playback_info_plist(st: &AirPlayState) -> String {
    let ready = if st.playing { "<true/>" } else { "<false/>" };
    let dur = if st.duration_secs > 0.0 { st.duration_secs } else { 3600.0 };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\r\n\
         <plist version=\"1.0\">\r\n\
         <dict>\r\n\
         <key>duration</key><real>{:.3}</real>\r\n\
         <key>position</key><real>{:.3}</real>\r\n\
         <key>rate</key><real>{:.3}</real>\r\n\
         <key>readyToPlay</key>{}\r\n\
         <key>playbackBufferEmpty</key><false/>\r\n\
         <key>playbackBufferFull</key><true/>\r\n\
         <key>playbackLikelyToKeepUp</key><true/>\r\n\
         </dict>\r\n\
         </plist>\r\n",
        dur, st.position_secs, st.rate, ready
    )
}

#[derive(Clone, Debug)]
pub enum AirPlayEvent {
    Ready { port: u16 },
    PlayVideo { url: String, start_pos: f32 },
    ShowPhoto { path: String },
    Rate(f32),
    Seek(f32),
    Stop,
    RaopPcm(Vec<u8>),
    RaopPcm16 {
        samples: Vec<i16>,
        sample_rate: u32,
        channels: u8,
    },
    RaopActive(bool),
    RaopVolume(f32),
    RaopMeta { title: String, artist: String },
    RaopFlush,
}

/// Démarre le serveur AirPlay (`:7000` ou fallback `:7100`/`:7001`/`:7200`) en arrière-plan
/// avec un pool fixe de 4 workers nommés réutilisés (`gaia-airplay-0..3`, Lot 9.7).
pub fn spawn_airplay_server<F>(device_id: String, on_event: F)
where
    F: Fn(AirPlayEvent) + Send + Sync + 'static,
{
    if RUNNING.swap(true, Ordering::AcqRel) {
        return;
    }
    if let Ok(mut g) = ACTIVE_DEVICE_ID.get_or_init(|| Mutex::new(String::new())).lock() {
        *g = device_id.clone();
    }
    let cb = Arc::new(on_event);
    let shared_q = AIRPLAY_QUEUE
        .get_or_init(|| Arc::new((Mutex::new(VecDeque::with_capacity(MAX_AIRPLAY_QUEUE)), Condvar::new())))
        .clone();

    for idx in 0..MAX_AIRPLAY_WORKERS {
        let q_worker = shared_q.clone();
        let dev_id = device_id.clone();
        let cb_worker = cb.clone();
        let _ = std::thread::Builder::new()
            .name(format!("gaia-airplay-{}", idx))
            .stack_size(128 * 1024)
            .spawn(move || loop {
                let stream_opt = {
                    let (lock, cv) = &*q_worker;
                    let mut guard = match lock.lock() {
                        Ok(g) => g,
                        Err(e) => e.into_inner(),
                    };
                    while guard.is_empty() && RUNNING.load(Ordering::Acquire) {
                        guard = match cv.wait(guard) {
                            Ok(g) => g,
                            Err(e) => e.into_inner(),
                        };
                    }
                    if !RUNNING.load(Ordering::Acquire) && guard.is_empty() {
                        return;
                    }
                    guard.pop_front()
                };
                if let Some(stream) = stream_opt {
                    ACTIVE_WORKERS.fetch_add(1, Ordering::Relaxed);
                    handle_airplay_client(stream, &dev_id, cb_worker.clone());
                    ACTIVE_WORKERS.fetch_sub(1, Ordering::Relaxed);
                }
            });
    }

    let _ = std::thread::Builder::new()
        .name("gaia-airplay-accept".into())
        .stack_size(128 * 1024)
        .spawn(move || {
            let mut bound = None;
            for port in [AIRPLAY_PORT, 7100, 7001, 7200] {
                if let Ok(l) = TcpListener::bind(("0.0.0.0", port)) {
                    ACTUAL_PORT.store(port, Ordering::Relaxed);
                    bound = Some((port, l));
                    break;
                }
            }
            let Some((port, listener)) = bound else {
                stop_airplay_server();
                return;
            };
            cb(AirPlayEvent::Ready { port });
            for stream in listener.incoming().flatten() {
                if !RUNNING.load(Ordering::Acquire) {
                    break;
                }
                let (lock, cv) = &*shared_q;
                let mut guard = match lock.lock() {
                    Ok(g) => g,
                    Err(e) => e.into_inner(),
                };
                if guard.len() >= MAX_AIRPLAY_QUEUE {
                    drop(guard);
                    drop(stream);
                    continue;
                }
                guard.push_back(stream);
                drop(guard);
                cv.notify_one();
            }
        });
}

fn send_http(s: &mut std::net::TcpStream, status: &str, ctype: &str, body: &[u8]) {
    let hdr = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        status, ctype, body.len()
    );
    let _ = s.write_all(hdr.as_bytes());
    if !body.is_empty() {
        let _ = s.write_all(body);
    }
}

fn handle_airplay_client<F>(mut s: std::net::TcpStream, device_id: &str, on_event: std::sync::Arc<F>)
where
    F: Fn(AirPlayEvent) + Send + Sync + 'static,
{
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    let mut head = [0u8; 8192];
    let Ok(n) = s.read(&mut head) else {
        return;
    };
    if n == 0 {
        return;
    }
    let req_str = String::from_utf8_lossy(&head[..n]);
    let first_line = req_str.lines().next().unwrap_or("");
    if crate::raop::is_rtsp_request(first_line) {
        crate::raop::handle_rtsp_session(&mut s, &head[..n], on_event);
        return;
    }
    let hdr_end = head[..n].windows(4).position(|w| w == b"\r\n\r\n").map(|p| p + 4).unwrap_or(n);
    let content_len = req_str
        .lines()
        .find_map(|l| {
            let lo = l.to_ascii_lowercase();
            lo.strip_prefix("content-length:").and_then(|v| v.trim().parse::<usize>().ok())
        })
        .unwrap_or(n.saturating_sub(hdr_end))
        .min(8 * 1024 * 1024);

    let mut body = Vec::with_capacity(content_len);
    let initial = &head[hdr_end..n];
    body.extend_from_slice(&initial[..initial.len().min(content_len)]);
    let mut chunk = [0u8; 16 * 1024];
    while body.len() < content_len {
        match s.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(k) => {
                let need = (content_len - body.len()).min(k);
                body.extend_from_slice(&chunk[..need]);
            }
        }
    }

    if first_line.starts_with("GET /server-info") || first_line.starts_with("GET /info") {
        let plist = build_server_info_plist(device_id);
        send_http(&mut s, "200 OK", "text/x-apple-plist+xml", plist.as_bytes());
    } else if first_line.starts_with("GET /playback-info") {
        let st = get_state();
        let plist = build_playback_info_plist(&st);
        send_http(&mut s, "200 OK", "text/x-apple-plist+xml", plist.as_bytes());
    } else if first_line.starts_with("POST /reverse") {
        let resp = "HTTP/1.1 101 Switching Protocols\r\nUpgrade: PTTH/1.0\r\nConnection: Upgrade\r\n\r\n";
        let _ = s.write_all(resp.as_bytes());
    } else if first_line.starts_with("POST /pair-setup") {
        let res = with_hap_session(device_id, |h| h.handle_pair_setup(&body));
        match res {
            Ok(tlv) => send_http(&mut s, "200 OK", "application/octet-stream", &tlv),
            Err(_) => send_http(&mut s, "400 Bad Request", "text/plain", b"invalid tlv8"),
        }
    } else if first_line.starts_with("POST /pair-verify") {
        let res = with_hap_session(device_id, |h| h.handle_pair_verify(&body));
        match res {
            Ok(tlv) => send_http(&mut s, "200 OK", "application/octet-stream", &tlv),
            Err(_) => send_http(&mut s, "400 Bad Request", "text/plain", b"invalid tlv8"),
        }
    } else if first_line.starts_with("POST /play") {
        if let Some((url, start_pos)) = parse_play_payload(&body) {
            if let Ok(mut g) = state_lock().lock() {
                g.playing = true;
                g.kind = AirPlayKind::Video;
                g.url = url.clone();
                g.position_secs = start_pos;
                g.rate = 1.0;
            }
            on_event(AirPlayEvent::PlayVideo { url: url.clone(), start_pos });
            record_cast_history("airplay_video", &url);
            send_http(&mut s, "200 OK", "text/plain", b"");
        } else {
            send_http(&mut s, "400 Bad Request", "text/plain", b"missing url");
        }
    } else if first_line.starts_with("PUT /photo") {
        let clean = crate::local_drop::scrub_jpeg_exif(&body);
        let dir = "/sdcard/Pictures/GAIA";
        let _ = std::fs::create_dir_all(dir);
        let dest = format!("{}/airplay_photo.jpg", dir);
        if std::fs::write(&dest, &clean).is_ok() {
            if let Ok(mut g) = state_lock().lock() {
                g.playing = true;
                g.kind = AirPlayKind::Photo;
                g.url = dest.clone();
                g.rate = 0.0;
            }
            on_event(AirPlayEvent::ShowPhoto { path: dest.clone() });
            record_cast_history("airplay_photo", &dest);
            send_http(&mut s, "200 OK", "text/plain", b"");
        } else {
            send_http(&mut s, "500 Internal Server Error", "text/plain", b"write failed");
        }
    } else if first_line.starts_with("POST /scrub") {
        let pos = first_line
            .split(['?', '&', ' '])
            .find_map(|p| p.strip_prefix("position="))
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(0.0)
            .max(0.0);
        if let Ok(mut g) = state_lock().lock() {
            g.position_secs = pos;
        }
        on_event(AirPlayEvent::Seek(pos));
        send_http(&mut s, "200 OK", "text/plain", b"");
    } else if first_line.starts_with("POST /rate") {
        let rate = first_line
            .split(['?', '&', ' '])
            .find_map(|p| p.strip_prefix("value="))
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(1.0);
        if let Ok(mut g) = state_lock().lock() {
            g.rate = rate;
            g.playing = rate > 0.0;
        }
        on_event(AirPlayEvent::Rate(rate));
        send_http(&mut s, "200 OK", "text/plain", b"");
    } else if first_line.starts_with("POST /stop") {
        set_stopped();
        on_event(AirPlayEvent::Stop);
        send_http(&mut s, "200 OK", "text/plain", b"");
    } else {
        send_http(&mut s, "200 OK", "text/plain", b"");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_text_and_plist_play_payloads() {
        let txt = b"Content-Location: https://example.com/video.mp4\r\nStart-Position: 12.5\r\n";
        let (u, p) = parse_play_payload(txt).unwrap();
        assert_eq!(u, "https://example.com/video.mp4");
        assert!((p - 12.5).abs() < 1e-4);

        let xml = b"<plist><dict><key>Content-Location</key><string>http://192.168.2.5:8000/clip.m3u8</string></dict></plist>";
        let (u2, _) = parse_play_payload(xml).unwrap();
        assert_eq!(u2, "http://192.168.2.5:8000/clip.m3u8");
    }

    #[test]
    fn builds_valid_airplay_plists() {
        let info = build_server_info_plist("AA:BB:CC:DD:EE:FF");
        assert!(info.contains("<key>model</key><string>AppleTV3,2</string>"));
        let pb = build_playback_info_plist(&AirPlayState {
            playing: true,
            kind: AirPlayKind::Video,
            url: "http://x/a.mp4".into(),
            position_secs: 4.5,
            duration_secs: 120.0,
            rate: 1.0,
        });
        assert!(pb.contains("<key>readyToPlay</key><true/>"));
    }

    #[test]
    fn queue_enqueue_pop_remove_and_clear() {
        clear_queue();
        assert_eq!(queue_json(), "[]");

        assert_eq!(enqueue_media("airplay", "https://example.com/a.mp4"), 1);
        assert_eq!(enqueue_media("dlna", "http://192.168.2.5:8200/b.mkv"), 2);
        assert_eq!(enqueue_media("", "https://example.com/c\"test.mp4"), 3);

        let j = queue_json();
        assert!(j.contains("\"idx\":0,\"source\":\"airplay\""));
        assert!(j.contains("\"source\":\"cast\""));
        assert!(j.contains("\\\"test.mp4"));

        assert!(remove_queue_item(1));
        assert!(!remove_queue_item(99));

        let first = pop_next_media().expect("first item");
        assert_eq!(first.source, "airplay");
        assert_eq!(first.url, "https://example.com/a.mp4");

        let second = pop_next_media().expect("second item");
        assert_eq!(second.source, "cast");
        assert!(pop_next_media().is_none());

        enqueue_media("test", "https://example.com/d.mp4");
        clear_queue();
        assert_eq!(queue_json(), "[]");
    }

    #[test]
    fn derives_stable_distinct_locally_administered_airplay_macs() {
        let mac_a1 = derive_airplay_mac("9774d56d682e549c");
        let mac_a2 = derive_airplay_mac("9774d56d682e549c");
        let mac_b = derive_airplay_mac("deadbeefcafebabe");
        assert_eq!(mac_a1, mac_a2);
        assert_ne!(mac_a1, mac_b);
        assert_eq!(mac_a1.len(), 17);
        assert_eq!(compact_mac(&mac_a1).len(), 12);
        // Vérifie bit local (0x02) = 1 et bit multicast (0x01) = 0
        for m in [&mac_a1, &mac_b] {
            let b0 = u8::from_str_radix(&m[0..2], 16).expect("hex octet 0");
            assert_eq!(b0 & 0x03, 0x02, "MAC {} doit être unicast locale", m);
        }
    }

    #[test]
    fn tcp_pair_setup_and_pair_verify_roundtrip_over_http() {
        use crate::airplay2_hap::{
            chacha20_poly1305_open, chacha20_poly1305_seal, decode_tlv8, encode_tlv8, find_tlv,
            hkdf_sha256_32, x25519_public_key, x25519_scalar_mult, HAP_NONCE_PV_M2,
            HAP_NONCE_PV_M3, TLV_ENCRYPTED_DATA, TLV_FLAGS, TLV_IDENTIFIER, TLV_METHOD,
            TLV_PROOF, TLV_PUBLIC_KEY, TLV_SALT, TLV_STATE,
        };
        use crate::airplay2_srp::SrpClientSession;

        let dev_id = "62:A9:A3:B2:64:87";
        set_hap_setup_pin("3939");

        let post_bin = |path: &str, payload: &[u8]| -> (String, Vec<u8>) {
            let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
            let addr = listener.local_addr().expect("addr");
            let dev = dev_id.to_string();
            let srv = std::thread::spawn(move || {
                let (conn, _) = listener.accept().expect("accept");
                handle_airplay_client(conn, &dev, Arc::new(|_| {}));
            });

            let mut cli = TcpStream::connect(addr).expect("connect");
            let hdr = format!(
                "POST {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/pairing+tlv8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                payload.len()
            );
            cli.write_all(hdr.as_bytes()).expect("write hdr");
            cli.write_all(payload).expect("write body");
            let mut raw = Vec::new();
            cli.read_to_end(&mut raw).expect("read resp");
            srv.join().expect("srv join");

            let split = raw
                .windows(4)
                .position(|w| w == b"\r\n\r\n")
                .expect("http head end");
            let head = String::from_utf8_lossy(&raw[..split]).to_string();
            let status_line = head.lines().next().unwrap_or("").to_string();
            (status_line, raw[split + 4..].to_vec())
        };

        // 1. Pair-Setup M1 -> M2
        let m1 = encode_tlv8(&[(TLV_METHOD, &[0]), (TLV_STATE, &[1]), (TLV_FLAGS, &[0x10])]);
        let (st1, m2_raw) = post_bin("/pair-setup", &m1);
        assert!(st1.contains("200 OK"), "got {st1}");
        let m2_items = decode_tlv8(&m2_raw).expect("m2 tlv");
        let salt = find_tlv(&m2_items, TLV_SALT).expect("salt");
        let server_b = find_tlv(&m2_items, TLV_PUBLIC_KEY).expect("server B");
        assert_eq!(hap_stage_label(), "setup_m1");

        // 2. Pair-Setup M3 -> M4 (SRP-6a 3072b)
        let cp = SrpClientSession::compute_client_m1(
            "Pair-Setup",
            "3939",
            salt,
            server_b,
            &[0x31u8; 32],
        )
        .expect("srp client");
        let m3 = encode_tlv8(&[
            (TLV_STATE, &[3]),
            (TLV_PUBLIC_KEY, &cp.a_pub),
            (TLV_PROOF, &cp.m1),
        ]);
        let (st2, m4_raw) = post_bin("/pair-setup", &m3);
        assert!(st2.contains("200 OK"), "got {st2}");
        let m4_items = decode_tlv8(&m4_raw).expect("m4 tlv");
        assert_eq!(find_tlv(&m4_items, TLV_PROOF), Some(cp.expected_m2.as_slice()));
        assert_eq!(hap_stage_label(), "setup_m3");

        // 3. Pair-Verify M1 -> M2 (X25519 + HKDF + ChaCha20-Poly1305)
        let cli_sk = [0x77u8; 32];
        let cli_pk = x25519_public_key(&cli_sk);
        let v1 = encode_tlv8(&[(TLV_STATE, &[1]), (TLV_PUBLIC_KEY, &cli_pk)]);
        let (st3, v2_raw) = post_bin("/pair-verify", &v1);
        assert!(st3.contains("200 OK"), "got {st3}");
        let v2_items = decode_tlv8(&v2_raw).expect("v2 tlv");
        let srv_pk: [u8; 32] = find_tlv(&v2_items, TLV_PUBLIC_KEY)
            .expect("srv pk")
            .try_into()
            .unwrap();
        let shared = x25519_scalar_mult(&cli_sk, &srv_pk);
        let key = hkdf_sha256_32(
            b"Pair-Verify-Encrypt-Salt",
            &shared,
            b"Pair-Verify-Encrypt-Info",
        );
        let v2_plain = chacha20_poly1305_open(
            &key,
            &HAP_NONCE_PV_M2,
            &[],
            find_tlv(&v2_items, TLV_ENCRYPTED_DATA).expect("v2 enc"),
        )
        .expect("v2 open");
        assert_eq!(
            find_tlv(&decode_tlv8(&v2_plain).unwrap(), TLV_IDENTIFIER),
            Some(dev_id.as_bytes())
        );

        // 4. Pair-Verify M3 -> M4 (Verified)
        let m3_sub = encode_tlv8(&[(TLV_IDENTIFIER, b"gaia-test-client")]);
        let m3_enc = chacha20_poly1305_seal(&key, &HAP_NONCE_PV_M3, &[], &m3_sub);
        let v3 = encode_tlv8(&[(TLV_STATE, &[3]), (TLV_ENCRYPTED_DATA, &m3_enc)]);
        let (st4, v4_raw) = post_bin("/pair-verify", &v3);
        assert!(st4.contains("200 OK"), "got {st4}");
        assert_eq!(find_tlv(&decode_tlv8(&v4_raw).unwrap(), TLV_STATE), Some(&[4u8][..]));
        assert_eq!(hap_stage_label(), "verified");
        assert!(status_json().contains("\"hap_stage\":\"verified\""));

        // 5. Truncated TLV8 -> 400 Bad Request
        let (st_bad, _) = post_bin("/pair-setup", &[0x06]);
        assert!(st_bad.contains("400 Bad Request"), "got {st_bad}");
    }
}
