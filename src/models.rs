//! Builds every model from code. Positions are in globe radii, y up.

use crate::land::{noise, Land, GLASS};
use crate::sim::Rng;
use macroquad::math::{vec2, vec3, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

#[path = "decor.rs"]
mod decor;
pub use decor::decoration;

/// Which way a plant grows, as the shaders number them.
pub const FERN: f32 = 1.0;
pub const WEED: f32 = 2.0;
pub const MOSS: f32 = 3.0;
pub const FLOWER: f32 = 4.0;
pub const SHROOM: f32 = 5.0;
pub const FALLEN: f32 = 6.0;

/// Surface finish, kept in the alpha of a colour.
const LEAFY: f32 = 0.0;
const PLAIN: f32 = 1.0;
const SMOOTH: f32 = 2.0;
const LAMP: f32 = 3.0;
/// Added to the finish of eyes, which can close.
const EYE: f32 = 0.25;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Vert {
    pub pos: [f32; 3],
    /// Plants grow outwards from here.
    pub root: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 4],
    pub params: [f32; 4],
}

#[derive(Default)]
pub struct Mesh {
    pub v: Vec<Vert>,
    pub i: Vec<u16>,
}

/// What every vertex of one part has in common.
#[derive(Clone, Copy)]
struct Part {
    root: Vec3,
    finish: f32,
    params: [f32; 4],
}
impl Part {
    fn new(root: Vec3, kind: f32, rank: f32, finish: f32) -> Self {
        Part { root, finish, params: [kind, rank, 0.0, 0.0] }
    }
}
const BODY: Part = Part { root: Vec3::ZERO, finish: PLAIN, params: [0.0; 4] };

fn rgb(hex: u32) -> Vec3 {
    vec3((hex >> 16 & 255) as f32, (hex >> 8 & 255) as f32, (hex & 255) as f32) / 255.0
}

impl Mesh {
    /// Keep what was added since `mark`, or take it out again if a trinket
    /// stands there. Building it either way keeps the other plants the same.
    fn unless(&mut self, covered: bool, mark: (usize, usize)) {
        if covered {
            self.v.truncate(mark.0);
            self.i.truncate(mark.1);
        }
    }
    fn mark(&self) -> (usize, usize) {
        (self.v.len(), self.i.len())
    }
    fn vert(&mut self, pos: Vec3, normal: Vec3, color: Vec3, p: &Part) -> u16 {
        self.v.push(Vert {
            pos: pos.into(),
            root: p.root.into(),
            normal: normal.normalize_or_zero().into(),
            color: [color.x, color.y, color.z, p.finish],
            params: p.params,
        });
        assert!(self.v.len() <= 65535, "too many vertices for one mesh");
        (self.v.len() - 1) as u16
    }
    /// Add a triangle, wound so that its front faces along its normals.
    fn tri(&mut self, a: u16, b: u16, c: u16) {
        let at = |i: u16| Vec3::from(self.v[i as usize].pos);
        let n: Vec3 = [a, b, c].iter().map(|&i| Vec3::from(self.v[i as usize].normal)).sum();
        let face = (at(b) - at(a)).cross(at(c) - at(a));
        if face.length_squared() < 1e-16 {
            return;
        }
        self.i.extend(if face.dot(n) >= 0.0 { [a, b, c] } else { [a, c, b] });
    }

    /// A smooth closed surface. `f` gives a point for u, v in 0..1 and the
    /// point inside the shape that it faces away from.
    fn surface(&mut self, nu: usize, nv: usize, part: Part, f: impl Fn(f32, f32) -> (Vec3, Vec3), color: impl Fn(f32, f32, Vec3) -> Vec3) {
        let first = self.v.len() as u16;
        let e = 0.004;
        for j in 0..=nv {
            for i in 0..=nu {
                let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
                let (p, inner) = f(u, v);
                let du = f(u + e, v).0 - f(u - e, v).0;
                let dv = f(u, (v + e).min(1.0)).0 - f(u, (v - e).max(0.0)).0;
                let out = p - inner;
                let mut n = du.cross(dv);
                if n.length_squared() < 1e-14 {
                    n = out;
                } else if n.dot(out) < 0.0 {
                    n = -n;
                }
                let n = n.normalize_or_zero();
                self.vert(p, n, color(u, v, n), &part);
            }
        }
        let w = nu as u16 + 1;
        for j in 0..nv as u16 {
            for i in 0..nu as u16 {
                let a = first + j * w + i;
                self.tri(a, a + 1, a + w);
                self.tri(a + 1, a + w + 1, a + w);
            }
        }
    }

    fn ball(&mut self, at: Vec3, size: Vec3, n: usize, part: Part, color: Vec3) {
        self.surface(n, n / 2 + 1, part, |u, v| (at + size * dir(u, v), at), |_, _, _| color);
    }

