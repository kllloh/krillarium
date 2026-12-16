//! Models for each kind of plant. Positions are measured from its root.

use super::*;
use crate::species::Form;

fn out(a: f32) -> Vec3 {
    vec3(a.cos(), 0.0, a.sin())
}

impl Mesh {
    /// A plant on the bank. `size` is about 0.65 to 1.
    pub(super) fn bank_plant(&mut self, form: Form, root: Vec3, rank: f32, size: f32, k: usize, rng: &mut Rng) {
        let part = Part { params: [FERN, rank, 0.006, 0.0], ..Part::new(root, FERN, rank, LEAFY) };
        let stalk = Part { finish: PLAIN, ..part };
        match form {
            Form::Hosta => {
                let (dark, light) = (rgb(0x3c6b45), rgb(0x8fae62));
                for n in 0..13 {
                    let d = out(n as f32 * 2.4 + size * 7.0);
                    let l = 0.085 * size * rng.range(0.8, 1.15) * if n < 5 { 0.75 } else { 1.0 };
                    let rise = if n < 5 { 0.075 } else { 0.045 } * size;
                    let from = d * l * 0.45 + Vec3::Y * rise;
                    self.tube(4, 4, stalk, |v| d * l * 0.45 * v * v + Vec3::Y * rise * v, |_| 0.0022, |_, _, _| light);
                    self.leaf(from, d * l + Vec3::Y * l * 0.40, Vec3::Y, l * 0.36, 0.55, part, (dark, light));
                }
                // A spike of pale bells.
                let h = 0.14 * size;
                self.tube(4, 4, stalk, |v| Vec3::Y * h * v, |_| 0.0020, |_, _, _| light);
                for n in 0..9 {
                    let d = out(n as f32 * 2.4);
                    self.bell(Vec3::Y * h * (0.62 + n as f32 * 0.045), d * 0.013 - Vec3::Y * 0.010, 0.0050, stalk, rgb(0xdcd3e6), rgb(0xf4f0f2));
                }
            }
            Form::Horsetail => {
                let (dark, light) = (rgb(0x3f7048), rgb(0x83a95c));
                for n in 0..4 {
                    let foot = out(n as f32 * 1.9 + size * 5.0) * 0.026 * (n as f32 * 0.5).min(1.0);
                    let h = 0.21 * size * [1.0, 0.8, 0.66, 0.9][n];
                    self.tube(6, 12, stalk, |v| foot + Vec3::Y * h * v, |v| 0.0040 * (1.1 - v), |_, v, _| if (v * 9.0).fract() < 0.16 { rgb(0x4a3a2a) } else { light });
                    for w in 1..8 {
                        let t = w as f32 / 9.0 + 0.10;
                        let l = 0.052 * size * (1.05 - t);
                        for i in 0..8 {
                            let d = out(i as f32 / 8.0 * TAU + w as f32 * 0.4);
                            self.leaf(foot + Vec3::Y * h * t, d * l + Vec3::Y * l * 0.55, Vec3::Y, 0.0014, -0.25, part, (dark, light));
                        }
                    }
                }
            }
            Form::Foxglove => {
                let (dark, light) = (rgb(0x3f6a42), rgb(0x8aa860));
                for n in 0..8 {
                    let d = out(n as f32 * 2.4 + size);
                    let l = 0.080 * size * rng.range(0.8, 1.1);
                    self.leaf(d * 0.008, d * l + Vec3::Y * l * 0.45, Vec3::Y, l * 0.25, 0.5, part, (dark, light));
                }
                let h = 0.26 * size;
                let bend = out(size * 30.0) * 0.016;
                let at = |v: f32| Vec3::Y * h * v + bend * v * v;
                self.tube(5, 6, stalk, at, |v| 0.0036 * (1.15 - v), |_, _, _| rgb(0x7f9c58));
                let hue = [(rgb(0x8e3f72), rgb(0xd9a3c4)), (rgb(0xb98aa8), rgb(0xf0e2e2)), (rgb(0x7a3f86), rgb(0xcda6d6))][k % 3];
                for n in 0..18 {
                    let t = 0.34 + n as f32 * 0.036;
                    let d = out(n as f32 * 2.4 + 0.4);
                    let l = 0.026 * (1.25 - t);
                    self.bell(at(t), d * l - Vec3::Y * l * 0.75, l * 0.36, stalk, hue.0, hue.1);
                }
            }
            Form::Pitcher => {
                for n in 0..7 {
                    let d = out(n as f32 * 2.4 + size * 3.0);
                    let l = 0.115 * size * [1.0, 0.85, 0.7][n % 3];
                    let at = |v: f32| d * l * (0.45 * v + 0.25 * (v * PI).sin()) + Vec3::Y * l * v;
                    let veins = |u: f32, v: f32| {
                        let vein = (u * 9.0).fract() < 0.22 || (v * 7.0 + u * 2.0).fract() < 0.14;
                        rgb(0x8f9c55).lerp(rgb(0x8c3a3a), if vein { 0.85 } else { v * 0.35 })
                    };
                    self.tube(10, 9, stalk, at, |v| l * (0.045 + 0.12 * (v * 2.6).sin().max(0.0).powf(1.5) + 0.2 * (v - 0.9).max(0.0)), |u, v, _| veins(u, v));
                    // The lid stands up behind the mouth.
                    self.leaf(at(1.0) + d * l * 0.06, (Vec3::Y + d * 0.25) * l * 0.28, -d, l * 0.16, 0.1, part, (rgb(0x9a4a40), rgb(0xa9a860)));
                }
                // One nodding flower.
                let h = 0.15 * size;
                let way = out(size * 9.0);
                self.tube(4, 8, stalk, |v| Vec3::Y * h * (v * 1.25).min(1.0) + way * 0.06 * (v - 0.7).max(0.0) - Vec3::Y * 0.13 * (v - 0.85).max(0.0), |_| 0.0019, |_, _, _| rgb(0x8c5a48));
                let head = Vec3::Y * (h - 0.020) + way * 0.018;
                for n in 0..5 {
                    let d = out(n as f32 * TAU / 5.0);
                    self.leaf(head, d * 0.016 - Vec3::Y * 0.012, Vec3::Y, 0.0075, 0.3, part, (rgb(0x7a2f38), rgb(0xb4525a)));
                }
            }
            Form::Aloe => {
                for n in 0..15 {
                    let d = out(n as f32 * 2.4 + size);
                    let inner = n as f32 / 15.0;
                    let l = 0.115 * size * (1.0 - 0.25 * inner);
                    let way = d * (0.75 - 0.55 * inner) + Vec3::Y * (0.55 + 0.45 * inner);
                    self.tube(6, 7, stalk, |v| way * l * v + Vec3::Y * l * 0.18 * v * v + d * 0.006, |v| 0.0095 * size * (1.0 - v).powf(0.7) + 0.0004, |u, v, _| {
                        let spot = noise(u * 9.0 + n as f32, v * 14.0) > 0.68;
                        rgb(0x55835f).lerp(rgb(0xa9b98a), if spot { 0.8 } else { v * 0.3 })
                    });
                }
            }
            _ => self.fern(part, size, k, rng),
        }
    }

