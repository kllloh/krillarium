//! Moves the things that only matter to the eye: where creatures wander, and
//! every particle. Nothing here changes the ecosystem.
//!
//! Creatures live in creature space and particles in globe space; see `land`.

use crate::burrows::Burrows;
use crate::gfx::{Creature, Eye, Frame, Look, Spark, RIGHT as AHEAD};
use crate::nest::{to_creature, Nest, Use, EDGES};
use crate::land::{noise, smooth, to_globe, Land, C, CZ, R, RZ, SPAN, Stone};
use crate::shop::{Item, Trinket};
use crate::coats::{coat, Coat};
use crate::genes::{Genes, Kind};
use crate::sim::{Bug, BugKind, Errand, Krill, Rng, Sim};
use crate::species::{self, Form};
use crate::stats::Subject;
use crate::temper::{Nature, Temper, Treat};
use macroquad::math::{vec2, vec3, vec4, Vec2, Vec3};
use std::f32::consts::{PI, SQRT_2, TAU};

/// Size of the picture: the globe, its lamp cap above and stand below.
pub const VIEW_W: f32 = 318.0;
pub const VIEW_H: f32 = 326.0;
/// Globe radius and middle in the picture.
pub const RS: f32 = R * SQRT_2;
const MID_X: f32 = VIEW_W / 2.0;
const MID_Y: f32 = 160.0;
const MOST: usize = 900;

/// How a particle behaves once it is let go.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Way {
    /// Rises through the pond and pops.
    Bubble,
    /// Falls, and splashes on whatever it meets.
    Drop,
    /// Thrown up, then falls.
    Splash,
    /// Flutters down and settles.
    Flutter,
    /// Drifts and fades.
    Drift,
}

struct Mote {
    way: Way,
    look: Look,
    p: Vec3,
    v: Vec3,
    age: f32,
    life: f32,
    size: f32,
    /// How much the size changes over its life.
    grow: f32,
    turn: f32,
    spin: f32,
    color: [f32; 4],
    glow: f32,
    /// On the near side of the glass.
    front: bool,
    rest: bool,
}

/// A bead of condensation on the near glass.
struct Bead {
    around: f32,
    fall: f32,
    size: f32,
}

/// A treat lying in the globe until it is eaten.
pub struct Morsel {
    pub treat: Treat,
    pub p: Vec3,
    /// How many animals can still have some, and how long it has lain there.
    bites: u32,
    age: f32,
    wet: bool,
}
/// Seconds before a treat dissolves.
const FRESH: f32 = 45.0;
/// How far off an animal can smell one, in creature space.
const SCENT: f32 = 78.0;

/// Things the player did that deserve a flourish.
#[derive(Clone, Copy, PartialEq)]
pub enum Flourish {
    Hatch,
    Skim,
    Prune,
}

/// Something the Remove tool can take away.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Removal {
    Decor(usize),
    Stone(usize),
    Plant(Vec2),
}

pub struct Scene {
    /// Which side the globe is seen from.
    pub eye: Eye,
    pub land: Land,
    pub burrows: Burrows,
    /// How high water stands in the tunnels.
    flood: f32,
    /// How many of the nest's tunnels are dug, and which was last seen to.
    pub dug: f32,
    tidy: usize,
    /// Where the nest was when last looked at.
    nest_was: Option<f32>,
    /// How much litter there is to collect.
    scraps: f32,
    /// The pond's surface when last looked at, in creature space.
    pond_top: f32,
    morsels: Vec<Morsel>,
    motes: Vec<Mote>,
    ripples: Vec<(Vec2, f32, f32)>,
    beads: Vec<Bead>,
    /// Smoothed headings, so that creatures turn rather than flip.
    facing: Vec<(f64, Vec3)>,
    /// Who has been caught lately, and by what.
    pub caught: Vec<(f64, BugKind)>,
    /// Whose eyes the globe is seen through, if anyone's.
    pub rider: Option<f64>,
    pub time: f32,
    glow: f32,
    grown: [f32; 6],
    rng: Rng,
}

const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
fn tint(hex: u32, a: f32) -> [f32; 4] {
    [(hex >> 16 & 255) as f32 / 255.0, (hex >> 8 & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0, a]
}
/// A steady pseudo-random number for item `i`.
fn pick(i: usize, k: u32) -> f32 {
    let mut n = (i as u32).wrapping_mul(374_761_393) ^ k.wrapping_mul(668_265_263);
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xFFFF) as f32 / 65536.0
}
/// Inside the globe, with `m` below 1 leaving a margin from the glass.
fn inside(p: [f32; 3], m: f32) -> bool {
    to_globe(p).length() < m
}

