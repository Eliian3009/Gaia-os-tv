//! GAIA-TV OS — Serveur RTSP/RTP RAOP réel (`_raop._tcp`, Lot 11.1–11.5).
//! 100% pur Rust sans dépendance externe :
//! - SDP `a=rtpmap`, `a=fmtp` (ALAC), `a=rsaaeskey` (RSA-2048 OAEP-SHA1), `a=aesiv`.
//! - Déchiffrement AES-128-CBC par paquet RTP (reste `< 16` octets en clair) + décodeur ALAC / L16.
//! - Tampon de gigue 2 s (`RaopJitterBuffer`), `RTP-Info`, `progress`, retransmissions (`0x80 0xD5`).
//! - Synchro horaire port timing NTP 64 bits (`0x52 -> 0x53`) + suivi de dérive EMA.

use crate::airplay::AirPlayEvent;
use crate::raop_crypto::{decode_sdp_aesiv, decrypt_sdp_rsaaeskey, Aes128};
use crate::raop_jitter::{
    build_resend_request, build_timing_response, now_ntp, parse_progress, parse_rtp_info,
    NtpClockTracker, RaopJitterBuffer, RaopProgress,
};
use gaia_audio::alac::{AlacConfig, AlacDecoder};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct RaopState {
    pub active: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub codec: String,
    pub is_alac: bool,
    pub encrypted: bool,
    pub volume_db: f32,
    pub server_audio_port: u16,
    pub server_control_port: u16,
    pub server_timing_port: u16,
    pub rtp_packets: u64,
    pub jitter_buffered: usize,
    pub resend_requests: u64,
    pub gap_skips: u64,
    pub ntp_syncs: u64,
    pub ntp_drift_ms: f64,
    pub progress_sec: f32,
    pub duration_sec: f32,
    pub has_artwork: bool,
}

impl Default for RaopState {
    fn default() -> Self {
        Self {
            active: false,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            codec: "L16/44100/2".to_string(),
            is_alac: false,
            encrypted: false,
            volume_db: 0.0,
            server_audio_port: 0,
            server_control_port: 0,
            server_timing_port: 0,
            rtp_packets: 0,
            jitter_buffered: 0,
            resend_requests: 0,
            gap_skips: 0,
            ntp_syncs: 0,
            ntp_drift_ms: 0.0,
            progress_sec: 0.0,
            duration_sec: 0.0,
            has_artwork: false,
        }
    }
}

/// Informations extraites du SDP `ANNOUNCE` (Lot 11.2 & 11.3).
#[derive(Clone, Debug)]
pub struct RaopSdpInfo {
    pub codec: String,
    pub is_alac: bool,
    pub alac_config: AlacConfig,
    pub aes_key: Option<[u8; 16]>,
    pub aes_iv: Option<[u8; 16]>,
    pub rsaaeskey_b64: Option<String>,
    pub aesiv_b64: Option<String>,
    pub fmtp_raw: Option<String>,
}

impl Default for RaopSdpInfo {
    fn default() -> Self {
        Self {
            codec: "L16/44100/2".to_string(),
            is_alac: false,
            alac_config: AlacConfig::default(),
            aes_key: None,
            aes_iv: None,
            rsaaeskey_b64: None,
            aesiv_b64: None,
            fmtp_raw: None,
        }
    }
}

type ArtworkData = (String, Vec<u8>);
static RAOP_STATE: OnceLock<Mutex<RaopState>> = OnceLock::new();
static RAOP_ARTWORK: OnceLock<Mutex<Option<ArtworkData>>> = OnceLock::new();

fn state_lock() -> &'static Mutex<RaopState> {
    RAOP_STATE.get_or_init(|| Mutex::new(RaopState::default()))
}

fn artwork_lock() -> &'static Mutex<Option<ArtworkData>> {
    RAOP_ARTWORK.get_or_init(|| Mutex::new(None))
}

pub fn set_artwork(mime: &str, bytes: &[u8]) -> bool {
    const MAX_ARTWORK_BYTES: usize = 512 * 1024;
    if bytes.is_empty() || bytes.len() > MAX_ARTWORK_BYTES {
        return false;
    }
    let low = mime.to_ascii_lowercase();
    let (norm_mime, clean) = if low.contains("image/jpeg") || low.contains("image/jpg") {
        ("image/jpeg", crate::local_drop::scrub_jpeg_exif(bytes))
    } else if low.contains("image/png") {
        ("image/png", crate::local_drop::scrub_png_metadata(bytes))
    } else {
        return false;
    };
    if let Ok(mut g) = artwork_lock().lock() {
        *g = Some((norm_mime.to_string(), clean));
    }
    if let Ok(mut s) = state_lock().lock() {
        s.has_artwork = true;
    }
    true
}