    /// A little bell flower hanging from `from`.
    fn bell(&mut self, from: Vec3, along: Vec3, r: f32, part: Part, skin: Vec3, mouth: Vec3) {
        self.tube(7, 4, part, |v| from + along * v, |v| r * (0.35 + 0.75 * (v * 1.7).sin().max(0.0) + 0.35 * v * v * v), |_, v, _| skin.lerp(mouth, (v * 1.5 - 0.6).clamp(0.0, 1.0)));
    }

    fn fern(&mut self, part: Part, size: f32, k: usize, rng: &mut Rng) {
        let (dark, light) = (rgb(0x35633f), rgb([0x86a552, 0x6f9a55, 0x9aac56][k % 3]));
        let fronds = 9;
        for n in 0..fronds {
            let a = (n as f32 + rng.range(-0.2, 0.2)) / fronds as f32 * TAU + size * 9.0;
            let out = out(a);
            let len = 0.205 * size * [1.0, 0.78, 0.9][n % 3];
            let lift = rng.range(0.85, 1.15);
            let at = |p: f32| out * len * p * 0.92 + Vec3::Y * len * lift * (1.75 * p - 1.35 * p * p);
            self.tube(4, 7, Part { finish: PLAIN, ..part }, at, |p| len * 0.022 * (1.1 - p), |_, p, _| rgb(0x6b5233).lerp(light, p * 0.8));
            let pairs = 11;
            for i in 1..=pairs {
                let p = i as f32 / (pairs as f32 + 0.4);
                let ahead = (at(p + 0.03) - at(p - 0.03)).normalize();
                let side = ahead.cross(Vec3::Y).normalize();
                let up = side.cross(ahead);
                let l = len * (0.36 * (1.0 - p).powf(0.75) + 0.05) * (p * 6.0).min(1.0);
                for s in [-1.0, 1.0] {
                    let tint = dark.lerp(light, 0.25 + 0.6 * p);
                    self.leaf(at(p), (side * s * 0.90 + ahead * 0.42) * l, up, l * 0.17, 0.20, part, (tint, light));
                }
            }
            self.leaf(at(0.94), (at(1.0) - at(0.94)).normalize() * len * 0.16, Vec3::Y, len * 0.04, 0.2, part, (light, light));
        }
    }