    /// A tube along a path, with a radius that may change.
    fn tube(&mut self, nu: usize, nv: usize, part: Part, path: impl Fn(f32) -> Vec3, radius: impl Fn(f32) -> f32, color: impl Fn(f32, f32, Vec3) -> Vec3) {
        self.surface(
            nu,
            nv,
            part,
            |u, v| {
                let c = path(v);
                let t = (path((v + 0.02).min(1.0)) - path((v - 0.02).max(0.0))).normalize_or_zero();
                let side = t.cross(if t.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }).normalize_or_zero();
                let up = side.cross(t);
                let (s, k) = (u * TAU).sin_cos();
                (c + (side * k + up * s) * radius(v), c)
            },
            color,
        );
    }

    /// Spin an outline (radius, height) round the upright axis.
    fn lathe(&mut self, nu: usize, outline: &[(f32, f32)], part: Part, color: impl Fn(f32, f32) -> Vec3) {
        // Each flat run gets its own vertices, so corners stay crisp.
        for w in outline.windows(2) {
            let (a, b) = (vec2(w[0].0, w[0].1), vec2(w[1].0, w[1].1));
            let d = b - a;
            let n = vec2(d.y, -d.x).normalize_or_zero();
            let first = self.v.len() as u16;
            for i in 0..=nu {
                let (s, c) = (i as f32 / nu as f32 * TAU).sin_cos();
                for p in [a, b] {
                    self.vert(vec3(p.x * c, p.y, p.x * s), vec3(n.x * c, n.y, n.x * s), color(i as f32 / nu as f32, p.y), &part);
                }
            }
            for i in 0..nu as u16 {
                let a = first + i * 2;
                self.tri(a, a + 1, a + 2);
                self.tri(a + 1, a + 3, a + 2);
            }
        }
    }

    /// A pointed leaf, folded a little along its midrib.
    fn leaf(&mut self, from: Vec3, along: Vec3, up: Vec3, width: f32, curl: f32, part: Part, (low, high): (Vec3, Vec3)) {
        let side = along.cross(up).normalize_or_zero() * width;
        let up = up.normalize_or_zero();
        let len = along.length();
        let mut rows = vec![];
        for (t, w) in [(0.0, 0.10), (0.28, 0.88), (0.60, 0.92), (0.84, 0.50), (1.0, 0.0f32)] {
            let mid = from + along * t - up * len * curl * t * t;
            let c = low.lerp(high, t);
            let mut row = [0u16; 3];
            for (k, s) in [-1.0f32, 0.0, 1.0].into_iter().enumerate() {
                let mut p = part;
                p.params[2] *= 0.5 + t * 0.5;
                p.params[3] = s.abs();
                row[k] = self.vert(mid + side * s * w + up * s.abs() * w * width * 0.35, up - side.normalize_or_zero() * s * 0.5, c, &p);
            }
            rows.push(row);
        }
        for r in rows.windows(2) {
            for k in 0..2 {
                self.tri(r[0][k], r[0][k + 1], r[1][k]);
                self.tri(r[0][k + 1], r[1][k + 1], r[1][k]);
            }
        }
    }
}

/// A point on the unit ball.
fn dir(u: f32, v: f32) -> Vec3 {
    let ((s, c), (t, h)) = ((u * TAU).sin_cos(), (v * PI).sin_cos());
    vec3(c * t, h, s * t)
}

/// The ground, and the slice through it that shows against the glass.
pub fn land(land: &Land) -> Mesh {
    let mut m = Mesh::default();
    let (around, rings, layers) = (224, 74, 20);
    let edge: Vec<f32> = (0..around).map(|a| land.reach(a as f32 / around as f32 * TAU)).collect();
    let spot = |a: usize, k: f32| {
        let (s, c) = (a as f32 / around as f32 * TAU).sin_cos();
        vec2(c, s) * edge[a % around] * k
    };
    for a in 0..=around {
        for r in 0..=rings {
            let q = spot(a, r as f32 / rings as f32);
            let e = 0.006;
            let dx = land.base(q + vec2(e, 0.0)) - land.base(q - vec2(e, 0.0));
            let dz = land.base(q + vec2(0.0, e)) - land.base(q - vec2(0.0, e));
            m.v.push(Vert {
                pos: [q.x, land.base(q), q.y],
                root: [0.0; 3],
                normal: vec3(-dx, 2.0 * e, -dz).normalize().into(),
                color: [land.field(q), land.patch(q), 0.0, 0.0],
                params: [0.0; 4],
            });
        }
    }
    let w = rings as u16 + 1;
    for a in 0..around as u16 {
        for r in 0..rings as u16 {
            let i = a * w + r;
            m.tri(i, i + 1, i + w);
            m.tri(i + 1, i + w + 1, i + w);
        }
    }
    let first = m.v.len() as u16;
    for a in 0..=around {
        let q = spot(a, 1.0);
        let top = land.base(q);
        for l in 0..=layers {
            // Follow the glass from the surface down to the very bottom.
            let from = (top / GLASS).asin();
            let t = from + (-PI / 2.0 - from) * (l as f32 / layers as f32);
            let (y, r) = (t.sin() * GLASS, t.cos() * GLASS);
            let out = q.normalize() * r;
            m.v.push(Vert {
                pos: [out.x, y, out.y],
                root: [0.0; 3],
                normal: (vec3(out.x, y, out.y) / GLASS).into(),
                color: [land.field(q), 1.0, top - y, 1.0],
                params: [0.0; 4],
            });
        }
    }
    let w = layers as u16 + 1;
    for a in 0..around as u16 {
        for l in 0..layers as u16 {
            let i = first + a * w + l;
            m.tri(i, i + 1, i + w);
            m.tri(i + 1, i + w + 1, i + w);
        }
    }
    m
}

