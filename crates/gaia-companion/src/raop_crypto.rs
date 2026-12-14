//! GAIA-TV OS — Cryptographie RAOP AirPlay pur Rust (Lot 11.3).
//! Zéro dépendance externe, zéro `unsafe` :
//! - Décodage Base64 tolérant l'absence de `=` (format Apple SDP `a=rsaaeskey`, `a=aesiv`).
//! - Déchiffrement **RSA-2048 OAEP-SHA1** via théorème des restes chinois (CRT)
//!   avec la clé privée AirPort Express publique connue.
//! - Déchiffrement **AES-128-CBC** FIPS-197 conforme à la spécification RAOP
//!   (le bloc final `< 16` octets reste en clair).

use crate::ws_rfc6455::sha1_digest;
use std::sync::OnceLock;

/// Clé privée publique AirPort Express PKCS#1 (DER Base64, vérifiée CRT : `p*q == n`, `e*dp ≡ 1`, `e*dq ≡ 1`, `q*qinv ≡ 1`).
const AIRPORT_RSA_KEY_B64: &str = concat!(
    "MIIEpQIBAAKCAQEA59dE8qLieItsH1WgjrcFRKj6eUWqi+bGLOX1HL3U3GhC/j0Q",
    "g90u3sG/1CUtwC5vOYvfDmFI6oSFXi5ELabWJmT2dKHzBJKa3k9ok+8t9ucRqMd6",
    "DZHJ2YCCLlDRKSKv6kDqnw4UwPdpOMXziC/AMj3Z/lUVX1G7WSHCAWKf1zNS1eLv",
    "qr+boEjXuBOitnZ/bDzPHrTOZz0Dew0uowxf/+sG+NCK3eQJVxqcaJ/vEHKIVd2M",
    "+5qL71yJQ+87X6oV3eaYvt3zWZYD6z5vYTcrtij2VZ9Zmni/UAaHqn9JdsBWLUEp",
    "VviYnhimNVvYFZeCXg/IdTQ+x4IRdiXNv5hEewIDAQABAoIBAQDl8Axy9XfWBLmk",
    "zkEiqoSwF0PsmVrPzH9KsnwLGH+QZlvjWd8SWYGN7u1507HvhF5N3drJoVU3O14n",
    "DY4TFQAaLlJ9VM35AApXaLyY1ERrN7u9ALKd2LUwYhM7Km539O4yUFYikE2nIPsc",
    "EsA5ltpxOgUGCY7b7ez5NtD6nL1ZKauw7aNXmVAvmJTcuPxWmoktF3gDJKK2wxZu",
    "NGcJE0uFQEG4Z3BrWP7yoNuSK3dii2jmlpPHr0O/KnPQtzI3eguhe0TwUem/eYSd",
    "yzMyVx/YpwkzwtYL3sR5k0o9rKQLtvLzfAqdBxBurcizaaA/L0HIgAmOit1GJA2s",
    "aMxTVPNhAoGBAPfgv1oeZxgxmotiCcMXFEQEWflzhWYTsXrhUIuz5jFua39GLS99",
    "ZEErhLdrwj8rDDViRVJ5skOp9zFvlYAHs0xh92ji1E7V/ysnKBfsMrPkk5KSKPrn",
    "jndMoPdevWnVkgJ5jxFuNgxkOLMuG9i53B4yMvDTCRiIPMQ++N2iLDaRAoGBAO9v",
    "//mU8eVkQaoANf0ZoMjW8CN4xwWA2cSEIHkd9AfFkftuv8oyLDCG3ZAf0vrhrrtk",
    "rfa7ef+AUb69DNggq4mHQAYBp7L+k5DKzJrKuO0r+R0YbY9pZD1+/g9dVt91d6LQ",
    "NepUE/yY2PP5CNoFmjedpLHMOPFdVgqDzDFxU8hLAoGBANDrr7xAJbqBjHVwIzQ4",
    "To9pb4BNeqDndk5Qe7fT3+/H1njGaC0/rXE0Qb7q5ySgnsCb3DvAcJyRM9SJ7OKl",
    "Gt0FMSdJD5KG0XPIpAVNwgpXXH5MDJg09KHeh0kXo+QA6viFBi21y340NonnEfdf",
    "54PX4ZGS/Xac1UK+pLkBB+zRAoGAf0AY3H3qKS2lMEI4bzEFoHeK3G895pDaK3TF",
    "BVmD7fV0Zhov17fegFPMwOII8MisYm9ZfT2Z0s5Ro3s5rkt+nvLAdfC/PYPKzTLa",
    "lpGSwomSNYJcB9HNMlmhkGzc1JnLYT4iyUyx6pcZBmCd8bD0iwY/FzcgNDaUmbX9",
    "+XDvRA0CgYEAkE7pIPlE71qvfJQgoA9em0gILAuE4Pu13aKiJnfft7hIjbK+5kyb",
    "3TysZvoyDnb3HOKvInK7vXbKuU4ISgxB2bB3HcYzQMGsz1qJ2gG0N5hvJpzwwhbh",
    "XqFKA4zaaSrw622wDniAK5MlIE0tIAKKP4yxNGjoD2QYjhBGuhvkWKY="
);

