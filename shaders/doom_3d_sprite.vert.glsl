#version 300 es
precision highp float;

layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec2 a_uv;
layout(location = 2) in vec3 a_col;
layout(location = 3) in vec2 a_info; // x=kind (0..6), y=phase

uniform mat4 u_view_proj;

out vec3 v_world_pos;
out vec2 v_uv;
out vec3 v_col;
out vec2 v_info;

void main() {
    v_world_pos = a_pos;
    v_uv = a_uv;
    v_col = a_col;
    v_info = a_info;
    vec4 clip = u_view_proj * vec4(a_pos, 1.0);
    if (abs(clip.w) < 0.001) {
        clip.w = (clip.w < 0.0) ? -0.001 : 0.001;
    }
    gl_Position = clip;
}
