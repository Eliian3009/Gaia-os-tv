#version 300 es
precision highp float;

in vec2  v_uv;
in vec3  v_world;
in vec3  v_normal;
in float v_ao;

out vec4 frag_color;

uniform sampler2DArray u_tex_array;
uniform float u_tex_layer;
uniform vec3  u_cam_pos;
uniform vec3  u_fog_color;
uniform float u_fog_density;   // ex. 0.045
uniform float u_fog_height;    // ex. 1.8 (brouillard plus dense sous 1.8m)

// Tableau fixe de 16 lumières (Point + Spotlight)
uniform vec4 u_light_pos_rad[16];  // xyz = pos, w = radius
uniform vec4 u_light_dir_cut[16];  // xyz = dir, w = cos_cutoff
uniform vec4 u_light_col_int[16];  // rgb = color, w = intensity
uniform int  u_light_count;

void main() {
    vec4 tex = texture(u_tex_array, vec3(v_uv, u_tex_layer));
    vec3 N = normalize(v_normal);
    vec3 light_sum = vec3(0.08, 0.08, 0.10) * v_ao;

    for (int i = 0; i < 16; i++) {
        if (i >= u_light_count) break;
        vec3 to_l = u_light_pos_rad[i].xyz - v_world;
        float dist = length(to_l);
        float rad = u_light_pos_rad[i].w;
        if (dist < rad && dist > 0.001) {
            vec3 L = to_l / dist;
            float att = clamp(1.0 - dist / rad, 0.0, 1.0);
            att = att * att * u_light_col_int[i].w;

            // Cône directionnel si Spotlight (cos_cutoff > -1.0)
            float cut = u_light_dir_cut[i].w;
            float spot = (cut > -1.0)
                ? smoothstep(cut, min(cut + 0.10, 0.999), dot(-L, normalize(u_light_dir_cut[i].xyz)))
                : 1.0;

            float ndl = max(dot(N, L), 0.15);
            light_sum += u_light_col_int[i].rgb * att * spot * ndl;
        }
    }

    vec3 col = tex.rgb * light_sum;

    // Height Fog exponentiel (plus épais près du sol, 0 discard)
    float cam_dist = length(v_world - u_cam_pos);
    float height_factor = exp(-max(v_world.y - u_fog_height, 0.0) * 0.85);
    float fog_t = clamp(1.0 - exp(-cam_dist * u_fog_density * (0.35 + 0.65 * height_factor)), 0.0, 0.85);
    col = mix(col, u_fog_color, fog_t);

    frag_color = vec4(col, tex.a);
}
