//! GAIA-TV OS — Module Matériel & Télémétrie SoC Realtek RTD2875P
//! Gestion de la température, du budget RAM (< 35 Mo) et du quota flash 11 Go.

use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

pub const STORAGE_QUOTA_BYTES: u64 = 11 * 1024 * 1024 * 1024; // 11 Go max
pub const RAM_BUDGET_MB: f32 = 35.0;

/// Tampon circulaire fixe pour les événements système clés (32 entrées x 128 octets = 4 Ko de RAM statique)
pub const DIAG_RING_CAPACITY: usize = 32;
pub const DIAG_MSG_MAX_LEN: usize = 120;

#[derive(Clone, Copy)]
pub struct DiagnosticEvent {
    pub timestamp_sec: u32,
    pub len: usize,
    pub text: [u8; DIAG_MSG_MAX_LEN],
}

impl Default for DiagnosticEvent {
    fn default() -> Self {
        Self { timestamp_sec: 0, len: 0, text: [0u8; DIAG_MSG_MAX_LEN] }
    }
}

pub struct DiagnosticRingBuffer {
    pub head: usize,
    pub count: usize,
    pub events: [DiagnosticEvent; DIAG_RING_CAPACITY],
}

impl DiagnosticRingBuffer {
    pub const fn new() -> Self {
        Self {
            head: 0,
            count: 0,
            events: [DiagnosticEvent { timestamp_sec: 0, len: 0, text: [0u8; DIAG_MSG_MAX_LEN] }; DIAG_RING_CAPACITY],
        }
    }

    pub fn push(&mut self, text: &str) {
        let b = text.as_bytes();
        let len = b.len().min(DIAG_MSG_MAX_LEN);
        let idx = self.head;
        self.events[idx].len = len;
        self.events[idx].text[..len].copy_from_slice(&b[..len]);
        self.head = (self.head + 1) % DIAG_RING_CAPACITY;
        if self.count < DIAG_RING_CAPACITY {
            self.count += 1;
        }
        log::info!("GAIA-DIAG: {}", text);
    }
}

impl Default for DiagnosticRingBuffer {
    fn default() -> Self {
        Self::new()
    }
}

pub static DIAG_LOG: std::sync::Mutex<DiagnosticRingBuffer> = std::sync::Mutex::new(DiagnosticRingBuffer::new());

pub fn log_diag(msg: &str) {
    if let Ok(mut l) = DIAG_LOG.lock() {
        l.push(msg);
    }
}

static THERMAL_DENIED: AtomicBool = AtomicBool::new(false);

/// Lit la température réelle du SoC Realtek RTD2875P en °C (0 allocation sur le tas)
pub fn read_soc_temp_celsius() -> f32 {
    if THERMAL_DENIED.load(Ordering::Relaxed) {
        return 46.0;
    }
    let mut buf = [0u8; 16];
    match File::open("/sys/class/thermal/thermal_zone0/temp") {
        Ok(mut f) => {
            if let Ok(n) = f.read(&mut buf) {
                if let Ok(s) = std::str::from_utf8(&buf[..n]) {
                    if let Ok(v) = s.trim().parse::<f32>() {
                        return if v > 200.0 { v * 0.001 } else { v };
                    }
                }
            }
        }
        Err(_) => {
            THERMAL_DENIED.store(true, Ordering::Relaxed);
        }
    }
    46.0
}

/// Lit la RAM libre réelle en Mo via /proc/meminfo
pub fn read_free_ram_mb() -> u32 {
    let mut buf = [0u8; 512];
    if let Ok(mut f) = File::open("/proc/meminfo") {
        if let Ok(n) = f.read(&mut buf) {
            let s = String::from_utf8_lossy(&buf[..n]);
            for line in s.lines() {
                if line.starts_with("MemAvailable:") || line.starts_with("MemFree:") {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() >= 2 {
                        if let Ok(kb) = parts[1].parse::<u32>() {
                            return kb / 1024;
                        }
                    }
                }
            }
        }
    }
    1024
}

/// Calcule la taille occupée par les fichiers de l'application et vérifie le quota 11 Go
pub fn calculate_dir_usage<P: AsRef<Path>>(dir: P) -> u64 {
    let mut total = 0u64;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                if let Ok(meta) = entry.metadata() {
                    total += meta.len();
                }
            } else if path.is_dir() {
                total += calculate_dir_usage(&path);
            }
        }
    }
    total
}

/// Rapport de quota flash 11 Go
pub fn get_storage_quota_summary() -> (u64, u64, bool) {
    let base = "/sdcard/Android/data/org.gaiatv.gaia/files";
    let used = calculate_dir_usage(base);
    let ok = used <= STORAGE_QUOTA_BYTES;
    (used, STORAGE_QUOTA_BYTES, ok)
}

/// Parse une lecture `/sys/class/thermal/thermal_zone*/temp` (millidegrés ou °C, Lot 13.7).
pub fn parse_thermal_temp_str(raw: &str) -> Option<f32> {
    let v = raw.trim().parse::<f32>().ok()?;
    Some(if v > 200.0 { v * 0.001 } else { v })
}

/// Parse `MemAvailable:` (ou `MemFree:`) depuis le contenu texte de `/proc/meminfo` (en Mo, Lot 13.7).
pub fn parse_meminfo_available_mb(meminfo: &str) -> Option<u32> {
    for prefix in ["MemAvailable:", "MemFree:"] {
        for line in meminfo.lines() {
            if let Some(rest) = line.strip_prefix(prefix) {
                if let Some(kb) = rest.split_whitespace().next().and_then(|v| v.parse::<u32>().ok()) {
                    return Some(kb / 1024);
                }
            }
        }
    }
    None
}

/// Parse `VmRSS:` (en Ko) depuis `/proc/self/status` (Lot 13.7).
pub fn parse_proc_status_vmrss_kb(status_txt: &str) -> Option<u32> {
    status_txt
        .lines()
        .find(|l| l.starts_with("VmRSS:"))
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|v| v.parse::<u32>().ok())
}

#[cfg(test)]
mod fixture_tests {
    use super::*;

    #[test]
    fn parses_proc_and_sys_fixtures_accurately() {
        let thermal = include_str!("../tests/fixtures/thermal_zone0_temp.txt");
        assert!((parse_thermal_temp_str(thermal).expect("temp") - 48.5).abs() < 1e-3);
        assert!((parse_thermal_temp_str("51.2\n").expect("degC") - 51.2).abs() < 1e-3);

        let meminfo = include_str!("../tests/fixtures/proc_meminfo.txt");
        assert_eq!(parse_meminfo_available_mb(meminfo), Some(794_624 / 1024));

        let status = include_str!("../tests/fixtures/proc_self_status.txt");
        assert_eq!(parse_proc_status_vmrss_kb(status), Some(104_128));
    }

    #[test]
    fn diag_ring_buffer_wraps_cleanly_and_meminfo_falls_back_to_memfree() {
        let mut ring = DiagnosticRingBuffer::new();
        for i in 0..40 {
            ring.push(&format!("event-{}", i));
        }
        assert_eq!(ring.count, DIAG_RING_CAPACITY);
        assert_eq!(ring.head, 40 % DIAG_RING_CAPACITY);

        assert_eq!(parse_meminfo_available_mb("MemTotal: 1024000 kB\nMemFree: 262144 kB\n"), Some(256));
        assert_eq!(parse_thermal_temp_str("invalid"), None);
    }
}
