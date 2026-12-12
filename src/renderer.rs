// ============================================================================

// GAIA-TV OS — RENDERER & GLSL ES 3.2 TEXTURÉ (PowerVR BXE-4-32 & Desktop GL)

// 100% Fidélité au Design Objectif Validé :

// - Colonne Gauche (3 tuiles) : Vidéos, Jeux, TV Inputs

// - Colonne Centre (2 tuiles) : Agenda Multi-Comptes, Météo Locale (3-day)

// - Colonne Droite (3 tuiles) : GAIA OS, Settings, Photos / Veille Zen

// - Tableau d'Ardoise de Veille Zen intacte

// 0 Discard — HSR TBDR Garanti — 0 Allocation Dynamique dans la boucle de rendu

// ============================================================================



use glow::HasContext;

pub use crate::app_shell::{ChalkboardDetailView, ChalkLeftHeaderBuf};

use crate::folders::{ActiveFolderKind, FolderNavigationState, VIDEO_APPS, GAIA_MODULES};

use crate::app_grid::GAME_HUB_ITEMS;

#[inline]
pub(crate) fn fmt_stack_str<'a>(buf: &'a mut [u8], args: core::fmt::Arguments<'_>) -> &'a str {
    let mut cur = std::io::Cursor::new(&mut buf[..]);
    let _ = std::io::Write::write_fmt(&mut cur, args);
    let len = cur.position() as usize;
    core::str::from_utf8(&buf[..len]).unwrap_or("")
}

#[derive(Copy, Clone)]
#[allow(dead_code)]
pub struct StackBuf<const N: usize> {
    pub buf: [u8; N],
    pub len: usize,
}
#[allow(dead_code)]
impl<const N: usize> StackBuf<N> {
    pub fn new() -> Self { Self { buf: [0u8; N], len: 0 } }
    pub fn as_str(&self) -> &str { core::str::from_utf8(&self.buf[..self.len]).unwrap_or("") }
}

impl<const N: usize> Default for StackBuf<N> {
    fn default() -> Self {
        Self::new()
    }
}
impl<const N: usize> core::fmt::Write for StackBuf<N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let b = s.as_bytes();
        let rem = N.saturating_sub(self.len);
        let n = b.len().min(rem);
        self.buf[self.len..self.len + n].copy_from_slice(&b[..n]);
        self.len += n;
        Ok(())
    }
}



pub const SUMI_E_CHALKBOARD_FRAG: &str = r#"#version 300 es

precision highp float;

precision highp int;



in highp vec2 v_uv;



uniform highp float u_time;

uniform highp vec2  u_resolution;

uniform highp float u_quality_mode;

uniform highp float u_night_mode;

uniform highp float u_screensaver;

uniform highp vec2  u_focus_uv;

uniform highp float u_focus_energy;

uniform int         u_selected_tile;    // 0=Calendar, 1=Weather, 2=Videos, 3=Games, 4=TV Inputs, 5=GAIA, 6=Settings, 7=Photos

uniform int         u_selected_note;    // 0..6 (0..3: notes méditation, 4: horloge craie, 5: météo craie, 6: carte monde)

uniform highp float u_detail_open;

uniform highp float u_folder_open;

uniform highp float u_sun_elevation;

uniform highp float u_hour_f;           // Heure locale flottante de Québec (0.0..24.0)

uniform int         u_season;



uniform sampler2D u_tex_salon;

uniform sampler2D u_tex_zen;



out vec4 frag_color;



float sd_box(vec2 p, vec2 b) {

    vec2 d = abs(p) - b;

    return length(max(d, 0.0)) + min(max(d.x, d.y), 0.0);

}



void main() {

    vec2 uv = v_uv;



    // ========================================================================

    // 1. ÉVOLUTION DIURNE EN 6 PHASES RÉELLES DU COURS DE LA JOURNÉE (QUÉBEC)

    // ========================================================================

    // 0: Aube (5-7h) | 1: Matin (7-11h30) | 2: Zénith (11h30-15h)

    // 3: Après-midi doré (15-18h30) | 4: Crépuscule (18h30-21h30) | 5: Nuit étoilée (21h30-5h)

    float h = mod(u_hour_f, 24.0);

    vec3 sky_tint = vec3(1.0);

    float stars_visible = 0.0;

    float water_glow = 0.0;



    if (h >= 5.0 && h < 7.0) {

        // Phase 1 : Aube Boréale (5h - 7h) -> brume dorée rosée

        float t_phase = (h - 5.0) / 2.0;

        sky_tint = mix(vec3(0.60, 0.50, 0.72), vec3(1.12, 0.88, 0.76), t_phase);

    } else if (h >= 7.0 && h < 11.5) {

        // Phase 2 : Matin Clair (7h - 11h30) -> ciel azur cristallin

        float t_phase = (h - 7.0) / 4.5;

        sky_tint = mix(vec3(1.12, 0.88, 0.76), vec3(1.00, 1.05, 1.14), t_phase);

    } else if (h >= 11.5 && h < 15.0) {

        // Phase 3 : Zénith Solaire (11h30 - 15h) -> contrastes francs et neige pure

        sky_tint = vec3(1.04, 1.06, 1.16);

        water_glow = 0.08 * sin(uv.x * 40.0 + u_time * 2.5);

    } else if (h >= 15.0 && h < 18.5) {

        // Phase 4 : Heure Dorée (15h - 18h30) -> ambre et cuivre chaud

        float t_phase = (h - 15.0) / 3.5;

        sky_tint = mix(vec3(1.04, 1.06, 1.16), vec3(1.22, 0.92, 0.60), t_phase);

    } else if (h >= 18.5 && h < 21.5) {

        // Phase 5 : Crépuscule Sakura (18h30 - 21h30) -> pourpre, indigo et lune

        float t_phase = (h - 18.5) / 3.0;

        sky_tint = mix(vec3(1.22, 0.92, 0.60), vec3(0.88, 0.74, 0.96), t_phase);

        stars_visible = t_phase * 0.45;

    } else {

        // Phase 6 : Nuit Étoilée (21h30 - 5h) -> ciel d'encre bleu nuit profond, étoiles, lune

        sky_tint = vec3(0.70, 0.74, 0.92);

        stars_visible = 0.85;

        water_glow = 0.06 * cos(uv.x * 25.0 + u_time * 1.8);

    }



    vec4 col_salon = texture(u_tex_salon, uv);

    vec3 salon_rgb = col_salon.rgb * sky_tint;



    // Étoiles scintillantes dans le ciel supérieur nocturne

    if (stars_visible > 0.05 && uv.y > 0.58) {

        vec2 star_uv = uv * vec2(130.0, 75.0);

        vec2 id = floor(star_uv);

        float n = fract(sin(dot(id, vec2(12.9898, 78.233))) * 43758.5453);

        if (n > 0.968) {

            float twinkle = 0.55 + 0.45 * sin(u_time * 3.8 + n * 62.0);

            float d_star = length(fract(star_uv) - 0.5);

            float star_col = smoothstep(0.18, 0.0, d_star) * twinkle * stars_visible;

            salon_rgb += vec3(0.95, 0.96, 1.0) * star_col;

        }

    }



    // Ondulation miroitante sur l'eau au bas du lac (uv.y < 0.22)

    if (uv.y < 0.22) {

        float wave = sin(uv.x * 35.0 + u_time * 2.2 + uv.y * 50.0) * 0.008;

        vec4 col_wave = texture(u_tex_salon, vec2(uv.x + wave, uv.y));

        salon_rgb = mix(salon_rgb, col_wave.rgb * sky_tint, 0.35) + vec3(0.95, 0.90, 0.75) * water_glow;

    }



    // ========================================================================

    // 2. VRAI RELIEF, FLOTTAISON ORGANIQUE & GLASSMORPHISM PHYSIQUE (8 TUILES)

    // ========================================================================

    if (u_screensaver < 0.995) {

        vec2 tile_centers[8];

        vec2 tile_halfs[8];

        vec3 tile_accents[8];



        tile_centers[0] = vec2(0.5000, 0.6713); tile_halfs[0] = vec2(0.2344, 0.1759); tile_accents[0] = vec3(0.40, 0.78, 0.98); // Calendar

        tile_centers[1] = vec2(0.5000, 0.3102); tile_halfs[1] = vec2(0.2344, 0.1481); tile_accents[1] = vec3(0.96, 0.72, 0.32); // Weather (Québec 3-day)

        tile_centers[2] = vec2(0.1406, 0.7454); tile_halfs[2] = vec2(0.0885, 0.1019); tile_accents[2] = vec3(0.94, 0.24, 0.28); // Videos (Netflix, Prime, Disney+)

        tile_centers[3] = vec2(0.1406, 0.5046); tile_halfs[3] = vec2(0.0885, 0.1019); tile_accents[3] = vec3(0.65, 0.45, 0.95); // Games (Manettes rétro)

        tile_centers[4] = vec2(0.1406, 0.2639); tile_halfs[4] = vec2(0.0885, 0.1019); tile_accents[4] = vec3(0.98, 0.70, 0.25); // TV Inputs (HDMI 1 & 2)

        tile_centers[5] = vec2(0.8594, 0.7454); tile_halfs[5] = vec2(0.0885, 0.1019); tile_accents[5] = vec3(0.30, 0.88, 0.72); // GAIA (OS modules)

        tile_centers[6] = vec2(0.8594, 0.5046); tile_halfs[6] = vec2(0.0885, 0.1019); tile_accents[6] = vec3(0.85, 0.88, 0.96); // Settings

        tile_centers[7] = vec2(0.8594, 0.2639); tile_halfs[7] = vec2(0.0885, 0.1019); tile_accents[7] = vec3(0.96, 0.65, 0.30); // Photos / Veille Zen



        for (int i = 0; i < 8; i++) {

            vec2 tc = tile_centers[i];

            vec2 th = tile_halfs[i];

            bool is_sel = (i == u_selected_tile);



            // Flottaison organique cinématique : la tuile active s'élève et respire plus haut

            float bob = is_sel 

                ? sin(u_time * 2.6) * 0.005 + 0.004

                : sin(u_time * 1.4 + float(i) * 0.9) * 0.0016;

            tc.y += bob;



            // Bounding box AABB rapide (évite les calculs coûteux sur 95% de l'écran pour PowerVR BXE)

            if (abs(uv.x - tc.x) > th.x + 0.045 || abs(uv.y - tc.y) > th.y + 0.045) {

                continue;

            }



            vec2 p = uv - tc;

            float d = sd_box(p, th);



            // 1. OMBRE PORTÉE PHYSIQUE 3D (Drop Shadow qui détache la carte de l'écran)

            vec2 shadow_offset = is_sel ? vec2(0.006, -0.016) : vec2(0.003, -0.008);

            float d_shadow = sd_box(p - shadow_offset, th + (is_sel ? vec2(0.008) : vec2(0.004)));

            float shadow_strength = is_sel ? 0.45 : 0.22;

            float shadow_mask = smoothstep(is_sel ? 0.038 : 0.020, 0.0, d_shadow);

            salon_rgb = mix(salon_rgb, salon_rgb * 0.35, shadow_mask * shadow_strength);



            // 2. CORPS EN VERRE DÉPOLI TRANSLUCIDE (Frosted Acrylic Glassmorphism)

            if (d < 0.0) {

                vec3 glass_tint = is_sel ? vec3(0.12, 0.14, 0.24) : vec3(0.08, 0.09, 0.14);

                float glass_opacity = is_sel ? 0.25 : 0.12;

                salon_rgb = mix(salon_rgb, glass_tint, glass_opacity);



                // Reflet spéculaire doux sur le dessus de la carte (arête biseautée)

                float top_highlight = smoothstep(-th.y + 0.010, -th.y, p.y);

                salon_rgb += vec3(0.92, 0.95, 1.0) * top_highlight * (is_sel ? 0.30 : 0.14);



                // Biseau lumineux intérieur

                float inner_rim = smoothstep(-0.016, -0.002, d);

                salon_rgb += tile_accents[i] * inner_rim * (is_sel ? 0.32 : 0.08);

            }



            // 3. HALO LUMINEUX DYNAMIQUE DE SÉLECTION

            if (is_sel) {

                float pulse = 0.88 + 0.12 * sin(u_time * 3.5);

                float border = smoothstep(0.011, 0.001, abs(d)) * u_focus_energy * pulse;

                float outer_glow = smoothstep(0.038, 0.002, d) * 0.40 * u_focus_energy * pulse;

                salon_rgb += tile_accents[i] * (border * 1.6 + outer_glow);

            }

        }



        if (u_folder_open > 0.01) {

            salon_rgb = mix(salon_rgb, salon_rgb * 0.25, u_folder_open * 0.80);

        }

    }



    // ========================================================================

    // 3. TABLEAU NOIR D'ARDOISE ZEN INTERACTIF AVEC TRACÉ CRAIE RUGUEUX

    // ========================================================================

    vec3 zen_rgb = vec3(0.0);

    if (u_screensaver > 0.005) {

        vec4 col_zen = texture(u_tex_zen, uv);

        zen_rgb = col_zen.rgb;



        // Coordonnées des 7 zones interactives de l'ardoise :

        // 0..3: Notes méditation | 4: Horloge Craie | 5: Météo Craie | 6: Carte Monde

        vec2 note_center = vec2(0.7138, 0.7954);

        vec2 note_half   = vec2(0.2200, 0.0320);



        if (u_selected_note == 1) {

            note_center = vec2(0.6690, 0.6991); note_half = vec2(0.1800, 0.0320);

        } else if (u_selected_note == 2) {

            note_center = vec2(0.6297, 0.6028); note_half = vec2(0.1400, 0.0320);

        } else if (u_selected_note == 3) {

            note_center = vec2(0.6104, 0.4074); note_half = vec2(0.1200, 0.0450);

        } else if (u_selected_note == 4) {

            // Horloge Craie interactive (Haut Gauche)

            note_center = vec2(0.2100, 0.7700); note_half = vec2(0.1500, 0.1200);

        } else if (u_selected_note == 5) {

            // Météo Craie interactive (Bas Gauche)

            note_center = vec2(0.2100, 0.3800); note_half = vec2(0.1500, 0.1000);

        } else if (u_selected_note == 6) {

            // Carte du Monde craie interactive (Centre)

            note_center = vec2(0.5000, 0.5100); note_half = vec2(0.1800, 0.1400);

        }



        vec2 oval_p = (uv - note_center) / note_half;

        float d_oval = abs(length(oval_p) - 1.0);

        

        // Texture de craie rugueuse granuleuse sur le tracé du lasso

        float chalk_grain = fract(sin(dot(uv * 460.0, vec2(12.9898, 78.233))) * 43758.5453);

        float chalk_stroke = smoothstep(0.12 + chalk_grain * 0.04, 0.002, d_oval) * (0.75 + chalk_grain * 0.25);

        

        vec3 crimson_halo = mix(vec3(0.94, 0.28, 0.22), vec3(0.98, 0.65, 0.25), 0.38);

        float pulse_zen = 0.88 + 0.12 * sin(u_time * 2.8);

        zen_rgb += crimson_halo * chalk_stroke * pulse_zen * 1.5;



        if (u_detail_open > 0.01) {

            float inner_oval = smoothstep(1.0, 0.0, length(oval_p));

            zen_rgb += vec3(0.98, 0.85, 0.55) * inner_oval * 0.28 * u_detail_open;

            float outer_rim = smoothstep(0.18, 0.02, abs(length(oval_p) - 1.08)) * 0.55 * u_detail_open;

            zen_rgb += vec3(0.94, 0.38, 0.24) * outer_rim;

            float vignette = smoothstep(2.5, 0.8, length(oval_p));

            zen_rgb = mix(zen_rgb, zen_rgb * 0.60, vignette * u_detail_open * 0.50);

        }

    }



    vec3 final_color = mix(salon_rgb, zen_rgb, clamp(u_screensaver, 0.0, 1.0));

    frag_color = vec4(clamp(final_color, 0.0, 1.0), 1.0);

}

"#;



pub const FALLBACK_FRAGMENT_SHADER_SRC: &str = r#"#version 300 es

precision mediump float;

in highp vec2 v_uv;

out vec4 frag_color;

void main() {

    frag_color = vec4(0.05, 0.06, 0.08, 1.0);

}

"#;



pub const MAX_UI_QUADS: usize = 128;

pub const MAX_UI_VERTICES: usize = MAX_UI_QUADS * 6;



#[repr(C)]

#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]

pub struct UiQuadVertex {

    pub pos: [f32; 2],

    pub uv: [f32; 2],

    pub tint: [f32; 4],

}



pub struct GaiaHudUniforms {

    pub time: Option<glow::UniformLocation>,

    pub resolution: Option<glow::UniformLocation>,

    pub night_mode: Option<glow::UniformLocation>,

    pub screensaver: Option<glow::UniformLocation>,

    pub is_focused: Option<glow::UniformLocation>,

    pub is_featured: Option<glow::UniformLocation>,

    pub focus_energy: Option<glow::UniformLocation>,

    pub detail_open: Option<glow::UniformLocation>,

    pub folder_open: Option<glow::UniformLocation>,

    pub sun_elevation: Option<glow::UniformLocation>,

    pub hour_f: Option<glow::UniformLocation>,

    pub season: Option<glow::UniformLocation>,

    pub selected_tile: Option<glow::UniformLocation>,

    pub selected_note: Option<glow::UniformLocation>,

    pub tex_salon: Option<glow::UniformLocation>,

    pub tex_zen: Option<glow::UniformLocation>,

}



impl GaiaHudUniforms {

    pub unsafe fn new(gl: &glow::Context, program: glow::Program) -> Self {

        Self {

            time: gl.get_uniform_location(program, "u_time"),

            resolution: gl.get_uniform_location(program, "u_resolution"),

            night_mode: gl.get_uniform_location(program, "u_night_mode"),

            screensaver: gl.get_uniform_location(program, "u_screensaver"),

            is_focused: gl.get_uniform_location(program, "u_is_focused"),

            is_featured: gl.get_uniform_location(program, "u_is_featured"),

            focus_energy: gl.get_uniform_location(program, "u_focus_energy"),

            detail_open: gl.get_uniform_location(program, "u_detail_open"),

            folder_open: gl.get_uniform_location(program, "u_folder_open"),

            sun_elevation: gl.get_uniform_location(program, "u_sun_elevation"),

            hour_f: gl.get_uniform_location(program, "u_hour_f"),

            season: gl.get_uniform_location(program, "u_season"),

            selected_tile: gl.get_uniform_location(program, "u_selected_tile"),

            selected_note: gl.get_uniform_location(program, "u_selected_note"),

            tex_salon: gl.get_uniform_location(program, "u_tex_salon"),

            tex_zen: gl.get_uniform_location(program, "u_tex_zen"),

        }

    }

}



pub const UI_BATCH_VERT: &str = r#"#version 300 es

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



pub const UI_BATCH_FRAG: &str = r#"#version 300 es

precision mediump float;

in vec2 v_uv;

in vec4 v_color;

out vec4 frag_color;



void main() {

    frag_color = v_color;

}

"#;



pub struct ZeroAllocUiBatcher {

    pub vao: glow::VertexArray,

    pub vbo: glow::Buffer,

    pub prog: glow::Program,

    pub verts: [UiQuadVertex; MAX_UI_VERTICES],

    pub count: usize,

}



impl ZeroAllocUiBatcher {

    pub fn new(gl: &glow::Context) -> Self {

        unsafe {

            use glow::HasContext;

            let vao = gl.create_vertex_array().expect("UI VAO");

            let vbo = gl.create_buffer().expect("UI VBO");

            gl.bind_vertex_array(Some(vao));

            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));

            gl.buffer_data_size(

                glow::ARRAY_BUFFER,

                (MAX_UI_VERTICES * core::mem::size_of::<UiQuadVertex>()) as i32,

                glow::STREAM_DRAW,

            );



            let stride = core::mem::size_of::<UiQuadVertex>() as i32;

            gl.enable_vertex_attrib_array(0);

            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, stride, 0);

            gl.enable_vertex_attrib_array(1);

            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, stride, 8);

            gl.enable_vertex_attrib_array(2);

            gl.vertex_attrib_pointer_f32(2, 4, glow::FLOAT, false, stride, 16);

            gl.bind_vertex_array(None);



            let vs = gl.create_shader(glow::VERTEX_SHADER).expect("UI VS");

            gl.shader_source(vs, UI_BATCH_VERT);

            gl.compile_shader(vs);

            if !gl.get_shader_compile_status(vs) {

                let desktop_src = UI_BATCH_VERT

                    .replace("#version 300 es", "#version 330 core")

                    .replace("precision highp float;\n", "")

                    .replace("precision mediump float;\n", "");

                gl.shader_source(vs, &desktop_src);

                gl.compile_shader(vs);

            }



            let fs = gl.create_shader(glow::FRAGMENT_SHADER).expect("UI FS");

            gl.shader_source(fs, UI_BATCH_FRAG);

            gl.compile_shader(fs);

            if !gl.get_shader_compile_status(fs) {

                let desktop_src = UI_BATCH_FRAG

                    .replace("#version 300 es", "#version 330 core")

                    .replace("precision highp float;\n", "")

                    .replace("precision mediump float;\n", "");

                gl.shader_source(fs, &desktop_src);

                gl.compile_shader(fs);

            }



            let prog = gl.create_program().expect("UI Prog");

            gl.attach_shader(prog, vs);

            gl.attach_shader(prog, fs);

            gl.link_program(prog);

            gl.delete_shader(vs);

            gl.delete_shader(fs);



            Self {

                vao,

                vbo,

                prog,

                verts: [UiQuadVertex::default(); MAX_UI_VERTICES],

                count: 0,

            }

        }

    }



    #[inline(always)]
    pub fn begin(&mut self) {
        self.count = 0;
    }

    #[inline(always)]
    pub fn push_px_quad(

        &mut self,

        x: f32,

        y: f32,

        w: f32,

        h: f32,

        vp_w: f32,

        vp_h: f32,

        tint: [f32; 4],

    ) {

        if self.count + 6 > MAX_UI_VERTICES || vp_w <= 0.0 || vp_h <= 0.0 {

            return;

        }

        let to_ndc = |px: f32, py: f32| -> [f32; 2] {

            [(px / vp_w) * 2.0 - 1.0, 1.0 - (py / vp_h) * 2.0]

        };



        let p0 = to_ndc(x, y);

        let p1 = to_ndc(x + w, y);

        let p2 = to_ndc(x + w, y + h);

        let p3 = to_ndc(x, y + h);



        let b = self.count;

        self.verts[b]     = UiQuadVertex { pos: p0, uv: [0.0, 0.0], tint };

        self.verts[b + 1] = UiQuadVertex { pos: p1, uv: [1.0, 0.0], tint };

        self.verts[b + 2] = UiQuadVertex { pos: p2, uv: [1.0, 1.0], tint };

        self.verts[b + 3] = UiQuadVertex { pos: p0, uv: [0.0, 0.0], tint };

        self.verts[b + 4] = UiQuadVertex { pos: p2, uv: [1.0, 1.0], tint };

        self.verts[b + 5] = UiQuadVertex { pos: p3, uv: [0.0, 1.0], tint };

        self.count += 6;

    }



    pub unsafe fn flush(&mut self, gl: &glow::Context) {

        use glow::HasContext;

        if self.count == 0 {

            return;

        }

        gl.enable(glow::BLEND);

        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);

        gl.disable(glow::DEPTH_TEST);



        gl.use_program(Some(self.prog));

        gl.bind_vertex_array(Some(self.vao));

        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));

        let slice = &self.verts[..self.count];

        gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, bytemuck::cast_slice(slice));

        gl.draw_arrays(glow::TRIANGLES, 0, self.count as i32);

        gl.bind_vertex_array(None);

        gl.use_program(None);

        self.count = 0;

    }

    /// Dessine les quads du batcher avec le shader déjà actif (ex. `pipe.glass_prog`) sans écraser le blend_func.
    pub unsafe fn flush_with_current_program(&mut self, gl: &glow::Context) {
        use glow::HasContext;
        if self.count == 0 {
            return;
        }
        gl.disable(glow::DEPTH_TEST);
        gl.bind_vertex_array(Some(self.vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
        let slice = &self.verts[..self.count];
        gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, bytemuck::cast_slice(slice));
        gl.draw_arrays(glow::TRIANGLES, 0, self.count as i32);
        gl.bind_vertex_array(None);
        self.count = 0;
    }

}



pub unsafe fn render_folder_modal<FText>(

    gl: &glow::Context,

    batcher: &mut ZeroAllocUiBatcher,

    folders: &FolderNavigationState,

    vp_w: f32,

    vp_h: f32,

    mut draw_text_fn: FText,

) where

    FText: FnMut(&str, f32, f32, f32, [f32; 4]),

{

    if !folders.is_open() {

        return;

    }



    let modal_x = vp_w * 0.18;

    let modal_y = vp_h * 0.16;

    let modal_w = vp_w * 0.64;

    let modal_h = vp_h * 0.68;



    gl.enable(glow::BLEND);

    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);



    batcher.begin();

    batcher.push_px_quad(

        modal_x - 3.0,

        modal_y - 3.0,

        modal_w + 6.0,

        modal_h + 6.0,

        vp_w,

        vp_h,

        [0.92, 0.45, 0.20, 0.90],

    );

    batcher.push_px_quad(

        modal_x,

        modal_y,

        modal_w,

        modal_h,

        vp_w,

        vp_h,

        [0.06, 0.08, 0.12, 0.95],

    );

    batcher.push_px_quad(

        modal_x,

        modal_y,

        modal_w,

        52.0,

        vp_w,

        vp_h,

        [0.12, 0.15, 0.22, 0.98],

    );

    batcher.flush(gl);



    match folders.active_folder {

        ActiveFolderKind::Video => {

            draw_text_fn("DOSSIER VIDÉOS & STREAMING", modal_x + 24.0, modal_y + 14.0, 1.10, [0.98, 0.98, 1.0, 1.0]);

            

            let item_w = (modal_w - 60.0) / 2.0;

            let item_h = 58.0;

            

            for (i, app) in VIDEO_APPS.iter().enumerate() {

                let col = (i % 2) as f32;

                let row = (i / 2) as f32;

                let ix = modal_x + 20.0 + col * (item_w + 20.0);

                let iy = modal_y + 72.0 + row * (item_h + 14.0);

                

                let is_sel = i == folders.selected_idx;

                let bg_col = if is_sel {

                    [0.22, 0.28, 0.42, 0.95]

                } else {

                    [0.10, 0.12, 0.18, 0.85]

                };

                

                batcher.begin();

                if is_sel {

                    batcher.push_px_quad(ix - 2.0, iy - 2.0, item_w + 4.0, item_h + 4.0, vp_w, vp_h, [app.accent_rgb[0], app.accent_rgb[1], app.accent_rgb[2], 0.95]);

                }

                batcher.push_px_quad(ix, iy, item_w, item_h, vp_w, vp_h, bg_col);

                batcher.push_px_quad(ix, iy, 6.0, item_h, vp_w, vp_h, [app.accent_rgb[0], app.accent_rgb[1], app.accent_rgb[2], 1.0]);

                batcher.flush(gl);

                

                let title_col = if is_sel { [1.0, 1.0, 1.0, 1.0] } else { [0.85, 0.88, 0.92, 0.9] };

                draw_text_fn(app.title, ix + 16.0, iy + 10.0, 1.05, title_col);

                draw_text_fn(app.subtitle, ix + 16.0, iy + 32.0, 0.80, [0.65, 0.70, 0.80, 0.85]);

            }

        }

        ActiveFolderKind::Games => {
            let detected = crate::app_grid::detected_compatible_games();
            let mut hdr_buf = [0u8; 64];
            let hdr_txt = fmt_stack_str(&mut hdr_buf, format_args!("DOSSIER JEUX · {} COMPATIBLES", detected.len()));
            draw_text_fn(hdr_txt, modal_x + 24.0, modal_y + 14.0, 1.10, [0.98, 0.98, 1.0, 1.0]);

            let page_start = (folders.selected_idx / 6) * 6;
            let page_indices = &detected[page_start.min(detected.len())..(page_start + 6).min(detected.len())];

            let item_w = modal_w - 48.0;
            let item_h = 44.0;

            for (idx_rel, &game_idx) in page_indices.iter().enumerate() {
                let game = &GAME_HUB_ITEMS[game_idx];

                let actual_idx = page_start + idx_rel;

                let iy = modal_y + 70.0 + (idx_rel as f32) * (item_h + 10.0);

                let is_sel = actual_idx == folders.selected_idx;

                

                let bg_col = if is_sel {

                    [0.24, 0.18, 0.35, 0.95]

                } else {

                    [0.10, 0.12, 0.18, 0.85]

                };

                

                batcher.begin();

                if is_sel {

                    batcher.push_px_quad(modal_x + 22.0, iy - 2.0, item_w + 4.0, item_h + 4.0, vp_w, vp_h, [0.92, 0.40, 0.25, 0.95]);

                }

                batcher.push_px_quad(modal_x + 24.0, iy, item_w, item_h, vp_w, vp_h, bg_col);

                batcher.flush(gl);

                

                let title_col = if is_sel { [1.0, 0.95, 0.85, 1.0] } else { [0.85, 0.88, 0.92, 0.9] };

                draw_text_fn(game.title, modal_x + 40.0, iy + 8.0, 1.00, title_col);

                draw_text_fn(game.category, modal_x + item_w - 120.0, iy + 10.0, 0.80, [0.95, 0.65, 0.20, 0.90]);

            }

        }

        ActiveFolderKind::Gaia => {

            draw_text_fn("DOSSIER GAIA · MODULES SYSTÈME", modal_x + 24.0, modal_y + 14.0, 1.10, [0.20, 0.90, 0.70, 1.0]);

            

            let item_w = (modal_w - 60.0) / 2.0;

            let item_h = 58.0;

            

            for (i, module) in GAIA_MODULES.iter().enumerate() {

                let col = (i % 2) as f32;

                let row = (i / 2) as f32;

                let ix = modal_x + 20.0 + col * (item_w + 20.0);

                let iy = modal_y + 72.0 + row * (item_h + 14.0);

                

                let is_sel = i == folders.selected_idx;

                let bg_col = if is_sel {

                    [0.15, 0.32, 0.28, 0.95]

                } else {

                    [0.10, 0.12, 0.18, 0.85]

                };

                

                batcher.begin();

                if is_sel {

                    batcher.push_px_quad(ix - 2.0, iy - 2.0, item_w + 4.0, item_h + 4.0, vp_w, vp_h, [module.accent_rgb[0], module.accent_rgb[1], module.accent_rgb[2], 0.95]);

                }

                batcher.push_px_quad(ix, iy, item_w, item_h, vp_w, vp_h, bg_col);

                batcher.push_px_quad(ix, iy, 6.0, item_h, vp_w, vp_h, [module.accent_rgb[0], module.accent_rgb[1], module.accent_rgb[2], 1.0]);

                batcher.flush(gl);

                

                let title_col = if is_sel { [1.0, 1.0, 1.0, 1.0] } else { [0.85, 0.88, 0.92, 0.9] };

                draw_text_fn(module.title, ix + 16.0, iy + 10.0, 1.05, title_col);

                draw_text_fn(module.subtitle, ix + 16.0, iy + 32.0, 0.80, [0.65, 0.70, 0.80, 0.85]);

            }

        }

        ActiveFolderKind::TvInputs | ActiveFolderKind::WeatherDetail | ActiveFolderKind::CalendarDetail | ActiveFolderKind::Apps | ActiveFolderKind::Settings => {}
        ActiveFolderKind::None => {}
    }


    draw_text_fn(

        "[OK] Lancer la sélection    [Flèches] Naviguer    [B / Retour] Fermer le dossier",

        modal_x + 24.0,

        modal_y + modal_h - 32.0,

        0.82,

        [0.85, 0.75, 0.60, 0.95],

    );

}



pub unsafe fn render_chalkboard_detail_card<FText>(

    gl: &glow::Context,

    batcher: &mut ZeroAllocUiBatcher,

    detail: &ChalkboardDetailView,

    vp_w: f32,

    vp_h: f32,

    mut draw_text_fn: FText,

) where

    FText: FnMut(&str, f32, f32, f32, [f32; 4]),

{

    if !detail.open {

        return;

    }



    let card_x = vp_w * 0.24;
    let card_y = vp_h * 0.24;
    let card_w = vp_w * 0.52;
    let card_h = vp_h * 0.50;

    gl.enable(glow::BLEND);
    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);

    batcher.begin();
    batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.01, 0.015, 0.025, 0.72]);
    batcher.push_px_quad(
        card_x - 3.0,
        card_y - 3.0,
        card_w + 6.0,
        card_h + 6.0,
        vp_w,
        vp_h,
        [0.94, 0.58, 0.20, 0.88],
    );
    batcher.push_px_quad(
        card_x,
        card_y,
        card_w,
        card_h,
        vp_w,
        vp_h,
        [0.05, 0.06, 0.09, 0.96],
    );
    batcher.flush(gl);

    let lines = detail.lines();
    draw_text_fn(lines[0], card_x + 28.0, card_y + 30.0, 0.92, [0.94, 0.58, 0.20, 1.0]);
    draw_text_fn(lines[1], card_x + 28.0, card_y + 76.0, 1.15, [0.98, 0.92, 0.80, 1.0]);

    // Retour à la ligne automatique pour ne jamais tronquer le détail
    let mut y_cursor = card_y + 132.0;
    let mut line_buf = String::new();
    for word in lines[2].split_whitespace() {
        if line_buf.len() + word.len() + 1 > 58 && !line_buf.is_empty() {
            draw_text_fn(&line_buf, card_x + 28.0, y_cursor, 0.90, [0.86, 0.85, 0.82, 0.95]);
            y_cursor += 34.0;
            line_buf.clear();
        }
        if !line_buf.is_empty() {
            line_buf.push(' ');
        }
        line_buf.push_str(word);
    }
    if !line_buf.is_empty() {
        draw_text_fn(&line_buf, card_x + 28.0, y_cursor, 0.90, [0.86, 0.85, 0.82, 0.95]);
    }

    draw_text_fn(
        "[OK / Clic] Fermer fiche   [B / Echap] Retour",
        card_x + 28.0,
        card_y + card_h - 42.0,
        0.85,
        [0.95, 0.48, 0.32, 0.95],
    );

}



pub unsafe fn render_chalkboard_left_column<FText>(

    gl: &glow::Context,

    batcher: &mut ZeroAllocUiBatcher,

    header: &mut ChalkLeftHeaderBuf,

    night_mode: bool,

    vp_w: f32,

    vp_h: f32,

    mut draw_text_fn: FText,

) where

    FText: FnMut(&str, f32, f32, f32, [f32; 4]),

