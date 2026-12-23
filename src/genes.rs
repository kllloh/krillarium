//! Inherited traits. Nothing here aims anywhere: animals pass on their own
//! traits with small random changes, and the ones that suit the tank leave more
//! young. Plants, which are not counted one by one, shift towards whatever
//! makes them grow faster.

use crate::sim::Rng;

/// How far a strain can go from the wild kind, in degrees.
pub const REACH: f64 = 7.0;

/// What one living thing inherits. All zeros is the wild kind.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Genes {
    /// Degrees above or below the wild kind's favourite temperature.
    pub warm: f64,
    /// 0 to 1. Krill: bigger gills. Insects: hardier in cold and flood.
    /// Ants: hardier in drought and flood. Perch: bigger gills.
    /// Plants: leaves that make do with less light.
    pub tough: f64,
    /// 0 to 1. Animals and waterweed: gets by on less food, but slower to
    /// grow. Land plants: gets by on less water.
    pub lean: f64,
    /// Generations since the wild kind.
    pub age: f64,
}

/// Spread of small random changes: degrees, then the other two.
const CHANGE: (f64, f64) = (1.15, 0.10);

impl Genes {
    fn clamped(self) -> Self {
        Genes { warm: self.warm.clamp(-REACH, REACH), tough: self.tough.clamp(0.0, 1.0), lean: self.lean.clamp(0.0, 1.0), age: self.age.clamp(0.0, 1e6) }
    }
    /// A copy with random differences, `much` times the usual size.
    pub fn varied(self, much: f64, rng: &mut Rng) -> Self {
        let mut bell = || (rng.f() + rng.f() + rng.f() + rng.f() - 2.0) as f64 * 1.73;
        Genes { warm: self.warm + bell() * CHANGE.0 * much, tough: self.tough + bell() * CHANGE.1 * much, lean: self.lean + bell() * CHANGE.1 * much, ..self }.clamped()
    }
    pub fn blend(self, other: Genes, t: f64) -> Self {
        let mix = |a: f64, b: f64| a + (b - a) * t;
        Genes { warm: mix(self.warm, other.warm), tough: mix(self.tough, other.tough), lean: mix(self.lean, other.lean), age: mix(self.age, other.age) }
    }
    /// The young of two parents.
    pub fn child(self, mate: Genes, rng: &mut Rng) -> Self {
        Genes { age: self.age.max(mate.age) + 1.0, ..self.blend(mate, 0.5).varied(1.0, rng) }
    }
    pub fn mean(all: impl Iterator<Item = Genes>) -> Option<Self> {
        let mut sum = Genes::default();
        let mut n = 0.0;
        for g in all {
            n += 1.0;
            sum = sum.blend(g, 1.0 / n);
        }
        (n > 0.0).then_some(sum)
    }
    /// Move a plant's traits uphill. `gain` is its growth for given traits;
    /// the steeper the advantage, the faster it spreads.
    pub fn climb(self, gain: impl Fn(&Genes) -> f64, dt: f64) -> Self {
        let slope = |d: Genes, h: f64| {
            let at = |k: f64| gain(&Genes { warm: self.warm + d.warm * k, tough: self.tough + d.tough * k, lean: self.lean + d.lean * k, age: 0.0 });
            (at(h) - at(-h)) / (2.0 * h)
        };
        Genes {
            warm: self.warm + slope(Genes { warm: 1.0, ..Default::default() }, 0.5) * 4.0 * dt,
            tough: self.tough + slope(Genes { tough: 1.0, ..Default::default() }, 0.05) * 0.16 * dt,
            lean: self.lean + slope(Genes { lean: 1.0, ..Default::default() }, 0.05) * 0.16 * dt,
            age: self.age + dt / 12.0,
        }
        .clamped()
    }
    pub fn numbers(&self) -> [f64; 4] {
        [self.warm, self.tough, self.lean, self.age]
    }
    pub fn read(v: &[f64]) -> Option<Self> {
        let [warm, tough, lean, age] = *v else { return None };
        let g = Genes { warm, tough, lean, age };
        (g == g.clamped()).then_some(g)
    }
}

