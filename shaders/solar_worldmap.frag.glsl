#version 300 es
precision highp float;

in vec2 v_uv;
out vec4 frag_color;

uniform sampler2D u_earth_day;    // 1024x512 COMPRESSED_RGB8_ETC2
uniform sampler2D u_earth_night;  // 1024x512 COMPRESSED_RGB8_ETC2

uniform float u_aspect;           // 1920.0 / 1080.0
uniform float u_time;
uniform vec3  u_cam_pos;          // Position 3D de la caméra (calculée CPU)
uniform vec3  u_forward;          // Vecteur forward caméra (calculé CPU)
uniform vec3  u_right;            // Vecteur right caméra (calculé CPU)
uniform vec3  u_up;               // Vecteur up caméra (calculé CPU)
uniform float u_map_morph;        // 0.0 = Globe 3D, 1.0 = Mappemonde plate

uniform vec3  u_sun_dir;          // Direction normalisée du Soleil
uniform vec3  u_moon_pos;         // Position 3D de la Lune en orbite
uniform vec2  u_beacon_latlon;    // (lat_rad, lon_rad) du continent actif
uniform vec3  u_beacon_color;     // Couleur RGB du continent actif
uniform float u_shockwave_t;      // 0.0 -> 1.0 (onde de choc)
uniform float u_night_dim;        // Confort nuit

const float PI  = 3.14159265359;
const float TAU = 6.28318530718;

// Intersection analytique rayon-sphère
vec2 intersect_sphere(vec3 ro, vec3 rd, vec3 center, float radius) {
    vec3 oc = ro - center;
    float b = dot(oc, rd);
    float c = dot(oc, oc) - radius * radius;
    float h = b * b - c;
    if (h < 0.0) return vec2(-1.0);
    float s = sqrt(h);
    return vec2(-b - s, -b + s);
}

// Conversion direction 3D <-> UV équirectangulaires exacte (continents sans déformation)
vec2 dir_to_uv(vec3 n) {
    float lon = atan(n.z, n.x);
    float lat = asin(clamp(n.y, -1.0, 1.0));
    return vec2(lon * 0.15915494 + 0.5, 0.5 - lat * 0.31830989); // 1/TAU et 1/PI
}

vec3 latlon_to_dir(float lat, float lon) {
    float cl = cos(lat);
    return vec3(cl * cos(lon), sin(lat), cl * sin(lon));
}

