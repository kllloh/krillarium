//! The ecosystem. No drawing in here, so it can be tested on its own.
//!
//! The tank is sealed. Four things only ever move between pools:
//!   carbon    co2 + everything alive or rotting
//!   oxygen    o2 (air) + o2 (water) + co2
//!   nutrients dissolved + locked in stone + NUTRIENT_RATIO * organic matter
//!   water     pond + soil + vapour
//! Time is measured in days.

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
/// Beetles and fireflies are each capped at this many.
const MAX_BUGS: usize = 26;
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
    // Movement belongs to the scene; it has no effect on the biology.
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub phase: f32,
    pub placed: bool,
    /// 0 awake, 1 fast asleep. Below 0 it has been startled.
    pub sleep: f32,
}
impl Krill {
    fn new(mass: f64, age: f64, rng: &mut Rng) -> Self {
        Krill {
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
}

#[derive(Clone)]
pub struct Bug {
    pub kind: BugKind,
    pub mass: f64,
    pub age: f64,
    pub lifespan: f64,
    pub health: f64,
    pub rest: f64,
    // As with krill, movement belongs to the scene.
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub phase: f32,
    pub placed: bool,
    /// 0 awake, 1 fast asleep. Below 0 it has been startled.
    pub sleep: f32,
}
impl Bug {
    fn new(kind: BugKind, mass: f64, rng: &mut Rng) -> Self {
        Bug {
            kind,
            mass,
            age: 0.0,
            lifespan: rng.range(14.0, 30.0) as f64,
            health: 1.0,
            rest: rng.range(2.0, 5.0) as f64,
            pos: [0.0; 3],
            vel: [0.0; 3],
            phase: rng.f() * 6.28,
            placed: false,
            sleep: 0.0,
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
    /// Beetles and fireflies. Unknown in saves from before they were counted.
    pub bugs: Option<[f32; 2]>,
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
    pub bug_eggs: f64,
    pub pond: f64,
    pub soil: f64,
    pub vapour: f64,
    pub temp: f64,
    pub light_now: f64,
    /// Upgrades owned, in the order of `shop::GEAR`. Saved with the pearls.
    pub gear: [bool; 4],
    /// Where krill died since the scene last looked, for the sinking husks.
    pub deaths: Vec<[f32; 3]>,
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
                Krill::new(m, a, &mut rng)
            })
            .collect();
        let bugs = (0..11)
            .map(|i| Bug::new(if i < 6 { BugKind::Beetle } else { BugKind::Firefly }, 0.2, &mut rng))
            .collect();
        let mut s = Sim {
            day: 0.3,
            ctl: Controls::default(),
            co2: 45.0,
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
            bug_eggs: 0.6,
            pond: 80.0,
            soil: 31.0,
            vapour: 5.0,
            temp: 21.0,
            light_now: 0.0,
            gear: [false; 4],
            deaths: vec![],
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

    /// How strongly each season is felt: spring, summer, autumn, winter.
    /// They fade into one another and always add up to one.
    pub fn seasons(&self) -> [f64; 4] {
        [6.0, 18.0, 30.0, 42.0].map(|peak| ((self.day - peak) * std::f64::consts::TAU / YEAR).cos().max(0.0).powi(2))
    }
    /// The calendar: which season it is, and the day within it from 1.
    pub fn calendar(&self) -> (&'static str, i32) {
        let d = self.day % YEAR;
        (["Spring", "Summer", "Autumn", "Winter"][(d / 12.0) as usize % 4], (d % 12.0) as i32 + 1)
    }
    /// How far the season pushes the room's temperature. A new tank is eased in.
    pub fn drift(&self) -> f64 {
        let swing = if self.gear[1] { 2.5 } else { 5.0 };
        swing * (self.day / 12.0).min(1.0) * ((self.day - 6.0) * std::f64::consts::TAU / YEAR).sin()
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

    /// Moss likes it wet and mild, ferns just damp. Waterweed is slow and steady.
    pub fn growth(&self, p: Plant) -> Growth {
        let (t, lamp, wet) = (self.temp, self.light_now, self.moisture());
        let pace = 2f64.powf((t - 20.0) / 10.0);
        let breath = ramp(self.oxygen(), 0.02, 0.3);
        let food = sat(self.nutrients, 1.6) * sat(self.co2, 9.0);
        // Spring pushes growth on land, winter checks it, autumn drops leaves.
        let [spring, _, autumn, winter] = self.seasons();
        let flush = 1.0 + 0.25 * spring - 0.25 * winter;
        let scorch = if self.gear[2] { 0.0 } else { ramp(lamp, 0.8, 1.0) };
        let (best, half, water, most, base, harm) = match p {
            Plant::Weed => (21.0, 0.22, 1.0, 60.0, 0.035, 0.3 * ramp(t, 29.0, 35.0) + 0.1 * (1.0 - breath)),
            Plant::Moss => {
                let water = ramp(wet, 0.25, 0.55);
                (19.0, 0.2, water, 40.0, 0.035 + 0.01 * autumn, 0.22 * (1.0 - water) + 0.2 * scorch)
            }
            Plant::Fern => {
                let water = ramp(wet, 0.15, 0.4) * (1.0 - ramp(wet, 0.8, 0.98));
                (23.0, 0.28, water, 45.0, 0.03 + 0.04 * autumn, 0.22 * (1.0 - water) + 0.1 * scorch)
            }
        };
        let (mass, seen, rate, burn) = match p {
            // Algae shade the pond.
            Plant::Weed => (self.weed, lamp * (-0.022 * self.algae).exp(), 0.62, 0.07 * pace * breath),
            Plant::Moss => (self.moss, lamp, 0.55 * flush, 0.07 * pace),
            Plant::Fern => (self.fern, lamp, 0.62 * flush, 0.07 * pace),
        };
        let (warm, light) = (warmth(t, best, 9.0), sat(seen, half));
        let gain = rate * warm * light * food * water * (1.0 - mass / most).max(0.0);
        Growth { warm, light, food, water, gain, burn, shed: base + harm, stress: (harm / 0.22).min(1.0) }
    }
    /// What is hurting krill: too little oxygen, and heat or cold.
    pub fn krill_harm(&self) -> (f64, f64) {
        (1.0 - ramp(self.oxygen(), 0.12, 0.4), ramp(self.temp, 27.0, 33.0) + ramp(-self.temp, -12.0, -7.0))
    }
    /// What is hurting insects: cold, heat, flooding and winter itself.
    pub fn bug_harm(&self) -> [f64; 4] {
        [
            0.5 * ramp(-self.temp, -9.0, -4.0),
            0.6 * ramp(self.temp, 31.0, 36.0),
            0.5 * ramp(self.moisture(), 0.92, 1.0),
            0.3 * ramp(self.seasons()[3], 0.45, 0.85), // most adults do not see spring
        ]
    }

    fn step(&mut self, dt: f64) {
        self.day += dt;
        let c = self.ctl;
        self.light_now = c.light * self.lamp();
        let light = self.light_now;
        let target = c.thermostat() + self.drift() + light * 3.0;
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
        self.step_bugs(dt, pace, self.seasons()[3]);

        if self.day >= self.next_sample {
            self.sample();
        }
    }

    fn step_krill(&mut self, dt: f64, pace: f64) {
        let t = self.temp;
        let (gasp, heat) = self.krill_harm();
        let mut babies = vec![];
        let mut all = std::mem::take(&mut self.krill);
        let count = all.len();
        all.retain_mut(|k| {
            k.age += dt;
            k.rest -= dt;
            let appetite = k.mass * warmth(t, 21.0, 10.0) * (1.0 - 0.8 * gasp) * (1.0 - k.mass / 0.75).max(0.0) * dt;
            let graze = (1.1 * appetite * sat(self.algae * self.algae, 36.0)).min(self.algae * 0.5);
            let scraps = (0.35 * appetite * sat(self.detritus, 6.0)).min(self.detritus * 0.5);
            self.algae -= graze;
            self.detritus -= scraps;
            k.mass += 0.6 * (graze + scraps);
            self.detritus += 0.4 * (graze + scraps);
            k.mass -= self.respire(0.085 * k.mass * pace * dt, true);
            k.peak = k.peak.max(k.mass);

            let hungry = ramp(-k.mass / k.peak, -0.6, -0.4);
            let harm = 1.1 * gasp + 0.8 * heat + 0.3 * hungry;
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
                for _ in 0..2 {
                    let mut b = Krill::new(0.08, 0.0, &mut self.rng);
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
        all.append(&mut babies);
        self.krill = all;
    }

    fn step_bugs(&mut self, dt: f64, pace: f64, winter: f64) {
        let t = self.temp;
        let wet = self.moisture();
        let harm: f64 = self.bug_harm().iter().sum();
        let mut all = std::mem::take(&mut self.bugs);
        let mut count = [0; 2];
        for b in &all {
            count[b.kind as usize] += 1;
        }
        all.retain_mut(|b| {
            b.age += dt;
            b.rest -= dt;
            let appetite = b.mass * warmth(t, 23.0, 9.0) * (1.0 - b.mass / 0.6).max(0.0) * dt;
            let bite = match b.kind {
                BugKind::Beetle => {
                    let a = (0.9 * appetite * sat(self.litter, 2.0)).min(self.litter * 0.5);
                    self.litter -= a;
                    a
                }
                BugKind::Firefly => {
                    // Grazing eases off when greenery is thin, so it can recover.
                    let a = (0.9 * appetite * sat(self.fern * self.fern, 110.0)).min(self.fern * 0.5);
                    self.fern -= a;
                    a
                }
            };
            b.mass += 0.6 * bite;
            self.litter += 0.4 * bite;
            b.mass -= self.respire(0.065 * b.mass * pace * dt, false);
            let hungry = ramp(-b.mass, -0.07, -0.03);
            let hurt = harm + 0.3 * hungry;
            b.health = (b.health + (if hurt < 0.05 { 0.3 } else { -hurt }) * dt).min(1.0);
            if b.mass > BUG_LAYS && b.rest <= 0.0 && b.health > 0.6 && self.bug_eggs < 2.5 {
                b.rest = self.rng.range(4.0, 8.0) as f64;
                b.mass -= 0.15;
                self.bug_eggs += 0.15;
            }
            let alive = b.health > 0.0 && b.age < b.lifespan;
            if !alive {
                self.litter += b.mass;
            }
            alive
        });
        // Eggs wait out the winter and hatch when it is mild and damp.
        let ready = warmth(t, 22.0, 7.0) * ramp(wet, 0.15, 0.4) * ramp(-winter, -0.5, -0.2);
        if self.bug_eggs >= 0.08 && (self.rng.f() as f64) < 1.2 * ready * self.bug_eggs * dt {
            let kind = if self.rng.f() < 0.5 { BugKind::Beetle } else { BugKind::Firefly };
            if count[kind as usize] < MAX_BUGS {
                self.bug_eggs -= 0.08;
                let b = Bug::new(kind, 0.08, &mut self.rng);
                all.push(b);
            }
        }
        // A few eggs always lie hidden in the leaf litter.
        if self.bug_eggs < 0.2 && self.litter > 0.5 {
            self.bug_eggs += 0.02 * dt;
            self.litter -= 0.02 * dt;
        }
        self.bugs = all;
    }

    fn sample(&mut self) {
        self.next_sample = self.day + 0.25;
        let count = |kind| self.bugs.iter().filter(|b| b.kind == kind).count() as f32;
        let bugs = Some([count(BugKind::Beetle), count(BugKind::Firefly)]);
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
    fn numbers(&mut self) -> [&mut f64; 26] {
        let c = &mut self.ctl;
        [
            &mut self.day, &mut c.light, &mut c.day_len, &mut c.heat, &mut c.pump, &mut c.mist, &mut c.minerals,
            &mut self.co2, &mut self.o2_air, &mut self.o2_water, &mut self.nutrients, &mut self.stone,
            &mut self.algae, &mut self.weed, &mut self.moss, &mut self.fern, &mut self.detritus, &mut self.litter,
            &mut self.cysts, &mut self.pond, &mut self.soil, &mut self.vapour, &mut self.temp,
            &mut self.next_sample, &mut self.backlog, &mut self.bug_eggs,
        ]
    }

    pub fn to_text(&mut self) -> String {
        use std::fmt::Write;
        let mut s = format!("krillarium 3\nrng {}\npools", self.rng.0);
        for v in self.numbers() {
            let _ = write!(s, " {v}");
        }
        for k in &self.krill {
            let _ = write!(s, "\nkrill {} {} {} {} {} {}", k.mass, k.peak, k.age, k.lifespan, k.health, k.rest);
        }
        for b in &self.bugs {
            let kind = b.kind as u8;
            let _ = write!(s, "\nbug {kind} {} {} {} {} {}", b.mass, b.age, b.lifespan, b.health, b.rest);
        }
        for h in &self.history {
            let _ = write!(s, "\npast {} {} {}", h.krill, h.algae, h.plants);
            if let Some([beetles, fireflies]) = h.bugs {
                let _ = write!(s, " {beetles} {fireflies}");
            }
        }
        s.push_str("\nend\n");
        s
    }

    /// Rebuild a tank from `to_text`. Anything damaged or unfamiliar gives `None`.
    pub fn from_text(text: &str) -> Option<Sim> {
        let mut lines = text.lines();
        let pool_count = match lines.next()? {
            "krillarium 1" => 25, // before there were insects
            "krillarium 2" | "krillarium 3" => 26,
            _ => return None,
        };
        let mut s = Sim::new(1);
        s.krill.clear();
        s.bugs.clear();
        s.bug_eggs = 0.0;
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
                    pools = true;
                }
                "krill" if v.len() == 6 && v[0] > 0.0 && v[1] > 0.0 && s.krill.len() < MAX_KRILL + 8 => {
                    let mut k = Krill::new(v[0], v[2], &mut Rng::new(s.krill.len() as u64 + 1));
                    (k.peak, k.lifespan, k.health, k.rest) = (v[1], v[3], v[4], v[5]);
                    s.krill.push(k);
                }
                "bug" if v.len() == 6 && v[1] > 0.0 && s.bugs.len() < 2 * MAX_BUGS => {
                    let kind = if v[0] == 0.0 { BugKind::Beetle } else { BugKind::Firefly };
                    let mut b = Bug::new(kind, v[1], &mut Rng::new(s.bugs.len() as u64 + 900));
                    (b.age, b.lifespan, b.health, b.rest) = (v[2], v[3], v[4], v[5]);
                    s.bugs.push(b);
                }
                "past" if v.len() == 3 || v.len() == 5 => {
                    let bugs = v.get(3..5).map(|b| [b[0] as f32, b[1] as f32]);
                    s.history.push(Sample { krill: v[0] as f32, algae: v[1] as f32, plants: v[2] as f32, bugs });
                }
                "end" => {
                    if pool_count == 25 {
                        // An older tank: let eggs turn up in its leaf litter.
                        let a = (s.litter * 0.5).min(0.8);
                        s.litter -= a;
                        s.bug_eggs += a;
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
    /// Wake dormant eggs resting in the sand.
    pub fn hatch(&mut self) -> usize {
        let mut n = 0;
        while n < 8 && self.cysts >= 0.06 && self.krill.len() < MAX_KRILL {
            self.cysts -= 0.06;
            let k = Krill::new(0.06, 0.0, &mut self.rng);
            self.krill.push(k);
            n += 1;
        }
        n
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
        self.algae + self.plants() + self.detritus + self.litter + self.cysts + self.bug_eggs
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
            1.0 - ramp((self.temp - 21.0).abs(), 5.0, 11.0),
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

    /// Pearls earned each day, for keeping the tank well.
    pub fn earnings(&self) -> f64 {
        match self.mood() {
            Mood::Thriving => 8.0,
            Mood::Stable => 4.0,
            Mood::Strained => 2.0,
            _ => 0.0,
        }
    }

    /// What is going wrong and what to do about it, worst first.
    pub fn advice(&self) -> Vec<&'static str> {
        let mut a = vec![];
        let t = self.temp;
        if self.krill.is_empty() && self.cysts >= 0.06 {
            a.push("No krill left. Fix the water, then hatch the eggs.");
        }
        if self.oxygen() < 0.4 {
            a.push("Krill are gasping. Turn up the pump.");
        }
        if t > 27.0 {
            a.push("Too hot for krill. Lower the heater.");
        } else if t < 13.0 {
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
        let want = 20.0 - s.drift();
        s.ctl.heat = ((want - 10.0) / 24.0).clamp(0.0, 1.0);
        if s.algae > 28.0 {
            s.skim();
        }
        if s.krill.len() < 4 && s.oxygen() > 0.6 {
            s.hatch();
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
                s.hatch();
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
        s.hatch();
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
        for bad in ["", "hello", &text.replace("pools ", "pools NaN "), &text.replace("pools ", "pools -"), &text.replace("krillarium 3", "krillarium 9")] {
            assert!(Sim::from_text(bad).is_none());
        }
    }

    #[test]
    fn tanks_saved_before_insects_still_open() {
        let mut s = Sim::new(6);
        run(&mut s, 9, |_| ());
        // Rewrite the save as the first version would have written it.
        s.litter += s.bug_eggs + s.bugs.iter().map(|b| b.mass).sum::<f64>();
        s.bug_eggs = 0.0;
        s.bugs.clear();
        let old = s.to_text().replace("krillarium 3", "krillarium 1");
        let old: Vec<_> = old.lines().map(|l| if l.starts_with("pools") { l.rsplit_once(' ').unwrap().0 } else if l.starts_with("past") { l.rsplitn(3, ' ').last().unwrap() } else { l }).collect();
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
    fn insects_come_back_each_year() {
        for seed in 1..6 {
            let mut s = Sim::new(seed);
            let (mut summer, mut winter) = (vec![], vec![]);
            run(&mut s, 48 * 4, |s| {
                tend(s);
                match s.day % YEAR {
                    d if (16.0..22.0).contains(&d) => summer.push(s.bugs.len()),
                    d if (44.0..47.0).contains(&d) => winter.push(s.bugs.len()),
                    _ => (),
                }
            });
            let mean = |v: &[usize]| v.iter().sum::<usize>() as f64 / v.len() as f64;
            assert!(mean(&summer) > 5.0 && mean(&summer) > mean(&winter) * 1.5, "seed {seed}: {} {}", mean(&summer), mean(&winter));
        }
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
        assert!(b > a, "{b} {a}");
        geared.day = 18.0;
        plain.day = 18.0;
        assert!(geared.drift() < plain.drift() * 0.6);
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
                        s.bugs.iter().filter(|b| b.kind == BugKind::Beetle).count(), s.bugs.iter().filter(|b| b.kind == BugKind::Firefly).count(), s.bug_eggs, s.mood()
                    );
                }
            }
        }
    }
}