pub fn clear_artwork() {
    if let Ok(mut g) = artwork_lock().lock() {
        *g = None;
    }
    if let Ok(mut s) = state_lock().lock() {
        s.has_artwork = false;
    }
}

pub fn get_artwork() -> Option<(String, Vec<u8>)> {
    artwork_lock().lock().ok().and_then(|g| g.clone())
}

pub fn get_state() -> RaopState {
    state_lock().lock().map(|g| g.clone()).unwrap_or_default()
}

pub fn is_rtsp_request(first_line: &str) -> bool {
    first_line.contains("RTSP/1.")
        || first_line.starts_with("OPTIONS ")
        || first_line.starts_with("ANNOUNCE ")
        || first_line.starts_with("SETUP ")
        || first_line.starts_with("RECORD ")
        || first_line.starts_with("SET_PARAMETER ")
        || first_line.starts_with("GET_PARAMETER ")
        || first_line.starts_with("FLUSH ")
        || first_line.starts_with("TEARDOWN ")
}

pub fn parse_cseq(headers: &str) -> u32 {
    for line in headers.lines() {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("cseq") {
                if let Ok(n) = v.trim().parse::<u32>() {
                    return n;
                }
            }
        }
    }
    1
}

pub fn parse_sdp_codec(body: &str) -> String {
    for line in body.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("a=rtpmap:") {
            if let Some((_, codec)) = rest.split_once(' ') {
                let c = codec.trim();
                if !c.is_empty() {
                    return c.to_string();
                }
            }
        }
    }
    "L16/44100/2".to_string()
}

/// Parse complet d'un SDP `ANNOUNCE` Apple AirPlay (`a=rtpmap`, `a=fmtp`, `a=rsaaeskey`, `a=aesiv`).
pub fn parse_sdp_announce(body: &str) -> RaopSdpInfo {
    let mut info = RaopSdpInfo {
        codec: parse_sdp_codec(body),
        ..RaopSdpInfo::default()
    };
    info.is_alac = info.codec.to_ascii_lowercase().contains("applelossless");

    for line in body.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("a=fmtp:") {
            let v = rest.trim();
            info.fmtp_raw = Some(v.to_string());
            if let Some(cfg) = AlacConfig::from_sdp_fmtp(v) {
                info.alac_config = cfg;
                if !info.codec.to_ascii_lowercase().contains("l16") {
                    info.is_alac = true;
                }
            }
        } else if let Some(rest) = trimmed.strip_prefix("a=rsaaeskey:") {
            let v = rest.trim();
            if !v.is_empty() {
                info.rsaaeskey_b64 = Some(v.to_string());
                info.aes_key = decrypt_sdp_rsaaeskey(v);
            }
        } else if let Some(rest) = trimmed.strip_prefix("a=aesiv:") {
            let v = rest.trim();
            if !v.is_empty() {
                info.aesiv_b64 = Some(v.to_string());
                info.aes_iv = decode_sdp_aesiv(v);
            }
        }
    }
    info
}

/// Extrait `control_port` et `timing_port` annoncés par le client dans l'en-tête `Transport:`.
pub fn parse_transport_client_ports(headers: &str) -> (Option<u16>, Option<u16>) {
    let mut ctrl = None;
    let mut timing = None;
    for line in headers.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        if !k.trim().eq_ignore_ascii_case("transport") {
            continue;
        }
        for part in v.split(';') {
            let p = part.trim();
            if let Some(val) = p.strip_prefix("control_port=") {
                ctrl = val.trim().parse::<u16>().ok();
            } else if let Some(val) = p.strip_prefix("timing_port=") {
                timing = val.trim().parse::<u16>().ok();
            }
        }
    }
    (ctrl, timing)
}

pub fn parse_raop_volume_db(body: &str) -> Option<f32> {
    for line in body.lines() {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("volume") {
                if let Ok(db) = v.trim().parse::<f32>() {
                    if db.is_finite() {
                        return Some(db);
                    }
                }
            }
        }
    }
    None
}

pub fn raop_db_to_linear(db: f32) -> f32 {
    if db <= -144.0 || !db.is_finite() {
        return 0.0;
    }
    10.0f32.powf(db.clamp(-30.0, 0.0) / 20.0).clamp(0.0, 1.0)
}

