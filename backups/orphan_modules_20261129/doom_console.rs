use glow::HasContext;
use std::ffi::CString;
use std::path::Path;

#[link(name = "doom1993")]
extern "C" {
    fn dg_start_campaign(iwad_path: *const std::os::raw::c_char, arg1: i32, arg2: i32, is_doom2: i32, skill: i32, idkfa: i32);
    fn dg_get_rgba_buffer(out_w: *mut i32, out_h: *mut i32) -> *const u8;
    fn dg_push_key(pressed: i32, doom_key: u8);
}

struct CampaignEntry {
    title: &'static str,
    subtitle: &'static str,
    wad: &'static str,
    is_doom2: bool,
    arg1: i32,
    arg2: i32,
}

const CAMPAIGNS: [CampaignEntry; 6] = [
    CampaignEntry { title: "DOOM I : E1M1 HANGAR",       subtitle: "THE ULTIMATE DOOM (DOOM.WAD)",       wad: "/sdcard/Android/data/org.gaiatv.gaia/files/wads/DOOM.WAD",     is_doom2: false, arg1: 1, arg2: 1 },
    CampaignEntry { title: "DOOM I : E2M8 BABEL",        subtitle: "CYBERDEMON BOSS (DOOM.WAD)",         wad: "/sdcard/Android/data/org.gaiatv.gaia/files/wads/DOOM.WAD",     is_doom2: false, arg1: 2, arg2: 8 },
    CampaignEntry { title: "DOOM I : E3M8 DIS",          subtitle: "SPIDER MASTERMIND (DOOM.WAD)",       wad: "/sdcard/Android/data/org.gaiatv.gaia/files/wads/DOOM.WAD",     is_doom2: false, arg1: 3, arg2: 8 },
    CampaignEntry { title: "DOOM II : MAP01 ENTRYWAY",   subtitle: "HELL ON EARTH + SUPER SHOTGUN",      wad: "/sdcard/Android/data/org.gaiatv.gaia/files/wads/DOOM2.WAD",    is_doom2: true,  arg1: 1, arg2: 0 },
    CampaignEntry { title: "FINAL DOOM : PLUTONIA",      subtitle: "THE PLUTONIA EXPERIMENT (MAP01)",    wad: "/sdcard/Android/data/org.gaiatv.gaia/files/wads/PLUTONIA.WAD", is_doom2: true,  arg1: 1, arg2: 0 },
    CampaignEntry { title: "FINAL DOOM : TNT EVILUTION", subtitle: "TNT: EVILUTION (MAP01)",             wad: "/sdcard/Android/data/org.gaiatv.gaia/files/wads/TNT.WAD",      is_doom2: true,  arg1: 1, arg2: 0 },
];

pub struct DoomConsoleEngine {
    prog: glow::Program,
    vao: glow::VertexArray,
    tex: glow::Texture,
    time_loc: Option<glow::UniformLocation>,
    launched: bool,
    selected: usize,
    tick_time: f32,
    menu_fb: Vec<u8>,
    prev_up: bool,
    prev_down: bool,
    prev: [bool; 6],
}

impl DoomConsoleEngine {
    pub fn new(gl: &glow::Context) -> Self {
        unsafe {
            let vs = gl.create_shader(glow::VERTEX_SHADER).unwrap();
            gl.shader_source(vs, "#version 300 es\nlayout(location=0) in vec2 p; layout(location=1) in vec2 u; out vec2 uv; void main(){ uv=u; gl_Position=vec4(p,0.0,1.0); }");
            gl.compile_shader(vs);

            // Shader CRT + Vignettage + Eclairage dynamique sans instruction discard (TBDR PowerVR)
            let fs = gl.create_shader(glow::FRAGMENT_SHADER).unwrap();
            gl.shader_source(fs, r#"#version 300 es
precision mediump float;
in vec2 uv;
uniform sampler2D s;
uniform float u_time;
out vec4 c;
void main(){
    vec3 col = texture(s, uv).rgb;
    float scan = 0.94 + 0.06 * sin(uv.y * 800.0 + u_time * 12.0);
    vec2 d = uv - 0.5;
    float vig = clamp(1.0 - dot(d, d) * 0.65, 0.55, 1.0);
    c = vec4(col * scan * vig, 1.0);
}"#);
            gl.compile_shader(fs);

            let prog = gl.create_program().unwrap();
            gl.attach_shader(prog, vs);
            gl.attach_shader(prog, fs);
            gl.link_program(prog);
            let time_loc = gl.get_uniform_location(prog, "u_time");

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
                prog, vao, tex, time_loc,
                launched: false,
                selected: 0,
                tick_time: 0.0,
                menu_fb: vec![0u8; 640 * 400 * 4],
                prev_up: false,
                prev_down: false,
                prev: [false; 6],
            }
        }
    }

