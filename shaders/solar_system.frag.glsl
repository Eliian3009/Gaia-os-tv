#version 300 es
precision highp float;

in vec2 v_uv;
out vec4 frag_color;

uniform float u_aspect;
uniform float u_time;
uniform vec3  u_cam_pos;
uniform vec3  u_forward;
uniform vec3  u_right;
uniform vec3  u_up;
uniform vec4  u_planets[8];
uniform float u_night_dim;

vec2 intersect_sphere(vec3 ro, vec3 rd, vec3 center, float radius) {
    vec3 oc = ro - center;
    float b = dot(oc, rd);
    float c = dot(oc, oc) - radius * radius;
    float h = b * b - c;
    if (h < 0.0) return vec2(-1.0);
    float s = sqrt(h);
    return vec2(-b - s, -b + s);
}

float hash12(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

vec3 starfield(vec2 uv) {
    vec3 bg = vec3(0.003, 0.005, 0.010);
    vec2 cell = floor(uv * 210.0);
    vec2 f = fract(uv * 210.0) - 0.5;
    float r = hash12(cell);
    if (r > 0.992) {
        float d = length(f);
        float tw = 0.75 + 0.25 * sin(u_time * (1.5 + r * 5.0) + r * 62.8);
        bg += vec3(0.85, 0.92, 1.0) * smoothstep(0.32, 0.0, d) * tw * 1.3;
    }
    return bg;
}

vec3 planet_color(int i) {
    if (i == 0) return vec3(0.62, 0.60, 0.58);
    if (i == 1) return vec3(0.92, 0.80, 0.54);
    if (i == 2) return vec3(0.22, 0.52, 0.92);
    if (i == 3) return vec3(0.84, 0.34, 0.20);
    if (i == 4) return vec3(0.86, 0.68, 0.48);
    if (i == 5) return vec3(0.90, 0.78, 0.52);
    if (i == 6) return vec3(0.46, 0.84, 0.90);
    return vec3(0.24, 0.44, 0.94);
}

void main() {
    vec2 p = v_uv * 2.0 - 1.0;
    p.x *= u_aspect;
    vec3 rd = normalize(u_forward * 1.85 + u_right * p.x + u_up * p.y);
    vec3 cam_pos = u_cam_pos * 2.6;
    vec3 col = starfield(v_uv);

    if (abs(rd.y) > 0.002) {
        float t_pl = -cam_pos.y / rd.y;
        if (t_pl > 0.0) {
            vec3 pl_p = cam_pos + rd * t_pl;
            float pr_orb = length(pl_p.xz);
            for (int oi = 0; oi < 8; oi++) {
                float or_r = length(u_planets[oi].xz);
                float d_orb = abs(pr_orb - or_r);
                col += vec3(0.18, 0.42, 0.72) * (1.0 - smoothstep(0.0, 0.028, d_orb)) * 0.35;
            }
        }
    }

    float best_t = 1e6;
    float b_sun = dot(cam_pos, rd);
    if (b_sun < 0.0) {
        float d_sun = length(cam_pos - rd * b_sun);
        col += vec3(1.0, 0.68, 0.24) * exp(-d_sun * d_sun * 2.2) * 0.95;
    }
    vec2 hit_sun = intersect_sphere(cam_pos, rd, vec3(0.0), 0.55);
    if (hit_sun.x > 0.0) {
        best_t = hit_sun.x;
        vec3 sp = normalize(cam_pos + rd * hit_sun.x);
        float gran = 0.85 + 0.15 * sin(sp.x * 16.0 + u_time) * cos(sp.z * 14.0 - u_time * 0.7);
        col = vec3(1.0, 0.82, 0.36) * gran * 1.35;
    }

    for (int i = 0; i < 8; i++) {
        vec3 pc = u_planets[i].xyz;
        float pr = u_planets[i].w;
        vec2 hit_p = intersect_sphere(cam_pos, rd, pc, pr);
        if (hit_p.x > 0.0 && hit_p.x < best_t) {
            best_t = hit_p.x;
            vec3 hp = cam_pos + rd * hit_p.x;
            vec3 pn = normalize(hp - pc);
            vec3 to_sun = normalize(-pc);
            float diff = clamp(dot(pn, to_sun), 0.06, 1.0);
            float rim = pow(1.0 - max(dot(pn, -rd), 0.0), 3.0) * 0.25;
            vec3 base_c = planet_color(i);
            if (i == 4) { base_c *= 0.85 + 0.15 * sin(pn.y * 20.0); }
            col = base_c * diff + vec3(0.45, 0.72, 1.0) * rim;
        }
        if (i == 5) {
            vec3 rn = normalize(vec3(0.18, 0.96, 0.20));
            float denom = dot(rd, rn);
            if (abs(denom) > 0.002) {
                float t_r = dot(pc - cam_pos, rn) / denom;
                if (t_r > 0.0 && t_r < best_t) {
                    vec3 rp = cam_pos + rd * t_r;
                    float dist_r = length(rp - pc);
                    if (dist_r > pr * 1.32 && dist_r < pr * 2.35) {
                        float band = 0.65 + 0.35 * sin((dist_r / pr) * 28.0);
                        col = mix(col, vec3(0.88, 0.78, 0.56) * band, 0.82);
                    }
                }
            }
        }
    }
    frag_color = vec4(clamp(col * u_night_dim, 0.0, 1.0), 1.0);
}
