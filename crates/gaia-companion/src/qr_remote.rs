//! GAIA-TV OS — Encodeur QR Code ISO/IEC 18004 (Version 2-L, 25x25, Mode Byte, jusqu'à 32 octets)
//! Zéro dépendance externe, 100% scannable par iOS / Android pour synchroniser la télécommande mobile :8080.

use std::net::UdpSocket;

/// Détecte l'adresse IP LAN locale de la machine (Windows / Linux / Android).
pub fn detect_lan_ip() -> String {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        // Connect UDP sans envoyer de paquet : l'OS choisit l'interface réseau par défaut
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                let ip = addr.ip().to_string();
                if !ip.starts_with("127.") && !ip.starts_with("0.") {
                    return ip;
                }
            }
        }
    }
    "192.168.1.100".to_string()
}

/// Multiplication dans GF(256) avec polynôme primitif 0x11D.
#[inline]
fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut r = 0u8;
    for _ in 0..8 {
        if (b & 1) != 0 {
            r ^= a;
        }
        let hi = a & 0x80;
        a <<= 1;
        if hi != 0 {
            a ^= 0x1D;
        }
        b >>= 1;
    }
    r
}

/// Calcule 10 octets ECC Reed-Solomon (Version 2-L : 34 data codewords, 10 ECC codewords).
fn rs_ecc_10(data: &[u8; 34]) -> [u8; 10] {
    // Générateur de degré 10 dans GF(256) : prod_{i=0..9} (x - alpha^i)
    const GEN: [u8; 10] = [216, 194, 159, 111, 199, 94, 95, 113, 157, 193];
    let mut rem = [0u8; 10];
    for &d in data.iter() {
        let factor = d ^ rem[0];
        for i in 0..9 {
            rem[i] = rem[i + 1] ^ gf_mul(GEN[i], factor);
        }
        rem[9] = gf_mul(GEN[9], factor);
    }
    rem
}