/// Décodeur Base64 tolérant (ignore espaces/CRLF et l'absence de padding `=`).
pub fn base64_decode_lenient(input: &str) -> Option<Vec<u8>> {
    let mut vals: Vec<u8> = Vec::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_whitespace() || b == b'=' {
            continue;
        }
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        vals.push(v);
    }
    let mut out = Vec::with_capacity((vals.len() * 3) / 4);
    let mut i = 0usize;
    while i + 2 <= vals.len() {
        let a = vals[i] as u32;
        let b = vals[i + 1] as u32;
        out.push(((a << 2) | (b >> 4)) as u8);
        if i + 2 < vals.len() {
            let c = vals[i + 2] as u32;
            out.push((((b & 0x0F) << 4) | (c >> 2)) as u8);
            if i + 3 < vals.len() {
                let d = vals[i + 3] as u32;
                out.push((((c & 0x03) << 6) | d) as u8);
            }
        }
        i += 4;
    }
    Some(out)
}

// ─── AES-128-CBC (FIPS-197 pur Rust) ─────────────────────────────────────────

const SBOX: [u8; 256] = [
    0x63, 0x7c, 0x77, 0x7b, 0xf2, 0x6b, 0x6f, 0xc5, 0x30, 0x01, 0x67, 0x2b, 0xfe, 0xd7, 0xab, 0x76,
    0xca, 0x82, 0xc9, 0x7d, 0xfa, 0x59, 0x47, 0xf0, 0xad, 0xd4, 0xa2, 0xaf, 0x9c, 0xa4, 0x72, 0xc0,
    0xb7, 0xfd, 0x93, 0x26, 0x36, 0x3f, 0xf7, 0xcc, 0x34, 0xa5, 0xe5, 0xf1, 0x71, 0xd8, 0x31, 0x15,
    0x04, 0xc7, 0x23, 0xc3, 0x18, 0x96, 0x05, 0x9a, 0x07, 0x12, 0x80, 0xe2, 0xeb, 0x27, 0xb2, 0x75,
    0x09, 0x83, 0x2c, 0x1a, 0x1b, 0x6e, 0x5a, 0xa0, 0x52, 0x3b, 0xd6, 0xb3, 0x29, 0xe3, 0x2f, 0x84,
    0x53, 0xd1, 0x00, 0xed, 0x20, 0xfc, 0xb1, 0x5b, 0x6a, 0xcb, 0xbe, 0x39, 0x4a, 0x4c, 0x58, 0xcf,
    0xd0, 0xef, 0xaa, 0xfb, 0x43, 0x4d, 0x33, 0x85, 0x45, 0xf9, 0x02, 0x7f, 0x50, 0x3c, 0x9f, 0xa8,
    0x51, 0xa3, 0x40, 0x8f, 0x92, 0x9d, 0x38, 0xf5, 0xbc, 0xb6, 0xda, 0x21, 0x10, 0xff, 0xf3, 0xd2,
    0xcd, 0x0c, 0x13, 0xec, 0x5f, 0x97, 0x44, 0x17, 0xc4, 0xa7, 0x7e, 0x3d, 0x64, 0x5d, 0x19, 0x73,
    0x60, 0x81, 0x4f, 0xdc, 0x22, 0x2a, 0x90, 0x88, 0x46, 0xee, 0xb8, 0x14, 0xde, 0x5e, 0x0b, 0xdb,
    0xe0, 0x32, 0x3a, 0x0a, 0x49, 0x06, 0x24, 0x5c, 0xc2, 0xd3, 0xac, 0x62, 0x91, 0x95, 0xe4, 0x79,
    0xe7, 0xc8, 0x37, 0x6d, 0x8d, 0xd5, 0x4e, 0xa9, 0x6c, 0x56, 0xf4, 0xea, 0x65, 0x7a, 0xae, 0x08,
    0xba, 0x78, 0x25, 0x2e, 0x1c, 0xa6, 0xb4, 0xc6, 0xe8, 0xdd, 0x74, 0x1f, 0x4b, 0xbd, 0x8b, 0x8a,
    0x70, 0x3e, 0xb5, 0x66, 0x48, 0x03, 0xf6, 0x0e, 0x61, 0x35, 0x57, 0xb9, 0x86, 0xc1, 0x1d, 0x9e,
    0xe1, 0xf8, 0x98, 0x11, 0x69, 0xd9, 0x8e, 0x94, 0x9b, 0x1e, 0x87, 0xe9, 0xce, 0x55, 0x28, 0xdf,
    0x8c, 0xa1, 0x89, 0x0d, 0xbf, 0xe6, 0x42, 0x68, 0x41, 0x99, 0x2d, 0x0f, 0xb0, 0x54, 0xbb, 0x16,
];

