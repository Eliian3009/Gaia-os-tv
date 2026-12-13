#version 300 es
precision highp float;
in vec2 v_uv;
out vec4 fragColor;
uniform sampler2D u_src;

void main() {
    fragColor = vec4(texture(u_src, v_uv).rgb, 1.0);
}
