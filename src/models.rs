//! Builds every model from code. Positions are in globe radii, y up.

use crate::guide::Who;
use crate::land::{noise, Land, GLASS};
use crate::species;
use crate::sim::Rng;
use macroquad::math::{vec2, vec3, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

#[path = "decor.rs"]
mod decor;
pub use decor::decoration;
#[path = "garden.rs"]
mod garden;

/// Which way a plant grows, as the shaders number them.
pub const FERN: f32 = 1.0;
pub const WEED: f32 = 2.0;
pub const MOSS: f32 = 3.0;
pub const FLOWER: f32 = 4.0;
pub const SHROOM: f32 = 5.0;
pub const FALLEN: f32 = 6.0;
/// Stands up out of the water.
pub const REED: f32 = 7.0;
/// Floats on it, so heights are measured from the surface.
pub const LILY: f32 = 8.0;

/// Surface finish, kept in the alpha of a colour.
const LEAFY: f32 = 0.0;
const PLAIN: f32 = 1.0;
const SMOOTH: f32 = 2.0;
const LAMP: f32 = 3.0;
/// Windows, which light up after dark.
const WINDOW: f32 = 4.0;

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
                if part.finish < 0.1 {
                    p.finish = t * 0.45; // how far along it is, for drawing veins
                }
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
        let tone = rgb(0x94928a).lerp(rgb(0xa89a88), (k % 3) as f32 * 0.4);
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
                if mossy { rgb(0x7f9555) } else { tone * (0.86 + 0.28 * fleck) }
            },
        );
    }
    // Anthills: a ring of crumbs round each way into the nest.
    for (k, d) in land.nest.iter().flat_map(|n| n.doors()) {
        let r = if k == 0 { 0.046 } else { 0.034 };
        let up = land.slope(vec2(d.x, d.z));
        let (light, dark) = (rgb(0xb08a68), rgb(0x3d2c22));
        m.surface(
            22,
            12,
            BODY,
            |u, v| {
                // From the outer foot, over the rim, and down the hole.
                let (s, c) = (u * TAU).sin_cos();
                let out = r * (1.0 - 0.84 * v);
                let rough = 1.0 + 0.16 * (noise(c * 3.0 + 7.0 + k as f32, s * 3.0 + v * 4.0 + 7.0) - 0.5);
                let h = r * 0.44 * (v * 1.45 * PI).sin().max(-0.5) * rough - 0.002;
                let flat = vec3(c * out * rough, 0.0, s * out * rough);
                let at = d + flat + Vec3::Y * (h - flat.dot(up) / up.y);
                (at, d - up * r * 0.7 + flat * 0.6)
            },
            |u, v, _| {
                let speck = 0.86 + 0.28 * noise(u * 40.0, v * 14.0);
                if v > 0.80 { dark } else { light * speck }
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
        m.cushion(cushions, r, part);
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
            m.toadstool(k, size, a, part);
        }
        m.unless(hidden, mark);
    }
    m
}

impl Mesh {
    fn toadstool(&mut self, k: usize, size: f32, a: f32, part: Part) {
        let lean = vec3(a.sin(), 0.0, a.cos()) * size * 0.18;
        self.tube(8, 4, part, |v| vec3(0.0, size * v, 0.0) + lean * v * v, |v| size * (0.20 - 0.07 * v), |_, _, _| rgb(0xf6e9d2));
        let cap = [rgb(0xb83238), rgb(0x3f8fc8), rgb(0xe9dcc2)][k % 3];
        self.surface(
            14,
            8,
            part,
            |u, v| {
                let d = dir(u, v);
                let under = if d.y < 0.0 { 0.18 } else { 0.72 };
                (lean + vec3(0.0, size * 0.92, 0.0) + d * vec3(size * 0.62, size * under, size * 0.62), lean + vec3(0.0, size * 0.92, 0.0))
            },
            // Fine lines run down to the rim.
            |u, v, n| if n.y < -0.1 { rgb(0xf6ecdc) } else { cap.lerp(Vec3::ONE, if (u * 14.0).fract() < 0.3 { v * 0.35 } else { v * 0.12 }) },
        );
    }
    fn cushion(&mut self, cushions: usize, r: f32, part: Part) {
        let (low, high) = (rgb(0x3f6b45), rgb([0x86a257, 0x6f9453, 0x98a65a][cushions % 3]));
        let seed = cushions as f32;
        self.surface(
            12,
            6,
            part,
            |u, v| {
                let d = dir(u, v * 0.56);
                (d * vec3(r, r * 0.72, r) * (0.9 + 0.2 * noise(d.x * 3.0 + seed, d.z * 3.0 + 7.0)), Vec3::ZERO)
            },
            |_, v, _| high.lerp(low, (v * 1.5).min(1.0)),
        );
    }
}