const INV_SBOX: [u8; 256] = [
    0x52, 0x09, 0x6a, 0xd5, 0x30, 0x36, 0xa5, 0x38, 0xbf, 0x40, 0xa3, 0x9e, 0x81, 0xf3, 0xd7, 0xfb,
    0x7c, 0xe3, 0x39, 0x82, 0x9b, 0x2f, 0xff, 0x87, 0x34, 0x8e, 0x43, 0x44, 0xc4, 0xde, 0xe9, 0xcb,
    0x54, 0x7b, 0x94, 0x32, 0xa6, 0xc2, 0x23, 0x3d, 0xee, 0x4c, 0x95, 0x0b, 0x42, 0xfa, 0xc3, 0x4e,
    0x08, 0x2e, 0xa1, 0x66, 0x28, 0xd9, 0x24, 0xb2, 0x76, 0x5b, 0xa2, 0x49, 0x6d, 0x8b, 0xd1, 0x25,
    0x72, 0xf8, 0xf6, 0x64, 0x86, 0x68, 0x98, 0x16, 0xd4, 0xa4, 0x5c, 0xcc, 0x5d, 0x65, 0xb6, 0x92,
    0x6c, 0x70, 0x48, 0x50, 0xfd, 0xed, 0xb9, 0xda, 0x5e, 0x15, 0x46, 0x57, 0xa7, 0x8d, 0x9d, 0x84,
    0x90, 0xd8, 0xab, 0x00, 0x8c, 0xbc, 0xd3, 0x0a, 0xf7, 0xe4, 0x58, 0x05, 0xb8, 0xb3, 0x45, 0x06,
    0xd0, 0x2c, 0x1e, 0x8f, 0xca, 0x3f, 0x0f, 0x02, 0xc1, 0xaf, 0xbd, 0x03, 0x01, 0x13, 0x8a, 0x6b,
    0x3a, 0x91, 0x11, 0x41, 0x4f, 0x67, 0xdc, 0xea, 0x97, 0xf2, 0xcf, 0xce, 0xf0, 0xb4, 0xe6, 0x73,
    0x96, 0xac, 0x74, 0x22, 0xe7, 0xad, 0x35, 0x85, 0xe2, 0xf9, 0x37, 0xe8, 0x1c, 0x75, 0xdf, 0x6e,
    0x47, 0xf1, 0x1a, 0x71, 0x1d, 0x29, 0xc5, 0x89, 0x6f, 0xb7, 0x62, 0x0e, 0xaa, 0x18, 0xbe, 0x1b,
    0xfc, 0x56, 0x3e, 0x4b, 0xc6, 0xd2, 0x79, 0x20, 0x9a, 0xdb, 0xc0, 0xfe, 0x78, 0xcd, 0x5a, 0xf4,
    0x1f, 0xdd, 0xa8, 0x33, 0x88, 0x07, 0xc7, 0x31, 0xb1, 0x12, 0x10, 0x59, 0x27, 0x80, 0xec, 0x5f,
    0x60, 0x51, 0x7f, 0xa9, 0x19, 0xb5, 0x4a, 0x0d, 0x2d, 0xe5, 0x7a, 0x9f, 0x93, 0xc9, 0x9c, 0xef,
    0xa0, 0xe0, 0x3b, 0x4d, 0xae, 0x2a, 0xf5, 0xb0, 0xc8, 0xeb, 0xbb, 0x3c, 0x83, 0x53, 0x99, 0x61,
    0x17, 0x2b, 0x04, 0x7e, 0xba, 0x77, 0xd6, 0x26, 0xe1, 0x69, 0x14, 0x63, 0x55, 0x21, 0x0c, 0x7d,
];

