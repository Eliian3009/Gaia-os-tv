//! GAIA-TV OS — PhaseStreamer Diurne Zéro-Allocation (TBDR PowerVR BXE-4-32)
//! Gère le streaming Ping-Pong de 2 textures 1080p KTX1 ETC2_RGB (1,03 Mo chacune).
//! Total VRAM fixe immuable : ~2,07 Mo, 0 allocation dynamique par frame.
//! Compatible 13 phases diurnes (00_01h30.ktx .. 12_23h30.ktx).

use glow::HasContext;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

pub const KTX_ETC2_1080P_BYTES: usize = (1920 / 4) * (1080 / 4) * 8; // 1 036 800 octets

pub struct PhaseStreamer {
    scratch: Box<[u8]>,
    pub tex_a: glow::Texture,
    pub tex_b: glow::Texture,
    pub loaded_pair: (usize, usize),
}

impl PhaseStreamer {
    pub unsafe fn new(gl: &glow::Context) -> Self {
        let tex_a = gl.create_texture().expect("tex_a");
        let tex_b = gl.create_texture().expect("tex_b");

        // Scratch tampon unique pour les uploads zéro-alloc (1,03 Mo fixe réutilisé)
        let scratch = vec![0u8; KTX_ETC2_1080P_BYTES].into_boxed_slice();

        // 1. Initialisation immuable de tex_a (1920x1080 COMPRESSED_RGB8_ETC2)
        gl.bind_texture(glow::TEXTURE_2D, Some(tex_a));
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        gl.compressed_tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::COMPRESSED_RGB8_ETC2 as i32,
            1920,
            1080,
            0,
            KTX_ETC2_1080P_BYTES as i32,
            &scratch[..KTX_ETC2_1080P_BYTES],
        );

        // 2. Initialisation immuable de tex_b (1920x1080 COMPRESSED_RGB8_ETC2)
        gl.bind_texture(glow::TEXTURE_2D, Some(tex_b));
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        gl.compressed_tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::COMPRESSED_RGB8_ETC2 as i32,
            1920,
            1080,
            0,
            KTX_ETC2_1080P_BYTES as i32,
            &scratch[..KTX_ETC2_1080P_BYTES],
        );

        gl.bind_texture(glow::TEXTURE_2D, None);

        Self {
            scratch,
            tex_a,
            tex_b,
            loaded_pair: (usize::MAX, usize::MAX),
        }
    }

    /// Appelé dans la boucle de rendu : ne lit le disque QUE lors d'un changement de phase
    pub unsafe fn sync_phases_13(&mut self, gl: &glow::Context, idx_a: usize, idx_b: usize) {
        if idx_a != self.loaded_pair.0 {
            let filename = crate::day_cycle::DIURNAL_PHASES[idx_a].file;
            if self.upload_ktx(gl, self.tex_a, filename) {
                self.loaded_pair.0 = idx_a;
            }
        }
        if idx_b != self.loaded_pair.1 {
            let filename = crate::day_cycle::DIURNAL_PHASES[idx_b].file;
            if self.upload_ktx(gl, self.tex_b, filename) {
                self.loaded_pair.1 = idx_b;
            }
        }
    }

    unsafe fn upload_ktx(&mut self, gl: &glow::Context, tex: glow::Texture, filename: &str) -> bool {
        let paths = [
            format!("/data/data/org.gaiatv.gaia/files/diurnal/{}", filename),
            format!("/sdcard/Download/diurnal/{}", filename),
            format!("assets/diurnal_ktx/{}", filename),
        ];

        for path in &paths {
            if let Ok(mut f) = File::open(path) {
                // Spécification KTX1 : lire bytesOfKeyValueData à l'offset 60
                let mut kv_bytes = [0u8; 4];
                if f.seek(SeekFrom::Start(60)).is_ok() && f.read_exact(&mut kv_bytes).is_ok() {
                    let kv_len = u32::from_le_bytes(kv_bytes) as u64;
                    // Sauter l'en-tête (64) + KV + imageSize (4)
                    if f.seek(SeekFrom::Start(64 + kv_len + 4)).is_ok() {
                        if f.read_exact(&mut self.scratch[..KTX_ETC2_1080P_BYTES]).is_ok() {
                            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
                            gl.compressed_tex_sub_image_2d(
                                glow::TEXTURE_2D,
                                0,
                                0,
                                0,
                                1920,
                                1080,
                                glow::COMPRESSED_RGB8_ETC2,
                                glow::CompressedPixelUnpackData::Slice(&self.scratch[..KTX_ETC2_1080P_BYTES]),
                            );
                            log::info!("GAIA-KTX-OK : Phase {} chargée ({})", filename, path);
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    pub unsafe fn bind_textures(&self, gl: &glow::Context) {
        gl.active_texture(glow::TEXTURE1);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.tex_a));
        gl.active_texture(glow::TEXTURE2);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.tex_b));
    }
}
