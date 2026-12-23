//! The shape of the land inside the globe, and where things are rooted.
//!
//! Two spaces meet here. The ecosystem's creatures keep their old positions:
//! x and y level, z up, with z stretched. Drawing uses globe radii with y up.
//! [`to_globe`] goes from the first to the second.

use crate::shop::{Item, Trinket, MAX_TRINKETS};
use crate::nest::Nest;
use crate::sim::Rng;
use crate::species::{self, TREE};
use macroquad::math::{vec2, vec3, Vec2, Vec3};
use std::f32::consts::TAU;

/// Globe radius and middle, in creature space.
pub const R: f32 = 106.0;
pub const C: f32 = 108.0;
pub const CZ: f32 = 130.0;
/// Height of one globe radius in creature space: R times the root of 1.5.
pub const RZ: f32 = R * 1.224_744_9;
pub const SPAN: f32 = 216.0;
/// The ground stops just short of the glass.
pub const GLASS: f32 = 0.988;

pub fn to_globe(p: [f32; 3]) -> Vec3 {
    vec3((p[0] - C) / R, (p[2] - CZ) / RZ, (p[1] - C) / R)
}

fn hash(a: i32, b: i32) -> f32 {
    let mut n = (a.wrapping_mul(374_761_393) ^ b.wrapping_mul(668_265_263)) as u32;
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xFFFF) as f32 / 65536.0
}
pub fn noise(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let (u, v) = (x - i, y - j);
    let (u, v) = (u * u * (3.0 - 2.0 * u), v * v * (3.0 - 2.0 * v));
    let (i, j) = (i as i32, j as i32);
    let a = hash(i, j) * (1.0 - u) + hash(i + 1, j) * u;
    let b = hash(i, j + 1) * (1.0 - u) + hash(i + 1, j + 1) * u;
    a * (1.0 - v) + b * v
}
pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The player's changes to the ground are kept on a square grid over the globe.
const GRID: usize = 41;
/// How high and low the ground may go, in globe radii.
const HIGH: f32 = 0.32;
const LOW: f32 = -0.70;
/// Ground at these heights is just right for bulrushes.
const REEDY: std::ops::Range<f32> = -0.31..-0.20;

