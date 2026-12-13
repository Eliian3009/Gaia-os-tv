#version 300 es
precision mediump float;
in vec2 v_uv;
out vec4 fragColor;
uniform sampler2D u_src;
uniform vec2 u_halfpixel;
uniform float u_offset;

void main() {
    vec2 o = u_halfpixel * u_offset;
    vec3 sum = vec3(0.0);
    sum += texture(u_src, v_uv + vec2(-o.x * 2.0,  0.0)).rgb;
    sum += texture(u_src, v_uv + vec2(-o.x,        o.y)).rgb * 2.0;
    sum += texture(u_src, v_uv + vec2( 0.0,        o.y * 2.0)).rgb;
    sum += texture(u_src, v_uv + vec2( o.x,        o.y)).rgb * 2.0;
    sum += texture(u_src, v_uv + vec2( o.x * 2.0,  0.0)).rgb;
    sum += texture(u_src, v_uv + vec2( o.x,       -o.y)).rgb * 2.0;
    sum += texture(u_src, v_uv + vec2( 0.0,       -o.y * 2.0)).rgb;
    sum += texture(u_src, v_uv + vec2(-o.x,       -o.y)).rgb * 2.0;
    fragColor = vec4(sum / 12.0, 1.0);
}
