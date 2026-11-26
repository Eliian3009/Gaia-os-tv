//! Chargeur ultra-léger de l'atlas de textures PBR (0 allocation statique, économie de 8.38 Mo)
//! Si un fichier externe gaia_real_db_512x8.bin est présent, il est chargé en VRAM.
//! Sinon, un atlas procédural compact 16x16x8 (8 Ko au lieu de 8.38 Mo) est alloué en VRAM.

use glow::HasContext;

pub const HD_FALLBACK_W: i32 = 16;
pub const HD_FALLBACK_H: i32 = 16;
pub const HD_LAYERS: i32 = 8;

pub fn load_hd_atlas_from_disk() -> Option<Vec<u8>> {
    const PATH: &str = "/sdcard/Android/data/org.gaiatv.gaia/files/assets/gaia_real_db_512x8.bin";
    std::fs::read(PATH).ok()
}

pub unsafe fn build_or_load_hd_texture_array(gl: &glow::Context) -> glow::Texture {
    let internal_path = "/data/data/org.gaiatv.gaia/files/gaia_real_db_512x8.bin";
    let external_path = "gaia_real_db_512x8.bin";

    let (w, h, data) = if let Some(bytes) = load_hd_atlas_from_disk() {
        log::info!("GAIA-TEX : Atlas 512x512x8 charge depuis stockage externe ({} Mo)", bytes.len() / (1024 * 1024));
        (512, 512, bytes)
    } else if let Ok(bytes) = std::fs::read(internal_path) {
        log::info!("GAIA-TEX : Atlas 512x512x8 charge depuis fichier interne ({} Mo)", bytes.len() / (1024 * 1024));
        (512, 512, bytes)
    } else if let Ok(bytes) = std::fs::read(external_path) {
        log::info!("GAIA-TEX : Atlas 512x512x8 charge depuis fichier local ({} Mo)", bytes.len() / (1024 * 1024));
        (512, 512, bytes)
    } else {
        log::info!("GAIA-TEX : Mode Ultra-Compact (Atlas 16x16x8 procedural, 8 Ko) - Economie 8.38 Mo RAM");
        let mut compact = vec![0u8; (HD_FALLBACK_W * HD_FALLBACK_H * HD_LAYERS * 4) as usize];
        for layer in 0..HD_LAYERS {
            let base_idx = (layer * HD_FALLBACK_W * HD_FALLBACK_H * 4) as usize;
            let (r, g, b) = match layer {
                0 => (45, 32, 22),    // Bois wengé
                1 => (70, 72, 75),    // Pierre ardoise
                2 => (180, 150, 110), // Laiton brossé
                3 => (25, 30, 42),    // Ciel nocturne
                4 => (120, 125, 130), // Métal brossé
                5 => (200, 210, 225), // Verre dépoli
                6 => (15, 18, 24),    // Noir profond
                _ => (240, 240, 235), // Blanc washi
            };
            for px in 0..(HD_FALLBACK_W * HD_FALLBACK_H) as usize {
                let off = base_idx + px * 4;
                compact[off]     = r;
                compact[off + 1] = g;
                compact[off + 2] = b;
                compact[off + 3] = 255;
            }
        }
        (HD_FALLBACK_W, HD_FALLBACK_H, compact)
    };

    let tex = gl.create_texture().expect("create_texture u_hd_atlas");
    gl.bind_texture(glow::TEXTURE_2D_ARRAY, Some(tex));
    gl.tex_image_3d(
        glow::TEXTURE_2D_ARRAY,
        0,
        glow::RGBA8 as i32,
        w,
        h,
        HD_LAYERS,
        0,
        glow::RGBA,
        glow::UNSIGNED_BYTE,
        Some(&data),
    );
    gl.tex_parameter_i32(glow::TEXTURE_2D_ARRAY, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D_ARRAY, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D_ARRAY, glow::TEXTURE_WRAP_S, glow::REPEAT as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D_ARRAY, glow::TEXTURE_WRAP_T, glow::REPEAT as i32);
    tex
}
