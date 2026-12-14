//! GAIA-TV OS — Authentification LAN sécurisée (Lot 8.1 / 8.2 / 8.3).
//! - Jeton de session aléatoire 128 bits (`gaia_session`, TTL 30 jours, jamais le PIN dans le cookie).
//! - Hachage salé `sha256$<salt_hex>$<hash_hex>` (FIPS 180-4 pur Rust `std`) + comparaison en temps constant.
//! - Migration automatique d'un fichier `gaia_pin.txt` historique en clair vers le format haché.
//! - Limitation des essais : 5 échecs / minute / IP (`429 Too Many Requests` dès le 6e essai).

use std::collections::hash_map::RandomState;
use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};
use std::io::Read;
use std::net::IpAddr;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const SESSION_TTL: Duration = Duration::from_secs(30 * 24 * 3600);
pub const SESSION_MAX_AGE_SECS: u64 = 30 * 24 * 3600;
const MAX_ACTIVE_SESSIONS: usize = 64;
pub const MAX_FAILED_ATTEMPTS_PER_MIN: u32 = 5;
const RATE_WINDOW: Duration = Duration::from_secs(60);
const MAX_TRACKED_IPS: usize = 256;

const K256: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// SHA-256 FIPS 180-4 pur Rust `std` (0 dépendance externe).
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (item, bytes4) in w.iter_mut().take(16).zip(chunk.as_chunks::<4>().0) {
            *item = u32::from_be_bytes(*bytes4);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K256[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// Comparaison d'octets en temps constant (sans court-circuit).
#[inline(never)]
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    std::hint::black_box(diff) == 0
}

pub fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn hex_decode(s: &str) -> Option<Vec<u8>> {
    let b = s.as_bytes();
    if !b.len().is_multiple_of(2) {
        return None;
    }
    let nibble = |c: u8| -> Option<u8> {
        match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            b'A'..=b'F' => Some(c - b'A' + 10),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity(b.len() / 2);
    for &[hi, lo] in b.as_chunks::<2>().0 {
        out.push((nibble(hi)? << 4) | nibble(lo)?);
    }
    Some(out)
}

/// Génère 16 octets aléatoires (128 bits) via `/dev/urandom` + entropie CSPRNG OS (`RandomState`).
pub fn random_128_bytes() -> [u8; 16] {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let mut seed_material = Vec::with_capacity(80);
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        let mut urand = [0u8; 32];
        if f.read_exact(&mut urand).is_ok() {
            seed_material.extend_from_slice(&urand);
        }
    }
    for idx in 0..4u64 {
        let rs = RandomState::new();
        let mut hasher = rs.build_hasher();
        hasher.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed) ^ idx);
        seed_material.extend_from_slice(&hasher.finish().to_le_bytes());
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    seed_material.extend_from_slice(&nanos.to_le_bytes());

    let digest = sha256(&seed_material);
    let mut out = [0u8; 16];
    out.copy_from_slice(&digest[..16]);
    out
}

pub fn random_128_hex() -> String {
    hex_encode(&random_128_bytes())
}

fn salted_pin_digest(salt: &[u8], pin: &str) -> [u8; 32] {
    let clean = pin.trim().as_bytes();
    let mut buf = Vec::with_capacity(salt.len() + clean.len());
    buf.extend_from_slice(salt);
    buf.extend_from_slice(clean);
    sha256(&buf)
}

/// Crée un enregistrement `sha256$<salt_32hex>$<hash_64hex>` prêt à écrire dans `gaia_pin.txt`.
pub fn hash_pin_record(pin: &str) -> String {
    let salt = random_128_bytes();
    let digest = salted_pin_digest(&salt, pin);
    format!("sha256${}${}", hex_encode(&salt), hex_encode(&digest))
}

/// Vérifie un PIN candidat contre un enregistrement `sha256$<salt>$<hash>` (ou legacy en clair)
/// en temps constant.
pub fn verify_pin_against_record(stored_record: &str, candidate_pin: &str) -> bool {
    let rec = stored_record.trim();
    if rec.is_empty() {
        return true;
    }
    let cand = candidate_pin.trim();
    if let Some(rest) = rec.strip_prefix("sha256$") {
        let Some((salt_hex, hash_hex)) = rest.split_once('$') else {
            return false;
        };
        let Some(salt) = hex_decode(salt_hex) else {
            return false;
        };
        let Some(expected) = hex_decode(hash_hex) else {
            return false;
        };
        if expected.len() != 32 {
            return false;
        }
        let actual = salted_pin_digest(&salt, cand);
        return ct_eq(&actual, &expected);
    }
    // Compatibilité legacy en temps constant (avant migration disque)
    let exp_h = sha256(rec.as_bytes());
    let cand_h = sha256(cand.as_bytes());
    ct_eq(&exp_h, &cand_h)
}

