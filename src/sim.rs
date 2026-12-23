//! The ecosystem. No drawing in here, so it can be tested on its own.
//!
//! The tank is sealed. Four things only ever move between pools:
//!   carbon    co2 + everything alive or rotting
//!   oxygen    o2 (air) + o2 (water) + co2
//!   nutrients dissolved + locked in stone + NUTRIENT_RATIO * organic matter
//!   water     pond + soil + vapour
//! Animals bought in the shop are swapped for the same weight of dead matter.
//! Time is measured in days.

use crate::genes::{Genes, Kind};
use crate::temper::{Nature, Temper, Treat};

/// Nutrient bound up in each unit of organic carbon.
pub const NUTRIENT_RATIO: f64 = 0.25;
/// Oxygen held by the pond at 100% on the gauge.
pub const O2_WATER_REF: f64 = 10.0;
const O2_AIR_REF: f64 = 80.0;
const SOIL_CAP: f64 = 50.0;
pub const MAX_KRILL: usize = 130;
/// Animals lay once they reach this size.
pub const KRILL_LAYS: f64 = 0.42;
pub const BUG_LAYS: f64 = 0.3;
/// What one egg weighs.
const KRILL_EGG: f64 = 0.06;
const BUG_EGG: f64 = 0.08;
/// Beetles and fireflies are each capped at this many.
pub const MAX_BUGS: usize = 26;
pub const MAX_ANTS: usize = 60;
/// Hunters are few, so that there is always something left to hunt.
pub const MAX_SPIDERS: usize = 5;
pub const MAX_PERCH: usize = 4;
/// How long a hunt lasts, in days, and how often it ends in a meal.
const CHASE: f64 = 0.16;
const CATCH: f64 = 0.55;
/// Days in a year; each season is a quarter of it.
pub const YEAR: f64 = 48.0;
/// Biology advances in fixed steps of this many days.
pub const STEP: f64 = 1.0 / 480.0;

