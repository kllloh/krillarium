//! Shader source. Everything is GLSL 100, so the same text runs on the desktop
//! and in any browser with WebGL 1.
//!
//! Space: the globe is the unit sphere, y up. The camera is orthographic, so
//! the direction to the viewer is the same everywhere. That makes it possible
//! to work out exactly how much water each point is seen through.

/// Uniforms shared by every scene shader, and a little noise.
const COMMON: &str = r#"#version 100
precision highp float;
uniform mat4 u_vp;
uniform mat4 u_lvp;
uniform vec4 u_light;   // direction to the lamp, strength
uniform vec4 u_lamp;    // lamp colour, time of day brightness
uniform vec4 u_sky;     // ambient from above, dark 0..1
uniform vec4 u_gnd;     // ambient from below, time
uniform vec4 u_view;    // direction to viewer, size of one pixel
uniform vec4 u_right;   // screen right, aspect
uniform vec4 u_up;      // screen up, 0
uniform vec4 u_water;   // level, bloom, rot, wilt
uniform vec4 u_season;  // spring, summer, autumn, winter
uniform vec4 u_grow;    // fern, weed, moss, flowers
uniform vec4 u_grow2;   // weeds shown, mushrooms shown, warmth of weed and of land plants
uniform vec4 u_cam;     // clip = (plane - xy) * zw
uniform vec4 u_extra;
// Strains bred in warmth turn golden, and those bred in the cold bluer.
vec3 strain(vec3 c, float w) {
    float l = dot(c, vec3(0.35, 0.55, 0.10));
    vec3 t = w > 0.0 ? vec3(1.55, 1.15, 0.35) : vec3(0.70, 0.98, 1.65);
    return mix(c, t * l, min(abs(w), 1.0) * 0.62);
}
uniform vec4 u_ripples[8]; // x, z, age, strength
uniform vec4 u_flies[6];   // position, brightness

float hash(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}
"#;

/// Lighting, shadow and water for anything solid.
const LIT: &str = r#"
uniform sampler2D shadow;
const vec3 INK = vec3(0.055, 0.085, 0.15);

float unpack(vec4 c) { return dot(c, vec4(1.0, 1.0 / 255.0, 1.0 / 65025.0, 0.0)); }
float shade(vec3 p, vec3 n) {
    vec3 s = (u_lvp * vec4(p + n * 0.012, 1.0)).xyz * 0.5 + 0.5;
    float lit = 0.0;
    for (int i = -1; i <= 1; i++) for (int j = -1; j <= 1; j++) {
        lit += step(s.z - 0.004, unpack(texture2D(shadow, s.xy + vec2(float(i), float(j)) * 0.0013)));
    }
    return smoothstep(0.15, 0.85, lit / 9.0);
}

// Net of light thrown on the pond floor.
float caustic(vec2 p) {
    float t = u_gnd.w * 0.55;
    p *= 9.0;
    float v = 0.0;
    for (int i = 0; i < 3; i++) {
        float k = float(i) * 1.7;
        p += 0.55 * vec2(sin(p.y * 1.1 + t + k), cos(p.x * 1.2 - t * 0.8 + k));
        v += abs(sin(p.x * 0.8 + k) + cos(p.y * 0.85 - k));
    }
    return smoothstep(0.62, 0.0, abs(v - 2.3));
}

// See a point through however much pond lies between it and the viewer.
vec3 through_water(vec3 c, vec3 p, float clear) {
    float up = (u_water.x - p.y) / u_view.y;
    if (up <= 0.0 || dot(p, p) > 1.0) return c;
    float b = dot(p, u_view.xyz);
    float glass = -b + sqrt(max(b * b - dot(p, p) + 1.0, 0.0));
    float d = min(up, max(glass - 0.035, 0.0));
    float k = (1.0 - exp(-d * 1.85)) * clear;
    float bright = 0.16 + 0.84 * u_lamp.w;
    vec3 near = vec3(0.14, 0.76, 0.78), deep = vec3(0.02, 0.33, 0.50);
    vec3 w = mix(near, deep, smoothstep(0.0, 1.0, d * 1.15));
    w = mix(w, vec3(0.42, 0.62, 0.18), u_water.y * 0.8);
    c *= mix(vec3(1.0), vec3(0.40, 0.95, 1.10), min(k * 1.6, 1.0));
    return mix(c, w * bright, k * (0.78 + 0.22 * u_water.y));
}

float keep = 0.0; // light that shadows cannot take away
vec3 lit(vec3 base, vec3 n, vec3 p, float gloss) {
    float sh = max(shade(p, n), keep);
    float d = dot(n, u_light.xyz) * 0.5 + 0.5;
    // Two soft cartoon steps laid over a smooth falloff.
    float band = 0.45 * smoothstep(0.40, 0.56, d) + 0.30 * smoothstep(0.74, 0.86, d) + 0.25 * d;
    band *= mix(0.34, 1.0, sh);
    vec3 amb = mix(u_gnd.rgb, u_sky.rgb, n.y * 0.5 + 0.5);
    vec3 c = base * (amb + u_lamp.rgb * u_light.w * band);
    if (p.y < u_water.x && n.y > 0.0) c += base * u_lamp.rgb * u_light.w * sh * caustic(p.xz + p.y * 0.3) * 0.55 * n.y;
    // The brightest comes first, so if it is out they all are.
    if (u_flies[0].w > 0.01) for (int i = 0; i < 6; i++) {
        vec3 d = u_flies[i].xyz - p;
        float l = dot(d, d);
        c += (base * 0.8 + 0.1) * vec3(0.85, 1.0, 0.35) * u_flies[i].w * exp(-l * 55.0) * (0.4 + 0.6 * max(dot(n, d) / sqrt(l + 1e-5), 0.0));
    }
    float rim = 1.0 - max(dot(n, u_view.xyz), 0.0);
    c += (u_sky.rgb * 0.45 + 0.05) * smoothstep(0.62, 0.95, rim) * (0.35 + gloss) * base;
    vec3 h = normalize(u_light.xyz + u_view.xyz);
    c += gloss * smoothstep(0.955, 0.985, dot(n, h)) * (0.25 + u_light.w * sh) * 0.75;
    return c;
}

