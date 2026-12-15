//! Draws the globe, and moves the things in it that only matter to the eye.
//!
//! World axes: x runs down-right on screen, y down-left, z up, all in pixels.
//! The viewer looks along (-1,-1,-1), so one screen pixel is a ray of points
//! that differ by the same amount in x, y and z. Storing z per pixel is
//! therefore enough to recover the full position, and to know how much water
//! a pixel is seen through.

use crate::canvas::*;
use crate::sim::{Bug, BugKind, Krill, Rng, Sim};

/// Globe radius along x and y, and the middle of the globe.
const R: f32 = 106.0;
const C: f32 = 108.0;
const CZ: f32 = 130.0;
/// z is stretched by the square root of this, which is exactly what makes the
/// globe's outline a circle under the 2:1 isometric projection.
const STRETCH: f32 = 1.5;
/// Globe radius on screen.
const RS: f32 = R * std::f32::consts::SQRT_2;

const TILE: f32 = 8.0;
const N: usize = 27;
const SPAN: f32 = TILE * N as f32;

/// Size of the picture: the globe, its lamp cap above and stand below.
pub const VIEW_W: i32 = 318;
pub const VIEW_H: i32 = 338;
const MID_X: f32 = VIEW_W as f32 / 2.0;
const MID_Y: f32 = 160.0;
const OX: f32 = MID_X;
const OY: f32 = MID_Y - (C - CZ);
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
    /// Where the line of sight enters the globe.
    entry: f32,
    /// On the lip of a step.
    edge: bool,
    /// Ground pressed against the near glass.
    cut: bool,
    /// Grain of the surface, and where snow settles first: both 0 to 1.
    grain: f32,
    drift: f32,
}

