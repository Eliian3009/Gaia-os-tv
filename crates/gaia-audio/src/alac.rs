//! GAIA-TV OS — Décodeur ALAC (Apple Lossless Audio Codec) en Rust pur (Lot 11.1).
//! Portage propre de la spécification publique Apple ALAC (Apache-2.0) :
//! - Zéro dépendance externe, zéro `unsafe`.
//! - Prend en charge `ID_SCE` (mono), `ID_CPE` (stéréo), mode verbatim (non compressé),
//!   entropie adaptative Rice/Golomb (`dyn_decomp` + zero-run), prédicteur FIR adaptatif
//!   (`unpc_block`, modes `0` et `15`), et décorrélation stéréo (`unmix16`).
//! - Configuration depuis `a=fmtp:96 ...` (AirPlay RAOP) ou magic cookie MP4 24 octets.

/// Paramètres ALAC (conformes au format `ALACSpecificConfig` / SDP `a=fmtp`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlacConfig {
    pub frame_length: u32,
    pub compatible_version: u8,
    pub bit_depth: u8,
    pub pb: u8,
    pub mb: u8,
    pub kb: u8,
    pub num_channels: u8,
    pub max_run: u16,
    pub max_frame_bytes: u32,
    pub avg_bit_rate: u32,
    pub sample_rate: u32,
}

impl Default for AlacConfig {
    fn default() -> Self {
        // Paramètres standard Apple AirPlay RAOP (44.1 kHz, 16 bits, stéréo, 352 frames/paquet)
        Self {
            frame_length: 352,
            compatible_version: 0,
            bit_depth: 16,
            pb: 40,
            mb: 10,
            kb: 14,
            num_channels: 2,
            max_run: 255,
            max_frame_bytes: 0,
            avg_bit_rate: 0,
            sample_rate: 44_100,
        }
    }
}

impl AlacConfig {
    /// Parse la ligne SDP `a=fmtp:96 352 0 16 40 10 14 2 255 0 0 44100`.
    pub fn from_sdp_fmtp(fmtp_value: &str) -> Option<Self> {
        let mut nums = fmtp_value
            .split_whitespace()
            .filter_map(|t| t.parse::<u32>().ok());
        // Le premier entier peut être le payload type (96) suivi de 11 champs,
        // ou directement les 11 champs.
        let mut all: Vec<u32> = nums.by_ref().collect();
        if all.len() >= 12 && all[0] == 96 {
            all.remove(0);
        }
        if all.len() < 11 {
            return None;
        }
        let cfg = Self {
            frame_length: all[0].clamp(1, 16_384),
            compatible_version: all[1] as u8,
            bit_depth: all[2] as u8,
            pb: all[3] as u8,
            mb: all[4] as u8,
            kb: all[5] as u8,
            num_channels: (all[6] as u8).clamp(1, 2),
            max_run: all[7] as u16,
            max_frame_bytes: all[8],
            avg_bit_rate: all[9],
            sample_rate: all[10].max(8_000),
        };
        if !matches!(cfg.bit_depth, 16 | 24 | 32) {
            return None;
        }
        Some(cfg)
    }

    /// Parse un magic cookie MP4/M4A `alac` de 24 octets big-endian.
    pub fn from_magic_cookie(cookie: &[u8]) -> Option<Self> {
        if cookie.len() < 24 {
            return None;
        }
        let cfg = Self {
            frame_length: u32::from_be_bytes([cookie[0], cookie[1], cookie[2], cookie[3]]).clamp(1, 16_384),
            compatible_version: cookie[4],
            bit_depth: cookie[5],
            pb: cookie[6],
            mb: cookie[7],
            kb: cookie[8],
            num_channels: cookie[9].clamp(1, 2),
            max_run: u16::from_be_bytes([cookie[10], cookie[11]]),
            max_frame_bytes: u32::from_be_bytes([cookie[12], cookie[13], cookie[14], cookie[15]]),
            avg_bit_rate: u32::from_be_bytes([cookie[16], cookie[17], cookie[18], cookie[19]]),
            sample_rate: u32::from_be_bytes([cookie[20], cookie[21], cookie[22], cookie[23]]).max(8_000),
        };
        if !matches!(cfg.bit_depth, 16 | 24 | 32) {
            return None;
        }
        Some(cfg)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlacError {
    UnexpectedEof,
    UnsupportedElement(u8),
    UnsupportedBitDepth(u8),
    InvalidFrameSize(usize),
    InvalidPredictorOrder(usize),
}

// Constantes officielles Apple ALAC `aglib.h` / `ag_dec.c`
const PB0: u32 = 40;
const QBSHIFT: u32 = 9;
const QB: u32 = 1 << QBSHIFT;
const MMULSHIFT: u32 = 2;
const MDNSHIFT: u32 = QBSHIFT - MMULSHIFT - 1;
const MOFF: u32 = 1 << (MDNSHIFT - 2);
const BITOFF: u32 = 24;
const MAX_PREFIX_16: u32 = 9;
const MAX_PREFIX_32: u32 = 9;
const MAX_DATATYPE_BITS_16: u32 = 16;
const N_MAX_MEAN_CLAMP: u32 = 0xFFFF;
const N_MEAN_CLAMP_VAL: u32 = 0xFFFF;

// Identifiants d'éléments syntaxiques ALAC
const ID_SCE: u8 = 0;
const ID_CPE: u8 = 1;
const ID_DSE: u8 = 4;
const ID_FIL: u8 = 6;
const ID_END: u8 = 7;

/// Lecteur de flux binaire MSB-first sans allocation.
struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
}

impl<'a> BitReader<'a> {
    #[inline]
    fn new(data: &'a [u8]) -> Self {
        Self { data, bit_pos: 0 }
    }