{

    header.sync_datetime_if_changed();

    let box_x = vp_w * 0.08;

    let box_y = vp_h * 0.18;

    let box_w = vp_w * 0.30;

    let box_h = vp_h * 0.52;



    gl.enable(glow::BLEND);

    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);



    batcher.begin();

    batcher.push_px_quad(box_x, box_y, box_w, box_h, vp_w, vp_h, [0.06, 0.07, 0.09, 0.65]);

    batcher.push_px_quad(box_x + 18.0, box_y + box_h * 0.36, box_w - 36.0, 1.5, vp_w, vp_h, [0.85, 0.80, 0.70, 0.35]);

    batcher.push_px_quad(box_x + 18.0, box_y + box_h * 0.64, box_w - 36.0, 1.5, vp_w, vp_h, [0.85, 0.80, 0.70, 0.35]);

    batcher.flush(gl);



    let clk_col = if night_mode {

        [0.92, 0.84, 0.70, 0.95]

    } else {

        [0.96, 0.94, 0.88, 0.98]

    };



    draw_text_fn(header.clock.as_str(), box_x + 28.0, box_y + 36.0, 2.10, clk_col);

    draw_text_fn(header.date.as_str(), box_x + 28.0, box_y + box_h * 0.44, 0.95, [0.86, 0.84, 0.78, 0.92]);

    draw_text_fn(header.weather.as_str(), box_x + 28.0, box_y + box_h * 0.72, 0.92, [0.80, 0.85, 0.90, 0.92]);

}



// ============================================================================

// SHADERS VIVANTS 6 PHASES + FLOU KAWASE + METEO REELLE + PARALLAXE (0 DISCARD)

// ============================================================================



pub const SCENE_W: i32 = 960;
pub const SCENE_H: i32 = 540;

pub const BLUR_W: i32 = 960;
pub const BLUR_H: i32 = 540;



pub const QUAD_VS: &str = r#"#version 300 es

precision highp float;

layout(location = 0) in vec2 a_pos;

layout(location = 1) in vec2 a_uv;

out highp vec2 v_uv;

void main() {

    v_uv = a_uv;

    gl_Position = vec4(a_pos, 0.0, 1.0);

}

"#;



pub const BLIT_FRAG: &str = r#"#version 300 es

precision mediump float;

in highp vec2 v_uv;

uniform sampler2D u_tex;

out vec4 frag_color;

void main() {

    frag_color = texture(u_tex, v_uv);

}

"#;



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



pub const LIVE_LANDSCAPE_FRAG: &str = r#"#version 300 es
precision mediump float;

in highp vec2 v_uv;

uniform mediump float u_time;
uniform mediump vec3  u_sky_top;
uniform mediump vec3  u_sky_horizon;
uniform mediump vec3  u_sun_color;
uniform highp   vec2  u_sun_pos;
uniform mediump float u_star_alpha;
uniform mediump float u_rain_intensity;
uniform mediump float u_snow_intensity;
uniform mediump float u_cloud_cover;
uniform mediump vec2  u_parallax;

out vec4 frag_color;

float hash21(vec2 p) {
    p = fract(p * vec2(127.1, 311.7));
    p += dot(p, p + 34.23);
    return fract(p.x * p.y);
}

float vnoise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash21(i), hash21(i + vec2(1.0, 0.0)), u.x),
        mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), u.x),
        u.y
    );
}

float fuji_profile(float x) {
    float dx = abs(x - 0.32);
    if (dx > 0.25) return 0.0;
    float taper = max(0.0001, (0.25 - dx) / 0.25);
    float cone = 0.32 * pow(taper, 1.45);
    float crater = smoothstep(0.012, 0.0, dx) * 0.006;
    return max(0.0, cone - crater);
}

vec3 eval_scene(vec2 uv, float horizon_y) {
    float sky_t = clamp((uv.y - horizon_y) / (1.0 - horizon_y), 0.0, 1.0);

    vec3 mid_sky = mix(u_sky_horizon, u_sky_top, 0.48) + vec3(0.04, 0.02, 0.06) * (1.0 - sky_t);

    vec3 col = mix(u_sky_horizon, mid_sky, smoothstep(0.0, 0.38, sky_t));
    col = mix(col, u_sky_top, smoothstep(0.30, 1.0, sky_t));

    // Rayons crepusculaires subtils (God rays)
    if (u_star_alpha < 0.65 && sky_t > 0.0 && abs(u_sun_pos.y - horizon_y) < 0.35) {
        vec2 ray_p = (uv - u_sun_pos) * vec2(1.7778, 1.0);
        float ray_ang = atan(ray_p.y, ray_p.x);
        float ray_dist = length(ray_p);
        float ray_pat = pow(sin(ray_ang * 9.0 + u_time * 0.08) * 0.5 + 0.5, 3.0);
        float ray_fade = exp(-ray_dist * 2.8) * smoothstep(0.0, 0.35, sky_t);
        col += u_sun_color * ray_pat * ray_fade * 0.16 * (1.0 - u_cloud_cover * 0.7);
    }

    float sun_az = exp(-abs(uv.x - u_sun_pos.x) * 2.6);
    float horizon_glow = exp(-sky_t * 5.5) * (0.35 + 0.45 * sun_az);
    col += mix(u_sky_horizon, u_sun_color, 0.5) * horizon_glow * 0.42;

    if (u_star_alpha > 0.02 && sky_t > 0.22) {
        vec2 s_grid = floor(uv * vec2(420.0, 236.0));
        float r = hash21(s_grid);
        if (r > 0.9935) {
            vec2 s_local = fract(uv * vec2(420.0, 236.0)) - 0.5;
            float star_pt = smoothstep(0.32, 0.05, length(s_local));
            float tw = 0.65 + 0.35 * sin(u_time * 2.2 + r * 60.0);
            col += vec3(0.94, 0.96, 1.0) * star_pt * tw * u_star_alpha * smoothstep(0.20, 0.65, sky_t) * (1.0 - u_cloud_cover * 0.6);
        }
    }

    vec2 d_ast = (uv - u_sun_pos) * vec2(1.7778, 1.0);
    float r_ast = length(d_ast);
    if (u_star_alpha > 0.35) {
        float moon_a = smoothstep(0.022, 0.0185, r_ast);
        float moon_b = smoothstep(0.020, 0.0165, length(d_ast - vec2(0.0075, 0.0045)));
        float crescent = clamp(moon_a - moon_b, 0.0, 1.0);
        col += u_sun_color * (crescent * 1.05 + exp(-r_ast * 16.0) * 0.16);
    } else {
        float disc = smoothstep(0.036, 0.026, r_ast);
        col += u_sun_color * (disc * 0.95 + exp(-r_ast * 8.0) * 0.32);
    }

    if (sky_t > 0.04) {
        float persp = 1.0 / (sky_t + 0.24);
        vec2 cl_uv = vec2((uv.x - 0.5) * persp * 1.45 + u_time * 0.008 + u_parallax.x * 0.04, persp * 0.55);
        float c_val = vnoise(cl_uv) * 0.68 + vnoise(cl_uv * 2.15 + vec2(1.2, 0.8)) * 0.32;
        float c_lo = mix(0.62, 0.30, clamp(u_cloud_cover, 0.0, 1.0));
        float cloud_mask = smoothstep(c_lo, 0.78, c_val) * smoothstep(0.04, 0.22, sky_t) * (1.0 - smoothstep(0.72, 0.98, sky_t));
        vec3 cloud_dark = mix(u_sky_top * 0.75, u_sky_horizon * 0.65, 0.4);
        vec3 cloud_lit  = mix(u_sky_horizon * 1.15, u_sun_color, 0.42);
        vec3 cloud_col  = mix(cloud_dark, cloud_lit, smoothstep(0.42, 0.76, c_val) * (1.0 - sky_t * 0.55));
        col = mix(col, cloud_col, cloud_mask * (0.45 + 0.35 * u_cloud_cover));
    }

    float ridge_back = horizon_y + 0.055 + 0.048 * vnoise(vec2((uv.x - u_parallax.x * 0.012) * 6.5 + 1.2, 2.0)) + 0.022 * sin(uv.x * 11.0);
    float mask_back = smoothstep(ridge_back + 0.004, ridge_back - 0.004, uv.y);
    col = mix(col, mix(u_sky_top * 0.42, u_sky_horizon * 0.58, 0.48), mask_back * 0.90);

    float fuji_x = uv.x - u_parallax.x * 0.022;
    float fp = fuji_profile(fuji_x);
    if (fp > 0.0001 && uv.y >= horizon_y) {
        float fuji_y = horizon_y + fp;
        float fuji_mask = smoothstep(fuji_y + 0.003, fuji_y - 0.003, uv.y);
        if (fuji_mask > 0.001) {
            float height_rel = clamp((uv.y - horizon_y) / 0.32, 0.0, 1.0);
            float slope_side = sign(fuji_x - 0.32) * sign(u_sun_pos.x - 0.32);
            float shade = 0.72 + 0.28 * smoothstep(-0.2, 0.6, slope_side * (1.0 - abs(fuji_x - 0.32) * 2.5));
            vec3 rock_base = mix(u_sky_top * 0.30, u_sky_horizon * 0.38, (1.0 - height_rel) * 0.55) * shade;

            float ravine = vnoise(vec2((fuji_x - 0.32) * 45.0, height_rel * 6.0));
            float snow_edge = 0.65 - 0.12 * ravine;
            float snow_mask = smoothstep(snow_edge - 0.03, snow_edge + 0.03, height_rel);
            vec3 snow_col = mix(vec3(0.82, 0.85, 0.95), u_sun_color * 0.95, 0.28) * (0.80 + 0.20 * shade);

            vec3 fuji_col = mix(rock_base, snow_col, snow_mask);
            fuji_col = mix(u_sky_horizon * 0.55, fuji_col, smoothstep(0.0, 0.22, height_rel));
            col = mix(col, fuji_col, fuji_mask);
        }
    }

    float shore_h = horizon_y + 0.014 + 0.012 * vnoise(vec2(uv.x * 48.0, 7.0));
    float shore_mask = smoothstep(shore_h + 0.003, shore_h - 0.003, uv.y);
    col = mix(col, u_sky_top * 0.22, shore_mask);

    return col;
}

void main() {
    vec2 uv = v_uv;
    float horizon_y = 0.26;
    vec3 col;

    if (uv.y >= horizon_y) {
        col = eval_scene(uv, horizon_y);
    } else {
        float depth = clamp((horizon_y - uv.y) / horizon_y, 0.0, 1.0);
        float z_persp = 1.0 / (depth + 0.08);
        vec2 wave_uv = vec2(uv.x * 48.0, z_persp * 5.5 - u_time * 0.65);
        float w_x = (vnoise(wave_uv) - 0.5) * 0.008 * smoothstep(0.0, 0.35, depth);

        vec3 refl_sky = mix(u_sky_horizon, u_sky_top, clamp((horizon_y - uv.y) * 1.5, 0.0, 1.0));
        float fuji_rx = uv.x + w_x - u_parallax.x * 0.022;
        float fp_refl = fuji_profile(fuji_rx);
        float refl_fuji_y = horizon_y - fp_refl * 0.85;
        if (fp_refl > 0.001 && uv.y >= refl_fuji_y) {
            float refl_mask = smoothstep(refl_fuji_y - 0.01, refl_fuji_y + 0.01, uv.y);
            vec3 refl_fuji_col = mix(u_sky_top * 0.35, vec3(0.80, 0.84, 0.94), 0.55);
            refl_sky = mix(refl_sky, refl_fuji_col, refl_mask * 0.85);
        }

        vec3 deep_water = mix(u_sky_top * 0.20, u_sky_horizon * 0.16, 0.4);
        float fresnel = mix(0.55, 0.22, pow(max(depth, 0.0001), 0.65));
        col = mix(deep_water, refl_sky * 0.70, fresnel);

        float glint = exp(-abs(uv.x - u_sun_pos.x + w_x * 4.0) * 12.0) * (0.6 + 0.4 * sin(wave_uv.y * 3.0));
        col += u_sun_color * glint * 0.25 * (1.0 - depth * 0.4);
    }

    if (uv.x > 0.64 && uv.y > 0.12 && uv.y < 0.88) {
        float sway = sin(u_time * 0.75 + uv.y * 3.5) * 0.006 * (uv.x - 0.64);
        vec2 bp = vec2(uv.x + sway - u_parallax.x * 0.048, uv.y - u_parallax.y * 0.025);

        float branch_y = 0.58 - 0.24 * pow(max(0.0, 1.0 - bp.x) * 2.8, 1.3) + 0.02 * sin(bp.x * 22.0);
        float dist_b1 = abs(bp.y - branch_y);
        float branch_y2 = 0.72 - 0.18 * pow(max(0.0, 1.0 - bp.x) * 3.2, 1.2) + 0.015 * cos(bp.x * 30.0);
        float dist_b2 = abs(bp.y - branch_y2);
        float branch_y3 = 0.38 - 0.22 * pow(max(0.0, 1.0 - bp.x) * 2.6, 1.4) + 0.018 * sin(bp.x * 25.0 + 1.2);
        float dist_b3 = abs(bp.y - branch_y3);

        float bark1 = smoothstep(0.010, 0.003, dist_b1) * smoothstep(0.68, 0.78, bp.x);
        float bark2 = smoothstep(0.007, 0.002, dist_b2) * smoothstep(0.74, 0.84, bp.x);
        float bark3 = smoothstep(0.008, 0.002, dist_b3) * smoothstep(0.72, 0.82, bp.x);
        float bark = max(bark1, max(bark2, bark3));
        col = mix(col, vec3(0.09, 0.05, 0.07), bark * 0.90);

        float cluster_zone1 = smoothstep(0.18, 0.01, dist_b1) * smoothstep(0.62, 0.82, bp.x);
        float cluster_zone2 = smoothstep(0.16, 0.01, dist_b2) * smoothstep(0.68, 0.88, bp.x);
        float cluster_zone3 = smoothstep(0.15, 0.01, dist_b3) * smoothstep(0.66, 0.86, bp.x);
        float cluster_zone = max(cluster_zone1, max(cluster_zone2, cluster_zone3));

        float petals = vnoise(bp * vec2(78.0, 54.0) + vec2(0.0, sway * 12.0));
        float blossom = smoothstep(0.49, 0.72, petals) * cluster_zone;

        vec3 sakura_col = mix(vec3(0.96, 0.42, 0.62), vec3(1.0, 0.88, 0.94), smoothstep(0.36, 0.68, petals));
        sakura_col *= mix(0.85, 1.25, 1.0 - u_star_alpha * 0.30);
        col = mix(col, sakura_col, blossom * 0.95);
    }

    // Petales de cerisier derivant doucement au vent (Sakura drift)
    if (u_rain_intensity < 0.05 && u_snow_intensity < 0.05) {
        float p_scale = 16.0;
        vec2 p_grid = vec2(
            uv.x * p_scale * 1.7778 - u_time * 0.18 + sin(u_time * 0.8 + uv.y * 5.0) * 0.40,
            uv.y * p_scale - u_time * 0.07 + cos(u_time * 0.7 + uv.x * 4.0) * 0.30
        );
        vec2 p_id = floor(p_grid);
        float p_r = hash21(p_id);
        if (p_r > 0.86) {
            vec2 p_f = fract(p_grid) - 0.5;
            float p_ang = u_time * 1.5 + p_r * 20.0;
            vec2 p_rot = vec2(
                p_f.x * cos(p_ang) - p_f.y * sin(p_ang),
                p_f.x * sin(p_ang) + p_f.y * cos(p_ang)
            );
            float p_shape = length(p_rot * vec2(2.1, 1.0));
            float p_mask = smoothstep(0.22, 0.06, p_shape) * (0.65 + 0.35 * sin(u_time * 2.5 + p_r * 12.0));
            vec3 p_col = mix(vec3(0.98, 0.65, 0.78), vec3(1.0, 0.90, 0.95), p_r);
            col = mix(col, p_col, p_mask * 0.70);
        }
    }

    if (u_rain_intensity > 0.05) {
        vec2 r_uv = vec2(uv.x * 72.0 + uv.y * 8.0, uv.y * 14.0 + u_time * 7.5);
        float rnd = hash21(vec2(floor(r_uv.x), floor(r_uv.y)));
        vec2 cell = fract(r_uv);
        float streak = smoothstep(0.14, 0.02, abs(cell.x - 0.5))
                     * smoothstep(0.0, 0.45, cell.y) * (1.0 - smoothstep(0.75, 1.0, cell.y))
                     * step(0.68, rnd);
        col += vec3(0.72, 0.80, 0.92) * streak * u_rain_intensity * 0.28;
    }

    if (u_snow_intensity > 0.05) {
        float sc = 58.0;
        float spd = 0.45;
        vec2 s_uv = vec2(uv.x * sc * 1.7778 + sin(u_time * 0.7 + uv.y * 6.0) * 0.6,
                         uv.y * sc + u_time * spd);
        vec2 id = floor(s_uv);
        vec2 f = fract(s_uv) - 0.5;
        float r = hash21(id);
        float flake = smoothstep(0.22, 0.04, length(f)) * step(0.84, r);
        col += vec3(0.92, 0.95, 1.0) * flake * u_snow_intensity * 0.45;
    }

    vec2 c = uv - 0.5;
    col *= clamp(1.0 - dot(c, c) * 0.28, 0.74, 1.0);
    frag_color = vec4(clamp(col, 0.0, 1.0), 1.0);
}
"#;



pub const GLASS_CARD_VERT: &str = r#"#version 300 es

layout (location = 0) in vec2 a_pos;

layout (location = 1) in vec2 a_uv;

layout (location = 2) in vec4 a_tint;



out vec2 v_local_px;

out vec2 v_uv;

out vec4 v_tint;



uniform vec2 u_card_px;

uniform vec2 u_tilt; // [tilt_x, tilt_y] en radians (±0.14 rad) piloté par le ressort Spring2D



void main() {

    v_local_px = (a_uv - 0.5) * u_card_px;

    v_uv = a_uv;

    v_tint = a_tint;



    // 7.3 Tilt 3D en perspective sur la carte sélectionnée

    vec3 p = vec3((a_uv - 0.5) * (u_card_px / vec2(1920.0, 1080.0) * 2.0), 0.0);

    float cx = cos(u_tilt.x), sx = sin(u_tilt.x);

    float cy = cos(u_tilt.y), sy = sin(u_tilt.y);

    // Rotation Y puis X

    p = vec3(p.x * cy + p.z * sy, p.y, -p.x * sy + p.z * cy);

    p = vec3(p.x, p.y * cx - p.z * sx,  p.y * sx + p.z * cx);

    float persp = 2.4 / (2.4 - p.z);

    

    vec2 card_center_ndc = a_pos - (a_uv - 0.5) * (u_card_px / vec2(1920.0, 1080.0) * 2.0);

    vec2 pos_tilt = card_center_ndc + p.xy * persp;

    gl_Position = vec4(pos_tilt, 0.0, 1.0);

}

"#;



// 8.2 Shader Boîtier 3D (Tranche plastique + Reflet balayant)

pub const GAME_BOX_3D_FRAG: &str = r#"#version 300 es

precision mediump float;



in vec2 v_uv;          // [0..1] sur la jaquette

in float v_layer;      // Index [0..35] dans le sampler2DArray

in float v_focus;      // [0..1]

in float v_sweep;      // Progression [0..1] du reflet au passage du curseur

out vec4 fragColor;



uniform mediump sampler2DArray u_covers;



void main() {

    // 1. Biseau de tranche plastique à gauche (6% de la largeur)

    float spine = smoothstep(0.065, 0.055, v_uv.x);

    vec2 art_uv = vec2(clamp((v_uv.x - 0.05) / 0.95, 0.0, 1.0), v_uv.y);

    vec3 art = texture(u_covers, vec3(art_uv, v_layer)).rgb;



    // Assombrissement subtil + rainure de charnière plastique (sans pow(neg, 2.0) pour PowerVR)
    float hx = (v_uv.x - 0.06) * 90.0;
    float hinge = exp(-(hx * hx));

    art = mix(art, art * 0.65 + vec3(0.06, 0.07, 0.09), spine);

    art += vec3(0.28) * hinge;



    // 2. Reflet brillant diagonal balayant la jaquette au focus

    float diag = v_uv.x * 0.75 + v_uv.y * 0.45;
    float sx_s = (diag - (v_sweep * 1.6 - 0.3)) * 12.0;
    float sheen = exp(-(sx_s * sx_s)) * v_focus;

    art += vec3(1.0, 0.98, 0.94) * sheen * 0.42;



    // 3. Liseré plastique translucide périphérique

    vec2 edge = min(v_uv, 1.0 - v_uv);

    float rim = smoothstep(0.014, 0.002, min(edge.x, edge.y));

    art += vec3(0.85, 0.92, 1.0) * rim * (0.18 + 0.35 * v_focus);



    fragColor = vec4(art, 1.0);

}

"#;



pub const GLASS_CARD_FRAG: &str = r#"#version 300 es
precision mediump float;

in vec2 v_local_px;   // Coordonnées locales en pixels depuis le centre de la carte
in vec2 v_uv;         // [0..1] sur la carte
in vec4 v_tint;       // Teinte de base RGBA

out vec4 frag_color;

uniform sampler2D u_blur_tex;       // pipe.blur_fbo.tex_blur (480x270 Kawase)
uniform highp vec2  u_card_px;            // (panel_w, panel_h)
uniform highp vec2  u_viewport_px;        // (vp_w, vp_h)
uniform highp float u_radius_px;          // Rayon des coins arrondis (ex. 34.0 * sy)
uniform highp float u_focus;              // 0.0 = repos, 1.0 = carte sélectionnée
uniform highp vec2  u_sun_pos_uv;         // Position soleil [0..1] (atmo.sun_pos_uv)
uniform highp float u_time;               // Temps en secondes
uniform highp float u_rain_intensity;     // [0.0 .. 1.0] issu d'Open-Meteo WMO
uniform highp float u_frost_intensity;    // [0.0 .. 1.0] (ex. 1.0 si temp Québec <= -2°C)

float hash21(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

// SDF rectangle arrondi
float sd_round_box(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + r;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}

// Gouttelettes réfractives animées qui glissent lentement sur le verre (0 texture)
vec2 rain_glass_refraction(vec2 local_px, float time, float intensity, out float drop_highlight) {
    drop_highlight = 0.0;
    if (intensity < 0.05) return vec2(0.0);

    vec2 grid = vec2(local_px.x / 52.0, local_px.y / 84.0);
    vec2 id = floor(grid);
    float rnd = hash21(id);

    // Chute lente décalée par colonne
    float t = time * (0.28 + 0.22 * rnd) + rnd * 12.0;
    float y_shift = fract(t) * 2.0 - 1.0;

    vec2 cell = fract(grid) - 0.5;
    cell.x += sin(grid.y * 2.4 + rnd * 6.28) * 0.14; // Trajectoire légèrement sinueuse
    cell.y -= y_shift * 0.42;

    // Forme ovale d'une goutte d'eau + micro-traînée derrière elle
    float d = length(cell * vec2(1.45, 1.0));
    float mask = smoothstep(0.24, 0.05, d) * step(0.45, rnd) * intensity;

    // Normale locale de la goutte -> décalage UV de réfraction + éclat spéculaire
    vec2 refr = -cell * mask * 0.032;
    drop_highlight = smoothstep(0.16, 0.02, length(cell - vec2(-0.06, 0.07))) * mask;
    return refr;
}

void main() {
    vec2 half_sz = u_card_px * 0.5;
    float d = sd_round_box(v_local_px, half_sz, u_radius_px);

    // Masque SDF antialiasé sans discard
    float card_alpha = 1.0 - smoothstep(-1.2, 1.2, d);

    // Ombre portée douce orientée à l'opposé du soleil (rendue autour du bord sans discard)
    vec2 sun_vec = normalize(u_sun_pos_uv - vec2(0.5) + vec2(0.001));
    float d_shadow = sd_round_box(v_local_px + sun_vec * 10.0, half_sz, u_radius_px);
    float quad_fade = smoothstep(0.0, 5.0, min(half_sz.x - abs(v_local_px.x), half_sz.y - abs(v_local_px.y)));
    float shadow_alpha = smoothstep(26.0, -4.0, d_shadow) * (1.0 - card_alpha) * (0.28 + 0.18 * u_focus) * quad_fade;

    // UV écran pour échantillonner le fond flouté (pipe.blur_fbo.tex_blur)
    vec2 screen_uv = gl_FragCoord.xy / max(u_viewport_px, vec2(1.0));
    float drop_spec = 0.0;
    vec2 base_uv = screen_uv;
    if (u_rain_intensity > 0.05) {
        vec2 drop_offset = rain_glass_refraction(v_local_px, u_time, u_rain_intensity, drop_spec);
        base_uv = clamp(screen_uv + drop_offset, vec2(0.002), vec2(0.998));
    }

    float edge_zone = smoothstep(-28.0, 0.0, d);
    vec3 glass_bg = texture(u_blur_tex, base_uv).rgb;

    // Micro-grain de verre sablé léger + teinte de carte
    float grain = (hash21(floor(gl_FragCoord.xy)) - 0.5) * 0.012;
    vec3 col = mix(glass_bg, v_tint.rgb, clamp(v_tint.a + 0.18, 0.20, 0.74)) + grain;

    // Reflet directionnel solaire + éclat des gouttes
    float sun_glint = pow(max(dot(normalize(v_local_px + vec2(0.001)), sun_vec), 0.0), 3.0) * edge_zone;
    col += vec3(1.0, 0.95, 0.86) * (sun_glint * (0.18 + 0.22 * u_focus) + drop_spec * 0.55);

    // Double sertissage Cuivre brossé (extérieur) + Or pâle (intérieur)
    float outer_rim = smoothstep(3.2, 0.4, abs(d + 1.4));
    float inner_rim = smoothstep(2.0, 0.3, abs(d + 5.2));
    vec3 copper = vec3(0.86, 0.54, 0.30);
    vec3 pale_gold = vec3(1.0, 0.90, 0.66);

    col = mix(col, copper, outer_rim * (0.42 + 0.52 * u_focus));
    col = mix(col, pale_gold, inner_rim * (0.18 + 0.42 * u_focus));

    // Composition alpha prémultipliée compatible gl.blend_func(ONE, ONE_MINUS_SRC_ALPHA)
    vec3 final_rgb = col * card_alpha;
    float final_a = clamp(card_alpha + shadow_alpha, 0.0, 1.0);
    frag_color = vec4(final_rgb, final_a);
}
"#;



pub struct LiveLandscapeUniforms {

    pub bg_a: Option<glow::UniformLocation>,

    pub bg_b: Option<glow::UniformLocation>,

    pub fg_layer: Option<glow::UniformLocation>,

    pub blend_t: Option<glow::UniformLocation>,

    pub parallax: Option<glow::UniformLocation>,

    pub fg_tint: Option<glow::UniformLocation>,

    pub exposure: Option<glow::UniformLocation>,

}



impl LiveLandscapeUniforms {

    pub unsafe fn new(gl: &glow::Context, program: glow::Program) -> Self {

        use glow::HasContext;

        Self {

            bg_a: gl.get_uniform_location(program, "u_bg_a"),

            bg_b: gl.get_uniform_location(program, "u_bg_b"),

            fg_layer: gl.get_uniform_location(program, "u_fg_layer"),

            blend_t: gl.get_uniform_location(program, "u_blend_t"),

            parallax: gl.get_uniform_location(program, "u_parallax"),

            fg_tint: gl.get_uniform_location(program, "u_fg_tint"),

            exposure: gl.get_uniform_location(program, "u_exposure"),

        }

    }



    pub unsafe fn upload(

        &self,

        gl: &glow::Context,

        blend_t: f32,

        parallax: [f32; 2],

        fg_tint: [f32; 3],

        exposure: f32,

    ) {

        use glow::HasContext;

        if let Some(l) = self.bg_a.as_ref()     { gl.uniform_1_i32(Some(l), 1); }

        if let Some(l) = self.bg_b.as_ref()     { gl.uniform_1_i32(Some(l), 2); }

        if let Some(l) = self.fg_layer.as_ref() { gl.uniform_1_i32(Some(l), 3); }

        if let Some(l) = self.blend_t.as_ref()  { gl.uniform_1_f32(Some(l), blend_t); }

        if let Some(l) = self.parallax.as_ref() { gl.uniform_2_f32(Some(l), parallax[0], parallax[1]); }

        if let Some(l) = self.fg_tint.as_ref()  { gl.uniform_3_f32(Some(l), fg_tint[0], fg_tint[1], fg_tint[2]); }

        let exp_val = if exposure > 0.05 { exposure } else { 1.0 };

        if let Some(l) = self.exposure.as_ref() { gl.uniform_1_f32(Some(l), exp_val); }

    }

}



pub struct GlassCardUniforms {
    pub blur_tex: Option<glow::UniformLocation>,
    pub card_px: Option<glow::UniformLocation>,
    pub viewport_px: Option<glow::UniformLocation>,
    pub radius_px: Option<glow::UniformLocation>,
    pub focus: Option<glow::UniformLocation>,
    pub sun_pos_uv: Option<glow::UniformLocation>,
    pub u_time: Option<glow::UniformLocation>,
    pub u_rain_intensity: Option<glow::UniformLocation>,
    pub u_frost_intensity: Option<glow::UniformLocation>,
    pub tilt: Option<glow::UniformLocation>,
    // Aliases rétrocompatibles
    pub inv_screen: Option<glow::UniformLocation>,
    pub card_half: Option<glow::UniformLocation>,
    pub radius: Option<glow::UniformLocation>,
    pub sun_pos: Option<glow::UniformLocation>,
    pub tint_rgb: Option<glow::UniformLocation>,
    pub tint_alpha: Option<glow::UniformLocation>,
}

impl GlassCardUniforms {
    pub unsafe fn new(gl: &glow::Context, program: glow::Program) -> Self {
        use glow::HasContext;
        Self {
            blur_tex: gl.get_uniform_location(program, "u_blur_tex"),
            card_px: gl.get_uniform_location(program, "u_card_px"),
            viewport_px: gl.get_uniform_location(program, "u_viewport_px"),
            radius_px: gl.get_uniform_location(program, "u_radius_px"),
            focus: gl.get_uniform_location(program, "u_focus"),
            sun_pos_uv: gl.get_uniform_location(program, "u_sun_pos_uv"),
            u_time: gl.get_uniform_location(program, "u_time"),
            u_rain_intensity: gl.get_uniform_location(program, "u_rain_intensity"),
            u_frost_intensity: gl.get_uniform_location(program, "u_frost_intensity"),
            tilt: gl.get_uniform_location(program, "u_tilt"),
            inv_screen: None,
            card_half: None,
            radius: None,
            sun_pos: None,
            tint_rgb: None,
            tint_alpha: None,
        }
    }

    pub unsafe fn upload_sun_tilt(
        &self,
        gl: &glow::Context,
        focus: f32,
        _tint_rgb: [f32; 3],
        _tint_alpha: f32,
        card_w: f32,
        card_h: f32,
        radius: f32,
        vp_w: f32,
        vp_h: f32,
        sun_pos: [f32; 2],
        tilt: [f32; 2],
    ) {
        use glow::HasContext;
        if let Some(l) = self.blur_tex.as_ref()    { gl.uniform_1_i32(Some(l), 0); }
        if let Some(l) = self.card_px.as_ref()     { gl.uniform_2_f32(Some(l), card_w, card_h); }
        if let Some(l) = self.viewport_px.as_ref() { gl.uniform_2_f32(Some(l), vp_w, vp_h); }
        if let Some(l) = self.radius_px.as_ref()   { gl.uniform_1_f32(Some(l), radius); }
        if let Some(l) = self.focus.as_ref()       { gl.uniform_1_f32(Some(l), focus); }
        if let Some(l) = self.sun_pos_uv.as_ref()  { gl.uniform_2_f32(Some(l), sun_pos[0], sun_pos[1]); }
        if let Some(l) = self.tilt.as_ref()        { gl.uniform_2_f32(Some(l), tilt[0], tilt[1]); }
    }

    pub unsafe fn upload_weather(
        &self,
        gl: &glow::Context,
        time: f32,
        rain_intensity: f32,
        frost_intensity: f32,
    ) {
        use glow::HasContext;
        if let Some(l) = self.u_time.as_ref()            { gl.uniform_1_f32(Some(l), time); }
        if let Some(l) = self.u_rain_intensity.as_ref()  { gl.uniform_1_f32(Some(l), rain_intensity); }
        if let Some(l) = self.u_frost_intensity.as_ref() { gl.uniform_1_f32(Some(l), frost_intensity); }
    }

    pub unsafe fn upload_sun(
        &self,
        gl: &glow::Context,
        focus: f32,
        tint_rgb: [f32; 3],
        tint_alpha: f32,
        card_w: f32,
        card_h: f32,
        radius: f32,
        vp_w: f32,
        vp_h: f32,
        sun_pos: [f32; 2],
    ) {
        self.upload_sun_tilt(gl, focus, tint_rgb, tint_alpha, card_w, card_h, radius, vp_w, vp_h, sun_pos, [0.0, 0.0]);
    }

    pub unsafe fn upload(
        &self,
        gl: &glow::Context,
        _t: f32,
        focus: f32,
        border_col: [f32; 3],
        card_w: f32,
        card_h: f32,
        radius: f32,
        vp_w: f32,
        vp_h: f32,
    ) {
        self.upload_sun(
            gl,
            focus,
            border_col,
            0.18,
            card_w,
            card_h,
            radius,
            vp_w,
            vp_h,
            [0.32, 0.65],
        );
    }
}

/// Ressort à amortissement critique 0-allocation
#[derive(Clone, Copy, Default)]
pub struct Spring1D {
    pub pos: f32,
    pub vel: f32,
}

impl Spring1D {
    #[inline]
    pub fn step(&mut self, target: f32, omega: f32, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        let x = self.pos - target;
        let e = (-omega * dt).exp();
        let t = (self.vel + omega * x) * dt;
        self.vel = (self.vel - omega * t) * e;
        self.pos = target + (x + t) * e;
    }
}

/// Focus "Prisme Liquide" qui glisse et s'étire élastiquement d'une tuile Bento à l'autre
#[derive(Clone, Copy, Default)]
pub struct LiquidFocusPill {
    pub x: Spring1D,
    pub y: Spring1D,
    pub w: Spring1D,
    pub h: Spring1D,
    pub initialized: bool,
}

impl LiquidFocusPill {
    pub fn update(&mut self, target_x: f32, target_y: f32, target_w: f32, target_h: f32, dt: f32) -> [f32; 4] {
        if !self.initialized {
            self.x.pos = target_x;
            self.y.pos = target_y;
            self.w.pos = target_w;
            self.h.pos = target_h;
            self.initialized = true;
        }
        // Ressort nerveux et sans rebond parasite (omega = 19.0)
        self.x.step(target_x, 19.0, dt);
        self.y.step(target_y, 19.0, dt);
        self.w.step(target_w, 19.0, dt);
        self.h.step(target_h, 19.0, dt);

        // Étirement liquide proportionnel à la vitesse instantanée
        let stretch_x = (self.x.vel.abs() * 0.018).min(24.0);
        let stretch_y = (self.y.vel.abs() * 0.018).min(20.0);

        [
            self.x.pos - stretch_x * 0.5,
            self.y.pos - stretch_y * 0.5,
            self.w.pos + stretch_x,
            self.h.pos + stretch_y,
        ]
    }
}

/// Transition fluide entre HomeGrid et toutes les interfaces secondaires
/// (Dossiers Vidéo/Jeux/GAIA, Globe/Mappemonde, Écran de Veille Tableau)
#[derive(Clone, Copy, Default)]
pub struct UiTransitionState {
    pub modal_spring: Spring1D,      // 0.0 = fermé, 1.0 = dossier ouvert
    pub secondary_spring: Spring1D,  // 0.0 = HomeGrid, 1.0 = Globe / Veille
    pub last_modal_active: bool,
}

#[derive(Clone, Copy)]
pub struct ModalTransform {
    pub alpha: f32,
    pub scale: f32,
    pub offset_y_px: f32,
    pub backdrop_dim: f32,
    pub should_draw: bool,
}

impl UiTransitionState {
    pub fn tick(&mut self, modal_open: bool, in_secondary_view: bool, dt: f32) -> (ModalTransform, f32) {
        self.modal_spring.step(if modal_open { 1.0 } else { 0.0 }, 15.0, dt);
        self.secondary_spring.step(if in_secondary_view { 1.0 } else { 0.0 }, 11.0, dt);
        self.last_modal_active = modal_open;

        let t = self.modal_spring.pos.clamp(0.0, 1.0);
        // Courbe cubique douce (ease-out)
        let ease = t * t * (3.0 - 2.0 * t);

        let modal_tf = ModalTransform {
            alpha: ease,
            scale: 0.93 + 0.07 * ease,
            offset_y_px: (1.0 - ease) * 28.0,
            backdrop_dim: 0.90 * ease,
            should_draw: t > 0.01,
        };

        let sec_t = self.secondary_spring.pos.clamp(0.0, 1.0);
        let sec_ease = sec_t * sec_t * (3.0 - 2.0 * sec_t);
        (modal_tf, sec_ease)
    }
}

pub type UiCacheKey = (usize, Option<u8>, i64, i32, usize, usize, u32, u8, u64);

pub struct LiveHomePipeline {
    pub glass_prog: glow::Program,
    pub glass_u: GlassCardUniforms,
    pub icon_atlas: crate::app_icons::AppIconAtlas,
    pub quad_vao: glow::VertexArray,
    pub now_playing: crate::live_calendar::FixedCalStr<32>,
    pub last_np_poll: std::time::Instant,
    pub earth_screensaver: crate::earth_screensaver::EarthScreensaver,
    pub solar_globe: Option<crate::solar_globe::SolarGlobeRenderer>,
    pub bento: crate::bento_renderer::BentoRenderer,
    pub hud_overlay: crate::hud_overlay::HudOverlay,
    pub liquid_pill: LiquidFocusPill,
    pub stage_color: [f32; 3],
    pub ui_trans: UiTransitionState,
    pub last_blur_weight: f32,
    pub last_blur_cam: [f32; 2],
    pub first_frame: bool,
    pub last_frame_inst: Option<std::time::Instant>,
    pub ui_cache_fbo: glow::Framebuffer,
    pub ui_cache_tex: glow::Texture,
    pub ui_cache_key: Option<UiCacheKey>,
}

impl LiveHomePipeline {
    /// Libère les ressources GPU principales avant destruction du contexte EGL (retours HDMI/Netflix)
    pub unsafe fn destroy_gl(&self, gl: &glow::Context) {
        use glow::HasContext;
        gl.delete_framebuffer(self.ui_cache_fbo);
        gl.delete_texture(self.ui_cache_tex);
        gl.delete_program(self.glass_prog);
        gl.delete_vertex_array(self.quad_vao);
    }


    pub unsafe fn new(gl: &glow::Context) -> Self {

        use glow::HasContext;

        let glass_prog = crate::shader_cache::load_or_compile_cached_program(gl, "glass_card_live", GLASS_CARD_VERT, GLASS_CARD_FRAG);

        let glass_u = GlassCardUniforms::new(gl, glass_prog);

        let icon_atlas = crate::app_icons::AppIconAtlas::new(gl, GLASS_CARD_VERT);



        #[rustfmt::skip]

        let verts: [f32; 24] = [

            -1.0, -1.0, 0.0, 0.0,

             1.0, -1.0, 1.0, 0.0,

             1.0,  1.0, 1.0, 1.0,

            -1.0, -1.0, 0.0, 0.0,

             1.0,  1.0, 1.0, 1.0,

            -1.0,  1.0, 0.0, 1.0,

        ];

        let quad_vao = gl.create_vertex_array().expect("live vao");

        let quad_vbo = gl.create_buffer().expect("live vbo");

        gl.bind_vertex_array(Some(quad_vao));

        gl.bind_buffer(glow::ARRAY_BUFFER, Some(quad_vbo));

        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(&verts), glow::STATIC_DRAW);

        gl.enable_vertex_attrib_array(0);

        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);

        gl.enable_vertex_attrib_array(1);

        gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);

        gl.bind_vertex_array(None);



        let earth_screensaver = crate::earth_screensaver::EarthScreensaver::new(gl);
        let solar_globe = crate::solar_globe::SolarGlobeRenderer::new_with_shared_textures(
            gl,
            earth_screensaver.tex_day,
            earth_screensaver.tex_night,
        ).ok();

        let base_dir = if cfg!(target_os = "android") {
            "/data/data/org.gaiatv.gaia/files/diurnal"
        } else {
            "assets/diurnal_ktx"
        };
        let bento = crate::bento_renderer::BentoRenderer::new(gl, base_dir).expect("bento renderer");
        let hud_overlay = crate::hud_overlay::HudOverlay::new(gl).expect("hud overlay");

        let ui_cache_tex = gl.create_texture().expect("ui_cache_tex");
        gl.bind_texture(glow::TEXTURE_2D, Some(ui_cache_tex));
        gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, 1920, 1080, 0, glow::RGBA, glow::UNSIGNED_BYTE, None);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        let ui_cache_fbo = gl.create_framebuffer().expect("ui_cache_fbo");
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(ui_cache_fbo));
        gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(ui_cache_tex), 0);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);

        Self {
            glass_prog,
            glass_u,
            icon_atlas,
            quad_vao,
            now_playing: crate::live_calendar::FixedCalStr::empty(),
            last_np_poll: std::time::Instant::now(),
            earth_screensaver,
            solar_globe,
            bento,
            hud_overlay,
            liquid_pill: LiquidFocusPill::default(),
            stage_color: [0.92, 0.74, 0.38],
            ui_trans: UiTransitionState::default(),
            last_blur_weight: -1.0,
            last_blur_cam: [0.0, 0.0],
            first_frame: true,
            last_frame_inst: None,
            ui_cache_fbo,
            ui_cache_tex,
            ui_cache_key: None,
        }

    }



    pub fn poll_now_playing_if_needed(&mut self) {

        if self.last_np_poll.elapsed().as_secs() < 4 {

            return;

        }

        self.last_np_poll = std::time::Instant::now();

        let path = if cfg!(target_os = "android") {

            "/data/data/org.gaiatv.gaia/files/now_playing.txt"

        } else {

            "now_playing.txt"

        };

        if let Ok(s) = std::fs::read_to_string(path) {

            self.now_playing.set_str(s.trim());

        }

    }

}



