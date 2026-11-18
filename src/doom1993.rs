use crate::doom1_catalog::{DOOM1_ALL_LEVELS, DOOM1_DEMONS, DOOM1_WEAPONS};
use glow::HasContext;
use std::ffi::CString;
use std::path::Path;

#[link(name = "doom1993")]
extern "C" {
    fn dg_start_full_doom1(iwad_path: *const std::os::raw::c_char, episode: i32, map: i32, skill: i32, give_all: i32);
    fn dg_get_rgba_buffer(out_w: *mut i32, out_h: *mut i32) -> *const u8;
    fn dg_push_key(pressed: i32, doom_key: u8);
}

pub struct Doom1993Engine {
    prog: glow::Program,
    vao: glow::VertexArray,
    tex: glow::Texture,
    launched: bool,
    selected_idx: usize,
    skill: i32,
    idkfa_mode: bool,
    menu_fb: Vec<u8>,
    prev_up: bool,
    prev_down: bool,
    prev_left: bool,
    prev_right: bool,
    prev: [bool; 6],
}

impl Doom1993Engine {
    pub fn new(gl: &glow::Context) -> Self {
        log::info!(
            "GAIA-DOOM1-FULL : {} niveaux, {} classes de demons, {} armes prets.",
            DOOM1_ALL_LEVELS.len(),
            DOOM1_DEMONS.len(),
            DOOM1_WEAPONS.len()
        );
        unsafe {
            let vs = gl.create_shader(glow::VERTEX_SHADER).unwrap();
            gl.shader_source(vs, "#version 300 es\nlayout(location=0) in vec2 p; layout(location=1) in vec2 u; out vec2 uv; void main(){ uv=u; gl_Position=vec4(p,0.0,1.0); }");
            gl.compile_shader(vs);
            let fs = gl.create_shader(glow::FRAGMENT_SHADER).unwrap();
            gl.shader_source(fs, "#version 300 es\nprecision mediump float; in vec2 uv; uniform sampler2D s; out vec4 c; void main(){ c=texture(s,uv); }");
            gl.compile_shader(fs);
            let prog = gl.create_program().unwrap();
            gl.attach_shader(prog, vs);
            gl.attach_shader(prog, fs);
            gl.link_program(prog);

            let quad: [f32; 24] = [
                -1.0, -1.0, 0.0, 1.0,  1.0, -1.0, 1.0, 1.0,  1.0, 1.0, 1.0, 0.0,
                -1.0, -1.0, 0.0, 1.0,  1.0,  1.0, 1.0, 0.0, -1.0, 1.0, 0.0, 0.0,
            ];
            let vao = gl.create_vertex_array().unwrap();
            let vbo = gl.create_buffer().unwrap();
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(&quad), glow::STATIC_DRAW);
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);

