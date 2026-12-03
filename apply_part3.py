# -*- coding: utf-8 -*-
import os
import shutil

ROOT = r"C:\GAIA-TV\gaia-native"

def backup(filepath):
    bak = filepath + ".bak"
    if not os.path.exists(bak) and os.path.exists(filepath):
        shutil.copy2(filepath, bak)
        print(f"[OK] Backup créé : {bak}")

def update_renderer():
    path = os.path.join(ROOT, "src", "renderer.rs")
    backup(path)
    with open(path, "r", encoding="utf-8") as f:
        content = f.read()

    # Remplacement du shader LIVE_LANDSCAPE_FRAG par la version enrichie (Pagode 5 toits, Torii/Lanterne au lac avec reflet ondulant, pins japonais matsu, nuages FBM et god rays)
    new_landscape_frag = r'''pub const LIVE_LANDSCAPE_FRAG: &str = r#"#version 300 es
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
    float taper = (0.25 - dx) / 0.25;
    float cone = 0.32 * pow(taper, 1.45);
    float crater = smoothstep(0.012, 0.0, dx) * 0.006;
    return max(0.0, cone - crater);
}

// Silhouette d'une pagode traditionnelle à 5 étages (Gojūnotō)
float pagoda_shape(vec2 p) {
    if (abs(p.x) > 0.038 || p.y < 0.0 || p.y > 0.22) return 0.0;
    // Flèche sommitale (Sōrin)
    if (p.y > 0.17) {
        float mast = smoothstep(0.002, 0.0005, abs(p.x)) * step(p.y, 0.215);
        float ring = smoothstep(0.0055, 0.001, abs(p.x)) * (1.0 - smoothstep(0.002, 0.005, abs(fract(p.y * 60.0) - 0.5))) * step(0.175, p.y) * step(p.y, 0.205);
        return max(mast, ring);
    }
    float floor_idx = floor(p.y / 0.034);
    if (floor_idx >= 5.0) return 0.0;
    float local_y = fract(p.y / 0.034);
    float tier_w = 0.034 * (1.0 - floor_idx * 0.11);
    float roof_curve = local_y * 0.012 + pow(abs(p.x) / tier_w, 2.2) * 0.008;
    float roof = step(abs(p.x), tier_w) * smoothstep(0.010, 0.002, local_y - roof_curve);
    float body_w = tier_w * 0.42;
    float body = step(abs(p.x), body_w) * step(local_y, 0.85);
    return max(roof, body);
}

// Lanterne de pierre (Tōrō) au bord du lac
float toro_shape(vec2 p) {
    if (abs(p.x) > 0.018 || p.y < 0.0 || p.y > 0.065) return 0.0;
    if (p.y > 0.046) {
        float cap_w = 0.016 * (1.0 - (p.y - 0.046) / 0.020);
        return step(abs(p.x), cap_w);
    }
    if (p.y > 0.028) {
        return step(abs(p.x), 0.009) * (step(abs(p.x), 0.0025) + step(0.0065, abs(p.x)));
    }
    return step(abs(p.x), 0.005);
}

vec3 eval_scene(vec2 uv, float horizon_y) {
    float sky_t = clamp((uv.y - horizon_y) / (1.0 - horizon_y), 0.0, 1.0);

    vec3 mid_sky = mix(u_sky_horizon, u_sky_top, 0.48) + vec3(0.04, 0.02, 0.06) * (1.0 - sky_t);
    vec3 col = mix(u_sky_horizon, mid_sky, smoothstep(0.0, 0.38, sky_t));
    col = mix(col, u_sky_top, smoothstep(0.30, 1.0, sky_t));

    // Rayons crépusculaires subtils (God rays)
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

    // Étoiles scintillantes et Voie Lactée nocturne
    if (u_star_alpha > 0.02 && sky_t > 0.18) {
        vec2 s_grid = floor(uv * vec2(180.0, 100.0));
        float r = hash21(s_grid);
        if (r > 0.992) {
            vec2 s_local = fract(uv * vec2(180.0, 100.0)) - 0.5;
            float star_pt = smoothstep(0.32, 0.05, length(s_local));
            float tw = 0.65 + 0.35 * sin(u_time * 2.5 + r * 60.0);
            col += vec3(0.94, 0.96, 1.0) * star_pt * tw * u_star_alpha * smoothstep(0.18, 0.65, sky_t) * (1.0 - u_cloud_cover * 0.6);
        }
    }

    // Astre céleste (Soleil doré ou Croissant de lune selon l'heure)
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

    // Nuages FBM atmosphériques éclairés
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

    // Crête montagneuse lointaine
    float ridge_back = horizon_y + 0.055 + 0.048 * vnoise(vec2((uv.x - u_parallax.x * 0.012) * 6.5 + 1.2, 2.0)) + 0.022 * sin(uv.x * 11.0);
    float mask_back = smoothstep(ridge_back + 0.004, ridge_back - 0.004, uv.y);
    col = mix(col, mix(u_sky_top * 0.42, u_sky_horizon * 0.58, 0.48), mask_back * 0.90);

    // Profil majestueux du Mont Fuji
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

    // Pins japonais (Matsu) sur la colline intermédiaire
    float pine_freq = 55.0;
    float pine_grid = (uv.x - u_parallax.x * 0.025) * pine_freq;
    float pine_id = floor(pine_grid);
    float pine_h = (hash21(vec2(pine_id, 4.0)) * 0.022 + 0.012);
    float pine_edge = ridge_back + pine_h * (1.0 - abs(fract(pine_grid) - 0.5) * 2.0);
    float pine_mask = smoothstep(pine_edge + 0.002, pine_edge - 0.002, uv.y) * smoothstep(ridge_back - 0.003, ridge_back + 0.003, uv.y);
    vec3 pine_col = mix(vec3(0.04, 0.08, 0.06), u_sky_horizon * 0.25, 0.25);
    col = mix(col, pine_col, pine_mask * 0.88);

    // Pagode japonaise à 5 étages sur la crête droite (x = 0.76)
    vec2 pag_p = vec2((uv.x - 0.76 - u_parallax.x * 0.02) * 1.7778, uv.y - ridge_back);
    float pag_mask = pagoda_shape(pag_p);
    if (pag_mask > 0.001 && uv.y >= ridge_back) {
        vec3 pag_wood = mix(vec3(0.06, 0.04, 0.05), u_sky_horizon * 0.28, 0.30);
        col = mix(col, pag_wood, pag_mask);
        // Éclairage chaleureux des étages au crépuscule/nuit
        if (u_star_alpha > 0.15) {
            float win = step(abs(pag_p.x), 0.007) * step(0.012, fract(pag_p.y / 0.034)) * step(fract(pag_p.y / 0.034), 0.026);
            col += vec3(1.0, 0.75, 0.35) * win * (0.35 + 0.65 * u_star_alpha);
        }
    }

    // Lanterne de pierre (Tōrō) au bord de la rive gauche (x = 0.18)
    vec2 toro_p = vec2((uv.x - 0.18 - u_parallax.x * 0.01) * 1.7778, uv.y - horizon_y);
    float t_mask = toro_shape(toro_p);
    if (t_mask > 0.001 && uv.y >= horizon_y) {
        col = mix(col, vec3(0.05, 0.06, 0.07), t_mask);
    }
    // Lueur de la lanterne
    float flame_flick = 0.88 + 0.12 * sin(u_time * 5.5 + sin(u_time * 12.0) * 0.4);
    vec2 d_toro = (uv - vec2(0.18, horizon_y + 0.035)) * vec2(1.7778, 1.0);
    float r_toro = length(d_toro);
    vec3 flame_c = vec3(1.0, 0.68, 0.24) * flame_flick * (0.35 + 0.65 * u_star_alpha);
    col += flame_c * exp(-r_toro * 16.0) * 0.48;

    // Rive basse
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
        vec2 wave_uv = vec2(uv.x * 16.0, z_persp * 2.4 - u_time * 0.65);
        float w_x = (vnoise(wave_uv) - 0.5) * 0.014 * smoothstep(0.0, 0.35, depth);

        vec3 refl_sky = mix(u_sky_horizon, u_sky_top, clamp((horizon_y - uv.y) * 1.5, 0.0, 1.0));
        float fuji_rx = uv.x + w_x - u_parallax.x * 0.022;
        float fp_refl = fuji_profile(fuji_rx);
        float refl_fuji_y = horizon_y - fp_refl * 0.85;
        if (fp_refl > 0.001 && uv.y >= refl_fuji_y) {
            float refl_mask = smoothstep(refl_fuji_y - 0.01, refl_fuji_y + 0.01, uv.y);
            vec3 refl_fuji_col = mix(u_sky_top * 0.35, vec3(0.80, 0.84, 0.94), 0.55);
            refl_sky = mix(refl_sky, refl_fuji_col, refl_mask * 0.85);
        }

        // Reflet de la lanterne ondulant dans l'eau
        float dx_toro = abs(uv.x - 0.18 + w_x * 2.5);
        float t_spread = (horizon_y - uv.y) * 0.06 + 0.008;
        float toro_stream = exp(-dx_toro * dx_toro / (t_spread * t_spread * 0.40));
        float flame_flick = 0.88 + 0.12 * sin(u_time * 5.5);
        vec3 refl_toro = vec3(1.0, 0.68, 0.24) * flame_flick * (0.35 + 0.65 * u_star_alpha) * toro_stream * 0.42;

        vec3 deep_water = mix(u_sky_top * 0.20, u_sky_horizon * 0.16, 0.4);
        float fresnel = mix(0.55, 0.22, pow(depth, 0.65));
        col = mix(deep_water, refl_sky * 0.70, fresnel) + refl_toro;

        float glint = exp(-abs(uv.x - u_sun_pos.x + w_x * 4.0) * 12.0) * (0.6 + 0.4 * sin(wave_uv.y * 3.0));
        col += u_sun_color * glint * 0.25 * (1.0 - depth * 0.4);
    }

    // Branche de cerisier (Sakura) et silhouette au premier plan avec vent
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

        float petals = vnoise(bp * vec2(32.0, 24.0) + vec2(0.0, sway * 6.0));
        float blossom = smoothstep(0.32, 0.58, petals) * cluster_zone;

        vec3 sakura_col = mix(vec3(0.96, 0.42, 0.62), vec3(1.0, 0.88, 0.94), smoothstep(0.36, 0.68, petals));
        sakura_col *= mix(0.85, 1.25, 1.0 - u_star_alpha * 0.30);
        col = mix(col, sakura_col, blossom * 0.95);
    }

    // Pétales de cerisier dérivant doucement au vent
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
        float sc = 32.0;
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
"#;'''

    # Recherche du bloc LIVE_LANDSCAPE_FRAG et remplacement
    start_tag = 'pub const LIVE_LANDSCAPE_FRAG: &str = r#"#version 300 es'
    end_tag = 'pub const GLASS_CARD_VERT: &str'
    s_idx = content.find(start_tag)
    e_idx = content.find(end_tag)
    assert s_idx != -1 and e_idx != -1, "LIVE_LANDSCAPE_FRAG introuvable dans renderer.rs"
    content = content[:s_idx] + new_landscape_frag + "\n\n" + content[e_idx:]

    with open(path, "w", encoding="utf-8") as f:
        f.write(content)
    print("[OK] renderer.rs mis à jour avec le paysage 6 phases ultra-détaillé")

update_renderer()
