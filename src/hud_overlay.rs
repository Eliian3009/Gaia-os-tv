//! GAIA-TV OS — Batcher d'Icônes UI, Posters Vidéo & Rectangles Vectoriels (GLSL 300 es, glow)
//! 0 allocation dynamique par frame, mémoire statique pré-allouée.
//! 1 Draw Call unique pour les icônes, 1 Draw Call pour les posters cinéma.
//! Calibré pour le GPU PowerVR BXE-4-32 (TBDR, HSR préservé).

use glow::HasContext;
use crate::hud_data::{UiIcon, icon_uv};

pub const MAX_ICON_QUADS: usize = 64;
pub const MAX_VIDEO_QUADS: usize = 16;

#[repr(C)]
#[derive(Copy, Clone, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct UiVertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub col: [u8; 4], // GL_UNSIGNED_BYTE normalisé (0..255)
}

const ICON_VERT: &str = r#"#version 300 es
precision highp float;
layout(location = 0) in vec2 a_pos;
layout(location = 1) in vec2 a_uv;
layout(location = 2) in vec4 a_col;

uniform vec2 u_viewport; // vec2(1920.0, 1080.0)

out vec2 v_uv;
out vec2 v_local_uv;
out vec4 v_col;

void main() {
    vec2 ndc = (a_pos / u_viewport) * 2.0 - 1.0;
    gl_Position = vec4(ndc.x, -ndc.y, 0.0, 1.0);
    v_uv = a_uv;
    int cid = gl_VertexID & 3;
    v_local_uv = vec2((cid == 1 || cid == 2) ? 1.0 : 0.0, (cid >= 2) ? 1.0 : 0.0);
    v_col = a_col;
}
"#;

const ICON_FRAG: &str = r#"#version 300 es
precision mediump float;

in vec2 v_uv;
in vec2 v_local_uv;
in vec4 v_col;
out vec4 fragColor;

uniform sampler2D u_icon_tex;

void main() {
    if (v_uv.x < 0.0) {
        float a = v_col.a;
        fragColor = vec4(v_col.rgb * a, a);
        return;
    }

    vec4 tex = texture(u_icon_tex, v_uv);
    vec4 base = (v_col.a > 0.004) ? (tex * v_col) : tex;

    // Effet Verre Cristal Transparent par tuile individuelle (préserve les couleurs d'origine des logos)
    vec2 centered = v_local_uv * 2.0 - 1.0;
    float edge_dist = max(abs(centered.x), abs(centered.y));
    float bevel_rim = smoothstep(0.76, 0.96, edge_dist) * (1.0 - smoothstep(0.96, 1.0, edge_dist));
    float top_glint = smoothstep(0.15, -0.85, centered.y) * smoothstep(0.65, 0.0, abs(centered.x)) * 0.16;

    vec3 forged_rgb = base.rgb * (0.96 + top_glint) + vec3(1.0) * bevel_rim * 0.14 * base.a;
    float out_a = clamp(base.a, 0.0, 1.0);
    fragColor = vec4(forged_rgb * out_a, out_a);
}
"#;

pub struct HudOverlay {
    icon_verts: Box<[UiVertex]>,
    icon_count: usize,
    icon_vao: glow::VertexArray,
    icon_vbo: glow::Buffer,
    icon_tex: glow::Texture,

    video_verts: Box<[UiVertex]>,
    video_count: usize,
    video_vao: glow::VertexArray,
    video_vbo: glow::Buffer,
    video_tex: glow::Texture,

    _shared_ibo: glow::Buffer,
    prog_icon: glow::Program,
    u_viewport: Option<glow::UniformLocation>,
    u_icon_tex: Option<glow::UniformLocation>,
}

