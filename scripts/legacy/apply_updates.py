# apply_updates.py
import sys

# 1. Update src/live_weather.rs
with open(r'C:\GAIA-TV\gaia-native\src\live_weather.rs', 'r', encoding='utf-8') as f:
    lw = f.read()

if 'pub current_temp_c: f32,' not in lw:
    lw = lw.replace(
        'pub current_wmo: u16,',
        'pub current_temp_c: f32,\n    pub current_wmo: u16,'
    )
    lw = lw.replace(
        'current_wmo: 3,\n            days: [',
        'current_temp_c: 0.0,\n            current_wmo: 3,\n            days: ['
    )
    target = 'snap.current_temp_text.set_temp_c(cur_temp);'
    replacement = 'snap.current_temp_text.set_temp_c(cur_temp);\n    snap.current_temp_c = extract_f32_after(cur_sec, "\\"temperature_2m\\"").unwrap_or(cur_temp as f32);'
    assert target in lw, "Target not found in live_weather.rs"
    lw = lw.replace(target, replacement)
    with open(r'C:\GAIA-TV\gaia-native\src\live_weather.rs', 'w', encoding='utf-8') as f:
        f.write(lw)
    print("Successfully updated src/live_weather.rs")
else:
    print("src/live_weather.rs already has current_temp_c")

# 2. Update src/solar_globe.rs
with open(r'C:\GAIA-TV\gaia-native\src\solar_globe.rs', 'r', encoding='utf-8') as f:
    sg = f.read()