/// A flat disc that the shader lifts to the level of the pond.
pub fn water(land: &Land) -> Mesh {
    let mut m = Mesh::default();
    let (around, rings) = (220, 110);
    for a in 0..=around {
        let (s, c) = (a as f32 / around as f32 * TAU).sin_cos();
        for r in 0..=rings {
            let q = vec2(c, s) * r as f32 / rings as f32;
            let stone = land.stones.iter().map(|k| k.shoreline(q)).fold(9.0, f32::min);
            m.v.push(Vert { pos: [q.x, 0.0, q.y], root: [0.0; 3], normal: [0.0, 1.0, 0.0], color: [land.base(q), stone, 0.0, 0.0], params: [0.0; 4] });
        }
    }
    let w = rings as u16 + 1;
    for a in 0..around as u16 {
        for r in 0..rings as u16 {
            let i = a * w + r;
            m.tri(i, i + 1, i + w);
            m.tri(i + 1, i + w + 1, i + w);
        }
    }
    m
}

/// Solid things that get a drawn outline: stones, moss cushions, mushrooms.
pub fn props(land: &Land) -> Mesh {
    let mut m = Mesh::default();
    for s in &land.stones {
        let k = s.id;
        let seed = k as f32 * 13.7;
        let tone = rgb(0x8fa0a4).lerp(rgb(0xb09a9a), (k % 3) as f32 * 0.4);
        m.surface(
            30,
            18,
            BODY,
            |u, v| {
                let d = dir(u, v);
                // Broad facets, as if worn by water.
                let bump = (noise(d.x * 1.9 + seed + 9.0, d.z * 1.9 + d.y * 1.3 + 9.0) - 0.5) * 0.30;
                (s.at + vec3(s.r, s.tall, s.r) * d * (1.0 + bump), s.at)
            },
            |_, _, n| {
                let fleck = noise(n.x * 3.0 + n.y * 2.0 + seed + 9.0, n.z * 3.0 + 9.0);
                let mossy = n.y > 0.55 + noise(n.x * 2.5 + seed + 5.0, n.z * 2.5 + 5.0) * 0.45 && s.at.y + s.tall > 0.0;
                if mossy { rgb(0x6fae5c) } else { tone * (0.86 + 0.28 * fleck) }
            },
        );
    }
    let mut rng = Rng::new(land.seed ^ 0x77);
    let mut cushions = 0;
    for _ in 0..6000 {
        // Each has its own luck, so a change in one place leaves the rest alone.
        let q = land.anywhere(&mut rng);
        let mut rng = rng.fork();
        if cushions >= 170 || !land.grows(q, 0.03) {
            continue;
        }
        cushions += 1;
        let mark = m.mark();
        let rank = land.patch(q) / 1.05 + 0.03;
        let r = rng.range(0.016, 0.038);
        let root = vec3(q.x, land.base(q) - r * 0.25, q.y);
        let part = Part::new(root, MOSS, rank, PLAIN);
        let (low, high) = (rgb(0x2f7a4c), rgb([0x7cc25a, 0x5cae58, 0x93c95c][cushions % 3]));
        let seed = cushions as f32;
        m.surface(
            12,
            6,
            part,
            |u, v| {
                let d = dir(u, v * 0.56);
                (d * vec3(r, r * 0.72, r) * (0.9 + 0.2 * noise(d.x * 3.0 + seed, d.z * 3.0 + 7.0)), Vec3::ZERO)
            },
            |_, v, _| high.lerp(low, (v * 1.5).min(1.0)),
        );
        m.unless(land.covered(q), mark);
    }
    for (k, &q) in land.shrooms.iter().enumerate() {
        let rank = (k as f32 + 1.0) / land.shrooms.len() as f32;
        let (mark, hidden) = (m.mark(), land.covered(q));
        for n in 0..3 {
            let a = k as f32 * 2.1 + n as f32 * 2.3;
            let size = [0.050, 0.034, 0.024][n] * rng.range(0.85, 1.15);
            let q = q + vec2(a.cos(), a.sin()) * [0.0, 0.030, 0.036][n];
            let part = Part::new(vec3(q.x, land.base(q) - 0.003, q.y), SHROOM, rank, PLAIN);
            let lean = vec3(a.sin(), 0.0, a.cos()) * size * 0.18;
            m.tube(8, 4, part, |v| vec3(0.0, size * v, 0.0) + lean * v * v, |v| size * (0.20 - 0.07 * v), |_, _, _| rgb(0xf6e9d2));
            let cap = [rgb(0xff7a68), rgb(0xf6a13c), rgb(0xff8e7c)][k % 3];
            m.surface(
                14,
                8,
                part,
                |u, v| {
                    let d = dir(u, v);
                    let under = if d.y < 0.0 { 0.18 } else { 0.72 };
                    (lean + vec3(0.0, size * 0.92, 0.0) + d * vec3(size * 0.62, size * under, size * 0.62), lean + vec3(0.0, size * 0.92, 0.0))
                },
                |u, v, n| {
                    let spot = ((u * 5.0).fract() - 0.5).hypot((v * 6.0).fract() - 0.5) < 0.24 && v < 0.42;
                    if n.y < -0.1 || spot { rgb(0xfff3de) } else { cap }
                },
            );
        }
        m.unless(hidden, mark);
    }
    m
}

