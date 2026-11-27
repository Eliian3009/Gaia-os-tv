//! GAIA-TV OS — Stub léger 1x1 (remplace les 16 Mo de textures statiques 1080p)
//! Libère ~16 Mo de RAM PSS sur ARMv7 (cible < 35 Mo).

use glow::HasContext;

pub struct GaiaUiTextures {
    pub tex_salon: glow::Texture,
    pub tex_zen: glow::Texture,
}

impl GaiaUiTextures {
    pub unsafe fn new(gl: &glow::Context) -> Self {
        let make_1x1 = |rgba: [u8; 4]| -> glow::Texture {
            let t = gl.create_texture().expect("1x1 tex");
            gl.bind_texture(glow::TEXTURE_2D, Some(t));
            gl.tex_image_2d(
                glow::TEXTURE_2D, 0, glow::RGBA8 as i32,
                1, 1, 0, glow::RGBA, glow::UNSIGNED_BYTE, Some(&rgba),
            );
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            t
        };
        Self {
            tex_salon: make_1x1([12, 16, 28, 255]),
            tex_zen:   make_1x1([16, 20, 24, 255]),
        }
    }
}