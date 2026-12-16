//! The larger decorations: ruins, wrecks and instruments. Each stands at the
//! origin with its front along z.

use super::*;
use macroquad::math::Quat;

const STONE: Vec3 = Vec3::new(0.66, 0.64, 0.58);
const MARBLE: Vec3 = Vec3::new(0.88, 0.85, 0.77);
const BRASS: Vec3 = Vec3::new(0.76, 0.59, 0.28);

/// Weathering: a fleck of light and dark that follows the surface.
fn worn(c: Vec3, u: f32, v: f32) -> Vec3 {
    c * (0.82 + 0.32 * noise(u * 14.0 + 3.0, v * 11.0 + 5.0))
}
fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Thick in the middle and closed at both ends.
fn bulge(v: f32, p: f32) -> f32 {
    (v * PI).sin().max(0.0).powf(p)
}

impl Mesh {
    /// Turn everything added since `first` about the z axis, then the x axis.
    fn tilt(&mut self, first: usize, roll: f32, pitch: f32) {
        self.spin(first, Quat::from_rotation_x(pitch) * Quat::from_rotation_z(roll));
    }
    fn spin(&mut self, first: usize, turn: Quat) {
        for v in &mut self.v[first..] {
            v.pos = (turn * Vec3::from(v.pos)).into();
            v.normal = (turn * Vec3::from(v.normal)).into();
        }
    }

    pub(super) fn moai(&mut self) {
        // Half width, half depth and forward lean, from the shoulders to the crown.
        let shape = [(0.056, 0.036, -0.004), (0.054, 0.036, -0.002), (0.034, 0.030, 0.000), (0.036, 0.036, 0.007), (0.038, 0.037, 0.006), (0.037, 0.035, 0.002), (0.036, 0.037, 0.004), (0.034, 0.034, -0.002), (0.028, 0.027, -0.006f32)];
        let at = |v: f32| {
            let t = v.clamp(0.0, 0.9999) * (shape.len() - 1) as f32;
            let (a, b, k) = (shape[t as usize], shape[t as usize + 1], ease(t.fract()));
            (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k, a.2 + (b.2 - a.2) * k)
        };
        let rock = rgb(0x8d8676);
        self.surface(
            32,
            34,
            BODY,
            |u, v| {
                let (w, d, z) = at((v * 1.06).min(1.0));
                let (s, c) = (u * TAU).sin_cos();
                // Squarish, and closed over at the top.
                let soft = |x: f32| x.signum() * x.abs().powf(0.72);
                let cap = (1.0 - ((v - 0.94).max(0.0) / 0.06).powi(2)).max(0.0).sqrt();
                let y = -0.03 + 0.225 * v.min(0.97);
                (vec3(soft(c) * w * cap, y, z + soft(s) * d * cap), vec3(0.0, y - 0.01, z))
            },
            |u, v, n| if n.y > 0.5 && noise(u * 7.0, v * 5.0 + 2.0) > 0.5 { rgb(0x7d8a52) } else { worn(rock, u, v * 1.6) },
        );
        let plain = |_: f32, _: f32, _: Vec3| rock;
        // Heavy brow, long nose, thin lips and long ears.
        self.tube(8, 8, BODY, |v| vec3((v - 0.5) * 0.062, 0.146 - 0.004 * (v * 2.0 - 1.0).powi(2), 0.034), |v| 0.0085 * bulge(v, 0.3) + 0.001, plain);
        self.tube(8, 8, BODY, |v| vec3(0.0, 0.142 - 0.048 * v, 0.036 + 0.010 * v), |v| 0.0060 + 0.0060 * v * v, plain);
        for (y, r) in [(0.080, 0.0050), (0.071, 0.0056)] {
            self.tube(6, 8, BODY, |v| vec3((v - 0.5) * 0.034, y, 0.041), |v| r * bulge(v, 0.4) + 0.0005, plain);
        }
        for x in [-1.0, 1.0f32] {
            self.ball(vec3(x * 0.016, 0.131, 0.035), vec3(0.0095, 0.0060, 0.0040), 10, BODY, rgb(0x3f3a30));
            self.tube(6, 8, BODY, |v| vec3(x * 0.039, 0.140 - 0.058 * v, 0.0), |v| 0.0065 * bulge(v, 0.4) + 0.001, plain);
        }
    }