/// Everything thin: ferns, waterweed, grass, flowers and fallen leaves.
/// Split in three, since one mesh can only hold 65,535 vertices.
pub fn flora(land: &Land) -> [Mesh; 3] {
    let mut m = Mesh::default();
    let mut rng = Rng::new(land.seed ^ 0x3131);
    for (k, &(q, size)) in land.ferns.iter().enumerate() {
        let mark = m.mark();
        let root = vec3(q.x, land.base(q), q.y);
        let rank = (k as f32 * 0.618).fract();
        let part = Part { params: [FERN, rank, 0.006, 0.0], ..Part::new(root, FERN, rank, LEAFY) };
        let (dark, light) = (rgb(0x2a8352), rgb([0x8fd25c, 0x74c860, 0xa4d858][k % 3]));
        let fronds = 9;
        for n in 0..fronds {
            let a = (n as f32 + rng.range(-0.2, 0.2)) / fronds as f32 * TAU + size * 9.0;
            let out = vec3(a.cos(), 0.0, a.sin());
            let len = 0.205 * size * [1.0, 0.78, 0.9][n % 3];
            let lift = rng.range(0.85, 1.15);
            let at = |p: f32| out * len * p * 0.92 + Vec3::Y * len * lift * (1.75 * p - 1.35 * p * p);
            m.tube(4, 7, Part { finish: PLAIN, ..part }, at, |p| len * 0.026 * (1.1 - p), |_, p, _| dark.lerp(light, p * 0.6));
            let pairs = 8;
            for i in 1..=pairs {
                let p = i as f32 / (pairs as f32 + 0.4);
                let ahead = (at(p + 0.03) - at(p - 0.03)).normalize();
                let side = ahead.cross(Vec3::Y).normalize();
                let up = side.cross(ahead);
                let l = len * (0.40 * (1.0 - p).powf(0.75) + 0.05) * (p * 7.0).min(1.0);
                for s in [-1.0, 1.0] {
                    let tint = dark.lerp(light, 0.25 + 0.6 * p);
                    m.leaf(at(p), (side * s * 0.86 + ahead * 0.5) * l, up, l * 0.24, 0.22, part, (tint, light));
                }
            }
            m.leaf(at(0.94), (at(1.0) - at(0.94)).normalize() * len * 0.16, Vec3::Y, len * 0.05, 0.2, part, (light, light));
        }
        m.unless(land.covered(q), mark);
    }
    let ferns = std::mem::take(&mut m);
    let n = land.weeds.len() as f32;
    for (k, &(q, size)) in land.weeds.iter().enumerate() {
        let rank = (k as f32 + 1.0) / n;
        let mark = m.mark();
        let root = vec3(q.x, land.base(q) - 0.004, q.y);
        let (dark, light) = [(rgb(0x1f7a58), rgb(0x6fd07a)), (rgb(0x2c8a4c), rgb(0xa6d95a)), (rgb(0x8a3d5c), rgb(0xf08a7a))][if k % 7 == 3 { 2 } else { k % 2 }];
        let tall = 0.40 * size;
        let (lean, turn) = (rng.range(0.0, 0.05), rng.f() * TAU);
        let at = |p: f32| vec3(turn.cos() * lean * p + (p * 7.0 + turn).sin() * 0.010, tall * p, turn.sin() * lean * p + (p * 6.0).cos() * 0.010);
        let part = |p: f32| Part { params: [WEED, rank, 0.004 + 0.022 * p * p, 0.0], ..Part::new(root, WEED, rank, LEAFY) };
        // The stem is cut in pieces so that each sways by its own height.
        for s in 0..6 {
            let (a, b) = (s as f32 / 6.0, (s + 1) as f32 / 6.0);
            let first = m.v.len();
            m.tube(4, 1, Part { finish: PLAIN, ..part(0.0) }, |v| at(a + (b - a) * v), |_| 0.0034, |_, _, _| dark);
            for v in &mut m.v[first..] {
                v.params[2] = part(v.pos[1] / tall).params[2];
            }
        }
        let leaves = 15;
        for i in 1..=leaves {
            let p = i as f32 / leaves as f32;
            let a = i as f32 * 2.4 + turn;
            let l = 0.062 * size * (1.15 - 0.55 * p);
            let along = vec3(a.cos(), 0.75 + p * 0.7, a.sin()).normalize() * l;
            m.leaf(at(p), along, vec3(-a.cos(), 0.9, -a.sin()), l * 0.22, 0.30, part(p), (dark.lerp(light, 0.3 + p * 0.3), light));
        }
        m.unless(land.covered(q), mark);
    }
    let weeds = std::mem::take(&mut m);
    let (mut blades, mut fallen) = (0, 0);
    for _ in 0..24000 {
        if fallen >= 190 && blades >= 1500 {
            break;
        }
        let q = land.anywhere(&mut rng);
        let mut rng = rng.fork();
        if !land.grows(q, 0.0) {
            continue;
        }
        let mark = m.mark();
        let root = vec3(q.x, land.base(q) - 0.002, q.y);
        let a = rng.f() * TAU;
        let out = vec3(a.cos(), 0.0, a.sin());
        if fallen < 190 {
            fallen += 1;
            let c = rgb([0xf09a3a, 0xd9553f, 0xe8b84a][fallen % 3]);
            let l = rng.range(0.022, 0.036);
            m.leaf(Vec3::Y * 0.007 - out * l * 0.5, (out + Vec3::Y * rng.range(0.0, 0.3)) * l, Vec3::Y, l * 0.28, 0.2, Part::new(root, FALLEN, rng.f() * 0.85, LEAFY), (c, c));
        } else if blades < 1500 {
            blades += 1;
            let rank = land.patch(q) / 1.05 + 0.02;
            let l = rng.range(0.018, 0.042);
            let part = Part { params: [MOSS, rank, 0.003, 0.0], ..Part::new(root, MOSS, rank, LEAFY) };
            let c = rgb([0x58b25a, 0x7cc65c, 0x3f9c58, 0xa0d460][blades % 4]);
            m.blade((out * rng.range(0.1, 0.6) + Vec3::Y).normalize() * l, out, l * 0.11, part, (rgb(0x2c7a4a), c));
        }
        m.unless(land.covered(q), mark);
    }
    for (i, &(q, h, opens)) in land.flowers.iter().enumerate() {
        let mark = m.mark();
        let root = vec3(q.x, land.base(q) - 0.002, q.y);
        let a = rng.f() * TAU;
        let out = vec3(a.cos(), 0.0, a.sin());
        let part = Part { params: [FLOWER, opens, 0.004, 0.0], ..Part::new(root, FLOWER, 0.0, LEAFY) };
        let head = vec3(out.x * 0.010, h, out.z * 0.010);
        m.tube(4, 2, Part { finish: PLAIN, ..part }, |v| head * v, |_| 0.0022, |_, _, _| rgb(0x3f9a56));
        m.leaf(head * 0.3, (out + Vec3::Y) * 0.018, Vec3::Y, 0.005, 0.2, part, (rgb(0x3f9a56), rgb(0x8fd25c)));
        let petal = rgb([0xff8f7d, 0xfff4e6, 0xffc9d8, 0xffd15c][i % 4]);
        // Tip the face towards the viewer so that blossoms read clearly.
        let face = vec3(0.45, 1.0, 0.45).normalize();
        let (x, z) = (face.cross(Vec3::X).normalize(), face.cross(face.cross(Vec3::X)).normalize());
        for p in 0..5 {
            let (s, c) = (p as f32 / 5.0 * TAU + a).sin_cos();
            m.leaf(head, (x * c + z * s + face * 0.25) * 0.019, face, 0.0082, 0.2, part, (petal * 0.92, petal));
        }
        m.ball(head + face * 0.003, Vec3::splat(0.0060), 6, Part { finish: PLAIN, ..part }, rgb(0xf7b23c));
        m.unless(land.covered(q), mark);
    }
    [ferns, weeds, m]
}