if 'pub prev_gps_rad: [f32; 2],' not in sg:
    target = 'pub night_dim: f32,\n}'
    replacement = 'pub night_dim: f32,\n    pub prev_gps_rad: [f32; 2],\n    pub arc_progress: f32,\n}'
    assert target in sg, "Target 1 not found in solar_globe.rs"
    sg = sg.replace(target, replacement, 1)

    target_def = 'night_dim: 1.0,\n        }'
    replacement_def = 'night_dim: 1.0,\n            prev_gps_rad: [46.8139_f32.to_radians(), (-71.2080_f32).to_radians()],\n            arc_progress: 1.0,\n        }'
    assert target_def in sg, "Target def not found in solar_globe.rs"
    sg = sg.replace(target_def, replacement_def, 1)

    target_focus = 'pub fn focus_country(&mut self, idx: usize) {\n        let safe_idx = idx % COUNTRIES.len();\n        self.selected_country_idx = safe_idx;\n        let c = &COUNTRIES[safe_idx];'
    replacement_focus = '''pub fn focus_country(&mut self, idx: usize) {
        let safe_idx = idx % COUNTRIES.len();
        let old = &COUNTRIES[self.selected_country_idx % COUNTRIES.len()];
        self.prev_gps_rad = [old.lat_deg.to_radians(), old.lon_deg.to_radians()];
        self.arc_progress = 0.0;
        self.selected_country_idx = safe_idx;
        let c = &COUNTRIES[safe_idx];
        self.beacon_lat_rad = c.lat_deg.to_radians();
        self.beacon_lon_rad = c.lon_deg.to_radians();
        self.beacon_color = [0.35, 0.85, 1.0];
        self.shockwave_t = 0.0;'''
    assert target_focus in sg, "Target focus not found in solar_globe.rs"
    sg = sg.replace(target_focus, replacement_focus, 1)

    target_tick = 'pub fn tick(&mut self, dt: f32) {\n        let dt = dt.clamp(0.0, 0.05);'
    replacement_tick = '''pub fn tick(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        if self.shockwave_t < 1.0 {
            self.shockwave_t = (self.shockwave_t + dt * 1.2).min(1.0);
        }
        if self.arc_progress < 1.0 {
            self.arc_progress = (self.arc_progress + dt * 0.85).min(1.0);
        }'''
    assert target_tick in sg, "Target tick not found in solar_globe.rs"
    sg = sg.replace(target_tick, replacement_tick, 1)

    # Shaders in SOLAR_WORLDMAP_FRAG
    uniforms_target = 'uniform float u_night_dim;        // 1.0 = Jour, 0.72 = Confort nuit salon'
    uniforms_replacement = '''uniform float u_night_dim;        // 1.0 = Jour, 0.72 = Confort nuit salon
uniform vec2  u_prev_gps;         // (lat_rad, lon_rad) point de départ arc géodésique
uniform float u_arc_progress;     // [0.0 .. 1.0] progression de l'arc
uniform vec2  u_target_gps;       // (lat_rad, lon_rad) point d'arrivée'''
    assert uniforms_target in sg, "Uniforms target not found in solar_globe.rs"
    sg = sg.replace(uniforms_target, uniforms_replacement, 1)

    aurora_target = '''// 1) Aurores polaires réalistes (côté nuit, latitudes 64°..78°)
vec3 earth_aurora(vec3 n, float night_mask, float time) {
    float abs_lat = abs(asin(clamp(n.y, -1.0, 1.0)));
    float belt = exp(-pow((abs_lat - 1.22) * 9.5, 2.0));
    float lon = atan(n.z, n.x);
    float curtain = sin(lon * 7.0 + time * 0.45 + sin(lon * 3.0 - time * 0.25) * 2.2);
    float ribbons = smoothstep(0.15, 0.92, curtain * 0.5 + 0.5) * fbm3(n * 8.0 + vec3(0.0, time * 0.12, 0.0));
    vec3 col = mix(vec3(0.10, 0.95, 0.55), vec3(0.55, 0.22, 0.95), smoothstep(1.18, 1.32, abs_lat));
    return col * belt * ribbons * night_mask * 0.85;
}'''

    aurora_replacement = '''vec3 gps_to_unit(vec2 latlon) {
    float cl = cos(latlon.x);
    return vec3(cl * cos(latlon.y), sin(latlon.x), cl * sin(latlon.y));
}

// 1) Aurores boréales & australes animées (côté nuit, ~64°..78° de latitude)
vec3 earth_polar_aurora(vec3 n, float day_factor, float time) {
    float abs_lat = abs(asin(clamp(n.y, -1.0, 1.0)));
    float oval = exp(-pow((abs_lat - 1.21) * 9.0, 2.0)); // Ovale auroral ~69°
    float lon = atan(n.z, n.x);

    float wave = sin(lon * 6.0 + time * 0.42 + sin(lon * 2.5 - time * 0.28) * 2.1);
    float curtains = smoothstep(0.10, 0.92, wave * 0.5 + 0.5)
                   * fbm3(n * 7.5 + vec3(0.0, time * 0.14, 0.0));

    // Dégradé vertical émeraude (basse altitude) -> violet (haute altitude)
    vec3 col = mix(vec3(0.10, 0.96, 0.56), vec3(0.58, 0.24, 0.96), smoothstep(1.16, 1.32, abs_lat));
    float night_mask = 1.0 - smoothstep(0.0, 0.35, day_factor);
    return col * oval * curtains * night_mask * 0.95;
}

// 2) Arc géodésique (grand cercle sphérique) reliant u_prev_gps -> u_target_gps
vec3 geodesic_arc_glow(vec3 n, vec2 from_gps, vec2 to_gps, float prog, float time) {
    vec3 a = gps_to_unit(from_gps);
    vec3 b = gps_to_unit(to_gps);
    float cos_ab = clamp(dot(a, b), -0.9999, 0.9999);
    float total_ang = acos(cos_ab);
    if (total_ang < 0.03) return vec3(0.0);

    // Normale du plan du grand cercle
    vec3 plane_n = normalize(cross(a, b));
    float dist_plane = abs(dot(n, plane_n));

    // Projection de n sur le plan du grand cercle et paramètre angulaire t in [0..1]
    vec3 proj = normalize(n - plane_n * dot(n, plane_n));
    vec3 tang = normalize(cross(plane_n, a));
    float ang_from_a = atan(dot(proj, tang), dot(proj, a));
    if (ang_from_a < 0.0) ang_from_a += 6.2831853;
    float t = ang_from_a / total_ang;

    // Masque strictement entre A et B (jusqu'à la tête du faisceau prog)
    float in_span = smoothstep(-0.02, 0.02, t) * (1.0 - smoothstep(prog, prog + 0.04, t));
    float line = smoothstep(0.014, 0.002, dist_plane) * in_span;

    // Comète lumineuse en tête de trajectoire + impulsions continues le long de l'arc
    float head = exp(-pow((t - prog) * 18.0, 2.0)) * smoothstep(0.030, 0.004, dist_plane) * step(prog, 0.995);
    float pulse = 0.55 + 0.45 * sin(t * 22.0 - time * 6.5);

    vec3 arc_col = mix(vec3(0.25, 0.82, 1.0), vec3(1.0, 0.72, 0.28), t);
    return arc_col * (line * pulse * 0.85 + head * 1.85);
}'''
    assert aurora_target in sg, "Aurora target not found in solar_globe.rs"
    sg = sg.replace(aurora_target, aurora_replacement, 1)

    call_target = '    // Aurores polaires réalistes sur le côté nuit\n    col += earth_aurora(n, night_mask, u_time);'
    call_replacement = '''    // Aurores polaires boréales & australes animées (côté nuit)
    col += earth_polar_aurora(n, day_factor, u_time);

    // Arc géodésique animé (grand cercle) reliant u_prev_gps -> u_target_gps
    col += geodesic_arc_glow(n, u_prev_gps, u_target_gps, u_arc_progress, u_time);'''
    assert call_target in sg, "Call target not found in solar_globe.rs"
    sg = sg.replace(call_target, call_replacement, 1)

    # Renderer struct
    renderer_target = '    u_shockwave_t: Option<glow::UniformLocation>,\n    u_night_dim: Option<glow::UniformLocation>,\n}'
    renderer_replacement = '''    u_shockwave_t: Option<glow::UniformLocation>,
    u_night_dim: Option<glow::UniformLocation>,
    u_prev_gps: Option<glow::UniformLocation>,
    u_arc_progress: Option<glow::UniformLocation>,
    u_target_gps: Option<glow::UniformLocation>,
}'''
    assert renderer_target in sg, "Renderer target not found in solar_globe.rs"
    sg = sg.replace(renderer_target, renderer_replacement, 1)

    new_target = '            u_shockwave_t: gl.get_uniform_location(program, "u_shockwave_t"),\n            u_night_dim: gl.get_uniform_location(program, "u_night_dim"),'
    new_replacement = '''            u_shockwave_t: gl.get_uniform_location(program, "u_shockwave_t"),
            u_night_dim: gl.get_uniform_location(program, "u_night_dim"),
            u_prev_gps: gl.get_uniform_location(program, "u_prev_gps"),
            u_arc_progress: gl.get_uniform_location(program, "u_arc_progress"),
            u_target_gps: gl.get_uniform_location(program, "u_target_gps"),'''
    assert new_target in sg, "New target not found in solar_globe.rs"
    sg = sg.replace(new_target, new_replacement, 1)

    render_target = '''        if let Some(l) = self.u_night_dim.as_ref() {
            gl.uniform_1_f32(Some(l), state.night_dim);
        }'''
    render_replacement = '''        if let Some(l) = self.u_night_dim.as_ref() {
            gl.uniform_1_f32(Some(l), state.night_dim);
        }
        if let Some(l) = self.u_prev_gps.as_ref() {
            gl.uniform_2_f32(Some(l), state.prev_gps_rad[0], state.prev_gps_rad[1]);
        }
        if let Some(l) = self.u_arc_progress.as_ref() {
            gl.uniform_1_f32(Some(l), state.arc_progress);
        }
        if let Some(l) = self.u_target_gps.as_ref() {
            gl.uniform_2_f32(Some(l), state.beacon_lat_rad, state.beacon_lon_rad);
        }'''
    assert render_target in sg, "Render target not found in solar_globe.rs"
    sg = sg.replace(render_target, render_replacement, 1)

    with open(r'C:\GAIA-TV\gaia-native\src\solar_globe.rs', 'w', encoding='utf-8') as f:
        f.write(sg)
    print("Successfully updated src/solar_globe.rs")
