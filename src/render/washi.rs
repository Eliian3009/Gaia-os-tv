//! GAIA-TV OS — Pipeline Washi / Sumi-e & Effets Météo (`src/render/washi.rs`, Lot 10.1)

use crate::renderer::ZeroAllocUiBatcher;
use glow::HasContext;

#[inline]
pub fn wmo_to_weather_fx(code: u16) -> (f32, f32, f32) {
    match code {
        0 => (0.0, 0.0, 0.05),                  // Ciel dégagé (aurore/halo nocturne actif)
        1 | 2 => (0.0, 0.0, 0.30),              // Éclaircies
        3 => (0.0, 0.0, 0.72),                  // Couvert
        45 | 48 => (0.0, 0.0, 0.95),            // Brouillard dense (>0.88 déclenche brume basse)
        51..=57 => (0.35, 0.0, 0.78),           // Bruine légère
        61 | 80 => (0.60, 0.0, 0.84),           // Pluie faible
        63 | 66 | 81 => (0.80, 0.0, 0.90),      // Pluie modérée
        65 | 67 | 82 => (0.95, 0.0, 0.94),      // Forte pluie
        95..=99 => (1.00, 0.0, 0.98),           // Orage (>0.96 déclenche éclairs)
        71 | 77 | 85 => (0.0, 0.45, 0.80),      // Neige légère
        73 => (0.0, 0.75, 0.86),                // Neige modérée
        75 | 86 => (0.0, 1.00, 0.92),           // Forte neige
        _ => (0.0, 0.0, 0.40),
    }
}

fn load_washi_bg_rgba() -> Option<Vec<u8>> {
    const EXPECTED: usize = 1280 * 720 * 4;
    let paths = [
        "/sdcard/Android/data/org.gaiatv.gaia/files/assets/slate_v1_1280x720.raw_rgba",
        crate::paths::ASSET_SLATE_RAW,
        "assets/slate_v1_1280x720.raw_rgba",
        "C:/GAIA-TV/gaia-native/assets/slate_v1_1280x720.raw_rgba",
    ];
    for p in paths {
        if let Ok(data) = std::fs::read(p) {
            if data.len() == EXPECTED {
                return Some(data);
            }
        }
    }
    None
}

pub(crate) struct WashiBgPipeline {
    pub(crate) tex: glow::Texture,
    pub(crate) prog: glow::Program,
    pub(crate) u_tex: Option<glow::UniformLocation>,
    pub(crate) u_colorblind: Option<glow::UniformLocation>,
    pub(crate) u_alpha: Option<glow::UniformLocation>,
    pub(crate) vao: glow::VertexArray,
    card_prog: glow::Program,
    card_u_px: Option<glow::UniformLocation>,
    card_u_rad: Option<glow::UniformLocation>,
    icon_prog: glow::Program,
    icon_u_px: Option<glow::UniformLocation>,
    icon_u_rad: Option<glow::UniformLocation>,
}

static WASHI_BG_PIPE: std::sync::OnceLock<WashiBgPipeline> = std::sync::OnceLock::new();

unsafe fn compile_washi_prog(gl: &glow::Context, vs_src: &str, fs_src: &str) -> glow::Program {
    let prog = gl.create_program().expect("washi prog");
    let vs = gl.create_shader(glow::VERTEX_SHADER).expect("washi vs");
    gl.shader_source(vs, vs_src);
    gl.compile_shader(vs);
    if !gl.get_shader_compile_status(vs) {
        log::error!("GAIA-WASHI-VS-FAIL: {}", gl.get_shader_info_log(vs));
    }
    let fs = gl.create_shader(glow::FRAGMENT_SHADER).expect("washi fs");
    gl.shader_source(fs, fs_src);
    gl.compile_shader(fs);
    if !gl.get_shader_compile_status(fs) {
        log::error!("GAIA-WASHI-FS-FAIL: {}", gl.get_shader_info_log(fs));
    }
    gl.attach_shader(prog, vs);
    gl.attach_shader(prog, fs);
    gl.link_program(prog);
    if !gl.get_program_link_status(prog) {
        log::error!("GAIA-WASHI-LINK-FAIL: {}", gl.get_program_info_log(prog));
    }
    gl.delete_shader(vs);
    gl.delete_shader(fs);
    prog
}