/// What the glass, cap and stand do to a pixel. Never changes.
#[derive(Clone, Copy)]
enum Trim {
    None,
    Paint(u8),
    Lamp,
    /// Glass that frosts over once winter is this strong.
    Glass { sheen: bool, frosts_at: f32 },
    Rim { c: u8, frosts_at: f32 },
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

/// A bead of condensation on the near glass.
struct Bead {
    around: f32,
    fall: f32,
    size: f32,
}

pub struct Scene {
    ground: [[f32; N]; N],
    mats: [[Mat; N]; N],
    hits: Vec<Hit>,
    trim: Vec<Trim>,
    col: Vec<u8>,
    zbuf: Vec<f32>,
    /// Pixels where the room shows through clear glass.
    clear: Vec<bool>,
    weeds: Vec<(f32, f32, f32)>,
    ferns: Vec<(f32, f32, f32)>,
    caps: Vec<(f32, f32)>,
    plankton: Vec<[f32; 3]>,
    beads: Vec<Bead>,
    motes: Vec<Mote>,
    ripples: Vec<(f32, f32, f32)>,
    pub time: f32,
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
    [NIGHT, DEEP, DEEP, DEEP, TEAL, AQUA, MOSS, MOSS, NIGHT, TEAL, ROSE, CORAL],
];
/// Night shade of each colour. Krill keep their glow.
const DARK: [u8; 12] = [INK, NIGHT, NIGHT, DEEP, TEAL, AQUA, DEEP, MOSS, NIGHT, SOIL, ROSE, CORAL];
/// Reflections on the glass.
const BRIGHT: [u8; 12] = [NIGHT, DEEP, TEAL, AQUA, AQUA, FOAM, LEAF, LEAF, SAND, SAND, CORAL, CORAL];

fn tile(v: f32) -> usize {
    ((v / TILE) as i32).clamp(0, N as i32 - 1) as usize
}
/// Inside the globe, with `m` below 1 leaving a margin from the glass.
fn inside(x: f32, y: f32, z: f32, m: f32) -> bool {
    (x - C).powi(2) + (y - C).powi(2) + (z - CZ).powi(2) / STRETCH < (R * m).powi(2)
}
/// Inside an ellipse with the 2:1 shape of a level circle.
fn disc(dx: f32, dy: f32, r: f32) -> bool {
    dx * dx + 4.0 * dy * dy < r * r
}

impl Scene {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed ^ 0xA5A5);
        let mut ground = [[0.0; N]; N];
        let mut mats = [[Mat::Sand; N]; N];
        let off = rng.f() * 40.0;
        for i in 0..N {
            for j in 0..N {
                let (a, b) = (i as f32, j as f32);
                // Bank at the back left, pond at the front right.
                let s = (0.60 * a + 0.40 * b) / N as f32 + 0.16 * (noise(a * 0.22 + off, b * 0.22) - 0.5);
                let bump = noise(a * 0.4 + off, b * 0.4 + 9.0);
                let h = if s < 0.43 {
                    118.0 + (0.43 - s) * 62.0 + bump * 5.0
                } else if s < 0.58 {
                    118.0 - (s - 0.43) / 0.15 * 56.0
                } else {
                    58.0 + bump * 8.0
                };
                ground[i][j] = (h / 4.0f32).round() * 4.0;
                if s < 0.46 {
                    mats[i][j] = Mat::Earth;
                }
            }
        }
        // A few stones, some breaking the surface.
        let stones = [(15.5, 6.0, 2.4, 126.0), (18.0, 4.8, 1.6, 112.0), (8.0, 19.0, 2.0, 132.0), (19.5, 16.0, 1.8, 78.0), (12.5, 20.5, 1.5, 96.0f32)];
        for (cx, cy, r, top) in stones {
            for i in 0..N {
                for j in 0..N {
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
            trim: vec![],
            col: vec![INK; size],
            zbuf: vec![EMPTY; size],
            clear: vec![false; size],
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
            let (x, y) = (rng.range(0.0, SPAN), rng.range(0.0, SPAN));
            let (h, m) = (s.h(x, y), s.mat(x, y));
            if !inside(x, y, h, 0.93) {
                continue;
            }
            if m == Mat::Sand && h < 72.0 && s.weeds.len() < 44 && noise(x * 0.04, y * 0.04) > 0.40 {
                s.weeds.push((x, y, rng.range(0.55, 1.0)));
            }
            if m == Mat::Earth && s.ferns.len() < 15 && s.ferns.iter().all(|f| (f.0 - x).hypot(f.1 - y) > 16.0) && inside(x, y, h + 16.0, 0.90) {
                s.ferns.push((x, y, rng.range(0.6, 1.0)));
            } else if m == Mat::Earth && s.caps.len() < 12 {
                s.caps.push((x, y));
            }
        }
        for _ in 0..420 {
            s.plankton.push([rng.range(2.0, SPAN - 2.0), rng.range(2.0, SPAN - 2.0), rng.f()]);
        }
        for _ in 0..90 {
            s.beads.push(Bead { around: rng.f(), fall: rng.f(), size: rng.f() });
        }
        s.rng = rng;
        s
    }

    fn h(&self, x: f32, y: f32) -> f32 {
        self.ground[tile(x)][tile(y)]
    }
    fn mat(&self, x: f32, y: f32) -> Mat {
        self.mats[tile(x)][tile(y)]
    }
    /// Height of the pond surface.
    fn level(sim: &Sim) -> f32 {
        92.0 + 0.2 * sim.pond as f32
    }
    /// 0 in lamplight, 1 in full dark.
    pub fn darkness(&self) -> f32 {
        (1.0 - self.glow * 2.2).clamp(0.0, 1.0)
    }

    /// The ground never moves, so find what each pixel looks at just once.
    fn trace(&mut self) {
        let mut hits = Vec::with_capacity(self.col.len());
        for py in 0..VIEW_H {
            for px in 0..VIEW_W {
                let mut h = self.look(px as f32 + 0.5 - OX, py as f32 + 0.5 - OY);
                // Texture on a 2-pixel lattice so grains read as chunky pixels.
                h.grain = match h.face {
                    Face::Top => hash(h.x as i32 / 2, h.y as i32 / 2 + 900),
                    Face::Left => hash(h.x as i32 / 2, h.z as i32 / 2 + 300),
                    Face::Right => hash(h.y as i32 / 2 + 77, h.z as i32 / 2 + 600),
                };
                h.drift = noise(h.x * 0.07, h.y * 0.07 + 5.0) * 0.7 + h.grain * 0.3;
                hits.push(h);
                self.trim.push(trim(px as f32 + 0.5 - MID_X, py as f32 + 0.5 - MID_Y));
            }
        }
        self.hits = hits;
    }

    fn look(&self, u: f32, v: f32) -> Hit {
        let at = |z: f32| (v + z + u / 2.0, v + z - u / 2.0);
        let sky = Hit { mat: Mat::Sky, face: Face::Top, x: 0.0, y: 0.0, z: EMPTY, entry: EMPTY, edge: false, cut: false, grain: 0.0, drift: 0.0 };
        // Where the line of sight enters and leaves the globe.
        let (p, q) = (v + u / 2.0 - C, v - u / 2.0 - C);
        let a = 2.0 + 1.0 / STRETCH;
        let b = 2.0 * (p + q - CZ / STRETCH);
        let c = p * p + q * q + CZ * CZ / STRETCH - R * R;
        let d = b * b - 4.0 * a * c;
        if d <= 0.0 {
            return sky;
        }
        let entry = (-b + d.sqrt()) / (2.0 * a);
        let exit = (-b - d.sqrt()) / (2.0 * a);
        let side = if u < 0.0 { Face::Left } else { Face::Right };

        let (x, y) = at(entry);
        if entry <= self.h(x, y) {
            return Hit { mat: self.mat(x, y), face: side, x, y, z: entry, entry, edge: false, cut: true, grain: 0.0, drift: 0.0 };
        }
        let mut z = entry - 0.5;
        while z > exit {
            let (x, y) = at(z);
            let g = self.h(x, y);
            if z <= g {
                // Compare with the point just before to learn which face we crossed.
                let face = if z + 0.5 > g {
                    Face::Top
                } else if tile(at(z + 0.5).0) != tile(x) {
                    Face::Right
                } else {
                    Face::Left
                };
                let edge = face == Face::Top
                    && ((x % TILE > TILE - 1.1 && self.h(x + TILE, y) < g) || (y % TILE > TILE - 1.1 && self.h(x, y + TILE) < g));
                // Land exactly on flat ground, so shallow water does not speckle.
                let (mat, z) = (self.mat(x, y), if face == Face::Top { g } else { z });
                return Hit { mat, face, x, y, z, entry, edge, cut: false, grain: 0.0, drift: 0.0 };
            }
            z -= 0.5;
        }
        let (x, y) = at(exit);
        Hit { mat: Mat::Glass, face: side, x, y, z: exit, entry, edge: false, cut: false, grain: 0.0, drift: 0.0 }
    }

    #[inline]
    fn put(&mut self, x: f32, y: f32, z: f32, c: u8) {
        let px = (x - y + OX).floor() as i32;
        let py = ((x + y) / 2.0 - z + OY).floor() as i32;
        if px < 0 || py < 0 || px >= VIEW_W || py >= VIEW_H {
            return;
        }
        let i = (py * VIEW_W + px) as usize;
        if self.zbuf[i] > EMPTY && z + 1.2 >= self.zbuf[i] {
            self.zbuf[i] = z;
            self.col[i] = c;
        }
    }

    /// Tap the glass: ripples, and whatever is near takes fright.
    /// Takes picture pixels; false if the tap missed the globe.
    pub fn tap(&mut self, px: f32, py: f32, sim: &mut Sim) -> bool {
        if px < 0.0 || py < 0.0 || px >= VIEW_W as f32 || py >= VIEW_H as f32 {
            return false;
        }
        let hit = self.hits[(py as i32 * VIEW_W + px as i32) as usize];
        if hit.mat == Mat::Sky {
            return false;
        }
        let level = Self::level(sim);
        let (u, v) = (px - OX, py - OY);
        let z = if hit.z < level { level.min(hit.entry) } else { hit.z };
        let (x, y) = (v + z + u / 2.0, v + z - u / 2.0);
        if hit.z < level && !hit.cut {
            self.ripples.push((x, y, 0.0));
        }
        let scare = |pos: &[f32; 3], vel: &mut [f32; 3]| {
            let d = [pos[0] - x, pos[1] - y, (pos[2] - z) * 0.5];
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1.0);
            if l < 70.0 {
                for (v, d) in vel.iter_mut().zip(d) {
                    *v += d / l * (70.0 - l) * 1.1;
                }
            }
        };
        sim.krill.iter_mut().for_each(|k| scare(&k.pos, &mut k.vel));
        sim.bugs.iter_mut().for_each(|b| scare(&b.pos, &mut b.vel));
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
        // Cold makes insects sluggish.
        let vigour = ((sim.temp as f32 - 6.0) / 14.0).clamp(0.15, 1.2);
        for b in &mut sim.bugs {
            self.roam(b, level, vigour, dt, &mut rng);
        }

        // Bubbles from the air stone, and mist falling over the bank.
        if rng.f() < sim.ctl.pump as f32 * dt * 26.0 {
            let (x, y) = (164.0 + rng.range(-3.0, 3.0), 84.0 + rng.range(-3.0, 3.0));
            let p = [x, y, self.h(x, y) + 2.0];
            self.motes.push(Mote { p, v: [0.0, 0.0, 22.0], life: 9.0, kind: MoteKind::Bubble });
        }
        if rng.f() < sim.ctl.mist as f32 * dt * 90.0 {
            let (x, y) = (rng.range(0.0, SPAN), rng.range(0.0, SPAN));
            let room = (R * 0.9).powi(2) - (x - C).powi(2) - (y - C).powi(2);
            if self.mat(x, y) == Mat::Earth && room > 0.0 {
                let top = (CZ + (room * STRETCH).sqrt()).min(225.0);
                self.motes.push(Mote { p: [x, y, top], v: [0.0, 0.0, -38.0], life: 4.0, kind: MoteKind::Rain });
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
                *d = Bead { around: rng.f(), fall: 0.0, size: rng.f() };
            }
        }
        self.rng = rng;
    }

