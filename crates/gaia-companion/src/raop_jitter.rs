//! GAIA-TV OS — Tampon de gigue RAOP 2 s, retransmissions & synchro horaire NTP (Lot 11.4 & 11.5).
//! - Tampon circulaire ordonné par numéro de séquence RTP `u16` (256 paquets ≈ 2,04 s @ 352 frames / 44,1 kHz).
//! - Parsing `RTP-Info` (`seq=`, `rtptime=`) et `progress: start/curr/end`.
//! - Construction de requêtes de retransmission contrôle port (`0x80 0xD5`).
//! - Répondeur timing port NTP 64 bits (`0x52 -> 0x53`) + suivi de dérive horaire EMA (< 50 ms sur 10 min).

use std::time::{SystemTime, UNIX_EPOCH};

/// 256 paquets × 352 échantillons / 44 100 Hz ≈ 2,043 secondes de gigue absorbable.
pub const JITTER_SLOTS: usize = 256;
const JITTER_MASK: usize = JITTER_SLOTS - 1;
/// Décalage entre l'époque NTP (1900-01-01) et UNIX (1970-01-01) en secondes.
pub const NTP_UNIX_EPOCH_OFFSET: u64 = 2_208_988_800;

#[inline]
pub fn seq_diff(a: u16, b: u16) -> i16 {
    a.wrapping_sub(b) as i16
}

#[derive(Clone, Debug, Default)]
struct JitterEntry {
    seq: u16,
    rtp_ts: u32,
    pcm: Vec<i16>,
    occupied: bool,
}

/// État `progress: start/curr/end` reçu via `SET_PARAMETER text/parameters`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RaopProgress {
    pub start_rtp: u32,
    pub curr_rtp: u32,
    pub end_rtp: u32,
}

impl RaopProgress {
    pub fn position_secs(&self, sample_rate: u32) -> f32 {
        let sr = sample_rate.max(1) as f32;
        self.curr_rtp.saturating_sub(self.start_rtp) as f32 / sr
    }

    pub fn duration_secs(&self, sample_rate: u32) -> f32 {
        let sr = sample_rate.max(1) as f32;
        self.end_rtp.saturating_sub(self.start_rtp) as f32 / sr
    }
}

/// Tampon de gigue RAOP 2 s avec réordonnancement `u16` et détection de trous pour retransmission.
pub struct RaopJitterBuffer {
    slots: Vec<JitterEntry>,
    next_seq: Option<u16>,
    buffered: usize,
    prebuffer_packets: usize,
    primed: bool,
    pub resend_requests: u64,
    pub dropped_late: u64,
    pub gap_skips: u64,
}

impl RaopJitterBuffer {
    pub fn new(prebuffer_packets: usize) -> Self {
        Self {
            slots: vec![JitterEntry::default(); JITTER_SLOTS],
            next_seq: None,
            buffered: 0,
            prebuffer_packets: prebuffer_packets.clamp(1, 64),
            primed: false,
            resend_requests: 0,
            dropped_late: 0,
            gap_skips: 0,
        }
    }

    pub fn reset(&mut self, start_seq: Option<u16>) {
        for s in &mut self.slots {
            s.occupied = false;
            s.pcm.clear();
        }
        self.next_seq = start_seq;
        self.buffered = 0;
        self.primed = false;
    }

    pub fn buffered_packets(&self) -> usize {
        self.buffered
    }

