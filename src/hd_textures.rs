//! Chargeur STRICT de la banque de vraies textures photographiques PBR 512x512x8.
//! ZERO generation proceduree : lit directement `gaia_real_db_512x8.bin` (AmbientCG CC0).
//! Couches : 0=Onyx011, 1=Asphalt012, 2=Rock035, 3=Metal032,
//!           4=Metal034, 5=Ice003, 6=Concrete034, 7=Metal007.
//! Alpha = vraie carte Displacement/Heightmap PBR.

use glow::HasContext;
use std::fs::File;
use std::io::Read;
use std::path::Path;

pub const HD_TEX_W: i32 = 512;
pub const HD_TEX_H: i32 = 512;
pub const HD_TEX_LAYERS: i32 = 8;
pub const HD_ATLAS_BYTES: usize =
    (HD_TEX_W as usize) * (HD_TEX_H as usize) * (HD_TEX_LAYERS as usize) * 4;

// VRAIE BANQUE DE DONNEES embarquee (0 I/O, 0 permission scoped storage).
static EMBEDDED_PBR_DB: &[u8] = include_bytes!("gaia_real_db_512x8.bin");

const REAL_DB_PATHS: [&str; 5] = [
    "/sdcard/Android/data/org.gaiatv.gaia/files/hotel_assets/gaia_real_db_512x8.bin",
    "/sdcard/Android/data/org.gaiatv.gaia/files/hotel_assets/gaia_hd_512x8_v26.bin",
    "/storage/emulated/0/Android/data/org.gaiatv.gaia/files/hotel_assets/gaia_real_db_512x8.bin",
    "real_texture_db/gaia_real_db_512x8.bin",
    "gaia_real_db_512x8.bin",
];

pub unsafe fn build_or_load_hd_texture_array(gl: &glow::Context) -> Option<glow::Texture> {
    let mut raw_rgba = vec![0u8; HD_ATLAS_BYTES];
    let mut loaded_path = "aucun (atlas noir)";

    // Priorite : banque PBR embarquee (presente meme sans stockage externe).
    if EMBEDDED_PBR_DB.len() >= HD_ATLAS_BYTES {
        raw_rgba.copy_from_slice(&EMBEDDED_PBR_DB[..HD_ATLAS_BYTES]);
        loaded_path = "EMBARQUE (AmbientCG CC0 512x512x8)";
    } else {
    for path in &REAL_DB_PATHS {
        match File::open(path) {
            Ok(mut f) => {
                match f.read_exact(&mut raw_rgba) {
                    Ok(_) => { loaded_path = path; break; }
                    Err(e) => log::warn!("GAIA-REAL-TEX-DB : lecture '{}' incomplete : {}", path, e),
                }
            }
            Err(e) => log::warn!("GAIA-REAL-TEX-DB : ouverture '{}' : {}", path, e),
        }
    }
    }

    log::info!(
        "GAIA-REAL-TEX-DB : banque PBR 512x512x8 chargee depuis '{}' ({} Mo)",
        loaded_path,
        HD_ATLAS_BYTES / (1024 * 1024)
    );

    let tex = gl.create_texture().ok()?;
    gl.bind_texture(glow::TEXTURE_2D_ARRAY, Some(tex));
    gl.tex_image_3d(
        glow::TEXTURE_2D_ARRAY, 0, glow::RGBA8 as i32,
        HD_TEX_W, HD_TEX_H, HD_TEX_LAYERS, 0,
        glow::RGBA, glow::UNSIGNED_BYTE, Some(&raw_rgba),
    );
    gl.tex_parameter_i32(glow::TEXTURE_2D_ARRAY, glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D_ARRAY, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D_ARRAY, glow::TEXTURE_WRAP_S, glow::REPEAT as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D_ARRAY, glow::TEXTURE_WRAP_T, glow::REPEAT as i32);
    gl.generate_mipmap(glow::TEXTURE_2D_ARRAY);
    Some(tex)
}