unsafe fn load_disk_or_fallback_texture(
    gl: &glow::Context,
    paths: &[&str],
    expected_w: i32,
    expected_h: i32,
    fallback_color: [u8; 4],
) -> Result<glow::Texture, String> {
    let tex = gl.create_texture().map_err(|e| format!("Create tex: {}", e))?;
    gl.bind_texture(glow::TEXTURE_2D, Some(tex));
    let mut loaded = false;
    let etc2_len = (expected_w * expected_h) as usize;
    if cfg!(target_os = "android") {
        for &path in paths {
            let etc2_path = path.replace(".raw_rgba", ".etc2_rgba");
            if let Ok(bytes) = std::fs::read(&etc2_path) {
                if bytes.len() >= etc2_len {
                    log::info!("GAIA-HUD-ETC2: Chargé {} ({} octets, 4:1) -> GPU VRAM", etc2_path, etc2_len);
                    gl.compressed_tex_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        glow::COMPRESSED_RGBA8_ETC2_EAC as i32,
                        expected_w,
                        expected_h,
                        0,
                        etc2_len as i32,
                        &bytes[..etc2_len],
                    );
                    loaded = true;
                    break;
                }
            }
        }
    }
    let expected_len = (expected_w * expected_h * 4) as usize;
    if !loaded {
        for &path in paths {
        if let Ok(bytes) = std::fs::read(path) {
            if bytes.len() >= expected_len {
                log::info!("GAIA-HUD-TEX: Chargé {} ({} octets) -> GPU VRAM", path, bytes.len());
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    expected_w,
                    expected_h,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    Some(&bytes[..expected_len]),
                );
                loaded = true;
                // Le tampon hôte 'bytes' est libéré immédiatement ici
                break;
            }
        }
        }
    }
    if !loaded {
        log::warn!("GAIA-HUD-TEX: Fallback procédural compact pour {}x{}", expected_w, expected_h);
        let dummy = vec![fallback_color[0], fallback_color[1], fallback_color[2], fallback_color[3]].repeat(16 * 16);
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            16,
            16,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            Some(&dummy),
        );
    }
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
    Ok(tex)
}

impl HudOverlay {
    pub unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        let max_quads = MAX_ICON_QUADS.max(MAX_VIDEO_QUADS);
        let mut indices = Vec::with_capacity(max_quads * 6);
        for q in 0..max_quads {
            let b = (q * 4) as u16;
            indices.extend_from_slice(&[b, b + 1, b + 2, b + 2, b + 3, b]);
        }