    #[inline]
    fn remaining_bits(&self) -> usize {
        (self.data.len() * 8).saturating_sub(self.bit_pos)
    }

    #[inline]
    fn read_bits(&mut self, count: u32) -> Result<u32, AlacError> {
        if count == 0 {
            return Ok(0);
        }
        if count > 32 || self.remaining_bits() < count as usize {
            return Err(AlacError::UnexpectedEof);
        }
        let mut val = 0u32;
        let mut rem = count as usize;
        while rem > 0 {
            let byte_idx = self.bit_pos >> 3;
            let bit_off = self.bit_pos & 7;
            let avail = 8 - bit_off;
            let take = rem.min(avail);
            let shift = avail - take;
            let mask = ((1u16 << take) - 1) as u8;
            let chunk = (self.data[byte_idx] >> shift) & mask;
            val = (val << take) | (chunk as u32);
            self.bit_pos += take;
            rem -= take;
        }
        Ok(val)
    }

    #[inline]
    fn read_bit(&mut self) -> Result<u32, AlacError> {
        self.read_bits(1)
    }

    #[inline]
    fn peek_bits_padded(&self, count: u32) -> u32 {
        let mut val = 0u32;
        let total_bits = self.data.len() * 8;
        for pos in self.bit_pos..(self.bit_pos + count as usize) {
            val <<= 1;
            if pos < total_bits {
                let b = (self.data[pos >> 3] >> (7 - (pos & 7))) & 1;
                val |= b as u32;
            }
        }
        val
    }

    #[inline]
    fn advance(&mut self, count: u32) {
        self.bit_pos = (self.bit_pos + count as usize).min(self.data.len() * 8);
    }