// Hash pseudo-aléatoire ALU pur (0 trigonométrie, 0 SFU)
float hash12(vec2 p) {
    vec3 p3  = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

// Fond étoilé avec Voie Lactée inclinée & étoiles spectrales O/B/A/G/K
vec3 starfield(vec2 uv) {
    vec3 bg = vec3(0.003, 0.005, 0.010);
    // Bande de la Voie Lactée inclinée
    float gal_coord = (uv.x * 0.65 + uv.y * 0.76) - 0.68;
    float gal_band = exp(-gal_coord * gal_coord * 28.0);
    float gal_dust = 0.5 + 0.5 * sin(uv.x * 19.0 + uv.y * 11.0) * cos(uv.y * 23.0 - uv.x * 7.0);
    bg += vec3(0.018, 0.026, 0.048) * gal_band * (0.55 + 0.45 * gal_dust);

    vec2 p = uv * vec2(320.0, 180.0);
    vec2 fl = floor(p);
    float h = hash12(fl);
    if (h > 0.982) {
        vec2 f = fract(p) - 0.5;
        float star = clamp(1.0 - dot(f, f) * 12.0, 0.0, 1.0);
        float spec_t = fract(h * 137.5);
        vec3 star_col = mix(vec3(0.75, 0.88, 1.0), vec3(1.0, 0.88, 0.68), spec_t);
        return bg + star_col * star * (0.65 + 0.35 * sin(mod(u_time, 60.0) * 2.5 + h * 62.8));
    }
    return bg;
}

// Couche nuageuse 3D isotrope sans distorsion polaire + dérive de Coriolis
float cloud_density_at(vec2 c_uv, float t) {
    float t_mod = mod(t, 120.0);
    float lon = (c_uv.x - 0.5) * 6.2831853;
    float lat = (0.5 - c_uv.y) * 3.14159265;
    float cl = cos(lat);
    vec3 p3 = vec3(cl * cos(lon), sin(lat), cl * sin(lon));
    float drift = (-0.004 * cl * cos(lat * 2.0)) * t_mod;
    vec3 q = p3 + vec3(drift, 0.0, -drift * 0.6);
    float w1 = sin(q.x * 7.5 + sin(q.y * 5.2 + t_mod * 0.03)) * cos(q.z * 7.5 + sin(q.x * 4.8));
    float w2 = sin((q.x * 1.1 - q.y * 1.4 + q.z * 0.9) * 14.5 - t_mod * 0.04) * cos((q.y * 1.2 + q.z * 1.3) * 11.0);
    float w3 = sin((q.x + q.y + q.z) * 24.0 + t_mod * 0.06) * 0.5;
    float field = 0.50 + 0.24 * w1 + 0.18 * w2 + 0.10 * w3;
    return smoothstep(0.60, 0.80, field);
}

// Interleaved Gradient Noise (Jimenez 2014) : anti-banding 8-bit ciel nocturne & terminateur Rayleigh (0 discard)
float ign_dither(vec2 frag_coord) {
    vec3 magic = vec3(0.06711056, 0.00583715, 52.9829189);
    return fract(magic.z * fract(dot(frag_coord, magic.xy)));
}

vec3 dither_8bit(vec3 col) {
    float n = (ign_dither(gl_FragCoord.xy) - 0.5) / 255.0;
    return clamp(col + vec3(n), 0.0, 1.0);
}

// Tone-Mapping AgX (préserve la saturation des couchers de soleil, aurores & néons sans délavage)
vec3 aces_filmic(vec3 x) {
    // Matrice AgX compacte + courbe sigmoïde haute dynamique
    const mat3 agx_in = mat3(
        0.842479, 0.042328, 0.042375,
        0.078433, 0.878468, 0.078433,
        0.079223, 0.079166, 0.879142
    );
    const mat3 agx_out = mat3(
         1.196879, -0.052896, -0.052971,
        -0.098020,  1.151903, -0.098043,
        -0.099029, -0.098961,  1.151073
    );
    vec3 v = agx_in * max(x, vec3(0.0));
    vec3 v2 = v * v;
    vec3 c = (v2 * 2.51 + v * 0.08) / (v2 * 2.43 + v * 0.59 + 0.14);
    return clamp(agx_out * c, 0.0, 1.0);
}

// Modèle géologique de bathymétrie & topographie mondiale (Marie Tharp & Bruce Heezen / NASA)
// 100% C2-Continu sur la sphère 3D (zéro couture de méridien, zéro discontinuité, 0 discard PowerVR BXE-4-32)
float geological_elevation(vec3 n_dir, float ocean_mask, float land_mask, float lum) {
    float lon_rad = atan(n_dir.z, n_dir.x);
    float lat_rad = asin(clamp(n_dir.y, -1.0, 1.0));
    float lon_deg = lon_rad * 57.2957795;
    float lat_deg = lat_rad * 57.2957795;

    // Distance angulaire minimale continue sur [-180° .. +180°] sans couture au méridien 180°
    #define ANG_DIST(lon, tgt) min(abs((lon) - (tgt)), 360.0 - abs((lon) - (tgt)))

    // --- 1. Dorsale médio-atlantique (Mid-Atlantic Ridge - MAR) ---
    float mar_lon = -28.0 + 13.0 * sin(lat_rad * 1.5) - 6.0 * cos(lat_rad * 2.8);
    float d_mar = ANG_DIST(lon_deg, mar_lon);
    float mar_flanks = exp(-d_mar * d_mar * 0.035);
    float mar_rift   = 1.0 - 0.40 * exp(-d_mar * d_mar * 0.25);
    float mar_faults = 1.0 + 0.20 * sin(lat_deg * 2.2 + sin(lon_deg * 0.5));
    float mar_envelope = smoothstep(45.0, 15.0, d_mar);
    float ridge_mar  = mar_flanks * mar_rift * mar_faults * mar_envelope;

    // --- 2. Dorsale du Pacifique oriental (East Pacific Rise - EPR) ---
    float epr_lon = -112.0 + 16.0 * sin(lat_rad * 1.1);
    float d_epr = ANG_DIST(lon_deg, epr_lon);
    float epr_envelope = smoothstep(50.0, 18.0, d_epr);
    float ridge_epr = exp(-d_epr * d_epr * 0.025) * (1.0 + 0.15 * sin(lat_deg * 1.8)) * epr_envelope;

    // --- 3. Dorsale centrale indienne (Triple Junction) ---
    float ind_lon = 72.0 + 18.0 * sin(lat_rad * 1.8);
    float d_ind = ANG_DIST(lon_deg, ind_lon);
    float ind_lat_mask = smoothstep(-68.0, -55.0, lat_deg) * smoothstep(28.0, 15.0, lat_deg);
    float ind_envelope = smoothstep(40.0, 15.0, d_ind) * ind_lat_mask;
    float ridge_ind = exp(-d_ind * d_ind * 0.030) * ind_envelope;

    // --- 4. Plaines abyssales et fractures océaniques (texture Bruce Heezen) ---
    float abyssal_hills = (sin(lon_rad * 36.0 + lat_rad * 12.0) * cos(lat_rad * 26.0) 
                         + sin(lon_rad * 72.0) * 0.5) * 0.06;

    // --- 5. Fosses océaniques subductives (Mariannes, Pérou-Chili) ---
    float d_mariana = length(vec2(ANG_DIST(lon_deg, 142.0), lat_deg - 11.5));
    float mariana = exp(-d_mariana * d_mariana * 0.04) * 0.45;

    float trench_lat_mask = smoothstep(-60.0, -50.0, lat_deg) * smoothstep(12.0, 2.0, lat_deg);
    float d_trench_andes = ANG_DIST(lon_deg, -75.0);
    float trench_andes = exp(-d_trench_andes * d_trench_andes * 0.20) * trench_lat_mask * 0.40;

    float ocean_bathymetry = (ridge_mar * 0.65 + ridge_epr * 0.50 + ridge_ind * 0.45 + abyssal_hills - mariana - trench_andes);

    // --- 6. Relief continental lisse C2 (Grandes chaînes orogéniques) ---
    float andes_lat = smoothstep(-58.0, -50.0, lat_deg) * smoothstep(12.0, 4.0, lat_deg);
    float d_andes = ANG_DIST(lon_deg, -71.0 + 4.0 * sin(lat_rad * 2.0));
    float andes_spine = exp(-d_andes * d_andes * 0.12) * andes_lat * 0.60;

    float rockies_lat = smoothstep(25.0, 34.0, lat_deg) * smoothstep(65.0, 56.0, lat_deg);
    float d_rockies = ANG_DIST(lon_deg, -112.0);
    float rockies = exp(-d_rockies * d_rockies * 0.06) * rockies_lat * 0.45;

    float d_himalayas = length(vec2(ANG_DIST(lon_deg, 88.0) * 0.6, lat_deg - 32.0));
    float himalayas = exp(-d_himalayas * d_himalayas * 0.03) * 0.75;

    float d_alps = length(vec2(ANG_DIST(lon_deg, 20.0) * 0.4, lat_deg - 45.0));
    float alps = exp(-d_alps * d_alps * 0.05) * 0.40;

    // Atténuation douce du relief de luminance sur les calottes de glace polaire
    float polar_cap_zone = clamp((abs(lat_deg) - 62.0) / 18.0, 0.0, 1.0);
    float land_orogeny = (lum - 0.25) * (1.0 - polar_cap_zone * 0.70) * 2.2 + andes_spine + rockies + himalayas + alps;

    return mix(ocean_bathymetry * 0.42 - 0.25, land_orogeny, land_mask);
}

// Rendu complet de la Terre (Surface NASA, Bathymétrie Heezen-Tharp, Relief 3D, Nuages avec ombre portée & Atmosphère - 0 discard TBDR)
vec3 shade_earth(vec3 n, vec3 view_dir, vec3 sun_dir, bool is_flat) {
    vec2 uv = dir_to_uv(n);

    mediump vec3 day_tex   = texture(u_earth_day, uv).rgb;
    mediump vec3 night_tex = texture(u_earth_night, uv).rgb;

    // Détection Océan vs Terre (sur NASA Blue Marble, l'océan a une nette dominante bleue)
    mediump float ocean_mask = clamp((day_tex.b - max(day_tex.r, day_tex.g) * 1.02) * 5.0, 0.0, 1.0);
    mediump float land_mask  = 1.0 - ocean_mask;
    mediump float lum        = dot(day_tex, vec3(0.299, 0.587, 0.114));

    // 1. Modèle géologique unifié & Relief dérivé en espace écran cohérent (TBDR & SIMD vectoriel)
    float total_h = geological_elevation(n, ocean_mask, land_mask, lum);
    
    // Gradient régulier avec atténuation sur le limbe (évite les artefacts 2x2 quad dFdx/dFdy sur PowerVR TBDR)
    float limb_fade = is_flat ? 1.0 : smoothstep(0.0, 0.18, max(dot(n, view_dir), 0.0));
    vec3 d_px = dFdx(n);
    vec3 d_py = dFdy(n);
    float dh_x = clamp(dFdx(total_h), -0.12, 0.12) * limb_fade;
    float dh_y = clamp(dFdy(total_h), -0.12, 0.12) * limb_fade;

    // Calottes polaires géographiques (Arctique / Groenland / Antarctique)
    float polar_cap = clamp(smoothstep(0.20, 0.08, uv.y) + smoothstep(0.80, 0.90, uv.y), 0.0, 1.0);

    // Relief adouci sur les calottes de glace, accentué sur les chaînes montagneuses continentales
    float bump_strength = mix(mix(4.5, 10.5, land_mask), 1.4, polar_cap);
    vec3 bump_normal = normalize(n - (d_px * dh_x + d_py * dh_y) * bump_strength);

    // 2. Ombre portée des nuages décalée vers le Soleil (0 discard)
    float cloud_height_offset = 0.032;
    vec3 shadow_sample_dir = normalize(n + sun_dir * cloud_height_offset);
    vec2 shadow_uv = dir_to_uv(shadow_sample_dir);
    float cloud_shadow_amt = cloud_density_at(shadow_uv, u_time);
    float shadow_factor = 1.0 - cloud_shadow_amt * 0.42;

    // Nuages au-dessus de la surface
    vec3 above_cloud_dir = normalize(n + n * 0.012);
    vec2 above_uv = dir_to_uv(above_cloud_dir);
    float cloud_cov = cloud_density_at(above_uv, u_time);

    // Éclairage diurne vectorisé + Half-Lambert (Valve) pour un relief doux sans coupure dure
    mediump float ndotl_raw  = dot(n, sun_dir);
    mediump float ndotl_bump = dot(bump_normal, sun_dir);
    mediump float day_factor = smoothstep(-0.14, 0.14, ndotl_raw); // Transition crépusculaire douce
    mediump float hl_bump    = clamp(ndotl_bump * 0.5 + 0.5, 0.0, 1.0);
    mediump float diff_relief = mix(clamp(ndotl_bump, 0.0, 1.0), hl_bump * hl_bump, 0.42);

    // Lueur crépusculaire dorée/orangée de Mie au terminateur
    mediump float twilight = clamp(1.0 - abs(ndotl_raw) / 0.14, 0.0, 1.0);

    // Bathymétrie Beer-Lambert (absorption exponentielle RVB selon la profondeur optique)
    mediump float coastal_t  = clamp(day_tex.g * 2.2, 0.0, 1.0);
    mediump float t_depth    = clamp((total_h + 0.30) * 2.5, 0.0, 1.0);
    mediump float opt_depth  = (1.0 - t_depth) * 4.2 + (1.0 - coastal_t) * 1.4;
    mediump vec3 beer_absorb = exp(-vec3(0.52, 0.18, 0.065) * opt_depth);
    mediump vec3 ocean_col   = mix(vec3(0.015, 0.045, 0.095), vec3(0.14, 0.42, 0.52), beer_absorb);

    // Amélioration visuelle des continents : micro-détail géologique 3D continu, contraste végétation/déserts & sommets enneigés
    mediump float micro_detail = 0.5 + 0.28 * sin(n.x * 110.0 + n.z * 75.0) * cos(n.y * 110.0) + 0.22 * sin(n.z * 175.0 - n.x * 95.0);
    mediump float ridge_snow = smoothstep(0.32, 0.62, total_h) * land_mask * (1.0 - polar_cap);
    mediump vec3 land_rich = day_tex * (0.98 + (micro_detail - 0.5) * 0.24);
    land_rich = mix(land_rich, vec3(0.88, 0.92, 0.97), ridge_snow * 0.55);
    mediump vec3 surface = mix(land_rich * 1.12, ocean_col, ocean_mask * 0.90);
    mediump vec3 polar_snow = vec3(0.96, 0.98, 1.0);
    surface = mix(surface, polar_snow, polar_cap * 0.95);

    // Spéculaire océanique physique : BRDF Microfacettes GGX + Fresnel de Schlick
    vec3 half_v = normalize(sun_dir + view_dir);
    float ndoth = max(dot(n, half_v), 0.0);
    float vdoth = max(dot(view_dir, half_v), 0.0);
    float alpha_ggx = 0.16;
    float a2 = alpha_ggx * alpha_ggx;
    float denom_ggx = ndoth * ndoth * (a2 - 1.0) + 1.0;
    float d_ggx = a2 / (3.14159265 * denom_ggx * denom_ggx + 1e-4);
    float fresnel_ocean = 0.02 + 0.98 * pow(1.0 - vdoth, 5.0);
    float spec = clamp(d_ggx * fresnel_ocean * 0.65, 0.0, 1.5) * ocean_mask * (1.0 - cloud_cov * 0.85) * (1.0 - polar_cap * 0.90) * day_factor * (is_flat ? 0.0 : 1.0);
    vec3 spec_col = mix(vec3(0.95, 0.98, 1.0), vec3(1.0, 0.82, 0.55), twilight);

    // Villes nocturnes nettes : amas urbains dorés précis sans gros halos flous
    float night_factor = 1.0 - day_factor;
    float city_raw = max(night_tex.r, max(night_tex.g, night_tex.b));
    float city_grid = 0.50 + 0.50 * sin(n.x * 520.0 + n.z * 190.0) * cos(n.y * 520.0 - n.x * 160.0);
    float city_mask = smoothstep(0.20, 0.44, city_raw) * land_mask * (1.0 - clamp(polar_cap * 1.4, 0.0, 1.0));
    float city_core = pow(smoothstep(0.28, 0.62, city_raw), 1.4) * land_mask * city_grid;
    vec3 city_glow = vec3(1.0, 0.64, 0.22) * pow(city_mask, 1.7) * 0.70 + vec3(1.0, 0.91, 0.62) * city_core * 1.85;
    vec3 city_lights = (night_tex * 0.75 * city_mask + city_glow) * night_factor * (1.0 - cloud_shadow_amt * 0.25);

    // Continents clairement visibles de nuit : éclairage lunaire bleu-argenté + relief 3D + liseré côtier
    vec3 moon_dir = normalize(vec3(-sun_dir.x * 0.6 + view_dir.x * 0.5, 0.35, -sun_dir.z * 0.6 + view_dir.z * 0.5));
    float moon_diff = clamp(dot(bump_normal, moon_dir) * 0.65 + 0.35, 0.20, 1.0);
    float coast_edge = clamp((abs(dFdx(land_mask)) + abs(dFdy(land_mask))) * 2.8, 0.0, 0.38);
    vec3 night_land = surface * vec3(0.11, 0.17, 0.28) * moon_diff + vec3(0.12, 0.25, 0.40) * coast_edge;
    vec3 night_ocean = ocean_col * vec3(0.16, 0.24, 0.38);
    vec3 night_ambient = mix(night_ocean, night_land, land_mask);
    night_ambient = mix(night_ambient, polar_snow * vec3(0.14, 0.20, 0.30), polar_cap * 0.90);

    // Éclairage physique naturel + Test d'éclipse solaire géométrique (cône d'ombre Umbra/Penumbra lunaire)
    vec3 to_moon = n - u_moon_pos;
    float proj_m = dot(to_moon, sun_dir);
    float eclipse_shadow = 1.0;
    if (proj_m < 0.0) {
        float d_perp = length(to_moon - proj_m * sun_dir);
        eclipse_shadow = mix(0.45, 1.0, smoothstep(0.06, 0.22, d_perp));
    }
    vec3 sun_col = mix(vec3(1.0, 0.98, 0.95), vec3(1.0, 0.52, 0.22), twilight * 0.75) * eclipse_shadow;
    vec3 ambient_light = mix(vec3(0.06, 0.10, 0.18), vec3(0.08, 0.12, 0.18), day_factor);
    vec3 lit_surface = surface * (ambient_light + sun_col * diff_relief * shadow_factor)
                     + spec_col * spec * 0.85 * shadow_factor * eclipse_shadow;

    vec3 col = mix(night_ambient + city_lights, lit_surface, day_factor);

    // Courants marins & Vents-jets animés (Flowlines Gulf Stream / Kuroshio)
    float t_flow = mod(u_time, 120.0);
    float gyre = sin(uv.x * 48.0 - t_flow * 0.85 + sin(uv.y * 18.0) * 2.5) * cos(uv.y * 28.0 + t_flow * 0.35);
    float flowline = smoothstep(0.86, 0.99, gyre) * ocean_mask * (1.0 - polar_cap) * 0.12;
    col += vec3(0.18, 0.72, 0.92) * flowline;

    // Points chauds sismiques & volcaniques pulsants (Ceinture de Feu / Islande / Dorsale)
    float seis_t = fract(u_time * 0.35);
    vec3 ring_fire_1 = latlon_to_dir(0.62, 2.43);   // Japon / Mont Fuji
    vec3 ring_fire_2 = latlon_to_dir(1.13, -0.38);  // Islande
    vec3 ring_fire_3 = latlon_to_dir(-0.58, -1.24); // Andes / Chili
    float d_s1 = acos(clamp(dot(n, ring_fire_1), -1.0, 1.0));
    float d_s2 = acos(clamp(dot(n, ring_fire_2), -1.0, 1.0));
    float d_s3 = acos(clamp(dot(n, ring_fire_3), -1.0, 1.0));
    float d_s = min(d_s1, min(d_s2, d_s3));
    float seis_ring = smoothstep(0.010, 0.0, abs(d_s - seis_t * 0.085)) * (1.0 - seis_t) * 0.65;
    col += vec3(1.0, 0.42, 0.16) * seis_ring;

    // Composition des nuages avec Subsurface Scattering (SSS) solaire le jour & voile lunaire bleu-argenté la nuit
    float sss_cloud = pow(clamp(dot(n, sun_dir) * 0.5 + 0.5, 0.0, 1.0), 2.0) * (1.0 - cloud_cov * 0.45);
    float twi_lit = twilight * smoothstep(-0.14, 0.05, ndotl_raw);
    vec3 cloud_day = mix(vec3(0.98, 0.99, 1.0), vec3(1.0, 0.62, 0.32), twi_lit) + vec3(0.22, 0.12, 0.04) * sss_cloud * twi_lit;
    vec3 cloud_night = vec3(0.08, 0.13, 0.24) * (0.55 + 0.45 * moon_diff);
    vec3 cloud_final = mix(cloud_night, cloud_day, day_factor);
    col = mix(col, cloud_final, cloud_cov * (is_flat ? 0.14 : mix(0.24, 0.72, day_factor)));

    // Aurores Boréales & Australes 3D soyeuses (0 rayonnement polaire, coordonnées cartésiennes n.xz)
    float mag_lat = abs(n.y);
    float oval = exp(-pow((mag_lat - 0.912) / 0.036, 2.0));
    float t_a = mod(u_time, 120.0);
    float ribbon1 = sin(n.x * 18.0 + n.z * 14.0 + t_a * 0.45);
    float ribbon2 = cos(n.z * 23.0 - n.x * 16.0 - t_a * 0.32);
    float rays = 0.72 + 0.28 * sin(atan(n.z, n.x) * 28.0 + t_a * 0.7);
    float curtain = smoothstep(0.15, 0.95, 0.5 + 0.35 * ribbon1 + 0.25 * ribbon2) * rays;
    float aur_int = oval * curtain * night_factor * (is_flat ? 0.12 : 0.78);
    vec3 aur_col = mix(vec3(0.12, 0.95, 0.50), vec3(0.55, 0.24, 0.95), smoothstep(0.89, 0.94, mag_lat));
    col += aur_col * aur_int;

    // Méridiens des fuseaux horaires (15°) & Équateur très discrets
    float lon_deg_g = atan(n.z, n.x) * 57.2957795;
    float mer_dist = abs(fract(lon_deg_g / 15.0 + 0.5) - 0.5) * 15.0;
    float eq_dist = abs(n.y) * 57.2957795;
    float grid_line = (smoothstep(0.32, 0.05, mer_dist) * (1.0 - polar_cap) + smoothstep(0.38, 0.06, eq_dist)) * 0.045;
    col += vec3(0.35, 0.75, 0.98) * grid_line;

    // Diffusion atmosphérique Rayleigh + Phase de Mie (Henyey-Greenstein) & Fresnel sur le limbe
    if (!is_flat) {
        float ndotv = clamp(dot(n, view_dir), 0.0, 1.0);
        float rim = 1.0 - ndotv;
        float fresnel_atmo = 0.04 + 0.96 * pow(rim, 5.0);
        float rim3 = rim * rim * rim;

        float cos_theta = dot(-view_dir, sun_dir);
        float g_mie = 0.76;
        float hg_denom = max(1.0 + g_mie * g_mie - 2.0 * g_mie * cos_theta, 0.08);
        float mie_phase = (1.0 - g_mie * g_mie) / (4.0 * 3.14159265 * pow(hg_denom, 1.5));

        vec3 atmo_color = mix(vec3(0.12, 0.45, 0.95), vec3(0.35, 0.72, 1.0), ndotl_raw * 0.5 + 0.5);
        vec3 atmo_rim = atmo_color * rim3 * (0.35 + 0.65 * day_factor) * 0.85;
        atmo_rim += vec3(1.0, 0.48, 0.18) * rim3 * (twilight * 0.85 + clamp(mie_phase * 0.22, 0.0, 0.55));
        col += atmo_rim;

        // Reflet verre pur Schlick Fresnel
        col += vec3(0.70, 0.88, 1.0) * fresnel_atmo * 0.24;
    }

    // Balise GPS du pays actif
    vec3 beacon_dir = latlon_to_dir(u_beacon_latlon.x, u_beacon_latlon.y);
    float cos_b = dot(n, beacon_dir);
    if (cos_b > 0.985) {
        float ang = sqrt(max(1.0 - cos_b, 0.0) * 2.0);
        float core_dot = clamp((0.035 - ang) * 40.0, 0.0, 1.0);
        float pulse_r = 0.03 + 0.04 * fract(u_time * 0.70);
        float pulse_ring = clamp((0.012 - abs(ang - pulse_r)) * 80.0, 0.0, 1.0) * (1.0 - fract(u_time * 0.70));
        col += u_beacon_color * (core_dot * 1.5 + pulse_ring * 0.9);
    }

    return col;
}

void main() {
    vec2 p = (v_uv * 2.0 - 1.0);
    p.x *= u_aspect;

    vec3 sun_dir = normalize(u_sun_dir);

    // Mode 3D pur ultra-optimisé (chemin rapide 60 FPS PowerVR BXE-4-32)
    if (u_map_morph < 0.005) {
        float p_sq = dot(p, p);
        // Au-delà de r^2 = 3.2 (coins extrêmes), c'est l'espace stellaire direct tout en gardant Lune & satellites visibles
        if (p_sq > 3.2) {
            frag_color = vec4(dither_8bit(starfield(v_uv) * u_night_dim), 1.0);
            return;
        }

        vec3 rd = normalize(u_forward * 1.85 + u_right * p.x + u_up * p.y);
        vec3 cam_pos = u_cam_pos;
        vec2 hit_e = intersect_sphere(cam_pos, rd, vec3(0.0), 1.0);
        if (hit_e.x > 0.0) {
            vec3 hit_p = cam_pos + rd * hit_e.x;
            vec3 n = normalize(hit_p);
            vec3 col = shade_earth(n, -rd, sun_dir, false) * u_night_dim;
            // Loi optique grand-angle cos^4(theta)
            float cos_v = clamp(dot(rd, u_forward), 0.72, 1.0);
            float vig = cos_v * cos_v * cos_v * cos_v;
            frag_color = vec4(dither_8bit(aces_filmic(col * mix(0.84, 1.0, vig))), 1.0);
            return;
        } else {
            // Espace lointain (étoiles + halo atmosphérique externe)
            vec3 col = starfield(v_uv);
            float b_earth = dot(cam_pos, rd);
            if (b_earth < 0.0) {
                vec3 closest = cam_pos - rd * b_earth;
                float d_sq = dot(closest, closest);
                if (d_sq < 1.1664) { // 1.08^2
                    float dist_axis = sqrt(d_sq);
                    float d = clamp((dist_axis - 1.0) * 12.5, 0.0, 1.0);
                    float outer_halo = (1.0 - d) * (1.0 - d);
                    float sun_facing = max(dot(closest / dist_axis, sun_dir), 0.0);
                    vec3 halo_col = mix(vec3(0.08, 0.22, 0.65), vec3(0.20, 0.50, 1.0), sun_facing);
                    col += halo_col * outer_halo * (0.2 + 0.8 * sun_facing) * 0.45;
                }
                // Halo magnétique discret (sans lignes coupées dans l'espace)
                if (d_sq > 1.02 && d_sq < 2.20) {
                    float r_field = sqrt(d_sq);
                    vec3 dir_f = closest / r_field;
                    float cos_lat2 = max(1.0 - dir_f.y * dir_f.y, 0.05);
                    float L_shell = r_field / cos_lat2;
                    float van_allen = exp(-pow((L_shell - 1.55) / 0.16, 2.0)) * cos_lat2 * 0.035;
                    col += vec3(0.45, 0.28, 0.88) * van_allen;
                }
                // Satellites orbitaux (ISS, Hubble, GPS) avec entrée dans l'ombre de la Terre
                float t_sat = mod(u_time, 360.0);
                for (int si = 0; si < 3; si++) {
                    float ang_s = t_sat * (0.28 + float(si) * 0.11) + float(si) * 2.1;
                    float r_s = 1.13 + float(si) * 0.06;
                    vec3 sat_pos = vec3(cos(ang_s) * r_s, sin(ang_s) * (0.45 - float(si) * 0.15) * r_s, sin(ang_s) * 0.85 * r_s);
                    float sat_b = dot(cam_pos - sat_pos, rd);
                    if (sat_b < 0.0) {
                        float d_sat = length((cam_pos - sat_pos) - rd * sat_b);
                        float sat_lit = (dot(sat_pos, sun_dir) > 0.0 || length(sat_pos - dot(sat_pos, sun_dir) * sun_dir) > 1.0) ? 1.0 : 0.15;
                        col += vec3(0.65, 0.92, 1.0) * exp(-d_sat * d_sat * 4500.0) * sat_lit * 1.4;
                    }
                }
            }
            // Lune 3D texturée (cratères, mers lunaires & phase solaire réelle)
            vec3 moon_center = normalize(u_moon_pos) * 3.15;
            vec2 hit_m = intersect_sphere(cam_pos, rd, moon_center, 0.14);
            if (hit_m.x > 0.0) {
                vec3 m_p = cam_pos + rd * hit_m.x;
                vec3 nm = normalize(m_p - moon_center);
                float crater = 0.5 + 0.30 * sin(nm.x * 26.0 + nm.y * 19.0) * cos(nm.z * 22.0) + 0.20 * sin(nm.y * 42.0 - nm.z * 31.0);
                vec3 m_alb = mix(vec3(0.32, 0.34, 0.38), vec3(0.76, 0.78, 0.80), smoothstep(0.32, 0.72, crater));
                float m_hl = clamp(dot(nm, sun_dir) * 0.5 + 0.5, 0.0, 1.0);
                float m_diff = mix(clamp(dot(nm, sun_dir), 0.02, 1.0), m_hl * m_hl, 0.35);
                float m_rim = pow(1.0 - max(dot(nm, -rd), 0.0), 3.0) * 0.14 * m_diff;
                // Test d'éclipse lunaire (ombre de la Terre sur la Lune)
                float proj_e = dot(moon_center, sun_dir);
                float umbra = (proj_e < 0.0) ? smoothstep(0.85, 1.05, length(moon_center - proj_e * sun_dir)) : 1.0;
                vec3 m_col = (m_alb * m_diff + vec3(0.85, 0.90, 1.0) * m_rim) * mix(vec3(0.65, 0.18, 0.08), vec3(1.0), umbra);
                col = m_col;
            }
            frag_color = vec4(dither_8bit(aces_filmic(col * u_night_dim)), 1.0);
            return;
        }
    }

    // Chemin Morphing Mappemonde / Planisphère
    float m = clamp(u_map_morph, 0.0, 1.0);
    vec3 col_3d = vec3(0.0);
    if (m < 0.995) {
        vec3 rd = normalize(u_forward * 1.85 + u_right * p.x + u_up * p.y);
        vec3 cam_pos = u_cam_pos;
        vec2 hit_e = intersect_sphere(cam_pos, rd, vec3(0.0), 1.0);
        col_3d = (hit_e.x > 0.0) ? shade_earth(normalize(cam_pos + rd * hit_e.x), -rd, sun_dir, false) : starfield(v_uv);
    }

    vec3 col_2d = vec3(0.012, 0.018, 0.028);
    if (m > 0.005) {
        vec2 map_uv = (v_uv - vec2(0.06, 0.12)) / vec2(0.88, 0.76);
        if (map_uv.x >= 0.0 && map_uv.x <= 1.0 && map_uv.y >= 0.0 && map_uv.y <= 1.0) {
            float lon = (map_uv.x - 0.5) * TAU;
            float lat = (map_uv.y - 0.5) * PI;
            vec3 n_flat = latlon_to_dir(lat, lon);
            col_2d = shade_earth(n_flat, n_flat, sun_dir, true);

            // Graticule équirectangulaire (méridiens/parallèles 30° + équateur)
            float gx = abs(fract(map_uv.x * 12.0 + 0.5) - 0.5);
            float gy = abs(fract(map_uv.y * 6.0 + 0.5) - 0.5);
            float eq_line = smoothstep(0.004, 0.0, abs(map_uv.y - 0.5));
            float grid_line = max(smoothstep(0.012, 0.0, gx), smoothstep(0.012, 0.0, gy)) * 0.12;
            col_2d += vec3(0.28, 0.68, 0.92) * (grid_line + eq_line * 0.22);

            // Liseré de cadre fin autour du planisphère
            float edge = min(min(map_uv.x, 1.0 - map_uv.x), min(map_uv.y, 1.0 - map_uv.y));
            float border = smoothstep(0.004, 0.0, edge);
            col_2d = mix(col_2d, vec3(0.35, 0.80, 0.98), border * 0.65);
        } else {
            col_2d = starfield(v_uv) * 0.75;
        }
    }

    float morph_s = m * m * (3.0 - 2.0 * m);
    vec3 final_col = mix(col_3d, col_2d, morph_s) * u_night_dim;

    frag_color = vec4(dither_8bit(aces_filmic(final_col)), 1.0);
}
