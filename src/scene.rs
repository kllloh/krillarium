//! Draws the tank, and moves the things in it that only matter to the eye.
//!
//! World axes: x runs down-right on screen, y down-left, z up, all in pixels.
//! The viewer looks along (-1,-1,-1), so one screen pixel is a ray of points
//! that differ by the same amount in x, y and z. Storing z per pixel is
//! therefore enough to recover the full position, and to know how much water
//! a pixel is seen through.

use crate::canvas::*;
use crate::sim::{Krill, Rng, Sim};

pub const W: f32 = 224.0;
pub const D: f32 = 160.0;
pub const H: f32 = 100.0;
const TILE: f32 = 8.0;
const TX: usize = 28;
const TY: usize = 20;
/// Screen size of the tank image, with room for the lamp above and plinth below.
pub const VIEW_W: i32 = (W + D) as i32 + 16;
pub const VIEW_H: i32 = ((W + D) / 2.0 + H) as i32 + 40;
const OX: f32 = D + 8.0;
const OY: f32 = H + 22.0;
const EMPTY: f32 = -99.0;

#[derive(Clone, Copy, PartialEq)]
enum Mat {
    Sky,
    Glass,
    Earth,
    Sand,
    Rock,
}
#[derive(Clone, Copy, PartialEq)]
enum Face {
    Top,
    Left,
    Right,
}
#[derive(Clone, Copy)]
struct Hit {
    mat: Mat,
    face: Face,
    x: f32,
    y: f32,
    z: f32,
    edge: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum MoteKind {
    Bubble,
    Rain,
    Husk,
}
struct Mote {
    p: [f32; 3],
    v: [f32; 3],
    life: f32,
    kind: MoteKind,
}

/// A bead of condensation on one of the two front panes.
struct Bead {
    left_pane: bool,
    along: f32,
    fall: f32,
    size: f32,
}

pub struct Scene {
    ground: [[f32; TY]; TX],
    mats: [[Mat; TY]; TX],
    hits: Vec<Hit>,
    col: Vec<u8>,
    zbuf: Vec<f32>,
    weeds: Vec<(f32, f32, f32)>,
    ferns: Vec<(f32, f32, f32)>,
    caps: Vec<(f32, f32)>,
    plankton: Vec<[f32; 3]>,
    beads: Vec<Bead>,
    motes: Vec<Mote>,
    ripples: Vec<(f32, f32, f32)>,
    time: f32,
    glow: f32,
    rng: Rng,
}

fn hash(a: i32, b: i32) -> f32 {
    let mut n = (a.wrapping_mul(374_761_393) ^ b.wrapping_mul(668_265_263)) as u32;
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xFFFF) as f32 / 65536.0
}
fn noise(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let (u, v) = (x - i, y - j);
    let (u, v) = (u * u * (3.0 - 2.0 * u), v * v * (3.0 - 2.0 * v));
    let (i, j) = (i as i32, j as i32);
    let a = hash(i, j) * (1.0 - u) + hash(i + 1, j) * u;
    let b = hash(i, j + 1) * (1.0 - u) + hash(i + 1, j + 1) * u;
    a * (1.0 - v) + b * v
}

/// How each colour looks through shallow, middling and deep water.
/// Order: ink night deep teal aqua foam moss leaf soil sand rose coral.
const WET: [[u8; 12]; 3] = [
    [DEEP, DEEP, DEEP, TEAL, AQUA, FOAM, MOSS, LEAF, DEEP, AQUA, ROSE, CORAL],
    [DEEP, DEEP, DEEP, TEAL, TEAL, AQUA, MOSS, LEAF, DEEP, TEAL, ROSE, CORAL],
    [NIGHT, NIGHT, DEEP, DEEP, TEAL, AQUA, MOSS, MOSS, NIGHT, TEAL, ROSE, CORAL],
];
/// Night shade of each colour. Krill keep their glow.
const DARK: [u8; 12] = [INK, NIGHT, NIGHT, DEEP, TEAL, AQUA, DEEP, MOSS, NIGHT, SOIL, ROSE, CORAL];
/// Reflections on the glass.
const BRIGHT: [u8; 12] = [NIGHT, DEEP, TEAL, AQUA, AQUA, FOAM, LEAF, LEAF, SAND, SAND, CORAL, CORAL];

