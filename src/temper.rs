//! What an animal is like, how it feels, and the treats that change that.

/// An animal's character. It comes from its lifespan, like its name, so it
/// lasts for life and needs no saving.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Nature {
    Bold,
    Shy,
    Greedy,
    Lazy,
    Playful,
    Grumpy,
    Gentle,
    Curious,
}
impl Nature {
    pub const ALL: [Nature; 8] = [Nature::Bold, Nature::Shy, Nature::Greedy, Nature::Lazy, Nature::Playful, Nature::Grumpy, Nature::Gentle, Nature::Curious];

    pub fn of(lifespan: f64) -> Nature {
        let mut n = lifespan.to_bits() ^ 0x5bd1_e995_7f4a_7c15;
        n = (n ^ (n >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        n = (n ^ (n >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        Self::ALL[(n >> 40) as usize % 8]
    }
    pub fn word(self) -> &'static str {
        ["Bold", "Shy", "Greedy", "Lazy", "Playful", "Grumpy", "Gentle", "Curious"][self as usize]
    }
    /// How much brighter or darker its days are than most.
    pub fn cheer(self) -> f64 {
        [0.04, -0.06, 0.0, 0.03, 0.12, -0.20, 0.06, 0.05][self as usize]
    }
    /// How briskly it moves.
    pub fn pace(self) -> f32 {
        [1.15, 0.95, 1.0, 0.68, 1.28, 0.9, 0.85, 1.1][self as usize]
    }
    /// How it takes a knock on the glass: above 0 it flees, below 0 it comes
    /// over for a look.
    pub fn nerve(self) -> f32 {
        [0.25, 1.5, 0.9, 0.7, 0.8, 1.0, 1.0, -0.45][self as usize]
    }
    pub fn loves(self) -> Treat {
        use Treat::*;
        [Ginger, Chamomile, Honey, Chamomile, Ginger, Honey, Berry, Berry][self as usize]
    }
    /// What it has to say for itself on a very good day.
    pub fn bliss(self) -> &'static str {
        [
            "Feeling as brave as a lion.",
            "Quite at ease, for once.",
            "Full, happy, and eyeing seconds.",
            "Blissfully doing very little.",
            "Having the time of its life.",
            "Almost smiling. Do not mention it.",
            "At peace with everyone.",
            "Delighted by every little thing.",
        ][self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Treat {
    Berry,
    Honey,
    Chamomile,
    Ginger,
}
impl Treat {
    pub const ALL: [Treat; 4] = [Treat::Berry, Treat::Honey, Treat::Chamomile, Treat::Ginger];
    pub fn name(self) -> &'static str {
        ["Berry", "Honey", "Camomile", "Ginger"][self as usize]
    }
    pub fn price(self) -> f64 {
        [2.0, 4.0, 3.0, 3.0][self as usize]
    }
    pub fn blurb(self) -> &'static str {
        [
            "Berry: lifts the spirits. Gentle and curious animals love it.",
            "Honey: pure joy. Greedy and grumpy animals love it.",
            "Camomile: soothes, and brings on a nap. Shy and lazy animals love it.",
            "Ginger: a fiery kick. Bold and playful animals love it.",
        ][self as usize]
    }
    pub fn colour(self) -> u32 {
        [0xa8324a, 0xdd9a22, 0xf3e6a8, 0xb9824a][self as usize]
    }
}

/// How an animal feels.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Temper {
    /// 0 is misery and 1 is joy.
    pub mood: f64,
    /// Above 0 it is lively from ginger, below 0 drowsy from camomile.
    pub buzz: f64,
}
impl Default for Temper {
    fn default() -> Self {
        Temper { mood: 0.55, buzz: 0.0 }
    }
}
impl Temper {
    /// Drift towards how life is treating it. `well` runs from 0 to 1.
    pub fn settle(&mut self, nature: Nature, well: f64, dt: f64) {
        let target = (0.05 + 0.52 * well + nature.cheer()).clamp(0.0, 1.0);
        self.mood += (target - self.mood) * (1.1 * dt).min(1.0);
        self.buzz -= self.buzz * (1.4 * dt).min(1.0);
    }
    /// Eat a treat. False if it was not to its taste.
    pub fn taste(&mut self, nature: Nature, t: Treat) -> bool {
        let fine = !(nature == Nature::Shy && t == Treat::Ginger);
        let lift = match t {
            Treat::Berry => 0.22,
            Treat::Honey => 0.40,
            Treat::Chamomile => 0.14,
            Treat::Ginger if fine => 0.16,
            Treat::Ginger => -0.15,
        } + if nature.loves() == t { 0.25 } else { 0.0 };
        self.mood = (self.mood + lift).clamp(0.0, 1.0);
        match t {
            Treat::Chamomile => self.buzz = -1.0,
            Treat::Ginger => self.buzz = 1.0,
            _ => (),
        }
        fine
    }
    pub fn knock(&mut self, nature: Nature) {
        self.mood = (self.mood - 0.04 * nature.nerve() as f64).clamp(0.0, 1.0);
    }
    /// The word for it. No longer than nine letters.
    pub fn word(&self, nature: Nature) -> &'static str {
        match () {
            _ if self.buzz > 0.35 && self.mood > 0.35 => "Frisky",
            _ if self.buzz < -0.35 => "Soothed",
            _ if self.mood < 0.18 => "Miserable",
            _ if self.mood < 0.38 => match nature {
                Nature::Grumpy => "Cross",
                Nature::Shy => "Anxious",
                Nature::Curious | Nature::Playful => "Bored",
                _ => "Glum",
            },
            _ if self.mood < 0.60 => "Content",
            _ if self.mood < 0.80 => "Cheerful",
            _ => "Joyful",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn treats_change_moods_and_wear_off() {
        for n in Nature::ALL {
            let mut t = Temper::default();
            (0..400).for_each(|_| t.settle(n, 1.0, 0.05));
            let usual = t.mood;
            assert!((0.3..0.75).contains(&usual), "{n:?} {usual}");
            t.taste(n, n.loves());
            assert!(t.mood > usual + 0.2 && t.word(n).len() < 10, "{n:?}");
            (0..400).for_each(|_| t.settle(n, 1.0, 0.05));
            assert!((t.mood - usual).abs() < 0.01 && t.buzz.abs() < 0.01);
            (0..400).for_each(|_| t.settle(n, 0.0, 0.05));
            assert!(t.mood < 0.3);
        }
        let mut t = Temper::default();
        assert!(!t.taste(Nature::Shy, Treat::Ginger) && t.mood < 0.5);
    }
}
