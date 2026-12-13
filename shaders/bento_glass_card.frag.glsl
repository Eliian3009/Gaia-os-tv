#version 300 es
precision mediump float;
in vec2 v_local_px;
out vec4 fragColor;

uniform sampler2D u_blur_tex;
uniform highp vec2      u_inv_screen;
uniform highp vec2      u_card_half;
uniform highp float     u_radius;
uniform highp vec2      u_sun_pos;
uniform highp vec3      u_tint_rgb;
uniform highp float     u_tint_alpha;
uniform highp float     u_focus;

float sdRoundedBox(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

float ign(vec2 p) {
    return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715))));
}

void main() {
    float d = sdRoundedBox(v_local_px, u_card_half, u_radius);

    // Ombre portée SDF douce (0 multipass, 0 discard)
    float d_sh = sdRoundedBox(v_local_px - vec2(0.0, 9.0), u_card_half, u_radius);
    float shadow_a = smoothstep(26.0, -4.0, d_sh) * (0.24 + 0.16 * u_focus);

    float mask = smoothstep(0.85, -0.85, d);

    // Réfraction Snell-Descartes & Dispersion Chromatique R/G/B sur la bordure
    vec2 grad = normalize(vec2(dFdx(d), dFdy(d)) + 1e-5);
    float edge_band = smoothstep(-14.0, 0.0, d) * mask;
    vec2 screen_uv = gl_FragCoord.xy * u_inv_screen;
    vec2 disp = grad * edge_band;
    vec2 uv_r = clamp(screen_uv - disp * 0.0054, 0.002, 0.998);
    vec2 uv_g = clamp(screen_uv - disp * 0.0045, 0.002, 0.998);
    vec2 uv_b = clamp(screen_uv - disp * 0.0036, 0.002, 0.998);
    vec3 bg = vec3(
        texture(u_blur_tex, uv_r).r,
        texture(u_blur_tex, uv_g).g,
        texture(u_blur_tex, uv_b).b
    );

    // Vibrancy / Contraste sombre style VisionOS (évite l'aspect laiteux)
    float luma = dot(bg, vec3(0.2126, 0.7152, 0.0722));
    vec3 vibrant = mix(vec3(luma), bg, 1.18) * 0.92;

    float grain = (ign(gl_FragCoord.xy) - 0.5) * 0.010;
    vec3 glass = mix(vibrant, u_tint_rgb, u_tint_alpha) + grain;

    // Liseré spéculaire directionnel & Anneau de focus néon VisionOS 4K
    vec2 light_dir = normalize(u_sun_pos - screen_uv);
    float rim = smoothstep(-1.8, -0.2, d) * mask;
    float spec = pow(max(dot(-grad, light_dir), 0.0), 2.5);
    glass += vec3(1.0, 0.99, 0.97) * (0.32 + 0.40 * spec) * rim;

    // Halo lumineux, Color Bleeding & Onde tactile circulaire amortie sur focus
    vec3 focus_glow = mix(vec3(0.35, 0.85, 1.0), vec3(1.0, 0.82, 0.42), 0.35);
    float r_norm = length(v_local_px / max(u_card_half, vec2(1.0)));
    float ripple_wave = exp(-r_norm * 2.2) * sin(r_norm * 14.0 - u_focus * 6.2831853) * 0.08 * u_focus;
    float focus_rim = smoothstep(-3.0, 0.0, d) * mask;
    float focus_halo = smoothstep(16.0, 0.0, d_sh) * (1.0 - mask);
    glass += focus_glow * (focus_rim * 1.45 + spec * 0.40 + max(ripple_wave, 0.0)) * u_focus;
    glass += u_tint_rgb * edge_band * 0.18;

    // Ombre douce combinée au halo volumétrique extérieur
    vec3 shadow_color = mix(vec3(0.0), focus_glow * 0.70, u_focus);
    float shadow_total = (shadow_a + focus_halo * 0.50 * u_focus) * (1.0 - mask);
    vec4 out_shadow = vec4(shadow_color * shadow_total, shadow_total);

    // Verre cristallin épuré : 38% d'opacité (jusqu'à 62% en focus)
    float card_alpha = mix(0.38, 0.62, u_focus) * mask;
    vec4 out_card   = vec4(glass * card_alpha, card_alpha);
    fragColor = out_card + out_shadow;
}