const RCON: [u8; 10] = [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36];

#[inline]
fn xtime(x: u8) -> u8 {
    (x << 1) ^ if (x & 0x80) != 0 { 0x1b } else { 0 }
}

#[inline]
fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut res = 0u8;
    for _ in 0..8 {
        if (b & 1) != 0 {
            res ^= a;
        }
        a = xtime(a);
        b >>= 1;
    }
    res
}

#[derive(Clone)]
pub struct Aes128 {
    rk: [[u8; 16]; 11],
}

impl Aes128 {
    pub fn new(key: &[u8; 16]) -> Self {
        let mut rk = [[0u8; 16]; 11];
        rk[0] = *key;
        for r in 1..=10 {
            let prev = rk[r - 1];
            let mut cur = [0u8; 16];
            // RotWord + SubWord + Rcon
            cur[0] = prev[0] ^ SBOX[prev[13] as usize] ^ RCON[r - 1];
            cur[1] = prev[1] ^ SBOX[prev[14] as usize];
            cur[2] = prev[2] ^ SBOX[prev[15] as usize];
            cur[3] = prev[3] ^ SBOX[prev[12] as usize];
            for i in 4..16 {
                cur[i] = prev[i] ^ cur[i - 4];
            }
            rk[r] = cur;
        }
        Self { rk }
    }

    pub fn encrypt_block(&self, block: &[u8; 16]) -> [u8; 16] {
        let mut s = *block;
        for i in 0..16 {
            s[i] ^= self.rk[0][i];
        }
        for (r, rk_r) in self.rk.iter().enumerate().skip(1) {
            for b in &mut s {
                *b = SBOX[*b as usize];
            }
            // ShiftRows
            s = [
                s[0], s[5], s[10], s[15],
                s[4], s[9], s[14], s[3],
                s[8], s[13], s[2], s[7],
                s[12], s[1], s[6], s[11],
            ];
            if r < 10 {
                for c in 0..4 {
                    let i = c * 4;
                    let (a0, a1, a2, a3) = (s[i], s[i + 1], s[i + 2], s[i + 3]);
                    s[i] = gf_mul(a0, 2) ^ gf_mul(a1, 3) ^ a2 ^ a3;
                    s[i + 1] = a0 ^ gf_mul(a1, 2) ^ gf_mul(a2, 3) ^ a3;
                    s[i + 2] = a0 ^ a1 ^ gf_mul(a2, 2) ^ gf_mul(a3, 3);
                    s[i + 3] = gf_mul(a0, 3) ^ a1 ^ a2 ^ gf_mul(a3, 2);
                }
            }
            for i in 0..16 {
                s[i] ^= rk_r[i];
            }
        }
        s
    }

    pub fn decrypt_block(&self, block: &[u8; 16]) -> [u8; 16] {
        let mut s = *block;
        for i in 0..16 {
            s[i] ^= self.rk[10][i];
        }
        for r in (0..10).rev() {
            // InvShiftRows
            s = [
                s[0], s[13], s[10], s[7],
                s[4], s[1], s[14], s[11],
                s[8], s[5], s[2], s[15],
                s[12], s[9], s[6], s[3],
            ];
            for b in &mut s {
                *b = INV_SBOX[*b as usize];
            }
            for i in 0..16 {
                s[i] ^= self.rk[r][i];
            }
            if r > 0 {
                for c in 0..4 {
                    let i = c * 4;
                    let (a0, a1, a2, a3) = (s[i], s[i + 1], s[i + 2], s[i + 3]);
                    s[i] = gf_mul(a0, 14) ^ gf_mul(a1, 11) ^ gf_mul(a2, 13) ^ gf_mul(a3, 9);
                    s[i + 1] = gf_mul(a0, 9) ^ gf_mul(a1, 14) ^ gf_mul(a2, 11) ^ gf_mul(a3, 13);
                    s[i + 2] = gf_mul(a0, 13) ^ gf_mul(a1, 9) ^ gf_mul(a2, 14) ^ gf_mul(a3, 11);
                    s[i + 3] = gf_mul(a0, 11) ^ gf_mul(a1, 13) ^ gf_mul(a2, 9) ^ gf_mul(a3, 14);
                }
            }
        }
        s
    }

