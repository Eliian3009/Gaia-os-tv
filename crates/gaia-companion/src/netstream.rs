//! GAIA-TV OS — Module **NetStream** récupéré depuis `NetStream Omni-Studio Pro`.
//!
//! Sous-ensemble **strictement média / streaming / découverte** en Rust pur (`std` uniquement,
//! zéro dépendance supplémentaire, compatible ARMv7 `armeabi-v7a` et budget RAM < 35 Mo) :
//! - Encapsulation RTSP/RTP-over-TCP interleaved (RFC 2326 §10.12)
//! - Dépaqueteur RTP H.264 FU-A & NALU simples (RFC 6184) avec garde mémoire stricte
//! - Conversion Annex-B → MP4 AVCC
//! - Synchronisation des horodatages RTP 90 kHz
//! - Découverte de caméras ONVIF WS-Discovery (`239.255.255.250:3702`, lecture seule)
//!
//! Les anciens modules offensifs, d'extraction d'identifiants ou d'obfuscation de prompts
//! sont volontairement exclus de cette intégration.

use std::collections::HashSet;
use std::io;
use std::net::UdpSocket;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Horloge RTP standard pour H.264 (90 kHz).
pub const RTP_CLOCK_RATE: u32 = 90_000;

/// Limite de réassemblage d'une trame H.264 FU-A (4 Mio) pour éviter toute fuite mémoire.
pub const MAX_H264_FRAME_BYTES: usize = 4 * 1024 * 1024;

/// Adresse multicast WS-Discovery ONVIF.
pub const ONVIF_MULTICAST_ADDR: &str = "239.255.255.250:3702";

static PROBE_SEQ: AtomicU64 = AtomicU64::new(1);

fn has_crlf_or_nul(s: &str) -> bool {
    s.contains('\r') || s.contains('\n') || s.contains('\0')
}

// ============================================================================
// 1. ENCAPSULATION RTSP / RTP-OVER-TCP (RFC 2326 §10.12)
// ============================================================================

/// En-tête d'une trame interleaved RTP/RTCP (`$` + canal + longueur BE16).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InterleavedFrame {
    pub channel: u8,
    pub length: u16,
}

impl InterleavedFrame {
    pub const fn new(channel: u8, length: u16) -> Self {
        Self { channel, length }
    }

    pub const fn to_bytes(self) -> [u8; 4] {
        [
            0x24,
            self.channel,
            (self.length >> 8) as u8,
            (self.length & 0xFF) as u8,
        ]
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 4 || bytes[0] != 0x24 {
            return None;
        }
        Some(Self {
            channel: bytes[1],
            length: u16::from_be_bytes([bytes[2], bytes[3]]),
        })
    }
}

/// Extrait les canaux `(rtp, rtcp)` depuis une réponse RTSP `SETUP`.
pub fn parse_interleaved_channel(setup_response: &str) -> Option<(u8, u8)> {
    for line in setup_response.lines() {
        let lower = line.to_ascii_lowercase();
        if let Some(pos) = lower.find("interleaved=") {
            let rest = &line[pos + "interleaved=".len()..];
            let pair = rest.split(';').next()?.trim();
            let (a, b) = pair.split_once('-')?;
            let ch1 = a.trim().parse::<u8>().ok()?;
            let ch2 = b.trim().parse::<u8>().ok()?;
            return Some((ch1, ch2));
        }
    }
    None
}

/// Construit une requête RTSP `DESCRIBE` (protégée contre l'injection CRLF).
pub fn build_describe_request(url: &str) -> Option<String> {
    let url = url.trim();
    if url.is_empty() || has_crlf_or_nul(url) {
        return None;
    }
    Some(format!(
        "DESCRIBE {url} RTSP/1.0\r\nCSeq: 2\r\nAccept: application/sdp\r\n\r\n"
    ))
}

/// Construit une requête RTSP `SETUP` en transport TCP interleaved (protégée CRLF).
pub fn build_setup_request(url: &str, session_id: Option<&str>) -> Option<String> {
    let url = url.trim();
    if url.is_empty() || has_crlf_or_nul(url) {
        return None;
    }
    let mut req = format!(
        "SETUP {url} RTSP/1.0\r\nCSeq: 3\r\nTransport: RTP/AVP/TCP;unicast;interleaved=0-1\r\n"
    );
    if let Some(sid) = session_id {
        let sid = sid.trim();
        if has_crlf_or_nul(sid) {
            return None;
        }
        if !sid.is_empty() {
            req.push_str(&format!("Session: {sid}\r\n"));
        }
    }
    req.push_str("\r\n");
    Some(req)
}