        let shared_ibo = gl.create_buffer().map_err(|e| format!("Create shared_ibo: {}", e))?;
        gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(shared_ibo));
        let ibo_bytes = bytemuck::cast_slice::<u16, u8>(&indices);
        gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, ibo_bytes, glow::STATIC_DRAW);

        let stride = core::mem::size_of::<UiVertex>() as i32;

        // 1. VAO/VBO Icônes
        let icon_vao = gl.create_vertex_array().map_err(|e| format!("Create icon_vao: {}", e))?;
        let icon_vbo = gl.create_buffer().map_err(|e| format!("Create icon_vbo: {}", e))?;
        gl.bind_vertex_array(Some(icon_vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(icon_vbo));
        gl.buffer_data_size(
            glow::ARRAY_BUFFER,
            (MAX_ICON_QUADS * 4 * stride as usize) as i32,
            glow::DYNAMIC_DRAW,
        );
        gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(shared_ibo));
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, stride, 8);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_f32(2, 4, glow::UNSIGNED_BYTE, true, stride, 16);

        // 2. VAO/VBO Posters Vidéo
        let video_vao = gl.create_vertex_array().map_err(|e| format!("Create video_vao: {}", e))?;
        let video_vbo = gl.create_buffer().map_err(|e| format!("Create video_vbo: {}", e))?;
        gl.bind_vertex_array(Some(video_vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(video_vbo));
        gl.buffer_data_size(
            glow::ARRAY_BUFFER,
            (MAX_VIDEO_QUADS * 4 * stride as usize) as i32,
            glow::DYNAMIC_DRAW,
        );
        gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(shared_ibo));
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, stride, 8);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_f32(2, 4, glow::UNSIGNED_BYTE, true, stride, 16);

        gl.bind_vertex_array(None);

        // Upload atlas Icônes Médaillons Verre Forgé 1024x1024 RGBA8 (détaché de la RAM hôte)
        let icon_tex = load_disk_or_fallback_texture(
            gl,
            &[
                "C:/GAIA-TV/gaia-native/assets/manga_brush_icons.raw_rgba",
                "assets/manga_brush_icons.raw_rgba",
                "../assets/manga_brush_icons.raw_rgba",
                "/sdcard/Android/data/org.gaiatv.gaia/files/assets/manga_brush_icons.raw_rgba",
                "/data/data/org.gaiatv.gaia/files/assets/manga_brush_icons.raw_rgba",
            ],
            1024,
            1024,
            [40, 50, 70, 255],
        )?;

        // Upload atlas Posters Vidéo 1024x512 RGBA8 (4K Retina détaché de la RAM hôte)
        let video_tex = load_disk_or_fallback_texture(
            gl,
            &[
                "C:/GAIA-TV/gaia-native/assets/video_posters.raw_rgba",
                "assets/video_posters.raw_rgba",
                "../assets/video_posters.raw_rgba",
                "/sdcard/Android/data/org.gaiatv.gaia/files/assets/video_posters.raw_rgba",
                "/data/data/org.gaiatv.gaia/files/assets/video_posters.raw_rgba",
            ],
            1024,
            512,
            [30, 40, 60, 255],
        )?;

        // Shader program
        let vs = compile_shader(gl, glow::VERTEX_SHADER, ICON_VERT)?;
        let fs = match compile_shader(gl, glow::FRAGMENT_SHADER, ICON_FRAG) {
            Ok(fs) => fs,
            Err(e) => {
                gl.delete_shader(vs);
                return Err(e);
            }
        };
        let prog_icon = match gl.create_program() {
            Ok(p) => p,
            Err(e) => {
                gl.delete_shader(vs);
                gl.delete_shader(fs);
                return Err(format!("CreateProgram: {}", e));
            }
        };
        gl.attach_shader(prog_icon, vs);
        gl.attach_shader(prog_icon, fs);
        gl.link_program(prog_icon);
        gl.delete_shader(vs);
        gl.delete_shader(fs);

        if !gl.get_program_link_status(prog_icon) {
            return Err("Link HUD icon shader failed".to_string());
        }

        let u_viewport = gl.get_uniform_location(prog_icon, "u_viewport");
        let u_icon_tex = gl.get_uniform_location(prog_icon, "u_icon_tex");

        Ok(Self {
            icon_verts: vec![UiVertex::default(); MAX_ICON_QUADS * 4].into_boxed_slice(),
            icon_count: 0,
            icon_vao,
            icon_vbo,
            icon_tex,

            video_verts: vec![UiVertex::default(); MAX_VIDEO_QUADS * 4].into_boxed_slice(),
            video_count: 0,
            video_vao,
            video_vbo,
            video_tex,

            _shared_ibo: shared_ibo,
            prog_icon,
            u_viewport,
            u_icon_tex,
        })
    }

    #[inline(always)]
    pub fn begin(&mut self) {
        self.icon_count = 0;
        self.video_count = 0;
    }

    /// Rectangle plein coloré (ex: barre d'accentuation calendrier 4x38 px)
    #[inline(always)]
    pub fn push_rect(&mut self, x: f32, y: f32, w: f32, h: f32, rgba: [u8; 4]) {
        if self.icon_count >= MAX_ICON_QUADS {
            return;
        }
        let base = self.icon_count * 4;
        self.icon_verts[base]     = UiVertex { pos: [x,     y],     uv: [-1.0, -1.0], col: rgba };
        self.icon_verts[base + 1] = UiVertex { pos: [x + w, y],     uv: [-1.0, -1.0], col: rgba };
        self.icon_verts[base + 2] = UiVertex { pos: [x + w, y + h], uv: [-1.0, -1.0], col: rgba };
        self.icon_verts[base + 3] = UiVertex { pos: [x,     y + h], uv: [-1.0, -1.0], col: rgba };
        self.icon_count += 1;
    }

    /// Icône UI vectorielle depuis l'atlas 256x256 (tint `[0, 0, 0, 0]` = couleur native)
    #[inline(always)]
    pub fn push_icon(&mut self, icon: UiIcon, x: f32, y: f32, w: f32, h: f32, tint: [u8; 4]) {
        if self.icon_count >= MAX_ICON_QUADS {
            return;
        }
        let r = icon_uv(icon);
        let base = self.icon_count * 4;
        self.icon_verts[base]     = UiVertex { pos: [x,     y],     uv: [r[0], r[1]], col: tint };
        self.icon_verts[base + 1] = UiVertex { pos: [x + w, y],     uv: [r[2], r[1]], col: tint };
        self.icon_verts[base + 2] = UiVertex { pos: [x + w, y + h], uv: [r[2], r[3]], col: tint };
        self.icon_verts[base + 3] = UiVertex { pos: [x,     y + h], uv: [r[0], r[3]], col: tint };
        self.icon_count += 1;
    }

    /// Poster cinéma dans l'atlas 512x256 (3 colonnes x 2 rangées, idx: 0..5)
    #[inline(always)]
    pub fn push_video_thumb(&mut self, idx: usize, x: f32, y: f32, w: f32, h: f32) {
        if self.video_count >= MAX_VIDEO_QUADS {
            return;
        }
        let col = (idx % 3) as f32;
        let row = ((idx / 3) % 2) as f32;
        let u0 = col / 3.0;
        let u1 = (col + 1.0) / 3.0;
        let v0 = row / 2.0;
        let v1 = (row + 1.0) / 2.0;

        let base = self.video_count * 4;
        self.video_verts[base]     = UiVertex { pos: [x,     y],     uv: [u0, v0], col: [0, 0, 0, 0] };
        self.video_verts[base + 1] = UiVertex { pos: [x + w, y],     uv: [u1, v0], col: [0, 0, 0, 0] };
        self.video_verts[base + 2] = UiVertex { pos: [x + w, y + h], uv: [u1, v1], col: [0, 0, 0, 0] };
        self.video_verts[base + 3] = UiVertex { pos: [x,     y + h], uv: [u0, v1], col: [0, 0, 0, 0] };
        self.video_count += 1;
    }

    /// Flush 1 Draw Call pour toutes les icônes et rectangles en alpha prémultiplié
    pub unsafe fn flush_icons(&self, gl: &glow::Context, vp_w: f32, vp_h: f32) {
        if self.icon_count == 0 {
            return;
        }

        gl.enable(glow::BLEND);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);

        gl.use_program(Some(self.prog_icon));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.icon_tex));

        gl.uniform_1_i32(self.u_icon_tex.as_ref(), 0);
        gl.uniform_2_f32(self.u_viewport.as_ref(), vp_w, vp_h);

        gl.bind_vertex_array(Some(self.icon_vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.icon_vbo));

        let slice = bytemuck::cast_slice::<UiVertex, u8>(&self.icon_verts[..self.icon_count * 4]);
        gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, slice);

        gl.draw_elements(
            glow::TRIANGLES,
            (self.icon_count * 6) as i32,
            glow::UNSIGNED_SHORT,
            0,
        );

        gl.bind_vertex_array(None);
    }

    /// Flush 1 Draw Call pour l'ensemble des posters cinéma
    pub unsafe fn flush_videos(&self, gl: &glow::Context, vp_w: f32, vp_h: f32) {
        if self.video_count == 0 {
            return;
        }

        gl.enable(glow::BLEND);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);

        gl.use_program(Some(self.prog_icon));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.video_tex));

        gl.uniform_1_i32(self.u_icon_tex.as_ref(), 0);
        gl.uniform_2_f32(self.u_viewport.as_ref(), vp_w, vp_h);

        gl.bind_vertex_array(Some(self.video_vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.video_vbo));

        let slice = bytemuck::cast_slice::<UiVertex, u8>(&self.video_verts[..self.video_count * 4]);
        gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, slice);

        gl.draw_elements(
            glow::TRIANGLES,
            (self.video_count * 6) as i32,
            glow::UNSIGNED_SHORT,
            0,
        );

        gl.bind_vertex_array(None);
    }

    /// Compatibilité flush global
    #[inline(always)]
    pub unsafe fn flush(&self, gl: &glow::Context, vp_w: f32, vp_h: f32) {
        self.flush_videos(gl, vp_w, vp_h);
        self.flush_icons(gl, vp_w, vp_h);
    }
}

