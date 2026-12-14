#version 300 es
// GAIA-TV OS — Shader Rétro CRT Phosphor léger PowerVR SGX (Lot 16.4 : 0 discard, mediump)
precision mediump float;

in vec2 v_uv;
uniform sampler2D u_frame;
uniform vec2 u_resolution;
uniform float u_scanline_strength;
out vec4 o_col;

void main() {
    vec2 centered = v_uv * 2.0 - 1.0;
    float r2 = dot(centered, centered);
    vec2 warped = centered * (1.0 + 0.04 * r2) * 0.5 + 0.5;
    vec2 clamped_uv = clamp(warped, vec2(0.0), vec2(1.0));
    vec3 rgb = texture(u_frame, clamped_uv).rgb;

    float scan = 0.5 + 0.5 * sin(warped.y * u_resolution.y * 3.14159);
    float mask = mix(1.0, 0.78 + 0.22 * scan, clamp(u_scanline_strength, 0.0, 1.0));
    float vig = clamp(1.0 - r2 * 0.18, 0.72, 1.0);
    o_col = vec4(rgb * mask * vig, 1.0);
}