else:
    print("src/solar_globe.rs already has prev_gps_rad")

# 3. Update src/lib.rs (continent change in world_bridge triggers geodesic arc)
with open(r'C:\GAIA-TV\gaia-native\src\lib.rs', 'r', encoding='utf-8') as f:
    lib = f.read()

lib_target = '''        let c_pin = crate::world_news_bridge::CONTINENT_PINS[self.world_bridge.active_continent as usize];
        self.shell.solar.beacon_lat_rad = c_pin.lat_deg.to_radians();
        self.shell.solar.beacon_lon_rad = c_pin.lon_deg.to_radians();'''

lib_replacement = '''        let c_pin = crate::world_news_bridge::CONTINENT_PINS[self.world_bridge.active_continent as usize];
        let new_target = [c_pin.lat_deg.to_radians(), c_pin.lon_deg.to_radians()];
        if (self.shell.solar.beacon_lat_rad - new_target[0]).abs() > 1e-4 || (self.shell.solar.beacon_lon_rad - new_target[1]).abs() > 1e-4 {
            self.shell.solar.prev_gps_rad = [self.shell.solar.beacon_lat_rad, self.shell.solar.beacon_lon_rad];
            self.shell.solar.arc_progress = 0.0;
        }
        self.shell.solar.beacon_lat_rad = new_target[0];
        self.shell.solar.beacon_lon_rad = new_target[1];'''

