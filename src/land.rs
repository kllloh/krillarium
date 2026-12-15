//! The shape of the land inside the globe, and where things are rooted.
//!
//! Two spaces meet here. The ecosystem's creatures keep their old positions:
//! x and y level, z up, with z stretched. Drawing uses globe radii with y up.
//! [`to_globe`] goes from the first to the second.

use crate::shop::{Item, Trinket, MAX_TRINKETS};
use crate::sim::Rng;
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

pub struct Stone {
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
    /// Flowers: where, how tall, and how far into spring each one opens.
    pub flowers: Vec<(Vec2, f32, f32)>,
    pub trinkets: Vec<Trinket>,
    /// The shapes creatures go round: one for each solid trinket.
    blocks: Vec<Stone>,
    /// Goes up whenever the trinkets change, so that models can be rebuilt.
    pub rev: u32,
}

impl Land {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed ^ 0xA5A5);
        let mut l = Land { seed, shift: rng.f() * 40.0, stones: vec![], ferns: vec![], weeds: vec![], shrooms: vec![], flowers: vec![], trinkets: vec![], blocks: vec![], rev: 0 };
        // A few stones, some breaking the surface, each with a smaller friend.
        for (x, y, r, top) in [(124.0, 50.0, 17.0, 127.0), (150.0, 42.0, 11.0, 116.0), (66.0, 152.0, 17.0, 129.0), (84.0, 166.0, 9.0, 112.0), (160.0, 130.0, 14.0, 80.0), (102.0, 166.0, 11.0, 92.0), (146.0, 144.0, 8.0, 70.0f32)] {
            let (x, y) = (x + rng.range(-5.0, 5.0), y + rng.range(-5.0, 5.0));
            let r = r * rng.range(0.9, 1.15) / R;
            let tall = r * rng.range(0.78, 0.95);
            let p = to_globe([x, y, top]);
            l.stones.push(Stone { at: p - Vec3::Y * tall, r, tall });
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
        l
    }

    /// Call after any change to the trinkets.
    pub fn rearranged(&mut self) {
        self.rev += 1;
        let solid = self.trinkets.iter().filter(|t| t.item.info().solid);
        self.blocks = solid
            .map(|t| {
                let i = t.item.info();
                Stone { at: vec3(t.at.x, self.base(t.at), t.at.y), r: i.foot * 0.95, tall: i.tall * 1.05 }
            })
            .collect();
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
    /// Is this spot under a trinket? Plants there are hidden.
    pub fn covered(&self, q: Vec2) -> bool {
        self.trinkets.iter().any(|t| {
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
        let (a, b) = ((q.x * R + C) / 8.0, (q.y * R + C) / 8.0);
        (0.60 * a + 0.40 * b) / 27.0 + 0.17 * (noise(a * 0.20 + self.shift, b * 0.20) - 0.5)
    }
    /// Height of the ground itself, without the stones.
    pub fn base(&self, q: Vec2) -> f32 {
        let s = self.field(q);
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
        self.field(q) < 0.455 - room && vec3(q.x, h + 0.03, q.y).length() < 0.955 && self.stones.iter().all(|s| q.distance(vec2(s.at.x, s.at.z)) > s.r * 0.97)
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
