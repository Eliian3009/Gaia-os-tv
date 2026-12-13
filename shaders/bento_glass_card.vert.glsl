#version 300 es
precision highp float;
layout(location = 0) in vec2 a_unit; // [-1..+1]

uniform vec2  u_viewport;
uniform vec2  u_card_center;
uniform vec2  u_card_half;
uniform float u_pad;
uniform float u_focus;
uniform vec2  u_tilt;

out vec2 v_local_px;

void main() {
    float scale = 1.0 + 0.03 * u_focus;
    vec2 local = a_unit * (u_card_half + vec2(u_pad)) * scale;
    v_local_px = local / scale;

    vec3 p = vec3(local, 0.0);
    float cx = cos(u_tilt.x), sx = sin(u_tilt.x);
    float cy = cos(u_tilt.y), sy = sin(u_tilt.y);
    p = vec3(p.x * cy + p.z * sy, p.y, -p.x * sy + p.z * cy);
    p = vec3(p.x, p.y * cx - p.z * sx,  p.y * sx + p.z * cx);

    float persp = 2200.0 / (2200.0 - p.z);
    vec2 screen_px = u_card_center + p.xy * persp;
    vec2 ndc = (screen_px / u_viewport) * 2.0 - 1.0;
    gl_Position = vec4(ndc.x, -ndc.y, 0.0, 1.0);
}