/// One plant on its own, at its best, for a page of the guide.
pub fn portrait(who: Who) -> Mesh {
    use species::Form::*;
    let mut m = Mesh::default();
    let mut rng = Rng::new(9);
    let part = Part { params: [FERN, 0.0, 0.003, 0.0], ..Part::new(Vec3::ZERO, FERN, 0.0, PLAIN) };
    let round = |i: usize, r: f32| vec3((i as f32 * 2.1).cos() * r, 0.0, (i as f32 * 2.1).sin() * r);
    match who {
        Who::Moss => (0..7).for_each(|i| {
            let r = [0.036, 0.030, 0.026][i % 3];
            m.cushion(i, r, Part { root: round(i, if i == 0 { 0.0 } else { 0.042 + 0.004 * i as f32 }), ..part });
        }),
        Who::Shroom(k) => (0..3).for_each(|n| {
            let a = k as f32 * 2.1 + n as f32 * 2.3;
            m.toadstool(k, [0.050, 0.034, 0.024][n], a, Part { root: vec3(a.cos(), 0.0, a.sin()) * [0.0, 0.034, 0.038][n], ..part });
        }),
        Who::Plant(f @ (TreeFern | Wattle | GrassTree | Gum)) => m.tree(f, Vec3::ZERO, 0.0, 0.95, 3),
        Who::Plant(f @ (Fern | Cunjevoi | KoalaFern | Heath | Pitcher | KangarooPaw)) => m.bank_plant(f, Vec3::ZERO, 0.0, 1.0, 2, &mut rng),
        Who::Plant(f @ (Stem | Ribbon | Milfoil | Reed)) => (0..if f == Reed { 1 } else { 3 }).for_each(|i| m.pond_plant(f, round(i, 0.035), 0.0, 0.62 - 0.09 * i as f32, i, &mut rng)),
        Who::Plant(Lily) => {
            m.pond_plant(Lily, Vec3::ZERO, 0.0, 0.9, 1, &mut rng);
            // Float the pads at the top of a shortened stem.
            for v in &mut m.v {
                if v.params[0] == LILY { v.pos[1] += 0.11 } else { v.pos[1] *= 0.11 / (0.40 * 0.9 * 1.3) }
            }
        }
        Who::Plant(f) => (0..3).for_each(|i| m.blossom(f, [0.066, 0.052, 0.042][i], i as f32 * 2.2, Part { root: round(i, 0.026), finish: LEAFY, ..part })),
        Who::Animal(_) => (),
    }
    // Everything stands fully grown, whatever the tank is like.
    m.v.iter_mut().for_each(|v| v.params[0] = FERN);
    m
}

/// Everything thin: ferns, waterweed, grass, flowers and fallen leaves.
/// Split up, since one mesh can only hold 65,535 vertices.
pub fn flora(land: &Land) -> [Mesh; 4] {
    let mut trees = Mesh::default();
    let mut m = Mesh::default();
    let mut rng = Rng::new(land.seed ^ 0x3131);
    for (k, &(q, size)) in land.ferns.iter().enumerate() {
        let mark = m.mark();
        let root = vec3(q.x, land.base(q), q.y);
        let rank = (k as f32 * 0.618).fract();
        let (form, small) = species::bank(q, size);
        if size > species::TREE {
            let mark = trees.mark();
            trees.tree(form, root, rank, small, k);
            trees.unless(land.covered(q), mark);
        } else {
            m.bank_plant(form, root, rank, size, k, &mut rng);
            m.unless(land.covered(q), mark);
        }
    }
    let ferns = std::mem::take(&mut m);
    let n = land.weeds.len() as f32;
    for (k, &(q, size)) in land.weeds.iter().enumerate() {
        let rank = (k as f32 + 1.0) / n;
        let mark = m.mark();
        let root = vec3(q.x, land.base(q) - 0.004, q.y);
        m.pond_plant(species::pond(q, land.base(q)), root, rank, size, k, &mut rng);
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
            let c = rgb([0xb98246, 0x9a5a3c, 0xc2a058][fallen % 3]);
            let l = rng.range(0.022, 0.036);
            m.leaf(Vec3::Y * 0.007 - out * l * 0.5, (out + Vec3::Y * rng.range(0.0, 0.3)) * l, Vec3::Y, l * 0.28, 0.2, Part::new(root, FALLEN, rng.f() * 0.85, LEAFY), (c, c));
        } else if blades < 1500 {
            blades += 1;
            let rank = land.patch(q) / 1.05 + 0.02;
            let l = rng.range(0.018, 0.042);
            let part = Part { params: [MOSS, rank, 0.003, 0.0], ..Part::new(root, MOSS, rank, LEAFY) };
            let c = rgb([0x6a9556, 0x86a35a, 0x55814f, 0xa3ac62][blades % 4]);
            m.blade((out * rng.range(0.1, 0.6) + Vec3::Y).normalize() * l, out, l * 0.11, part, (rgb(0x3f6a44), c));
        }
        m.unless(land.covered(q), mark);
    }
    for &(q, h, opens) in &land.flowers {
        let mark = m.mark();
        let root = vec3(q.x, land.base(q) - 0.002, q.y);
        let a = rng.f() * TAU;
        let part = Part { params: [FLOWER, opens, 0.004, 0.0], ..Part::new(root, FLOWER, 0.0, LEAFY) };
        m.blossom(species::flower(q), h, a, part);
        m.unless(land.covered(q), mark);
    }
    [ferns, weeds, m, trees]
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
    let (teal, pale, deep) = (rgb(0xe6e9e9), rgb(0xf2f4f4), rgb(0xd3d9da));
    m.lathe(64, &[(0.0, 0.905), (0.235, 0.905)], Part { finish: LAMP, ..BODY }, |_, _| Vec3::ONE);
    m.lathe(
        64,
        &[(0.235, 0.895), (0.290, 0.895), (0.306, 0.912), (0.306, 0.945), (0.292, 0.960), (0.270, 0.966), (0.262, 0.980), (0.235, 1.002), (0.185, 1.020), (0.120, 1.030), (0.0, 1.034)],
        metal,
        |_, y| if y > 0.955 && y < 0.97 { deep } else { teal },
    );
    m.lathe(24, &[(0.050, 1.026), (0.028, 1.040), (0.044, 1.054), (0.046, 1.066), (0.034, 1.080), (0.0, 1.086)], metal, |_, _| pale);
    let (wood, light, dark) = (rgb(0xc59f78), rgb(0xd0ad88), rgb(0xb58d66));
    let grain = move |u: f32, y: f32| {
        let k = noise(u * 60.0 + 3.0, y * 22.0 + 20.0);
        if y > -0.865 { light } else if y < -0.965 { dark } else { wood.lerp(light, k * 0.3) }
    };
    m.lathe(
        72,
        &[(0.440, -0.880), (0.465, -0.858), (0.505, -0.858), (0.525, -0.880), (0.510, -0.912), (0.480, -0.930), (0.480, -0.945), (0.520, -0.962), (0.532, -0.978), (0.520, -0.992), (0.0, -0.992)],
        BODY,
        grain,
    );
    m
}