    fn swim(&self, k: &mut Krill, level: f32, gasping: bool, dt: f32, rng: &mut Rng) {
        let free = |p: [f32; 3]| inside(p[0], p[1], p[2], 0.93) && self.h(p[0], p[1]) < p[2] - 2.0;
        if !k.placed {
            for _ in 0..300 {
                let (x, y) = (rng.range(0.0, SPAN), rng.range(0.0, SPAN));
                let p = [x, y, rng.range(60.0, level - 4.0)];
                if free(p) {
                    k.pos = p;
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

    fn roam(&self, b: &mut Bug, level: f32, vigour: f32, dt: f32, rng: &mut Rng) {
        let flies = b.kind == BugKind::Firefly;
        let free = |p: [f32; 3]| {
            let g = self.h(p[0], p[1]);
            if flies {
                p[2] > g.max(level) + 3.0 && p[2] < 190.0 && inside(p[0], p[1], p[2], 0.88)
            } else {
                g > level + 1.0 && self.mat(p[0], p[1]) != Mat::Rock && inside(p[0], p[1], g + 4.0, 0.93)
            }
        };
        if !b.placed {
            for _ in 0..300 {
                let (x, y) = (rng.range(0.0, SPAN), rng.range(0.0, SPAN));
                let g = self.h(x, y);
                let p = [x, y, if flies { g + rng.range(5.0, 30.0) } else { g }];
                if self.mat(x, y) == Mat::Earth && free(p) {
                    b.pos = p;
                    b.placed = true;
                    break;
                }
            }
            return;
        }
        b.phase += dt * vigour;
        let own = b.lifespan as f32;
        let a = (noise(own * 7.0, b.phase * if flies { 0.35 } else { 0.22 }) * 3.0 + own) * std::f32::consts::TAU;
        // Beetles walk a little, then stop to chew.
        let pace = vigour * if flies { 11.0 } else if noise(own, b.phase * 0.4) > 0.45 { 5.0 } else { 0.0 };
        let mut want = [a.cos() * pace, a.sin() * pace, 0.0];
        if flies {
            let home = self.h(b.pos[0], b.pos[1]).max(level) + 8.0 + noise(own * 3.0, b.phase * 0.25) * 34.0;
            want[2] = (home - b.pos[2]) * 0.8 + (b.phase * 3.0).sin() * 4.0;
            // Stay mostly over the bank.
            if self.mat(b.pos[0], b.pos[1]) != Mat::Earth {
                want[0] -= 5.0;
                want[1] -= 3.0;
            }
        }
        for i in 0..3 {
            b.vel[i] += (want[i] - b.vel[i]) * (dt * 2.5).min(1.0);
        }
        for i in 0..if flies { 3 } else { 2 } {
            let mut p = b.pos;
            p[i] += b.vel[i] * dt;
            if free(p) {
                b.pos = p;
            } else {
                b.vel[i] *= -0.8;
                b.phase += 0.15;
            }
        }
        if !flies {
            let g = self.h(b.pos[0], b.pos[1]);
            b.pos[2] += (g - b.pos[2]) * (dt * 8.0).min(1.0);
        } else if b.pos[2] < level + 3.0 {
            b.pos[2] += dt * 20.0; // the pond has risen beneath it
        }
    }

    pub fn paint(&mut self, sim: &Sim) {
        let level = Self::level(sim);
        let seasons = sim.seasons().map(|s| s as f32);
        self.paint_ground(sim, level, seasons);
        self.paint_plants(sim, level, seasons);
        self.paint_pond_life(sim, level);
        self.paint_bugs(sim, false);
        self.paint_water_and_light(sim, level);
        self.paint_bugs(sim, true);
        self.paint_glass(sim, level, seasons[3]);
    }

    /// Copy the picture to the canvas at any zoom. `cam` is the picture point
    /// that lands on (`cx`, `cy`); nothing is drawn right of `right`.
    pub fn show(&self, cv: &mut Canvas, right: i32, (cx, cy): (f32, f32), cam: (f32, f32), zoom: f32) {
        for y in 0..cv.h {
            let py = ((y as f32 + 0.5 - cy) / zoom + cam.1).floor() as i32;
            if py < 0 || py >= VIEW_H {
                continue;
            }
            for x in 0..right.min(cv.w) {
                let px = ((x as f32 + 0.5 - cx) / zoom + cam.0).floor() as i32;
                if px < 0 || px >= VIEW_W {
                    continue;
                }
                let i = (py * VIEW_W + px) as usize;
                if self.zbuf[i] <= EMPTY {
                    continue;
                }
                let at = (y * cv.w + x) as usize;
                // Clear glass lets the room behind show, or tints it if it is plain.
                if !self.clear[i] || cv.px[at] == INK {
                    cv.px[at] = self.col[i];
                } else {
                    cv.px[at] = BRIGHT[cv.px[at] as usize];
                }
            }
        }
    }

    fn mossy(&self, tx: usize, ty: usize, cover: f32) -> bool {
        let patch = noise(tx as f32 * 0.35 + 3.0, ty as f32 * 0.35) * 0.75 + hash(tx as i32, ty as i32) * 0.25;
        self.mats[tx][ty] == Mat::Earth && patch < cover * 1.05
    }

    fn paint_ground(&mut self, sim: &Sim, level: f32, [spring, summer, autumn, winter]: [f32; 4]) {
        let cover = (sim.moss / 20.0).min(1.0) as f32;
        let dry = sim.moisture() < 0.25;
        let rot = (sim.detritus / 30.0).min(0.6) as f32;
        let mut moss = [[false; N]; N];
        for (tx, row) in moss.iter_mut().enumerate() {
            for (ty, m) in row.iter_mut().enumerate() {
                *m = self.mossy(tx, ty, cover);
            }
        }
        for i in 0..self.hits.len() {
            let h = self.hits[i];
            self.zbuf[i] = h.z;
            self.clear[i] = h.mat == Mat::Glass && h.z > level;
            let (tx, ty) = (tile(h.x), tile(h.y));
            let g = h.grain;
            let pick = |p: f32, hi: u8, lo: u8| if g > p { hi } else { lo };
            // Snow settles on everything flat above the water.
            let snow = h.face == Face::Top && h.z > level + 1.0 && h.drift < winter * 0.62 - 0.08;
            self.col[i] = match (h.mat, h.face) {
                (Mat::Sky, _) => INK,
                (Mat::Glass, _) => NIGHT,
                // The near glass shows a slice through the ground.
                _ if h.cut && h.z < 34.0 => pick(0.55, TEAL, DEEP),
                _ if h.cut && h.z < 37.0 => SAND,
                (Mat::Rock, _) if h.cut => pick(0.85, TEAL, DEEP),
                _ if h.cut && self.ground[tx][ty] - h.z < 5.0 && h.mat == Mat::Sand => pick(0.2, SAND, SOIL),
                (_, Face::Left) if h.cut => pick(0.93, SAND, SOIL),
                _ if h.cut => if g > 0.95 { SAND } else { pick(0.35, SOIL, NIGHT) },
                _ if snow => FOAM,
                (Mat::Rock, Face::Top) => if h.edge { AQUA } else { pick(0.9, AQUA, TEAL) },
                (Mat::Rock, Face::Left) => pick(0.85, TEAL, DEEP),
                (Mat::Rock, Face::Right) => pick(0.9, DEEP, NIGHT),
                (Mat::Sand, Face::Top) if g < rot => SOIL,
                (Mat::Sand, Face::Top) => SAND,
                (Mat::Sand, Face::Left) => pick(0.75, SAND, SOIL),
                (Mat::Sand, Face::Right) => pick(0.93, SAND, SOIL),
                (Mat::Earth, face) => {
                    let mossy = moss[tx][ty];
                    let turned = hash(tx as i32 + 50, ty as i32) < autumn * 0.6;
                    let lip = self.ground[tx][ty] - h.z < 2.5 + g * 2.0;
                    match face {
                        Face::Top if mossy => if h.edge || g > 0.8 { if dry || turned { SAND } else { LEAF } } else { MOSS },
                        // Fallen leaves gather on bare soil in autumn.
                        Face::Top if g < autumn * 0.16 => ROSE,
                        Face::Top => if h.edge { SAND } else { pick(0.86, SAND, SOIL) },
                        _ if mossy && lip => MOSS,
                        Face::Left => pick(0.95, SAND, SOIL),
                        Face::Right => if g > 0.95 { SAND } else { pick(0.5, SOIL, NIGHT) },
                    }
                }
            };
        }
        // Small flowers open on the moss in spring, and a few last into summer.
        let odds = spring * 0.42 + summer * 0.16;
        for tx in 0..N {
            for ty in 0..N {
                let luck = hash(tx as i32 * 7 + 1, ty as i32 * 3 + 5);
                if luck > odds || !moss[tx][ty] {
                    continue;
                }
                let (x, y) = ((tx as f32 + 0.5) * TILE, (ty as f32 + 0.5) * TILE);
                let z = self.ground[tx][ty] + 3.0;
                let petal = if luck < odds * 0.4 { CORAL } else { FOAM };
                self.put(x, y, z - 1.0, LEAF);
                self.put(x, y, z - 2.0, LEAF);
                for (dx, dz) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                    self.put(x + dx * 0.5, y - dx * 0.5, z + dz, petal);
                }
                self.put(x, y, z, SAND);
            }
        }
    }

    fn paint_plants(&mut self, sim: &Sim, level: f32, [_, _, autumn, winter]: [f32; 4]) {
        let t = self.time;
        // Ferns: arching fronds with paired leaflets.
        let size = (sim.fern as f32 / 9.0).min(1.7).sqrt();
        let wilt = sim.moisture() < 0.25 || sim.moisture() > 0.95;
        for f in 0..self.ferns.len() {
            let (x, y, k) = self.ferns[f];
            let s = k * size;
            if s < 0.2 {
                continue;
            }
            let base = self.h(x, y);
            // Each fern turns colour in its own week of autumn.
            let turned = hash(f as i32, 77) < autumn * 1.1;
            let (light, shade) = if wilt { (SAND, SOIL) } else if turned { (SAND, ROSE) } else { (LEAF, MOSS) };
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
                    let frost = lit && p > 1.1 - winter * 0.8;
                    self.put(cx, cy, z, if frost { FOAM } else if lit { light } else { shade });
                    if i % 2 == 0 && p > 0.15 {
                        for q in 1..=((1.0 - p) * 3.4 * s + 0.6) as i32 {
                            let c = if lit && q < 2 { light } else { shade };
                            let q = q as f32;
                            self.put(cx - sa * q, cy + ca * q, z - q * 0.3, c);
                            self.put(cx + sa * q, cy - ca * q, z - q * 0.3, c);
                        }
                    }
                }
            }
        }
        // Little mushrooms where there is litter to eat.
        let n = ((sim.litter / 0.5) as usize).min(self.caps.len());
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
            let len = 42.0 * k * size.sqrt().min(1.2);
            for s in 0..len as i32 {
                let p = s as f32;
                let bend = (t * 1.1 + x * 0.05 + p * 0.16).sin() * p * 0.06;
                let z = (base + p).min(level - 0.5);
                let over = (base + p - z) * 0.8;
                let (cx, cy) = (x + bend + over, y - bend * 0.6 + over * 0.4);
                if !inside(cx, cy, z, 0.98) {
                    break;
                }
                self.put(cx, cy, z, if s % 6 < 4 { MOSS } else { LEAF });
                self.put(cx + 0.5, cy - 0.5, z, MOSS);
                if s % 4 == 1 {
                    let side = if s % 8 == 1 { 0.6 } else { -0.6 };
                    for q in 1..4 {
                        let q = q as f32;
                        self.put(cx + side * q, cy - side * q, z + (q * 0.5).min(1.0), LEAF);
                    }
                }
            }
        }
    }

