//! How one animal differs from the next: its colour, markings and build. All
//! of it comes from the animal's lifespan, like its name, so it lasts for life
//! and needs no saving.

use crate::genes::Kind;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Marks {
    Plain,
    Banded,
    Spotted,
    Striped,
    TwoTone,
}
impl Marks {
    fn word(self) -> &'static str {
        match self {
            Marks::Plain => "",
            Marks::Banded => "banded ",
            Marks::Spotted => "spotted ",
            Marks::Striped => "striped ",
            Marks::TwoTone => "two-tone ",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Coat {
    pub colour: u32,
    pub name: &'static str,
    pub marks: Marks,
    /// How large it is, and how long for its girth, where 1 is usual.
    pub size: f32,
    pub long: f32,
    /// Beetles may have a horn (1) or antlers (2), and some ants have a
    /// soldier's big head (1). Fireflies with a 1 have broad wings, and krill
    /// with a 1 a hunched back. Spiders with a 1 are males, who have a fan, and
    /// perch with a 1 have red fins.
    pub build: u8,
    /// Its everyday name and its Latin one. All live wild in Australia.
    pub species: (&'static str, &'static str),
}
impl Coat {
    /// For example "spotted cobalt".
    pub fn words(&self) -> String {
        format!("{}{}", self.marks.word(), self.name)
    }
    /// As the shader wants it: the colour in one number, the markings, the
    /// length, and the build.
    pub fn packed(&self) -> [f32; 4] {
        [self.colour as f32, self.marks as u8 as f32, self.long, self.build as f32]
    }
}

/// Colours, with how often each turns up in a hundred.
type Range = &'static [(u32, &'static str, u32)];
const KRILL: Range = &[(0xe8805f, "coral", 36), (0xe79aa6, "rose", 16), (0xe9b05a, "amber", 14), (0xe8dccb, "pearl", 12), (0x8fa6cf, "blue", 12), (0xc64d3f, "scarlet", 10)];
const BEETLE: Range = &[(0x3f7f55, "green", 24), (0xb5683a, "copper", 16), (0x3d63a8, "cobalt", 15), (0xd0532c, "red", 16), (0x74487a, "plum", 14), (0xbc9a3c, "gold", 15)];
const FIREFLY: Range = &[(0x5f4632, "brown", 32), (0x9a4a30, "russet", 22), (0x34363f, "black", 18), (0x74753c, "olive", 14), (0x4f6a7c, "slate", 14)];
const SPIDER: Range = &[(0x9c7f5e, "fawn", 38), (0xa4552f, "russet", 24), (0x8b9095, "grey", 20), (0x35343a, "black", 18)];
const PERCH: Range = &[(0x8c8a4c, "olive", 38), (0xb0793f, "bronze", 26), (0xb7c0bd, "silver", 20), (0xd9a83c, "gold", 16)];
const ANT: Range = &[(0x94502f, "rust", 40), (0x3d3331, "black", 26), (0xc58c40, "honey", 20), (0xb03c2a, "red", 14)];

