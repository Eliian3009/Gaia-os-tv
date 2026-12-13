#version 300 es
precision mediump float;
in vec2 v_uv;
out vec4 fragColor;
uniform sampler2D u_src;
uniform vec2 u_halfpixel;
uniform float u_offset;

void main() {
    vec2 o = u_halfpixel * u_offset;
    vec3 sum = texture(u_src, v_uv).rgb * 4.0;
    sum += texture(u_src, v_uv - o).rgb;
    sum += texture(u_src, v_uv + o).rgb;
    sum += texture(u_src, v_uv + vec2( o.x, -o.y)).rgb;
    sum += texture(u_src, v_uv + vec2(-o.x,  o.y)).rgb;
    fragColor = vec4(sum * 0.125, 1.0);
}