    fn paint_pond_life(&mut self, sim: &Sim, level: f32) {
        // Algae specks: more algae, more specks.
        let n = ((sim.algae * 8.0) as usize).min(self.plankton.len());
        for i in 0..n {
            let [x, y, f] = self.plankton[i];
            let x = (x + self.time * (1.0 + f)) % (SPAN - 2.0) + 1.0;
            let g = self.h(x, y);
            if g < level - 3.0 {
                let z = g + 2.0 + (level - g - 3.0) * (f * 7.0 + self.time * 0.02).fract();
                if inside(x, y, z, 0.97) {
                    self.put(x, y, z, if i % 3 == 0 { LEAF } else { MOSS });
                    if i % 4 == 0 {
                        self.put(x + 0.5, y - 0.5, z, MOSS);
                    }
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

    /// Bodies are painted before the lighting, firefly lanterns after it.
    fn paint_bugs(&mut self, sim: &Sim, lanterns: bool) {
        let dark = self.darkness() > 0.35;
        let time = self.time;
        for b in sim.bugs.iter().filter(|b| b.placed) {
            let [x, y, z] = b.pos;
            let dir = if b.vel[0] >= b.vel[1] { 0.5 } else { -0.5 };
            let mut dot = |dx: i32, dz: i32, c: u8| {
                let d = dx as f32 * dir;
                self.put(x + d, y - d, z + dz as f32 + 0.6, c);
            };
            match (b.kind, lanterns) {
                (BugKind::Beetle, false) => {
                    let step = (b.phase * 9.0) as i32 % 2;
                    let long = if b.mass > 0.16 { 4 } else { 2 };
                    for i in 0..long {
                        dot(-i, 1, INK);
                        dot(-i, 2, if i == 1 { FOAM } else { AQUA });
                        if i > 0 && i < long - 1 {
                            dot(-i, 3, AQUA);
                        }
                        if i % 2 == step {
                            dot(-i, 0, INK);
                        }
                    }
                    dot(1, 1, INK);
                    dot(2, 2, INK);
                }
                (BugKind::Firefly, false) => {
                    let up = (time * 14.0 + b.phase).sin() > 0.0;
                    dot(0, 0, INK);
                    dot(-1, 0, INK);
                    dot(1, 0, SAND);
                    for i in 0..if b.mass > 0.16 { 3 } else { 2 } {
                        dot(-i, if up { 1 + i } else { 1 }, FOAM);
                    }
                }
                (BugKind::Firefly, true) if dark && (b.phase * 1.7 + b.lifespan as f32).sin() > -0.35 => {
                    let bright = (b.phase * 1.7 + b.lifespan as f32).sin() > 0.2;
                    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        dot(dx, dz, LEAF);
                        if bright {
                            dot(dx * 2, dz * 2, MOSS);
                            dot(dx + dz, dz - dx, MOSS);
                        }
                    }
                    dot(0, 0, FOAM);
                }
                _ => (),
            }
        }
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
                let mut c = self.col[i];
                // How far the line of sight runs through water, and where it leaves.
                let up = level - z;
                let side = self.hits[i].entry - z;
                let through = up.min(side);
                // Ground pressed against the glass is dry to look at.
                let wet = up > 0.0 && side > 1.5;
                if wet {
                    let ez = z + through;
                    let (ex, ey) = (v + ez + u / 2.0, v + ez - u / 2.0);
                    let depth = if through < 9.0 { 0 } else if through < 30.0 { 1 } else { 2 };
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
                        // The waterline shows brightly where it meets the near glass.
                        if side - up < 1.6 || (shore && noise(ex * 0.12 + t * 0.4, ey * 0.12) > 0.52) {
                            c = FOAM;
                        } else if shore || (glint && blue) {
                            c = AQUA;
                        }
                    }
                }
                // Lamplight fades towards the bottom; night drains the colour.
                let depth = ((150.0 - z) / 100.0).clamp(0.0, 1.0);
                let grain = (hash(px / 2, py / 2) - 0.5) * 0.04;
                if glow < 0.12 + depth * 0.72 + through.max(0.0) * 0.002 + grain {
                    c = DARK[c as usize];
                }
                self.col[i] = c;
            }
        }
    }