fn to_desktop_glsl(src: &str) -> String {
    let mut s = src.replace("#version 300 es", "#version 330 core");
    s = s.replace("precision highp float;\n", "");
    s = s.replace("precision mediump float;\n", "");
    s = s.replace("precision lowp float;\n", "");
    s = s.replace("precision highp int;\n", "");
    s = s.replace("precision mediump int;\n", "");
    s = s.replace("precision highp float;", "");
    s = s.replace("precision mediump float;", "");
    s = s.replace("precision lowp float;", "");
    s = s.replace("precision highp int;", "");
    s = s.replace("precision mediump int;", "");
    s = s.replace("highp ", "");
    s = s.replace("mediump ", "");
    s = s.replace("lowp ", "");
    s
}

unsafe fn compile_shader(gl: &glow::Context, kind: u32, src: &str) -> Result<glow::Shader, String> {
    let id = gl.create_shader(kind).map_err(|e| format!("CreateShader: {}", e))?;
    let adapted = if cfg!(target_os = "android") {
        src.to_string()
    } else {
        to_desktop_glsl(src)
    };
    gl.shader_source(id, &adapted);
    gl.compile_shader(id);
    if !gl.get_shader_compile_status(id) {
        let log = gl.get_shader_info_log(id);
        gl.delete_shader(id);
        return Err(format!("Shader compile fail: {}", log));
    }
    Ok(id)
}
