//! Models for the decorations. Each is built standing at the origin with its
//! front along z, then turned and set down on the ground.

use super::*;
use crate::shop::{Item, Trinket};

#[path = "curios.rs"]
mod curios;

const SAND: Vec3 = Vec3::new(0.95, 0.82, 0.62);
const CREAM: Vec3 = Vec3::new(1.0, 0.94, 0.84);

impl Mesh {
    /// A box with crisp faces; `size` is half its width, height and depth.
    fn brick(&mut self, at: Vec3, size: Vec3, color: Vec3) {
        for axis in 0..3 {
            for sign in [-1.0, 1.0f32] {
                let mut n = Vec3::ZERO;
                n[axis] = sign;
                let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
                let corner = |s: f32, t: f32| {
                    let mut d = n;
                    d[a] = s;
                    d[b] = t;
                    at + d * size
                };
                let k = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(s, t)| self.vert(corner(s, t), n, color, &BODY));
                self.tri(k[0], k[1], k[2]);
                self.tri(k[0], k[2], k[3]);
            }
        }
    }
    /// Move everything added since `first`.
    fn shift(&mut self, first: usize, by: Vec3) {
        for v in &mut self.v[first..] {
            v.pos = (Vec3::from(v.pos) + by).into();
        }
    }

    fn pebble(&mut self, at: Vec3, size: Vec3, seed: f32, color: Vec3) {
        self.surface(
            20,
            12,
            BODY,
            |u, v| {
                let d = dir(u, v);
                let bump = (noise(d.x * 1.8 + seed + 9.0, d.z * 1.8 + d.y * 1.2 + 9.0) - 0.5) * 0.34;
                (at + size * d * (1.0 + bump), at)
            },
            |_, _, n| color * (0.88 + 0.24 * noise(n.x * 3.0 + seed + 5.0, n.z * 3.0 + n.y * 2.0 + 5.0)),
        );
    }

    fn shells(&mut self) {
        // A scallop, leaning back to show its ribs.
        let size = 0.052;
        self.surface(
            48,
            10,
            BODY,
            |u, v| {
                let a = (u - 0.5) * 2.5;
                let rib = (a * 17.0).cos();
                let r = size * v * (1.0 + 0.035 * rib * v);
                let dome = 0.36 * size * (v * PI * 0.9).sin() + 0.030 * size * rib * v;
                let p = vec3(a.sin() * r - 0.026, a.cos() * r * 0.80 + 0.004, -a.cos() * r * 0.55 + dome * 0.9 + 0.012);
                (p, p - vec3(0.0, 0.5, 1.0))
            },
            |u, v, _| {
                let band = (v * 4.0 + 0.2).fract() < 0.35;
                let c = rgb(0xd99a80).lerp(CREAM, 0.5 + 0.5 * ((u - 0.5) * 2.5 * 17.0).cos());
                if band { c.lerp(rgb(0xe9647a), 0.35) } else { c }
            },
        );
        // A spire, wound round and round.
        let first = self.v.len();
        self.tube(
            10,
            64,
            BODY,
            |v| {
                let (s, c) = (v * TAU * 4.0).sin_cos();
                let r = 0.017 * (1.0 - v);
                vec3(v * 0.070, 0.016 + s * r, c * r)
            },
            |v| 0.0145 * (1.0 - v) + 0.0015,
            |_, v, _| rgb(0xf3c08a).lerp(rgb(0xfff0dc), (v * 12.0).fract()),
        );
        self.shift(first, vec3(0.010, 0.0, 0.040));
        self.ball(vec3(0.044, 0.010, -0.010), Vec3::splat(0.012), 14, Part { finish: SMOOTH, ..BODY }, rgb(0xfff6f2));
    }

    fn starfish(&mut self) {
        for (at, size, turn, c) in [(vec3(-0.022, 0.010, 0.012), 0.052, 0.4, rgb(0xc7764a)), (vec3(0.042, 0.008, -0.026), 0.034, 1.1, rgb(0xa8607a))] {
            self.surface(
                60,
                12,
                BODY,
                |u, v| {
                    let d = dir(u, v);
                    let arm = 0.36 + 0.64 * (2.5 * (u * TAU + turn)).cos().abs().powf(1.7);
                    let thick = 0.30 * (1.25 - 0.6 * d.x.hypot(d.z) * arm);
                    (at + vec3(d.x * arm, d.y * thick, d.z * arm) * size, at)
                },
                |u, v, n| {
                    let dots = n.y > 0.2 && (v * 22.0).fract() < 0.4 && (2.5 * (u * TAU + turn)).cos().abs() > 0.93;
                    if dots { CREAM } else { c * (0.85 + 0.2 * n.y.max(0.0)) }
                },
            );
        }
    }

    fn rocks(&mut self) {
        self.pebble(vec3(-0.025, 0.030, -0.015), vec3(0.066, 0.058, 0.058), 3.0, rgb(0x8f9294));
        self.pebble(vec3(0.050, 0.018, 0.010), vec3(0.044, 0.038, 0.042), 17.0, rgb(0xa8958c));
        self.pebble(vec3(-0.004, 0.012, 0.054), vec3(0.032, 0.025, 0.030), 31.0, rgb(0xc7b08e));
        self.pebble(vec3(0.056, 0.006, 0.056), vec3(0.019, 0.015, 0.018), 44.0, rgb(0x93a092));
    }

    fn driftwood(&mut self) {
        let bark = |u: f32, v: f32| {
            let grain = noise(u * 9.0 + 3.0, v * 5.0 + 3.0);
            rgb(0x7a5440).lerp(rgb(0xb98d66), grain)
        };
        self.tube(
            12,
            26,
            BODY,
            |v| {
                let x = v * 2.0 - 1.0;
                vec3(x * 0.115, 0.125 * (1.0 - x * x).max(0.0).powf(0.7) - 0.02 + 0.008 * (v * 17.0).sin(), 0.016 * (v * 7.0).sin())
            },
            |v| 0.026 - 0.011 * v + 0.004 * (v * 23.0).sin(),
            |u, v, _| bark(u, v),
        );
        self.tube(8, 10, BODY, |v| vec3(0.015 + 0.060 * v, 0.095 + 0.060 * v, 0.016 + 0.030 * v), |v| 0.013 * (1.0 - v * 0.75), |u, v, _| bark(u, v + 3.0));
        self.tube(8, 8, BODY, |v| vec3(-0.060 - 0.035 * v, 0.072 + 0.045 * v, 0.005 - 0.030 * v), |v| 0.011 * (1.0 - v * 0.75), |u, v, _| bark(u, v + 7.0));
    }

    fn chest(&mut self) {
        let (wood, dark, gold) = (rgb(0x8f5f3c), rgb(0x57392a), rgb(0xd0a045));
        self.brick(vec3(0.0, 0.026, 0.0), vec3(0.066, 0.030, 0.042), wood);
        for x in [-0.046, 0.046] {
            self.brick(vec3(x, 0.027, 0.0), vec3(0.008, 0.032, 0.0445), gold);
        }
        self.brick(vec3(0.0, 0.054, 0.0), vec3(0.060, 0.0035, 0.036), dark);
        self.brick(vec3(0.0, 0.040, 0.044), vec3(0.010, 0.012, 0.004), gold);
        // The lid stands open behind the treasure.
        let (s, c) = (-1.75f32).sin_cos();
        let lid = |a: f32, x: f32| {
            let (y, z) = (a.sin() * 0.036, 0.042 + a.cos() * 0.042);
            vec3(x, 0.058 + y * c - z * s, -0.042 + y * s + z * c)
        };
        let hinge = |x: f32| vec3(x, 0.058 - 0.042 * s, -0.042 + 0.042 * c);
        self.surface(
            16,
            24,
            BODY,
            |u, v| {
                let x = (v - 0.5) * 0.132;
                (lid(u * PI, x), hinge(x))
            },
            |_, v, _| if ((v - 0.5).abs() - 0.35).abs() < 0.06 { gold } else { wood },
        );
        // Its two flat ends.
        for x in [-0.066, 0.066f32] {
            let n = Vec3::X * x.signum();
            let mid = self.vert(hinge(x), n, wood, &BODY);
            let rim: Vec<u16> = (0..=16).map(|i| self.vert(lid(i as f32 / 16.0 * PI, x), n, wood, &BODY)).collect();
            for w in rim.windows(2) {
                self.tri(mid, w[0], w[1]);
            }
        }
        let shine = Part { finish: SMOOTH, ..BODY };
        self.ball(vec3(0.0, 0.054, 0.0), vec3(0.055, 0.022, 0.032), 18, shine, gold);
        for i in 0..16 {
            let a = i as f32 * 2.4;
            let r = 0.12 + 0.75 * (i as f32 / 16.0);
            let at = vec3(a.cos() * 0.048 * r, 0.074 - 0.012 * r, a.sin() * 0.028 * r);
            let (size, c) = if i % 5 == 2 { (Vec3::splat(0.009), rgb(0xfff6f2)) } else if i % 7 == 3 { (Vec3::splat(0.009), rgb(0xe9647a)) } else { (vec3(0.011, 0.004, 0.011), rgb(0xe0bd5e)) };
            self.ball(at, size, 8, shine, c);
        }
    }

    /// A round tower with battlements and a pointed roof.
    fn tower(&mut self, at: Vec3, r: f32, h: f32, roof: Vec3) {
        let first = self.v.len();
        self.lathe(20, &[(r * 1.12, -0.04), (r, 0.02), (r * 0.94, h * 0.84), (r * 1.22, h * 0.91), (r * 1.22, h), (0.0, h)], BODY, |u, y| {
            let course = (y * 62.0).floor();
            let stone = noise(u * 11.0 + course * 3.7 + 3.0, course * 1.9 + 3.0);
            SAND * (0.88 + 0.22 * stone)
        });
        for i in 0..8 {
            let (s, c) = (i as f32 / 8.0 * TAU).sin_cos();
            self.ball(vec3(c * r * 1.08, h + r * 0.12, s * r * 1.08), vec3(r * 0.24, r * 0.30, r * 0.24), 8, BODY, SAND * 1.04);
        }
        let top = h + r * 2.5;
        self.lathe(20, &[(r * 0.92, h), (r * 0.92, h + r * 0.45), (r * 1.14, h + r * 0.45), (0.001, top)], BODY, |u, y| {
            if y < h + r * 0.44 { SAND } else if (u * 10.0).fract() < 0.5 { roof } else { roof * 0.88 }
        });
        self.ball(vec3(0.0, top, 0.0), Vec3::splat(r * 0.16), 8, Part { finish: SMOOTH, ..BODY }, rgb(0xd0a045));
        // Windows on every side.
        for a in [-0.5f32, 0.55, 1.6, 2.65, 3.7, 4.75] {
            let d = vec3(a.sin(), 0.0, a.cos());
            self.ball(d * r * 0.95 + Vec3::Y * h * 0.62, vec3(r * 0.22, r * 0.36, r * 0.22), 10, Part { finish: WINDOW, ..BODY }, rgb(0x3b4a66));
        }
        self.shift(first, at);
    }

    fn castle(&mut self) {
        // A rocky foot that reaches down into sloping ground.
        self.surface(
            28,
            10,
            BODY,
            |u, v| {
                let d = dir(u, v);
                let bump = 0.92 + 0.22 * noise(d.x * 2.4 + 9.0, d.z * 2.4 + 9.0);
                (vec3(d.x * 0.142 * bump, -0.040 + d.y * 0.056, d.z * 0.128 * bump), vec3(0.0, -0.04, 0.0))
            },
            |_, _, n| rgb(0x98948a) * (0.86 + 0.2 * n.y.max(0.0)),
        );
        let (teal, coral) = (rgb(0x58767c), rgb(0xa8543f));
        self.tower(vec3(0.0, 0.0, -0.022), 0.042, 0.135, coral);
        self.tower(vec3(-0.082, 0.0, 0.030), 0.025, 0.088, teal);
        self.tower(vec3(0.082, 0.0, 0.030), 0.025, 0.088, teal);
        self.tower(vec3(-0.062, 0.0, -0.066), 0.022, 0.110, teal);
        self.tower(vec3(0.066, 0.0, -0.060), 0.022, 0.104, teal);
        // The front wall, its gate, and a row of teeth along the top.
        self.brick(vec3(0.0, 0.025, 0.040), vec3(0.066, 0.034, 0.012), SAND * 0.98);
        for i in 0..6 {
            self.brick(vec3(-0.052 + i as f32 * 0.0208, 0.065, 0.040), vec3(0.0062, 0.0075, 0.011), SAND * 1.05);
        }
        self.ball(vec3(0.0, 0.018, 0.047), vec3(0.029, 0.037, 0.012), 16, BODY, rgb(0xa58a66));
        self.ball(vec3(0.0, 0.016, 0.051), vec3(0.023, 0.031, 0.011), 16, BODY, rgb(0x241a14));
        for x in [-0.044, 0.044] {
            self.ball(vec3(x, 0.034, 0.050), vec3(0.007, 0.011, 0.006), 10, Part { finish: WINDOW, ..BODY }, rgb(0x3b4a66));
        }
        // A pennant from the keep.
        let top = vec3(0.0, 0.240, -0.022);
        self.tube(5, 2, BODY, |v| top + Vec3::Y * 0.040 * v, |_| 0.0022, |_, _, _| rgb(0x5f3a30));
        self.leaf(top + Vec3::Y * 0.031, vec3(0.042, -0.006, 0.0), Vec3::Z, 0.010, 0.1, Part { finish: LEAFY, ..BODY }, (coral, coral));
    }
}

