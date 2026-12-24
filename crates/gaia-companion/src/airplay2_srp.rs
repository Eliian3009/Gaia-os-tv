//! GAIA-TV OS — AirPlay 2 / HomeKit **SRP-6a RFC 5054 (3072 bits, `g = 5`)** & **SHA-512 FIPS 180-4**.
//! 100 % Rust pur (`std` uniquement, zéro dépendance externe).
//! - SHA-512 validé sur le vecteur NIST officiel (`"abc"`).
//! - Groupe sûr RFC 5054 Annexe A / RFC 3526 Groupe 15 (3072 bits, `p` et `(p-1)/2` premiers).
//! - Protocole Apple HAP R2 §5.6 :
//!   - `k = H(N || pad_384(g))`
//!   - `x = H(salt || H(username || ":" || pin))`
//!   - `v = g^x mod N`, `B = (k*v + g^b) mod N`
//!   - `u = H(pad_384(A) || pad_384(B))` (rejette `A mod N == 0`)
//!   - `S = (A * v^u)^b mod N`, `K = H(S)` (64 octets)
//!   - `M1 = H((H(N) XOR H(g)) || H(username) || salt || pad_384(A) || pad_384(B) || K)`
//!   - `M2 = H(pad_384(A) || M1 || K)`

/// Taille en octets du module premier `N` (3072 bits = 384 octets).
pub const SRP_MODULUS_BYTES: usize = 384;

/// Générateur du groupe SRP-6a Apple HAP R2 / AirPlay 2.
pub const SRP_GENERATOR: u8 = 5;

/// Premier sûr RFC 5054 Annexe A (3072 bits, hexadécimal).
const RFC5054_3072_HEX: &str = concat!(
    "FFFFFFFFFFFFFFFFC90FDAA22168C234C4C6628B80DC1CD129024E088A67CC74",
    "020BBEA63B139B22514A08798E3404DDEF9519B3CD3A431B302B0A6DF25F1437",
    "4FE1356D6D51C245E485B576625E7EC6F44C42E9A637ED6B0BFF5CB6F406B7ED",
    "EE386BFB5A899FA5AE9F24117C4B1FE649286651ECE45B3DC2007CB8A163BF05",
    "98DA48361C55D39A69163FA8FD24CF5F83655D23DCA3AD961C62F356208552BB",
    "9ED529077096966D670C354E4ABC9804F1746C08CA18217C32905E462E36CE3B",
    "E39E772C180E86039B2783A2EC07A28FB5C55DF06F4C52C9DE2BCBF695581718",
    "3995497CEA956AE515D2261898FA051015728E5A8AAAC42DAD33170D04507A33",
    "A85521ABDF1CBA64ECFB850458DBEF0A8AEA71575D060C7DB3970F85A6E1E4C7",
    "ABF5AE8CDB0933D71E8C94E04A25619DCEE3D2261AD2EE6BF12FFA06D98A0864",
    "D87602733EC86A64521F2B18177B200CBBE117577A615D6C770988C0BAD946E2",
    "08E24FA074E5AB3143DB5BFCE0FD108E4B82D120A93AD2CAFFFFFFFFFFFFFFFF",
);

// ============================================================================
// 1. FIPS 180-4 — SHA-512
// ============================================================================