if lib_target in lib:
    lib = lib.replace(lib_target, lib_replacement, 1)
    with open(r'C:\GAIA-TV\gaia-native\src\lib.rs', 'w', encoding='utf-8') as f:
        f.write(lib)
    print("Successfully updated src/lib.rs")
else:
    print("src/lib.rs already updated or target not matched")

# 4. Update src/renderer.rs (GLASS_CARD_FRAG, GlassCardUniforms, render_live_home_ui)
with open(r'C:\GAIA-TV\gaia-native\src\renderer.rs', 'r', encoding='utf-8') as f:
    rend = f.read()

new_glass_frag = r'''pub const GLASS_CARD_FRAG: &str = r#"#version 300 es
precision highp float;

in vec2 v_local_px;   // Coordonnées locales en pixels depuis le centre de la carte
in vec2 v_uv;         // [0..1] sur la carte
in vec4 v_tint;       // Teinte de base RGBA

out vec4 frag_color;

uniform sampler2D u_blur_tex;       // pipe.blur_fbo.tex_blur (480x270 Kawase)
uniform vec2  u_card_px;            // (panel_w, panel_h)
uniform vec2  u_viewport_px;        // (vp_w, vp_h)
uniform float u_radius_px;          // Rayon des coins arrondis (ex. 34.0 * sy)
uniform float u_focus;              // 0.0 = repos, 1.0 = carte sélectionnée
uniform vec2  u_sun_pos_uv;         // Position soleil [0..1] (atmo.sun_pos_uv)
uniform float u_time;               // Temps en secondes
uniform float u_rain_intensity;     // [0.0 .. 1.0] issu d'Open-Meteo WMO
uniform float u_frost_intensity;    // [0.0 .. 1.0] (ex. 1.0 si temp Québec <= -2°C)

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
    float shadow_alpha = smoothstep(26.0, -4.0, d_shadow) * (1.0 - card_alpha) * (0.28 + 0.18 * u_focus);

    // UV écran pour échantillonner le fond flouté (pipe.blur_fbo.tex_blur)
    vec2 screen_uv = gl_FragCoord.xy / max(u_viewport_px, vec2(1.0));

    // 1) Gouttelettes météo réfractives sur la vitre
    float drop_spec = 0.0;
    vec2 drop_offset = rain_glass_refraction(v_local_px, u_time, u_rain_intensity, drop_spec);
    vec2 base_uv = clamp(screen_uv + drop_offset, vec2(0.002), vec2(0.998));

    // 2) Dispersion prismatique (Cauchy) accentuée sur le biseau de la carte
    float edge_zone = smoothstep(-28.0, 0.0, d);
    float disp_px = (1.1 + 2.4 * u_focus) * (0.35 + 0.65 * edge_zone);
    vec2 disp_uv = normalize(v_local_px + vec2(0.001)) * (disp_px / max(u_viewport_px, vec2(1.0)));

    float bg_r = texture(u_blur_tex, clamp(base_uv + disp_uv, vec2(0.0), vec2(1.0))).r;
    float bg_g = texture(u_blur_tex, base_uv).g;
    float bg_b = texture(u_blur_tex, clamp(base_uv - disp_uv, vec2(0.0), vec2(1.0))).b;
    vec3 glass_bg = vec3(bg_r, bg_g, bg_b);

    // 3) Micro-grain de verre sablé (Frosted Noise) + teinte de carte
    float grain = (hash21(floor(gl_FragCoord.xy)) - 0.5) * 0.032;
    vec3 col = mix(glass_bg, v_tint.rgb, clamp(v_tint.a + 0.18, 0.20, 0.68)) + grain;

    // 4) Givre cristallin sur les bords en hiver (Québec < 0°C)
    if (u_frost_intensity > 0.02) {
        float frost_edge = smoothstep(-46.0, -2.0, d);
        float crystal = hash21(floor(v_local_px * 0.45)) * 0.55 + hash21(floor(v_local_px * 0.16)) * 0.45;
        float frost_mask = frost_edge * smoothstep(0.38, 0.82, crystal) * u_frost_intensity;
        col = mix(col, vec3(0.84, 0.93, 1.0), frost_mask * 0.52);
    }

    // 5) Reflet directionnel solaire + éclat des gouttes
    float sun_glint = pow(max(dot(normalize(v_local_px + vec2(0.001)), sun_vec), 0.0), 3.0) * edge_zone;
    col += vec3(1.0, 0.95, 0.86) * (sun_glint * (0.18 + 0.22 * u_focus) + drop_spec * 0.55);

    // 6) Double sertissage Cuivre brossé (extérieur) + Or pâle (intérieur)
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
"#;'''