fn tile(v: f32, n: usize) -> usize {
    ((v / TILE) as i32).clamp(0, n as i32 - 1) as usize
}

impl Scene {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed ^ 0xA5A5);
        let mut ground = [[0.0; TY]; TX];
        let mut mats = [[Mat::Sand; TY]; TX];
        let off = rng.f() * 40.0;
        for i in 0..TX {
            for j in 0..TY {
                let (a, b) = (i as f32, j as f32);
                // Bank at the back left, pond at the front right.
                let s = 0.72 * a / TX as f32 + 0.28 * b / TY as f32 + 0.20 * (noise(a * 0.22 + off, b * 0.22) - 0.5);
                let bump = noise(a * 0.4 + off, b * 0.4 + 9.0);
                let h = if s < 0.36 {
                    54.0 + (0.36 - s) * 46.0 + bump * 5.0
                } else if s < 0.52 {
                    54.0 - (s - 0.36) / 0.16 * 40.0
                } else {
                    11.0 + bump * 7.0
                };
                ground[i][j] = (h / 4.0f32).round() * 4.0;
                if s < 0.40 {
                    mats[i][j] = Mat::Earth;
                }
            }
        }
        // A few stones, one of them breaking the surface.
        let stones = [(13.5, 5.0, 2.3, 60.0), (16.0, 3.4, 1.5, 48.0), (4.5, 15.5, 1.7, 70.0), (22.5, 13.0, 1.6, 26.0), (9.0, 17.5, 1.3, 40.0f32)];
        for (cx, cy, r, top) in stones {
            for i in 0..TX {
                for j in 0..TY {
                    let d = (i as f32 - cx).hypot(j as f32 - cy) + hash(i as i32, j as i32) * 0.5;
                    let h = ((top - d * d * 4.0) / 4.0).round() * 4.0;
                    if d < r && h > ground[i][j] {
                        ground[i][j] = h;
                        mats[i][j] = Mat::Rock;
                    }
                }
            }
        }
        let size = (VIEW_W * VIEW_H) as usize;
        let mut s = Scene {
            ground,
            mats,
            hits: vec![],
            col: vec![INK; size],
            zbuf: vec![EMPTY; size],
            weeds: vec![],
            ferns: vec![],
            caps: vec![],
            plankton: vec![],
            beads: vec![],
            motes: vec![],
            ripples: vec![],
            time: 0.0,
            glow: 0.6,
            rng: rng.clone(),
        };
        s.trace();
        for _ in 0..4000 {
            let (x, y) = (rng.range(6.0, W - 6.0), rng.range(6.0, D - 6.0));
            let (h, m) = (s.h(x, y), s.mat(x, y));
            if m == Mat::Sand && h < 24.0 && s.weeds.len() < 46 && noise(x * 0.04, y * 0.04) > 0.42 {
                s.weeds.push((x, y, rng.range(0.55, 1.0)));
            }
            if m == Mat::Earth && s.ferns.len() < 15 && s.ferns.iter().all(|f| (f.0 - x).hypot(f.1 - y) > 15.0) {
                s.ferns.push((x, y, rng.range(0.6, 1.0)));
            } else if m == Mat::Earth && s.caps.len() < 12 {
                s.caps.push((x, y));
            }
        }
        for _ in 0..420 {
            s.plankton.push([rng.range(1.0, W - 1.0), rng.range(1.0, D - 1.0), rng.f()]);
        }
        for _ in 0..90 {
            s.beads.push(Bead { left_pane: rng.f() < 0.5, along: rng.f(), fall: rng.f(), size: rng.f() });
        }
        s.rng = rng;
        s
    }

    fn h(&self, x: f32, y: f32) -> f32 {
        self.ground[tile(x, TX)][tile(y, TY)]
    }
    fn mat(&self, x: f32, y: f32) -> Mat {
        self.mats[tile(x, TX)][tile(y, TY)]
    }
    /// Height of the pond surface.
    fn level(sim: &Sim) -> f32 {
        28.0 + 0.2 * sim.pond as f32
    }

    /// The ground never moves, so find what each pixel looks at just once.
    fn trace(&mut self) {
        let mut hits = Vec::with_capacity(self.col.len());
        for py in 0..VIEW_H {
            for px in 0..VIEW_W {
                hits.push(self.look(px as f32 + 0.5 - OX, py as f32 + 0.5 - OY));
            }
        }
        self.hits = hits;
    }

    fn look(&self, u: f32, v: f32) -> Hit {
        let at = |z: f32| (v + z + u / 2.0, v + z - u / 2.0);
        let mut inside = false;
        let mut z = H;
        while z >= 0.0 {
            let (x, y) = at(z);
            if x < 0.0 || y < 0.0 {
                if inside {
                    let face = if x < 0.0 { Face::Right } else { Face::Left };
                    return Hit { mat: Mat::Glass, face, x: x.max(0.0), y: y.max(0.0), z, edge: false };
                }
                break;
            }
            if x < W && y < D {
                inside = true;
                let g = self.h(x, y);
                if z <= g {
                    // Compare with the point just before to learn which face we crossed.
                    let bx = at(z + 0.5).0;
                    let face = if z + 0.5 > g {
                        Face::Top
                    } else if bx >= W || tile(bx, TX) != tile(x, TX) {
                        Face::Right
                    } else {
                        Face::Left
                    };
                    let edge = face == Face::Top
                        && ((x + TILE < W && x % TILE > TILE - 1.1 && self.h(x + TILE, y) < g)
                            || (y + TILE < D && y % TILE > TILE - 1.1 && self.h(x, y + TILE) < g));
                    return Hit { mat: self.mat(x, y), face, x, y, z, edge };
                }
            }
            z -= 0.5;
        }
        Hit { mat: Mat::Sky, face: Face::Top, x: 0.0, y: 0.0, z: EMPTY, edge: false }
    }

    #[inline]
    fn put(&mut self, x: f32, y: f32, z: f32, c: u8) {
        let px = (x - y + OX).floor() as i32;
        let py = ((x + y) / 2.0 - z + OY).floor() as i32;
        if px < 0 || py < 0 || px >= VIEW_W || py >= VIEW_H {
            return;
        }
        let i = (py * VIEW_W + px) as usize;
        if z + 1.2 >= self.zbuf[i] {
            self.zbuf[i] = z;
            self.col[i] = c;
        }
    }

    /// Tap the glass: ripples, and the krill scatter. Takes tank-image pixels.
    pub fn tap(&mut self, px: f32, py: f32, sim: &mut Sim) -> bool {
        let level = Self::level(sim);
        let (u, v) = (px - OX, py - OY);
        let (mut x, mut y, mut z) = (v + level + u / 2.0, v + level - u / 2.0, level);
        let past = (x - W).max(y - D);
        if past > 0.0 {
            x -= past;
            y -= past;
            z -= past;
        }
        if x < 0.0 || y < 0.0 || z < 0.0 || self.h(x, y) > level {
            return false;
        }
        self.ripples.push((x, y, 0.0));
        for k in &mut sim.krill {
            let d = [k.pos[0] - x, k.pos[1] - y, (k.pos[2] - z) * 0.5];
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1.0);
            if l < 70.0 {
                for (v, d) in k.vel.iter_mut().zip(d) {
                    *v += d / l * (70.0 - l) * 1.1;
                }
            }
        }
        true
    }

    /// `dt` is real seconds; `speed` is the time-lapse factor.
    pub fn animate(&mut self, sim: &mut Sim, dt: f32, speed: f32) {
        self.time += dt;
        let level = Self::level(sim);
        // At high speed the lamp would strobe, so ease towards the daily mean.
        let target = if speed > 3.0 { sim.ctl.light * (0.4 + 0.6 * sim.ctl.day_len) } else { sim.light_now } as f32;
        self.glow += (target - self.glow) * (dt * 1.8).min(1.0);

        let mut rng = self.rng.clone();
        for p in sim.deaths.drain(..) {
            self.motes.push(Mote { p, v: [0.0, 0.0, -4.0], life: 9.0, kind: MoteKind::Husk });
        }
        let gasping = sim.oxygen() < 0.4;
        for k in &mut sim.krill {
            self.swim(k, level, gasping, dt, &mut rng);
        }

        // Bubbles from the air stone, and mist falling over the bank.
        if rng.f() < sim.ctl.pump as f32 * dt * 26.0 {
            let p = [196.0 + rng.range(-3.0, 3.0), 36.0 + rng.range(-3.0, 3.0), 22.0];
            self.motes.push(Mote { p, v: [0.0, 0.0, 22.0], life: 9.0, kind: MoteKind::Bubble });
        }
        if rng.f() < sim.ctl.mist as f32 * dt * 60.0 {
            let (x, y) = (rng.range(2.0, 110.0), rng.range(2.0, D - 2.0));
            if self.mat(x, y) == Mat::Earth {
                self.motes.push(Mote { p: [x, y, H - 2.0], v: [0.0, 0.0, -34.0], life: 4.0, kind: MoteKind::Rain });
            }
        }
        let mut motes = std::mem::take(&mut self.motes);
        motes.retain_mut(|m| {
            m.life -= dt;
            for a in 0..3 {
                m.p[a] += m.v[a] * dt;
            }
            let g = self.h(m.p[0], m.p[1]);
            match m.kind {
                MoteKind::Bubble => {
                    m.p[0] += (self.time * 7.0 + m.p[2] * 0.3).sin() * dt * 5.0;
                    if m.p[2] > level {
                        if self.ripples.len() < 10 {
                            self.ripples.push((m.p[0], m.p[1], 0.9));
                        }
                        return false;
                    }
                }
                MoteKind::Rain => return m.p[2] > g && m.life > 0.0,
                MoteKind::Husk => m.p[2] = m.p[2].max(g + 1.0),
            }
            m.life > 0.0
        });
        self.motes = motes;
        self.ripples.retain_mut(|r| {
            r.2 += dt;
            r.2 < 1.5
        });
        for d in &mut self.beads {
            d.fall += dt * (0.02 + d.size * 0.05);
            if d.fall > 1.0 {
                *d = Bead { left_pane: rng.f() < 0.5, along: rng.f(), fall: 0.0, size: rng.f() };
            }
        }
        self.rng = rng;
    }

    fn swim(&self, k: &mut Krill, level: f32, gasping: bool, dt: f32, rng: &mut Rng) {
        if !k.placed {
            for _ in 0..200 {
                let (x, y) = (rng.range(6.0, W - 6.0), rng.range(6.0, D - 6.0));
                let g = self.h(x, y);
                if g < level - 12.0 {
                    k.pos = [x, y, rng.range(g + 4.0, level - 4.0)];
                    k.placed = true;
                    break;
                }
            }
            return;
        }
        k.phase += dt * (5.0 + (k.vel[0].abs() + k.vel[1].abs()) * 0.3);
        // Krill wander on a slow current, and rise to gasp when air is short.
        let own = k.lifespan as f32;
        let turn = noise(k.pos[0] * 0.018 + self.time * 0.05, k.pos[1] * 0.018 + k.phase * 0.004);
        let a = (turn * 2.0 + own) * std::f32::consts::TAU;
        let lift = if gasping { (level - 3.0 - k.pos[2]) * 1.2 } else { (noise(own * 9.0, self.time * 0.18) - 0.5) * 22.0 };
        let want = [a.cos() * 9.0, a.sin() * 9.0, lift];
        for i in 0..3 {
            k.vel[i] += (want[i] - k.vel[i]) * (dt * 1.5).min(1.0);
        }
        let free = |p: [f32; 3]| {
            p[0] > 5.0 && p[1] > 5.0 && p[0] < W - 5.0 && p[1] < D - 5.0 && self.h(p[0], p[1]) < p[2] - 2.0
        };
        for i in 0..3 {
            let mut p = k.pos;
            p[i] += k.vel[i] * dt;
            if free(p) {
                k.pos = p;
            } else {
                k.vel[i] *= -0.8;
            }
        }
        k.pos[2] = k.pos[2].min(level - 2.5);
    }

    pub fn draw(&mut self, sim: &Sim, cv: &mut Canvas, sx: i32, sy: i32) {
        let level = Self::level(sim);
        self.paint_ground(sim, level);
        self.paint_plants(sim, level);
        self.paint_pond_life(sim, level);
        self.paint_water_and_light(sim, level);
        self.paint_fittings(sim, level);
        for y in 0..VIEW_H {
            for x in 0..VIEW_W {
                let i = (y * VIEW_W + x) as usize;
                if self.zbuf[i] > EMPTY {
                    cv.set(sx + x, sy + y, self.col[i]);
                }
            }
        }
    }

    fn paint_ground(&mut self, sim: &Sim, level: f32) {
        let cover = (sim.moss / 20.0).min(1.0) as f32;
        let dry = sim.moisture() < 0.25;
        let rot = (sim.detritus / 30.0).min(0.6) as f32;
        for i in 0..self.hits.len() {
            let h = self.hits[i];
            self.zbuf[i] = h.z;
            let (tx, ty) = (tile(h.x, TX), tile(h.y, TY));
            // Texture on a 2-pixel lattice so grains read as chunky pixels.
            let g = match h.face {
                Face::Top => hash(h.x as i32 / 2, h.y as i32 / 2 + 900),
                Face::Left => hash(h.x as i32 / 2, h.z as i32 / 2 + 300),
                Face::Right => hash(h.y as i32 / 2 + 77, h.z as i32 / 2 + 600),
            };
            let pick = |p: f32, hi: u8, lo: u8| if g > p { hi } else { lo };
            let front = h.x > W - 1.5 || h.y > D - 1.5;
            self.col[i] = match (h.mat, h.face) {
                (Mat::Sky, _) => INK,
                (Mat::Glass, Face::Left) => NIGHT,
                (Mat::Glass, _) => INK,
                (Mat::Rock, Face::Top) => if h.edge { AQUA } else { pick(0.9, AQUA, TEAL) },
                (Mat::Rock, Face::Left) => pick(0.85, TEAL, DEEP),
                (Mat::Rock, Face::Right) => pick(0.9, DEEP, NIGHT),
                // The front glass shows a slice through the ground.
                _ if front && h.z < 5.0 => pick(0.55, TEAL, DEEP),
                _ if front && h.z < 7.0 => SAND,
                (Mat::Sand, Face::Top) if g < rot => SOIL,
                (Mat::Sand, Face::Top) => if h.z > level && g > 0.8 { FOAM } else { SAND },
                (Mat::Sand, Face::Left) => pick(0.75, SAND, SOIL),
                (Mat::Sand, Face::Right) => pick(0.93, SAND, SOIL),
                (Mat::Earth, face) => {
                    let (a, b) = (tx as f32, ty as f32);
                    let patch = noise(a * 0.35 + 3.0, b * 0.35) * 0.75 + hash(tx as i32, ty as i32) * 0.25;
                    let mossy = patch < cover * 1.05;
                    let lip = self.ground[tx][ty] - h.z < 2.5 + g * 2.0;
                    match face {
                        Face::Top if mossy => if h.edge || g > 0.8 { if dry { SAND } else { LEAF } } else { MOSS },
                        Face::Top => if h.edge { SAND } else { pick(0.86, SAND, SOIL) },
                        _ if mossy && lip => MOSS,
                        Face::Left => pick(0.95, SAND, SOIL),
                        Face::Right => if g > 0.95 { SAND } else { pick(0.5, SOIL, NIGHT) },
                    }
                }
            };
        }
    }

    fn paint_plants(&mut self, sim: &Sim, level: f32) {
        let t = self.time;
        // Ferns: arching fronds with paired leaflets.
        let size = (sim.fern as f32 / 14.0).min(1.7).sqrt();
        let wilt = sim.moisture() < 0.25 || sim.moisture() > 0.95;
        for f in 0..self.ferns.len() {
            let (x, y, k) = self.ferns[f];
            let s = k * size;
            if s < 0.2 {
                continue;
            }
            let base = self.h(x, y);
            for n in 0..8 {
                let a = n as f32 * 0.785 + k * 9.0 + (t * 0.9 + x * 0.1 + n as f32).sin() * 0.05;
                let (ca, sa) = (a.cos(), a.sin());
                let len = 19.0 * s * (0.8 + 0.2 * (n % 3) as f32);
                let steps = ((len * 1.6) as i32).max(1);
                let lit = ca + sa < 0.3;
                for i in 0..=steps {
                    let p = i as f32 / steps as f32;
                    let r = len * p * 0.8;
                    let z = base + 1.0 + len * if wilt { 0.5 } else { 1.0 } * (2.1 * p - 1.7 * p * p);
                    let (cx, cy) = (x + ca * r, y + sa * r);
                    self.put(cx, cy, z, if wilt { SAND } else if lit { LEAF } else { MOSS });
                    if i % 2 == 0 && p > 0.15 {
                        for q in 1..=((1.0 - p) * 3.4 * s + 0.6) as i32 {
                            let c = if wilt { SOIL } else if lit && q < 2 { LEAF } else { MOSS };
                            let q = q as f32;
                            self.put(cx - sa * q, cy + ca * q, z - q * 0.3, c);
                            self.put(cx + sa * q, cy - ca * q, z - q * 0.3, c);
                        }
                    }
                }
            }
        }
        // Little mushrooms where there is litter to eat.
        let n = ((sim.litter / 0.8) as usize).min(self.caps.len());
        for i in 0..n {
            let (x, y) = self.caps[i];
            let z = self.h(x, y);
            for s in 1..4 {
                self.put(x, y, z + s as f32, FOAM);
            }
            for d in -2..=2 {
                let d = d as f32 * 0.5;
                self.put(x + d, y - d, z + 4.0, SAND);
                if d.abs() < 0.9 {
                    self.put(x + d, y - d, z + 5.0, FOAM);
                }
            }
        }
        // Waterweed: ribbons that sway and bend along the surface.
        let size = (sim.weed as f32 / 20.0).min(1.6);
        let shown = ((size * 1.6).min(1.0) * self.weeds.len() as f32) as usize;
        for i in 0..shown {
            let (x, y, k) = self.weeds[i];
            let base = self.h(x, y);
            let len = 34.0 * k * size.sqrt().min(1.2);
            for s in 0..len as i32 {
                let p = s as f32;
                let bend = (t * 1.1 + x * 0.05 + p * 0.16).sin() * p * 0.07;
                let z = (base + p).min(level - 0.5);
                let over = (base + p - z) * 0.8;
                let (cx, cy) = (x + bend + over, y - bend * 0.6 + over * 0.4);
                self.put(cx, cy, z, if s % 6 < 4 { MOSS } else { LEAF });
                self.put(cx + 0.5, cy - 0.5, z, MOSS);
                if s % 4 == 1 {
                    let side = if s % 8 == 1 { 0.6 } else { -0.6 };
                    self.put(cx + side, cy - side, z + 0.5, LEAF);
                    self.put(cx + side * 2.0, cy - side * 2.0, z + 1.0, LEAF);
                    self.put(cx + side * 3.0, cy - side * 3.0, z + 1.0, LEAF);
                }
            }
        }
    }

    fn paint_pond_life(&mut self, sim: &Sim, level: f32) {
        // Algae specks: more algae, more specks.
        let n = ((sim.algae * 8.0) as usize).min(self.plankton.len());
        for i in 0..n {
            let [x, y, f] = self.plankton[i];
            let x = (x + self.time * (1.0 + f)) % (W - 2.0) + 1.0;
            let g = self.h(x, y);
            if g < level - 3.0 {
                let z = g + 2.0 + (level - g - 3.0) * (f * 7.0 + self.time * 0.02).fract();
                self.put(x, y, z, if i % 3 == 0 { LEAF } else { MOSS });
                if i % 4 == 0 {
                    self.put(x + 0.5, y - 0.5, z, MOSS);
                }
            }
        }
        for i in 0..self.motes.len() {
            let (p, kind, life) = (self.motes[i].p, self.motes[i].kind, self.motes[i].life);
            match kind {
                MoteKind::Bubble => {
                    self.put(p[0], p[1], p[2], FOAM);
                    if life as i32 % 2 == 0 {
                        self.put(p[0], p[1], p[2] + 1.0, FOAM);
                    }
                }
                MoteKind::Rain => {
                    self.put(p[0], p[1], p[2], AQUA);
                    self.put(p[0], p[1], p[2] + 1.0, AQUA);
                }
                MoteKind::Husk => {
                    for d in 0..4 {
                        let d = d as f32 * 0.5;
                        self.put(p[0] + d, p[1] - d, p[2], FOAM);
                    }
                }
            }
        }
        for k in &sim.krill {
            if k.placed {
                self.paint_krill(k);
            }
        }
    }

    /// Seen from the side: a curved, segmented body with a fringe of legs.
    fn paint_krill(&mut self, k: &Krill) {
        let [x, y, z] = k.pos;
        // Screen-right is (+x, -y); half a unit of each moves one pixel.
        let dir = if k.vel[0] >= k.vel[1] { 0.5 } else { -0.5 };
        let mut dot = |dx: i32, dz: i32, c: u8| {
            let d = dx as f32 * dir;
            self.put(x + d, y - d, z + dz as f32 + 0.4, c);
        };
        let kick = (k.phase * 2.2).sin() > 0.0;
        let (hi, lo) = if k.health < 0.5 { (ROSE, SAND) } else { (CORAL, ROSE) };
        if k.mass < 0.12 {
            dot(0, 0, hi);
            dot(-1, 0, hi);
            dot(-2, if kick { 0 } else { -1 }, lo);
            return;
        }
        let long = k.mass > 0.2;
        let n = if long { 9 } else { 6 };
        for i in 0..n {
            // The back arches, then the tail curls under.
            let from_tail = n - 1 - i;
            let arch = if from_tail == 0 { -2 } else if from_tail <= 2 { -1 } else { 0 };
            dot(-i, arch, hi);
            if i > 0 && from_tail > 0 {
                dot(-i, arch - 1, if i < 4 && long { hi } else { lo });
            }
            // Swimming legs beat in a wave along the belly.
            if i > 1 && from_tail > 1 && (i + (k.phase * 1.6) as i32) % 3 == 0 {
                dot(-i, arch - 2, lo);
                if long {
                    dot(-i + 1, arch - 3, lo);
                }
            }
        }
        // Tail fan, eye and feelers.
        dot(-n, -3, hi);
        dot(-n, if kick { -2 } else { -4 }, lo);
        if long {
            for i in 2..5 {
                dot(-i, 1, hi);
            }
            dot(3, if kick { 2 } else { 1 }, lo);
        }
        dot(0, 0, INK);
        dot(1, 0, lo);
        dot(2, 1, lo);
    }

    fn paint_water_and_light(&mut self, sim: &Sim, level: f32) {
        let t = self.time;
        let bloom = ((sim.algae as f32 - 12.0) / 34.0).clamp(0.0, 1.0);
        let glow = self.glow * 1.75;
        for py in 0..VIEW_H {
            for px in 0..VIEW_W {
                let i = (py * VIEW_W + px) as usize;
                let z = self.zbuf[i];
                if z <= EMPTY {
                    continue;
                }
                let u = px as f32 + 0.5 - OX;
                let v = py as f32 + 0.5 - OY;
                let (x, y) = (v + z + u / 2.0, v + z - u / 2.0);
                let mut c = self.col[i];
                // How far the line of sight runs through water, and where it leaves.
                let up = level - z;
                let side = (W - x).min(D - y).max(0.0);
                let through = up.min(side);
                // Ground pressed against the glass is dry to look at.
                let wet = up > 0.0 && side > 1.5;
                if wet {
                    let (ex, ey, ez) = (x + through, y + through, z + through);
                    let depth = if through < 9.0 { 0 } else if through < 25.0 { 1 } else { 2 };
                    c = WET[depth][c as usize];
                    let blue = matches!(c, NIGHT | DEEP | TEAL | AQUA);
                    if blue && bloom > 0.0 {
                        let n = noise((ex - ey) * 0.045 + t * 0.05, (ex + ey) * 0.03 + ez * 0.07);
                        if n < bloom * 0.95 {
                            // Scum gathers into bright rafts in the thick of it.
                            c = if n < bloom * 0.95 - 0.35 { LEAF } else { MOSS };
                        }
                    }
                    if up <= side {
                        if c == DEEP || c == NIGHT {
                            c = TEAL;
                        }
                        // Long broken glints drifting across the surface.
                        let w = noise(ex * 0.05 + ey * 0.02 + t * 0.12, ey * 0.22 - ex * 0.10 + t * 0.2);
                        let mut glint = w > 0.78;
                        for r in &self.ripples {
                            let d = (ex - r.0).hypot(ey - r.1) - r.2 * 15.0;
                            glint |= d.abs() < 0.9;
                        }
                        let shore = through < 1.2;
                        if (shore && noise(ex * 0.12 + t * 0.4, ey * 0.12) > 0.52) || W - ex < 1.0 || D - ey < 1.0 {
                            c = FOAM;
                        } else if shore {
                            c = AQUA;
                        } else if glint && blue {
                            c = AQUA;
                        }
                    }
                }
                // Lamplight fades towards the bottom; night drains the colour.
                let depth = (H - z.max(0.0)) / H;
                let grain = (hash(px / 2, py / 2) - 0.5) * 0.04;
                if glow < 0.12 + depth * 0.72 + through.max(0.0) * 0.002 + grain {
                    c = DARK[c as usize];
                }
                self.col[i] = c;
            }
        }
    }

    /// Glass, lamp, plinth and condensation: drawn last, over the contents.
    fn paint_fittings(&mut self, sim: &Sim, level: f32) {
        let (col, zbuf) = (&mut self.col, &mut self.zbuf);
        // `None` brightens what is already there.
        let mut over = |x: f32, y: f32, z: f32, c: Option<u8>| {
            let px = (x - y + OX).floor() as i32;
            let py = ((x + y) / 2.0 - z + OY).floor() as i32;
            if px >= 0 && py >= 0 && px < VIEW_W && py < VIEW_H {
                let i = (py * VIEW_W + px) as usize;
                col[i] = c.unwrap_or(BRIGHT[col[i] as usize]);
                zbuf[i] = zbuf[i].max(0.0);
            }
        };
        // Two soft streaks of reflection on each front pane.
        for zi in 0..H as i32 {
            let z = zi as f32;
            for (at, w) in [(0.16, 9), (0.24, 3)] {
                for q in 0..w {
                    let shift = z * 0.35 + q as f32;
                    over(W * at + shift, D, z, None);
                    over(W, D * (1.0 - at) - shift, z, None);
                }
            }
        }
        // Condensation.
        let wet = ((sim.vapour as f32 / 10.0).min(1.0) * self.beads.len() as f32) as usize;
        for d in &self.beads[..wet] {
            let z = H - 2.0 - d.fall * (H - level - 4.0);
            let (x, y) = if d.left_pane { (d.along * W, D) } else { (W, d.along * D) };
            over(x, y, z, Some(AQUA));
            over(x, y, z + 1.0, None);
            if d.size > 0.6 {
                over(x, y, z - 1.0, Some(FOAM));
            }
        }
        // Edges of the glass: dim at the back, bright at the front.
        for i in 0..=W as i32 {
            let f = i as f32;
            over(f, 0.0, H, Some(TEAL));
            over(f, D, H, Some(FOAM));
            over(f, D, H - 1.0, Some(AQUA));
        }
        for i in 0..=D as i32 {
            let f = i as f32;
            over(0.0, f, H, Some(TEAL));
            over(W, f, H, Some(FOAM));
            over(W, f, H - 1.0, Some(AQUA));
        }
        for i in 0..=H as i32 {
            let f = i as f32;
            over(W, D, f, Some(FOAM));
            over(0.0, D, f, Some(AQUA));
            over(W, 0.0, f, Some(AQUA));
        }
        // Plinth.
        for k in 0..9 {
            let z = -(k as f32) - 1.0;
            for i in 0..=W as i32 {
                let c = if k == 0 { SAND } else if hash(i / 9, k / 2) > 0.8 { NIGHT } else { SOIL };
                over(i as f32, D, z, Some(c));
            }
            for i in 0..=D as i32 {
                over(W, i as f32, z, Some(if k == 0 { SAND } else { NIGHT }));
            }
        }
        // Lamp along the back right edge.
        let tube = if self.glow > 0.03 { FOAM } else { DEEP };
        for i in 34..=190 {
            for k in 0..7 {
                let c = match k {
                    0 | 1 => tube,
                    6 => AQUA,
                    _ => if (i / 4) % 5 == 0 { DEEP } else { TEAL },
                };
                over(i as f32, 0.0, H + 5.0 + k as f32, Some(c));
            }
        }
        for x in [44.0, 180.0] {
            for k in 1..5 {
                over(x, 0.0, H + k as f32, Some(TEAL));
                over(x + 1.0, 0.0, H + k as f32, Some(DEEP));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn krill_stay_in_the_water() {
        for seed in 0..4 {
            let mut sim = Sim::new(seed);
            let mut sc = Scene::new(seed);
            for i in 0..4000 {
                if i % 300 == 0 {
                    sc.tap(250.0, 200.0, &mut sim);
                }
                sim.advance(0.002);
                sc.animate(&mut sim, 1.0 / 60.0, 1.0);
                let level = Scene::level(&sim);
                for k in &sim.krill {
                    let [x, y, z] = k.pos;
                    assert!(k.placed && x > 0.0 && y > 0.0 && x < W && y < D);
                    assert!(z < level && z > sc.h(x, y), "z {z}");
                }
            }
        }
    }
}