    #[inline]
    fn skip_bits(&mut self, count: usize) -> Result<(), AlacError> {
        if self.remaining_bits() < count {
            return Err(AlacError::UnexpectedEof);
        }
        self.bit_pos += count;
        Ok(())
    }
}

#[inline]
fn lead(m: u32) -> u32 {
    if m == 0 {
        32
    } else {
        m.leading_zeros()
    }
}

#[inline]
fn lg3a(x: u32) -> u32 {
    31 - lead(x.saturating_add(3))
}

#[inline]
fn sign_extend(val: i32, bits: u32) -> i32 {
    if bits == 0 || bits >= 32 {
        return val;
    }
    let shift = 32 - bits;
    (val << shift) >> shift
}

#[inline]
fn sign_of_int(v: i32) -> i32 {
    if v > 0 {
        1
    } else if v < 0 {
        -1
    } else {
        0
    }
}

/// Décodage Rice/Golomb 16-bit (utilisé pour les longueurs de plages de zéros).
#[inline]
fn dyn_get_16(br: &mut BitReader<'_>, m: u32, k: u32) -> u32 {
    let temp = br.peek_bits_padded(MAX_PREFIX_16 + MAX_DATATYPE_BITS_16);
    let shifted = temp << (32 - (MAX_PREFIX_16 + MAX_DATATYPE_BITS_16));
    let pre = (!shifted).leading_zeros();
    if pre >= MAX_PREFIX_16 {
        br.advance(MAX_PREFIX_16);
        let v = br.peek_bits_padded(MAX_DATATYPE_BITS_16);
        br.advance(MAX_DATATYPE_BITS_16);
        v
    } else {
        br.advance(pre + 1);
        if k <= 1 {
            pre
        } else {
            let v = br.peek_bits_padded(k);
            if v < 2 {
                br.advance(k - 1);
                pre * m
            } else {
                br.advance(k);
                pre * m + (v - 1)
            }
        }
    }
}

/// Décodage Rice/Golomb 32-bit (résidus de prédiction).
#[inline]
fn dyn_get_32(br: &mut BitReader<'_>, m: u32, k: u32, maxbits: u32) -> u32 {
    let pre_word = br.peek_bits_padded(MAX_PREFIX_32);
    let shifted = pre_word << (32 - MAX_PREFIX_32);
    let pre = (!shifted).leading_zeros();
    if pre >= MAX_PREFIX_32 {
        br.advance(MAX_PREFIX_32);
        let v = br.peek_bits_padded(maxbits);
        br.advance(maxbits);
        v
    } else {
        br.advance(pre + 1);
        if k == 1 {
            pre
        } else if k == 0 {
            0
        } else {
            let v = br.peek_bits_padded(k);
            if v < 2 {
                br.advance(k - 1);
                pre.wrapping_mul(m)
            } else {
                br.advance(k);
                pre.wrapping_mul(m).wrapping_add(v - 1)
            }
        }
    }
}

/// Décompression entropique adaptative Apple ALAC (`dyn_decomp`).
fn dyn_decomp(
    br: &mut BitReader<'_>,
    mb0: u32,
    pb: u32,
    kb: u32,
    maxbits: u32,
    out: &mut [i32],
) {
    let num_samples = out.len();
    let wb = (1u32 << kb.min(31)) - 1;
    let mut mb = mb0;
    let mut zmode: u32 = 0;
    let mut c = 0usize;

    while c < num_samples {
        let m = mb >> QBSHIFT;
        let k = lg3a(m).min(kb);
        let m_rice = (1u32 << k) - 1;

        let n = dyn_get_32(br, m_rice, k, maxbits);
        let ndecode = n.wrapping_add(zmode);
        let multiplier = -((ndecode & 1) as i32) | 1;
        let del = (((ndecode.wrapping_add(1)) >> 1) as i32).wrapping_mul(multiplier);
        out[c] = del;
        c += 1;

        mb = pb
            .wrapping_mul(n.wrapping_add(zmode))
            .wrapping_add(mb)
            .wrapping_sub((pb.wrapping_mul(mb)) >> QBSHIFT);

        if n > N_MAX_MEAN_CLAMP {
            mb = N_MEAN_CLAMP_VAL;
        }
        zmode = 0;

        if ((mb << MMULSHIFT) < QB) && (c < num_samples) {
            zmode = 1;
            let k_zero = (lead(mb).saturating_sub(BITOFF))
                .wrapping_add((mb.wrapping_add(MOFF)) >> MDNSHIFT)
                .min(kb);
            let mz = ((1u32 << k_zero) - 1) & wb;
            let run = dyn_get_16(br, mz, k_zero) as usize;
            let fill = run.min(num_samples - c);
            for slot in &mut out[c..c + fill] {
                *slot = 0;
            }
            c += fill;
            if run >= 65_535 {
                zmode = 0;
            }
            mb = 0;
        }
    }
}

/// Reconstruction par filtre FIR adaptatif Apple ALAC (`unpc_block`).
fn unpc_block(
    pc1: &[i32],
    out: &mut [i32],
    coefs_in: &[i16],
    num_active: usize,
    chanbits: u32,
    denshift: u32,
) {
    let num = pc1.len();
    if num == 0 {
        return;
    }
    if num_active == 0 {
        out.copy_from_slice(pc1);
        return;
    }

    // Cas spécial ALAC : num_active == 31 signifie prédicteur différentiel d'ordre 1 pur
    if num_active == 31 {
        let mut prev = pc1[0];
        out[0] = prev;
        for i in 1..num {
            prev = sign_extend(prev.wrapping_add(pc1[i]), chanbits);
            out[i] = prev;
        }
        return;
    }

    let mut coefs = [0i16; 32];
    let order = num_active.min(coefs_in.len()).min(31);
    coefs[..order].copy_from_slice(&coefs_in[..order]);

    // Amorçage différentiel sur les `order + 1` premiers échantillons
    out[0] = pc1[0];
    let warm = (order + 1).min(num);
    for i in 1..warm {
        out[i] = sign_extend(out[i - 1].wrapping_add(pc1[i]), chanbits);
    }

    let denhalf: i32 = if denshift > 0 { 1i32 << (denshift - 1) } else { 0 };
    let lim = order + 1;

    for i in lim..num {
        let top = out[i - lim];
        let mut sum1: i32 = denhalf;
        for j in 0..order {
            let d = out[i - 1 - j].wrapping_sub(top);
            sum1 = sum1.wrapping_add(d.wrapping_mul(coefs[j] as i32));
        }

        let del = pc1[i];
        let mut del0 = del;
        let sg = sign_of_int(del);

        let pred = sum1 >> denshift;
        let val = top.wrapping_add(pred).wrapping_add(del);
        out[i] = sign_extend(val, chanbits);

        if sg > 0 {
            for j in (0..order).rev() {
                let dd = top.wrapping_sub(out[i - 1 - j]);
                let sgn = sign_of_int(dd);
                coefs[j] = coefs[j].wrapping_sub(sgn as i16);
                if dd == 0 {
                    continue;
                }
                let step = (dd.wrapping_mul(sgn)) >> denshift;
                del0 = del0.wrapping_sub(step.wrapping_mul((order - j) as i32));
                if del0 <= 0 {
                    break;
                }
            }
        } else if sg < 0 {
            for j in (0..order).rev() {
                let dd = top.wrapping_sub(out[i - 1 - j]);
                let sgn = sign_of_int(dd);
                coefs[j] = coefs[j].wrapping_add(sgn as i16);
                if dd == 0 {
                    continue;
                }
                let step = (dd.wrapping_mul(-sgn)) >> denshift;
                del0 = del0.wrapping_sub(step.wrapping_mul((order - j) as i32));
                if del0 >= 0 {
                    break;
                }
            }
        }
    }
}

/// Décorrélation stéréo Apple ALAC (`unmix16`).
fn unmix_stereo(
    u: &[i32],
    v: &[i32],
    mix_bits: u32,
    mix_res: i32,
    shift_bits: u32,
    out_interleaved: &mut Vec<i16>,
) {
    let n = u.len().min(v.len());
    out_interleaved.reserve(n * 2);
    if mix_res != 0 {
        for i in 0..n {
            let r = u[i].wrapping_sub((v[i].wrapping_mul(mix_res)) >> mix_bits);
            let l = r.wrapping_add(v[i]);
            let ls = if shift_bits > 0 { l >> shift_bits } else { l };
            let rs = if shift_bits > 0 { r >> shift_bits } else { r };
            out_interleaved.push(ls as i16);
            out_interleaved.push(rs as i16);
        }
    } else {
        for i in 0..n {
            let ls = if shift_bits > 0 { u[i] >> shift_bits } else { u[i] };
            let rs = if shift_bits > 0 { v[i] >> shift_bits } else { v[i] };
            out_interleaved.push(ls as i16);
            out_interleaved.push(rs as i16);
        }
    }
}

/// Décodeur ALAC réutilisable par session RAOP (buffers internes pré-alloués).
pub struct AlacDecoder {
    config: AlacConfig,
    pred_u: Vec<i32>,
    pred_v: Vec<i32>,
    mix_u: Vec<i32>,
    mix_v: Vec<i32>,
    shift_u: Vec<u16>,
    shift_v: Vec<u16>,
}

impl AlacDecoder {
    pub fn new(config: AlacConfig) -> Self {
        let cap = config.frame_length as usize;
        Self {
            config,
            pred_u: Vec::with_capacity(cap),
            pred_v: Vec::with_capacity(cap),
            mix_u: Vec::with_capacity(cap),
            mix_v: Vec::with_capacity(cap),
            shift_u: Vec::with_capacity(cap),
            shift_v: Vec::with_capacity(cap),
        }
    }

