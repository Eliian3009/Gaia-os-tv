//! GAIA-TV OS — Rendu Typographique & Icônes Météo (0 allocation / frame, sans discard)
//! Compatible GPU PowerVR BXE-4-32 (TBDR, HSR préservé)
//! Atlas Haute Définition 512x512 R8 (Glyphes nets + Icônes météo vectorielles)

use glow::HasContext;

pub const FONT_ATLAS_W: i32 = 512;
pub const FONT_ATLAS_H: i32 = 512;
pub const MAX_FONT_QUADS: usize = 1024;
pub const MAX_FONT_VERTICES: usize = MAX_FONT_QUADS * 6;

static FONT_ATLAS_BYTES: &[u8] = include_bytes!("font_atlas.bin");

#[derive(Clone, Copy, Debug)]
pub struct WeatherDay {
    pub day: &'static str,
    pub temp: &'static str,
    pub condition: &'static str,
}

pub const DEFAULT_WEATHER_3DAYS: [WeatherDay; 3] = [
    WeatherDay {
        day: "Aujourd'hui",
        temp: "12°C",
        condition: "Averses nocturnes",
    },
    WeatherDay {
        day: "Demain",
        temp: "14°C",
        condition: "Ciel voilé",
    },
    WeatherDay {
        day: "Après-demain",
        temp: "09°C",
        condition: "Pluie automnale",
    },
];

pub const WEATHER_ICON_SUN: usize = 240;
pub const WEATHER_ICON_CLOUD: usize = 241;
pub const WEATHER_ICON_RAIN: usize = 242;
pub const ICON_GEAR: usize = 243;
pub const ICON_WIFI: usize = 244;
pub const ICON_CLOCK: usize = 245;
pub const ICON_GAMEPAD: usize = 246;
pub const ICON_HDMI: usize = 247;

pub const GLYPH_BOUNDS: [(u8, u8); 256] = [
    (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24),
    (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24),
    (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24),
    (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24),
    (10, 20), (14, 19), (12, 21), (9, 23), (11, 22), (8, 24), (9, 24), (14, 18),
    (14, 20), (14, 20), (11, 21), (11, 22), (13, 19), (13, 20), (14, 19), (12, 21),
    (10, 23), (12, 19), (10, 22), (11, 22), (9, 23), (11, 22), (10, 22), (10, 23),
    (10, 22), (10, 22), (14, 19), (13, 19), (11, 21), (11, 22), (12, 22), (12, 21),
    (7, 25), (9, 24), (10, 23), (10, 23), (10, 24), (10, 22), (10, 22), (9, 24),
    (9, 23), (14, 18), (10, 22), (10, 24), (11, 23), (7, 25), (9, 23), (9, 24),
    (10, 22), (9, 26), (10, 24), (11, 22), (9, 24), (9, 23), (9, 24), (6, 27),
    (9, 23), (9, 24), (11, 23), (12, 19), (12, 21), (12, 19), (11, 21), (9, 24),
    (13, 19), (10, 22), (10, 22), (10, 22), (10, 22), (9, 22), (12, 22), (10, 22),
    (10, 22), (13, 19), (11, 19), (11, 23), (15, 20), (7, 25), (10, 22), (9, 22),
    (10, 22), (10, 22), (12, 21), (11, 21), (11, 20), (10, 22), (10, 23), (7, 26),
    (10, 23), (10, 23), (10, 22), (12, 21), (15, 18), (12, 21), (11, 21), (8, 24),
    (9, 22), (9, 22), (9, 22), (10, 22), (10, 22), (10, 22), (13, 19), (12, 20),
    (14, 19), (5, 27), (6, 26), (7, 25), (6, 27), (6, 27), (6, 26), (10, 22),
    (10, 22), (9, 24), (12, 22), (11, 22), (9, 22), (10, 22), (10, 22), (7, 24),
    (14, 19), (10, 21), (10, 22), (5, 27), (9, 24), (9, 22), (8, 24), (8, 24),
    (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24),
    (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24),
    (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24),
    (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24),
    (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24),
    (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24),
    (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24),
    (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24),
    (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24),
    (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24),
    (2, 30), (2, 30), (2, 30), (2, 30), (2, 30), (2, 30), (2, 30), (2, 30),
    (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24), (8, 24),
];

