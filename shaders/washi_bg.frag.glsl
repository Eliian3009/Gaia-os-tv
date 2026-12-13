#version 300 es
precision mediump float;
uniform sampler2D u_tex;
uniform int u_colorblind;
uniform float u_alpha;
in vec2 v_uv;
out vec4 o_col;
void main() {
    // Photo argentique 35mm d'une véritable dalle d'ardoise humide sculptée en bas-relief (montagnes en bas, jade noir & blanc minéral)
    vec3 tex_col = texture(u_tex, v_uv).rgb;

    // Profondeur d'ardoise mouillée fidèle à la photo + léger vignettage TV
    vec2 centered = v_uv * 2.0 - 1.0;
    float vignette = clamp(1.0 - dot(centered, centered) * 0.14, 0.78, 1.0);
    vec3 rgb = pow(max(tex_col, vec3(0.0)), vec3(1.06)) * vignette;

    if (u_colorblind == 1) {
        rgb = mat3(0.625,0.700,0.000, 0.375,0.300,0.300, 0.000,0.000,0.700) * rgb;
    } else if (u_colorblind == 2) {
        rgb = mat3(0.567,0.558,0.000, 0.433,0.442,0.242, 0.000,0.000,0.758) * rgb;
    } else if (u_colorblind == 3) {
        rgb = mat3(0.950,0.000,0.000, 0.050,0.433,0.475, 0.000,0.567,0.525) * rgb;
    }
    o_col = vec4(clamp(rgb, 0.0, 1.0), clamp(u_alpha, 0.0, 1.0));
}
