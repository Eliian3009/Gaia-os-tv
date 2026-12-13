#version 300 es

precision mediump float;



in vec2 v_uv;          // [0..1] sur la jaquette

in float v_layer;      // Index [0..35] dans le sampler2DArray

in float v_focus;      // [0..1]

in float v_sweep;      // Progression [0..1] du reflet au passage du curseur

out vec4 fragColor;



uniform mediump sampler2DArray u_covers;



void main() {

    // 1. Biseau de tranche plastique à gauche (6% de la largeur)

    float spine = smoothstep(0.065, 0.055, v_uv.x);

    vec2 art_uv = vec2(clamp((v_uv.x - 0.05) / 0.95, 0.0, 1.0), v_uv.y);

    vec3 art = texture(u_covers, vec3(art_uv, v_layer)).rgb;



    // Assombrissement subtil + rainure de charnière plastique (sans pow(neg, 2.0) pour PowerVR)
    float hx = (v_uv.x - 0.06) * 90.0;
    float hinge = exp(-(hx * hx));

    art = mix(art, art * 0.65 + vec3(0.06, 0.07, 0.09), spine);

    art += vec3(0.28) * hinge;



    // 2. Reflet brillant diagonal balayant la jaquette au focus

    float diag = v_uv.x * 0.75 + v_uv.y * 0.45;
    float sx_s = (diag - (v_sweep * 1.6 - 0.3)) * 12.0;
    float sheen = exp(-(sx_s * sx_s)) * v_focus;

    art += vec3(1.0, 0.98, 0.94) * sheen * 0.42;



    // 3. Liseré plastique translucide périphérique

    vec2 edge = min(v_uv, 1.0 - v_uv);

    float rim = smoothstep(0.014, 0.002, min(edge.x, edge.y));

    art += vec3(0.85, 0.92, 1.0) * rim * (0.18 + 0.35 * v_focus);



    fragColor = vec4(art, 1.0);

}

