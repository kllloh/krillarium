//! The ants' nest: where it lies in the bank, and the plan of its tunnels.
//!
//! It runs just behind the glass, so that it can be watched. The ants dig the
//! tunnels in the order given here, and walk along the same lines.

use crate::land::{Land, C, CZ, R, RZ};
use macroquad::math::{vec2, vec3, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// What a room is for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Use {
    Door,
    Turning,
    /// Where leaves are composted.
    Store,
    Nursery,
    Queen,
    Rest,
}
use Use::*;

/// Every room: how far round the glass, how deep from 0 to 1, how big, and its use.
const ROOMS: [(f32, f32, f32, Use); 17] = [
    (0.00, 0.0, 0.0, Door),
    (0.02, 0.11, 0.0, Turning),
    (-0.13, 0.23, 0.030, Store),
    (0.17, 0.21, 0.028, Store),
    (0.03, 0.34, 0.0, Turning),
    (-0.20, 0.43, 0.034, Nursery),
    (0.20, 0.42, 0.032, Store),
    (-0.02, 0.56, 0.0, Turning),
    (0.10, 0.70, 0.040, Queen),
    (-0.33, 0.58, 0.030, Store),
    (0.35, 0.55, 0.028, Rest),
    (-0.15, 0.78, 0.030, Rest),
    (0.29, 0.83, 0.028, Rest),
    (-0.29, 0.0, 0.0, Door),
    (0.32, 0.0, 0.0, Door),
    (-0.30, 0.90, 0.024, Rest),
    (-0.40, 0.33, 0.024, Rest),
];
/// The tunnels between them, in the order they are dug.
const TUNNELS: [(usize, usize); 23] = [
    (0, 1), (1, 2), (1, 4), (1, 3), (4, 5), (4, 7), (7, 8), (4, 6), (2, 5), (5, 9), (2, 13), (6, 10),
    (3, 14), (7, 11), (8, 12), (3, 6), (9, 11), (10, 12), (9, 16), (11, 15), (5, 7), (13, 16), (6, 8),
];
pub const EDGES: usize = TUNNELS.len();
/// How far round the glass it reaches each way.
const HALF: f32 = 0.42 * WIDE;
const WIDE: f32 = 1.45;
/// How far in from the glass, so that ants show in front of the cut earth.
const PANE: f32 = 0.996;
/// How far in from the glass the doors are.
const IN: f32 = 0.085;

#[derive(Clone, Debug)]
pub struct Nest {
    /// Its middle, as an angle round the globe.
    pub angle: f32,
    /// Each room as angle, height, and distance in from the glass.
    rooms: Vec<Vec3>,
    /// Doors with a stone or an ornament on top.
    shut: Vec<usize>,
}

fn spot(p: Vec3) -> Vec3 {
    let r = (PANE * PANE - p.y * p.y).max(0.0).sqrt() - p.z;
    vec3(p.x.cos() * r, p.y, p.x.sin() * r)
}
pub fn to_creature(p: Vec3) -> [f32; 3] {
    [p.x * R + C, p.z * R + C, p.y * RZ + CZ]
}

impl Nest {
    /// The best place for a nest: high, dry earth with no stones in the way.
    /// It stays at `was` for as long as that will do.
    pub fn find(land: &Land, was: Option<f32>) -> Option<Nest> {
        let good = |a: f32| Self::suits(land, a);
        let angle = match was.filter(|a| good(*a).is_some()) {
            Some(a) => a,
            None => (0..120).map(|i| i as f32 / 120.0 * TAU).filter_map(|a| Some((a, good(a)?))).max_by(|a, b| a.1.total_cmp(&b.1))?.0,
        };
        let rooms = ROOMS
            .iter()
            .map(|(u, deep, _, kind)| {
                let a = angle + u * WIDE;
                if *kind == Door {
                    let q = Self::door_at(land, a);
                    let y = land.base(q);
                    return vec3(a, y, (PANE * PANE - y * y).max(0.0).sqrt() - q.length());
                }
                let top = Self::top(land, a);
                vec3(a, top - 0.035 - deep * (top + 0.60).min(0.72), 0.0)
            })
            .collect();
        let shut = Self::rooms().filter(|r| Self::kind(*r) == Door && !Self::clear(land, angle + ROOMS[*r].0 * WIDE)).collect();
        Some(Nest { angle, rooms, shut })
    }
    /// The height of the ground where it meets the glass.
    fn top(land: &Land, a: f32) -> f32 {
        land.base(vec2(a.cos(), a.sin()) * land.reach(a))
    }
    fn door_at(land: &Land, a: f32) -> Vec2 {
        vec2(a.cos(), a.sin()) * (land.reach(a) - IN)
    }
    /// How well a place would do, or `None` if it would not.
    fn suits(land: &Land, a: f32) -> Option<f32> {
        let mut least = 9.0f32;
        for i in -4..=4 {
            let a = a + i as f32 / 4.0 * HALF;
            let edge = vec2(a.cos(), a.sin()) * land.reach(a);
            let q = Self::door_at(land, a);
            if land.field(edge) > 0.43 || land.field(q) > 0.44 {
                return None;
            }
            least = least.min(land.base(edge)).min(land.base(q));
        }
        let doors = ROOMS.iter().filter(|r| r.3 == Door && Self::clear(land, a + r.0 * WIDE)).count();
        // Better still if it can be seen without turning the globe.
        let shown = vec2(a.cos(), a.sin()).dot(vec2(0.5, 0.5)).max(-0.5);
        (least > 0.0 && doors > 0).then_some(least + 0.12 * shown + 0.1 * doors as f32)
    }
    /// Is there room for a way in at this angle?
    fn clear(land: &Land, a: f32) -> bool {
        let q = Self::door_at(land, a);
        land.stones.iter().all(|s| q.distance(vec2(s.at.x, s.at.z)) > s.r + 0.03) && land.trinkets.iter().all(|t| q.distance(t.at) > t.item.info().foot + 0.03)
    }

