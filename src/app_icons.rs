//! GAIA-TV OS — Atlas d'icônes d'applications (384x64 RGBA = 98 Ko, 0 discard)
use glow::HasContext;

pub const APP_ICON_FRAG: &str = r#"#version 300 es
precision mediump float;
in vec2 v_uv;
uniform sampler2D u_icon_atlas;
uniform vec2 u_slot_uv;
out vec4 frag_color;

void main() {
    vec2 p = v_uv - 0.5;
    vec2 q = abs(p) - vec2(0.32);
    float d = min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - 0.16;
    float mask = 1.0 - smoothstep(-0.015, 0.015, d);
    vec2 atlas_uv = vec2(u_slot_uv.x + v_uv.x * u_slot_uv.y, v_uv.y);
    vec4 tex = texture(u_icon_atlas, atlas_uv);
    frag_color = vec4(tex.rgb, tex.a * mask);
}
"#;

pub struct AppIconAtlas {
    pub tex: Option<glow::Texture>,
    pub prog: glow::Program,
    pub u_slot: Option<glow::UniformLocation>,
}

impl AppIconAtlas {
    pub unsafe fn new(gl: &glow::Context, ui_vs: &str) -> Self {
        let vs = gl.create_shader(glow::VERTEX_SHADER).expect("icon vs");
        gl.shader_source(vs, ui_vs);
        gl.compile_shader(vs);
        let fs = gl.create_shader(glow::FRAGMENT_SHADER).expect("icon fs");
        gl.shader_source(fs, APP_ICON_FRAG);
        gl.compile_shader(fs);

        let prog = gl.create_program().expect("icon prog");
        gl.attach_shader(prog, vs);
        gl.attach_shader(prog, fs);
        gl.link_program(prog);
        gl.delete_shader(vs);
        gl.delete_shader(fs);

        gl.use_program(Some(prog));
        if let Some(loc) = gl.get_uniform_location(prog, "u_icon_atlas") {
            gl.uniform_1_i32(Some(&loc), 0);
        }
        let u_slot = gl.get_uniform_location(prog, "u_slot_uv");

        let path = if cfg!(target_os = "android") {
            "/data/data/org.gaiatv.gaia/files/app_icons_atlas.rgba"
        } else {
            "app_icons_atlas.rgba"
        };

        let tex = std::fs::read(path)
            .ok()
            .filter(|b| b.len() == 384 * 64 * 4)
            .map(|bytes| {
                let t = gl.create_texture().expect("icon tex");
                gl.bind_texture(glow::TEXTURE_2D, Some(t));
                gl.tex_image_2d(
                    glow::TEXTURE_2D, 0, glow::RGBA8 as i32,
                    384, 64, 0, glow::RGBA, glow::UNSIGNED_BYTE, Some(&bytes),
                );
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
                t
            });

        Self { tex, prog, u_slot }
    }
}