const K512: [u64; 80] = [
    0x428a2f98d728ae22, 0x7137449123ef65cd, 0xb5c0fbcfec4d3b2f, 0xe9b5dba58189dbbc,
    0x3956c25bf348b538, 0x59f111f1b605d019, 0x923f82a4af194f9b, 0xab1c5ed5da6d8118,
    0xd807aa98a3030242, 0x12835b0145706fbe, 0x243185be4ee4b28c, 0x550c7dc3d5ffb4e2,
    0x72be5d74f27b896f, 0x80deb1fe3b1696b1, 0x9bdc06a725c71235, 0xc19bf174cf692694,
    0xe49b69c19ef14ad2, 0xefbe4786384f25e3, 0x0fc19dc68b8cd5b5, 0x240ca1cc77ac9c65,
    0x2de92c6f592b0275, 0x4a7484aa6ea6e483, 0x5cb0a9dcbd41fbd4, 0x76f988da831153b5,
    0x983e5152ee66dfab, 0xa831c66d2db43210, 0xb00327c898fb213f, 0xbf597fc7beef0ee4,
    0xc6e00bf33da88fc2, 0xd5a79147930aa725, 0x06ca6351e003826f, 0x142929670a0e6e70,
    0x27b70a8546d22ffc, 0x2e1b21385c26c926, 0x4d2c6dfc5ac42aed, 0x53380d139d95b3df,
    0x650a73548baf63de, 0x766a0abb3c77b2a8, 0x81c2c92e47edaee6, 0x92722c851482353b,
    0xa2bfe8a14cf10364, 0xa81a664bbc423001, 0xc24b8b70d0f89791, 0xc76c51a30654be30,
    0xd192e819d6ef5218, 0xd69906245565a910, 0xf40e35855771202a, 0x106aa07032bbd1b8,
    0x19a4c116b8d2d0c8, 0x1e376c085141ab53, 0x2748774cdf8eeb99, 0x34b0bcb5e19b48a8,
    0x391c0cb3c5c95a63, 0x4ed8aa4ae3418acb, 0x5b9cca4f7763e373, 0x682e6ff3d6b2b8a3,
    0x748f82ee5defb2fc, 0x78a5636f43172f60, 0x84c87814a1f0ab72, 0x8cc702081a6439ec,
    0x90befffa23631e28, 0xa4506cebde82bde9, 0xbef9a3f7b2c67915, 0xc67178f2e372532b,
    0xca273eceea26619c, 0xd186b8c721c0c207, 0xeada7dd6cde0eb1e, 0xf57d4f7fee6ed178,
    0x06f067aa72176fba, 0x0a637dc5a2c898a6, 0x113f9804bef90dae, 0x1b710b35131c471b,
    0x28db77f523047d84, 0x32caab7b40c72493, 0x3c9ebe0a15c9bebc, 0x431d67c49c100d4c,
    0x4cc5d4becb3e42b6, 0x597f299cfc657e2a, 0x5fcb6fab3ad6faec, 0x6c44198c4a475817,
];