/// Krill, about one unit long, swimming towards +x. Params: how far along the
/// body, how much it swings, how much it flaps, and the timing of the flap.
pub fn krill() -> Mesh {
    let mut m = Mesh::default();
    let shell = |finish: f32| Part { finish, ..BODY };
    let spine = |s: f32| vec3(0.36 - 0.86 * s, 0.045 * (s * PI).sin() - 0.17 * s * s * s, 0.0);
    let girth = |s: f32| {
        let nose = (s / 0.20).min(1.0).powf(0.7);
        let end = ((1.0 - s) / 0.05).clamp(0.0, 1.0).sqrt();
        // Six plates along the tail, each overlapping the next.
        let ring = if s > 0.38 { 1.0 - 0.13 * ((s - 0.38) * 9.7).fract() } else { 1.0 };
        0.118 * nose * end * (1.0 - 0.55 * s) * ring
    };
    let (rose, red, pale) = (rgb(0xdb8d72), rgb(0xa8402f), rgb(0xf0cdb0));
    let first = m.v.len();
    m.surface(
        20,
        60,
        shell(PLAIN),
        |u, v| {
            let c = spine(v);
            let (s, k) = (u * TAU).sin_cos();
            (c + vec3(0.0, s * 1.18, k * 0.86) * girth(v), c)
        },
        |u, v, n| {
            let seam = v > 0.38 && ((v - 0.38) * 9.7).fract() < 0.13 || (v - 0.375).abs() < 0.010;
            let c = if n.y < -0.3 { pale } else { rose.lerp(pale, 0.35 * (1.0 - n.y.max(0.0))) };
            // Red freckles, and the dark line of its last meal along the back.
            let freckle = noise(u * 15.0 + 2.0, v * 34.0) > 0.74;
            let gut = n.y > 0.86 && (0.12..0.85).contains(&v);
            if seam {
                red
            } else if gut {
                rgb(0x7d7446).lerp(c, 0.35)
            } else if freckle {
                c.lerp(red, 0.7)
            } else {
                c
            }
        },
    );
    // The beak between its eyes, and the five blades of the tail fan.
    m.tube(5, 4, shell(PLAIN), |v| vec3(0.29 + 0.12 * v, 0.066 + 0.012 * v, 0.0), |v| 0.016 * (1.05 - v), |_, _, _| red);
    for (z, l) in [(0.0, 0.17), (0.050, 0.155), (-0.050, 0.155), (0.105, 0.135), (-0.105, 0.135f32)] {
        m.leaf(spine(0.985), vec3(-l, -0.040, z), Vec3::Y, 0.026, 0.05, shell(PLAIN), (rose, red));
    }
    for v in &mut m.v[first..] {
        let s = ((0.36 - v.pos[0]) / 0.86).clamp(0.0, 1.25);
        v.params = [s, s * s, 0.0, 0.0];
    }
    // A basket of fine feeding legs under the chest, then broad paddles that
    // beat in a wave from the tail forwards.
    for i in 0..12 {
        let chest = i < 7;
        let s = if chest { 0.13 + i as f32 * 0.034 } else { 0.40 + (i - 7) as f32 * 0.092 };
        for z in [-1.0, 1.0f32] {
            let from = spine(s) + vec3(0.0, -girth(s) * 0.85, z * girth(s) * 0.45);
            let (long, thick) = if chest { (0.135, 0.0085) } else { (0.095, 0.017) };
            let first = m.v.len();
            m.tube(
                5,
                6,
                shell(PLAIN),
                |v| from + if chest { vec3(0.055 * (v * PI).sin() - 0.02 * v, -long * v, z * 0.036 * (v * PI).sin()) } else { vec3(-0.035 * v * v, -long * v, z * 0.026 * v) },
                |v| thick * (1.0 - v * 0.75),
                |_, v, _| rose.lerp(if chest { red } else { pale }, v * 0.6),
            );
            for v in &mut m.v[first..] {
                let down = ((from.y - v.pos[1]) / long).clamp(0.0, 1.0);
                v.params = [s, s * s, if chest { down * 0.35 } else { down }, i as f32 / 12.0];
            }
        }
    }
    for z in [-1.0, 1.0f32] {
        // Long feelers sweep back over the body, short ones point ahead.
        let first = m.v.len();
        m.tube(4, 18, shell(PLAIN), |v| vec3(0.32 + 0.30 * (v * 2.2).sin() * (1.0 - 0.4 * v) - 0.42 * v * v, 0.030 + 0.21 * v, z * (0.03 + 0.19 * v)), |v| 0.0062 * (1.1 - v), |_, _, _| red);
        for k in [0.0, 1.0f32] {
            m.tube(4, 8, shell(PLAIN), |v| vec3(0.33 + 0.23 * v, 0.020 - (0.05 + 0.05 * k) * v * v, z * (0.025 + (0.04 + 0.05 * k) * v)), |v| 0.0062 * (1.15 - v), |_, _, _| rose);
        }
        // Round black eyes on short stalks.
        let eye = vec3(0.285, 0.046, z * 0.074);
        m.ball(eye - vec3(0.010, 0.006, z * 0.012), Vec3::splat(0.026), 8, shell(PLAIN), rose);
        m.ball(eye, Vec3::splat(0.037), 12, shell(SMOOTH), rgb(0x1f1a18));
        m.ball(eye + vec3(0.014, 0.020, z * 0.016), Vec3::splat(0.009), 6, shell(SMOOTH), rgb(0xd9cdb8));
        for v in &mut m.v[first..] {
            v.params = [0.0; 4];
        }
    }
    m
}

