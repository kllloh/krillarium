//! The plants a collector of 1780 would have drawn, with the names they knew.

use macroquad::math::Vec2;

/// How a plant's model is built.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Form {
    // On the bank.
    Fern,
    Hosta,
    Horsetail,
    Foxglove,
    Pitcher,
    Aloe,
    // In the pond.
    Stem,
    Ribbon,
    Hornwort,
    Lily,
    Reed,
    // In the moss.
    Daisy,
    Harebell,
    Poppy,
    Violet,
    Buttercup,
}
impl Form {
    /// Its everyday name and its Latin one.
    pub fn names(self) -> (&'static str, &'static str) {
        match self {
            Form::Fern => ("Male fern", "Dryopteris filix-mas"),
            Form::Hosta => ("Plantain lily", "Hosta plantaginea"),
            Form::Horsetail => ("Horsetail", "Equisetum arvense"),
            Form::Foxglove => ("Foxglove", "Digitalis purpurea"),
            Form::Pitcher => ("Pitcher plant", "Sarracenia purpurea"),
            Form::Aloe => ("Aloe", "Aloe vera"),
            Form::Stem => ("Pondweed", "Potamogeton crispus"),
            Form::Ribbon => ("Eelgrass", "Vallisneria spiralis"),
            Form::Hornwort => ("Hornwort", "Ceratophyllum demersum"),
            Form::Lily => ("Water lily", "Nymphaea alba"),
            Form::Reed => ("Bulrush", "Typha latifolia"),
            Form::Daisy => ("Daisy", "Bellis perennis"),
            Form::Harebell => ("Harebell", "Campanula rotundifolia"),
            Form::Poppy => ("Poppy", "Papaver rhoeas"),
            Form::Violet => ("Sweet violet", "Viola odorata"),
            Form::Buttercup => ("Buttercup", "Ranunculus acris"),
        }
    }
    /// How high it stands, in globe radii, at full size.
    pub fn tall(self) -> f32 {
        match self {
            Form::Fern => 0.16,
            Form::Hosta => 0.13,
            Form::Horsetail => 0.22,
            Form::Foxglove => 0.27,
            Form::Pitcher => 0.15,
            Form::Aloe => 0.13,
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
pub fn bank(q: Vec2) -> Form {
    match luck(q) {
        v if v < 0.34 => Form::Fern,
        v if v < 0.49 => Form::Hosta,
        v if v < 0.62 => Form::Horsetail,
        v if v < 0.78 => Form::Foxglove,
        v if v < 0.90 => Form::Pitcher,
        _ => Form::Aloe,
    }
}
/// What grows in water depends on how deep the ground is.
pub fn pond(q: Vec2, ground: f32) -> Form {
    let v = luck(q);
    match () {
        _ if ground > -0.33 => Form::Reed,
        _ if v < 0.16 => Form::Lily,
        _ if v < 0.44 => Form::Ribbon,
        _ if v < 0.66 => Form::Hornwort,
        _ => Form::Stem,
    }
}
pub fn flower(q: Vec2) -> Form {
    [Form::Daisy, Form::Harebell, Form::Poppy, Form::Violet, Form::Buttercup][(luck(q) * 5.0) as usize % 5]
}