    /// Déchiffrement AES-128-CBC en place conforme RAOP :
    /// déchiffre tous les blocs complets de 16 octets ; les octets restants (`len % 16`) restent en clair.
    pub fn cbc_decrypt_raop(&self, iv: &[u8; 16], data: &mut [u8]) {
        let mut prev = *iv;
        let full_blocks = data.len() / 16;
        for b in 0..full_blocks {
            let off = b * 16;
            let mut ct = [0u8; 16];
            ct.copy_from_slice(&data[off..off + 16]);
            let mut pt = self.decrypt_block(&ct);
            for i in 0..16 {
                pt[i] ^= prev[i];
            }
            data[off..off + 16].copy_from_slice(&pt);
            prev = ct;
        }
    }

    /// Chiffrement AES-128-CBC en place conforme RAOP (blocs complets 16 octets, reste en clair).
    pub fn cbc_encrypt_raop(&self, iv: &[u8; 16], data: &mut [u8]) {
        let mut prev = *iv;
        let full_blocks = data.len() / 16;
        for b in 0..full_blocks {
            let off = b * 16;
            let mut block = [0u8; 16];
            for i in 0..16 {
                block[i] = data[off + i] ^ prev[i];
            }
            let ct = self.encrypt_block(&block);
            data[off..off + 16].copy_from_slice(&ct);
            prev = ct;
        }
    }
}

// ─── BigUint minimal (base 2^32, little-endian) pour RSA-2048 CRT ────────────

#[derive(Clone, Debug, PartialEq, Eq)]
struct BigUint {
    limbs: Vec<u32>,
}

impl BigUint {
    fn zero() -> Self {
        Self { limbs: Vec::new() }
    }

    fn one() -> Self {
        Self { limbs: vec![1] }
    }

    fn trim(&mut self) {
        while self.limbs.last() == Some(&0) {
            self.limbs.pop();
        }
    }

    fn from_be_bytes(bytes: &[u8]) -> Self {
        let mut limbs = Vec::with_capacity(bytes.len().div_ceil(4));
        let mut i = bytes.len();
        while i > 0 {
            let start = i.saturating_sub(4);
            let mut w = 0u32;
            for &b in &bytes[start..i] {
                w = (w << 8) | (b as u32);
            }
            limbs.push(w);
            i = start;
        }
        let mut res = Self { limbs };
        res.trim();
        res
    }

    fn to_be_bytes_padded(&self, len: usize) -> Vec<u8> {
        let mut out = vec![0u8; len];
        for (idx, &w) in self.limbs.iter().enumerate() {
            let base = idx * 4;
            for b in 0..4 {
                let pos = base + b;
                if pos < len {
                    out[len - 1 - pos] = ((w >> (b * 8)) & 0xFF) as u8;
                }
            }
        }
        out
    }

    fn bit_len(&self) -> usize {
        match self.limbs.last() {
            None => 0,
            Some(&top) => (self.limbs.len() - 1) * 32 + (32 - top.leading_zeros() as usize),
        }
    }

    fn get_bit(&self, bit: usize) -> bool {
        let idx = bit / 32;
        if idx >= self.limbs.len() {
            return false;
        }
        ((self.limbs[idx] >> (bit % 32)) & 1) != 0
    }

    fn cmp_val(&self, other: &Self) -> std::cmp::Ordering {
        let a = self.limbs.len();
        let b = other.limbs.len();
        if a != b {
            return a.cmp(&b);
        }
        for i in (0..a).rev() {
            if self.limbs[i] != other.limbs[i] {
                return self.limbs[i].cmp(&other.limbs[i]);
            }
        }
        std::cmp::Ordering::Equal
    }

    fn add(&self, other: &Self) -> Self {
        let n = self.limbs.len().max(other.limbs.len());
        let mut out = Vec::with_capacity(n + 1);
        let mut carry = 0u64;
        for i in 0..n {
            let a = *self.limbs.get(i).unwrap_or(&0) as u64;
            let b = *other.limbs.get(i).unwrap_or(&0) as u64;
            let s = a + b + carry;
            out.push(s as u32);
            carry = s >> 32;
        }
        if carry != 0 {
            out.push(carry as u32);
        }
        Self { limbs: out }
    }