pub fn beetle() -> Mesh {
    let mut m = Mesh::default();
    let part = |finish: f32| Part { finish, ..BODY };
    let (green, gold, dark) = (rgb(0x3f6a4a), rgb(0xa98f48), rgb(0x2a241e));
    // The wing cases: ridged, with a seam down the middle.
    m.surface(
        44,
        22,
        part(PLAIN),
        |u, v| {
            let d = dir(u, v);
            let ridge = 1.0 + if d.y > 0.0 { 0.014 * (d.z.abs() * 26.0).cos() } else { 0.0 };
            let c = vec3(-0.12, 0.15, 0.0);
            (c + d * vec3(0.34, if d.y > 0.0 { 0.23 } else { 0.09 }, 0.245) * ridge, c)
        },
        |u, v, n| {
            let p = dir(u, v);
            if n.y < 0.0 || p.z.abs() < 0.030 {
                return dark;
            }
            let sheen = green.lerp(gold, (0.15 + 0.7 * noise(p.x * 3.0 + 4.0, p.z * 4.0 + 4.0)).min(1.0) * 0.8);
            if (p.z.abs() * 26.0).cos() < -0.45 { sheen * 0.62 } else { sheen }
        },
    );
    // The shield behind its head, then the head and jaws.
    m.surface(
        20,
        12,
        part(PLAIN),
        |u, v| {
            let d = dir(u, v);
            let c = vec3(0.22, 0.145, 0.0);
            (c + d * vec3(0.135, if d.y > 0.0 { 0.165 } else { 0.08 }, 0.205), c)
        },
        |u, v, n| if n.y < 0.0 { dark } else { green.lerp(gold, 0.25 + 0.4 * noise(u * 8.0, v * 8.0)) * 0.88 },
    );
    m.ball(vec3(0.375, 0.125, 0.0), vec3(0.085, 0.070, 0.105), 12, part(PLAIN), dark);
    // Some have a horn, some have antlers. The shader folds away the rest.
    let first = m.v.len();
    m.tube(8, 10, part(PLAIN), |v| vec3(0.40 + 0.17 * v, 0.165 + 0.25 * v - 0.10 * v * v, 0.0), |v| 0.034 * (1.05 - v).powf(0.7), |_, v, _| dark.lerp(gold, v * 0.4));
    for v in &mut m.v[first..] {
        v.params = [1.0, 0.0, 0.0, 0.0];
    }
    let first = m.v.len();
    for z in [-1.0, 1.0f32] {
        m.tube(6, 12, part(PLAIN), |v| vec3(0.42 + 0.24 * v, 0.115 + 0.06 * v, z * (0.050 + 0.115 * (v * PI * 0.8).sin())), |v| 0.024 * (1.06 - v).powf(0.6), |_, _, _| dark);
        m.tube(5, 4, part(PLAIN), |v| vec3(0.56 + 0.02 * v, 0.150, z * (0.155 - 0.07 * v)), |v| 0.013 * (1.05 - v), |_, _, _| dark);
    }
    for v in &mut m.v[first..] {
        v.params = [2.0, 0.0, 0.0, 0.0];
    }
    for z in [-1.0, 1.0f32] {
        m.tube(5, 4, part(PLAIN), |v| vec3(0.43 + 0.055 * v, 0.105, z * (0.045 - 0.03 * v * v)), |v| 0.016 * (1.1 - v), |_, _, _| dark);
        m.ball(vec3(0.395, 0.150, z * 0.078), Vec3::splat(0.026), 8, part(SMOOTH), rgb(0x120f0c));
        // Elbowed feelers with a club at the end.
        m.tube(4, 8, part(PLAIN), |v| vec3(0.42 + 0.13 * v, 0.145 + 0.07 * (v * PI * 0.8).sin(), z * (0.06 + 0.15 * v)), |v| if v > 0.78 { 0.018 } else { 0.0085 }, |_, _, _| rgb(0x5f4a30));
        for i in 0..3 {
            let first = m.v.len();
            let x = 0.20 - i as f32 * 0.19;
            let sweep = [0.10, -0.02, -0.16][i];
            // Thigh, shin and foot.
            m.tube(
                6,
                12,
                part(PLAIN),
                |v| {
                    let knee = (v * 2.2).min(1.0);
                    vec3(x + sweep * v + 0.12 * (v - 0.75).max(0.0), 0.12 + 0.11 * knee - 0.375 * (v - 0.40).max(0.0), z * (0.17 + 0.17 * knee + 0.10 * v))
                },
                |v| if v < 0.45 { 0.027 } else if v < 0.78 { 0.018 } else { 0.011 },
                |_, v, _| if v > 0.78 { rgb(0x5f4a30) } else { dark },
            );
            for v in &mut m.v[first..] {
                let out = ((v.pos[2].abs() - 0.17) / 0.27).clamp(0.0, 1.0);
                v.params = [0.0, 0.0, out, if (i % 2 == 0) == (z > 0.0) { 0.0 } else { 0.5 }];
            }
        }
    }
    m
}