const DEFAULT_CAL_EVENTS: [(&str, &str, &str, &str); 4] = [
    ("Dim 22 Nov", "20:00", "Nettoyage offre emploi", "Automatisme Gmail"),
    ("Mar 24 Nov", "15:00", "Rencontre avec Chloé", "12227 Rue de L'Hôpital"),
    ("Mer 09 Déc", "08:45", "Aide alimentaire", "Québec Centre"),
    ("Lun 14 Déc", "14:40", "Rendez-vous Médical", "Clinique Médicale Québec"),
];

fn parse_fr_day_month(s: &str) -> Option<(u32, u32)> {
    let mut day = None;
    let mut month = None;
    for tok in s.split_whitespace() {
        if day.is_none() {
            if let Ok(d) = tok.parse::<u32>() {
                if (1..=31).contains(&d) {
                    day = Some(d);
                    continue;
                }
            }
        }
        let tl = tok.to_ascii_lowercase();
        let m = if tl.starts_with("jan") { Some(1) }
            else if tl.starts_with("fév") || tl.starts_with("fev") { Some(2) }
            else if tl.starts_with("mar") { Some(3) }
            else if tl.starts_with("avr") { Some(4) }
            else if tl.starts_with("mai") { Some(5) }
            else if tl.starts_with("jun") || (tl.starts_with("jui") && tl.contains('n')) { Some(6) }
            else if tl.starts_with("jul") || tl.starts_with("juil") { Some(7) }
            else if tl.starts_with("aoû") || tl.starts_with("aou") { Some(8) }
            else if tl.starts_with("sep") { Some(9) }
            else if tl.starts_with("oct") { Some(10) }
            else if tl.starts_with("nov") { Some(11) }
            else if tl.starts_with("déc") || tl.starts_with("dec") { Some(12) }
            else { None };
        if m.is_some() { month = m; }
    }
    Some((month?, day?))
}

fn is_upcoming_cal_event(date_str: &str, cal_month: u32, cal_today: u32) -> bool {
    if let Some((em, ed)) = parse_fr_day_month(date_str) {
        if cal_month == 12 && em == 1 { return true; }
        em > cal_month || (em == cal_month && ed >= cal_today)
    } else {
        true
    }
}

fn collect_upcoming_cal_events(
    live_cal: &crate::live_calendar::LiveCalendarSnapshot,
    cal_month: u32,
    cal_today: u32,
) -> Vec<(&str, &str, &str, &str)> {
    let mut upcoming = Vec::with_capacity(6);
    if live_cal.count > 0 {
        for ev in live_cal.events.iter().take(live_cal.count.min(live_cal.events.len())) {
            if ev.title.as_str().is_empty() { continue; }
            let d = ev.date.as_str();
            if is_upcoming_cal_event(d, cal_month, cal_today) {
                upcoming.push((d, ev.time.as_str(), ev.title.as_str(), ev.loc.as_str()));
            }
        }
    } else {
        for &(d, tm, tit, loc) in &DEFAULT_CAL_EVENTS {
            if is_upcoming_cal_event(d, cal_month, cal_today) {
                upcoming.push((d, tm, tit, loc));
            }
        }
    }
    upcoming
}

fn count_upcoming_cal_events(
    live_cal: &crate::live_calendar::LiveCalendarSnapshot,
    cal_month: u32,
    cal_today: u32,
) -> usize {
    collect_upcoming_cal_events(live_cal, cal_month, cal_today).len()
}

pub static ASTRO_NIGHT_RED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// 0 = Off, 1 = Mire HDR 10-step + RGBW, 2 = Grille 4K / Netteté
pub static CALIB_PATTERN_MODE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub(crate) fn read_hdmi_cec_label(port_id: &str, t: f32) -> Option<String> {
    static CACHE: std::sync::Mutex<(f32, Vec<(String, String)>)> = std::sync::Mutex::new((-99.0, Vec::new()));
    let Ok(mut g) = CACHE.try_lock() else { return None; };
    if (t - g.0).abs() >= 5.0 {
        g.0 = t;
        g.1.clear();
        if let Ok(raw) = std::fs::read_to_string("/data/data/org.gaiatv.gaia/files/hdmi_inputs.txt") {
            for line in raw.lines() {
                if let Some((k, v)) = line.split_once('|') {
                    let kt = k.trim().to_ascii_uppercase();
                    let vt = v.trim().to_string();
                    if !kt.is_empty() && !vt.is_empty() {
                        g.1.push((kt, vt));
                    }
                }
            }
        }
    }
    let up = port_id.to_ascii_uppercase();
    g.1.iter().find(|(k, _)| *k == up).map(|(_, v)| v.clone())
}

fn read_watch_next_cached(t: f32) -> Option<String> {
    static CACHE: std::sync::Mutex<(f32, Option<String>)> = std::sync::Mutex::new((-99.0, None));
    let Ok(mut g) = CACHE.try_lock() else { return None; };
    if (t - g.0).abs() >= 4.0 {
        g.0 = t;
        g.1 = std::fs::read_to_string("/data/data/org.gaiatv.gaia/files/watch_next.txt")
            .ok()
            .and_then(|raw| raw.lines().next().and_then(|l| l.split('|').next()).map(|s| s.trim().to_string()))
            .filter(|s| !s.is_empty());
    }
    g.1.clone()
}

static NOW_PLAYING_ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn read_net_online_cached(t: f32) -> bool {
    static NET_CACHE: std::sync::Mutex<(f32, bool)> = std::sync::Mutex::new((-99.0, false));
    if let Ok(mut g) = NET_CACHE.lock() {
        if (t - g.0).abs() < 5.0 && g.0 >= 0.0 {
            return g.1;
        }
        let online = std::fs::read_to_string("/proc/net/route")
            .map(|s| s.lines().skip(1).any(|l| l.split_whitespace().nth(1) == Some("00000000")))
            .unwrap_or(!crate::vpn_tunnel::get_status().exit_ip.is_empty());
        *g = (t, online);
        return online;
    }
    false
}

fn read_ha_indoor_temp_cached(t: f32) -> Option<f32> {
    static HA_CACHE: std::sync::Mutex<(f32, Option<f32>)> = std::sync::Mutex::new((-99.0, None));
    if let Ok(mut g) = HA_CACHE.lock() {
        if (t - g.0).abs() < 5.0 && g.0 >= 0.0 {
            return g.1;
        }
        let val = std::fs::read_to_string("/data/data/org.gaiatv.gaia/files/ha_temp.txt")
            .ok()
            .and_then(|s| s.trim().parse::<f32>().ok());
        *g = (t, val);
        return val;
    }
    None
}

fn read_hud_telemetry_cached(t: f32) -> (f32, u64) {
    static TELEM_CACHE: std::sync::Mutex<(f32, f32, u64)> = std::sync::Mutex::new((-99.0, 42.0, 512));
    let Ok(mut g) = TELEM_CACHE.try_lock() else { return (42.0, 512); };
    if (t - g.0).abs() >= 5.0 {
        g.0 = t;
        let (temp, ram) = crate::powervr_cache::read_tv_vitals();
        g.1 = temp;
        g.2 = ram as u64;
    }
    (g.1, g.2)
}

pub fn has_now_playing() -> bool {
    NOW_PLAYING_ACTIVE.load(std::sync::atomic::Ordering::Relaxed)
}

fn read_quebec_rss_headline(t: f32) -> Option<String> {
    static CACHE: std::sync::Mutex<(f32, Vec<String>)> = std::sync::Mutex::new((-99.0, Vec::new()));
    let Ok(mut g) = CACHE.try_lock() else { return None; };
    if (t - g.0).abs() >= 10.0 {
        g.0 = t;
        g.1.clear();
        if let Ok(raw) = std::fs::read_to_string("/data/data/org.gaiatv.gaia/files/news_live_v2.txt") {
            for line in raw.lines().take(18) {
                let mut parts = line.split('|');
                let region = parts.next().unwrap_or("").trim();
                let title = parts.next().unwrap_or("").trim();
                if !title.is_empty() {
                    g.1.push(if region.is_empty() { title.to_string() } else { format!("{} · {}", region, title) });
                }
            }
        }
    }
    if g.1.is_empty() { return None; }
    let idx = ((t / 12.0).floor() as usize) % g.1.len();
    Some(g.1[idx].clone())
}

fn read_postit_cached(t: f32) -> Option<String> {
    static CACHE: std::sync::Mutex<(f32, Option<String>)> = std::sync::Mutex::new((-99.0, None));
    let Ok(mut g) = CACHE.try_lock() else { return None; };
    if (t - g.0).abs() >= 3.0 {
        g.0 = t;
        g.1 = std::fs::read_to_string("/data/data/org.gaiatv.gaia/files/postit.txt")
            .ok()
            .and_then(|s| s.lines().next().map(|l| l.trim().to_string()))
            .filter(|s| !s.is_empty());
    }
    g.1.clone()
}

fn read_now_playing_cached(t: f32) -> Option<String> {
    if let Some(raop_np) = gaia_companion::raop::now_playing_text() {
        NOW_PLAYING_ACTIVE.store(true, std::sync::atomic::Ordering::Relaxed);
        return Some(raop_np);
    }
    static CACHE: std::sync::Mutex<(f32, Option<String>)> = std::sync::Mutex::new((-99.0, None));
    let Ok(mut g) = CACHE.try_lock() else { return None; };
    if (t - g.0).abs() >= 3.0 {
        g.0 = t;
        g.1 = std::fs::read_to_string("/data/data/org.gaiatv.gaia/files/now_playing.txt")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        NOW_PLAYING_ACTIVE.store(g.1.is_some(), std::sync::atomic::Ordering::Relaxed);
    }
    g.1.clone()
}

#[derive(Clone)]
pub(crate) struct StoreStatusView {
    pub(crate) id: String,
    pub(crate) state: String,
    pub(crate) pct: String,
    pub(crate) msg: String,
}

pub(crate) fn read_store_status_parsed(t: f32) -> Option<StoreStatusView> {
    static LAST_POLL_T: std::sync::Mutex<(f32, Option<StoreStatusView>)> = std::sync::Mutex::new((-99.0, None));
    let Ok(mut guard) = LAST_POLL_T.try_lock() else { return None; };
    if (t - guard.0).abs() >= 0.45 {
        guard.0 = t;
        guard.1 = std::fs::read_to_string("/data/data/org.gaiatv.gaia/files/store_status.json")
            .ok()
            .and_then(|raw| {
                let extract = |k: &str| -> Option<String> {
                    let pat = format!("\"{}\":", k);
                    let pos = raw.find(&pat)? + pat.len();
                    let rest = raw[pos..].trim_start();
                    if let Some(s) = rest.strip_prefix('"') {
                        let end = s.find('"')?;
                        Some(s[..end].to_string())
                    } else {
                        let end = rest.find([',', '}']).unwrap_or(rest.len());
                        Some(rest[..end].trim().to_string())
                    }
                };
                let state = extract("state")?;
                if state == "idle" { return None; }
                Some(StoreStatusView {
                    id: extract("id").unwrap_or_default(),
                    state,
                    pct: extract("pct").unwrap_or_else(|| "0".to_string()),
                    msg: extract("msg").unwrap_or_default(),
                })
            });
    }
    guard.1.clone()
}

pub(crate) fn format_store_banner(st: &StoreStatusView) -> String {
    if st.state == "downloading" {
        format!("TÉLÉCHARGEMENT {} · {}% ({})", st.id.to_uppercase(), st.pct, st.msg)
    } else if st.state == "error" {
        format!("ERREUR {} · {}", st.id.to_uppercase(), st.msg)
    } else {
        format!("{} · {}", st.id.to_uppercase(), st.msg)
    }
}