/// Construit une requête RTSP `PLAY` (protégée contre l'injection CRLF).
pub fn build_play_request(url: &str, session_id: &str) -> Option<String> {
    let url = url.trim();
    let sid = session_id.trim();
    if url.is_empty() || sid.is_empty() || has_crlf_or_nul(url) || has_crlf_or_nul(sid) {
        return None;
    }
    Some(format!(
        "PLAY {url} RTSP/1.0\r\nCSeq: 4\r\nSession: {sid}\r\nRange: npt=0.000-\r\n\r\n"
    ))
}

/// Extrait l'identifiant `Session` d'une réponse RTSP.
pub fn extract_session_id(response: &str) -> Option<String> {
    for line in response.lines() {
        let trimmed = line.trim();
        if trimmed.len() > 8 && trimmed[..8].eq_ignore_ascii_case("session:") {
            let value = trimmed[8..].split(';').next()?.trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

/// Extrait l'URL de contrôle depuis une description SDP (`a=control:...`).
pub fn extract_control_url(sdp: &str, base_url: &str) -> Option<String> {
    let base = base_url.trim().trim_end_matches('/');
    for line in sdp.lines() {
        if let Some(ctrl) = line.trim().strip_prefix("a=control:") {
            let ctrl = ctrl.trim();
            if ctrl.is_empty() || ctrl == "*" {
                return Some(base.to_string());
            }
            if ctrl.starts_with("rtsp://") || ctrl.starts_with("rtsps://") {
                return Some(ctrl.to_string());
            }
            return Some(format!("{base}/{}", ctrl.trim_start_matches('/')));
        }
    }
    None
}

/// Démultiplexe un tampon TCP RTSP en paires `(canal, payload)`.
pub fn demux_interleaved(data: &[u8]) -> Vec<(u8, Vec<u8>)> {
    let mut frames = Vec::new();
    let mut i = 0;

    while i + 4 <= data.len() {
        if data[i] == 0x24 {
            if let Some(frame) = InterleavedFrame::from_bytes(&data[i..]) {
                let start = i + 4;
                let end = start + frame.length as usize;
                if end <= data.len() {
                    frames.push((frame.channel, data[start..end].to_vec()));
                    i = end;
                    continue;
                }
                break;
            }
        }
        i += 1;
    }
    frames
}

// ============================================================================
// 2. DÉPAQUETEUR RTP H.264 (RFC 6184) & CONVERSION MP4 AVCC
// ============================================================================

/// Dépaqueteur RTP H.264 (unités NAL simples 1..=23 et fragments FU-A type 28).
#[derive(Debug, Default)]
pub struct H264RtpDepacketizer {
    assembled_frame: Vec<u8>,
    in_fragment: bool,
}

impl H264RtpDepacketizer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.assembled_frame.clear();
        self.in_fragment = false;
    }

    pub fn push_rtp_payload(&mut self, payload: &[u8]) -> Option<Vec<u8>> {
        if payload.is_empty() {
            return None;
        }

        let nal_indicator = payload[0];
        let nal_type = nal_indicator & 0x1F;

        if nal_type == 28 {
            if payload.len() < 2 {
                return None;
            }
            let fu_header = payload[1];
            let start_bit = (fu_header & 0x80) != 0;
            let end_bit = (fu_header & 0x40) != 0;
            let original_nal_type = fu_header & 0x1F;
            let frag = &payload[2..];

            if start_bit {
                let header = (nal_indicator & 0xE0) | original_nal_type;
                self.assembled_frame.clear();
                self.assembled_frame
                    .extend_from_slice(&[0x00, 0x00, 0x00, 0x01, header]);
                if self.assembled_frame.len() + frag.len() > MAX_H264_FRAME_BYTES {
                    self.reset();
                    return None;
                }
                self.assembled_frame.extend_from_slice(frag);
                self.in_fragment = true;
                if end_bit {
                    self.in_fragment = false;
                    return Some(std::mem::take(&mut self.assembled_frame));
                }
            } else if self.in_fragment {
                if self.assembled_frame.len() + frag.len() > MAX_H264_FRAME_BYTES {
                    self.reset();
                    return None;
                }
                self.assembled_frame.extend_from_slice(frag);
                if end_bit {
                    self.in_fragment = false;
                    return Some(std::mem::take(&mut self.assembled_frame));
                }
            }
            return None;
        }

        if (1..=23).contains(&nal_type) {
            self.reset();
            let mut frame = Vec::with_capacity(4 + payload.len());
            frame.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
            frame.extend_from_slice(payload);
            return Some(frame);
        }

        None
    }
}

/// Convertit une NALU Annex-B vers MP4 AVCC (préfixe longueur BE32).
pub fn annexb_to_avcc(nalu: &[u8]) -> Vec<u8> {
    let payload = if let Some(rest) = nalu.strip_prefix(&[0, 0, 0, 1]) {
        rest
    } else if let Some(rest) = nalu.strip_prefix(&[0, 0, 1]) {
        rest
    } else {
        nalu
    };

    let len = payload.len() as u32;
    let mut avcc = Vec::with_capacity(4 + payload.len());
    avcc.extend_from_slice(&len.to_be_bytes());
    avcc.extend_from_slice(payload);
    avcc
}

// ============================================================================
// 3. SYNCHRONISATION DES HORODATAGES RTP (90 kHz)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RtpTimestamp {
    pub timestamp: u32,
    pub sequence_number: u16,
    pub marker: bool,
}