fn scan_dmap_slice(
    data: &[u8],
    title: &mut Option<String>,
    artist: &mut Option<String>,
    album: &mut Option<String>,
    depth: u8,
) {
    if depth >= 4 {
        return;
    }
    let mut pos = 0usize;
    while pos + 8 <= data.len() {
        let tag = &data[pos..pos + 4];
        let len = u32::from_be_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]]) as usize;
        pos += 8;
        if pos + len > data.len() {
            break;
        }
        let payload = &data[pos..pos + len];
        if tag == b"mlit" || tag == b"mdcl" || tag == b"cmst" {
            scan_dmap_slice(payload, title, artist, album, depth + 1);
        } else if tag == b"minm" {
            *title = Some(String::from_utf8_lossy(payload).trim().to_string());
        } else if tag == b"asar" {
            *artist = Some(String::from_utf8_lossy(payload).trim().to_string());
        } else if tag == b"asal" {
            *album = Some(String::from_utf8_lossy(payload).trim().to_string());
        }
        pos += len;
    }
}

pub fn parse_dmap_metadata(body: &[u8]) -> (Option<String>, Option<String>, Option<String>) {
    let mut title = None;
    let mut artist = None;
    let mut album = None;
    scan_dmap_slice(body, &mut title, &mut artist, &mut album, 0);
    (title, artist, album)
}

pub fn build_rtsp_response(cseq: u32, extra_headers: &str) -> String {
    format!(
        "RTSP/1.0 200 OK\r\nCSeq: {}\r\nServer: AirTunes/220.68\r\n{}\r\n",
        cseq, extra_headers
    )
}