/// Everything the player has done to the landscape, apart from decorations.
#[derive(Clone, Default, PartialEq)]
pub struct Shape {
    /// How far each grid point is raised. Empty until first used.
    lift: Vec<f32>,
    /// One bit for each stone that has been taken away.
    pub gone: u32,
    /// Places where a plant was dug up.
    pub cleared: Vec<Vec2>,
}
impl Shape {
    pub fn to_text(&self) -> String {
        let mut s = String::new();
        if !self.lift.is_empty() {
            s += "ground ";
            for v in &self.lift {
                s += &format!("{:02x}", ((v * 100.0).round() + 128.0).clamp(0.0, 255.0) as u8);
            }
            s += "\n";
        }
        if self.gone != 0 {
            s += &format!("gone {}\n", self.gone);
        }
        for q in &self.cleared {
            s += &format!("dug {} {}\n", q.x, q.y);
        }
        s
    }
    pub fn read_ground(&mut self, hex: &str) -> Option<()> {
        if hex.len() != GRID * GRID * 2 || !hex.is_ascii() {
            return None;
        }
        let read = |i: usize| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok().map(|v| (v as f32 - 128.0) / 100.0);
        self.lift = (0..GRID * GRID).map(read).collect::<Option<_>>()?;
        Some(())
    }
    /// Remember a plant that was dug up, forgetting the oldest if there are many.
    pub fn dig(&mut self, q: Vec2) {
        self.cleared.push(q);
        if self.cleared.len() > 300 {
            self.cleared.remove(0);
        }
    }
    /// How far the ground is raised at a spot: a smooth blend of nine points.
    fn at(&self, q: Vec2) -> f32 {
        if self.lift.is_empty() {
            return 0.0;
        }
        let p = (q.clamp(Vec2::splat(-1.0), Vec2::ONE) + 1.0) * 0.5 * (GRID - 1) as f32;
        let near = p.round();
        let f = p - near;
        let w = |f: f32| [0.5 * (0.5 - f) * (0.5 - f), 0.75 - f * f, 0.5 * (0.5 + f) * (0.5 + f)];
        let (wx, wy) = (w(f.x), w(f.y));
        let pin = |v: f32, d: usize| (v as i32 + d as i32 - 1).clamp(0, GRID as i32 - 1) as usize;
        let mut sum = 0.0;
        for (j, wy) in wy.into_iter().enumerate() {
            for (i, wx) in wx.into_iter().enumerate() {
                sum += wx * wy * self.lift[pin(near.y, j) * GRID + pin(near.x, i)];
            }
        }
        sum
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Brush {
    Raise,
    Lower,
    Smooth,
}

#[derive(Clone)]
pub struct Stone {
    /// Which of the original stones it is.
    pub id: usize,
    pub at: Vec3,
    pub r: f32,
    /// Half its height.
    pub tall: f32,
}
impl Stone {
    /// Top of the stone at a spot, if it covers it.
    fn top(&self, q: Vec2) -> Option<f32> {
        let d = q.distance(vec2(self.at.x, self.at.z)) / self.r;
        (d < 1.0).then(|| self.at.y + self.tall * (1.0 - d * d).sqrt())
    }
    /// Distance to the stone where it breaks an ordinary water level.
    pub fn shoreline(&self, q: Vec2) -> f32 {
        let up = (-0.17 - self.at.y) / self.tall;
        if up.abs() > 0.98 {
            return 9.0;
        }
        (q.distance(vec2(self.at.x, self.at.z)) - self.r * (1.0 - up * up).sqrt()).abs()
    }
}

pub struct Land {
    pub seed: u64,
    shift: f32,
    pub stones: Vec<Stone>,
    /// Places for plants, with a size for each.
    pub ferns: Vec<(Vec2, f32)>,
    pub weeds: Vec<(Vec2, f32)>,
    pub shrooms: Vec<Vec2>,
    /// Flowers: where, how tall, and how thick the moss must be before each one opens.
    pub flowers: Vec<(Vec2, f32, f32)>,
    pub trinkets: Vec<Trinket>,
    pub shape: Shape,
    /// Stones and plants as they were before the player changed anything.
    wild: Wild,
    /// The heart of the pond, where krill feel at home.
    pub pool: Vec2,
    /// Where the ants live, if there is a place for them.
    pub nest: Option<Nest>,
    /// The shapes creatures go round: one for each solid trinket.
    blocks: Vec<Stone>,
    /// Goes up whenever the trinkets change, so that models can be rebuilt.
    pub rev: u32,
    /// The same for the ground itself.
    pub ground_rev: u32,
}

#[derive(Default)]
struct Wild {
    stones: Vec<Stone>,
    ferns: Vec<(Vec2, f32)>,
    weeds: Vec<(Vec2, f32)>,
    shrooms: Vec<Vec2>,
    flowers: Vec<(Vec2, f32, f32)>,
    /// The untouched height at every grid point.
    heights: Vec<f32>,
}

impl Land {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed ^ 0xA5A5);
        let mut l = Land { seed, shift: rng.f() * 40.0, stones: vec![], ferns: vec![], weeds: vec![], shrooms: vec![], flowers: vec![], trinkets: vec![], shape: Shape::default(), wild: Wild::default(), pool: Self::spot(146.0, 136.0), nest: None, blocks: vec![], rev: 0, ground_rev: 0 };
        // A few stones, some breaking the surface, each with a smaller friend.
        for (x, y, r, top) in [(124.0, 50.0, 17.0, 127.0), (150.0, 42.0, 11.0, 116.0), (66.0, 152.0, 17.0, 129.0), (84.0, 166.0, 9.0, 112.0), (160.0, 130.0, 14.0, 80.0), (102.0, 166.0, 11.0, 92.0), (146.0, 144.0, 8.0, 70.0f32)] {
            let (x, y) = (x + rng.range(-5.0, 5.0), y + rng.range(-5.0, 5.0));
            let r = r * rng.range(0.9, 1.15) / R;
            let tall = r * rng.range(0.78, 0.95);
            let p = to_globe([x, y, top]);
            l.stones.push(Stone { id: l.stones.len(), at: p - Vec3::Y * tall, r, tall });
        }
        for _ in 0..9000 {
            let q = l.anywhere(&mut rng);
            let h = l.base(q);
            let clear = l.stones.iter().all(|s| q.distance(vec2(s.at.x, s.at.z)) > s.r + 0.03);
            if !clear || vec3(q.x, h, q.y).length() > 0.93 {
                continue;
            }
            if h < -0.46 && l.weeds.len() < 46 && noise(q.x * 4.2 + 9.0, q.y * 4.2 + 9.0) > 0.46 && l.weeds.iter().all(|w| w.0.distance(q) > 0.035) {
                l.weeds.push((q, rng.range(0.6, 1.0)));
            }
            if l.field(q) < 0.42 {
                if l.ferns.len() < 13 && l.ferns.iter().all(|f| f.0.distance(q) > 0.19) && vec3(q.x, h + 0.16, q.y).length() < 0.86 {
                    l.ferns.push((q, rng.range(0.65, 1.0)));
                } else if l.shrooms.len() < 9 && l.ferns.len() > 9 && l.shrooms.iter().all(|f| f.distance(q) > 0.12) && l.ferns.iter().all(|f| f.0.distance(q) > 0.08) {
                    l.shrooms.push(q);
                }
            }
        }
        for _ in 0..6000 {
            let q = l.anywhere(&mut rng);
            if l.flowers.len() < 80 && l.grows(q, 0.0) {
                let opens = (rng.f() * 0.55).max(l.patch(q) * 0.3);
                l.flowers.push((q, rng.range(0.038, 0.062), opens));
            }
        }
        // More plants for the bank, and bulrushes along the shore. They come after
        // everything else, so that landscapes from older saves keep their places.
        let mut rng = Rng::new(seed ^ 0xB07A);
        let mut reeds = 0;
        for _ in 0..9000 {
            let q = l.anywhere(&mut rng);
            let h = l.base(q);
            let clear = l.stones.iter().all(|s| q.distance(vec2(s.at.x, s.at.z)) > s.r + 0.03);
            if !clear || vec3(q.x, h + 0.2, q.y).length() > 0.90 {
                continue;
            }
            if l.field(q) < 0.42 && l.ferns.len() < 21 && l.ferns.iter().all(|f| f.0.distance(q) > 0.135) && l.shrooms.iter().all(|f| f.distance(q) > 0.07) {
                l.ferns.push((q, rng.range(0.65, 1.0)));
            }
            if REEDY.contains(&h) && reeds < 11 && noise(q.x * 3.0 + 4.0, q.y * 3.0 + 7.0) > 0.45 && l.weeds.iter().all(|w| w.0.distance(q) > 0.04) {
                l.weeds.push((q, rng.range(0.7, 1.0)));
                reeds += 1;
            }
        }
        // The order is the order in which they come up, so mix the kinds.
        for i in (1..l.weeds.len()).rev() {
            l.weeds.swap(i, (rng.f() * (i + 1) as f32) as usize % (i + 1));
        }
        l.nest = Nest::find(&l, None);
        l.plant_trees();
        let heights = (0..GRID * GRID).map(|i| l.raw(Self::node(i))).collect();
        l.wild = Wild { stones: l.stones.clone(), ferns: l.ferns.clone(), weeds: l.weeds.clone(), shrooms: l.shrooms.clone(), flowers: l.flowers.clone(), heights };
        l
    }