/// What an animal looks like. `None` for plants.
pub fn coat(kind: Kind, lifespan: f64) -> Option<Coat> {
    use Marks::*;
    let range = match kind {
        Kind::Krill => KRILL,
        Kind::Beetle => BEETLE,
        Kind::Firefly => FIREFLY,
        Kind::Ant => ANT,
        Kind::Spider => SPIDER,
        Kind::Perch => PERCH,
        _ => return None,
    };
    let mut n = lifespan.to_bits() ^ 0x5bd1_e995_c0a7_0001;
    let mut roll = || {
        n = (n ^ (n >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        n = (n ^ (n >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        n ^= n >> 31;
        (n >> 40) as f32 / (1u64 << 24) as f32
    };
    let mut left = (roll() * 100.0) as u32;
    let (colour, name, _) = *range.iter().find(|c| {
        let here = left < c.2;
        left = left.saturating_sub(c.2);
        here
    })?;
    let marks = match (kind, (roll() * 100.0) as u32) {
        (Kind::Beetle, _) if name == "red" => Spotted,
        (Kind::Beetle, v) => [Plain, Plain, Banded, Spotted, Striped, TwoTone][v as usize * 6 / 100],
        (Kind::Ant, v) => [Plain, Plain, TwoTone, Banded][v as usize * 4 / 100],
        (Kind::Spider, v) => [Plain, Banded, Striped, TwoTone][v as usize * 4 / 100],
        (Kind::Perch, v) => [Banded, Banded, Plain, Spotted, Striped][v as usize * 5 / 100],
        (Kind::Firefly, v) => [Plain, Plain, Striped, Banded, TwoTone][v as usize * 5 / 100],
        (_, v) => [Plain, Plain, Banded, Spotted, Striped, TwoTone][v as usize * 6 / 100],
    };
    let build = match (kind, (roll() * 100.0) as u32) {
        // Rhinoceros beetles have a horn, and stag beetles antlers.
        (Kind::Beetle, _) if name == "plum" => 1,
        (Kind::Beetle, _) if name == "cobalt" || name == "gold" => 2,
        (Kind::Ant, 0..=17) | (Kind::Firefly, 0..=39) | (Kind::Krill, 0..=34) | (Kind::Spider, 0..=54) | (Kind::Perch, 0..=39) => 1,
        _ => 0,
    };
    let species = match (kind, name) {
        (Kind::Krill, _) => ("krill", "N. australis"),
        (Kind::Firefly, _) => ("firefly", "A. lychnus"),
        (Kind::Ant, _) => ("sugar ant", "C. consobrinus"),
        (Kind::Spider, _) => ("spider", "M. volans"),
        (Kind::Perch, _) => ("perch", "N. australis"),
        (_, "red") => ("ladybird", "C. transversalis"),
        (_, "plum") => ("rhino beetle", "X. australicus"),
        (_, "cobalt" | "gold") => ("stag beetle", "L. aurata"),
        (_, "copper") => ("Christmas beetle", "A. porosus"),
        _ => ("Christmas beetle", "A. viridiaeneus"),
    };
    Some(Coat { species, colour, name, marks, size: 0.86 + 0.28 * roll(), long: 0.88 + 0.26 * roll(), build })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animals_differ_and_stay_the_same() {
        for kind in [Kind::Krill, Kind::Beetle, Kind::Firefly, Kind::Ant, Kind::Spider, Kind::Perch] {
            let all: Vec<Coat> = (0..400).map(|i| coat(kind, 60.0 + i as f64 * 0.3137).unwrap()).collect();
            let kinds: std::collections::HashSet<String> = all.iter().map(|c| format!("{} {}", c.words(), c.build)).collect();
            println!("{kind:?}: {} looks", kinds.len());
            assert!(kinds.len() >= 14, "{kind:?}: {}", kinds.len());
            assert!(all.iter().all(|c| c.colour < 1 << 24 && (0.8..1.2).contains(&c.size) && c.words().len() < 18));
            assert_eq!(coat(kind, 61.5).unwrap().words(), coat(kind, 61.5).unwrap().words());
        }
        // Every colour turns up about as often as it should, for real lifespans.
        let mut sim = crate::sim::Sim::new(3);
        let mut seen = std::collections::HashMap::new();
        for _ in 0..400 {
            sim.advance(0.5);
            for b in sim.bugs.iter().filter(|b| b.kind.kind() == Kind::Beetle) {
                seen.insert(b.lifespan.to_bits(), coat(Kind::Beetle, b.lifespan).unwrap().name);
            }
        }
        let red = seen.values().filter(|n| **n == "red").count() as f32 / seen.len() as f32;
        println!("{} beetles, {:.0}% red", seen.len(), red * 100.0);
        assert!(seen.len() > 60 && (0.08..0.30).contains(&red));
        assert!(coat(Kind::Moss, 60.0).is_none());
    }
}
