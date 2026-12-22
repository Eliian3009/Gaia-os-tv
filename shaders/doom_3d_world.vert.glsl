#version 300 es
precision highp float;

layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec2 a_uv;
layout(location = 2) in vec4 a_meta; // x=tex_layer, y=sector_light, z=shade, w=flags (0=solid,1=liquid,2=sky)

uniform mat4 u_view_proj;

out vec3 v_world_pos;
out vec2 v_uv;
out vec4 v_meta;

void main() {
    v_world_pos = a_pos;
    v_uv = a_uv;
    v_meta = a_meta;
    vec4 clip = u_view_proj * vec4(a_pos, 1.0);
    if (abs(clip.w) < 0.001) {
        clip.w = (clip.w < 0.0) ? -0.001 : 0.001;
    }
    gl_Position = clip;
}