vec4 snow_on(vec3 c, vec3 n, vec3 p) {
    if (u_season.w < 0.08 || n.y < 0.45) return vec4(c, 0.0);
    float f = noise(p.xz * 9.0 + 5.0) * 0.6 + noise(p.xz * 31.0) * 0.22;
    float s = smoothstep(0.0, 0.07, u_season.w * 0.66 - 0.06 - f) * smoothstep(0.45, 0.7, n.y) * step(u_water.x + 0.012, p.y);
    return vec4(mix(c, mix(vec3(0.70, 0.76, 0.86), vec3(0.79, 0.81, 0.86), noise(p.xz * 14.0)), s), s);
}
"#;

const PLACE: &str = r#"
attribute vec3 in_pos;
attribute vec3 in_root;
attribute vec3 in_normal;
attribute vec4 in_color;
attribute vec4 in_params; // kind, rank, sway, edge

float grown;
vec3 place() {
    float kind = in_params.x, rank = in_params.y, t = u_gnd.w;
    grown = 1.0;
    if (kind > 5.5) grown = smoothstep(rank, rank + 0.12, u_season.z);
    else if (kind > 4.5) grown = smoothstep(rank - 0.08, rank, u_grow2.y);
    else if (kind > 3.5) grown = smoothstep(rank, rank + 0.06, u_grow.w);
    else if (kind > 2.5) grown = smoothstep(rank, rank + 0.10, u_grow.z);
    else if (kind > 1.5) grown = u_grow.y * smoothstep(rank - 0.06, rank, u_grow2.x);
    else if (kind > 0.5) grown = u_grow.x;
    vec3 o = in_pos * grown;
    if (kind > 0.5 && kind < 1.5) o.y *= 1.0 - 0.5 * u_water.w;
    vec3 p = in_root + o;
    vec2 gust = vec2(sin(t * 1.25 + in_root.x * 7.0 + in_pos.y * 9.0), cos(t * 1.05 + in_root.z * 8.0 + in_pos.y * 7.0));
    p.xz += gust * in_params.z * grown;
    if (kind > 1.5 && kind < 2.5) {
        // Tall weed trails along the underside of the surface.
        float over = max(p.y - (u_water.x - 0.014), 0.0);
        p.y -= over;
        p.xz += vec2(cos(rank * 40.0), sin(rank * 40.0)) * over * 0.8;
        p *= min(1.0, 0.965 / length(p));
    }
    return p;
}
"#;

