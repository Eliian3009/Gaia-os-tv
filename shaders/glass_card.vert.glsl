#version 300 es

layout (location = 0) in vec2 a_pos;

layout (location = 1) in vec2 a_uv;

layout (location = 2) in vec4 a_tint;



out vec2 v_local_px;

out vec2 v_uv;

out vec4 v_tint;



uniform vec2 u_card_px;

uniform vec2 u_tilt; // [tilt_x, tilt_y] en radians (±0.14 rad) piloté par le ressort Spring2D



void main() {

    v_local_px = (a_uv - 0.5) * u_card_px;

    v_uv = a_uv;

    v_tint = a_tint;



    // 7.3 Tilt 3D en perspective sur la carte sélectionnée

    vec3 p = vec3((a_uv - 0.5) * (u_card_px / vec2(1920.0, 1080.0) * 2.0), 0.0);

    float cx = cos(u_tilt.x), sx = sin(u_tilt.x);

    float cy = cos(u_tilt.y), sy = sin(u_tilt.y);

    // Rotation Y puis X

    p = vec3(p.x * cy + p.z * sy, p.y, -p.x * sy + p.z * cy);

    p = vec3(p.x, p.y * cx - p.z * sx,  p.y * sx + p.z * cx);

    float persp = 2.4 / (2.4 - p.z);

    

    vec2 card_center_ndc = a_pos - (a_uv - 0.5) * (u_card_px / vec2(1920.0, 1080.0) * 2.0);

    vec2 pos_tilt = card_center_ndc + p.xy * persp;

    gl_Position = vec4(pos_tilt, 0.0, 1.0);

}