    pub(super) fn shipwreck(&mut self) {
        let (oak, dark) = (rgb(0x7a5a3a), rgb(0x3a2a1c));
        let first = self.v.len();
        let beam = |x: f32| 0.050 * (1.0 - (x * 1.02).abs().powf(2.6)).max(0.0).sqrt() * if x > 0.0 { 1.0 - 0.25 * x } else { 1.0 };
        let deck = |x: f32| 0.052 + 0.030 * x * x + if x < -0.6 { 0.022 } else { 0.0 };
        self.surface(
            28,
            44,
            BODY,
            |u, v| {
                // From one rail, under the keel, to the other.
                let x = v * 2.0 - 1.0;
                let (s, c) = (u * PI).sin_cos();
                let top = deck(x);
                (vec3(x * 0.150, top - s.max(0.0).powf(0.7) * (top + 0.012 - 0.030 * x.powi(4)), -c * beam(x)), vec3(x * 0.12, top, 0.0))
            },
            |u, v, _| {
                let plank = (u * 15.0).fract() < 0.13 || (v * 9.0 + (u * 15.0).floor() * 0.37).fract() < 0.025;
                let hole = ((v - 0.62) / 0.085).hypot((u - 0.76) / 0.13) < 0.85 + 0.35 * noise(u * 30.0, v * 40.0);
                if hole {
                    rgb(0x1c1712)
                } else if plank {
                    dark
                } else {
                    worn(oak, u * 3.0, v * 3.0)
                }
            },
        );
        // The deck, a little below the rail.
        self.surface(
            6,
            24,
            BODY,
            |u, v| {
                let x = v * 1.9 - 0.95;
                (vec3(x * 0.150, deck(x) - 0.010, (u * 2.0 - 1.0) * beam(x) * 0.96), vec3(x * 0.150, deck(x) - 0.1, 0.0))
            },
            |u, v, _| if (u * 9.0).fract() < 0.15 { dark } else { worn(rgb(0x8d6f4a), u, v * 5.0) },
        );
        let wood = |u: f32, v: f32, _: Vec3| worn(rgb(0x7d6040), u * 2.0, v * 3.0);
        // One mast whole, one snapped, the bowsprit and a yard.
        self.tube(7, 8, BODY, |v| vec3(-0.030, 0.040 + 0.125 * v, 0.0), |v| 0.0052 * (1.2 - v * 0.6), wood);
        self.tube(7, 5, BODY, |v| vec3(0.062, 0.040 + 0.048 * v, 0.0), |v| 0.0050 * (1.1 - v * 0.2), wood);
        self.tube(7, 6, BODY, |v| vec3(0.062 + 0.012 * v, 0.090 - 0.055 * v, 0.004 + 0.085 * v), |v| 0.0044 * (1.1 - v * 0.5), wood);
        self.tube(6, 5, BODY, |v| vec3(0.135 + 0.058 * v, 0.078 + 0.030 * v, 0.0), |v| 0.0046 * (1.1 - v * 0.6), wood);
        self.tube(6, 5, BODY, |v| vec3(-0.030, 0.138 + 0.004 * v, -0.050 + 0.100 * v), |_| 0.0030, wood);
        // What is left of a sail.
        self.surface(
            14,
            10,
            BODY,
            |u, v| {
                let torn = 1.0 - 0.55 * noise(u * 6.0 + 2.0, 3.0) * v;
                let y = 0.138 - 0.070 * v * torn;
                (vec3(-0.026 + 0.018 * (v * 2.4).sin(), y, -0.044 + 0.088 * u), vec3(-0.2, y, 0.0))
            },
            |u, v, _| worn(rgb(0xcdbf9c), u, v),
        );
        // Shrouds to the mast.
        for z in [-1.0, 1.0f32] {
            for k in 0..3 {
                let from = vec3(-0.055 + k as f32 * 0.025, 0.052, z * 0.046);
                self.tube(4, 2, BODY, |v| from.lerp(vec3(-0.030, 0.150, 0.0), v), |_| 0.0009, |_, _, _| dark);
            }
        }
        // She lies over on her side, bow up.
        self.tilt(first, 0.14, 0.30);
    }

