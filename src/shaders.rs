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
uniform vec4 u_season;  // spring, summer, autumn, winter: for the room only
uniform vec4 u_grow;    // fern, weed, moss, flowers
uniform vec4 u_grow2;   // weeds shown, mushrooms shown, warmth of weed and of land plants
uniform vec4 u_cam;     // clip = (plane - xy) * zw
uniform vec4 u_extra;
uniform vec4 u_soil;    // how high tunnels are flooded, wetness of the soil
uniform vec4 u_eye;     // where an animal's eye is, and 1 when seeing through it
uniform vec4 u_head;    // the way that animal faces, and how far it has come
// The way from a point to whoever is looking, and the width of a pixel there.
vec3 toward(vec3 p) { return u_eye.w > 0.5 ? normalize(u_eye.xyz - p) : u_view.xyz; }
float fine(vec3 p) { return u_view.w * (u_eye.w > 0.5 ? length(u_eye.xyz - p) : 1.0); }
// How much pond lies between an animal's eye and a point.
float pond(vec3 p) {
    float a = max(u_water.x - p.y, 0.0), b = max(u_water.x - u_eye.y, 0.0), rise = u_eye.y - p.y;
    float part = abs(rise) < 1e-4 ? step(1e-4, b) : clamp((a - b) / rise, 0.0, 1.0);
    return length(p - u_eye.xyz) * part;
}
// The colour of open water in a direction, for an eye in it.
vec3 murk(vec3 d) {
    vec3 c = mix(vec3(0.16, 0.42, 0.50), vec3(0.62, 0.88, 0.90), smoothstep(-0.7, 0.8, d.y));
    return mix(c, vec3(0.56, 0.69, 0.36), u_water.y * 0.8);
}
float haze(float d) { return 1.0 - exp(-d * (1.25 + 2.2 * u_water.y)); }
const vec3 WHITE = vec3(0.985, 0.992, 0.992);
// What falls on everything: soft white by day and cool blue by night.
vec3 page() { return mix(vec3(0.33, 0.43, 0.60), vec3(1.0), u_lamp.w); }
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
float unpack(vec4 c) { return dot(c, vec4(1.0, 1.0 / 255.0, 1.0 / 65025.0, 0.0)); }
float shade(vec3 p, vec3 n) {
    vec3 s = (u_lvp * vec4(p + n * 0.012, 1.0)).xyz * 0.5 + 0.5;
    float lit = 0.0;
    if (u_eye.w > 0.5) {
        // Close up, blend between the map's squares so that they never show.
        vec2 at = s.xy * 1536.0 - 0.5, f = fract(at);
        for (int i = -1; i <= 2; i++) for (int j = -1; j <= 2; j++) {
            vec2 o = vec2(float(i), float(j));
            vec2 w = mix(vec2(1.0), 1.0 - f, step(o, vec2(-0.5))) * mix(vec2(1.0), f, step(vec2(1.5), o));
            lit += w.x * w.y * step(s.z - 0.004, unpack(texture2D(shadow, (floor(at) + o + 0.5) / 1536.0)));
        }
        return smoothstep(0.10, 0.90, lit / 9.0);
    }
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
    if (u_eye.w > 0.5) {
        float far = pond(p);
        c *= mix(vec3(1.0), vec3(0.78, 0.96, 0.98), min(far * 2.0, 1.0));
        return mix(c, murk(normalize(p - u_eye.xyz)) * page(), haze(far));
    }
    float up = (u_water.x - p.y) / u_view.y;
    if (up <= 0.0 || dot(p, p) > 1.0) return c;
    float b = dot(p, u_view.xyz);
    float glass = -b + sqrt(max(b * b - dot(p, p) + 1.0, 0.0));
    float d = min(up, max(glass - 0.035, 0.0));
    float k = (1.0 - exp(-d * 1.15)) * clear;
    vec3 w = mix(vec3(0.60, 0.85, 0.87), vec3(0.22, 0.56, 0.66), smoothstep(0.0, 1.2, d));
    w = mix(w, vec3(0.56, 0.69, 0.36), u_water.y * 0.85);
    c *= mix(vec3(1.0), vec3(0.72, 0.95, 0.97), min(d * 1.8, 1.0) * clear);
    return mix(c, w * page(), k * (0.66 + 0.26 * u_water.y));
}

float keep = 0.0;  // light that shadows cannot take away
// Clean, matte and evenly lit, with cool shadows.
vec3 lit(vec3 base, vec3 n, vec3 p, float gloss) {
    float sh = max(shade(p, n), keep);
    float d = dot(n, u_light.xyz) * 0.5 + 0.5;
    float t = smoothstep(0.05, 1.0, d) * mix(0.42, 1.0, sh);
    float grey = dot(base, vec3(0.30, 0.59, 0.11));
    base = max(mix(vec3(grey), base, 1.10), 0.0);
    base = pow(base, vec3(0.80));
    vec3 c = base * mix(vec3(0.52, 0.59, 0.68), vec3(1.05, 1.04, 1.02), t);
    c *= page();
    if (p.y < u_water.x && n.y > 0.0) c += c * sh * caustic(p.xz + p.y * 0.3) * 0.10 * n.y * u_lamp.w;
    // The brightest comes first, so if it is out they all are.
    if (u_flies[0].w > 0.01) for (int i = 0; i < 6; i++) {
        vec3 d = u_flies[i].xyz - p;
        float l = dot(d, d);
        c += (base * 0.7 + 0.1) * vec3(1.0, 0.88, 0.50) * u_flies[i].w * exp(-l * 55.0) * (0.4 + 0.6 * max(dot(n, d) / sqrt(l + 1e-5), 0.0));
    }
    vec3 h = normalize(u_light.xyz + toward(p));
    return mix(c, WHITE * page(), gloss * 0.6 * smoothstep(0.90, 1.0, dot(n, h)) * (0.35 + 0.65 * sh));
}