    pub fn tick_and_draw(&mut self, gl: &glow::Context, up: bool, down: bool, left: bool, right: bool, ok: bool, fire: bool) {
        self.tick_time += 0.041;
        if !self.launched {
            if up && !self.prev_up {
                self.selected = if self.selected == 0 { CAMPAIGNS.len() - 1 } else { self.selected - 1 };
            }
            if down && !self.prev_down {
                self.selected = (self.selected + 1) % CAMPAIGNS.len();
            }
            self.prev_up = up;
            self.prev_down = down;

            if ok || fire {
                let c = &CAMPAIGNS[self.selected];
                let fallback = if c.is_doom2 {
                    "/sdcard/Android/data/org.gaiatv.gaia/files/wads/freedoom2.wad"
                } else {
                    "/sdcard/Android/data/org.gaiatv.gaia/files/wads/freedoom1.wad"
                };
                let path = if Path::new(c.wad).exists() { c.wad } else { fallback };
                let c_path = CString::new(path).unwrap();
                let a1 = c.arg1;
                let a2 = c.arg2;
                let d2 = if c.is_doom2 { 1 } else { 0 };

                std::thread::spawn(move || unsafe {
                    dg_start_campaign(c_path.as_ptr(), a1, a2, d2, 3, 1);
                });
                log::info!("GAIA-CONSOLE-DOOM : Demarrage {} ({})", c.title, path);
                self.launched = true;
                return;
            }
            self.render_menu(gl);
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
            self.blit(gl, buf);
        }
    }