#[inline(always)]
pub fn char_to_glyph_idx(ch: char) -> usize {
    match ch {
        ' '..='~' => ch as usize,
        'é' => 128,
        'è' => 129,
        'ê' => 130,
        'à' => 131,
        'â' => 132,
        'ç' => 133,
        '°' => 134,
        '•' => 135,
        '·' => 136,
        '★' => 137,
        'サ' => 138,
        'ニ' => 139,
        '眠' => 140,
        '映' => 141,
        '画' => 142,
        'É' => 143,
        'È' => 144,
        'À' => 145,
        'î' | 'Î' => 146,
        'ï' | 'Ï' => 147,
        'ô' | 'Ô' => 148,
        'ù' | 'Ù' => 149,
        'û' | 'Û' => 150,
        '—' | '–' => 151,
        '’' | '‘' => 152,
        '«' => 153,
        '»' => 154,
        'œ' | 'Œ' => 155,
        'Ö' => 156,
        'ö' => 157,
        _ => 63, // '?'
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FontVertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}

pub struct FontRenderer {
    pub vao: glow::VertexArray,
    pub vbo: glow::Buffer,
    pub program: glow::Program,
    pub atlas_tex: glow::Texture,
    pub verts: [FontVertex; MAX_FONT_VERTICES],
    pub count: usize,
}

const FONT_VS: &str = r#"#version 300 es
layout(location = 0) in vec2 a_pos;
layout(location = 1) in vec2 a_uv;
layout(location = 2) in vec4 a_color;
out vec2 v_uv;
out vec4 v_color;
void main() {
    v_uv = a_uv;
    v_color = a_color;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}
"#;

const FONT_FS: &str = r#"#version 300 es
precision mediump float;
in vec2 v_uv;
in vec4 v_color;
out vec4 frag_color;

uniform sampler2D u_atlas;

float median(float r, float g, float b) {
    return max(min(r, g), min(max(r, g), b));
}

void main() {
    vec2 unit_range = vec2(4.0) / vec2(512.0, 512.0);
    vec2 screen_tex_size = vec2(1.0) / max(fwidth(v_uv), vec2(1e-5));
    float screen_px_range = max(0.5 * dot(unit_range, screen_tex_size), 1.0);

    // 1. Glyphe principal R8 SDF (Épaissi / Bold & Subpixel AA via fwidth)
    float d = texture(u_atlas, v_uv).r;
    float sd = d - 0.30;
    float fg_alpha = clamp(sd * screen_px_range + 0.5, 0.0, 1.0) * v_color.a;

    // 2. Halo d'ombre douce haute lisibilité (décalage 1.8 texel)
    vec2 shadow_offset = vec2(1.8, 1.8) / 512.0;
    float d_sh = texture(u_atlas, v_uv - shadow_offset).r;
    float sd_sh = d_sh - 0.28;
    float sh_alpha = clamp(sd_sh * (screen_px_range * 0.60) + 0.5, 0.0, 0.85) * v_color.a;

    // Fusion prémultipliée
    vec3 rgb = v_color.rgb * fg_alpha;
    float a = fg_alpha + sh_alpha * (1.0 - fg_alpha);
    frag_color = vec4(rgb, a);
}
"#;

impl FontRenderer {
    pub unsafe fn new(gl: &glow::Context) -> Self {
        let vs = gl.create_shader(glow::VERTEX_SHADER).expect("Font VS");
        gl.shader_source(vs, FONT_VS);
        gl.compile_shader(vs);

        let fs = gl.create_shader(glow::FRAGMENT_SHADER).expect("Font FS");
        gl.shader_source(fs, FONT_FS);
        gl.compile_shader(fs);

        let program = gl.create_program().expect("Font Program");
        gl.attach_shader(program, vs);
        gl.attach_shader(program, fs);
        gl.link_program(program);
        gl.delete_shader(vs);
        gl.delete_shader(fs);

        let atlas_tex = gl.create_texture().expect("Font Atlas");
        gl.bind_texture(glow::TEXTURE_2D, Some(atlas_tex));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::R8 as i32,
            FONT_ATLAS_W,
            FONT_ATLAS_H,
            0,
            glow::RED,
            glow::UNSIGNED_BYTE,
            Some(FONT_ATLAS_BYTES),
        );
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);

        let vao = gl.create_vertex_array().expect("Font VAO");
        let vbo = gl.create_buffer().expect("Font VBO");
        gl.bind_vertex_array(Some(vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        gl.buffer_data_size(
            glow::ARRAY_BUFFER,
            (MAX_FONT_VERTICES * core::mem::size_of::<FontVertex>()) as i32,
            glow::STREAM_DRAW,
        );

        let stride = core::mem::size_of::<FontVertex>() as i32;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, stride, 8);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_f32(2, 4, glow::FLOAT, false, stride, 16);

        gl.bind_vertex_array(None);

        Self {
            vao,
            vbo,
            program,
            atlas_tex,
            verts: [FontVertex::default(); MAX_FONT_VERTICES],
            count: 0,
        }
    }

    #[inline(always)]
    pub fn begin(&mut self) {
        self.count = 0;
    }

    #[inline(always)]
    pub fn push_quad(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        u0: f32,
        v0: f32,
        u1: f32,
        v1: f32,
        sw: f32,
        sh: f32,
        color: [f32; 4],
    ) {
        if self.count + 6 > MAX_FONT_VERTICES || sw <= 0.0 || sh <= 0.0 {
            return;
        }
        let to_ndc = |px: f32, py: f32| -> [f32; 2] {
            [(px / sw) * 2.0 - 1.0, 1.0 - (py / sh) * 2.0]
        };

        let p0 = to_ndc(x, y);
        let p1 = to_ndc(x + w, y);
        let p2 = to_ndc(x + w, y + h);
        let p3 = to_ndc(x, y + h);

        let b = self.count;
        self.verts[b]     = FontVertex { pos: p0, uv: [u0, v0], color };
        self.verts[b + 1] = FontVertex { pos: p1, uv: [u1, v0], color };
        self.verts[b + 2] = FontVertex { pos: p2, uv: [u1, v1], color };
        self.verts[b + 3] = FontVertex { pos: p0, uv: [u0, v0], color };
        self.verts[b + 4] = FontVertex { pos: p2, uv: [u1, v1], color };
        self.verts[b + 5] = FontVertex { pos: p3, uv: [u0, v1], color };
        self.count += 6;
    }

    #[inline]
    fn scaled_font_px(size_px: f32) -> f32 {
        let fs = crate::convars::get_font_scale_factor();
        if size_px > 44.0 {
            size_px * (1.0 + (fs - 1.0) * 0.35)
        } else {
            size_px * fs
        }
    }

    pub fn measure_text(&self, text: &str, size_px: f32) -> f32 {
        let size_px = Self::scaled_font_px(size_px);
        let mut cur_x = 0.0f32;
        let char_h = size_px;
        let space_w = size_px * 0.35;
        for ch in text.chars() {
            if ch == ' ' {
                cur_x += space_w;
                continue;
            }
            let idx = char_to_glyph_idx(ch);
            let (min_c, max_c) = GLYPH_BOUNDS[idx];
            let c0 = (min_c as f32 - 1.0).max(0.0);
            let c1 = (max_c as f32 + 2.0).min(32.0);
            let natural_w = ((c1 - c0) / 32.0) * char_h;
            let advance_w = if matches!(ch, 'i' | 'l' | '!' | ':' | ';' | '.' | ',' | '\'') {
                natural_w.max(char_h * 0.32)
            } else if ch == 'j' {
                natural_w.max(char_h * 0.30)
            } else {
                natural_w
            };
            cur_x += advance_w + (char_h * 0.05);
        }
        cur_x
    }

    pub fn queue_text(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        size_px: f32,
        sw: f32,
        sh: f32,
        color: [f32; 4],
    ) -> f32 {
        let size_px = Self::scaled_font_px(size_px);
        let mut cur_x = x;
        let char_h = size_px;
        let space_w = size_px * 0.35;

        for ch in text.chars() {
            if ch == ' ' {
                cur_x += space_w;
                continue;
            }

            let idx = char_to_glyph_idx(ch);
            let (min_c, max_c) = GLYPH_BOUNDS[idx];
            let col = (idx % 16) as f32;
            let row = (idx / 16) as f32;

            // Marge douce de 1 px de chaque côté pour l'anticrénelage bilinéaire
            let c0 = (min_c as f32 - 1.0).max(0.0);
            let c1 = (max_c as f32 + 2.0).min(32.0);
            let cell_w = c1 - c0;
            let natural_w = (cell_w / 32.0) * char_h;

            // Largeur d'avancement aérée pour les caractères fins (i, l, j, ponctuation) pour une lisibilité parfaite à 3m
            let advance_w = if matches!(ch, 'i' | 'l' | '!' | ':' | ';' | '.' | ',' | '\'') {
                natural_w.max(char_h * 0.32)
            } else if ch == 'j' {
                natural_w.max(char_h * 0.30)
            } else {
                natural_w
            };
            let offset_x = (advance_w - natural_w) * 0.5;

            let uv_x0 = (col * 32.0 + c0) / 512.0;
            let uv_x1 = (col * 32.0 + c1) / 512.0;
            let uv_y0 = (row * 32.0) / 512.0;
            let uv_y1 = (row * 32.0 + 32.0) / 512.0;

            self.push_quad(cur_x + offset_x, y, natural_w, char_h, uv_x0, uv_y0, uv_x1, uv_y1, sw, sh, color);
            cur_x += advance_w + (char_h * 0.05); // espacement proportionnel élégant
        }

        cur_x
    }

    pub fn queue_icon(
        &mut self,
        icon_idx: usize,
        cx: f32,
        cy: f32,
        size_px: f32,
        sw: f32,
        sh: f32,
        color: [f32; 4],
    ) {
        let col = (icon_idx % 16) as f32;
        let row = (icon_idx / 16) as f32;
        let u0 = col / 16.0;
        let v0 = row / 16.0;
        let u1 = u0 + 1.0 / 16.0;
        let v1 = v0 + 1.0 / 16.0;

        let x = cx - size_px * 0.5;
        let y = cy - size_px * 0.5;
        self.push_quad(x, y, size_px, size_px, u0, v0, u1, v1, sw, sh, color);
    }

    pub unsafe fn flush(&mut self, gl: &glow::Context) {
        if self.count == 0 {
            return;
        }

        gl.enable(glow::BLEND);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.disable(glow::DEPTH_TEST);

        gl.use_program(Some(self.program));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.atlas_tex));
        if let Some(loc) = gl.get_uniform_location(self.program, "u_atlas") {
            gl.uniform_1_i32(Some(&loc), 0);
        }

        gl.bind_vertex_array(Some(self.vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
        let slice = &self.verts[..self.count];
        gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, bytemuck::cast_slice(slice));
        gl.draw_arrays(glow::TRIANGLES, 0, self.count as i32);

        gl.bind_vertex_array(None);
        self.count = 0;
    }
}