pub fn solid_vert() -> String {
    format!("{COMMON}{PLACE}{}", r#"
varying vec3 v_p; varying vec3 v_n; varying vec4 v_c; varying vec4 v_k;
void main() {
    vec3 p = place();
    p += in_normal * u_extra.x * step(0.06, grown);
    v_p = p; v_n = in_normal; v_c = in_color; v_k = in_params;
    gl_Position = u_vp * vec4(p, 1.0);
}"#)
}

/// Plants, stones, the lamp cap and the stand.
pub fn solid_frag() -> String {
    format!("{COMMON}{LIT}{}", r#"
varying vec3 v_p; varying vec3 v_n; varying vec4 v_c; varying vec4 v_k;
void main() {
    if (u_extra.x > 0.0) { gl_FragColor = vec4(through_water(INK, v_p, 1.0 - u_extra.y), 1.0); return; }
    vec3 n = normalize(v_n), base = v_c.rgb;
    float kind = v_k.x, rank = v_k.y;
    bool leafy = v_c.a < 0.5;
    if (leafy && dot(n, u_view.xyz) < 0.0) n = -n;
    if (kind > 0.5 && kind < 1.5) {
        float turned = smoothstep(rank * 0.75, rank * 0.75 + 0.25, u_season.z);
        vec3 warm = mix(vec3(0.98, 0.66, 0.22), vec3(0.88, 0.33, 0.27), fract(rank * 7.3));
        base = mix(base, warm * (0.55 + base.g * 0.7), turned);
        base = mix(base, vec3(0.62, 0.48, 0.30) * (0.6 + base.g * 0.6), u_water.w);
    }
    if (kind > 0.5 && kind < 3.5) base = strain(base, kind > 1.5 && kind < 2.5 ? u_grow2.z : u_grow2.w);
    if (leafy) {
        // Drawn edge and midrib.
        base *= 1.0 - 0.42 * smoothstep(0.70, 0.95, v_k.w);
        base *= 1.0 + 0.16 * smoothstep(0.20, 0.0, v_k.w);
        n = normalize(mix(n, vec3(0.0, 1.0, 0.0), 0.35));
    }
    vec3 raw = base;
    if (v_c.a < 1.5) { vec4 s = snow_on(base, n, v_p); base = mix(base, s.rgb, s.a * (leafy ? 0.75 : 1.0)); }
    vec3 c = lit(base, n, v_p, leafy ? 0.06 : (v_c.a > 1.5 ? 0.55 : 0.10));
    if (leafy) c += raw * u_lamp.rgb * u_light.w * 0.12;
    if (v_c.a > 3.5) c = mix(c, vec3(1.0, 0.80, 0.38), 1.0 - u_lamp.w);
    else if (v_c.a > 2.5) c = mix(vec3(0.16, 0.24, 0.32), vec3(1.0, 0.95, 0.78), u_lamp.w);
    // Decorations keep their colours under water.
    gl_FragColor = vec4(through_water(c, v_p, 1.0 - u_extra.y), 1.0);
}"#)
}

pub fn shadow_vert() -> String {
    format!("{COMMON}{PLACE}{}", r#"
varying float v_d;
void main() { gl_Position = u_lvp * vec4(place(), 1.0); v_d = gl_Position.z * 0.5 + 0.5; }"#)
}
pub const SHADOW_FRAG: &str = r#"#version 100
precision highp float;
varying float v_d;
void main() {
    vec4 e = fract(v_d * vec4(1.0, 255.0, 65025.0, 1.0));
    gl_FragColor = vec4(e.x - e.y / 255.0, e.y - e.z / 255.0, e.z, 1.0);
}"#;

/// The land. in_color: earth-to-sand field, moss threshold, depth below the
/// surface, and 1 for the slice pressed against the glass.
pub fn land_frag() -> String {
    format!("{COMMON}{LIT}{}", r#"
varying vec3 v_p; varying vec3 v_n; varying vec4 v_c; varying vec4 v_k;

// Rounded pebbles: x is a shade per pebble, y is 1 inside. The pattern
// repeats every `round` across, so that it can meet itself behind the globe.
vec2 pebbles(vec2 p, float round) {
    vec2 i = floor(p), f = fract(p), best = vec2(0.0, 9.0);
    for (int a = -1; a <= 1; a++) for (int b = -1; b <= 1; b++) {
        vec2 g = vec2(float(a), float(b));
        vec2 cell = i + g;
        if (round > 0.0) cell.x = mod(cell.x, round);
        float h = hash(cell);
        vec2 d = g + 0.5 + 0.34 * vec2(sin(h * 40.0), cos(h * 57.0)) - f;
        float l = dot(d, d) / (0.5 + h * 0.6);
        if (l < best.y) best = vec2(h, l);
    }
    return vec2(best.x, smoothstep(0.30, 0.22, best.y));
}

void main() {
    vec3 n = normalize(v_n), p = v_p;
    float grain = noise(p.xz * 46.0), soft = noise(p.xz * 13.0 + 3.0);
    vec3 sand = mix(vec3(0.93, 0.77, 0.53), vec3(1.0, 0.87, 0.64), soft);
    vec3 earth = mix(vec3(0.42, 0.27, 0.25), vec3(0.54, 0.35, 0.29), soft);
    vec3 c;
    float gloss = 0.0;
    if (v_c.a > 0.5) {
        // A slice through the ground.
        float a = atan(p.z, p.x);
        vec2 ring = normalize(p.xz) * 5.0;
        float wave = (noise(ring + 20.0) - 0.5) * 0.05;
        keep = 0.85;
        float top = v_c.b;
        float earthy = smoothstep(0.50, 0.46, v_c.r);
        c = mix(sand, earth, earthy);
        c = mix(c, mix(vec3(0.36, 0.22, 0.24), vec3(0.44, 0.28, 0.26), noise(ring * 2.8 + 40.0 + p.y * vec2(18.0, 9.0))), smoothstep(0.0, 0.008, top - 0.07 - wave * 0.6));
        vec2 s = pebbles(vec2(a * 57.0 / 6.2831853, p.y * 14.4), 57.0);
        c = mix(c, c * (1.12 + 0.35 * s.x), s.y * step(0.62, s.x) * step(0.09, top));
        c = mix(c, vec3(0.90, 0.70, 0.47), smoothstep(0.0, 0.006, -0.735 - wave - p.y));
        vec2 g = pebbles(vec2(a * 114.0 / 6.2831853, p.y * 21.6), 114.0);
        vec3 stones = mix(vec3(0.13, 0.30, 0.38), mix(vec3(0.24, 0.52, 0.58), vec3(0.52, 0.72, 0.70), g.x), g.y);
        c = mix(c, stones, smoothstep(0.0, 0.006, -0.775 - wave - p.y));
        c *= 1.0 - 0.35 * smoothstep(0.012, 0.0, top) ;
        n = normalize(n + u_view.xyz * 0.6 + vec3(0.0, 0.5, 0.0));
    } else {
        float shore = u_water.x - p.y;
        c = mix(sand, sand * vec3(0.72, 0.66, 0.62), smoothstep(-0.028, -0.004, shore + (soft - 0.5) * 0.014));
        // Ripples combed into the pond floor, and rot gathering on it.
        c *= 1.0 - 0.07 * smoothstep(0.2, 0.9, sin(p.x * 60.0 + sin(p.z * 22.0) * 2.2)) * step(0.05, shore);
        c = mix(c, vec3(0.45, 0.33, 0.28), smoothstep(0.0, 0.10, u_water.z - noise(p.xz * 17.0 + 9.0)) * step(0.0, shore) * 0.8);
        float e = smoothstep(0.464, 0.460, v_c.r + (soft - 0.5) * 0.018);
        vec2 s = pebbles(p.xz * 30.0, 0.0);
        vec3 soil = mix(earth, earth * (1.10 + 0.5 * s.x), s.y * step(0.80, s.x));
        soil *= 1.0 - 0.10 * smoothstep(0.55, 0.60, noise(p.xz * 24.0 + 40.0));
        c = mix(c, soil, e);
        float m = u_grow.z * 1.05 - v_c.g - (grain - 0.5) * 0.10;
        vec3 moss = mix(vec3(0.20, 0.50, 0.33), vec3(0.45, 0.72, 0.36), smoothstep(0.3, 0.75, soft * 0.6 + grain * 0.4));
        moss = mix(moss, vec3(0.78, 0.62, 0.28), smoothstep(0.4, 0.9, u_season.z) * smoothstep(0.4, 0.7, noise(p.xz * 10.0)) * 0.8);
        moss = strain(moss, u_grow2.w);
        moss = mix(moss, vec3(0.62, 0.54, 0.32), u_water.w);
        c = mix(c, c * 0.62, smoothstep(-0.05, 0.0, m) * e);
        c = mix(c, moss, smoothstep(0.0, 0.02, m) * e);
        c = snow_on(c, n, p).rgb;
    }
    c = lit(c, n, p, gloss);
    gl_FragColor = vec4(through_water(c, p, 1.0), 1.0);
}"#)
}

/// Krill and insects, drawn many at a time.
pub fn creature_vert() -> String {
    format!("{COMMON}{}", r#"
attribute vec3 in_pos;
attribute vec3 in_normal;
attribute vec4 in_color;
attribute vec4 in_params; // along body, swing, flap, leg phase or height in the eye
attribute vec4 i_pos;     // position, size
attribute vec4 i_dir;     // heading, phase
attribute vec4 i_tint;    // paleness, kind, lantern (or heat strain), sleep (plus 2 while blinking)
varying vec3 v_p; varying vec3 v_n; varying vec4 v_c; varying vec4 v_k; varying float v_e;
void main() {
    vec3 o = in_pos;
    float s = in_params.x, ph = i_dir.w;
    float blink = step(1.5, i_tint.w), sleep = i_tint.w - 2.0 * blink;
    // Slow breaths.
    o *= 1.0 + 0.035 * sleep * sin(u_gnd.w * 1.7 + ph);
    if (i_tint.y < 0.5) {
        o.y += sin(ph * 2.2 - s * 4.5) * in_params.y * 0.10;
        o.z += sin(ph * 1.1 - s * 3.0) * in_params.y * 0.07;
        o.x += sin(ph * 5.0 - in_params.w * 6.0) * in_params.z * 0.13;
        // The tail curls under and the legs fold back.
        o.y -= s * s * 0.16 * sleep;
        o.x -= in_params.z * 0.05 * sleep;
        o.y += in_params.z * 0.04 * sleep;
    } else if (i_tint.y < 1.5) {
        o.x += sin(ph * 11.0 + in_params.w * 6.283) * in_params.z * 0.16;
        // Settle down between the feet.
        o.y -= 0.085 * sleep * (1.0 - in_params.z);
    } else {
        o.y += sin(u_gnd.w * 46.0 + ph) * abs(o.z) * in_params.z * 0.9 * (1.0 - sleep);
        // Wings fold along the back.
        float fold = in_params.z * sleep;
        o.x -= abs(o.z) * 0.75 * fold;
        o.z *= 1.0 - 0.62 * fold;
    }
    vec3 f = normalize(i_dir.xyz);
    vec3 r = normalize(cross(f, vec3(0.0, 1.0, 0.0)));
    vec3 u = cross(r, f);
    mat3 m = mat3(f, u, r);
    vec3 n = m * in_normal;
    vec3 p = i_pos.xyz + m * o * i_pos.w + n * u_extra.x;
    v_p = p; v_n = n; v_c = in_color; v_k = vec4(i_tint.xyz, max(sleep, blink)); v_e = in_params.w;
    gl_Position = u_vp * vec4(p, 1.0);
}"#)
}
pub fn creature_frag() -> String {
    format!("{COMMON}{LIT}{}", r#"
varying vec3 v_p; varying vec3 v_n; varying vec4 v_c; varying vec4 v_k; varying float v_e;
void main() {
    if (u_extra.x > 0.0) {
        if (v_c.a > 1.5) discard;
        vec3 ink = mix(INK, vec3(0.42, 0.10, 0.17), step(v_k.y, 0.5) * 0.75);
        gl_FragColor = vec4(through_water(ink, v_p, 0.5), 1.0);
        return;
    }
    vec3 n = normalize(v_n);
    vec3 base = v_c.rgb;
    bool eye = fract(v_c.a) > 0.1;
    if (eye && v_e > 1.02 - 0.80 * v_k.w) {
        // Eyelids come down, with a dark line where they meet.
        vec3 lid = v_k.y < 0.5 ? vec3(0.98, 0.42, 0.34) : v_k.y < 1.5 ? vec3(0.17, 0.45, 0.50) : vec3(0.85, 0.40, 0.33);
        base = mix(lid, INK, smoothstep(0.13, 0.07, v_e - (1.02 - 0.80 * v_k.w)));
    } else if (eye && v_k.w > 0.9) base = vec3(0.90, 0.36, 0.32) * (v_k.y > 0.5 && v_k.y < 1.5 ? vec3(0.2, 1.1, 1.4) : vec3(1.0));
    if (!eye) base = strain(base, v_k.y > 1.5 ? (v_k.y - 2.5) * 2.0 : v_k.z);
    base = mix(base, vec3(0.86, 0.80, 0.74), v_k.x * 0.7);
    vec3 c = lit(base, n, v_p, v_c.a > 0.5 ? 0.7 : 0.35);
    if (v_k.y < 0.5) {
        // Krill are faintly clear, so light wraps through them.
        float rim = 1.0 - max(dot(n, u_view.xyz), 0.0);
        c += base * (0.16 + 0.14 * u_sky.a + 0.25 * rim * rim);
    }
    if (v_c.a > 1.5 && v_k.y > 1.5 && !eye) c = v_c.a > 2.5 ? mix(base * 0.7, vec3(1.0, 1.0, 0.62), v_k.z) : mix(c, vec3(0.85, 0.97, 1.0), 0.45);
    gl_FragColor = vec4(through_water(c, v_p, 0.42), 1.0);
}"#)
}

/// Full-screen shapes pass plane coordinates, measured in globe radii.
pub fn plane_vert() -> String {
    format!("{COMMON}{}", r#"
attribute vec2 in_corner;
varying vec2 q;
void main() { q = in_corner / u_cam.zw + u_cam.xy; gl_Position = vec4(in_corner, 0.0, 1.0); }"#)
}

/// The room: a wall, a passing sun or moon, and a round wooden table.
pub fn room_frag() -> String {
    format!("{COMMON}{}", r#"
varying vec2 q;
void main() {
    float day = u_lamp.w;
    vec3 tint = vec3(0.20, 0.44, 0.40) * u_season.x + vec3(0.14, 0.44, 0.52) * u_season.y
              + vec3(0.40, 0.31, 0.34) * u_season.z + vec3(0.26, 0.38, 0.54) * u_season.w;
    float h = q.y * 0.42 + 0.5;
    vec3 wall = mix(tint * 0.42, tint * 0.92, smoothstep(-0.1, 1.0, h));
    vec3 c = wall * (0.30 + 0.70 * day);
    // Big soft circles of light, like a window out of focus.
    for (int i = 0; i < 7; i++) {
        float k = float(i);
        vec2 at = vec2(hash(vec2(k, 1.0)) * 4.4 - 2.2, hash(vec2(k, 7.0)) * 1.7 - 0.35);
        at += 0.05 * vec2(sin(u_gnd.w * 0.11 + k), cos(u_gnd.w * 0.13 + k * 2.0));
        float r = 0.16 + 0.22 * hash(vec2(k, 3.0)), d = length(q - at);
        c += tint * 0.16 * smoothstep(r, r - 0.05, d) * (0.6 + 0.4 * smoothstep(r - 0.12, r - 0.02, d)) * (0.35 + 0.65 * day);
    }
    // Sun by day, moon by night.
    float sun = length(q - u_extra.xy);
    vec3 disc = mix(vec3(0.80, 0.88, 1.0), vec3(1.0, 0.86, 0.56), u_extra.z);
    c = mix(c, disc, 0.24 * smoothstep(0.75, 0.10, sun) + 0.70 * smoothstep(0.170 + u_view.w, 0.170 - u_view.w, sun));

    vec2 t = (q - vec2(0.0, -0.93)) * vec2(1.0, 2.0);
    float r = length(t), px = u_view.w;
    float lip = length((q - vec2(0.0, -0.99)) * vec2(1.0, 2.0));
    vec3 wood = mix(vec3(0.58, 0.33, 0.28), vec3(0.78, 0.49, 0.36), noise(vec2(t.x * 1.6 + noise(t * 2.0), t.y * 13.0)));
    float plank = abs(fract(t.y * 1.9 + 0.5) - 0.5);
    wood *= 0.80 + 0.20 * smoothstep(0.012, 0.034, plank);
    // Lamplight pools under the globe, around its shadow.
    float pool = exp(-r * r * 0.75);
    vec3 lightc = (u_sky.rgb * 0.75 + u_lamp.rgb * u_light.w * (0.25 + 0.75 * pool));
    wood *= lightc;
    wood *= 1.0 - 0.62 * exp(-pow(max(length((t - vec2(0.10, -0.10)) * vec2(1.0, 1.0)) - 0.52, 0.0) * 5.5, 2.0));
    vec3 ink = vec3(0.05, 0.07, 0.13);
    float T = 1.50;
    c = mix(c, c * 0.45, 0.8 * smoothstep(T + 0.30, T, length((q - vec2(0.0, -1.10)) * vec2(1.0, 2.0))));
    c = mix(c, ink, smoothstep(T + 0.007 + px, T + 0.007 - px, lip));
    c = mix(c, wood * 0.48, smoothstep(T + px, T - px, lip));
    c = mix(c, ink, smoothstep(T + 0.003 + px, T + 0.003 - px, r));
    c = mix(c, wood * 1.25, smoothstep(T - 0.006 + px, T - 0.006 - px, r));
    c = mix(c, wood, smoothstep(T - 0.03 + px, T - 0.03 - px, r));
    c += (hash(gl_FragCoord.xy) - 0.5) / 255.0;
    gl_FragColor = vec4(c, 1.0);
}"#)
}

/// Stretches a picture drawn at lower resolution over the window.
pub const COPY_VERT: &str = r#"#version 100
precision highp float;
attribute vec2 in_corner;
varying vec2 q;
void main() { q = in_corner * 0.5 + 0.5; gl_Position = vec4(in_corner, 0.0, 1.0); }"#;
pub const COPY_FRAG: &str = r#"#version 100
precision highp float;
uniform sampler2D picture;
varying vec2 q;
void main() { gl_FragColor = vec4(texture2D(picture, q).rgb, 1.0); }"#;

/// The glass, twice: u_extra.x is 0 for the far side and 1 for the near side.
pub fn glass_frag() -> String {
    format!("{COMMON}{}", r#"
varying vec2 q;
// Distance to an arc of the given radius, centred on angle a, half-width w.
float arc(vec2 p, float a, float w, float r) {
    float c = cos(a), s = sin(a);
    p = vec2(p.x * c + p.y * s, abs(p.y * c - p.x * s));
    float ang = min(atan(p.y, p.x), w);
    return length(p - r * vec2(cos(ang), sin(ang)));
}
void main() {
    float r = length(q), px = u_view.w;
    if (r > 1.03) discard;
    float day = u_lamp.w, inside = smoothstep(1.0 + px, 1.0 - px, r);
    if (u_extra.x < 0.5) {
        // Air inside the globe, bright under the lamp.
        vec3 air = mix(vec3(0.07, 0.13, 0.26), vec3(0.42, 0.76, 0.76), day);
        air = mix(air, air * vec3(1.14, 0.98, 0.86), u_season.z * day);
        air *= 0.72 + 0.40 * smoothstep(1.1, 0.0, length(q - vec2(0.0, 0.55)));
        gl_FragColor = vec4(air, 0.86 * inside);
        return;
    }
    vec3 white = mix(vec3(0.62, 0.76, 0.95), vec3(1.0), day);
    vec3 c = white;
    float a = 0.0;
    // Glow towards the rim, strongest at the upper left.
    float edge = smoothstep(0.80, 1.0, r);
    float lean = dot(q / max(r, 0.01), normalize(vec2(-0.7, 0.7))) * 0.5 + 0.5;
    a = edge * edge * (0.16 + 0.34 * lean) + 0.03;
    float w = 0.030;
    float s = arc(q, 2.50, 0.30, 0.865) - w;
    s = min(s, arc(q, 2.02, 0.03, 0.865) - w);
    float s2 = min(arc(q, 2.46, 0.16, 0.765) - 0.013, arc(q, -0.62, 0.26, 0.925) - 0.011);
    a = max(a, 0.62 * smoothstep(px, -px, s) * (0.45 + 0.55 * day));
    a = max(a, 0.34 * smoothstep(px, -px, s2) * (0.45 + 0.55 * day));
    // Frost creeps in from the rim in feathery fingers.
    if (u_season.w > 0.2 && r > 0.45) {
    float ang = atan(q.y, q.x);
    float fern = noise(vec2(ang * 9.0, r * 3.0)) * 0.55 + noise(vec2(ang * 34.0 + r * 12.0, r * 9.0)) * 0.30 + noise(q * 70.0) * 0.15;
    float reach = u_season.w * 0.30 * (0.35 + 0.65 * noise(vec2(ang * 2.2 + 4.0, 2.0)));
    float f = smoothstep(0.0, 0.05, r - (1.0 - reach * fern * 1.6)) * smoothstep(0.2, 0.5, u_season.w);
    a = max(a, f * (0.55 + 0.35 * fern));
    }
    // A pale bevel, then the drawn outline.
    float line = max(0.0036, px);
    a = max(a, 0.75 * smoothstep(1.0 - line * 2.6, 1.0 - line * 2.0, r));
    float ink = smoothstep(1.0 - line - px, 1.0 - line + px, r);
    c = mix(c, vec3(0.055, 0.085, 0.15), ink);
    a = max(a, ink) * smoothstep(1.0 + line * 0.3 + px, 1.0 + line * 0.3 - px, r);
    gl_FragColor = vec4(c, a);
}"#)
}

/// Pond surface. in_color: ground height here, and distance to the nearest stone.
pub fn water_vert() -> String {
    format!("{COMMON}{}", r#"
attribute vec3 in_pos;
attribute vec3 in_root;
attribute vec3 in_normal;
attribute vec4 in_color;
attribute vec4 in_params;
varying vec3 v_p; varying vec4 v_c;
void main() {
    v_p = vec3(in_pos.x, u_water.x, in_pos.z);
    v_c = in_color;
    gl_Position = u_vp * vec4(v_p, 1.0);
}"#)
}
pub fn water_frag() -> String {
    format!("{COMMON}{}", r#"
varying vec3 v_p; varying vec4 v_c;
void main() {
    float t = u_gnd.w, R = sqrt(1.0 - u_water.x * u_water.x), r = length(v_p.xz);
    if (r > R - 0.004) discard;
    vec2 p = v_p.xz;
    vec3 bright = mix(vec3(0.26, 0.38, 0.58), vec3(1.0), u_lamp.w);
    float wob = noise(p * 8.0 + t * 0.25) - 0.5;
    vec3 c = mix(vec3(0.46, 0.90, 0.86), vec3(0.62, 0.78, 0.30), u_water.y);
    float a = 0.13 + 0.30 * u_water.y * smoothstep(0.35, 0.65, noise(p * 5.0 + vec2(t * 0.04, 0.0)));
    // Broad lazy bands of reflected lamp.
    vec2 w = p + 0.05 * vec2(sin(p.y * 11.0 + t * 0.7), cos(p.x * 9.0 - t * 0.5));
    float g = noise(vec2(dot(w, vec2(0.9, 0.4)) * 4.0 + t * 0.12, dot(w, vec2(-0.4, 0.9)) * 13.0 - t * 0.2));
    a += 0.26 * smoothstep(0.71, 0.75, g);
    a += 0.07 * smoothstep(0.50, 0.70, g);
    // Rings from bubbles, drops and taps.
    for (int i = 0; i < 8; i++) {
        vec4 k = u_ripples[i];
        float d = length(p - k.xy) - k.z * 0.16;
        float th = 0.0026 + u_view.w * 0.8;
        a += k.w * 0.75 * (smoothstep(th, th * 0.4, abs(d)) + 0.55 * smoothstep(th, th * 0.4, abs(d + 0.030 + 0.01 * k.z)));
    }
    // Foam laps the bank and the stones.
    float depth = u_water.x - v_c.r;
    float lap = 0.006 + 0.005 * sin(t * 0.9 + p.x * 14.0 + p.y * 9.0) + wob * 0.010;
    float foam = smoothstep(lap + 0.004, lap, depth) + 0.45 * smoothstep(0.004, 0.001, abs(depth - lap - 0.024 - wob * 0.02));
    float ring = v_c.g;
    foam += smoothstep(0.012 + wob * 0.010, 0.008 + wob * 0.010, ring);
    foam += 0.4 * smoothstep(0.0035, 0.001, abs(ring - 0.036 - wob * 0.02));
    a = max(a, min(foam, 1.0) * 0.88);
    // The waterline where it meets the glass.
    float brim = smoothstep(R - 0.0095 - u_view.w, R - 0.0080, r);
    a = max(a, brim * 0.9);
    // There is no waterline where earth fills the glass.
    a *= smoothstep(-0.022, -0.008, depth);
    c = mix(c, vec3(0.93, 1.0, 0.98), smoothstep(0.2, 0.7, a));
    gl_FragColor = vec4(c * bright, min(a, 1.0));
}"#)
}

/// Every particle is a little drawing on a square facing the viewer.
pub fn spark_vert() -> String {
    format!("{COMMON}{}", r#"
attribute vec2 in_corner;
attribute vec4 i_pos;    // position, size
attribute vec4 i_color;
attribute vec4 i_shape;  // which drawing, turn, stretch, glow
varying vec2 q; varying vec4 v_c; varying vec3 v_s;
void main() {
    q = in_corner;
    float c = cos(i_shape.y), s = sin(i_shape.y);
    vec2 o = in_corner * vec2(1.0, i_shape.z);
    o = vec2(o.x * c - o.y * s, o.x * s + o.y * c) * i_pos.w;
    vec3 p = i_pos.xyz;
    v_c = i_color;
    float up = (u_water.x - p.y) / u_view.y;
    if (up > 0.0 && dot(p, p) < 1.0) v_c.rgb = mix(v_c.rgb, vec3(0.10, 0.46, 0.55), (1.0 - exp(-up * 1.3)) * (1.0 - i_shape.w) * 0.8);
    v_c.rgb *= mix(0.30 + 0.70 * u_lamp.w, 1.0, i_shape.w);
    v_s = vec3(i_shape.x, i_shape.w, u_view.w / max(i_pos.w, 1e-5));
    gl_Position = u_vp * vec4(p + u_right.xyz * o.x + u_up.xyz * o.y, 1.0);
}"#)
}
pub fn spark_frag() -> String {
    format!("{COMMON}{}", r#"
varying vec2 q; varying vec4 v_c; varying vec3 v_s;
void main() {
    float k = v_s.x, e = min(v_s.z * 1.2, 0.5), r = length(q), a = 0.0;
    vec3 c = v_c.rgb;
    if (k < 0.5) {                              // soft glow
        a = exp(-r * r * 4.5) * smoothstep(1.0, 0.7, r);
    } else if (k < 1.5) {                       // round drop with a shine
        a = smoothstep(1.0, 1.0 - e * 2.0, r);
        c += 0.5 * smoothstep(0.35, 0.2, length(q - vec2(-0.35, 0.35)));
        c *= 1.0 - 0.35 * smoothstep(0.55, 1.0, r);
    } else if (k < 2.5) {                       // bubble
        a = smoothstep(1.0, 1.0 - e * 2.0, r) * (0.16 + 0.80 * smoothstep(0.76, 0.94, r));
        a = max(a, 0.95 * smoothstep(0.27 + e, 0.27 - e, length((q - vec2(-0.36, 0.40)) * vec2(1.0, 1.3))));
        a = max(a, 0.6 * smoothstep(0.13 + e, 0.13 - e, length(q - vec2(0.40, -0.38))));
    } else if (k < 3.5) {                       // leaf or petal
        float w = 0.52 * (1.0 - q.y * q.y) * (1.0 + 0.25 * q.y);
        float d = abs(q.x) - w;
        a = smoothstep(e, -e, d) * step(abs(q.y), 1.0);
        c *= 1.0 - 0.32 * smoothstep(-0.13, -0.05, d);
        c *= 1.0 - 0.22 * smoothstep(0.07, 0.02, abs(q.x));
    } else if (k < 4.5) {                       // snowflake
        float an = atan(q.y, q.x);
        float m = abs(mod(an, 1.0472) - 0.5236);
        vec2 p = r * vec2(cos(m), sin(m));
        // Arms lie on the fold, with a pair of barbs.
        vec2 f = r * vec2(cos(0.5236 - m), sin(0.5236 - m));
        float d = f.y - 0.07;
        d = min(d, max(abs(f.y - (f.x - 0.42) * 0.9) - 0.07, max(0.42 - f.x, f.x - 0.74)));
        a = smoothstep(e, -e, max(d, r - 0.98)) ;
        a = max(a, 0.35 * smoothstep(0.9, 0.0, r)) * (p.x < 2.0 ? 1.0 : 0.0);
    } else if (k < 5.5) {                       // four-point sparkle
        vec2 p = abs(q);
        float d = sqrt(p.x) + sqrt(p.y);
        a = smoothstep(1.0, 0.86, d) + 0.45 * exp(-r * r * 9.0);
    } else if (k < 6.5) {                       // falling streak
        a = smoothstep(1.0, 0.2, abs(q.x)) * smoothstep(-1.0, -0.6, q.y) * smoothstep(1.0, -0.6, q.y);
    } else if (k < 7.5) {                       // expanding ring
        a = smoothstep(0.84, 0.91, r) * smoothstep(1.0, 0.94, r);
    } else if (k < 8.5) {                       // puff of mist
        float n = noise(q * 2.2 + v_c.rg * 9.0) * 0.5 + noise(q * 4.7) * 0.25;
        a = smoothstep(1.0, 0.1, r + n * 0.6);
    } else if (k > 9.5) {                       // a drowsy z
        vec2 p = vec2(q.x, abs(q.y) - 0.62);
        float d = max(abs(p.x) - 0.58, abs(p.y));
        float m = dot(q, normalize(vec2(1.24, -1.16)));
        d = min(d, max(abs(m), abs(q.y) - 0.62)) - 0.13;
        a = smoothstep(e, -e, d);
    } else {                                    // beam from the lamp
        float t = (1.0 - q.y) * 0.5;
        float w = mix(0.22, 0.95, t);
        a = smoothstep(w, w * 0.35, abs(q.x)) * smoothstep(0.0, 0.10, t) * pow(1.0 - t, 1.3);
    }
    a *= v_c.a;
    gl_FragColor = vec4(c * a, a * (1.0 - v_s.y));
}"#)
}

/// Panel shapes: rounded boxes and round-ended lines, with smooth edges.
pub const SHAPE_VERT: &str = r#"#version 100
precision highp float;
uniform vec4 u_screen;
attribute vec2 in_corner;
attribute vec4 i_rect;
attribute vec4 i_fill;
attribute vec4 i_line;
attribute vec4 i_shape; // radius, border, kind, sheen
varying vec2 p; varying vec4 v_r; varying vec4 v_f; varying vec4 v_l; varying vec4 v_s;
void main() {
    vec2 lo = i_rect.xy, hi = i_rect.xy + i_rect.zw;
    if (i_shape.z > 0.5) { lo = min(i_rect.xy, i_rect.zw) - i_shape.x; hi = max(i_rect.xy, i_rect.zw) + i_shape.x; }
    p = mix(lo - 1.5, hi + 1.5, in_corner * 0.5 + 0.5);
    v_r = i_rect; v_f = i_fill; v_l = i_line; v_s = i_shape;
    gl_Position = vec4(p.x * u_screen.x * 2.0 - 1.0, 1.0 - p.y * u_screen.y * 2.0, 0.0, 1.0);
}"#;
pub const SHAPE_FRAG: &str = r#"#version 100
precision highp float;
varying vec2 p; varying vec4 v_r; varying vec4 v_f; varying vec4 v_l; varying vec4 v_s;
void main() {
    float d;
    vec4 c = v_f;
    if (v_s.z > 0.5) {
        vec2 a = p - v_r.xy, b = v_r.zw - v_r.xy;
        d = length(a - b * clamp(dot(a, b) / max(dot(b, b), 1e-4), 0.0, 1.0)) - v_s.x;
    } else {
        vec2 h = v_r.zw * 0.5, q = abs(p - v_r.xy - h) - h + v_s.x;
        d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - v_s.x;
        float y = (p.y - v_r.y) / max(v_r.w, 1.0);
        c.rgb *= 1.0 + v_s.w * (0.5 - y);
        if (v_s.y > 0.0) c = mix(c, v_l, clamp(d + v_s.y + 0.5, 0.0, 1.0));
    }
    float a = c.a * clamp(0.5 - d, 0.0, 1.0);
    gl_FragColor = vec4(c.rgb * a, a);
}"#;
