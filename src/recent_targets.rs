//! GAIA-TV OS — Tampon des 5 dernières cibles lancees (S2.2).
//! Format UNIQUE : une entrée par ligne `kind|value` (ni tab, ni checksum).
//! Un seul écrivain (push) + un seul lecteur (parse_disk) : pas de fixture mixte.
//! 0 allocation dans la boucle de rendu via un snapshot `Copy` à buffers fixes.

use std::sync::{Mutex, OnceLock};

const MAX: usize = 5;
const KIND_MAX: usize = 16;
const VALUE_MAX: usize = 160;

#[derive(Clone, Copy)]
pub struct FixedStr<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> FixedStr<N> {
    pub const fn empty() -> Self { Self { buf: [0u8; N], len: 0 } }
    pub fn set(&mut self, s: &str) {
        self.buf.fill(0);
        let b = s.as_bytes();
        let n = b.len().min(N);
        self.buf[..n].copy_from_slice(&b[..n]);
        self.len = n;
    }
    #[inline]
    pub fn as_str(&self) -> &str { core::str::from_utf8(&self.buf[..self.len]).unwrap_or("") }
}

#[derive(Clone, Copy)]
pub struct RecentItem {
    pub kind: FixedStr<KIND_MAX>,
    pub value: FixedStr<VALUE_MAX>,
}

#[derive(Clone, Copy)]
pub struct RecentSnapshot {
    pub count: usize,
    pub items: [RecentItem; MAX],
}

impl Default for RecentSnapshot {
    fn default() -> Self {
        Self {
            count: 0,
            items: [RecentItem { kind: FixedStr::empty(), value: FixedStr::empty() }; MAX],
        }
    }
}

static RECENT: OnceLock<Mutex<RecentSnapshot>> = OnceLock::new();

fn path() -> &'static str {
    #[cfg(target_os = "android")]
    { crate::paths::RECENT_TARGETS_PATH }
    #[cfg(not(target_os = "android"))]
    { "recent_targets.txt" }
}

fn snapshot() -> &'static Mutex<RecentSnapshot> { RECENT.get_or_init(|| Mutex::new(RecentSnapshot::default())) }

/// Lecture non bloquante pour le rendu (dernier état mémoire, alimenté par push/init).
#[inline]
#[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
pub fn get() -> RecentSnapshot { snapshot().try_lock().map(|g| *g).unwrap_or_else(|_| RecentSnapshot::default()) }

/// Lit le disque, tolérant tout (CRLF, lignes vides, marqueur #END).
fn parse_disk() -> RecentSnapshot {
    let Ok(raw) = std::fs::read_to_string(path()) else { return RecentSnapshot::default(); };
    let mut snap = RecentSnapshot::default();
    for line in raw.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() || line == "#END" { continue; }
        let Some((k, v)) = line.split_once('|') else { continue; };
        if snap.count >= MAX { break; }
        snap.items[snap.count].kind.set(k.trim());
        snap.items[snap.count].value.set(v.trim());
        snap.count += 1;
    }
    snap
}

fn save(snap: &RecentSnapshot) {
    let mut body = String::new();
    for item in snap.items.iter().take(snap.count) {
        body.push_str(item.kind.as_str());
        body.push('|');
        body.push_str(item.value.as_str());
        body.push('\n');
    }
    let _ = std::fs::write(path(), body);
}

/// Ajoute en tête, dedup, garde 5, persiste. Repart TOUJOURS du disque.
pub fn push(kind: &str, value: &str) {
    let kind = kind.trim();
    let value = value.trim();
    if kind.is_empty() || value.is_empty() { return; }
    let mut snap = parse_disk();
    for item in snap.items.iter().take(snap.count) {
        if item.kind.as_str() == kind && item.value.as_str() == value { return; }
    }
    for i in (1..snap.count).rev() { snap.items[i] = snap.items[i - 1]; }
    snap.items[0].kind.set(kind);
    snap.items[0].value.set(value);
    if snap.count < MAX { snap.count += 1; }
    save(&snap);
    if let Ok(mut g) = snapshot().lock() { *g = snap; }
    log::info!("GAIA-RECENT : push {} -> {} ({} entrees)", kind, value, snap.count);
}

/// Charge au démarrage (mémoire = disque).
pub fn init() {
    let snap = parse_disk();
    if let Ok(mut g) = snapshot().lock() { *g = snap; }
    log::info!("GAIA-RECENT : chargement -> {} entrees", snap.count);
}

/// Vue disque pour l'API (jamais de store mémoire obsolète).
pub fn to_json() -> String {
    let s = parse_disk();
    let mut out = String::from("{\"ok\":true,\"count\":");
    out.push_str(&s.count.to_string());
    out.push_str(",\"items\":[");
    for (i, item) in s.items.iter().enumerate().take(s.count) {
        if i > 0 { out.push(','); }
        out.push_str(&format!("{{\"kind\":\"{}\",\"value\":\"{}\"}}", item.kind.as_str(), item.value.as_str()));
    }
    out.push_str("]}");
    out
}

/// Vue disque en paires (pour les autres consommateurs).
#[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
pub fn load_recent() -> Vec<(String, String)> {
    let s = parse_disk();
    let mut v = Vec::with_capacity(s.count);
    for item in s.items.iter().take(s.count) {
        v.push((item.kind.as_str().to_string(), item.value.as_str().to_string()));
    }
    v
}
