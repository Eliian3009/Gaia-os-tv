//! GAIA-TV OS — Journal Circulaire 0-Allocation (`RING_LOG`)
//! Buffer statique de 64 entrées en RAM, sans allocation dynamique lors du push.
//! Utilisé par le serveur de diagnostic HTTP (`:8080/api/logs`) et les modules temps réel.

#![allow(dead_code)]

use std::fmt::Write as _;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

pub const RING_LOG_CAP: usize = 64;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogLevel {
    Info = 0,
    Warn = 1,
    Error = 2,
}

impl LogLevel {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RingLogEntry {
    pub timestamp_ms: u64,
    pub level: LogLevel,
    pub code: u16,
    pub msg: [u8; 48],
    pub msg_len: u8,
}

impl RingLogEntry {
    pub const fn empty() -> Self {
        Self {
            timestamp_ms: 0,
            level: LogLevel::Info,
            code: 0,
            msg: [0u8; 48],
            msg_len: 0,
        }
    }

    pub fn message_str(&self) -> &str {
        let len = (self.msg_len as usize).min(self.msg.len());
        core::str::from_utf8(&self.msg[..len]).unwrap_or("")
    }
}

pub struct RingLog {
    entries: [RingLogEntry; RING_LOG_CAP],
    head: usize,
    count: usize,
}

impl RingLog {
    pub const fn new() -> Self {
        Self {
            entries: [RingLogEntry::empty(); RING_LOG_CAP],
            head: 0,
            count: 0,
        }
    }

    pub const fn len(&self) -> usize {
        self.count
    }

    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn clear(&mut self) {
        self.head = 0;
        self.count = 0;
    }

    /// Ajoute une entrée dans le buffer circulaire sans aucune allocation dynamique.
    pub fn push(&mut self, timestamp_ms: u64, level: LogLevel, code: u16, msg: &str) {
        let mut buf = [0u8; 48];
        let raw = msg.as_bytes();
        let mut copy_len = raw.len().min(48);
        // Coupe proprement sur une frontière UTF-8 valide
        while copy_len > 0 && copy_len < raw.len() && (raw[copy_len] & 0xC0) == 0x80 {
            copy_len -= 1;
        }
        buf[..copy_len].copy_from_slice(&raw[..copy_len]);
        // Sanitisation PII zéro-allocation (masque la partie locale d'un email si présent)
        if let Some(at_pos) = buf[..copy_len].iter().position(|&b| b == b'@') {
            let mut i = at_pos;
            while i > 0 && !buf[i - 1].is_ascii_whitespace() {
                i -= 1;
                buf[i] = b'*';
            }
        }

        self.entries[self.head] = RingLogEntry {
            timestamp_ms,
            level,
            code,
            msg: buf,
            msg_len: copy_len as u8,
        };
        self.head = (self.head + 1) % RING_LOG_CAP;
        if self.count < RING_LOG_CAP {
            self.count += 1;
        }
    }

    /// Copie les entrées ordonnées du plus ancien au plus récent dans `out` (0 allocation).
    pub fn snapshot_ordered(&self, out: &mut [RingLogEntry; RING_LOG_CAP]) -> usize {
        let start = if self.count == RING_LOG_CAP {
            self.head
        } else {
            0
        };
        for (i, slot) in out.iter_mut().enumerate().take(self.count) {
            let idx = (start + i) % RING_LOG_CAP;
            *slot = self.entries[idx];
        }
        self.count
    }