pub fn firefly() -> Mesh {
    let mut m = Mesh::default();
    let part = |finish: f32| Part { finish, ..BODY };
    let (brown, cream, dark) = (rgb(0x4a382a), rgb(0xd2b888), rgb(0x2a221c));
    // Body in rings; the last of it is the lantern, whose finish glows.
    m.tube(12, 12, part(PLAIN), |v| vec3(0.16 - 0.30 * v, -0.015, 0.0), |v| 0.078 * (0.75 + 0.25 * (v * PI).sin()) * (1.0 - 0.08 * (v * 4.0).fract()), |_, v, _| if (v * 4.0).fract() < 0.15 { dark } else { brown });
    m.surface(
        14,
        14,
        part(LAMP),
        |u, v| {
            let d = dir(u, v);
            let c = vec3(-0.22, -0.025, 0.0);
            (c + d * vec3(0.17, 0.078, 0.084) * (1.0 - 0.06 * (d.x * 14.0).sin().abs()), c)
        },
        |_, _, _| rgb(0xc9c477),
    );
    // A broad rosy shield with a dark spot, half hiding the head.
    m.surface(
        18,
        10,
        part(PLAIN),
        |u, v| {
            let c = vec3(0.245, 0.028, 0.0);
            (c + dir(u, v) * vec3(0.115, 0.052, 0.125), c)
        },
        |u, v, _| {
            let d = dir(u, v);
            if d.x.hypot(d.z) < 0.42 { dark } else { rgb(0xc4785a) }
        },
    );
    m.ball(vec3(0.345, 0.0, 0.0), vec3(0.055, 0.045, 0.062), 10, part(PLAIN), dark);
    for z in [-1.0, 1.0f32] {
        m.ball(vec3(0.365, 0.008, z * 0.046), Vec3::splat(0.028), 8, part(SMOOTH), rgb(0x120f0c));
        m.tube(4, 10, part(PLAIN), |v| vec3(0.37 + 0.20 * v, 0.02 + 0.09 * (v * 2.2).sin(), z * (0.03 + 0.14 * v)), |v| 0.0085 * (1.2 - 0.5 * v) * (1.0 - 0.3 * (v * 9.0).fract()), |_, _, _| dark);
        for i in 0..3 {
            let x = 0.20 - i as f32 * 0.10;
            m.tube(4, 5, part(PLAIN), |v| vec3(x - 0.04 * v, -0.05 - 0.07 * v, z * (0.05 + 0.08 * (v * 2.0).sin())), |v| 0.010 * (1.1 - v * 0.6), |_, _, _| dark);
        }
        // Wing cases held up and out, and the clear wings below them.
        let first = m.v.len();
        m.leaf(vec3(0.15, 0.055, z * 0.045), vec3(-0.30, 0.110, z * 0.20), Vec3::Y, 0.062, 0.05, part(PLAIN), (brown, cream));
        for v in &mut m.v[first..] {
            v.params = [0.0, 0.0, 0.10, 0.0];
        }
        let first = m.v.len();
        m.ball(vec3(-0.02, 0.085, z * 0.25), vec3(0.125, 0.006, 0.235), 16, part(SMOOTH), rgb(0xd9d2bc));
        for v in &mut m.v[first..] {
            v.params = [0.0, 0.0, 1.0, 0.0];
        }
    }
    m
}