pub fn decoration(land: &Land, t: &Trinket) -> Mesh {
    let mut m = Mesh::default();
    match t.item {
        Item::Shells => m.shells(),
        Item::Starfish => m.starfish(),
        Item::Rocks => m.rocks(),
        Item::Driftwood => m.driftwood(),
        Item::Chest => m.chest(),
        Item::Castle => m.castle(),
        Item::Moai => m.moai(),
        Item::Shipwreck => m.shipwreck(),
        Item::Temple => m.temple(),
        Item::Amphora => m.amphora(),
        Item::Anchor => m.anchor(),
        Item::DivingBell => m.diving_bell(),
        Item::Lighthouse => m.lighthouse(),
        Item::Stones => m.stones(),
        Item::Pyramid => m.pyramid(),
        Item::Armillary => m.armillary(),
    }
    // Small things lie along the slope; buildings stand upright.
    let up = if t.item.info().solid { Vec3::Y } else { land.slope(t.at) };
    let (s, c) = t.turn.sin_cos();
    let fore = vec3(s, 0.0, c);
    let side = up.cross(fore).normalize();
    let fore = side.cross(up);
    let root = vec3(t.at.x, land.base(t.at), t.at.y);
    let spin = |v: [f32; 3]| side * v[0] + up * v[1] + fore * v[2];
    for v in &mut m.v {
        v.pos = (root + spin(v.pos)).into();
        v.normal = spin(v.normal).into();
    }
    m
}
