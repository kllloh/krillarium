//! The plants of the globe. All of them grow wild in Australia.

use macroquad::math::Vec2;

/// How a plant's model is built.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Form {
    // On the bank.
    Fern,
    Cunjevoi,
    KoalaFern,
    Heath,
    Pitcher,
    KangarooPaw,
    // Standing over the rest of the bank.
    TreeFern,
    Wattle,
    GrassTree,
    Gum,
    // In the pond.
    Stem,
    Ribbon,
    Milfoil,
    Lily,
    Reed,
    // In the moss.
    Sunray,
    Bluebell,
    DesertPea,
    Violet,
    BillyButtons,
    MullaMulla,
    Pigface,
}
impl Form {
    /// Its everyday name and its Latin one.
    pub const fn names(self) -> (&'static str, &'static str) {
        match self {
            Form::Fern => ("Fishbone water fern", "Blechnum nudum"),
            Form::Cunjevoi => ("Cunjevoi lily", "Alocasia brisbanensis"),
            Form::KoalaFern => ("Koala fern", "Caustis blakei"),
            Form::Heath => ("Common heath", "Epacris impressa"),
            Form::Pitcher => ("Albany pitcher plant", "Cephalotus follicularis"),
            Form::KangarooPaw => ("Red kangaroo paw", "Anigozanthos rufus"),
            Form::TreeFern => ("Soft tree fern", "Dicksonia antarctica"),
            Form::Wattle => ("Golden wattle", "Acacia pycnantha"),
            Form::GrassTree => ("Grass tree", "Xanthorrhoea australis"),
            Form::Gum => ("Snow gum", "Eucalyptus pauciflora"),
            Form::Stem => ("Blunt pondweed", "Potamogeton ochreatus"),
            Form::Ribbon => ("Ribbonweed", "Vallisneria australis"),
            Form::Milfoil => ("Red water-milfoil", "Myriophyllum verrucosum"),
            Form::Lily => ("Giant waterlily", "Nymphaea gigantea"),
            Form::Reed => ("Cumbungi", "Typha domingensis"),
            Form::Sunray => ("Chamomile sunray", "Rhodanthe anthemoides"),
            Form::Bluebell => ("Tall bluebell", "Wahlenbergia stricta"),
            Form::DesertPea => ("Sturt's desert pea", "Swainsona formosa"),
            Form::Violet => ("Native violet", "Viola hederacea"),
            Form::BillyButtons => ("Billy buttons", "Pycnosorus globosus"),
            Form::MullaMulla => ("Mulla mulla", "Ptilotus exaltatus"),
            Form::Pigface => ("Pigface", "Carpobrotus rossii"),
        }
    }
    /// How high it stands, in globe radii, at full size.
    pub fn tall(self) -> f32 {
        match self {
            Form::Fern => 0.16,
            Form::Cunjevoi => 0.13,
            Form::KoalaFern => 0.22,
            Form::Heath => 0.27,
            Form::Pitcher => 0.09,
            Form::KangarooPaw => 0.24,
            Form::TreeFern => 0.42,
            Form::Wattle => 0.44,
            Form::GrassTree => 0.50,
            Form::Gum => 0.44,
            Form::Reed => 0.34,
            Form::Lily => 0.04,
            _ => 0.45,
        }
    }
}

/// A steady number for a place, from 0 to 1.
fn luck(q: Vec2) -> f32 {
    (q.x * 517.31 + q.y * 913.77).sin().abs() * 97.3 % 1.0
}
/// Land plants grow in three levels: ground cover, then the middle, then trees.
/// Trees are kept with the ferns, and are told apart by a size above this.
pub const TREE: f32 = 2.0;
/// What grows at a place on the bank, and how large it is, up to about 1.
pub fn bank(q: Vec2, size: f32) -> (Form, f32) {
    if size > TREE {
        return ([Form::TreeFern, Form::Wattle, Form::GrassTree, Form::Gum][(size * 1000.0) as usize % 4], size - TREE);
    }
    (undergrowth(q), size)
}
fn undergrowth(q: Vec2) -> Form {
    match luck(q) {
        v if v < 0.34 => Form::Fern,
        v if v < 0.49 => Form::Cunjevoi,
        v if v < 0.62 => Form::KoalaFern,
        v if v < 0.78 => Form::Heath,
        v if v < 0.90 => Form::Pitcher,
        _ => Form::KangarooPaw,
    }
}
/// What grows in water depends on how deep the ground is.
pub fn pond(q: Vec2, ground: f32) -> Form {
    let v = luck(q);
    match () {
        _ if ground > -0.33 => Form::Reed,
        _ if v < 0.16 => Form::Lily,
        _ if v < 0.44 => Form::Ribbon,
        _ if v < 0.66 => Form::Milfoil,
        _ => Form::Stem,
    }
}
pub fn flower(q: Vec2) -> Form {
    [Form::Sunray, Form::MullaMulla, Form::Bluebell, Form::DesertPea, Form::Pigface, Form::Violet, Form::BillyButtons][(luck(q) * 7.0) as usize % 7]
}
/// Mushrooms, in the order that their caps are coloured.
pub const SHROOMS: [(&str, &str); 3] = [("Ruby bonnet", "Cruentomycena viscidocruenta"), ("Pixie's parasol", "Mycena interrupta"), ("Ghost fungus", "Omphalotus nidiformis")];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_plant_turns_up() {
        let spots = || (0..4000).map(|i| macroquad::math::vec2((i % 80) as f32 / 80.0, (i / 80) as f32 / 50.0));
        let banks: std::collections::HashSet<_> = spots().map(|q| bank(q, 0.8).0.names()).collect();
        let ponds: std::collections::HashSet<_> = spots().flat_map(|q| [pond(q, -0.3), pond(q, -0.6)]).map(|f| f.names()).collect();
        let moss: std::collections::HashSet<_> = spots().map(|q| flower(q).names()).collect();
        let trees: std::collections::HashSet<_> = (0..4).map(|i| bank(Vec2::ZERO, TREE + 0.8005 + i as f32 * 0.001).0.names()).collect();
        assert_eq!((banks.len(), ponds.len(), moss.len(), trees.len()), (6, 5, 7, 4));
    }
}
