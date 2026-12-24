//! GAIA-TV OS — Couche d'abstraction `GpuBackend`, profils GPU & parseur KTX2 (Lot 17.4)
//! Prépare la migration textures KTX2 / Basis Universal et un prototype Vulkan 1.1
//! tout en conservant OpenGL ES 3.2 par défaut sur PowerVR SGX / Android TV / Mesa CI.

pub const KTX2_MAGIC: [u8; 12] = [
    0xAB, 0x4B, 0x54, 0x58, 0x20, 0x32, 0x30, 0xBB, 0x0D, 0x0A, 0x1A, 0x0A,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuBackendKind {
    Gles32,
    Vulkan11Proto,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuVendorProfile {
    PowerVrSgx,
    Adreno,
    Mali,
    MesaSoftware,
    Generic,
}

impl GpuVendorProfile {
    pub const fn label(self) -> &'static str {
        match self {
            Self::PowerVrSgx => "PowerVR SGX/Rogue (TBDR)",
            Self::Adreno => "Qualcomm Adreno",
            Self::Mali => "ARM Mali (TBDR)",
            Self::MesaSoftware => "Mesa llvmpipe (CI)",
            Self::Generic => "GPU Générique",
        }
    }
}

pub fn detect_gpu_profile(renderer: &str, vendor: &str) -> GpuVendorProfile {
    let r = renderer.to_ascii_lowercase();
    let v = vendor.to_ascii_lowercase();
    if r.contains("powervr") || v.contains("imagination") || r.contains("rogue") {
        GpuVendorProfile::PowerVrSgx
    } else if r.contains("adreno") || v.contains("qualcomm") {
        GpuVendorProfile::Adreno
    } else if r.contains("mali") || v.contains("arm") {
        GpuVendorProfile::Mali
    } else if r.contains("llvmpipe") || r.contains("softpipe") || v.contains("mesa") {
        GpuVendorProfile::MesaSoftware
    } else {
        GpuVendorProfile::Generic
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GpuCapabilities {
    pub backend: GpuBackendKind,
    pub vendor: GpuVendorProfile,
    pub max_texture_array_layers: u16,
    pub avoid_discard_tbdr: bool,
    pub supports_etc2: bool,
    pub supports_astc: bool,
    pub supports_ktx2_basis: bool,
    pub recommended_vram_budget_mb: u16,
}

pub trait GpuBackend {
    fn kind(&self) -> GpuBackendKind;
    fn capabilities(&self) -> GpuCapabilities;
    fn vendor_label(&self) -> &'static str {
        self.capabilities().vendor.label()
    }
    fn should_avoid_discard(&self) -> bool {
        self.capabilities().avoid_discard_tbdr
    }
    fn recommended_atlas_layers(&self) -> u16 {
        self.capabilities().max_texture_array_layers
    }
}

/// Backend OpenGL ES 3.2 par défaut (Android TV + Mesa Software GL CI).
#[derive(Clone, Copy, Debug)]
pub struct Gles32Backend {
    caps: GpuCapabilities,
}

impl Gles32Backend {
    pub fn from_gl_strings(renderer: &str, vendor: &str) -> Self {
        let profile = detect_gpu_profile(renderer, vendor);
        let (layers, avoid_discard, astc, vram_mb) = match profile {
            GpuVendorProfile::PowerVrSgx => (128, true, false, 64),
            GpuVendorProfile::Mali => (128, true, true, 96),
            GpuVendorProfile::Adreno => (256, false, true, 128),
            GpuVendorProfile::MesaSoftware => (128, true, false, 128),
            GpuVendorProfile::Generic => (128, true, false, 64),
        };
        Self {
            caps: GpuCapabilities {
                backend: GpuBackendKind::Gles32,
                vendor: profile,
                max_texture_array_layers: layers,
                avoid_discard_tbdr: avoid_discard,
                supports_etc2: true,
                supports_astc: astc,
                supports_ktx2_basis: false,
                recommended_vram_budget_mb: vram_mb,
            },
        }
    }
}

impl GpuBackend for Gles32Backend {
    fn kind(&self) -> GpuBackendKind {
        GpuBackendKind::Gles32
    }
    fn capabilities(&self) -> GpuCapabilities {
        self.caps
    }
}

/// Prototype de descripteur Vulkan 1.1 pour SoC ARM64 récents (ASTC + KTX2/Basis).
#[derive(Clone, Copy, Debug)]
pub struct Vulkan11PrototypeBackend {
    caps: GpuCapabilities,
}

impl Vulkan11PrototypeBackend {
    pub fn new(vendor: GpuVendorProfile) -> Self {
        let avoid_discard = matches!(vendor, GpuVendorProfile::PowerVrSgx | GpuVendorProfile::Mali);
        Self {
            caps: GpuCapabilities {
                backend: GpuBackendKind::Vulkan11Proto,
                vendor,
                max_texture_array_layers: 256,
                avoid_discard_tbdr: avoid_discard,
                supports_etc2: true,
                supports_astc: true,
                supports_ktx2_basis: true,
                recommended_vram_budget_mb: 160,
            },
        }
    }
}

impl GpuBackend for Vulkan11PrototypeBackend {
    fn kind(&self) -> GpuBackendKind {
        GpuBackendKind::Vulkan11Proto
    }
    fn capabilities(&self) -> GpuCapabilities {
        self.caps
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ktx2Supercompression {
    None,
    BasisLz,
    Zstd,
    Unknown(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ktx2Header {
    pub vk_format: u32,
    pub type_size: u32,
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub pixel_depth: u32,
    pub layer_count: u32,
    pub face_count: u32,
    pub level_count: u32,
    pub supercompression: Ktx2Supercompression,
}

impl Ktx2Header {
    /// Taille équivalente décompressée en RGBA8888 (pour estimer le gain KTX2/Basis).
    pub fn estimated_rgba8_bytes(&self) -> u64 {
        let depth = self.pixel_depth.max(1) as u64;
        let layers = self.layer_count.max(1) as u64;
        let faces = self.face_count.max(1) as u64;
        (self.pixel_width as u64)
            .saturating_mul(self.pixel_height as u64)
            .saturating_mul(depth)
            .saturating_mul(layers)
            .saturating_mul(faces)
            .saturating_mul(4)
    }

    pub fn compression_savings_pct(&self, compressed_bytes: usize) -> f32 {
        let raw = self.estimated_rgba8_bytes();
        if raw == 0 || compressed_bytes as u64 >= raw {
            return 0.0;
        }
        ((raw - compressed_bytes as u64) as f32 / raw as f32) * 100.0
    }
}

fn read_u32_le(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

/// Parse l'en-tête KTX2 (80 octets) sans dépendance externe.
pub fn parse_ktx2_header(bytes: &[u8]) -> Result<Ktx2Header, &'static str> {
    if bytes.len() < 80 {
        return Err("KTX2 tronqué (< 80 octets)");
    }
    if bytes[..12] != KTX2_MAGIC {
        return Err("Signature KTX2 invalide");
    }
    let vk_format = read_u32_le(bytes, 12);
    let type_size = read_u32_le(bytes, 16);
    let pixel_width = read_u32_le(bytes, 20);
    let pixel_height = read_u32_le(bytes, 24);
    let pixel_depth = read_u32_le(bytes, 28);
    let layer_count = read_u32_le(bytes, 32);
    let face_count = read_u32_le(bytes, 36);
    let level_count = read_u32_le(bytes, 40);
    let sc_scheme = read_u32_le(bytes, 44);

    if pixel_width == 0 || pixel_height == 0 || pixel_width > 16384 || pixel_height > 16384 {
        return Err("Dimensions KTX2 invalides");
    }
    if face_count != 1 && face_count != 6 {
        return Err("Nombre de faces KTX2 invalide");
    }
    let supercompression = match sc_scheme {
        0 => Ktx2Supercompression::None,
        1 => Ktx2Supercompression::BasisLz,
        2 => Ktx2Supercompression::Zstd,
        other => Ktx2Supercompression::Unknown(other),
    };
    Ok(Ktx2Header {
        vk_format,
        type_size,
        pixel_width,
        pixel_height,
        pixel_depth,
        layer_count,
        face_count,
        level_count,
        supercompression,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_ktx2(w: u32, h: u32, faces: u32, sc: u32) -> [u8; 80] {
        let mut buf = [0u8; 80];
        buf[..12].copy_from_slice(&KTX2_MAGIC);
        buf[12..16].copy_from_slice(&37u32.to_le_bytes()); // VK_FORMAT_R8G8B8A8_UNORM
        buf[16..20].copy_from_slice(&1u32.to_le_bytes());
        buf[20..24].copy_from_slice(&w.to_le_bytes());
        buf[24..28].copy_from_slice(&h.to_le_bytes());
        buf[36..40].copy_from_slice(&faces.to_le_bytes());
        buf[40..44].copy_from_slice(&1u32.to_le_bytes());
        buf[44..48].copy_from_slice(&sc.to_le_bytes());
        buf
    }

    #[test]
    fn detects_gpu_vendor_profiles_and_vulkan_proto() {
        let pvr = Gles32Backend::from_gl_strings("PowerVR Rogue GE8300", "Imagination Technologies");
        assert_eq!(pvr.kind(), GpuBackendKind::Gles32);
        assert_eq!(pvr.capabilities().vendor, GpuVendorProfile::PowerVrSgx);
        assert!(pvr.should_avoid_discard());
        assert_eq!(pvr.recommended_atlas_layers(), 128);

        let adr = Gles32Backend::from_gl_strings("Adreno (TM) 640", "Qualcomm");
        assert_eq!(adr.capabilities().vendor, GpuVendorProfile::Adreno);
        assert!(!adr.should_avoid_discard());
        assert_eq!(adr.recommended_atlas_layers(), 256);

        let mali = Gles32Backend::from_gl_strings("Mali-G52", "ARM");
        assert_eq!(mali.capabilities().vendor, GpuVendorProfile::Mali);
        assert!(mali.capabilities().supports_astc);

        let mesa = Gles32Backend::from_gl_strings("llvmpipe (LLVM 15)", "Mesa");
        assert_eq!(mesa.capabilities().vendor, GpuVendorProfile::MesaSoftware);

        let vk = Vulkan11PrototypeBackend::new(GpuVendorProfile::Adreno);
        assert_eq!(vk.kind(), GpuBackendKind::Vulkan11Proto);
        assert!(vk.capabilities().supports_ktx2_basis);
        assert!(vk.capabilities().supports_astc);
        assert_eq!(vk.recommended_atlas_layers(), 256);
    }

    #[test]
    fn parses_ktx2_headers_and_rejects_malformed_inputs() {
        let hdr_basis = make_ktx2(1024, 512, 1, 1);
        let parsed = parse_ktx2_header(&hdr_basis).expect("basis ok");
        assert_eq!(parsed.pixel_width, 1024);
        assert_eq!(parsed.pixel_height, 512);
        assert_eq!(parsed.supercompression, Ktx2Supercompression::BasisLz);
        assert_eq!(parsed.estimated_rgba8_bytes(), 1024 * 512 * 4);
        assert!(parsed.compression_savings_pct(512 * 1024) > 70.0);

        let hdr_zstd = make_ktx2(256, 256, 6, 2);
        assert_eq!(parse_ktx2_header(&hdr_zstd).expect("zstd ok").supercompression, Ktx2Supercompression::Zstd);

        assert!(parse_ktx2_header(&hdr_basis[..40]).is_err());
        let mut bad_magic = hdr_basis;
        bad_magic[0] = 0;
        assert!(parse_ktx2_header(&bad_magic).is_err());
        assert!(parse_ktx2_header(&make_ktx2(0, 512, 1, 0)).is_err());
        assert!(parse_ktx2_header(&make_ktx2(512, 512, 3, 0)).is_err());
    }
}