impl Mesh {
    /// One blade of grass: a thin bent spike.
    fn blade(&mut self, along: Vec3, lean: Vec3, width: f32, part: Part, (low, high): (Vec3, Vec3)) {
        let side = vec3(0.7, 0.0, -0.7) * width;
        let n = vec3(0.3, 0.8, 0.3);
        let still = Part { params: [part.params[0], part.params[1], 0.0, 0.3], ..part };
        let mid = along * 0.55;
        let tip = along + lean * along.length() * 0.25;
        let moving = Part { params: [part.params[0], part.params[1], part.params[2], 0.3], ..part };
        let a = self.vert(-side, n, low, &still);
        let b = self.vert(side, n, low, &still);
        let c = self.vert(mid - side * 0.8, n, low.lerp(high, 0.6), &still);
        let d = self.vert(mid + side * 0.8, n, low.lerp(high, 0.6), &still);
        let e = self.vert(tip, n, high, &moving);
        self.tri(a, b, c);
        self.tri(b, d, c);
        self.tri(c, d, e);
    }
}

/// The lamp cap above the globe and the wooden stand below it.
pub fn fittings() -> Mesh {
    let mut m = Mesh::default();
    let metal = Part { finish: SMOOTH, ..BODY };
    let (teal, pale, deep) = (rgb(0x2f8f95), rgb(0x8fe0d2), rgb(0x1c5a68));
    m.lathe(64, &[(0.0, 0.905), (0.235, 0.905)], Part { finish: LAMP, ..BODY }, |_, _| Vec3::ONE);
    m.lathe(
        64,
        &[(0.235, 0.895), (0.290, 0.895), (0.306, 0.912), (0.306, 0.945), (0.292, 0.960), (0.270, 0.966), (0.262, 0.985), (0.235, 1.020), (0.185, 1.048), (0.120, 1.064), (0.0, 1.070)],
        metal,
        |u, y| if y > 0.955 && y < 0.97 { deep } else if y < 0.95 && (u * 24.0).fract() < 0.5 { teal * 0.82 } else { teal },
    );
    m.lathe(24, &[(0.050, 1.060), (0.030, 1.085), (0.052, 1.105), (0.056, 1.125), (0.040, 1.148), (0.0, 1.156)], metal, |_, _| pale);
    let (wood, light, dark) = (rgb(0x9a5a48), rgb(0xc98460), rgb(0x6b3a3c));
    let grain = move |u: f32, y: f32| {
        let k = noise(u * 60.0 + 3.0, y * 22.0 + 20.0);
        if y > -0.865 { light } else if y < -1.02 { dark } else { wood.lerp(light, k * 0.55) }
    };
    m.lathe(
        72,
        &[(0.440, -0.880), (0.470, -0.855), (0.520, -0.855), (0.545, -0.880), (0.535, -0.920), (0.505, -0.950), (0.500, -0.985), (0.530, -1.015), (0.590, -1.035), (0.600, -1.060), (0.585, -1.080), (0.0, -1.080)],
        BODY,
        grain,
    );
    m
}