    pub(super) fn temple(&mut self) {
        for (i, (w, d)) in [(0.112, 0.082), (0.104, 0.074), (0.096, 0.066)].into_iter().enumerate() {
            self.brick(vec3(0.0, -0.012 + i as f32 * 0.010, 0.0), vec3(w, 0.014, d), MARBLE * (0.90 + 0.04 * i as f32));
        }
        let flutes = |u: f32, v: f32| worn(if (u * 12.0).fract() < 0.35 { MARBLE * 0.78 } else { MARBLE }, u, v);
        let spots = [(-0.078, 0.048), (-0.026, 0.048), (0.026, 0.048), (0.078, 0.048), (-0.078, -0.048), (-0.026, -0.048), (0.026, -0.048), (0.078, -0.048), (-0.078, 0.0), (0.078, 0.0f32)];
        for (i, (x, z)) in spots.into_iter().enumerate() {
            // Two have fallen.
            let h = [0.082, 0.082, 0.082, 0.082, 0.082, 0.082, 0.030, 0.046, 0.082, 0.082][i];
            let first = self.v.len();
            let r = 0.0105;
            self.lathe(16, &[(r * 1.35, 0.0), (r * 1.35, 0.005), (r, 0.008), (r * 0.86, h - 0.008), (r * 1.3, h - 0.003), (r * 1.3, h), (0.0, h)], BODY, |u, y| flutes(u, y * 20.0));
            self.shift(first, vec3(x, 0.020, z));
        }
        // What still stands of the roof: the front, and half of the sides.
        self.brick(vec3(0.0, 0.108, 0.048), vec3(0.094, 0.0075, 0.014), MARBLE * 0.96);
        self.brick(vec3(-0.078, 0.108, -0.004), vec3(0.014, 0.0075, 0.058), MARBLE * 0.92);
        self.brick(vec3(-0.052, 0.108, -0.048), vec3(0.040, 0.0075, 0.014), MARBLE * 0.92);
        for z in [0.036, 0.061f32] {
            let n = Vec3::Z * if z > 0.05 { 1.0 } else { -1.0 };
            let [a, b, c] = [vec3(-0.100, 0.1155, z), vec3(0.100, 0.1155, z), vec3(0.0, 0.158, z)].map(|p| self.vert(p, n, MARBLE * 0.86, &BODY));
            self.tri(a, b, c);
        }
        for x in [-1.0, 1.0f32] {
            let n = vec3(x * 0.39, 0.92, 0.0);
            let k = [vec3(x * 0.102, 0.1155, 0.032), vec3(x * 0.102, 0.1155, 0.065), vec3(0.0, 0.160, 0.065), vec3(0.0, 0.160, 0.032)].map(|p| self.vert(p, n, MARBLE * 1.02, &BODY));
            self.tri(k[0], k[1], k[2]);
            self.tri(k[0], k[2], k[3]);
        }
        // A drum from a fallen column.
        self.tube(14, 4, BODY, |v| vec3(0.050 + 0.030 * v, 0.030, -0.005 - 0.020 * v), |_| 0.0095, |u, v, _| flutes(u, v));
    }

    fn jar(&mut self, s: f32) -> usize {
        let first = self.v.len();
        let clay = rgb(0xb9714a);
        let outline = [(0.004, 0.0), (0.010, 0.006), (0.024, 0.030), (0.033, 0.058), (0.030, 0.078), (0.014, 0.092), (0.011, 0.108), (0.015, 0.114), (0.012, 0.1145), (0.006, 0.100)].map(|(r, y): (f32, f32)| (r * s, y * s));
        self.lathe(26, &outline, BODY, |u, y| {
            let t = y / s;
            if (0.060..0.074).contains(&t) {
                if (u * 16.0).fract() < 0.5 { rgb(0x2f2620) } else { rgb(0xd9b48a) }
            } else if (0.044..0.048).contains(&t) {
                rgb(0x2f2620)
            } else {
                worn(clay, u, t * 20.0)
            }
        });
        for x in [-1.0, 1.0f32] {
            self.tube(6, 10, BODY, |v| vec3(x * (0.012 + 0.018 * (v * PI).sin()) * s, (0.106 - 0.030 * v) * s, 0.0), |_| 0.0030 * s, |_, _, _| clay * 0.92);
        }
        first
    }
    pub(super) fn amphora(&mut self) {
        let first = self.jar(0.95);
        self.tilt(first, 1.25, 0.15);
        self.shift(first, vec3(0.052, 0.012, 0.004));
        let first = self.jar(0.62);
        self.tilt(first, -0.16, 0.08);
        self.shift(first, vec3(-0.020, -0.012, -0.034));
        for (x, z, r) in [(0.030, 0.046, 0.7), (0.050, 0.036, 0.4), (-0.030, 0.034, 2.0f32)] {
            let first = self.v.len();
            self.ball(Vec3::ZERO, vec3(0.011, 0.0025, 0.008), 6, BODY, rgb(0xb9714a));
            self.tilt(first, r * 0.4, 0.1);
            self.shift(first, vec3(x, 0.003, z));
        }
    }

