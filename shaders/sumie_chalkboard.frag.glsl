#version 300 es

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