    pub fn config(&self) -> AlacConfig {
        self.config
    }

    /// Décode un paquet ALAC complet en échantillons PCM 16-bit entrelacés (`[L, R, L, R, ...]` ou mono).
    pub fn decode_packet(&mut self, packet: &[u8], out_pcm: &mut Vec<i16>) -> Result<usize, AlacError> {
        out_pcm.clear();
        let mut br = BitReader::new(packet);
        let mut decoded_frames = 0usize;

        while br.remaining_bits() >= 3 {
            let tag = br.read_bits(3)? as u8;
            match tag {
                ID_END => break,
                ID_FIL => {
                    let mut count = br.read_bits(4)? as usize;
                    if count == 15 {
                        count += br.read_bits(8)? as usize - 1;
                    }
                    br.skip_bits(count * 8)?;
                }
                ID_DSE => {
                    let _element_tag = br.read_bits(4)?;
                    let align = br.read_bit()?;
                    let mut count = br.read_bits(8)? as usize;
                    if count == 255 {
                        count += br.read_bits(8)? as usize;
                    }
                    if align != 0 {
                        let rem = br.bit_pos & 7;
                        if rem != 0 {
                            br.skip_bits(8 - rem)?;
                        }
                    }
                    br.skip_bits(count * 8)?;
                }
                ID_SCE => {
                    decoded_frames = self.decode_sce(&mut br, out_pcm)?;
                }
                ID_CPE => {
                    decoded_frames = self.decode_cpe(&mut br, out_pcm)?;
                }
                other => return Err(AlacError::UnsupportedElement(other)),
            }
        }
        Ok(decoded_frames)
    }