/// Krill, about one unit long, swimming towards +x. Params: how far along the
/// body, how much it swings, how much it flaps, and the timing of the flap.
impl Mesh {
    /// Note how high each corner of an eye is, so that the lid can come down.
    fn lids(&mut self, first: usize, y: f32, r: f32) {
        for v in &mut self.v[first..] {
            v.params = [0.0, 0.0, 0.0, ((v.pos[1] - y) / r * 0.5 + 0.5).clamp(0.0, 1.0)];
        }
    }
}

pub fn krill() -> Mesh {
    let mut m = Mesh::default();
    let shell = |finish: f32| Part { finish, ..BODY };
    let spine = |s: f32| vec3(0.36 - 0.86 * s, 0.05 * (s * PI).sin() - 0.20 * s * s * s, 0.0);
    let girth = |s: f32| {
        let nose = (s / 0.16).min(1.0).sqrt();
        let end = ((1.0 - s) / 0.05).min(1.0).sqrt();
        let ring = if s > 0.38 { 1.0 - 0.07 * (0.5 - 0.5 * ((s - 0.38) * 11.0 * TAU).cos()) } else { 1.0 };
        0.148 * nose * end * (1.0 - 0.62 * s) * ring
    };
    let (coral, rose, pale) = (rgb(0xff7358), rgb(0xe03c54), rgb(0xffc09c));
    let first = m.v.len();
    m.surface(
        16,
        36,
        shell(PLAIN),
        |u, v| {
            let c = spine(v);
            let (s, k) = (u * TAU).sin_cos();
            (c + vec3(0.0, s * 1.12, k) * girth(v), c)
        },
        |_, v, n| {
            let band = v > 0.40 && (((v - 0.38) * 11.0).fract() - 0.5).abs() < 0.16;
            let c = if n.y < -0.35 { pale } else if n.y > 0.75 { coral.lerp(pale, 0.25) } else { coral };
            if band { c.lerp(rose, 0.7) } else { c }
        },
    );
    // Tail fan.
    for (z, l) in [(0.0, 0.17), (0.075, 0.15), (-0.075, 0.15f32)] {
        let at = spine(1.0) + vec3(-l * 0.45, -0.035, z * 0.8);
        m.ball(at, vec3(l * 0.62, 0.016, 0.045), 10, shell(PLAIN), if z == 0.0 { coral } else { rose });
    }
    for v in &mut m.v[first..] {
        let s = ((0.36 - v.pos[0]) / 0.86).clamp(0.0, 1.25);
        v.params = [s, s * s, 0.0, 0.0];
    }
    // Swimming legs, beating in a wave from the tail forwards.
    for i in 0..6 {
        let s = 0.34 + i as f32 * 0.085;
        for z in [-1.0, 1.0f32] {
            let from = spine(s) + vec3(0.0, -girth(s) * 0.7, z * girth(s) * 0.5);
            let first = m.v.len();
            m.tube(
                5,
                5,
                shell(PLAIN),
                |v| from + vec3(-0.03 * v * v, -0.115 * v, z * 0.030 * v),
                |v| 0.022 * (1.0 - v * 0.65),
                |_, v, _| rose.lerp(pale, v * 0.5),
            );
            for v in &mut m.v[first..] {
                let down = ((from.y - v.pos[1]) / 0.115).clamp(0.0, 1.0);
                v.params = [s, s * s, down, i as f32 / 6.0];
            }
        }
    }
    // Feelers sweep forwards, then back over the head.
    for z in [-1.0, 1.0f32] {
        let first = m.v.len();
        m.tube(4, 10, shell(PLAIN), |v| vec3(0.34 + 0.30 * v - 0.16 * v * v * v, 0.045 + 0.20 * v * v, z * (0.04 + 0.13 * v)), |v| 0.0085 * (1.15 - v), |_, _, _| rose);
        m.tube(4, 7, shell(PLAIN), |v| vec3(0.34 + 0.22 * v, -0.01 - 0.06 * v * v, z * (0.03 + 0.07 * v)), |v| 0.0080 * (1.15 - v), |_, _, _| rose);
        for v in &mut m.v[first..] {
            v.params = [0.0, 0.0, 0.0, 0.0];
        }
        // Big friendly eyes.
        let eye = vec3(0.275, 0.078, z * 0.100);
        let first = m.v.len();
        m.ball(eye, Vec3::splat(0.064), 14, shell(PLAIN + EYE), rgb(0xfffaf2));
        let look = vec3(0.62, 0.30, z * 0.75).normalize();
        m.ball(eye + look * 0.028, Vec3::splat(0.043), 12, shell(SMOOTH + EYE), rgb(0x182238));
        m.ball(eye + look * 0.064 + vec3(0.0, 0.018, 0.0), Vec3::splat(0.013), 6, shell(SMOOTH + EYE), Vec3::ONE);
        m.lids(first, eye.y, 0.064);
    }
    m
}

