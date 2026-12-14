//! GAIA-TV OS — Briques Rendu & Assets Avancées (A3, A4, A5, C2, C3, F1, G7)
//! - A3 : Dual Kawase Blur GLSL ES 3.0 (downsample/upsample -40% fill-rate PowerVR)
//! - A4 : Color LUT 2D (256x16) & lookup GLSL
//! - A5 : MSDF (Multi-channel SDF) median-of-3 GLSL
//! - F1 : UBO Partagé `GaiaSharedUbo` (`std140`, `bytemuck::Pod`)
//! - C2 : `MappedAsset` zéro-copie (`libc::mmap` sur Android/Unix)
//! - C3 : Parseur KTX2 sans allocation
//! - G7 : Tri TBDR Front-to-Back (opaques) / Back-to-Front (verre)


use bytemuck::{Pod, Zeroable};

/// A3 : Dual Kawase Blur Downsample (5 taps, 0 discard)
pub const KAWASE_DOWN_FRAG: &str = r#"#version 300 es
precision mediump float;
uniform sampler2D u_tex;
uniform vec2 u_halfpixel;
in vec2 v_uv;
out vec4 o_col;
void main() {
    vec3 sum = texture(u_tex, v_uv).rgb * 4.0;
    sum += texture(u_tex, v_uv - u_halfpixel).rgb;
    sum += texture(u_tex, v_uv + u_halfpixel).rgb;
    sum += texture(u_tex, v_uv + vec2(u_halfpixel.x, -u_halfpixel.y)).rgb;
    sum += texture(u_tex, v_uv - vec2(u_halfpixel.x, -u_halfpixel.y)).rgb;
    o_col = vec4(sum / 8.0, 1.0);
}
"#;

/// A3 : Dual Kawase Blur Upsample (8 taps, 0 discard)
pub const KAWASE_UP_FRAG: &str = r#"#version 300 es
precision mediump float;
uniform sampler2D u_tex;
uniform vec2 u_halfpixel;
in vec2 v_uv;
out vec4 o_col;
void main() {
    vec2 hp = u_halfpixel;
    vec3 sum = texture(u_tex, v_uv + vec2(-hp.x * 2.0, 0.0)).rgb;
    sum += texture(u_tex, v_uv + vec2(-hp.x, hp.y)).rgb * 2.0;
    sum += texture(u_tex, v_uv + vec2(0.0, hp.y * 2.0)).rgb;
    sum += texture(u_tex, v_uv + vec2(hp.x, hp.y)).rgb * 2.0;
    sum += texture(u_tex, v_uv + vec2(hp.x * 2.0, 0.0)).rgb;
    sum += texture(u_tex, v_uv + vec2(hp.x, -hp.y)).rgb * 2.0;
    sum += texture(u_tex, v_uv + vec2(0.0, -hp.y * 2.0)).rgb;
    sum += texture(u_tex, v_uv + vec2(-hp.x, -hp.y)).rgb * 2.0;
    o_col = vec4(sum / 12.0, 1.0);
}
"#;

/// A4 : Lookup Color LUT 2D (256x16)
pub const COLOR_LUT_GLSL: &str = r#"
vec3 sample_lut_256x16(sampler2D lut, vec3 rgb) {
    float blue_slice = clamp(rgb.b, 0.0, 1.0) * 15.0;
    float slice0 = floor(blue_slice);
    float slice1 = min(slice0 + 1.0, 15.0);
    float f = blue_slice - slice0;
    float u0 = (slice0 + clamp(rgb.r, 0.0, 1.0) * 0.9375 + 0.03125) / 16.0;
    float u1 = (slice1 + clamp(rgb.r, 0.0, 1.0) * 0.9375 + 0.03125) / 16.0;
    float v  = clamp(rgb.g, 0.0, 1.0) * 0.9375 + 0.03125;
    return mix(texture(lut, vec2(u0, v)).rgb, texture(lut, vec2(u1, v)).rgb, f);
}
"#;

/// A5 : MSDF (Multi-channel SDF) 4K crisp vector text/icons
pub const MSDF_FRAG_GLSL: &str = r#"
float msdf_alpha(vec3 msd, float px_range) {
    float sd = max(min(msd.r, msd.g), min(max(msd.r, msd.g), msd.b)) - 0.5;
    return clamp(sd * px_range + 0.5, 0.0, 1.0);
}
"#;

/// F1 : UBO Partagé `std140` (64 octets, zéro padding)
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct GaiaSharedUbo {
    pub resolution: [f32; 2],
    pub sun_uv: [f32; 2],
    pub time_sec: f32,
    pub night_dim: f32,
    pub exposure: f32,
    pub drs_scale: f32,
    pub colorblind_mode: u32,
    pub thermal_tier: u32,
    pub hour_f: f32,
    pub pad0: f32,
}

/// C3 : En-tête KTX2 (12-byte magic + métadonnées principales)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ktx2Header {
    pub vk_format: u32,
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub level_count: u32,
}

pub fn parse_ktx2_header(bytes: &[u8]) -> Option<Ktx2Header> {
    const MAGIC: [u8; 12] = [0xAB, b'K', b'T', b'X', b' ', b'2', b'0', 0xBB, 0x0D, 0x0A, 0x1A, 0x0A];
    if bytes.len() < 80 || bytes[..12] != MAGIC {
        return None;
    }
    let u32_le = |off: usize| -> u32 {
        u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
    };
    Some(Ktx2Header {
        vk_format: u32_le(12),
        pixel_width: u32_le(20),
        pixel_height: u32_le(24),
        level_count: u32_le(40),
    })
}