    /// A plant in the pond or at its edge.
    pub(super) fn pond_plant(&mut self, form: Form, root: Vec3, rank: f32, size: f32, k: usize, rng: &mut Rng) {
        let tall = 0.40 * size;
        let turn = rng.f() * TAU;
        let part = |p: f32| Part { params: [WEED, rank, 0.004 + 0.022 * p * p, 0.0], ..Part::new(root, WEED, rank, LEAFY) };
        match form {
            Form::Ribbon => {
                for n in 0..8 {
                    let a = n as f32 * 2.4 + turn;
                    let (d, side) = (out(a), out(a + 1.3) * 0.0062);
                    let h = tall * rng.range(0.75, 1.25);
                    let rows: Vec<[u16; 2]> = (0..=9)
                        .map(|i| {
                            let p = i as f32 / 9.0;
                            let mid = d * (0.010 + 0.035 * p * p) + Vec3::Y * h * p + side * (p * 9.0 + a).sin() * 0.9;
                            let w = side * (1.0 - p * p * 0.7);
                            let c = rgb(0x3f6f4c).lerp(rgb(0x9db865), p);
                            [-1.0, 1.0f32].map(|s| self.vert(mid + w * s, d + side * 20.0 * s, c, &Part { params: [WEED, rank, 0.004 + 0.024 * p * p, 0.2], ..part(p) }))
                        })
                        .collect();
                    for r in rows.windows(2) {
                        self.tri(r[0][0], r[0][1], r[1][0]);
                        self.tri(r[0][1], r[1][1], r[1][0]);
                    }
                }
            }
            Form::Hornwort => {
                let at = |p: f32| vec3((p * 5.0 + turn).sin() * 0.012, tall * p, (p * 4.0 + turn).cos() * 0.012);
                self.stem(at, tall, rgb(0x5b5a36), &part);
                for w in 1..16 {
                    let p = w as f32 / 16.0;
                    let l = 0.036 * size * (1.15 - 0.6 * p);
                    for i in 0..8 {
                        let d = out(i as f32 / 8.0 * TAU + w as f32 * 0.6);
                        self.leaf(at(p), d * l + Vec3::Y * l * 0.5, Vec3::Y, 0.0015, -0.35, part(p), (rgb(0x3c6a45), rgb([0x86a650, 0x9a8a4e][k % 2])));
                    }
                }
            }
            Form::Lily => {
                // The stem bends with the weeds, and the pads float.
                let at = |p: f32| vec3((p * 4.0 + turn).sin() * 0.010, tall * p * 1.3, 0.0);
                self.stem(at, tall * 1.3, rgb(0x7a5a48), &part);
                let pad = Part { params: [LILY, rank, 0.004, 0.0], ..Part::new(root, LILY, rank, PLAIN) };
                for n in 0..3 {
                    let mid = out(turn + n as f32 * 2.2) * [0.024, 0.052, 0.046][n];
                    let r = [0.048, 0.036, 0.028][n] * size;
                    let a = turn + n as f32 * 2.2;
                    let c = rgb([0x5f8a4e, 0x6f9455, 0x7d8f4e][n]);
                    let hub = self.vert(mid, Vec3::Y, c * 0.8, &pad);
                    let rim: Vec<u16> = (0..=22)
                        .map(|i| {
                            let b = a + 0.22 + i as f32 / 22.0 * (TAU - 0.44);
                            let tint = if i % 3 == 0 { c * 0.82 } else { c };
                            self.vert(mid + out(b) * r * (1.0 + 0.03 * (b * 7.0).sin()) + Vec3::Y * 0.003, Vec3::Y + out(b) * 0.25, tint, &pad)
                        })
                        .collect();
                    for w in rim.windows(2) {
                        self.tri(hub, w[0], w[1]);
                    }
                }
                if k % 3 != 0 {
                    let leafy = Part { finish: LEAFY, ..pad };
                    let head = out(turn + 0.8) * 0.012 + Vec3::Y * 0.004;
                    let petal = if k % 3 == 1 { (rgb(0xe9c4c4), rgb(0xfaf0ea)) } else { (rgb(0xe8e2c8), rgb(0xfffaf0)) };
                    for ring in 0..3 {
                        for i in 0..8 {
                            let d = out(i as f32 / 8.0 * TAU + ring as f32 * 0.39);
                            let up = 0.35 + ring as f32 * 0.55;
                            self.leaf(head, (d + Vec3::Y * up).normalize() * 0.026 * (1.0 - ring as f32 * 0.14), Vec3::Y, 0.0062, -0.15, leafy, petal);
                        }
                    }
                    self.ball(head + Vec3::Y * 0.010, Vec3::splat(0.0055), 8, pad, rgb(0xd9a53c));
                }
            }
            Form::Reed => {
                let part = Part { params: [REED, rank, 0.004, 0.0], ..Part::new(root, REED, rank, LEAFY) };
                for n in 0..7 {
                    let d = out(n as f32 * 2.4 + turn);
                    let h = 0.30 * size * rng.range(0.75, 1.1);
                    self.leaf(d * 0.008, Vec3::Y * h + d * h * 0.22, d, 0.0048, 0.10, part, (rgb(0x4f7448), rgb(0x9fae62)));
                }
                for n in 0..2 {
                    let d = out(turn + n as f32 * 2.6);
                    let h = 0.33 * size * [1.0, 0.82][n];
                    let at = |v: f32| d * 0.016 * v + Vec3::Y * h * v;
                    let body = Part { finish: PLAIN, ..part };
                    self.tube(5, 4, body, at, |_| 0.0020, |_, _, _| rgb(0x8a9a58));
                    self.tube(9, 8, body, |v| at(0.74 + 0.18 * v), |v| 0.0082 * (v * PI).sin().max(0.0).powf(0.3) + 0.0004, |u, v, _| rgb(0x5f3f28) * (0.85 + 0.3 * noise(u * 30.0, v * 30.0)));
                }
            }
            _ => {
                let (dark, light) = [(rgb(0x3a6a4c), rgb(0x8cae66)), (rgb(0x4a7444), rgb(0xa8b460)), (rgb(0x7a4148), rgb(0xc98a70))][if k % 7 == 3 { 2 } else { k % 2 }];
                let lean = rng.range(0.0, 0.05);
                let at = |p: f32| vec3(turn.cos() * lean * p + (p * 7.0 + turn).sin() * 0.010, tall * p, turn.sin() * lean * p + (p * 6.0).cos() * 0.010);
                self.stem(at, tall, dark, &part);
                for i in 1..=15 {
                    let p = i as f32 / 15.0;
                    let a = i as f32 * 2.4 + turn;
                    let l = 0.062 * size * (1.15 - 0.55 * p);
                    let along = vec3(a.cos(), 0.75 + p * 0.7, a.sin()).normalize() * l;
                    self.leaf(at(p), along, vec3(-a.cos(), 0.9, -a.sin()), l * 0.20, 0.30, part(p), (dark.lerp(light, 0.3 + p * 0.3), light));
                }
            }
        }
    }