    /// Insère un paquet PCM décodé dans le slot correspondant à `seq`.
    /// Si un trou est détecté devant `next_seq`, retourne `Some((first_missing_seq, count))`
    /// pour déclencher une requête de retransmission UDP (`0x80 0xD5`).
    pub fn insert(&mut self, seq: u16, rtp_ts: u32, pcm: Vec<i16>) -> Option<(u16, u16)> {
        let expected = match self.next_seq {
            Some(n) => n,
            None => {
                self.next_seq = Some(seq);
                seq
            }
        };

        let delta = seq_diff(seq, expected);
        if delta < 0 {
            self.dropped_late = self.dropped_late.saturating_add(1);
            return None;
        }
        // Si un saut géant (> 200 paquets) survient, resynchronise proprement
        if delta as usize >= JITTER_SLOTS - 8 {
            self.reset(Some(seq));
        }

        let idx = (seq as usize) & JITTER_MASK;
        let entry = &mut self.slots[idx];
        if !entry.occupied || entry.seq != seq {
            if !entry.occupied {
                self.buffered += 1;
            }
            entry.seq = seq;
            entry.rtp_ts = rtp_ts;
            entry.pcm = pcm;
            entry.occupied = true;
        }

        if self.buffered >= self.prebuffer_packets {
            self.primed = true;
        }

        // Détecte les paquets manquants entre `expected` et `seq`
        let expected_now = self.next_seq.unwrap_or(seq);
        let gap = seq_diff(seq, expected_now);
        if gap > 0 && gap <= 32 {
            let mut missing_first = None;
            let mut missing_cnt = 0u16;
            for off in 0..(gap as u16) {
                let s = expected_now.wrapping_add(off);
                let sl = &self.slots[(s as usize) & JITTER_MASK];
                if !(sl.occupied && sl.seq == s) {
                    if missing_first.is_none() {
                        missing_first = Some(s);
                    }
                    missing_cnt += 1;
                } else if missing_first.is_some() {
                    break;
                }
            }
            if let Some(first) = missing_first {
                self.resend_requests = self.resend_requests.saturating_add(1);
                return Some((first, missing_cnt));
            }
        }
        None
    }

    /// Extrait tous les paquets contigus prêts à jouer (dans l'ordre exact de séquence).
    /// Si un trou persiste alors que plus de `max_wait_packets` paquets attendent derrière,
    /// saute le trou pour éviter de bloquer la lecture audio.
    pub fn drain_ready(&mut self, max_wait_packets: usize) -> Vec<Vec<i16>> {
        let mut out = Vec::new();
        if !self.primed {
            return out;
        }
        while let Some(exp) = self.next_seq {
            let idx = (exp as usize) & JITTER_MASK;
            if self.slots[idx].occupied && self.slots[idx].seq == exp {
                let pcm = std::mem::take(&mut self.slots[idx].pcm);
                self.slots[idx].occupied = false;
                self.buffered = self.buffered.saturating_sub(1);
                self.next_seq = Some(exp.wrapping_add(1));
                out.push(pcm);
            } else if self.buffered >= max_wait_packets {
                // Paquet définitivement perdu : avance `next_seq` pour ne pas assécher AAudio
                self.next_seq = Some(exp.wrapping_add(1));
                self.gap_skips = self.gap_skips.saturating_add(1);
            } else {
                break;
            }
        }
        out
    }
}

/// Construit une requête de retransmission RAOP contrôle port (`0x80 0xD5`, 8 octets).
pub fn build_resend_request(first_seq: u16, count: u16) -> [u8; 8] {
    let mut pkt = [0u8; 8];
    pkt[0] = 0x80;
    pkt[1] = 0x80 | 0x55; // Marker + PT 85 (Resend Request)
    pkt[2] = 0x00;
    pkt[3] = 0x01;
    let s = first_seq.to_be_bytes();
    let c = count.max(1).to_be_bytes();
    pkt[4] = s[0];
    pkt[5] = s[1];
    pkt[6] = c[0];
    pkt[7] = c[1];
    pkt
}

/// Parse l'en-tête RTSP `RTP-Info: seq=12345;rtptime=67890` (utilisé par `RECORD` et `FLUSH`).
pub fn parse_rtp_info(headers: &str) -> (Option<u16>, Option<u32>) {
    let mut seq = None;
    let mut rtptime = None;
    for line in headers.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        if !k.trim().eq_ignore_ascii_case("rtp-info") {
            continue;
        }
        for part in v.split([';', ',', ' ']) {
            let p = part.trim();
            if let Some(val) = p.strip_prefix("seq=") {
                seq = val.trim().parse::<u16>().ok();
            } else if let Some(val) = p.strip_prefix("rtptime=") {
                rtptime = val.trim().parse::<u32>().ok();
            }
        }
    }
    (seq, rtptime)
}

/// Parse le corps `SET_PARAMETER` `progress: <start>/<curr>/<end>`.
pub fn parse_progress(body: &str) -> Option<RaopProgress> {
    for line in body.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        if k.trim().eq_ignore_ascii_case("progress") {
            let mut parts = v.trim().split('/').filter_map(|p| p.trim().parse::<u32>().ok());
            let start_rtp = parts.next()?;
            let curr_rtp = parts.next()?;
            let end_rtp = parts.next()?;
            return Some(RaopProgress {
                start_rtp,
                curr_rtp,
                end_rtp,
            });
        }
    }
    None
}