/// Lit `gaia_pin.txt` ; s'il contient un ancien PIN en clair, le migre automatiquement sur disque
/// au format `sha256$<salt>$<hash>`. Retourne `None` si aucun PIN n'est configuré.
pub fn load_or_migrate_pin_file(path: &Path) -> Option<String> {
    let raw = std::fs::read_to_string(path).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("sha256$") {
        return Some(trimmed.to_string());
    }
    let migrated = hash_pin_record(trimmed);
    let tmp = path.with_extension("txt.tmp");
    if std::fs::write(&tmp, format!("{}\n", migrated)).is_ok() {
        if std::fs::rename(&tmp, path).is_err() {
            let _ = std::fs::write(path, format!("{}\n", migrated));
            let _ = std::fs::remove_file(&tmp);
        }
    } else {
        let _ = std::fs::write(path, format!("{}\n", migrated));
    }
    Some(migrated)
}

// --- Magasin de sessions par jeton 128 bits (TTL 30 jours) ---

static SESSIONS: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();

fn sessions_lock() -> &'static Mutex<HashMap<String, Instant>> {
    SESSIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn create_session() -> String {
    let token = random_128_hex();
    let now = Instant::now();
    let expiry = now + SESSION_TTL;
    let mut map = sessions_lock().lock().unwrap_or_else(|e| e.into_inner());
    map.retain(|_, exp| *exp > now);
    if map.len() >= MAX_ACTIVE_SESSIONS {
        if let Some(oldest_key) = map.iter().min_by_key(|(_, exp)| **exp).map(|(k, _)| k.clone()) {
            map.remove(&oldest_key);
        }
    }
    map.insert(token.clone(), expiry);
    token
}

pub fn validate_session(candidate_token: &str) -> bool {
    let tok = candidate_token.trim();
    if tok.len() != 32 || !tok.bytes().all(|b| b.is_ascii_hexdigit()) {
        return false;
    }
    let now = Instant::now();
    let mut map = sessions_lock().lock().unwrap_or_else(|e| e.into_inner());
    map.retain(|_, exp| *exp > now);
    let mut matched = false;
    for k in map.keys() {
        if ct_eq(k.as_bytes(), tok.as_bytes()) {
            matched = true;
        }
    }
    matched
}

pub fn revoke_session(token: &str) {
    let tok = token.trim();
    if tok.is_empty() {
        return;
    }
    let mut map = sessions_lock().lock().unwrap_or_else(|e| e.into_inner());
    map.remove(tok);
}

pub fn clear_all_sessions() {
    let mut map = sessions_lock().lock().unwrap_or_else(|e| e.into_inner());
    map.clear();
}

// --- Jetons d'appairage QR à usage unique (`?pair=<token>` -> cookie session, Lot 13.17) ---

pub const PAIRING_TOKEN_TTL: Duration = Duration::from_secs(300);
const MAX_ACTIVE_PAIRING_TOKENS: usize = 8;

static PAIRING_TOKENS: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();

fn pairing_lock() -> &'static Mutex<HashMap<String, Instant>> {
    PAIRING_TOKENS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Émet un jeton d'appairage à usage unique (12 caractères hex = 48 bits, TTL 5 min) pour le QR TV.
pub fn issue_pairing_token() -> String {
    let full = random_128_hex();
    let token = full[..12].to_string();
    let now = Instant::now();
    let expiry = now + PAIRING_TOKEN_TTL;
    let mut map = pairing_lock().lock().unwrap_or_else(|e| e.into_inner());
    map.retain(|_, exp| *exp > now);
    if map.len() >= MAX_ACTIVE_PAIRING_TOKENS {
        if let Some(oldest) = map.iter().min_by_key(|(_, exp)| **exp).map(|(k, _)| k.clone()) {
            map.remove(&oldest);
        }
    }
    map.insert(token.clone(), expiry);
    token
}

/// Consomme un jeton d'appairage à usage unique et ouvre directement une session 128 bits sans PIN.
/// Retourne `None` si le jeton est inconnu, expiré ou déjà consommé.
pub fn consume_pairing_token(candidate: &str) -> Option<String> {
    let tok = candidate.trim();
    if tok.len() != 12 || !tok.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let now = Instant::now();
    let mut map = pairing_lock().lock().unwrap_or_else(|e| e.into_inner());
    map.retain(|_, exp| *exp > now);
    let matched_key = map
        .keys()
        .find(|k| ct_eq(k.as_bytes(), tok.as_bytes()))
        .cloned();
    if let Some(k) = matched_key {
        map.remove(&k);
        drop(map);
        return Some(create_session());
    }
    None
}

// --- Limitation des essais d'authentification (5 / minute / IP) ---

#[derive(Default)]
pub struct AuthRateLimiter {
    entries: HashMap<IpAddr, (u32, Instant)>,
}