    pub(super) fn anchor(&mut self) {
        let iron = |u: f32, v: f32, _: Vec3| rgb(0x4f4a44).lerp(rgb(0x8f5a38), ease(noise(u * 6.0 + 4.0, v * 12.0)));
        let first = self.v.len();
        self.tube(8, 12, BODY, |v| Vec3::Y * 0.145 * v, |v| 0.0085 - 0.002 * v, iron);
        let arc = |v: f32| {
            let a = (v - 0.5) * 2.3;
            vec3(a.sin() * 0.062, 0.062 - a.cos() * 0.062, 0.0)
        };
        self.tube(8, 18, BODY, arc, |v| 0.0088 * bulge(v, 0.4) + 0.001, iron);
        for x in [-1.0, 1.0f32] {
            self.leaf(vec3(x * 0.048, 0.022, 0.0), vec3(x * 0.016, 0.034, 0.0), Vec3::Z, 0.015, 0.0, Part { finish: PLAIN, ..BODY }, (rgb(0x5a524a), rgb(0x6b5a4a)));
        }
        // The wooden stock, crossways, and the ring.
        self.tube(7, 6, BODY, |v| vec3(0.0, 0.128, (v - 0.5) * 0.115), |v| 0.0085 * bulge(v, 0.35) + 0.001, |u, v, _| worn(rgb(0x7d6040), u, v * 3.0));
        self.tube(6, 18, BODY, |v| vec3((v * TAU).sin() * 0.013, 0.158 + (v * TAU).cos() * 0.013, 0.0), |_| 0.0026, iron);
        self.tilt(first, 0.42, -0.30);
        self.shift(first, vec3(0.020, -0.004, 0.0));
        // A length of chain, trailing off.
        for i in 0..9 {
            let t = i as f32 / 8.0;
            let first = self.v.len();
            self.tube(5, 10, BODY, |v| vec3((v * TAU).sin() * 0.0095, 0.0, (v * TAU).cos() * 0.0055), |_| 0.0020, iron);
            self.tilt(first, 0.0, if i % 2 == 0 { 0.2 } else { 1.2 });
            self.shift(first, vec3(-0.044 + 0.098 * t, 0.004 + 0.003 * (i % 2) as f32, 0.046 + 0.016 * (t * 7.0).sin()));
        }
    }

    pub(super) fn diving_bell(&mut self) {
        let shine = Part { finish: SMOOTH, ..BODY };
        // Three weights hold it just off the ground.
        for i in 0..3 {
            let (s, c) = (i as f32 * TAU / 3.0 + 0.5).sin_cos();
            self.tube(6, 2, BODY, |v| vec3(c * 0.062, 0.004 + 0.028 * v, s * 0.062), |_| 0.0030, |_, _, _| rgb(0x4f4a44));
            self.ball(vec3(c * 0.062, 0.004, s * 0.062), vec3(0.013, 0.011, 0.013), 10, BODY, rgb(0x5a544c));
        }
        let outline = [(0.052, 0.022), (0.068, 0.022), (0.069, 0.030), (0.063, 0.034), (0.056, 0.070), (0.047, 0.100), (0.034, 0.116), (0.016, 0.123), (0.0, 0.124)];
        self.lathe(40, &outline, shine, |u, y| {
            let hoop = (0.060..0.066).contains(&y) || (0.094..0.099).contains(&y);
            let rivet = (0.034..0.040).contains(&y) && (u * 30.0).fract() < 0.4;
            let green = ease(noise(u * 14.0 + 2.0, y * 60.0) * 1.6 - 0.6);
            if hoop || rivet { BRASS * 0.75 } else { BRASS.lerp(rgb(0x7f9a86), green * 0.7) }
        });
        for i in 0..4 {
            let (s, c) = (i as f32 * TAU / 4.0 + 0.2).sin_cos();
            let at = vec3(c * 0.053, 0.081, s * 0.053);
            self.ball(at, Vec3::splat(0.0135), 12, shine, BRASS * 0.85);
            self.ball(at + vec3(c, 0.0, s) * 0.005, Vec3::splat(0.0108), 12, Part { finish: WINDOW, ..BODY }, rgb(0x32474a));
        }
        self.tube(6, 16, shine, |v| vec3((v * TAU).sin() * 0.010, 0.133 + (v * TAU).cos() * 0.010, 0.0), |_| 0.0024, |_, _, _| BRASS * 0.8);
    }