    fn blit(&self, gl: &glow::Context, buf: &[u8]) {
        unsafe {
            gl.disable(glow::DEPTH_TEST);
            gl.use_program(Some(self.prog));
            if let Some(loc) = &self.time_loc {
                gl.uniform_1_f32(Some(loc), self.tick_time);
            }
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.tex));
            gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, 640, 400, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(buf));
            gl.bind_vertex_array(Some(self.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
        }
    }

    fn render_menu(&mut self, gl: &glow::Context) {
        for y in 0..400usize {
            for x in 0..640usize {
                let idx = (y * 640 + x) * 4;
                let seam = (x % 32 == 0) || (y % 16 == 0);
                let (r, g, b) = if seam { (20, 6, 6) } else { (58, 12, 10) };
                self.menu_fb[idx] = r;
                self.menu_fb[idx + 1] = g;
                self.menu_fb[idx + 2] = b;
                self.menu_fb[idx + 3] = 255;
            }
        }
        self.draw_text(44, 18, "GAIA-TV CONSOLE : DOOM I & II NATIF (ARMV7)", [255, 205, 50]);
        self.draw_text(44, 38, "HAUT/BAS : CHOISIR   OK : LANCER AVEC IDKFA", [180, 185, 195]);

        for (i, c) in CAMPAIGNS.iter().enumerate() {
            let y0 = 66 + i * 52;
            let sel = i == self.selected;
            for y in y0..(y0 + 44) {
                for x in 40..600 {
                    let p = (y * 640 + x) * 4;
                    let (r, g, b) = if sel { (135, 24, 18) } else { (30, 10, 10) };
                    self.menu_fb[p] = r;
                    self.menu_fb[p + 1] = g;
                    self.menu_fb[p + 2] = b;
                    self.menu_fb[p + 3] = 255;
                }
            }
            if sel { self.draw_text(48, y0 + 8, ">>", [255, 225, 60]); }
            self.draw_text(80, y0 + 7, c.title, if sel { [255, 248, 235] } else { [200, 150, 140] });
            self.draw_text(80, y0 + 24, c.subtitle, [140, 220, 150]);
        }
        let copy = self.menu_fb.clone();
        self.blit(gl, &copy);
    }

    fn draw_text(&mut self, x0: usize, y0: usize, text: &str, col: [u8; 3]) {
        for (ci, ch) in text.bytes().enumerate() {
            let gx = x0 + ci * 11;
            if gx + 10 >= 640 { break; }
            let g = Self::glyph(ch);
            for r in 0..7usize {
                for c in 0..5usize {
                    if ((g[r] >> (4 - c)) & 1) != 0 {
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

    fn glyph(ch: u8) -> [u8; 7] {
        match ch {
            b'A' => [0x0E,0x11,0x11,0x1F,0x11,0x11,0x11], b'B' => [0x1E,0x11,0x11,0x1E,0x11,0x11,0x1E],
            b'C' => [0x0E,0x11,0x10,0x10,0x10,0x11,0x0E], b'D' => [0x1C,0x12,0x11,0x11,0x11,0x12,0x1C],
            b'E' => [0x1F,0x10,0x10,0x1E,0x10,0x10,0x1F], b'F' => [0x1F,0x10,0x10,0x1E,0x10,0x10,0x10],
            b'G' => [0x0E,0x11,0x10,0x17,0x11,0x11,0x0F], b'H' => [0x11,0x11,0x11,0x1F,0x11,0x11,0x11],
            b'I' => [0x0E,0x04,0x04,0x04,0x04,0x04,0x0E], b'K' => [0x11,0x12,0x14,0x18,0x14,0x12,0x11],
            b'L' => [0x10,0x10,0x10,0x10,0x10,0x10,0x1F], b'M' => [0x11,0x1B,0x15,0x15,0x11,0x11,0x11],
            b'N' => [0x11,0x11,0x19,0x15,0x13,0x11,0x11], b'O' => [0x0E,0x11,0x11,0x11,0x11,0x11,0x0E],
            b'P' => [0x1E,0x11,0x11,0x1E,0x10,0x10,0x10], b'R' => [0x1E,0x11,0x11,0x1E,0x14,0x12,0x11],
            b'S' => [0x0F,0x10,0x10,0x0E,0x01,0x01,0x1E], b'T' => [0x1F,0x04,0x04,0x04,0x04,0x04,0x04],
            b'U' => [0x11,0x11,0x11,0x11,0x11,0x11,0x0E], b'V' => [0x11,0x11,0x11,0x11,0x11,0x0A,0x04],
            b'W' => [0x11,0x11,0x11,0x15,0x15,0x1B,0x11], b'X' => [0x11,0x11,0x0A,0x04,0x0A,0x11,0x11],
            b'Y' => [0x11,0x11,0x0A,0x04,0x04,0x04,0x04], b'0' => [0x0E,0x11,0x13,0x15,0x19,0x11,0x0E],
            b'1' => [0x04,0x0C,0x04,0x04,0x04,0x04,0x0E], b'2' => [0x0E,0x11,0x01,0x02,0x04,0x08,0x1F],
            b'3' => [0x1F,0x02,0x04,0x02,0x01,0x11,0x0E], b'7' => [0x1F,0x01,0x02,0x04,0x08,0x08,0x08],
            b'8' => [0x0E,0x11,0x11,0x0E,0x11,0x11,0x0E], b'-' => [0x00,0x00,0x00,0x1F,0x00,0x00,0x00],
            b':' => [0x00,0x04,0x04,0x00,0x04,0x04,0x00], b'.' => [0x00,0x00,0x00,0x00,0x00,0x0C,0x0C],
            b'/' => [0x01,0x02,0x02,0x04,0x08,0x08,0x10], b'+' => [0x00,0x04,0x04,0x1F,0x04,0x04,0x00],
            b'>' => [0x10,0x08,0x04,0x02,0x04,0x08,0x10], b'(' => [0x02,0x04,0x08,0x08,0x08,0x04,0x02],
            b')' => [0x08,0x04,0x02,0x02,0x02,0x04,0x08], _    => [0x00,0x00,0x00,0x00,0x00,0x00,0x00],
        }
    }
}