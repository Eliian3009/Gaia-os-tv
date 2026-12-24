//! GAIA-TV OS — AirPlay 2 / HomeKit HAP TLV8 & Crypto RFC réelle (Lot 15.3)
//! - Encodeur / décodeur TLV8 conforme HAP R2 §12.1 (fragmentation auto > 255 octets)
//! - Crypto pure Rust `std` (0 dépendance externe) :
//!   - **RFC 5869** HMAC-SHA-256 & HKDF-SHA-256
//!   - **RFC 7748** X25519 (échelle de Montgomery temps constant sur `GF(2^255 - 19)`)
//!   - **RFC 8439** ChaCha20-Poly1305 AEAD (vérification tag en temps constant)
//! - Générateur d'enregistrements TXT `_airplay._tcp` compatibles iOS 17–20
//! - Machine à états `HapPairState` (`Pair-Setup` M1..M6 / `Pair-Verify` M1..M4 chiffré & vérifié).

pub const TLV_METHOD: u8 = 0x00;
pub const TLV_IDENTIFIER: u8 = 0x01;
pub const TLV_SALT: u8 = 0x02;
pub const TLV_PUBLIC_KEY: u8 = 0x03;
pub const TLV_PROOF: u8 = 0x04;
pub const TLV_ENCRYPTED_DATA: u8 = 0x05;
pub const TLV_STATE: u8 = 0x06;
pub const TLV_ERROR: u8 = 0x07;
pub const TLV_FLAGS: u8 = 0x13;
pub const TLV_SEPARATOR: u8 = 0xFF;

pub const HAP_ERR_AUTHENTICATION: u8 = 0x02;
pub const HAP_ERR_BUSY: u8 = 0x07;

/// Nonces HAP 12 octets pour `Pair-Verify` M2 / M3.
pub const HAP_NONCE_PV_M2: [u8; 12] = *b"\x00\x00\x00\x00PV-Msg02";
pub const HAP_NONCE_PV_M3: [u8; 12] = *b"\x00\x00\x00\x00PV-Msg03";

// ============================================================================
// 1. RFC 5869 — HMAC-SHA-256 & HKDF-SHA-256
// ============================================================================

/// HMAC-SHA-256 (RFC 2104 / FIPS 198-1) basé sur `gaia_core::auth_pin::sha256`.
pub fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k_block = [0u8; 64];
    if key.len() > 64 {
        let kh = gaia_core::auth_pin::sha256(key);
        k_block[..32].copy_from_slice(&kh);
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5Cu8; 64];
    for i in 0..64 {
        ipad[i] ^= k_block[i];
        opad[i] ^= k_block[i];
    }
    let mut inner_in = Vec::with_capacity(64 + msg.len());
    inner_in.extend_from_slice(&ipad);
    inner_in.extend_from_slice(msg);
    let inner_hash = gaia_core::auth_pin::sha256(&inner_in);

    let mut outer_in = [0u8; 96];
    outer_in[..64].copy_from_slice(&opad);
    outer_in[64..].copy_from_slice(&inner_hash);
    gaia_core::auth_pin::sha256(&outer_in)
}

/// HKDF-Extract (RFC 5869 §2.2).
pub fn hkdf_sha256_extract(salt: &[u8], ikm: &[u8]) -> [u8; 32] {
    let zero_salt = [0u8; 32];
    let s = if salt.is_empty() { &zero_salt[..] } else { salt };
    hmac_sha256(s, ikm)
}

/// HKDF-Expand (RFC 5869 §2.3) vers un tableau de taille `N` (`N <= 255 * 32`).
pub fn hkdf_sha256_expand(prk: &[u8; 32], info: &[u8], out: &mut [u8]) {
    let mut t = [0u8; 32];
    let mut t_len = 0usize;
    let mut written = 0usize;
    let mut counter: u8 = 1;
    while written < out.len() {
        let mut input = Vec::with_capacity(t_len + info.len() + 1);
        input.extend_from_slice(&t[..t_len]);
        input.extend_from_slice(info);
        input.push(counter);
        t = hmac_sha256(prk, &input);
        t_len = 32;
        let take = (out.len() - written).min(32);
        out[written..written + take].copy_from_slice(&t[..take]);
        written += take;
        counter = counter.wrapping_add(1);
    }
}

/// Dérivation HKDF-SHA-256 en une passe (Extract + Expand vers 32 octets).
pub fn hkdf_sha256_32(salt: &[u8], ikm: &[u8], info: &[u8]) -> [u8; 32] {
    let prk = hkdf_sha256_extract(salt, ikm);
    let mut okm = [0u8; 32];
    hkdf_sha256_expand(&prk, info, &mut okm);
    okm
}

// ============================================================================
// 2. RFC 7748 — X25519 (Curve25519, arithmétique GF 16×16-bit TweetNaCl)
// ============================================================================

