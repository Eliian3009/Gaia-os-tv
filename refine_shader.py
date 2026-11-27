new_frag = r'''pub const SOLAR_WORLDMAP_FRAG: &str = r#"#version 300 es
precision highp float;

in vec2 v_uv;
out vec4 frag_color;

uniform sampler2D u_earth_day;    // 1024x512 COMPRESSED_RGB8_ETC2
uniform sampler2D u_earth_night;  // 1024x512 COMPRESSED_RGB8_ETC2

uniform float u_aspect;           // 1920.0 / 1080.0
uniform float u_time;
uniform float u_cam_lat;          // Latitude caméra en radians
uniform float u_cam_lon;          // Longitude caméra en radians
uniform float u_cam_dist;         // Distance caméra
uniform float u_map_morph;        // 0.0 = Globe 3D, 1.0 = Mappemonde plate

uniform vec3  u_sun_dir;          // Direction normalisée du Soleil
uniform vec3  u_moon_pos;         // Position 3D de la Lune en orbite
uniform vec2  u_beacon_latlon;    // (lat_rad, lon_rad) du continent actif
uniform vec3  u_beacon_color;     // Couleur RGB du continent actif
uniform float u_shockwave_t;      // 0.0 -> 1.0 (onde de choc sur le continent)
uniform float u_night_dim;        // 1.0 = Jour, 0.72 = Confort nuit salon
uniform vec2  u_prev_gps;         // (lat_rad, lon_rad) point de départ arc géodésique
uniform float u_arc_progress;     // [0.0 .. 1.0] progression de l'arc
uniform vec2  u_target_gps;       // (lat_rad, lon_rad) point d'arrivée

const float PI  = 3.14159265359;
const float TAU = 6.28318530718;

// --- Générateur pseudo-aléatoire ultra-rapide 2D (0 texture, PowerVR friendly) ---
float hash21(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

float hash31(vec3 p) {
    p = fract(p * 0.1031);
    p += dot(p, p.yzx + 33.33);
    return fract((p.x + p.y) * p.z);
}

// Bruit 2D continu & doux (interpolation quintique d'Hermite pour 0 facettes)
float smooth_noise2(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0); // C2-continu
    float a = hash21(i + vec2(0.0, 0.0));
    float b = hash21(i + vec2(1.0, 0.0));
    float c = hash21(i + vec2(0.0, 1.0));
    float d = hash21(i + vec2(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

vec3 gps_to_unit(vec2 latlon) {
    float cl = cos(latlon.x);
    return vec3(cl * cos(latlon.y), sin(latlon.x), cl * sin(latlon.y));
}

// 1) Aurores boréales & australes douces & soyeuses (côté nuit, ~65°..75° de latitude)
vec3 earth_polar_aurora(vec3 n, float day_factor, float time) {
    float abs_lat = abs(asin(clamp(n.y, -1.0, 1.0)));
    float oval = exp(-pow((abs_lat - 1.20) * 12.0, 2.0)); // Ovale auroral ~69°
    float lon = atan(n.z, n.x);

    // Ondulations fluides harmoniques (zéro bruit de grille cubique)
    float wave1 = sin(lon * 5.0 + time * 0.35);
    float wave2 = sin(lon * 11.0 - time * 0.22);
    float curtains = smoothstep(0.12, 0.88, (wave1 * 0.6 + wave2 * 0.4) * 0.5 + 0.5);

    vec3 col = mix(vec3(0.12, 0.98, 0.60), vec3(0.62, 0.22, 0.98), smoothstep(1.15, 1.28, abs_lat));
    float night_mask = 1.0 - smoothstep(-0.06, 0.20, day_factor);
    return col * oval * curtains * night_mask * 0.78;
}

// 2) Arc géodésique animé (grand cercle sphérique) reliant u_prev_gps -> u_target_gps
vec3 geodesic_arc_glow(vec3 n, vec2 from_gps, vec2 to_gps, float prog, float time) {
    vec3 a = gps_to_unit(from_gps);
    vec3 b = gps_to_unit(to_gps);
    float cos_ab = clamp(dot(a, b), -0.9999, 0.9999);
    float total_ang = acos(cos_ab);
    if (total_ang < 0.03) return vec3(0.0);

    vec3 plane_n = normalize(cross(a, b));
    float dist_plane = abs(dot(n, plane_n));

    vec3 proj = normalize(n - plane_n * dot(n, plane_n));
    vec3 tang = normalize(cross(plane_n, a));
    float ang_from_a = atan(dot(proj, tang), dot(proj, a));
    if (ang_from_a < 0.0) ang_from_a += TAU;
    float t = ang_from_a / total_ang;

    float in_span = smoothstep(-0.02, 0.02, t) * (1.0 - smoothstep(prog, prog + 0.04, t));
    float line = smoothstep(0.014, 0.002, dist_plane) * in_span;

    float head = exp(-pow((t - prog) * 18.0, 2.0)) * smoothstep(0.030, 0.004, dist_plane) * step(prog, 0.995);
    float pulse = 0.55 + 0.45 * sin(t * 22.0 - time * 6.5);

    vec3 arc_col = mix(vec3(0.25, 0.82, 1.0), vec3(1.0, 0.72, 0.28), t);
    return arc_col * (line * pulse * 0.85 + head * 1.85);
}

// 3) Tone-Mapping ACES Filmic (couleurs cinéma sans brûler les blancs sur dalle 4K)
vec3 aces_filmic(vec3 x) {
    const float a = 2.51, b = 0.03, c = 2.43, d = 0.59, e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), 0.0, 1.0);
}

// --- Intersection analytique rayon-sphère ---
vec2 intersect_sphere(vec3 ro, vec3 rd, vec3 center, float radius) {
    vec3 oc = ro - center;
    float b = dot(oc, rd);
    float c = dot(oc, oc) - radius * radius;
    float h = b * b - c;
    if (h < 0.0) return vec2(-1.0);
    float s = sqrt(h);
    return vec2(-b - s, -b + s);
}

// --- Conversion direction 3D <-> UV équirectangulaires ---
vec2 dir_to_uv(vec3 n) {
    float lon = atan(n.z, n.x);
    float lat = asin(clamp(n.y, -1.0, 1.0));
    return vec2(lon / TAU + 0.5, 0.5 - lat / PI);
}

vec3 latlon_to_dir(float lat, float lon) {
    float cl = cos(lat);
    return vec3(cl * cos(lon), sin(lat), cl * sin(lon));
}

// --- Synthèse de nuages sphériques lisses et réalistes (0 facettes, 0 coupure cubique) ---
float procedural_clouds(vec2 uv, float time) {
    // Vents zonaux : dérive d'ouest aux moyennes latitudes, d'est aux tropiques
    float lat = (0.5 - uv.y) * PI;
    float lat_cos = cos(lat);
    float wind = sin(lat * 3.0) * 0.015;
    vec2 cuv = uv * vec2(14.0, 7.0) + vec2(time * 0.008 + wind, 0.0);

    // Tourbillons lisses par distorsion cyclique
    float w1 = sin(cuv.x * 1.6 + cos(cuv.y * 2.4) * 1.6);
    float w2 = cos(cuv.y * 2.6 + sin(cuv.x * 1.4) * 1.4);
    vec2 warped = cuv + vec2(w1, w2) * 0.32;

    float n1 = smooth_noise2(warped);
    float n2 = smooth_noise2(warped * 2.2 + vec2(5.1, 2.7));
    float n3 = smooth_noise2(warped * 4.4 + vec2(8.3, 6.5));
    float density = n1 * 0.52 + n2 * 0.32 + n3 * 0.16;

    // Atténuation douce vers les pôles
    return smoothstep(0.44, 0.76, density) * clamp(lat_cos * 1.15, 0.0, 1.0);
}

// --- Rendu complet de la Terre (Surface, Relief, Océans, Nuages, Atmosphère de Rayleigh) ---
vec3 shade_earth(vec3 n, vec3 view_dir, vec3 sun_dir, bool is_flat) {
    vec2 uv = dir_to_uv(n);

    vec3 day_tex   = texture(u_earth_day, uv).rgb;
    vec3 night_tex = texture(u_earth_night, uv).rgb;

    // Masque Océan vs Terre (l'eau a un bleu dominant profond)
    float ocean_mask = smoothstep(0.02, 0.12, day_tex.b - max(day_tex.r, day_tex.g) * 0.90);
    float land_mask  = 1.0 - ocean_mask;

    // Micro-relief doux par différences centrées lissées (évite le bruit 4x4 ETC2)
    vec2 eps = vec2(2.5 / 1024.0, 2.5 / 512.0);
    float h_r = dot(texture(u_earth_day, uv + vec2(eps.x, 0.0)).rgb, vec3(0.299, 0.587, 0.114));
    float h_l = dot(texture(u_earth_day, uv - vec2(eps.x, 0.0)).rgb, vec3(0.299, 0.587, 0.114));
    float h_u = dot(texture(u_earth_day, uv + vec2(0.0, eps.y)).rgb, vec3(0.299, 0.587, 0.114));
    float h_d = dot(texture(u_earth_day, uv - vec2(0.0, eps.y)).rgb, vec3(0.299, 0.587, 0.114));

    vec3 up_ref = abs(n.y) < 0.99 ? vec3(0.0, 1.0, 0.0) : vec3(1.0, 0.0, 0.0);
    vec3 tangent = normalize(cross(up_ref, n));
    vec3 bitangent = cross(n, tangent);
    float bump_strength = land_mask * 0.75;
    vec3 n_bumped = normalize(n - (tangent * (h_r - h_l) + bitangent * (h_u - h_d)) * bump_strength);

    // Richesse colorimétrique des continents et des eaux turquoises / abysses
    vec3 ocean_tint = vec3(0.80, 0.94, 1.15);
    vec3 land_tint  = vec3(1.05, 1.03, 1.01);
    vec3 day_rich   = mix(day_tex * land_tint, day_tex * ocean_tint, ocean_mask);

    // Nuages procéduraux organiques fluides
    float clouds = procedural_clouds(uv, u_time);
    float cloud_shadow = procedural_clouds(uv - vec2(sun_dir.x, sun_dir.y) * 0.005, u_time);

    // Éclairage solaire géométrique & lissé
    float ndl_geo = dot(n, sun_dir);
    float ndl_lit = max(dot(n_bumped, sun_dir), 0.0);
    float day_factor = smoothstep(-0.06, 0.14, ndl_geo);

    // Terminateur crépusculaire fin et doré
    float twilight = exp(-pow(ndl_geo * 16.0, 2.0));
    vec3 twilight_col = vec3(1.0, 0.55, 0.20) * twilight * 0.40;

    // Reflet spéculaire éclatant sur les océans (Blinn-Phong)
    vec3 half_vec = normalize(sun_dir + view_dir);
    float spec_ocean = pow(max(dot(n, half_vec), 0.0), 64.0) * ocean_mask * (1.0 - clouds * 0.88);
    vec3 ocean_glint = vec3(1.0, 0.95, 0.88) * spec_ocean * 1.85 * max(ndl_geo, 0.0);

    // Surface diurne éclairée
    vec3 lit_surface = day_rich * (0.05 + 0.95 * ndl_lit) * (1.0 - cloud_shadow * 0.35);
    lit_surface += ocean_glint;

    // Nuages blancs vaporeux avec éclairage directionnel
    vec3 cloud_col = vec3(0.96, 0.98, 1.0) * (0.08 + 0.92 * max(ndl_geo, 0.0));
    lit_surface = mix(lit_surface, cloud_col, clouds * 0.78);

    // Villes nocturnes chaleureuses sur la face d'ombre
    float night_mask = smoothstep(0.08, -0.15, ndl_geo);
    vec3 city_lights = pow(night_tex, vec3(1.15)) * vec3(1.45, 1.10, 0.72) * 1.85 * (1.0 - clouds * 0.70);
    vec3 night_ambient = day_rich * vec3(0.015, 0.025, 0.045);

    // Mélange Jour / Nuit doux
    vec3 col = mix(night_ambient + city_lights * night_mask, lit_surface, day_factor);

    // Teinte crépusculaire le long du terminateur
    col += twilight_col;

    // Diffusion atmosphérique de Rayleigh sur le limbe (sphère 3D)
    if (!is_flat) {
        float mu = clamp(dot(n, view_dir), 0.0, 1.0);
        float rim = pow(1.0 - mu, 3.8);
        vec3 limb_atmo = mix(vec3(0.12, 0.35, 0.90), vec3(0.22, 0.65, 1.0), max(ndl_geo, 0.0));
        col += limb_atmo * rim * (0.35 + 0.65 * day_factor);

        // Reflet spéculaire cristallin (Glass Earth Touch)
        float glass_spec = pow(max(dot(n, half_vec), 0.0), 96.0) * rim * 0.75;
        col += vec3(0.85, 0.95, 1.0) * glass_spec;
    }

    // Aurores polaires boréales & australes fluides
    col += earth_polar_aurora(n, day_factor, u_time);

    // Arc géodésique animé (grand cercle) reliant u_prev_gps -> u_target_gps
    col += geodesic_arc_glow(n, u_prev_gps, u_target_gps, u_arc_progress, u_time);

    // Balise GPS du continent actif + Onde de choc radiale
    vec3 beacon_dir = latlon_to_dir(u_beacon_latlon.x, u_beacon_latlon.y);
    float ang = acos(clamp(dot(n, beacon_dir), -1.0, 1.0));
    float core_dot = smoothstep(0.045, 0.015, ang);
    float pulse_r = 0.04 + 0.05 * fract(u_time * 0.65);
    float pulse_ring = smoothstep(0.014, 0.0, abs(ang - pulse_r)) * (1.0 - fract(u_time * 0.65));

    float shock_r = u_shockwave_t * 0.48;
    float shock_ring = smoothstep(0.024, 0.0, abs(ang - shock_r)) * (1.0 - u_shockwave_t);

    col += u_beacon_color * (core_dot * 1.35 + pulse_ring * 0.85 + shock_ring * 1.40);
    return col;
}

// --- Texture & éclairage réalistes de la Lune (Mers & Cratères) ---
float moon_height(vec3 p) {
    float m1 = smooth_noise2(p.xy * 2.5);
    float m2 = smooth_noise2(p.yz * 7.5);
    return m1 * 0.6 + m2 * 0.4;
}

vec3 shade_moon(vec3 n, vec3 view_dir, vec3 sun_dir) {
    float h0 = moon_height(n);
    float maria_mask = smoothstep(0.35, 0.60, smooth_noise2(n.xz * 2.2));
    vec3 albedo = mix(vec3(0.32, 0.33, 0.35), vec3(0.70, 0.69, 0.66), maria_mask);
    albedo *= 0.82 + 0.36 * h0;

    float ndl = max(dot(n, sun_dir), 0.0);
    float ndv = max(dot(n, view_dir), 0.05);
    float lommel = (ndl / (ndl + ndv + 0.12)) * 1.85;
    float phase_mask = smoothstep(-0.04, 0.08, dot(n, sun_dir));

    vec3 earthshine = albedo * vec3(0.03, 0.045, 0.07);
    return earthshine + albedo * lommel * phase_mask * vec3(1.0, 0.98, 0.94);
}

// --- Fond étoilé fin & profond ---
vec3 starfield(vec2 uv) {
    vec2 g = floor(uv * vec2(480.0, 270.0));
    vec2 f = fract(uv * vec2(480.0, 270.0)) - 0.5;
    float r = hash31(vec3(g, 1.7));
    float star = step(0.993, r) * smoothstep(0.35, 0.01, length(f));
    float twinkle = 0.75 + 0.25 * sin(u_time * 2.2 + r * 60.0);
    vec3 star_col = mix(vec3(0.75, 0.86, 1.0), vec3(1.0, 0.90, 0.76), fract(r * 17.3));
    return vec3(0.005, 0.008, 0.016) + star_col * star * twinkle * 1.25;
}

void main() {
    vec2 p = (v_uv * 2.0 - 1.0);
    p.x *= u_aspect;

    vec3 sun_dir = normalize(u_sun_dir);
    vec3 bg = starfield(v_uv);

    // --- 1) Rendu Globe 3D + Lune ---
    float clat = cos(u_cam_lat), slat = sin(u_cam_lat);
    float clon = cos(u_cam_lon), slon = sin(u_cam_lon);

    vec3 cam_pos = vec3(clat * clon, slat, clat * slon) * u_cam_dist;
    vec3 forward = normalize(-cam_pos);
    vec3 up_ref = abs(forward.y) < 0.99 ? vec3(0.0, 1.0, 0.0) : vec3(0.0, 0.0, 1.0);
    vec3 right   = normalize(cross(forward, up_ref));
    vec3 up      = cross(right, forward);
    vec3 rd      = normalize(forward * 1.85 + right * p.x + up * p.y);

    vec3 col_3d = bg;
    float best_t = 1e6;

    // Halo atmosphérique externe continu et ultra-doux (Rayleigh)
    float b_earth = dot(cam_pos, rd);
    vec3 closest = cam_pos - rd * b_earth;
    float dist_axis = length(closest);
    float outer_dist = max(dist_axis - 1.0, 0.0);
    float outer_halo = exp(-outer_dist * 24.0) * step(0.0, -b_earth);
    float sun_facing = max(dot(sun_dir, -rd), 0.0);
    vec3 halo_col = mix(vec3(0.14, 0.40, 0.95), vec3(0.30, 0.75, 1.0), sun_facing);
    col_3d += halo_col * outer_halo * (0.30 + 0.70 * max(dot(closest / max(dist_axis, 0.001), sun_dir), 0.0));

    // Intersection Terre (rayon 1.0)
    vec2 hit_e = intersect_sphere(cam_pos, rd, vec3(0.0), 1.0);
    if (hit_e.x > 0.0) {
        best_t = hit_e.x;
        vec3 hit_p = cam_pos + rd * hit_e.x;
        col_3d = shade_earth(normalize(hit_p), -rd, sun_dir, false);
    }

    // Intersection Lune (rayon 0.273)
    vec2 hit_m = intersect_sphere(cam_pos, rd, u_moon_pos, 0.273);
    if (hit_m.x > 0.0 && hit_m.x < best_t) {
        vec3 hit_p = cam_pos + rd * hit_m.x;
        vec3 n_m = normalize(hit_p - u_moon_pos);
        col_3d = shade_moon(n_m, -rd, sun_dir);
    }

    // --- 2) Rendu Mappemonde Plate Interactive (Projection Équirectangulaire) ---
    vec3 col_2d = bg;
    vec2 map_uv = (v_uv - vec2(0.06, 0.12)) / vec2(0.88, 0.76);
    float in_map = step(0.0, map_uv.x) * step(map_uv.x, 1.0) * step(0.0, map_uv.y) * step(map_uv.y, 1.0);
    if (in_map > 0.5) {
        float lon = (map_uv.x - 0.5) * TAU + u_cam_lon;
        float lat = (0.5 - map_uv.y) * PI;
        vec3 n_flat = latlon_to_dir(lat, lon);
        vec3 flat_earth = shade_earth(n_flat, n_flat, sun_dir, true);

        // Grille latitude / longitude subtile (tous les 30°)
        float gx = smoothstep(0.015, 0.0, abs(fract(lon / (PI / 6.0)) - 0.5));
        float gy = smoothstep(0.015, 0.0, abs(fract(lat / (PI / 6.0)) - 0.5));
        flat_earth = mix(flat_earth, vec3(0.28, 0.65, 0.92), max(gx, gy) * 0.14);

        // Cadre fin cuivré autour de la mappemonde
        float border = max(
            smoothstep(0.006, 0.0, min(map_uv.x, 1.0 - map_uv.x)),
            smoothstep(0.008, 0.0, min(map_uv.y, 1.0 - map_uv.y))
        );
        col_2d = mix(flat_earth, vec3(0.85, 0.58, 0.30), border * 0.75);
    }

    // Morphing cubique fluide Globe 3D <-> Mappemonde plate (0 discard)
    float m = clamp(u_map_morph, 0.0, 1.0);
    float morph_s = m * m * (3.0 - 2.0 * m);
    vec3 final_col = mix(col_3d, col_2d, morph_s) * u_night_dim;

    frag_color = vec4(aces_filmic(final_col), 1.0);
}
"#;
'''

with open(r'C:\GAIA-TV\gaia-native\src\solar_globe.rs', 'r', encoding='utf-8') as f:
    text = f.read()

start_marker = 'pub const SOLAR_WORLDMAP_FRAG: &str = r#"#version 300 es'
end_marker = 'pub struct SolarGlobeRenderer {'

start_idx = text.find(start_marker)
end_idx = text.find(end_marker)

print(f'start_idx: {start_idx}, end_idx: {end_idx}')
if start_idx != -1 and end_idx != -1:
    text = text[:start_idx] + new_frag + '\n\n' + text[end_idx:]
    with open(r'C:\GAIA-TV\gaia-native\src\solar_globe.rs', 'w', encoding='utf-8', newline='\r\n') as f:
        f.write(text)
    print('Successfully updated solar_globe.rs with pristine smooth shader!')
else:
    print('Failed to locate markers')