/// An ant, about one unit long, facing +x, with a piece of leaf in its jaws.
/// Params: 1 for the leaf, nothing, how far down a leg, and the leg's beat.
pub fn ant() -> Mesh {
    let mut m = Mesh::default();
    let part = |finish: f32| Part { finish, ..BODY };
    let (rust, dark, pale) = (rgb(0x8a4a30), rgb(0x4a2a20), rgb(0xa8694a));
    // The gaster, banded, then the waist, the chest and the head.
    m.surface(
        22,
        14,
        part(PLAIN),
        |u, v| {
            let (d, c) = (dir(u, v), vec3(-0.30, 0.22, 0.0));
            (c + d * vec3(0.215, 0.150, 0.150) * (1.0 - 0.18 * (-d.x).max(0.0)), c)
        },
        |u, v, _| if (dir(u, v).x * 9.0).cos() < -0.72 { rust } else { dark },
    );
    m.ball(vec3(-0.065, 0.185, 0.0), vec3(0.045, 0.062, 0.040), 8, part(PLAIN), rust);
    m.ball(vec3(0.075, 0.205, 0.0), vec3(0.140, 0.088, 0.082), 14, part(PLAIN), rust);
    m.ball(vec3(0.305, 0.235, 0.0), vec3(0.122, 0.102, 0.116), 16, part(PLAIN), rust.lerp(dark, 0.25));
    for z in [-1.0, 1.0f32] {
        m.tube(5, 5, part(PLAIN), |v| vec3(0.400 + 0.075 * v, 0.200 - 0.02 * v, z * (0.055 - 0.040 * v * v)), |v| 0.020 * (1.1 - v), |_, _, _| dark);
        m.ball(vec3(0.340, 0.262, z * 0.097), Vec3::splat(0.026), 8, part(SMOOTH), rgb(0x120f0c));
        // Feelers with a sharp elbow.
        m.tube(4, 9, part(PLAIN), |v| {
            let (a, b) = ((v / 0.45).min(1.0), ((v - 0.45) / 0.55).max(0.0));
            vec3(0.385 + 0.030 * a + 0.150 * b, 0.285 + 0.105 * a - 0.045 * b, z * (0.045 + 0.085 * a + 0.035 * b))
        }, |v| if v > 0.72 { 0.013 } else { 0.009 }, |_, _, _| pale);
        for i in 0..3 {
            let first = m.v.len();
            let x = 0.150 - i as f32 * 0.075;
            let sweep = [0.20, -0.04, -0.27][i];
            m.tube(
                5,
                10,
                part(PLAIN),
                |v| {
                    let knee = (v / 0.42).min(1.0);
                    vec3(x + sweep * v, 0.180 + 0.105 * knee - 0.480 * (v - 0.42).max(0.0), z * (0.060 + 0.150 * knee + 0.150 * (v - 0.42).max(0.0)))
                },
                |v| if v < 0.42 { 0.020 } else if v < 0.75 { 0.014 } else { 0.009 },
                |_, v, _| if v > 0.42 { pale } else { rust },
            );
            for v in &mut m.v[first..] {
                let out = ((v.pos[2].abs() - 0.06) / 0.24).clamp(0.0, 1.0);
                v.params = [0.0, 0.0, out, if (i % 2 == 0) == (z > 0.0) { 0.0 } else { 0.5 }];
            }
        }
    }
    // A cut piece of leaf, held up like a sail. Two sided, so it is a thin lens.
    let first = m.v.len();
    let (low, high) = (rgb(0x6f9453), rgb(0x9db868));
    m.surface(
        16,
        8,
        part(PLAIN),
        |u, v| {
            let (d, c) = (dir(u, v), vec3(0.44, 0.46, 0.0));
            (c + d * vec3(0.27, 0.215, 0.022) + Vec3::Y * 0.10 * d.x * d.x, c)
        },
        |u, v, _| {
            let d = dir(u, v);
            if d.y.abs() < 0.10 { high.lerp(WHITE_LEAF, 0.4) } else { low.lerp(high, 0.5 + 0.5 * d.y) }
        },
    );
    for v in &mut m.v[first..] {
        v.params = [1.0, 0.0, 0.0, 0.0];
    }
    m
}

