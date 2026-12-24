#version 300 es
precision mediump float;

in vec3 v_world_pos;
in vec2 v_uv;
in vec3 v_col;
in vec2 v_info; // x=kind (0..6), y=phase

uniform vec3 u_cam_pos;
uniform float u_time;
// x=bloom (0..1), y=gamma (0.7..1.6), z=dyn_lights (0/1), w=fog (0/1)
uniform vec4 u_render_opts;

out vec4 frag_color;

vec3 aces_filmic(vec3 x) {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}

void main() {
    vec2 uv = v_uv;
    float cx = uv.x - 0.5;
    float kind = v_info.x;
    float phase = v_info.y;

    vec3 col = v_col;
    float alpha = 0.0;
    float emissive = 0.0;

    if (kind < 0.5) {
        // 0: Torche / Lampe (pied sombre + flamme vacillante multicouche + halo)
        float pole = smoothstep(0.11, 0.07, abs(cx)) * smoothstep(0.0, 0.04, uv.y) * smoothstep(0.60, 0.54, uv.y);
        float bowl = smoothstep(0.24, 0.18, abs(cx)) * smoothstep(0.50, 0.54, uv.y) * smoothstep(0.66, 0.60, uv.y);
        float sway = sin(u_time * 9.5 + phase + uv.y * 8.0) * 0.055 * (uv.y - 0.55);
        vec2 fp = vec2((cx - sway) * 2.9, (uv.y - 0.72) * 2.6);
        float fd = length(fp * vec2(1.0 + max(fp.y, 0.0) * 1.4, 1.0));
        float flame = smoothstep(0.72, 0.18, fd) * smoothstep(0.55, 0.62, uv.y);
        float halo = smoothstep(0.68, 0.04, length(vec2(cx, uv.y - 0.73))) * 0.38;

        vec3 metal = vec3(0.16, 0.17, 0.20) * (0.65 + 0.35 * smoothstep(-0.1, 0.1, cx));
        vec3 core_flame = mix(v_col, vec3(1.0, 0.96, 0.74), smoothstep(0.55, 0.0, fd));
        float body_a = clamp(max(pole, bowl), 0.0, 1.0);
        col = mix(metal, core_flame, clamp(flame * 1.2, 0.0, 1.0));
        col += v_col * halo;
        alpha = clamp(max(body_a, max(flame, halo * 0.85)), 0.0, 1.0);
        emissive = flame * 1.1 + halo * 0.6;
    } else if (kind < 1.5) {
        // 1: Baril explosif Nukage (fut metallique cerclee + liquide vert bouillonnant)
        float body = smoothstep(0.36, 0.32, abs(cx)) * smoothstep(0.02, 0.06, uv.y) * smoothstep(0.92, 0.86, uv.y);
        float cyl = 0.58 + 0.42 * cos(cx * 4.4);
        float ring = smoothstep(0.04, 0.015, abs(uv.y - 0.28)) + smoothstep(0.04, 0.015, abs(uv.y - 0.62));
        float ooze = smoothstep(0.31, 0.24, abs(cx)) * smoothstep(0.72, 0.78, uv.y) * smoothstep(0.90, 0.84, uv.y);
        float bubble = 0.5 + 0.5 * sin(u_time * 4.0 + cx * 14.0 + phase);
        vec3 steel = vec3(0.24, 0.27, 0.30) * cyl;
        steel = mix(steel, vec3(0.46, 0.49, 0.52) * cyl, clamp(ring, 0.0, 1.0) * 0.65);
        vec3 acid = v_col * (0.72 + 0.35 * bubble);
        col = mix(steel, acid, ooze);
        alpha = body;
        emissive = ooze * 0.65;
    } else if (kind < 2.5) {
        // 2: Ennemi (silhouette cornue + torse + yeux lumineux)
        float breathe = sin(u_time * 3.0 + phase) * 0.025;
        vec2 bp = vec2(cx, (uv.y - 0.42 - breathe) * 1.15);
        float torso = smoothstep(0.30, 0.24, length(bp * vec2(1.05, 0.72)));
        float legs = smoothstep(0.11, 0.07, abs(abs(cx) - 0.13)) * smoothstep(0.02, 0.06, uv.y) * smoothstep(0.34, 0.26, uv.y);
        float head = smoothstep(0.18, 0.13, length(vec2(cx, (uv.y - 0.73 - breathe) * 1.1)));
        float horn_l = smoothstep(0.07, 0.025, length(vec2(cx + 0.15, (uv.y - 0.85 - breathe) * 0.85)));
        float horn_r = smoothstep(0.07, 0.025, length(vec2(cx - 0.15, (uv.y - 0.85 - breathe) * 0.85)));
        float shape = clamp(max(max(torso, legs), max(head, max(horn_l, horn_r))), 0.0, 1.0);
        float eye = smoothstep(0.042, 0.018, length(vec2(abs(cx) - 0.065, uv.y - 0.745 - breathe)));
        float shade = 0.55 + 0.45 * smoothstep(0.05, 0.85, uv.y);
        col = v_col * shade;
        col = mix(col, vec3(0.22, 0.14, 0.12), max(horn_l, horn_r) * 0.7);
        col = mix(col, vec3(1.0, 0.94, 0.30), eye);
        alpha = shape;
        emissive = eye * 1.3;
    } else if (kind < 3.5) {
        // 3: PickupHealth (trousse blanche + croix rouge nette)
        float box_x = smoothstep(0.42, 0.37, abs(cx));
        float box_y = smoothstep(0.40, 0.34, abs(uv.y - 0.48));
        float box = box_x * box_y;
        float cross_h = smoothstep(0.22, 0.18, abs(cx)) * smoothstep(0.075, 0.05, abs(uv.y - 0.48));
        float cross_v = smoothstep(0.075, 0.05, abs(cx)) * smoothstep(0.21, 0.17, abs(uv.y - 0.48));
        float cross = clamp(max(cross_h, cross_v), 0.0, 1.0);
        col = mix(vec3(0.92, 0.95, 0.98), vec3(0.92, 0.14, 0.14), cross);
        alpha = box;
        emissive = 0.22;
    } else if (kind < 4.5) {
        // 4: PickupAmmo / Arme (caisse laiton/acier + bande lumineuse)
        float box_x = smoothstep(0.44, 0.39, abs(cx));
        float box_y = smoothstep(0.36, 0.30, abs(uv.y - 0.46));
        float box = box_x * box_y;
        float stripe = smoothstep(0.06, 0.03, abs(uv.y - 0.46)) * box_x;
        float glint = 0.85 + 0.15 * sin(u_time * 4.5 + phase);
        col = mix(vec3(0.24, 0.28, 0.32), v_col * glint, clamp(stripe + 0.35, 0.0, 1.0));
        alpha = box;
        emissive = stripe * 0.45;
    } else if (kind < 5.5) {
        // 5: PickupArmor / Cle (losange / carte brillante avec reflet glissant)
        float d = abs(cx) * 1.15 + abs(uv.y - 0.50) * 0.95;
        float gem = smoothstep(0.40, 0.34, d);
        float rim = smoothstep(0.38, 0.30, d) - smoothstep(0.28, 0.22, d);
        float sheen = smoothstep(0.14, 0.0, abs((uv.x + uv.y) - (fract(u_time * 0.55 + phase * 0.2) * 1.6 + 0.2)));
        col = v_col * (0.82 + 0.32 * rim) + vec3(0.95, 0.98, 1.0) * sheen * 0.45;
        alpha = gem;
        emissive = 0.35 + sheen * 0.35;
    } else {
        // 6: Decor / Pilier lampe industrielle
        float col_w = smoothstep(0.22, 0.17, abs(cx)) * smoothstep(0.0, 0.04, uv.y) * smoothstep(0.98, 0.92, uv.y);
        float top_lamp = smoothstep(0.26, 0.20, abs(cx)) * smoothstep(0.76, 0.82, uv.y) * smoothstep(0.96, 0.90, uv.y);
        col = mix(v_col * (0.55 + 0.35 * cos(cx * 5.0)), vec3(0.95, 0.92, 0.72), top_lamp);
        alpha = max(col_w, top_lamp);
        emissive = top_lamp * 0.40;
    }

    float dist = length(v_world_pos - u_cam_pos);
    float depth_atten = clamp(1.0 - dist * 0.016, 0.28, 1.0);
    vec3 lit = col * (depth_atten + emissive * (0.65 + u_render_opts.x * 0.35));

    if (u_render_opts.w > 0.5) {
        float fog_f = 1.0 - exp(-dist * 0.032);
        vec3 fog_col = vec3(0.04, 0.045, 0.06);
        lit = mix(lit, fog_col, clamp(fog_f, 0.0, 0.88));
    }

    vec3 out_col = aces_filmic(lit * u_render_opts.y * (1.0 + u_render_opts.x * 0.14));
    frag_color = vec4(clamp(out_col, 0.0, 1.0), clamp(alpha, 0.0, 1.0));
}