vec4 snow_on(vec3 c, vec3 n, vec3 p) {
    if (u_season.w < 0.08 || n.y < 0.45) return vec4(c, 0.0);
    float f = noise(p.xz * 9.0 + 5.0) * 0.6 + noise(p.xz * 31.0) * 0.22;
    float s = smoothstep(0.0, 0.07, u_season.w * 0.66 - 0.06 - f) * smoothstep(0.45, 0.7, n.y);
    return vec4(mix(c, mix(vec3(0.84, 0.85, 0.85), vec3(0.93, 0.92, 0.88), noise(p.xz * 14.0)), s), s);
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
    if (kind > 6.5) grown = u_grow.y * smoothstep(rank - 0.06, rank, u_grow2.x);
    else if (kind > 5.5) grown = smoothstep(rank, rank + 0.12, u_grow2.y * 0.55); // fallen leaves are the litter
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
    if (kind > 7.5) {
        // Lily pads ride on the surface.
        p.y = u_water.x + 0.004 + o.y;
        p.xz *= min(1.0, 0.93 * sqrt(1.0 - u_water.x * u_water.x) / max(length(p.xz), 0.01));
    }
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
    v_p = p; v_n = in_normal; v_c = in_color; v_k = in_params;
    gl_Position = u_vp * vec4(p, 1.0);
}"#)
}