    /// Exporte le journal en JSON pour l'endpoint `:8080/api/logs`.
    pub fn export_json(&self) -> String {
        let mut ordered = [RingLogEntry::empty(); RING_LOG_CAP];
        let n = self.snapshot_ordered(&mut ordered);
        let mut json = String::with_capacity(n * 80 + 2);
        json.push('[');
        for (i, entry) in ordered[..n].iter().enumerate() {
            if i > 0 {
                json.push(',');
            }
            let _ = write!(
                json,
                "{{\"ts\":{},\"level\":\"{}\",\"code\":{},\"msg\":\"",
                entry.timestamp_ms,
                entry.level.as_str(),
                entry.code
            );
            for ch in entry.message_str().chars() {
                match ch {
                    '"' => json.push_str("\\\""),
                    '\\' => json.push_str("\\\\"),
                    '\n' => json.push_str("\\n"),
                    '\r' => json.push_str("\\r"),
                    '\t' => json.push_str("\\t"),
                    c if (c as u32) < 0x20 => {
                        let _ = write!(json, "\\u{:04x}", c as u32);
                    }
                    c => json.push(c),
                }
            }
            json.push_str("\"}");
        }
        json.push(']');
        json
    }
}

impl Default for RingLog {
    fn default() -> Self {
        Self::new()
    }
}

pub static RING_LOG: Mutex<RingLog> = Mutex::new(RingLog::new());

fn current_timestamp_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Pousse un événement dans le journal global `RING_LOG` (0 allocation).
pub fn push_log(level: LogLevel, code: u16, msg: &str) {
    let ts = current_timestamp_ms();
    let mut guard = RING_LOG.lock().unwrap_or_else(|e| e.into_inner());
    guard.push(ts, level, code, msg);
}

/// Exporte les logs actuels au format JSON (pour `:8080/api/logs`).
pub fn export_logs_json() -> String {
    let guard = RING_LOG.lock().unwrap_or_else(|e| e.into_inner());
    guard.export_json()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ring_log_wrap_around() {
        let mut log = RingLog::new();
        for i in 0..80u16 {
            log.push(1000 + i as u64, LogLevel::Info, i, "boot_tick");
        }
        assert_eq!(log.len(), RING_LOG_CAP);

        let mut out = [RingLogEntry::empty(); RING_LOG_CAP];
        let count = log.snapshot_ordered(&mut out);
        assert_eq!(count, 64);
        assert_eq!(out[0].code, 16);
        assert_eq!(out[63].code, 79);
    }

    #[test]
    fn test_ring_log_json_export() {
        let mut log = RingLog::new();
        log.push(12345, LogLevel::Warn, 404, "missing \"asset\" \\ path");
        log.push(12346, LogLevel::Error, 500, "codec_fail");
        let json = log.export_json();
        assert!(json.starts_with('[') && json.ends_with(']'));
        assert!(json.contains("\"ts\":12345"));
        assert!(json.contains("\"level\":\"WARN\""));
        assert!(json.contains("\"code\":404"));
        assert!(json.contains("missing \\\"asset\\\" \\\\ path"));
        assert!(json.contains("\"level\":\"ERROR\""));
    }

    #[test]
    fn test_utf8_truncation_and_global_api() {
        let mut log = RingLog::new();
        // 47 ASCII + 1 multi-byte char 'é' (2 bytes) => must truncate cleanly at 47 bytes
        let long_msg = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaé";
        log.push(1, LogLevel::Info, 1, long_msg);
        let mut out = [RingLogEntry::empty(); RING_LOG_CAP];
        log.snapshot_ordered(&mut out);
        assert_eq!(out[0].msg_len, 47);
        assert_eq!(out[0].message_str().len(), 47);

        push_log(LogLevel::Info, 100, "global_ring_ok");
        let json = export_logs_json();
        assert!(json.contains("global_ring_ok"));
    }

    #[test]
    fn test_ring_log_pii_sanitization() {
        let mut log = RingLog::new();
        log.push(2, LogLevel::Info, 42, "Sync user alice.demo@example.com OK");
        let mut out = [RingLogEntry::empty(); RING_LOG_CAP];
        log.snapshot_ordered(&mut out);
        let msg = out[0].message_str();
        assert!(!msg.contains("alice.demo"), "Email local-part must be masked: {}", msg);
        assert!(msg.contains("**********@example.com"), "Expected masked email: {}", msg);
    }
}
