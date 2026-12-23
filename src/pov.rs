//! Seeing the globe through an animal's eyes.

use crate::gfx::{Eye, Pov};
use crate::scene::Scene;
use crate::sim::{BugKind, Sim};
use macroquad::math::{vec3, Vec3};

/// Half the height of the view, as a tangent.
const WIDE: f32 = 0.74;
/// How long a look to one side is held before the eyes turn forward again.
const HOLD: f32 = 1.6;

/// What an animal's eyes are doing just now.
pub struct Gaze {
    pub at: Vec3,
    pub dir: Vec3,
    pub sleep: f32,
    pub blink: bool,
    /// How deep in the soil it is, 0 to 1, and whether it lies against the glass.
    pub buried: f32,
    pub pane: bool,
}

/// A camera riding on one animal.
pub struct Ride {
    pub id: f64,
    at: Vec3,
    dir: Vec3,
    /// How far the viewer has turned its head: round, and up.
    look: (f32, f32),
    held: f32,
    pub zoom: f32,
    /// Fast asleep.
    pub asleep: bool,
    open: f32,
    buried: f32,
    pane: f32,
    way: f32,
    pub aged: bool,
}

/// How many kinds of animal there are.
const KINDS: i32 = 6;

/// The kinds in the order they are visited.
pub fn rank(sim: &Sim, id: f64) -> Option<usize> {
    if sim.krill.iter().any(|k| k.lifespan == id) {
        return Some(0);
    }
    sim.bugs.iter().find(|b| b.lifespan == id).map(|b| match b.kind {
        BugKind::Beetle => 1,
        BugKind::Firefly => 2,
        BugKind::Ant => 3,
        BugKind::Spider => 4,
        BugKind::Perch => 5,
    })
}

/// Someone of the next kind along, awake if possible. `hop` varies who.
pub fn next(sim: &Sim, from: Option<f64>, step: i32, hop: usize) -> Option<f64> {
    let first = from.and_then(|id| rank(sim, id)).map_or(0, |r| r as i32 + step);
    // To begin with, anyone awake will do. After that, each kind has its turn.
    let start = if from.is_none() { 0 } else { KINDS };
    (start..2 * KINDS).find_map(|i| {
        let kind = (first + i * step.signum().max(-1)).rem_euclid(KINDS) as usize;
        let all: Vec<(f64, f64)> = match kind {
            0 => sim.krill.iter().filter(|k| k.placed).map(|k| (k.lifespan, k.sleep as f64)).collect(),
            _ => sim.bugs.iter().filter(|b| b.placed && rank(sim, b.lifespan) == Some(kind)).map(|b| (b.lifespan, b.sleep as f64)).collect(),
        };
        let awake: Vec<_> = all.iter().filter(|a| a.1 < 0.2).copied().collect();
        let from = if awake.is_empty() && i >= KINDS { all } else { awake };
        (!from.is_empty()).then(|| from[hop % from.len()].0)
    })
}

impl Ride {
    pub fn new(id: f64, scene: &Scene, sim: &Sim) -> Option<Ride> {
        let g = scene.gaze(id, sim)?;
        let side = g.pane as u8 as f32;
        Some(Ride { id, at: g.at, dir: g.dir, look: (0.0, 0.0), held: 0.0, zoom: 1.0, asleep: g.sleep > 0.5, open: 0.0, buried: g.buried, pane: side, way: 0.0, aged: false })
    }

    /// Turn its head by this much.
    pub fn look(&mut self, round: f32, up: f32) {
        self.look.0 = (self.look.0 + round).clamp(-2.6, 2.6);
        self.look.1 = (self.look.1 + up).clamp(-0.9, 0.9);
        self.held = HOLD;
    }
    pub fn widen(&mut self, by: f32) {
        self.zoom = (self.zoom * by).clamp(0.45, 1.35);
    }