    fn sub_unchecked(&self, other: &Self) -> Self {
        let mut out = Vec::with_capacity(self.limbs.len());
        let mut borrow = 0i64;
        for (i, &limb_a) in self.limbs.iter().enumerate() {
            let a = limb_a as i64;
            let b = *other.limbs.get(i).unwrap_or(&0) as i64;
            let mut d = a - b - borrow;
            if d < 0 {
                d += 1i64 << 32;
                borrow = 1;
            } else {
                borrow = 0;
            }
            out.push(d as u32);
        }
        let mut r = Self { limbs: out };
        r.trim();
        r
    }

    fn shl1_add_bit(&mut self, bit: bool) {
        let mut carry = if bit { 1u32 } else { 0u32 };
        for limb in &mut self.limbs {
            let next_carry = *limb >> 31;
            *limb = (*limb << 1) | carry;
            carry = next_carry;
        }
        if carry != 0 {
            self.limbs.push(carry);
        }
    }

    fn mul(&self, other: &Self) -> Self {
        if self.limbs.is_empty() || other.limbs.is_empty() {
            return Self::zero();
        }
        let mut out = vec![0u32; self.limbs.len() + other.limbs.len()];
        for (i, &a) in self.limbs.iter().enumerate() {
            let mut carry = 0u64;
            let a64 = a as u64;
            for (j, &b) in other.limbs.iter().enumerate() {
                let prod = a64 * (b as u64) + (out[i + j] as u64) + carry;
                out[i + j] = prod as u32;
                carry = prod >> 32;
            }
            out[i + other.limbs.len()] = carry as u32;
        }
        let mut r = Self { limbs: out };
        r.trim();
        r
    }

    fn rem(&self, modulus: &Self) -> Self {
        if modulus.limbs.is_empty() || self.cmp_val(modulus) == std::cmp::Ordering::Less {
            return self.clone();
        }
        let mut r = Self::zero();
        for bit in (0..self.bit_len()).rev() {
            r.shl1_add_bit(self.get_bit(bit));
            if r.cmp_val(modulus) != std::cmp::Ordering::Less {
                r = r.sub_unchecked(modulus);
            }
        }
        r
    }

    fn modpow(&self, exp: &Self, modulus: &Self) -> Self {
        if modulus.limbs.is_empty() {
            return Self::zero();
        }
        let mut result = Self::one();
        let mut base = self.rem(modulus);
        let bits = exp.bit_len();
        for bit in 0..bits {
            if exp.get_bit(bit) {
                result = result.mul(&base).rem(modulus);
            }
            if bit + 1 < bits {
                base = base.mul(&base).rem(modulus);
            }
        }
        result
    }
}

struct RsaCrtKey {
    #[cfg(test)]
    n: BigUint,
    #[cfg(test)]
    e: BigUint,
    p: BigUint,
    q: BigUint,
    dp: BigUint,
    dq: BigUint,
    qinv: BigUint,
    modulus_len: usize,
}

fn read_der_len(buf: &[u8], pos: &mut usize) -> Option<usize> {
    let first = *buf.get(*pos)?;
    *pos += 1;
    if (first & 0x80) == 0 {
        return Some(first as usize);
    }
    let n = (first & 0x7F) as usize;
    if n == 0 || n > 4 || *pos + n > buf.len() {
        return None;
    }
    let mut len = 0usize;
    for _ in 0..n {
        len = (len << 8) | (buf[*pos] as usize);
        *pos += 1;
    }
    Some(len)
}

fn parse_pkcs1_der(der: &[u8]) -> Option<RsaCrtKey> {
    let mut pos = 0usize;
    if *der.get(pos)? != 0x30 {
        return None;
    }
    pos += 1;
    let seq_len = read_der_len(der, &mut pos)?;
    let end = pos.checked_add(seq_len)?.min(der.len());
    let mut ints: Vec<BigUint> = Vec::with_capacity(9);
    while pos < end && ints.len() < 9 {
        if *der.get(pos)? != 0x02 {
            return None;
        }
        pos += 1;
        let len = read_der_len(der, &mut pos)?;
        let slice = der.get(pos..pos + len)?;
        ints.push(BigUint::from_be_bytes(slice));
        pos += len;
    }
    if ints.len() < 9 {
        return None;
    }
    let modulus_len = ints[1].bit_len().div_ceil(8);
    Some(RsaCrtKey {
        #[cfg(test)]
        n: ints[1].clone(),
        #[cfg(test)]
        e: ints[2].clone(),
        p: ints[4].clone(),
        q: ints[5].clone(),
        dp: ints[6].clone(),
        dq: ints[7].clone(),
        qinv: ints[8].clone(),
        modulus_len,
    })
}