fn esc_json(s: &str) -> String {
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

pub fn status_json() -> String {
    let st = get_state();
    let underruns = gaia_audio::raop_pcm::raop_underrun_count();
    format!(
        "{{\"active\":{},\"codec\":\"{}\",\"alac\":{},\"encrypted\":{},\"audio_port\":{},\"control_port\":{},\"timing_port\":{},\"rtp_packets\":{},\"jitter_buffered\":{},\"resend_requests\":{},\"gap_skips\":{},\"ntp_syncs\":{},\"ntp_drift_ms\":{:.2},\"underruns\":{},\"volume_db\":{:.1},\"progress_sec\":{:.1},\"duration_sec\":{:.1},\"title\":\"{}\",\"artist\":\"{}\",\"album\":\"{}\",\"has_artwork\":{}}}",
        st.active,
        esc_json(&st.codec),
        st.is_alac,
        st.encrypted,
        st.server_audio_port,
        st.server_control_port,
        st.server_timing_port,
        st.rtp_packets,
        st.jitter_buffered,
        st.resend_requests,
        st.gap_skips,
        st.ntp_syncs,
        st.ntp_drift_ms,
        underruns,
        st.volume_db,
        st.progress_sec,
        st.duration_sec,
        esc_json(&st.title),
        esc_json(&st.artist),
        esc_json(&st.album),
        st.has_artwork
    )
}

pub fn now_playing_text() -> Option<String> {
    let st = get_state();
    if !st.active || st.title.trim().is_empty() {
        return None;
    }
    if st.artist.trim().is_empty() {
        Some(st.title)
    } else {
        Some(format!("{} - {}", st.artist, st.title))
    }
}

/// Déchiffre (AES-128-CBC RAOP si actif) et décode (ALAC ou L16 BE) la charge utile d'un paquet RTP.
pub fn decode_raop_audio_payload(
    raw_payload: &[u8],
    aes: Option<(&Aes128, &[u8; 16])>,
    alac_dec: Option<&mut AlacDecoder>,
) -> Option<Vec<i16>> {
    if raw_payload.is_empty() {
        return None;
    }
    let mut buf = raw_payload.to_vec();
    if let Some((cipher, iv)) = aes {
        cipher.cbc_decrypt_raop(iv, &mut buf);
    }
    if let Some(dec) = alac_dec {
        let mut out = Vec::with_capacity(dec.config().frame_length as usize * dec.config().num_channels as usize);
        dec.decode_packet(&buf, &mut out).ok()?;
        Some(out)
    } else {
        let n_samples = buf.len() / 2;
        if n_samples == 0 {
            return None;
        }
        let mut out = Vec::with_capacity(n_samples);
        for chunk in buf.as_chunks::<2>().0 {
            out.push(i16::from_be_bytes([chunk[0], chunk[1]]));
        }
        Some(out)
    }
}

fn read_rtsp_message(s: &mut TcpStream, carry: &mut Vec<u8>) -> Option<(String, Vec<u8>)> {
    let mut tmp = [0u8; 4096];
    let hdr_end = loop {
        if let Some(pos) = carry.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
        if carry.len() >= 16_384 {
            return None;
        }
        match s.read(&mut tmp) {
            Ok(0) | Err(_) => return None,
            Ok(k) => carry.extend_from_slice(&tmp[..k]),
        }
    };
    let hdr_str = String::from_utf8_lossy(&carry[..hdr_end]).to_string();
    let content_len = hdr_str
        .lines()
        .find_map(|l| {
            let (k, v) = l.split_once(':')?;
            if k.trim().eq_ignore_ascii_case("content-length") {
                v.trim().parse::<usize>().ok()
            } else {
                None
            }
        })
        .unwrap_or(0)
        .min(512 * 1024);

    while carry.len() < hdr_end + content_len {
        match s.read(&mut tmp) {
            Ok(0) | Err(_) => break,
            Ok(k) => carry.extend_from_slice(&tmp[..k]),
        }
    }
    let avail_body = carry.len().saturating_sub(hdr_end).min(content_len);
    let body = carry[hdr_end..hdr_end + avail_body].to_vec();
    carry.drain(..hdr_end + avail_body);
    Some((hdr_str, body))
}

struct RtpSessionControl {
    running: Arc<AtomicBool>,
    jitter: Arc<Mutex<RaopJitterBuffer>>,
    handle: std::thread::JoinHandle<()>,
}

fn stop_rtp_worker(slot: &mut Option<RtpSessionControl>) {
    if let Some(ctrl) = slot.take() {
        ctrl.running.store(false, Ordering::Release);
        let _ = ctrl.handle.join();
    }
}

struct RtpWorkerState<F> {
    aes_pair: Option<(Aes128, [u8; 16])>,
    alac_dec: Option<AlacDecoder>,
    jitter: Arc<Mutex<RaopJitterBuffer>>,
    sample_rate: u32,
    channels: u8,
    ctrl_sock: UdpSocket,
    client_ctrl_addr: Option<SocketAddr>,
    ev_cb: Arc<F>,
}

impl<F> RtpWorkerState<F>
where
    F: Fn(AirPlayEvent) + Send + Sync + 'static,
{
    fn process_audio_rtp_frame(&mut self, rtp_frame: &[u8]) {
        if rtp_frame.len() <= 12 {
            return;
        }
        let pt = rtp_frame[1] & 0x7F;
        if pt != 96 {
            return;
        }
        let seq = u16::from_be_bytes([rtp_frame[2], rtp_frame[3]]);
        let rtp_ts = u32::from_be_bytes([rtp_frame[4], rtp_frame[5], rtp_frame[6], rtp_frame[7]]);
        let aes_ref = self.aes_pair.as_ref().map(|(c, iv)| (c, iv));
        let Some(pcm) = decode_raop_audio_payload(&rtp_frame[12..], aes_ref, self.alac_dec.as_mut()) else {
            return;
        };

        let (resend_opt, ready_pkts, buffered_now, resends_total, gaps_total) = {
            let Ok(mut jb) = self.jitter.lock() else { return };
            let resend = jb.insert(seq, rtp_ts, pcm);
            let ready = jb.drain_ready(12);
            (resend, ready, jb.buffered_packets(), jb.resend_requests, jb.gap_skips)
        };

        if let (Some((first_seq, count)), Some(addr)) = (resend_opt, self.client_ctrl_addr) {
            let req = build_resend_request(first_seq, count);
            let _ = self.ctrl_sock.send_to(&req, addr);
        }

        if let Ok(mut g) = state_lock().lock() {
            g.rtp_packets = g.rtp_packets.saturating_add(1);
            g.jitter_buffered = buffered_now;
            g.resend_requests = resends_total;
            g.gap_skips = gaps_total;
        }

        for samples in ready_pkts {
            (self.ev_cb)(AirPlayEvent::RaopPcm16 {
                samples,
                sample_rate: self.sample_rate,
                channels: self.channels,
            });
        }
    }
}

pub fn handle_rtsp_session<F>(s: &mut TcpStream, initial_buf: &[u8], on_event: Arc<F>)
where
    F: Fn(AirPlayEvent) + Send + Sync + 'static,
{
    let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
    let peer_ip = s.peer_addr().ok().map(|a| a.ip());
    let mut carry = initial_buf.to_vec();
    let mut sdp_info = RaopSdpInfo::default();
    let mut rtp_worker: Option<RtpSessionControl> = None;

    for _ in 0..256 {
        let Some((hdrs, body)) = read_rtsp_message(s, &mut carry) else {
            break;
        };
        let first_line = hdrs.lines().next().unwrap_or("");
        let cseq = parse_cseq(&hdrs);

        if first_line.starts_with("OPTIONS ") {
            let resp = build_rtsp_response(
                cseq,
                "Public: ANNOUNCE, SETUP, RECORD, PAUSE, FLUSH, TEARDOWN, OPTIONS, GET_PARAMETER, SET_PARAMETER\r\n",
            );
            let _ = s.write_all(resp.as_bytes());
        } else if first_line.starts_with("ANNOUNCE ") {
            let sdp = String::from_utf8_lossy(&body);
            sdp_info = parse_sdp_announce(&sdp);
            if let Ok(mut g) = state_lock().lock() {
                g.codec = sdp_info.codec.clone();
                g.is_alac = sdp_info.is_alac;
                g.encrypted = sdp_info.aes_key.is_some() && sdp_info.aes_iv.is_some();
            }
            let resp = build_rtsp_response(cseq, "");
            let _ = s.write_all(resp.as_bytes());
        } else if first_line.starts_with("SETUP ") {
            stop_rtp_worker(&mut rtp_worker);
            let (client_ctrl_port, _client_timing_port) = parse_transport_client_ports(&hdrs);
            let client_ctrl_addr = peer_ip.zip(client_ctrl_port).map(|(ip, p)| SocketAddr::new(ip, p));

            let extra = if let (Ok(audio_sock), Ok(ctrl_sock), Ok(timing_sock)) = (
                UdpSocket::bind("0.0.0.0:0"),
                UdpSocket::bind("0.0.0.0:0"),
                UdpSocket::bind("0.0.0.0:0"),
            ) {
                let a_port = audio_sock.local_addr().map(|a| a.port()).unwrap_or(0);
                let c_port = ctrl_sock.local_addr().map(|a| a.port()).unwrap_or(0);
                let t_port = timing_sock.local_addr().map(|a| a.port()).unwrap_or(0);
                let _ = audio_sock.set_read_timeout(Some(Duration::from_millis(8)));
                let _ = ctrl_sock.set_nonblocking(true);
                let _ = timing_sock.set_nonblocking(true);

                let running = Arc::new(AtomicBool::new(true));
                let running_w = running.clone();
                let jitter = Arc::new(Mutex::new(RaopJitterBuffer::new(4)));
                let jitter_w = jitter.clone();
                let ev_cb = on_event.clone();
                let session_sdp = sdp_info.clone();

                if let Ok(mut g) = state_lock().lock() {
                    g.server_audio_port = a_port;
                    g.server_control_port = c_port;
                    g.server_timing_port = t_port;
                    g.rtp_packets = 0;
                    g.jitter_buffered = 0;
                    g.resend_requests = 0;
                    g.gap_skips = 0;
                    g.ntp_syncs = 0;
                    g.ntp_drift_ms = 0.0;
                }

                if let Ok(handle) = std::thread::Builder::new()
                    .name("gaia-raop-rtp".into())
                    .stack_size(192 * 1024)
                    .spawn(move || {
                        let mut worker_st = RtpWorkerState {
                            aes_pair: session_sdp
                                .aes_key
                                .zip(session_sdp.aes_iv)
                                .map(|(k, iv)| (Aes128::new(&k), iv)),
                            alac_dec: if session_sdp.is_alac {
                                Some(AlacDecoder::new(session_sdp.alac_config))
                            } else {
                                None
                            },
                            jitter: jitter_w,
                            sample_rate: session_sdp.alac_config.sample_rate,
                            channels: session_sdp.alac_config.num_channels,
                            ctrl_sock,
                            client_ctrl_addr,
                            ev_cb,
                        };
                        let mut ntp_tracker = NtpClockTracker::default();
                        let mut pkt = [0u8; 4096];

                        while running_w.load(Ordering::Acquire) {
                            // 1. Paquets audio RTP (PT 96)
                            if let Ok((len, _)) = audio_sock.recv_from(&mut pkt) {
                                worker_st.process_audio_rtp_frame(&pkt[..len]);
                            }

                            // 2. Port contrôle : retransmissions RTP (PT 86 = 0x56, en-tête 4 octets + RTP interne)
                            while let Ok((len, _)) = worker_st.ctrl_sock.recv_from(&mut pkt) {
                                if len > 16 && (pkt[1] & 0x7F) == 0x56 {
                                    worker_st.process_audio_rtp_frame(&pkt[4..len]);
                                }
                            }

                            // 3. Port timing NTP (PT 82 = 0x52 -> réponse 0x80 0xD3)
                            while let Ok((len, src)) = timing_sock.recv_from(&mut pkt) {
                                if len >= 32 && (pkt[1] & 0x7F) == 0x52 {
                                    let recv_ts = now_ntp();
                                    ntp_tracker.record_request(&pkt[..len], recv_ts);
                                    let send_ts = now_ntp();
                                    if let Some(resp) = build_timing_response(&pkt[..len], recv_ts, send_ts) {
                                        let _ = timing_sock.send_to(&resp, src);
                                    }
                                    if let Ok(mut g) = state_lock().lock() {
                                        g.ntp_syncs = ntp_tracker.sync_count;
                                        g.ntp_drift_ms = ntp_tracker.drift_ms;
                                    }
                                }
                            }
                        }
                    })
                {
                    rtp_worker = Some(RtpSessionControl {
                        running,
                        jitter,
                        handle,
                    });
                }

                format!(
                    "Transport: RTP/AVP/UDP;unicast;mode=record;server_port={};control_port={};timing_port={}\r\nSession: 1\r\nAudio-Jack-Status: connected; type=analog\r\n",
                    a_port, c_port, t_port
                )
            } else {
                "Session: 1\r\n".to_string()
            };
            let resp = build_rtsp_response(cseq, &extra);
            let _ = s.write_all(resp.as_bytes());
        } else if first_line.starts_with("RECORD ") {
            let (start_seq, _rtptime) = parse_rtp_info(&hdrs);
            if let Some(ref ctrl) = rtp_worker {
                if let Ok(mut jb) = ctrl.jitter.lock() {
                    jb.reset(start_seq);
                }
            }
            gaia_audio::raop_pcm::reset_raop_underruns();
            if let Ok(mut g) = state_lock().lock() {
                g.active = true;
            }
            on_event(AirPlayEvent::RaopActive(true));
            let resp = build_rtsp_response(cseq, "Audio-Latency: 2205\r\n");
            let _ = s.write_all(resp.as_bytes());
        } else if first_line.starts_with("SET_PARAMETER ") {
            let content_type = hdrs
                .lines()
                .find_map(|l| {
                    let (k, v) = l.split_once(':')?;
                    if k.trim().eq_ignore_ascii_case("content-type") {
                        Some(v.trim().to_ascii_lowercase())
                    } else {
                        None
                    }
                })
                .unwrap_or_default();
            if content_type.contains("image/jpeg") || content_type.contains("image/jpg") {
                let _ = set_artwork("image/jpeg", &body);
            } else if content_type.contains("image/png") {
                let _ = set_artwork("image/png", &body);
            } else if content_type.contains("dmap") {
                let (title, artist, album) = parse_dmap_metadata(&body);
                if title.is_some() || artist.is_some() || album.is_some() {
                    let mut t_out = String::new();
                    let mut a_out = String::new();
                    if let Ok(mut g) = state_lock().lock() {
                        if let Some(t) = title {
                            g.title = t.clone();
                            t_out = t;
                        }
                        if let Some(a) = artist {
                            g.artist = a.clone();
                            a_out = a;
                        }
                        if let Some(al) = album {
                            g.album = al;
                        }
                    }
                    on_event(AirPlayEvent::RaopMeta {
                        title: t_out,
                        artist: a_out,
                    });
                }
            } else {
                let text = String::from_utf8_lossy(&body);
                if let Some(db) = parse_raop_volume_db(&text) {
                    if let Ok(mut g) = state_lock().lock() {
                        g.volume_db = db;
                    }
                    on_event(AirPlayEvent::RaopVolume(raop_db_to_linear(db)));
                }
                if let Some(prog) = parse_progress(&text) {
                    apply_progress(prog, sdp_info.alac_config.sample_rate);
                }
            }
            let resp = build_rtsp_response(cseq, "");
            let _ = s.write_all(resp.as_bytes());
        } else if first_line.starts_with("FLUSH ") {
            let (next_seq, _rtptime) = parse_rtp_info(&hdrs);
            if let Some(ref ctrl) = rtp_worker {
                if let Ok(mut jb) = ctrl.jitter.lock() {
                    jb.reset(next_seq);
                }
            }
            on_event(AirPlayEvent::RaopFlush);
            let resp = build_rtsp_response(cseq, "");
            let _ = s.write_all(resp.as_bytes());
        } else if first_line.starts_with("TEARDOWN ") {
            stop_rtp_worker(&mut rtp_worker);
            clear_artwork();
            if let Ok(mut g) = state_lock().lock() {
                g.active = false;
                g.jitter_buffered = 0;
            }
            on_event(AirPlayEvent::RaopActive(false));
            on_event(AirPlayEvent::RaopFlush);
            let resp = build_rtsp_response(cseq, "");
            let _ = s.write_all(resp.as_bytes());
            break;
        } else {
            let resp = build_rtsp_response(cseq, "");
            let _ = s.write_all(resp.as_bytes());
        }
    }

    stop_rtp_worker(&mut rtp_worker);
    clear_artwork();
    if let Ok(mut g) = state_lock().lock() {
        g.active = false;
        g.jitter_buffered = 0;
    }
    on_event(AirPlayEvent::RaopActive(false));
}

fn apply_progress(prog: RaopProgress, sample_rate: u32) {
    if let Ok(mut g) = state_lock().lock() {
        g.progress_sec = prog.position_secs(sample_rate);
        g.duration_sec = prog.duration_secs(sample_rate);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(tag: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + payload.len());
        out.extend_from_slice(tag);
        out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        out.extend_from_slice(payload);
        out
    }

    fn hex_to_bytes(hex: &str) -> Vec<u8> {
        hex.as_bytes()
            .chunks_exact(2)
            .map(|c| u8::from_str_radix(std::str::from_utf8(c).unwrap(), 16).unwrap())
            .collect()
    }

    #[test]
    fn parses_rtsp_cseq_sdp_and_volume() {
        assert!(is_rtsp_request("OPTIONS * RTSP/1.0"));
        assert!(!is_rtsp_request("GET /server-info HTTP/1.1"));
        assert_eq!(parse_cseq("OPTIONS * RTSP/1.0\r\ncseq: 7\r\n"), 7);
        assert_eq!(
            parse_sdp_codec("m=audio 0 RTP/AVP 96\r\na=rtpmap:96 L16/44100/2\r\n"),
            "L16/44100/2"
        );
        assert_eq!(parse_raop_volume_db("volume: -12.500\r\n"), Some(-12.5));
        assert_eq!(raop_db_to_linear(-144.0), 0.0);
        assert!(raop_db_to_linear(0.0) > 0.99);
        assert!(raop_db_to_linear(-20.0) < 0.15);
    }

    #[test]
    fn parses_real_iphone_sdp_with_fmtp_aesiv_and_transport() {
        let sdp = "v=0\r\n\
            o=iTunes 3413821438 0 IN IP4 192.168.2.42\r\n\
            s=iTunes\r\n\
            c=IN IP4 192.168.2.16\r\n\
            t=0 0\r\n\
            m=audio 0 RTP/AVP 96\r\n\
            a=rtpmap:96 AppleLossless\r\n\
            a=fmtp:96 352 0 16 40 10 14 2 255 0 0 44100\r\n\
            a=aesiv:AAECAwQFBgcICQoLDA0ODw\r\n";
        let info = parse_sdp_announce(sdp);
        assert!(info.is_alac);
        assert_eq!(info.codec, "AppleLossless");
        assert_eq!(info.alac_config.frame_length, 352);
        assert_eq!(info.alac_config.sample_rate, 44_100);
        assert_eq!(info.alac_config.num_channels, 2);
        assert_eq!(
            info.aes_iv,
            Some([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15])
        );

        let setup_hdr = "SETUP rtsp://192.168.2.16/1 RTSP/1.0\r\nTransport: RTP/AVP/UDP;unicast;interleaved=0-1;mode=record;control_port=6001;timing_port=6002\r\n";
        assert_eq!(parse_transport_client_ports(setup_hdr), (Some(6001), Some(6002)));
    }

    #[test]
    fn end_to_end_encrypted_alac_rtp_payload_to_bit_exact_pcm() {
        // Vrai paquet ALAC stéréo 352 frames (FFmpeg) chiffré en AES-128-CBC RAOP (619 octets = 38 blocs + 11 octets en clair)
        let alac_plain = hex_to_bytes(
            "200010000002c000000b0c00d9fee600d9ff600069ffe20d0c0185fe32014fff2e005ffff00ff82edffe0b7cff82c2be337b1be4682027814258082180009088160809844141d0801c301e28161006000808246051800940a4f092cb0748682b1d9d3f5a934559a6aed25766a8af632757b2260830524a5ea51673d1943c31c041a42635dc1f29fc476e2fc2cf6b3bd5e1fccb1dadbebebf3b437d0b289841b1c35c194c6e6c2a2ec93ca0d25d8a4d5c5074833881cfaeffa2380ff3279c9e71f987e41f887d51e010f1135b4552ace598d121758a4eba11216dd669324134d96edafba5f4bbe20be60f48fb69b8886854ecb3f65fe0b0f3a655a1b4dda32f0c3744a34275cf16693964ef93dc7fca6e80794262f2e4086941307f2b765911d9b09a6c6a0cd44806c315875e5e31c715396decafcf1fcc86d91b7e86af0f1e8d611744e852634f765961008312c72e52ce6a231e2451380279ffe1770fe2ce5e70fb6d7487214200c41e09c1a064120680c1402000a00c0a0a210a0d0c110c110c111434511143c40d0c3483c43443d634e2c60c632960772697e2598e83a8660a6cba2f3fe55ef9473e79f1c7439e82ca6b0d1669b855cb60f17af47ae000f10ef15829074cce2a1a55165e4a4580f30b4937fdbc5f4ccce8d7591dc9ca3650e52986c2ce5c47d1f26816bf974859c98d1822853d0750460cda8880551f37af116f3da9ad73b636b9a64800e5c61246cf3b4ed3b4ecce34e5fd68e39343cd25f141ec7892359d48125de9ec99bde9a3d4bcff2bb859aa8d5466906c1491a4425c084596bf598748b2f8b2f9b3fa32f89f00efe2a4d2625980855e28b8e602602c602ce5d80005c87bd3c0"
        );
        let key: [u8; 16] = *b"0123456789ABCDEF";
        let iv: [u8; 16] = *b"FEDCBA9876543210";
        let aes = Aes128::new(&key);

        let mut encrypted = alac_plain.clone();
        aes.cbc_encrypt_raop(&iv, &mut encrypted);
        assert_ne!(encrypted, alac_plain);

        let mut dec = AlacDecoder::new(AlacConfig::default());
        let pcm = decode_raop_audio_payload(&encrypted, Some((&aes, &iv)), Some(&mut dec))
            .expect("decrypt + ALAC decode ok");
        assert_eq!(pcm.len(), 352 * 2);
        // Vérifie les premiers échantillons exacts (L0=0, R0=3000)
        assert_eq!(pcm[0], 0);
        assert_eq!(pcm[1], 3000);
    }

    #[test]
    fn parses_dmap_mlit_title_artist_album() {
        let mut inner = Vec::new();
        inner.extend_from_slice(&chunk(b"minm", b"Blue Bird"));
        inner.extend_from_slice(&chunk(b"asar", b"Ikimonogakari"));
        inner.extend_from_slice(&chunk(b"asal", b"Anime Hits"));
        let packet = chunk(b"mlit", &inner);

        let (t, a, al) = parse_dmap_metadata(&packet);
        assert_eq!(t.as_deref(), Some("Blue Bird"));
        assert_eq!(a.as_deref(), Some("Ikimonogakari"));
        assert_eq!(al.as_deref(), Some("Anime Hits"));
    }

    #[test]
    fn builds_valid_rtsp_options_response() {
        let resp = build_rtsp_response(3, "Public: ANNOUNCE, SETUP\r\n");
        assert!(resp.starts_with("RTSP/1.0 200 OK\r\nCSeq: 3\r\n"));
        assert!(resp.contains("Server: AirTunes/220.68"));
        assert!(resp.ends_with("\r\n\r\n"));
    }

    #[test]
    fn stores_and_clears_raop_artwork() {
        clear_artwork();
        assert!(!set_artwork("image/webp", b"bad"));
        assert!(!set_artwork("image/png", b""));
        let too_big = vec![0u8; 512 * 1024 + 1];
        assert!(!set_artwork("image/png", &too_big));

        let png = [0x89u8, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        assert!(set_artwork("image/png; charset=binary", &png));
        let got = get_artwork().expect("artwork stored");
        assert_eq!(got.0, "image/png");
        assert_eq!(got.1, png);
        assert!(status_json().contains("\"has_artwork\":true"));

        clear_artwork();
        assert!(get_artwork().is_none());
        assert!(status_json().contains("\"has_artwork\":false"));
    }
}