    /// Follow along. False once the animal is gone.
    pub fn follow(&mut self, scene: &Scene, sim: &Sim, dt: f32) -> bool {
        let Some(g) = scene.gaze(self.id, sim) else { return false };
        let ease = |rate: f32| 1.0 - (-dt * rate).exp();
        self.way += g.at.distance(self.at).min(0.05);
        self.at += (g.at - self.at) * ease(14.0);
        self.dir = (self.dir + (g.dir - self.dir) * ease(3.2)).try_normalize().unwrap_or(g.dir);
        // Asleep, its eyes stay a crack open, or there would be nothing to see.
        let open = if g.blink { 0.0 } else { 1.0 - 0.46 * g.sleep };
        self.open += (open - self.open) * ease(if g.blink { 40.0 } else { 9.0 });
        self.buried += (g.buried - self.buried) * ease(6.0);
        self.pane += (g.pane as u8 as f32 - self.pane) * ease(3.0);
        self.asleep = g.sleep > 0.5;
        self.held -= dt;
        if self.held < 0.0 {
            let back = (-dt * 2.2).exp();
            self.look = (self.look.0 * back, self.look.1 * back);
        }
        true
    }

    /// The camera, and half the height it takes in.
    pub fn eye(&self, yaw: f32) -> (Eye, Pov, f32) {
        let round = self.dir.x.atan2(self.dir.z) - self.look.0;
        let up = (self.dir.y.asin() + self.look.1).clamp(-1.3, 1.3);
        let ahead = vec3(round.sin() * up.cos(), up.sin(), round.cos() * up.cos());
        let right = ahead.cross(Vec3::Y).normalize();
        let eye = Eye { view: -ahead, right, up: right.cross(ahead), yaw };
        (eye, Pov { at: self.at, head: self.dir, way: self.way, open: self.open, buried: self.buried, pane: self.pane }, WIDE * self.zoom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eyes_stay_where_there_is_something_to_see() {
        for seed in 0..4 {
            let mut sim = Sim::new(seed);
            let mut scene = Scene::new(seed);
            (0..60).for_each(|_| scene.animate(&mut sim, 1.0 / 60.0, 1.0));
            let mut at = None;
            for kind in 0..KINDS as usize {
                at = next(&sim, at, 1, kind);
                let Some(id) = at else { panic!("no animals") };
                let mut ride = Ride::new(id, &scene, &sim).unwrap();
                for i in 0..900 {
                    scene.animate(&mut sim, 1.0 / 60.0, 1.0);
                    if !ride.follow(&scene, &sim, 1.0 / 60.0) {
                        break;
                    }
                    if i % 50 == 0 {
                        ride.look(0.7, 0.4);
                    }
                    let (eye, pov, half) = ride.eye(0.0);
                    assert!(eye.view.is_finite() && eye.right.is_finite() && half > 0.0);
                    assert!(eye.view.dot(eye.right).abs() < 1e-3 && eye.view.dot(eye.up).abs() < 1e-3);
                    assert!(pov.at.length() < 1.0, "{:?}", pov.at);
                }
            }
        }
    }

    #[test]
    fn every_kind_takes_its_turn() {
        let sim = {
            let mut s = Sim::new(2);
            let mut sc = Scene::new(2);
            sc.animate(&mut s, 0.02, 1.0);
            s
        };
        let mut at = None;
        let mut seen = [0; KINDS as usize];
        for hop in 0..12 {
            at = next(&sim, at, 1, hop);
            seen[rank(&sim, at.unwrap()).unwrap()] += 1;
        }
        let kinds = seen.iter().filter(|n| **n > 0).count();
        assert!(kinds >= 3 && seen.iter().all(|n| *n <= 12 / kinds + 1), "{seen:?}");
        let on = next(&sim, at, 1, 0);
        assert_eq!(rank(&sim, next(&sim, on, -1, 0).unwrap()), rank(&sim, at.unwrap()));
    }
}
