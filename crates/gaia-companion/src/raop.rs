//! GAIA-TV OS — Serveur RTSP/RTP RAOP (`_raop._tcp`, Audio AirPlay PCM 16-bit + DMAP)
//! 100% std Rust, sans dépendance externe.

#![allow(dead_code)]

use crate::airplay::AirPlayEvent;
use std::io::{Read, Write};
use std::net::{TcpStream, UdpSocket};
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
    pub volume_db: f32,
    pub server_audio_port: u16,
    pub rtp_packets: u64,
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
            volume_db: 0.0,
            server_audio_port: 0,
            rtp_packets: 0,
            has_artwork: false,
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
        ("image/png", bytes.to_vec())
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
    format!(
        "{{\"active\":{},\"codec\":\"{}\",\"audio_port\":{},\"rtp_packets\":{},\"volume_db\":{:.1},\"title\":\"{}\",\"artist\":\"{}\",\"album\":\"{}\",\"has_artwork\":{}}}",
        st.active,
        esc_json(&st.codec),
        st.server_audio_port,
        st.rtp_packets,
        st.volume_db,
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

fn stop_rtp_worker(slot: &mut Option<(Arc<AtomicBool>, std::thread::JoinHandle<()>)>) {
    if let Some((flag, handle)) = slot.take() {
        flag.store(false, Ordering::Release);
        let _ = handle.join();
    }
}

pub fn handle_rtsp_session<F>(s: &mut TcpStream, initial_buf: &[u8], on_event: Arc<F>)
where
    F: Fn(AirPlayEvent) + Send + Sync + 'static,
{
    let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
    let mut carry = initial_buf.to_vec();
    let mut rtp_worker: Option<(Arc<AtomicBool>, std::thread::JoinHandle<()>)> = None;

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
            let codec = parse_sdp_codec(&sdp);
            if let Ok(mut g) = state_lock().lock() {
                g.codec = codec;
            }
            let resp = build_rtsp_response(cseq, "");
            let _ = s.write_all(resp.as_bytes());
        } else if first_line.starts_with("SETUP ") {
            stop_rtp_worker(&mut rtp_worker);
            let extra = if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
                let port = sock.local_addr().map(|a| a.port()).unwrap_or(0);
                let _ = sock.set_read_timeout(Some(Duration::from_millis(250)));
                let flag = Arc::new(AtomicBool::new(true));
                let flag_worker = flag.clone();
                let ev_cb = on_event.clone();
                if let Ok(mut g) = state_lock().lock() {
                    g.server_audio_port = port;
                    g.rtp_packets = 0;
                }
                if let Ok(handle) = std::thread::Builder::new()
                    .name("gaia-raop-rtp".into())
                    .stack_size(128 * 1024)
                    .spawn(move || {
                        let mut pkt = [0u8; 4096];
                        while flag_worker.load(Ordering::Acquire) {
                            if let Ok((len, _)) = sock.recv_from(&mut pkt) {
                                if len > 12 && (pkt[1] & 0x7F) == 96 {
                                    if let Ok(mut g) = state_lock().lock() {
                                        g.rtp_packets = g.rtp_packets.saturating_add(1);
                                    }
                                    ev_cb(AirPlayEvent::RaopPcm(pkt[12..len].to_vec()));
                                }
                            }
                        }
                    })
                {
                    rtp_worker = Some((flag, handle));
                }
                format!(
                    "Transport: RTP/AVP/UDP;unicast;mode=record;server_port={};control_port={};timing_port={}\r\nSession: 1\r\nAudio-Jack-Status: connected; type=analog\r\n",
                    port, port, port
                )
            } else {
                "Session: 1\r\n".to_string()
            };
            let resp = build_rtsp_response(cseq, &extra);
            let _ = s.write_all(resp.as_bytes());
        } else if first_line.starts_with("RECORD ") {
            if let Ok(mut g) = state_lock().lock() {
                g.active = true;
            }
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
            }
            let resp = build_rtsp_response(cseq, "");
            let _ = s.write_all(resp.as_bytes());
        } else if first_line.starts_with("FLUSH ") {
            on_event(AirPlayEvent::RaopFlush);
            let resp = build_rtsp_response(cseq, "");
            let _ = s.write_all(resp.as_bytes());
        } else if first_line.starts_with("TEARDOWN ") {
            stop_rtp_worker(&mut rtp_worker);
            clear_artwork();
            if let Ok(mut g) = state_lock().lock() {
                g.active = false;
            }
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
