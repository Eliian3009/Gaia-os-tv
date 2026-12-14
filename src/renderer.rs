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



#[inline]
pub(crate) fn fmt_stack_str<'a>(buf: &'a mut [u8], args: core::fmt::Arguments<'_>) -> &'a str {
    let mut cur = std::io::Cursor::new(&mut buf[..]);
    let _ = std::io::Write::write_fmt(&mut cur, args);
    let len = cur.position() as usize;
    core::str::from_utf8(&buf[..len]).unwrap_or("")
}

#[derive(Copy, Clone)]
pub struct StackBuf<const N: usize> {
    pub buf: [u8; N],
    pub len: usize,
}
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



pub const SUMI_E_CHALKBOARD_FRAG: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/sumie_chalkboard.frag.glsl"));



pub const FALLBACK_FRAGMENT_SHADER_SRC: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/fallback.frag.glsl"));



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



pub const UI_BATCH_VERT: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/ui_batch.vert.glsl"));



pub const UI_BATCH_FRAG: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/ui_batch.frag.glsl"));



pub struct ZeroAllocUiBatcher {

    pub vao: glow::VertexArray,

    pub vbo: glow::Buffer,

    pub prog: glow::Program,

    pub verts: [UiQuadVertex; MAX_UI_VERTICES],

    pub count: usize,

}



impl ZeroAllocUiBatcher {

    pub fn new(gl: &glow::Context) -> Self {

        // SAFETY: contexte OpenGL/GLES courant sur le thread rendu ; VAO/VBO/program valides.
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




pub const QUAD_VS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/quad.vert.glsl"));



pub const BLIT_FRAG: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/blit.frag.glsl"));





pub const LIVE_LANDSCAPE_FRAG: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/live_landscape.frag.glsl"));



pub const GLASS_CARD_VERT: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/glass_card.vert.glsl"));



// 8.2 Shader Boîtier 3D (Tranche plastique + Reflet balayant)

pub const GAME_BOX_3D_FRAG: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/game_box_3d.frag.glsl"));



pub const GLASS_CARD_FRAG: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/glass_card.frag.glsl"));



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
            crate::paths::ANDROID_DIURNAL_DIR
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

            crate::paths::NOW_PLAYING_PATH

        } else {

            "now_playing.txt"

        };

        if let Ok(s) = std::fs::read_to_string(path) {

            self.now_playing.set_str(s.trim());

        }

    }

}



// Réexports transparents depuis l'architecture modulaire `src/render/` (Lot 10.1)
pub use crate::render::hud::render_live_home_ui;
pub use crate::render::hud_cache::{
    has_now_playing, ASTRO_NIGHT_RED, CALIB_PATTERN_MODE,
};
pub(crate) use crate::render::hud_cache::{
    format_store_banner, read_hdmi_cec_label, read_store_status_parsed,
};
pub use crate::render::modals::{render_folder_modal, render_large_glass_folder_modal};
pub use crate::render::screensaver::{
    render_chalkboard_detail_card, render_chalkboard_left_column, render_interactive_screensaver,
    render_oled_clock_screensaver, render_photo_slideshow_screensaver,
    render_washi_sumie_screensaver, WorldNewsItem, WORLD_TELEMETRY_ITEMS,
};
pub use crate::render::washi::wmo_to_weather_fx;