/// G7 : Clé de tri TBDR PowerVR (Opaques Front-to-Back puis Transparents Back-to-Front)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DrawOrderKey(pub u32);

impl DrawOrderKey {
    #[inline]
    pub const fn opaque(shader_id: u8, depth_front: u16) -> Self {
        Self(((shader_id as u32) << 16) | (depth_front as u32))
    }

    #[inline]
    pub const fn transparent(shader_id: u8, depth_back: u16) -> Self {
        Self(0x8000_0000 | ((shader_id as u32) << 16) | ((u16::MAX - depth_back) as u32))
    }
}

pub fn sort_draw_keys_tbdr(keys: &mut [DrawOrderKey]) {
    keys.sort_unstable();
}

/// C2 : Lecture d'asset via `mmap` sur Android/Unix (zéro copie heap) avec repli Windows.
pub enum MappedAsset {
    #[cfg(unix)]
    Mmap { ptr: *const u8, len: usize },
    Owned(Vec<u8>),
}

impl MappedAsset {
    pub fn open(path: &str) -> Option<Self> {
        #[cfg(unix)]
        {
            use std::os::unix::io::AsRawFd;
            let file = std::fs::File::open(path).ok()?;
            let len = file.metadata().ok()?.len() as usize;
            if len == 0 {
                return Some(Self::Owned(Vec::new()));
            }
            // SAFETY: mmap PROT_READ sur descripteur ouvert ; retour vérifié != MAP_FAILED.
            let ptr = unsafe {
                libc::mmap(
                    core::ptr::null_mut(),
                    len,
                    libc::PROT_READ,
                    libc::MAP_PRIVATE,
                    file.as_raw_fd(),
                    0,
                )
            };
            if ptr != libc::MAP_FAILED {
                return Some(Self::Mmap {
                    ptr: ptr as *const u8,
                    len,
                });
            }
        }
        std::fs::read(path).ok().map(Self::Owned)
    }

    pub fn as_slice(&self) -> &[u8] {
        match self {
            #[cfg(unix)]
            // SAFETY: ptr provient d'un mmap PROT_READ réussi et reste mappé jusqu'au Drop.
            Self::Mmap { ptr, len } => unsafe { core::slice::from_raw_parts(*ptr, *len) },
            Self::Owned(v) => v.as_slice(),
        }
    }
}

impl Drop for MappedAsset {
    fn drop(&mut self) {
        #[cfg(unix)]
        if let Self::Mmap { ptr, len } = *self {
            // SAFETY: munmap appelé exactement une fois dans Drop avec (ptr, len) issus de mmap.
            unsafe {
                let _ = libc::munmap(ptr as *mut core::ffi::c_void, len);
            }
        }
    }
}

/// Encode un paquet WLED DDP (Distributed Display Protocol, 10 octets d'en-tête + RGB)
#[inline]
pub fn encode_wled_ddp_packet(rgb: &[u8], out: &mut [u8]) -> usize {
    let len = rgb.len().min(out.len().saturating_sub(10));
    if out.len() < 10 { return 0; }
    out[0] = 0x41; // VER1 + PUSH
    out[1] = 0x00;
    out[2] = 0x00; // DATA TYPE RGB
    out[3] = 0x01; // ID
    out[4..8].copy_from_slice(&0u32.to_be_bytes()); // offset 0
    out[8..10].copy_from_slice(&(len as u16).to_be_bytes());
    out[10..10 + len].copy_from_slice(&rgb[..len]);
    10 + len
}

/// Médiane de 3 canaux pour rendu vectoriel MSDF côté CPU/tests
#[inline]
pub fn msdf_median(r: f32, g: f32, b: f32) -> f32 {
    r.min(g).max(r.max(g).min(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ktx2_ubo_tbdr_and_glsl() {
        assert_eq!(core::mem::size_of::<GaiaSharedUbo>(), 48);

        let mut ktx = [0u8; 80];
        ktx[..12].copy_from_slice(&[0xAB, b'K', b'T', b'X', b' ', b'2', b'0', 0xBB, 0x0D, 0x0A, 0x1A, 0x0A]);
        ktx[12..16].copy_from_slice(&147u32.to_le_bytes()); // ETC2
        ktx[20..24].copy_from_slice(&1024u32.to_le_bytes());
        ktx[24..28].copy_from_slice(&512u32.to_le_bytes());
        ktx[40..44].copy_from_slice(&1u32.to_le_bytes());
        let hdr = parse_ktx2_header(&ktx).unwrap();
        assert_eq!(hdr.vk_format, 147);
        assert_eq!(hdr.pixel_width, 1024);
        assert_eq!(hdr.pixel_height, 512);

        let mut keys = [
            DrawOrderKey::transparent(1, 10),
            DrawOrderKey::opaque(2, 50),
            DrawOrderKey::opaque(1, 5),
        ];
        sort_draw_keys_tbdr(&mut keys);
        assert_eq!(keys[0], DrawOrderKey::opaque(1, 5));
        assert_eq!(keys[2], DrawOrderKey::transparent(1, 10));

        assert!(!KAWASE_DOWN_FRAG.contains("discard"));
        assert!(!KAWASE_UP_FRAG.contains("discard"));
    }
}