fn airport_key() -> &'static RsaCrtKey {
    static KEY: OnceLock<RsaCrtKey> = OnceLock::new();
    KEY.get_or_init(|| {
        let der = base64_decode_lenient(AIRPORT_RSA_KEY_B64).expect("valid AirPort key base64");
        parse_pkcs1_der(&der).expect("valid AirPort PKCS#1 DER")
    })
}

impl RsaCrtKey {
    /// Déchiffrement brut RSA-CRT (`m = c^d mod n` via `p`, `q`, `dp`, `dq`, `qinv`).
    fn decrypt_raw(&self, ciphertext: &[u8]) -> Vec<u8> {
        let c = BigUint::from_be_bytes(ciphertext);
        let m1 = c.rem(&self.p).modpow(&self.dp, &self.p);
        let m2 = c.rem(&self.q).modpow(&self.dq, &self.q);
        let m2_mod_p = m2.rem(&self.p);
        let diff = if m1.cmp_val(&m2_mod_p) != std::cmp::Ordering::Less {
            m1.sub_unchecked(&m2_mod_p)
        } else {
            m1.add(&self.p).sub_unchecked(&m2_mod_p)
        };
        let h = self.qinv.mul(&diff).rem(&self.p);
        let m = m2.add(&h.mul(&self.q));
        m.to_be_bytes_padded(self.modulus_len)
    }

    #[cfg(test)]
    fn encrypt_raw(&self, plaintext: &[u8]) -> Vec<u8> {
        let m = BigUint::from_be_bytes(plaintext);
        let c = m.modpow(&self.e, &self.n);
        c.to_be_bytes_padded(self.modulus_len)
    }
}

/// MGF1-SHA1 (RFC 8017 Annexe B.2.1).
fn mgf1_sha1(seed: &[u8], out_len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(out_len);
    let mut counter: u32 = 0;
    let mut buf = Vec::with_capacity(seed.len() + 4);
    while out.len() < out_len {
        buf.clear();
        buf.extend_from_slice(seed);
        buf.extend_from_slice(&counter.to_be_bytes());
        let digest = sha1_digest(&buf);
        let take = (out_len - out.len()).min(20);
        out.extend_from_slice(&digest[..take]);
        counter = counter.wrapping_add(1);
    }
    out
}

/// Déchiffrement RFC 8017 RSAES-OAEP-SHA1 avec la clé privée AirPort Express.
pub fn rsa_oaep_sha1_decrypt_airport(ciphertext: &[u8]) -> Option<Vec<u8>> {
    let key = airport_key();
    let k = key.modulus_len;
    let h_len = 20usize;
    if ciphertext.len() != k || k < 2 * h_len + 2 {
        return None;
    }
    let em = key.decrypt_raw(ciphertext);
    if em.len() != k || em[0] != 0x00 {
        return None;
    }
    let masked_seed = &em[1..1 + h_len];
    let masked_db = &em[1 + h_len..];

    let seed_mask = mgf1_sha1(masked_db, h_len);
    let mut seed = [0u8; 20];
    for i in 0..h_len {
        seed[i] = masked_seed[i] ^ seed_mask[i];
    }

    let db_mask = mgf1_sha1(&seed, masked_db.len());
    let mut db = vec![0u8; masked_db.len()];
    for i in 0..db.len() {
        db[i] = masked_db[i] ^ db_mask[i];
    }

    let l_hash = sha1_digest(b"");
    if db[..h_len] != l_hash {
        return None;
    }
    let mut idx = h_len;
    while idx < db.len() && db[idx] == 0x00 {
        idx += 1;
    }
    if idx >= db.len() || db[idx] != 0x01 {
        return None;
    }
    Some(db[idx + 1..].to_vec())
}

/// Déchiffre la clé AES-128 issue de la ligne SDP `a=rsaaeskey:<base64>`.
pub fn decrypt_sdp_rsaaeskey(b64_rsaaeskey: &str) -> Option<[u8; 16]> {
    let ct = base64_decode_lenient(b64_rsaaeskey)?;
    let pt = rsa_oaep_sha1_decrypt_airport(&ct)?;
    if pt.len() != 16 {
        return None;
    }
    let mut key = [0u8; 16];
    key.copy_from_slice(&pt);
    Some(key)
}