impl Scene {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed ^ 0x5A5A);
        Scene {
            land: Land::new(seed),
            burrows: Burrows::default(),
            flood: -0.4,
            dug: 14.0,
            tidy: 0,
            nest_was: None,
            scraps: 0.0,
            pond_top: 108.0,
            morsels: vec![],
            motes: vec![],
            ripples: vec![],
            beads: (0..140).map(|_| Bead { around: rng.f(), fall: rng.f(), size: rng.f() }).collect(),
            facing: vec![],
            caught: vec![],
            rider: None,
            time: 0.0,
            eye: Eye::at(0.0),
            glow: 0.6,
            grown: [0.0; 6],
            rng,
        }
    }

    /// Height of the pond surface.
    fn level(sim: &Sim) -> f32 {
        92.0 + 0.2 * sim.pond as f32
    }
    fn level_y(sim: &Sim) -> f32 {
        (Self::level(sim) - CZ) / RZ
    }
    /// 0 in lamplight, 1 in full dark.
    pub fn darkness(&self) -> f32 {
        (1.0 - self.glow * 2.2).clamp(0.0, 1.0)
    }

    /// Ground height under a globe-space point, stones included.
    fn floor(&self, p: Vec3) -> f32 {
        (self.land.h(p.x * R + C, p.z * R + C) - CZ) / RZ
    }

    /// What a picture point looks at: the place, and whether it is water.
    fn look(&self, px: f32, py: f32, level: f32) -> Option<(Vec3, bool)> {
        let q = vec2(px - MID_X, MID_Y - py) / RS;
        let back = 1.0 - q.length_squared();
        if back <= 0.0 {
            return None;
        }
        let mut p = self.eye.right * q.x + self.eye.up * q.y + self.eye.view * back.sqrt() * 0.99;
        let dry = p.y > level;
        for _ in 0..220 {
            let next = p - self.eye.view * 0.01;
            if next.length() > 1.0 || next.y < self.floor(next) {
                break;
            }
            p = next;
            if dry && p.y < level {
                return Some((p, true));
            }
        }
        Some((p, false))
    }

    /// How grown a plant is, from 0 to 1. Matches what the shaders show.
    pub fn stature(&self, s: Subject) -> f32 {
        let [fern, weed, weeds_shown, moss, flowers, shrooms] = self.grown;
        let l = &self.land;
        match s {
            Subject::Fern(i) => fern * species::bank(l.ferns[i].0, l.ferns[i].1).1 / 1.3,
            Subject::Weed(i) => {
                let rank = (i as f32 + 1.0) / l.weeds.len() as f32;
                weed * smooth(rank - 0.06, rank, weeds_shown) * l.weeds[i].1 / 1.2
            }
            Subject::Shroom(i) => {
                let rank = (i as f32 + 1.0) / l.shrooms.len() as f32;
                smooth(rank - 0.08, rank, shrooms)
            }
            Subject::Flower(i) => smooth(l.flowers[i].2, l.flowers[i].2 + 0.06, flowers),
            Subject::Moss(_) => moss,
            Subject::Krill(_) | Subject::Bug(_) | Subject::Decor(_) => 1.0,
        }
    }

    /// Where something is: two ends of its body and how thick it is. `None` once
    /// it has died, or died back.
    fn body(&self, s: Subject, sim: &Sim) -> Option<(Vec3, Vec3, f32)> {
        let l = &self.land;
        let root = |q: Vec2| vec3(q.x, l.base(q), q.y);
        let facing = |id: f64| self.facing.iter().find(|f| f.0 == id).map_or(AHEAD, |f| f.1);
        let grown = self.stature(s);
        let spot = match s {
            Subject::Fern(i) => Some(l.ferns[i].0),
            Subject::Weed(i) => Some(l.weeds[i].0),
            Subject::Shroom(i) => Some(l.shrooms[i]),
            Subject::Flower(i) => Some(l.flowers[i].0),
            _ => None,
        };
        if grown < 0.06 || spot.is_some_and(|q| l.covered(q)) {
            return None;
        }
        Some(match s {
            Subject::Krill(id) => {
                let k = sim.krill.iter().find(|k| k.lifespan == id && k.placed)?;
                let (p, d) = (to_globe(k.pos), facing(id) * krill_size(k) * 0.5);
                (p - d, p + d, krill_size(k) * 0.25)
            }
            Subject::Bug(id) => {
                let b = sim.bugs.iter().find(|b| b.lifespan == id && b.placed)?;
                let p = to_globe(b.pos);
                let d = if b.kind == BugKind::Ant { facing(id) * ant_size(b) * 0.3 } else { Vec3::ZERO };
                if b.kind == BugKind::Perch {
                    let d = facing(id) * perch_size(b) * 0.40;
                    return Some((p - d, p + d, perch_size(b) * 0.22));
                }
                (p - d, p + d, [0.034, 0.034, 0.018, 0.036, 0.0][b.kind as usize])
            }
            Subject::Fern(i) => {
                let (q, form) = (l.ferns[i].0, species::bank(l.ferns[i].0, l.ferns[i].1).0);
                let tall = form.tall() * grown;
                match form {
                    Form::Fern => (root(q) + Vec3::Y * 0.11 * grown, root(q) + Vec3::Y * 0.11 * grown, 0.19 * grown),
                    Form::TreeFern | Form::Wattle | Form::GrassTree | Form::Gum => (root(q) + Vec3::Y * tall * 0.2, root(q) + Vec3::Y * tall * 0.85, 0.09 * grown),
                    Form::Heath | Form::KoalaFern => (root(q), root(q) + Vec3::Y * tall, 0.05),
                    _ => (root(q) + Vec3::Y * tall * 0.3, root(q) + Vec3::Y * tall * 0.6, 0.09 * grown.max(0.5)),
                }
            }
            Subject::Weed(i) => {
                let q = l.weeds[i].0;
                match species::pond(q, l.base(q)) {
                    Form::Lily => {
                        let p = vec3(q.x, Self::level_y(sim), q.y);
                        (p, p, 0.07)
                    }
                    Form::Reed => (root(q), root(q) + Vec3::Y * 0.31 * grown, 0.04),
                    _ => (root(q), root(q) + Vec3::Y * 0.45 * grown, 0.045),
                }
            }
            Subject::Shroom(i) => {
                let p = root(l.shrooms[i]);
                (p, p + Vec3::Y * 0.07 * grown, 0.035)
            }
            Subject::Flower(i) => {
                let p = root(l.flowers[i].0) + Vec3::Y * l.flowers[i].1;
                (p, p, 0.022)
            }
            Subject::Moss(q) => (root(q), root(q), 0.06),
            Subject::Decor(i) => {
                let t = l.trinkets.get(i)?;
                let i = t.item.info();
                (root(t.at), root(t.at) + Vec3::Y * i.tall * 0.8, i.foot * 0.8)
            }
        })
    }
    /// The middle of something and a circle that holds it.
    pub fn around(&self, s: Subject, sim: &Sim) -> Option<(Vec3, f32)> {
        self.body(s, sim).map(|(a, b, r)| ((a + b) * 0.5, a.distance(b) * 0.5 + r + 0.012))
    }
    /// A place in the globe, in picture pixels.
    pub fn picture(&self, p: Vec3) -> Vec2 {
        vec2(MID_X + p.dot(self.eye.right) * RS, MID_Y - p.dot(self.eye.up) * RS)
    }

    /// The living thing at a picture point. Animals win over what they are on.
    pub fn pick(&self, px: f32, py: f32, zoom: f32, sim: &Sim) -> Option<Subject> {
        self.find(px, py, zoom, sim, true)
    }
    /// What the Remove tool would take from a picture point, and a ring for it.
    pub fn removable(&self, px: f32, py: f32, zoom: f32, sim: &Sim) -> Option<(Removal, Vec3, f32)> {
        let found = self.find(px, py, zoom, sim, false);
        let l = &self.land;
        let plant = match found {
            Some(Subject::Decor(i)) => {
                let (p, r) = self.around(Subject::Decor(i), sim)?;
                return Some((Removal::Decor(i), p, r));
            }
            Some(Subject::Fern(i)) => Some(l.ferns[i].0),
            Some(Subject::Weed(i)) => Some(l.weeds[i].0),
            Some(Subject::Shroom(i)) => Some(l.shrooms[i]),
            Some(Subject::Flower(i)) => Some(l.flowers[i].0),
            _ => None,
        };
        if let (Some(q), Some((p, r))) = (plant, found.and_then(|s| self.around(s, sim))) {
            return Some((Removal::Plant(q), p, r));
        }
        let q = vec2(px - MID_X, MID_Y - py) / RS;
        let mut p = self.eye.right * q.x + self.eye.up * q.y + self.eye.view * (1.0 - q.length_squared()).max(0.0).sqrt() * 0.99;
        for _ in 0..200 {
            let inside = |s: &&Stone| ((p - s.at) / vec3(s.r, s.tall, s.r)).length() < 1.03;
            if let Some(s) = l.stones.iter().find(inside) {
                return Some((Removal::Stone(s.id), s.at, s.r * 1.08));
            }
            p -= self.eye.view * 0.01;
            if p.length() > 1.0 || p.y < l.base(vec2(p.x, p.z)) {
                break;
            }
        }
        None
    }
    fn find(&self, px: f32, py: f32, zoom: f32, sim: &Sim, alive: bool) -> Option<Subject> {
        let at = vec2(px, py);
        // Is there a stone or a bank between it and the viewer?
        let hidden = |p: Vec3| {
            (1..20).map(|i| p + self.eye.view * (0.03 + i as f32 * 0.03)).take_while(|q| q.length() < 1.0).any(|q| self.floor(q) > q.y + 0.01)
        };
        let l = &self.land;
        // Ants under the bank cannot be seen, so they cannot be picked.
        let in_sight = |b: &Bug| at_glass(to_globe(b.pos)) || !b.errand.below;
        let animals = sim.krill.iter().map(|k| Subject::Krill(k.lifespan)).chain(sim.bugs.iter().filter(|b| b.kind != BugKind::Ant || in_sight(b)).map(|b| Subject::Bug(b.lifespan))).filter(|_| alive);
        let small = (0..l.shrooms.len()).map(Subject::Shroom).chain((0..l.flowers.len()).map(Subject::Flower));
        let plants = (0..l.ferns.len()).map(Subject::Fern).chain((0..l.weeds.len()).map(Subject::Weed));
        // Small things get a little extra room for fingers.
        let decor = (0..l.trinkets.len()).map(Subject::Decor);
        let tiers: [(Vec<Subject>, f32); 4] = [(animals.collect(), 5.0), (decor.collect(), 5.0), (small.collect(), 3.0), (plants.collect(), 4.0)];
        for (tier, least) in tiers {
            let best = tier
                .into_iter()
                .filter_map(|s| {
                    let (a, b, r) = self.body(s, sim)?;
                    let (u, v) = (self.picture(a), self.picture(b));
                    let along = v - u;
                    let t = ((at - u).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
                    let d = at.distance(u + along * t) / (r * RS).max(least / zoom);
                    (d < 1.0 && (matches!(s, Subject::Decor(_)) || !hidden(a.lerp(b, t)))).then_some((d, s))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, s)) = best {
                return Some(s);
            }
        }
        let level = Self::level_y(sim);
        let (p, wet) = self.look(px, py, level)?;
        let q = vec2(p.x, p.z);
        let mossy = !wet && p.y > level && l.grows(q, 0.0) && l.patch(q) / 1.05 + 0.04 < self.grown[3];
        mossy.then_some(Subject::Moss(q))
    }
    /// The spot of bare ground at a picture point, seen through the water.
    pub fn ground(&self, px: f32, py: f32) -> Option<Vec2> {
        let q = vec2(px - MID_X, MID_Y - py) / RS;
        let back = 1.0 - q.length_squared();
        if back <= 0.0 {
            return None;
        }
        let mut p = self.eye.right * q.x + self.eye.up * q.y + self.eye.view * back.sqrt() * 0.99;
        for _ in 0..500 {
            p -= self.eye.view * 0.004;
            if p.length() > 1.0 {
                return None;
            }
            let at = vec2(p.x, p.z);
            if p.y < self.land.base(at) {
                return Some(at);
            }
        }
        None
    }
    /// Set a trinket down, or move one, with a puff of sand.
    pub fn place(&mut self, item: Item, at: Vec2, moving: Option<usize>) {
        let turn = PI / 4.0 + self.eye.yaw + self.rng.range(-0.3, 0.3);
        match moving {
            Some(i) => self.land.trinkets[i].at = at,
            None => self.land.trinkets.push(Trinket { item, at, turn }),
        }
        self.land.rearranged();
        self.dust(at, item.info().foot);
    }
    /// Where a picture point meets a level plane. A brush works on the plane
    /// it first touched, so that it does not climb the hill it is making.
    pub fn on_plane(&self, px: f32, py: f32, height: f32) -> Vec2 {
        let q = vec2(px - MID_X, MID_Y - py) / RS;
        let p = self.eye.right * q.x + self.eye.up * q.y;
        let p = p + self.eye.view * (height - p.y) / self.eye.view.y;
        vec2(p.x, p.z).clamp_length_max(0.97)
    }
    /// A puff of sand and a few stars.
    pub fn dust(&mut self, at: Vec2, foot: f32) {
        for i in 0..12 {
            let a = i as f32 / 12.0 * TAU;
            let d = vec3(a.cos(), 0.0, a.sin());
            let q = at + vec2(d.x, d.z) * foot * 0.8;
            let p = vec3(q.x, self.land.base(q) + 0.02, q.y);
            if p.length() < 0.9 {
                self.add(Mote { look: Look::Puff, v: d * 0.05 + Vec3::Y * 0.02, size: 0.03, grow: 0.05, life: 1.1, color: [0.95, 0.86, 0.66, 0.55], ..mote(Way::Drift, p) });
                self.add(Mote { look: Look::Star, v: d * 0.06 + Vec3::Y * 0.09, size: 0.016, grow: -0.012, life: 0.9, glow: 0.0, color: tint(0xf0b429, 1.0), ..mote(Way::Drift, p) });
            }
        }
    }

    /// Give animals that have just come in a place, and a sparkle each.
    pub fn arrive(&mut self, sim: &mut Sim) {
        let (krill, bugs): (Vec<bool>, Vec<bool>) = (sim.krill.iter().map(|k| !k.placed).collect(), sim.bugs.iter().map(|b| !b.placed).collect());
        self.animate(sim, 0.0, 1.0);
        let new = |fresh: Vec<bool>, at: Vec<[f32; 3]>| fresh.into_iter().zip(at).filter(|f| f.0).map(|f| to_globe(f.1)).collect::<Vec<_>>();
        let mut spots = new(krill, sim.krill.iter().map(|k| k.pos).collect());
        spots.extend(new(bugs, sim.bugs.iter().map(|b| b.pos).collect()));
        for p in spots {
            self.greet(p);
            for _ in 0..5 {
                let v = vec3(self.rng.range(-0.05, 0.05), self.rng.range(0.02, 0.10), self.rng.range(-0.05, 0.05));
                self.add(Mote { look: Look::Star, v, size: 0.018, grow: -0.012, life: 1.4, glow: 0.0, color: tint(0xf0b429, 1.0), ..mote(Way::Drift, p) });
            }
        }
    }

    /// A soft wink of light where something was picked.
    pub fn greet(&mut self, p: Vec3) {
        let on = p + self.eye.view * (1.05 - p.dot(self.eye.view));
        self.add(Mote { look: Look::Star, size: 0.05, grow: -0.05, life: 0.5, front: true, glow: 0.0, color: tint(0xffffff, 0.9), ..mote(Way::Drift, on) });
    }

    /// Tap the glass: ripples, and whatever is near takes fright.
    /// Takes picture pixels; false if the tap missed the globe.
    pub fn tap(&mut self, px: f32, py: f32, sim: &mut Sim) -> bool {
        let level = Self::level_y(sim);
        let Some((at, wet)) = self.look(px, py, level) else { return false };
        if wet {
            self.ripples.push((vec2(at.x, at.z), 0.0, 1.0));
            self.splash(at, 9, 1.0);
        }
        // Sparks and a ring on the glass itself.
        let q = vec2(px - MID_X, MID_Y - py) / RS;
        let on = self.eye.right * q.x + self.eye.up * q.y + self.eye.view * 1.05;
        for (size, life) in [(0.16, 0.55), (0.10, 0.40)] {
            self.add(Mote { look: Look::Ring, size: 0.015, grow: size, life, front: true, glow: 0.0, color: tint(0xffffff, 0.8), ..mote(Way::Drift, on) });
        }
        for i in 0..8 {
            let a = i as f32 / 8.0 * TAU + self.rng.range(-0.2, 0.2);
            let v = (self.eye.right * a.cos() + self.eye.up * a.sin()) * self.rng.range(0.16, 0.34);
            let size = self.rng.range(0.012, 0.024);
            self.add(Mote { look: Look::Star, v, size, grow: -size, life: 0.6, front: true, glow: 0.0, color: tint(0xffffff, 0.9), turn: a, ..mote(Way::Drift, on) });
        }
        let (x, y, z) = (at.x * R + C, at.z * R + C, at.y * RZ + CZ);
        let scare = |id: f64, pos: &[f32; 3], vel: &mut [f32; 3], sleep: &mut f32| -> bool {
            let nerve = Nature::of(id).nerve();
            let d = [pos[0] - x, pos[1] - y, (pos[2] - z) * 0.5];
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1.0);
            if l < 70.0 {
                *sleep = -2.0; // wide awake for a few seconds
                for (v, d) in vel.iter_mut().zip(d) {
                    *v += d / l * (70.0 - l) * 1.1 * nerve;
                }
            }
            l < 70.0
        };
        // Most dislike it. The curious come over to see who is there.
        for k in &mut sim.krill {
            if scare(k.lifespan, &k.pos, &mut k.vel, &mut k.sleep) {
                k.temper.knock(Nature::of(k.lifespan));
            }
        }
        for b in &mut sim.bugs {
            if scare(b.lifespan, &b.pos, &mut b.vel, &mut b.sleep) {
                b.temper.knock(Nature::of(b.lifespan));
            }
        }
        true
    }

    /// Let a treat fall into the globe at a picture point. False if it missed.
    pub fn toss(&mut self, px: f32, py: f32, treat: Treat, sim: &Sim) -> bool {
        let Some(q) = self.ground(px, py) else { return false };
        let level = Self::level_y(sim);
        let wet = self.floor(vec3(q.x, 0.0, q.y)) < level - 0.02;
        let p = vec3(q.x, level.max(self.floor(vec3(q.x, 0.0, q.y))) + 0.22, q.y);
        let p = p.clamp_length_max(0.90);
        self.morsels.push(Morsel { treat, p, bites: 4, age: 0.0, wet });
        true
    }
    /// The spot of the nearest treat that an animal can smell and reach.
    fn smell(&self, pos: [f32; 3], wet: bool) -> Option<[f32; 3]> {
        let spot = |m: &Morsel| [m.p.x * R + C, m.p.z * R + C, m.p.y * RZ + CZ];
        let far = |s: &[f32; 3]| (s[0] - pos[0]).hypot(s[1] - pos[1]);
        self.morsels.iter().filter(|m| m.wet == wet).map(spot).filter(|s| far(s) < SCENT).min_by(|a, b| far(a).total_cmp(&far(b)))
    }
    /// Treats sink, get eaten, and dissolve in the end.
    fn serve(&mut self, sim: &mut Sim, dt: f32) {
        let mut morsels = std::mem::take(&mut self.morsels);
        let level = Self::level_y(sim);
        morsels.retain_mut(|m| {
            m.age += dt;
            let rest = self.floor(m.p) + 0.012;
            let was = m.p.y;
            m.p.y = (m.p.y - dt * if m.p.y < level { 0.075 } else { 0.5 }).max(rest);
            if was > level && m.p.y <= level && m.wet {
                self.splash(vec3(m.p.x, level, m.p.z), 5, 0.6);
                self.ripples.push((vec2(m.p.x, m.p.z), 0.0, 0.8));
            }
            let near = |p: [f32; 3], on: bool| on && to_globe(p).distance(m.p) < 0.085;
            let eager = |t: f64| t < 0.35 || m.age > 1.5;
            let guest = if m.wet {
                sim.krill.iter().find(|k| near(k.pos, k.placed && k.sleep < 0.4) && eager(k.temper.buzz.abs())).map(|k| k.lifespan)
            } else {
                sim.bugs.iter().find(|b| near(b.pos, b.placed && b.kind != BugKind::Perch && !b.errand.below && b.sleep < 0.4) && eager(b.temper.buzz.abs())).map(|b| b.lifespan)
            };
            if let Some(id) = guest.filter(|_| m.age > 0.6) {
                // One mouthful at a time, so that others get their share.
                self.treat(id, m.treat, sim);
                m.bites -= 1;
                m.age = m.age.min(FRESH - 8.0) - 0.4;
                let away = |v: &mut [f32; 3], p: [f32; 3]| {
                    let d = (to_globe(p) - m.p).normalize_or_zero();
                    (v[0], v[1]) = (v[0] + d.x * 46.0, v[1] + d.z * 46.0);
                };
                sim.krill.iter_mut().filter(|k| k.lifespan == id).for_each(|k| away(&mut k.vel, k.pos));
                sim.bugs.iter_mut().filter(|b| b.lifespan == id).for_each(|b| away(&mut b.vel, b.pos));
            }
            m.bites > 0 && m.age < FRESH
        });
        self.morsels = morsels;
    }
    /// One animal eats a treat, and shows what it thinks of it.
    pub fn treat(&mut self, id: f64, treat: Treat, sim: &mut Sim) -> Option<bool> {
        let liked = sim.feed(id, treat)?;
        let pos = sim.krill.iter().find(|k| k.lifespan == id).map(|k| k.pos).or_else(|| sim.bugs.iter().find(|b| b.lifespan == id).map(|b| b.pos))?;
        let at = to_globe(pos) + Vec3::Y * 0.04;
        for i in 0..if liked { 5 } else { 1 } {
            let v = self.eye.right * self.rng.range(-0.05, 0.05) + Vec3::Y * self.rng.range(0.05, 0.11);
            let look = if liked { Look::Heart } else { Look::Cloud };
            let color = if liked { tint([0xef6a5b, 0xf28a73, 0xe5566d][i % 3], 1.0) } else { tint(0x93a2ac, 1.0) };
            let life = 1.5 + 0.2 * i as f32 + self.rng.f() * 0.4;
            self.add(Mote { look, v, size: if liked { 0.014 } else { 0.022 }, grow: 0.004, life, color, ..mote(Way::Drift, at) });
        }
        for _ in 0..6 {
            let v = vec3(self.rng.range(-0.06, 0.06), self.rng.range(0.0, 0.05), self.rng.range(-0.06, 0.06));
            self.add(Mote { look: Look::Drop, v, size: 0.0045, life: 0.9, color: tint(treat.colour(), 1.0), ..mote(Way::Drift, at - Vec3::Y * 0.03) });
        }
        Some(liked)
    }

    fn add(&mut self, m: Mote) {
        if self.motes.len() < MOST {
            self.motes.push(m);
        }
    }
    fn splash(&mut self, at: Vec3, n: usize, strength: f32) {
        for _ in 0..n {
            let a = self.rng.f() * TAU;
            let out = self.rng.range(0.03, 0.13) * strength;
            let v = vec3(a.cos() * out, self.rng.range(0.16, 0.42) * strength.sqrt(), a.sin() * out);
            let size = self.rng.range(0.004, 0.009);
            self.add(Mote { look: Look::Drop, v, size, life: 1.6, color: tint(0xdff3f5, 0.95), ..mote(Way::Splash, at + Vec3::Y * 0.006) });
        }
    }

    pub fn flourish(&mut self, f: Flourish, sim: &Sim) {
        let level = Self::level_y(sim);
        for i in 0..match f {
            Flourish::Hatch => 46,
            Flourish::Skim => 60,
            Flourish::Prune => 54,
        } {
            let q = self.land.anywhere(&mut self.rng);
            let p = vec3(q.x, self.floor(vec3(q.x, 0.0, q.y)), q.y);
            if p.length() > 0.92 {
                continue;
            }
            let wet = p.y < level - 0.05;
            let size = self.rng.range(0.010, 0.022);
            match f {
                Flourish::Hatch if wet => {
                    let at = p + Vec3::Y * 0.03;
                    let v = Vec3::Y * self.rng.range(0.05, 0.14);
                    let color = if i % 2 == 0 { tint(0xd98a6c, 1.0) } else { tint(0xe9cf8a, 1.0) };
                    let life = self.rng.range(1.0, 2.4);
                    self.add(Mote { look: Look::Star, v, size: size * 1.4, grow: -size, life, glow: 0.75, spin: 1.2, color, ..mote(Way::Drift, at) });
                    self.bubble(at);
                }
                Flourish::Skim if wet => {
                    let at = vec3(q.x, level + 0.01, q.y);
                    if at.length() < 0.9 {
                        self.ripples.push((q, 0.2, 0.5));
                        let v = vec3(-q.x * 0.1, self.rng.range(0.25, 0.5), -q.y * 0.1);
                        self.add(Mote { look: Look::Drop, v, size: size * 0.6, life: 2.0, color: tint(0x84963e, 0.95), ..mote(Way::Splash, at) });
                    }
                }
                Flourish::Prune if !wet => {
                    let v = vec3(self.rng.range(-0.1, 0.1), self.rng.range(0.10, 0.28), self.rng.range(-0.1, 0.1));
                    let (turn, spin) = (self.rng.f() * TAU, self.rng.range(-3.0, 3.0));
                    let color = if i % 2 == 0 { tint(0x8ba65a, 1.0) } else { tint(0x5c8250, 1.0) };
                    self.add(Mote { look: Look::Leaf, v, size: size * 1.2, life: 4.0, turn, spin, color, ..mote(Way::Flutter, p + Vec3::Y * 0.08) });
                }
                _ => (),
            }
        }
    }

    fn bubble(&mut self, at: Vec3) {
        let size = self.rng.range(0.005, 0.015) * if self.rng.f() > 0.85 { 1.6 } else { 1.0 };
        let v = Vec3::Y * self.rng.range(0.13, 0.22);
        self.add(Mote { look: Look::Bubble, v, size, life: 12.0, color: tint(0xffffff, 0.85), turn: self.rng_turn(), ..mote(Way::Bubble, at) });
    }
    fn rng_turn(&self) -> f32 {
        (self.time * 91.7).fract() * TAU
    }

    /// `dt` is real seconds; `speed` is the time-lapse factor.
    pub fn animate(&mut self, sim: &mut Sim, dt: f32, speed: f32) {
        self.time += dt;
        let level = Self::level(sim);
        self.pond_top = level;
        // At high speed the lamp would strobe, so ease towards the daily mean.
        let target = if speed > 3.0 { sim.ctl.light * (0.4 + 0.6 * sim.ctl.day_len) } else { sim.light_now } as f32;
        self.glow += (target - self.glow) * (dt * 1.8).min(1.0);

        // Plants swell and shrink gently, whatever the ecosystem does.
        let weed = (sim.weed as f32 / 20.0).min(1.6);
        let want = [
            (sim.fern as f32 / 9.0).min(1.7).sqrt(),
            weed.sqrt().min(1.2),
            (weed * 1.6).min(1.08),
            (sim.moss as f32 / 20.0).min(1.0),
            (sim.moss as f32 / 20.0).min(1.0) * smooth(0.15, 0.35, sim.moisture() as f32) * 0.58,
            (sim.litter as f32 / 4.5).min(1.1),
        ];
        let ease = if self.time <= dt * 1.5 { 1.0 } else { (dt * 1.2).min(1.0) };
        for (g, w) in self.grown.iter_mut().zip(want) {
            *g += (w - *g) * ease;
        }

        let mut rng = self.rng.clone();
        let hunts = self.hunts(sim, speed);
        let gasping = sim.oxygen() < 0.4;
        // In time-lapse the nights flash by, so everyone stays up.
        let naps = speed < 4.0;
        let beds: Vec<bool> = sim.krill.iter().map(|k| naps && !gasping && (sim.bedtime(false, k.lifespan) || k.temper.buzz < -0.45)).collect();
        for (k, bed) in sim.krill.iter_mut().zip(beds) {
            let goal = bed as u8 as f32;
            k.sleep = if k.placed { k.sleep + (goal - k.sleep).clamp(-dt * 0.7, dt * 0.5) } else { goal };
            let urge = hunts.iter().find(|h| h.prey == k.lifespan).and_then(|h| h.flight(k.pos, 34.0));
            self.swim(k, level, gasping, 1.0, urge, dt, &mut rng);
        }
        self.scraps = sim.litter as f32;
        let site = self.land.nest.as_ref().map(|n| n.angle);
        if site != self.nest_was {
            // The nest has had to move: everyone out, and start again.
            if self.nest_was.is_some() {
                self.dug = 3.0;
                sim.bugs.iter_mut().for_each(|b| b.errand = Errand::default());
            }
            self.nest_was = site;
        }
        if let Some(n) = &self.land.nest {
            self.dug = self.dug.max(n.front().1 as f32);
        }
        if self.time <= dt * 1.5 {
            // What was dug before is there from the start.
            if let Some(n) = self.land.nest.clone() {
                (0..self.dug as usize).for_each(|e| self.open_up(&n, e));
            }
        }
        // Cold makes insects sluggish.
        let vigour = ((sim.temp as f32 - 6.0) / 14.0).clamp(0.15, 1.2);
        let beds: Vec<bool> = sim.bugs.iter().map(|b| naps && (sim.bedtime(b.kind == BugKind::Firefly, b.lifespan) || b.temper.buzz < -0.45)).collect();
        for (b, bed) in sim.bugs.iter_mut().zip(beds) {
            let hunt = hunts.iter().find(|h| h.hunter == b.lifespan);
            if b.kind == BugKind::Perch {
                let goal = (bed && !gasping && hunt.is_none()) as u8 as f32;
                b.sleep = if b.placed { b.sleep + (goal - b.sleep).clamp(-dt * 0.7, dt * 0.5) } else { goal };
                let mut fish = b.as_swimmer();
                self.swim(&mut fish, level, gasping, 1.8, hunt.map(|h| h.approach(b.pos, 30.0)), dt, &mut rng);
                (b.pos, b.vel, b.phase, b.placed) = (fish.pos, fish.vel, fish.phase, fish.placed);
                continue;
            }
            let loaded = b.errand.load && b.errand.below;
            // The last half second of a spider's hunt is one leap.
            b.errand.leap = hunt.filter(|h| b.kind == BugKind::Spider && h.left < 0.5 && h.apart() < 40.0).map_or(0.0, |h| 1.0 - h.left / 0.5);
            let urge = hunt.map(|h| h.approach(b.pos, 15.0)).or_else(|| hunts.iter().find(|h| h.prey == b.lifespan).and_then(|h| h.flight(b.pos, 9.0)));
            self.roam(b, level, vigour, bed, urge, dt, &mut rng);
            if b.kind == BugKind::Ant && b.placed {
                let p = to_globe(b.pos);
                if !b.errand.below && b.sleep < 0.5 {
                    self.burrows.dig_top(vec2(p.x, p.z), 0.0075);
                }
                if loaded && !b.errand.load && at_glass(p) {
                    // The leaf is broken up, and its goodness goes into the soil.
                    for i in 0..4 {
                        let v = vec3(rng.range(-0.02, 0.02), rng.range(0.012, 0.04), rng.range(-0.02, 0.02));
                        let color = tint([0xe9c46a, 0x9fc08a][i % 2], 1.0);
                        self.add(Mote { look: Look::Star, v, size: 0.007, grow: 0.007, life: 1.6, color, ..mote(Way::Drift, p.normalize() * 0.990) });
                    }
                }
            }
        }
        self.dig(sim, dt);
        self.burrows.crumble(dt);
        // Sodden soil fills the tunnels, from the bottom up.
        let damp = sim.moisture() as f32;
        let full = Self::level_y(sim);
        let want = -0.70 + (full + 0.70) * smooth(0.52, 0.90, damp) + 0.34 * smooth(0.76, 0.96, damp);
        self.flood += (want - self.flood).clamp(-dt * 0.05, dt * 0.05);
        if self.time <= dt * 1.5 {
            self.flood = want;
        }
        self.serve(sim, dt);
        self.rng = rng;
        self.turn_heads(sim, dt);
        self.breathe(sim, dt);
        self.drift(sim, dt);
        for d in &mut self.beads {
            d.fall += dt * (0.015 + d.size * 0.045);
            if d.fall > 1.0 {
                *d = Bead { around: self.rng.f(), fall: 0.0, size: self.rng.f() };
            }
        }
    }

    /// Every hunt that is on, with how long it has left to run on this screen.
    /// Tells the hunters whose quarry is out of reach.
    fn hunts(&self, sim: &mut Sim, speed: f32) -> Vec<Hunt> {
        let mut all = vec![];
        for i in 0..sim.bugs.len() {
            let (b, c) = (&sim.bugs[i], sim.bugs[i].chase);
            if !b.placed || c.quarry == 0.0 {
                continue;
            }
            let prey = if b.kind == BugKind::Perch {
                sim.krill.iter().find(|k| k.lifespan == c.quarry && k.placed).map(|k| k.pos)
            } else {
                sim.bugs.iter().find(|b| b.lifespan == c.quarry && b.placed).map(|b| b.pos)
            };
            let Some(to) = prey else { continue };
            let left = c.left.max(0.0) as f32 * crate::ui::DAY_SECONDS as f32 / speed.max(0.1) * speed.sqrt().min(1.8);
            let h = Hunt { hunter: b.lifespan, prey: c.quarry, from: b.pos, to, left };
            // In time-lapse nobody could cross the globe in time, so let it be.
            sim.bugs[i].chase.far = speed < 4.0 && h.apart() > 22.0;
            all.push(h);
        }
        all
    }

    /// Move one swimmer. `room` is how much water it needs around it, beside a
    /// krill, and `urge` is where it must go if it is hunting or hunted.
    #[allow(clippy::too_many_arguments)]
    fn swim(&self, k: &mut Krill, level: f32, gasping: bool, room: f32, urge: Option<[f32; 3]>, dt: f32, rng: &mut Rng) {
        let free = |p: [f32; 3]| inside(p, 0.92) && p[2] < level - 3.2 * room && self.land.h(p[0], p[1]) < p[2] - 3.0 * room;
        if !k.placed {
            for _ in 0..300 {
                let (x, y) = (rng.range(0.0, SPAN), rng.range(0.0, SPAN));
                let p = [x, y, rng.range(60.0, level - 5.0)];
                if free(p) {
                    k.pos = p;
                    k.placed = true;
                    break;
                }
            }
            return;
        }
        let sleep = k.sleep.max(0.0);
        k.phase += dt * (3.0 + (k.vel[0].abs() + k.vel[1].abs()) * 0.17) * (1.0 - 0.9 * sleep);
        // Each krill glides along at its own changing pace, a little quicker now
        // and then, and rises to gasp when air is short.
        let own = k.lifespan as f32;
        let nature = Nature::of(k.lifespan);
        let spirit = spirited(&k.temper, nature);
        let pace = (13.0 + 9.0 * noise(own * 3.0, self.time * 0.14)) * spirit.min(1.5);
        let restless = if nature == Nature::Playful || k.temper.buzz > 0.3 { 0.14 } else { 0.0 };
        let dart = 1.0 + 0.6 * (1.0 - sleep) * smooth(0.70 - restless, 0.95 - restless, noise(own * 5.0 + 40.0, self.time * 0.3));
        let speed = pace * dart * if gasping { 0.5 } else { 1.0 } * (1.0 - 0.95 * sleep);
        let a = (noise(own * 7.0, self.time * 0.08) * 3.0 + own) * TAU;
        let lift = if gasping { (level - 4.0 - k.pos[2]) * 1.2 } else { (noise(own * 9.0, self.time * 0.16) - 0.5) * 24.0 };
        let mut want = [a.cos() * speed, a.sin() * speed, lift];
        if let Some(s) = self.smell(k.pos, true).filter(|_| !gasping && sleep < 0.3) {
            let d = [0, 1, 2].map(|i| s[i] + if i == 2 { 4.0 } else { 0.0 } - k.pos[i]);
            let far = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1.0);
            want = d.map(|v| v / far * (far * 2.0).min(28.0));
        }
        if let Some(u) = urge {
            want = u;
        }
        // Turn back towards open water before reaching the glass or the bank.
        let ahead = [0, 1, 2].map(|i| k.pos[i] + k.vel[i] * 0.7);
        let meant = [0, 1, 2].map(|i| k.pos[i] + want[i] * 0.4);
        if !free(ahead) || !free(meant) {
            let pool = self.land.pool * R + C;
            let home = vec2(pool.x + 24.0 * a.sin() - k.pos[0], pool.y + 24.0 * a.cos() - k.pos[1]).normalize_or_zero();
            let going = vec2(k.vel[0], k.vel[1]).normalize_or_zero();
            // Look all round, and take the clear way that best suits both
            // where it would like to be and the way it is already going.
            let mut best = (-9.0, home, (level - 18.0 - k.pos[2]) / 12.0);
            for i in 0..16 {
                let d = Vec2::from_angle(i as f32 / 16.0 * TAU);
                for climb in [0.0, 0.7, -0.7] {
                    let clear = |far: f32| free([k.pos[0] + d.x * far, k.pos[1] + d.y * far, k.pos[2] + climb * far]);
                    let score = d.dot(home) + d.dot(going) * 0.9 - f32::abs(climb) * 0.2 + if clear(16.0) { 0.8 } else { 0.0 };
                    if score > best.0 && clear(2.0) && clear(5.0) && clear(10.0) {
                        best = (score, d, climb);
                    }
                }
            }
            want = [best.1.x * speed, best.1.y * speed, (best.2 * speed).clamp(-24.0, 24.0)];
            if best.0 < -8.0 && free([k.pos[0], k.pos[1], k.pos[2] + 3.0]) {
                // Boxed in on every side, so the way out is up.
                want = [best.1.x * 3.0, best.1.y * 3.0, 24.0];
            }
        }
        // Sleepers sink to a resting place just off the bottom, and hang there.
        let bed = self.land.h(k.pos[0], k.pos[1]) + 6.0 * room + 12.0 * (own * 3.3).fract();
        want[2] += (((bed - k.pos[2]) * 0.5).clamp(-13.0, 13.0) - want[2]) * sleep;
        for i in 0..3 {
            k.vel[i] += (want[i] - k.vel[i]) * (dt * if urge.is_some() { 6.0 } else { 1.7 }).min(1.0);
        }
        // The whole step if it can, or else slide along what is in the way.
        let whole = [0, 1, 2].map(|i| k.pos[i] + k.vel[i] * dt);
        if free(whole) {
            k.pos = whole;
        } else {
            let mut slid = false;
            for i in 0..3 {
                let mut p = k.pos;
                p[i] += k.vel[i] * dt;
                if free(p) {
                    k.pos = p;
                    slid = true;
                } else {
                    k.vel[i] *= -0.3;
                }
            }
            // Wedged: take the first way out, trying a new one each time.
            if !slid {
                let (s, c) = (self.time * 37.0 + own).sin_cos();
                let up = (self.time * 23.0).sin();
                let p = [k.pos[0] + c * 0.6, k.pos[1] + s * 0.6, k.pos[2] + up * 0.5];
                if free(p) {
                    k.pos = p;
                    k.vel = [c * 18.0, s * 18.0, up * 12.0];
                }
            }
        }
        // Left in the shallows by a falling pond: wriggle back to deeper water.
        if !free(k.pos) {
            let home = match self.land.block_at(k.pos[0], k.pos[1]) {
                Some((x, y)) => [k.pos[0] - x + 0.1, k.pos[1] - y],
                None => {
                    let pool = self.land.pool * R + C;
                    let (x, y) = self.land.refuge(k.pos[0], k.pos[1], |h| h < level - 12.0).filter(|p| (p.0 - k.pos[0]).hypot(p.1 - k.pos[1]) > 1.0).unwrap_or((pool.x, pool.y));
                    [x - k.pos[0], y - k.pos[1]]
                }
            };
            let far = home[0].hypot(home[1]).max(1.0);
            for i in 0..2 {
                k.pos[i] += home[i] / far * 22.0 * dt;
            }
            if k.pos[2] < self.land.h(k.pos[0], k.pos[1]) + 3.2 {
                k.pos[2] += 60.0 * dt;
            }
        }
        // The pond may have dropped; sink with it rather than sit in the air.
        k.pos[2] += (k.pos[2].min(level - 3.5 * room) - k.pos[2]) * (dt * 6.0).min(1.0);
        k.pos[2] = k.pos[2].min(level - 0.5);
    }

    #[allow(clippy::too_many_arguments)]
    fn roam(&self, b: &mut Bug, level: f32, vigour: f32, bedtime: bool, urge: Option<[f32; 3]>, dt: f32, rng: &mut Rng) {
        let flies = b.kind == BugKind::Firefly;
        let ant = b.kind == BugKind::Ant;
        if let Some(nest) = self.land.nest.as_ref().filter(|_| ant) {
            if !b.placed {
                // New ants start out in the nest.
                let open: Vec<usize> = Nest::rooms().filter(|r| Nest::open(*r, self.dug as usize) && self.dry(nest, *r)).collect();
                let room = open.get((rng.f() * open.len() as f32) as usize).copied().unwrap_or(nest.front().0);
                b.errand = Errand { below: true, from: room, goal: room, wait: rng.range(0.0, 4.0), ..Default::default() };
                b.pos = to_creature(nest.room(room));
                b.placed = true;
            }
            if b.errand.below {
                return self.tunnel(b, nest, vigour, bedtime, dt, rng);
            }
        }
        let free = |p: [f32; 3]| {
            let g = self.land.h(p[0], p[1]);
            if flies {
                p[2] > g.max(level) + 4.0 && p[2] < 205.0 && inside(p, 0.86)
            } else {
                g > level + 1.0 && !self.land.stony(p[0], p[1]) && inside([p[0], p[1], g + 4.0], 0.93)
            }
        };
        if !b.placed {
            for _ in 0..300 {
                let (x, y) = (rng.range(0.0, SPAN), rng.range(0.0, SPAN));
                let g = self.land.h(x, y);
                let p = [x, y, if flies { g + rng.range(6.0, 34.0) } else { g }];
                if self.land.earthy(x, y) && free(p) {
                    b.pos = p;
                    b.placed = true;
                    break;
                }
            }
            return;
        }
        let own = b.lifespan as f32;
        let a = (noise(own * 7.0, b.phase * if flies { 0.35 } else { 0.22 }) * 3.0 + own) * TAU;
        // Beetles walk a little, then stop to chew.
        let sleep = b.sleep.max(0.0);
        let spirit = spirited(&b.temper, Nature::of(b.lifespan));
        let pace = vigour * spirit * match b.kind {
            BugKind::Firefly => 14.0,
            BugKind::Ant => 6.0,
            // A spider waits and watches, then goes in short quick runs.
            BugKind::Spider => 13.0 * smooth(0.56, 0.62, noise(own, b.phase * 0.9)),
            _ => if noise(own, b.phase * 0.4) > 0.45 { 5.0 } else { 0.0 },
        };
        b.phase += dt * vigour * (1.0 - sleep);
        let mut want = [a.cos() * pace, a.sin() * pace, 0.0];
        if flies {
            let home = self.land.h(b.pos[0], b.pos[1]).max(level) + 10.0 + noise(own * 3.0, b.phase * 0.25) * 40.0;
            want[2] = (home - b.pos[2]) * 0.8 + (b.phase * 3.0).sin() * 4.0;
            // Stay mostly over the bank.
            if !self.land.earthy(b.pos[0], b.pos[1]) {
                want[0] -= 5.0;
                want[1] -= 3.0;
            }
        }
        if let Some(nest) = self.land.nest.as_ref().filter(|_| ant) {
            let way = self.errand(b, nest, bedtime && b.sleep >= 0.0, dt, rng);
            if b.errand.below {
                return;
            }
            let pace = 6.2 * vigour * spirit.clamp(0.6, 1.6) * if b.errand.load { 0.8 } else { 1.0 };
            want = [way.x * pace, way.y * pace, 0.0];
        }
        let treat = self.smell(b.pos, false).filter(|_| sleep < 0.3);
        if let Some(s) = treat {
            let d = [s[0] - b.pos[0], s[1] - b.pos[1], s[2] + 6.0 - b.pos[2]];
            let far = d[0].hypot(d[1]).max(1.0);
            let pace = (far * 1.8).min(if flies { 24.0 } else if ant { 9.0 } else { 13.0 }) * vigour;
            want = [d[0] / far * pace, d[1] / far * pace, if flies { d[2] * 1.2 } else { 0.0 }];
        }
        if let Some(u) = urge.filter(|_| sleep < 0.5) {
            want = [u[0], u[1], 0.0];
        }
        let mut goal = 0.0;
        let mut drowse = 0.5;
        if treat.is_some() && b.sleep <= 0.0 {
            // Nothing puts off bedtime like a treat.
        } else if ant && self.land.nest.is_some() {
            // It sleeps when it gets home.
        } else if bedtime && b.sleep >= 0.0 && b.chase.quarry == 0.0 {
            // Off to bed: in a castle if there is one, or else beetles go under
            // the nearest fern and fireflies up on one.
            goal = 1.0;
            let spot = self.perch(b, flies);
            let d = [spot[0] - b.pos[0], spot[1] - b.pos[1], if flies { spot[2] - b.pos[2] } else { 0.0 }];
            let far = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let pace = (far * 1.6).min(if flies { 26.0 } else { 9.0 }) * (1.0 - sleep * 0.8);
            want = d.map(|v| v / far.max(0.1) * pace);
            // It nods off wherever it is if it cannot get there.
            if far > 3.0 {
                drowse = 0.04;
            }
        }
        b.sleep += (goal - b.sleep).clamp(-dt * 0.7, dt * drowse);
        for i in 0..3 {
            b.vel[i] += (want[i] - b.vel[i]) * (dt * if ant || urge.is_some() { 6.0 } else { 2.5 }).min(1.0);
        }
        for i in 0..if flies { 3 } else { 2 } {
            let mut p = b.pos;
            p[i] += b.vel[i] * dt;
            if free(p) {
                b.pos = p;
            } else {
                b.vel[i] *= -0.8;
                b.phase += 0.15;
                if b.errand.swerve.abs() < 0.3 {
                    b.errand.swerve = if rng.f() < 0.5 { 1.7 } else { -1.7 };
                }
            }
        }
        // Something has just been set down on it: scramble clear.
        if let Some((x, y)) = self.land.block_at(b.pos[0], b.pos[1]) {
            if flies {
                if b.pos[2] < self.land.h(b.pos[0], b.pos[1]) + 4.5 {
                    b.pos[2] += dt * 30.0;
                }
            } else {
                let (dx, dy) = (b.pos[0] - x + 0.1, b.pos[1] - y);
                let far = dx.hypot(dy).max(0.1);
                b.pos[0] += dx / far * dt * 12.0;
                b.pos[1] += dy / far * dt * 12.0;
            }
        }
        if !flies && self.land.h(b.pos[0], b.pos[1]) <= level + 1.0 {
            // The ground has sunk into the pond: paddle to the nearest shore.
            if let Some((x, y)) = self.land.refuge(b.pos[0], b.pos[1], |h| h > level + 3.0) {
                let (dx, dy) = (x - b.pos[0], y - b.pos[1]);
                let far = dx.hypot(dy).max(0.1);
                b.pos[0] += dx / far * dt * 16.0;
                b.pos[1] += dy / far * dt * 16.0;
            }
        }
        if flies && b.pos[2] < self.land.h(b.pos[0], b.pos[1]) + 4.0 {
            b.pos[2] += dt * 60.0; // a hill has risen beneath it
        }
        if !flies {
            let g = self.land.h(b.pos[0], b.pos[1]).max(level - 2.0);
            b.pos[2] += (g - b.pos[2]) * (dt * 8.0).min(1.0);
        } else if b.pos[2] < level + 4.0 {
            b.pos[2] += dt * 20.0; // the pond has risen beneath it
        }
    }

    /// Is this room of the nest free of water?
    fn dry(&self, nest: &Nest, room: usize) -> bool {
        nest.room(room).y > self.flood + 0.012
    }
    /// An ant in its nest, walking from room to room along the tunnels.
    fn tunnel(&self, b: &mut Bug, nest: &Nest, vigour: f32, bedtime: bool, dt: f32, rng: &mut Rng) {
        let dug = self.dug as usize;
        let dry = |r: usize| self.dry(nest, r);
        let e = &mut b.errand;
        // Any open room of one kind, or else a door.
        let some = |rng: &mut Rng, good: &dyn Fn(Use) -> bool| {
            let fit = |r: usize| Nest::kind(r) != Use::Door || nest.exit(r);
            let all: Vec<usize> = Nest::rooms().filter(|r| Nest::open(*r, dug) && good(Nest::kind(*r)) && fit(*r) && dry(*r)).collect();
            all.get((rng.f() * all.len() as f32) as usize).copied().unwrap_or(nest.front().0)
        };
        let door = |k: Use| k == Use::Door;
        let bed = bedtime && b.sleep >= 0.0;
        let snug = bed && e.edge.is_none() && e.from == e.goal && dry(e.from) && !door(Nest::kind(e.from));
        b.sleep += (snug as u8 as f32 - b.sleep).clamp(-dt * 0.7, dt * 0.5);
        let awake = 1.0 - b.sleep.max(0.0);
        let pace = 0.052 * vigour * spirited(&b.temper, Nature::of(b.lifespan)).clamp(0.6, 1.6) * if e.load { 0.8 } else { 1.0 };
        if let Some(edge) = e.edge {
            let (first, _) = Nest::ends(edge);
            let back = first != e.from;
            let place = |t: f32| nest.along(edge, if back { 1.0 - t } else { t });
            e.along = (e.along + pace * awake * dt / nest.length(edge).max(0.02)).min(1.0);
            b.phase += dt * vigour * awake;
            let (here, next) = (place(e.along), place((e.along + 0.08).min(1.0)));
            let was = place((e.along - 0.08).max(0.0));
            let d = (next - was).normalize_or_zero() * 5.0;
            b.vel = [d.x, d.z, d.y / TILT];
            // The smallest wobble, so that a file of ants is not a line.
            b.pos = to_creature(here + Vec3::Y * 0.0025 * (b.lifespan as f32 * 9.0).sin());
            if e.along >= 1.0 {
                (e.from, e.edge, e.along) = (Nest::other(edge, e.from), None, 0.0);
            }
            return;
        }
        if snug || b.sleep > 0.3 {
            return;
        }
        e.wait -= dt * vigour;
        if e.from == e.goal && e.wait <= 0.0 {
            if nest.exit(e.from) && !bed && !e.load {
                // Out into the open, to a plant it knows.
                (e.below, e.out) = (false, 0.0);
                let q = self.forage(nest.room(e.from), rng);
                e.aim = [q.x, q.y];
                return;
            }
            e.load = false;
            e.wait = rng.range(0.8, 3.0);
            e.goal = if bed {
                some(rng, &|k| matches!(k, Use::Rest | Use::Store | Use::Nursery))
            } else if self.scraps > 0.25 && rng.f() < 0.65 {
                some(rng, &door)
            } else {
                some(rng, &|k| k != Use::Turning)
            };
        } else if bed && door(Nest::kind(e.goal)) || !dry(e.goal) {
            e.goal = some(rng, &|k| !matches!(k, Use::Turning | Use::Door));
        } else if e.from != e.goal {
            e.edge = Nest::way(e.from, e.goal, dug, dry).or_else(|| Nest::way(e.from, e.goal, dug, |_| true));
            if e.edge.is_none() {
                e.goal = e.from;
            }
        }
    }
    /// Where an ant goes to look for fallen leaves: near a plant, mostly one
    /// close to its door, so that trails form.
    fn forage(&self, door: Vec3, rng: &mut Rng) -> Vec2 {
        let from = vec2(door.x, door.z);
        let mut near: Vec<Vec2> = self.land.ferns.iter().map(|f| f.0).chain(self.land.shrooms.iter().copied()).filter(|q| q.distance(from) > 0.09).collect();
        near.sort_by(|a, b| a.distance(from).total_cmp(&b.distance(from)));
        near.truncate(6);
        let q = near.get((rng.f() * near.len() as f32) as usize).copied().unwrap_or(from * 0.7);
        let off = Vec2::from_angle(rng.f() * TAU) * rng.range(0.035, 0.07);
        q + off
    }
    /// The way an ant out in the open wants to walk. It goes to its plant, picks
    /// up a piece of leaf, and takes it home; at a door it goes below.
    fn errand(&self, b: &mut Bug, nest: &Nest, bedtime: bool, dt: f32, rng: &mut Rng) -> Vec2 {
        let here = vec2((b.pos[0] - C) / R, (b.pos[1] - C) / R);
        let (room, at) = nest.doors().filter(|(r, _)| Nest::open(*r, self.dug as usize)).min_by(|a, b| vec2(a.1.x, a.1.z).distance(here).total_cmp(&vec2(b.1.x, b.1.z).distance(here))).unwrap();
        let e = &mut b.errand;
        e.out += dt;
        // Home with a leaf, to bed, or because it cannot find its plant.
        let home = e.load || bedtime || e.out > 50.0;
        let aim = if home { vec2(at.x, at.z) } else { vec2(e.aim[0], e.aim[1]) };
        let d = aim - here;
        if home && (d.length() < 0.014 || e.out > 110.0) {
            *e = Errand { below: true, from: room, goal: room, load: e.load, wait: 0.0, ..Default::default() };
            if e.load {
                let dug = self.dug as usize;
                let all: Vec<usize> = Nest::rooms().filter(|r| Nest::open(*r, dug) && Nest::kind(*r) == Use::Store && self.dry(nest, *r)).collect();
                e.goal = all.get((rng.f() * all.len() as f32) as usize).copied().unwrap_or(room);
            }
            return Vec2::ZERO;
        }
        if !home && d.length() < 0.016 {
            if self.scraps > 0.2 {
                e.load = true;
            } else {
                let q = self.forage(at, rng);
                e.aim = [q.x, q.y];
            }
        }
        // Weave a little, and go round what is in the way.
        e.swerve -= e.swerve * (dt * 0.9).min(1.0);
        let weave = (b.phase * 1.3 + b.lifespan as f32 * 9.0).sin() * 0.35 * smooth(0.03, 0.12, d.length());
        d.normalize_or_zero().rotate(Vec2::from_angle(weave + e.swerve))
    }
    /// The ants dig more of the nest, and keep open what there is.
    fn dig(&mut self, sim: &Sim, dt: f32) {
        let ants = sim.bugs.iter().filter(|b| b.kind == BugKind::Ant).count() as f32;
        let Some(nest) = self.land.nest.clone() else { return };
        let most = if ants == 0.0 { 0.0 } else { (5.0 + ants).min(EDGES as f32) };
        let step = if self.dug < most { ants.sqrt() * 0.022 } else { -0.02 };
        self.dug = (self.dug + step * dt).clamp(nest.front().1 as f32, most.max(self.dug));
        if ants == 0.0 {
            return;
        }
        // One tunnel at a time is enough, as they close so slowly.
        self.tidy = (self.tidy + 1) % (self.dug as usize + 1);
        self.open_up(&nest, self.tidy);
    }
    fn open_up(&mut self, nest: &Nest, edge: usize) {
        if edge >= EDGES {
            return;
        }
        let done = (self.dug - edge as f32).clamp(0.0, 1.0);
        let steps = (nest.length(edge) / 0.007).ceil() as usize;
        for i in 0..=(steps as f32 * done) as usize {
            let p = nest.along(edge, i as f32 / steps as f32);
            if at_glass(p) {
                self.burrows.dig_glass(p + Vec3::Y * 0.006, 0.0115 + 0.0025 * noise(i as f32 * 0.4, edge as f32 * 7.0));
            }
        }
        if done >= 1.0 {
            let (a, b) = Nest::ends(edge);
            for (room, r) in [(a, Nest::size(a)), (b, Nest::size(b))].into_iter().filter(|r| r.1 > 0.0) {
                // A low vault: flat below, round above.
                let p = nest.room(room);
                let along = vec3(-p.z, 0.0, p.x).normalize();
                for i in -4..=4 {
                    let k = i as f32 / 4.0;
                    let tall = r * 0.62 * (1.0 - 0.55 * k * k);
                    self.burrows.dig_glass(p + along * k * r * 1.25 + Vec3::Y * (tall - 0.008), tall.max(0.010));
                }
            }
        }
    }

    /// The castle an insect has chosen as its bedroom, and its gate.
    fn lodging(&self, b: &Bug) -> Option<(usize, Vec2)> {
        let own = (b.lifespan * 5.3).fract();
        if !matches!(b.kind, BugKind::Beetle | BugKind::Firefly) || own > 0.75 {
            return None; // some like to sleep rough
        }
        let dry = |t: &Trinket| t.item == Item::Castle && self.land.base(t.at) > (self.pond_top - CZ) / RZ;
        let halls: Vec<usize> = (0..self.land.trinkets.len()).filter(|i| dry(&self.land.trinkets[*i])).collect();
        let i = *halls.get((own * 40.0) as usize % halls.len().max(1))?;
        let t = &self.land.trinkets[i];
        Some((i, t.at + vec2(t.turn.sin(), t.turn.cos()) * (t.item.info().foot + 0.012)))
    }
    /// How far an insect has gone in through the gate, and which castle it is.
    fn indoors(&self, b: &Bug) -> Option<(usize, Vec2, f32)> {
        let (i, gate) = self.lodging(b)?;
        let here = vec2((b.pos[0] - C) / R, (b.pos[1] - C) / R);
        (here.distance(gate) < 0.075 && b.sleep > 0.0).then(|| (i, gate, smooth(0.15, 0.85, b.sleep)))
    }
    /// How many insects are asleep in a castle.
    pub fn lodgers(&self, castle: usize, sim: &Sim) -> usize {
        sim.bugs.iter().filter(|b| self.indoors(b).is_some_and(|d| d.0 == castle && d.2 > 0.5)).count()
    }
    pub fn at_home(&self, b: &Bug) -> bool {
        self.indoors(b).is_some_and(|d| d.2 > 0.5)
    }

    /// Where an insect goes to sleep.
    fn perch(&self, b: &Bug, flies: bool) -> [f32; 3] {
        if let Some((_, q)) = self.lodging(b) {
            let g = self.land.base(q) * RZ + CZ;
            return [q.x * R + C, q.y * R + C, if flies { g + 5.5 } else { g }];
        }
        let mut ferns: Vec<_> = self.land.ferns.iter().filter(|f| !self.land.covered(f.0)).collect();
        // Only ferns have fronds to sit on.
        if flies && ferns.iter().any(|f| species::bank(f.0, f.1).0 == Form::Fern) {
            ferns.retain(|f| species::bank(f.0, f.1).0 == Form::Fern);
        }
        if ferns.is_empty() {
            return b.pos;
        }
        let own = b.lifespan as f32;
        let here = vec2((b.pos[0] - C) / R, (b.pos[1] - C) / R);
        let (q, size) = if flies {
            *ferns[(own * 37.0) as usize % ferns.len()]
        } else {
            **ferns.iter().min_by(|a, b| a.0.distance_squared(here).total_cmp(&b.0.distance_squared(here))).unwrap()
        };
        let size = species::bank(q, size).1;
        let a = own * 9.0;
        let frond = 0.205 * size * self.grown[0];
        let at = q + vec2(a.cos(), a.sin()) * if flies { frond * 0.5 } else { 0.05 + 0.03 * (own * 5.0).fract() };
        let up = if flies { frond * 0.54 + 0.012 } else { 0.0 };
        [at.x * R + C, at.y * R + C, (self.land.base(q) + up).max(self.land.base(at) + 0.036) * RZ + CZ]
    }

    /// Ease each creature's heading towards the way it is moving.
    fn turn_heads(&mut self, sim: &Sim, dt: f32) {
        let old = std::mem::take(&mut self.facing);
        let all = sim.krill.iter().map(|k| (k.lifespan, k.vel, 0.6)).chain(sim.bugs.iter().map(|b| (b.lifespan, b.vel, if b.errand.below { TILT } else { 0.25 })));
        for (n, (id, v, steep)) in all.enumerate() {
            let v = vec3(v[0], v[2] * steep, v[1]);
            // Usually the list has not changed, so look in the same place first.
            let was = old.get(n).filter(|o| o.0 == id).or_else(|| old.iter().find(|o| o.0 == id)).map(|o| o.1);
            let now = match was {
                None => v.try_normalize().unwrap_or(AHEAD),
                Some(w) if v.length() < 1.2 => w,
                Some(w) => {
                    let v = v.normalize();
                    // A creature that must turn right round does so sideways.
                    let v = if w.dot(v) < -0.95 { (v + w.cross(Vec3::Y) * 0.5).normalize() } else { v };
                    (w + (v - w) * (dt * 5.0).min(1.0)).try_normalize().unwrap_or(v)
                }
            };
            // Ants climb their tunnels as steeply as they like.
            let flat = if steep == TILT { 9.0 } else { vec2(now.x, now.z).length().max(0.35) };
            self.facing.push((id, vec3(now.x, now.y.clamp(-flat * 0.7, flat * 0.7), now.z).normalize()));
        }
    }

    /// Let go of new particles.
    fn breathe(&mut self, sim: &mut Sim, dt: f32) {
        let level = Self::level_y(sim);
        let dark = self.darkness();

        // Bubbles in a wavering column from the air stone.
        if self.rng.f() < sim.ctl.pump as f32 * dt * 34.0 {
            let at = vec3(0.53 + self.rng.range(-0.025, 0.025), 0.0, -0.18 + self.rng.range(-0.025, 0.025));
            let y = self.floor(at) + 0.02;
            if y < level - 0.04 {
                self.bubble(vec3(at.x, y, at.z));
            }
        }
        // Chests let out a gulp of bubbles now and then, and shells catch the light.
        for i in 0..self.land.trinkets.len() {
            let t = self.land.trinkets[i];
            let p = vec3(t.at.x, self.land.base(t.at), t.at.y);
            let gulp = (self.time * 0.21 + i as f32 * 0.37).fract() < 0.10;
            if t.item == Item::Chest && gulp && p.y + 0.1 < level && self.rng.f() < dt * 16.0 {
                let off = vec3(self.rng.range(-0.03, 0.03), 0.12, self.rng.range(-0.02, 0.02));
                if p.y + off.y < level - 0.03 {
                    self.bubble(p + off);
                }
            }
            if matches!(t.item, Item::Chest | Item::Shells) && self.rng.f() < dt * 0.5 {
                let off = self.eye.right * self.rng.range(-0.04, 0.04) + Vec3::Y * self.rng.range(0.03, 0.08);
                self.add(Mote { look: Look::Star, size: 0.008, grow: 0.012, life: 0.7, glow: 0.9, color: [1.0, 0.97, 0.85, 0.9], ..mote(Way::Drift, p + off + self.eye.view * 0.04) });
            }
        }
        // Krill breathe out, and leave a string of bubbles when they dart.
        for i in 0..sim.krill.len() {
            let k = &sim.krill[i];
            let fast = (k.vel[0].hypot(k.vel[1]) - 45.0).max(0.0);
            if k.placed && self.rng.f() < dt * (0.05 + fast * 0.5) {
                let at = to_globe(k.pos);
                self.bubble(at);
                if let Some(m) = self.motes.last_mut() {
                    m.size *= 0.55;
                }
            }
        }
        // Sleepers breathe out the odd z. Never so many that it looks like snow.
        let nose = |p: [f32; 3]| to_globe(p) + Vec3::Y * 0.05;
        let asleep: Vec<Vec3> = sim.krill.iter().filter(|k| k.sleep > 0.9).map(|k| nose(k.pos)).chain(sim.bugs.iter().filter(|b| b.sleep > 0.9).map(|b| nose(b.pos))).collect();
        if !asleep.is_empty() && self.rng.f() < dt * (asleep.len() as f32 * 0.16).min(4.0) {
            let at = asleep[(self.rng.f() * asleep.len() as f32) as usize % asleep.len()];
            if at.length() < 0.90 {
                let v = Vec3::Y * 0.055 + self.eye.right * self.rng.range(0.005, 0.03);
                let turn = self.rng.range(-0.25, 0.25);
                self.add(Mote { look: Look::Zed, v, size: 0.010, grow: 0.016, life: 2.4, glow: 0.0, color: tint(0x8b9aa5, 0.95), turn, ..mote(Way::Drift, at) });
            }
        }
        // Now and then an animal shows how it feels.
        let n = sim.krill.len() + sim.bugs.len();
        if n > 0 && self.rng.f() < dt * n as f32 * 0.05 {
            let i = (self.rng.f() * n as f32) as usize % n;
            let (pos, mood, up) = match sim.krill.get(i) {
                Some(k) => (k.pos, k.temper.mood, k.sleep < 0.3),
                None => {
                    let b = &sim.bugs[i - sim.krill.len()];
                    (b.pos, b.temper.mood, b.sleep < 0.3)
                }
            };
            let (at, v) = (to_globe(pos) + Vec3::Y * 0.045, Vec3::Y * 0.045);
            if up && mood > 0.74 {
                self.add(Mote { look: Look::Heart, v, size: 0.010, grow: 0.005, life: 1.8, color: tint(0xef6a5b, 0.95), ..mote(Way::Drift, at) });
            } else if up && mood < 0.28 {
                self.add(Mote { look: Look::Cloud, v: v * 0.2, size: 0.019, grow: 0.003, life: 3.0, color: tint(0x93a2ac, 0.95), ..mote(Way::Drift, at) });
            }
        }
        for c in sim.catches.drain(..) {
            self.caught.push((c.id, c.by));
            if self.caught.len() > 24 {
                self.caught.remove(0);
            }
            if c.at == [0.0; 3] {
                continue;
            }
            let at = to_globe(c.at);
            if c.by == BugKind::Perch {
                (0..4).for_each(|_| self.bubble(at));
                // The others drift apart from the spot.
                for k in &mut sim.krill {
                    let d = to_globe(k.pos) - at;
                    if d.length() < 0.40 {
                        let d = d.normalize_or_zero() * 26.0;
                        (k.vel[0], k.vel[1]) = (k.vel[0] + d.x, k.vel[1] + d.z);
                    }
                }
            } else {
                for i in 0..6 {
                    let a = i as f32 * 1.05;
                    self.add(Mote { look: Look::Puff, v: vec3(a.cos() * 0.05, 0.03, a.sin() * 0.05), size: 0.014, grow: 0.02, life: 0.9, color: tint(0xc9b49a, 0.55), ..mote(Way::Drift, at) });
                }
            }
        }
        for p in sim.deaths.drain(..) {
            let at = to_globe(p);
            for i in 0..7 {
                let a = i as f32 * 0.9;
                let v = vec3(a.cos() * 0.02, 0.05 + 0.01 * i as f32, a.sin() * 0.02);
                self.add(Mote { look: Look::Glow, v, size: 0.02, grow: 0.015, life: 2.6, glow: 0.6, color: [0.75, 0.92, 1.0, 0.5], ..mote(Way::Drift, at) });
            }
        }

        let mist = sim.ctl.mist as f32;
        if self.rng.f() < mist * dt * 26.0 {
            let q = self.land.anywhere(&mut self.rng) * 0.85;
            let at = vec3(q.x * 0.75, self.rng.range(0.50, 0.80), q.y * 0.75);
            if at.length() < 0.86 && self.land.field(vec2(at.x, at.z)) < 0.5 {
                let size = self.rng.range(0.007, 0.012);
                self.add(Mote { look: Look::Streak, v: Vec3::Y * -0.55, size, life: 4.0, color: tint(0x9cc9d6, 0.7), ..mote(Way::Drop, at) });
            }
        }
        if self.rng.f() < mist * dt * 5.0 {
            let a = self.rng.f() * TAU;
            let at = vec3(a.cos() * 0.35, self.rng.range(0.30, 0.68), a.sin() * 0.35);
            let v = vec3(a.cos() * 0.02, -0.035, a.sin() * 0.02);
            let (size, spin) = (self.rng.range(0.08, 0.17), self.rng.range(-0.15, 0.15));
            let color = [0.5 + self.rng.f() * 0.5, 0.97, 0.98, 0.13];
            self.add(Mote { look: Look::Puff, v, size, grow: 0.12, life: 7.0, turn: a, spin, color, ..mote(Way::Drift, at) });
        }

        // Ferns let go of a frond tip now and then, and flowers of a petal.
        for (rate, kind) in [(0.5 * self.grown[4], 0), (0.5 * self.grown[0].min(1.0), 1)] {
            if self.rng.f() >= rate * dt || self.land.ferns.is_empty() {
                continue;
            }
            let (turn, spin) = (self.rng.f() * TAU, self.rng.range(-1.8, 1.8));
            let n = (self.rng.f() * 3.0) as usize % 3;
            let (q, size) = self.land.ferns[(self.rng.f() * self.land.ferns.len() as f32) as usize % self.land.ferns.len()];
            let size = species::bank(q, size).1;
            let at = vec3(q.x + self.rng.range(-0.1, 0.1), self.land.base(q) + 0.16 * size * self.grown[0], q.y + self.rng.range(-0.1, 0.1));
            if at.length() < 0.9 {
                let color = tint([[0xd99aa0, 0xf3e3d6, 0xc97a6c], [0x8ba65a, 0xa8ab5e, 0x6b8f56]][kind][n], 1.0);
                let size = if kind == 0 { 0.012 } else { 0.017 };
                self.add(Mote { look: Look::Leaf, v: Vec3::Y * -0.09, size, life: 14.0, turn, spin, color, ..mote(Way::Flutter, at) });
            }
        }
        // Mushrooms puff out spores.
        if !self.land.shrooms.is_empty() && self.rng.f() < dt * 2.4 * self.grown[5].min(1.0) {
            let n = (self.land.shrooms.len() as f32 * self.grown[5].min(1.0)).max(1.0);
            let q = self.land.shrooms[(self.rng.f() * n) as usize % self.land.shrooms.len()];
            let at = vec3(q.x, self.land.base(q) + 0.045, q.y);
            let v = vec3(self.rng.range(-0.02, 0.02), self.rng.range(0.02, 0.05), self.rng.range(-0.02, 0.02));
            self.add(Mote { look: Look::Glow, v, size: 0.011, life: 4.0, glow: 0.5, color: [1.0, 0.86, 0.62, 0.7], ..mote(Way::Drift, at) });
        }
        // Fireflies shed sparks after dark.
        if dark > 0.3 {
            for i in 0..sim.bugs.len() {
                let b = &sim.bugs[i];
                if b.placed && b.kind == BugKind::Firefly && lantern(b) > 0.5 && self.rng.f() < dt * 3.0 {
                    let at = to_globe(b.pos);
                    let v = vec3(self.rng.range(-0.02, 0.02), -0.04, self.rng.range(-0.02, 0.02));
                    self.add(Mote { look: Look::Star, v, size: 0.011, grow: -0.009, life: 1.3, glow: 1.0, spin: 2.0, color: [0.95, 1.0, 0.45, 0.9], ..mote(Way::Drift, at) });
                }
            }
        }
        // Sunshine winks on the pond.
        if self.rng.f() < dt * 4.0 * (1.0 - dark) * 0.75 {
            let q = self.land.anywhere(&mut self.rng) * 0.9;
            if self.floor(vec3(q.x, 0.0, q.y)) < level - 0.03 {
                let size = self.rng.range(0.018, 0.034);
                self.add(Mote { look: Look::Star, size: 0.001, grow: size, life: 0.9, glow: 0.9, color: [1.0, 1.0, 0.94, 0.9], ..mote(Way::Drift, vec3(q.x, level + 0.004, q.y)) });
            }
        }
    }

    /// Move the particles, and deal with the ones that land.
    fn drift(&mut self, sim: &Sim, dt: f32) {
        let level = Self::level_y(sim);
        let mut motes = std::mem::take(&mut self.motes);
        let mut landed: Vec<(Vec3, f32, bool)> = vec![];
        motes.retain_mut(|m| {
            m.age += dt;
            if m.age > m.life {
                return false;
            }
            if m.rest {
                if m.p.y <= level + 0.01 {
                    m.p.y = level + 0.004; // afloat
                }
                return true;
            }
            m.p += m.v * dt;
            m.turn += m.spin * dt;
            match m.way {
                Way::Bubble => {
                    let t = self.time * 4.0 + m.turn * 5.0 + m.p.y * 22.0;
                    m.p += vec3(t.sin(), 0.0, (t * 0.8).cos()) * dt * 0.035;
                    if m.p.length() > 0.955 {
                        m.p *= 0.955 / m.p.length();
                    }
                    if m.p.y > level - m.size * 0.5 {
                        landed.push((m.p, if m.size > 0.010 { 0.45 } else { 0.0 }, true));
                        return false;
                    }
                }
                Way::Drop => {
                    let g = self.floor(m.p);
                    if m.p.y < g.max(level) {
                        landed.push((vec3(m.p.x, g.max(level), m.p.z), 0.3, level > g));
                        return false;
                    }
                }
                Way::Splash => {
                    m.v.y -= 1.35 * dt;
                    return m.p.y > level.max(self.floor(m.p)) - 0.004 && m.p.length() < 0.99;
                }
                Way::Flutter => {
                    let t = self.time * 1.9 + m.turn * 0.3 + m.size * 900.0;
                    m.v.y += (-0.085 - m.v.y) * (dt * 2.0).min(1.0);
                    m.v.x += (t.sin() * 0.07 - m.v.x) * (dt * 2.0).min(1.0);
                    m.v.z += ((t * 0.83).cos() * 0.07 - m.v.z) * (dt * 2.0).min(1.0);
                    if m.p.length() > 0.95 {
                        m.p *= 0.95 / m.p.length();
                    }
                    let g = self.floor(m.p) + 0.008;
                    if m.p.y < g.max(level) {
                        m.p.y = g.max(level + 0.004);
                        m.rest = true;
                        m.life = m.life.min(m.age + if m.look == Look::Flake { 1.2 } else { 4.0 });
                        if level > g {
                            landed.push((m.p, 0.0, false));
                        }
                    }
                }
                Way::Drift if m.front => (),
                Way::Drift => m.p = m.p.clamp_length_max(0.96),
            }
            true
        });
        self.motes = motes;
        for (p, strength, wet) in landed {
            if strength > 0.0 {
                self.splash(p, if strength > 0.4 { 3 } else { 2 }, strength);
            }
            if wet && self.ripples.len() < 8 {
                self.ripples.push((vec2(p.x, p.z), 0.0, 0.30 + strength * 0.6));
            }
        }
        // A tap always shows, so the oldest rings make way.
        let spare = self.ripples.len().saturating_sub(8);
        self.ripples.drain(..spare);
        self.ripples.retain_mut(|r| {
            r.1 += dt;
            r.1 < 1.7
        });
    }

    /// Gather everything the graphics card needs. `sun` is where the sun or
    /// moon is in the room, in picture pixels from the globe.
    pub fn frame(&self, sim: &Sim) -> Frame {
        let level = Self::level_y(sim);
        let seasons = sim.seasons().map(|s| s as f32);
        let [fern, weed, weeds_shown, moss, flowers, shrooms] = self.grown;
        let wet = sim.moisture() as f32;
        let mut f = Frame {
            time: self.time,
            eye: self.eye,
            glow: self.glow,
            level,
            soil: (self.flood, wet),
            bloom: ((sim.algae as f32 - 10.0) / 36.0).clamp(0.0, 1.0),
            rot: (sim.detritus as f32 / 34.0).min(0.6),
            wilt: smooth(0.27, 0.20, wet).max(smooth(0.94, 0.98, wet)),
            seasons,
            fern,
            weed,
            weeds_shown,
            moss,
            flowers,
            shrooms,
            strains: [hue(&sim.plant_genes[0]), (hue(&sim.plant_genes[1]) + hue(&sim.plant_genes[2])) / 2.0],
            ..Default::default()
        };
        // Rings widen and fade, and are fully gone before they are dropped.
        f.ripples = self.ripples.iter().map(|r| vec4(r.0.x, r.0.y, r.1, r.2 * (1.0 - r.1 / 1.7).powf(1.5))).collect();

        let dark = self.darkness();
        for (n, k) in sim.krill.iter().enumerate().filter(|(_, k)| k.placed && self.rider != Some(k.lifespan)) {
            let d = self.facing.get(n).map_or(AHEAD, |d| d.1);
            let size = krill_size(k);
            let nap = k.sleep.max(0.0);
            let p = to_globe(k.pos) + Vec3::Y * 0.005 * nap * (self.time * 1.1 + k.lifespan as f32 * 9.0).sin();
            let coat = look(Kind::Krill, k.lifespan);
            f.krill.push(Creature { look: coat.packed(), pos: [p.x, p.y, p.z, size * coat.size], dir: [d.x, d.y, d.z, k.phase], tint: [1.0 - smooth(0.2, 0.75, k.health as f32), 0.0, hue(&k.genes), self.lids(k.lifespan, nap)] });
        }
        for (n, b) in sim.bugs.iter().enumerate().filter(|(_, b)| b.placed && self.rider != Some(b.lifespan)) {
            let d = self.facing.get(sim.krill.len() + n).map_or(AHEAD, |d| d.1);
            let p = to_globe(b.pos);
            let nap = b.sleep.max(0.0);
            let lids = self.lids(b.lifespan, nap);
            let mut grown = 0.7 + 0.3 * smooth(0.05, 0.22, (b.mass / b.kind.scale()) as f32);
            let mut p = p;
            let coat = look(b.kind.kind(), b.lifespan);
            grown *= coat.size;
            let look = coat.packed();
            if let Some((i, gate, k)) = self.indoors(b) {
                // It walks in through the gate and is lost to sight.
                let q = gate.lerp(self.land.trinkets[i].at, 0.62);
                p = p.lerp(vec3(q.x, self.land.base(gate) + 0.012, q.y), k);
                if k > 0.97 {
                    continue;
                }
                grown *= 1.0 - 0.6 * k;
            }
            if b.kind == BugKind::Ant {
                let pane = at_glass(p);
                if pane || !b.errand.below {
                    // On a slope it leans with the ground.
                    let d = if pane { d } else { d - self.land.slope(vec2(p.x, p.z)) * d.dot(self.land.slope(vec2(p.x, p.z))) };
                    f.ants.push(Creature { look, pos: [p.x, p.y, p.z, ant_size(b) * coat.size], dir: [d.x, d.y, d.z, b.phase], tint: [1.0 - smooth(0.2, 0.75, b.health as f32), 4.0 + 0.45 * hue(&b.genes), b.errand.load as u8 as f32, lids] });
                }
            } else if b.kind == BugKind::Spider {
                let p = p + Vec3::Y * 0.075 * (b.errand.leap * PI).sin();
                f.spiders.push(Creature { look, pos: [p.x, p.y - 0.002, p.z, spider_size(b) * coat.size], dir: [d.x, 0.0, d.z, b.phase], tint: [0.0, 6.0 + 0.45 * hue(&b.genes), self.dance(b), lids] });
            } else if b.kind == BugKind::Perch {
                f.perch.push(Creature { look, pos: [p.x, p.y, p.z, perch_size(b) * coat.size], dir: [d.x, d.y, d.z, b.phase], tint: [1.0 - smooth(0.2, 0.75, b.health as f32), 8.0 + 0.45 * hue(&b.genes), 0.0, lids] });
            } else if b.kind == BugKind::Beetle {
                f.beetles.push(Creature { look, pos: [p.x, p.y - 0.002, p.z, 0.062 * grown], dir: [d.x, 0.0, d.z, b.phase], tint: [0.0, 1.0, hue(&b.genes), lids] });
            } else {
                let on = lantern(b) * (0.15 + 0.85 * dark) * (1.0 - nap) * (0.55 + 0.6 * b.temper.mood as f32);
                f.fireflies.push(Creature { look, pos: [p.x, p.y, p.z, 0.050 * grown], dir: [d.x, d.y * 0.4, d.z, b.phase], tint: [0.0, 2.5 + 0.45 * hue(&b.genes), on, lids] });
                if on > 0.05 {
                    let at = p - d * 0.01;
                    f.sparks[2].push(Spark::new(Look::Glow, at, 0.10, [0.95, 0.95, 0.35, 0.80 * on * dark], 0.0, 1.0, 1.0));
                    f.sparks[2].push(Spark::new(Look::Glow, at, 0.035, [1.0, 1.0, 0.75, on * dark], 0.0, 1.0, 1.0));
                    f.flies.push(at.extend(0.95 * on * dark));
                }
            }
        }
        self.furnish(sim, &mut f);
        // Only a few can light their surroundings: the brightest.
        f.flies.sort_by(|a, b| b.w.total_cmp(&a.w));

        // Treats: a crumb with a shine, and the smell of it curling away.
        for m in &self.morsels {
            let size = 0.010 + 0.0035 * m.bites as f32;
            let fade = smooth(FRESH, FRESH - 4.0, m.age);
            let layer = if m.p.y < level { 1 } else { 2 };
            f.sparks[layer].push(Spark::new(Look::Drop, m.p + Vec3::Y * size * 0.7, size * 1.16, tint(0xffffff, fade), 0.0, 1.0, 0.0));
            f.sparks[layer].push(Spark::new(Look::Drop, m.p + Vec3::Y * size * 0.7 + self.eye.view * 0.004, size, tint(m.treat.colour(), fade), 0.0, 1.0, 0.0));
            for i in 0..3 {
                let t = (self.time * 0.35 + i as f32 / 3.0).fract();
                let at = m.p + Vec3::Y * (0.03 + 0.09 * t) + self.eye.right * 0.012 * (t * 9.0 + i as f32).sin();
                f.sparks[layer].push(Spark::new(Look::Puff, at, 0.012 + 0.016 * t, tint(m.treat.colour(), 0.5 * fade * (t * PI).sin()), 0.0, 1.0, 0.0));
            }
        }

        self.ambient(sim, level, dark, &mut f);
        for m in &self.motes {
            let t = m.age / m.life;
            let size = (m.size + m.grow * t).max(0.0);
            let mut c = m.color;
            c[3] *= (m.age * 8.0).min(1.0) * ((1.0 - t) * if m.look == Look::Puff { 2.0 } else { 5.0 }).min(1.0);
            if m.look == Look::Puff {
                c[3] *= (m.age * 0.8).min(1.0);
            }
            if m.look == Look::Star && m.grow > 0.0 {
                c[3] *= (t * PI).sin(); // a wink, not a flash
            }
            let stretch = match m.look {
                Look::Streak => 3.6,
                // Leaves tip to and fro as they fall.
                Look::Leaf => 1.0 - if m.rest { 0.35 } else { 0.45 * (m.turn * 1.7).sin().abs() },
                _ => 1.0,
            };
            let turn = if matches!(m.look, Look::Bubble | Look::Drop | Look::Streak) { 0.0 } else { m.turn };
            let layer = if m.front { 3 } else if m.p.y < level { 1 } else { 2 };
            f.sparks[layer].push(Spark::new(m.look, m.p, size, c, turn, stretch, m.glow));
        }
        f
    }

    /// What is kept in the nest: the queen, her eggs, and leaves being composted.
    fn furnish(&self, sim: &Sim, f: &mut Frame) {
        let Some(nest) = &self.land.nest else { return };
        let ants = sim.bugs.iter().filter(|b| b.kind == BugKind::Ant).count();
        let open = |r: usize| Nest::open(r, self.dug as usize) && self.dry(nest, r);
        // A little nearer than the ants, so that nothing is lost in the earth.
        let lay = |room: usize, u: f32, up: f32| {
            let p = nest.room(room);
            let along = vec3(-p.z, 0.0, p.x).normalize();
            (p + along * u * Nest::size(room) * 1.1 + Vec3::Y * (up - 0.006)).normalize() * 1.001
        };
        for room in Nest::rooms().filter(|r| open(*r) && ants > 0) {
            match Nest::kind(room) {
                Use::Store => {
                    let n = ((self.scraps * 1.6) as usize + 2).min(9);
                    for i in 0..n {
                        let k = room * 16 + i;
                        let color = tint([0x86a86b, 0xa9a25c, 0x9a7a4c][i % 3], 1.0);
                        let at = lay(room, pick(k, 1) * 1.5 - 0.75, 0.003 + 0.009 * pick(k, 2) * (n as f32 / 9.0));
                        f.sparks[2].push(Spark::new(Look::Leaf, at, 0.0075 + 0.003 * pick(k, 3), color, pick(k, 4) * TAU, 0.6, 0.0));
                    }
                }
                Use::Nursery => {
                    for i in 0..(sim.eggs(crate::genes::Kind::Ant) + 2).min(12) {
                        let k = room * 16 + i;
                        let at = lay(room, pick(k, 1) * 1.6 - 0.8, 0.002 + 0.008 * pick(k, 2));
                        f.sparks[2].push(Spark::new(Look::Drop, at, 0.0058, tint(0xf4ecdc, 1.0), 0.0, 1.35, 0.0));
                    }
                }
                Use::Queen => {
                    let p = nest.room(room);
                    let side = vec3(-p.z, 0.0, p.x).normalize();
                    let sway = 0.25 * (self.time * 0.6).sin();
                    f.ants.push(Creature { look: [0x7a3b26 as f32, 1.0, 1.12, 0.0], pos: [p.x, p.y, p.z, 0.088], dir: [side.x, 0.06 * sway, side.z, self.time * 0.06], tint: [0.0, 4.0, 0.0, self.lids(7.3, 0.0)] });
                }
                _ => {}
            }
        }
    }

    /// What an animal sees from, and which way. `None` once it has died.
    pub fn gaze(&self, id: f64, sim: &Sim) -> Option<crate::pov::Gaze> {
        let ahead = self.facing.iter().find(|f| f.0 == id).map_or(AHEAD, |f| f.1);
        // The eyes never leave the globe, or go into the ground.
        let keep = |p: Vec3, over: f32, roof: f32| {
            let p = p.clamp_length_max(0.93);
            vec3(p.x, p.y.min(roof).max(self.floor(p) + over), p.z)
        };
        let blink = |nap: f32| self.lids(id, nap) > 1.5;
        // Near the glass it looks along it, not out at the empty room.
        let inward = |p: Vec3, d: Vec3| {
            let out = vec3(p.x, 0.0, p.z).normalize_or_zero();
            let k = d.dot(out).max(0.0) * smooth(0.35, 0.80, p.length());
            let along = out.cross(Vec3::Y) * if d.dot(out.cross(Vec3::Y)) < 0.0 { -1.0 } else { 1.0 };
            (d - out * k * 1.35 + along * k * 0.7).try_normalize().unwrap_or(d)
        };
        if let Some(k) = sim.krill.iter().find(|k| k.lifespan == id && k.placed) {
            let nap = k.sleep.max(0.0);
            let at = keep(to_globe(k.pos) + ahead * krill_size(k) * 0.45, 0.018, Self::level_y(sim) - 0.016);
            return Some(crate::pov::Gaze { at, dir: inward(at, ahead), sleep: nap, blink: blink(nap), buried: 0.0, pane: false });
        }
        let b = sim.bugs.iter().find(|b| b.lifespan == id && b.placed)?;
        let (p, nap) = (to_globe(b.pos), b.sleep.max(0.0));
        let flat = |k: f32| vec3(ahead.x, ahead.y * k, ahead.z).normalize();
        let gaze = |at, dir, buried, pane| Some(crate::pov::Gaze { at, dir, sleep: nap, blink: blink(nap), buried, pane });
        match b.kind {
            BugKind::Ant => {
                let pane = at_glass(p);
                let at = p + ahead * ant_size(b) * 0.42 + Vec3::Y * 0.010;
                let buried = b.errand.below as u8 as f32;
                let at = if buried > 0.5 { at.clamp_length_max(0.985) } else { keep(at, 0.014, 9.0) };
                gaze(at, if pane { ahead } else { flat(0.5) }, buried, pane)
            }
            BugKind::Beetle => gaze(keep(p + flat(0.0) * 0.026 + Vec3::Y * 0.016, 0.026, 9.0), inward(p, flat(0.6)), 0.0, false),
            BugKind::Spider => gaze(keep(p + flat(0.0) * spider_size(b) * 0.42 + Vec3::Y * (0.020 + 0.075 * (b.errand.leap * PI).sin()), 0.020, 9.0), inward(p, flat(0.6)), 0.0, false),
            BugKind::Perch => {
                let at = keep(p + ahead * perch_size(b) * 0.46, 0.022, Self::level_y(sim) - 0.016);
                gaze(at, inward(at, ahead), 0.0, false)
            }
            BugKind::Firefly => gaze(keep(p + flat(0.0) * 0.022 + Vec3::Y * 0.006, 0.026, 9.0), inward(p, flat(0.6)), 0.0, false),
        }
    }

    /// How far up a male spider holds his fan, 0 to 1. He dances now and then
    /// when he is awake and has nobody to chase.
    pub fn dance(&self, b: &Bug) -> f32 {
        let own = b.lifespan as f32;
        let mood = smooth(0.52, 0.66, noise(own * 2.0, self.time * 0.11));
        let still = 1.0 - smooth(3.0, 7.0, b.vel[0].hypot(b.vel[1]));
        if b.chase.quarry != 0.0 || b.sleep > 0.05 { 0.0 } else { mood * still }
    }

    /// How closed the eyes are: sleep, plus 2 during a blink.
    fn lids(&self, own: f64, nap: f32) -> f32 {
        let beat = (self.time * 0.27 + own as f32 * 7.7).fract();
        if nap < 0.05 && beat < 0.035 { 2.0 } else { nap }
    }

    /// Particles that follow a fixed pattern: dust, algae, dew and weather.
    fn ambient(&self, sim: &Sim, level: f32, dark: f32, f: &mut Frame) {
        let t = self.time;
        let day = 1.0 - dark;
        // Light falls from the lamp, with dust turning in it.
        f.sparks[2].push(Spark::new(Look::Beam, vec3(0.0, 0.28, 0.0), 0.62, [1.0, 0.95, 0.76, 0.018 * day * self.glow.min(1.0)], 0.0, 1.0, 1.0));
        f.sparks[3].push(Spark::new(Look::Glow, vec3(0.0, 0.89, 0.0) + self.eye.view * 0.4, 0.42, [1.0, 0.94, 0.74, 0.07 * day], 0.0, 0.5, 1.0));
        for i in 0..70 {
            let (a, b, c) = (pick(i, 1), pick(i, 2), pick(i, 3));
            let turn = a * TAU + t * 0.05 * (0.5 + b);
            let r = 0.12 + 0.55 * c;
            let y = level + 0.05 + (b + t * 0.012 * (0.4 + a)).fract() * (0.80 - level);
            let p = vec3(turn.cos() * r, y, turn.sin() * r) + vec3((t * 0.3 + a * 9.0).sin(), (t * 0.4 + b * 9.0).sin(), 0.0) * 0.025;
            if p.length() < 0.92 && p.y > self.floor(p) {
                let wink = 0.5 + 0.5 * (t * (0.6 + c) + a * 20.0).sin();
                let fade = smooth(level + 0.05, level + 0.15, p.y) * smooth(0.82, 0.7, p.y);
                f.sparks[2].push(Spark::new(Look::Glow, p, 0.006 + 0.007 * b, [1.0, 0.95, 0.76, (0.10 + 0.70 * day) * wink * fade], 0.0, 1.0, 0.85));
            }
        }
        // Castle windows spill a little light after dark.
        for t in self.land.trinkets.iter().filter(|t| matches!(t.item, Item::Castle | Item::Lighthouse | Item::DivingBell) && dark > 0.02) {
            let high = match t.item {
                Item::Lighthouse => 0.19,
                _ => 0.08,
            };
            let p = vec3(t.at.x, self.land.base(t.at) + high, t.at.y) + self.eye.view * 0.10;
            let flicker = 0.92 + 0.08 * (t.turn * 50.0 + self.time * 5.0).sin();
            f.sparks[if p.y < level { 1 } else { 2 }].push(Spark::new(Look::Glow, p, 0.24, [1.0, 0.74, 0.34, 0.42 * dark * flicker], 0.0, 1.0, 1.0));
        }
        // Algae specks: more algae, more specks.
        for i in 0..((sim.algae * 8.0) as usize).min(420) {
            let (a, b, c) = (pick(i, 11), pick(i, 12), pick(i, 13));
            let turn = a * TAU + t * 0.012 * (0.5 + c);
            let r = b.sqrt() * 0.93;
            let (x, z) = (turn.cos() * r, turn.sin() * r);
            let g = self.floor(vec3(x, 0.0, z));
            if g < level - 0.03 {
                let p = vec3(x, g + 0.015 + (level - g - 0.025) * (0.5 + 0.5 * (c * 40.0 + t * 0.10).sin()), z);
                if p.length() < 0.96 {
                    let color = if i % 3 == 0 { tint(0x8f9c3c, 0.85) } else { tint(0x63803a, 0.8) };
                    f.sparks[1].push(Spark::new(Look::Drop, p, 0.0032 + 0.0036 * c, color, 0.0, 1.0, 0.1));
                }
            }
        }
        // Condensation runs down the glass, and shows on the near side.
        let wet = ((sim.vapour as f32 / 10.0).min(1.0) * self.beads.len() as f32) as usize;
        for d in &self.beads[..wet] {
            let y = 0.80 - d.fall * (0.78 - level);
            let a = d.around * TAU;
            let r = (1.0 - y * y).max(0.0).sqrt();
            let p = vec3(a.sin() * r, y, a.cos() * r);
            if p.dot(self.eye.view) < 0.25 {
                continue;
            }
            let size = 0.0045 + 0.0075 * d.size * d.size;
            let fade = smooth(0.0, 0.08, d.fall) * smooth(1.0, 0.92, d.fall);
            f.sparks[3].push(Spark::new(Look::Bubble, p, size, [0.90, 1.0, 1.0, 0.85 * fade], 0.0, 1.0 + 0.5 * d.size, 0.0));
        }
        // Weather in the room behind the globe, and a little in front of it.
        let [spring, _, autumn, winter] = f.seasons;
        for (kind, share, most, fall, sway) in [(0u32, spring, 26, 0.075, 0.10), (1, autumn, 34, 0.10, 0.13), (2, winter, 120, 0.085, 0.05f32)] {
            for i in 0..(most as f32 * share) as usize {
                let (a, b, c) = (pick(i, 40 + kind), pick(i, 80 + kind), pick(i, 120 + kind));
                let close = i % 17 == 5;
                let y = 1.35 - (b * 7919.0 + t * fall * (0.7 + 0.7 * c)).rem_euclid(2.7);
                let x = (a - 0.5) * 4.4 + (t * (0.4 + b * 0.5) + a * 40.0).sin() * sway;
                // Passing in front of the glass, it would seem to be inside.
                if close && x.hypot(y) < 1.08 {
                    continue;
                }
                let p = self.eye.right * x + self.eye.up * y + self.eye.view * if close { 1.3 } else { -1.4 };
                let turn = t * (c - 0.5) * 2.2 + a * TAU;
                let n = i % 3;
                let (look, color, size) = match kind {
                    0 => (Look::Leaf, tint([0xd99aa0, 0xeccfc6, 0xc97a6c][n], 0.85), 0.017),
                    1 => (Look::Leaf, tint([0xb9803e, 0x99513a, 0xc2a04e][n], 0.90), 0.026),
                    _ => (if n == 0 { Look::Flake } else { Look::Glow }, if n == 0 { tint(0xb9cad6, 0.9) } else { [1.0, 1.0, 0.98, 0.95] }, 0.015),
                };
                let size = size * (0.6 + 0.8 * c) * if close { 1.7 } else { 1.0 };
                let stretch = if look == Look::Leaf { 1.0 - 0.5 * (t * (0.8 + c) + b * 30.0).sin().abs() } else { 1.0 };
                f.sparks[if close { 3 } else { 0 }].push(Spark::new(look, p, size, color, turn, stretch, 0.05));
            }
        }
    }
}