    pub(super) fn lighthouse(&mut self) {
        self.pebble(vec3(0.0, -0.012, 0.0), vec3(0.085, 0.030, 0.080), 12.0, rgb(0x857f72));
        self.pebble(vec3(0.052, 0.004, 0.034), vec3(0.026, 0.020, 0.024), 5.0, rgb(0x9a9080));
        let (white, red) = (rgb(0xe9e2cf), rgb(0xa8473a));
        // Many rings, so that the painted spiral has somewhere to go.
        let mut outline: Vec<(f32, f32)> = (0..=24).map(|i| i as f32 / 24.0).map(|t| (0.042 - 0.016 * t.powf(0.8), 0.008 + 0.152 * t)).collect();
        outline.extend([(0.037, 0.168), (0.037, 0.173), (0.0, 0.173)]);
        self.lathe(40, &outline, BODY, |u, y| worn(if y < 0.162 && ((u + y * 7.0) * 2.0).fract() < 0.42 { red } else { white }, u * 2.0, y * 24.0));
        self.ball(vec3(0.0, 0.026, 0.037), vec3(0.0095, 0.018, 0.006), 10, BODY, rgb(0x4a3626));
        for (y, a) in [(0.066, 0.5), (0.100, -0.4), (0.134, 0.4f32)] {
            self.ball(vec3(a.sin(), 0.0, a.cos()) * (0.044 - y * 0.10) + Vec3::Y * y, vec3(0.0055, 0.0080, 0.0055), 8, Part { finish: WINDOW, ..BODY }, rgb(0x3b4a56));
        }
        // Railings round the lantern room.
        let iron = |_: f32, _: f32, _: Vec3| rgb(0x3a352e);
        for i in 0..14 {
            let (s, c) = (i as f32 / 14.0 * TAU).sin_cos();
            self.tube(4, 1, BODY, |v| vec3(c * 0.034, 0.172 + 0.013 * v, s * 0.034), |_| 0.0011, iron);
        }
        self.tube(4, 28, BODY, |v| vec3((v * TAU).sin() * 0.034, 0.186, (v * TAU).cos() * 0.034), |_| 0.0012, iron);
        self.lathe(16, &[(0.0185, 0.172), (0.0185, 0.204)], Part { finish: WINDOW, ..BODY }, |_, _| rgb(0x8fa6a4));
        self.lathe(16, &[(0.025, 0.203), (0.019, 0.216), (0.007, 0.228), (0.0, 0.230)], BODY, |u, _| if (u * 8.0).fract() < 0.5 { red } else { red * 0.85 });
        self.ball(vec3(0.0, 0.234, 0.0), Vec3::splat(0.0045), 8, BODY, BRASS);
    }

    pub(super) fn stones(&mut self) {
        let spot = |i: f32| {
            let (s, c) = (i / 8.0 * TAU + 0.2).sin_cos();
            vec3(c * 0.112, 0.0, s * 0.112)
        };
        let skin = |u: f32, v: f32, n: Vec3| if n.y > 0.5 { rgb(0x828a5c) } else { worn(STONE, u * 2.0, v * 3.0) };
        for (i, tall) in [0.050, 0.050, 0.050, 0.034, 0.048, 0.048, 0.020, 0.046f32].into_iter().enumerate() {
            let first = self.v.len();
            let seed = i as f32 * 7.3;
            self.surface(
                16,
                14,
                BODY,
                |u, v| {
                    let d = dir(u, v);
                    let soft = |x: f32| x.signum() * x.abs().powf(0.55);
                    let bump = 1.0 + 0.16 * (noise(d.x * 2.0 + seed + 4.0, d.y * 2.0 + d.z + 4.0) - 0.5);
                    (vec3(soft(d.x) * 0.019, soft(d.y) * (tall + 0.010), soft(d.z) * 0.012) * bump, Vec3::ZERO)
                },
                |u, v, n| skin(u + seed, v, n),
            );
            let foot = spot(i as f32);
            self.spin(first, Quat::from_rotation_y(PI / 2.0 - foot.z.atan2(foot.x)));
            self.shift(first, foot + Vec3::Y * (tall - 0.004));
        }
        // Lintels across the ones that still match.
        for i in [0.5, 1.5, 4.5f32] {
            let (a, b) = (spot(i - 0.5), spot(i + 0.5));
            let y = if i < 4.0 { 0.104 } else { 0.100 };
            self.tube(8, 8, BODY, |v| a.lerp(b, v * 1.16 - 0.08) + Vec3::Y * y, |v| 0.0120 * bulge(v, 0.18) + 0.0005, |u, v, n| skin(u, v, n));
        }
        self.pebble(vec3(0.0, 0.006, 0.0), vec3(0.030, 0.012, 0.020), 3.0, STONE * 0.95);
    }

