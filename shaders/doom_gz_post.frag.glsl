#version 300 es
precision highp float;
precision highp sampler2DArray;

in vec2 v_uv;
uniform sampler2D u_doom_fb;
uniform highp sampler2DArray u_hd_atlas;
uniform float u_time;
// x = render_mode (0=Modern PBR+Bloom, 2=Pixel-Sharp, 3=CRT), y = bloom (0..1), z = gamma (0.7..1.6), w = crosshair (0..3)
uniform vec4 u_gz_params;

out vec4 frag_color;

vec3 aces_tonemap(vec3 x) {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}

void main() {
    float mode = u_gz_params.x;
    float bloom_amt = u_gz_params.y;
    float gamma_mul = max(u_gz_params.z, 0.5);
    float xhair = u_gz_params.w;

    vec2 tex_size = vec2(textureSize(u_doom_fb, 0));
    vec2 px = 1.0 / max(tex_size, vec2(640.0, 400.0));

    // Mode 2 : Vanilla Pixel-Sharp 1080p (échantillonnage centre de texel sans flou)
    vec2 sample_uv = v_uv;
    if (mode > 1.5 && mode < 2.5) {
        sample_uv = (floor(v_uv * tex_size) + 0.5) / tex_size;
    }

    vec3 c = texture(u_doom_fb, sample_uv).rgb;
    vec3 col = c;

    // Mode 0 : GZDoom Modern PBR + Bloom sélectif + Caustiques + Netteté xBR
    if (mode < 0.5) {
        vec3 n_col = texture(u_doom_fb, v_uv + vec2(0.0, -px.y)).rgb;
        vec3 s_col = texture(u_doom_fb, v_uv + vec2(0.0,  px.y)).rgb;
        vec3 e_col = texture(u_doom_fb, v_uv + vec2( px.x, 0.0)).rgb;
        vec3 w_col = texture(u_doom_fb, v_uv + vec2(-px.x, 0.0)).rgb;

        float hud_mask = 1.0 - smoothstep(0.76, 0.81, v_uv.y);
        float dx_gun = abs(v_uv.x - 0.50);
        float gun_x = smoothstep(0.10, 0.26, dx_gun);
        float gun_mask = mix(1.0, gun_x, 1.0 - smoothstep(0.42, 0.80, v_uv.y));
        float world_mask = clamp(hud_mask * gun_mask, 0.0, 1.0);

        vec3 neighbors = (n_col + s_col + e_col + w_col) * 0.25;
        vec3 crisp_col = clamp(c + (c - neighbors) * (0.20 * world_mask), 0.0, 1.0);

        vec2 detail_uv = v_uv * vec2(12.0, 8.0);
        vec3 hd_sample = texture(u_hd_atlas, vec3(detail_uv, 0.0)).rgb;
        col = mix(crisp_col, crisp_col * (0.78 + 0.44 * hd_sample), 0.18 * world_mask);

        // Bloom sélectif GZDoom (projectiles plasma/boules de feu/torches)
        vec3 b1 = texture(u_doom_fb, v_uv + vec2( px.x * 2.5,  px.y * 2.5)).rgb;
        vec3 b2 = texture(u_doom_fb, v_uv + vec2(-px.x * 2.5,  px.y * 2.5)).rgb;
        vec3 b3 = texture(u_doom_fb, v_uv + vec2( px.x * 2.5, -px.y * 2.5)).rgb;
        vec3 b4 = texture(u_doom_fb, v_uv + vec2(-px.x * 2.5, -px.y * 2.5)).rgb;
        vec3 glow_src = max(vec3(0.0), (b1 + b2 + b3 + b4) * 0.25 - vec3(0.62));
        col += glow_src * (bloom_amt * 1.15 * hud_mask);

        // Caustiques sur Nukage et Lave
        float nukage = clamp(crisp_col.g - max(crisp_col.r, crisp_col.b) * 0.85, 0.0, 1.0) * step(0.20, crisp_col.g);
        float lava   = clamp(crisp_col.r - max(crisp_col.g * 0.65, crisp_col.b * 1.2), 0.0, 1.0) * step(0.30, crisp_col.r);
        float w1 = sin(v_uv.x * 46.0 + u_time * 3.4) * cos(v_uv.y * 46.0 - u_time * 2.7);
        float w2 = sin((v_uv.x + v_uv.y) * 64.0 - u_time * 4.2);
        float caustic = smoothstep(0.20, 0.92, (w1 + w2) * 0.5 + 0.5);
        vec3 liquid_tint = mix(vec3(0.18, 1.00, 0.38), vec3(1.00, 0.36, 0.08), clamp(lava * 2.0, 0.0, 1.0));
        col += liquid_tint * caustic * clamp(nukage * 1.7 + lava * 1.4, 0.0, 1.0) * world_mask * 0.36;

        col = mix(col, aces_tonemap(col * 1.18), 0.35);
    } else if (mode > 2.5) {
        // Mode 3 : CRT Arcade PowerVR (scanlines + masque RGB subtil + vignettage doux, 0 discard)
        float scan = 0.86 + 0.14 * sin(v_uv.y * 400.0 * 3.14159);
        float slot = 0.94 + 0.06 * sin(v_uv.x * 960.0 * 3.14159);
        vec2 dc = v_uv - 0.5;
        float vig = clamp(1.0 - dot(dc, dc) * 0.65, 0.55, 1.0);
        col = c * scan * slot * vig * 1.12;
    }

    // Réglage gamma GZDoom
    col = clamp(col * gamma_mul, 0.0, 1.0);

    // Réticule de visée GZDoom (centré sur la zone de jeu au-dessus de la barre de statut)
    if (xhair > 0.5) {
        vec2 dp = (v_uv - vec2(0.5, 0.42)) * vec2(1.7777, 1.0);
        float d = length(dp);
        float ax = abs(dp.x);
        float ay = abs(dp.y);
        float mask = 0.0;
        vec3 xcol = vec3(0.18, 1.0, 0.42);
        if (xhair < 1.5) {
            // Style 1 : Croix verte tactique
            float hbar = step(ay, 0.0022) * step(0.004, ax) * step(ax, 0.015);
            float vbar = step(ax, 0.0022) * step(0.004, ay) * step(ay, 0.015);
            mask = clamp(hbar + vbar, 0.0, 1.0);
        } else if (xhair < 2.5) {
            // Style 2 : Point cyan précis
            mask = 1.0 - smoothstep(0.0032, 0.0052, d);
            xcol = vec3(0.15, 0.92, 1.0);
        } else {
            // Style 3 : Cercle tactique ambre + point central
            float ring = smoothstep(0.015, 0.0135, d) * smoothstep(0.0105, 0.012, d);
            float dotc = 1.0 - smoothstep(0.0022, 0.0035, d);
            mask = clamp(ring + dotc, 0.0, 1.0);
            xcol = vec3(1.0, 0.78, 0.22);
        }
        col = mix(col, xcol, mask * 0.85);
    }

    frag_color = vec4(clamp(col, 0.0, 1.0), 1.0);
}