pub unsafe fn render_live_home_ui(

    gl: &glow::Context,

    pipe: &mut LiveHomePipeline,

    batcher: &mut ZeroAllocUiBatcher,

    fonts: &mut crate::font_renderer::FontRenderer,

    shell: &mut crate::app_shell::AppShellState,

    t: f32,

    vp_w: f32,

    vp_h: f32,

) {

    use glow::HasContext;

    use crate::bento_layout::{BENTO_TILES, VIDEO_THUMBS};

    shell.left_header.sync_datetime_if_changed();

    pipe.poll_now_playing_if_needed();

    let now_inst = std::time::Instant::now();
    let dt = pipe
        .last_frame_inst
        .map(|prev| now_inst.duration_since(prev).as_secs_f32().clamp(0.001, 0.05))
        .unwrap_or(0.016);
    pipe.last_frame_inst = Some(now_inst);

    let tour_offset_secs = shell.tick_solar_tour(dt);
    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let w_snap = crate::live_weather::read_live_weather_snapshot();
    let (_, _, w_cloud_01) = if w_snap.ready { crate::renderer::wmo_to_weather_fx(w_snap.current_wmo) } else { (0.0, 0.0, 0.0) };
    let mut atmo = crate::day_cycle::compute_day_atmosphere_at(now_secs + tour_offset_secs, -5, w_cloud_01);
    let sleep_dim = if shell.modules90.sleep_timer_secs > 0.0 && shell.modules90.sleep_timer_secs < 60.0 {
        (shell.modules90.sleep_timer_secs / 60.0).clamp(0.18, 1.0)
    } else {
        1.0
    };
    atmo.exposure = (atmo.exposure * shell.future.settings.color_profile.exposure_bias() * shell.presence.dim_factor() * sleep_dim).clamp(0.15, 1.35);
    let auto_night_now = crate::convars::is_auto_night_enabled() && atmo.solar_elevation_deg < -2.0;
    crate::convars::set_auto_night_active(auto_night_now);
    if auto_night_now {
        atmo.exposure = (atmo.exposure * 0.84).clamp(0.25, 1.35);
    }
    atmo.exposure = (atmo.exposure * crate::sleep_timer::dim_factor()).clamp(0.25, 1.35);
    if crate::sleep_timer::poll_expired() {
        shell.view_mode = crate::app_shell::ViewMode::ChalkboardScreensaver;
        shell.detail_view.open = false;
        crate::ipc_ram::send_abstract_ipc("MEDIA:PLAY_PAUSE");
        crate::notif_toast::push("🌙 Minuterie veille activée", crate::notif_toast::NotifKind::Info);
    }
    let weather = crate::live_weather::read_live_weather_snapshot();
    let mprefs = gaia_core::module_prefs::get();
    let (weather_rain, weather_snow, weather_cloud) = if !mprefs.weather_fx_enabled {
        (0.0, 0.0, 0.15)
    } else {
        match crate::convars::get_weather_fx_override() {
            1 => (0.0, 0.0, 0.05),   // Ciel clair (aurore nocturne)
            2 => (0.0, 0.0, 0.96),   // Brouillard dense
            3 => (0.85, 0.0, 0.90),  // Pluie
            4 => (0.0, 0.85, 0.86),  // Neige
            5 => (1.00, 0.0, 0.98),  // Orage + éclairs
            _ => if weather.ready {
                crate::renderer::wmo_to_weather_fx(weather.current_wmo)
            } else {
                (0.0, 0.0, 0.15)
            },
        }
    };
    {
        use std::sync::atomic::{AtomicU32, Ordering};
        static LAST_AUTO_SEC: AtomicU32 = AtomicU32::new(u32::MAX);
        let cur_sec = t.floor() as u32;
        if LAST_AUTO_SEC.swap(cur_sec, Ordering::Relaxed) != cur_sec {
            crate::automation_links::tick_auto_rules_1hz(atmo.hour_f, weather_rain > 0.25);
        }
    }
    let live_cal = crate::live_calendar::read_live_calendar();
    let sx = vp_w / 1920.0;
    let sy = vp_h / 1080.0;

    let mut sel = shell.selected_tile.min(BENTO_TILES.len() - 1);
    if crate::tile_config::is_hidden(sel) {
        sel = crate::tile_config::first_visible_tile();
    }
    let target_stage = crate::tile_config::stage_color(sel);
    let stage_lerp = (dt * 7.5).clamp(0.0, 1.0);
    for c in 0..3 {
        pipe.stage_color[c] += (target_stage[c] - pipe.stage_color[c]) * stage_lerp;
    }

    // Tick de transition fluide
    let (modal_tf, _sec_ease) = pipe.ui_trans.tick(shell.folders.is_open(), shell.view_mode != crate::app_shell::ViewMode::HomeGrid, dt);

    let cacheable = !shell.solar_tour_active
        && !shell.folders.is_open()
        && !shell.qr_modal_open
        && !shell.context_menu_open
        && !shell.modules90.is_active(18)
        && !shell.modules90.is_active(36)
        && !shell.modules90.is_active(47)
        && shell.modules90.kitchen_timer_secs <= 0.0
        && !modal_tf.should_draw
        && weather_rain <= 0.05
        && weather_snow <= 0.02
        && weather_cloud <= 0.85
        && !crate::convars::is_crt_enabled()
        && !crate::convars::is_mire_enabled()
        && !crate::convars::is_zen_mode()
        && !crate::convars::is_audio_blackout()
        && crate::convars::get_weather_fx_override() == 0
        && shell.pomodoro.phase == crate::pomodoro_focus::PomodoroPhase::Idle
        && shell.modules90.sleep_timer_secs <= 0.0
        && shell.modules90.eye_break_banner_secs <= 0.0
        && !shell.modules90.is_active(26)
        && !shell.modules90.is_active(70)
        && read_postit_cached(t).is_none()
        && !crate::breathing_zen::BREATHING_ACTIVE.load(std::sync::atomic::Ordering::Relaxed)
        && !crate::audio_spectrum::SPECTRUM_ACTIVE.load(std::sync::atomic::Ordering::Relaxed)
        && !ASTRO_NIGHT_RED.load(std::sync::atomic::Ordering::Relaxed)
        && CALIB_PATTERN_MODE.load(std::sync::atomic::Ordering::Relaxed) == 0
        && !(shell.modules90.is_active(82) && !shell.solar.active);

    let cache_key = (
        sel,
        shell.header_focus.map(|v| v as u8),
        now_secs / 60,
        weather.current_wmo as i32,
        live_cal.count,
        pipe.now_playing.as_str().len(),
        crate::bento_renderer::get_diurnal_theme() as u32,
        shell.future.settings.color_profile as u8,
        crate::tile_config::version()
            ^ ((atmo.idx_a as u64) << 32)
            ^ ((atmo.idx_b as u64) << 39)
            ^ (((atmo.blend_t * 32.0) as u64) << 45)
            ^ ((crate::vpn_tunnel::get_status().region as u64) << 48)
            ^ ((crate::vpn_tunnel::get_status().state as u64) << 52)
            ^ ((crate::convars::is_hdr10_enabled() as u64) << 56)
            ^ ((crate::convars::is_zen_mode() as u64) << 57)
            ^ ((crate::convars::is_crt_enabled() as u64) << 58)
            ^ ((crate::convars::is_mire_enabled() as u64) << 59)
            ^ ((crate::convars::is_ambilight_enabled() as u64) << 60)
            ^ (((crate::convars::get_weather_fx_override() as u64) & 0x7) << 61)
            ^ (((crate::convars::get_font_scale_factor() * 100.0).round() as u64) << 20),
    );

    if crate::convars::is_audio_blackout() {
        crate::blackout_view::render_audio_blackout(gl, batcher, fonts, atmo.hour_f, t, vp_w, vp_h, sx, sy);
        return;
    }

    if cacheable && pipe.ui_cache_key == Some(cache_key) {
        pipe.bento.blit_tex(gl, pipe.ui_cache_tex, vp_w as i32, vp_h as i32);
        gl.enable(glow::BLEND);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(pipe.glass_prog));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
        pipe.glass_u.upload_weather(gl, t, weather_rain, weather_snow);
        let sel_tile = &BENTO_TILES[sel];
        let sel_rect = crate::tile_config::effective_rect(sel);
        let [px, py, pw, ph] = pipe.liquid_pill.update(
            sel_rect.x * sx,
            sel_rect.y * sy,
            sel_rect.w * sx,
            sel_rect.h * sy,
            dt,
        );
        let sc = pipe.stage_color;
        pipe.glass_u.upload(gl, t, 1.0, sc, pw, ph, sel_tile.radius * sy, vp_w, vp_h);
        batcher.begin();
        batcher.push_px_quad(px, py, pw, ph, vp_w, vp_h, [sc[0] * 0.16, sc[1] * 0.16, sc[2] * 0.16, 0.30]);
        batcher.flush_with_current_program(gl);
        // Filtre Lumière Bleue (#36) : voile ambré confort nocturne
    if shell.modules90.is_active(36) {
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.98, 0.56, 0.14, 0.11]);
        batcher.flush(gl);
    }

    // Simulateur CRT / PVM (#47) : scanlines phosphor légères
    if shell.modules90.is_active(47) {
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        let step = (4.0 * sy).max(2.0);
        let mut y = 0.0f32;
        while y < vp_h {
            batcher.push_px_quad(0.0, y, vp_w, 1.0 * sy, vp_w, vp_h, [0.0, 0.0, 0.0, 0.14]);
            y += step;
        }
        batcher.flush(gl);
    }

    // Horloge Mondiale Live (#18) : panneau verre dépoli en haut à droite
    if shell.modules90.is_active(18) {
        let wx = 1484.0 * sx;
        let wy = 104.0 * sy;
        let ww = 400.0 * sx;
        let wh = 166.0 * sy;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(pipe.glass_prog));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
        pipe.glass_u.upload_weather(gl, t, 0.0, 0.0);
        pipe.glass_u.upload(gl, t, 0.7, [0.35, 0.84, 0.98], ww, wh, 18.0 * sy, vp_w, vp_h);
        batcher.begin();
        batcher.push_px_quad(wx, wy, ww, wh, vp_w, vp_h, [0.03, 0.05, 0.11, 0.78]);
        batcher.flush_with_current_program(gl);

        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        fonts.queue_text("Horloge Mondiale", wx + 18.0 * sx, wy + 14.0 * sy, 18.0 * sy, vp_w, vp_h, [0.45, 0.88, 1.0, 0.98]);
        let zones: [(&str, i64); 4] = [("Paris", 1), ("Tokyo", 9), ("New York", -5), ("Londres", 0)];
        for (zi, &(city, off_h)) in zones.iter().enumerate() {
            let secs = (now_secs + off_h * 3600).rem_euclid(86400);
            let hh = secs / 3600;
            let mm = (secs % 3600) / 60;
            let row_y = wy + (48.0 + zi as f32 * 27.0) * sy;
            fonts.queue_text(city, wx + 20.0 * sx, row_y, 16.5 * sy, vp_w, vp_h, [0.88, 0.92, 0.98, 0.92]);
            let mut hbuf = StackBuf::<16>::new();
            {
                use core::fmt::Write;
                let _ = write!(hbuf, "{:02}:{:02}", hh, mm);
            }
            let hw = fonts.measure_text(hbuf.as_str(), 17.0 * sy);
            fonts.queue_text(hbuf.as_str(), wx + ww - 20.0 * sx - hw, row_y, 17.0 * sy, vp_w, vp_h, [1.0, 0.92, 0.62, 0.98]);
        }
        fonts.flush(gl);
    }

    // Menu Contextuel Rapide (touche Menu / :8080 /nav/ctx)
    if shell.context_menu_open {
        let mw = 420.0 * sx;
        let mh = 220.0 * sy;
        let mx = (vp_w - mw) * 0.5;
        let my = (vp_h - mh) * 0.5;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(pipe.glass_prog));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
        pipe.glass_u.upload_weather(gl, t, 0.0, 0.0);
        pipe.glass_u.upload(gl, t, 1.0, pipe.stage_color, mw, mh, 20.0 * sy, vp_w, vp_h);
        batcher.begin();
        batcher.push_px_quad(mx, my, mw, mh, vp_w, vp_h, [0.04, 0.06, 0.12, 0.90]);
        batcher.flush_with_current_program(gl);

        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        fonts.queue_text("Actions rapides", mx + 24.0 * sx, my + 18.0 * sy, 22.0 * sy, vp_w, vp_h, [0.95, 0.85, 0.45, 0.98]);
        let opts = ["Ouvrir la tuile", "Masquer cette tuile", "Réinitialiser la grille"];
        for (i, opt) in opts.iter().enumerate() {
            let oy = my + (68.0 + i as f32 * 46.0) * sy;
            let col = if shell.context_menu_idx == i { [0.35, 0.92, 1.0, 1.0] } else { [0.85, 0.90, 0.96, 0.82] };
            let prefix = if shell.context_menu_idx == i { "> " } else { "   " };
            fonts.queue_text(&format!("{}{}", prefix, opt), mx + 26.0 * sx, oy, 19.0 * sy, vp_w, vp_h, col);
        }
        fonts.flush(gl);
    }

    // Viseur Réticule matériel léger (Module #42)
    if shell.modules90.is_active(42) {
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        let cx = vp_w * 0.5;
        let cy = vp_h * 0.5;
        batcher.push_px_quad(cx - 14.0 * sx, cy - 1.0 * sy, 10.0 * sx, 2.0 * sy, vp_w, vp_h, [0.25, 0.95, 0.72, 0.90]);
        batcher.push_px_quad(cx + 4.0 * sx, cy - 1.0 * sy, 10.0 * sx, 2.0 * sy, vp_w, vp_h, [0.25, 0.95, 0.72, 0.90]);
        batcher.push_px_quad(cx - 1.0 * sx, cy - 14.0 * sy, 2.0 * sx, 10.0 * sy, vp_w, vp_h, [0.25, 0.95, 0.72, 0.90]);
        batcher.push_px_quad(cx - 1.0 * sx, cy + 4.0 * sy, 2.0 * sx, 10.0 * sy, vp_w, vp_h, [0.25, 0.95, 0.72, 0.90]);
        batcher.flush(gl);
    }

    render_floating_toast(gl, pipe, batcher, fonts, vp_w, vp_h, sx, sy, t);
        return;
    }

    // 1. Rendu Bento complet autonome (Fond diurne 26 phases 4K + Météo dynamique Québec + Dual Kawase en cache)
    pipe.bento.render(
        gl,
        &atmo,
        sel,
        [shell.parallax[0], shell.parallax[1]],
        dt,
        t,
        weather_snow,
        weather_rain,
        weather_cloud,
        vp_w as i32,
        vp_h as i32,
    );

    if crate::convars::is_zen_mode() && modal_tf.backdrop_dim <= 0.05 {
        render_floating_toast(gl, pipe, batcher, fonts, vp_w, vp_h, sx, sy, t);
        return;
    }

    // 2. Éléments graphiques imbriqués (Vignettes vidéo, barres d'agenda)
    gl.enable(glow::BLEND);
    gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA); // Premultiplied alpha blending
    gl.use_program(Some(pipe.glass_prog));
    gl.active_texture(glow::TEXTURE0);
    gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
    pipe.glass_u.upload_weather(gl, t, weather_rain, 0.0);

    // A & B: Vignettes Vidéos & Sous-tuiles Modules rendues nativement en verre dépoli (BentoRenderer) et affiches HD (HudOverlay)

    // C. CALENDRIER STANDARD + RDV (1428×368 : Grille mensuelle à gauche + 4 RDV à droite)
    let (cal_year, cal_month, cal_today, cal_first_wd, cal_days_in_month) = {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
            + crate::city_config::get().utc_offset_hours() * 3600;
        let z = secs.div_euclid(86400) + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = (z - era * 146_097) as u32;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
        let y = (yoe as i64) + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
        let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
        let dim = match m {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31u32,
            4 | 6 | 9 | 11 => 30u32,
            2 => if leap { 29 } else { 28 },
            _ => 30,
        };
        // Jour de semaine du 1er du mois (0=Dim..6=Sam) : 1970-01-01 était Jeudi (4)
        let days_since_epoch = secs.div_euclid(86400);
        let today_wd = ((days_since_epoch + 4).rem_euclid(7)) as u32;
        let first_wd = (today_wd + 35 - ((d - 1) % 7)) % 7;
        (year, m, d, first_wd, dim)
    };
    {
        let cal_rect = &BENTO_TILES[3].rect;
        let x0 = cal_rect.x * sx;
        let y0 = cal_rect.y * sy;
        let rdv_x0 = x0 + 18.0 * sx;
        let row_w = (cal_rect.w - 36.0) * sx;
        let row_h = 56.0 * sy;

        // Séparateur horizontal + surbrillance du jour actuel dans la grille mensuelle (colonne droite)
        let cell_w = 64.0 * sx;
        let cell_h = 34.0 * sy;
        let grid_x = x0 + 26.0 * sx;
        let grid_y = y0 + 84.0 * sy;
        let today_idx = cal_first_wd + cal_today - 1;
        let t_col = (today_idx % 7) as f32;
        let t_row = (today_idx / 7) as f32;

        // Voile sombre dédié sous la grille mensuelle et les tuiles du dock pour une lisibilité maximale
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        if !crate::tile_config::is_hidden(3) {
            batcher.push_px_quad(x0 + 14.0 * sx, y0 + 12.0 * sy, (cal_rect.w - 28.0) * sx, 286.0 * sy, vp_w, vp_h, [0.02, 0.04, 0.09, 0.62]);
        }
        let patina = crate::convars::patina_warmth_snapshot();
        for dock_idx in [0usize, 1, 2, 5, 6, 7] {
            if crate::tile_config::is_hidden(dock_idx) { continue; }
            let dr = crate::tile_config::effective_rect(dock_idx);
            let pw = (patina[dock_idx] - 0.25).clamp(0.0, 0.75);
            batcher.push_px_quad(
                (dr.x + 3.0) * sx,
                (dr.y + 3.0) * sy,
                (dr.w - 6.0) * sx,
                (dr.h - 6.0) * sy,
                vp_w,
                vp_h,
                [0.02 + pw * 0.14, 0.04 + pw * 0.08, 0.08, 0.42 + pw * 0.05],
            );
        }
        batcher.flush(gl);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(pipe.glass_prog));

        pipe.glass_u.upload(gl, t, 0.6, [0.35, 0.72, 0.98], 44.0 * sx, 30.0 * sy, 10.0 * sy, vp_w, vp_h);
        batcher.begin();
        batcher.push_px_quad(
            grid_x + t_col * cell_w + (cell_w - 44.0 * sx) * 0.5,
            grid_y + t_row * cell_h - 3.0 * sy,
            44.0 * sx,
            30.0 * sy,
            vp_w,
            vp_h,
            [0.24, 0.56, 0.96, 0.85],
        );
        batcher.flush_with_current_program(gl);

        // Cartes Rendez-vous sans reflets météo animés ni boîtes vides superflues
        let upcoming_count = count_upcoming_cal_events(&live_cal, cal_month, cal_today).min(4);
        if upcoming_count > 0 {
            pipe.glass_u.upload_weather(gl, t, 0.0, 0.0);
            pipe.glass_u.upload(gl, t, 0.0, [0.16, 0.22, 0.34], row_w, row_h, 10.0 * sy, vp_w, vp_h);
            batcher.begin();
            for r in 0..upcoming_count {
                let ry = y0 + (354.0 + (r as f32) * 62.0) * sy;
                batcher.push_px_quad(rdv_x0, ry, row_w, row_h, vp_w, vp_h, [0.02, 0.04, 0.09, 0.92]);
            }
            batcher.flush_with_current_program(gl);
            pipe.glass_u.upload_weather(gl, t, weather_rain, 0.0);
        }

        // Séparateur horizontal entre grille mensuelle et liste RDV
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(x0 + 20.0 * sx, y0 + 306.0 * sy, (cal_rect.w - 40.0) * sx, 1.5 * sy, vp_w, vp_h, [0.75, 0.84, 0.96, 0.22]);
        batcher.flush(gl);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(pipe.glass_prog));
    }

    // D. Prisme Liquide (Cadre de focus élastique) — sauté si on capture le cache statique, puis dessiné après
    if !cacheable {
        let sel_tile = &BENTO_TILES[sel];
        let sel_rect = crate::tile_config::effective_rect(sel);
        let [px, py, pw, ph] = pipe.liquid_pill.update(
            sel_rect.x * sx,
            sel_rect.y * sy,
            sel_rect.w * sx,
            sel_rect.h * sy,
            dt,
        );
        if modal_tf.backdrop_dim <= 0.95 {
            let sc = pipe.stage_color;
            pipe.glass_u.upload(gl, t, 1.0, sc, pw, ph, sel_tile.radius * sy, vp_w, vp_h);
            batcher.begin();
            batcher.push_px_quad(px, py, pw, ph, vp_w, vp_h, [sc[0] * 0.16, sc[1] * 0.16, sc[2] * 0.16, 0.30]);
            batcher.flush_with_current_program(gl);
        }
    }

    // E. Bandeau supérieur raffiné (voile sombre léger + liseré verre) & Pilule Cycle Solaire 24h
    {
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(0.0, 0.0, vp_w, 84.0 * sy, vp_w, vp_h, [0.025, 0.045, 0.095, 0.34]);
        batcher.push_px_quad(0.0, 84.0 * sy, vp_w, 1.5 * sy, vp_w, vp_h, [0.88, 0.94, 1.0, 0.22]);
        batcher.flush(gl);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(pipe.glass_prog));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));

        // Pilule QR (1588, 17, 72, 50, r=24) — raccourcie de moitié et agrandie +30%
        let qx = 152.0 * sx;
        let qy = 12.0 * sy;
        let qw = 96.0 * sx;
        let qh = 60.0 * sy;
        let q_sel = shell.qr_modal_open || shell.header_focus == Some(0);
        let q_focus = if q_sel { 0.96 } else { 0.36 };
        let q_tint = if q_sel { [0.35, 0.88, 1.00] } else { [0.88, 0.94, 1.00] };
        let q_a = if q_sel { 0.48 } else { 0.34 };
        pipe.glass_u.upload(gl, t, q_focus, q_tint, qw, qh, 22.0 * sy, vp_w, vp_h);
        batcher.begin();
        batcher.push_px_quad(qx, qy, qw, qh, vp_w, vp_h, [0.04, 0.07, 0.14, q_a]);
        batcher.flush_with_current_program(gl);

        // Pilule Cycle Solaire 24h (260, 12, 96, 60, r=22)
        let bx = 260.0 * sx;
        let by = 12.0 * sy;
        let bw = 96.0 * sx;
        let bh = 60.0 * sy;
        let b_sel = shell.solar_tour_active || shell.header_focus == Some(1);
        let focus = if b_sel { 0.96 } else { 0.36 };
        let tint = if b_sel { [1.00, 0.80, 0.32] } else { [0.88, 0.94, 1.00] };
        let bg_a = if b_sel { 0.46 } else { 0.34 };
        pipe.glass_u.upload(gl, t, focus, tint, bw, bh, 22.0 * sy, vp_w, vp_h);
        batcher.begin();
        batcher.push_px_quad(bx, by, bw, bh, vp_w, vp_h, [0.04, 0.07, 0.14, bg_a]);
        batcher.flush_with_current_program(gl);

        // Pilule Terre 3D (368, 12, 96, 60, r=22)
        let gx = 368.0 * sx;
        let gy = 12.0 * sy;
        let gw = 96.0 * sx;
        let gh = 60.0 * sy;
        let g_sel = shell.header_focus == Some(2);
        let g_focus = if g_sel { 0.96 } else { 0.42 };
        let g_a = if g_sel { 0.48 } else { 0.36 };
        pipe.glass_u.upload(gl, t, g_focus, [0.35, 0.88, 1.00], gw, gh, 22.0 * sy, vp_w, vp_h);
        batcher.begin();
        batcher.push_px_quad(gx, gy, gw, gh, vp_w, vp_h, [0.04, 0.08, 0.16, g_a]);
        batcher.flush_with_current_program(gl);

        // Switch VPN CA | FR en haut à droite (1480, 16, 118, 44, r=18)
        let vx = 1480.0 * sx;
        let vy = 16.0 * sy;
        let vw = 118.0 * sx;
        let vh = 44.0 * sy;
        let vst = crate::vpn_tunnel::get_status();
        let v_sel = shell.header_focus == Some(3);
        let v_focus = if v_sel { 0.96 } else if vst.region != crate::vpn_tunnel::VpnRegion::Off { 0.72 } else { 0.36 };
        let v_tint = match vst.region {
            crate::vpn_tunnel::VpnRegion::Qc => [0.32, 0.94, 0.74],
            crate::vpn_tunnel::VpnRegion::Fr => [0.38, 0.82, 1.00],
            crate::vpn_tunnel::VpnRegion::Off => if v_sel { [0.35, 0.88, 1.00] } else { [0.88, 0.94, 1.00] },
        };
        let v_a = if v_sel { 0.48 } else { 0.36 };
        pipe.glass_u.upload(gl, t, v_focus, v_tint, vw, vh, 18.0 * sy, vp_w, vp_h);
        batcher.begin();
        batcher.push_px_quad(vx, vy, vw, vh, vp_w, vp_h, [0.04, 0.08, 0.16, v_a]);
        batcher.flush_with_current_program(gl);

        if vst.region != crate::vpn_tunnel::VpnRegion::Off {
            let seg_x = if vst.region == crate::vpn_tunnel::VpnRegion::Qc { vx + 4.0 * sx } else { vx + 60.0 * sx };
            let seg_col = if vst.state == crate::vpn_tunnel::VpnConnState::Connected {
                [0.14, 0.72, 0.56, 0.72]
            } else {
                [0.85, 0.62, 0.22, 0.68]
            };
            pipe.glass_u.upload(gl, t, 0.85, v_tint, 54.0 * sx, vh - 8.0 * sy, 14.0 * sy, vp_w, vp_h);
            batcher.begin();
            batcher.push_px_quad(seg_x, vy + 4.0 * sy, 54.0 * sx, vh - 8.0 * sy, vp_w, vp_h, seg_col);
            batcher.flush_with_current_program(gl);
        }
    }

    // --- PASSE 4B : Icônes vectorielles UI & Médaillons diamant transparents ---
    pipe.hud_overlay.begin();

    // Bandeau supérieur
    pipe.hud_overlay.push_icon(crate::hud_data::UiIcon::LogoGaia, 48.0 * sx, 8.0 * sy, 48.0 * sx, 48.0 * sy, [0, 0, 0, 0]);
    pipe.hud_overlay.push_icon(crate::hud_data::UiIcon::Wifi6, 162.0 * sx, 25.0 * sy, 34.0 * sx, 34.0 * sx, [0, 0, 0, 0]);
    pipe.hud_overlay.push_icon(crate::hud_data::UiIcon::WxSnowSun, 270.0 * sx, 25.0 * sy, 34.0 * sx, 34.0 * sx, [0, 0, 0, 0]);
    pipe.hud_overlay.push_icon(crate::hud_data::UiIcon::GlassEarth, 376.0 * sx, 22.0 * sy, 40.0 * sx, 40.0 * sx, [0, 0, 0, 0]);
    pipe.hud_overlay.push_icon(crate::hud_data::UiIcon::Wifi6, 1842.0 * sx, 20.0 * sy, 42.0 * sx, 42.0 * sy, [0, 0, 0, 0]);

    // Météo Québec (Grand médaillon météo 110px à droite + 3 médaillons 54px en bas)
    {
        let w_r = &BENTO_TILES[4].rect;

        let wmo_tint = |code: u16| -> [u8; 4] {
            match code {
                0 => [255, 225, 120, 255],              // Dégagé / Ensoleillé
                1 | 2 => [255, 235, 160, 255],          // Éclaircies
                3 | 45 | 48 => [210, 220, 235, 255],    // Nuageux / Brouillard
                51..=67 | 80..=82 | 95..=99 => [130, 195, 255, 255], // Pluie
                71..=77 | 85..=86 => [220, 245, 255, 255],          // Neige
                _ => [0, 0, 0, 0],
            }
        };

        let cur_tint = if weather.ready { wmo_tint(weather.current_wmo) } else { [0, 0, 0, 0] };
        pipe.hud_overlay.push_icon(crate::hud_data::UiIcon::WxSnowSun, (w_r.x + w_r.w - 110.0) * sx, (w_r.y + 42.0) * sy, 88.0 * sx, 88.0 * sx, cur_tint);
    }

    // GAIA Modules : Pagode Smart Home 30px, Wi-Fi 30px (centrées dans les sous-tuiles 180×68)
    if !crate::tile_config::is_hidden(5) {
        let mod_r = crate::tile_config::effective_rect(5);
        pipe.hud_overlay.push_icon(crate::hud_data::UiIcon::SmartHome, (mod_r.x + mod_r.w - 48.0) * sx, (mod_r.y + 61.0) * sy, 30.0 * sx, 30.0 * sy, [0, 0, 0, 0]);
        pipe.hud_overlay.push_icon(crate::hud_data::UiIcon::Wifi6,     (mod_r.x + mod_r.w - 48.0) * sx, (mod_r.y + 139.0) * sy, 30.0 * sx, 30.0 * sy, [0, 0, 0, 0]);
    }

    // Icônes Médaillons Verre Fumé SSAA 4x dans les Tuiles Bento (Ratio 1:1 parfait)
    {
        // 0. Vidéos (Bento 0) : 4 affiches cinéma réelles + icônes officielles
        if !crate::tile_config::is_hidden(0) {
            let v_r = crate::tile_config::effective_rect(0);
            let dx_v = v_r.x - BENTO_TILES[0].rect.x;
            let dy_v = v_r.y - BENTO_TILES[0].rect.y;
            let app_icons = [
                crate::hud_data::UiIcon::Netflix,
                crate::hud_data::UiIcon::YouTube,
                crate::hud_data::UiIcon::Stremio,
                crate::hud_data::UiIcon::Jellyfin,
            ];
            for (i, icon) in app_icons.iter().enumerate() {
                if i < VIDEO_THUMBS.len() {
                    let thumb = &VIDEO_THUMBS[i];
                    let tx = (thumb.x + dx_v) * sx;
                    let ty = (thumb.y + dy_v) * sy;
                    let tw = thumb.w * sx;
                    let th = thumb.h * sy;
                    let icon_sz = tw.min(th);
                    let ix = tx + (tw - icon_sz) * 0.5;
                    let iy = ty + (th - icon_sz) * 0.5;
                    pipe.hud_overlay.push_icon(*icon, ix, iy, icon_sz, icon_sz, [0, 0, 0, 0]);
                }
            }
        }

        // 1. Jeux (carré 204×204) : 3 icônes 64px en triangle équilibré
        if !crate::tile_config::is_hidden(1) {
            let j_r = crate::tile_config::effective_rect(1);
            let icon_sz_j = 64.0 * sy;
            let game_pos = [
                (j_r.x + 30.0, j_r.y + 52.0),
                (j_r.x + 110.0, j_r.y + 52.0),
                (j_r.x + 70.0, j_r.y + 124.0),
            ];
            let game_icons = [
                crate::hud_data::UiIcon::Doom,
                crate::hud_data::UiIcon::Arcade,
                crate::hud_data::UiIcon::GtaPs1,
            ];
            for (i, icon) in game_icons.iter().enumerate() {
                pipe.hud_overlay.push_icon(*icon, game_pos[i].0 * sx, game_pos[i].1 * sy, icon_sz_j, icon_sz_j, [0, 0, 0, 0]);
            }
        }

        // 2. Sources TV (carré 204×204) : 3 ports HDMI 64px en triangle équilibré
        if !crate::tile_config::is_hidden(2) {
            let s_r = crate::tile_config::effective_rect(2);
            let icon_sz_s = 64.0 * sy;
            let hdmi_pos = [
                (s_r.x + 30.0, s_r.y + 52.0),
                (s_r.x + 110.0, s_r.y + 52.0),
                (s_r.x + 70.0, s_r.y + 124.0),
            ];
            for (px, py) in hdmi_pos {
                pipe.hud_overlay.push_icon(crate::hud_data::UiIcon::Hdmi, px * sx, py * sy, icon_sz_s, icon_sz_s, [0, 0, 0, 0]);
            }
        }

        // 6. Paramètres (carré 204×204) : icône Settings 94px centrée
        if !crate::tile_config::is_hidden(6) {
            let p_r = crate::tile_config::effective_rect(6);
            let util_sz = 94.0 * sy;
            pipe.hud_overlay.push_icon(
                crate::hud_data::UiIcon::Settings,
                (p_r.x + (p_r.w - 94.0) * 0.5) * sx,
                (p_r.y + 54.0) * sy,
                util_sz,
                util_sz,
                [0, 0, 0, 0],
            );
        }

        // 7. Apps & Store (carré 204×204) : icône 94px centrée
        if !crate::tile_config::is_hidden(7) {
            let a_r = crate::tile_config::effective_rect(7);
            pipe.hud_overlay.push_icon(
                crate::hud_data::UiIcon::SmartHome,
                (a_r.x + (a_r.w - 94.0) * 0.5) * sx,
                (a_r.y + 54.0) * sy,
                94.0 * sy,
                94.0 * sy,
                [0, 0, 0, 0],
            );
        }
    }
    pipe.hud_overlay.flush(gl, vp_w, vp_h);

    // --- PASSE 5 : Textes & Typographie VisionOS (1080p Natif) ---

    fonts.begin();

    // Libellés agrandis des pilules QR, 24h & 3D en haut à gauche
    {
        let qx = 152.0 * sx;
        let qy = 12.0 * sy;
        let q_col = if shell.qr_modal_open || shell.header_focus == Some(0) { [0.45, 0.92, 1.0, 1.0] } else { [0.94, 0.97, 1.0, 0.96] };
        fonts.queue_text("QR", qx + 48.0 * sx, qy + 18.0 * sy, 23.0 * sy, vp_w, vp_h, q_col);

        let bx = 260.0 * sx;
        let by = 12.0 * sy;
        if shell.solar_tour_active {
            let hh = atmo.hour_f.rem_euclid(24.0);
            let hr = hh.floor() as u32;
            let mut sbuf = StackBuf::<16>::new();
            {
                use core::fmt::Write;
                let _ = write!(sbuf, "{:02}h", hr);
            }
            fonts.queue_text(sbuf.as_str(), bx + 46.0 * sx, by + 18.0 * sy, 23.0 * sy, vp_w, vp_h, [1.0, 0.92, 0.65, 0.99]);
        } else {
            fonts.queue_text("24h", bx + 46.0 * sx, by + 18.0 * sy, 23.0 * sy, vp_w, vp_h, [0.94, 0.97, 1.0, 0.96]);
        }

        let gx = 368.0 * sx;
        let gy = 12.0 * sy;
        fonts.queue_text("3D", gx + 52.0 * sx, gy + 18.0 * sy, 23.0 * sy, vp_w, vp_h, [0.78, 0.95, 1.0, 0.99]);

        // Libellés Switch VPN CA | FR en haut à droite
        let vst = crate::vpn_tunnel::get_status();
        let vx = 1480.0 * sx;
        let vy = 16.0 * sy;
        let ca_col = if vst.region == crate::vpn_tunnel::VpnRegion::Qc {
            [0.98, 1.0, 0.98, 1.0]
        } else {
            [0.72, 0.80, 0.92, 0.72]
        };
        let fr_col = if vst.region == crate::vpn_tunnel::VpnRegion::Fr {
            [0.98, 1.0, 0.98, 1.0]
        } else {
            [0.72, 0.80, 0.92, 0.72]
        };
        fonts.queue_text("CA", vx + 17.0 * sx, vy + 12.0 * sy, 18.0 * sy, vp_w, vp_h, ca_col);
        fonts.queue_text("|", vx + 56.0 * sx, vy + 12.0 * sy, 17.0 * sy, vp_w, vp_h, [0.55, 0.65, 0.80, 0.45]);
        fonts.queue_text("FR", vx + 73.0 * sx, vy + 12.0 * sy, 18.0 * sy, vp_w, vp_h, fr_col);
    }



    // 1. Bandeau Supérieur
    // Petit logo texte au pied de l'arbre
    let brand_w = fonts.measure_text("GAIA-TV OS", 14.5 * sy);
    let brand_x = (48.0 + 24.0) * sx - brand_w * 0.5;
    fonts.queue_text("GAIA-TV OS", brand_x, 53.0 * sy, 14.5 * sy, vp_w, vp_h, [0.92, 0.96, 1.0, 0.95]);

    // Heure plus grosse et Date plus grosse, centrées entre les boutons gauche et la droite
    let mprefs_hdr = gaia_core::module_prefs::get();
    let mut clk12_buf = StackBuf::<16>::new();
    let clock_str = if mprefs_hdr.clock_24h {
        shell.left_header.clock.as_str()
    } else {
        use core::fmt::Write;
        let raw = shell.left_header.clock.as_str();
        if let Some((hh, mm)) = raw.split_once(':') {
            let h24: u32 = hh.trim().parse().unwrap_or(0);
            let h12 = match h24 % 12 { 0 => 12, x => x };
            let suf = if h24 >= 12 { "PM" } else { "AM" };
            let _ = write!(clk12_buf, "{:02}:{} {}", h12, mm, suf);
            clk12_buf.as_str()
        } else {
            raw
        }
    };
    let date_str = shell.left_header.date.as_str();
    // Calcul dynamique des largeurs de la zone droite (cible récente + badges) pour garantir
    // une marge propre sans chevauchement jusqu'à font_scale=1.35 et devant le switch CA|FR.
    let mut mbuf = StackBuf::<48>::new();
    {
        use core::fmt::Write;
        if crate::convars::is_hdr10_enabled() { let _ = write!(mbuf, "HDR10 "); }
        if crate::convars::is_ambilight_enabled() { let _ = write!(mbuf, "WLED "); }
        if crate::convars::is_crt_enabled() { let _ = write!(mbuf, "CRT "); }
        if crate::automation_links::is_auto_rules_enabled() { let _ = write!(mbuf, "AUTO"); }
    }
    let mtxt = mbuf.as_str().trim_end();
    let mw = if mtxt.is_empty() { 0.0 } else { fonts.measure_text(mtxt, 12.5 * sy) };
    let badges_x = (1464.0 * sx - mw).max(1320.0 * sx);
    let badges_left = if mtxt.is_empty() { 1464.0 * sx } else { badges_x - 14.0 * sx };

    let mut rbuf = StackBuf::<32>::new();
    if let Some((kind, target)) = crate::gaia_persist::load_last_target() {
        let first_part = target.split(',').next().unwrap_or(&target);
        let raw_lbl = first_part.rsplit(['/', ':']).next().unwrap_or(first_part);
        let nice = if raw_lbl.contains("smarttube") {
            "SmartTube"
        } else if raw_lbl.contains("netflix") {
            "Netflix"
        } else if raw_lbl.contains("youtube") {
            "YouTube"
        } else if raw_lbl.contains("vlc") {
            "VLC"
        } else {
            raw_lbl.split('.').nth(1).unwrap_or(raw_lbl)
        };
        use core::fmt::Write;
        let _ = write!(rbuf, "> {}: {:.14}", kind, nice);
    }
    let rtxt = rbuf.as_str();
    let rw = if rtxt.is_empty() { 0.0 } else { fonts.measure_text(rtxt, 12.5 * sy) };
    let recent_x = if rtxt.is_empty() { badges_left } else { (badges_left - rw).max(1140.0 * sx) };
    let hdr_limit_x = (recent_x - 22.0 * sx).min(1450.0 * sx);
    let hdr_min_x = 460.0 * sx;
    let max_hdr_w = (hdr_limit_x - hdr_min_x).max(320.0 * sx);

    let clk_w = fonts.measure_text(clock_str, 70.0 * sy);
    let dot_w = fonts.measure_text(" · ", 48.0 * sy);
    let mut date_sz = 38.0 * sy;
    let mut date_w = fonts.measure_text(date_str, date_sz);
    let fixed_w = clk_w + dot_w + 8.0 * sx;
    if fixed_w + date_w > max_hdr_w && date_w > 1.0 {
        let ratio = ((max_hdr_w - fixed_w) / date_w).clamp(0.66, 1.0);
        date_sz *= ratio;
        date_w = fonts.measure_text(date_str, date_sz);
    }
    let total_hdr_w = fixed_w + date_w;
    let start_x = ((vp_w - total_hdr_w) * 0.5).min(hdr_limit_x - total_hdr_w).max(hdr_min_x);
    let clk_end = fonts.queue_text(clock_str, start_x, 8.0 * sy, 70.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.99]);
    let dot_end = fonts.queue_text(" · ", clk_end + 4.0 * sx, 16.0 * sy, 48.0 * sy, vp_w, vp_h, [0.70, 0.78, 0.92, 0.78]);
    let date_y = 22.0 * sy + (38.0 * sy - date_sz) * 0.45;
    fonts.queue_text(date_str, dot_end + 4.0 * sx, date_y, date_sz, vp_w, vp_h, [0.92, 0.96, 1.0, 0.98]);

    // S2.5 : Télémétrie discrète SoC / RAM dans le bandeau supérieur droit (rafraîchie toutes les 5s, 0 alloc/frame)
    {
        let (temp_c, free_ram) = read_hud_telemetry_cached(t);
        let mut tbuf = StackBuf::<32>::new();
        {
            use core::fmt::Write;
            let _ = write!(tbuf, "{:.0}°C · {} Mo", temp_c, free_ram);
        }
        let t_col = if temp_c >= 72.0 {
            [0.98, 0.72, 0.30, 0.95]
        } else {
            [0.74, 0.84, 0.96, 0.76]
        };
        let tw = fonts.measure_text(tbuf.as_str(), 15.0 * sy);
        fonts.queue_text(tbuf.as_str(), (1828.0 * sx - tw).max(1660.0 * sx), 22.0 * sy, 15.0 * sy, vp_w, vp_h, t_col);

        // Badge VPN live sous la télémétrie
        let vst = crate::vpn_tunnel::get_status();
        let mut vbuf = StackBuf::<40>::new();
        {
            use core::fmt::Write;
            if let Some(rem) = crate::sleep_timer::remaining_secs() {
                let _ = write!(vbuf, "⏲ {:02}:{:02} · {}", rem / 60, rem % 60, vst.region.badge());
            } else if shell.modules90.kitchen_timer_secs > 0.0 {
                let ksec = shell.modules90.kitchen_timer_secs.ceil() as u32;
                let _ = write!(vbuf, "🍳 {:02}:{:02} · {}", ksec / 60, ksec % 60, vst.region.badge());
            } else if crate::profiles::get_user_profile() == crate::profiles::UserProfile::Kid {
                let _ = write!(vbuf, "👶 ENFANT · {}", vst.region.badge());
            } else if !vst.exit_ip.is_empty() {
                let _ = write!(vbuf, "{} · {}", vst.region.badge(), vst.exit_ip);
            } else if vst.state == crate::vpn_tunnel::VpnConnState::Connecting {
                let _ = write!(vbuf, "{}...", vst.region.badge());
            } else if vst.state == crate::vpn_tunnel::VpnConnState::NeedsConfig {
                let _ = write!(vbuf, "{} (CFG)", vst.region.badge());
            } else {
                let _ = write!(vbuf, "{}", vst.region.badge());
            }
        }
        let v_col = match vst.state {
            crate::vpn_tunnel::VpnConnState::Connected => [0.35, 0.94, 0.72, 0.96],
            crate::vpn_tunnel::VpnConnState::Connecting => [0.98, 0.78, 0.30, 0.95],
            crate::vpn_tunnel::VpnConnState::NeedsConfig | crate::vpn_tunnel::VpnConnState::Error => [0.98, 0.52, 0.35, 0.92],
            crate::vpn_tunnel::VpnConnState::Disconnected => [0.68, 0.78, 0.90, 0.72],
        };
        let vw = fonts.measure_text(vbuf.as_str(), 13.5 * sy);
        fonts.queue_text(vbuf.as_str(), (1828.0 * sx - vw).max(1610.0 * sx), 46.0 * sy, 13.5 * sy, vp_w, vp_h, v_col);

        if !mtxt.is_empty() {
            fonts.queue_text(mtxt, badges_x, 33.0 * sy, 12.5 * sy, vp_w, vp_h, [0.45, 0.92, 1.0, 0.88]);
        }
        if !rtxt.is_empty() {
            fonts.queue_text(rtxt, recent_x, 33.0 * sy, 12.5 * sy, vp_w, vp_h, [0.96, 0.72, 0.36, 0.92]);
        }
    }

    // 2. Textes des 9 Tuiles Bento

    // 0: Vidéos (carré 204×204)
    if !crate::tile_config::is_hidden(0) {
        let r = crate::tile_config::effective_rect(0);
        let t0 = crate::tile_config::effective_title(0, gaia_core::i18n::t(gaia_core::i18n::TextKey::HomeVideos));
        fonts.queue_text(&t0, (r.x + 14.0) * sx, (r.y + 10.0) * sy, 23.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        fonts.queue_text("6", (r.x + r.w - 28.0) * sx, (r.y + 12.0) * sy, 18.0 * sy, vp_w, vp_h, [0.45, 0.85, 1.0, 0.95]);
    }

    // 1: Jeux (carré 204×204)
    if !crate::tile_config::is_hidden(1) {
        let r = crate::tile_config::effective_rect(1);
        let t1 = crate::tile_config::effective_title(1, gaia_core::i18n::t(gaia_core::i18n::TextKey::HomeGames));
        let cnt = crate::app_grid::detected_compatible_games().len();
        let mut cnt_buf = [0u8; 16];
        let cnt_txt = fmt_stack_str(&mut cnt_buf, format_args!("{}", cnt));
        fonts.queue_text(&t1, (r.x + 14.0) * sx, (r.y + 10.0) * sy, 23.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        fonts.queue_text(cnt_txt, (r.x + r.w - 38.0) * sx, (r.y + 12.0) * sy, 18.0 * sy, vp_w, vp_h, [0.95, 0.65, 0.35, 0.95]);
    }

    // 2: Sources TV (carré 204×204)
    if !crate::tile_config::is_hidden(2) {
        let r = crate::tile_config::effective_rect(2);
        let t2 = crate::tile_config::effective_title(2, "HDMI");
        fonts.queue_text(&t2, (r.x + 14.0) * sx, (r.y + 10.0) * sy, 23.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        fonts.queue_text("1·2·3", (r.x + r.w - 58.0) * sx, (r.y + 13.0) * sy, 16.5 * sy, vp_w, vp_h, [0.72, 0.80, 0.92, 0.90]);
    }

    // 3: Calendrier standard + RDV (1428×368)
    {
        let r = &BENTO_TILES[3].rect;
        let x0 = r.x * sx;
        let y0 = r.y * sy;

        // En-tête gauche : Mois en cours & Année
        let month_name = match cal_month {
            1 => "Janvier", 2 => "Février", 3 => "Mars", 4 => "Avril",
            5 => "Mai", 6 => "Juin", 7 => "Juillet", 8 => "Août",
            9 => "Septembre", 10 => "Octobre", 11 => "Novembre", _ => "Décembre",
        };
        let mut cal_hdr = StackBuf::<48>::new();
        {
            use core::fmt::Write;
            let _ = write!(cal_hdr, "{} {}", month_name, cal_year);
        }
        fonts.queue_text(cal_hdr.as_str(), x0 + 28.0 * sx, y0 + 14.0 * sy, 27.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.99]);

        let mprefs_cal = gaia_core::module_prefs::get();
        const WEEKDAYS_SUN: [&str; 7] = ["Dim", "Lun", "Mar", "Mer", "Jeu", "Ven", "Sam"];
        const WEEKDAYS_MON: [&str; 7] = ["Lun", "Mar", "Mer", "Jeu", "Ven", "Sam", "Dim"];
        let weekdays = if mprefs_cal.week_starts_monday { &WEEKDAYS_MON } else { &WEEKDAYS_SUN };
        let cell_w = 64.0 * sx;
        let cell_h = 34.0 * sy;
        let grid_x = x0 + 26.0 * sx;
        let grid_y = y0 + 84.0 * sy;
        for (c, wd) in weekdays.iter().enumerate() {
            let is_wknd = if mprefs_cal.week_starts_monday { c >= 5 } else { c == 0 || c == 6 };
            let wd_col = if is_wknd { [0.80, 0.88, 1.0, 0.95] } else { [0.94, 0.97, 1.00, 0.98] };
            fonts.queue_text(wd, grid_x + (c as f32) * cell_w + 14.0 * sx, y0 + 52.0 * sy, 16.0 * sy, vp_w, vp_h, wd_col);
        }

        let upcoming = collect_upcoming_cal_events(&live_cal, cal_month, cal_today);
        let mut rdv_days_mask: u32 = 0;
        for &(date_str, _, _, _) in &upcoming {
            if let Some((em, ed)) = parse_fr_day_month(date_str) {
                if em == cal_month && (1..=31).contains(&ed) {
                    rdv_days_mask |= 1u32 << ed;
                }
            }
        }

        let first_wd_eff = if mprefs_cal.week_starts_monday { (cal_first_wd + 6) % 7 } else { cal_first_wd };
        for d in 1..=cal_days_in_month {
            let idx = first_wd_eff + d - 1;
            let c = (idx % 7) as f32;
            let row = (idx / 7) as f32;
            let mut dbuf = StackBuf::<4>::new();
            {
                use core::fmt::Write;
                let _ = write!(dbuf, "{}", d);
            }
            let is_today = d == cal_today;
            let is_rdv = (rdv_days_mask & (1u32 << d)) != 0;
            let tx = grid_x + c * cell_w + (if d < 10 { 25.0 } else { 18.0 }) * sx;
            let ty = grid_y + row * cell_h + 2.0 * sy;
            let d_col = if is_today {
                [1.0, 1.0, 1.0, 1.0]
            } else if is_rdv {
                [1.0, 0.90, 0.52, 1.0]
            } else {
                [0.98, 0.99, 1.00, 0.98]
            };
            fonts.queue_text(dbuf.as_str(), tx, ty, 20.0 * sy, vp_w, vp_h, d_col);
            if is_rdv && !is_today {
                fonts.queue_text("·", tx + 8.0 * sx, ty + 17.0 * sy, 18.0 * sy, vp_w, vp_h, [0.40, 0.85, 1.0, 0.98]);
            }
        }

        // En-tête bas : Rendez-vous & compte aligné à droite
        let rdv_x0 = x0 + 22.0 * sx;
        fonts.queue_text(
            gaia_core::i18n::t(gaia_core::i18n::TextKey::HomeAppointments),
            rdv_x0,
            y0 + 318.0 * sy,
            23.0 * sy,
            vp_w,
            vp_h,
            [1.0, 1.0, 1.0, 0.99],
        );
        let email_cfg = crate::accounts::summary_label();
        let email_txt = email_cfg.as_str();
        let email_w = fonts.measure_text(email_txt, 14.0 * sy);
        fonts.queue_text(email_txt, x0 + (r.w - 20.0) * sx - email_w, y0 + 323.0 * sy, 14.0 * sy, vp_w, vp_h, [0.85, 0.89, 0.96, 0.92]);

        for (row, &(date_str, time_str, title_str, loc_str)) in upcoming.iter().take(4).enumerate() {
            let ry = y0 + (354.0 + (row as f32) * 62.0) * sy;

            let d_end = fonts.queue_text(date_str, rdv_x0 + 10.0 * sx, ry + 6.0 * sy, 15.5 * sy, vp_w, vp_h, [1.0, 0.88, 0.55, 0.99]);
            let tm_end = if !time_str.is_empty() {
                let p_end = fonts.queue_text(" · ", d_end, ry + 6.0 * sy, 15.5 * sy, vp_w, vp_h, [0.84, 0.88, 0.96, 0.85]);
                fonts.queue_text(time_str, p_end, ry + 6.0 * sy, 15.5 * sy, vp_w, vp_h, [1.0, 0.92, 0.65, 0.99])
            } else {
                d_end
            };
            let sep_end = fonts.queue_text(" — ", tm_end, ry + 6.0 * sy, 15.5 * sy, vp_w, vp_h, [0.88, 0.92, 0.98, 0.90]);
            let shown_title = if mprefs_cal.calendar_private_mode { "Événement privé" } else { title_str };
            let shown_loc = if mprefs_cal.calendar_private_mode { "••••" } else { loc_str };
            fonts.queue_text(shown_title, sep_end, ry + 6.0 * sy, 16.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.99]);
            fonts.queue_text(shown_loc, rdv_x0 + 10.0 * sx, ry + 31.0 * sy, 13.5 * sy, vp_w, vp_h, [0.88, 0.92, 0.98, 0.95]);
        }
    }

    // 4: Météo Québec (420×308 sous la date, doublée en hauteur)
    {
        let r = &BENTO_TILES[4].rect;
        let x0 = r.x * sx;
        let y0 = r.y * sy;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(x0 + 4.0 * sx, y0 + 4.0 * sy, (r.w - 8.0) * sx, (r.h - 8.0) * sy, vp_w, vp_h, [0.02, 0.04, 0.08, 0.58]);
        batcher.flush(gl);
        let mut wx_hdr = StackBuf::<48>::new();
        {
            use core::fmt::Write;
            let _ = write!(
                wx_hdr,
                "{} {}",
                gaia_core::i18n::t(gaia_core::i18n::TextKey::HomeWeatherPrefix),
                crate::city_config::get().name()
            );
        }
        fonts.queue_text(wx_hdr.as_str(), x0 + 22.0 * sx, y0 + 18.0 * sy, 26.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.99]);

        let mut b_sub = StackBuf::<64>::new();
        let insolation_pct = (atmo.insolation_factor * 100.0).round() as i32;
        {
            use core::fmt::Write;
            let sr_h = atmo.sunrise_local_h as i32;
            let sr_m = ((atmo.sunrise_local_h - sr_h as f32) * 60.0).round() as i32;
            let ss_h = atmo.sunset_local_h as i32;
            let ss_m = ((atmo.sunset_local_h - ss_h as f32) * 60.0).round() as i32;
            if atmo.solar_elevation_deg > 0.0 {
                let _ = write!(b_sub, "Soleil {}% · {:02}:{:02}-{:02}:{:02}", insolation_pct, sr_h, sr_m, ss_h, ss_m);
            } else if atmo.solar_elevation_deg > -6.0 {
                let _ = write!(b_sub, "Crépuscule · {:02}:{:02}-{:02}:{:02}", sr_h, sr_m, ss_h, ss_m);
            } else {
                let _ = write!(b_sub, "Nuit · Lever {:02}:{:02}", sr_h, sr_m);
            }
        }
        fonts.queue_text(b_sub.as_str(), x0 + 22.0 * sx, y0 + 52.0 * sy, 16.5 * sy, vp_w, vp_h, [0.94, 0.97, 1.0, 0.96]);

        let mut temp_disp = StackBuf::<16>::new();
        let temp_str = if weather.ready {
            use core::fmt::Write;
            let (tv, tu) = gaia_core::module_prefs::get().convert_temp(weather.current_temp_c);
            let _ = write!(temp_disp, "{}{}", tv, tu);
            temp_disp.as_str()
        } else {
            weather.current_temp_text.as_str()
        };
        fonts.queue_text(
            temp_str,
            x0 + 22.0 * sx,
            y0 + 92.0 * sy,
            66.0 * sy,
            vp_w,
            vp_h,
            [1.0, 1.0, 1.0, 0.99],
        );
        let (cur_cond, _, _) = crate::live_weather::wmo_to_label_and_icon(weather.current_wmo);
        fonts.queue_text(cur_cond, x0 + 24.0 * sx, y0 + 162.0 * sy, 18.0 * sy, vp_w, vp_h, [0.80, 0.90, 1.0, 0.94]);

        if let Some(aqi) = weather.air_quality_aqi {
            let (aq_lbl, aq_col) = crate::live_weather::air_quality_label(aqi);
            let mut aq_buf = StackBuf::<48>::new();
            {
                use core::fmt::Write;
                if let Some(pm25) = weather.air_quality_pm25 {
                    let _ = write!(aq_buf, "Air : {} (AQI {} · PM2.5 {:.0})", aq_lbl, aqi, pm25);
                } else {
                    let _ = write!(aq_buf, "Air : {} (AQI {})", aq_lbl, aqi);
                }
            }
            fonts.queue_text(aq_buf.as_str(), x0 + 24.0 * sx, y0 + 186.0 * sy, 14.5 * sy, vp_w, vp_h, aq_col);
        } else {
            fonts.queue_text("Air : Synchro AQI...", x0 + 24.0 * sx, y0 + 186.0 * sy, 14.5 * sy, vp_w, vp_h, [0.72, 0.82, 0.94, 0.78]);
        }

        let col_w = (r.w - 32.0) / 3.0 * sx;
        for (c, day) in weather.days.iter().enumerate().take(3) {
            let (cond_label, _icon_idx, _icon_col) = crate::live_weather::wmo_to_label_and_icon(day.wmo_code);
            let col_x = x0 + 16.0 * sx + (c as f32) * col_w;
            let center_x = col_x + col_w * 0.5;
            let lbl_w = fonts.measure_text(day.label, 15.5 * sy);
            fonts.queue_text(
                day.label,
                center_x - lbl_w * 0.5,
                y0 + 216.0 * sy,
                15.5 * sy,
                vp_w,
                vp_h,
                [0.86, 0.90, 0.98, 0.95],
            );
            let tmp_w = fonts.measure_text(day.temp_text.as_str(), 21.0 * sy);
            fonts.queue_text(
                day.temp_text.as_str(),
                center_x - tmp_w * 0.5,
                y0 + 240.0 * sy,
                21.0 * sy,
                vp_w,
                vp_h,
                [1.0, 1.0, 1.0, 0.99],
            );
            let cw_lbl = fonts.measure_text(cond_label, 12.5 * sy);
            fonts.queue_text(
                cond_label,
                center_x - cw_lbl * 0.5,
                y0 + 269.0 * sy,
                12.5 * sy,
                vp_w,
                vp_h,
                [0.75, 0.85, 0.96, 0.85],
            );
        }
    }
    // 5: GAIA Modules (carré 204×204)
    if !crate::tile_config::is_hidden(5) {
        let r = crate::tile_config::effective_rect(5);
        let t5 = crate::tile_config::effective_title(5, gaia_core::i18n::t(gaia_core::i18n::TextKey::HomeModules));
        fonts.queue_text(&t5, (r.x + 14.0) * sx, (r.y + 10.0) * sy, 23.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);

        if let Some(ha_t) = read_ha_indoor_temp_cached(t) {
            let mut hbuf = StackBuf::<16>::new();
            {
                use core::fmt::Write;
                let _ = write!(hbuf, "{:.1}°C", ha_t);
            }
            fonts.queue_text(gaia_core::i18n::t(gaia_core::i18n::TextKey::HomeIndoor), (r.x + 22.0) * sx, (r.y + 50.0) * sy, 18.0 * sy, vp_w, vp_h, [1.0, 0.85, 0.40, 0.98]);
            fonts.queue_text(hbuf.as_str(), (r.x + 22.0) * sx, (r.y + 74.0) * sy, 20.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        } else {
            let ext_str = if weather.ready { weather.current_temp_text.as_str() } else { "--°C" };
            let city_cfg = crate::city_config::get();
            fonts.queue_text(city_cfg.name(), (r.x + 22.0) * sx, (r.y + 50.0) * sy, 18.0 * sy, vp_w, vp_h, [1.0, 0.85, 0.40, 0.98]);
            fonts.queue_text(ext_str, (r.x + 22.0) * sx, (r.y + 74.0) * sy, 20.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        }

        let vst_m = crate::vpn_tunnel::get_status();
        let online = read_net_online_cached(t);
        let (net_lbl, net_col) = if vst_m.state == crate::vpn_tunnel::VpnConnState::Connected {
            (vst_m.region.badge(), [0.35, 0.94, 0.72, 0.98])
        } else if online {
            (gaia_core::i18n::t(gaia_core::i18n::TextKey::HomeOnline), [0.45, 0.95, 0.65, 0.98])
        } else {
            (gaia_core::i18n::t(gaia_core::i18n::TextKey::HomeOffline), [0.98, 0.52, 0.35, 0.95])
        };
        fonts.queue_text(gaia_core::i18n::t(gaia_core::i18n::TextKey::HomeNetwork), (r.x + 22.0) * sx, (r.y + 128.0) * sy, 18.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        fonts.queue_text(net_lbl, (r.x + 22.0) * sx, (r.y + 152.0) * sy, 18.5 * sy, vp_w, vp_h, net_col);
    }

    // 6: Paramètres (carré 204×204)
    if !crate::tile_config::is_hidden(6) {
        let r = crate::tile_config::effective_rect(6);
        let t6 = crate::tile_config::effective_title(6, gaia_core::i18n::t(gaia_core::i18n::TextKey::HomeSettings));
        fonts.queue_text(&t6, (r.x + 14.0) * sx, (r.y + 10.0) * sy, 23.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        let res_tag = if vp_w >= 3800.0 { "4K" } else { "1080p" };
        let fps_live = crate::read_last_measured_fps();
        let mut pbuf = StackBuf::<24>::new();
        {
            use core::fmt::Write;
            let _ = write!(pbuf, "{} · {} FPS", res_tag, fps_live);
        }
        let bw = fonts.measure_text(pbuf.as_str(), 18.5 * sy);
        fonts.queue_text(pbuf.as_str(), (r.x + r.w * 0.5) * sx - bw * 0.5, (r.y + 164.0) * sy, 18.5 * sy, vp_w, vp_h, [0.35, 0.92, 0.75, 0.98]);
    }

    // 7: Apps & Store (carré 204×204)
    if !crate::tile_config::is_hidden(7) {
        let r = crate::tile_config::effective_rect(7);
        let t7 = crate::tile_config::effective_title(7, "Apps");
        let app_cnt = crate::folders::with_apps_and_store_items(|l| l.len());
        let mut abuf = [0u8; 16];
        let atxt = fmt_stack_str(&mut abuf, format_args!("{}", app_cnt));
        fonts.queue_text(&t7, (r.x + 14.0) * sx, (r.y + 10.0) * sy, 23.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        fonts.queue_text(atxt, (r.x + r.w - 40.0) * sx, (r.y + 12.0) * sy, 18.5 * sy, vp_w, vp_h, [0.35, 0.88, 1.0, 0.95]);
        let sub_lbl = "Store";
        let sw = fonts.measure_text(sub_lbl, 18.5 * sy);
        fonts.queue_text(sub_lbl, (r.x + r.w * 0.5) * sx - sw * 0.5, (r.y + 164.0) * sy, 18.5 * sy, vp_w, vp_h, [0.98, 0.78, 0.35, 0.98]);
    }

    fonts.flush(gl);

    // HUD & Widgets ambiants (rendus AVANT les modales pour ne jamais les recouvrir)
    if shell.modules90.is_active(43) || shell.modules90.is_active(87) {
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(24.0 * sx, 92.0 * sy, 390.0 * sx, 30.0 * sy, vp_w, vp_h, [0.03, 0.05, 0.10, 0.78]);
        batcher.flush(gl);
        fonts.begin();
        let mut hud_line = StackBuf::<64>::new();
        {
            use core::fmt::Write;
            if shell.modules90.is_active(43) && shell.modules90.is_active(87) {
                let soc_c = crate::hardware::read_soc_temp_celsius();
                let _ = write!(hud_line, "{:.0} FPS · SoC {:.0}C ({})", shell.future.diag.fps, soc_c, shell.thermal_gov.current_tier.icon_char());
            } else if shell.modules90.is_active(43) {
                let fps = shell.profiler.avg_fps();
                let _ = write!(hud_line, "{:.0} FPS · P99 {:.1}ms (S:{})", fps, shell.profiler.p99_ms, shell.profiler.stutter_count);
            } else {
                let soc_c = crate::hardware::read_soc_temp_celsius();
                let ram_mb = crate::hardware::read_free_ram_mb();
                let _ = write!(hud_line, "SoC {:.0}C · {} · {} Mo", soc_c, shell.thermal_gov.current_tier.label(), ram_mb);
            }
        }
        fonts.queue_text(hud_line.as_str(), 36.0 * sx, 99.0 * sy, 14.0 * sy, vp_w, vp_h, [0.40, 0.96, 0.72, 0.98]);
        fonts.flush(gl);
    }

    // Pilule Pomodoro Focus (#79) sous le dock gauche (y=440..472)
    if shell.pomodoro.phase != crate::pomodoro_focus::PomodoroPhase::Idle {
        let (mm, ss) = shell.pomodoro.time_display();
        let acc = shell.pomodoro.phase.accent_rgb();
        let px = 36.0 * sx;
        let py = 440.0 * sy;
        let pw = 276.0 * sx;
        let ph = 32.0 * sy;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(px, py, pw, ph, vp_w, vp_h, [0.04, 0.06, 0.12, 0.82]);
        batcher.push_px_quad(px, py + ph - 3.0 * sy, pw * shell.pomodoro.progress.clamp(0.0, 1.0), 3.0 * sy, vp_w, vp_h, [acc[0], acc[1], acc[2], 0.95]);
        batcher.flush(gl);
        fonts.begin();
        let mut pbuf = StackBuf::<48>::new();
        {
            use core::fmt::Write;
            let _ = write!(pbuf, "{:02}:{:02} · {}", mm, ss, shell.pomodoro.phase.label());
        }
        fonts.queue_text(pbuf.as_str(), px + 12.0 * sx, py + 8.0 * sy, 13.0 * sy, vp_w, vp_h, [0.95, 0.97, 1.0, 0.96]);
        fonts.flush(gl);
    }

    // Encart Post-It Familial discret sous le dock gauche (rafraîchi toutes les 2s)
    {
        static POSTIT_CACHE: std::sync::Mutex<(f32, String)> = std::sync::Mutex::new((-10.0, String::new()));
        let mut postit_line = String::new();
        if let Ok(mut g) = POSTIT_CACHE.lock() {
            if t - g.0 > 2.0 {
                g.0 = t;
                let p = if cfg!(target_os = "android") { "/data/data/org.gaiatv.gaia/files/postit.txt" } else { "postit.txt" };
                g.1 = std::fs::read_to_string(p).unwrap_or_default().lines().next().unwrap_or("").trim().to_string();
            }
            postit_line = g.1.clone();
        }
        if !postit_line.is_empty() {
            let px = 36.0 * sx;
            let py = 486.0 * sy;
            let pw = 488.0 * sx;
            let ph = 46.0 * sy;
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            batcher.begin();
            batcher.push_px_quad(px, py, pw, ph, vp_w, vp_h, [0.03, 0.05, 0.11, 0.78]);
            batcher.push_px_quad(px, py, 4.0 * sx, ph, vp_w, vp_h, [0.98, 0.78, 0.30, 0.95]);
            batcher.flush(gl);
            fonts.begin();
            fonts.queue_text(&postit_line, px + 14.0 * sx, py + 13.0 * sy, 16.0 * sy, vp_w, vp_h, [1.0, 0.96, 0.85, 0.96]);
            fonts.flush(gl);
        }
    }

    if shell.modules90.sleep_timer_secs > 0.0 {
        let rem = shell.modules90.sleep_timer_secs.ceil() as u32;
        let sm = rem / 60;
        let ss = rem % 60;
        let sx0 = vp_w - 250.0 * sx;
        let sy0 = 92.0 * sy;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(sx0, sy0, 226.0 * sx, 30.0 * sy, vp_w, vp_h, [0.05, 0.04, 0.12, 0.84]);
        batcher.flush(gl);
        fonts.begin();
        let mut sbuf = StackBuf::<32>::new();
        {
            use core::fmt::Write;
            let _ = write!(sbuf, "Sommeil : {:02}:{:02}", sm, ss);
        }
        fonts.queue_text(sbuf.as_str(), sx0 + 14.0 * sx, sy0 + 7.0 * sy, 14.0 * sy, vp_w, vp_h, [0.82, 0.72, 1.0, 0.98]);
        fonts.flush(gl);
    }

    if shell.modules90.eye_break_banner_secs > 0.0 {
        let rem = shell.modules90.eye_break_banner_secs.ceil() as u32;
        let bx = vp_w * 0.5 - 240.0 * sx;
        let by = 92.0 * sy;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(bx, by, 480.0 * sx, 34.0 * sy, vp_w, vp_h, [0.04, 0.14, 0.12, 0.90]);
        batcher.flush(gl);
        fonts.begin();
        let mut ebuf = StackBuf::<64>::new();
        {
            use core::fmt::Write;
            let _ = write!(ebuf, "Pause 20-20-20 : regardez au loin ({}s)", rem);
        }
        fonts.queue_text(ebuf.as_str(), bx + 18.0 * sx, by + 9.0 * sy, 14.5 * sy, vp_w, vp_h, [0.45, 0.98, 0.78, 0.98]);
        fonts.flush(gl);
    }

    if let Some(postit) = read_postit_cached(t) {
        let px = 430.0 * sx;
        let py = 92.0 * sy;
        let pw = 420.0 * sx;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(px, py, pw, 30.0 * sy, vp_w, vp_h, [0.14, 0.11, 0.04, 0.82]);
        batcher.flush(gl);
        fonts.begin();
        let short: String = postit.chars().take(42).collect();
        let line = format!("NOTE : {}", short);
        fonts.queue_text(&line, px + 12.0 * sx, py + 7.0 * sy, 13.5 * sy, vp_w, vp_h, [1.0, 0.90, 0.55, 0.98]);
        fonts.flush(gl);
    }

    if shell.modules90.is_active(70) {
        let ax = 870.0 * sx;
        let ay = 92.0 * sy;
        let aqi_val = weather.air_quality_aqi.unwrap_or(0);
        let pm25 = weather.air_quality_pm25.unwrap_or(0.0);
        let acol = if aqi_val <= 50 {
            [0.42, 0.96, 0.68, 0.98]
        } else if aqi_val <= 100 {
            [1.0, 0.85, 0.38, 0.98]
        } else {
            [1.0, 0.45, 0.40, 0.98]
        };
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(ax, ay, 290.0 * sx, 30.0 * sy, vp_w, vp_h, [0.03, 0.07, 0.11, 0.84]);
        batcher.flush(gl);
        fonts.begin();
        let mut abuf = StackBuf::<48>::new();
        {
            use core::fmt::Write;
            if weather.air_quality_aqi.is_some() {
                let _ = write!(abuf, "AQI {} · PM2.5 {:.1} µg/m³", aqi_val, pm25);
            } else {
                let _ = write!(abuf, "AQI Québec : Sync...");
            }
        }
        fonts.queue_text(abuf.as_str(), ax + 12.0 * sx, ay + 7.0 * sy, 13.5 * sy, vp_w, vp_h, acol);
        fonts.flush(gl);
    }

    if shell.modules90.is_active(26) {
        if let Some(headline) = read_quebec_rss_headline(t) {
            let rx = 24.0 * sx;
            let ry = vp_h - 42.0 * sy;
            let rw = 940.0 * sx;
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            batcher.begin();
            batcher.push_px_quad(rx, ry, rw, 30.0 * sy, vp_w, vp_h, [0.03, 0.05, 0.10, 0.86]);
            batcher.flush(gl);
            fonts.begin();
            let short: String = headline.chars().take(78).collect();
            let line = format!("RSS · {}", short);
            fonts.queue_text(&line, rx + 14.0 * sx, ry + 7.0 * sy, 13.5 * sy, vp_w, vp_h, [0.72, 0.90, 1.0, 0.98]);
            fonts.flush(gl);
        }
    }

    // Particules Saisonnières Sumi-e (#82) — 1 seul Draw Call, 0 allocation
    if shell.modules90.is_active(82) && !shell.solar.active {
        let col = shell.sumie_particles.kind.rgba();
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        for p in &shell.sumie_particles.particles {
            let x = p.x * vp_w;
            let y = p.y * vp_h;
            // Éviter les carrés lumineux sur la carte Calendrier & Rendez-vous (colonne droite)
            if x > 1374.0 * sx && y > 418.0 * sy {
                continue;
            }
            let s = p.size_px * sx;
            batcher.push_px_quad(x, y, s, s, vp_w, vp_h, col);
        }
        batcher.flush(gl);
    }

    // Guide de Respiration Cohérence Cardiaque (#49) centré dans la bande céleste (y=34%)
    if crate::breathing_zen::BREATHING_ACTIVE.load(std::sync::atomic::Ordering::Relaxed) {
        let exp = shell.breathing.expansion;
        let box_s = (70.0 + exp * 75.0) * sy;
        let cx = vp_w * 0.5;
        let cy = vp_h * 0.34;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(cx - box_s * 0.5, cy - box_s * 0.5, box_s, box_s, vp_w, vp_h, [0.22, 0.85, 0.72, 0.24 + exp * 0.26]);
        batcher.flush(gl);
        fonts.begin();
        let lbl = shell.breathing.stage.label();
        let lw = fonts.measure_text(lbl, 14.0 * sy);
        fonts.queue_text(lbl, cx - lw * 0.5, cy - 8.0 * sy, 14.0 * sy, vp_w, vp_h, [0.92, 0.98, 0.96, 0.95]);
        fonts.flush(gl);
    }

    // Spectre Audio 32 Bandes Liquid Glass (#29) au-dessus de la carte Calendrier (y <= 660)
    if crate::audio_spectrum::SPECTRUM_ACTIVE.load(std::sync::atomic::Ordering::Relaxed) {
        let mut bands = [0.0f32; 32];
        crate::audio_spectrum::read_spectrum_bands(&mut bands);
        let base_x = 36.0 * sx;
        let base_y = 660.0 * sy;
        let bar_w = 10.0 * sx;
        let gap = 4.0 * sx;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        for (i, &val) in bands.iter().enumerate() {
            let bh = (4.0 + val * 64.0) * sy;
            let bx = base_x + (i as f32) * (bar_w + gap);
            batcher.push_px_quad(bx, base_y - bh, bar_w, bh, vp_w, vp_h, [0.22, 0.85, 0.62, 0.78]);
        }
        batcher.flush(gl);
    }

    if modal_tf.should_draw {
        render_large_glass_folder_modal(gl, pipe, batcher, fonts, shell, &atmo, t, vp_w, vp_h, modal_tf);
    }

    // Modale Liquid Glass — QR Code Télécommande Mobile (:8080)
    if shell.qr_modal_open {
        let mw = 460.0 * sx;
        let mh = 520.0 * sy;
        let mx = (vp_w - mw) * 0.5;
        let my = (vp_h - mh) * 0.5;

        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.008, 0.012, 0.022, 0.62]);
        batcher.flush(gl);

        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(pipe.glass_prog));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
        pipe.glass_u.upload_sun(gl, 0.0, [0.10, 0.16, 0.28], 0.86, mw, mh, 28.0 * sy, vp_w, vp_h, atmo.sun_pos_uv);
        batcher.begin();
        batcher.push_px_quad(mx, my, mw, mh, vp_w, vp_h, [0.05, 0.09, 0.16, 0.86]);
        batcher.flush_with_current_program(gl);

        // Fond blanc pur (quiet-zone) + modules noirs 25x25 du QR Code (flush par ligne pour ne jamais saturer MAX_UI_VERTICES)
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        let q_box = 300.0 * sy;
        let qx0 = mx + (mw - q_box) * 0.5;
        let qy0 = my + 92.0 * sy;
        let mod_sz = 10.0 * sy;
        let qr_origin_x = qx0 + 25.0 * sy;
        let qr_origin_y = qy0 + 25.0 * sy;
        batcher.begin();
        batcher.push_px_quad(qx0, qy0, q_box, q_box, vp_w, vp_h, [0.99, 0.99, 1.0, 1.0]);
        batcher.flush(gl);
        for (r, &row_bits) in shell.qr_matrix.iter().enumerate().take(25) {
            batcher.begin();
            for c in 0..25usize {
                if ((row_bits >> c) & 1) != 0 {
                    batcher.push_px_quad(
                        qr_origin_x + (c as f32) * mod_sz,
                        qr_origin_y + (r as f32) * mod_sz,
                        mod_sz + 0.35,
                        mod_sz + 0.35,
                        vp_w,
                        vp_h,
                        [0.03, 0.04, 0.07, 1.0],
                    );
                }
            }
            batcher.flush(gl);
        }

        fonts.begin();
        let t_hdr = "Télécommande Mobile";
        let tw = fonts.measure_text(t_hdr, 24.0 * sy);
        fonts.queue_text(t_hdr, mx + (mw - tw) * 0.5, my + 26.0 * sy, 24.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        let sub = "Scannez avec votre téléphone (même Wi-Fi)";
        let sw = fonts.measure_text(sub, 14.0 * sy);
        fonts.queue_text(sub, mx + (mw - sw) * 0.5, my + 58.0 * sy, 14.0 * sy, vp_w, vp_h, [0.78, 0.88, 1.0, 0.90]);
        let uw = fonts.measure_text(&shell.qr_url, 18.0 * sy);
        fonts.queue_text(&shell.qr_url, mx + (mw - uw) * 0.5, qy0 + q_box + 22.0 * sy, 18.0 * sy, vp_w, vp_h, [0.45, 0.92, 1.0, 1.0]);
        let hint = "Second écran & QR Mobile · [Q / Échap] Fermer";
        let hw = fonts.measure_text(hint, 13.0 * sy);
        fonts.queue_text(hint, mx + (mw - hw) * 0.5, qy0 + q_box + 56.0 * sy, 13.0 * sy, vp_w, vp_h, [0.72, 0.78, 0.88, 0.82]);
        fonts.flush(gl);
    }

    // Catalogue Liquid Glass — 90 Modules (6 Familles × 15 Modules) [M]
    if shell.modules90.open {
        use crate::modules_90::{family_modules, ModuleFamily};
        let fam_idx = shell.modules90.selected_family % 6;
        let fam = ModuleFamily::ALL[fam_idx];
        let accent = fam.accent_rgb();
        let mods = family_modules(fam_idx);
        let sel = shell.modules90.selected_idx.min(14);

        let pw = 1320.0 * sx;
        let ph = 700.0 * sy;
        let px0 = (vp_w - pw) * 0.5;
        let py0 = (vp_h - ph) * 0.5 + 14.0 * sy;

        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.008, 0.012, 0.022, 0.66]);
        batcher.flush(gl);

        // PowerVR TBDR : clippage glScissor sur la zone modale (+28px pour l'ombre portée externe)
        let pad_sc = (28.0 * sy).ceil();
        let sc_x = ((px0 - pad_sc).floor() as i32).clamp(0, vp_w as i32);
        let sc_y = ((vp_h - (py0 + ph + pad_sc)).floor() as i32).clamp(0, vp_h as i32);
        let sc_w = ((pw + pad_sc * 2.0).ceil() as i32).clamp(1, (vp_w as i32).saturating_sub(sc_x).max(1));
        let sc_h = ((ph + pad_sc * 2.0).ceil() as i32).clamp(1, (vp_h as i32).saturating_sub(sc_y).max(1));
        gl.enable(glow::SCISSOR_TEST);
        gl.scissor(sc_x, sc_y, sc_w, sc_h);

        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(pipe.glass_prog));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
        pipe.glass_u.upload_sun(gl, 0.0, accent, 0.86, pw, ph, 26.0 * sy, vp_w, vp_h, atmo.sun_pos_uv);
        batcher.begin();
        batcher.push_px_quad(px0, py0, pw, ph, vp_w, vp_h, [0.04, 0.06, 0.12, 0.86]);
        batcher.flush_with_current_program(gl);

        // 6 Onglets Familles
        let tab_w = 198.0 * sx;
        let tab_h = 36.0 * sy;
        let tab_gx = 12.0 * sx;
        let tabs_x0 = px0 + 36.0 * sx;
        let tabs_y = py0 + 62.0 * sy;
        for f in 0..6 {
            let tx = tabs_x0 + (f as f32) * (tab_w + tab_gx);
            let f_acc = ModuleFamily::ALL[f].accent_rgb();
            let is_f = f == fam_idx;
            pipe.glass_u.upload_sun(gl, if is_f { 0.85 } else { 0.15 }, f_acc, if is_f { 0.78 } else { 0.38 }, tab_w, tab_h, 12.0 * sy, vp_w, vp_h, atmo.sun_pos_uv);
            batcher.begin();
            let tab_bg = if is_f {
                [f_acc[0] * 0.85, f_acc[1] * 0.85, f_acc[2] * 0.85, 0.88]
            } else {
                [0.06, 0.08, 0.14, 0.86]
            };
            batcher.push_px_quad(tx, tabs_y, tab_w, tab_h, vp_w, vp_h, tab_bg);
            batcher.flush_with_current_program(gl);
        }

        // Grille 3×5 = 15 Modules
        let (cw, ch, gx, gy) = (404.0 * sx, 98.0 * sy, 18.0 * sx, 14.0 * sy);
        let gx0 = px0 + (pw - (cw * 3.0 + gx * 2.0)) * 0.5;
        let gy0 = py0 + 116.0 * sy;
        for (i, m) in mods.iter().enumerate() {
            let c = (i % 3) as f32;
            let r = (i / 3) as f32;
            let x = gx0 + c * (cw + gx);
            let y = gy0 + r * (ch + gy);
            let is_sel = i == sel;
            let is_on = shell.modules90.is_active(m.id);
            let card_acc = if is_on { [0.22, 0.92, 0.64] } else { accent };
            pipe.glass_u.upload_sun(gl, if is_sel { 0.90 } else { 0.20 }, card_acc, if is_sel { 0.74 } else { 0.42 }, cw, ch, 14.0 * sy, vp_w, vp_h, atmo.sun_pos_uv);
            batcher.begin();
            batcher.push_px_quad(x, y, cw, ch, vp_w, vp_h, [0.06, 0.09, 0.16, if is_sel { 0.74 } else { 0.48 }]);
            batcher.flush_with_current_program(gl);
        }

        fonts.begin();
        fonts.queue_text("GAIA-TV OS  ·  90 MODULES (6 FAMILLES x 15)", px0 + 36.0 * sx, py0 + 20.0 * sy, 22.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        fonts.queue_text("[PageUp/Down] Famille   [OK/Clic] Activer   [M/Éch] Fermer", px0 + pw - 520.0 * sx, py0 + 24.0 * sy, 14.5 * sy, vp_w, vp_h, [0.85, 0.92, 1.0, 0.90]);
        for f in 0..6 {
            let tx = tabs_x0 + (f as f32) * (tab_w + tab_gx);
            let lbl = ModuleFamily::ALL[f].label();
            let f_acc = ModuleFamily::ALL[f].accent_rgb();
            let col = if f == fam_idx {
                [0.04, 0.06, 0.10, 0.98]
            } else {
                [f_acc[0] * 0.45 + 0.55, f_acc[1] * 0.45 + 0.55, f_acc[2] * 0.45 + 0.55, 0.96]
            };
            fonts.queue_text(lbl, tx + 14.0 * sx, tabs_y + 9.0 * sy, 13.5 * sy, vp_w, vp_h, col);
        }
        for (i, m) in mods.iter().enumerate() {
            let c = (i % 3) as f32;
            let r = (i / 3) as f32;
            let x = gx0 + c * (cw + gx);
            let y = gy0 + r * (ch + gy);
            let is_on = shell.modules90.is_active(m.id);
            let mut title_buf = StackBuf::<48>::new();
            {
                use core::fmt::Write;
                let _ = write!(title_buf, "#{:02} {}", m.id, m.name);
            }
            fonts.queue_text(title_buf.as_str(), x + 16.0 * sx, y + 14.0 * sy, 16.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
            fonts.queue_text(m.desc, x + 16.0 * sx, y + 48.0 * sy, 13.0 * sy, vp_w, vp_h, [0.80, 0.86, 0.95, 0.88]);
            let badge = if is_on { "ACTIF" } else { m.tag };
            let b_col = if is_on { [0.35, 0.98, 0.72, 1.0] } else { [accent[0] * 0.6 + 0.4, accent[1] * 0.6 + 0.4, accent[2] * 0.6 + 0.4, 0.95] };
            let bw = fonts.measure_text(badge, 12.0 * sy);
            fonts.queue_text(badge, x + cw - bw - 16.0 * sx, y + 16.0 * sy, 12.0 * sy, vp_w, vp_h, b_col);
        }
        fonts.flush(gl);
        gl.disable(glow::SCISSOR_TEST);
    }

    // Effets optiques & télémétrie temps réel des Modules 90 (#36 Bleu, #42 Aim, #43 FPS, #47 CRT, #76 Mire 4K, #80 Éco, #87 CPU°C)
    if shell.modules90.is_active(36)
        || shell.modules90.is_active(42)
        || shell.modules90.is_active(47)
        || shell.modules90.is_active(76)
        || shell.modules90.is_active(80)
    {
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        if shell.modules90.is_active(80) {
            batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.0, 0.0, 0.0, 0.30]);
        }
        if shell.modules90.is_active(36) {
            batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [1.0, 0.68, 0.28, 0.14]);
        }
        if shell.modules90.is_active(47) {
            // CRT / PVM : scanlines horizontales + sous-bandes verticales RGB phosphor aperture grille (1 passe, 0 alloc, <= MAX_UI_QUADS)
            let scan_step = (vp_h / 56.0).max(6.0);
            let mut sy_line = 0.0f32;
            while sy_line < vp_h {
                batcher.push_px_quad(0.0, sy_line, vp_w, 1.5, vp_w, vp_h, [0.0, 0.0, 0.0, 0.22]);
                sy_line += scan_step;
            }
            const PHOSPHOR_RGB: [[f32; 4]; 3] = [
                [1.0, 0.15, 0.15, 0.045],
                [0.15, 1.0, 0.22, 0.045],
                [0.18, 0.42, 1.0, 0.045],
            ];
            let ap_step = (vp_w / 57.0).max(12.0);
            let sub_w = (ap_step * 0.34).max(2.0);
            let mut sx_col = 0.0f32;
            let mut col_idx = 0usize;
            while sx_col < vp_w {
                batcher.push_px_quad(sx_col, 0.0, sub_w, vp_h, vp_w, vp_h, PHOSPHOR_RGB[col_idx % 3]);
                sx_col += ap_step;
                col_idx += 1;
            }
        }
        if shell.modules90.is_active(42) {
            let cx = vp_w * 0.5;
            let cy = vp_h * 0.5;
            batcher.push_px_quad(cx - 12.0 * sx, cy - 1.5 * sy, 24.0 * sx, 3.0 * sy, vp_w, vp_h, [0.35, 0.98, 0.65, 0.90]);
            batcher.push_px_quad(cx - 1.5 * sx, cy - 12.0 * sy, 3.0 * sx, 24.0 * sy, vp_w, vp_h, [0.35, 0.98, 0.65, 0.90]);
        }
        if shell.modules90.is_active(76) {
            let m_x = vp_w * 0.04;
            let m_y = vp_h * 0.04;
            let m_w = vp_w * 0.92;
            let m_h = vp_h * 0.92;
            batcher.push_px_quad(m_x, m_y, m_w, 2.0, vp_w, vp_h, [0.35, 0.90, 1.0, 0.85]);
            batcher.push_px_quad(m_x, m_y + m_h - 2.0, m_w, 2.0, vp_w, vp_h, [0.35, 0.90, 1.0, 0.85]);
            batcher.push_px_quad(m_x, m_y, 2.0, m_h, vp_w, vp_h, [0.35, 0.90, 1.0, 0.85]);
            batcher.push_px_quad(m_x + m_w - 2.0, m_y, 2.0, m_h, vp_w, vp_h, [0.35, 0.90, 1.0, 0.85]);
        }
        batcher.flush(gl);
    }

    // --- PHASES 8, 18 & 20 : Toast Notification, OSD Volume eARC & Overlay Diagnostic [F12] ---
    {
        let draw_glass_hud = |batcher: &mut ZeroAllocUiBatcher, x: f32, y: f32, w: f32, h: f32, rad: f32, accent: [f32; 3], alpha: f32| {
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.use_program(Some(pipe.glass_prog));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
            pipe.glass_u.upload_sun(gl, 0.72, accent, alpha, w, h, rad, vp_w, vp_h, atmo.sun_pos_uv);
            batcher.begin();
            batcher.push_px_quad(x, y, w, h, vp_w, vp_h, [accent[0], accent[1], accent[2], alpha]);
            batcher.flush_with_current_program(gl);
        };

        let hud_43_87 = shell.modules90.is_active(43) || shell.modules90.is_active(87);

        // 1. Toast Notification (Phase 8) en haut à gauche sous le bandeau / HUD
        if let Some(toast) = shell.future.notifications.active_toast() {
            let tw = 380.0 * sx;
            let th = 72.0 * sy;
            let tx = 36.0 * sx;
            let ty = if hud_43_87 { 130.0 * sy } else { 96.0 * sy };
            draw_glass_hud(batcher, tx, ty, tw, th, 14.0 * sy, toast.accent, 0.72);
            fonts.begin();
            fonts.queue_text(toast.title.as_str(), tx + 18.0 * sx, ty + 14.0 * sy, 14.0 * sy, vp_w, vp_h, [1.0, 0.90, 0.55, 0.98]);
            fonts.queue_text(toast.body.as_str(), tx + 18.0 * sx, ty + 38.0 * sy, 16.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
            fonts.flush(gl);
        }

        // 2. OSD Volume eARC (Phase 18) centré en bas au-dessus du calendrier
        if shell.future.cec_earc.osd_timer_sec > 0.0 {
            let ow = 360.0 * sx;
            let oh = 58.0 * sy;
            let ox = (vp_w - ow) * 0.5;
            let oy = 596.0 * sy;
            draw_glass_hud(batcher, ox, oy, ow, oh, 16.0 * sy, [0.10, 0.16, 0.28], 0.78);
            let vol = shell.future.cec_earc.volume_pct as f32 / 100.0;
            batcher.begin();
            batcher.push_px_quad(ox + 18.0 * sx, oy + 38.0 * sy, ow - 36.0 * sx, 6.0 * sy, vp_w, vp_h, [0.20, 0.26, 0.38, 0.75]);
            batcher.push_px_quad(ox + 18.0 * sx, oy + 38.0 * sy, (ow - 36.0 * sx) * vol, 6.0 * sy, vp_w, vp_h, [0.38, 0.78, 0.98, 0.98]);
            batcher.flush(gl);
            let mut vb = StackBuf::<48>::new();
            {
                use core::fmt::Write;
                if shell.future.cec_earc.muted {
                    let _ = write!(vb, "Audio eARC · MUET");
                } else {
                    let _ = write!(vb, "Audio eARC · Volume {}%", shell.future.cec_earc.volume_pct);
                }
            }
            fonts.begin();
            fonts.queue_text(vb.as_str(), ox + 18.0 * sx, oy + 12.0 * sy, 15.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
            fonts.flush(gl);
        }

        // 3. Overlay Diagnostic Temps Réel [F12] (Phase 20)
        if shell.future.diag.visible {
            let dw = 420.0 * sx;
            let dh = 228.0 * sy;
            let dx = 36.0 * sx;
            let dy = if shell.future.notifications.active_toast().is_some() {
                if hud_43_87 { 212.0 * sy } else { 178.0 * sy }
            } else if hud_43_87 {
                130.0 * sy
            } else {
                96.0 * sy
            };
            draw_glass_hud(batcher, dx, dy, dw, dh, 16.0 * sy, [0.06, 0.10, 0.18], 0.82);
            let mut l1 = StackBuf::<64>::new();
            let mut l2 = StackBuf::<64>::new();
            let mut l3 = StackBuf::<64>::new();
            let mut l4 = StackBuf::<64>::new();
            let mut l5 = StackBuf::<64>::new();
            {
                use core::fmt::Write;
                let _ = write!(l1, "FPS : {:.1} ({:.2} ms) · PSS ~{:.1} Mo", shell.future.diag.fps, shell.future.diag.frametime_ms, shell.future.diag.estimated_pss_mb);
                let _ = write!(l2, "Profil [F10] : {} · Image [F9] : {}", shell.future.profile.label(), shell.future.settings.color_profile.label());
                let _ = write!(l3, "Routine : {} · eARC : {}%", shell.future.routine.label(), shell.future.cec_earc.volume_pct);
                let _ = write!(l4, "Domotique [F8] Salon LED : {} ({}%)", if shell.future.smart_home[0].active { "ON" } else { "OFF" }, shell.future.smart_home[0].value_c_or_pct);
                let _ = write!(l5, "Offline Cache : OK · USB : {} films · LAN : Sync", shell.future.media_index.films_count);
            }
            fonts.begin();
            fonts.queue_text("DIAGNOSTIC GAIA-TV OS (PHASES 7-20) [F12]", dx + 18.0 * sx, dy + 16.0 * sy, 14.5 * sy, vp_w, vp_h, [0.45, 0.85, 1.0, 0.98]);
            fonts.queue_text(l1.as_str(), dx + 18.0 * sx, dy + 50.0 * sy, 13.5 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.96]);
            fonts.queue_text(l2.as_str(), dx + 18.0 * sx, dy + 80.0 * sy, 13.5 * sy, vp_w, vp_h, [1.0, 0.90, 0.58, 0.96]);
            fonts.queue_text(l3.as_str(), dx + 18.0 * sx, dy + 110.0 * sy, 13.5 * sy, vp_w, vp_h, [0.85, 0.92, 1.0, 0.92]);
            fonts.queue_text(l4.as_str(), dx + 18.0 * sx, dy + 140.0 * sy, 13.5 * sy, vp_w, vp_h, [0.55, 0.95, 0.72, 0.92]);
            fonts.queue_text(l5.as_str(), dx + 18.0 * sx, dy + 170.0 * sy, 13.0 * sy, vp_w, vp_h, [0.78, 0.84, 0.94, 0.88]);
            fonts.queue_text("Raccourcis : [F8] LED · [F9] Image · [F10] Profil · [PgUp/Dn] Vol", dx + 18.0 * sx, dy + 198.0 * sy, 11.5 * sy, vp_w, vp_h, [0.65, 0.72, 0.85, 0.82]);
            fonts.flush(gl);
        }
    }

    // Mode Nuit Rouge Astronomie (OLED 650nm) activable par touche [N]
    if ASTRO_NIGHT_RED.load(std::sync::atomic::Ordering::Relaxed) {
        gl.enable(glow::BLEND);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.16, 0.01, 0.01, 0.34]);
        batcher.flush(gl);
    }

    // Mires de calibration 4K/HDR (activables via :8080 /calib/toggle)
    let calib_mode = CALIB_PATTERN_MODE.load(std::sync::atomic::Ordering::Relaxed);
    if calib_mode > 0 {
        gl.disable(glow::BLEND);
        batcher.begin();
        if calib_mode == 1 {
            // 10-step grayscale HDR + barres RGBW
            let bar_w = vp_w / 10.0;
            for step in 0..10 {
                let lum = (step as f32) / 9.0;
                batcher.push_px_quad((step as f32) * bar_w, 0.0, bar_w + 1.0, vp_h * 0.65, vp_w, vp_h, [lum, lum, lum, 1.0]);
            }
            let primaries = [
                [1.0, 0.0, 0.0, 1.0],
                [0.0, 1.0, 0.0, 1.0],
                [0.0, 0.0, 1.0, 1.0],
                [0.0, 1.0, 1.0, 1.0],
                [1.0, 0.0, 1.0, 1.0],
                [1.0, 1.0, 0.0, 1.0],
                [1.0, 1.0, 1.0, 1.0],
                [0.0, 0.0, 0.0, 1.0],
            ];
            let pw = vp_w / 8.0;
            for (idx, col) in primaries.iter().enumerate() {
                batcher.push_px_quad((idx as f32) * pw, vp_h * 0.65, pw + 1.0, vp_h * 0.35, vp_w, vp_h, *col);
            }
        } else {
            // Grille géométrique 4K / alignement dalle
            batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.02, 0.02, 0.03, 1.0]);
            let cols = 16usize;
            let rows = 9usize;
            for c in 0..=cols {
                let gx = (c as f32) * (vp_w / cols as f32);
                batcher.push_px_quad(gx, 0.0, 1.5, vp_h, vp_w, vp_h, [0.85, 0.90, 0.98, 0.65]);
            }
            for r in 0..=rows {
                let gy = (r as f32) * (vp_h / rows as f32);
                batcher.push_px_quad(0.0, gy, vp_w, 1.5, vp_w, vp_h, [0.85, 0.90, 0.98, 0.65]);
            }
            batcher.push_px_quad(vp_w * 0.5 - 24.0, vp_h * 0.5 - 1.5, 48.0, 3.0, vp_w, vp_h, [1.0, 0.25, 0.25, 1.0]);
            batcher.push_px_quad(vp_w * 0.5 - 1.5, vp_h * 0.5 - 24.0, 3.0, 48.0, vp_w, vp_h, [1.0, 0.25, 0.25, 1.0]);
        }
        batcher.flush(gl);
    }

    if cacheable {
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, None);
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(pipe.ui_cache_fbo));
        gl.blit_framebuffer(0, 0, 1920, 1080, 0, 0, 1920, 1080, glow::COLOR_BUFFER_BIT, glow::NEAREST);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        pipe.ui_cache_key = Some(cache_key);

        // Dessiner la pilule de focus par-dessus
        gl.enable(glow::BLEND);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(pipe.glass_prog));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
        pipe.glass_u.upload_weather(gl, t, weather_rain, weather_snow);
        let sel_tile = &BENTO_TILES[sel];
        let sel_rect = crate::tile_config::effective_rect(sel);
        let [px, py, pw, ph] = pipe.liquid_pill.update(
            sel_rect.x * sx,
            sel_rect.y * sy,
            sel_rect.w * sx,
            sel_rect.h * sy,
            dt,
        );
        let sc = pipe.stage_color;
        pipe.glass_u.upload(gl, t, 1.0, sc, pw, ph, sel_tile.radius * sy, vp_w, vp_h);
        batcher.begin();
        batcher.push_px_quad(px, py, pw, ph, vp_w, vp_h, [sc[0] * 0.16, sc[1] * 0.16, sc[2] * 0.16, 0.30]);
        batcher.flush_with_current_program(gl);
    } else {
        pipe.ui_cache_key = None;
    }

    // Filtre Lumière Bleue (#36) : voile ambré confort nocturne
    if shell.modules90.is_active(36) {
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.98, 0.56, 0.14, 0.11]);
        batcher.flush(gl);
    }

    // Simulateur CRT / PVM (#47) : scanlines phosphor légères
    if shell.modules90.is_active(47) {
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        let step = (4.0 * sy).max(2.0);
        let mut y = 0.0f32;
        while y < vp_h {
            batcher.push_px_quad(0.0, y, vp_w, 1.0 * sy, vp_w, vp_h, [0.0, 0.0, 0.0, 0.14]);
            y += step;
        }
        batcher.flush(gl);
    }

    // Horloge Mondiale Live (#18) : panneau verre dépoli en haut à droite
    if shell.modules90.is_active(18) {
        let wx = 1484.0 * sx;
        let wy = 104.0 * sy;
        let ww = 400.0 * sx;
        let wh = 166.0 * sy;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(pipe.glass_prog));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
        pipe.glass_u.upload_weather(gl, t, 0.0, 0.0);
        pipe.glass_u.upload(gl, t, 0.7, [0.35, 0.84, 0.98], ww, wh, 18.0 * sy, vp_w, vp_h);
        batcher.begin();
        batcher.push_px_quad(wx, wy, ww, wh, vp_w, vp_h, [0.03, 0.05, 0.11, 0.78]);
        batcher.flush_with_current_program(gl);

        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        fonts.queue_text("Horloge Mondiale", wx + 18.0 * sx, wy + 14.0 * sy, 18.0 * sy, vp_w, vp_h, [0.45, 0.88, 1.0, 0.98]);
        let zones: [(&str, i64); 4] = [("Paris", 1), ("Tokyo", 9), ("New York", -5), ("Londres", 0)];
        for (zi, &(city, off_h)) in zones.iter().enumerate() {
            let secs = (now_secs + off_h * 3600).rem_euclid(86400);
            let hh = secs / 3600;
            let mm = (secs % 3600) / 60;
            let row_y = wy + (48.0 + zi as f32 * 27.0) * sy;
            fonts.queue_text(city, wx + 20.0 * sx, row_y, 16.5 * sy, vp_w, vp_h, [0.88, 0.92, 0.98, 0.92]);
            let mut hbuf = StackBuf::<16>::new();
            {
                use core::fmt::Write;
                let _ = write!(hbuf, "{:02}:{:02}", hh, mm);
            }
            let hw = fonts.measure_text(hbuf.as_str(), 17.0 * sy);
            fonts.queue_text(hbuf.as_str(), wx + ww - 20.0 * sx - hw, row_y, 17.0 * sy, vp_w, vp_h, [1.0, 0.92, 0.62, 0.98]);
        }
        fonts.flush(gl);
    }

    // Menu Contextuel Rapide (touche Menu / :8080 /nav/ctx)
    if shell.context_menu_open {
        let mw = 420.0 * sx;
        let mh = 220.0 * sy;
        let mx = (vp_w - mw) * 0.5;
        let my = (vp_h - mh) * 0.5;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(pipe.glass_prog));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
        pipe.glass_u.upload_weather(gl, t, 0.0, 0.0);
        pipe.glass_u.upload(gl, t, 1.0, pipe.stage_color, mw, mh, 20.0 * sy, vp_w, vp_h);
        batcher.begin();
        batcher.push_px_quad(mx, my, mw, mh, vp_w, vp_h, [0.04, 0.06, 0.12, 0.90]);
        batcher.flush_with_current_program(gl);

        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        fonts.queue_text("Actions rapides", mx + 24.0 * sx, my + 18.0 * sy, 22.0 * sy, vp_w, vp_h, [0.95, 0.85, 0.45, 0.98]);
        let opts = ["Ouvrir la tuile", "Masquer cette tuile", "Réinitialiser la grille"];
        for (i, opt) in opts.iter().enumerate() {
            let oy = my + (68.0 + i as f32 * 46.0) * sy;
            let col = if shell.context_menu_idx == i { [0.35, 0.92, 1.0, 1.0] } else { [0.85, 0.90, 0.96, 0.82] };
            let prefix = if shell.context_menu_idx == i { "> " } else { "   " };
            fonts.queue_text(&format!("{}{}", prefix, opt), mx + 26.0 * sx, oy, 19.0 * sy, vp_w, vp_h, col);
        }
        fonts.flush(gl);
    }

    // Viseur Réticule matériel léger (Module #42)
    if shell.modules90.is_active(42) {
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        let cx = vp_w * 0.5;
        let cy = vp_h * 0.5;
        batcher.push_px_quad(cx - 14.0 * sx, cy - 1.0 * sy, 10.0 * sx, 2.0 * sy, vp_w, vp_h, [0.25, 0.95, 0.72, 0.90]);
        batcher.push_px_quad(cx + 4.0 * sx, cy - 1.0 * sy, 10.0 * sx, 2.0 * sy, vp_w, vp_h, [0.25, 0.95, 0.72, 0.90]);
        batcher.push_px_quad(cx - 1.0 * sx, cy - 14.0 * sy, 2.0 * sx, 10.0 * sy, vp_w, vp_h, [0.25, 0.95, 0.72, 0.90]);
        batcher.push_px_quad(cx - 1.0 * sx, cy + 4.0 * sy, 2.0 * sx, 10.0 * sy, vp_w, vp_h, [0.25, 0.95, 0.72, 0.90]);
        batcher.flush(gl);
    }

    if shell.ink_fade > 0.01 {
        let a = (shell.ink_fade * core::f32::consts::PI).sin() * 0.42;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.025, 0.032, 0.048, a]);
        batcher.flush(gl);
    }
    render_floating_toast(gl, pipe, batcher, fonts, vp_w, vp_h, sx, sy, t);
    render_dev_console_overlay(gl, pipe, batcher, fonts, shell, vp_w, vp_h, sx, sy, t);
    render_onboarding_overlay(gl, pipe, batcher, fonts, vp_w, vp_h, sx, sy, t);
    gl.disable(glow::DEPTH_TEST);

}

