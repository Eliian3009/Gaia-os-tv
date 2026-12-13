#version 300 es
precision mediump float;
in vec2 v_uv;
out vec4 fragColor;

uniform sampler2D u_bg_a;
uniform sampler2D u_bg_b;
uniform highp float     u_weight;
uniform highp vec2      u_cam;
uniform highp float u_time;
uniform highp float     u_snow_intensity;
uniform highp float     u_rain_intensity;
uniform highp float     u_cloud_cover;
uniform highp float     u_insolation;
uniform highp float     u_exposure;
uniform highp float     u_star_alpha;
uniform highp float     u_has_tex;
uniform highp vec3      u_sky_top;
uniform highp vec3      u_sky_horizon;
uniform highp vec3      u_sun_color;
uniform highp vec2      u_sun_pos;
uniform sampler2D u_torii_tex;
uniform sampler2D u_weather_tex;
uniform sampler2D u_depth_tex;
uniform float u_diffuse_nits;
uniform float u_peak_nits;
uniform float u_hdr_threshold;
uniform float u_is_hdr;
uniform float u_crt_mode;
uniform float u_mire_mode;

const mat3 REC709_TO_REC2020 = mat3(
    0.6274040, 0.0690970, 0.0163916,
    0.3292820, 0.9195400, 0.0880132,
    0.0433136, 0.0113612, 0.8955950
);

vec3 linearToPQ(vec3 linearNits) {
    const float m1 = 0.1593017578125;
    const float m2 = 78.84375;
    const float c1 = 0.8359375;
    const float c2 = 18.8515625;
    const float c3 = 18.6875;
    vec3 Y = clamp(linearNits / 10000.0, 0.0, 1.0);
    vec3 Ym1 = pow(Y, vec3(m1));
    return pow((c1 + c2 * Ym1) / (1.0 + c3 * Ym1), vec3(m2));
}

vec3 applyDither10Bit(vec3 color, vec2 fragCoord) {
    vec3 magic = vec3(0.06711056, 0.00583715, 52.9829189);
    float n1 = fract(magic.z * fract(dot(fragCoord, magic.xy)));
    float n2 = fract(magic.z * fract(dot(fragCoord + vec2(1.0, 1.0), magic.xy)));
    return clamp(color + vec3((n1 - n2) / 1023.0), 0.0, 1.0);
}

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