impl RtpTimestamp {
    pub const fn new(timestamp: u32, sequence_number: u16, marker: bool) -> Self {
        Self {
            timestamp,
            sequence_number,
            marker,
        }
    }

    pub fn to_ms(self) -> f64 {
        (self.timestamp as f64 / RTP_CLOCK_RATE as f64) * 1000.0
    }

    pub const fn delta(self, other: Self) -> i64 {
        self.timestamp as i64 - other.timestamp as i64
    }
}

#[derive(Clone, Debug, Default)]
pub struct RtpSyncManager {
    pub first_timestamp: Option<u32>,
    pub last_timestamp: Option<u32>,
    pub frame_count: u32,
}

impl RtpSyncManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&mut self, ts: RtpTimestamp) {
        if self.first_timestamp.is_none() {
            self.first_timestamp = Some(ts.timestamp);
        }
        self.last_timestamp = Some(ts.timestamp);
        self.frame_count = self.frame_count.saturating_add(1);
    }

    pub fn total_duration_ms(&self) -> f64 {
        match (self.first_timestamp, self.last_timestamp) {
            (Some(first), Some(last)) => {
                let delta = last.wrapping_sub(first) as f64;
                (delta / RTP_CLOCK_RATE as f64) * 1000.0
            }
            _ => 0.0,
        }
    }

    pub fn average_frame_delta_ticks(&self) -> f64 {
        if self.frame_count < 2 {
            return 0.0;
        }
        match (self.first_timestamp, self.last_timestamp) {
            (Some(first), Some(last)) => {
                let delta = last.wrapping_sub(first) as f64;
                delta / (self.frame_count as f64 - 1.0)
            }
            _ => 0.0,
        }
    }
}

// ============================================================================
// 4. DÉCOUVERTE ONVIF WS-DISCOVERY (LECTURE SEULE)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredCamera {
    pub xaddr: String,
    pub ip: String,
    pub source: &'static str,
}

pub fn extract_xaddr_ip(xaddr: &str) -> String {
    let trimmed = xaddr.trim();
    let without_scheme = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
        .unwrap_or(trimmed);
    let authority = without_scheme.split('/').next().unwrap_or("");
    if let Some(rest) = authority.strip_prefix('[') {
        rest.split(']').next().unwrap_or("").to_string()
    } else {
        authority.split(':').next().unwrap_or("").to_string()
    }
}

pub fn extract_xaddr_from_soap(xml: &str) -> Option<String> {
    let marker = "XAddrs>";
    let start = xml.find(marker)? + marker.len();
    let tail = &xml[start..];
    let end = tail.find('<')?;
    let first = tail[..end].split_whitespace().next()?.trim();
    if first.starts_with("http://") || first.starts_with("https://") {
        Some(first.to_string())
    } else {
        None
    }
}

fn generate_probe_message_id() -> String {
    let seq = PROBE_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!(
        "urn:uuid:gaiatv-ns-{:016x}-{:08x}-{:08x}",
        (nanos as u64),
        std::process::id(),
        seq as u32
    )
}