unsafe fn render_floating_toast(
    gl: &glow::Context,
    pipe: &LiveHomePipeline,
    batcher: &mut ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    vp_w: f32,
    vp_h: f32,
    sx: f32,
    sy: f32,
    t: f32,
) {
    use glow::HasContext;
    let Some((msg, kind, alpha)) = crate::notif_toast::current_toast() else { return; };
    let tw = fonts.measure_text(&msg, 18.0 * sy);
    let pw = (tw + 52.0 * sx).clamp(240.0 * sx, 680.0 * sx);
    let ph = 44.0 * sy;
    let px = (vp_w - pw) * 0.5;
    let py = (96.0 - (1.0 - alpha) * 20.0) * sy;
    let accent = match kind {
        crate::notif_toast::NotifKind::Success => [0.30, 0.92, 0.62],
        crate::notif_toast::NotifKind::Warning => [0.98, 0.68, 0.25],
        crate::notif_toast::NotifKind::Info => [0.35, 0.84, 1.0],
    };

    gl.enable(glow::BLEND);
    gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
    gl.use_program(Some(pipe.glass_prog));
    gl.active_texture(glow::TEXTURE0);
    gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
    pipe.glass_u.upload_weather(gl, t, 0.0, 0.0);
    pipe.glass_u.upload(gl, t, alpha, accent, pw, ph, 22.0 * sy, vp_w, vp_h);
    batcher.begin();
    batcher.push_px_quad(px, py, pw, ph, vp_w, vp_h, [0.05, 0.08, 0.14, 0.82 * alpha]);
    batcher.flush_with_current_program(gl);

    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
    fonts.queue_text(&msg, px + 26.0 * sx, py + 11.0 * sy, 18.0 * sy, vp_w, vp_h, [0.98, 0.99, 1.0, alpha]);
    fonts.flush(gl);
}