impl AuthRateLimiter {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    pub fn is_limited_at(&mut self, ip: IpAddr, now: Instant) -> bool {
        self.entries
            .retain(|_, (_, start)| now.saturating_duration_since(*start) < RATE_WINDOW);
        if let Some((count, start)) = self.entries.get(&ip) {
            now.saturating_duration_since(*start) < RATE_WINDOW && *count >= MAX_FAILED_ATTEMPTS_PER_MIN
        } else {
            false
        }
    }

    pub fn record_failure_at(&mut self, ip: IpAddr, now: Instant) -> u32 {
        self.entries
            .retain(|_, (_, start)| now.saturating_duration_since(*start) < RATE_WINDOW);
        if self.entries.len() >= MAX_TRACKED_IPS && !self.entries.contains_key(&ip) {
            if let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, (_, st))| *st)
                .map(|(k, _)| *k)
            {
                self.entries.remove(&oldest);
            }
        }
        let entry = self.entries.entry(ip).or_insert((0, now));
        if now.saturating_duration_since(entry.1) >= RATE_WINDOW {
            *entry = (1, now);
            1
        } else {
            entry.0 = entry.0.saturating_add(1);
            entry.0
        }
    }

    pub fn reset(&mut self, ip: IpAddr) {
        self.entries.remove(&ip);
    }
}

static GLOBAL_RATE_LIMITER: OnceLock<Mutex<AuthRateLimiter>> = OnceLock::new();

fn limiter_lock() -> &'static Mutex<AuthRateLimiter> {
    GLOBAL_RATE_LIMITER.get_or_init(|| Mutex::new(AuthRateLimiter::new()))
}

pub fn is_ip_rate_limited(ip: IpAddr) -> bool {
    let mut g = limiter_lock().lock().unwrap_or_else(|e| e.into_inner());
    g.is_limited_at(ip, Instant::now())
}

pub fn record_auth_failure(ip: IpAddr) -> u32 {
    let mut g = limiter_lock().lock().unwrap_or_else(|e| e.into_inner());
    g.record_failure_at(ip, Instant::now())
}

pub fn reset_auth_failures(ip: IpAddr) {
    let mut g = limiter_lock().lock().unwrap_or_else(|e| e.into_inner());
    g.reset(ip);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    #[test]
    fn sha256_matches_nist_vectors() {
        assert_eq!(
            hex_encode(&sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex_encode(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn salted_pin_hash_and_plaintext_migration() {
        let rec = hash_pin_record("4821");
        assert!(rec.starts_with("sha256$"));
        assert!(!rec.contains("4821"));
        assert!(verify_pin_against_record(&rec, "4821"));
        assert!(!verify_pin_against_record(&rec, "0000"));
        assert!(!verify_pin_against_record(&rec, ""));

        let tmp = std::env::temp_dir().join("gaia_test_pin_migrate.txt");
        let _ = std::fs::remove_file(&tmp);
        std::fs::write(&tmp, "7391\n").unwrap();

        let migrated = load_or_migrate_pin_file(&tmp).expect("migrated record");
        assert!(migrated.starts_with("sha256$"));
        let disk_after = std::fs::read_to_string(&tmp).unwrap();
        assert!(disk_after.trim().starts_with("sha256$"));
        assert!(!disk_after.contains("7391"));
        assert!(verify_pin_against_record(&migrated, "7391"));
        assert!(!verify_pin_against_record(&migrated, "1234"));
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn session_token_is_random_not_pin_and_revocable() {
        let tok = create_session();
        assert_eq!(tok.len(), 32);
        assert_ne!(tok, "1234");
        assert!(validate_session(&tok));
        assert!(!validate_session("1234"));
        revoke_session(&tok);
        assert!(!validate_session(&tok));
    }

    #[test]
    fn rate_limiter_blocks_on_sixth_attempt_and_recovers_after_window() {
        let mut rl = AuthRateLimiter::new();
        let ip = IpAddr::V4(Ipv4Addr::new(192, 168, 2, 55));
        let t0 = Instant::now();

        for i in 1..=5 {
            assert!(!rl.is_limited_at(ip, t0), "should allow attempt {i}");
            assert_eq!(rl.record_failure_at(ip, t0), i);
        }
        // 6e essai -> bloqué (429)
        assert!(rl.is_limited_at(ip, t0 + Duration::from_secs(10)));
        // Après 61s -> fenêtre expirée
        assert!(!rl.is_limited_at(ip, t0 + Duration::from_secs(61)));
    }

    #[test]
    fn pairing_token_is_single_use_and_mints_valid_session() {
        let pair = issue_pairing_token();
        assert_eq!(pair.len(), 12);
        let session = consume_pairing_token(&pair).expect("first use must mint session");
        assert_eq!(session.len(), 32);
        assert!(validate_session(&session));
        // Second use must fail (single-use)
        assert!(consume_pairing_token(&pair).is_none());
        assert!(consume_pairing_token("invalid").is_none());
        revoke_session(&session);
    }
}
