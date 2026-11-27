# -*- coding: utf-8 -*-
import re

NEW_GLASS_FRAG = r'''pub const GLASS_CARD_FRAG: &str = r#"#version 300 es
precision mediump float;

in vec2 v_uv;
in vec4 v_tint;

uniform sampler2D u_blur_tex;
uniform highp vec2 u_screen_px;
uniform mediump float u_time;
uniform mediump float u_is_focused;
uniform mediump vec3  u_border_col;
uniform highp   vec2  u_card_px;
uniform mediump float u_radius_px;

out vec4 frag_color;

float sd_rounded_box_px(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + r;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}

float frosted_hash(vec2 p) {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}

vec3 aces_tonemap(vec3 x) {
    x = max(vec3(0.0), x);
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}

void main() {
    vec2 p = (v_uv - 0.5) * u_card_px;
    vec2 half_ext = u_card_px * 0.5 - vec2(12.0);
    float d = sd_rounded_box_px(p, half_ext, u_radius_px);

    float d_shadow = sd_rounded_box_px(p - vec2(0.0, 7.0 + u_is_focused * 5.0), half_ext, u_radius_px);
    float shadow_alpha = (1.0 - smoothstep(-2.0, 14.0 + u_is_focused * 5.0, d_shadow)) * (0.24 + 0.14 * u_is_focused);

    float shape_alpha = 1.0 - smoothstep(-0.75, 0.75, d);
    float bevel_zone = smoothstep(-22.0, 0.0, d) * shape_alpha;
    vec2 edge_dir = normalize(p + vec2(0.0001));

    vec2 screen_uv = gl_FragCoord.xy / max(u_screen_px, vec2(1.0));
    vec2 refract_uv = clamp(screen_uv - edge_dir * (bevel_zone * 0.0055), vec2(0.002), vec2(0.998));
    float disp = (1.1 + u_is_focused * 1.5) * bevel_zone / max(u_screen_px.x, 1.0);
    vec3 frosted = vec3(
        texture(u_blur_tex, refract_uv + vec2(disp, 0.0)).r,
        texture(u_blur_tex, refract_uv).g,
        texture(u_blur_tex, refract_uv - vec2(disp, 0.0)).b
    );

    float is_large_panel = step(1000.0, u_card_px.x);
    float grain = (frosted_hash(gl_FragCoord.xy) - 0.5) * 0.015;

    // Base ardoise dépolie noble (85% à 90% d'opacité physique)
    // Garantit une matité somptueuse et élimine toute coupure contrastée par le relief de fond
    vec3 slate_ambient = vec3(0.085, 0.105, 0.145) + v_tint.rgb * 0.35;
    vec3 frosted_body = max(frosted * 0.65, slate_ambient);
    float tint_mix = mix(0.85, 0.90, is_large_panel);
    vec3 card_base = vec3(0.075, 0.095, 0.135) + v_tint.rgb * 0.55;
    vec3 glass_rgb = mix(frosted_body, card_base + vec3(0.04), tint_mix);

    float inner_bevel = smoothstep(0.0, 12.0, -d) * (1.0 - smoothstep(12.0, 36.0, -d)) * 0.08;
    glass_rgb += vec3(inner_bevel);

    float top_gloss = mix(smoothstep(0.55, 1.0, 1.0 - v_uv.y) * 0.12, smoothstep(0.85, 1.0, 1.0 - v_uv.y) * 0.04, is_large_panel);
    float diag_gloss = pow(max(0.0, (1.0 - v_uv.y) * 0.70 + (1.0 - v_uv.x) * 0.30), 2.2) * 0.08 * (1.0 - is_large_panel);
    float sweep = exp(-pow((v_uv.x - fract(u_time * 0.20)) * 5.5, 2.0)) * 0.12 * u_is_focused * (1.0 - is_large_panel);
    glass_rgb += vec3(top_gloss + diag_gloss + sweep + grain);

    float outer_rim = (1.0 - smoothstep(0.0, mix(2.2, 3.6, u_is_focused), abs(d))) * shape_alpha;
    float inner_rim = (1.0 - smoothstep(0.0, 2.0, abs(d + 3.5))) * shape_alpha * (0.35 + 0.45 * u_is_focused);
    float pulse = 0.90 + 0.10 * sin(u_time * 3.0);
    vec3 rim_col = mix(u_border_col * 1.05 + vec3(0.18), vec3(1.0, 0.96, 0.84) * pulse, u_is_focused);

    vec3 card_rgb = mix(glass_rgb, rim_col, clamp(outer_rim * (0.80 + 0.20 * u_is_focused) + inner_rim, 0.0, 1.0));
    card_rgb = aces_tonemap(card_rgb * 1.18);

    vec3 out_rgb = mix(vec3(0.015, 0.02, 0.035), card_rgb, shape_alpha);
    float card_alpha = shape_alpha * clamp(0.90 + u_is_focused * 0.08 + outer_rim * 0.10, 0.0, 0.98);
    float out_alpha = max(shadow_alpha * (1.0 - shape_alpha), card_alpha);

    frag_color = vec4(out_rgb, out_alpha);
}
"#;'''

# Update src/renderer.rs
with open(r"C:\GAIA-TV\gaia-native\src\renderer.rs", "r", encoding="utf-8") as f:
    r_code = f.read()

r_code = re.sub(r'pub const GLASS_CARD_FRAG: &str = r#".*?"#;', NEW_GLASS_FRAG, r_code, flags=re.DOTALL)

with open(r"C:\GAIA-TV\gaia-native\src\renderer.rs", "w", encoding="utf-8") as f:
    f.write(r_code)
print("[OK] src/renderer.rs updated with smooth frosted glass.")

# Update apply_glass_folders_and_build.ps1
with open(r"C:\GAIA-TV\gaia-native\apply_glass_folders_and_build.ps1", "r", encoding="utf-8") as f:
    ps_code = f.read()

ps_code = re.sub(r'\$newGlassFrag = @\'\s*pub const GLASS_CARD_FRAG.*?\s*\'@', f"$newGlassFrag = @'\n{NEW_GLASS_FRAG}\n'@", ps_code, flags=re.DOTALL)

with open(r"C:\GAIA-TV\gaia-native\apply_glass_folders_and_build.ps1", "w", encoding="utf-8") as f:
    f.write(ps_code)
print("[OK] apply_glass_folders_and_build.ps1 updated.")