    /// A stem cut in pieces, so that each sways by its own height.
    fn stem(&mut self, at: impl Fn(f32) -> Vec3, tall: f32, color: Vec3, part: &impl Fn(f32) -> Part) {
        for s in 0..6 {
            let (a, b) = (s as f32 / 6.0, (s + 1) as f32 / 6.0);
            let first = self.v.len();
            self.tube(4, 1, Part { finish: PLAIN, ..part(0.0) }, |v| at(a + (b - a) * v), |_| 0.0030, |_, _, _| color);
            for v in &mut self.v[first..] {
                v.params[2] = part(v.pos[1] / tall).params[2];
            }
        }
    }

    /// A small flower in the moss, `h` high.
    pub(super) fn blossom(&mut self, form: Form, h: f32, a: f32, part: Part) {
        let solid = Part { finish: PLAIN, ..part };
        let way = out(a);
        let head = way * 0.010 + Vec3::Y * h;
        let (green, pale) = (rgb(0x4d7a48), rgb(0x93ae5e));
        self.tube(4, 3, solid, |v| way * 0.010 * v * v + Vec3::Y * h * v, |_| 0.0016, |_, _, _| green);
        for n in 0..3 {
            self.leaf(Vec3::Y * h * 0.08 * n as f32, (out(a + n as f32 * 2.1) + Vec3::Y * 0.7) * 0.016, Vec3::Y, 0.0042, 0.3, part, (green, pale));
        }
        // Tip the face a little so that blossoms read clearly.
        let face = (way * 0.45 + Vec3::Y).normalize();
        let x = face.cross(Vec3::X).normalize();
        let z = face.cross(x);
        let around = |i: usize, n: usize| {
            let (s, c) = (i as f32 / n as f32 * TAU + a).sin_cos();
            x * c + z * s
        };
        match form {
            Form::Daisy => {
                for i in 0..13 {
                    self.leaf(head, (around(i, 13) + face * 0.12) * 0.0175, face, 0.0030, 0.1, part, (rgb(0xf6ecdc), rgb(0xfffdf4)));
                }
                self.ball(head + face * 0.002, vec3(0.0062, 0.0048, 0.0062), 8, solid, rgb(0xd9a53c));
            }
            Form::Harebell => {
                for n in 0..3 {
                    let d = out(a + n as f32 * 2.1);
                    let from = Vec3::Y * h * (0.78 + 0.11 * n as f32) + way * 0.008;
                    self.bell(from + d * 0.008, d * 0.005 - Vec3::Y * 0.017, 0.0062, solid, rgb(0x6474a8), rgb(0xb4bcda));
                }
            }
            Form::Poppy => {
                for i in 0..4 {
                    self.leaf(head, (around(i, 4) + face * 0.75) * 0.0165, face, 0.0115, -0.15, part, (rgb(0x7a2a24), rgb(0xcf5638)));
                }
                self.ball(head + face * 0.005, Vec3::splat(0.0040), 7, solid, rgb(0x39402e));
            }
            Form::Violet => {
                let face = (way + Vec3::Y * 0.25).normalize();
                let x = face.cross(Vec3::Y).normalize();
                for (dx, dy, w) in [(-0.45, 0.9, 0.0062), (0.45, 0.9, 0.0062), (-0.95, -0.05, 0.0056), (0.95, -0.05, 0.0056), (0.0, -1.0, 0.0070f32)] {
                    self.leaf(head, (x * dx + Vec3::Y * dy + face * 0.15) * 0.0150, face, w, 0.1, part, (rgb(0xd9cfe0), rgb(0x6a4b86)));
                }
                self.ball(head + face * 0.002, Vec3::splat(0.0024), 6, solid, rgb(0xd9a53c));
            }
            _ => {
                for i in 0..5 {
                    self.leaf(head, (around(i, 5) + face * 0.45) * 0.0140, face, 0.0082, -0.1, part, (rgb(0xc9992c), rgb(0xf0cf5a)));
                }
                self.ball(head + face * 0.003, Vec3::splat(0.0038), 7, solid, rgb(0xa98a30));
            }
        }
    }
}