    pub(super) fn pyramid(&mut self) {
        let sand = rgb(0xcdb382);
        for i in 0..11 {
            let w = 0.092 * (1.0 - i as f32 / 11.0) + 0.006;
            let y = -0.018 + i as f32 * 0.0125;
            // The old casing still clings to the peak.
            let c = if i > 8 { rgb(0xe9dfc4) } else { sand * (0.92 + 0.12 * noise(i as f32 * 3.1, 2.0)) };
            self.brick(vec3(0.0, y, 0.0), vec3(w, 0.0066, w), c);
            for k in 0..if i < 8 { 4 } else { 0 } {
                // A few blocks have worked loose.
                let x = (noise(i as f32 * 5.3, k as f32 * 3.7) - 0.5) * 1.5 * w;
                let side = [vec3(x, y, w), vec3(w, y, x), vec3(x, y, -w), vec3(-w, y, x)][k];
                self.brick(side, Vec3::splat(0.0060), sand * (0.80 + 0.2 * noise(k as f32 * 7.0, i as f32)));
            }
        }
        self.brick(vec3(0.0, 0.006, 0.090), vec3(0.016, 0.018, 0.010), sand * 0.9);
        self.brick(vec3(0.0, 0.003, 0.0965), vec3(0.0085, 0.014, 0.005), rgb(0x2f2418));
        self.ball(vec3(0.078, 0.004, 0.084), vec3(0.010, 0.009, 0.010), 8, BODY, sand * 0.85);
    }

    pub(super) fn armillary(&mut self) {
        let shine = Part { finish: SMOOTH, ..BODY };
        let brass = |_: f32, v: f32, _: Vec3| if (v * 36.0).fract() < 0.18 { BRASS * 0.55 } else { BRASS };
        self.lathe(30, &[(0.052, -0.012), (0.052, 0.006), (0.044, 0.012), (0.020, 0.018), (0.009, 0.030), (0.013, 0.038), (0.007, 0.046), (0.007, 0.056), (0.0, 0.056)], shine, |_, y| if y < 0.013 { rgb(0x6b4630) } else { BRASS });
        let mid = vec3(0.0, 0.115, 0.0);
        let r = 0.056;
        let tip = 0.41f32;
        // Horizon and meridian, then the sky's own equator, tropics and ecliptic.
        for (roll, pitch, r, up, thick) in [
            (PI / 2.0, 0.0, r * 1.06, 0.0, 0.0030),
            (0.0, 0.0, r * 1.04, 0.0, 0.0030),
            (0.0, tip, r, 0.0, 0.0022),
            (0.0, tip, r * 0.91, r * 0.40, 0.0017),
            (0.0, tip, r * 0.91, -r * 0.40, 0.0017),
            (PI / 2.0, tip, r * 0.98, 0.0, 0.0017),
            (0.41, tip + 0.2, r * 0.97, 0.0, 0.0028),
        ] {
            let first = self.v.len();
            self.tube(6, 48, shine, |v| vec3((v * TAU).sin() * r, up, (v * TAU).cos() * r), |_| thick, brass);
            self.tilt(first, roll, pitch);
            self.shift(first, mid);
        }
        let axis = vec3(0.0, tip.cos(), tip.sin());
        self.tube(5, 3, shine, |v| mid + axis * r * (v * 2.3 - 1.15), |_| 0.0014, brass);
        self.ball(mid, Vec3::splat(0.0125), 16, shine, rgb(0x5f7f86));
        self.ball(mid + vec3(0.030, 0.012, 0.010), Vec3::splat(0.0050), 10, shine, rgb(0xd9b25a));
    }
}