/// Calcule l'empreinte SHA-512 (64 octets, FIPS 180-4).
pub fn sha512(data: &[u8]) -> [u8; 64] {
    let mut h: [u64; 8] = [
        0x6a09e667f3bcc908, 0xbb67ae8584caa73b, 0x3c6ef372fe94f82b, 0xa54ff53a5f1d36f1,
        0x510e527fade682d1, 0x9b05688c2b3e6c1f, 0x1f83d9abfb41bd6b, 0x5be0cd19137e2179,
    ];
    let bit_len = (data.len() as u128) * 8;
    let mut padded = Vec::with_capacity(data.len() + 144);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 128) != 112 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for block in padded.as_chunks::<128>().0 {
        let mut w = [0u64; 80];
        for i in 0..16 {
            w[i] = u64::from_be_bytes(block[8 * i..8 * i + 8].try_into().unwrap());
        }
        for i in 16..80 {
            let s0 = w[i - 15].rotate_right(1) ^ w[i - 15].rotate_right(8) ^ (w[i - 15] >> 7);
            let s1 = w[i - 2].rotate_right(19) ^ w[i - 2].rotate_right(61) ^ (w[i - 2] >> 6);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..80 {
            let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K512[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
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

    let mut out = [0u8; 64];
    for i in 0..8 {
        out[8 * i..8 * i + 8].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

fn ct_eq_64(a: &[u8; 64], b: &[u8; 64]) -> bool {
    let mut diff = 0u8;
    for i in 0..64 {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

// ============================================================================
// 2. Arithmétique grand entier `BigUint` (limbs `u32` little-endian)
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
struct BigUint {
    limbs: Vec<u32>,
}

impl BigUint {
    fn from_u32(v: u32) -> Self {
        if v == 0 {
            Self { limbs: Vec::new() }
        } else {
            Self { limbs: vec![v] }
        }
    }

    fn from_be_bytes(bytes: &[u8]) -> Self {
        let mut limbs = Vec::with_capacity(bytes.len().div_ceil(4));
        for chunk in bytes.rchunks(4) {
            let mut buf = [0u8; 4];
            buf[4 - chunk.len()..].copy_from_slice(chunk);
            limbs.push(u32::from_be_bytes(buf));
        }
        let mut out = Self { limbs };
        out.trim();
        out
    }

    fn to_be_bytes_padded(&self, len: usize) -> Vec<u8> {
        let mut out = vec![0u8; len];
        let mut pos = len;
        for &limb in &self.limbs {
            let b = limb.to_be_bytes();
            for &byte in b.iter().rev() {
                if pos == 0 {
                    break;
                }
                pos -= 1;
                out[pos] = byte;
            }
        }
        out
    }

    fn trim(&mut self) {
        while self.limbs.last() == Some(&0) {
            self.limbs.pop();
        }
    }

    fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    fn bit_len(&self) -> usize {
        let Some(&top) = self.limbs.last() else {
            return 0;
        };
        (self.limbs.len() - 1) * 32 + (32 - top.leading_zeros() as usize)
    }

    fn cmp_slice(a: &[u32], b: &[u32]) -> std::cmp::Ordering {
        let mut al = a.len();
        while al > 0 && a[al - 1] == 0 {
            al -= 1;
        }
        let mut bl = b.len();
        while bl > 0 && b[bl - 1] == 0 {
            bl -= 1;
        }
        if al != bl {
            return al.cmp(&bl);
        }
        for i in (0..al).rev() {
            if a[i] != b[i] {
                return a[i].cmp(&b[i]);
            }
        }
        std::cmp::Ordering::Equal
    }

    fn add_mod(&self, other: &Self, modulus: &Self) -> Self {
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
        let mut res = Self { limbs: out };
        res.trim();
        res.rem(modulus)
    }

    fn mul(&self, other: &Self) -> Self {
        if self.is_zero() || other.is_zero() {
            return Self::from_u32(0);
        }
        let mut out = vec![0u32; self.limbs.len() + other.limbs.len()];
        for (i, &a) in self.limbs.iter().enumerate() {
            let mut carry = 0u64;
            let a64 = a as u64;
            for (j, &b) in other.limbs.iter().enumerate() {
                let cur = out[i + j] as u64 + a64 * (b as u64) + carry;
                out[i + j] = cur as u32;
                carry = cur >> 32;
            }
            out[i + other.limbs.len()] = carry as u32;
        }
        let mut res = Self { limbs: out };
        res.trim();
        res
    }

    /// Retourne `self mod modulus` via réduction limb-par-limb avec estimation `q` par dichotomie.
    fn rem(&self, modulus: &Self) -> Self {
        let mut r = self.limbs.clone();
        while r.last() == Some(&0) {
            r.pop();
        }
        let m = &modulus.limbs;
        let m_len = m.len();
        if m_len == 0 || Self::cmp_slice(&r, m) == std::cmp::Ordering::Less {
            return Self { limbs: r };
        }
        let m_top = m[m_len - 1] as u64;

        for shift in (0..=(r.len() - m_len)).rev() {
            if r.len() < shift + m_len {
                continue;
            }
            let hi = if r.len() > shift + m_len {
                r[shift + m_len] as u64
            } else {
                0
            };
            let lo = r[shift + m_len - 1] as u64;
            let num = (hi << 32) | lo;
            let mut q = (num / m_top).min(0xFFFF_FFFF) as u32;
            if q == 0 {
                continue;
            }
            // Ajuste q à la baisse au plus 2 fois (jamais d'erreur).
            loop {
                if self_sub_shifted_mul(&mut r, m, shift, q) {
                    break;
                }
                q = q.saturating_sub(1);
                if q == 0 {
                    break;
                }
            }
            while r.last() == Some(&0) {
                r.pop();
            }
        }
        while Self::cmp_slice(&r, m) != std::cmp::Ordering::Less {
            let _ = self_sub_shifted_mul(&mut r, m, 0, 1);
            while r.last() == Some(&0) {
                r.pop();
            }
        }
        Self { limbs: r }
    }

    fn mul_mod(&self, other: &Self, modulus: &Self) -> Self {
        self.mul(other).rem(modulus)
    }

    fn mod_pow(&self, exp: &Self, modulus: &Self) -> Self {
        let mut base = self.rem(modulus);
        let mut res = Self::from_u32(1);
        let total_bits = exp.bit_len();
        for bit_idx in 0..total_bits {
            let limb = exp.limbs[bit_idx / 32];
            if ((limb >> (bit_idx % 32)) & 1) != 0 {
                res = res.mul_mod(&base, modulus);
            }
            if bit_idx + 1 < total_bits {
                base = base.mul_mod(&base, modulus);
            }
        }
        res
    }
}

/// Soustrait `(m * q) << (32 * shift)` de `r` si `r >= (m * q) << (32 * shift)`.
fn self_sub_shifted_mul(r: &mut [u32], m: &[u32], shift: usize, q: u32) -> bool {
    let q64 = q as u64;
    let mut prod = vec![0u32; m.len() + 1];
    let mut carry = 0u64;
    for (i, &mv) in m.iter().enumerate() {
        let v = (mv as u64) * q64 + carry;
        prod[i] = v as u32;
        carry = v >> 32;
    }
    prod[m.len()] = carry as u32;
    let mut p_len = prod.len();
    while p_len > 0 && prod[p_len - 1] == 0 {
        p_len -= 1;
    }
    if p_len == 0 {
        return true;
    }
    if shift + p_len > r.len() {
        return false;
    }
    let r_tail_len = r.len() - shift;
    if r_tail_len < p_len {
        return false;
    }
    let mut ge = true;
    if r_tail_len == p_len {
        for i in (0..p_len).rev() {
            if r[shift + i] != prod[i] {
                ge = r[shift + i] > prod[i];
                break;
            }
        }
    }
    if !ge {
        let has_above = r[shift + p_len..].iter().any(|&v| v != 0);
        if !has_above {
            return false;
        }
    }
    let mut borrow = 0i64;
    for (i, &pv) in prod.iter().enumerate().take(p_len) {
        let idx = shift + i;
        let diff = (r[idx] as i64) - (pv as i64) - borrow;
        if diff < 0 {
            r[idx] = (diff + (1i64 << 32)) as u32;
            borrow = 1;
        } else {
            r[idx] = diff as u32;
            borrow = 0;
        }
    }
    let mut idx = shift + p_len;
    while borrow != 0 && idx < r.len() {
        let diff = (r[idx] as i64) - borrow;
        if diff < 0 {
            r[idx] = (diff + (1i64 << 32)) as u32;
            borrow = 1;
        } else {
            r[idx] = diff as u32;
            borrow = 0;
        }
        idx += 1;
    }
    true
}

fn rfc5054_n_bytes() -> Vec<u8> {
    let mut out = Vec::with_capacity(SRP_MODULUS_BYTES);
    let b = RFC5054_3072_HEX.as_bytes();
    let nib = |c: u8| match c {
        b'0'..=b'9' => c - b'0',
        b'A'..=b'F' => c - b'A' + 10,
        b'a'..=b'f' => c - b'a' + 10,
        _ => 0,
    };
    for pair in b.as_chunks::<2>().0 {
        out.push((nib(pair[0]) << 4) | nib(pair[1]));
    }
    out
}

fn srp_k(n_bytes: &[u8]) -> BigUint {
    let mut buf = Vec::with_capacity(SRP_MODULUS_BYTES * 2);
    buf.extend_from_slice(n_bytes);
    buf.resize(SRP_MODULUS_BYTES * 2 - 1, 0);
    buf.push(SRP_GENERATOR);
    BigUint::from_be_bytes(&sha512(&buf))
}

fn srp_x(salt: &[u8], username: &str, pin: &str) -> BigUint {
    let mut up = Vec::with_capacity(username.len() + 1 + pin.len());
    up.extend_from_slice(username.as_bytes());
    up.push(b':');
    up.extend_from_slice(pin.as_bytes());
    let inner = sha512(&up);
    let mut buf = Vec::with_capacity(salt.len() + 64);
    buf.extend_from_slice(salt);
    buf.extend_from_slice(&inner);
    BigUint::from_be_bytes(&sha512(&buf))
}

fn srp_u(a_pad: &[u8], b_pad: &[u8]) -> BigUint {
    let mut buf = Vec::with_capacity(SRP_MODULUS_BYTES * 2);
    buf.extend_from_slice(a_pad);
    buf.extend_from_slice(b_pad);
    BigUint::from_be_bytes(&sha512(&buf))
}

fn srp_m1(
    n_bytes: &[u8],
    username: &str,
    salt: &[u8],
    a_pad: &[u8],
    b_pad: &[u8],
    k_64: &[u8; 64],
) -> [u8; 64] {
    let hn = sha512(n_bytes);
    let hg = sha512(&[SRP_GENERATOR]);
    let mut hxor = [0u8; 64];
    for i in 0..64 {
        hxor[i] = hn[i] ^ hg[i];
    }
    let hu = sha512(username.as_bytes());
    let mut buf = Vec::with_capacity(64 + 64 + salt.len() + SRP_MODULUS_BYTES * 2 + 64);
    buf.extend_from_slice(&hxor);
    buf.extend_from_slice(&hu);
    buf.extend_from_slice(salt);
    buf.extend_from_slice(a_pad);
    buf.extend_from_slice(b_pad);
    buf.extend_from_slice(k_64);
    sha512(&buf)
}

fn srp_m2(a_pad: &[u8], m1: &[u8; 64], k_64: &[u8; 64]) -> [u8; 64] {
    let mut buf = Vec::with_capacity(SRP_MODULUS_BYTES + 64 + 64);
    buf.extend_from_slice(a_pad);
    buf.extend_from_slice(m1);
    buf.extend_from_slice(k_64);
    sha512(&buf)
}

// ============================================================================
// 3. Sessions SRP-6a Serveur & Client
// ============================================================================

#[derive(Clone, Debug)]
pub struct SrpServerSession {
    username: String,
    salt: Vec<u8>,
    n_bytes: Vec<u8>,
    n: BigUint,
    v: BigUint,
    b_priv: BigUint,
    b_pub_pad: Vec<u8>,
}

impl SrpServerSession {
    /// Initialise une session serveur SRP-6a (RFC 5054 3072 bits, `g = 5`).
    pub fn new(username: &str, pin: &str, salt: &[u8], b_seed: &[u8; 32]) -> Self {
        let n_bytes = rfc5054_n_bytes();
        let n = BigUint::from_be_bytes(&n_bytes);
        let g = BigUint::from_u32(SRP_GENERATOR as u32);
        let k = srp_k(&n_bytes);
        let x = srp_x(salt, username, pin);
        let v = g.mod_pow(&x, &n);
        let b_priv = BigUint::from_be_bytes(b_seed);
        let kv = k.mul_mod(&v, &n);
        let gb = g.mod_pow(&b_priv, &n);
        let b_pub = kv.add_mod(&gb, &n);
        let b_pub_pad = b_pub.to_be_bytes_padded(SRP_MODULUS_BYTES);
        Self {
            username: username.to_string(),
            salt: salt.to_vec(),
            n_bytes,
            n,
            v,
            b_priv,
            b_pub_pad,
        }
    }

    /// Clé publique serveur `B` (384 octets big-endian).
    pub fn public_b_bytes(&self) -> &[u8] {
        &self.b_pub_pad
    }

    /// Vérifie `(A, M1)` du client. Retourne `Ok((M2, K))` si authentifié.
    pub fn verify_client_m1(
        &self,
        a_bytes: &[u8],
        m1_bytes: &[u8],
    ) -> Result<([u8; 64], [u8; 64]), &'static str> {
        if m1_bytes.len() != 64 {
            return Err("Preuve M1 invalide");
        }
        let a_big = BigUint::from_be_bytes(a_bytes);
        let a_mod = a_big.rem(&self.n);
        if a_mod.is_zero() {
            return Err("Clé publique client A nulle modulo N");
        }
        let a_pad = a_mod.to_be_bytes_padded(SRP_MODULUS_BYTES);
        let u = srp_u(&a_pad, &self.b_pub_pad);
        let vu = self.v.mod_pow(&u, &self.n);
        let avu = a_mod.mul_mod(&vu, &self.n);
        let s = avu.mod_pow(&self.b_priv, &self.n);
        let s_pad = s.to_be_bytes_padded(SRP_MODULUS_BYTES);
        let k_64 = sha512(&s_pad);

        let expected_m1 = srp_m1(
            &self.n_bytes,
            &self.username,
            &self.salt,
            &a_pad,
            &self.b_pub_pad,
            &k_64,
        );
        let mut provided_m1 = [0u8; 64];
        provided_m1.copy_from_slice(m1_bytes);
        if !ct_eq_64(&provided_m1, &expected_m1) {
            return Err("Authentification SRP-6a refusée");
        }
        let m2 = srp_m2(&a_pad, &expected_m1, &k_64);
        Ok((m2, k_64))
    }
}

/// Résultat côté client d'un calcul SRP-6a (`A`, `M1`, `M2` attendu, clé `K`).
#[derive(Clone, Debug)]
pub struct SrpClientProof {
    pub a_pub: Vec<u8>,
    pub m1: [u8; 64],
    pub expected_m2: [u8; 64],
    pub key: [u8; 64],
}

/// Helper client SRP-6a (tests de bout en bout et interopérabilité).
pub struct SrpClientSession;

impl SrpClientSession {
    /// Calcule `SrpClientProof` (`A_384`, `M1_64`, `expected_M2_64`, `K_64`) à partir du `B` serveur.
    pub fn compute_client_m1(
        username: &str,
        pin: &str,
        salt: &[u8],
        server_b_bytes: &[u8],
        a_seed: &[u8; 32],
    ) -> Result<SrpClientProof, &'static str> {
        let n_bytes = rfc5054_n_bytes();
        let n = BigUint::from_be_bytes(&n_bytes);
        let g = BigUint::from_u32(SRP_GENERATOR as u32);
        let k = srp_k(&n_bytes);
        let x = srp_x(salt, username, pin);

        let b_big = BigUint::from_be_bytes(server_b_bytes);
        let b_mod = b_big.rem(&n);
        if b_mod.is_zero() {
            return Err("Clé publique serveur B nulle modulo N");
        }
        let b_pad = b_mod.to_be_bytes_padded(SRP_MODULUS_BYTES);

        let a_priv = BigUint::from_be_bytes(a_seed);
        let a_pub = g.mod_pow(&a_priv, &n);
        let a_pad = a_pub.to_be_bytes_padded(SRP_MODULUS_BYTES);

        let u = srp_u(&a_pad, &b_pad);
        let gx = g.mod_pow(&x, &n);
        let kgx = k.mul_mod(&gx, &n);
        // base = (B - k*g^x) mod N
        let mut base = b_mod.clone();
        while BigUint::cmp_slice(&base.limbs, &kgx.limbs) == std::cmp::Ordering::Less {
            base = base.add_raw(&n);
        }
        let base_sub = sub_ge(&base, &kgx);
        let ux = u.mul(&x);
        let exp = a_priv.add_raw(&ux);
        let s = base_sub.mod_pow(&exp, &n);
        let s_pad = s.to_be_bytes_padded(SRP_MODULUS_BYTES);
        let k_64 = sha512(&s_pad);

        let m1 = srp_m1(&n_bytes, username, salt, &a_pad, &b_pad, &k_64);
        let m2 = srp_m2(&a_pad, &m1, &k_64);
        Ok(SrpClientProof {
            a_pub: a_pad,
            m1,
            expected_m2: m2,
            key: k_64,
        })
    }
}

impl BigUint {
    fn add_raw(&self, other: &Self) -> Self {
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
        let mut res = Self { limbs: out };
        res.trim();
        res
    }
}

fn sub_ge(a: &BigUint, b: &BigUint) -> BigUint {
    let mut out = Vec::with_capacity(a.limbs.len());
    let mut borrow = 0i64;
    for (i, &av_limb) in a.limbs.iter().enumerate() {
        let av = av_limb as i64;
        let bv = *b.limbs.get(i).unwrap_or(&0) as i64;
        let diff = av - bv - borrow;
        if diff < 0 {
            out.push((diff + (1i64 << 32)) as u32);
            borrow = 1;
        } else {
            out.push(diff as u32);
            borrow = 0;
        }
    }
    let mut res = BigUint { limbs: out };
    res.trim();
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to_hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn sha512_matches_nist_abc_vector() {
        let h = sha512(b"abc");
        assert_eq!(
            to_hex(&h),
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
             2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
        );
    }

    #[test]
    fn srp6a_3072_client_server_agree_and_reject_bad_pin_or_zero_a() {
        let salt = [0x12u8; 16];
        let b_seed = [0x5Au8; 32];
        let a_seed = [0x33u8; 32];

        let server = SrpServerSession::new("Pair-Setup", "3939", &salt, &b_seed);
        assert_eq!(server.public_b_bytes().len(), SRP_MODULUS_BYTES);

        let cp =
            SrpClientSession::compute_client_m1("Pair-Setup", "3939", &salt, server.public_b_bytes(), &a_seed)
                .expect("client compute");
        let (srv_m2, k_server) = server.verify_client_m1(&cp.a_pub, &cp.m1).expect("server verify");
        assert_eq!(cp.key, k_server);
        assert_eq!(cp.expected_m2, srv_m2);

        // Wrong PIN rejected
        let bad =
            SrpClientSession::compute_client_m1("Pair-Setup", "0000", &salt, server.public_b_bytes(), &a_seed)
                .expect("bad client compute");
        assert!(server.verify_client_m1(&bad.a_pub, &bad.m1).is_err());

        // Zero A rejected
        assert!(server.verify_client_m1(&[0u8; 384], &cp.m1).is_err());
    }
}