    /// Rim, reflections, condensation, lamp cap and stand: drawn last.
    fn paint_glass(&mut self, sim: &Sim, level: f32, winter: f32) {
        // Condensation, which turns to frost flecks in winter.
        let wet = ((sim.vapour as f32 / 10.0).min(1.0) * self.beads.len() as f32) as usize;
        for i in 0..wet {
            let d = &self.beads[i];
            let z = 222.0 - d.fall * (218.0 - level);
            let r = R * (1.0 - (z - CZ).powi(2) / (R * R * STRETCH)).max(0.0).sqrt();
            let a = (d.around * 1.1 - 0.3) * std::f32::consts::PI;
            let (x, y) = (C + r * a.cos(), C + r * a.sin());
            let px = (x - y + OX) as i32;
            let py = ((x + y) / 2.0 - z + OY) as i32;
            if px < 1 || py < 1 || px >= VIEW_W - 1 || py >= VIEW_H - 1 {
                continue;
            }
            let at = (py * VIEW_W + px) as usize;
            let big = d.size > 0.6;
            for (o, c) in [(0, if winter > 0.5 { FOAM } else { AQUA }), (VIEW_W as usize, if big { FOAM } else { DEEP })] {
                if self.zbuf[at + o] > EMPTY && (o == 0 || big) {
                    self.col[at + o] = c;
                    self.clear[at + o] = false;
                }
            }
        }

        let lamp = if self.glow > 0.03 { FOAM } else { DEEP };
        for i in 0..self.trim.len() {
            let c = match self.trim[i] {
                Trim::None => continue,
                Trim::Paint(c) => c,
                Trim::Lamp => lamp,
                Trim::Glass { frosts_at, .. } | Trim::Rim { frosts_at, .. } if winter > frosts_at => FOAM,
                Trim::Glass { sheen: true, .. } => BRIGHT[self.col[i] as usize],
                Trim::Glass { .. } => continue,
                Trim::Rim { c, .. } => c,
            };
            self.col[i] = c;
            self.clear[i] = false;
            self.zbuf[i] = self.zbuf[i].max(0.0);
        }
    }
}

