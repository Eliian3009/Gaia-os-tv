#version 300 es
precision highp float;
uniform vec2 u_card_px;
uniform float u_radius;
in vec2 v_local;
out vec4 o_col;
float sdRoundBox(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + r;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}
void main() {
    float d = sdRoundBox(v_local, u_card_px * 0.5 - vec2(1.5), u_radius);
    float fill_a = 1.0 - smoothstep(-1.0, 1.0, d);
    float border_a = smoothstep(1.4, 0.25, abs(d));
    vec3 fill_rgb = vec3(0.025, 0.030, 0.038);
    vec3 border_rgb = vec3(0.76, 0.63, 0.41);
    vec3 rgb = mix(fill_rgb, border_rgb, border_a * 0.78);
    float alpha = max(fill_a * 0.78, border_a * 0.70);
    o_col = vec4(rgb, alpha);
}