pub fn discover_onvif_cameras(timeout_secs: u64) -> io::Result<Vec<DiscoveredCamera>> {
    let timeout = Duration::from_secs(timeout_secs.clamp(1, 5));
    let msg_id = generate_probe_message_id();
    let soap_probe = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<e:Envelope xmlns:e="http://www.w3.org/2003/05/soap-envelope"
            xmlns:w="http://schemas.xmlsoap.org/ws/2004/08/addressing"
            xmlns:d="http://schemas.xmlsoap.org/ws/2005/04/discovery"
            xmlns:dn="http://www.onvif.org/ver10/network/wsdl">
    <e:Header>
        <w:MessageID>{msg_id}</w:MessageID>
        <w:To e:mustUnderstand="true">urn:schemas-xmlsoap-org:ws:2005:04:discovery</w:To>
        <w:Action a:mustUnderstand="true" xmlns:a="http://www.w3.org/2005/08/addressing">http://schemas.xmlsoap.org/ws/2005/04/discovery/Probe</w:Action>
    </e:Header>
    <e:Body>
        <d:Probe>
            <d:Types>dn:NetworkVideoTransmitter</d:Types>
        </d:Probe>
    </e:Body>
</e:Envelope>"#
    );

    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.set_read_timeout(Some(timeout))?;
    socket.send_to(soap_probe.as_bytes(), ONVIF_MULTICAST_ADDR)?;

    let mut seen = HashSet::new();
    let mut cameras = Vec::new();
    let mut buf = [0u8; 8192];

    while let Ok((len, src_addr)) = socket.recv_from(&mut buf) {
        let xml_resp = String::from_utf8_lossy(&buf[..len]);
        if let Some(xaddr) = extract_xaddr_from_soap(&xml_resp) {
            if seen.insert(xaddr.clone()) {
                let parsed_ip = extract_xaddr_ip(&xaddr);
                let ip = if parsed_ip.is_empty() {
                    src_addr.ip().to_string()
                } else {
                    parsed_ip
                };
                cameras.push(DiscoveredCamera {
                    xaddr,
                    ip,
                    source: "onvif-ws-discovery",
                });
            }
        }
    }

    Ok(cameras)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interleaved_roundtrip_and_demux() {
        let hdr = InterleavedFrame::new(0, 4);
        let raw = hdr.to_bytes();
        assert_eq!(raw, [0x24, 0, 0, 4]);
        assert_eq!(InterleavedFrame::from_bytes(&raw), Some(hdr));

        let mut buf = raw.to_vec();
        buf.extend_from_slice(&[0xAA, 0xBB, 0xCC, 0xDD]);
        buf.extend_from_slice(&[0x24, 1, 0, 10]);
        let frames = demux_interleaved(&buf);
        assert_eq!(frames, vec![(0, vec![0xAA, 0xBB, 0xCC, 0xDD])]);
    }

    #[test]
    fn rtsp_headers_and_crlf_guard() {
        assert_eq!(
            parse_interleaved_channel("Transport: RTP/AVP/TCP;unicast;interleaved=0-1\r\n"),
            Some((0, 1))
        );
        assert_eq!(
            extract_session_id("Session: 12345678;timeout=60\r\n"),
            Some("12345678".to_string())
        );
        assert_eq!(
            extract_control_url("a=control:trackID=1\r\n", "rtsp://10.0.0.5/live/"),
            Some("rtsp://10.0.0.5/live/trackID=1".to_string())
        );
        assert!(build_setup_request("rtsp://10.0.0.5/live", None)
            .unwrap()
            .contains("interleaved=0-1"));
        assert!(build_describe_request("rtsp://evil\r\nInject: 1").is_none());
        assert!(build_play_request("rtsp://10.0.0.5/live", "abc\nX: 1").is_none());
    }

    #[test]
    fn h264_depacketizer_single_and_fua() {
        let mut dep = H264RtpDepacketizer::new();
        let single = dep.push_rtp_payload(&[0x65, 0x88, 0x84]).unwrap();
        assert_eq!(single, vec![0x00, 0x00, 0x00, 0x01, 0x65, 0x88, 0x84]);
        assert!(dep.push_rtp_payload(&[0x7C, 0x45, 0x99]).is_none());
        assert!(dep.push_rtp_payload(&[0x7C, 0x85, 0x11, 0x22]).is_none());
        let reassembled = dep.push_rtp_payload(&[0x7C, 0x45, 0x33]).unwrap();
        assert_eq!(
            reassembled,
            vec![0x00, 0x00, 0x00, 0x01, 0x65, 0x11, 0x22, 0x33]
        );
    }

    #[test]
    fn annexb_to_avcc_strips_start_code() {
        assert_eq!(
            annexb_to_avcc(&[0, 0, 0, 1, 0x67, 0x42]),
            vec![0, 0, 0, 2, 0x67, 0x42]
        );
        assert_eq!(annexb_to_avcc(&[0, 0, 1, 0x68]), vec![0, 0, 0, 1, 0x68]);
    }

    #[test]
    fn rtp_sync_handles_90khz_duration() {
        let mut sync = RtpSyncManager::new();
        sync.record(RtpTimestamp::new(90_000, 1, false));
        sync.record(RtpTimestamp::new(180_000, 2, true));
        assert!((sync.total_duration_ms() - 1000.0).abs() < 0.001);
        assert!((sync.average_frame_delta_ticks() - 90_000.0).abs() < 0.001);
    }

    #[test]
    fn soap_xaddr_and_ip_extraction() {
        let xml = r#"<d:ProbeMatch><d:XAddrs>http://192.168.1.42:8080/onvif/device_service http://backup/onvif</d:XAddrs></d:ProbeMatch>"#;
        let xaddr = extract_xaddr_from_soap(xml).unwrap();
        assert_eq!(xaddr, "http://192.168.1.42:8080/onvif/device_service");
        assert_eq!(extract_xaddr_ip(&xaddr), "192.168.1.42");
    }
}