/// Work out the trim at an offset from the middle of the globe.
fn trim(dx: f32, dy: f32) -> Trim {
    // Cap, with the lamp glowing under its rim.
    if (0..10).any(|k| disc(dx, dy + 124.0 + k as f32, 40.0)) {
        return if disc(dx, dy + 134.0, 10.0) {
            Trim::Paint(DEEP)
        } else if disc(dx, dy + 133.0, 40.0) {
            Trim::Paint(if disc(dx, dy + 133.0, 37.0) { TEAL } else { AQUA })
        } else if !disc(dx, dy + 126.0, 40.0) {
            Trim::Lamp
        } else {
            Trim::Paint(if dx > 12.0 { NIGHT } else { DEEP })
        };
    }
    let r = dx.hypot(dy) / RS;
    if r < 1.0 {
        // Angle clockwise from the right, in turns.
        let a = (dy.atan2(dx) / std::f32::consts::TAU).rem_euclid(1.0);
        let thick = 0.076 * noise(a * 90.0, 2.0) * noise(a * 14.0, 6.0);
        let frosts_at = ((0.992 - r) / thick.max(0.001)).max(0.3);
        if r > 0.987 {
            return Trim::Rim { c: if (0.5..0.75).contains(&a) { FOAM } else { AQUA }, frosts_at };
        }
        let band = |from: f32, to: f32, low: f32, high: f32| (from..to).contains(&a) && (low..high).contains(&r);
        let sheen = r > 0.972
            || band(0.55, 0.685, 0.865, 0.915)
            || band(0.70, 0.72, 0.865, 0.915)
            || band(0.57, 0.64, 0.80, 0.825)
            || band(0.04, 0.17, 0.92, 0.945);
        return if sheen || frosts_at < 1.0 { Trim::Glass { sheen, frosts_at } } else { Trim::None };
    }
    // Stand: a turned wooden ring.
    if disc(dx, dy - 128.0, 70.0) {
        Trim::Paint(if disc(dx, dy - 128.0, 66.0) { SOIL } else { SAND })
    } else if (0..10).any(|k| disc(dx, dy - 128.0 - k as f32, 70.0)) {
        Trim::Paint(if hash((dx / 7.0).floor() as i32, 3) > 0.8 || dx > 34.0 { NIGHT } else { SOIL })
    } else {
        Trim::None
    }
}