/// A peacock spider, about one unit long, facing +x, with his fan spread.
/// Params: 1 for the fan and 2 for the legs he waves; 1 for the part of him
/// that tips up; how far down a leg; and the leg's beat.
pub fn spider() -> Mesh {
    let mut m = Mesh::default();
    let part = |finish: f32| Part { finish, ..BODY };
    let (fur, pale, dark, eye) = (rgb(0x9a8a78), rgb(0xe6dccb), rgb(0x3a322c), rgb(0x14161a));
    // The broad front half, which is mostly head, with two pale stripes.
    m.surface(
        26,
        16,
        part(PLAIN),
        |u, v| {
            let (d, c) = (dir(u, v), vec3(0.17, 0.205, 0.0));
            // Nearly square, seen from above.
            let q = vec3(d.x.signum() * d.x.abs().powf(0.75), d.y, d.z.signum() * d.z.abs().powf(0.75));
            (c + q * vec3(0.200, 0.125, 0.165), c)
        },
        |u, v, _| {
            let d = dir(u, v);
            if d.y > 0.2 && (d.z.abs() - 0.42).abs() < 0.09 { pale } else if d.x > 0.72 && d.y < 0.05 { pale } else if d.y < -0.3 { dark } else { fur }
        },
    );
    let first = m.v.len();
    m.surface(
        24,
        14,
        part(PLAIN),
        |u, v| {
            let (d, c) = (dir(u, v), vec3(-0.225, 0.195, 0.0));
            (c + d * vec3(0.215, 0.130, 0.150), c)
        },
        |u, v, _| {
            let d = dir(u, v);
            if d.y > 0.0 && (d.z.abs() < 0.10 || (d.z.abs() - 0.62).abs() < 0.07) { pale } else if d.y < -0.4 { dark } else { fur }
        },
    );
    for v in &mut m.v[first..] {
        v.params = [0.0, 1.0, 0.0, 0.0];
    }
    // The fan: a thin upright disc in bands of blue, green and scarlet.
    let first = m.v.len();
    m.surface(
        40,
        22,
        part(PLAIN),
        |u, v| {
            let (d, c) = (dir(u, v), vec3(-0.22, 0.46, 0.0));
            (c + vec3(d.x * 0.018, d.y * 0.265, d.z * 0.33), c)
        },
        |u, v, _| {
            let d = dir(u, v);
            let (r, z) = (d.y.hypot(d.z), d.z.abs());
            if r > 0.93 {
                pale
            } else if r > 0.80 {
                rgb(0xe9a23a)
            } else if (z * 11.0).sin() > 0.45 || (d.y * 9.0 + 1.2).sin() > 0.86 {
                rgb(0xe0492f)
            } else {
                rgb(0x2f7fd0).lerp(rgb(0x35c0a5), (0.5 + 0.7 * d.y).clamp(0.0, 1.0))
            }
        },
    );
    for v in &mut m.v[first..] {
        v.params = [1.0, 0.0, 0.0, 0.0];
    }
    for z in [-1.0, 1.0f32] {
        // Two great eyes in front, two beside them, and two more on top.
        for (at, r) in [(vec3(0.352, 0.232, z * 0.058), 0.056), (vec3(0.322, 0.245, z * 0.134), 0.033), (vec3(0.13, 0.312, z * 0.118), 0.024)] {
            m.ball(at, Vec3::splat(r), 12, part(SMOOTH), eye);
            m.ball(at + vec3(r * 0.72, r * 0.46, -z * r * 0.2), Vec3::splat(r * 0.27), 6, part(PLAIN), Vec3::splat(0.97));
        }
        // Pale furry feelers held before its face.
        m.tube(6, 7, part(PLAIN), |v| vec3(0.345 + 0.075 * (v * PI).sin(), 0.165 - 0.115 * v, z * (0.075 - 0.02 * v)), |v| 0.030 * (1.15 - 0.5 * v), |_, _, _| pale);
        for i in 0..4 {
            let first = m.v.len();
            let x = 0.285 - i as f32 * 0.085;
            let (sweep, long) = ([0.22, 0.06, -0.14, -0.30][i], [1.0, 0.92, 1.12, 1.05][i]);
            m.tube(
                6,
                12,
                part(PLAIN),
                |v| {
                    let knee = (v / 0.42).min(1.0);
                    vec3(x + sweep * v, 0.165 + 0.115 * knee - 0.480 * (v - 0.42).max(0.0), z * (0.115 + long * (0.150 * knee + 0.190 * (v - 0.42).max(0.0))))
                },
                |v| if v < 0.42 { 0.034 } else if v < 0.75 { 0.023 } else { 0.014 },
                |_, v, _| if (v * 6.0).fract() < 0.28 { pale } else { fur * 0.8 },
            );
            for v in &mut m.v[first..] {
                let out = ((v.pos[2].abs() - 0.115) / 0.25).clamp(0.0, 1.0);
                v.params = [if i == 2 { 2.0 } else { 0.0 }, 0.0, out, if (i % 2 == 0) == (z > 0.0) { 0.0 } else { 0.5 }];
            }
        }
    }
    m
}

