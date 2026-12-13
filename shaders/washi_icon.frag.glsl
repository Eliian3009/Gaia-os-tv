#version 300 es
precision highp float;
uniform vec2 u_card_px;
uniform float u_radius;
in vec2 v_local;
out vec4 o_col;
float sdCircle(vec2 p, float r) { return length(p) - r; }
float sdSeg(vec2 p, vec2 a, vec2 b) {
    vec2 pa = p - a, ba = b - a;
    float h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h);
}
void main() {
    vec2 p = v_local / max(u_card_px.y * 0.012, 0.1); // normalize to ~[-40..40]
    float d = 100.0;
    // Cloud silhouette (clean minimalist line-art)
    float c1 = sdCircle(p - vec2(-12.0, -4.0), 13.0);
    float c2 = sdCircle(p - vec2(2.0, -10.0), 16.0);
    float c3 = sdCircle(p - vec2(16.0, -2.0), 11.0);
    float base = max(abs(p.y - 8.0), abs(p.x - 1.0) - 18.0);
    float cloud = min(min(c1, c2), c3);
    // Use smooth union of circles + flat bottom
    float cloud_fill = min(min(c1, c2), min(c3, max(p.y - 9.0, max(-(p.y + 4.0), abs(p.x - 2.0) - 20.0))));
    d = min(d, abs(cloud_fill));
    if (u_radius > 1.5) {
        // Snowflakes below cloud
        float s1 = min(sdSeg(p, vec2(-10.0, 17.0), vec2(-10.0, 25.0)), sdSeg(p, vec2(-14.0, 21.0), vec2(-6.0, 21.0)));
        float s2 = min(sdSeg(p, vec2(2.0, 20.0), vec2(2.0, 28.0)), sdSeg(p, vec2(-2.0, 24.0), vec2(6.0, 24.0)));
        float s3 = min(sdSeg(p, vec2(14.0, 17.0), vec2(14.0, 25.0)), sdSeg(p, vec2(10.0, 21.0), vec2(18.0, 21.0)));
        d = min(d, min(s1, min(s2, s3)));
    } else if (u_radius < 0.5) {
        // Sun circle
        d = abs(sdCircle(p, 14.0));
        for (int i = 0; i < 8; i++) {
            float ang = float(i) * 0.785398;
            vec2 dir = vec2(cos(ang), sin(ang));
            d = min(d, sdSeg(p, dir * 19.0, dir * 25.0));
        }
    }
    float stroke = 1.0 - smoothstep(1.1, 2.2, d);
    o_col = vec4(vec3(0.91, 0.89, 0.84), stroke * 0.92);
}