pub fn weather_icon_for_condition(condition: &str) -> (usize, [f32; 4]) {
    let lower = condition.to_ascii_lowercase();
    if lower.contains("pluie") || lower.contains("averse") || lower.contains("rain") || lower.contains("shower") {
        (WEATHER_ICON_RAIN, [0.45, 0.72, 0.96, 1.0])
    } else if lower.contains("soleil") || lower.contains("ensoleill") || lower.contains("sun") || lower.contains("clear") {
        (WEATHER_ICON_SUN, [0.98, 0.74, 0.24, 1.0])
    } else {
        (WEATHER_ICON_CLOUD, [0.86, 0.88, 0.92, 1.0])
    }
}

pub fn queue_weather_with_icon(
    fonts: &mut FontRenderer,
    day_info: &WeatherDay,
    x: f32,
    y: f32,
    size_px: f32,
    sw: f32,
    sh: f32,
) {
    let (icon_idx, icon_rgba) = weather_icon_for_condition(day_info.condition);
    let icon_size = size_px * 1.15;

    // 1. Icône météo à gauche de la ligne
    fonts.queue_icon(
        icon_idx,
        x + icon_size * 0.5,
        y + size_px * 0.5,
        icon_size,
        sw,
        sh,
        icon_rgba,
    );

    // 2. Texte météo
    let text_x = x + icon_size + 8.0;
    let next_x = fonts.queue_text(
        day_info.day,
        text_x,
        y,
        size_px,
        sw,
        sh,
        [0.95, 0.93, 0.88, 0.96],
    );
    let temp_x = fonts.queue_text(
        " · ",
        next_x,
        y,
        size_px,
        sw,
        sh,
        [0.75, 0.72, 0.66, 0.85],
    );
    let cond_x = fonts.queue_text(
        day_info.temp,
        temp_x,
        y,
        size_px,
        sw,
        sh,
        [0.98, 0.72, 0.22, 0.98],
    );
    let sep_x = fonts.queue_text(
        " · ",
        cond_x,
        y,
        size_px,
        sw,
        sh,
        [0.75, 0.72, 0.66, 0.85],
    );
    fonts.queue_text(
        day_info.condition,
        sep_x,
        y,
        size_px,
        sw,
        sh,
        [0.88, 0.86, 0.82, 0.92],
    );
}