    /// The upper level: a few small trees, one of each kind before any repeats.
    fn plant_trees(&mut self) {
        let mut rng = Rng::new(self.seed ^ 0x7EE5);
        let first = (rng.f() * 4.0) as usize;
        let mut n = 0;
        for _ in 0..6000 {
            if n == 6 {
                break;
            }
            let q = self.anywhere(&mut rng);
            let mut own = rng.fork();
            // The kind goes in the last digits; see `species::bank`.
            let size = ((TREE + own.range(0.72, 0.98)) * 250.0).floor() * 0.004 + (first + n) as f32 % 4.0 * 0.001 + 0.0005;
            let clear = self.stones.iter().all(|s| q.distance(vec2(s.at.x, s.at.z)) > s.r + 0.05)
                && self.ferns.iter().all(|f| f.0.distance(q) > if f.1 > TREE { 0.30 } else { 0.085 })
                && self.shrooms.iter().all(|s| s.distance(q) > 0.06)
                && self.nest.iter().flat_map(|n| n.doors()).all(|(_, d)| q.distance(vec2(d.x, d.z)) > 0.08);
            if clear && self.field(q) < 0.38 && self.headroom(q, size) {
                self.ferns.push((q, size));
                n += 1;
            }
        }
    }
    /// Is there space under the glass for a plant of this size?
    fn headroom(&self, q: Vec2, size: f32) -> bool {
        let (form, size) = species::bank(q, size);
        let top = self.base(q) + form.tall() * size;
        vec3(q.x, top, q.y).length() < 0.90 && q.length() + 0.13 * size < (0.93f32 * 0.93 - top * top).max(0.0).sqrt() + 0.06
    }