    fn read_frame_header(&self, br: &mut BitReader<'_>) -> Result<(usize, u32, bool), AlacError> {
        let _element_tag = br.read_bits(4)?;
        let _unused = br.read_bits(12)?;
        let has_size = br.read_bit()? != 0;
        let unused_bytes = br.read_bits(2)?;
        let escape_flag = br.read_bit()? != 0;
        let num_samples = if has_size {
            br.read_bits(32)? as usize
        } else {
            self.config.frame_length as usize
        };
        if num_samples == 0 || num_samples > 16_384 {
            return Err(AlacError::InvalidFrameSize(num_samples));
        }
        Ok((num_samples, unused_bytes, escape_flag))
    }

    fn read_predictor_params(br: &mut BitReader<'_>) -> Result<(u8, u32, u32, usize, [i16; 32]), AlacError> {
        let mode = br.read_bits(4)? as u8;
        let den_shift = br.read_bits(4)?;
        let pb_factor = br.read_bits(3)?;
        let num = br.read_bits(5)? as usize;
        if num > 31 {
            return Err(AlacError::InvalidPredictorOrder(num));
        }
        let mut coefs = [0i16; 32];
        for c in coefs.iter_mut().take(num) {
            *c = br.read_bits(16)? as i16;
        }
        Ok((mode, den_shift, pb_factor, num, coefs))
    }

    fn decode_sce(&mut self, br: &mut BitReader<'_>, out_pcm: &mut Vec<i16>) -> Result<usize, AlacError> {
        let (num_samples, unused_bytes, escape_flag) = self.read_frame_header(br)?;
        let bd = self.config.bit_depth as u32;
        if !matches!(bd, 16 | 24 | 32) {
            return Err(AlacError::UnsupportedBitDepth(self.config.bit_depth));
        }

        if escape_flag {
            out_pcm.reserve(num_samples);
            let downshift = bd.saturating_sub(16);
            for _ in 0..num_samples {
                let raw = sign_extend(br.read_bits(bd)? as i32, bd);
                out_pcm.push((raw >> downshift) as i16);
            }
            return Ok(num_samples);
        }

        // En mode SCE compressé, ALAC écrit quand même 16 bits mix_bits/mix_res (=0)
        let _mix_bits = br.read_bits(8)?;
        let _mix_res = br.read_bits(8)?;
        let (mode_u, den_u, pb_u, num_u, coefs_u) = Self::read_predictor_params(br)?;

        let bytes_shifted = unused_bytes;
        let shift_bits = bytes_shifted * 8;
        let chan_bits = bd.saturating_sub(shift_bits);

        self.shift_u.clear();
        if bytes_shifted > 0 {
            self.shift_u.resize(num_samples, 0);
            for s in &mut self.shift_u {
                *s = br.read_bits(shift_bits)? as u16;
            }
        }

        self.pred_u.resize(num_samples, 0);
        self.mix_u.resize(num_samples, 0);

        let pb_eff = ((self.config.pb as u32) * pb_u) / 4;
        dyn_decomp(
            br,
            self.config.mb as u32,
            pb_eff.min(PB0 * 2),
            self.config.kb as u32,
            chan_bits,
            &mut self.pred_u,
        );

        if mode_u == 15 {
            unpc_block(&self.pred_u, &mut self.mix_u, &coefs_u, 31, chan_bits, 0);
            self.pred_u.copy_from_slice(&self.mix_u);
        }
        unpc_block(&self.pred_u, &mut self.mix_u, &coefs_u, num_u, chan_bits, den_u);

        let downshift = bd.saturating_sub(16);
        out_pcm.reserve(num_samples);
        for i in 0..num_samples {
            let mut v = self.mix_u[i];
            if bytes_shifted > 0 {
                v = (v << shift_bits) | (self.shift_u[i] as i32);
            }
            out_pcm.push((v >> downshift) as i16);
        }
        Ok(num_samples)
    }