    pub fn kind(room: usize) -> Use {
        ROOMS[room].3
    }
    pub fn rooms() -> std::ops::Range<usize> {
        0..ROOMS.len()
    }
    pub fn size(room: usize) -> f32 {
        ROOMS[room].2 * 1.3
    }
    pub fn ends(edge: usize) -> (usize, usize) {
        TUNNELS[edge]
    }
    /// The middle of a room.
    pub fn room(&self, i: usize) -> Vec3 {
        spot(self.rooms[i])
    }
    pub fn doors(&self) -> impl Iterator<Item = (usize, Vec3)> + '_ {
        Self::rooms().filter(|i| self.exit(*i)).map(|i| (i, self.room(i)))
    }
    /// Can an ant come and go here?
    pub fn exit(&self, room: usize) -> bool {
        Self::kind(room) == Door && !self.shut.contains(&room)
    }
    /// The first way out to be dug, and how many tunnels it takes.
    pub fn front(&self) -> (usize, usize) {
        let first = |r: usize| TUNNELS.iter().position(|(a, b)| *a == r || *b == r).unwrap() + 1;
        self.doors().map(|(r, _)| (r, first(r))).min_by_key(|d| d.1).unwrap()
    }
    /// A place along a tunnel, which winds a little.
    pub fn along(&self, edge: usize, t: f32) -> Vec3 {
        let (a, b) = TUNNELS[edge];
        let (a, b) = (self.rooms[a], self.rooms[b]);
        let mut p = a.lerp(b, t);
        let bow = if edge % 2 == 0 { 1.0 } else { -1.0 };
        let flat = ((b.x - a.x).abs() / ((b.x - a.x).abs() + (b.y - a.y).abs()).max(0.01)).clamp(0.0, 1.0);
        p.y += bow * 0.016 * (t * PI).sin() * flat;
        p.x += bow * (0.030 * (t * PI).sin() + 0.012 * (t * TAU).sin()) * (1.0 - flat);
        spot(p)
    }
    pub fn length(&self, edge: usize) -> f32 {
        (0..6).map(|i| self.along(edge, i as f32 / 6.0).distance(self.along(edge, (i + 1) as f32 / 6.0))).sum()
    }
    /// The first tunnel on the shortest way between two rooms, using only the
    /// first `dug` tunnels and those rooms that are `dry`, if it can be done.
    pub fn way(from: usize, to: usize, dug: usize, dry: impl Fn(usize) -> bool) -> Option<usize> {
        // Work back from the end.
        let mut far = [usize::MAX; ROOMS.len()];
        far[to] = 0;
        for n in 0..ROOMS.len() {
            for (a, b) in &TUNNELS[..dug.min(EDGES)] {
                for (a, b) in [(*a, *b), (*b, *a)] {
                    if far[a] == n && far[b] == usize::MAX && (dry(b) || b == from) {
                        far[b] = n + 1;
                    }
                }
            }
        }
        (0..dug.min(EDGES)).filter(|e| TUNNELS[*e].0 == from || TUNNELS[*e].1 == from).min_by_key(|e| far[Self::other(*e, from)]).filter(|e| far[Self::other(*e, from)] != usize::MAX)
    }
    pub fn other(edge: usize, room: usize) -> usize {
        let (a, b) = TUNNELS[edge];
        if a == room { b } else { a }
    }
    /// Has this room been reached yet?
    pub fn open(room: usize, dug: usize) -> bool {
        TUNNELS[..dug.min(EDGES)].iter().any(|(a, b)| *a == room || *b == room)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bank_has_room_for_a_nest() {
        let mut found = 0;
        for seed in 0..60 {
            let land = Land::new(seed);
            let Some(n) = &land.nest else { continue };
            found += 1;
            for e in 0..EDGES {
                for i in 0..=8 {
                    let p = n.along(e, i as f32 / 8.0);
                    let under = land.base(vec2(p.x, p.z)) - p.y;
                    assert!(p.length() < 1.0 && under > -0.01, "{seed}: tunnel {e} at {p:?}, {under}");
                }
            }
            assert_eq!(Nest::find(&land, Some(n.angle)).unwrap().angle, n.angle);
        }
        println!("{found} of 60 have a nest");
        assert!(found >= 57);
        // However much is dug, every open room can be reached.
        for dug in 1..=EDGES {
            for r in Nest::rooms().filter(|r| Nest::open(*r, dug) && *r != 0) {
                let mut at = 0;
                for _ in 0..ROOMS.len() {
                    if at != r {
                        at = Nest::other(Nest::way(at, r, dug, |_| true).unwrap(), at);
                    }
                }
                assert_eq!(at, r);
            }
        }
    }
}