pub fn beetle() -> Mesh {
    let mut m = Mesh::default();
    let part = |finish: f32| Part { finish, ..BODY };
    let (blue, sheen, dark) = (rgb(0x2aa6a0), rgb(0x7be0c0), rgb(0x1d2b44));
    m.surface(
        18,
        12,
        part(PLAIN),
        |u, v| {
            let d = dir(u, v);
            (vec3(-0.06, 0.16, 0.0) + d * vec3(0.40, if d.y > 0.0 { 0.27 } else { 0.10 }, 0.29), vec3(-0.06, 0.16, 0.0))
        },
        |u, v, n| {
            let p = dir(u, v);
            if n.y < 0.0 || p.z.abs() < 0.07 { dark } else if (p.x * 5.5 + 0.2).sin().abs() < 0.28 { sheen } else { blue }
        },
    );
    m.ball(vec3(0.36, 0.15, 0.0), vec3(0.15, 0.13, 0.17), 12, part(PLAIN), dark);
    for z in [-1.0, 1.0f32] {
        let first = m.v.len();
        m.ball(vec3(0.43, 0.21, z * 0.09), Vec3::splat(0.052), 10, part(PLAIN + EYE), rgb(0xfffaf2));
        m.ball(vec3(0.466, 0.222, z * 0.104), Vec3::splat(0.030), 8, part(SMOOTH + EYE), dark);
        m.lids(first, 0.21, 0.052);
        m.tube(4, 5, part(PLAIN), |v| vec3(0.44 + 0.17 * v, 0.23 + 0.14 * v - 0.06 * v * v, z * (0.04 + 0.14 * v)), |_| 0.014, |_, _, _| dark);
        for i in 0..3 {
            let first = m.v.len();
            let x = 0.18 - i as f32 * 0.21;
            m.tube(5, 5, part(PLAIN), |v| vec3(x + (x * 0.5) * v, 0.14 + 0.12 * (v * PI).sin() - 0.14 * v, z * (0.20 + 0.24 * v)), |v| 0.030 * (1.1 - 0.6 * v), |_, _, _| dark);
            for v in &mut m.v[first..] {
                let out = ((v.pos[2].abs() - 0.18) / 0.24).clamp(0.0, 1.0);
                v.params = [0.0, 0.0, out, if (i % 2 == 0) == (z > 0.0) { 0.0 } else { 0.5 }];
            }
        }
    }
    m
}