vec3 eval_procedural_scene(vec2 uv, float horizon_y) {
    float sky_t = clamp((uv.y - horizon_y) / (1.0 - horizon_y), 0.0, 1.0);
    vec3 mid_sky = mix(u_sky_horizon, u_sky_top, 0.48) + vec3(0.04, 0.02, 0.06) * (1.0 - sky_t);
    vec3 col = mix(u_sky_horizon, mid_sky, smoothstep(0.0, 0.38, sky_t));
    col = mix(col, u_sky_top, smoothstep(0.30, 1.0, sky_t));

    // Rayons crépusculaires subtils
    if (u_star_alpha < 0.65 && sky_t > 0.0 && abs(u_sun_pos.y - horizon_y) < 0.45) {
        vec2 ray_p = (uv - u_sun_pos) * vec2(1.7778, 1.0);
        float ray_ang = atan(ray_p.y, ray_p.x);
        float ray_dist = length(ray_p);
        float ray_pat = pow(sin(ray_ang * 9.0 + u_time * 0.08) * 0.5 + 0.5, 3.0);
        float ray_fade = exp(-ray_dist * 2.8) * smoothstep(0.0, 0.35, sky_t);
        col += u_sun_color * ray_pat * ray_fade * 0.18 * (1.0 - u_cloud_cover * 0.7);
    }

    float sun_az = exp(-abs(uv.x - u_sun_pos.x) * 2.6);
    float horizon_glow = exp(-sky_t * 5.5) * (0.35 + 0.45 * sun_az);
    col += mix(u_sky_horizon, u_sun_color, 0.5) * horizon_glow * 0.45;

    // Étoiles scintillantes si nuit astronomique
    if (u_star_alpha > 0.02 && sky_t > 0.20) {
        vec2 s_grid = floor(uv * vec2(380.0, 210.0));
        float r = hash21(s_grid);
        if (r > 0.993) {
            vec2 s_local = fract(uv * vec2(380.0, 210.0)) - 0.5;
            float star_pt = smoothstep(0.32, 0.05, length(s_local));
            float tw = 0.65 + 0.35 * sin(u_time * 2.2 + r * 60.0);
            col += vec3(0.94, 0.96, 1.0) * star_pt * tw * u_star_alpha * smoothstep(0.18, 0.60, sky_t) * (1.0 - u_cloud_cover * 0.6);
        }
    }

    // Soleil / Lune
    vec2 d_ast = (uv - u_sun_pos) * vec2(1.7778, 1.0);
    float r_ast = length(d_ast);
    if (u_star_alpha > 0.35) {
        float moon_a = smoothstep(0.024, 0.020, r_ast);
        float moon_b = smoothstep(0.022, 0.018, length(d_ast - vec2(0.0075, 0.0045)));
        float crescent = clamp(moon_a - moon_b, 0.0, 1.0);
        col += u_sun_color * (crescent * 1.05 + exp(-r_ast * 16.0) * 0.16);
    } else {
        float disc = smoothstep(0.038, 0.028, r_ast);
        col += u_sun_color * (disc * 0.95 + exp(-r_ast * 8.0) * 0.32);
    }

    // Nuages volumétriques en dérive
    if (sky_t > 0.04) {
        float persp = 1.0 / (sky_t + 0.24);
        vec2 cl_uv = vec2((uv.x - 0.5) * persp * 1.45 + u_time * 0.008 + u_cam.x * 0.04, persp * 0.55);
        float c_val = vnoise(cl_uv) * 0.68 + vnoise(cl_uv * 2.15 + vec2(1.2, 0.8)) * 0.32;
        float c_lo = mix(0.62, 0.30, clamp(u_cloud_cover, 0.0, 1.0));
        float cloud_mask = smoothstep(c_lo, 0.78, c_val) * smoothstep(0.04, 0.22, sky_t) * (1.0 - smoothstep(0.72, 0.98, sky_t));
        vec3 cloud_dark = mix(u_sky_top * 0.75, u_sky_horizon * 0.65, 0.4);
        vec3 cloud_lit  = mix(u_sky_horizon * 1.15, u_sun_color, 0.42);
        vec3 cloud_col  = mix(cloud_dark, cloud_lit, smoothstep(0.42, 0.76, c_val) * (1.0 - sky_t * 0.55));
        col = mix(col, cloud_col, cloud_mask * (0.45 + 0.35 * u_cloud_cover));
    }

    // Collines lointaines
    float ridge_back = horizon_y + 0.055 + 0.048 * vnoise(vec2((uv.x - u_cam.x * 0.012) * 6.5 + 1.2, 2.0)) + 0.022 * sin(uv.x * 11.0);
    float mask_back = smoothstep(ridge_back + 0.004, ridge_back - 0.004, uv.y);
    col = mix(col, mix(u_sky_top * 0.42, u_sky_horizon * 0.58, 0.48), mask_back * 0.90);

    // Silhouette du Mont Fuji avec ravines et calotte neigeuse
    float fuji_x = uv.x - u_cam.x * 0.022;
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

vec3 eval_procedural_landscape(vec2 uv) {
    float horizon_y = 0.26;
    vec3 col;

    if (uv.y >= horizon_y) {
        col = eval_procedural_scene(uv, horizon_y);
    } else {
        float depth = clamp((horizon_y - uv.y) / horizon_y, 0.0, 1.0);
        float z_persp = 1.0 / (depth + 0.08);
        vec2 wave_uv = vec2(uv.x * 48.0, z_persp * 5.5 - mod(u_time, 628.3185) * 0.65);
        float w_x = (vnoise(wave_uv) - 0.5) * 0.008 * smoothstep(0.0, 0.35, depth);

        vec3 refl_sky = mix(u_sky_horizon, u_sky_top, clamp((horizon_y - uv.y) * 1.5, 0.0, 1.0));
        float fuji_rx = uv.x + w_x - u_cam.x * 0.022;
        float fp_refl = fuji_profile(fuji_rx);
        float refl_fuji_y = horizon_y - fp_refl * 0.85;
        if (fp_refl > 0.001 && uv.y >= refl_fuji_y) {
            float refl_mask = smoothstep(refl_fuji_y - 0.01, refl_fuji_y + 0.01, uv.y);
            vec3 refl_fuji_col = mix(u_sky_top * 0.35, vec3(0.80, 0.84, 0.94), 0.55);
            refl_sky = mix(refl_sky, refl_fuji_col, refl_mask * 0.85);
        }

        vec3 deep_water = mix(u_sky_top * 0.34, u_sky_horizon * 0.28, 0.50) + vec3(0.018, 0.028, 0.052);
        float fresnel = mix(0.66, 0.34, pow(max(depth, 0.001), 0.65));
        col = mix(deep_water, refl_sky * 0.80, fresnel);

        float glint = exp(-abs(uv.x - u_sun_pos.x + w_x * 4.0) * 12.0) * (0.6 + 0.4 * sin(wave_uv.y * 3.0));
        col += u_sun_color * glint * 0.25 * (1.0 - depth * 0.4);
    }

    // Branche de cerisier japonais (Sakura)
    if (uv.x > 0.64 && uv.y > 0.12 && uv.y < 0.88) {
        float sway = sin(u_time * 0.75 + uv.y * 3.5) * 0.006 * (uv.x - 0.64);
        vec2 bp = vec2(uv.x + sway - u_cam.x * 0.048, uv.y - u_cam.y * 0.025);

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
        vec3 petal_col = mix(vec3(0.98, 0.78, 0.85), vec3(0.95, 0.55, 0.70), petals);
        col = mix(col, petal_col, blossom * 0.88);
    }

    col *= u_exposure;
    return col;
}

float weather_snow_layer(vec2 uv, float scale, float speed, float wind, float t, float seed) {
    vec2 p = vec2(uv.x * 1.7778, uv.y) * scale;
    p.x += sin(t * 0.75 + p.y * 0.45 + seed) * wind + t * speed * 0.14;
    p.y += t * speed;
    vec2 id = floor(p);
    vec2 f = fract(p) - 0.5;
    float h1 = fract(sin(dot(id + seed, vec2(127.1, 311.7))) * 43758.5453);
    float h2 = fract(sin(dot(id + seed, vec2(269.5, 183.3))) * 19341.1234);
    if (h1 < 0.38) return 0.0;
    vec2 off = vec2(h1 - 0.5, h2 - 0.5) * 0.42;
    float r = mix(0.07, 0.16, fract(h1 * 13.7));
    float d = length(f - off);
    return smoothstep(r, r * 0.18, d) * mix(0.55, 1.0, h2);
}

float weather_rain_layer(vec2 uv, vec2 scale, float speed, float slant, float t, float seed) {
    vec2 p = vec2((uv.x + uv.y * slant) * 1.7778, uv.y) * scale;
    p.y += t * speed;
    vec2 id = floor(p);
    vec2 f = fract(p);
    float h = fract(sin(dot(id + seed, vec2(127.1, 311.7))) * 43758.5453);
    if (h < 0.25) return 0.0;
    float jx = 0.2 + fract(h * 17.3) * 0.6;
    float dx = abs(f.x - jx);
    float dy = fract(f.y + h);
    float streak = smoothstep(0.055, 0.0, dx) * smoothstep(0.0, 0.22, dy) * smoothstep(1.0, 0.40, dy);
    return streak * mix(0.5, 1.0, fract(h * 7.1));
}

void main() {
    vec3 col;
    bool used_real_photo = false;
    if (u_has_tex > 0.5) {
        vec2 uv_flipped = vec2(v_uv.x, 1.0 - v_uv.y);
        float depth = texture(u_depth_tex, uv_flipped).r;
        // Parallaxe multi-plans : ciel infini (0.008) -> Mont Fuji (0.025) -> premier plan Torii/Pagode (0.044)
        float parallax_scale = mix(0.008, 0.044, depth);
        vec2 uv = clamp((uv_flipped - 0.5) * 0.96 + 0.5 + vec2(u_cam.x, -u_cam.y) * parallax_scale, 0.002, 0.998);
        // Mélange en espace linéaire approximatif (c*c -> mix -> sqrt) + CAS sur pas exact 4K (1/3840, 1/2160)
        vec2 tx = vec2(1.0 / 3840.0, 1.0 / 2160.0);
        vec3 c_a = texture(u_bg_a, uv).rgb;
        vec3 n_a = texture(u_bg_a, uv + vec2(0.0, tx.y)).rgb;
        vec3 s_a = texture(u_bg_a, uv - vec2(0.0, tx.y)).rgb;
        vec3 e_a = texture(u_bg_a, uv + vec2(tx.x, 0.0)).rgb;
        vec3 w_a = texture(u_bg_a, uv - vec2(tx.x, 0.0)).rgb;

        vec3 c_b = texture(u_bg_b, uv).rgb;
        vec3 n_b = texture(u_bg_b, uv + vec2(0.0, tx.y)).rgb;
        vec3 s_b = texture(u_bg_b, uv - vec2(0.0, tx.y)).rgb;
        vec3 e_b = texture(u_bg_b, uv + vec2(tx.x, 0.0)).rgb;
        vec3 w_b = texture(u_bg_b, uv - vec2(tx.x, 0.0)).rgb;

        // Transition continue Hermite S(t)=3t^2-2t^3 en lumière linéaire
        float w_h = u_weight * u_weight * (3.0 - 2.0 * u_weight);
        vec3 c = sqrt(mix(c_a * c_a, c_b * c_b, w_h));
        vec3 n = sqrt(mix(n_a * n_a, n_b * n_b, w_h));
        vec3 s = sqrt(mix(s_a * s_a, s_b * s_b, w_h));
        vec3 e = sqrt(mix(e_a * e_a, e_b * e_b, w_h));
        vec3 w = sqrt(mix(w_a * w_a, w_b * w_b, w_h));

        vec3 mn = min(c, min(min(n, s), min(e, w)));
        vec3 mx = max(c, max(max(n, s), max(e, w)));
        vec3 amp = clamp(min(mn, 1.0 - mx) / max(mx, vec3(0.0001)), 0.0, 1.0);
        vec3 w_cas = -0.08 * sqrt(amp);
        col = clamp((c + (n + s + e + w) * w_cas) / (1.0 + 4.0 * w_cas), mn, mx);
        used_real_photo = true;
        // Transition homogène et continue entre les 52 photos diurnes alignées
        vec3 sun_tint = mix(vec3(0.96, 0.97, 1.00), vec3(1.02, 1.01, 0.99), clamp(u_insolation, 0.0, 1.0));
        float exp_t = clamp((u_exposure - 0.55) / 0.60, 0.0, 1.0);
        float photo_exp = mix(0.93, 1.03, exp_t);
        col = col * sun_tint * photo_exp;

        // Perspective atmosphérique nocturne pilotée par la phase nocturne astronomique (indépendante des nuages)
        float night_amt = smoothstep(0.05, 0.70, u_star_alpha);
        float sky_mask = 1.0 - smoothstep(0.02, 0.34, depth);
        float horizon_band = smoothstep(0.45, 0.68, uv_flipped.y) * smoothstep(0.85, 0.55, uv_flipped.y);
        float ridge_halo = smoothstep(0.02, 0.28, depth) * smoothstep(0.55, 0.25, depth);
        col = mix(col, col * 0.95 + vec3(0.012, 0.022, 0.048), sky_mask * night_amt * 0.30);
        col += vec3(0.09, 0.15, 0.28) * (horizon_band * sky_mask * 0.55 + ridge_halo * 0.35) * night_amt * 0.18;
        // Avant-plan (Torii, Pagode, Pins) subtilement densifié sans amplifier les blocs ETC2
        float fg_mask = smoothstep(0.58, 0.95, depth);
        col = mix(col, max(col * 1.04 - vec3(0.008), vec3(0.0)), fg_mask * 0.35);

        // Ondulations & reflets Fresnel subtils sur le lac (masqués par la profondeur pour épargner le Torii/lanterne)
        float water_mask = smoothstep(0.56, 0.64, uv_flipped.y) * (1.0 - smoothstep(0.42, 0.66, depth));
        float rip1 = sin(uv_flipped.x * 95.0 + u_time * 1.15 + sin(uv_flipped.y * 140.0 - u_time * 0.8));
        float rip2 = cos(uv_flipped.y * 210.0 - u_time * 1.45 + uv_flipped.x * 40.0);
        float glint = smoothstep(0.55, 0.98, 0.5 + 0.30 * rip1 + 0.20 * rip2) * exp(-abs(v_uv.x - u_sun_pos.x) * 4.5);
        col += u_sun_color * glint * water_mask * (0.04 + 0.08 * clamp(u_insolation, 0.0, 1.0));
    } else {
        col = eval_procedural_landscape(v_uv);
    }

    // 0. Torii Gate uniquement sur le paysage procédural de secours (déjà intégré dans les photos diurnes)
    if (!used_real_photo) {
        vec2 torii_uv = clamp(vec2(v_uv.x, 1.0 - v_uv.y) + vec2(u_cam.x * 0.035, -u_cam.y * 0.025), 0.001, 0.999);
        vec4 torii = texture(u_torii_tex, torii_uv);
        if (torii.a > 0.02) {
            col = mix(col, torii.rgb * (0.85 + 0.25 * u_insolation) * u_exposure, torii.a);
        }
    }

    // 1. Brume atmosphérique et nébulosité dynamique (Québec Open-Meteo)
    if (u_cloud_cover > 0.02) {
        float mist = smoothstep(0.35, 0.75, v_uv.y) * u_cloud_cover * 0.25;
        col = mix(col, vec3(0.78, 0.82, 0.90), mist);
    }

    // Occlusion de profondeur pour les particules météo lointaines (passent derrière le Torii/Pagode/Lanterne)
    float w_depth = texture(u_depth_tex, vec2(v_uv.x, 1.0 - v_uv.y)).r;
    float far_weather_occ = 1.0 - smoothstep(0.68, 0.92, w_depth) * 0.65;
    // Zone libre sur l'escalier central : on épargne uniquement la colonne droite (Calendrier/Météo)
    float cal_clear = (v_uv.x > 0.72 && v_uv.y < 0.61) ? 0.0 : 1.0;

    // 1b. Brouillard de vallée multi-strates animé (WMO 45/48 ou très forte nébulosité)
    if (u_cloud_cover > 0.85) {
        float fog_t = clamp((u_cloud_cover - 0.85) / 0.15, 0.0, 1.0);
        float drift1 = 0.60 + 0.40 * sin(v_uv.x * 4.2 + u_time * 0.16 + sin(v_uv.y * 5.5));
        float drift2 = 0.60 + 0.40 * cos(v_uv.x * 7.8 - u_time * 0.11 + cos(v_uv.y * 3.0));
        float low_band = smoothstep(0.88, 0.12, v_uv.y) * (1.0 - smoothstep(0.52, 0.94, w_depth));
        float luma_f = dot(col, vec3(0.299, 0.587, 0.114));
        col = mix(col, vec3(luma_f) * vec3(0.88, 0.92, 0.97), fog_t * 0.35);
        col = mix(col, vec3(0.76, 0.82, 0.88), low_band * fog_t * (drift1 * 0.58 + drift2 * 0.42) * 0.68);
    }

    // 1c. Aurore / Halo OVNI nocturne par nuit claire (Open-Meteo u_cloud_cover < 0.35)
    if (u_star_alpha > 0.35 && u_cloud_cover < 0.35) {
        float clear_n = smoothstep(0.35, 0.75, u_star_alpha) * (1.0 - u_cloud_cover / 0.35);
        float sky_up = smoothstep(0.54, 0.94, v_uv.y) * (1.0 - smoothstep(0.04, 0.38, w_depth));
        float wave = 0.5 + 0.5 * sin(v_uv.x * 9.0 + u_time * 0.42 + sin(v_uv.y * 12.0 - u_time * 0.25));
        vec3 aurora_col = mix(vec3(0.10, 0.82, 0.72), vec3(0.28, 0.55, 0.98), wave);
        col += aurora_col * sky_up * clear_n * wave * 0.12;
    }

    // 1d. Éclairs d'orage double-pulse + assombrissement orageux (WMO 95..=99 -> u_rain_intensity > 0.96)
    if (u_rain_intensity > 0.96) {
        float sky_mask = 1.0 - smoothstep(0.06, 0.62, w_depth);
        col *= mix(0.82, 0.50, sky_mask);
        col = mix(col, col * vec3(0.78, 0.84, 1.04), 0.45);
        float f1 = pow(max(sin(u_time * 2.1 + sin(u_time * 4.7)), 0.0), 14.0);
        float f2 = pow(max(sin((u_time - 0.18) * 2.1 + sin((u_time - 0.18) * 4.7)), 0.0), 20.0) * 0.70;
        float sky_flash = sky_mask * smoothstep(0.22, 0.88, v_uv.y);
        // Lueur électrique continue dans les nuages d'orage + flashs double-pulse
        float cloud_glow = (0.14 + (f1 + f2) * 0.95) * sky_flash;
        col += vec3(0.60, 0.76, 1.0) * cloud_glow;
    }

    // 2. Neige procédurale 3 couches avec dérive sinusoïdale du vent (sans dépendance texture externe)
    if (u_snow_intensity > 0.02) {
        float snow_grade = clamp(u_snow_intensity, 0.0, 1.0) * 0.35;
        col = mix(col, col * vec3(0.84, 0.90, 0.98), snow_grade);

        float s1 = weather_snow_layer(v_uv, 9.0, 0.14, 0.32, u_time, 1.3);
        float s2 = weather_snow_layer(v_uv, 16.0, 0.21, 0.25, u_time, 7.9);
        float s3 = weather_snow_layer(v_uv, 26.0, 0.28, 0.18, u_time, 19.4);

        float snow_mask = (s1 * 0.95 + s2 * 0.72 * far_weather_occ + s3 * 0.50 * far_weather_occ) * u_snow_intensity * cal_clear;
        col = mix(col, vec3(0.95, 0.98, 1.0), clamp(snow_mask * 0.85, 0.0, 0.92));
    }

    // 3. Pluie procédurale 2 couches inclinées par le vent + ciel ardoise humide
    if (u_rain_intensity > 0.02) {
        float rain_grade = clamp(u_rain_intensity, 0.0, 1.0) * 0.40;
        col = mix(col, col * vec3(0.72, 0.78, 0.88), rain_grade);

        float r1 = weather_rain_layer(v_uv, vec2(30.0, 4.5), 2.4, 0.14, u_time, 3.1);
        float r2 = weather_rain_layer(v_uv, vec2(48.0, 7.0), 1.8, 0.12, u_time, 11.7);

        float rain_mask = (r1 * 0.85 + r2 * 0.55 * far_weather_occ) * u_rain_intensity * cal_clear;
        col += vec3(0.70, 0.82, 0.98) * rain_mask * 0.58;
    }

    // 4. Simulateur CRT / PVM léger (Module #47 / gaia_crt)
    if (u_crt_mode > 0.5) {
        float scan = 0.88 + 0.12 * sin(gl_FragCoord.y * 1.5707963);
        float grille = 0.96 + 0.04 * cos(gl_FragCoord.x * 2.0943951);
        col *= scan * grille;
    }

    // 5. Mire de Calibrage 4K & Overscan 4% (Module #76 / gaia_mire)
    if (u_mire_mode > 0.5) {
        vec2 d_edge = min(v_uv, 1.0 - v_uv);
        bool border_4 = (d_edge.x > 0.039 && d_edge.x < 0.041) || (d_edge.y > 0.039 && d_edge.y < 0.041);
        bool cross = (abs(v_uv.x - 0.5) < 0.0012 && abs(v_uv.y - 0.5) < 0.08) || (abs(v_uv.y - 0.5) < 0.002 && abs(v_uv.x - 0.5) < 0.045);
        if (border_4 || cross) {
            col = vec3(0.25, 0.92, 1.0);
        } else if (v_uv.y > 0.12 && v_uv.y < 0.20 && v_uv.x > 0.20 && v_uv.x < 0.80) {
            float step10 = floor((v_uv.x - 0.20) / 0.06) / 9.0;
            col = vec3(clamp(step10, 0.0, 1.0));
        } else if (v_uv.y > 0.22 && v_uv.y < 0.28 && v_uv.x > 0.20 && v_uv.x < 0.80) {
            int bar = int(floor((v_uv.x - 0.20) / 0.10));
            if (bar == 0) col = vec3(1.0, 0.0, 0.0);
            else if (bar == 1) col = vec3(0.0, 1.0, 0.0);
            else if (bar == 2) col = vec3(0.0, 0.0, 1.0);
            else if (bar == 3) col = vec3(0.0, 1.0, 1.0);
            else if (bar == 4) col = vec3(1.0, 0.0, 1.0);
            else col = vec3(1.0, 1.0, 0.0);
        }
    }

    // Tone-Mapping ACES Filmic + Accentuation Couleurs (Vibrance / Saturation / Contraste) + Micro-dithering IGN
    vec3 col_v2 = col * col;
    col = mix(col, (col_v2 * 2.51 + col * 0.12) / (col_v2 * 2.43 + col * 0.59 + 0.14), 0.42);
    float bg_luma = dot(col, vec3(0.2126, 0.7152, 0.0722));
    float max_c = max(col.r, max(col.g, col.b));
    float min_c = min(col.r, min(col.g, col.b));
    float sat = max_c - min_c;
    float vibrance = 1.24 + (1.0 - clamp(sat * 1.5, 0.0, 1.0)) * 0.24;
    col = clamp(mix(vec3(bg_luma), col, vibrance), 0.0, 1.0);
    col = clamp((col - 0.5) * 1.08 + 0.5, 0.0, 1.0);
    if (u_is_hdr > 0.5) {
        // Plancher de noir >= 0.008 linéaire (~1-1.5 nit) : évite pompage local-dimming & banding 8-bit
        vec3 lin709 = max(pow(max(col, vec3(0.0)), vec3(2.2)), vec3(0.008));
        float luma = dot(lin709, vec3(0.2126, 0.7152, 0.0722));
        float highlightMask = smoothstep(u_hdr_threshold, 1.0, luma);
        float targetNits = mix(u_diffuse_nits, u_peak_nits, highlightMask * highlightMask);
        vec3 linNits2020 = max(REC709_TO_REC2020 * (lin709 * targetNits), vec3(0.0));
        vec3 pqColor = applyDither10Bit(linearToPQ(linNits2020), gl_FragCoord.xy);
        fragColor = vec4(pqColor, 1.0);
        return;
    }
    float ign = fract(52.9829189 * fract(dot(gl_FragCoord.xy + vec2(fract(u_time) * 17.0, 0.0), vec2(0.06711056, 0.00583715))));
    col += (ign - 0.5) / 255.0;
    fragColor = vec4(col, 1.0);
}