# Replace GLASS_CARD_FRAG
old_frag_start = rend.find('pub const GLASS_CARD_FRAG: &str =')
old_frag_end = rend.find('#;', old_frag_start) + 2
rend = rend[:old_frag_start] + new_glass_frag + rend[old_frag_end:]

# Replace GlassCardUniforms block
old_uniforms_start = rend.find('pub struct GlassCardUniforms {')
old_uniforms_end = rend.find('pub struct LiveHomePipeline {', old_uniforms_start)

new_uniforms_block = '''pub struct GlassCardUniforms {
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

'''
rend = rend[:old_uniforms_start] + new_uniforms_block + rend[old_uniforms_end:]

# Now inject upload_weather in render_live_home_ui
home_anchor = 'gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));'
home_pos = rend.find(home_anchor)
assert home_pos != -1, "home_anchor not found"

home_injection = '''\n    let weather_temp_c = if weather.ready { weather.current_temp_c } else { 0.0 };
    let frost_intensity = ((0.0 - weather_temp_c) / 8.0).clamp(0.0, 1.0);
    pipe.glass_u.upload_weather(gl, t, weather_rain, frost_intensity);'''

rend = rend[:home_pos + len(home_anchor)] + home_injection + rend[home_pos + len(home_anchor):]

# Now inject in render_large_glass_folder_modal (the second occurrence of pipe.bento.blur_tex[0])
modal_pos = rend.find(home_anchor, home_pos + len(home_anchor) + len(home_injection))
assert modal_pos != -1, "modal_anchor not found"

modal_injection = '''\n    {
        let weather = crate::live_weather::read_live_weather_snapshot();
        let (weather_rain, _, _) = if weather.ready {
            crate::renderer::wmo_to_weather_fx(weather.current_wmo)
        } else {
            (0.0, 0.0, 0.15)
        };
        let weather_temp_c = if weather.ready { weather.current_temp_c } else { 0.0 };
        let frost_intensity = ((0.0 - weather_temp_c) / 8.0).clamp(0.0, 1.0);
        pipe.glass_u.upload_weather(gl, t, weather_rain, frost_intensity);
    }'''

rend = rend[:modal_pos + len(home_anchor)] + modal_injection + rend[modal_pos + len(home_anchor):]

with open(r'C:\GAIA-TV\gaia-native\src\renderer.rs', 'w', encoding='utf-8') as f:
    f.write(rend)
print("Successfully updated src/renderer.rs")