    fn decode_cpe(&mut self, br: &mut BitReader<'_>, out_pcm: &mut Vec<i16>) -> Result<usize, AlacError> {
        let (num_samples, unused_bytes, escape_flag) = self.read_frame_header(br)?;
        let bd = self.config.bit_depth as u32;
        if !matches!(bd, 16 | 24 | 32) {
            return Err(AlacError::UnsupportedBitDepth(self.config.bit_depth));
        }

        if escape_flag {
            out_pcm.reserve(num_samples * 2);
            let downshift = bd.saturating_sub(16);
            for _ in 0..num_samples {
                let l = sign_extend(br.read_bits(bd)? as i32, bd);
                let r = sign_extend(br.read_bits(bd)? as i32, bd);
                out_pcm.push((l >> downshift) as i16);
                out_pcm.push((r >> downshift) as i16);
            }
            return Ok(num_samples);
        }

        let mix_bits = br.read_bits(8)?;
        let mix_res = br.read_bits(8)? as i32;
        let (mode_u, den_u, pb_u, num_u, coefs_u) = Self::read_predictor_params(br)?;
        let (mode_v, den_v, pb_v, num_v, coefs_v) = Self::read_predictor_params(br)?;

        let bytes_shifted = unused_bytes;
        let shift_bits = bytes_shifted * 8;
        let chan_bits = bd.saturating_sub(shift_bits) + 1;

        self.shift_u.clear();
        self.shift_v.clear();
        if bytes_shifted > 0 {
            self.shift_u.resize(num_samples, 0);
            self.shift_v.resize(num_samples, 0);
            for i in 0..num_samples {
                self.shift_u[i] = br.read_bits(shift_bits)? as u16;
                self.shift_v[i] = br.read_bits(shift_bits)? as u16;
            }
        }

        self.pred_u.resize(num_samples, 0);
        self.pred_v.resize(num_samples, 0);
        self.mix_u.resize(num_samples, 0);
        self.mix_v.resize(num_samples, 0);

        let pb_u_eff = ((self.config.pb as u32) * pb_u) / 4;
        dyn_decomp(
            br,
            self.config.mb as u32,
            pb_u_eff,
            self.config.kb as u32,
            chan_bits,
            &mut self.pred_u,
        );
        if mode_u == 15 {
            unpc_block(&self.pred_u, &mut self.mix_u, &coefs_u, 31, chan_bits, 0);
            self.pred_u.copy_from_slice(&self.mix_u);
        }
        unpc_block(&self.pred_u, &mut self.mix_u, &coefs_u, num_u, chan_bits, den_u);

        let pb_v_eff = ((self.config.pb as u32) * pb_v) / 4;
        dyn_decomp(
            br,
            self.config.mb as u32,
            pb_v_eff,
            self.config.kb as u32,
            chan_bits,
            &mut self.pred_v,
        );
        if mode_v == 15 {
            unpc_block(&self.pred_v, &mut self.mix_v, &coefs_v, 31, chan_bits, 0);
            self.pred_v.copy_from_slice(&self.mix_v);
        }
        unpc_block(&self.pred_v, &mut self.mix_v, &coefs_v, num_v, chan_bits, den_v);

        if bytes_shifted > 0 {
            for i in 0..num_samples {
                self.mix_u[i] = (self.mix_u[i] << shift_bits) | (self.shift_u[i] as i32);
                self.mix_v[i] = (self.mix_v[i] << shift_bits) | (self.shift_v[i] as i32);
            }
        }
        let downshift = bd.saturating_sub(16);
        unmix_stereo(&self.mix_u, &self.mix_v, mix_bits, mix_res, downshift, out_pcm);
        Ok(num_samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex_to_bytes(hex: &str) -> Vec<u8> {
        let clean: Vec<u8> = hex.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
        clean
            .chunks_exact(2)
            .map(|c| u8::from_str_radix(std::str::from_utf8(c).unwrap(), 16).unwrap())
            .collect()
    }

    #[test]
    fn parses_sdp_fmtp_and_magic_cookie() {
        let cfg = AlacConfig::from_sdp_fmtp("96 352 0 16 40 10 14 2 255 0 0 44100")
            .expect("valid AirPlay fmtp");
        assert_eq!(cfg, AlacConfig::default());

        let cookie = hex_to_bytes("000010000010280a0e02000000004004001588800000ac44");
        let cfg2 = AlacConfig::from_magic_cookie(&cookie).expect("valid MP4 cookie");
        assert_eq!(cfg2.frame_length, 4096);
        assert_eq!(cfg2.bit_depth, 16);
        assert_eq!(cfg2.pb, 40);
        assert_eq!(cfg2.mb, 10);
        assert_eq!(cfg2.kb, 14);
        assert_eq!(cfg2.num_channels, 2);
        assert_eq!(cfg2.sample_rate, 44_100);
    }

    #[test]
    fn bit_exact_decode_ffmpeg_stereo_chord_fir_rice() {
        // Vecteur réel généré par FFmpeg `-c:a alac -frame_size 352` (44.1 kHz, 16-bit stéréo)
        let pkt = hex_to_bytes(
            "200010000002c000000b0c00d9fee600d9ff600069ffe20d0c0185fe32014fff2e005ffff00ff82edffe0b7cff82c2be337b1be4682027814258082180009088160809844141d0801c301e28161006000808246051800940a4f092cb0748682b1d9d3f5a934559a6aed25766a8af632757b2260830524a5ea51673d1943c31c041a42635dc1f29fc476e2fc2cf6b3bd5e1fccb1dadbebebf3b437d0b289841b1c35c194c6e6c2a2ec93ca0d25d8a4d5c5074833881cfaeffa2380ff3279c9e71f987e41f887d51e010f1135b4552ace598d121758a4eba11216dd669324134d96edafba5f4bbe20be60f48fb69b8886854ecb3f65fe0b0f3a655a1b4dda32f0c3744a34275cf16693964ef93dc7fca6e80794262f2e4086941307f2b765911d9b09a6c6a0cd44806c315875e5e31c715396decafcf1fcc86d91b7e86af0f1e8d611744e852634f765961008312c72e52ce6a231e2451380279ffe1770fe2ce5e70fb6d7487214200c41e09c1a064120680c1402000a00c0a0a210a0d0c110c110c111434511143c40d0c3483c43443d634e2c60c632960772697e2598e83a8660a6cba2f3fe55ef9473e79f1c7439e82ca6b0d1669b855cb60f17af47ae000f10ef15829074cce2a1a55165e4a4580f30b4937fdbc5f4ccce8d7591dc9ca3650e52986c2ce5c47d1f26816bf974859c98d1822853d0750460cda8880551f37af116f3da9ad73b636b9a64800e5c61246cf3b4ed3b4ecce34e5fd68e39343cd25f141ec7892359d48125de9ec99bde9a3d4bcff2bb859aa8d5466906c1491a4425c084596bf598748b2f8b2f9b3fa32f89f00efe2a4d2625980855e28b8e602602c602ce5d80005c87bd3c0"
        );
        let mut expected = Vec::with_capacity(352 * 2);
        for n in 0..352 {
            let t = n as f64 / 44_100.0;
            let l = (12_000.0 * (2.0 * std::f64::consts::PI * 440.0 * t).sin()
                + 4_000.0 * (2.0 * std::f64::consts::PI * 1320.0 * t).sin())
            .round() as i16;
            let r = (10_000.0 * (2.0 * std::f64::consts::PI * 659.25 * t).sin()
                + 3_000.0 * (2.0 * std::f64::consts::PI * 880.0 * t).cos())
            .round() as i16;
            expected.push(l);
            expected.push(r);
        }

        let mut dec = AlacDecoder::new(AlacConfig::default());
        let mut decoded = Vec::new();
        let frames = dec.decode_packet(&pkt, &mut decoded).expect("decode stereo chord");
        assert_eq!(frames, 352);
        assert_eq!(decoded, expected);
    }

    #[test]
    fn bit_exact_decode_ffmpeg_stereo_sparse_zero_run() {
        let pkt = hex_to_bytes(
            "200010000002c000001309fe79ff6bffc7ffee1309fe61ff59ffbdffea2ffc24a1fc17aca0b297fc3a7800000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000007fc1349ff0754fd3f094defed2ffc39f80000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000f97fc1347fc9b593c8effc1e3200000000000000000000000000000000000000000000000000000000000000000000000000000000000000003fe09a4fe39a79bc57fe0ef300000000000017fe0bb7ff8130aee64907fe13570000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000007fc0f6bff044f7424d89fff833a3fe132d000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000003efff03da7e319b3a0f7fc19000000000000000000000000000000000000000000000000000000000000000000000000000000000000007fc0f6bf8865cd831ff06310000000000007"
        );
        let mut expected = vec![0i16; 352 * 2];
        for k in [5usize, 100, 101, 250, 340] {
            expected[k * 2] = if k % 2 == 0 { 1234 } else { -2345 };
            expected[k * 2 + 1] = if k % 2 == 0 { -987 } else { 1500 };
        }

        let mut dec = AlacDecoder::new(AlacConfig::default());
        let mut decoded = Vec::new();
        let frames = dec.decode_packet(&pkt, &mut decoded).expect("decode sparse zero-run");
        assert_eq!(frames, 352);
        assert_eq!(decoded, expected);
    }

    #[test]
    fn bit_exact_decode_ffmpeg_mono_sce() {
        let pkt = hex_to_bytes(
            "000010000002c000000d0a0179fe520123ff6400300ff8548ffc2a0bfe14c9f0f3dff02c1c00c2200000060f828260e05848041308028b0307100605890f8a29181490b243cb17306d66d46ce5ca5ca74e84744cc7ecb2000aa38c0e2654804c132ae77db364a2f92d92d92b9ada298a0b83dcf63509032ef1ab01cbcd3b655c1f1c9091d43a8658ec1d8dd8d570a62dfbe34b1ea6ce96592ed9fb295d299d34ae76d7152f9e4ae68dac6a966599e658e0e5a3fa3cde749d278beb7d6bd23b23c25c25c23b99422434ca908d1244b2db1f0d42d96c9f07cb25724efa5f4c55c56be96ceb9d74b632b0040274d37eb8f26dd9c9c3bbb7cf6f16ee4ddc5b38f7726ce1d7c13ea459d048619306348140554c2b8ee3c132ae56ceda62b66adf2be99ab920b62f80"
        );
        let expected: Vec<i16> = (0..352)
            .map(|n| (18_000.0 * (2.0 * std::f64::consts::PI * 528.0 * (n as f64) / 44_100.0).sin()).round() as i16)
            .collect();

        let cfg = AlacConfig { num_channels: 1, ..AlacConfig::default() };
        let mut dec = AlacDecoder::new(cfg);
        let mut decoded = Vec::new();
        let frames = dec.decode_packet(&pkt, &mut decoded).expect("decode mono SCE");
        assert_eq!(frames, 352);
        assert_eq!(decoded, expected);
    }

    #[test]
    fn bit_exact_decode_verbatim_stereo_escape() {
        // Construit un paquet ALAC verbatim CPE de 4 frames stéréo :
        // tag=1 (001), elem=0 (0000), unused=0 (12b), has_size=1 (1b), unused_bytes=0 (00), escape=1 (1b), size=4 (32b)
        // + 8 échantillons 16-bit big-endian + ID_END (111)
        let samples: [i16; 8] = [1000, -1000, 32767, -32768, 42, -42, 0, 12345];
        let mut bits: Vec<u8> = Vec::new();
        let mut push_bits = |val: u32, n: u32| {
            for i in (0..n).rev() {
                bits.push(((val >> i) & 1) as u8);
            }
        };
        push_bits(1, 3); // ID_CPE
        push_bits(0, 4); // tag
        push_bits(0, 12); // unused
        push_bits(1, 1); // has_size
        push_bits(0, 2); // unused_bytes
        push_bits(1, 1); // escape = verbatim
        push_bits(4, 32); // 4 frames
        for &s in &samples {
            push_bits((s as u16) as u32, 16);
        }
        push_bits(7, 3); // ID_END
        while bits.len() % 8 != 0 {
            bits.push(0);
        }
        let pkt: Vec<u8> = bits
            .chunks_exact(8)
            .map(|c| c.iter().fold(0u8, |acc, &b| (acc << 1) | b))
            .collect();

        let mut dec = AlacDecoder::new(AlacConfig::default());
        let mut decoded = Vec::new();
        let frames = dec.decode_packet(&pkt, &mut decoded).expect("decode verbatim CPE");
        assert_eq!(frames, 4);
        assert_eq!(decoded, samples);
    }

    #[test]
    fn bit_exact_decode_ffmpeg_stereo_correlated_unmix16() {
        // Signal stéréo corrélé (mid/side actif : mix_res != 0) encodé par FFmpeg ALAC 352 frames
        let pkt = hex_to_bytes(
            "200010000002c03e020d0c0173fe560137ff3c0053fff40d0a0143fedc0093ffc00011ff031fffc1029fe15ff04f7bbba5dae044120141400c1c00010360a0a830120e0106ca83428003018701040a4470d031250894324a129210012b1691681671e634c913d131a624c049b1494c507980e43d1e6d9b094d672acaf4abcde72bd32b656cad95af29ac3d653324c55728722df4e9707a4b25aad69795695b5713ce7ac6b3e9fd68e146892b8a5899108e92363015b9c54c4b71d49bdaf6be32ce1242684d0a1d119a479b346ad9a60f6f0c32144c6c57df6edcecaf1df8efc78b3e8d7b37eee2a34a8d09b325ca8f121c281b71969348d4b0a60020104f750cb18971d438387bac1c3d655783895697b5e93944b4523ba60b15cd9b7f4dfdacd58f563d597569ff8320000004020403020405081018804181040c190308304208104410d422186a310822407524263644019e6f91cc403842138909ab02658f839aa12055dd5c1c80f5569dc43b99cab8e4ab99ace669e88f416ee1115a4207ab99cd3d5c0b19a82265aa90018c2b1ed74b78b165be4972d290b7d9dbee7668b7cb3828f4fd3e2e57123d223d2519ccd391da2f39564ab49571c4801e87a9513e671da95a70d6101677bd175dbeee047c"
        );
        let mut expected = Vec::with_capacity(352 * 2);
        for n in 0..352 {
            let t = n as f64 / 44_100.0;
            let mid = 14_000.0 * (2.0 * std::f64::consts::PI * 440.0 * t).sin()
                + 5_000.0 * (2.0 * std::f64::consts::PI * 220.0 * t).sin();
            let side = 800.0 * (2.0 * std::f64::consts::PI * 110.0 * t).cos();
            expected.push((mid + side).round() as i16);
            expected.push((mid - side).round() as i16);
        }

        let mut dec = AlacDecoder::new(AlacConfig::default());
        let mut decoded = Vec::new();
        let frames = dec.decode_packet(&pkt, &mut decoded).expect("decode mid/side stereo");
        assert_eq!(frames, 352);
        assert_eq!(decoded, expected);
    }
}