/// Affiche les 3 jours de prévisions sous la météo actuelle dans la zone inférieure gauche
pub fn queue_chalkboard_left_weather_3days(
    fonts: &mut FontRenderer,
    weather_days: &[WeatherDay],
    left_x: f32,
    top_y: f32,
    sw: f32,
    sh: f32,
) {
    // Titre de section météo
    fonts.queue_text(
        "PREVISIONS · 3 JOURS",
        left_x,
        top_y,
        14.0,
        sw,
        sh,
        [0.94, 0.70, 0.25, 0.90],
    );

    let first_day_y = top_y + 24.0;
    let row_step_y = 28.0;
    let line_px = 14.0;

    for (idx, day_info) in weather_days.iter().take(3).enumerate() {
        let ry = first_day_y + (idx as f32) * row_step_y;
        queue_weather_with_icon(fonts, day_info, left_x, ry, line_px, sw, sh);
    }
}

/// Affiche le texte de la fiche détaillée au centre-droit sur l'ardoise
pub fn queue_chalkboard_detail_card(
    fonts: &mut FontRenderer,
    note_title: &str,
    note_details: &str,
    sw: f32,
    sh: f32,
) {
    // L'encart ardoise du shader est centré à x = 0.68 * sw, y = 0.50 * sh (half_w=0.24, half_h=0.30)
    let start_x = sw * 0.47;
    let top_y = sh * 0.24;

    // En-tête de la fiche
    fonts.queue_text(
        "FICHE DETAILLEE · CHALKBOARD ZEN",
        start_x,
        top_y,
        18.0,
        sw,
        sh,
        [0.96, 0.68, 0.22, 1.0],
    );

    // Titre de la note sélectionnée
    let note_y = top_y + 48.0;
    fonts.queue_text(
        note_title,
        start_x,
        note_y,
        22.0,
        sw,
        sh,
        [0.95, 0.35, 0.38, 1.0],
    );

    // Description détaillée
    let detail_y = note_y + 45.0;
    fonts.queue_text(
        note_details,
        start_x,
        detail_y,
        16.0,
        sw,
        sh,
        [0.94, 0.92, 0.88, 0.95],
    );

    // Guide de touches en bas de la fiche
    let foot_y = sh * 0.73;
    fonts.queue_text(
        "[OK / A] Fermer la fiche      [B / RETOUR] Quitter la veille",
        start_x,
        foot_y,
        14.0,
        sw,
        sh,
        [0.72, 0.70, 0.64, 0.85],
    );
}