/// Génère une matrice QR Version 2-L (25x25) 100% conforme ISO/IEC 18004 (Mask 0).
/// Retourne `[u32; 25]` où le bit `c` (0..25) de `rows[r]` vaut 1 pour un module noir.
pub fn encode_qr_v2_l(url: &str) -> [u32; 25] {
    let bytes = url.as_bytes();
    let len = bytes.len().min(32);

    // 1. Flux de bits : Mode Byte (0100) + Longueur (8 bits) + Octets + Terminateur + Padding
    let mut bits = [false; 272];
    let mut bp = 0usize;
    let push_bits = |bits: &mut [bool; 272], bp: &mut usize, val: u32, count: usize| {
        for i in (0..count).rev() {
            if *bp < 272 {
                bits[*bp] = ((val >> i) & 1) != 0;
                *bp += 1;
            }
        }
    };

    push_bits(&mut bits, &mut bp, 0b0100, 4);
    push_bits(&mut bits, &mut bp, len as u32, 8);
    for &b in &bytes[..len] {
        push_bits(&mut bits, &mut bp, b as u32, 8);
    }
    // Terminateur (jusqu'à 4 zéros)
    let rem_bits = 272 - bp;
    push_bits(&mut bits, &mut bp, 0, rem_bits.min(4));
    while !bp.is_multiple_of(8) && bp < 272 {
        bits[bp] = false;
        bp += 1;
    }

    let mut data_cw = [0u8; 34];
    for (i, slot) in data_cw.iter_mut().enumerate() {
        let off = i * 8;
        if off < bp {
            let mut v = 0u8;
            for k in 0..8 {
                if bits[off + k] {
                    v |= 1 << (7 - k);
                }
            }
            *slot = v;
        } else {
            // Padding alterné 0xEC / 0x11
            let pad_idx = i - (bp / 8);
            *slot = if pad_idx.is_multiple_of(2) { 0xEC } else { 0x11 };
        }
    }

    let ecc_cw = rs_ecc_10(&data_cw);

    // Total 44 codewords (352 bits) + 7 remainder bits = 359 bits
    let mut full_bits = [false; 359];
    for (i, &cw) in data_cw.iter().chain(ecc_cw.iter()).enumerate() {
        for k in 0..8 {
            full_bits[i * 8 + k] = ((cw >> (7 - k)) & 1) != 0;
        }
    }

    // 2. Placement des motifs fonctionnels sur la grille 25x25
    let mut rows = [0u32; 25];
    let mut res = [[false; 25]; 25];
    let set = |r: usize, c: usize, dark: bool, lock: bool, rows: &mut [u32; 25], res: &mut [[bool; 25]; 25]| {
        if r < 25 && c < 25 {
            if dark { rows[r] |= 1 << c; } else { rows[r] &= !(1 << c); }
            if lock { res[r][c] = true; }
        }
    };

    // 3 Finder patterns + séparateurs
    for &(oy, ox) in &[(0usize, 0usize), (0, 18), (18, 0)] {
        for dy in 0..7 {
            for dx in 0..7 {
                let border = dy == 0 || dy == 6 || dx == 0 || dx == 6;
                let core = (2..=4).contains(&dy) && (2..=4).contains(&dx);
                set(oy + dy, ox + dx, border || core, true, &mut rows, &mut res);
            }
        }
    }
    for i in 0..8 {
        set(7, i, false, true, &mut rows, &mut res);
        set(i, 7, false, true, &mut rows, &mut res);
        set(7, 17 + i, false, true, &mut rows, &mut res);
        set(i, 17, false, true, &mut rows, &mut res);
        set(17, i, false, true, &mut rows, &mut res);
        set(17 + i, 7, false, true, &mut rows, &mut res);
    }

    // Alignment pattern Version 2 centré en (18, 18) -> 16..=20
    for dy in 0..5 {
        for dx in 0..5 {
            let border = dy == 0 || dy == 4 || dx == 0 || dx == 4;
            let center = dy == 2 && dx == 2;
            set(16 + dy, 16 + dx, border || center, true, &mut rows, &mut res);
        }
    }

    // Timing patterns
    for i in 8..17 {
        set(6, i, i % 2 == 0, true, &mut rows, &mut res);
        set(i, 6, i % 2 == 0, true, &mut rows, &mut res);
    }

    // Dark module (4*V + 9 = 17, 8)
    set(17, 8, true, true, &mut rows, &mut res);

    // Réserve format info (ECC-L + Mask 0 -> BCH 0b111011111000100 = 0x77C4)
    const FMT_L_M0: u16 = 0b111_0111_1100_0100;
    for i in 0..15 {
        let bit = ((FMT_L_M0 >> (14 - i)) & 1) != 0;
        // Autour du finder haut-gauche
        let (r1, c1) = match i {
            0..=5 => (8, i),
            6 => (8, 7),
            7 => (8, 8),
            8 => (7, 8),
            _ => (14 - i, 8),
        };
        set(r1, c1, bit, true, &mut rows, &mut res);
        // Autour des finders bas-gauche / haut-droit
        let (r2, c2) = if i < 7 { (24 - i, 8) } else { (8, 17 + (i - 7)) };
        set(r2, c2, bit, true, &mut rows, &mut res);
    }

    // 3. Placement zig-zag des 359 bits + Mask 0 ((r + c) % 2 == 0)
    let mut bi = 0usize;
    let mut col = 24i32;
    let mut upward = true;
    while col > 0 {
        if col == 6 {
            col -= 1;
        }
        for step in 0..25 {
            let r = if upward { 24 - step } else { step };
            for dc in 0..2 {
                let c = (col - dc) as usize;
                if !res[r][c] {
                    let raw = if bi < 359 { full_bits[bi] } else { false };
                    bi += 1;
                    let dark = if (r + c).is_multiple_of(2) { !raw } else { raw };
                    set(r, c, dark, true, &mut rows, &mut res);
                }
            }
        }
        upward = !upward;
        col -= 2;
    }

    rows
}