/// The kinds that evolve.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Krill,
    Beetle,
    Firefly,
    Weed,
    Moss,
    Fern,
    Ant,
    Spider,
    Perch,
}
impl Kind {
    /// Animals first, for showing. To index by kind, use `as usize`.
    pub const ALL: [Kind; 9] = [Kind::Krill, Kind::Beetle, Kind::Firefly, Kind::Ant, Kind::Spider, Kind::Perch, Kind::Weed, Kind::Moss, Kind::Fern];
    /// The wild kind's favourite temperature.
    pub fn best(self) -> f64 {
        [21.0, 23.0, 23.0, 21.0, 19.0, 23.0, 22.0, 23.0, 20.0][self as usize]
    }
    /// What the two other traits are called.
    pub fn traits(self) -> [&'static str; 2] {
        match self {
            Kind::Krill | Kind::Perch => ["Gills", "Thrift"],
            Kind::Beetle | Kind::Firefly | Kind::Ant | Kind::Spider => ["Hardy", "Thrift"],
            Kind::Weed => ["Shade", "Thrift"],
            Kind::Moss | Kind::Fern => ["Shade", "Dry"],
        }
    }
    /// What its traits mean, for anyone who points at them.
    pub fn explain(self) -> &'static str {
        match self {
            Kind::Krill | Kind::Perch => "Gills: breathes thinner water. Thrift: needs less food. Both slow its growth.",
            Kind::Beetle | Kind::Firefly | Kind::Spider => "Hardy: stands cold and flood. Thrift: needs less food. Both slow its growth.",
            Kind::Ant => "Hardy: stands drought and flood. Thrift: needs less food. Both slow its growth.",
            Kind::Weed => "Shade: grows in dim light. Thrift: needs fewer nutrients. Both cost some speed.",
            Kind::Moss | Kind::Fern => "Shade: grows in dim light. Dry: needs less water. Both cost some speed.",
        }
    }
    pub fn name(self) -> &'static str {
        ["Krill", "Beetles", "Fireflies", "Waterweed", "Moss", "Ferns", "Ants", "Spiders", "Perch"][self as usize]
    }
    /// News of a clear change since `was`, if there is any.
    pub fn news(self, was: Genes, now: Genes) -> Option<String> {
        let name = self.name();
        let what = if (now.warm - was.warm).abs() >= 2.0 {
            let to = if now.warm > was.warm { "warmth" } else { "the cold" };
            return Some(format!("{name} have adapted to {to}. They now like {:.0}C.", self.best() + now.warm).replace("Waterweed have", "Waterweed has").replace("Moss have", "Moss has").replace("They now like", if matches!(self, Kind::Weed | Kind::Moss) { "It now likes" } else { "They now like" }));
        } else if now.tough - was.tough >= 0.2 {
            match self {
                Kind::Krill => "krill with bigger gills, for thin water",
                Kind::Beetle => "hardier beetles",
                Kind::Firefly => "hardier fireflies",
                Kind::Ant => "hardier ants",
                Kind::Spider => "hardier spiders",
                Kind::Perch => "perch with bigger gills, for thin water",
                Kind::Weed => "waterweed that grows in shade",
                Kind::Moss => "moss that grows in shade",
                Kind::Fern => "ferns that grow in shade",
            }
        } else if now.lean - was.lean >= 0.2 {
            match self {
                Kind::Krill => "krill that need less food",
                Kind::Beetle => "beetles that need less food",
                Kind::Firefly => "fireflies that need less food",
                Kind::Ant => "ants that need less food",
                Kind::Spider => "spiders that need less food",
                Kind::Perch => "perch that need less food",
                Kind::Weed => "waterweed that needs less food",
                Kind::Moss => "moss that stands dry soil",
                Kind::Fern => "ferns that stand dry soil",
            }
        } else {
            return None;
        };
        Some(format!("Evolution favours {what}."))
    }
}