            let tex = gl.create_texture().unwrap();
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA as i32, 640, 400, 0, glow::RGBA, glow::UNSIGNED_BYTE, None);

            Self {
                prog,
                vao,
                tex,
                launched: false,
                selected_idx: 0,
                skill: 3, // Hurt Me Plenty
                idkfa_mode: true,
                menu_fb: vec![0u8; 640 * 400 * 4],
                prev_up: false,
                prev_down: false,
                prev_left: false,
                prev_right: false,
                prev: [false; 6],
            }
        }
    }

    pub fn tick_and_draw(&mut self, gl: &glow::Context, up: bool, down: bool, left: bool, right: bool, ok: bool, fire: bool) {
        if !self.launched {
            if up && !self.prev_up {
                self.selected_idx = if self.selected_idx == 0 { DOOM1_ALL_LEVELS.len() - 1 } else { self.selected_idx - 1 };
            }
            if down && !self.prev_down {
                self.selected_idx = (self.selected_idx + 1) % DOOM1_ALL_LEVELS.len();
            }
            if left && !self.prev_left {
                self.selected_idx = self.selected_idx.saturating_sub(9);
            }
            if right && !self.prev_right {
                self.selected_idx = (self.selected_idx + 9).min(DOOM1_ALL_LEVELS.len() - 1);
            }
            self.prev_up = up;
            self.prev_down = down;
            self.prev_left = left;
            self.prev_right = right;

            if ok || fire {
                let lvl = DOOM1_ALL_LEVELS[self.selected_idx];
                let wad = if Path::new("/sdcard/Android/data/org.gaiatv.gaia/files/wads/DOOM.WAD").exists() {
                    "/sdcard/Android/data/org.gaiatv.gaia/files/wads/DOOM.WAD"
                } else {
                    "/sdcard/Android/data/org.gaiatv.gaia/files/wads/freedoom1.wad"
                };
                let c_wad = CString::new(wad).unwrap();
                let ep = lvl.episode;
                let mp = lvl.map;
                let sk = self.skill;
                let all = if self.idkfa_mode { 1 } else { 0 };

                std::thread::spawn(move || unsafe {
                    dg_start_full_doom1(c_wad.as_ptr(), ep, mp, sk, all);
                });
                log::info!("GAIA-DOOM1-WARP : {} - {} (Skill {}, IDKFA={})", lvl.code, lvl.title, sk, all);
                self.launched = true;
                return;
            }

            self.render_level_selector(gl);
            return;
        }

        let keys = [(up, 0xad), (down, 0xaf), (left, 0xac), (right, 0xae), (ok, 13), (fire, 0xa3)];
        unsafe {
            for (i, &(st, code)) in keys.iter().enumerate() {
                if st != self.prev[i] {
                    dg_push_key(st as i32, code);
                    if i == 4 { dg_push_key(st as i32, 0xa2); }
                    self.prev[i] = st;
                }
            }
            let mut w = 0;
            let mut h = 0;
            let ptr = dg_get_rgba_buffer(&mut w, &mut h);
            if ptr.is_null() || w <= 0 || h <= 0 { return; }
            let buf = std::slice::from_raw_parts(ptr, (w * h * 4) as usize);
            self.blit_640x400(gl, buf);
        }
    }

    fn blit_640x400(&self, gl: &glow::Context, buf: &[u8]) {
        unsafe {
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::SCISSOR_TEST);
            gl.clear_color(0.24, 0.05, 0.05, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.use_program(Some(self.prog));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.tex));
            gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, 640, 400, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(buf));
            gl.bind_vertex_array(Some(self.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
        }
    }

    fn render_level_selector(&mut self, gl: &glow::Context) {
        for y in 0..400usize {
            for x in 0..640usize {
                let idx = (y * 640 + x) * 4;
                let seam = (x % 32 == 0) || (y % 16 == 0);
                let (r, g, b) = if seam { (22, 6, 6) } else { (62, 14, 12) };
                self.menu_fb[idx] = r;
                self.menu_fb[idx + 1] = g;
                self.menu_fb[idx + 2] = b;
                self.menu_fb[idx + 3] = 255;
            }
        }

        let cur = DOOM1_ALL_LEVELS[self.selected_idx];
        let ep_name = match cur.episode {
            1 => "EP 1: KNEE-DEEP IN THE DEAD",
            2 => "EP 2: THE SHORES OF HELL",
            3 => "EP 3: INFERNO",
            _ => "EP 4: THY FLESH CONSUMED",
        };

        self.draw_text(40, 18, "DOOM I FULL - 36 NIVEAUX + DEMONS + ARMES", [255, 205, 50]);
        self.draw_text(40, 38, ep_name, [255, 110, 80]);
        self.draw_text(40, 56, "HAUT/BAS: CARTE  GAUCHE/DROITE: EPISODE  OK: WARP", [180, 180, 190]);

        let page_start = (self.selected_idx / 9) * 9;
        for row in 0..9usize {
            let idx = page_start + row;
            if idx >= DOOM1_ALL_LEVELS.len() { break; }
            let lvl = DOOM1_ALL_LEVELS[idx];
            let is_sel = idx == self.selected_idx;
            let y0 = 82 + row * 33;

            for y in y0..(y0 + 28) {
                for x in 36..604 {
                    let p = (y * 640 + x) * 4;
                    let (r, g, b) = if is_sel { (130, 26, 20) } else { (32, 10, 10) };
                    self.menu_fb[p] = r;
                    self.menu_fb[p + 1] = g;
                    self.menu_fb[p + 2] = b;
                    self.menu_fb[p + 3] = 255;
                }
            }

            if is_sel {
                self.draw_text(44, y0 + 7, ">>", [255, 225, 60]);
            }
            let col = if is_sel { [255, 248, 235] } else { [205, 155, 145] };
            self.draw_text(76, y0 + 7, lvl.code, [255, 190, 70]);
            self.draw_text(142, y0 + 7, lvl.title, col);
        }

        let buf_copy = self.menu_fb.clone();
        self.blit_640x400(gl, &buf_copy);
    }

    fn draw_text(&mut self, x0: usize, y0: usize, text: &str, col: [u8; 3]) {
        for (ci, ch) in text.bytes().enumerate() {
            let gx = x0 + ci * 11;
            if gx + 10 >= 640 { break; }
            let glyph = Self::glyph_5x7(ch);
            for r in 0..7usize {
                for c in 0..5usize {
                    if ((glyph[r] >> (4 - c)) & 1) != 0 {
                        for dy in 0..2 {
                            for dx in 0..2 {
                                let px = gx + c * 2 + dx;
                                let py = y0 + r * 2 + dy;
                                if px < 640 && py < 400 {
                                    let idx = (py * 640 + px) * 4;
                                    self.menu_fb[idx] = col[0];
                                    self.menu_fb[idx + 1] = col[1];
                                    self.menu_fb[idx + 2] = col[2];
                                    self.menu_fb[idx + 3] = 255;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn glyph_5x7(ch: u8) -> [u8; 7] {
        match ch {
            b'A' => [0x0E,0x11,0x11,0x1F,0x11,0x11,0x11],
            b'B' => [0x1E,0x11,0x11,0x1E,0x11,0x11,0x1E],
            b'C' => [0x0E,0x11,0x10,0x10,0x10,0x11,0x0E],
            b'D' => [0x1C,0x12,0x11,0x11,0x11,0x12,0x1C],
            b'E' => [0x1F,0x10,0x10,0x1E,0x10,0x10,0x1F],
            b'F' => [0x1F,0x10,0x10,0x1E,0x10,0x10,0x10],
            b'G' => [0x0E,0x11,0x10,0x17,0x11,0x11,0x0F],
            b'H' => [0x11,0x11,0x11,0x1F,0x11,0x11,0x11],
            b'I' => [0x0E,0x04,0x04,0x04,0x04,0x04,0x0E],
            b'K' => [0x11,0x12,0x14,0x18,0x14,0x12,0x11],
            b'L' => [0x10,0x10,0x10,0x10,0x10,0x10,0x1F],
            b'M' => [0x11,0x1B,0x15,0x15,0x11,0x11,0x11],
            b'N' => [0x11,0x11,0x19,0x15,0x13,0x11,0x11],
            b'O' => [0x0E,0x11,0x11,0x11,0x11,0x11,0x0E],
            b'P' => [0x1E,0x11,0x11,0x1E,0x10,0x10,0x10],
            b'R' => [0x1E,0x11,0x11,0x1E,0x14,0x12,0x11],
            b'S' => [0x0F,0x10,0x10,0x0E,0x01,0x01,0x1E],
            b'T' => [0x1F,0x04,0x04,0x04,0x04,0x04,0x04],
            b'U' => [0x11,0x11,0x11,0x11,0x11,0x11,0x0E],
            b'V' => [0x11,0x11,0x11,0x11,0x11,0x0A,0x04],
            b'W' => [0x11,0x11,0x11,0x15,0x15,0x1B,0x11],
            b'X' => [0x11,0x11,0x0A,0x04,0x0A,0x11,0x11],
            b'Y' => [0x11,0x11,0x0A,0x04,0x04,0x04,0x04],
            b'0' => [0x0E,0x11,0x13,0x15,0x19,0x11,0x0E],
            b'1' => [0x04,0x0C,0x04,0x04,0x04,0x04,0x0E],
            b'2' => [0x0E,0x11,0x01,0x02,0x04,0x08,0x1F],
            b'3' => [0x1F,0x02,0x04,0x02,0x01,0x11,0x0E],
            b'4' => [0x02,0x06,0x0A,0x12,0x1F,0x02,0x02],
            b'5' => [0x1F,0x10,0x1E,0x01,0x01,0x11,0x0E],
            b'6' => [0x06,0x08,0x10,0x1E,0x11,0x11,0x0E],
            b'7' => [0x1F,0x01,0x02,0x04,0x08,0x08,0x08],
            b'8' => [0x0E,0x11,0x11,0x0E,0x11,0x11,0x0E],
            b'9' => [0x0E,0x11,0x11,0x0F,0x01,0x02,0x0C],
            b'-' => [0x00,0x00,0x00,0x1F,0x00,0x00,0x00],
            b':' => [0x00,0x04,0x04,0x00,0x04,0x04,0x00],
            b'.' => [0x00,0x00,0x00,0x00,0x00,0x0C,0x0C],
            b'/' => [0x01,0x02,0x02,0x04,0x08,0x08,0x10],
            b'+' => [0x00,0x04,0x04,0x1F,0x04,0x04,0x00],
            b'>' => [0x10,0x08,0x04,0x02,0x04,0x08,0x10],
            b'(' => [0x02,0x04,0x08,0x08,0x08,0x04,0x02],
            b')' => [0x08,0x04,0x02,0x02,0x02,0x04,0x08],
            _    => [0x00,0x00,0x00,0x00,0x00,0x00,0x00],
        }
    }
}