/// Weather in the room behind the globe: petals, leaves or snow.
pub fn paint_weather(cv: &mut Canvas, right: i32, time: f32, [spring, _, autumn, winter]: [f64; 4]) {
    let kinds = [(spring, 16, ROSE, 9.0, 12.0), (autumn, 22, SAND, 14.0, 16.0), (winter, 90, AQUA, 11.0, 5.0)];
    for (k, (share, most, c, fall, sway)) in kinds.into_iter().enumerate() {
        for i in 0..(most as f64 * share) as i32 {
            let (a, b) = (hash(i, 40 + k as i32), hash(i, 80 + k as i32));
            let v = fall * (0.6 + 0.8 * b);
            let y = (b * 7919.0 + time * v) % (cv.h + 8) as f32 - 4.0;
            let x = a * right as f32 + (time * (0.4 + b * 0.5) + a * 40.0).sin() * sway;
            let (x, y) = (x as i32, y as i32);
            if x >= right - 2 {
                continue;
            }
            let c = if c == AQUA && i % 3 == 0 { FOAM } else { c };
            cv.set(x, y, c);
            if k == 1 || i % 4 == 0 {
                let tilt = (time * 2.0 + a * 9.0).sin() > 0.0;
                cv.set(x + 1, if tilt && k != 2 { y - 1 } else { y }, c);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creatures_stay_where_they_belong() {
        for seed in 0..5 {
            let mut sim = Sim::new(seed);
            let mut sc = Scene::new(seed);
            let mut seen = 0;
            for i in 0..6000 {
                if i % 300 == 0 {
                    assert!(sc.tap(MID_X + 20.0, MID_Y + 60.0, &mut sim));
                    assert!(sc.tap(MID_X - 60.0, MID_Y - 10.0, &mut sim));
                }
                sim.advance(0.002);
                sc.animate(&mut sim, 1.0 / 60.0, 1.0);
                let level = Scene::level(&sim);
                for k in &sim.krill {
                    let [x, y, z] = k.pos;
                    assert!(k.placed && inside(x, y, z, 1.0));
                    assert!(z < level && z > sc.h(x, y), "z {z}");
                }
                for b in &sim.bugs {
                    let [x, y, z] = b.pos;
                    assert!(b.placed && inside(x, y, z, 1.0), "{:?} {x} {y} {z}", b.kind);
                    seen += 1;
                }
            }
            assert!(seen > 0);
        }
    }

    #[test]
    fn the_globe_is_round() {
        let s = Scene::new(1);
        let width = |y: f32| (0..VIEW_W).filter(|&x| s.hits[((MID_Y + y) as i32 * VIEW_W + x) as usize].mat != Mat::Sky).count() as f32;
        for y in [-120.0, -60.0, 0.0, 60.0, 120.0f32] {
            let want = 2.0 * (RS * RS - y * y).sqrt();
            assert!((width(y) - want).abs() < 4.0, "{y}: {} {want}", width(y));
        }
    }
}