/// Plants, stones, the lamp cap and the stand.
pub fn solid_frag() -> String {
    format!("{COMMON}{LIT}{}", r#"
varying vec3 v_p; varying vec3 v_n; varying vec4 v_c; varying vec4 v_k;
void main() {
    vec3 n = normalize(v_n), base = v_c.rgb;
    float kind = v_k.x, rank = v_k.y;
    bool leafy = v_c.a < 0.5;
    if (leafy && dot(n, toward(v_p)) < 0.0) n = -n;
    if (kind > 0.5 && kind < 1.5) {
        base = mix(base, vec3(0.62, 0.48, 0.30) * (0.6 + base.g * 0.6), u_water.w);
    }
    if ((kind > 0.5 && kind < 3.5) || kind > 6.5) base = strain(base, (kind > 1.5 && kind < 2.5) || kind > 6.5 ? u_grow2.z : u_grow2.w);
    if (leafy) {
        // One quiet tone along the midrib.
        base = mix(base, WHITE, 0.14 * smoothstep(0.16, 0.0, v_k.w));
        n = normalize(mix(n, vec3(0.0, 1.0, 0.0), 0.50));
    }
    // Every green leans towards one soft sage, so the planting reads as a whole.
    float green = smoothstep(0.0, 0.08, base.g - max(base.r, base.b));
    if (kind > 0.5) base = mix(base, vec3(0.80, 1.16, 0.88) * dot(base, vec3(0.30, 0.59, 0.11)), 0.60 * green);
    if (u_extra.z > 0.5) { keep = 0.9; n = normalize(n + toward(v_p) * 0.7 + vec3(0.0, 0.5, 0.0)); }
    vec3 raw = base;
    // Snow settles on the lid, never inside.
    float snowed = 0.0;
    if (u_extra.z > 0.5 && v_p.y > 0.0) { vec4 s = snow_on(base, normalize(v_n), v_p); base = mix(base, s.rgb, s.a); snowed = s.a; }
    vec3 c = lit(base, n, v_p, leafy ? 0.0 : (v_c.a > 1.5 ? 0.5 * (1.0 - snowed) : 0.0));
    if (leafy) c += raw * page() * 0.07;
    if (v_c.a > 3.5) c = mix(c, vec3(1.0, 0.78, 0.36), 1.0 - u_lamp.w);
    else if (v_c.a > 2.5) c = mix(vec3(0.30, 0.31, 0.34), vec3(1.0, 0.98, 0.93), u_lamp.w);
    // Decorations keep their colours under water.
    gl_FragColor = vec4(through_water(c, v_p, 1.0 - u_extra.y), 1.0);
    // In the guide, a shape is all there is until it has been found.
    gl_FragColor.rgb = mix(gl_FragColor.rgb, vec3(0.765, 0.808, 0.824), u_extra.w);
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
uniform sampler2D burrows; // tunnels in the slice against the glass
uniform sampler2D furrows; // and over the ground

void main() {
    vec3 n = normalize(v_n), p = v_p;
    float soft = noise(p.xz * 5.0 + 3.0);
    vec3 sand = mix(vec3(0.90, 0.83, 0.72), vec3(0.93, 0.87, 0.77), soft);
    vec3 earth = mix(vec3(0.52, 0.45, 0.40), vec3(0.56, 0.48, 0.43), soft);
    vec3 c;
    if (v_c.a > 0.5) {
        // A slice through the ground, in plain even bands.
        float a = atan(p.z, p.x);
        vec2 ring = normalize(p.xz) * 1.6;
        float wave = (noise(ring + 20.0) - 0.5) * 0.07;
        keep = 0.9;
        float top = v_c.b, e = fine(p);
        c = mix(sand, earth, smoothstep(0.50, 0.46, v_c.r));
        c = mix(c, vec3(0.45, 0.385, 0.35), smoothstep(0.0, 0.002 + e, top - 0.10 - wave));
        c = mix(c, vec3(0.80, 0.71, 0.60), smoothstep(0.0, 0.002 + e, -0.70 - wave - p.y));
        c = mix(c, vec3(0.70, 0.71, 0.70), smoothstep(0.0, 0.002 + e, -0.775 - wave * 0.6 - p.y));
        n = normalize(n + toward(p) * 0.6 + vec3(0.0, 0.5, 0.0));
        // Tunnels, with water standing in them up to the level the soil holds.
        float open = texture2D(burrows, vec2(a / 6.2831853, (p.y + 0.72) / 1.04)).r;
        float hole = smoothstep(0.44, 0.56, open) * step(0.004, top);
        if (hole > 0.0) {
            float lap = u_soil.x + 0.0025 * sin(a * 90.0 + u_gnd.w * 1.5);
            vec3 air = vec3(0.80, 0.70, 0.60);
            vec3 wet = vec3(0.36, 0.72, 0.80);
            c = mix(c, mix(air, wet, smoothstep(lap + 0.002, lap - 0.002, p.y)), hole);
        }
    } else {
        float shore = u_water.x - p.y;
        c = mix(sand, sand * vec3(0.84, 0.82, 0.80), smoothstep(-0.028, -0.004, shore));
        c = mix(c, vec3(0.48, 0.41, 0.34), smoothstep(0.0, 0.14, u_water.z - noise(p.xz * 11.0 + 9.0)) * step(0.0, shore) * 0.7);
        float e = smoothstep(0.466, 0.458, v_c.r + (soft - 0.5) * 0.018);
        c = mix(c, earth, e);
        float m = u_grow.z * 1.05 - v_c.g;
        vec3 moss = mix(vec3(0.46, 0.62, 0.48), vec3(0.52, 0.67, 0.52), soft);
        moss = strain(moss, u_grow2.w);
        moss = mix(moss, vec3(0.64, 0.57, 0.38), u_water.w);
        c = mix(c, moss, smoothstep(0.0, 0.015, m) * e);
        // Trails that the ants have worn.
        float open = texture2D(furrows, p.xz * 0.5 + 0.5).r;
        vec3 cut = mix(earth * 0.60, vec3(0.42, 0.74, 0.80), smoothstep(0.78, 0.92, u_soil.y) * smoothstep(0.50, 0.70, open));
        c = mix(c, cut, smoothstep(0.42, 0.56, open) * e);
    }
    c = lit(c, n, p, 0.0);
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
attribute vec4 i_look;    // colour in one number, markings, length, build
attribute vec4 i_tint;    // paleness, kind, lantern (or heat strain), sleep (plus 2 while blinking)
varying vec3 v_p; varying vec3 v_n; varying vec4 v_c; varying vec4 v_k; varying vec4 v_o; varying vec4 v_l;
void main() {
    vec3 o = in_pos;
    float s = in_params.x, ph = i_dir.w;
    float blink = step(1.5, i_tint.w), sleep = i_tint.w - 2.0 * blink;
    // Its own build: long and slim or short and stout, and the parts it has.
    v_o = vec4(in_pos, 1.0);
    if (i_tint.y > 0.5 && i_tint.y < 1.5 && in_params.x > 0.5) {
        o = mix(vec3(0.38, 0.12, 0.0), o, step(abs(in_params.x - i_look.w), 0.1));
        v_o.w = 0.0;
    }
    if (i_tint.y > 7.0) v_o.w = 1.0 - step(0.5, in_params.y);
    else if (i_tint.y > 5.0) {
        // A spider's fan, which only males have, opens behind him as he dances.
        float fan = step(abs(in_params.x - 1.0), 0.1), up = i_tint.z * i_look.w;
        v_o.w = 1.0 - fan;
        o = mix(o, vec3(-0.20, 0.20, 0.0) + (o - vec3(-0.20, 0.20, 0.0)) * vec3(1.0, up, up), fan);
        o.x += fan * 0.10 * up;
        // His back tips up with it, and he waves his third legs.
        float a = 0.75 * up * in_params.y;
        vec2 q = o.xy - vec2(-0.02, 0.17);
        o.xy = vec2(-0.02, 0.17) + vec2(q.x * cos(a) + q.y * sin(a), q.y * cos(a) - q.x * sin(a));
        o.y += step(1.5, in_params.x) * in_params.z * up * (0.42 + 0.10 * sin(u_gnd.w * 7.0 + sign(o.z)));
    } else if (i_tint.y > 3.2) {
        v_o.w = 1.0 - in_params.x;
        if (i_look.w > 0.5 && o.x > 0.17) o = mix(o, vec3(0.20, 0.22, 0.0) + (o - vec3(0.20, 0.22, 0.0)) * 1.34, 1.0 - in_params.x);
    }
    if (i_tint.y > 1.5 && i_tint.y < 3.2 && i_look.w > 0.5) o.z *= 1.0 + 0.30 * in_params.z;
    if (i_tint.y < 0.5) o.y += i_look.w * 0.050 * cos(o.x * 4.5);
    o *= vec3(i_look.z, vec2(inversesqrt(i_look.z)));
    float code = i_look.x;
    v_l = vec4(floor(code / 65536.0), mod(floor(code / 256.0), 256.0), mod(code, 256.0), i_look.y * 255.0) / 255.0;
    if (i_tint.y < 7.0) v_o.w *= 1.0 - step(0.5, in_params.z) * 0.5;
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
    } else if (i_tint.y > 7.0) {
        // A fish: the wave grows towards its tail, and its side fins fan.
        o.z += sin(i_dir.w * 1.1 - s * 3.6) * s * s * 0.13 * (1.0 - 0.7 * sleep);
        o.z += sign(o.z) * in_params.z * 0.05 * (1.0 + sin(u_gnd.w * 5.0 + ph));
    } else if (i_tint.y > 5.0) {
        o.x += sin(ph * 13.0 + in_params.w * 6.283) * in_params.z * 0.12;
        o.y -= 0.07 * sleep * (1.0 - in_params.z);
    } else if (i_tint.y > 3.2) {
        // An ant: three legs down and three up, and a leaf only when it has one.
        o.x += sin(ph * 15.0 + in_params.w * 6.283) * in_params.z * 0.13;
        o.y += max(cos(ph * 15.0 + in_params.w * 6.283), 0.0) * in_params.z * 0.05 * (1.0 - sleep);
        o.y -= 0.075 * sleep * (1.0 - in_params.z);
        o = mix(o, vec3(0.42, 0.21, 0.0), in_params.x * (1.0 - i_tint.z));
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
    vec3 p = i_pos.xyz + m * o * i_pos.w;
    v_p = p; v_n = n; v_c = in_color;
    // In the breeding season some perch have red fins.
    if (i_tint.y > 7.0 && in_params.y > 0.5 && i_look.w > 0.5) v_c.rgb = vec3(0.86, 0.30, 0.18) * (0.6 + 0.6 * in_color.g); v_k = vec4(i_tint.xyz, max(sleep, blink));
    gl_Position = u_vp * vec4(p, 1.0);
}"#)
}
pub fn creature_frag() -> String {
    format!("{COMMON}{LIT}{}", r#"
varying vec3 v_p; varying vec3 v_n; varying vec4 v_c; varying vec4 v_k; varying vec4 v_o; varying vec4 v_l;
// The animal's own coat over the model's colours, which keep their shading.
vec3 coat(vec3 base) {
    float l = dot(base, vec3(0.35, 0.55, 0.10));
    float usual = v_k.y < 0.5 ? 0.62 : v_k.y < 1.5 ? 0.36 : v_k.y < 3.2 ? 0.30 : v_k.y < 5.0 ? 0.33 : v_k.y < 7.0 ? 0.46 : 0.58;
    float shade = clamp(l / usual, 0.30, 1.30);
    vec3 own = v_l.rgb, o = v_o.xyz;
    float light = dot(own, vec3(0.35, 0.55, 0.10));
    // Markings are dark on a pale coat and pale on a dark one.
    vec3 other = light > 0.30 ? own * 0.42 : mix(own, vec3(0.93, 0.80, 0.52), 0.62);
    float marks = floor(v_l.a + 0.5), m = 0.0, w = 0.03;
    if (marks > 3.5) m = smoothstep(-w, w, o.x - 0.10);
    else if (marks > 2.5) m = smoothstep(0.045 + w, 0.045, abs(o.z)) + smoothstep(w * 0.8, 0.0, abs(abs(o.z) - 0.13));
    else if (marks > 1.5) {
        // Spots in rows, the same on each side.
        vec2 g = vec2(o.x * 6.0 + 0.5, abs(o.z) * 7.0 - 0.15);
        g.x += 0.5 * mod(floor(g.y), 2.0);
        m = smoothstep(0.34, 0.26, length(fract(g) - 0.5));
    } else if (marks > 0.5) m = smoothstep(0.30, 0.42, abs(fract(o.x * 5.0) - 0.5));
    m *= smoothstep(0.02, 0.10, o.y + (v_k.y < 0.5 ? 0.16 : v_k.y < 3.2 && v_k.y > 1.5 ? 0.10 : v_k.y > 7.0 ? 0.20 : 0.0));
    vec3 c = mix(own, other, clamp(m, 0.0, 1.0) * 0.9) * shade;
    return mix(base, c, v_o.w * (v_k.y < 0.5 ? 0.88 : 0.90));
}
void main() {
    vec3 n = normalize(v_n);
    vec3 base = v_c.rgb;
    bool eye = v_c.a > 1.5 && v_c.a < 2.5 && v_k.y < 1.5;
    if (v_c.a < 1.5) base = coat(base);
    if (!eye) base = strain(base, v_k.y > 3.2 ? (v_k.y - (v_k.y > 7.0 ? 8.0 : v_k.y > 5.0 ? 6.0 : 4.0)) * 2.0 : v_k.y > 1.5 ? (v_k.y - 2.5) * 2.0 : v_k.z);
    base = mix(base, vec3(0.90, 0.89, 0.88), v_k.x * 0.7);
    vec3 c = lit(base, n, v_p, eye ? 0.9 : v_c.a > 1.5 ? 0.7 : 0.35);
    if (v_k.y < 0.5) {
        // Krill are faintly clear, so light shows through their edges.
        float rim = 1.0 - max(dot(n, toward(v_p)), 0.0);
        c += base * page() * 0.16 * rim * rim;
    } else if (v_c.a > 2.5) {
        c = mix(base * 0.8 * page(), vec3(1.0, 0.98, 0.58), v_k.z);
    } else if (v_c.a > 1.5 && v_k.y < 3.2 && base.g > 0.5) {
        c = mix(c, WHITE * page(), 0.5);
    }
    gl_FragColor = vec4(through_water(c, v_p, 0.42), 1.0);
    gl_FragColor.rgb = mix(gl_FragColor.rgb, vec3(0.765, 0.808, 0.824), u_extra.w);
}"#)
}

/// Full-screen shapes pass plane coordinates, measured in globe radii.
pub fn plane_vert() -> String {
    format!("{COMMON}{}", r#"
attribute vec2 in_corner;
varying vec2 q;
void main() { q = in_corner / u_cam.zw + u_cam.xy; gl_Position = vec4(in_corner, 0.0, 1.0); }"#)
}

/// The room as an animal sees it, in any direction.
const OUTSIDE: &str = r#"
vec3 outside(vec3 d, vec4 sun) {
    float day = u_lamp.w;
    vec3 near = vec3(0.86, 0.91, 0.85) * u_season.x + vec3(0.90, 0.91, 0.80) * u_season.y
              + vec3(0.94, 0.87, 0.79) * u_season.z + vec3(0.95, 0.97, 0.98) * u_season.w;
    vec3 c = mix(vec3(0.955, 0.960, 0.955), vec3(0.80, 0.875, 0.905), smoothstep(-0.05, 0.9, d.y));
    c = mix(c, near, 0.18);
    vec3 dark = mix(vec3(0.150, 0.200, 0.255), vec3(0.070, 0.100, 0.145), smoothstep(-0.1, 0.8, d.y));
    float round = atan(d.z, d.x);
    vec2 g = vec2(round * 6.0, d.y * 9.0), s = floor(g), f = fract(g) - 0.5;
    dark += 0.40 * step(0.86, hash(s + 3.0)) * smoothstep(0.05, 0.02, length(f + 0.6 * vec2(hash(s) - 0.5, hash(s + 9.0) - 0.5))) * smoothstep(0.9, 0.6, d.y);
    c = mix(dark, c, day);
    float off = length(d - sun.xyz), R = mix(0.10, 0.14, sun.w), px = u_view.w;
    vec3 disc = mix(vec3(0.80, 0.85, 0.90), vec3(1.0, 0.965, 0.885), sun.w);
    c = mix(c, disc, (0.16 * smoothstep(0.75, R, off) + 0.88 * smoothstep(R + px, R - px, off)) * mix(0.75, 1.0, day));
    for (int i = 0; i < 2; i++) {
        float k = float(i);
        float top = 0.10 - k * 0.13 + 0.065 * sin(round * (2.0 + k) + 1.0 + k * 2.4) + 0.025 * sin(round * 5.0 + k * 4.0);
        c = mix(c, mix(vec3(0.115, 0.155, 0.200) * (1.0 - 0.12 * k) + near * 0.02, near * (0.93 - 0.06 * k), day), smoothstep(px, -px, d.y - top));
    }
    return c;
}
vec3 ray(vec2 q) { return normalize(u_right.xyz * q.x + u_up.xyz * q.y - u_view.xyz); }
"#;

/// An ant's view: the tunnel it is in, with a window where it meets the glass.
/// u_extra is the sun; u_soil.zw are how deep it is and how close to the glass.
pub fn tunnel_frag() -> String {
    format!("{COMMON}{OUTSIDE}{}", r#"
varying vec2 q;
void main() {
    vec3 d = ray(q), f = u_head.xyz;
    // Where this line of sight meets a round tunnel along its heading.
    float on = dot(d, f);
    vec3 off = d - f * on;
    float t = 0.034 / max(length(off), 0.02);
    vec3 side = normalize(off + 1e-5);
    vec3 r = normalize(cross(f, vec3(0.0, 1.0, 0.0))), u = cross(r, f);
    float a = atan(dot(side, u), dot(side, r)), z = on * t * 26.0 + u_head.w * 26.0;
    // Walls pressed smooth in rings, with grit and a few pale roots.
    vec2 at = vec2(a * 1.9099, z);
    vec2 wrap = vec2(cos(a), sin(a)) * 2.2;
    float lump = noise(wrap + vec2(z * 0.9, z * 0.35)) * 0.6 + noise(wrap * 2.3 + z * 1.7) * 0.4;
    float ring = sin(z * 5.0 + lump * 3.0);
    vec3 c = mix(vec3(0.40, 0.31, 0.26), vec3(0.60, 0.49, 0.41), lump);
    c *= 0.94 + 0.06 * ring;
    vec2 cell = floor(at * 1.5), g = fract(at * 1.5) - 0.5;
    float stone = length((g + 0.5 * vec2(hash(cell + 2.0) - 0.5, hash(cell + 7.0) - 0.5)) * vec2(1.0, 1.4));
    float has = step(0.80, hash(cell)) * step(abs(a), 2.8);
    float big = 0.14 + 0.12 * hash(cell + 4.0);
    c = mix(c, mix(vec3(0.72, 0.68, 0.62), vec3(0.58, 0.60, 0.61), hash(cell + 5.0)), has * smoothstep(big, big - 0.05, stone));
    for (int i = 0; i < 3; i++) {
        float k = float(i);
        float line = a - (0.9 + k * 0.75 + 0.35 * sin(z * 0.8 + k * 2.0) + 0.12 * sin(z * 2.3 + k));
        c = mix(c, vec3(0.86, 0.80, 0.68), 0.85 * smoothstep(0.05, 0.03, abs(line)) * step(0.45, noise(vec2(z * 0.35 + k * 9.0, k))));
    }
    // A little light reaches in, and is lost further on.
    float deep = t * max(abs(on), 0.0);
    float dim = mix(0.20, 1.05, exp(-deep * 9.0));
    c *= dim * mix(vec3(1.0), vec3(0.62, 0.72, 0.95), 1.0 - u_lamp.w) * (0.45 + 0.55 * u_lamp.w);
    c *= 0.80 + 0.28 * side.y;
    // Against the glass, one wall is a window.
    vec3 out_ = normalize(u_eye.xyz);
    float pane = dot(side, out_) - 0.06 * (lump - 0.5);
    float open = smoothstep(0.50, 0.56, pane) * u_soil.w * smoothstep(0.30, 0.12, deep);
    vec3 view = outside(d, u_extra);
    view = mix(view, vec3(1.0) * page(), 0.35 * smoothstep(0.035, 0.0, abs(pane - 0.60)));
    c = mix(c, view, open);
    // Flood water stands at one level everywhere in the soil.
    float y = u_eye.y + d.y * t, lap = u_soil.x + 0.0012 * sin(z * 2.0 + u_gnd.w * 1.6);
    float wet = smoothstep(lap + 0.0008, lap - 0.0008, y);
    c = mix(c, mix(c, vec3(0.36, 0.68, 0.76) * page() * dim, 0.62), wet * smoothstep(0.34, 0.16, deep));
    gl_FragColor = vec4(c, u_soil.z);
}"#)
}

/// The edges of an animal's sight: a soft dark frame, and lids that close.
/// u_extra.x is how far they are open.
pub fn lids_frag() -> String {
    format!("{COMMON}{}", r#"
varying vec2 q;
void main() {
    vec2 at = q * u_cam.zw;
    float open = u_extra.x, bow = 1.0 - 0.28 * min(at.x * at.x, 1.6) * (1.0 - open);
    float gap = open * 1.75 * bow;
    float lid = smoothstep(gap - 0.05 - 0.25 * open, gap + 0.02, abs(at.y + 0.10 * (1.0 - open)));
    float edge = 0.20 * smoothstep(0.85, 1.9, length(at));
    gl_FragColor = vec4(mix(vec3(0.10, 0.14, 0.18), vec3(0.13, 0.11, 0.12), lid), max(lid * 0.97, edge));
}"#)
}

/// A plain, softly lit room: one disc for the sun or moon, and two quiet
/// curves of land in the season's colour.
pub fn room_frag() -> String {
    format!("{COMMON}{OUTSIDE}{}", r#"
varying vec2 q;
void main() {
    if (u_eye.w > 0.5) { gl_FragColor = vec4(outside(ray(q), u_extra), 1.0); return; }
    vec2 at = (q - u_cam.xy) * u_cam.zw;          // -1 to 1 over the window
    float px = u_view.w, day = u_lamp.w;
    vec3 near = vec3(0.86, 0.91, 0.85) * u_season.x + vec3(0.90, 0.91, 0.80) * u_season.y
              + vec3(0.94, 0.87, 0.79) * u_season.z + vec3(0.95, 0.97, 0.98) * u_season.w;
    vec3 c = mix(vec3(0.90, 0.92, 0.925), vec3(0.945, 0.955, 0.955), smoothstep(1.0, -0.6, at.y));
    c = mix(c, near, 0.22);
    // Stars come out with the moon.
    vec3 dark = mix(vec3(0.075, 0.105, 0.145), vec3(0.135, 0.180, 0.230), smoothstep(1.0, -0.8, at.y));
    vec2 s = floor(q * 9.0), f = fract(q * 9.0) - 0.5;
    float star = step(0.88, hash(s + 3.0)) * smoothstep(0.035, 0.015, length(f + 0.6 * vec2(hash(s) - 0.5, hash(s + 9.0) - 0.5)));
    dark += 0.40 * star * smoothstep(-0.1, 0.3, q.y);
    c = mix(dark, c, day);

    float sun = length(q - u_extra.xy), R = mix(0.11, 0.15, u_extra.z);
    vec3 disc = mix(vec3(0.80, 0.85, 0.90), vec3(1.0, 0.965, 0.885), u_extra.z);
    c = mix(c, disc, (0.10 * smoothstep(0.75, R, sun) + 0.88 * smoothstep(R + px, R - px, sun)) * mix(0.75, 1.0, day));

    for (int i = 0; i < 2; i++) {
        float k = float(i);
        float top = -0.34 - k * 0.26 + 0.075 * sin(q.x * (1.25 - 0.3 * k) + 1.0 + k * 2.4) + 0.025 * sin(q.x * 2.7 + k * 4.0);
        vec3 hill = near * (0.965 - 0.045 * k);
        c = mix(c, mix(vec3(0.115, 0.155, 0.200) * (1.0 - 0.12 * k) + near * 0.02, hill, day), smoothstep(px, -px, q.y - top));
    }
    // The globe's shadow, soft on the ground.
    float r = length((q - vec2(0.06, -1.0)) * vec2(0.95, 5.0));
    c *= 1.0 - 0.22 * smoothstep(1.0, 0.25, r);
    gl_FragColor = vec4(c + (hash(gl_FragCoord.xy) - 0.5) / 200.0, 1.0);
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
    format!("{COMMON}{OUTSIDE}{}", r#"
varying vec2 q;
// Distance to an arc of the given radius, centred on angle a, half-width w.
float arc(vec2 p, float a, float w, float r) {
    float c = cos(a), s = sin(a);
    p = vec2(p.x * c + p.y * s, abs(p.y * c - p.x * s));
    float ang = min(atan(p.y, p.x), w);
    return length(p - r * vec2(cos(ang), sin(ang)));
}
void main() {
    if (u_eye.w > 0.5) {
        // From inside: the wall curving away, with two long soft reflections.
        vec3 d = ray(q);
        float b = dot(u_eye.xyz, d);
        vec3 p = u_eye.xyz + d * (sqrt(max(b * b - dot(u_eye.xyz, u_eye.xyz) + 1.0, 0.0)) - b);
        // Glass with a pond behind it is never quite clear.
        float deep = pond(p), far = max(haze(deep), 0.50 * smoothstep(0.0, 0.03, deep)), round = atan(p.z, p.x);
        float s = smoothstep(0.17, 0.0, abs(abs(mod(round + p.y * 0.25, 2.0944) - 1.0472) - 0.22));
        s *= smoothstep(0.10, 0.35, p.y) * smoothstep(0.88, 0.55, p.y);
        float graze = pow(1.0 - abs(dot(d, p)), 3.0);
        float a = 0.10 + 0.22 * s + 0.5 * graze;
        // Where the water meets the glass it draws a fine bright line.
        a = max(a, 0.7 * smoothstep(0.008 + u_view.w, 0.004, abs(p.y - u_water.x)));
        vec3 c = mix(WHITE * page(), murk(d) * page(), far);
        gl_FragColor = vec4(c, mix(a, 1.0, far));
        return;
    }
    float r = length(q), px = u_view.w;
    if (r > 1.03) discard;
    float inside = smoothstep(1.0 + px, 1.0 - px, r);
    if (u_extra.x < 0.5) {
        // Air inside the globe is a shade clearer than the room.
        gl_FragColor = vec4(WHITE * mix(vec3(0.21, 0.27, 0.35), vec3(1.0), u_lamp.w), 0.50 * inside);
        return;
    }
    vec3 white = mix(vec3(0.62, 0.72, 0.82), vec3(1.0), u_lamp.w);
    float lean = dot(q / max(r, 0.01), normalize(vec2(-0.7, 0.7))) * 0.5 + 0.5;
    float edge = smoothstep(0.80, 1.0, r);
    float a = edge * edge * (0.12 + 0.34 * lean);
    // One long highlight.
    float s = arc(q, 2.42, 0.34, 0.885) - 0.013;
    a = max(a, 0.62 * smoothstep(px, -px, s));
    // A fine rim keeps the shape against a pale wall.
    float line = max(0.0030, px * 0.8);
    float rim = smoothstep(1.0 - line - px, 1.0 - line + px, r);
    vec3 c = mix(white, mix(vec3(0.50, 0.60, 0.70), vec3(0.62, 0.70, 0.73), u_lamp.w), rim);
    a = max(a, rim * 0.75) * inside;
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
    float wob = noise(p * 8.0 + t * 0.25) - 0.5;
    vec3 c = mix(vec3(0.74, 0.93, 0.95), vec3(0.72, 0.80, 0.48), u_water.y);
    float a = 0.22 + 0.22 * u_water.y;
    // One slow sheen.
    vec2 w = p + 0.05 * vec2(sin(p.y * 7.0 + t * 0.5), cos(p.x * 6.0 - t * 0.4));
    a += 0.10 * smoothstep(0.45, 0.80, noise(vec2(dot(w, vec2(0.9, 0.4)) * 2.5 + t * 0.08, dot(w, vec2(-0.4, 0.9)) * 7.0 - t * 0.12)));
    float shine = 0.0;
    for (int i = 0; i < 8; i++) {
        vec4 k = u_ripples[i];
        float d = length(p - k.xy) - k.z * 0.16;
        float th = 0.0014 + fine(v_p) * 0.9;
        shine += k.w * 0.8 * smoothstep(th, th * 0.3, abs(d));
    }
    // A single clean line where water meets the bank, the stones and the glass.
    float depth = u_water.x - v_c.r;
    float lap = 0.005 + 0.003 * sin(t * 0.8 + p.x * 9.0 + p.y * 6.0) + wob * 0.004;
    shine = max(shine, 0.80 * smoothstep(lap + 0.003, lap, depth));
    shine = max(shine, 0.80 * smoothstep(0.010, 0.007, v_c.g));
    shine = max(shine, 0.85 * smoothstep(R - 0.0075 - fine(v_p), R - 0.0065, r));
    a = max(a, min(shine, 0.9));
    if (u_eye.w > 0.5) {
        vec3 d = normalize(v_p - u_eye.xyz);
        float tilt = abs(d.y) + 0.10 * (noise(p * 13.0 + t * 0.5) - 0.5) + 0.05 * (noise(p * 31.0 - t * 0.6) - 0.5);
        if (u_eye.y < u_water.x) {
            // From below, the world shows through a bright window overhead, and
            // beyond its edge the surface is a mirror.
            float mirror = smoothstep(0.66, 0.54, tilt);
            // The mirror shows what lies past the glass, as dimly as the water does.
            vec3 e = vec3(d.x, -d.y, d.z);
            float b = dot(v_p, e), on = sqrt(max(b * b - dot(v_p, v_p) + 1.0, 0.0)) - b;
            vec3 back = mix(vec3(0.80, 0.88, 0.86), murk(e), max(haze(on), 0.50));
            c = mix(vec3(0.86, 0.97, 0.98), back, mirror);
            a = max(mix(0.20, 0.94, mirror), smoothstep(0.05, 0.0, abs(tilt - 0.64)) * 0.75);
            a = max(a, min(shine, 0.9) * 0.8);
            float far = haze(length(v_p - u_eye.xyz));
            gl_FragColor = vec4(mix(mix(c, WHITE, min(shine, 1.0) * 0.6), murk(d), far) * page(), max(a, far) * smoothstep(-0.022, -0.008, depth));
            return;
        }
        // From above, it reflects the pale room more and more with distance.
        float sky = pow(1.0 - clamp(tilt, 0.0, 1.0), 4.0);
        c = mix(c, vec3(0.90, 0.955, 0.965), sky);
        a = max(a, 0.22 + 0.55 * sky);
    }
    // There is no waterline where earth fills the glass.
    a *= smoothstep(-0.022, -0.008, depth);
    c = mix(c, WHITE, min(shine, 1.0));
    gl_FragColor = vec4(c * page(), min(a, 1.0));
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
    if (u_eye.w > 0.5) {
        up = 0.0;
        // Nothing may fill the view by drifting into the eye.
        v_c.a *= smoothstep(0.03, 0.14, length(p - u_eye.xyz)) * (1.0 - 0.8 * haze(pond(p)));
    }
    if (up > 0.0 && dot(p, p) < 1.0) v_c.rgb = mix(v_c.rgb, vec3(0.34, 0.54, 0.54), (1.0 - exp(-up * 1.0)) * (1.0 - i_shape.w) * 0.6);
    v_c.rgb *= mix(page(), vec3(1.0), i_shape.w);
    v_s = vec3(i_shape.x, i_shape.w, fine(p) / max(i_pos.w, 1e-5));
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
        c += 0.18 * smoothstep(0.9, 0.0, length(q - vec2(-0.35, 0.35)));
    } else if (k < 2.5) {                       // bubble
        a = smoothstep(1.0, 1.0 - e * 2.0, r) * (0.16 + 0.80 * smoothstep(0.76, 0.94, r));
        a = max(a, 0.95 * smoothstep(0.27 + e, 0.27 - e, length((q - vec2(-0.36, 0.40)) * vec2(1.0, 1.3))));
        a = max(a, 0.6 * smoothstep(0.13 + e, 0.13 - e, length(q - vec2(0.40, -0.38))));
    } else if (k < 3.5) {                       // leaf or petal
        float w = 0.52 * (1.0 - q.y * q.y) * (1.0 + 0.25 * q.y);
        float d = abs(q.x) - w;
        a = smoothstep(e, -e, d) * step(abs(q.y), 1.0);
        c *= 1.0 - 0.12 * smoothstep(-0.02, 0.02, q.x);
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
    } else if (k > 11.5) {                      // a little rain cloud
        float d = min(length(q - vec2(-0.42, 0.10)) - 0.40, length(q - vec2(0.10, 0.26)) - 0.50);
        d = min(d, min(length(q - vec2(0.52, 0.06)) - 0.36, max(abs(q.x) - 0.60, abs(q.y + 0.10) - 0.20)));
        a = smoothstep(e, -e, d);
        a = max(a, step(q.y, -0.42) * step(-0.95, q.y) * smoothstep(0.22, 0.10, abs(fract(q.x * 2.2 + q.y * 0.6) - 0.5)) * step(abs(q.x), 0.62));
    } else if (k > 10.5) {                      // a heart
        vec2 p = vec2(abs(q.x), q.y + 0.22);
        float d = p.x + p.y > 1.0 ? length(p - vec2(0.25, 0.75)) - 0.3536 : min(length(p - vec2(0.0, 1.0)), length(p - 0.5 * max(p.x + p.y, 0.0))) * sign(p.x - p.y);
        a = smoothstep(e, -e, d);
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
