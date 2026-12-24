//! GAIA-TV OS — Module **NetStream Auto** : scan des réseaux locaux privés accessibles,
//! découverte automatique des flux vidéo (ONVIF + RTSP) et réception RTSP/RTP-over-TCP.
//!
//! 100 % Rust pur (`std` uniquement, zéro dépendance supplémentaire, compatible ARMv7 `armeabi-v7a`).
//! - **Sécurité réseau** : scan strictement limité aux plages privées locales (RFC 1918),
//!   sans contournement d'authentification ni brute-force (`401` => `AuthRequired`).
//! - **Sécurité mémoire** : délais d'attente courts, concurrence bornée, tampon TCP plafonné.
//! - **Sécurité logs** : aucune fuite d'identifiants `user:pass@` dans les URLs RTSP.

use crate::netstream::{
    build_describe_request, build_play_request, build_setup_request, discover_onvif_cameras,
    extract_control_url, extract_session_id, parse_interleaved_channel, DiscoveredCamera,
    H264RtpDepacketizer, InterleavedFrame, RtpSyncManager, RtpTimestamp,
};
use std::collections::{BTreeSet, HashSet};
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// Ports vidéo / streaming / média vérifiés lors du scan LAN.
pub const DEFAULT_MEDIA_PORTS: &[u16] = &[554, 8554, 322, 80, 8000, 8080, 8081, 8096, 1935, 32400];

/// Chemins RTSP courants testés après ouverture d'un port RTSP (aucun mot de passe deviné).
pub const DEFAULT_RTSP_PROBE_PATHS: &[&str] = &["/", "/stream1", "/live", "/h264"];

pub const MAX_RTSP_HEADER_BYTES: usize = 64 * 1024;
pub const MAX_RECV_BUFFER_BYTES: usize = 512 * 1024;

#[cfg(target_os = "android")]
const MAX_SCAN_THREADS: usize = 12;
#[cfg(not(target_os = "android"))]
const MAX_SCAN_THREADS: usize = 24;

pub const fn is_private_ipv4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    o[0] == 10 || (o[0] == 172 && o[1] >= 16 && o[1] <= 31) || (o[0] == 192 && o[1] == 168)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Subnet24 {
    pub octets: [u8; 3],
}

impl Subnet24 {
    pub const fn from_ipv4(ip: Ipv4Addr) -> Option<Self> {
        if !is_private_ipv4(ip) {
            return None;
        }
        let o = ip.octets();
        Some(Self {
            octets: [o[0], o[1], o[2]],
        })
    }

    pub fn cidr(&self) -> String {
        format!("{}.{}.{}.0/24", self.octets[0], self.octets[1], self.octets[2])
    }

    pub fn host(&self, last_octet: u8) -> Ipv4Addr {
        Ipv4Addr::new(self.octets[0], self.octets[1], self.octets[2], last_octet)
    }
}

pub fn parse_private_ipv4s_from_text(text: &str) -> Vec<Ipv4Addr> {
    let mut out = BTreeSet::new();
    for raw_token in text.split(|c: char| !(c.is_ascii_digit() || c == '.')) {
        if raw_token.len() < 7 || raw_token.len() > 15 {
            continue;
        }
        if let Ok(ip) = raw_token.parse::<Ipv4Addr>() {
            let last = ip.octets()[3];
            if is_private_ipv4(ip) && last > 0 && last < 255 {
                out.insert(ip);
            }
        }
    }
    out.into_iter().collect()
}