// ─── Synchro horaire NTP-like (Port Timing RAOP, Lot 11.5) ───────────────────

/// Convertit un instant `(unix_secs, nanos)` en timestamp NTP 64 bits `(sec, frac)`.
#[inline]
pub fn unix_to_ntp(unix_secs: u64, nanos: u32) -> (u32, u32) {
    let ntp_sec = (unix_secs.wrapping_add(NTP_UNIX_EPOCH_OFFSET)) as u32;
    let ntp_frac = (((nanos as u64) << 32) / 1_000_000_000u64) as u32;
    (ntp_sec, ntp_frac)
}

/// Instant système courant au format NTP 64 bits `(sec, frac)`.
pub fn now_ntp() -> (u32, u32) {
    let d = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    unix_to_ntp(d.as_secs(), d.subsec_nanos())
}

#[inline]
pub fn ntp_to_secs_f64(sec: u32, frac: u32) -> f64 {
    (sec as f64) + (frac as f64) / 4_294_967_296.0
}

/// Construit une réponse timing RAOP (`0x80 0xD3`, 32 octets) à partir d'une requête (`PT 0x52`).
pub fn build_timing_response(
    req: &[u8],
    recv_ntp: (u32, u32),
    send_ntp: (u32, u32),
) -> Option<[u8; 32]> {
    if req.len() < 32 || (req[1] & 0x7F) != 0x52 {
        return None;
    }
    let mut resp = [0u8; 32];
    resp[0] = 0x80;
    resp[1] = 0x80 | 0x53; // Marker + PT 83 (Timing Response)
    resp[2] = 0x00;
    resp[3] = 0x07;
    // Octets 8..16 : Reference Timestamp = Send Timestamp de la requête (octets 24..32 de req)
    resp[8..16].copy_from_slice(&req[24..32]);
    // Octets 16..24 : Receive Timestamp (t2)
    resp[16..20].copy_from_slice(&recv_ntp.0.to_be_bytes());
    resp[20..24].copy_from_slice(&recv_ntp.1.to_be_bytes());
    // Octets 24..32 : Transmit Timestamp (t3)
    resp[24..28].copy_from_slice(&send_ntp.0.to_be_bytes());
    resp[28..32].copy_from_slice(&send_ntp.1.to_be_bytes());
    Some(resp)
}

/// Suivi de dérive horaire NTP par moyenne exponentielle (EMA) — cible `< 50 ms` sur 10 min.
#[derive(Clone, Debug, Default)]
pub struct NtpClockTracker {
    pub offset_secs: f64,
    pub rtt_ms: f64,
    pub drift_ms: f64,
    pub sync_count: u64,
}

impl NtpClockTracker {
    /// Met à jour l'estimateur à partir d'un échange NTP `(t1_client_tx, t2_srv_rx, t3_srv_tx, t4_client_rx)`.
    pub fn record_exchange(&mut self, t1: f64, t2: f64, t3: f64, t4: f64) {
        let offset = ((t2 - t1) + (t3 - t4)) * 0.5;
        let rtt = ((t4 - t1) - (t3 - t2)).max(0.0);
        if self.sync_count == 0 {
            self.offset_secs = offset;
            self.drift_ms = 0.0;
        } else {
            let err_ms = (offset - self.offset_secs) * 1000.0;
            self.drift_ms = self.drift_ms * 0.85 + err_ms.abs() * 0.15;
            self.offset_secs = self.offset_secs * 0.8 + offset * 0.2;
        }
        self.rtt_ms = rtt * 1000.0;
        self.sync_count = self.sync_count.saturating_add(1);
    }

