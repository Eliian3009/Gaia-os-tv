#version 300 es
precision highp float;
layout(location=0) in vec2 a_pos;
layout(location=1) in vec2 a_uv;
layout(location=2) in vec4 a_col;
uniform vec2 u_card_px;
out vec2 v_local;
void main(){ v_local = (a_uv - 0.5) * u_card_px; gl_Position = vec4(a_pos, 0.0, 1.0); }