    /// Call after any change to the trinkets.
    pub fn rearranged(&mut self) {
        self.rev += 1;
        let solid = self.trinkets.iter().filter(|t| t.item.info().solid);
        self.blocks = solid
            .map(|t| {
                let i = t.item.info();
                Stone { id: 0, at: vec3(t.at.x, self.base(t.at), t.at.y), r: i.foot * 0.95, tall: i.tall * 1.05 }
            })
            .collect();
        self.nest = Nest::find(self, self.nest.as_ref().map(|n| n.angle));
    }
    /// Put the nest back where it was in a saved tank. Call `resettle` next,
    /// which moves it if that will not do.
    pub fn settle_nest(&mut self, was: Option<f32>) {
        if let (Some(n), Some(a)) = (&mut self.nest, was) {
            n.angle = a;
        }
    }
    /// The place of a grid point.
    fn node(i: usize) -> Vec2 {
        vec2((i % GRID) as f32, (i / GRID) as f32) * 2.0 / (GRID - 1) as f32 - 1.0
    }
    /// How much of the globe is deep water, and how much is dry land.
    fn balance(&self) -> (f32, f32) {
        let (mut all, mut wet, mut dry) = (0.0, 0.0, 0.0);
        for i in (0..GRID * GRID).filter(|i| Self::node(*i).length() < 0.85) {
            let h = self.wild.heights[i] + self.shape.lift.get(i).unwrap_or(&0.0);
            all += 1.0;
            wet += (h < -0.36) as u8 as f32;
            dry += (h > -0.12) as u8 as f32;
        }
        (wet / all, dry / all)
    }
    /// Work the ground for a moment. It stops, and says why, before the krill
    /// run out of deep water or the insects out of dry land.
    pub fn sculpt(&mut self, brush: Brush, at: Vec2, size: f32, dt: f32) -> Result<(), &'static str> {
        if self.shape.lift.is_empty() {
            self.shape.lift = vec![0.0; GRID * GRID];
        }
        let before = self.balance();
        let old = self.shape.lift.clone();
        let height = |i: usize| self.wild.heights[i] + old[i];
        for i in 0..GRID * GRID {
            let d = Self::node(i).distance(at) / size;
            if d >= 1.0 {
                continue;
            }
            // Level in the middle, so that hills have tops and not points.
            let soft = smooth(1.0, 0.30, d);
            let h = height(i);
            let to = match brush {
                Brush::Raise => h + 0.42 * soft * dt,
                Brush::Lower => h - 0.42 * soft * dt,
                Brush::Smooth => {
                    let (x, y) = (i % GRID, i / GRID);
                    let sides = [(x > 0, 1, 0), (x + 1 < GRID, 0, 1), (y > 0, GRID, 0), (y + 1 < GRID, 0, GRID)];
                    let near: Vec<f32> = sides.into_iter().filter(|s| s.0).map(|s| height(i + s.2 - s.1)).collect();
                    h + (near.iter().sum::<f32>() / near.len() as f32 - h) * (soft * dt * 14.0).min(1.0)
                }
            };
            // Ground that began outside the limits may stay, but goes no further.
            self.shape.lift[i] += to.clamp(LOW.min(h), HIGH.max(h)) - h;
        }
        let after = self.balance();
        if after.0 < 0.14 && after.0 < before.0 {
            self.shape.lift = old;
            return Err("The krill need some deep water, so leave them that much.");
        }
        if after.1 < 0.14 && after.1 < before.1 {
            self.shape.lift = old;
            return Err("The insects need some dry land, so leave them that much.");
        }
        Ok(())
    }
    /// Call after any change to the shape: stones and plants follow the ground.
    pub fn resettle(&mut self) {
        let wild = std::mem::take(&mut self.wild);
        self.stones = wild.stones.iter().filter(|s| self.shape.gone >> s.id & 1 == 0).cloned().collect();
        for s in &mut self.stones {
            s.at.y += self.shape.at(vec2(s.at.x, s.at.z));
        }
        let clear = |l: &Land, q: Vec2| l.shape.cleared.iter().all(|c| c.distance(q) > 0.035);
        let dry = |l: &Land, q: Vec2| {
            let h = l.base(q);
            (l.shape.at(q) == 0.0 || h > -0.14 && vec3(q.x, h + 0.12, q.y).length() < 0.90) && clear(l, q)
        };
        self.ferns = wild.ferns.iter().filter(|f| dry(self, f.0) && (f.1 < TREE || self.headroom(f.0, f.1))).copied().collect();
        self.weeds = wild.weeds.iter().filter(|w| (self.base(w.0) < -0.36 || REEDY.contains(&self.base(w.0))) && clear(self, w.0)).copied().collect();
        self.shrooms = wild.shrooms.iter().filter(|q| dry(self, **q)).copied().collect();
        self.flowers = wild.flowers.iter().filter(|f| self.grows(f.0, 0.0) && clear(self, f.0)).copied().collect();
        if self.shape != Shape::default() {
            // What was lost takes root again wherever there is room.
            let mut rng = Rng::new(self.seed ^ 0xD1F7);
            for _ in 0..5000 {
                let q = self.anywhere(&mut rng);
                let mut own = rng.fork();
                let h = self.base(q);
                if vec3(q.x, h, q.y).length() > 0.93 || !clear(self, q) || self.stones.iter().any(|s| q.distance(vec2(s.at.x, s.at.z)) < s.r + 0.03) {
                    continue;
                }
                if h < -0.46 && self.weeds.len() < wild.weeds.len() && noise(q.x * 4.2 + 9.0, q.y * 4.2 + 9.0) > 0.40 && self.weeds.iter().all(|w| w.0.distance(q) > 0.035) {
                    self.weeds.push((q, own.range(0.6, 1.0)));
                }
                if self.field(q) < 0.43 && h > -0.12 {
                    if self.ferns.len() < wild.ferns.len() && self.ferns.iter().all(|f| f.0.distance(q) > 0.17) && vec3(q.x, h + 0.16, q.y).length() < 0.88 {
                        self.ferns.push((q, own.range(0.65, 1.0)));
                    } else if self.shrooms.len() < wild.shrooms.len() && self.shrooms.iter().all(|f| f.distance(q) > 0.10) && self.ferns.iter().all(|f| f.0.distance(q) > 0.07) {
                        self.shrooms.push(q);
                    }
                }
                if self.flowers.len() < wild.flowers.len() && self.grows(q, 0.0) {
                    let opens = (own.f() * 0.55).max(self.patch(q) * 0.3);
                    self.flowers.push((q, own.range(0.038, 0.062), opens));
                }
            }
        }
        self.wild = wild;
        self.pool = Self::spot(146.0, 136.0);
        if !self.shape.lift.is_empty() {
            let deep = |q: Vec2| (-0.25 - self.base(q)).clamp(0.0, 0.3);
            let room = |q: Vec2| deep(q) + (0..12).map(|i| deep(q + Vec2::from_angle(i as f32 * 0.5236) * if i % 2 == 0 { 0.12 } else { 0.24 })).sum::<f32>() - q.distance(self.pool) * 0.3;
            let nodes = (0..GRID * GRID).step_by(2).map(Self::node).filter(|q| q.length() < 0.8);
            self.pool = nodes.max_by(|a, b| room(*a).total_cmp(&room(*b))).unwrap_or(self.pool);
        }
        self.ground_rev += 1;
        self.rearranged();
    }
    /// The nearest place, in creature space, where the ground's height will do.
    pub fn refuge(&self, x: f32, y: f32, good: impl Fn(f32) -> bool) -> Option<(f32, f32)> {
        (0..34).find_map(|r| {
            (0..16).map(|a| Vec2::from_angle(a as f32 / 16.0 * TAU) * r as f32 * 5.0 + vec2(x, y)).find(|p| Self::spot(p.x, p.y).length() < 0.84 && good(self.h(p.x, p.y))).map(|p| (p.x, p.y))
        })
    }

    /// Is there room for something here? `moving` is the trinket being moved.
    pub fn fits(&self, item: Item, q: Vec2, moving: Option<usize>) -> bool {
        let i = item.info();
        let h = self.base(q);
        let out = q + q.normalize_or_zero() * i.foot * 0.8;
        (moving.is_some() || self.trinkets.len() < MAX_TRINKETS)
            && vec3(out.x, h + 0.02, out.y).length() < 0.965
            && vec3(q.x, h + i.tall, q.y).length() < 0.95
            && self.stones.iter().all(|s| q.distance(vec2(s.at.x, s.at.z)) > s.r * 1.08 + i.foot * 0.95)
            && self.trinkets.iter().enumerate().all(|(n, t)| Some(n) == moving || q.distance(t.at) > (t.item.info().foot + i.foot) * 0.95)
    }
    /// The closest place to `q` with room for something, if any is near.
    pub fn nearest(&self, item: Item, q: Vec2, moving: Option<usize>) -> Option<Vec2> {
        if self.fits(item, q, moving) {
            return Some(q);
        }
        (1..=40).find_map(|r| {
            (0..32).map(|a| q + Vec2::from_angle(a as f32 / 32.0 * std::f32::consts::TAU) * r as f32 * 0.0125).find(|p| self.fits(item, *p, moving))
        })
    }
    /// Is this spot under a trinket or an anthill? Plants there are hidden.
    pub fn covered(&self, q: Vec2) -> bool {
        self.nest.as_ref().is_some_and(|n| n.doors().any(|(_, d)| q.distance(vec2(d.x, d.z)) < 0.045)) || self.trinkets.iter().any(|t| {
            let i = t.item.info();
            q.distance(t.at) < i.foot * if i.solid { 0.95 } else { 0.6 }
        })
    }
    /// The middle of the solid trinket over a place in creature space.
    pub fn block_at(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let q = Self::spot(x, y);
        self.blocks.iter().find(|b| b.top(q).is_some()).map(|b| (b.at.x * R + C, b.at.z * R + C))
    }
    /// Which way is up from the ground.
    pub fn slope(&self, q: Vec2) -> Vec3 {
        let e = 0.03;
        let rise = |d: Vec2| self.base(q + d) - self.base(q - d);
        vec3(-rise(vec2(e, 0.0)), 2.0 * e, -rise(vec2(0.0, e))).normalize()
    }

    /// A random spot on the level disc.
    pub fn anywhere(&self, rng: &mut Rng) -> Vec2 {
        let (a, r) = (rng.f() * TAU, rng.f().sqrt() * 0.96);
        vec2(a.cos(), a.sin()) * r
    }

    /// Runs from the back bank (low) to the pond at the front (high).
    pub fn field(&self, q: Vec2) -> f32 {
        let s = self.raw_field(q);
        let lift = self.shape.at(q);
        if lift == 0.0 {
            return s;
        }
        // Reshaped ground is sand by the water and earth higher up.
        let fresh = (0.50 - (self.base(q) + 0.17) * 0.5).clamp(0.2, 0.75);
        s + (fresh - s) * smooth(0.0, 0.10, lift.abs())
    }
    fn raw_field(&self, q: Vec2) -> f32 {
        let (a, b) = ((q.x * R + C) / 8.0, (q.y * R + C) / 8.0);
        (0.60 * a + 0.40 * b) / 27.0 + 0.17 * (noise(a * 0.20 + self.shift, b * 0.20) - 0.5)
    }
    /// Height of the ground itself, without the stones.
    pub fn base(&self, q: Vec2) -> f32 {
        self.raw(q) + self.shape.at(q)
    }
    /// The same, before the player changed it.
    fn raw(&self, q: Vec2) -> f32 {
        let s = self.raw_field(q);
        let (a, b) = ((q.x * R + C) / 8.0, (q.y * R + C) / 8.0);
        let bump = noise(a * 0.36 + self.shift, b * 0.36 + 9.0);
        let bank = 117.0 + (0.47 - s).max(0.0) * 105.0 + bump * 9.0;
        let floor = 56.0 + bump * 10.0;
        let z = bank + (floor - bank) * smooth(0.425, 0.64, s);
        (z - CZ) / RZ
    }
    /// How much moss there must be before it reaches this spot.
    pub fn patch(&self, q: Vec2) -> f32 {
        let (a, b) = (q.x * 4.6 + 12.0, q.y * 4.6 + 15.0);
        noise(a, b) * 0.78 + noise(a * 2.7, b * 2.7 + 5.0) * 0.22
    }
    /// Open earth, well clear of the glass and stones.
    pub fn grows(&self, q: Vec2, room: f32) -> bool {
        let h = self.base(q);
        self.field(q) < 0.455 - room && (h > -0.12 || self.shape.at(q) == 0.0) && vec3(q.x, h + 0.03, q.y).length() < 0.955 && self.stones.iter().all(|s| q.distance(vec2(s.at.x, s.at.z)) > s.r * 0.97)
    }
    /// How far the ground runs in a direction before it meets the glass.
    pub fn reach(&self, angle: f32) -> f32 {
        let d = vec2(angle.cos(), angle.sin());
        let out = |r: f32| vec3(d.x * r, self.base(d * r), d.y * r).length() > GLASS;
        let mut lo = 0.5;
        while !out(lo + 0.01) {
            lo += 0.01;
        }
        let mut hi = lo + 0.01;
        for _ in 0..14 {
            let mid = (lo + hi) / 2.0;
            if out(mid) { hi = mid } else { lo = mid }
        }
        lo
    }

    fn spot(x: f32, y: f32) -> Vec2 {
        vec2((x - C) / R, (y - C) / R)
    }
    /// Height of the ground or the stone on it, in creature space.
    pub fn h(&self, x: f32, y: f32) -> f32 {
        let q = Self::spot(x, y);
        let g = self.base(q);
        self.stones.iter().chain(&self.blocks).filter_map(|s| s.top(q)).fold(g, f32::max) * RZ + CZ
    }
    pub fn stony(&self, x: f32, y: f32) -> bool {
        let q = Self::spot(x, y);
        let g = self.base(q);
        self.stones.iter().chain(&self.blocks).filter_map(|s| s.top(q)).any(|t| t > g)
    }
    pub fn earthy(&self, x: f32, y: f32) -> bool {
        self.field(Self::spot(x, y)) < 0.46
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ground_can_be_shaped() {
        for seed in 0..10 {
            let mut l = Land::new(seed);
            let count = |l: &Land| (l.stones.len(), l.ferns.len(), l.weeds.len(), l.shrooms.len(), l.flowers.len());
            let was = count(&l);
            l.resettle();
            assert_eq!(count(&l), was, "an untouched landscape stays as it was");
            // Raise an island out of the pond.
            let q = l.pool;
            assert!(l.base(q) < -0.3 && l.field(q) > 0.5);
            while l.base(q) < 0.0 {
                l.sculpt(Brush::Raise, q, 0.26, 0.05).unwrap();
            }
            l.resettle();
            assert!(l.field(q) < 0.46 && l.earthy(q.x * R + C, q.y * R + C));
            assert!(l.base(l.pool) < -0.3, "{seed}: the krill still have a home");
            assert!(l.weeds.iter().all(|w| l.base(w.0) < -0.19) && l.ferns.iter().all(|f| l.base(f.0) > -0.2));
            // Dig as hard as possible: some land is always left, and the reverse.
            let mut rng = Rng::new(seed);
            for brush in [Brush::Lower, Brush::Raise] {
                let mut refused = 0;
                for _ in 0..900 {
                    let q = l.anywhere(&mut rng);
                    refused += l.sculpt(brush, q, 0.32, 0.4).is_err() as usize;
                }
                assert!(refused > 10);
                let (wet, dry) = l.balance();
                assert!(wet >= 0.13 && dry >= 0.13, "{seed} {brush:?}: {wet} {dry}");
                l.resettle();
                for _ in 0..2000 {
                    let h = l.base(l.anywhere(&mut rng));
                    assert!((-0.75..0.50).contains(&h), "{h}");
                }
            }
            // Smoothing makes it less rough.
            let rough = |l: &Land| (0..GRID * GRID - 1).filter(|i| i % GRID < GRID - 1).map(|i| (l.base(Land::node(i)) - l.base(Land::node(i + 1))).abs()).sum::<f32>();
            let was = rough(&l);
            for i in 0..GRID * GRID {
                let _ = l.sculpt(Brush::Smooth, Land::node(i), 0.2, 0.05);
            }
            assert!(rough(&l) < was);
            // Stones stay gone, and plants that are dug up do not return.
            l.shape = Shape::default();
            l.resettle();
            assert_eq!(count(&l), was_count(seed));
            let fern = l.ferns[0].0;
            l.shape.gone = 0b101;
            l.shape.dig(fern);
            l.resettle();
            assert!(l.stones.len() == was_count(seed).0 - 2 && l.ferns.iter().all(|f| f.0.distance(fern) > 0.03));
        }
        fn was_count(seed: u64) -> (usize, usize, usize, usize, usize) {
            let l = Land::new(seed);
            (l.stones.len(), l.ferns.len(), l.weeds.len(), l.shrooms.len(), l.flowers.len())
        }
    }

    #[test]
    fn every_landscape_has_bank_pond_and_plants() {
        for seed in 0..40 {
            let l = Land::new(seed);
            assert!(l.ferns.len() >= 8 && l.weeds.len() >= 25 && l.shrooms.len() >= 4, "{seed}: {} {} {}", l.ferns.len(), l.weeds.len(), l.shrooms.len());
            let mut rng = Rng::new(seed);
            let spots: Vec<f32> = (0..2000).map(|_| l.base(l.anywhere(&mut rng))).collect();
            let wet = spots.iter().filter(|&&h| h < -0.17).count() as f32 / 2000.0;
            assert!((0.35..0.72).contains(&wet), "{seed}: {wet}");
        }
    }
}