    /// Enregistre une requête timing reçue (`0x52`) : suit l'écart horloge client vs serveur.
    pub fn record_request(&mut self, req: &[u8], recv_ntp: (u32, u32)) {
        if req.len() < 32 {
            return;
        }
        let c_sec = u32::from_be_bytes([req[24], req[25], req[26], req[27]]);
        let c_frac = u32::from_be_bytes([req[28], req[29], req[30], req[31]]);
        let t_client = ntp_to_secs_f64(c_sec, c_frac);
        let t_srv = ntp_to_secs_f64(recv_ntp.0, recv_ntp.1);
        let obs_offset = t_srv - t_client;
        if self.sync_count == 0 {
            self.offset_secs = obs_offset;
            self.drift_ms = 0.0;
        } else {
            let err_ms = (obs_offset - self.offset_secs) * 1000.0;
            self.drift_ms = self.drift_ms * 0.85 + err_ms.abs() * 0.15;
            self.offset_secs = self.offset_secs * 0.85 + obs_offset * 0.15;
        }
        self.sync_count = self.sync_count.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jitter_buffer_reorders_out_of_order_and_requests_resend() {
        let mut jb = RaopJitterBuffer::new(3);
        // Paquet 100 arrive en premier
        assert_eq!(jb.insert(100, 0, vec![100]), None);
        // Paquet 102 arrive avant 101 -> doit demander retransmission de (101, 1)
        assert_eq!(jb.insert(102, 704, vec![102]), Some((101, 1)));
        assert_eq!(jb.resend_requests, 1);
        // Paquet 101 arrive enfin -> tampon amorcé (3 paquets) et drainé dans l'ordre exact!
        assert_eq!(jb.insert(101, 352, vec![101]), None);
        let ready = jb.drain_ready(8);
        assert_eq!(ready, vec![vec![100], vec![101], vec![102]]);
        assert_eq!(jb.buffered_packets(), 0);

        let req = build_resend_request(101, 2);
        assert_eq!(req, [0x80, 0xD5, 0x00, 0x01, 0x00, 0x65, 0x00, 0x02]);
    }

    #[test]
    fn parses_rtp_info_and_progress_headers() {
        let hdr = "RECORD rtsp://192.168.2.16/1 RTSP/1.0\r\nCSeq: 5\r\nRTP-Info: seq=65534;rtptime=12345678\r\n";
        assert_eq!(parse_rtp_info(hdr), (Some(65534), Some(12345678)));

        let prog = parse_progress("progress: 100000/232300/541000\r\n").expect("valid progress");
        assert_eq!(prog.start_rtp, 100_000);
        assert!((prog.position_secs(44_100) - 3.0).abs() < 0.01);
        assert!((prog.duration_secs(44_100) - 10.0).abs() < 0.01);
    }

    #[test]
    fn ntp_timing_response_and_ten_minute_drift_under_50ms() {
        let mut req = [0u8; 32];
        req[0] = 0x80;
        req[1] = 0xD2; // Marker + PT 0x52
        req[24..28].copy_from_slice(&3_999_000_000u32.to_be_bytes());
        req[28..32].copy_from_slice(&0x8000_0000u32.to_be_bytes());

        let t2 = unix_to_ntp(1_790_000_000, 250_000_000);
        let t3 = unix_to_ntp(1_790_000_000, 251_000_000);
        let resp = build_timing_response(&req, t2, t3).expect("valid timing response");
        assert_eq!(resp[1], 0xD3);
        assert_eq!(&resp[8..16], &req[24..32]);
        assert_eq!(&resp[16..20], &t2.0.to_be_bytes());
        assert_eq!(&resp[24..28], &t3.0.to_be_bytes());

        // Simulation 10 minutes (200 échanges espacés de 3 s) avec dérive quartz 50 ppm + gigue ±2 ms
        let mut tracker = NtpClockTracker::default();
        let base_offset = 1.250f64;
        for i in 0..200u32 {
            let t1 = 1000.0 + (i as f64) * 3.0;
            let quartz_drift = (i as f64) * 3.0 * 50e-6; // 50 ppm -> 30 ms sur 10 min
            let jitter = if i % 2 == 0 { 0.0015 } else { -0.0015 };
            let t2_s = t1 + base_offset + quartz_drift + 0.002 + jitter;
            let t3_s = t2_s + 0.0005;
            let t4_s = t1 + 0.0045 + jitter;
            tracker.record_exchange(t1, t2_s, t3_s, t4_s);
        }
        assert_eq!(tracker.sync_count, 200);
        assert!(
            tracker.drift_ms < 50.0,
            "dérive NTP trop élevée sur 10 min : {:.2} ms",
            tracker.drift_ms
        );
    }
}
