#version 300 es
precision highp float;
precision highp sampler2DArray;

in vec3 v_world_pos;
in vec2 v_uv;
in vec4 v_meta; // x=tex_layer, y=sector_light, z=shade, w=flags

uniform highp sampler2DArray u_wad_atlas;
uniform vec3 u_cam_pos;
uniform float u_time;
// x=bloom (0..1), y=gamma (0.7..1.6), z=dyn_lights (0/1), w=fog (0/1)
uniform vec4 u_render_opts;
uniform vec4 u_light_pos_rad[8]; // xyz=pos, w=radius (<=0 inactive)
uniform vec4 u_light_col[8];     // rgb=color, w=intensity

out vec4 frag_color;

vec3 aces_filmic(vec3 x) {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}

void main() {
    float layer = clamp(v_meta.x, 0.0, 127.0);
    float sector_light = clamp(v_meta.y, 0.08, 1.0);
    float wall_shade = v_meta.z;
    float flags = v_meta.w;

    // Ciel 360° GZDoom (secteurs F_SKY1)
    if (flags > 1.5) {
        vec3 dir = normalize(v_world_pos - u_cam_pos);
        float elev = clamp(dir.y * 1.4 + 0.25, 0.0, 1.0);
        float ridge = 0.5 + 0.5 * sin(atan(dir.z, dir.x) * 5.0 + u_time * 0.04);
        vec3 horizon = vec3(0.46, 0.16, 0.10);
        vec3 zenith  = vec3(0.05, 0.07, 0.14);
        vec3 sky = mix(horizon, zenith, smoothstep(0.0, 0.85, elev));
        sky += vec3(0.18, 0.08, 0.04) * ridge * (1.0 - elev) * 0.45;
        frag_color = vec4(aces_filmic(sky * u_render_opts.y), 1.0);
        return;
    }

    vec2 uv = v_uv;
    // Ondulation caustique sur les secteurs liquides (Nukage / Lave / Eau)
    if (flags > 0.5 && flags < 1.5) {
        uv.x += sin(v_world_pos.z * 1.8 + u_time * 2.6) * 0.045;
        uv.y += cos(v_world_pos.x * 1.8 - u_time * 2.1) * 0.045;
    }

    vec3 albedo = texture(u_wad_atlas, vec3(uv, layer)).rgb;

    // Éclairage sectoriel Doom + faux-contraste N/S vs E/W
    float dist = length(v_world_pos - u_cam_pos);
    float depth_atten = clamp(1.0 - dist * 0.018, 0.22, 1.0);
    vec3 lit = albedo * (sector_light * wall_shade * depth_atten * 1.15);

    // Jusqu'à 8 lumières ponctuelles dynamiques colorées GZDoom (torches, plasma, tir)
    if (u_render_opts.z > 0.5) {
        vec3 dyn_accum = vec3(0.0);
        for (int i = 0; i < 8; i++) {
            float rad = u_light_pos_rad[i].w;
            if (rad > 0.01) {
                vec3 d = u_light_pos_rad[i].xyz - v_world_pos;
                float r2 = dot(d, d);
                float inv_r = 1.0 / max(rad, 0.5);
                float atten = clamp(1.0 - sqrt(r2) * inv_r, 0.0, 1.0);
                atten = atten * atten * u_light_col[i].w;
                dyn_accum += u_light_col[i].rgb * atten;
            }
        }
        lit += albedo * dyn_accum * 1.35 + dyn_accum * (u_render_opts.x * 0.14);
    }

    // Caustiques émissives sur Nukage / Lave
    if (flags > 0.5 && flags < 1.5) {
        float w = 0.5 + 0.5 * sin(v_world_pos.x * 3.1 + u_time * 3.2) * cos(v_world_pos.z * 3.1 - u_time * 2.7);
        vec3 em = mix(vec3(0.12, 0.95, 0.30), vec3(1.0, 0.32, 0.08), step(albedo.g, albedo.r));
        lit += em * (0.28 + 0.38 * w * (0.5 + u_render_opts.x));
    }

    // Brouillard atmosphérique sectoriel GZDoom
    if (u_render_opts.w > 0.5) {
        float fog_f = 1.0 - exp(-dist * 0.032);
        vec3 fog_col = vec3(0.04, 0.045, 0.06);
        lit = mix(lit, fog_col, clamp(fog_f, 0.0, 0.88));
    }

    vec3 out_col = aces_filmic(lit * u_render_opts.y * (1.0 + u_render_opts.x * 0.18));
    frag_color = vec4(clamp(out_col, 0.0, 1.0), 1.0);
}