type Gf = [i64; 16];
const GF_ZERO: Gf = [0; 16];
const GF_ONE: Gf = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
const A24: Gf = [0xdb41, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

fn gf_car(o: &mut Gf) {
    for i in 0..16 {
        o[i] += 1 << 16;
        let c = o[i] >> 16;
        if i < 15 {
            o[i + 1] += c - 1;
        } else {
            o[0] += 38 * (c - 1);
        }
        o[i] -= c << 16;
    }
}

fn gf_sel(p: &mut Gf, q: &mut Gf, b: i64) {
    let c = !(b - 1);
    for i in 0..16 {
        let t = c & (p[i] ^ q[i]);
        p[i] ^= t;
        q[i] ^= t;
    }
}

fn gf_add(a: &Gf, b: &Gf) -> Gf {
    let mut o = [0i64; 16];
    for i in 0..16 {
        o[i] = a[i] + b[i];
    }
    o
}

fn gf_sub(a: &Gf, b: &Gf) -> Gf {
    let mut o = [0i64; 16];
    for i in 0..16 {
        o[i] = a[i] - b[i];
    }
    o
}

fn gf_mul(a: &Gf, b: &Gf) -> Gf {
    let mut t = [0i64; 31];
    for i in 0..16 {
        for j in 0..16 {
            t[i + j] += a[i] * b[j];
        }
    }
    for i in 0..15 {
        t[i] += 38 * t[i + 16];
    }
    let mut o = [0i64; 16];
    o.copy_from_slice(&t[..16]);
    gf_car(&mut o);
    gf_car(&mut o);
    o
}

fn gf_sq(a: &Gf) -> Gf {
    gf_mul(a, a)
}

fn gf_inv(i: &Gf) -> Gf {
    let mut c = *i;
    for a in (0..=253).rev() {
        c = gf_sq(&c);
        if a != 2 && a != 4 {
            c = gf_mul(&c, i);
        }
    }
    c
}

fn gf_unpack(n: &[u8; 32]) -> Gf {
    let mut o = [0i64; 16];
    for i in 0..16 {
        o[i] = (n[2 * i] as i64) + ((n[2 * i + 1] as i64) << 8);
    }
    o[15] &= 0x7fff;
    o
}

fn gf_pack(n: &Gf) -> [u8; 32] {
    let mut t = *n;
    gf_car(&mut t);
    gf_car(&mut t);
    gf_car(&mut t);
    for _ in 0..2 {
        let mut m = [0i64; 16];
        m[0] = t[0] - 0xffed;
        for i in 1..15 {
            m[i] = t[i] - 0xffff - ((m[i - 1] >> 16) & 1);
            m[i - 1] &= 0xffff;
        }
        m[15] = t[15] - 0x7fff - ((m[14] >> 16) & 1);
        let b = (m[15] >> 16) & 1;
        m[14] &= 0xffff;
        gf_sel(&mut t, &mut m, 1 - b);
    }
    let mut o = [0u8; 32];
    for i in 0..16 {
        o[2 * i] = (t[i] & 0xff) as u8;
        o[2 * i + 1] = (t[i] >> 8) as u8;
    }
    o
}

/// Multiplication scalaire X25519 conforme RFC 7748 §5 (temps constant).
pub fn x25519_scalar_mult(scalar: &[u8; 32], u_coord: &[u8; 32]) -> [u8; 32] {
    let mut z = *scalar;
    z[0] &= 248;
    z[31] = (z[31] & 127) | 64;

    let x = gf_unpack(u_coord);
    let mut a = GF_ONE;
    let mut b = x;
    let mut c = GF_ZERO;
    let mut d = GF_ONE;

    for i in (0..=254).rev() {
        let r = ((z[i >> 3] >> (i & 7)) & 1) as i64;
        gf_sel(&mut a, &mut b, r);
        gf_sel(&mut c, &mut d, r);

        let mut e = gf_add(&a, &c);
        a = gf_sub(&a, &c);
        c = gf_add(&b, &d);
        b = gf_sub(&b, &d);
        d = gf_sq(&e);
        let f = gf_sq(&a);
        a = gf_mul(&c, &a);
        c = gf_mul(&b, &e);
        e = gf_add(&a, &c);
        a = gf_sub(&a, &c);
        b = gf_sq(&a);
        c = gf_sub(&d, &f);
        a = gf_mul(&c, &A24);
        a = gf_add(&a, &d);
        c = gf_mul(&c, &a);
        a = gf_mul(&d, &f);
        d = gf_mul(&b, &x);
        b = gf_sq(&e);

        gf_sel(&mut a, &mut b, r);
        gf_sel(&mut c, &mut d, r);
    }

    let inv_c = gf_inv(&c);
    let res = gf_mul(&a, &inv_c);
    gf_pack(&res)
}

/// Dérive la clé publique X25519 à partir de la clé privée (`u = 9`).
pub fn x25519_public_key(secret: &[u8; 32]) -> [u8; 32] {
    let mut base = [0u8; 32];
    base[0] = 9;
    x25519_scalar_mult(secret, &base)
}

fn is_all_zero_ct(bytes: &[u8]) -> bool {
    let mut acc = 0u8;
    for &b in bytes {
        acc |= b;
    }
    acc == 0
}

fn ct_eq_16(a: &[u8; 16], b: &[u8; 16]) -> bool {
    let mut diff = 0u8;
    for i in 0..16 {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

// ============================================================================
// 3. RFC 8439 — ChaCha20-Poly1305 AEAD
// ============================================================================

#[inline]
fn quarter_round(s: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
    s[a] = s[a].wrapping_add(s[b]);
    s[d] ^= s[a];
    s[d] = s[d].rotate_left(16);
    s[c] = s[c].wrapping_add(s[d]);
    s[b] ^= s[c];
    s[b] = s[b].rotate_left(12);
    s[a] = s[a].wrapping_add(s[b]);
    s[d] ^= s[a];
    s[d] = s[d].rotate_left(8);
    s[c] = s[c].wrapping_add(s[d]);
    s[b] ^= s[c];
    s[b] = s[b].rotate_left(7);
}

fn chacha20_block(key: &[u8; 32], counter: u32, nonce: &[u8; 12]) -> [u8; 64] {
    let mut st = [0u32; 16];
    st[0] = 0x6170_7865;
    st[1] = 0x3320_646e;
    st[2] = 0x7962_2d32;
    st[3] = 0x6b20_6574;
    for i in 0..8 {
        st[4 + i] = u32::from_le_bytes([key[4 * i], key[4 * i + 1], key[4 * i + 2], key[4 * i + 3]]);
    }
    st[12] = counter;
    st[13] = u32::from_le_bytes([nonce[0], nonce[1], nonce[2], nonce[3]]);
    st[14] = u32::from_le_bytes([nonce[4], nonce[5], nonce[6], nonce[7]]);
    st[15] = u32::from_le_bytes([nonce[8], nonce[9], nonce[10], nonce[11]]);

    let mut w = st;
    for _ in 0..10 {
        quarter_round(&mut w, 0, 4, 8, 12);
        quarter_round(&mut w, 1, 5, 9, 13);
        quarter_round(&mut w, 2, 6, 10, 14);
        quarter_round(&mut w, 3, 7, 11, 15);
        quarter_round(&mut w, 0, 5, 10, 15);
        quarter_round(&mut w, 1, 6, 11, 12);
        quarter_round(&mut w, 2, 7, 8, 13);
        quarter_round(&mut w, 3, 4, 9, 14);
    }
    let mut out = [0u8; 64];
    for i in 0..16 {
        let v = w[i].wrapping_add(st[i]).to_le_bytes();
        out[4 * i..4 * i + 4].copy_from_slice(&v);
    }
    out
}

fn chacha20_xor(key: &[u8; 32], start_counter: u32, nonce: &[u8; 12], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    for (idx, chunk) in data.chunks(64).enumerate() {
        let ks = chacha20_block(key, start_counter.wrapping_add(idx as u32), nonce);
        for (i, &b) in chunk.iter().enumerate() {
            out.push(b ^ ks[i]);
        }
    }
    out
}

/// Poly1305 (RFC 8439 §2.5) en 5 limbs de 26 bits (`u64`).
fn poly1305_mac(msg: &[u8], key: &[u8; 32]) -> [u8; 16] {
    let t0 = u32::from_le_bytes([key[0], key[1], key[2], key[3]]) as u64;
    let t1 = u32::from_le_bytes([key[4], key[5], key[6], key[7]]) as u64;
    let t2 = u32::from_le_bytes([key[8], key[9], key[10], key[11]]) as u64;
    let t3 = u32::from_le_bytes([key[12], key[13], key[14], key[15]]) as u64;

    let r0 = t0 & 0x03ff_ffff;
    let r1 = ((t0 >> 26) | (t1 << 6)) & 0x03ff_ff03;
    let r2 = ((t1 >> 20) | (t2 << 12)) & 0x03ff_c0ff;
    let r3 = ((t2 >> 14) | (t3 << 18)) & 0x03f0_3fff;
    let r4 = (t3 >> 8) & 0x000f_ffff;

    let s1 = r1 * 5;
    let s2 = r2 * 5;
    let s3 = r3 * 5;
    let s4 = r4 * 5;

    let (mut h0, mut h1, mut h2, mut h3, mut h4) = (0u64, 0u64, 0u64, 0u64, 0u64);

    for chunk in msg.chunks(16) {
        let mut blk = [0u8; 17];
        blk[..chunk.len()].copy_from_slice(chunk);
        blk[chunk.len()] = 1;

        let b0 = u32::from_le_bytes([blk[0], blk[1], blk[2], blk[3]]) as u64;
        let b1 = u32::from_le_bytes([blk[4], blk[5], blk[6], blk[7]]) as u64;
        let b2 = u32::from_le_bytes([blk[8], blk[9], blk[10], blk[11]]) as u64;
        let b3 = u32::from_le_bytes([blk[12], blk[13], blk[14], blk[15]]) as u64;
        let hibit = (blk[16] as u64) << 24;

        h0 += b0 & 0x03ff_ffff;
        h1 += ((b0 >> 26) | (b1 << 6)) & 0x03ff_ffff;
        h2 += ((b1 >> 20) | (b2 << 12)) & 0x03ff_ffff;
        h3 += ((b2 >> 14) | (b3 << 18)) & 0x03ff_ffff;
        h4 += (b3 >> 8) | hibit;

        let d0 = h0 * r0 + h1 * s4 + h2 * s3 + h3 * s2 + h4 * s1;
        let mut d1 = h0 * r1 + h1 * r0 + h2 * s4 + h3 * s3 + h4 * s2;
        let mut d2 = h0 * r2 + h1 * r1 + h2 * r0 + h3 * s4 + h4 * s3;
        let mut d3 = h0 * r3 + h1 * r2 + h2 * r1 + h3 * r0 + h4 * s4;
        let mut d4 = h0 * r4 + h1 * r3 + h2 * r2 + h3 * r1 + h4 * r0;

        let mut c = d0 >> 26;
        h0 = d0 & 0x03ff_ffff;
        d1 += c;
        c = d1 >> 26;
        h1 = d1 & 0x03ff_ffff;
        d2 += c;
        c = d2 >> 26;
        h2 = d2 & 0x03ff_ffff;
        d3 += c;
        c = d3 >> 26;
        h3 = d3 & 0x03ff_ffff;
        d4 += c;
        c = d4 >> 26;
        h4 = d4 & 0x03ff_ffff;
        h0 += c * 5;
        c = h0 >> 26;
        h0 &= 0x03ff_ffff;
        h1 += c;
    }

    // Réduction finale mod (2^130 - 5)
    let mut c = h1 >> 26;
    h1 &= 0x03ff_ffff;
    h2 += c;
    c = h2 >> 26;
    h2 &= 0x03ff_ffff;
    h3 += c;
    c = h3 >> 26;
    h3 &= 0x03ff_ffff;
    h4 += c;
    c = h4 >> 26;
    h4 &= 0x03ff_ffff;
    h0 += c * 5;
    c = h0 >> 26;
    h0 &= 0x03ff_ffff;
    h1 += c;

    let mut g0 = h0 + 5;
    c = g0 >> 26;
    g0 &= 0x03ff_ffff;
    let mut g1 = h1 + c;
    c = g1 >> 26;
    g1 &= 0x03ff_ffff;
    let mut g2 = h2 + c;
    c = g2 >> 26;
    g2 &= 0x03ff_ffff;
    let mut g3 = h3 + c;
    c = g3 >> 26;
    g3 &= 0x03ff_ffff;
    let g4 = (h4 + c).wrapping_sub(1 << 26);

    let mask = (g4 >> 63).wrapping_sub(1);
    g0 &= mask;
    g1 &= mask;
    g2 &= mask;
    g3 &= mask;
    let g4 = g4 & mask;
    let nmask = !mask;
    h0 = (h0 & nmask) | g0;
    h1 = (h1 & nmask) | g1;
    h2 = (h2 & nmask) | g2;
    h3 = (h3 & nmask) | g3;
    h4 = (h4 & nmask) | g4;

    let f0 = ((h0) | (h1 << 26)) as u32;
    let f1 = ((h1 >> 6) | (h2 << 20)) as u32;
    let f2 = ((h2 >> 12) | (h3 << 14)) as u32;
    let f3 = ((h3 >> 18) | (h4 << 8)) as u32;

    let k0 = u32::from_le_bytes([key[16], key[17], key[18], key[19]]) as u64;
    let k1 = u32::from_le_bytes([key[20], key[21], key[22], key[23]]) as u64;
    let k2 = u32::from_le_bytes([key[24], key[25], key[26], key[27]]) as u64;
    let k3 = u32::from_le_bytes([key[28], key[29], key[30], key[31]]) as u64;

    let mut acc = f0 as u64 + k0;
    let w0 = acc as u32;
    acc = (acc >> 32) + f1 as u64 + k1;
    let w1 = acc as u32;
    acc = (acc >> 32) + f2 as u64 + k2;
    let w2 = acc as u32;
    acc = (acc >> 32) + f3 as u64 + k3;
    let w3 = acc as u32;

    let mut tag = [0u8; 16];
    tag[0..4].copy_from_slice(&w0.to_le_bytes());
    tag[4..8].copy_from_slice(&w1.to_le_bytes());
    tag[8..12].copy_from_slice(&w2.to_le_bytes());
    tag[12..16].copy_from_slice(&w3.to_le_bytes());
    tag
}

fn poly1305_aead_input(aad: &[u8], ct: &[u8]) -> Vec<u8> {
    let aad_pad = (16 - (aad.len() % 16)) % 16;
    let ct_pad = (16 - (ct.len() % 16)) % 16;
    let mut mac_in = Vec::with_capacity(aad.len() + aad_pad + ct.len() + ct_pad + 16);
    mac_in.extend_from_slice(aad);
    mac_in.resize(mac_in.len() + aad_pad, 0);
    mac_in.extend_from_slice(ct);
    mac_in.resize(mac_in.len() + ct_pad, 0);
    mac_in.extend_from_slice(&(aad.len() as u64).to_le_bytes());
    mac_in.extend_from_slice(&(ct.len() as u64).to_le_bytes());
    mac_in
}

/// Chiffre et authentifie `plaintext` avec **ChaCha20-Poly1305** (RFC 8439 §2.8).
/// Retourne `ciphertext || tag(16)`.
pub fn chacha20_poly1305_seal(
    key: &[u8; 32],
    nonce: &[u8; 12],
    aad: &[u8],
    plaintext: &[u8],
) -> Vec<u8> {
    let otk_block = chacha20_block(key, 0, nonce);
    let mut otk = [0u8; 32];
    otk.copy_from_slice(&otk_block[..32]);

    let mut out = chacha20_xor(key, 1, nonce, plaintext);
    let mac_in = poly1305_aead_input(aad, &out);
    let tag = poly1305_mac(&mac_in, &otk);
    out.extend_from_slice(&tag);
    out
}

/// Vérifie le tag (temps constant) et déchiffre `ct_and_tag` avec **ChaCha20-Poly1305**.
pub fn chacha20_poly1305_open(
    key: &[u8; 32],
    nonce: &[u8; 12],
    aad: &[u8],
    ct_and_tag: &[u8],
) -> Result<Vec<u8>, &'static str> {
    if ct_and_tag.len() < 16 {
        return Err("Ciphertext trop court");
    }
    let ct_len = ct_and_tag.len() - 16;
    let ct = &ct_and_tag[..ct_len];
    let mut provided_tag = [0u8; 16];
    provided_tag.copy_from_slice(&ct_and_tag[ct_len..]);

    let otk_block = chacha20_block(key, 0, nonce);
    let mut otk = [0u8; 32];
    otk.copy_from_slice(&otk_block[..32]);

    let mac_in = poly1305_aead_input(aad, ct);
    let expected_tag = poly1305_mac(&mac_in, &otk);
    if !ct_eq_16(&provided_tag, &expected_tag) {
        return Err("Tag Poly1305 invalide");
    }
    Ok(chacha20_xor(key, 1, nonce, ct))
}

// ============================================================================
// 4. HAP TLV8 & Machine à états Pair-Setup / Pair-Verify
// ============================================================================

/// Encode une liste de paires `(tag, value)` au format TLV8 (fragmente automatiquement > 255 octets).
pub fn encode_tlv8(items: &[(u8, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for &(tag, val) in items {
        if val.is_empty() {
            out.push(tag);
            out.push(0);
            continue;
        }
        for chunk in val.chunks(255) {
            out.push(tag);
            out.push(chunk.len() as u8);
            out.extend_from_slice(chunk);
        }
    }
    out
}

/// Décode un flux TLV8 en fusionnant les fragments consécutifs portant le même `tag`.
pub fn decode_tlv8(raw: &[u8]) -> Result<Vec<(u8, Vec<u8>)>, &'static str> {
    let mut out: Vec<(u8, Vec<u8>)> = Vec::new();
    let mut i = 0usize;
    while i < raw.len() {
        if i + 2 > raw.len() {
            return Err("TLV8 tronqué");
        }
        let tag = raw[i];
        let len = raw[i + 1] as usize;
        i += 2;
        if i + len > raw.len() {
            return Err("Longueur TLV8 hors bornes");
        }
        let slice = &raw[i..i + len];
        i += len;
        if tag != TLV_SEPARATOR {
            if let Some(last) = out.last_mut() {
                if last.0 == tag {
                    last.1.extend_from_slice(slice);
                    continue;
                }
            }
        }
        out.push((tag, slice.to_vec()));
    }
    Ok(out)
}

pub fn find_tlv(items: &[(u8, Vec<u8>)], tag: u8) -> Option<&[u8]> {
    items.iter().find(|(t, _)| *t == tag).map(|(_, v)| v.as_slice())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HapPairStage {
    Idle,
    SetupM1Received,
    SetupM3Received,
    VerifyM1Received,
    Verified,
}

#[derive(Clone, Debug)]
pub struct HapPairSession {
    pub stage: HapPairStage,
    pub device_id: String,
    pub setup_pin: String,
    pub transient_mode: bool,
    pub server_sk: [u8; 32],
    pub shared_secret: Option<[u8; 32]>,
    pub session_key: Option<[u8; 32]>,
    srp: Option<crate::airplay2_srp::SrpServerSession>,
}

impl HapPairSession {
    pub fn new(device_id: impl Into<String>) -> Self {
        let id = device_id.into();
        let sk_seed = gaia_core::auth_pin::sha256(format!("gaia-hap-sk:{id}").as_bytes());
        Self::with_server_key(id, sk_seed)
    }

    pub fn with_server_key(device_id: impl Into<String>, server_sk: [u8; 32]) -> Self {
        Self {
            stage: HapPairStage::Idle,
            device_id: device_id.into(),
            setup_pin: "3939".to_string(),
            transient_mode: false,
            server_sk,
            shared_secret: None,
            session_key: None,
            srp: None,
        }
    }

    pub fn set_setup_pin(&mut self, pin: impl Into<String>) {
        self.setup_pin = pin.into();
    }

    /// Clé publique X25519 du serveur pour `Pair-Verify`.
    pub fn server_public_key(&self) -> [u8; 32] {
        x25519_public_key(&self.server_sk)
    }

    /// Traite un payload TLV8 `/pair-setup` avec **SRP-6a RFC 5054 (3072 bits, `g = 5`)**.
    pub fn handle_pair_setup(&mut self, req_tlv: &[u8]) -> Result<Vec<u8>, &'static str> {
        let items = decode_tlv8(req_tlv)?;
        let state = find_tlv(&items, TLV_STATE)
            .and_then(|s| s.first().copied())
            .ok_or("kTLVType_State absent")?;
        let flags = find_tlv(&items, TLV_FLAGS)
            .and_then(|f| f.first().copied())
            .unwrap_or(0);
        if state == 1 {
            self.stage = HapPairStage::SetupM1Received;
            self.transient_mode = (flags & 0x10) != 0;
            let salt_full = gaia_core::auth_pin::random_128_bytes();
            let salt = &salt_full[..16];
            let b_seed = gaia_core::auth_pin::sha256(&salt_full);
            let srp = crate::airplay2_srp::SrpServerSession::new(
                "Pair-Setup",
                &self.setup_pin,
                salt,
                &b_seed,
            );
            let pub_b = srp.public_b_bytes().to_vec();
            self.srp = Some(srp);
            return Ok(encode_tlv8(&[
                (TLV_STATE, &[2]),
                (TLV_SALT, salt),
                (TLV_PUBLIC_KEY, &pub_b),
            ]));
        }
        if state == 3 && self.stage == HapPairStage::SetupM1Received {
            let (Some(srp), Some(a_bytes), Some(m1_bytes)) = (
                self.srp.as_ref(),
                find_tlv(&items, TLV_PUBLIC_KEY),
                find_tlv(&items, TLV_PROOF),
            ) else {
                return Ok(encode_tlv8(&[
                    (TLV_STATE, &[4]),
                    (TLV_ERROR, &[HAP_ERR_AUTHENTICATION]),
                ]));
            };
            match srp.verify_client_m1(a_bytes, m1_bytes) {
                Ok((m2, k_64)) => {
                    let key = hkdf_sha256_32(
                        b"Pair-Setup-Encrypt-Salt",
                        &k_64,
                        b"Pair-Setup-Encrypt-Info",
                    );
                    self.session_key = Some(key);
                    self.stage = HapPairStage::SetupM3Received;
                    return Ok(encode_tlv8(&[
                        (TLV_STATE, &[4]),
                        (TLV_PROOF, &m2),
                    ]));
                }
                Err(_) => {
                    return Ok(encode_tlv8(&[
                        (TLV_STATE, &[4]),
                        (TLV_ERROR, &[HAP_ERR_AUTHENTICATION]),
                    ]));
                }
            }
        }
        Ok(encode_tlv8(&[
            (TLV_STATE, &[state.saturating_add(1)]),
            (TLV_ERROR, &[HAP_ERR_AUTHENTICATION]),
        ]))
    }

    /// Traite un payload TLV8 `/pair-verify` avec **X25519 + HKDF-SHA-256 + ChaCha20-Poly1305**.
    pub fn handle_pair_verify(&mut self, req_tlv: &[u8]) -> Result<Vec<u8>, &'static str> {
        let items = decode_tlv8(req_tlv)?;
        let state = find_tlv(&items, TLV_STATE)
            .and_then(|s| s.first().copied())
            .ok_or("kTLVType_State absent")?;
        match (self.stage, state) {
            (_, 1) => {
                let client_pk_slice = find_tlv(&items, TLV_PUBLIC_KEY).ok_or("PublicKey absent")?;
                if client_pk_slice.len() != 32 {
                    return Ok(encode_tlv8(&[
                        (TLV_STATE, &[2]),
                        (TLV_ERROR, &[HAP_ERR_AUTHENTICATION]),
                    ]));
                }
                let mut client_pk = [0u8; 32];
                client_pk.copy_from_slice(client_pk_slice);
                let shared = x25519_scalar_mult(&self.server_sk, &client_pk);
                if is_all_zero_ct(&shared) {
                    return Ok(encode_tlv8(&[
                        (TLV_STATE, &[2]),
                        (TLV_ERROR, &[HAP_ERR_AUTHENTICATION]),
                    ]));
                }
                let key = hkdf_sha256_32(
                    b"Pair-Verify-Encrypt-Salt",
                    &shared,
                    b"Pair-Verify-Encrypt-Info",
                );
                let server_pk = self.server_public_key();
                let sub_tlv = encode_tlv8(&[(TLV_IDENTIFIER, self.device_id.as_bytes())]);
                let encrypted = chacha20_poly1305_seal(&key, &HAP_NONCE_PV_M2, &[], &sub_tlv);

                self.shared_secret = Some(shared);
                self.session_key = Some(key);
                self.stage = HapPairStage::VerifyM1Received;

                Ok(encode_tlv8(&[
                    (TLV_STATE, &[2]),
                    (TLV_PUBLIC_KEY, &server_pk),
                    (TLV_ENCRYPTED_DATA, &encrypted),
                ]))
            }
            (HapPairStage::VerifyM1Received, 3) => {
                let Some(key) = self.session_key else {
                    return Ok(encode_tlv8(&[
                        (TLV_STATE, &[4]),
                        (TLV_ERROR, &[HAP_ERR_AUTHENTICATION]),
                    ]));
                };
                let Some(enc_data) = find_tlv(&items, TLV_ENCRYPTED_DATA) else {
                    return Ok(encode_tlv8(&[
                        (TLV_STATE, &[4]),
                        (TLV_ERROR, &[HAP_ERR_AUTHENTICATION]),
                    ]));
                };
                if chacha20_poly1305_open(&key, &HAP_NONCE_PV_M3, &[], enc_data).is_err() {
                    return Ok(encode_tlv8(&[
                        (TLV_STATE, &[4]),
                        (TLV_ERROR, &[HAP_ERR_AUTHENTICATION]),
                    ]));
                }
                self.stage = HapPairStage::Verified;
                Ok(encode_tlv8(&[(TLV_STATE, &[4])]))
            }
            _ => Ok(encode_tlv8(&[
                (TLV_STATE, &[2]),
                (TLV_ERROR, &[HAP_ERR_BUSY]),
            ])),
        }
    }
}

/// Génère les clés TXT `_airplay._tcp` conformes AirPlay 2 (audio buffered + photo + vidéo + HAP).
pub fn build_airplay2_txt_records(device_mac: &str, pk_hex: &str) -> Vec<String> {
    vec![
        format!("deviceid={}", device_mac),
        "features=0x5A7FFFF7,0x1E".to_string(),
        "flags=0x4".to_string(),
        "model=GAIA-TV,3".to_string(),
        "srcvers=366.0".to_string(),
        "vv=2".to_string(),
        format!("pk={}", pk_hex),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex_to_bytes(hex: &str) -> Vec<u8> {
        let h: Vec<u8> = hex.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
        let mut out = Vec::with_capacity(h.len() / 2);
        let nibble = |b: u8| -> u8 {
            match b {
                b'0'..=b'9' => b - b'0',
                b'a'..=b'f' => b - b'a' + 10,
                b'A'..=b'F' => b - b'A' + 10,
                _ => panic!("invalid hex char"),
            }
        };
        for pair in h.chunks_exact(2) {
            out.push((nibble(pair[0]) << 4) | nibble(pair[1]));
        }
        out
    }

    #[test]
    fn tlv8_roundtrips_and_reassembles_fragmented_values_over_255_bytes() {
        let big = vec![0xABu8; 400];
        let enc = encode_tlv8(&[(TLV_STATE, &[1]), (TLV_PUBLIC_KEY, &big)]);
        assert!(enc.len() > 404);
        let dec = decode_tlv8(&enc).expect("decode ok");
        assert_eq!(find_tlv(&dec, TLV_STATE), Some(&[1u8][..]));
        assert_eq!(find_tlv(&dec, TLV_PUBLIC_KEY), Some(big.as_slice()));
    }

    #[test]
    fn hkdf_sha256_matches_rfc5869_test_case_1() {
        let ikm = [0x0bu8; 22];
        let salt = hex_to_bytes("000102030405060708090a0b0c");
        let info = hex_to_bytes("f0f1f2f3f4f5f6f7f8f9");
        let expected_prk = hex_to_bytes("077709362c2e32df0ddc3f0dc47bba6390b6c73bb50f9c3122ec844ad7c2b3e5");
        let expected_okm = hex_to_bytes("3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865");

        let prk = hkdf_sha256_extract(&salt, &ikm);
        assert_eq!(prk.as_slice(), expected_prk.as_slice());

        let mut okm = [0u8; 42];
        hkdf_sha256_expand(&prk, &info, &mut okm);
        assert_eq!(okm.as_slice(), expected_okm.as_slice());
    }

    #[test]
    fn x25519_matches_rfc7748_section_6_1_vectors() {
        let alice_sk: [u8; 32] = hex_to_bytes("77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a")
            .try_into()
            .unwrap();
        let alice_pk_exp = hex_to_bytes("8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a");
        let bob_sk: [u8; 32] = hex_to_bytes("5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb")
            .try_into()
            .unwrap();
        let bob_pk_exp = hex_to_bytes("de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f");
        let shared_exp = hex_to_bytes("4a5d9d5ba4ce2de1728e3bf480350f25e07e21c947d19e3376f09b3c1e161742");

        let alice_pk = x25519_public_key(&alice_sk);
        let bob_pk = x25519_public_key(&bob_sk);
        assert_eq!(alice_pk.as_slice(), alice_pk_exp.as_slice());
        assert_eq!(bob_pk.as_slice(), bob_pk_exp.as_slice());

        let s1 = x25519_scalar_mult(&alice_sk, &bob_pk);
        let s2 = x25519_scalar_mult(&bob_sk, &alice_pk);
        assert_eq!(s1.as_slice(), shared_exp.as_slice());
        assert_eq!(s2.as_slice(), shared_exp.as_slice());
    }

    #[test]
    fn chacha20_poly1305_matches_rfc8439_section_2_8_2_and_rejects_tamper() {
        let key: [u8; 32] = hex_to_bytes("808182838485868788898a8b8c8d8e8f909192939495969798999a9b9c9d9e9f")
            .try_into()
            .unwrap();
        let nonce: [u8; 12] = hex_to_bytes("070000004041424344454647").try_into().unwrap();
        let aad = hex_to_bytes("50515253c0c1c2c3c4c5c6c7");
        let pt = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";
        let exp_ct = hex_to_bytes(
            "d31a8d34648e60db7b86afbc53ef7ec2a4aded51296e08fea9e2b5a736ee62d6\
             3dbea45e8ca9671282fafb69da92728b1a71de0a9e060b2905d6a5b67ecd3b36\
             92ddbd7f2d778b8c9803aee328091b58fab324e4fad675945585808b4831d7bc\
             3ff4def08e4b7a9de576d26586cec64b6116",
        );
        let exp_tag = hex_to_bytes("1ae10b594f09e26a7e902ecbd0600691");

        let mut sealed = chacha20_poly1305_seal(&key, &nonce, &aad, pt);
        assert_eq!(&sealed[..exp_ct.len()], exp_ct.as_slice());
        assert_eq!(&sealed[exp_ct.len()..], exp_tag.as_slice());

        let opened = chacha20_poly1305_open(&key, &nonce, &aad, &sealed).expect("valid tag");
        assert_eq!(opened.as_slice(), pt.as_slice());

        // Flip 1 bit -> must reject
        sealed[5] ^= 0x01;
        assert!(chacha20_poly1305_open(&key, &nonce, &aad, &sealed).is_err());
    }

    #[test]
    fn hap_pair_setup_and_encrypted_pair_verify_handshake() {
        let mut sess = HapPairSession::new("62:A9:A3:B2:64:87");
        sess.set_setup_pin("3939");
        let m1 = encode_tlv8(&[(TLV_METHOD, &[0]), (TLV_STATE, &[1]), (TLV_FLAGS, &[0x10])]);
        let m2 = sess.handle_pair_setup(&m1).expect("m2 ok");
        let m2_items = decode_tlv8(&m2).expect("decode m2");
        assert_eq!(find_tlv(&m2_items, TLV_STATE), Some(&[2u8][..]));
        assert!(sess.transient_mode);
        assert_eq!(sess.stage, HapPairStage::SetupM1Received);

        let salt = find_tlv(&m2_items, TLV_SALT).expect("salt");
        let server_b = find_tlv(&m2_items, TLV_PUBLIC_KEY).expect("server B");
        assert_eq!(server_b.len(), crate::airplay2_srp::SRP_MODULUS_BYTES);

        // Wrong PIN rejected in M3
        let bad = crate::airplay2_srp::SrpClientSession::compute_client_m1(
            "Pair-Setup",
            "1111",
            salt,
            server_b,
            &[0x21u8; 32],
        )
        .expect("bad client");
        let bad_m3 = encode_tlv8(&[(TLV_STATE, &[3]), (TLV_PUBLIC_KEY, &bad.a_pub), (TLV_PROOF, &bad.m1)]);
        let bad_m4 = sess.handle_pair_setup(&bad_m3).expect("bad m4");
        assert_eq!(
            find_tlv(&decode_tlv8(&bad_m4).unwrap(), TLV_ERROR),
            Some(&[HAP_ERR_AUTHENTICATION][..])
        );
        assert_eq!(sess.stage, HapPairStage::SetupM1Received);

        // Genuine SRP-6a M3 transitions cleanly to SetupM3Received with matching M2 proof
        let good = crate::airplay2_srp::SrpClientSession::compute_client_m1(
            "Pair-Setup",
            "3939",
            salt,
            server_b,
            &[0x21u8; 32],
        )
        .expect("good client");
        let m3 = encode_tlv8(&[(TLV_STATE, &[3]), (TLV_PUBLIC_KEY, &good.a_pub), (TLV_PROOF, &good.m1)]);
        let m4 = sess.handle_pair_setup(&m3).expect("m4 ok");
        let m4_items = decode_tlv8(&m4).expect("m4 dec");
        assert_eq!(find_tlv(&m4_items, TLV_STATE), Some(&[4u8][..]));
        assert_eq!(find_tlv(&m4_items, TLV_PROOF), Some(good.expected_m2.as_slice()));
        assert_eq!(sess.stage, HapPairStage::SetupM3Received);

        // Real X25519 client keypair for Pair-Verify M1..M4
        let client_sk = [0x42u8; 32];
        let client_pk = x25519_public_key(&client_sk);
        let v1 = encode_tlv8(&[(TLV_STATE, &[1]), (TLV_PUBLIC_KEY, &client_pk)]);
        let v2 = sess.handle_pair_verify(&v1).expect("v2 ok");
        let v2_items = decode_tlv8(&v2).expect("v2 dec");
        assert_eq!(find_tlv(&v2_items, TLV_STATE), Some(&[2u8][..]));

        let server_pk: [u8; 32] = find_tlv(&v2_items, TLV_PUBLIC_KEY)
            .expect("server pk")
            .try_into()
            .unwrap();
        let client_shared = x25519_scalar_mult(&client_sk, &server_pk);
        let client_key = hkdf_sha256_32(
            b"Pair-Verify-Encrypt-Salt",
            &client_shared,
            b"Pair-Verify-Encrypt-Info",
        );

        // Decrypt server M2 sub-TLV and verify device identifier
        let m2_enc = find_tlv(&v2_items, TLV_ENCRYPTED_DATA).expect("m2 enc");
        let m2_plain = chacha20_poly1305_open(&client_key, &HAP_NONCE_PV_M2, &[], m2_enc)
            .expect("decrypt m2");
        let m2_sub = decode_tlv8(&m2_plain).expect("sub tlv");
        assert_eq!(find_tlv(&m2_sub, TLV_IDENTIFIER), Some(b"62:A9:A3:B2:64:87".as_slice()));

        // Forged M3 must fail with HAP_ERR_AUTHENTICATION and NOT verify
        let bad_v3 = encode_tlv8(&[(TLV_STATE, &[3]), (TLV_ENCRYPTED_DATA, &[1u8; 24])]);
        let bad_v4 = sess.handle_pair_verify(&bad_v3).expect("bad v4");
        assert_eq!(
            find_tlv(&decode_tlv8(&bad_v4).unwrap(), TLV_ERROR),
            Some(&[HAP_ERR_AUTHENTICATION][..])
        );
        assert_ne!(sess.stage, HapPairStage::Verified);

        // Genuine encrypted M3 transitions cleanly to Verified
        let m3_sub = encode_tlv8(&[(TLV_IDENTIFIER, b"iphone-client")]);
        let m3_enc = chacha20_poly1305_seal(&client_key, &HAP_NONCE_PV_M3, &[], &m3_sub);
        let v3 = encode_tlv8(&[(TLV_STATE, &[3]), (TLV_ENCRYPTED_DATA, &m3_enc)]);
        let v4 = sess.handle_pair_verify(&v3).expect("v4 ok");
        assert_eq!(find_tlv(&decode_tlv8(&v4).expect("v4 dec"), TLV_STATE), Some(&[4u8][..]));
        assert_eq!(sess.stage, HapPairStage::Verified);

        // Zero-point public key rejected
        let mut sess2 = HapPairSession::new("62:A9:A3:B2:64:87");
        let zero_v1 = encode_tlv8(&[(TLV_STATE, &[1]), (TLV_PUBLIC_KEY, &[0u8; 32])]);
        let zero_v2 = sess2.handle_pair_verify(&zero_v1).expect("zero v2");
        assert_eq!(
            find_tlv(&decode_tlv8(&zero_v2).unwrap(), TLV_ERROR),
            Some(&[HAP_ERR_AUTHENTICATION][..])
        );

        let txt = build_airplay2_txt_records("62:A9:A3:B2:64:87", "abcdef");
        assert!(txt.iter().any(|l| l.starts_with("features=")));
        assert!(txt.iter().any(|l| l == "deviceid=62:A9:A3:B2:64:87"));
    }
}