pub(crate) unsafe fn ensure_washi_pipe(gl: &glow::Context) -> &'static WashiBgPipeline {
    WASHI_BG_PIPE.get_or_init(|| {
        let tex = gl.create_texture().unwrap();
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        if let Some(bg_data) = load_washi_bg_rgba() {
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                1280,
                720,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                Some(&bg_data),
            );
        } else {
            let fallback: [u8; 4 * 4 * 4] = [18, 22, 28, 255].repeat(16).try_into().unwrap();
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                4,
                4,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                Some(&fallback),
            );
        }

        let bg_vs = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/washi_bg.vert.glsl"));
        let bg_fs = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/washi_bg.frag.glsl"));
        let prog = compile_washi_prog(gl, bg_vs, bg_fs);

        let card_vs = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/washi_card.vert.glsl"));
        let card_fs = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/washi_card.frag.glsl"));
        let card_prog = compile_washi_prog(gl, card_vs, card_fs);

        let icon_fs = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/washi_icon.frag.glsl"));
        let icon_prog = compile_washi_prog(gl, card_vs, icon_fs);

        let vao = gl.create_vertex_array().unwrap();
        let u_tex = gl.get_uniform_location(prog, "u_tex");
        let u_colorblind = gl.get_uniform_location(prog, "u_colorblind");
        let u_alpha = gl.get_uniform_location(prog, "u_alpha");
        let card_u_px = gl.get_uniform_location(card_prog, "u_card_px");
        let card_u_rad = gl.get_uniform_location(card_prog, "u_radius");
        let icon_u_px = gl.get_uniform_location(icon_prog, "u_card_px");
        let icon_u_rad = gl.get_uniform_location(icon_prog, "u_radius");
        WashiBgPipeline {
            tex, prog, u_tex, u_colorblind, u_alpha, vao,
            card_prog, card_u_px, card_u_rad,
            icon_prog, icon_u_px, icon_u_rad,
        }
    })
}

pub(crate) unsafe fn draw_fullscreen_rgba_tex_alpha(gl: &glow::Context, tex: glow::Texture, alpha: f32) {
    let pipe = ensure_washi_pipe(gl);
    if alpha >= 0.999 {
        gl.disable(glow::BLEND);
    } else {
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
    }
    gl.disable(glow::DEPTH_TEST);
    gl.use_program(Some(pipe.prog));
    gl.active_texture(glow::TEXTURE0);
    gl.bind_texture(glow::TEXTURE_2D, Some(tex));
    if let Some(ref loc) = pipe.u_tex {
        gl.uniform_1_i32(Some(loc), 0);
    }
    if let Some(ref loc) = pipe.u_colorblind {
        gl.uniform_1_i32(Some(loc), crate::color_grading::get_color_blind_mode() as i32);
    }
    if let Some(ref loc) = pipe.u_alpha {
        gl.uniform_1_f32(Some(loc), alpha);
    }
    gl.bind_vertex_array(Some(pipe.vao));
    gl.draw_arrays(glow::TRIANGLES, 0, 6);
}

pub(crate) unsafe fn draw_fullscreen_rgba_tex(gl: &glow::Context, tex: glow::Texture) {
    draw_fullscreen_rgba_tex_alpha(gl, tex, 1.0);
}

pub(crate) unsafe fn draw_washi_sumie_bg_tex(gl: &glow::Context) {
    let pipe = ensure_washi_pipe(gl);
    draw_fullscreen_rgba_tex(gl, pipe.tex);
}


pub(crate) unsafe fn draw_washi_rounded_card(
    gl: &glow::Context,
    batcher: &mut ZeroAllocUiBatcher,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    vp_w: f32,
    vp_h: f32,
    radius: f32,
) {
    let pipe = ensure_washi_pipe(gl);
    gl.use_program(Some(pipe.card_prog));
    if let Some(ref loc) = pipe.card_u_px {
        gl.uniform_2_f32(Some(loc), w, h);
    }
    if let Some(ref loc) = pipe.card_u_rad {
        gl.uniform_1_f32(Some(loc), radius);
    }
    batcher.begin();
    batcher.push_px_quad(x, y, w, h, vp_w, vp_h, [1.0; 4]);
    batcher.flush_with_current_program(gl);
}

pub(crate) unsafe fn draw_washi_weather_icon(
    gl: &glow::Context,
    batcher: &mut ZeroAllocUiBatcher,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    vp_w: f32,
    vp_h: f32,
    wmo: u16,
) {
    let pipe = ensure_washi_pipe(gl);
    let kind = if wmo <= 1 {
        0.0
    } else if wmo >= 71 {
        2.0
    } else {
        1.0
    };
    gl.use_program(Some(pipe.icon_prog));
    if let Some(ref loc) = pipe.icon_u_px {
        gl.uniform_2_f32(Some(loc), w, h);
    }
    if let Some(ref loc) = pipe.icon_u_rad {
        gl.uniform_1_f32(Some(loc), kind);
    }
    batcher.begin();
    batcher.push_px_quad(x, y, w, h, vp_w, vp_h, [1.0; 4]);
    batcher.flush_with_current_program(gl);
}