pub fn firefly() -> Mesh {
    let mut m = Mesh::default();
    let part = |finish: f32| Part { finish, ..BODY };
    let dark = rgb(0x33304e);
    m.ball(vec3(0.10, 0.0, 0.0), vec3(0.20, 0.13, 0.13), 12, part(PLAIN), dark);
    m.ball(vec3(0.32, 0.03, 0.0), vec3(0.13, 0.12, 0.13), 12, part(PLAIN), rgb(0xe9745c));
    // The lantern: finish 3 glows when the insect does.
    m.ball(vec3(-0.20, -0.05, 0.0), vec3(0.23, 0.14, 0.14), 14, part(LAMP), rgb(0xd8e35a));
    for z in [-1.0, 1.0f32] {
        let first = m.v.len();
        m.ball(vec3(0.38, 0.08, z * 0.08), Vec3::splat(0.050), 10, part(PLAIN + EYE), rgb(0xfffaf2));
        m.ball(vec3(0.415, 0.09, z * 0.095), Vec3::splat(0.028), 8, part(SMOOTH + EYE), rgb(0x182238));
        m.lids(first, 0.08, 0.050);
        m.tube(4, 4, part(PLAIN), |v| vec3(0.40 + 0.15 * v, 0.12 + 0.12 * v, z * (0.04 + 0.08 * v)), |_| 0.013, |_, _, _| dark);
        let first = m.v.len();
        m.ball(vec3(-0.02, 0.15, z * 0.26), vec3(0.15, 0.012, 0.24), 12, part(SMOOTH), rgb(0xd9f4ff));
        for v in &mut m.v[first..] {
            v.params = [0.0, 0.0, 1.0, 0.0];
        }
    }
    m
}

/// An earthworm, one unit long, crawling towards +x. Params: how far along.
pub fn worm() -> Mesh {
    let mut m = Mesh::default();
    let part = |finish: f32| Part { finish, ..BODY };
    let (pink, rose, pale) = (rgb(0xe08a82), rgb(0xb9585f), rgb(0xf6bfa8));
    let girth = |s: f32| {
        let ends = (s / 0.10).min(1.0).powf(0.6) * ((1.0 - s) / 0.16).clamp(0.0, 1.0).powf(0.6);
        let saddle = 0.014 * (1.0 - ((s - 0.31) / 0.075).powi(2)).max(0.0).sqrt();
        (0.074 - 0.016 * s + saddle) * ends * (1.0 - 0.06 * (0.5 - 0.5 * (s * 26.0 * TAU).cos()))
    };
    m.surface(
        14,
        64,
        part(PLAIN),
        |u, v| {
            let c = vec3(0.5 - v, 0.055, 0.0);
            let (s, k) = (u * TAU).sin_cos();
            (c + vec3(0.0, s, k) * girth(v), c)
        },
        |_, v, n| {
            // The pale saddle, and fine rings.
            let c = if (0.235..0.385).contains(&v) { pale } else if (v * 26.0).fract() < 0.26 { rose } else { pink };
            if n.y < -0.4 { c.lerp(pale, 0.5) } else { c }
        },
    );
    for v in &mut m.v {
        v.params = [(0.5 - v.pos[0]).clamp(0.0, 1.0), 0.0, 0.0, 0.0];
    }
    for z in [-1.0, 1.0f32] {
        let first = m.v.len();
        m.ball(vec3(0.425, 0.112, z * 0.040), Vec3::splat(0.032), 10, part(PLAIN + EYE), rgb(0xfffaf2));
        m.ball(vec3(0.444, 0.120, z * 0.050), Vec3::splat(0.020), 8, part(SMOOTH + EYE), rgb(0x182238));
        m.lids(first, 0.112, 0.032);
    }
    m
}

/// Corners of a square, for particles and full-screen shapes.
pub const SQUARE: [Vec2; 4] = [Vec2::new(-1.0, -1.0), Vec2::new(1.0, -1.0), Vec2::new(1.0, 1.0), Vec2::new(-1.0, 1.0)];
pub const SQUARE_INDEX: [u16; 6] = [0, 1, 2, 0, 2, 3];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "timing"]
    fn rebuild_cost() {
        let mut l = Land::new(3);
        l.sculpt(crate::land::Brush::Raise, l.pool, 0.3, 0.05).unwrap();
        let time = |name: &str, f: &mut dyn FnMut()| {
            let t = std::time::Instant::now();
            (0..10).for_each(|_| f());
            println!("COST {name} {:.1} ms", t.elapsed().as_secs_f64() * 100.0);
        };
        time("land", &mut || drop(land(&l)));
        time("water", &mut || drop(water(&l)));
        time("props", &mut || drop(props(&l)));
        time("flora", &mut || drop(flora(&l)));
        time("settle", &mut || l.resettle());
        time("stroke", &mut || l.sculpt(crate::land::Brush::Raise, l.pool, 0.3, 0.001).unwrap());
    }

    #[test]
    fn models_are_sound() {
        for seed in 0..6 {
            let l = Land::new(seed);
            let [ferns, weeds, ground] = flora(&l);
            for (name, m) in [("land", land(&l)), ("water", water(&l)), ("props", props(&l)), ("ferns", ferns), ("weeds", weeds), ("ground", ground), ("fittings", fittings()), ("krill", krill()), ("beetle", beetle()), ("firefly", firefly())] {
                if seed == 0 {
                    println!("{name}: {} vertices, {} triangles", m.v.len(), m.i.len() / 3);
                }
                assert!(!m.i.is_empty() && m.i.len() % 3 == 0);
                assert!(m.i.iter().all(|&i| (i as usize) < m.v.len()));
                for v in &m.v {
                    assert!(v.pos.iter().chain(&v.normal).chain(&v.color).all(|x| x.is_finite()), "{name}");
                }
            }
        }
    }
}