/// How much an ant's climb counts towards which way it faces.
const TILT: f32 = 1.0;
/// The nest runs right against the glass, where it can be watched.
fn at_glass(p: Vec3) -> bool {
    p.length() > 0.965
}
fn ant_size(b: &Bug) -> f32 {
    0.040 + 0.012 * smooth(0.02, 0.14, b.mass as f32)
}
fn spider_size(b: &Bug) -> f32 {
    0.052 + 0.026 * smooth(0.05, 0.30, (b.mass / b.kind.scale()) as f32)
}
fn perch_size(b: &Bug) -> f32 {
    0.110 + 0.100 * smooth(0.06, 0.32, (b.mass / b.kind.scale()) as f32)
}
/// A hunter and its quarry, where each is, and the seconds until the pounce.
struct Hunt {
    hunter: f64,
    prey: f64,
    from: [f32; 3],
    to: [f32; 3],
    left: f32,
}
impl Hunt {
    fn apart(&self) -> f32 {
        (0..3).map(|i| (self.to[i] - self.from[i]).powi(2)).sum::<f32>().sqrt()
    }
    /// The hunter keeps a steady pace, then closes in just as time runs out.
    fn approach(&self, at: [f32; 3], pace: f32) -> [f32; 3] {
        let far = self.apart().max(0.5);
        let speed = if self.left < 0.7 { (far / self.left.max(0.10)).min(pace * 5.0) } else { ((far - 12.0).max(0.0) * 1.2).min(pace) };
        [0, 1, 2].map(|i| (self.to[i] - at[i]) / far * speed)
    }
    /// Its quarry moves off once it notices.
    fn flight(&self, at: [f32; 3], pace: f32) -> Option<[f32; 3]> {
        let far = self.apart().max(0.5);
        (far < 42.0 && self.left < 2.4).then(|| [0, 1, 2].map(|i| (at[i] - self.from[i]) / far * pace * if i == 2 { 0.4 } else { 1.0 }))
    }
}
fn krill_size(k: &Krill) -> f32 {
    // Thrifty strains stay slighter.
    (0.048 + 0.085 * smooth(0.02, 0.34, k.mass as f32)) * (1.0 - 0.16 * k.genes.lean as f32)
}
fn look(kind: Kind, id: f64) -> Coat {
    coat(kind, id).expect("only animals are drawn this way")
}
/// How lively an animal's temper makes it.
fn spirited(t: &Temper, nature: Nature) -> f32 {
    nature.pace() * (0.80 + 0.40 * t.mood as f32) * (1.0 + 0.7 * (t.buzz as f32).max(0.0))
}
/// The colour of a strain: -1 for the coldest kind, 1 for the warmest.
fn hue(g: &Genes) -> f32 {
    // Small differences barely show.
    let w = (g.warm / 6.0).clamp(-1.0, 1.0) as f32;
    w * w.abs().sqrt()
}