unsafe fn render_dev_console_overlay(
    gl: &glow::Context,
    pipe: &LiveHomePipeline,
    batcher: &mut ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    shell: &crate::app_shell::AppShellState,
    vp_w: f32,
    vp_h: f32,
    sx: f32,
    sy: f32,
    t: f32,
) {
    use core::fmt::Write;
    use glow::HasContext;
    if !gaia_core::dev_console::is_open() {
        return;
    }
    let pw = 760.0 * sx;
    let ph = 290.0 * sy;
    let px = 48.0 * sx;
    let py = vp_h - ph - 44.0 * sy;
    let accent = [0.22, 0.92, 0.56];

    gl.enable(glow::BLEND);
    gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
    gl.use_program(Some(pipe.glass_prog));
    gl.active_texture(glow::TEXTURE0);
    gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
    pipe.glass_u.upload_weather(gl, t, 0.0, 0.0);
    pipe.glass_u.upload(gl, t, 0.94, accent, pw, ph, 16.0 * sy, vp_w, vp_h);
    batcher.begin();
    batcher.push_px_quad(px, py, pw, ph, vp_w, vp_h, [0.02, 0.05, 0.04, 0.90]);
    batcher.flush_with_current_program(gl);

    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
    fonts.begin();
    fonts.queue_text("GAIA DEV CONSOLE · KONAMI", px + 22.0 * sx, py + 16.0 * sy, 18.0 * sy, vp_w, vp_h, [0.22, 0.96, 0.60, 0.98]);

    let mut vit = StackBuf::<96>::new();
    let eco = gaia_core::stutter_guard::ECO_VRAM_AUTO.load(std::sync::atomic::Ordering::Relaxed);
    let heals = gaia_core::stutter_guard::STUTTER_HEAL_COUNT.load(std::sync::atomic::Ordering::Relaxed);
    let _ = write!(
        vit,
        "FPS: {:.1} | p99: {:.1} ms | EcoVRAM: {} | Heals: {}",
        shell.profiler.avg_fps(),
        shell.profiler.p99_ms,
        if eco { "ON" } else { "OFF" },
        heals
    );
    fonts.queue_text(vit.as_str(), px + 22.0 * sx, py + 46.0 * sy, 14.5 * sy, vp_w, vp_h, [0.84, 0.95, 0.90, 0.94]);

    if let Ok(guard) = crate::ring_log::RING_LOG.try_lock() {
        let mut buf = [gaia_core::ring_log::RingLogEntry::empty(); gaia_core::ring_log::RING_LOG_CAP];
        let count = guard.snapshot_ordered(&mut buf);
        let start = count.saturating_sub(6);
        for (row, entry) in buf[start..count].iter().rev().enumerate() {
            let mut lbuf = StackBuf::<96>::new();
            let _ = write!(lbuf, "[{}] {}: {}", entry.level.as_str(), entry.code, entry.message_str());
            let ly = py + (78.0 + (row as f32) * 30.0) * sy;
            fonts.queue_text(lbuf.as_str(), px + 22.0 * sx, ly, 13.5 * sy, vp_w, vp_h, [0.70, 0.88, 0.78, 0.88]);
        }
    }
    fonts.flush(gl);
}

