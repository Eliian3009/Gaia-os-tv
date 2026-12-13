#version 300 es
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