/// How brightly a firefly shines just now, in slow pulses.
fn lantern(b: &Bug) -> f32 {
    smooth(-0.3, 0.45, (b.phase * 1.7 + b.lifespan as f32).sin())
}

fn mote(way: Way, p: Vec3) -> Mote {
    Mote { way, look: Look::Glow, p, v: Vec3::ZERO, age: 0.0, life: 1.0, size: 0.01, grow: 0.0, turn: 0.0, spin: 0.0, color: WHITE, glow: 0.0, front: false, rest: false }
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
                    assert!(!sc.tap(4.0, 4.0, &mut sim));
                }
                sim.advance(0.002);
                sc.animate(&mut sim, 1.0 / 60.0, 1.0);
                let level = Scene::level(&sim);
                for k in &sim.krill {
                    assert!(k.placed && inside(k.pos, 1.0));
                    assert!(k.pos[2] < level && k.pos[2] > sc.land.h(k.pos[0], k.pos[1]), "{:?}", k.pos);
                }
                for b in &sim.bugs {
                    assert!(b.placed && inside(b.pos, 1.0), "{:?} {:?}", b.kind, b.pos);
                    seen += 1;
                }
            }
            assert!(seen > 0);
        }
    }

    #[test]
    fn ants_fetch_litter_and_keep_to_the_nest() {
        for seed in 0..6 {
            let mut sim = Sim::new(seed);
            let mut sc = Scene::new(seed);
            sim.litter = 4.0;
            let Some(nest) = sc.land.nest.clone() else { continue };
            let (mut below, mut out, mut home, mut worst) = (0, 0, 0, 0.0f32);
            for i in 0..7200 {
                let loads: Vec<bool> = sim.bugs.iter().map(|b| b.errand.load).collect();
                sc.animate(&mut sim, 1.0 / 60.0, 1.0);
                for (b, was) in sim.bugs.iter().zip(loads).filter(|(b, _)| b.kind == BugKind::Ant) {
                    let p = to_globe(b.pos);
                    let g = sc.land.base(vec2(p.x, p.z));
                    if b.errand.below {
                        below += 1;
                        assert!(p.y < g + 0.02 && p.length() < 1.0, "{p:?} {g}");
                        home += (was && !b.errand.load) as usize;
                        // Those on the move are in tunnels that are open.
                        if i > 60 && at_glass(p) {
                            assert!(sc.burrows.open_at(p + Vec3::Y * 0.006), "{seed} {i}: {:?}", b.errand.edge);
                        }
                    } else {
                        out += 1;
                        worst = worst.max(b.errand.out);
                        assert!((p.y - g).abs() < 0.08, "{seed} {i}: {p:?} {g}");
                    }
                }
            }
            println!("{seed}: {home} leaves in two minutes, {below} below, {out} out, longest {worst:.0} s, {:.1} dug at {:.2}", sc.dug, nest.angle);
            assert!(home >= 6 && below * 6 > out && out * 8 > below && worst < 111.0);
            // At night they are all asleep below.
            sim.day = 3.02;
            (0..4200).for_each(|_| sc.animate(&mut sim, 1.0 / 60.0, 1.0));
            let (ants, abed) = sim.bugs.iter().filter(|b| b.kind == BugKind::Ant).fold((0, 0), |n, b| (n.0 + 1, n.1 + (b.errand.below && b.sleep > 0.9) as usize));
            assert!(abed * 10 >= ants * 9, "{seed}: {abed} of {ants}");
        }
    }

    #[test]
    fn the_nest_copes_with_ornaments() {
        let mut sim = Sim::new(2);
        let mut sc = Scene::new(2);
        (0..900).for_each(|_| sc.animate(&mut sim, 1.0 / 60.0, 1.0));
        let nest = sc.land.nest.clone().unwrap();
        let q = nest.doors().next().unwrap().1;
        sc.land.trinkets.push(Trinket { item: Item::Castle, at: vec2(q.x, q.z), turn: 0.0 });
        sc.land.rearranged();
        // One door shut is no matter; the ants use the others.
        let now = sc.land.nest.clone().unwrap();
        assert!(now.angle == nest.angle && now.doors().count() < nest.doors().count() && now.front().0 != 0);
        (0..3600).for_each(|_| sc.animate(&mut sim, 1.0 / 60.0, 1.0));
        assert!(sim.bugs.iter().any(|b| b.errand.below) && sim.bugs.iter().any(|b| b.kind == BugKind::Ant && !b.errand.below));
        // With all of them shut they must move house.
        for (_, q) in now.doors() {
            sc.land.trinkets.push(Trinket { item: Item::Castle, at: vec2(q.x, q.z), turn: 0.0 });
        }
        sc.land.rearranged();
        assert!(sc.land.nest.as_ref().is_none_or(|n| n.angle != nest.angle));
        (0..3600).for_each(|_| sc.animate(&mut sim, 1.0 / 60.0, 1.0));
        assert!(sim.bugs.iter().filter(|b| b.kind == BugKind::Ant).all(|b| to_globe(b.pos).is_finite()));
    }

    #[test]
    fn treats_are_found_and_eaten() {
        for seed in 0..4 {
            let mut sim = Sim::new(seed);
            let mut sc = Scene::new(seed);
            sim.day = 2.4;
            (0..60).for_each(|_| sc.animate(&mut sim, 1.0 / 60.0, 1.0));
            let was = sim.spirits();
            for (x, y) in (0..90).map(|i| (60.0 + (i % 10) as f32 * 20.0, 60.0 + (i / 10) as f32 * 22.0)) {
                sc.toss(x, y, Treat::Honey, &sim);
            }
            let n = sc.morsels.len();
            let both = sc.morsels.iter().any(|m| m.wet) && sc.morsels.iter().any(|m| !m.wet);
            assert!(n > 30 && both && !sc.toss(2.0, 2.0, Treat::Honey, &sim));
            let before = sim.totals();
            (0..1200).for_each(|_| sc.animate(&mut sim, 1.0 / 60.0, 1.0));
            assert!(sim.spirits() > was + 0.25, "{seed}: {was} {}", sim.spirits());
            before.iter().zip(sim.totals()).for_each(|(a, b)| assert!((a - b).abs() < 1e-9));
            (0..4000).for_each(|_| sc.animate(&mut sim, 1.0 / 60.0, 1.0));
            assert!(sc.morsels.is_empty());
        }
    }

    #[test]
    fn insects_sleep_in_the_castle() {
        let mut slept = 0;
        for seed in 0..6 {
            let mut sim = Sim::new(seed);
            let mut sc = Scene::new(seed);
            sim.stock(crate::genes::Kind::Beetle, 6);
            sc.animate(&mut sim, 1.0 / 60.0, 1.0);
            let level = Scene::level_y(&sim);
            let spots = (0..40 * 40).map(|i| vec2((i % 40) as f32, (i / 40) as f32) * 0.045 - 0.9);
            let spot = spots.filter(|q| sc.land.base(*q) > level + 0.05).find_map(|q| sc.land.nearest(Item::Castle, q, None).filter(|p| sc.land.base(*p) > level + 0.04));
            let Some(q) = spot else { continue };
            sc.place(Item::Castle, q, None);
            sim.day = 3.02;
            (0..1500).for_each(|_| sc.animate(&mut sim, 1.0 / 60.0, 1.0));
            let n = sc.lodgers(0, &sim);
            let drawn = sc.frame(&sim).beetles.len();
            let all = sim.bugs.iter().filter(|b| b.kind == BugKind::Beetle).count();
            assert_eq!(all - drawn, n, "{seed}");
            slept += n;
            // Everyone is up and about by noon.
            sim.day = 3.5;
            (0..900).for_each(|_| sc.animate(&mut sim, 1.0 / 60.0, 1.0));
            assert_eq!(sc.frame(&sim).beetles.len(), all);
        }
        println!("{slept} beetles slept in castles");
        assert!(slept > 8, "{slept}");
    }

    #[test]
    fn tunnels_flood_when_the_soil_is_wet() {
        let mut sim = Sim::new(2);
        let mut sc = Scene::new(2);
        sim.stock(crate::genes::Kind::Ant, 8);
        (0..3600).for_each(|_| sc.animate(&mut sim, 1.0 / 60.0, 1.0));
        assert!(sc.burrows.to_text().contains("burrows") && sc.burrows.to_text().contains("furrows"));
        let dry = {
            sim.soil *= 0.15 / sim.moisture();
            (0..1500).for_each(|_| sc.animate(&mut sim, 1.0 / 60.0, 1.0));
            sc.frame(&sim).soil.0
        };
        sim.soil *= 0.9 / sim.moisture();
        (0..1800).for_each(|_| sc.animate(&mut sim, 1.0 / 60.0, 1.0));
        assert!(sc.frame(&sim).soil.0 > dry + 0.4);
        // The ants have moved up out of the water, as far as they can.
        let nest = sc.land.nest.clone().unwrap();
        let top = Nest::rooms().filter(|r| Nest::open(*r, sc.dug as usize)).any(|r| sc.dry(&nest, r));
        let wet = sim.bugs.iter().filter(|b| b.kind == BugKind::Ant && b.errand.below && b.errand.edge.is_none() && !sc.dry(&nest, b.errand.from)).count();
        assert!(!top || wet < 4, "{wet}");
    }

    #[test]
    fn animals_sleep_and_wake() {
        for seed in 0..4 {
            let mut sim = Sim::new(seed);
            let mut sc = Scene::new(seed);
            let moved = |sim: &mut Sim, sc: &mut Scene, hour: f64| {
                sim.day = 2.0 + hour / 24.0;
                (0..1500).for_each(|_| sc.animate(sim, 1.0 / 60.0, 1.0));
                let was: Vec<_> = sim.krill.iter().map(|k| k.pos).chain(sim.bugs.iter().map(|b| b.pos)).collect();
                (0..120).for_each(|_| sc.animate(sim, 1.0 / 60.0, 1.0));
                let now: Vec<_> = sim.krill.iter().map(|k| k.pos).chain(sim.bugs.iter().map(|b| b.pos)).collect();
                let far: Vec<f32> = was.iter().zip(&now).map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1])).collect();
                let n = sim.krill.len();
                let flies: Vec<f32> = sim.bugs.iter().zip(&far[n..]).filter(|(b, _)| b.kind == BugKind::Firefly).map(|(_, d)| *d).collect();
                (far[..n].iter().sum::<f32>() / n as f32, flies.iter().sum::<f32>() / flies.len() as f32)
            };
            let (krill_day, flies_day) = moved(&mut sim, &mut sc, 12.0);
            assert!(sim.krill.iter().all(|k| k.sleep <= 0.0));
            assert!(sim.bugs.iter().all(|b| (b.sleep > 0.8) == (b.kind == BugKind::Firefly)), "{:?}", sim.bugs.iter().map(|b| (b.kind, b.sleep)).collect::<Vec<_>>());
            let (krill_night, flies_night) = moved(&mut sim, &mut sc, 0.5);
            assert!(sim.krill.iter().all(|k| k.sleep > 0.9));
            println!("{seed}: krill {krill_day:.1} by day, {krill_night:.1} by night; fireflies {flies_day:.1}, {flies_night:.1}");
            assert!(krill_day > krill_night * 4.0 && flies_night > flies_day * 4.0);
            // A tap wakes those nearby, and they settle again.
            sc.tap(MID_X + 20.0, MID_Y + 60.0, &mut sim);
            assert!(sim.krill.iter().any(|k| k.sleep < 0.0));
            (0..600).for_each(|_| sc.animate(&mut sim, 1.0 / 60.0, 1.0));
            assert!(sim.krill.iter().all(|k| k.sleep > 0.9));
        }
    }

    #[test]
    fn what_is_drawn_can_be_clicked_from_any_side() {
        let mut sim = Sim::new(5);
        let mut sc = Scene::new(5);
        (0..120).for_each(|_| sc.animate(&mut sim, 1.0 / 60.0, 1.0));
        for side in 0..8 {
            sc.eye = Eye::at(side as f32 * TAU / 8.0);
            let Eye { view, right, up, .. } = sc.eye;
            assert!(view.dot(right).abs() < 1e-5 && view.dot(up).abs() < 1e-5 && right.cross(up).distance(view) < 1e-5);
            // Each krill in plain sight is found at the place it is drawn.
            let (mut found, mut tried) = (0, 0);
            for k in &sim.krill {
                let Some((p, _)) = sc.around(Subject::Krill(k.lifespan), &sim) else { continue };
                let at = sc.picture(p);
                tried += 1;
                found += matches!(sc.pick(at.x, at.y, 1.0, &sim), Some(Subject::Krill(_))) as usize;
            }
            assert!(found * 2 > tried, "side {side}: {found} of {tried}");
            // The ground under a point is drawn back at that point.
            let mut hits = 0;
            for i in 0..400 {
                let at = vec2(20.0 + (i % 20) as f32 * 15.0, 20.0 + (i / 20) as f32 * 15.0);
                if let Some(q) = sc.ground(at.x, at.y) {
                    // The slice of earth against the glass leads to the ground above it.
                    let flat = (at - vec2(MID_X, MID_Y)) / RS;
                    let glass = right * flat.x - up * flat.y + view * (1.0 - flat.length_squared()).max(0.0).sqrt() * 0.99;
                    if glass.y < sc.land.base(vec2(glass.x, glass.z)) {
                        continue;
                    }
                    hits += 1;
                    let back = sc.picture(vec3(q.x, sc.land.base(q), q.y));
                    assert!(back.distance(at) < 3.0, "side {side}: {at} {back}");
                }
            }
            assert!(hits > 40, "side {side}: {hits}");
        }
    }

    #[test]
    fn hunters_reach_their_quarry() {
        let (mut caught, mut lost, mut leaps) = ([0; 2], 0, 0);
        for seed in 0..4 {
            let mut sim = Sim::new(seed);
            let mut sc = Scene::new(seed);
            for _ in 0..9000 {
                let was: Vec<f64> = sim.bugs.iter().filter(|b| b.chase.quarry != 0.0).map(|b| b.lifespan).collect();
                let far: Vec<f64> = sim.bugs.iter().filter(|b| b.chase.far).map(|b| b.lifespan).collect();
                sim.advance(1.0 / 60.0 / crate::ui::DAY_SECONDS);
                for id in was {
                    lost += (far.contains(&id) && sim.bugs.iter().any(|b| b.lifespan == id && b.chase.quarry == 0.0)) as usize;
                }
                for c in &sim.catches {
                    caught[(c.by == BugKind::Perch) as usize] += 1;
                    let at = sim.bugs.iter().filter(|b| b.kind == c.by).map(|b| to_globe(b.pos).distance(to_globe(c.at))).fold(9.0, f32::min);
                    assert!(at < 0.25, "{:?} {at}", c.by);
                }
                sc.animate(&mut sim, 1.0 / 60.0, 1.0);
                let level = Scene::level(&sim);
                for b in sim.bugs.iter().filter(|b| b.kind.hunts()) {
                    leaps += (b.errand.leap > 0.0) as usize;
                    let ground = sc.land.h(b.pos[0], b.pos[1]);
                    if b.kind == BugKind::Perch {
                        assert!(b.pos[2] < level && b.pos[2] > ground, "{:?} {level} {ground}", b.pos);
                    } else {
                        assert!(ground > level - 2.5, "{ground} {level}");
                    }
                }
            }
        }
        println!("REACH caught {caught:?}, out of reach {lost}, frames in the air {leaps}");
        assert!(caught.iter().all(|c| *c >= 4) && leaps > 100 && lost < 3 * (caught[0] + caught[1]));
    }

    #[test]
    fn krill_travel_about_the_pond() {
        for seed in 0..4 {
            let mut sim = Sim::new(seed);
            let mut sc = Scene::new(seed);
            sc.animate(&mut sim, 1.0 / 60.0, 1.0);
            let mut far = vec![0.0f32; sim.krill.len()];
            let mut reach = far.clone();
            let start: Vec<_> = sim.krill.iter().map(|k| k.pos).collect();
            for _ in 0..1200 {
                let was: Vec<_> = sim.krill.iter().map(|k| k.pos).collect();
                sc.animate(&mut sim, 1.0 / 60.0, 1.0);
                for (i, k) in sim.krill.iter().enumerate() {
                    far[i] += (k.pos[0] - was[i][0]).hypot(k.pos[1] - was[i][1]);
                    reach[i] = reach[i].max((k.pos[0] - start[i][0]).hypot(k.pos[1] - start[i][1]));
                }
            }
            // Over twenty seconds: lengths swum, and how far from where they began.
            let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
            println!("{seed}: swam {:.0}, reached {:.0}, least {:.0}", mean(&far), mean(&reach), reach.iter().cloned().fold(999.0, f32::min));
            // They should get about, but calmly.
            assert!((180.0..330.0).contains(&mean(&far)) && mean(&reach) > 45.0);
        }
    }

    #[test]
    fn particles_stay_in_bounds_all_year() {
        let mut sim = Sim::new(3);
        let mut sc = Scene::new(3);
        let mut most = 0;
        for i in 0..5000 {
            sim.advance(0.01);
            sc.animate(&mut sim, 1.0 / 30.0, 1.0);
            if i % 400 == 0 {
                for f in [Flourish::Hatch, Flourish::Skim, Flourish::Prune] {
                    sc.flourish(f, &sim);
                }
            }
            let f = sc.frame(&sim);
            most = most.max(f.sparks.iter().map(Vec::len).max().unwrap());
            for m in &sc.motes {
                assert!(m.p.is_finite() && (m.front || m.p.length() < 1.0), "{:?} {:?} {:?}", m.way, m.look, m.p);
            }
            assert!(f.krill.iter().all(|k| k.pos.iter().chain(&k.dir).all(|v| v.is_finite())));
        }
        assert!(most < 1600, "{most}");
        assert!(sc.motes.len() < MOST, "{}", sc.motes.len());
    }
}