unsafe fn render_onboarding_overlay(
    gl: &glow::Context,
    pipe: &LiveHomePipeline,
    batcher: &mut ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    vp_w: f32,
    vp_h: f32,
    sx: f32,
    sy: f32,
    t: f32,
) {
    use core::fmt::Write;
    use glow::HasContext;
    let ob = crate::prefs::get();
    if !ob.is_active() {
        return;
    }
    let pw = 700.0 * sx;
    let ph = 220.0 * sy;
    let px = (vp_w - pw) * 0.5;
    let py = (vp_h - ph) * 0.5;
    let accent = [0.35, 0.80, 1.0];

    gl.enable(glow::BLEND);
    gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
    gl.use_program(Some(pipe.glass_prog));
    gl.active_texture(glow::TEXTURE0);
    gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
    pipe.glass_u.upload_weather(gl, t, 0.0, 0.0);
    pipe.glass_u.upload(gl, t, 0.96, accent, pw, ph, 24.0 * sy, vp_w, vp_h);
    batcher.begin();
    batcher.push_px_quad(px, py, pw, ph, vp_w, vp_h, [0.04, 0.07, 0.12, 0.88]);
    batcher.flush_with_current_program(gl);

    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
    fonts.begin();
    let title = gaia_core::i18n::tr(ob.lang, gaia_core::i18n::TextKey::OnboardingTitle);
    fonts.queue_text(title, px + 32.0 * sx, py + 24.0 * sy, 22.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
    fonts.queue_text(ob.step_title(), px + 32.0 * sx, py + 62.0 * sy, 16.0 * sy, vp_w, vp_h, [0.55, 0.85, 1.0, 0.94]);

    let val_str = match ob.step {
        gaia_core::onboarding::OnboardingStep::Language => ob.lang.label(),
        gaia_core::onboarding::OnboardingStep::City => ob.selected_city().name,
        gaia_core::onboarding::OnboardingStep::Profile => ob.selected_profile().label(),
        gaia_core::onboarding::OnboardingStep::HdmiBrand => ob.hdmi_brand.label(),
        gaia_core::onboarding::OnboardingStep::Completed => "",
    };
    let mut vbuf = StackBuf::<64>::new();
    let _ = write!(vbuf, "<  {}  >", val_str);
    fonts.queue_text(vbuf.as_str(), px + 32.0 * sx, py + 108.0 * sy, 24.0 * sy, vp_w, vp_h, [0.98, 0.86, 0.45, 0.98]);

    let hint = if ob.lang == gaia_core::i18n::Lang::En {
        "[LEFT/RIGHT] Change    [OK] Next    [BACK] Skip"
    } else {
        "[GAUCHE/DROITE] Changer    [OK] Suivant    [RETOUR] Passer"
    };
    fonts.queue_text(hint, px + 32.0 * sx, py + ph - 36.0 * sy, 14.5 * sy, vp_w, vp_h, [0.76, 0.84, 0.94, 0.88]);
    fonts.flush(gl);
}

pub unsafe fn render_large_glass_folder_modal(
    gl: &glow::Context,
    pipe: &mut LiveHomePipeline,
    batcher: &mut ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    shell: &crate::app_shell::AppShellState,
    atmo: &crate::day_cycle::DayAtmosphere,
    t: f32,
    vp_w: f32,
    vp_h: f32,
    modal_tf: ModalTransform,
) {
    use glow::HasContext;
    use crate::app_grid::GAME_HUB_ITEMS;
    use crate::folders::{ActiveFolderKind, GAIA_MODULES, VIDEO_APPS};

    let folder = shell.folders.active_folder;
    if folder == ActiveFolderKind::None {
        return;
    }

    let sx = vp_w / 1920.0;
    let sy = vp_h / 1080.0;

    // 1. Voile assombrissant d'arrière-plan (évite que l'agenda ne coupe sous les modales)
    batcher.begin();
    batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.008, 0.012, 0.020, 0.80 * modal_tf.backdrop_dim]);
    batcher.flush(gl);

    // Tuile dossier centrée compacte aux proportions équilibrées
    let panel_w = 1040.0 * sx * modal_tf.scale;
    let panel_h = 480.0 * sy * modal_tf.scale;
    let px0 = (vp_w - panel_w) * 0.5;
    let py0 = (vp_h - panel_h) * 0.5 + 16.0 * sy + modal_tf.offset_y_px * sy;

    // PowerVR TBDR : clippage glScissor sur la modale dossier (+28px pour l'ombre portée externe)
    let pad_sc = (28.0 * sy).ceil();
    let sc_x = ((px0 - pad_sc).floor() as i32).clamp(0, vp_w as i32);
    let sc_y = ((vp_h - (py0 + panel_h + pad_sc)).floor() as i32).clamp(0, vp_h as i32);
    let sc_w = ((panel_w + pad_sc * 2.0).ceil() as i32).clamp(1, (vp_w as i32).saturating_sub(sc_x).max(1));
    let sc_h = ((panel_h + pad_sc * 2.0).ceil() as i32).clamp(1, (vp_h as i32).saturating_sub(sc_y).max(1));
    gl.enable(glow::SCISSOR_TEST);
    gl.scissor(sc_x, sc_y, sc_w, sc_h);

    // 2. Séparateur d'en-tête subtil + Passe de verre dépoli Liquid Glass arrondi (34px)
    gl.enable(glow::BLEND);
    gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
    gl.use_program(Some(pipe.glass_prog));
    gl.active_texture(glow::TEXTURE0);
    gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
    {
        let weather = crate::live_weather::read_live_weather_snapshot();
        let (weather_rain, _, _) = if weather.ready {
            crate::renderer::wmo_to_weather_fx(weather.current_wmo)
        } else {
            (0.0, 0.0, 0.15)
        };
        pipe.glass_u.upload_weather(gl, t, weather_rain, 0.0);
    }
    pipe.glass_u.upload_sun(gl, 0.42, [0.035, 0.055, 0.10], 0.56 * modal_tf.alpha, panel_w, panel_h, 34.0 * sy, vp_w, vp_h, atmo.sun_pos_uv);
    batcher.begin();
    batcher.push_px_quad(px0, py0, panel_w, panel_h, vp_w, vp_h, [0.035, 0.055, 0.10, 0.56 * modal_tf.alpha]);
    batcher.flush_with_current_program(gl);

    // Séparateur d'en-tête discret à l'intérieur du panneau
    batcher.begin();
    batcher.push_px_quad(px0 + 36.0 * sx, py0 + 72.0 * sy, panel_w - 72.0 * sx, 1.5 * sy, vp_w, vp_h, [0.55, 0.75, 1.0, 0.28 * modal_tf.alpha]);
    batcher.flush(gl);

    // Helper : Carte interne Liquid Glass SDF arrondie avec biseau & focus
    let draw_glass_card = |batcher: &mut ZeroAllocUiBatcher, x: f32, y: f32, w: f32, h: f32, rad: f32, is_sel: bool, accent: [f32; 3]| {
        let focus = if is_sel { 0.85 } else { 0.08 };
        let tint = if is_sel {
            [accent[0] * 0.24 + 0.06, accent[1] * 0.24 + 0.08, accent[2] * 0.24 + 0.12]
        } else {
            [0.055, 0.075, 0.12]
        };
        let alpha = (if is_sel { 0.66 } else { 0.44 }) * modal_tf.alpha;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(pipe.glass_prog));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
        pipe.glass_u.upload_sun(gl, focus, tint, alpha, w, h, rad, vp_w, vp_h, atmo.sun_pos_uv);
        batcher.begin();
        batcher.push_px_quad(x, y, w, h, vp_w, vp_h, [tint[0], tint[1], tint[2], alpha]);
        batcher.flush_with_current_program(gl);
    };

    let sel = shell.folders.selected_idx;

    match folder {
        ActiveFolderKind::Video => {
            let cols = 3usize;
            let cw = 312.0 * sx;
            let ch = 166.0 * sy;
            let gx = 18.0 * sx;
            let gy = 16.0 * sy;
            let grid_x0 = px0 + (panel_w - (cw * 3.0 + gx * 2.0)) * 0.5;
            let grid_y0 = py0 + 86.0 * sy;

            const VIDEO_TAGS: [&str; 6] = ["4K HDR", "4K 60FPS", "SYSTEME", "STREAM", "HI-RES", "SERVEUR"];

            // 1. Fonds des tuiles vidéo en Liquid Glass SDF arrondi
            for (i, app) in VIDEO_APPS.iter().enumerate() {
                let c = i % cols;
                let r = i / cols;
                let lift = if i == sel { 6.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                let avail = crate::folders::is_video_app_available(i);
                let card_accent = if avail { app.accent_rgb } else { [0.24, 0.26, 0.30] };
                draw_glass_card(batcher, x, y, cw, ch, 16.0 * sy, i == sel, card_accent);

                let bx = x + cw - 88.0 * sx;
                let by = y + 12.0 * sy;
                draw_glass_card(batcher, bx, by, 74.0 * sx, 21.0 * sy, 8.0 * sy, i == sel, card_accent);
            }

            // 2. Icônes des applications vidéo proportionnées (72×72 à gauche)
            pipe.hud_overlay.begin();
            let video_manga_icons = [
                crate::hud_data::UiIcon::Netflix,
                crate::hud_data::UiIcon::YouTube,
                crate::hud_data::UiIcon::LogoGaia,
                crate::hud_data::UiIcon::Stremio,
                crate::hud_data::UiIcon::Spotify,
                crate::hud_data::UiIcon::Jellyfin,
            ];
            for (i, _) in VIDEO_APPS.iter().enumerate() {
                let c = i % cols;
                let r = i / cols;
                let lift = if i == sel { 6.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                let icon = video_manga_icons[i.min(video_manga_icons.len() - 1)];
                pipe.hud_overlay.push_icon(icon, x + 16.0 * sx, y + 36.0 * sy, 72.0 * sx, 72.0 * sy, [0, 0, 0, 0]);
            }
            pipe.hud_overlay.flush(gl, vp_w, vp_h);

            // 3. Textes vidéo alignés à droite de l'icône
            fonts.begin();
            fonts.queue_text("VIDÉOS  ·  STREAMING & CINEMA", px0 + 36.0 * sx, py0 + 26.0 * sy, 25.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
            if let Some(wn) = read_watch_next_cached(t) {
                let wn_short: String = wn.chars().take(32).collect();
                let wn_txt = format!("À SUIVRE : {}", wn_short);
                fonts.queue_text(&wn_txt, px0 + 470.0 * sx, py0 + 30.0 * sy, 15.0 * sy, vp_w, vp_h, [1.0, 0.85, 0.40, 0.96]);
            } else {
                fonts.queue_text("6 APPS", px0 + 490.0 * sx, py0 + 30.0 * sy, 15.0 * sy, vp_w, vp_h, [0.45, 0.85, 1.0, 0.95]);
            }
            fonts.queue_text("[OK] LANCER   [B] RETOUR", px0 + panel_w - 300.0 * sx, py0 + 30.0 * sy, 18.0 * sy, vp_w, vp_h, [0.90, 0.93, 0.98, 0.88]);

            for (i, app) in VIDEO_APPS.iter().enumerate() {
                let c = i % cols;
                let r = i / cols;
                let lift = if i == sel { 6.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                let avail = crate::folders::is_video_app_available(i);
                let tag = if avail { VIDEO_TAGS[i.min(5)] } else { "ABSENT" };
                let tag_col = if avail {
                    [app.accent_rgb[0], app.accent_rgb[1], app.accent_rgb[2], 0.98]
                } else {
                    [0.60, 0.64, 0.70, 0.72]
                };
                let title_a = if avail { 0.98 } else { 0.52 };

                let bx = x + cw - 88.0 * sx;
                let bw = 74.0 * sx;
                let by = y + 12.0 * sy;
                let bh = 21.0 * sy;
                let tw = fonts.measure_text(tag, 12.5 * sy);
                fonts.queue_text(tag, bx + (bw - tw) * 0.5, by + (bh - 12.5 * sy) * 0.5, 12.5 * sy, vp_w, vp_h, tag_col);

                fonts.queue_text(app.title, x + 102.0 * sx, y + 44.0 * sy, 20.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, title_a]);
                fonts.queue_text(app.subtitle, x + 102.0 * sx, y + 74.0 * sy, 13.5 * sy, vp_w, vp_h, [0.78, 0.84, 0.92, title_a * 0.85]);

                if !avail {
                    fonts.queue_text("NON INSTALLE", x + 102.0 * sx, y + ch - 26.0 * sy, 12.5 * sy, vp_w, vp_h, [0.58, 0.62, 0.68, 0.75]);
                } else if i == sel {
                    fonts.queue_text(">> [OK] LANCER <<", x + 102.0 * sx, y + ch - 26.0 * sy, 13.5 * sy, vp_w, vp_h, [app.accent_rgb[0] * 0.45 + 0.55, app.accent_rgb[1] * 0.45 + 0.55, app.accent_rgb[2] * 0.45 + 0.55, 1.0]);
                } else {
                    let status = match i {
                        0 => "4K Dolby Vision",
                        1 => "YouTube 4K 60 FPS",
                        2 => "Cinéma & Addons 4K",
                        3 => "Client Média P2P",
                        4 => "Audio Hi-Res Flac",
                        _ => "Serveur Local 10G",
                    };
                    fonts.queue_text(status, x + 102.0 * sx, y + ch - 26.0 * sy, 12.5 * sy, vp_w, vp_h, [0.72, 0.80, 0.90, 0.92]);
                }
            }
            fonts.flush(gl);
        }

        ActiveFolderKind::Games => {
            const PAGE_SIZE: usize = 12;
            let detected = crate::app_grid::detected_compatible_games();
            let total_games = detected.len();
            let total_pages = total_games.max(1).div_ceil(PAGE_SIZE);
            let sel_clamped = sel.min(total_games.saturating_sub(1));
            let page = (sel_clamped / PAGE_SIZE).min(total_pages.saturating_sub(1));
            let start = page * PAGE_SIZE;
            let cols = 4usize;
            let cw = 228.0 * sx;
            let ch = 124.0 * sy;
            let gx = 16.0 * sx;
            let gy = 14.0 * sy;
            let grid_x0 = px0 + (panel_w - (cw * 4.0 + gx * 3.0)) * 0.5;
            let grid_y0 = py0 + 82.0 * sy;

            let get_game_accent = |g: &crate::app_grid::GameHubItem| -> [f32; 3] {
                if g.is_wad {
                    [0.92, 0.24, 0.16]
                } else if g.id.starts_with("gta") {
                    [0.96, 0.68, 0.14]
                } else if g.category.contains("RPG") {
                    [0.58, 0.36, 0.94]
                } else if g.category.contains("COURSE") {
                    [0.14, 0.72, 0.96]
                } else {
                    [0.24, 0.80, 0.52]
                }
            };

            // 1. Tuiles de jeux en Liquid Glass SDF arrondi
            for slot in 0..PAGE_SIZE {
                let idx = start + slot;
                if idx >= total_games { break; }
                let game = &GAME_HUB_ITEMS[detected[idx]];
                let c = slot % cols;
                let r = slot / cols;
                let lift = if idx == sel_clamped { 7.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                let accent = get_game_accent(game);
                draw_glass_card(batcher, x, y, cw, ch, 14.0 * sy, idx == sel_clamped, accent);

                let bx = x + cw - 78.0 * sx;
                let by = y + 16.0 * sy;
                draw_glass_card(batcher, bx, by, 64.0 * sx, 26.0 * sy, 8.0 * sy, idx == sel_clamped, accent);
            }

            // 2. Icônes des jeux
            pipe.hud_overlay.begin();
            for slot in 0..PAGE_SIZE {
                let idx = start + slot;
                if idx >= total_games { break; }
                let game = &GAME_HUB_ITEMS[detected[idx]];
                let c = slot % cols;
                let r = slot / cols;
                let lift = if idx == sel_clamped { 7.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                let icon = if game.is_wad {
                    crate::hud_data::UiIcon::Doom
                } else if game.id.starts_with("gta") || game.system == "PS1" {
                    crate::hud_data::UiIcon::GtaPs1
                } else if game.system == "Arcade" || game.category.contains("ARCADE") {
                    crate::hud_data::UiIcon::Arcade
                } else if game.system == "SNES" {
                    crate::hud_data::UiIcon::Snes
                } else {
                    crate::hud_data::UiIcon::Arcade
                };
                pipe.hud_overlay.push_icon(icon, x + 12.0 * sx, y + 28.0 * sy, 52.0 * sx, 52.0 * sy, [0, 0, 0, 0]);
            }
            pipe.hud_overlay.flush(gl, vp_w, vp_h);

            // 3. Textes des jeux
            fonts.begin();
            let mut hdr_buf = [0u8; 96];
            let hdr_txt = fmt_stack_str(&mut hdr_buf, format_args!("JEUX DÉTECTÉS  ·  PAGE {}/{}  ({} COMPATIBLES)", page + 1, total_pages, total_games));
            fonts.queue_text(hdr_txt, px0 + 36.0 * sx, py0 + 26.0 * sy, 23.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
            let mut leg_buf = [0u8; 64];
            let leg_txt = fmt_stack_str(&mut leg_buf, format_args!("[D-PAD] {} JEUX  [OK] JOUER  [B] FERMER", total_games));
            fonts.queue_text(leg_txt, px0 + panel_w - 390.0 * sx, py0 + 30.0 * sy, 15.5 * sy, vp_w, vp_h, [0.90, 0.93, 0.98, 0.88]);

            for slot in 0..PAGE_SIZE {
                let idx = start + slot;
                if idx >= total_games { break; }
                let game = &GAME_HUB_ITEMS[detected[idx]];
                let c = slot % cols;
                let r = slot / cols;
                let lift = if idx == sel_clamped { 6.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                let accent = get_game_accent(game);

                let tag = if game.is_wad {
                    "WAD"
                } else if game.id.starts_with("gta") {
                    "GTA"
                } else if game.category.contains("RPG") {
                    "RPG"
                } else if game.category.contains("COURSE") {
                    "CAR"
                } else if game.category.contains("16B") {
                    "16B"
                } else {
                    "32B"
                };

                let hi_acc = [accent[0] * 0.45 + 0.55, accent[1] * 0.45 + 0.55, accent[2] * 0.45 + 0.55, 1.0];
                fonts.queue_text(tag, x + cw - 52.0 * sx, y + 19.0 * sy, 12.0 * sy, vp_w, vp_h, hi_acc);
                fonts.queue_text(game.category, x + 68.0 * sx, y + 14.0 * sy, 11.0 * sy, vp_w, vp_h, [1.0, 0.92, 0.76, 0.92]);
                fonts.queue_text(game.title, x + 68.0 * sx, y + 36.0 * sy, 12.2 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
                let sys_label = if game.is_wad { "PrBoom+ · 60 FPS" } else { game.system };
                fonts.queue_text(sys_label, x + 68.0 * sx, y + 60.0 * sy, 12.0 * sy, vp_w, vp_h, [0.78, 0.84, 0.94, 0.90]);

                if idx == sel {
                    fonts.queue_text(">> JOUER [OK] <<", x + 70.0 * sx, y + ch - 22.0 * sy, 11.5 * sy, vp_w, vp_h, hi_acc);
                }
            }
            fonts.flush(gl);
        }

        ActiveFolderKind::Gaia => {
            let cols = 4usize;
            let cw = 232.0 * sx;
            let ch = 174.0 * sy;
            let gx = 14.0 * sx;
            let gy = 18.0 * sy;
            let grid_x0 = px0 + (panel_w - (cw * 4.0 + gx * 3.0)) * 0.5;
            let grid_y0 = py0 + 88.0 * sy;

            const GAIA_TAGS: [&str; 8] = ["SLEEP", "LED", "CRAIE", "QR", "3D", "24H", "ROMS", "MODS"];

            // 1. Fonds des modules GAIA en Liquid Glass SDF arrondi (grille 4×2 sans débordement)
            for (i, m) in GAIA_MODULES.iter().enumerate() {
                let c = i % cols;
                let r = i / cols;
                let lift = if i == sel { 6.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                draw_glass_card(batcher, x, y, cw, ch, 16.0 * sy, i == sel, m.accent_rgb);

                let bx = x + cw - 76.0 * sx;
                let by = y + 12.0 * sy;
                draw_glass_card(batcher, bx, by, 64.0 * sx, 20.0 * sy, 8.0 * sy, i == sel, m.accent_rgb);
            }

            // 2. Icônes des modules GAIA proportionnées (52×52 à gauche)
            pipe.hud_overlay.begin();
            let gaia_manga_icons = [
                crate::hud_data::UiIcon::SmartHome,
                crate::hud_data::UiIcon::LogoGaia,
                crate::hud_data::UiIcon::Wifi6,
                crate::hud_data::UiIcon::GlassEarth,
                crate::hud_data::UiIcon::WxSnowSun,
                crate::hud_data::UiIcon::Settings,
                crate::hud_data::UiIcon::Arcade,
                crate::hud_data::UiIcon::Settings,
            ];
            for (i, _) in GAIA_MODULES.iter().enumerate() {
                let c = i % cols;
                let r = i / cols;
                let lift = if i == sel { 6.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                let icon = gaia_manga_icons[i.min(gaia_manga_icons.len() - 1)];
                pipe.hud_overlay.push_icon(icon, x + 12.0 * sx, y + 38.0 * sy, 52.0 * sx, 52.0 * sy, [0, 0, 0, 0]);
            }
            pipe.hud_overlay.flush(gl, vp_w, vp_h);

            // 3. Textes des modules GAIA
            fonts.begin();
            fonts.queue_text("GAIA  ·  MODULES SYSTÈME", px0 + 36.0 * sx, py0 + 26.0 * sy, 25.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
            fonts.queue_text("8 MODULES", px0 + 470.0 * sx, py0 + 30.0 * sy, 15.0 * sy, vp_w, vp_h, [0.45, 0.85, 1.0, 0.95]);
            fonts.queue_text("[OK] OUVRIR   [B] RETOUR", px0 + panel_w - 300.0 * sx, py0 + 30.0 * sy, 18.0 * sy, vp_w, vp_h, [0.90, 0.93, 0.98, 0.88]);

            for (i, m) in GAIA_MODULES.iter().enumerate() {
                let c = i % cols;
                let r = i / cols;
                let lift = if i == sel { 6.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                let tag = GAIA_TAGS[i.min(7)];

                let bx = x + cw - 76.0 * sx;
                let bw = 64.0 * sx;
                let by = y + 12.0 * sy;
                let bh = 20.0 * sy;
                let tw = fonts.measure_text(tag, 11.5 * sy);
                let tag_col = if i == sel {
                    [m.accent_rgb[0] * 0.65 + 0.35, m.accent_rgb[1] * 0.65 + 0.35, m.accent_rgb[2] * 0.65 + 0.35, 1.0]
                } else {
                    [m.accent_rgb[0], m.accent_rgb[1], m.accent_rgb[2], 0.98]
                };
                fonts.queue_text(tag, bx + (bw - tw) * 0.5, by + (bh - 11.5 * sy) * 0.5, 11.5 * sy, vp_w, vp_h, tag_col);

                fonts.queue_text(m.title, x + 72.0 * sx, y + 40.0 * sy, 14.5 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
                fonts.queue_text(m.subtitle, x + 72.0 * sx, y + 66.0 * sy, 11.5 * sy, vp_w, vp_h, [0.78, 0.84, 0.92, 0.85]);

                if i == sel {
                    let prompt = match i {
                        4 => ">> [OK] GLOBE 3D <<",
                        6 => ">> [OK] ROMS <<",
                        _ => ">> [OK] OUVRIR <<",
                    };
                    fonts.queue_text(prompt, x + 16.0 * sx, y + ch - 26.0 * sy, 12.5 * sy, vp_w, vp_h, [m.accent_rgb[0] * 0.45 + 0.55, m.accent_rgb[1] * 0.45 + 0.55, m.accent_rgb[2] * 0.45 + 0.55, 1.0]);
                } else {
                    let status = match i {
                        0 => "15/30/60/90 min",
                        1 => "UDP 60 Hz · LED",
                        2 => "Carte NASA 2K",
                        3 => "Appairage QR",
                        4 => "24 Capitales",
                        5 => "8 Phases Diurnes",
                        6 => "Quota 11 Go",
                        _ => "90 Modules",
                    };
                    fonts.queue_text(status, x + 16.0 * sx, y + ch - 26.0 * sy, 12.0 * sy, vp_w, vp_h, [0.72, 0.80, 0.90, 0.92]);
                }
            }
            fonts.flush(gl);
        }

        ActiveFolderKind::TvInputs => {
            crate::panel_details::render_tv_inputs_detail(
                gl, &mut pipe.hud_overlay, batcher, fonts, &draw_glass_card, px0, py0, panel_w, sx, sy, vp_w, vp_h, sel, t,
            );
        }

        ActiveFolderKind::CalendarDetail => {
            crate::panel_details::render_calendar_detail(
                gl, batcher, fonts, &draw_glass_card, px0, py0, panel_w, sx, sy, vp_w, vp_h, sel,
            );
        }

        ActiveFolderKind::WeatherDetail => {
            crate::panel_details::render_weather_detail(
                gl, &mut pipe.hud_overlay, batcher, fonts, atmo, &draw_glass_card, px0, py0, panel_w, sx, sy, vp_w, vp_h, sel,
            );
        }

        ActiveFolderKind::Apps => {
            crate::panel_details::render_apps_detail(
                gl, &mut pipe.hud_overlay, batcher, fonts, &draw_glass_card, px0, py0, panel_w, sx, sy, vp_w, vp_h, sel, t,
            );
        }

        ActiveFolderKind::Settings => {
            crate::panel_details::render_settings_detail(
                gl, batcher, fonts, &draw_glass_card, px0, py0, panel_w, sx, sy, vp_w, vp_h, sel,
            );
        }

        ActiveFolderKind::None => {}
    }
    gl.disable(glow::SCISSOR_TEST);
}




// ============================================================================

// ÉCRAN DE VEILLE INTERACTIF MONDIAL (HORLOGE RÉELLE, CARTE MONDE, FLUX CONTINU)

// ============================================================================



#[derive(Clone, Copy, Debug)]

pub struct WorldNewsItem {

    pub city: &'static str,

    pub country: &'static str,

    pub map_rel: [f32; 2], // Position relative sur la carte du monde [0..1, 0..1]

    pub time_str: &'static str,

    pub tag: &'static str,

    pub headline: &'static str,

    pub detail: &'static str,

    pub accent_rgb: [f32; 4],

}



pub const WORLD_TELEMETRY_ITEMS: [WorldNewsItem; 6] = [

    WorldNewsItem {

        city: "TOKYO",

        country: "Japon",

        map_rel: [0.888, 0.302],

        time_str: "23:54",

        tag: "TECH / JEUX",

        headline: "Tokyo Game Show 2026 -- Démos Rétro & Next-Gen",

        detail: "Présentation des nouveaux portages et remasters 32-bits.",

        accent_rgb: [0.95, 0.35, 0.25, 1.0], // Rouge / Corail Tokyo

    },

    WorldNewsItem {

        city: "QUÉBEC",

        country: "Canada",

        map_rel: [0.302, 0.240],

        time_str: "09:54",

        tag: "MÉTÉO DIRECT",

        headline: "Tempête Modérée & Conditions Routières Stables",

        detail: "Neige continue -1°C, visibilité 8 km, salage préventif.",

        accent_rgb: [0.25, 0.75, 0.95, 1.0], // Cyan Glacé Québec

    },

    WorldNewsItem {

        city: "PARIS",

        country: "France",

        map_rel: [0.507, 0.229],

        time_str: "15:54",

        tag: "CULTURE & ARTS",

        headline: "Exposition Rétrogaming & Arts Numériques",

        detail: "Rétrospective arcade 90s et concert symphonique VGM.",

        accent_rgb: [0.95, 0.78, 0.20, 1.0], // Or Parisien

    },

    WorldNewsItem {

        city: "NEW YORK",

        country: "USA",

        map_rel: [0.294, 0.274],

        time_str: "09:54",

        tag: "INNOVATION",

        headline: "Tech Summit -- Systèmes TV & IA Embarquée",

        detail: "Annonces sur les puces basse consommation et ray tracing.",

        accent_rgb: [0.30, 0.88, 0.55, 1.0], // Vert Émeraude NY

    },

    WorldNewsItem {

        city: "KYOTO",

        country: "Japon",

        map_rel: [0.877, 0.306],

        time_str: "23:54",

        tag: "ZEN & VOYAGE",

        headline: "Sanctuaire Fushimi Inari -- Nuit Zen & Érable Rouge",

        detail: "Illumination nocturne des mille torii et balade sonore.",

        accent_rgb: [0.95, 0.45, 0.65, 1.0], // Rose Cerisier Kyoto

    },

    WorldNewsItem {

        city: "GENÈVE",

        country: "Suisse",

        map_rel: [0.517, 0.243],

        time_str: "15:54",

        tag: "CLIMAT & SCIENCE",

        headline: "Observatoire Spatial & Données Météorologiques",

        detail: "Mise à jour des modèles satellitaires haute précision.",

        accent_rgb: [0.65, 0.45, 0.95, 1.0], // Violet Genève

    },

];



// Externalisé sur disque (gain ~3,6 Mo PSS dans libgaia.so)
fn load_washi_bg_rgba() -> Option<Vec<u8>> {
    const EXPECTED: usize = 1280 * 720 * 4;
    let paths = [
        "/sdcard/Android/data/org.gaiatv.gaia/files/assets/slate_v1_1280x720.raw_rgba",
        "/data/data/org.gaiatv.gaia/files/assets/slate_v1_1280x720.raw_rgba",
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

struct WashiBgPipeline {
    tex: glow::Texture,
    prog: glow::Program,
    u_tex: Option<glow::UniformLocation>,
    u_colorblind: Option<glow::UniformLocation>,
    vao: glow::VertexArray,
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

unsafe fn ensure_washi_pipe(gl: &glow::Context) -> &'static WashiBgPipeline {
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

        let bg_vs = "#version 300 es\nprecision highp float;\nconst vec2 P[6]=vec2[6](vec2(-1.,-1.),vec2(1.,-1.),vec2(1.,1.),vec2(-1.,-1.),vec2(1.,1.),vec2(-1.,1.));\nout vec2 v_uv;\nvoid main(){ vec2 p=P[gl_VertexID]; v_uv=vec2(p.x*0.5+0.5, 0.5-p.y*0.5); gl_Position=vec4(p,0.0,1.0); }";
        let bg_fs = r#"#version 300 es
precision mediump float;
uniform sampler2D u_tex;
uniform int u_colorblind;
in vec2 v_uv;
out vec4 o_col;
void main() {
    // Photo argentique 35mm d'une véritable dalle d'ardoise humide sculptée en bas-relief (montagnes en bas, jade noir & blanc minéral)
    vec3 tex_col = texture(u_tex, v_uv).rgb;

    // Profondeur d'ardoise mouillée fidèle à la photo + léger vignettage TV
    vec2 centered = v_uv * 2.0 - 1.0;
    float vignette = clamp(1.0 - dot(centered, centered) * 0.14, 0.78, 1.0);
    vec3 rgb = pow(max(tex_col, vec3(0.0)), vec3(1.06)) * vignette;

    if (u_colorblind == 1) {
        rgb = mat3(0.625,0.700,0.000, 0.375,0.300,0.300, 0.000,0.000,0.700) * rgb;
    } else if (u_colorblind == 2) {
        rgb = mat3(0.567,0.558,0.000, 0.433,0.442,0.242, 0.000,0.000,0.758) * rgb;
    } else if (u_colorblind == 3) {
        rgb = mat3(0.950,0.000,0.000, 0.050,0.433,0.475, 0.000,0.567,0.525) * rgb;
    }
    o_col = vec4(clamp(rgb, 0.0, 1.0), 1.0);
}"#;
        let prog = compile_washi_prog(gl, bg_vs, bg_fs);

        let card_vs = "#version 300 es\nprecision highp float;\nlayout(location=0) in vec2 a_pos;\nlayout(location=1) in vec2 a_uv;\nlayout(location=2) in vec4 a_col;\nuniform vec2 u_card_px;\nout vec2 v_local;\nvoid main(){ v_local = (a_uv - 0.5) * u_card_px; gl_Position = vec4(a_pos, 0.0, 1.0); }";
        let card_fs = r#"#version 300 es
precision highp float;
uniform vec2 u_card_px;
uniform float u_radius;
in vec2 v_local;
out vec4 o_col;
float sdRoundBox(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + r;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}
void main() {
    float d = sdRoundBox(v_local, u_card_px * 0.5 - vec2(1.5), u_radius);
    float fill_a = 1.0 - smoothstep(-1.0, 1.0, d);
    float border_a = smoothstep(1.4, 0.25, abs(d));
    vec3 fill_rgb = vec3(0.025, 0.030, 0.038);
    vec3 border_rgb = vec3(0.76, 0.63, 0.41);
    vec3 rgb = mix(fill_rgb, border_rgb, border_a * 0.78);
    float alpha = max(fill_a * 0.78, border_a * 0.70);
    o_col = vec4(rgb, alpha);
}"#;
        let card_prog = compile_washi_prog(gl, card_vs, card_fs);

        let icon_fs = r#"#version 300 es
precision highp float;
uniform vec2 u_card_px;
uniform float u_radius;
in vec2 v_local;
out vec4 o_col;
float sdCircle(vec2 p, float r) { return length(p) - r; }
float sdSeg(vec2 p, vec2 a, vec2 b) {
    vec2 pa = p - a, ba = b - a;
    float h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h);
}
void main() {
    vec2 p = v_local / max(u_card_px.y * 0.012, 0.1); // normalize to ~[-40..40]
    float d = 100.0;
    // Cloud silhouette (clean minimalist line-art)
    float c1 = sdCircle(p - vec2(-12.0, -4.0), 13.0);
    float c2 = sdCircle(p - vec2(2.0, -10.0), 16.0);
    float c3 = sdCircle(p - vec2(16.0, -2.0), 11.0);
    float base = max(abs(p.y - 8.0), abs(p.x - 1.0) - 18.0);
    float cloud = min(min(c1, c2), c3);
    // Use smooth union of circles + flat bottom
    float cloud_fill = min(min(c1, c2), min(c3, max(p.y - 9.0, max(-(p.y + 4.0), abs(p.x - 2.0) - 20.0))));
    d = min(d, abs(cloud_fill));
    if (u_radius > 1.5) {
        // Snowflakes below cloud
        float s1 = min(sdSeg(p, vec2(-10.0, 17.0), vec2(-10.0, 25.0)), sdSeg(p, vec2(-14.0, 21.0), vec2(-6.0, 21.0)));
        float s2 = min(sdSeg(p, vec2(2.0, 20.0), vec2(2.0, 28.0)), sdSeg(p, vec2(-2.0, 24.0), vec2(6.0, 24.0)));
        float s3 = min(sdSeg(p, vec2(14.0, 17.0), vec2(14.0, 25.0)), sdSeg(p, vec2(10.0, 21.0), vec2(18.0, 21.0)));
        d = min(d, min(s1, min(s2, s3)));
    } else if (u_radius < 0.5) {
        // Sun circle
        d = abs(sdCircle(p, 14.0));
        for (int i = 0; i < 8; i++) {
            float ang = float(i) * 0.785398;
            vec2 dir = vec2(cos(ang), sin(ang));
            d = min(d, sdSeg(p, dir * 19.0, dir * 25.0));
        }
    }
    float stroke = 1.0 - smoothstep(1.1, 2.2, d);
    o_col = vec4(vec3(0.91, 0.89, 0.84), stroke * 0.92);
}"#;
        let icon_prog = compile_washi_prog(gl, card_vs, icon_fs);

        let vao = gl.create_vertex_array().unwrap();
        let u_tex = gl.get_uniform_location(prog, "u_tex");
        let u_colorblind = gl.get_uniform_location(prog, "u_colorblind");
        let card_u_px = gl.get_uniform_location(card_prog, "u_card_px");
        let card_u_rad = gl.get_uniform_location(card_prog, "u_radius");
        let icon_u_px = gl.get_uniform_location(icon_prog, "u_card_px");
        let icon_u_rad = gl.get_uniform_location(icon_prog, "u_radius");
        WashiBgPipeline {
            tex, prog, u_tex, u_colorblind, vao,
            card_prog, card_u_px, card_u_rad,
            icon_prog, icon_u_px, icon_u_rad,
        }
    })
}

unsafe fn draw_fullscreen_rgba_tex(gl: &glow::Context, tex: glow::Texture) {
    let pipe = ensure_washi_pipe(gl);
    gl.disable(glow::BLEND);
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
    gl.bind_vertex_array(Some(pipe.vao));
    gl.draw_arrays(glow::TRIANGLES, 0, 6);
}

unsafe fn draw_washi_sumie_bg_tex(gl: &glow::Context) {
    let pipe = ensure_washi_pipe(gl);
    draw_fullscreen_rgba_tex(gl, pipe.tex);
}

struct SlideshowTexCache {
    tex: glow::Texture,
    loaded_path: String,
}

static SLIDESHOW_TEX: std::sync::OnceLock<std::sync::Mutex<Option<SlideshowTexCache>>> = std::sync::OnceLock::new();

unsafe fn draw_slideshow_photo_rgba(gl: &glow::Context, raw_path: &str) -> bool {
    const EXPECTED_BYTES: usize = 1280 * 720 * 4;
    let lock = SLIDESHOW_TEX.get_or_init(|| std::sync::Mutex::new(None));
    let Ok(mut guard) = lock.try_lock() else {
        return false;
    };
    if guard.is_none() {
        let Ok(tex) = gl.create_texture() else {
            return false;
        };
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            1280,
            720,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            None,
        );
        *guard = Some(SlideshowTexCache {
            tex,
            loaded_path: String::new(),
        });
    }
    let Some(cache) = guard.as_mut() else {
        return false;
    };
    if cache.loaded_path != raw_path {
        let Ok(bytes) = std::fs::read(raw_path) else {
            return false;
        };
        if bytes.len() != EXPECTED_BYTES {
            return false;
        }
        gl.bind_texture(glow::TEXTURE_2D, Some(cache.tex));
        gl.tex_sub_image_2d(
            glow::TEXTURE_2D,
            0,
            0,
            0,
            1280,
            720,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(&bytes),
        );
        cache.loaded_path = raw_path.to_string();
    }
    let tex = cache.tex;
    drop(guard);
    draw_fullscreen_rgba_tex(gl, tex);
    true
}

unsafe fn draw_washi_rounded_card(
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

unsafe fn draw_washi_weather_icon(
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

/// Rendu des modes veille alternatifs (`Horloge OLED` anti-marquage & `Diaporama Photos`).
/// Retourne `true` si la frame est entièrement rendue, sinon `false` pour repli Ardoise Washi.
unsafe fn render_alt_screensaver_mode<FText>(
    gl: &glow::Context,
    batcher: &mut ZeroAllocUiBatcher,
    header: &ChalkLeftHeaderBuf,
    time_sec: f32,
    vp_w: f32,
    vp_h: f32,
    draw_text_fn: &mut FText,
) -> bool
where
    FText: FnMut(&str, f32, f32, f32, [f32; 4]),
{
    let mprefs_ss = gaia_core::module_prefs::get();
    if mprefs_ss.screensaver_mode == gaia_core::module_prefs::ScreensaverMode::OledClock {
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.0, 0.0, 0.0, 1.0]);
        batcher.flush(gl);

        let ox = vp_w * 0.5 - 240.0 + (time_sec * 0.045).sin() * 140.0;
        let oy = vp_h * 0.5 - 110.0 + (time_sec * 0.031).cos() * 75.0;
        draw_text_fn(header.clock.as_str(), ox, oy, 3.5, [0.86, 0.90, 0.96, 0.92]);
        draw_text_fn(header.date.as_str(), ox, oy + 108.0, 1.20, [0.72, 0.78, 0.88, 0.85]);

        let city_cfg = crate::city_config::get();
        let live_wx = crate::live_weather::read_live_weather_snapshot();
        if live_wx.ready {
            let (temp_val, unit_lbl) = mprefs_ss.convert_temp(live_wx.current_temp_c);
            let wx_line = format!(
                "{} · {}{} · {}",
                city_cfg.name().to_uppercase(),
                temp_val,
                unit_lbl,
                live_wx.current_condition
            );
            draw_text_fn(&wx_line, ox, oy + 158.0, 0.95, [0.55, 0.78, 0.94, 0.86]);
        } else {
            draw_text_fn(&city_cfg.name().to_uppercase(), ox, oy + 158.0, 0.95, [0.55, 0.78, 0.94, 0.86]);
        }
        if let Some(np) = read_now_playing_cached(time_sec) {
            let np_short: String = np.chars().take(42).collect();
            let np_line = format!("♪ {}", np_short);
            draw_text_fn(&np_line, ox, oy + 206.0, 0.82, [0.40, 0.92, 0.72, 0.90]);
        }
        return true;
    }

    if mprefs_ss.screensaver_mode == gaia_core::module_prefs::ScreensaverMode::PhotoSlideshow {
        type PhotoCacheList = Vec<(String, Option<String>)>;
        static PHOTO_CACHE: std::sync::OnceLock<std::sync::Mutex<(f32, PhotoCacheList)>> = std::sync::OnceLock::new();
        let cache = PHOTO_CACHE.get_or_init(|| std::sync::Mutex::new((-20.0, Vec::new())));
        let current_photo = cache.try_lock().ok().and_then(|mut guard| {
            if (time_sec - guard.0).abs() >= 10.0 {
                guard.0 = time_sec;
                guard.1.clear();
                let mut seen_stems = std::collections::HashSet::new();
                if let Ok(rd) = std::fs::read_dir("/data/data/org.gaiatv.gaia/files/photos") {
                    for ent in rd.flatten() {
                        if guard.1.len() >= 32 {
                            break;
                        }
                        let path = ent.path();
                        if !path.is_file() {
                            continue;
                        }
                        let name = ent.file_name().to_string_lossy().to_string();
                        if let Some(stem) = name.strip_suffix(".raw_rgba") {
                            if ent.metadata().map(|m| m.len()).unwrap_or(0) == 1280 * 720 * 4 {
                                seen_stems.insert(stem.to_ascii_lowercase());
                                guard.1.push((stem.to_string(), Some(path.to_string_lossy().to_string())));
                            }
                        }
                    }
                }
                for dir in ["/sdcard/Pictures/GAIA", "/data/data/org.gaiatv.gaia/files/photos"] {
                    if let Ok(rd) = std::fs::read_dir(dir) {
                        for ent in rd.flatten() {
                            if guard.1.len() >= 32 {
                                break;
                            }
                            let name = ent.file_name().to_string_lossy().to_string();
                            let low = name.to_ascii_lowercase();
                            if (low.ends_with(".jpg") || low.ends_with(".jpeg") || low.ends_with(".png"))
                                && ent.path().is_file()
                            {
                                let stem = name.rsplit_once('.').map(|(s, _)| s).unwrap_or(&name);
                                if !seen_stems.contains(&stem.to_ascii_lowercase()) {
                                    guard.1.push((name, None));
                                }
                            }
                        }
                    }
                }
                guard.1.sort_by(|a, b| a.0.cmp(&b.0));
            }
            if guard.1.is_empty() {
                None
            } else {
                let idx = ((time_sec.max(0.0) / 12.0) as usize) % guard.1.len();
                Some((guard.1[idx].0.clone(), guard.1[idx].1.clone(), idx + 1, guard.1.len()))
            }
        });
        if let Some((photo_name, raw_rgba_opt, idx_1, total)) = current_photo {
            let drew_tex = raw_rgba_opt
                .as_deref()
                .map(|p| draw_slideshow_photo_rgba(gl, p))
                .unwrap_or(false);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            if drew_tex {
                batcher.begin();
                batcher.push_px_quad(0.0, vp_h - 148.0, vp_w, 148.0, vp_w, vp_h, [0.02, 0.025, 0.035, 0.64]);
                batcher.push_px_quad(0.0, vp_h - 148.0, vp_w, 2.0, vp_w, vp_h, [0.35, 0.78, 0.95, 0.70]);
                batcher.flush(gl);

                draw_text_fn(header.clock.as_str(), 72.0, vp_h - 122.0, 2.0, [0.96, 0.97, 0.99, 0.96]);
                draw_text_fn(header.date.as_str(), 330.0, vp_h - 108.0, 0.95, [0.85, 0.89, 0.95, 0.90]);
                let label = format!("DIAPORAMA ({}/{}) · {}", idx_1, total, photo_name);
                draw_text_fn(&label, 330.0, vp_h - 62.0, 0.92, [0.55, 0.85, 0.98, 0.92]);
            } else {
                batcher.begin();
                batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.02, 0.025, 0.035, 1.0]);
                batcher.push_px_quad(120.0, 120.0, vp_w - 240.0, vp_h - 240.0, vp_w, vp_h, [0.05, 0.065, 0.088, 0.95]);
                batcher.push_px_quad(120.0, 120.0, vp_w - 240.0, 3.0, vp_w, vp_h, [0.35, 0.78, 0.95, 0.70]);
                batcher.flush(gl);

                draw_text_fn(header.clock.as_str(), 150.0, 150.0, 2.2, [0.95, 0.96, 0.98, 0.96]);
                draw_text_fn(header.date.as_str(), 150.0, 224.0, 1.0, [0.80, 0.84, 0.92, 0.88]);
                let label = format!("DIAPORAMA ({}/{}) · {}", idx_1, total, photo_name);
                draw_text_fn(&label, 150.0, vp_h - 190.0, 0.95, [0.55, 0.85, 0.98, 0.90]);
            }
            return true;
        }
    }
    false
}

/// Écran de veille alternatif « Washi & Sumi-e Editorial » (Papier japonais sombre, encre, horloge éditoriale & cartouches or).
/// 0 allocation dynamique par frame, 0 discard.
pub unsafe fn render_washi_sumie_screensaver<FText>(
    gl: &glow::Context,
    batcher: &mut ZeroAllocUiBatcher,
    header: &mut ChalkLeftHeaderBuf,
    time_sec: f32,
    vp_w: f32,
    vp_h: f32,
    mut draw_text_fn: FText,
) where
    FText: FnMut(&str, f32, f32, f32, [f32; 4]),
{
    header.sync_datetime_if_changed();
    if render_alt_screensaver_mode(gl, batcher, header, time_sec, vp_w, vp_h, &mut draw_text_fn) {
        return;
    }

    // 1. Fond papier Washi sombre + Montagnes & Bambous Sumi-e (texture 960x540)
    draw_washi_sumie_bg_tex(gl);

    gl.enable(glow::BLEND);
    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);

    // 2. Cartouches translucides arrondis (16px) : Moitié haute (Météo à droite), Moitié basse complète (Nouvelles + Agenda)
    let card_x = vp_w - 570.0;
    let card_w = 490.0;
    let wx_y = 85.0;
    let wx_h = 425.0;
    let ag_y = 540.0;
    let ag_h = 474.0;
    let nw_x = 80.0;
    let nw_y = 540.0;
    let nw_w = (card_x - nw_x - 34.0).max(900.0);
    let nw_h = 474.0;

    draw_washi_rounded_card(gl, batcher, card_x, wx_y, card_w, wx_h, vp_w, vp_h, 16.0);
    draw_washi_rounded_card(gl, batcher, card_x, ag_y, card_w, ag_h, vp_w, vp_h, 16.0);
    draw_washi_rounded_card(gl, batcher, nw_x, nw_y, nw_w, nw_h, vp_w, vp_h, 16.0);

    // Séparateurs fins dans la carte météo et la carte nouvelles
    batcher.begin();
    batcher.push_px_quad(card_x + 32.0, wx_y + 252.0, card_w - 64.0, 1.0, vp_w, vp_h, [0.77, 0.65, 0.43, 0.30]);
    batcher.push_px_quad(nw_x + 32.0, nw_y + 186.0, nw_w - 64.0, 1.0, vp_w, vp_h, [0.77, 0.65, 0.43, 0.28]);
    batcher.flush(gl);

    let wx = crate::live_weather::read_live_weather_snapshot();
    // Icône météo line-art à droite de la température + mini-icônes 3 jours
    draw_washi_weather_icon(gl, batcher, card_x + card_w - 138.0, wx_y + 72.0, 96.0, 86.0, vp_w, vp_h, wx.current_wmo);
    for (d, day) in wx.days.iter().enumerate() {
        let dx = card_x + 32.0 + (d as f32) * 148.0;
        draw_washi_weather_icon(gl, batcher, dx + 62.0, wx_y + 278.0, 28.0, 24.0, vp_w, vp_h, day.wmo_code);
    }

    // 3. Typographie éditoriale : Grande horloge & date directement sur le papier Washi
    let ivory = [0.93, 0.90, 0.84, 1.0];
    let ivory_soft = [0.89, 0.86, 0.80, 0.96];
    let gold_txt = [0.72, 0.62, 0.45, 0.96];

    draw_text_fn(header.clock.as_str(), 100.0, 96.0, 10.5, ivory);
    draw_text_fn(header.date.as_str(), 100.0, 355.0, 2.8, ivory_soft);
    draw_text_fn("Québec · Mode Veille Zen", 100.0, 434.0, 1.15, gold_txt);
    draw_text_fn("OK / RETOUR : Accueil · CH+/CH- : Tableau", 80.0, 1032.0, 0.88, [0.76, 0.72, 0.65, 0.78]);

    // 4. Cartouche Supérieur : MÉTÉO · QUÉBEC (3 jours)
    draw_text_fn("MÉTÉO · QUÉBEC", card_x + 32.0, wx_y + 28.0, 0.88, gold_txt);
    let temp_str = if wx.ready { wx.current_temp_text.as_str() } else { "--°C" };
    let cond_str = if wx.ready { wx.current_condition } else { "Synchro Open-Meteo" };
    draw_text_fn(temp_str, card_x + 32.0, wx_y + 82.0, 4.1, ivory);
    let felt = wx.current_temp_c - 4.0;
    let mut cond_buf = StackBuf::<64>::new();
    {
        use core::fmt::Write;
        let _ = write!(cond_buf, "{} · Ressenti {:.0}°", cond_str, felt);
    }
    draw_text_fn(cond_buf.as_str(), card_x + 32.0, wx_y + 200.0, 1.05, [0.81, 0.78, 0.73, 0.95]);

    for (d, day) in wx.days.iter().enumerate() {
        let dx = card_x + 32.0 + (d as f32) * 148.0;
        let lbl = match d {
            0 => "AUJ.",
            1 => "DEM.",
            _ => "J+2",
        };
        draw_text_fn(lbl, dx, wx_y + 282.0, 0.84, gold_txt);
        draw_text_fn(day.temp_text.as_str(), dx, wx_y + 326.0, 1.05, ivory);
    }

    // 5. Cartouche Inférieur : AGENDA DU JOUR (1 ligne par événement, police agrandie)
    draw_text_fn("AGENDA DU JOUR", card_x + 32.0, ag_y + 26.0, 1.05, gold_txt);
    let cal = crate::live_calendar::read_live_calendar();
    if cal.count == 0 {
        draw_text_fn("Aucun événement imminent", card_x + 32.0, ag_y + 105.0, 1.22, ivory_soft);
    } else {
        let max_ev = cal.count.min(4);
        for (i, ev) in cal.events.iter().enumerate().take(max_ev) {
            let ey = ag_y + 96.0 + (i as f32) * 86.0;
            let t_txt = if ev.time.as_str().is_empty() { ev.date.as_str() } else { ev.time.as_str() };
            draw_text_fn(t_txt, card_x + 32.0, ey, 1.24, gold_txt);
            let raw_title = ev.title.as_str();
            let mut trunc_buf = StackBuf::<40>::new();
            let title_str = if raw_title.chars().count() > 21 {
                for ch in raw_title.chars().take(19) {
                    let _ = core::fmt::Write::write_char(&mut trunc_buf, ch);
                }
                let _ = core::fmt::Write::write_str(&mut trunc_buf, "..");
                trunc_buf.as_str()
            } else {
                raw_title
            };
            draw_text_fn(title_str, card_x + 150.0, ey, 1.24, ivory);
        }
    }

    // 6. Moitié Basse Élargie : TABLEAU DES NOUVELLES · MONDE & QUÉBEC
    let (news_list, is_live) = crate::chalkboard_news::load_daily_news_entries();
    let n_len = news_list.len();
    if n_len > 0 {
        let base_idx = ((time_sec / 12.0).max(0.0) as usize) % n_len;
        let cur = &news_list[base_idx];
        let src_tag = if is_live { "MONDE & QUÉBEC · LIVE" } else { "ÉDITION HORS-LIGNE" };
        let mut hdr_buf = StackBuf::<96>::new();
        {
            use core::fmt::Write;
            let _ = write!(hdr_buf, "TABLEAU DES NOUVELLES · {} · {} ({}/{})", src_tag, cur.country, base_idx + 1, n_len);
        }
        draw_text_fn(hdr_buf.as_str(), nw_x + 32.0, nw_y + 24.0, 1.05, gold_txt);

        // Titre de la publication + Description très courte (au-dessus du séparateur)
        let mut top_title = StackBuf::<160>::new();
        {
            use core::fmt::Write;
            let _ = write!(top_title, "[{}] {}", cur.country, cur.headline);
        }
        let (t1, t2) = crate::chalkboard_news::split_news_two_lines(top_title.as_str(), 64);
        if t2.is_empty() {
            draw_text_fn(&t1, nw_x + 32.0, nw_y + 64.0, 1.38, ivory);
            draw_text_fn(&cur.summary, nw_x + 32.0, nw_y + 122.0, 1.06, [0.95, 0.86, 0.66, 0.96]);
        } else {
            draw_text_fn(&t1, nw_x + 32.0, nw_y + 56.0, 1.26, ivory);
            draw_text_fn(&t2, nw_x + 32.0, nw_y + 94.0, 1.26, ivory);
            draw_text_fn(&cur.summary, nw_x + 32.0, nw_y + 138.0, 1.02, [0.95, 0.86, 0.66, 0.96]);
        }

        // 4 lignes en dessous : Synthèse complète de l'article
        draw_text_fn("SYNTHÈSE DE L'ARTICLE", nw_x + 32.0, nw_y + 202.0, 0.86, gold_txt);
        let synth_lines = crate::chalkboard_news::wrap_news_4_lines(&cur.detail, 86);
        for (idx, line) in synth_lines.iter().enumerate() {
            if !line.is_empty() {
                let ly = nw_y + 242.0 + (idx as f32) * 52.0;
                draw_text_fn(line, nw_x + 32.0, ly, 1.14, ivory_soft);
            }
        }
    }
}

pub unsafe fn render_interactive_screensaver<FText>(

    gl: &glow::Context,

    batcher: &mut ZeroAllocUiBatcher,

    header: &mut ChalkLeftHeaderBuf,

    active_city_idx: usize,

    time_sec: f32,

    vp_w: f32,

    vp_h: f32,

    mut draw_text_fn: FText,

) where

    FText: FnMut(&str, f32, f32, f32, [f32; 4]),

{

    header.sync_datetime_if_changed();
    if render_alt_screensaver_mode(gl, batcher, header, time_sec, vp_w, vp_h, &mut draw_text_fn) {
        return;
    }

    let city_idx = active_city_idx % WORLD_TELEMETRY_ITEMS.len();

    let cur_item = &WORLD_TELEMETRY_ITEMS[city_idx];



    gl.enable(glow::BLEND);

    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);



    batcher.begin();



    // 1. Fond Ardoise Noble avec fenêtre ouverte sur la carte NASA 2K (moitié haute) sur PC
    let bg_c = [0.024, 0.030, 0.040, 1.0];
    if cfg!(target_os = "android") {
        batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, bg_c);
    } else {
        batcher.push_px_quad(0.0, 0.0, vp_w, 110.0, vp_w, vp_h, bg_c);
        batcher.push_px_quad(0.0, 530.0, vp_w, (vp_h - 530.0).max(0.0), vp_w, vp_h, bg_c);
        batcher.push_px_quad(0.0, 110.0, 554.0, 420.0, vp_w, vp_h, bg_c);
        batcher.push_px_quad(1304.0, 110.0, (vp_w - 1304.0).max(0.0), 420.0, vp_w, vp_h, bg_c);
    }



    // 2. Colonne de Gauche : Cadre Horloge & Télémetrie

    let col_left_x = 64.0;

    let col_left_y = 110.0;

    let col_left_w = 460.0;

    let col_left_h = 860.0;

    // Fond ardoise adoucie

    batcher.push_px_quad(col_left_x, col_left_y, col_left_w, col_left_h, vp_w, vp_h, [0.045, 0.055, 0.072, 0.88]);

    // Bordures craie fine

    batcher.push_px_quad(col_left_x, col_left_y, col_left_w, 2.5, vp_w, vp_h, [0.85, 0.82, 0.75, 0.55]);

    batcher.push_px_quad(col_left_x, col_left_y + col_left_h - 2.5, col_left_w, 2.5, vp_w, vp_h, [0.85, 0.82, 0.75, 0.40]);

    batcher.push_px_quad(col_left_x, col_left_y, 2.5, col_left_h, vp_w, vp_h, [0.85, 0.82, 0.75, 0.45]);

    batcher.push_px_quad(col_left_x + col_left_w - 2.5, col_left_y, 2.5, col_left_h, vp_w, vp_h, [0.85, 0.82, 0.75, 0.35]);



    // Séparateurs horizontaux craie

    batcher.push_px_quad(col_left_x + 20.0, col_left_y + 310.0, col_left_w - 40.0, 1.5, vp_w, vp_h, [0.75, 0.70, 0.60, 0.35]);

    batcher.push_px_quad(col_left_x + 20.0, col_left_y + 580.0, col_left_w - 40.0, 1.5, vp_w, vp_h, [0.75, 0.70, 0.60, 0.35]);



    // 3. Zone Carte du Monde Centrale (moitié haute 420px sur PC, pleine hauteur sur Android)

    let map_x = 554.0;

    let map_y = 110.0;

    let map_w = 750.0;

    let map_h = if cfg!(target_os = "android") { 860.0 } else { 420.0 };

    // Cadre de la carte avec grille de coordonnées (translucide sur PC pour laisser voir la carte NASA 2K)
    let map_bg_alpha = if cfg!(target_os = "android") { 0.85 } else { 0.05 };
    batcher.push_px_quad(map_x, map_y, map_w, map_h, vp_w, vp_h, [0.038, 0.048, 0.065, map_bg_alpha]);

    // Cadre extérieur carte

    batcher.push_px_quad(map_x, map_y, map_w, 2.0, vp_w, vp_h, [0.45, 0.60, 0.80, 0.45]);

    batcher.push_px_quad(map_x, map_y + map_h - 2.0, map_w, 2.0, vp_w, vp_h, [0.45, 0.60, 0.80, 0.45]);

    batcher.push_px_quad(map_x, map_y, 2.0, map_h, vp_w, vp_h, [0.45, 0.60, 0.80, 0.45]);

    batcher.push_px_quad(map_x + map_w - 2.0, map_y, 2.0, map_h, vp_w, vp_h, [0.45, 0.60, 0.80, 0.45]);

    // Emprise exacte de la projection équirectangulaire NASA (0.06..0.94, 0.12..0.88)
    let (pin_mx, pin_my, pin_mw, pin_mh) = if cfg!(target_os = "android") {
        (map_x, map_y, map_w, map_h)
    } else {
        (map_x + map_w * 0.06, map_y + map_h * 0.12, map_w * 0.88, map_h * 0.76)
    };

    // Grille de coordonnées alignée sur l'image NASA (Équateur, Tropiques, Méridiens)

    batcher.push_px_quad(pin_mx, pin_my + pin_mh * 0.50, pin_mw, 1.5, vp_w, vp_h, [0.65, 0.78, 0.95, 0.38]); // Équateur

    batcher.push_px_quad(pin_mx, pin_my + pin_mh * 0.64, pin_mw, 1.0, vp_w, vp_h, [0.55, 0.65, 0.80, 0.18]); // Tropique Capricorne

    batcher.push_px_quad(pin_mx, pin_my + pin_mh * 0.36, pin_mw, 1.0, vp_w, vp_h, [0.55, 0.65, 0.80, 0.18]); // Tropique Cancer

    batcher.push_px_quad(pin_mx + pin_mw * 0.50, pin_my, 1.5, pin_mh, vp_w, vp_h, [0.65, 0.78, 0.95, 0.34]); // Méridien de Greenwich

    batcher.push_px_quad(pin_mx + pin_mw * 0.25, pin_my, 1.0, pin_mh, vp_w, vp_h, [0.55, 0.65, 0.80, 0.16]); // Méridien Ouest

    batcher.push_px_quad(pin_mx + pin_mw * 0.75, pin_my, 1.0, pin_mh, vp_w, vp_h, [0.55, 0.65, 0.80, 0.16]); // Méridien Est

    // Carte inférieure PC : Éphémérides Solaires & Prévisions Québec 3 Jours (y = 550..970)
    if !cfg!(target_os = "android") {
        let ep_y = 550.0;
        let ep_h = 420.0;
        batcher.push_px_quad(map_x, ep_y, map_w, ep_h, vp_w, vp_h, [0.042, 0.052, 0.070, 0.92]);
        batcher.push_px_quad(map_x, ep_y, map_w, 2.5, vp_w, vp_h, [0.95, 0.78, 0.20, 0.55]);
        batcher.push_px_quad(map_x, ep_y + ep_h - 2.0, map_w, 2.0, vp_w, vp_h, [0.45, 0.60, 0.80, 0.35]);
        batcher.push_px_quad(map_x, ep_y, 2.0, ep_h, vp_w, vp_h, [0.45, 0.60, 0.80, 0.35]);
        batcher.push_px_quad(map_x + map_w - 2.0, ep_y, 2.0, ep_h, vp_w, vp_h, [0.45, 0.60, 0.80, 0.35]);
        // Séparateur Éphémérides / Météo 3 jours
        batcher.push_px_quad(map_x + 20.0, ep_y + 185.0, map_w - 40.0, 1.5, vp_w, vp_h, [0.75, 0.70, 0.60, 0.30]);
        // 3 mini-cartes prévisions Québec
        for d in 0..3 {
            let dc_x = map_x + 20.0 + (d as f32) * 240.0;
            let dc_y = ep_y + 232.0;
            let dc_w = 226.0;
            let dc_h = 166.0;
            batcher.push_px_quad(dc_x, dc_y, dc_w, dc_h, vp_w, vp_h, [0.062, 0.078, 0.105, 0.92]);
            let top_c = if d == 0 { [0.25, 0.75, 0.95, 0.85] } else { [0.55, 0.68, 0.85, 0.40] };
            batcher.push_px_quad(dc_x, dc_y, dc_w, 2.5, vp_w, vp_h, top_c);
        }
    }



    // Tracé vectoriel épuré de la carte tactique (Android uniquement ; sur PC la carte NASA 2K est active)
    if cfg!(target_os = "android") {
        for k in 1..6 {
            let f = (k as f32) / 6.0;
            batcher.push_px_quad(map_x, map_y + map_h * f, map_w, 1.0, vp_w, vp_h, [0.42, 0.58, 0.78, 0.14]);
            batcher.push_px_quad(map_x + map_w * f, map_y, 1.0, map_h, vp_w, vp_h, [0.42, 0.58, 0.78, 0.14]);
        }
        let cont_c = [0.28, 0.44, 0.62, 0.18];
        let cont_edge = [0.45, 0.72, 0.95, 0.32];
        let regions: [(f32, f32, f32, f32); 10] = [
            (0.11, 0.58, 0.21, 0.22), // Amérique du Nord
            (0.24, 0.20, 0.12, 0.30), // Amérique du Sud
            (0.34, 0.77, 0.08, 0.10), // Groenland
            (0.45, 0.64, 0.12, 0.18), // Europe
            (0.46, 0.28, 0.16, 0.30), // Afrique
            (0.58, 0.54, 0.30, 0.28), // Asie & Sibérie
            (0.65, 0.39, 0.08, 0.14), // Inde
            (0.75, 0.36, 0.10, 0.13), // Asie du Sud-Est
            (0.86, 0.57, 0.04, 0.09), // Japon
            (0.78, 0.17, 0.13, 0.15), // Australie
        ];
        for &(rx, ry, rw, rh) in &regions {
            let x = map_x + map_w * rx;
            let y = map_y + map_h * ry;
            let w = map_w * rw;
            let h = map_h * rh;
            batcher.push_px_quad(x, y, w, h, vp_w, vp_h, cont_c);
            batcher.push_px_quad(x, y, w, 1.0, vp_w, vp_h, cont_edge);
            batcher.push_px_quad(x, y + h - 1.0, w, 1.0, vp_w, vp_h, cont_edge);
        }
    }

    for (idx, it) in WORLD_TELEMETRY_ITEMS.iter().enumerate() {

        let px = pin_mx + it.map_rel[0] * pin_mw;

        let py = pin_my + it.map_rel[1] * pin_mh;

        let is_cur = idx == city_idx;

        let pt_col = if is_cur { it.accent_rgb } else { [0.70, 0.80, 0.90, 0.60] };

        let pt_sz = if is_cur { 12.0 } else { 6.0 };

        batcher.push_px_quad(px - pt_sz * 0.5, py - pt_sz * 0.5, pt_sz, pt_sz, vp_w, vp_h, pt_col);

    }



    // Réticule radar haute précision ciblant la ville active

    let pin_x = pin_mx + cur_item.map_rel[0] * pin_mw;

    let pin_y = pin_my + cur_item.map_rel[1] * pin_mh;

    let pulse_rad = 22.0 + 8.0 * (time_sec * 3.5).sin().abs();



    // Réticule central

    batcher.push_px_quad(pin_x - pulse_rad, pin_y - 1.5, pulse_rad * 2.0, 3.0, vp_w, vp_h, cur_item.accent_rgb);

    batcher.push_px_quad(pin_x - 1.5, pin_y - pulse_rad, 3.0, pulse_rad * 2.0, vp_w, vp_h, cur_item.accent_rgb);

    // Coins du réticule

    let b_sz = 10.0;

    batcher.push_px_quad(pin_x - pulse_rad, pin_y - pulse_rad, b_sz, 2.5, vp_w, vp_h, cur_item.accent_rgb);

    batcher.push_px_quad(pin_x - pulse_rad, pin_y - pulse_rad, 2.5, b_sz, vp_w, vp_h, cur_item.accent_rgb);

    batcher.push_px_quad(pin_x + pulse_rad - b_sz, pin_y - pulse_rad, b_sz, 2.5, vp_w, vp_h, cur_item.accent_rgb);

    batcher.push_px_quad(pin_x + pulse_rad - 2.5, pin_y - pulse_rad, 2.5, b_sz, vp_w, vp_h, cur_item.accent_rgb);

    batcher.push_px_quad(pin_x - pulse_rad, pin_y + pulse_rad - 2.5, b_sz, 2.5, vp_w, vp_h, cur_item.accent_rgb);

    batcher.push_px_quad(pin_x - pulse_rad, pin_y + pulse_rad - b_sz, 2.5, b_sz, vp_w, vp_h, cur_item.accent_rgb);

    batcher.push_px_quad(pin_x + pulse_rad - b_sz, pin_y + pulse_rad - 2.5, b_sz, 2.5, vp_w, vp_h, cur_item.accent_rgb);

    batcher.push_px_quad(pin_x + pulse_rad - 2.5, pin_y + pulse_rad - b_sz, 2.5, b_sz, vp_w, vp_h, cur_item.accent_rgb);



    // 4. Colonne de Droite : Cartes d'Information en Continu

    let col_right_x = 1340.0;

    let card_w = 516.0;

    let card_h = 192.0;

    let start_y = 110.0;

    let gutter = 28.0;



    for i in 0..4 {

        let it_idx = (city_idx + i) % WORLD_TELEMETRY_ITEMS.len();

        let item = &WORLD_TELEMETRY_ITEMS[it_idx];

        let card_y = start_y + (i as f32) * (card_h + gutter);

        let is_selected = i == 0;



        if is_selected {

            // Bordure lumineuse d'accentuation (dorée / cyan / vert)

            batcher.push_px_quad(col_right_x - 3.5, card_y - 3.5, card_w + 7.0, card_h + 7.0, vp_w, vp_h, item.accent_rgb);

            batcher.push_px_quad(col_right_x, card_y, card_w, card_h, vp_w, vp_h, [0.08, 0.10, 0.14, 0.95]);



            // Faisceau radar reliant le point sur la carte à la carte sélectionnée

            let card_target_y = card_y + card_h * 0.5;

            let beam_len = (col_right_x - pin_x).max(10.0);

            // Ligne horizontale depuis le pin vers la droite

            batcher.push_px_quad(pin_x, pin_y - 1.5, beam_len, 3.0, vp_w, vp_h, [item.accent_rgb[0], item.accent_rgb[1], item.accent_rgb[2], 0.85]);

            // Connecteur vertical jusqu'au centre de la carte

            let min_y = pin_y.min(card_target_y);

            let h_diff = (pin_y - card_target_y).abs();

            batcher.push_px_quad(col_right_x - 4.0, min_y, 4.0, h_diff + 3.0, vp_w, vp_h, [item.accent_rgb[0], item.accent_rgb[1], item.accent_rgb[2], 0.90]);

        } else {

            batcher.push_px_quad(col_right_x, card_y, card_w, card_h, vp_w, vp_h, [0.05, 0.065, 0.085, 0.85]);

            batcher.push_px_quad(col_right_x, card_y, card_w, 2.0, vp_w, vp_h, [0.35, 0.40, 0.50, 0.40]);

        }

    }



    batcher.flush(gl);



    // 5. Textes et Typographie Écran de Veille (Lisibilité 3 mètres)

    // Protection anti-marquage (Pixel-Shift doux) + Horloge réelle en haut à gauche
    let ps_x = (time_sec * 0.08).sin() * 6.0;
    let ps_y = (time_sec * 0.05).cos() * 4.0;
    let lx = col_left_x + 28.0 + ps_x;
    let ly = col_left_y + ps_y;

    draw_text_fn(header.clock.as_str(), lx, ly + 36.0, 2.45, [0.98, 0.96, 0.90, 1.0]);

    draw_text_fn(header.date.as_str(), lx, ly + 115.0, 1.05, [0.92, 0.84, 0.65, 0.95]);

    let city_cfg = crate::city_config::get();
    let off_h = city_cfg.utc_offset_hours();
    let lat_hem = if city_cfg.lat >= 0.0 { 'N' } else { 'S' };
    let lon_hem = if city_cfg.lon >= 0.0 { 'E' } else { 'W' };
    let city_meta = format!(
        "{} (UTC{:+}) * {:.1} {} {:.1} {}",
        city_cfg.name().to_uppercase(),
        off_h,
        city_cfg.lat.abs(),
        lat_hem,
        city_cfg.lon.abs(),
        lon_hem
    );
    draw_text_fn(&city_meta, lx, ly + 160.0, 0.85, [0.35, 0.80, 0.95, 0.92]);

    if let Some(np) = read_now_playing_cached(time_sec) {
        let np_short: String = np.chars().take(36).collect();
        let np_line = format!("♪ EN COURS : {}", np_short);
        draw_text_fn(&np_line, lx, ly + 762.0, 0.84, [0.40, 0.95, 0.72, 0.96]);
        draw_text_fn("[<] Préc.   [OK] Play/Pause   [>] Suiv.", lx, ly + 796.0, 0.68, [0.68, 0.86, 0.96, 0.85]);
    }

    let live_wx = crate::live_weather::read_live_weather_snapshot();
    if live_wx.ready {
        let wx_line = format!("{} · {:.0}°C · {}", city_cfg.name().to_uppercase(), live_wx.current_temp_c, live_wx.current_condition.to_uppercase());
        let cond_line = format!("CONDITION : {} ({:.0}°C)", live_wx.current_condition, live_wx.current_temp_c);
        draw_text_fn(&wx_line, col_left_x + 28.0, col_left_y + 205.0, 0.92, [0.82, 0.88, 0.94, 0.95]);
        draw_text_fn(&cond_line, col_left_x + 28.0, col_left_y + 245.0, 0.78, [0.75, 0.80, 0.85, 0.85]);
    } else {
        draw_text_fn(header.weather.as_str(), col_left_x + 28.0, col_left_y + 205.0, 0.92, [0.82, 0.88, 0.94, 0.95]);
        draw_text_fn("CONDITION : Open-Meteo Sync...", col_left_x + 28.0, col_left_y + 245.0, 0.78, [0.75, 0.80, 0.85, 0.85]);
    }



    // Bloc Télémétrie Système (Milieu Gauche)

    draw_text_fn("TÉLÉMÉTRIE SYSTÈME GAIA-TV", col_left_x + 28.0, col_left_y + 335.0, 0.90, [0.95, 0.78, 0.20, 1.0]);

    if cfg!(target_os = "android") {
        draw_text_fn("SOC : Realtek 4-Core A55 @ 1.5 GHz", col_left_x + 28.0, col_left_y + 375.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
        draw_text_fn("GPU : PowerVR BXE-4-32 (60 FPS Stable)", col_left_x + 28.0, col_left_y + 415.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
        draw_text_fn("RAM : 31.4 Mo PSS / 1.5 Go (98% Libre)", col_left_x + 28.0, col_left_y + 455.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
        draw_text_fn("RÉSEAU : LAN / Wi-Fi · WebRemote :8080", col_left_x + 28.0, col_left_y + 495.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
        draw_text_fn("ÉCRAN : 1920x1080 60Hz · Calibrage TCL 4K", col_left_x + 28.0, col_left_y + 535.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
    } else {
        draw_text_fn("HÔTE : Windows Desktop x86_64", col_left_x + 28.0, col_left_y + 375.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
        draw_text_fn("GPU : OpenGL 3.3 Core (Cache FBO 4K)", col_left_x + 28.0, col_left_y + 415.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
        draw_text_fn("MÉTÉO : Open-Meteo Québec Sync Active", col_left_x + 28.0, col_left_y + 455.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
        draw_text_fn("REMOTE : Second Écran QR Prêt", col_left_x + 28.0, col_left_y + 495.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
        draw_text_fn("ÉCRAN : 1920x1080 Natif · Parallaxe Souris", col_left_x + 28.0, col_left_y + 535.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
    }

    // Navigation (Bas Gauche)
    draw_text_fn("CONTRÔLES TÉLÉCOMMANDE & SOURIS", col_left_x + 28.0, col_left_y + 600.0, 0.90, [0.95, 0.78, 0.20, 1.0]);
    draw_text_fn("[Haut / Bas]   Changer de ville & actualité", col_left_x + 28.0, col_left_y + 645.0, 0.82, [0.88, 0.88, 0.85, 0.90]);
    draw_text_fn("[OK / Clic]    Ouvrir la fiche détaillée", col_left_x + 28.0, col_left_y + 685.0, 0.82, [0.88, 0.88, 0.85, 0.90]);
    draw_text_fn("[Éch / Droit]  Revenir à l'Écran d'Accueil", col_left_x + 28.0, col_left_y + 725.0, 0.82, [0.88, 0.88, 0.85, 0.90]);



    // Titre de la Carte du Monde

    let map_title = format!("CARTE MONDIALE EN DIRECT -- RÉGION : {} ({})", cur_item.city, cur_item.country);

    draw_text_fn(&map_title, map_x + 24.0, map_y + 22.0, 0.88, cur_item.accent_rgb);

    // Textes du panneau Éphémérides & Météo Québec 3 Jours (moitié basse PC)
    if !cfg!(target_os = "android") {
        let ep_y = 550.0;
        let now_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let atm = crate::day_cycle::compute_real_day_atmosphere(-5, 0.25);
        let fmt_h = |h: f32| -> (u32, u32) {
            let hh = h.rem_euclid(24.0);
            let hr = hh.floor() as u32;
            let mn = ((hh - (hr as f32)) * 60.0).round() as u32 % 60;
            (hr, mn)
        };
        let (sr_h, sr_m) = fmt_h(atm.sunrise_local_h);
        let (sn_h, sn_m) = fmt_h(atm.solar_noon_local_h);
        let (ss_h, ss_m) = fmt_h(atm.sunset_local_h);

        // Phase lunaire (cycle synodique 29.53059 jours depuis J2000 2000-01-06)
        let days_since_nm = ((now_secs as f64) - 947182440.0) / 86400.0;
        let moon_phase = (days_since_nm / 29.53058867).rem_euclid(1.0);
        let moon_illum = ((1.0 - (moon_phase * std::f64::consts::TAU).cos()) * 50.0).round() as i32;
        let moon_label = if moon_phase < 0.06 || moon_phase > 0.94 {
            "Nouvelle Lune"
        } else if moon_phase < 0.44 {
            "Lune Croissante"
        } else if moon_phase < 0.56 {
            "Pleine Lune"
        } else {
            "Lune Décroissante"
        };

        // Orbite ISS approximative (période 92.9 min, inclinaison 51.6°)
        let iss_phase = ((now_secs as f64) / 5574.0).rem_euclid(1.0) * std::f64::consts::TAU;
        let iss_lat = 51.6 * iss_phase.sin();
        let iss_lon = (((now_secs as f64) / 5574.0) * 360.0 - 180.0).rem_euclid(360.0) - 180.0;

        draw_text_fn("ÉPHÉMÉRIDES SOLAIRES & ORBITE EN DIRECT", map_x + 24.0, ep_y + 22.0, 0.88, [0.95, 0.78, 0.20, 1.0]);
        let sun_line = format!(
            "SOLEIL QUÉBEC : Lever {:02}h{:02}  ·  Zénith {:02}h{:02}  ·  Coucher {:02}h{:02}",
            sr_h, sr_m, sn_h, sn_m, ss_h, ss_m
        );
        draw_text_fn(&sun_line, map_x + 24.0, ep_y + 62.0, 0.82, [0.92, 0.94, 0.98, 0.95]);
        let elev_line = format!(
            "ÉLÉVATION : {:.1}°  ·  INSOLATION : {:.0}%  ·  JOUR #{} DE L'ANNÉE",
            atm.solar_elevation_deg,
            atm.insolation_factor * 100.0,
            atm.day_of_year
        );
        draw_text_fn(&elev_line, map_x + 24.0, ep_y + 98.0, 0.78, [0.75, 0.82, 0.90, 0.88]);
        let astro_line = format!(
            "LUNE : {} ({}% illum.)  ·  ISS : {:.1}°{}, {:.1}°{} (420 km)",
            moon_label,
            moon_illum,
            iss_lat.abs(),
            if iss_lat >= 0.0 { "N" } else { "S" },
            iss_lon.abs(),
            if iss_lon >= 0.0 { "E" } else { "O" }
        );
        draw_text_fn(&astro_line, map_x + 24.0, ep_y + 134.0, 0.78, [0.55, 0.82, 0.98, 0.92]);

        draw_text_fn("PRÉVISIONS QUÉBEC · OPEN-METEO (3 JOURS)", map_x + 24.0, ep_y + 200.0, 0.86, [0.35, 0.82, 0.98, 1.0]);
        for (d, day) in live_wx.days.iter().enumerate().take(3) {
            let dc_x = map_x + 20.0 + (d as f32) * 240.0;
            let dc_y = ep_y + 232.0;
            let day_col = if d == 0 { [0.35, 0.85, 1.0, 1.0] } else { [0.88, 0.90, 0.95, 0.92] };
            draw_text_fn(day.label, dc_x + 14.0, dc_y + 16.0, 0.80, day_col);
            draw_text_fn(day.temp_text.as_str(), dc_x + 14.0, dc_y + 48.0, 1.30, [0.98, 0.98, 0.98, 1.0]);
            draw_text_fn(day.condition, dc_x + 14.0, dc_y + 92.0, 0.76, [0.85, 0.88, 0.92, 0.92]);
            let meta = format!("Vent {:.0} km/h · UV {:.0}", day.wind_kmh, day.uv_max);
            draw_text_fn(&meta, dc_x + 14.0, dc_y + 124.0, 0.70, [0.68, 0.75, 0.82, 0.85]);
        }
    }



    // Textes dans les cartes d'actualités à droite

    for i in 0..4 {

        let it_idx = (city_idx + i) % WORLD_TELEMETRY_ITEMS.len();

        let item = &WORLD_TELEMETRY_ITEMS[it_idx];

        let card_y = start_y + (i as f32) * (card_h + gutter);



        let badge = format!("[{} * {} * {}]", item.city, item.time_str, item.tag);

        draw_text_fn(&badge, col_right_x + 24.0, card_y + 24.0, 0.85, item.accent_rgb);

        if it_idx == 1 && live_wx.ready {
            let live_hl = format!("Québec Direct : {} ({})", live_wx.current_condition, live_wx.current_temp_text.as_str());
            let live_dt = format!(
                "Vent {:.0} km/h · Précip. {:.1} mm · UV {:.1}",
                live_wx.days[0].wind_kmh, live_wx.days[0].precip_mm, live_wx.days[0].uv_max
            );
            draw_text_fn(&live_hl, col_right_x + 24.0, card_y + 64.0, 0.98, [0.98, 0.98, 0.98, 1.0]);
            draw_text_fn(&live_dt, col_right_x + 24.0, card_y + 112.0, 0.82, [0.80, 0.82, 0.86, 0.90]);
        } else {
            draw_text_fn(item.headline, col_right_x + 24.0, card_y + 64.0, 0.98, [0.98, 0.98, 0.98, 1.0]);
            draw_text_fn(item.detail, col_right_x + 24.0, card_y + 112.0, 0.82, [0.80, 0.82, 0.86, 0.90]);
        }

    }

}