/// A pygmy perch, about one unit long, facing +x.
/// Params: how far along the body; 1 for fins; how far out a side fin.
pub fn perch() -> Mesh {
    let mut m = Mesh::default();
    let part = |finish: f32| Part { finish, ..BODY };
    let (back, side, belly) = (rgb(0x6f6f62), rgb(0xa9a898), rgb(0xe9e4d4));
    // Half its height at each point from nose to tail.
    let deep = |s: f32| 0.040 + 0.135 * (s.powf(0.62) * PI * 0.98).sin().max(0.0).powf(0.9) - 0.006 * s;
    let nose = |s: f32| (s / 0.05).min(1.0).sqrt() * ((1.0 - s) / 0.02).clamp(0.0, 1.0).sqrt();
    m.surface(
        28,
        44,
        part(PLAIN),
        |u, v| {
            let c = vec3(0.47 - 0.82 * v, -0.012 * (v * PI).sin(), 0.0);
            let (s, k) = (u * TAU).sin_cos();
            let r = deep(v) * nose(v);
            (c + vec3(0.0, s * r, k * r * (0.60 - 0.30 * v)), c)
        },
        |u, v, n| {
            let gill = (v - 0.245 - 0.025 * (u * TAU).sin().powi(2)).abs() < 0.008 && n.y.abs() < 0.8;
            let mouth = v < 0.055 && (u * TAU).sin() < -0.10 && (u * TAU).sin() > -0.42;
            let base = if n.y > 0.0 { side.lerp(back, n.y.powf(0.8)) } else { side.lerp(belly, (-n.y * 1.6).min(1.0)) };
            // Rows of scales.
            let scale = 1.0 - 0.07 * ((v * 46.0 + (u * 28.0).floor() % 2.0 * 0.5).fract() - 0.5).abs() * (v > 0.26) as u8 as f32;
            if gill || mouth { back * 0.55 } else { base * scale }
        },
    );
    for v in &mut m.v {
        v.params = [((0.47 - v.pos[0]) / 0.82).clamp(0.0, 1.3), 0.0, 0.0, 0.0];
    }
    // Fins, each a thin lens with rays.
    let (web, ray) = (rgb(0xd8cfae), rgb(0xa99b72));
    let mut fin = |c: Vec3, size: Vec3, lean: f32, side: f32| {
        let first = m.v.len();
        m.surface(
            22,
            12,
            part(PLAIN),
            |u, v| {
                let d = dir(u, v);
                (c + vec3(d.x * size.x - lean * d.y * size.x, d.y * size.y, d.z * size.z), c)
            },
            |u, v, _| {
                let d = dir(u, v);
                if (d.x * 17.0).sin() > 0.4 { ray } else { web }
            },
        );
        for v in &mut m.v[first..] {
            let s = ((0.47 - v.pos[0]) / 0.82).clamp(0.0, 1.35);
            v.params = [s, 1.0, if side == 0.0 { 0.0 } else { ((0.20 - v.pos[0]) / 0.18).clamp(0.0, 1.0) }, 0.0];
        }
    };
    fin(vec3(-0.420, 0.0, 0.0), vec3(0.105, 0.120, 0.010), 0.0, 0.0);
    fin(vec3(0.075, 0.165, 0.0), vec3(0.130, 0.075, 0.009), 0.30, 0.0);
    fin(vec3(-0.130, 0.125, 0.0), vec3(0.095, 0.080, 0.009), 0.45, 0.0);
    fin(vec3(-0.130, -0.115, 0.0), vec3(0.085, 0.070, 0.009), -0.45, 0.0);
    fin(vec3(0.120, -0.165, 0.030), vec3(0.055, 0.055, 0.008), -0.6, 0.0);
    fin(vec3(0.120, -0.165, -0.030), vec3(0.055, 0.055, 0.008), -0.6, 0.0);
    fin(vec3(0.120, -0.045, 0.100), vec3(0.085, 0.045, 0.009), 0.0, 1.0);
    fin(vec3(0.120, -0.045, -0.100), vec3(0.085, 0.045, 0.009), 0.0, -1.0);
    for z in [-1.0, 1.0f32] {
        let first = m.v.len();
        m.ball(vec3(0.352, 0.040, z * 0.066), vec3(0.036, 0.036, 0.016), 14, part(SMOOTH), rgb(0xe8c56a));
        m.ball(vec3(0.354, 0.040, z * 0.074), vec3(0.023, 0.023, 0.013), 12, part(SMOOTH), rgb(0x14161a));
        for v in &mut m.v[first..] {
            v.params = [0.14, 0.0, 0.0, 0.0];
        }
    }
    m
}
const WHITE_LEAF: Vec3 = Vec3::new(0.90, 0.93, 0.78);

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
            let [ferns, weeds, ground, trees] = flora(&l);
            for (name, m) in [("land", land(&l)), ("water", water(&l)), ("props", props(&l)), ("ferns", ferns), ("trees", trees), ("ant", ant()), ("spider", spider()), ("perch", perch()), ("weeds", weeds), ("ground", ground), ("fittings", fittings()), ("krill", krill()), ("beetle", beetle()), ("firefly", firefly())] {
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