/// Décode le vecteur d'initialisation AES-128 issu de `a=aesiv:<base64>`.
pub fn decode_sdp_aesiv(b64_aesiv: &str) -> Option<[u8; 16]> {
    let bytes = base64_decode_lenient(b64_aesiv)?;
    if bytes.len() != 16 {
        return None;
    }
    let mut iv = [0u8; 16];
    iv.copy_from_slice(&bytes);
    Some(iv)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aes128_matches_nist_fips197_appendix_c1() {
        let key: [u8; 16] = [
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07,
            0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f,
        ];
        let pt: [u8; 16] = [
            0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77,
            0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff,
        ];
        let expected_ct: [u8; 16] = [
            0x69, 0xc4, 0xe0, 0xd8, 0x6a, 0x7b, 0x04, 0x30,
            0xd8, 0xcd, 0xb7, 0x80, 0x70, 0xb4, 0xc5, 0x5a,
        ];
        let aes = Aes128::new(&key);
        let ct = aes.encrypt_block(&pt);
        assert_eq!(ct, expected_ct);
        assert_eq!(aes.decrypt_block(&ct), pt);
    }

    #[test]
    fn aes128_cbc_raop_preserves_unaligned_tail_and_roundtrips() {
        let key = [0x2bu8, 0x7e, 0x15, 0x16, 0x28, 0xae, 0xd2, 0xa6, 0xab, 0xf7, 0x15, 0x88, 0x09, 0xcf, 0x4f, 0x3c];
        let iv = [0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f];
        let aes = Aes128::new(&key);
        // 37 octets = 2 blocs complets (32 octets chiffrés) + 5 octets finaux laissés en clair (spec RAOP)
        let original: Vec<u8> = (0u8..37).collect();
        let mut buf = original.clone();
        aes.cbc_encrypt_raop(&iv, &mut buf);
        assert_ne!(&buf[..32], &original[..32]);
        assert_eq!(&buf[32..], &original[32..]);

        aes.cbc_decrypt_raop(&iv, &mut buf);
        assert_eq!(buf, original);
    }

    #[test]
    fn airport_rsa2048_oaep_sha1_decrypts_aes_key_and_alac_payload() {
        let key = airport_key();
        assert_eq!(key.modulus_len, 256);
        assert_eq!(key.p.mul(&key.q), key.n);

        // Chiffre une clé AES-128 comme un iPhone (RSAES-OAEP-SHA1 avec la clé publique AirPort)
        let session_aes_key: [u8; 16] = *b"GAIA_RAOP_AES128";
        let seed: [u8; 20] = [0x42u8; 20];
        let l_hash = sha1_digest(b"");
        let db_len = key.modulus_len - 20 - 1;
        let mut db = vec![0u8; db_len];
        db[..20].copy_from_slice(&l_hash);
        db[db_len - 16 - 1] = 0x01;
        db[db_len - 16..].copy_from_slice(&session_aes_key);

        let db_mask = mgf1_sha1(&seed, db_len);
        let masked_db: Vec<u8> = db.iter().zip(db_mask.iter()).map(|(a, b)| a ^ b).collect();
        let seed_mask = mgf1_sha1(&masked_db, 20);
        let masked_seed: Vec<u8> = seed.iter().zip(seed_mask.iter()).map(|(a, b)| a ^ b).collect();

        let mut em = Vec::with_capacity(key.modulus_len);
        em.push(0x00);
        em.extend_from_slice(&masked_seed);
        em.extend_from_slice(&masked_db);
        let ciphertext = key.encrypt_raw(&em);

        // Déchiffrement via la clé privée AirPort CRT
        let decrypted = rsa_oaep_sha1_decrypt_airport(&ciphertext).expect("OAEP decrypt ok");
        assert_eq!(decrypted.as_slice(), &session_aes_key);

        // Chiffre ensuite un paquet PCM L16/44100/2 en AES-128-CBC RAOP et vérifie le déchiffrement exact
        let iv = [0x11u8; 16];
        let aes = Aes128::new(&session_aes_key);
        let mut rtp_payload = vec![0x12u8, 0x34, 0xFE, 0xDC, 0x00, 0x7F, 0x80, 0x01].repeat(5);
        let expected_pcm = rtp_payload.clone();
        aes.cbc_encrypt_raop(&iv, &mut rtp_payload);
        assert_ne!(rtp_payload, expected_pcm);

        aes.cbc_decrypt_raop(&iv, &mut rtp_payload);
        assert_eq!(rtp_payload, expected_pcm);
    }
}