#[derive(Clone)]
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    /// A separate stream, so that using more or less of it changes nothing else.
    pub fn fork(&mut self) -> Rng {
        self.f();
        let mut r = Rng::new(self.0);
        r.f();
        r
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

/// Every control is a slider from 0 to 1.
#[derive(Clone, Copy)]
pub struct Controls {
    pub light: f64,
    pub day_len: f64,
    pub heat: f64,
    pub pump: f64,
    pub mist: f64,
    pub minerals: f64,
}
impl Default for Controls {
    fn default() -> Self {
        Controls { light: 0.6, day_len: 14.0 / 24.0, heat: 0.42, pump: 0.45, mist: 0.5, minerals: 0.4 }
    }
}
impl Controls {
    pub fn hours(&self) -> f64 {
        self.day_len * 24.0
    }
    pub fn thermostat(&self) -> f64 {
        10.0 + self.heat * 24.0
    }
}

#[derive(Clone)]
pub struct Krill {
    pub mass: f64,
    pub peak: f64,
    pub age: f64,
    pub lifespan: f64,
    pub health: f64,
    pub rest: f64,
    pub temper: Temper,
    pub genes: Genes,
    // Movement belongs to the scene; it has no effect on the biology.
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub phase: f32,
    pub placed: bool,
    /// 0 awake, 1 fast asleep. Below 0 it has been startled.
    pub sleep: f32,
}
impl Krill {
    fn new(mass: f64, age: f64, genes: Genes, rng: &mut Rng) -> Self {
        Krill {
            genes,
            temper: Temper::default(),
            mass,
            peak: mass,
            age,
            lifespan: rng.range(26.0, 72.0) as f64,
            health: 1.0,
            rest: rng.range(1.0, 4.0) as f64,
            pos: [0.0; 3],
            vel: [0.0; 3],
            phase: rng.f() * 6.28,
            placed: false,
            sleep: 0.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum BugKind {
    /// Crawls on the bank and eats fallen litter.
    Beetle,
    /// Sips from ferns and moss, and glows after dark.
    Firefly,
    /// Carries fallen litter home to a nest, and composts it into nutrients.
    Ant,
    /// A jumping spider that hunts beetles and ants on the bank.
    Spider,
    /// A small fish that hunts krill. It is no insect, but it lives by the same
    /// rules as they do.
    Perch,
}
impl BugKind {
    pub const ALL: [BugKind; 5] = [BugKind::Beetle, BugKind::Firefly, BugKind::Ant, BugKind::Spider, BugKind::Perch];
    pub fn hunts(self) -> bool {
        matches!(self, BugKind::Spider | BugKind::Perch)
    }
    fn from(kind: Kind) -> Option<BugKind> {
        match kind {
            Kind::Beetle => Some(BugKind::Beetle),
            Kind::Firefly => Some(BugKind::Firefly),
            Kind::Ant => Some(BugKind::Ant),
            Kind::Spider => Some(BugKind::Spider),
            Kind::Perch => Some(BugKind::Perch),
            _ => None,
        }
    }
    /// How long it lives, beside a beetle.
    fn span(self) -> f64 {
        [1.0, 1.0, 1.8, 2.2, 3.2][self as usize]
    }
    /// How big it is beside the other insects. Everything about its weight
    /// goes by this.
    pub fn scale(self) -> f64 {
        [1.0, 1.0, 0.4, 1.6, 3.0][self as usize]
    }
    pub fn most(self) -> usize {
        [MAX_BUGS, MAX_BUGS, MAX_ANTS, MAX_SPIDERS, MAX_PERCH][self as usize]
    }
    fn egg(self) -> f64 {
        BUG_EGG * self.scale()
    }
    pub fn kind(self) -> Kind {
        [Kind::Beetle, Kind::Firefly, Kind::Ant, Kind::Spider, Kind::Perch][self as usize]
    }
}

/// Where an ant is in its nest or out of it. Like movement, this belongs to the
/// scene and is not saved.
#[derive(Clone, Copy, Default)]
pub struct Errand {
    /// In the nest, on the way from one room to the next.
    pub below: bool,
    pub from: usize,
    pub edge: Option<usize>,
    /// How far along the tunnel, 0 to 1, and which room it is making for.
    pub along: f32,
    pub goal: usize,
    pub wait: f32,
    /// Carrying a piece of leaf.
    pub load: bool,
    /// Out on the ground: where it is going, and for how long it has been out.
    pub aim: [f32; 2],
    pub out: f32,
    pub swerve: f32,
    /// How far through its leap a spider is, 0 to 1.
    pub leap: f32,
}

/// What a hunter is after.
#[derive(Clone, Copy, Default)]
pub struct Chase {
    /// The lifespan of its quarry, or 0 while it is not hunting.
    pub quarry: f64,
    /// Days until it pounces, or until it may hunt again.
    pub left: f64,
    /// The scene sets this if the quarry is too far off to be caught.
    pub far: bool,
}

/// A hunter's meal, for the scene to show.
#[derive(Clone, Copy)]
pub struct Catch {
    pub id: f64,
    pub by: BugKind,
    pub at: [f32; 3],
}

#[derive(Clone)]
pub struct Bug {
    pub kind: BugKind,
    pub mass: f64,
    pub age: f64,
    pub lifespan: f64,
    pub health: f64,
    pub rest: f64,
    pub temper: Temper,
    pub genes: Genes,
    // As with krill, movement belongs to the scene.
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub phase: f32,
    pub placed: bool,
    /// 0 awake, 1 fast asleep. Below 0 it has been startled.
    pub sleep: f32,
    /// What an ant is about.
    pub errand: Errand,
    pub chase: Chase,
}
impl Bug {
    fn new(kind: BugKind, mass: f64, genes: Genes, rng: &mut Rng) -> Self {
        Bug {
            genes,
            temper: Temper::default(),
            kind,
            mass,
            age: 0.0,
            lifespan: rng.range(14.0, 30.0) as f64 * kind.span(),
            health: 1.0,
            rest: rng.range(2.0, 5.0) as f64,
            pos: [0.0; 3],
            vel: [0.0; 3],
            phase: rng.f() * 6.28,
            placed: false,
            sleep: 0.0,
            errand: Default::default(),
            chase: Default::default(),
        }
    }
    /// A fish swims just as krill do, so the scene moves it as one.
    pub fn as_swimmer(&self) -> Krill {
        Krill {
            mass: self.mass,
            peak: self.mass,
            age: self.age,
            lifespan: self.lifespan,
            health: self.health,
            rest: self.rest,
            temper: self.temper,
            genes: self.genes,
            pos: self.pos,
            vel: self.vel,
            phase: self.phase,
            placed: self.placed,
            sleep: self.sleep,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood {
    Thriving,
    Stable,
    Strained,
    Failing,
    Silent,
}

pub struct Sample {
    pub krill: f32,
    pub algae: f32,
    pub plants: f32,
    /// Beetles, fireflies and ants. Unknown in saves from before they were counted.
    pub bugs: Option<[f32; 3]>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Plant {
    Weed,
    Moss,
    Fern,
}

/// How a kind of plant is doing. The first four run from 0 to 1; the rates are
/// shares of its own mass each day.
pub struct Growth {
    pub warm: f64,
    pub light: f64,
    pub food: f64,
    pub water: f64,
    pub gain: f64,
    pub burn: f64,
    pub shed: f64,
    /// How badly its surroundings are harming it.
    pub stress: f64,
}

pub struct Sim {
    pub day: f64,
    pub ctl: Controls,
    pub co2: f64,
    pub o2_air: f64,
    pub o2_water: f64,
    pub nutrients: f64,
    pub stone: f64,
    pub algae: f64,
    pub weed: f64,
    pub moss: f64,
    pub fern: f64,
    pub detritus: f64,
    pub litter: f64,
    pub cysts: f64,
    pub krill: Vec<Krill>,
    pub bugs: Vec<Bug>,
    /// Resting eggs, by `BugKind`.
    pub bug_eggs: [f64; 5],
    /// Average traits of each plant, by `Plant`, and of the resting eggs:
    /// krill, then by `BugKind`.
    pub plant_genes: [Genes; 3],
    pub egg_genes: [Genes; 6],
    pub pond: f64,
    pub soil: f64,
    pub vapour: f64,
    pub temp: f64,
    pub light_now: f64,
    /// How well ants have loosened the soil, 0 to 1. Worked out each step.
    tilth: f64,
    /// How many animals there are for spiders and for perch to hunt.
    game: [f64; 2],
    /// Upgrades owned, in the order of `shop::GEAR`. Saved with the pearls.
    pub gear: [bool; 4],
    /// Where krill died since the scene last looked, for the sinking husks.
    pub deaths: Vec<[f32; 3]>,
    /// What hunters have caught since the scene last looked.
    pub catches: Vec<Catch>,
    pub history: Vec<Sample>,
    next_sample: f64,
    backlog: f64,
    rng: Rng,
}

/// Bell-shaped temperature response.
fn warmth(t: f64, best: f64, width: f64) -> f64 {
    (-((t - best) / width).powi(2)).exp()
}
/// Saturating response: 0 at nothing, 0.5 at `half`.
fn sat(x: f64, half: f64) -> f64 {
    x.max(0.0) / (x.max(0.0) + half)
}
pub fn ramp(x: f64, zero: f64, one: f64) -> f64 {
    ((x - zero) / (one - zero)).clamp(0.0, 1.0)
}

impl Sim {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let krill = (0..18)
            .map(|_| {
                let (m, a) = (rng.range(0.15, 0.45) as f64, rng.range(2.0, 18.0) as f64);
                let g = Genes::default().varied(1.0, &mut rng);
                Krill::new(m, a, g, &mut rng)
            })
            .collect();
        let bugs = (0..29)
            .map(|i| {
                let g = Genes::default().varied(1.0, &mut rng);
                let kind = if i < 6 { BugKind::Beetle } else if i < 11 { BugKind::Firefly } else { BugKind::Ant };
                Bug::new(kind, 0.2 * kind.scale(), g, &mut rng)
            })
            .collect();
        // A pair of each hunter. Their dice are their own.
        let mut dice = Rng::new(seed + 7001);
        let hunters = [BugKind::Spider, BugKind::Spider, BugKind::Perch, BugKind::Perch].map(|kind| {
            let g = Genes::default().varied(1.0, &mut dice);
            let mut b = Bug::new(kind, 0.24 * kind.scale(), g, &mut dice);
            b.chase.left = dice.range(0.3, 1.2) as f64;
            b
        });
        let bugs: Vec<Bug> = std::iter::Iterator::chain(Vec::into_iter(bugs), hunters).collect();
        let mut s = Sim {
            day: 0.3,
            ctl: Controls::default(),
            co2: 44.0,
            o2_air: O2_AIR_REF,
            o2_water: 9.0,
            nutrients: 5.0,
            stone: 14.0,
            algae: 11.0,
            weed: 13.0,
            moss: 9.0,
            fern: 10.0,
            detritus: 3.0,
            litter: 3.0,
            cysts: 0.6,
            krill,
            bugs,
            bug_eggs: [0.2, 0.2, 0.2, 0.26, 0.48],
            plant_genes: Default::default(),
            egg_genes: Default::default(),
            pond: 80.0,
            soil: 31.0,
            vapour: 5.0,
            temp: 21.0,
            light_now: 0.0,
            tilth: 0.0,
            game: [0.0; 2],
            gear: [false; 4],
            deaths: vec![],
            catches: vec![],
            history: vec![],
            next_sample: 0.0,
            backlog: 0.0,
            rng,
        };
        s.sample();
        s
    }

    /// Advance by any amount of time, in fixed steps.
    pub fn advance(&mut self, days: f64) {
        self.backlog += days;
        while self.backlog >= STEP {
            self.backlog -= STEP;
            self.step(STEP);
        }
    }

    pub fn lamp(&self) -> f64 {
        let h = self.ctl.hours();
        if h < 0.5 {
            return 0.0;
        }
        if h > 23.5 {
            return 1.0;
        }
        let from_noon = (self.day.fract() * 24.0 - 12.0).abs();
        ((h / 2.0 - from_noon) / 1.2 + 0.5).clamp(0.0, 1.0)
    }

    /// The hours at which an animal rises and goes to bed. Most follow the lamp,
    /// fireflies the dark, and each keeps slightly different hours. However
    /// long the lamp is lit, everyone gets some sleep.
    pub fn hours_of(&self, nocturnal: bool, lifespan: f64) -> (f64, f64) {
        let half = (self.ctl.hours() / 2.0).clamp(4.0, 9.5);
        let quirk = |k: f64| (lifespan * k).fract() * 2.0 - 1.0;
        let (dawn, dusk) = (12.0 - half + quirk(7.13), 12.0 + half + 0.4 + quirk(11.7));
        if nocturnal { (dusk, dawn) } else { (dawn, dusk) }
    }
    /// Is it bedtime for this animal?
    pub fn bedtime(&self, nocturnal: bool, lifespan: f64) -> bool {
        let (rise, bed) = self.hours_of(nocturnal, lifespan);
        let h = self.day.fract() * 24.0;
        if rise < bed { h < rise || h >= bed } else { h >= bed && h < rise }
    }

    /// The season in the room outside: spring, summer, autumn, winter. The
    /// globe is sealed, so nothing in here goes by it.
    /// They fade into one another and always add up to one.
    pub fn seasons(&self) -> [f64; 4] {
        [6.0, 18.0, 30.0, 42.0].map(|peak| ((self.day - peak) * std::f64::consts::TAU / YEAR).cos().max(0.0).powi(2))
    }
    /// The calendar: which season it is, and the day within it from 1.
    pub fn calendar(&self) -> (&'static str, i32) {
        let d = self.day % YEAR;
        (["Spring", "Summer", "Autumn", "Winter"][(d / 12.0) as usize % 4], (d % 12.0) as i32 + 1)
    }
    fn photosynthesis(&mut self, want: f64) -> f64 {
        let a = want.min(self.co2 * 0.5).min(self.nutrients * 0.5 / NUTRIENT_RATIO).max(0.0);
        self.co2 -= a;
        self.nutrients -= a * NUTRIENT_RATIO;
        a
    }
    /// Burn organic carbon with oxygen. Returns what could actually be burned.
    fn respire(&mut self, want: f64, in_water: bool) -> f64 {
        let o2 = if in_water { &mut self.o2_water } else { &mut self.o2_air };
        let a = want.min(*o2 * 0.5).max(0.0);
        *o2 -= a;
        self.co2 += a;
        self.nutrients += a * NUTRIENT_RATIO;
        a
    }

    pub fn growth(&self, p: Plant) -> Growth {
        self.growth_with(p, &self.plant_genes[p as usize])
    }
    /// Moss likes it wet and mild, ferns just damp. Waterweed is slow and steady.
    /// Every inherited strength costs some speed.
    fn growth_with(&self, p: Plant, g: &Genes) -> Growth {
        let (t, lamp, wet) = (self.temp, self.light_now, self.moisture());
        let pace = 2f64.powf((t - 20.0) / 10.0);
        let breath = ramp(self.oxygen(), 0.02, 0.3);
        let (thrift, dry) = if p == Plant::Weed { (g.lean, 0.0) } else { (0.0, g.lean) };
        let food = sat(self.nutrients, 1.6 * (1.0 - 0.6 * thrift)) * sat(self.co2, 9.0);
        // Tunnels let air and water down to the roots.
        let loose = 1.0 + 0.15 * self.tilth;
        let scorch = if self.gear[2] { 0.0 } else { ramp(lamp, 0.8, 1.0) };
        let (best, half, water, most, base, harm) = match p {
            Plant::Weed => (21.0, 0.22, 1.0, 60.0, 0.035, 0.3 * ramp(t - g.warm, 29.0, 35.0) + 0.1 * (1.0 - breath)),
            Plant::Moss => {
                let water = ramp(wet, 0.25 - 0.15 * dry, 0.55 - 0.27 * dry);
                (19.0, 0.2, water, 40.0, 0.0375, 0.22 * (1.0 - water) + 0.2 * scorch)
            }
            Plant::Fern => {
                let water = ramp(wet, 0.15 - 0.1 * dry, 0.4 - 0.2 * dry) * (1.0 - ramp(wet, 0.8, 0.98));
                (23.0, 0.28, water, 45.0, 0.04, 0.22 * (1.0 - water) + 0.1 * scorch)
            }
        };
        let (mass, seen, rate, burn) = match p {
            // Algae shade the pond.
            Plant::Weed => (self.weed, lamp * (-0.022 * self.algae).exp(), 0.62, 0.07 * pace * breath),
            Plant::Moss => (self.moss, lamp, 0.55 * loose, 0.07 * pace),
            Plant::Fern => (self.fern, lamp, 0.62 * loose, 0.07 * pace),
        };
        let (warm, light) = (warmth(t - g.warm, best, 9.0), sat(seen, half * (1.0 - 0.6 * g.tough)));
        let gain = rate * (1.0 - 0.185 * g.tough) * (1.0 - 0.18 * g.lean) * warm * light * food * water * (1.0 - mass / most).max(0.0);
        Growth { warm, light, food, water, gain, burn, shed: base + harm, stress: (harm / 0.22).min(1.0) }
    }
    /// What is hurting a krill: too little oxygen, and heat or cold.
    pub fn krill_harm(&self, g: &Genes) -> (f64, f64) {
        let t = self.temp - g.warm;
        (1.0 - ramp(self.oxygen(), 0.12 - 0.07 * g.tough, 0.4 - 0.2 * g.tough), ramp(t, 27.0, 33.0) + ramp(-t, -12.0, -7.0))
    }
    /// What is hurting an insect: cold, heat, flooding and dry soil. For a perch
    /// the last is thin water.
    pub fn bug_harm(&self, kind: BugKind, g: &Genes) -> [f64; 4] {
        let t = self.temp - g.warm;
        if kind == BugKind::Perch {
            // Water keeps it from flood and drought, but it needs air in it.
            let gasp = 1.0 - ramp(self.oxygen(), 0.10 - 0.06 * g.tough, 0.32 - 0.16 * g.tough);
            return [0.5 * ramp(-t, -8.0, -4.0), 0.6 * ramp(t, 29.0, 34.0), 0.0, 0.8 * gasp];
        }
        [
            0.5 * ramp(-t, -9.0, -4.0) * (1.0 - 0.3 * g.tough),
            0.6 * ramp(t, 31.0, 36.0),
            0.5 * ramp(self.moisture(), 0.92, 1.0) * (1.0 - 0.6 * g.tough),
            if kind == BugKind::Ant { 0.5 * ramp(-self.moisture(), -0.28, -0.12) * (1.0 - 0.6 * g.tough) } else { 0.0 },
        ]
    }
    /// What a krill takes of algae and of scraps, and what it burns: shares of
    /// its mass each day while it is small and has plenty of room to grow.
    fn krill_meals(&self, g: &Genes) -> (f64, f64, f64) {
        let gasp = self.krill_harm(g).0;
        let appetite = warmth(self.temp - g.warm, 21.0, 10.0) * (1.0 - 0.8 * gasp) * (1.0 - 0.3 * g.lean);
        let need = 1.0 - 0.6 * g.lean;
        let burn = 0.085 * (1.0 - 0.35 * g.lean) * (1.0 + 0.35 * g.tough);
        (1.1 * appetite * sat(self.algae * self.algae, 36.0 * need), 0.35 * appetite * sat(self.detritus, 6.0 * need), burn)
    }
    /// The same for an insect's one kind of food.
    fn bug_meals(&self, kind: BugKind, g: &Genes) -> (f64, f64) {
        let appetite = 0.9 * warmth(self.temp - g.warm, kind.kind().best(), 9.0) * (1.0 - 0.3 * g.lean);
        let need = 1.0 - 0.6 * g.lean;
        let found = match kind {
            BugKind::Beetle => sat(self.litter, 2.0 * need),
            // They clear up every last scrap, so they are hard to starve.
            BugKind::Ant => 0.62 * sat(self.litter, 2.0 * need),
            // Grazing eases off when greenery is thin, so it can recover.
            BugKind::Firefly => sat(self.fern * self.fern, 110.0 * need),
            BugKind::Spider => sat(self.game[0], 12.0 * need),
            BugKind::Perch => sat(self.game[1], 15.0 * need),
        };
        (appetite * found, if kind.hunts() { 0.055 } else { 0.065 } * (1.0 - 0.35 * g.lean) * (1.0 + 0.3 * g.tough))
    }
    /// How much litter each unit of ant composts in a day, beyond what it eats.
    fn gathers(&self) -> f64 {
        0.30 * sat(self.litter, 6.0) * warmth(self.temp, Kind::Ant.best(), 11.0) * (1.0 - ramp(self.moisture(), 0.90, 1.0))
    }
    /// Nutrients that the ants free from litter each day.
    pub fn ant_yield(&self) -> f64 {
        let rate = self.gathers();
        let one = |b: &Bug| rate * b.mass + 0.3 * self.bug_meals(b.kind, &b.genes).0 * b.mass * (1.0 - b.mass / (0.6 * b.kind.scale())).max(0.0);
        self.bugs.iter().filter(|b| b.kind == BugKind::Ant).map(one).sum::<f64>() * NUTRIENT_RATIO
    }
    /// How well an animal does here just now. Mates go by this, and it is
    /// nothing more than what the animal gains less what it loses.
    fn krill_fitness(&self, g: &Genes) -> f64 {
        let (graze, scraps, burn) = self.krill_meals(g);
        let (gasp, heat) = self.krill_harm(g);
        0.3 * (graze + scraps) - burn - 1.1 * gasp - 0.8 * heat
    }
    fn bug_fitness(&self, kind: BugKind, g: &Genes) -> f64 {
        let (bite, burn) = self.bug_meals(kind, g);
        0.3 * bite - burn - self.bug_harm(kind, g).iter().sum::<f64>()
    }
    /// The best of a few candidates met at random.
    fn mate(pool: &[Genes], fitness: impl Fn(&Genes) -> f64, rng: &mut Rng) -> Option<Genes> {
        if pool.is_empty() {
            return None;
        }
        (0..6).map(|_| pool[(rng.f() * pool.len() as f32) as usize % pool.len()]).max_by(|a, b| fitness(a).total_cmp(&fitness(b)))
    }
    /// The average traits of everything of one kind that is alive.
    pub fn strain(&self, kind: Kind) -> Option<Genes> {
        let bugs = |k| Genes::mean(self.bugs.iter().filter(|b| b.kind == k).map(|b| b.genes));
        match kind {
            Kind::Krill => Genes::mean(self.krill.iter().map(|k| k.genes)),
            Kind::Beetle => bugs(BugKind::Beetle),
            Kind::Firefly => bugs(BugKind::Firefly),
            Kind::Ant => bugs(BugKind::Ant),
            Kind::Spider => bugs(BugKind::Spider),
            Kind::Perch => bugs(BugKind::Perch),
            Kind::Weed => Some(self.plant_genes[0]),
            Kind::Moss => Some(self.plant_genes[1]),
            Kind::Fern => Some(self.plant_genes[2]),
        }
    }
    /// The temperature that the tank's own krill like best.
    pub fn comfort(&self) -> f64 {
        Kind::Krill.best() + self.strain(Kind::Krill).map_or(self.egg_genes[0].warm, |g| g.warm)
    }

    fn step(&mut self, dt: f64) {
        self.day += dt;
        let c = self.ctl;
        self.light_now = c.light * self.lamp();
        let light = self.light_now;
        self.game = [self.bugs.iter().filter(|b| matches!(b.kind, BugKind::Beetle | BugKind::Ant)).count() as f64, self.krill.len() as f64];
        self.tilth = sat(self.bugs.iter().filter(|b| b.kind == BugKind::Ant).map(|b| b.mass).sum(), 1.2);
        // The lamp warms the globe by day, unless the thermostat evens it out.
        let target = c.thermostat() + if self.gear[1] { 1.0 } else { light * 3.0 };
        self.temp += (target - self.temp) * (dt * 6.0).min(1.0);
        let t = self.temp;
        let pace = 2f64.powf((t - 20.0) / 10.0);

        // Minerals leach out of the stone and slowly settle back.
        let leach = 0.10 * c.minerals * self.stone * dt;
        let settle = 0.12 * (1.0 - c.minerals) * self.nutrients * dt;
        self.stone += settle - leach;
        self.nutrients += leach - settle;

        // Water cycle.
        let evap = (0.05 * self.pond * pace * dt).min(self.pond * 0.5);
        let condense = 0.8 * self.vapour * dt;
        let mist = c.mist * 18.0 * (self.pond / 80.0) * dt;
        let wet = self.moisture();
        let drain = (0.30 * self.soil + 60.0 * (wet - 0.85).max(0.0)) * dt;
        let drink = 0.004 * (self.moss + self.fern) * self.soil * light * dt;
        self.pond += drain + condense * 0.7 - evap - mist;
        self.soil += mist + condense * 0.3 - drain - drink;
        self.vapour += evap + drink - condense;

        // The pump moves oxygen between air and pond. Warm water holds less.
        let holds = O2_WATER_REF * (1.0 - 0.018 * (t - 20.0)) * self.o2_air / O2_AIR_REF;
        let exchange = (holds - self.o2_water) * ((0.6 + 9.0 * c.pump) * if self.gear[0] { 1.6 } else { 1.0 } * dt).min(1.0);
        self.o2_water += exchange;
        self.o2_air -= exchange;

        let food = sat(self.nutrients, 1.6) * sat(self.co2, 9.0);
        let breath = ramp(self.oxygen(), 0.02, 0.3);
        let [weed, moss, fern] = [Plant::Weed, Plant::Moss, Plant::Fern].map(|p| self.growth(p));

        for p in [Plant::Weed, Plant::Moss, Plant::Fern] {
            self.plant_genes[p as usize] = self.plant_genes[p as usize].climb(
                |g| {
                    let r = self.growth_with(p, g);
                    r.gain - r.shed
                },
                dt,
            );
        }

        // Algae: fast, light-hungry, shades everything below it.
        let under = light * (-0.022 * self.algae).exp();
        let g = self.photosynthesis(2.1 * self.algae * warmth(t, 26.0, 11.0) * sat(under, 0.45) * food * dt);
        self.o2_water += g;
        self.algae += g;
        let r = self.respire(0.12 * self.algae * pace * breath * dt, true);
        self.algae -= r;
        let d = (0.05 + 0.009 * self.algae + 0.5 * (1.0 - breath)) * self.algae * dt;
        self.algae -= d;
        self.detritus += d;
        // Wind-blown spores: a trace always survives on the glass.
        if self.algae < 0.3 && self.detritus > 0.1 {
            self.algae += 0.05 * dt;
            self.detritus -= 0.05 * dt;
        }

        // The larger plants. Waterweed is the pond's oxygen reserve.
        let g = self.photosynthesis(weed.gain * self.weed * dt);
        self.o2_water += g;
        self.weed += g;
        self.weed -= self.respire(weed.burn * self.weed * dt, true);
        let d = weed.shed * self.weed * dt;
        self.weed -= d;
        self.detritus += d;
        let g = self.photosynthesis(moss.gain * self.moss * dt);
        self.o2_air += g;
        self.moss += g;
        self.moss -= self.respire(moss.burn * self.moss * dt, false);
        let d = moss.shed * self.moss * dt;
        self.moss -= d;
        self.litter += d;
        let g = self.photosynthesis(fern.gain * self.fern * dt);
        self.o2_air += g;
        self.fern += g;
        self.fern -= self.respire(fern.burn * self.fern * dt, false);
        let d = fern.shed * self.fern * dt;
        self.fern -= d;
        self.litter += d;

        // Spores and root stubs: plants that die back can return from litter.
        for p in [&mut self.weed, &mut self.moss, &mut self.fern] {
            if *p < 1.0 && self.litter > 0.1 {
                *p += 0.08 * dt;
                self.litter -= 0.08 * dt;
            }
        }

        // Rot feeds nutrients back, at the price of oxygen.
        let r = self.respire(0.40 * self.detritus * pace * breath * dt, true);
        self.detritus -= r;
        let r = self.respire(if self.gear[3] { 0.45 } else { 0.30 } * self.litter * pace * (0.2 + wet) * dt, false);
        self.litter -= r;

        self.step_krill(dt, pace);
        self.step_bugs(dt, pace);
        self.step_hunters(dt);

        if self.day >= self.next_sample {
            self.sample();
        }
    }

    fn step_krill(&mut self, dt: f64, pace: f64) {
        let mut babies = vec![];
        let mut all = std::mem::take(&mut self.krill);
        let count = all.len();
        all.retain_mut(|k| {
            k.age += dt;
            k.rest -= dt * (0.8 + 0.4 * k.temper.mood); // the happy breed sooner
            let (gasp, heat) = self.krill_harm(&k.genes);
            let (graze, scraps, burn) = self.krill_meals(&k.genes);
            let room = k.mass * (1.0 - k.mass / 0.75).max(0.0) * dt;
            let graze = (graze * room).min(self.algae * 0.5);
            let scraps = (scraps * room).min(self.detritus * 0.5);
            self.algae -= graze;
            self.detritus -= scraps;
            k.mass += 0.6 * (graze + scraps);
            self.detritus += 0.4 * (graze + scraps);
            k.mass -= self.respire(burn * k.mass * pace * dt, true);
            k.peak = k.peak.max(k.mass);

            let hungry = ramp(-k.mass / k.peak, -0.6, -0.4);
            let harm = 1.1 * gasp + 0.8 * heat + 0.3 * hungry;
            let fed = ramp(k.mass / k.peak, 0.4, 1.0);
            k.temper.settle(Nature::of(k.lifespan), (0.5 * fed + 0.5 * k.health) * (1.0 - harm * 3.0).max(0.0), dt);
            k.health = (k.health + (if harm < 0.05 { 0.35 } else { -harm }) * dt).min(1.0);

            if k.mass > KRILL_LAYS && k.rest <= 0.0 && k.health > 0.7 && count + babies.len() < MAX_KRILL {
                k.rest = self.rng.range(5.0, 10.0) as f64;
                k.mass -= 0.2;
                k.peak = k.mass; // brooding is not starvation
                let mut cyst = 0.04;
                if self.cysts > 1.5 {
                    cyst = 0.0;
                    self.detritus += 0.04;
                }
                self.cysts += cyst;
                let was = self.egg_genes[0];
                self.egg_genes[0] = was.blend(k.genes, cyst / self.cysts.max(0.04));
                for _ in 0..2 {
                    let mut b = Krill::new(0.08, 0.0, k.genes, &mut self.rng);
                    b.pos = k.pos;
                    b.vel = k.vel;
                    b.placed = k.placed;
                    babies.push(b);
                }
            }
            let alive = k.health > 0.0 && k.age < k.lifespan;
            if !alive {
                self.detritus += k.mass;
                if k.placed && self.deaths.len() < 60 {
                    self.deaths.push(k.pos);
                }
            }
            alive
        });
        // The young take after their mother and the best mate she met.
        if !babies.is_empty() {
            let pool: Vec<Genes> = all.iter().filter(|k| k.health > 0.6).map(|k| k.genes).collect();
            let mut rng = self.rng.clone();
            for b in &mut babies {
                let mate = Self::mate(&pool, |g| self.krill_fitness(g), &mut rng).unwrap_or(b.genes);
                b.genes = b.genes.child(mate, &mut rng);
            }
            self.rng = rng;
        }
        all.append(&mut babies);
        self.krill = all;
    }

    fn step_bugs(&mut self, dt: f64, pace: f64) {
        let t = self.temp;
        let wet = self.moisture();
        let mut all = std::mem::take(&mut self.bugs);
        let mut pools: [Vec<Genes>; 5] = Default::default();
        for b in &all {
            pools[b.kind as usize].push(b.genes);
        }
        all.retain_mut(|b| {
            b.age += dt;
            b.rest -= dt * (0.8 + 0.4 * b.temper.mood);
            let harm: f64 = self.bug_harm(b.kind, &b.genes).iter().sum();
            let (bite, burn) = self.bug_meals(b.kind, &b.genes);
            let size = b.kind.scale();
            let hunger = bite * b.mass * (1.0 - b.mass / (0.6 * size)).max(0.0) * dt;
            let food = match b.kind {
                BugKind::Beetle | BugKind::Ant => Some(&mut self.litter),
                BugKind::Firefly => Some(&mut self.fern),
                BugKind::Spider | BugKind::Perch => None, // see `step_hunters`
            };
            let bite = food.map_or(0.0, |food| {
                let bite = hunger.min(*food * 0.5);
                *food -= bite;
                bite
            });
            b.mass += 0.6 * bite;
            self.litter += 0.4 * bite;
            // Ants compost what they carry home, which frees its nutrients. What
            // others leave has yet to rot.
            if b.kind == BugKind::Ant {
                let load = (0.3 * bite + self.gathers() * b.mass * dt).min(self.litter * 0.2);
                self.litter -= self.respire(load, false);
            }
            b.mass -= self.respire(burn * b.mass * pace * dt, b.kind == BugKind::Perch);
            let hungry = ramp(-b.mass / size, -0.07, -0.03);
            let hurt = harm + 0.3 * hungry;
            let fed = ramp(b.mass / size, 0.03, 0.18);
            b.temper.settle(Nature::of(b.lifespan), (0.5 * fed + 0.5 * b.health) * (1.0 - hurt * 3.0).max(0.0), dt);
            b.health = (b.health + (if hurt < 0.05 { 0.3 } else { -hurt }) * dt).min(1.0);
            if b.mass > BUG_LAYS * size && b.rest <= 0.0 && b.health > 0.6 && self.bug_eggs[b.kind as usize] < 0.85 * size.max(1.0) {
                b.rest = self.rng.range(4.0, 8.0) as f64 * if b.kind.hunts() { 1.6 } else { 1.0 };
                b.mass -= 0.15 * size;
                self.bug_eggs[b.kind as usize] += 0.15 * size;
                let mut rng = self.rng.clone();
                let mate = Self::mate(&pools[b.kind as usize], |g| self.bug_fitness(b.kind, g), &mut rng).unwrap_or(b.genes);
                let young = b.genes.child(mate, &mut rng);
                self.rng = rng;
                let eggs = &mut self.egg_genes[1 + b.kind as usize];
                *eggs = eggs.blend(young, (0.15 * size / self.bug_eggs[b.kind as usize]).min(1.0));
            }
            let alive = b.health > 0.0 && b.age < b.lifespan;
            if !alive {
                *if b.kind == BugKind::Perch { &mut self.detritus } else { &mut self.litter } += b.mass;
            }
            alive
        });
        for (i, kind) in BugKind::ALL.into_iter().enumerate() {
            // Eggs hatch when it is mild and damp.
            let mut ready = warmth(t - self.egg_genes[1 + i].warm, 22.0, 7.0) * ramp(wet, 0.15, 0.4);
            if kind.hunts() {
                // A hunter's eggs wait for plenty of game, and for room.
                let (few, many) = if kind == BugKind::Spider { (16.0, 34.0) } else { (9.0, 24.0) };
                ready = 0.10 * warmth(t - self.egg_genes[1 + i].warm, 22.0, 7.0) * ramp(self.game[i - 3], few, many) / (1.0 + pools[i].len() as f64);
            }
            if self.bug_eggs[i] >= kind.egg() && pools[i].len() < kind.most() && (self.rng.f() as f64) < 1.6 * ready * self.bug_eggs[i] / kind.scale() * dt {
                let b = self.emerge(kind);
                all.push(b);
            }
            // A few eggs always lie hidden in the leaf litter.
            if self.bug_eggs[i] < 0.1 * kind.scale().max(1.0) && self.litter > 0.5 {
                self.bug_eggs[i] += 0.009 * dt;
                self.litter -= 0.009 * dt;
            }
        }
        self.bugs = all;
    }

    /// Hunters pick out one animal at a time and go after it. About half get
    /// away, and the last few of any kind hide too well to be found.
    fn step_hunters(&mut self, dt: f64) {
        let mut eaten: Vec<f64> = vec![];
        for i in 0..self.bugs.len() {
            let b = &self.bugs[i];
            if !b.kind.hunts() {
                continue;
            }
            let (kind, size, mut chase) = (b.kind, b.kind.scale(), b.chase);
            chase.left -= dt;
            if chase.quarry != 0.0 {
                let prey = self.prey(kind).into_iter().find(|p| p.0 == chase.quarry);
                match prey {
                    None => chase = Chase { left: 0.1, ..Default::default() },
                    Some((id, at)) if chase.left <= 0.0 => {
                        chase = Chase { left: 0.12, ..chase };
                        chase.quarry = 0.0;
                        if !chase.far && (self.rng.f() as f64) < CATCH {
                            let meal = if kind == BugKind::Perch {
                                self.krill.iter_mut().find(|k| k.lifespan == id).map(|k| std::mem::take(&mut k.mass))
                            } else {
                                self.bugs.iter_mut().find(|b| b.lifespan == id).map(|b| std::mem::take(&mut b.mass))
                            }
                            .unwrap_or(0.0);
                            self.bugs[i].mass += 0.6 * meal;
                            *if kind == BugKind::Perch { &mut self.detritus } else { &mut self.litter } += 0.4 * meal;
                            // A bigger meal keeps it going for longer.
                            chase.left = self.rng.range(0.5, 1.1) as f64 + 3.0 * meal / size;
                            eaten.push(id);
                            if self.catches.len() < 40 {
                                self.catches.push(Catch { id, by: kind, at });
                            }
                        }
                        chase.far = false;
                    }
                    _ => (),
                }
            } else if chase.left <= 0.0 && b.mass < 0.45 * size && b.health > 0.2 && !self.bedtime(false, b.lifespan) {
                chase = Chase { left: 0.05, ..Default::default() };
                let from = b.pos;
                let game: Vec<(f64, [f32; 3])> = self.prey(kind).into_iter().filter(|p| self.bugs.iter().all(|b| b.chase.quarry != p.0)).collect();
                let most = if kind == BugKind::Perch { 30.0 } else { 16.0 };
                let few = if kind == BugKind::Perch { 8 } else { 3 };
                // The scarcer they are, the longer it has to look.
                if game.len() > few && (self.rng.f() as f64) < ramp(game.len() as f64, few as f64, most) {
                    let far = |p: &[f32; 3]| (0..3).map(|i| (p[i] - from[i]).powi(2)).sum::<f32>();
                    let seen: Vec<_> = (0..5).map(|_| game[(self.rng.f() * game.len() as f32) as usize % game.len()]).collect();
                    let near = seen.iter().min_by(|a, b| far(&a.1).total_cmp(&far(&b.1)));
                    chase = Chase { quarry: near.map_or(0.0, |p| p.0), left: CHASE, far: false };
                }
            }
            self.bugs[i].chase = chase;
        }
        if !eaten.is_empty() {
            self.krill.retain(|k| !eaten.contains(&k.lifespan));
            self.bugs.retain(|b| !eaten.contains(&b.lifespan));
        }
    }
    /// All that a hunter could go after: who, and where. Nests are safe, and so
    /// is any kind with only a few left.
    fn prey(&self, kind: BugKind) -> Vec<(f64, [f32; 3])> {
        if kind == BugKind::Perch {
            return self.krill.iter().filter(|k| k.mass > 0.0).map(|k| (k.lifespan, k.pos)).collect();
        }
        let many = |kind, least| self.bugs.iter().filter(|b| b.kind == kind).count() > least;
        let (beetles, ants) = (many(BugKind::Beetle, 5), many(BugKind::Ant, 12));
        let fair = |b: &&Bug| b.mass > 0.0 && (b.kind == BugKind::Beetle && beetles || b.kind == BugKind::Ant && ants && !b.errand.below);
        self.bugs.iter().filter(fair).map(|b| (b.lifespan, b.pos)).collect()
    }

    /// One egg of this kind hatches.
    fn emerge(&mut self, kind: BugKind) -> Bug {
        self.bug_eggs[kind as usize] -= kind.egg();
        let g = self.egg_genes[1 + kind as usize].varied(1.3, &mut self.rng);
        Bug::new(kind, kind.egg(), g, &mut self.rng)
    }

    fn sample(&mut self) {
        self.next_sample = self.day + 0.25;
        let count = |kind| self.bugs.iter().filter(|b| b.kind == kind).count() as f32;
        let bugs = Some([count(BugKind::Beetle), count(BugKind::Firefly), count(BugKind::Ant)]);
        self.history.push(Sample {
            bugs,
            krill: self.krill.len() as f32,
            algae: self.algae as f32,
            plants: self.plants() as f32,
        });
        if self.history.len() > 400 {
            self.history.remove(0);
        }
    }

    // ---- saving ----

    /// Every single-number pool, in the order it is saved.
    fn numbers(&mut self) -> [&mut f64; 30] {
        let c = &mut self.ctl;
        let [beetles, fireflies, ants, spiders, perch] = &mut self.bug_eggs;
        [
            &mut self.day, &mut c.light, &mut c.day_len, &mut c.heat, &mut c.pump, &mut c.mist, &mut c.minerals,
            &mut self.co2, &mut self.o2_air, &mut self.o2_water, &mut self.nutrients, &mut self.stone,
            &mut self.algae, &mut self.weed, &mut self.moss, &mut self.fern, &mut self.detritus, &mut self.litter,
            &mut self.cysts, &mut self.pond, &mut self.soil, &mut self.vapour, &mut self.temp,
            &mut self.next_sample, &mut self.backlog, beetles, fireflies, ants, spiders, perch,
        ]
    }

    pub fn to_text(&mut self) -> String {
        use std::fmt::Write;
        let mut s = format!("krillarium 7\nrng {}\npools", self.rng.0);
        for v in self.numbers() {
            let _ = write!(s, " {v}");
        }
        let join = |g: &Genes| g.numbers().map(|v| v.to_string()).join(" ");
        for (i, g) in self.plant_genes.iter().chain(&self.egg_genes).enumerate() {
            let _ = write!(s, "\nstrain {i} {}", join(g));
        }
        for k in &self.krill {
            let _ = write!(s, "\nkrill {} {} {} {} {} {} {} {} {}", k.mass, k.peak, k.age, k.lifespan, k.health, k.rest, join(&k.genes), k.temper.mood, k.temper.buzz);
        }
        for b in &self.bugs {
            let kind = b.kind as u8;
            let _ = write!(s, "\nbug {kind} {} {} {} {} {} {} {} {}", b.mass, b.age, b.lifespan, b.health, b.rest, join(&b.genes), b.temper.mood, b.temper.buzz);
            if b.kind.hunts() {
                let _ = write!(s, " {} {}", b.chase.quarry, b.chase.left);
            }
        }
        for h in &self.history {
            let _ = write!(s, "\npast {} {} {}", h.krill, h.algae, h.plants);
            if let Some([beetles, fireflies, ants]) = h.bugs {
                let _ = write!(s, " {beetles} {fireflies} {ants}");
            }
        }
        s.push_str("\nend\n");
        s
    }

    /// Rebuild a tank from `to_text`. Anything damaged or unfamiliar gives `None`.
    pub fn from_text(text: &str) -> Option<Sim> {
        let mut lines = text.lines();
        let header = lines.next()?;
        // Before format 6 there were worms, and each becomes a few ants.
        let split = if matches!(header, "krillarium 6" | "krillarium 7") { 1 } else { 3 };
        let pool_count = match header {
            "krillarium 1" => 25, // before there were insects
            "krillarium 2" | "krillarium 3" | "krillarium 4" => 26, // one clutch for all insects
            "krillarium 5" | "krillarium 6" => 28, // before there were hunters
            "krillarium 7" => 30,
            _ => return None,
        };
        let mut s = Sim::new(1);
        s.krill.clear();
        s.bugs.clear();
        s.bug_eggs = [0.0; 5];
        let temper = |v: &[f64]| match v.get(10..12) {
            Some(t) if (0.0..=1.0).contains(&t[0]) && t[1].abs() <= 1.0 => Temper { mood: t[0], buzz: t[1] },
            _ => Temper::default(),
        };
        s.history.clear();
        let mut pools = false;
        for line in lines {
            let (kind, rest) = line.split_once(' ').unwrap_or((line, ""));
            if kind == "rng" {
                s.rng.0 = rest.parse::<u64>().ok().filter(|&n| n != 0)?;
                continue;
            }
            let v: Vec<f64> = rest.split_whitespace().map(|w| w.parse().ok()).collect::<Option<_>>()?;
            if v.iter().any(|n| !n.is_finite() || *n > 1e7) {
                return None;
            }
            match kind {
                "pools" if v.len() == pool_count => {
                    // Only the temperature could ever be below zero.
                    if v.iter().enumerate().any(|(i, n)| *n < 0.0 && i != 22) || v[1..7].iter().any(|n| *n > 1.0) {
                        return None;
                    }
                    s.numbers().into_iter().zip(&v).for_each(|(a, b)| *a = *b);
                    if pool_count == 26 {
                        let each = s.bug_eggs[0] / 3.0;
                        s.bug_eggs = [each, each, each, 0.0, 0.0];
                    }
                    pools = true;
                }
                "strain" if v.len() == 5 && (0.0..9.0).contains(&v[0]) => {
                    let g = Genes::read(&v[1..])?;
                    let i = v[0] as usize;
                    if i < 3 { s.plant_genes[i] = g } else { s.egg_genes[i - 3] = g }
                }
                // Before format 4 there were no traits, so everyone is wild.
                "krill" if matches!(v.len(), 6 | 10 | 12) && v[0] > 0.0 && v[1] > 0.0 && s.krill.len() < MAX_KRILL + 8 => {
                    let mut own = Rng::new(s.krill.len() as u64 + 1);
                    let g = if v.len() > 6 { Genes::read(&v[6..10])? } else { Genes::default().varied(1.0, &mut own) };
                    let mut k = Krill::new(v[0], v[2], g, &mut own);
                    (k.peak, k.lifespan, k.health, k.rest, k.temper) = (v[1], v[3], v[4], v[5], temper(&v));
                    s.krill.push(k);
                }
                "bug" if matches!(v.len(), 6 | 10 | 12 | 14) && v[1] > 0.0 && s.bugs.len() < 5 * MAX_BUGS + 20 && (0.0..=4.0).contains(&v[0]) => {
                    let kind = BugKind::ALL[v[0] as usize];
                    let n = if kind == BugKind::Ant { split } else { 1 };
                    for i in 0..n {
                        let mut own = Rng::new(s.bugs.len() as u64 + 900);
                        let g = if v.len() > 6 { Genes::read(&v[6..10])? } else { Genes::default().varied(1.0, &mut own) };
                        let mut b = Bug::new(kind, v[1] / n as f64, g, &mut own);
                        // Lifespans tell animals apart, so no two may be the same.
                        (b.age, b.lifespan, b.health, b.rest, b.temper) = (v[2], v[3] * (1.0 + 0.031 * i as f64), v[4], v[5], temper(&v));
                        if let Some(c) = v.get(12..14) {
                            b.chase = Chase { quarry: c[0], left: c[1], far: false };
                        }
                        s.bugs.push(b);
                    }
                }
                "past" if matches!(v.len(), 3 | 5 | 6) => {
                    let bugs = v.get(3..5).map(|b| [b[0] as f32, b[1] as f32, v.get(5).map_or(0.0, |w| *w as f32)]);
                    s.history.push(Sample { krill: v[0] as f32, algae: v[1] as f32, plants: v[2] as f32, bugs });
                }
                "end" => {
                    if pool_count == 25 {
                        // An older tank: let eggs turn up in its leaf litter.
                        let a = (s.litter * 0.5).min(0.8);
                        s.litter -= a;
                        s.bug_eggs = [a / 3.0, a / 3.0, a / 3.0, 0.0, 0.0];
                    }
                    if pool_count < 30 {
                        // And let a few hunters' eggs drift in, where there is
                        // enough dead matter to make them from.
                        for (egg, rot) in [(3, 0.26), (4, 0.48)] {
                            let from = if egg == 3 { &mut s.litter } else { &mut s.detritus };
                            let a = (*from * 0.5).min(rot);
                            *from -= a;
                            s.bug_eggs[egg] = a;
                        }
                    }
                    s.light_now = s.ctl.light * s.lamp();
                    return pools.then_some(s);
                }
                _ => return None,
            }
        }
        None // the end is missing, so the save was cut short
    }

    // ---- hands-on actions: all of them keep the seal intact ----

    /// Scoop algae off the water and bury it. It rots on land, not in the pond.
    pub fn skim(&mut self) -> bool {
        if self.algae < 2.0 {
            return false;
        }
        let a = self.algae * 0.35;
        self.algae -= a;
        self.litter += a;
        true
    }
    /// Cut plants back; the clippings become litter and free up nutrients.
    pub fn prune(&mut self) -> bool {
        if self.plants() < 6.0 {
            return false;
        }
        for p in [&mut self.weed, &mut self.moss, &mut self.fern] {
            let a = *p * 0.25;
            *p -= a;
            self.litter += a;
        }
        true
    }
    /// How many eggs of a kind are ready to be woken.
    pub fn eggs(&self, kind: Kind) -> usize {
        match BugKind::from(kind) {
            Some(b) => (self.bug_eggs[b as usize] / b.egg() + 1e-6) as usize,
            None => (self.cysts / KRILL_EGG + 1e-6) as usize,
        }
    }
    /// Wake dormant eggs: krill in the sand, the rest in the leaf litter.
    pub fn hatch(&mut self, kind: Kind) -> usize {
        let mut n = 0;
        if let Some(b) = BugKind::from(kind) {
            while n < 4 && self.eggs(kind) > 0 && self.bugs.iter().filter(|o| o.kind == b).count() < b.most() {
                let young = self.emerge(b);
                self.bugs.push(young);
                n += 1;
            }
            return n;
        }
        while n < 8 && self.eggs(kind) > 0 && self.krill.len() < MAX_KRILL {
            self.cysts -= KRILL_EGG;
            let g = self.egg_genes[0].varied(1.3, &mut self.rng);
            let k = Krill::new(KRILL_EGG, 0.0, g, &mut self.rng);
            self.krill.push(k);
            n += 1;
        }
        n
    }
    /// Hand a treat to one animal. Treats are pressed from the tank's own dead
    /// matter, so the seal holds. Says whether it liked it, if it is there.
    pub fn feed(&mut self, id: f64, treat: Treat) -> Option<bool> {
        const CRUMB: f64 = 0.015;
        if !self.krill.iter().any(|k| k.lifespan == id) && !self.bugs.iter().any(|b| b.lifespan == id) {
            return None;
        }
        let bite = if self.give_up(CRUMB) { CRUMB } else { 0.0 };
        let nature = Nature::of(id);
        if let Some(k) = self.krill.iter_mut().find(|k| k.lifespan == id) {
            k.mass += bite;
            k.peak = k.peak.max(k.mass);
            return Some(k.temper.taste(nature, treat));
        }
        let b = self.bugs.iter_mut().find(|b| b.lifespan == id)?;
        b.mass += bite;
        Some(b.temper.taste(nature, treat))
    }
    /// The average mood of every animal, from 0 to 1.
    pub fn spirits(&self) -> f64 {
        let n = self.krill.len() + self.bugs.len();
        (self.krill.iter().map(|k| k.temper.mood).sum::<f64>() + self.bugs.iter().map(|b| b.temper.mood).sum::<f64>()) / n.max(1) as f64
    }

    /// Let wild animals in, if there is room for them all. The same weight of
    /// other matter goes out, so the seal's totals hold. Wild stock is varied,
    /// which gives evolution something to work on.
    pub fn stock(&mut self, kind: Kind, n: usize) -> bool {
        let bug = BugKind::from(kind);
        let full = match bug {
            Some(k) => self.bugs.iter().filter(|b| b.kind == k).count() + n > k.most(),
            None => self.krill.len() + n > MAX_KRILL,
        };
        let each = bug.map_or(0.3, |k| 0.22 * k.scale());
        if full || !self.give_up(each * n as f64) {
            return false;
        }
        for _ in 0..n {
            let g = Genes::default().varied(1.5, &mut self.rng);
            match bug {
                Some(k) => {
                    let mut b = Bug::new(k, each, g, &mut self.rng);
                    b.age = self.rng.range(1.0, 4.0) as f64;
                    self.bugs.push(b);
                }
                None => {
                    let age = self.rng.range(3.0, 9.0) as f64;
                    self.krill.push(Krill::new(each, age, g, &mut self.rng));
                }
            }
        }
        true
    }
    /// Take matter out, dead things first. In a tank long gone to dust it has
    /// to come from the air, whose carbon leaves its oxygen behind.
    fn give_up(&mut self, want: f64) -> bool {
        let mut left = want;
        let air = (self.co2 - 1.0).min((self.nutrients - 0.2) / NUTRIENT_RATIO).max(0.0);
        let pools = [(&mut self.litter, 0.3), (&mut self.detritus, 0.3), (&mut self.algae, 2.0), (&mut self.weed, 3.0), (&mut self.moss, 3.0), (&mut self.fern, 3.0)];
        if pools.iter().map(|(p, keep)| (**p - keep).max(0.0)).sum::<f64>() + air < want {
            return false;
        }
        for (p, keep) in pools {
            let a = left.min((*p - keep).max(0.0));
            *p -= a;
            left -= a;
        }
        self.co2 -= left;
        self.o2_air += left;
        self.nutrients -= left * NUTRIENT_RATIO;
        true
    }

    // ---- readings ----

    pub fn plants(&self) -> f64 {
        self.weed + self.moss + self.fern
    }
    pub fn moisture(&self) -> f64 {
        self.soil / SOIL_CAP
    }
    /// Pond oxygen, 1.0 = full.
    pub fn oxygen(&self) -> f64 {
        self.o2_water / O2_WATER_REF
    }
    #[cfg(test)]
    fn organic(&self) -> f64 {
        self.algae + self.plants() + self.detritus + self.litter + self.cysts + self.bug_eggs.iter().sum::<f64>()
            + self.bugs.iter().map(|b| b.mass).sum::<f64>()
            + self.krill.iter().map(|k| k.mass).sum::<f64>()
    }
    /// The four conserved totals: carbon, oxygen, nutrients, water.
    #[cfg(test)]
    pub fn totals(&self) -> [f64; 4] {
        [
            self.co2 + self.organic(),
            self.co2 + self.o2_air + self.o2_water,
            self.nutrients + self.stone + NUTRIENT_RATIO * self.organic(),
            self.pond + self.soil + self.vapour,
        ]
    }

    pub fn balance(&self) -> f64 {
        let parts = [
            ramp(self.oxygen(), 0.2, 0.65),
            ramp(self.krill.len() as f64, 0.0, 14.0),
            1.0 - ramp(self.algae, 22.0, 50.0),
            ramp(self.plants(), 4.0, 24.0),
            1.0 - ramp((self.temp - self.comfort()).abs(), 5.0, 11.0),
            ramp(self.moisture(), 0.2, 0.45) * (1.0 - ramp(self.moisture(), 0.85, 1.0)),
        ];
        let mean = parts.iter().sum::<f64>() / parts.len() as f64;
        let worst = parts.iter().cloned().fold(1.0, f64::min);
        0.5 * mean + 0.5 * worst
    }
    pub fn silent(&self) -> bool {
        self.krill.is_empty() && self.cysts < 0.06
    }
    pub fn mood(&self) -> Mood {
        if self.silent() {
            return Mood::Silent;
        }
        if self.krill.is_empty() {
            return Mood::Failing;
        }
        match self.balance() {
            b if b > 0.8 => Mood::Thriving,
            b if b > 0.55 => Mood::Stable,
            b if b > 0.3 => Mood::Strained,
            _ => Mood::Failing,
        }
    }

    /// Pearls earned each day, for keeping the tank well and its animals happy.
    pub fn earnings(&self) -> f64 {
        let tips = 4.0 * ramp(self.spirits(), 0.5, 0.85);
        tips + match self.mood() {
            Mood::Thriving => 8.0,
            Mood::Stable => 4.0,
            Mood::Strained => 2.0,
            _ => return 0.0,
        }
    }

    /// What is going wrong and what to do about it, worst first.
    pub fn advice(&self) -> Vec<&'static str> {
        let mut a = vec![];
        let t = self.temp;
        if self.krill.is_empty() && self.cysts >= 0.06 {
            a.push("No krill left. Fix the water, then hatch eggs or buy krill.");
        }
        if self.oxygen() < 0.4 {
            a.push("Krill are gasping. Turn up the pump.");
        }
        let off = t - self.comfort();
        if off > 6.0 {
            a.push("Too hot for krill. Lower the heater.");
        } else if off < -8.0 {
            a.push("Too cold. Raise the heater.");
        }
        if self.algae > 30.0 {
            a.push("Algae bloom. Skim it, then dim the light.");
        } else if self.algae < 0.8 && !self.krill.is_empty() {
            a.push("Little algae to eat. More light or minerals.");
        } else if self.krill.iter().filter(|k| k.mass < k.peak * 0.6).count() * 3 > self.krill.len() {
            a.push("Many krill are hungry. More light or minerals.");
        }
        if self.moisture() < 0.3 {
            a.push("Soil is drying out. Add mist.");
        } else if self.moisture() > 0.85 {
            a.push("Soil is waterlogged. Ease off the mist.");
        }
        if self.ctl.light > 0.8 && !self.gear[2] {
            a.push("Strong light is scorching the plants.");
        }
        if self.nutrients < 0.5 {
            a.push("Nutrients are low. Add minerals or prune.");
        }
        if self.plants() < 12.0 {
            a.push("Plants are thinning. Check light and mist.");
        }
        a
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &mut Sim, days: usize, mut each_day: impl FnMut(&mut Sim)) {
        for _ in 0..days {
            each_day(s);
            s.advance(1.0);
        }
    }
    /// A simple keeper: follows the advice once a day.
    fn tend(s: &mut Sim) {
        s.ctl.heat = 10.0 / 24.0;
        if s.algae > 28.0 {
            s.skim();
        }
        if s.krill.len() < 4 && s.oxygen() > 0.6 {
            s.hatch(Kind::Krill);
        }
    }

    #[test]
    fn nothing_enters_or_leaves() {
        for harsh in [false, true] {
            let mut s = Sim::new(3);
            if harsh {
                s.ctl = Controls { light: 1.0, day_len: 1.0, heat: 1.0, pump: 0.0, mist: 1.0, minerals: 1.0 };
            }
            let before = s.totals();
            run(&mut s, 120, |s| {
                s.skim();
                s.hatch(Kind::Krill);
                if s.day as i32 % 9 == 0 {
                    s.prune();
                }
            });
            for (a, b) in before.iter().zip(s.totals()) {
                assert!((a - b).abs() < 1e-6, "{before:?} {:?}", s.totals());
            }
            for p in [s.co2, s.o2_air, s.o2_water, s.nutrients, s.stone, s.algae, s.weed, s.moss, s.fern, s.detritus, s.litter, s.pond, s.soil, s.vapour] {
                assert!(p >= 0.0 && p.is_finite(), "negative pool");
            }
        }
    }

    #[test]
    fn untouched_tank_is_forgiving_at_first() {
        for seed in 1..8 {
            let mut s = Sim::new(seed);
            run(&mut s, 20, |_| ());
            assert!(s.krill.len() >= 8, "seed {seed}: {} krill", s.krill.len());
        }
    }

    #[test]
    fn a_tended_tank_lasts() {
        for seed in 1..8 {
            let mut s = Sim::new(seed);
            run(&mut s, 300, tend);
            assert!(!s.silent() && s.krill.len() >= 5, "seed {seed}: {} krill", s.krill.len());
            assert!(s.weed > 2.0 && s.moss > 2.0 && s.fern > 2.0, "{} {} {}", s.weed, s.moss, s.fern);
        }
    }

    #[test]
    fn abuse_collapses_it() {
        type Tweak = fn(&mut Controls);
        let cases: [(&str, Tweak); 3] = [
            ("dark", |c| c.light = 0.0),
            ("boiled", |c| c.heat = 1.0),
            ("bloom, no pump", |c| {
                c.light = 1.0;
                c.day_len = 0.6;
                c.minerals = 1.0;
                c.pump = 0.0;
                c.heat = 0.75;
            }),
        ];
        for (name, tweak) in cases {
            let mut s = Sim::new(5);
            tweak(&mut s.ctl);
            let mut low = usize::MAX;
            run(&mut s, 60, |s| low = low.min(s.krill.len()));
            assert!(low <= 2, "{name}: never dropped below {low}");
        }
    }

    #[test]
    fn eggs_allow_a_comeback() {
        let mut s = Sim::new(5);
        s.ctl.heat = 1.0;
        run(&mut s, 25, |_| ());
        assert!(s.krill.is_empty() && !s.silent());
        s.ctl = Controls::default();
        run(&mut s, 5, tend);
        s.hatch(Kind::Krill);
        run(&mut s, 60, tend);
        assert!(s.krill.len() >= 5, "{}", s.krill.len());
    }

    #[test]
    fn a_saved_tank_carries_on_identically() {
        let mut a = Sim::new(6);
        a.ctl.pump = 0.21;
        run(&mut a, 40, tend);
        a.advance(0.37);
        let text = a.to_text();
        let mut b = Sim::from_text(&text).unwrap();
        assert_eq!(b.to_text(), text);
        run(&mut a, 60, tend);
        run(&mut b, 60, tend);
        assert_eq!(a.to_text(), b.to_text());
    }

    #[test]
    fn damaged_saves_are_refused() {
        let mut s = Sim::new(6);
        run(&mut s, 5, |_| ());
        let text = s.to_text();
        for n in 0..text.len() - 1 {
            assert!(Sim::from_text(&text[..n]).is_none(), "accepted {n} bytes");
        }
        for bad in ["", "hello", &text.replace("pools ", "pools NaN "), &text.replace("pools ", "pools -"), &text.replace("krillarium 7", "krillarium 9")] {
            assert!(Sim::from_text(bad).is_none());
        }
    }

    #[test]
    fn tanks_saved_before_insects_still_open() {
        let mut s = Sim::new(6);
        run(&mut s, 9, |_| ());
        // Rewrite the save as the first version would have written it.
        s.litter += s.bug_eggs.iter().sum::<f64>() + s.bugs.iter().map(|b| b.mass).sum::<f64>();
        s.bug_eggs = [0.0; 5];
        s.bugs.clear();
        let old = s.to_text().replace("krillarium 7", "krillarium 1");
        let old: Vec<_> = old.lines().filter(|l| !l.starts_with("strain")).map(|l| if l.starts_with("krill ") { l.rsplitn(7, ' ').last().unwrap() } else if l.starts_with("pools") { l.rsplitn(6, ' ').last().unwrap() } else if l.starts_with("past") { l.rsplitn(4, ' ').last().unwrap() } else { l }).collect();
        let mut back = Sim::from_text(&old.join("\n")).unwrap();
        assert_eq!(back.krill.len(), s.krill.len());
        assert!(back.history.len() == s.history.len() && back.history.iter().all(|h| h.bugs.is_none()));
        for (a, b) in s.totals().iter().zip(back.totals()) {
            assert!((a - b).abs() < 1e-9);
        }
        run(&mut back, 8, tend);
        assert!(!back.bugs.is_empty());
    }

    #[test]
    fn tanks_saved_before_moods_still_open() {
        let mut s = Sim::new(6);
        run(&mut s, 9, |_| ());
        // One clutch for all insects, and nobody had a mood.
        s.bug_eggs = [0.6, 0.0, 0.0, 0.0, 0.0];
        s.litter += s.bugs.iter().filter(|b| b.kind.hunts()).map(|b| b.mass).sum::<f64>();
        s.bugs.retain(|b| !b.kind.hunts());
        let old = s.to_text().replace("krillarium 7", "krillarium 4");
        let cut = |l: &'static str, n| l.rsplitn(n, ' ').last().unwrap();
        let old: Vec<_> = old.leak().lines().map(|l| if l.starts_with("krill ") || l.starts_with("bug ") { cut(l, 3) } else if l.starts_with("pools") { cut(l, 5) } else { l }).collect();
        let back = Sim::from_text(&old.join("\n")).unwrap();
        let ants = s.bugs.iter().filter(|b| b.kind == BugKind::Ant).count();
        assert!(back.krill.len() == s.krill.len() && back.bugs.len() == s.bugs.len() + 2 * ants && back.bug_eggs[2] > 0.19);
        for (a, b) in s.totals().iter().zip(back.totals()) {
            assert!((a - b).abs() < 1e-9);
        }
    }

    #[test]
    fn every_animal_can_be_hatched_and_treated() {
        let mut s = Sim::new(4);
        run(&mut s, 12, tend);
        let before = s.totals();
        for k in [Kind::Krill, Kind::Beetle, Kind::Firefly, Kind::Ant, Kind::Spider, Kind::Perch] {
            let (eggs, n) = (s.eggs(k), s.krill.len() + s.bugs.len());
            assert!(eggs > 0, "{k:?}");
            let born = s.hatch(k);
            assert!(born > 0 && s.eggs(k) == eggs - born && s.krill.len() + s.bugs.len() == n + born, "{k:?}");
        }
        let was = s.spirits();
        let ids: Vec<f64> = s.krill.iter().map(|k| k.lifespan).chain(s.bugs.iter().map(|b| b.lifespan)).collect();
        for id in ids {
            assert!(s.feed(id, Treat::Honey) == Some(true));
        }
        assert!(s.spirits() > was + 0.2 && s.feed(-1.0, Treat::Honey).is_none());
        for (a, b) in before.iter().zip(s.totals()) {
            assert!((a - b).abs() < 1e-9);
        }
        let text = s.to_text();
        assert_eq!(Sim::from_text(&text).unwrap().to_text(), text);
        let happy = s.earnings();
        run(&mut s, 6, tend);
        assert!(s.spirits() < was + 0.15 && s.earnings() < happy);
    }

    #[test]
    fn life_adapts_to_its_tank() {
        // Hold the pond at one temperature for two years, or starve it of air or light.
        let hold = |seed, warm: f64, set: fn(&mut Sim)| {
            let mut s = Sim::new(seed);
            run(&mut s, 112, |s| {
                s.ctl.heat = ((21.0 + warm * (s.day / 30.0).min(1.0) - 1.0 - 10.0) / 24.0).clamp(0.0, 1.0);
                set(s);
                if s.algae > 28.0 {
                    s.skim();
                }
                if s.krill.len() < 4 {
                    s.hatch(Kind::Krill);
                }
            });
            s
        };
        let all = |s: &Sim| Kind::ALL.map(|k| s.strain(k).unwrap_or_default());
        let mean = |tanks: &[Sim], i: usize, get: fn(&Genes) -> f64| tanks.iter().map(|s| get(&all(s)[i])).sum::<f64>() / tanks.len() as f64;
        let group = |warm, set| (1..6).map(|seed| hold(seed, warm, set)).collect::<Vec<_>>();
        let (mild, hot, cold) = (group(0.0, |_| ()), group(6.0, |_| ()), group(-3.0, |_| ()));
        for g in [&mild, &hot, &cold] {
            for s in g {
                println!("ADAPT {:.1}C krill {} bugs {} | {}", s.temp, s.krill.len(), s.bugs.len(), all(s).map(|g| format!("{:+.1} {:.2} {:.2} g{:.0}", g.warm, g.tough, g.lean, g.age)).join(" | "));
            }
        }
        for i in 0..9 {
            let w = |t: &[Sim]| mean(t, i, |g| g.warm);
            println!("{:?}: {:.1} {:.1} {:.1}", Kind::ALL[i], w(&cold), w(&mild), w(&hot));
        }
        // Few insects can live in a hot tank, as litter rots before they find it.
        for i in [0, 6, 7, 8] {
            let w = |t: &[Sim]| mean(t, i, |g| g.warm);
            assert!(w(&hot) > w(&mild) + 1.5, "{:?}", Kind::ALL[i]);
        }
        for i in [1, 6, 7, 8] {
            let w = |t: &[Sim]| mean(t, i, |g| g.warm);
            assert!(w(&cold) < w(&mild) - 0.5, "{:?}", Kind::ALL[i]);
        }
        let dim = group(0.0, |s| (s.ctl.light, s.ctl.mist) = (0.35, 0.2));
        println!("dim: moss {:.2} {:.2}, mild {:.2} {:.2}", mean(&dim, 7, |g| g.tough), mean(&dim, 7, |g| g.lean), mean(&mild, 7, |g| g.tough), mean(&mild, 7, |g| g.lean));
        assert!(mean(&dim, 7, |g| g.tough) > mean(&mild, 7, |g| g.tough));
        assert!(mean(&dim, 7, |g| g.lean) > mean(&mild, 7, |g| g.lean));
        let stale = group(0.0, |s| (s.ctl.pump, s.ctl.day_len) = (0.02, 0.45));
        println!("gills: {:.2}, mild {:.2}", mean(&stale, 0, |g| g.tough), mean(&mild, 0, |g| g.tough));
        for s in &stale {
            println!("stale: {} krill, oxygen {:.2}, {:?}", s.krill.len(), s.oxygen(), s.strain(Kind::Krill));
        }
        // Gills pay off only where the water is thin, and thrift where food is short.
        let mut s = Sim::new(2);
        let (gills, thrift) = (Genes { tough: 1.0, ..Default::default() }, Genes { lean: 1.0, ..Default::default() });
        let better = |s: &Sim, g: &Genes| s.krill_fitness(g) > s.krill_fitness(&Genes::default());
        assert!(!better(&s, &gills) && !better(&s, &thrift));
        s.algae = 2.0;
        assert!(better(&s, &thrift));
        s.o2_water = 2.5;
        assert!(better(&s, &gills));
        // Adapted krill outlast wild ones in the heat.
        let trial = |genes: Genes| {
            let mut s = Sim::new(9);
            s.krill.iter_mut().for_each(|k| k.genes = genes);
            (0..12).for_each(|_| {
                s.ctl.heat = 0.74;
                s.advance(0.5);
            });
            s.krill.len()
        };
        let (wild, bred) = (trial(Genes::default()), trial(Genes { warm: 6.0, ..Default::default() }));
        assert!(bred > wild + 5, "{bred} {wild}");
    }

    #[test]
    fn bought_animals_keep_the_seal() {
        // Into a healthy tank, a ruined one, and one that has rotted away.
        for days in [0.0, 60.0, 900.0] {
            let mut s = Sim::new(4);
            if days > 0.0 {
                (s.ctl.heat, s.ctl.light) = (1.0, 0.0);
                s.advance(days);
                s.cysts = 0.0;
                assert!(s.silent());
            }
            let before = s.totals();
            let had = (s.krill.len(), s.bugs.len());
            assert!(s.stock(Kind::Krill, 5) && s.stock(Kind::Beetle, 3) && s.stock(Kind::Firefly, 3) && s.stock(Kind::Ant, 3) && s.stock(Kind::Spider, 1) && s.stock(Kind::Perch, 1), "{days}");
            assert_eq!((s.krill.len(), s.bugs.len()), (had.0 + 5, had.1 + 11));
            assert!(!s.silent());
            for (a, b) in before.iter().zip(s.totals()) {
                assert!((a - b).abs() < 1e-9, "{before:?} {:?}", s.totals());
            }
            assert!(s.co2 >= 0.0 && s.nutrients >= 0.0 && s.litter >= 0.0);
            if days > 0.0 {
                s.ctl = Controls::default();
                run(&mut s, 110, |s| {
                    tend(s);
                    if s.krill.len() < 5 {
                        s.stock(Kind::Krill, 5);
                    }
                });
                assert!(s.krill.len() >= 5 && s.plants() > 8.0, "{days}: {} krill, {:.1} plants", s.krill.len(), s.plants());
            }
            while s.stock(Kind::Krill, 5) {}
            while s.stock(Kind::Beetle, 3) {}
            assert!(s.krill.len() <= MAX_KRILL && s.bugs.len() <= 2 * MAX_BUGS + MAX_ANTS + MAX_SPIDERS + MAX_PERCH);
            let text = s.to_text();
            assert_eq!(Sim::from_text(&text).unwrap().to_text(), text);
        }
    }

    #[test]
    fn seasons_stay_outside() {
        // The same tank in spring and in autumn goes exactly the same way.
        let mut a = Sim::new(5);
        let mut b = Sim::new(5);
        b.day += 24.0;
        b.next_sample += 24.0;
        for _ in 0..60 {
            a.advance(0.5);
            b.advance(0.5);
            assert!(a.calendar().0 != b.calendar().0);
            assert!((a.temp - b.temp).abs() < 1e-6 && (a.fern - b.fern).abs() < 1e-6 && a.krill.len() == b.krill.len() && a.bugs.len() == b.bugs.len());
        }
    }

    #[test]
    fn insects_live_all_year() {
        for seed in 1..6 {
            let mut s = Sim::new(seed);
            let mut seen = [0; 3];
            let mut fewest = 99;
            run(&mut s, 200, |s| {
                tend(s);
                if s.day > 20.0 {
                    fewest = fewest.min(s.bugs.len());
                    for k in [BugKind::Beetle, BugKind::Firefly, BugKind::Ant] {
                        seen[k as usize] += s.bugs.iter().any(|b| b.kind == k) as usize;
                    }
                }
            });
            println!("YEAR {seed}: days seen {seen:?}, fewest {fewest}, end {} krill, {:.1} weed {:.1} moss {:.1} fern, {:.1} litter", s.krill.len(), s.weed, s.moss, s.fern, s.litter);
            assert!(fewest >= 4 && seen.iter().all(|n| *n > 120), "{seed}: {seen:?} {fewest}");
        }
    }

    #[test]
    fn hunters_and_hunted_live_side_by_side() {
        for seed in 1..9 {
            let (mut with, mut calm) = (Sim::new(seed), Sim::new(seed));
            let mut seen = [0; 2];
            let (mut krill, mut fewer, mut caught) = (0, 0, [0; 2]);
            run(&mut with, 240, |s| {
                tend(s);
                for (i, k) in [BugKind::Spider, BugKind::Perch].into_iter().enumerate() {
                    seen[i] += s.bugs.iter().any(|b| b.kind == k) as usize;
                    caught[i] += s.catches.iter().filter(|c| c.by == k).count();
                }
                s.catches.clear();
                krill += s.krill.len();
            });
            run(&mut calm, 240, |s| {
                tend(s);
                // The same tank with its hunters turned to dust.
                let gone: f64 = s.bugs.iter().filter(|b| b.kind.hunts()).map(|b| b.mass).sum();
                s.bugs.retain(|b| !b.kind.hunts());
                s.litter += gone + std::mem::take(&mut s.bug_eggs[3]) + std::mem::take(&mut s.bug_eggs[4]);
                fewer += s.krill.len();
            });
            let n = |s: &Sim, k| s.bugs.iter().filter(|b| b.kind == k).count();
            println!("HUNT {seed}: days seen {seen:?}, caught {caught:?}, krill {:.0} (without {:.0}), end {} spiders {} perch {} beetles {} ants", krill as f32 / 240.0, fewer as f32 / 240.0, n(&with, BugKind::Spider), n(&with, BugKind::Perch), n(&with, BugKind::Beetle), n(&with, BugKind::Ant));
            assert!(caught.iter().all(|c| *c > 20) && seen.iter().all(|d| *d > 150), "{seed}: {caught:?} {seen:?}");
            assert!(krill * 2 > fewer, "{seed}: hunted out");
        }
        // Nobody hunts once game is scarce.
        let mut s = Sim::new(3);
        s.krill.truncate(8);
        s.bugs.retain(|b| b.kind.hunts());
        s.bug_eggs = [0.0; 5];
        s.advance(3.0);
        assert!(s.catches.is_empty());
    }

    #[test]
    fn ants_turn_litter_into_nutrients() {
        let grown = |ants: bool| {
            let mut s = Sim::new(8);
            let (mut got, mut litter) = (0.0, 0.0);
            for _ in 0..40 {
                if !ants {
                    let lost: f64 = s.bugs.iter().filter(|b| b.kind == BugKind::Ant).map(|b| b.mass).sum();
                    s.bugs.retain(|b| b.kind != BugKind::Ant);
                    s.litter += lost;
                }
                s.advance(0.5);
                got += s.growth(Plant::Moss).gain / s.light_now.max(0.2);
                litter += s.litter;
                assert!((s.ant_yield() > 0.01) == ants);
            }
            (got, litter)
        };
        let (with, without) = (grown(true), grown(false));
        println!("moss growth {:.2} with ants, {:.2} without; litter {:.0}, {:.0}", with.0, without.0, with.1, without.1);
        assert!(with.0 > without.0 * 1.02 && with.1 < without.1 * 0.9, "{with:?} {without:?}");
        // Worms from an older save become ants, and nothing is lost.
        let mut old = Sim::new(4);
        let text = old.to_text().replace("krillarium 7", "krillarium 5");
        let text = text.lines().filter(|l| !l.starts_with("bug 3") && !l.starts_with("bug 4")).map(|l| if l.starts_with("pools") { l.rsplitn(3, ' ').last().unwrap() } else { l }).collect::<Vec<_>>().join("\n");
        old.bugs.retain(|b| !b.kind.hunts());
        let new = Sim::from_text(&text).unwrap();
        let ants = |s: &Sim| s.bugs.iter().filter(|b| b.kind == BugKind::Ant).count();
        assert_eq!(ants(&new), 3 * ants(&old));
        assert!((new.bugs.iter().map(|b| b.mass).sum::<f64>() - old.bugs.iter().map(|b| b.mass).sum::<f64>()).abs() < 1e-9);
        let s = Sim::new(8);
        assert!(s.bug_harm(BugKind::Ant, &Genes::default())[3] == 0.0);
        let dry = Sim { soil: 5.0, ..s };
        assert!(dry.bug_harm(BugKind::Ant, &Genes::default())[3] > 0.2 && dry.bug_harm(BugKind::Beetle, &Genes::default())[3] == 0.0);
    }

    #[test]
    fn everyone_sleeps_and_wakes_each_day() {
        let mut s = Sim::new(1);
        for lamp in [0.0, 0.5, 1.0] {
            s.ctl.day_len = lamp;
            for (nocturnal, id) in [(false, 31.7), (true, 18.2), (false, 55.03), (true, 29.9)] {
                let asleep = (0..240).filter(|i| {
                    s.day = 3.0 + *i as f64 / 240.0;
                    s.bedtime(nocturnal, id)
                });
                let hours = asleep.count() as f64 / 10.0;
                assert!((2.5..21.0).contains(&hours), "{lamp} {nocturnal}: {hours}");
            }
        }
        s.ctl = Controls::default();
        s.day = 3.5;
        assert!(!s.bedtime(false, 31.7) && s.bedtime(true, 31.7));
        s.day = 4.0;
        assert!(s.bedtime(false, 31.7) && !s.bedtime(true, 31.7));
    }

    #[test]
    fn upgrades_help_and_keep_the_seal() {
        let mut plain = Sim::new(3);
        plain.ctl.pump = 0.1;
        let mut geared = Sim::new(3);
        geared.ctl.pump = 0.1;
        geared.gear = [true; 4];
        let before = geared.totals();
        let (mut a, mut b) = (0.0, 0.0);
        for _ in 0..60 {
            plain.advance(0.5);
            geared.advance(0.5);
            a += plain.oxygen();
            b += geared.oxygen();
        }
        for (x, y) in before.iter().zip(geared.totals()) {
            assert!((x - y).abs() < 1e-6);
        }
        // Over weeks the rest of the tank evens it out, so look at thin water.
        for s in [&mut plain, &mut geared] {
            s.o2_air += s.o2_water - 2.0;
            s.o2_water = 2.0;
            s.advance(0.2);
        }
        assert!(geared.oxygen() > plain.oxygen() * 1.1 && b > a * 0.95, "{} {} {b} {a}", geared.oxygen(), plain.oxygen());
        // The thermostat evens out day and night.
        let swing = |s: &mut Sim| {
            let t: Vec<f64> = (0..48).map(|_| {
                s.advance(1.0 / 48.0);
                s.temp
            }).collect();
            t.iter().cloned().fold(0.0, f64::max) - t.iter().cloned().fold(99.0, f64::min)
        };
        assert!(swing(&mut geared) < 0.2 && swing(&mut plain) > 1.0);
        geared.light_now = 1.0;
        plain.light_now = 1.0;
        assert!(geared.growth(Plant::Moss).stress < plain.growth(Plant::Moss).stress);
    }

    #[test]
    fn seasons_turn() {
        let mut s = Sim::new(1);
        for (day, name) in [(0.5, "Spring"), (13.0, "Summer"), (30.0, "Autumn"), (47.9, "Winter"), (48.1, "Spring")] {
            s.day = day;
            assert_eq!(s.calendar().0, name);
            assert!((s.seasons().iter().sum::<f64>() - 1.0).abs() < 1e-9);
        }
    }

    #[test]
    fn plants_grow_back_after_dying_out() {
        let mut s = Sim::new(4);
        s.ctl.light = 0.0;
        run(&mut s, 80, |_| ());
        assert!(s.plants() < 6.0, "{}", s.plants());
        s.ctl = Controls::default();
        run(&mut s, 150, tend);
        assert!(s.plants() > 20.0, "{}", s.plants());
    }

    /// `cargo test trace -- --ignored --nocapture` prints a run for tuning.
    #[test]
    #[ignore]
    fn trace() {
        for tended in [false, true] {
            let mut s = Sim::new(2);
            println!("day krill algae weed moss fern detr litt o2 o2min co2 nutr stone temp wet pond beetles fireflies eggs");
            for d in 0..300 {
                if tended {
                    tend(&mut s);
                }
                let mut o = 9.0f64;
                for _ in 0..24 {
                    s.advance(1.0 / 24.0);
                    o = o.min(s.oxygen());
                }
                if d % 12 == 0 {
                    let hungry = s.krill.iter().filter(|k| k.mass / k.peak < 0.6).count();
                    print!("hungry {hungry:3} | ");
                    println!(
                        "{d:3} {:3} {:5.1} {:5.1} {:5.1} {:5.1} {:5.1} {:5.1} {:.2} {:.2} {:5.1} {:5.2} {:5.1} {:4.1} {:.2} {:5.1} {:3} {:3} {:.2} {:?}",
                        s.krill.len(), s.algae, s.weed, s.moss, s.fern, s.detritus, s.litter, s.oxygen(), o, s.co2, s.nutrients, s.stone, s.temp, s.moisture(), s.pond,
                        s.bugs.iter().filter(|b| b.kind == BugKind::Beetle).count(), s.bugs.iter().filter(|b| b.kind == BugKind::Firefly).count(), s.bug_eggs.iter().sum::<f64>(), s.mood()
                    );
                }
            }
        }
    }
}