pub fn detect_local_private_ipv4s() -> Vec<Ipv4Addr> {
    let mut ips = BTreeSet::new();

    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("192.0.2.1:80").is_ok() {
            if let Ok(SocketAddr::V4(addr)) = sock.local_addr() {
                if is_private_ipv4(*addr.ip()) {
                    ips.insert(*addr.ip());
                }
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(out) = Command::new("ipconfig").output() {
            let txt = String::from_utf8_lossy(&out.stdout);
            for line in txt.lines() {
                if line.contains("IPv4") || line.contains("Adresse IPv4") {
                    for ip in parse_private_ipv4s_from_text(line) {
                        ips.insert(ip);
                    }
                }
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(out) = Command::new("ip").args(["-4", "-o", "addr", "show"]).output() {
            let txt = String::from_utf8_lossy(&out.stdout);
            for line in txt.lines() {
                if let Some(after_inet) = line.split("inet ").nth(1) {
                    let ip_part = after_inet.split('/').next().unwrap_or("");
                    if let Ok(ip) = ip_part.trim().parse::<Ipv4Addr>() {
                        if is_private_ipv4(ip) {
                            ips.insert(ip);
                        }
                    }
                }
            }
        }
    }

    ips.into_iter().collect()
}

pub fn detect_accessible_subnets() -> Vec<Subnet24> {
    let mut set = BTreeSet::new();
    for ip in detect_local_private_ipv4s() {
        if let Some(sub) = Subnet24::from_ipv4(ip) {
            set.insert(sub);
        }
    }
    set.into_iter().collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaServiceKind {
    Rtsp,
    Rtsps,
    Rtmp,
    OnvifOrHttp,
    MediaServer,
    Other,
}

impl MediaServiceKind {
    pub const fn from_port(port: u16) -> Self {
        match port {
            554 | 8554 => Self::Rtsp,
            322 => Self::Rtsps,
            1935 => Self::Rtmp,
            80 | 8000 | 8080 | 8081 => Self::OnvifOrHttp,
            8096 | 32400 => Self::MediaServer,
            _ => Self::Other,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Rtsp => "rtsp",
            Self::Rtsps => "rtsps",
            Self::Rtmp => "rtmp",
            Self::OnvifOrHttp => "http/onvif",
            Self::MediaServer => "media-server",
            Self::Other => "tcp",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenMediaPort {
    pub port: u16,
    pub kind: MediaServiceKind,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredHost {
    pub ip: Ipv4Addr,
    pub open_ports: Vec<OpenMediaPort>,
}

impl DiscoveredHost {
    pub fn candidate_rtsp_urls(&self) -> Vec<String> {
        let mut urls = Vec::new();
        for p in &self.open_ports {
            if matches!(p.kind, MediaServiceKind::Rtsp) {
                for path in DEFAULT_RTSP_PROBE_PATHS {
                    urls.push(format!("rtsp://{}:{}{}", self.ip, p.port, path));
                }
            }
        }
        urls
    }
}

pub fn scan_local_subnet(
    subnet: Subnet24,
    ports: &[u16],
    timeout_ms: u64,
) -> Vec<DiscoveredHost> {
    let ports: Vec<u16> = if ports.is_empty() {
        DEFAULT_MEDIA_PORTS.to_vec()
    } else {
        ports.iter().copied().filter(|&p| p > 0).collect()
    };
    let timeout = Duration::from_millis(timeout_ms.clamp(50, 400));
    let hosts: Vec<Ipv4Addr> = (1u8..=254u8).map(|h| subnet.host(h)).collect();

    let chunk_size = hosts.len().div_ceil(MAX_SCAN_THREADS);
    let results = Arc::new(Mutex::new(Vec::<DiscoveredHost>::new()));
    let mut handles = Vec::new();

    for chunk in hosts.chunks(chunk_size.max(1)) {
        let chunk_ips = chunk.to_vec();
        let ports_ref = ports.clone();
        let res_ref = Arc::clone(&results);
        handles.push(thread::spawn(move || {
            let mut local_found = Vec::new();
            for ip in chunk_ips {
                let mut open_ports = Vec::new();
                for &port in &ports_ref {
                    let addr = SocketAddr::new(IpAddr::V4(ip), port);
                    let start = Instant::now();
                    if TcpStream::connect_timeout(&addr, timeout).is_ok() {
                        open_ports.push(OpenMediaPort {
                            port,
                            kind: MediaServiceKind::from_port(port),
                            latency_ms: start.elapsed().as_millis() as u64,
                        });
                    }
                }
                if !open_ports.is_empty() {
                    local_found.push(DiscoveredHost { ip, open_ports });
                }
            }
            if !local_found.is_empty() {
                if let Ok(mut guard) = res_ref.lock() {
                    guard.extend(local_found);
                }
            }
        }));
    }

    for h in handles {
        let _ = h.join();
    }

    let mut final_hosts = match Arc::try_unwrap(results) {
        Ok(m) => m.into_inner().unwrap_or_default(),
        Err(arc) => arc.lock().map(|g| g.clone()).unwrap_or_default(),
    };
    final_hosts.sort_by_key(|h| h.ip.octets());
    final_hosts
}

pub fn scan_all_accessible_networks(
    ports: &[u16],
    timeout_ms: u64,
    max_subnets: usize,
) -> (Vec<Subnet24>, Vec<DiscoveredHost>) {
    let mut subnets = detect_accessible_subnets();
    subnets.truncate(max_subnets.clamp(1, 8));

    let mut seen_ips = HashSet::new();
    let mut hosts = Vec::new();
    for &sub in &subnets {
        for host in scan_local_subnet(sub, ports, timeout_ms) {
            if seen_ips.insert(host.ip) {
                hosts.push(host);
            }
        }
    }
    hosts.sort_by_key(|h| h.ip.octets());
    (subnets, hosts)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtpHeader {
    pub version: u8,
    pub marker: bool,
    pub payload_type: u8,
    pub sequence_number: u16,
    pub timestamp: u32,
    pub ssrc: u32,
}

pub fn parse_rtp_packet(packet: &[u8]) -> Option<(RtpHeader, &[u8])> {
    if packet.len() < 12 {
        return None;
    }
    let version = (packet[0] >> 6) & 0x03;
    if version != 2 {
        return None;
    }
    let padding = (packet[0] & 0x20) != 0;
    let extension = (packet[0] & 0x10) != 0;
    let csrc_count = (packet[0] & 0x0F) as usize;
    let marker = (packet[1] & 0x80) != 0;
    let payload_type = packet[1] & 0x7F;
    let sequence_number = u16::from_be_bytes([packet[2], packet[3]]);
    let timestamp = u32::from_be_bytes([packet[4], packet[5], packet[6], packet[7]]);
    let ssrc = u32::from_be_bytes([packet[8], packet[9], packet[10], packet[11]]);

    let mut offset = 12 + csrc_count * 4;
    if packet.len() < offset {
        return None;
    }
    if extension {
        if packet.len() < offset + 4 {
            return None;
        }
        let ext_words = u16::from_be_bytes([packet[offset + 2], packet[offset + 3]]) as usize;
        offset += 4 + ext_words * 4;
        if packet.len() < offset {
            return None;
        }
    }
    let mut end = packet.len();
    if padding {
        let pad_len = *packet.last()? as usize;
        if pad_len == 0 || end - offset < pad_len {
            return None;
        }
        end -= pad_len;
    }

    Some((
        RtpHeader {
            version,
            marker,
            payload_type,
            sequence_number,
            timestamp,
            ssrc,
        },
        &packet[offset..end],
    ))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamError {
    InvalidUrl(String),
    Io(String),
    Protocol(String),
    AuthRequired(String),
}

impl std::fmt::Display for StreamError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidUrl(m) => write!(f, "URL invalide: {m}"),
            Self::Io(m) => write!(f, "Erreur réseau: {m}"),
            Self::Protocol(m) => write!(f, "Erreur protocole RTSP: {m}"),
            Self::AuthRequired(m) => write!(f, "Authentification requise: {m}"),
        }
    }
}

impl std::error::Error for StreamError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedRtspUrl {
    pub host: String,
    pub port: u16,
    pub path: String,
    pub safe_url: String,
    pub is_tls: bool,
}

pub fn parse_rtsp_url(raw_url: &str) -> Result<ParsedRtspUrl, StreamError> {
    let url = raw_url.trim();
    if url.is_empty() || url.contains('\r') || url.contains('\n') || url.contains('\0') {
        return Err(StreamError::InvalidUrl("caractère interdit ou URL vide".into()));
    }
    let (is_tls, rest) = if let Some(r) = url.strip_prefix("rtsp://") {
        (false, r)
    } else if let Some(r) = url.strip_prefix("rtsps://") {
        (true, r)
    } else {
        return Err(StreamError::InvalidUrl("schéma rtsp:// ou rtsps:// requis".into()));
    };

    let (authority, path_part) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let host_port = authority
        .rsplit_once('@')
        .map(|(_, hp)| hp)
        .unwrap_or(authority)
        .trim();
    if host_port.is_empty() {
        return Err(StreamError::InvalidUrl("hôte manquant".into()));
    }

    let default_port = if is_tls { 322 } else { 554 };
    let (host, port) = if let Some(hrest) = host_port.strip_prefix('[') {
        let (addr, tail) = hrest
            .split_once(']')
            .ok_or_else(|| StreamError::InvalidUrl("IPv6 invalide".into()))?;
        let port = if let Some(p) = tail.strip_prefix(':') {
            p.parse::<u16>()
                .map_err(|_| StreamError::InvalidUrl("port invalide".into()))?
        } else {
            default_port
        };
        (addr.to_string(), port)
    } else if let Some((h, p)) = host_port.rsplit_once(':') {
        let port = p
            .parse::<u16>()
            .map_err(|_| StreamError::InvalidUrl("port invalide".into()))?;
        (h.to_string(), port)
    } else {
        (host_port.to_string(), default_port)
    };
    if host.is_empty() || port == 0 {
        return Err(StreamError::InvalidUrl("hôte ou port invalide".into()));
    }
    let scheme = if is_tls { "rtsps" } else { "rtsp" };
    let safe_url = format!("{scheme}://{host}:{port}{path_part}");
    Ok(ParsedRtspUrl {
        host,
        port,
        path: path_part.to_string(),
        safe_url,
        is_tls,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedRtspStream {
    pub url: String,
    pub status_code: u16,
    pub status_line: String,
    pub auth_required: bool,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, Default)]
pub struct StreamReceiveStats {
    pub url: String,
    pub control_url: String,
    pub session_id: String,
    pub rtp_channel: u8,
    pub packets_received: u64,
    pub nalus_received: u64,
    pub bytes_received: u64,
    pub duration_ms: f64,
}

fn parse_rtsp_status_code(header: &str) -> u16 {
    header
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|c| c.parse::<u16>().ok())
        .unwrap_or(0)
}

fn read_rtsp_response(stream: &mut TcpStream, carry: &mut Vec<u8>) -> Result<(String, String), StreamError> {
    let mut tmp = [0u8; 2048];
    let header_end = loop {
        if let Some(pos) = carry.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
        if carry.len() >= MAX_RTSP_HEADER_BYTES {
            return Err(StreamError::Protocol("en-tête RTSP trop volumineux".into()));
        }
        let n = stream
            .read(&mut tmp)
            .map_err(|e| StreamError::Io(e.to_string()))?;
        if n == 0 {
            return Err(StreamError::Protocol("connexion fermée par le serveur".into()));
        }
        carry.extend_from_slice(&tmp[..n]);
    };

    let header_bytes = carry.drain(..header_end).collect::<Vec<u8>>();
    let header = String::from_utf8_lossy(&header_bytes).into_owned();

    let content_length = header
        .lines()
        .find_map(|l| {
            let t = l.trim();
            if t.len() > 15 && t[..15].eq_ignore_ascii_case("content-length:") {
                t[15..].trim().parse::<usize>().ok()
            } else {
                None
            }
        })
        .unwrap_or(0)
        .min(MAX_RTSP_HEADER_BYTES);

    while carry.len() < content_length {
        let n = stream
            .read(&mut tmp)
            .map_err(|e| StreamError::Io(e.to_string()))?;
        if n == 0 {
            break;
        }
        carry.extend_from_slice(&tmp[..n]);
    }
    let body_len = content_length.min(carry.len());
    let body_bytes = carry.drain(..body_len).collect::<Vec<u8>>();
    let body = String::from_utf8_lossy(&body_bytes).into_owned();

    Ok((header, body))
}

fn connect_with_timeout(host: &str, port: u16, timeout: Duration) -> Result<TcpStream, StreamError> {
    let addrs: Vec<SocketAddr> = (host, port)
        .to_socket_addrs()
        .map_err(|e| StreamError::Io(e.to_string()))?
        .collect();
    if addrs.is_empty() {
        return Err(StreamError::Io("aucune adresse résolue".into()));
    }
    let mut last_err = String::from("connexion impossible");
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, timeout) {
            Ok(stream) => return Ok(stream),
            Err(e) => last_err = e.to_string(),
        }
    }
    Err(StreamError::Io(last_err))
}

pub fn probe_rtsp_stream(raw_url: &str, timeout_ms: u64) -> Result<VerifiedRtspStream, StreamError> {
    let parsed = parse_rtsp_url(raw_url)?;
    if parsed.is_tls {
        return Err(StreamError::Protocol("rtsps:// TLS non pris en charge par le client TCP brut".into()));
    }
    let timeout = Duration::from_millis(timeout_ms.clamp(100, 1500));
    let start = Instant::now();
    let mut stream = connect_with_timeout(&parsed.host, parsed.port, timeout)?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    let req = format!("OPTIONS {} RTSP/1.0\r\nCSeq: 1\r\n\r\n", parsed.safe_url);
    stream
        .write_all(req.as_bytes())
        .map_err(|e| StreamError::Io(e.to_string()))?;
    let mut carry = Vec::new();
    let (header, _) = read_rtsp_response(&mut stream, &mut carry)?;
    let status_code = parse_rtsp_status_code(&header);
    let status_line = header.lines().next().unwrap_or("").trim().to_string();
    Ok(VerifiedRtspStream {
        url: parsed.safe_url,
        status_code,
        status_line,
        auth_required: status_code == 401,
        latency_ms: start.elapsed().as_millis() as u64,
    })
}

pub struct RtspStreamReceiver {
    stream: TcpStream,
    carry: Vec<u8>,
    pub stats: StreamReceiveStats,
}

impl RtspStreamReceiver {
    pub fn connect_and_play(raw_url: &str, timeout_ms: u64) -> Result<Self, StreamError> {
        let parsed = parse_rtsp_url(raw_url)?;
        if parsed.is_tls {
            return Err(StreamError::Protocol(
                "rtsps:// nécessite une couche TLS externe".into(),
            ));
        }
        let timeout = Duration::from_millis(timeout_ms.clamp(250, 5000));
        let mut stream = connect_with_timeout(&parsed.host, parsed.port, timeout)?;
        let _ = stream.set_read_timeout(Some(timeout));
        let _ = stream.set_write_timeout(Some(timeout));

        let mut carry = Vec::new();

        let describe = build_describe_request(&parsed.safe_url)
            .ok_or_else(|| StreamError::InvalidUrl("DESCRIBE invalide".into()))?;
        stream
            .write_all(describe.as_bytes())
            .map_err(|e| StreamError::Io(e.to_string()))?;
        let (desc_hdr, sdp) = read_rtsp_response(&mut stream, &mut carry)?;
        let desc_code = parse_rtsp_status_code(&desc_hdr);
        if desc_code == 401 {
            return Err(StreamError::AuthRequired(parsed.safe_url));
        }
        if !(200..300).contains(&desc_code) {
            return Err(StreamError::Protocol(format!("DESCRIBE HTTP/RTSP {desc_code}")));
        }
        let control_url = extract_control_url(&sdp, &parsed.safe_url)
            .unwrap_or_else(|| parsed.safe_url.clone());

        let setup = build_setup_request(&control_url, None)
            .ok_or_else(|| StreamError::InvalidUrl("SETUP invalide".into()))?;
        stream
            .write_all(setup.as_bytes())
            .map_err(|e| StreamError::Io(e.to_string()))?;
        let (setup_hdr, _) = read_rtsp_response(&mut stream, &mut carry)?;
        let setup_code = parse_rtsp_status_code(&setup_hdr);
        if setup_code == 401 {
            return Err(StreamError::AuthRequired(control_url));
        }
        if !(200..300).contains(&setup_code) {
            return Err(StreamError::Protocol(format!("SETUP {setup_code}")));
        }
        let session_id = extract_session_id(&setup_hdr)
            .ok_or_else(|| StreamError::Protocol("Session manquante dans SETUP".into()))?;
        let (rtp_channel, _) = parse_interleaved_channel(&setup_hdr).unwrap_or((0, 1));

        let play = build_play_request(&parsed.safe_url, &session_id)
            .ok_or_else(|| StreamError::InvalidUrl("PLAY invalide".into()))?;
        stream
            .write_all(play.as_bytes())
            .map_err(|e| StreamError::Io(e.to_string()))?;
        let (play_hdr, _) = read_rtsp_response(&mut stream, &mut carry)?;
        let play_code = parse_rtsp_status_code(&play_hdr);
        if !(200..300).contains(&play_code) {
            return Err(StreamError::Protocol(format!("PLAY {play_code}")));
        }

        Ok(Self {
            stream,
            carry,
            stats: StreamReceiveStats {
                url: parsed.safe_url,
                control_url,
                session_id,
                rtp_channel,
                ..StreamReceiveStats::default()
            },
        })
    }

    pub fn receive_h264<F>(
        &mut self,
        max_nalus: usize,
        max_duration: Duration,
        mut on_nalu: F,
    ) -> Result<StreamReceiveStats, StreamError>
    where
        F: FnMut(&[u8], RtpTimestamp),
    {
        let start = Instant::now();
        let mut depack = H264RtpDepacketizer::new();
        let mut sync = RtpSyncManager::new();
        let mut tmp = [0u8; 4096];

        while self.stats.nalus_received < max_nalus as u64 && start.elapsed() < max_duration {
            let mut progressed = false;
            while self.carry.len() >= 4 {
                if self.carry[0] != 0x24 {
                    self.carry.remove(0);
                    progressed = true;
                    continue;
                }
                let Some(frame) = InterleavedFrame::from_bytes(&self.carry[..4]) else {
                    break;
                };
                let total_len = 4 + frame.length as usize;
                if self.carry.len() < total_len {
                    break;
                }
                let payload: Vec<u8> = self.carry.drain(..total_len).skip(4).collect();
                progressed = true;

                if frame.channel == self.stats.rtp_channel {
                    if let Some((hdr, rtp_payload)) = parse_rtp_packet(&payload) {
                        self.stats.packets_received += 1;
                        self.stats.bytes_received += rtp_payload.len() as u64;
                        let ts = RtpTimestamp::new(hdr.timestamp, hdr.sequence_number, hdr.marker);
                        sync.record(ts);
                        if let Some(nalu) = depack.push_rtp_payload(rtp_payload) {
                            self.stats.nalus_received += 1;
                            on_nalu(&nalu, ts);
                            if self.stats.nalus_received >= max_nalus as u64 {
                                break;
                            }
                        }
                    }
                }
            }

            if self.stats.nalus_received >= max_nalus as u64 || start.elapsed() >= max_duration {
                break;
            }

            if self.carry.len() > MAX_RECV_BUFFER_BYTES {
                self.carry.clear();
            }

            match self.stream.read(&mut tmp) {
                Ok(0) => break,
                Ok(n) => self.carry.extend_from_slice(&tmp[..n]),
                Err(e)
                    if e.kind() == io::ErrorKind::WouldBlock
                        || e.kind() == io::ErrorKind::TimedOut =>
                {
                    if !progressed {
                        break;
                    }
                }
                Err(e) => return Err(StreamError::Io(e.to_string())),
            }
        }

        self.stats.duration_ms = sync.total_duration_ms();
        Ok(self.stats.clone())
    }

    pub fn teardown(&mut self) {
        let req = format!(
            "TEARDOWN {} RTSP/1.0\r\nCSeq: 5\r\nSession: {}\r\n\r\n",
            self.stats.url, self.stats.session_id
        );
        let _ = self.stream.write_all(req.as_bytes());
    }
}

impl Drop for RtspStreamReceiver {
    fn drop(&mut self) {
        self.teardown();
    }
}

#[derive(Debug, Clone, Default)]
pub struct AutoDiscoveryReport {
    pub subnets: Vec<String>,
    pub hosts: Vec<DiscoveredHost>,
    pub onvif_cameras: Vec<DiscoveredCamera>,
    pub verified_rtsp_streams: Vec<VerifiedRtspStream>,
    pub elapsed_ms: u64,
}

pub fn auto_discover_streams(timeout_secs: u64, max_subnets: usize) -> AutoDiscoveryReport {
    let start = Instant::now();
    let onvif_cameras = discover_onvif_cameras(timeout_secs).unwrap_or_default();
    let (subnets, hosts) = scan_all_accessible_networks(DEFAULT_MEDIA_PORTS, 150, max_subnets);

    let mut verified_rtsp_streams = Vec::new();
    for host in &hosts {
        for url in host.candidate_rtsp_urls() {
            if let Ok(res) = probe_rtsp_stream(&url, 350) {
                let is_ok = res.status_code == 200;
                verified_rtsp_streams.push(res);
                if is_ok {
                    break;
                }
            }
        }
    }

    AutoDiscoveryReport {
        subnets: subnets.iter().map(Subnet24::cidr).collect(),
        hosts,
        onvif_cameras,
        verified_rtsp_streams,
        elapsed_ms: start.elapsed().as_millis() as u64,
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// Sérialise un `AutoDiscoveryReport` en JSON compact (zéro dépendance `serde`).
pub fn report_to_json(report: &AutoDiscoveryReport) -> String {
    let subnets = report
        .subnets
        .iter()
        .map(|s| format!("\"{}\"", json_escape(s)))
        .collect::<Vec<_>>()
        .join(",");
    let hosts = report
        .hosts
        .iter()
        .map(|h| {
            let ports = h
                .open_ports
                .iter()
                .map(|p| {
                    format!(
                        "{{\"port\":{},\"kind\":\"{}\",\"latency_ms\":{}}}",
                        p.port,
                        p.kind.label(),
                        p.latency_ms
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            format!("{{\"ip\":\"{}\",\"ports\":[{}]}}", h.ip, ports)
        })
        .collect::<Vec<_>>()
        .join(",");
    let onvif = report
        .onvif_cameras
        .iter()
        .map(|c| {
            format!(
                "{{\"ip\":\"{}\",\"xaddr\":\"{}\",\"source\":\"{}\"}}",
                json_escape(&c.ip),
                json_escape(&c.xaddr),
                json_escape(c.source)
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let rtsp = report
        .verified_rtsp_streams
        .iter()
        .map(|s| {
            format!(
                "{{\"url\":\"{}\",\"status\":{},\"auth_required\":{},\"latency_ms\":{}}}",
                json_escape(&s.url),
                s.status_code,
                s.auth_required,
                s.latency_ms
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"ok\":true,\"elapsed_ms\":{},\"subnets\":[{}],\"hosts\":[{}],\"onvif\":[{}],\"rtsp\":[{}]}}",
        report.elapsed_ms, subnets, hosts, onvif, rtsp
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn private_ipv4_and_subnet_guards() {
        assert!(is_private_ipv4(Ipv4Addr::new(192, 168, 2, 38)));
        assert!(is_private_ipv4(Ipv4Addr::new(10, 0, 0, 1)));
        assert!(is_private_ipv4(Ipv4Addr::new(172, 23, 80, 1)));
        assert!(!is_private_ipv4(Ipv4Addr::new(8, 8, 8, 8)));

        let sub = Subnet24::from_ipv4(Ipv4Addr::new(192, 168, 2, 38)).unwrap();
        assert_eq!(sub.cidr(), "192.168.2.0/24");
        assert!(Subnet24::from_ipv4(Ipv4Addr::new(8, 8, 8, 8)).is_none());
    }

    #[test]
    fn parse_private_ips_from_ipconfig_snippet() {
        let sample = "   Adresse IPv4. . . . . . . . . . . . . .: 192.168.2.38\n   IPv4 Address: 10.0.0.1\n   Public: 8.8.8.8\n   Mask: 255.255.255.0\n";
        assert_eq!(
            parse_private_ipv4s_from_text(sample),
            vec![Ipv4Addr::new(10, 0, 0, 1), Ipv4Addr::new(192, 168, 2, 38)]
        );
    }

    #[test]
    fn parse_rtsp_url_strips_credentials() {
        let p = parse_rtsp_url("rtsp://admin:secret@192.168.2.50:8554/live/ch0").unwrap();
        assert_eq!(p.safe_url, "rtsp://192.168.2.50:8554/live/ch0");
        assert!(!p.safe_url.contains("secret"));
    }

    #[test]
    fn end_to_end_local_rtsp_receive_h264() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        let server = thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let mut buf = [0u8; 2048];

            let _ = sock.read(&mut buf).unwrap();
            let sdp = "v=0\r\nm=video 0 RTP/AVP 96\r\na=control:trackID=1\r\n";
            let resp_desc = format!(
                "RTSP/1.0 200 OK\r\nCSeq: 2\r\nContent-Type: application/sdp\r\nContent-Length: {}\r\n\r\n{sdp}",
                sdp.len()
            );
            sock.write_all(resp_desc.as_bytes()).unwrap();

            let _ = sock.read(&mut buf).unwrap();
            sock.write_all(b"RTSP/1.0 200 OK\r\nCSeq: 3\r\nTransport: RTP/AVP/TCP;unicast;interleaved=0-1\r\nSession: SESS42;timeout=60\r\n\r\n").unwrap();

            let _ = sock.read(&mut buf).unwrap();
            sock.write_all(b"RTSP/1.0 200 OK\r\nCSeq: 4\r\nSession: SESS42\r\n\r\n").unwrap();

            let rtp = [
                0x80, 0xE0, 0x00, 0x01, 0x00, 0x01, 0x5F, 0x90, 0x11, 0x22, 0x33, 0x44, 0x65,
                0x88, 0x84,
            ];
            let hdr = InterleavedFrame::new(0, rtp.len() as u16).to_bytes();
            sock.write_all(&hdr).unwrap();
            sock.write_all(&rtp).unwrap();

            let _ = sock.read(&mut buf);
        });

        let url = format!("rtsp://127.0.0.1:{port}/live");
        let mut rx = RtspStreamReceiver::connect_and_play(&url, 1500).unwrap();
        let mut received = Vec::new();
        let stats = rx
            .receive_h264(1, Duration::from_secs(2), |nalu, _ts| {
                received.push(nalu.to_vec());
            })
            .unwrap();
        drop(rx);
        server.join().unwrap();

        assert_eq!(stats.nalus_received, 1);
        assert_eq!(received, vec![vec![0x00, 0x00, 0x00, 0x01, 0x65, 0x88, 0x84]]);
    }

    #[test]
    fn json_serialization_is_well_formed() {
        let report = AutoDiscoveryReport {
            subnets: vec!["192.168.2.0/24".into()],
            hosts: vec![DiscoveredHost {
                ip: Ipv4Addr::new(192, 168, 2, 16),
                open_ports: vec![OpenMediaPort {
                    port: 554,
                    kind: MediaServiceKind::Rtsp,
                    latency_ms: 4,
                }],
            }],
            onvif_cameras: vec![],
            verified_rtsp_streams: vec![VerifiedRtspStream {
                url: "rtsp://192.168.2.16:554/live".into(),
                status_code: 200,
                status_line: "RTSP/1.0 200 OK".into(),
                auth_required: false,
                latency_ms: 8,
            }],
            elapsed_ms: 120,
        };
        let json = report_to_json(&report);
        assert!(json.contains("\"ok\":true"));
        assert!(json.contains("\"192.168.2.0/24\""));
        assert!(json.contains("\"rtsp://192.168.2.16:554/live\""));
    }

    #[test]
    fn probe_rtsp_rejects_tls_and_fails_fast_on_closed_port() {
        let tls_err = probe_rtsp_stream("rtsps://192.168.2.10:322/live", 300).unwrap_err();
        assert!(matches!(tls_err, StreamError::Protocol(_)));

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let closed_port = listener.local_addr().unwrap().port();
        drop(listener);

        let t0 = Instant::now();
        let res = probe_rtsp_stream(&format!("rtsp://127.0.0.1:{closed_port}/live"), 300);
        assert!(res.is_err());
        assert!(t0.elapsed() < Duration::from_millis(1500));
    }
}
