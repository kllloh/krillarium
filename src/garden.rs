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
            Form::Cunjevoi => {
                let (dark, light) = (rgb(0x3c6b45), rgb(0x8fae62));
                for n in 0..11 {
                    let d = out(n as f32 * 2.4 + size * 7.0);
                    let l = 0.085 * size * rng.range(0.8, 1.15) * if n < 5 { 0.75 } else { 1.0 };
                    let rise = if n < 5 { 0.075 } else { 0.045 } * size;
                    let from = d * l * 0.45 + Vec3::Y * rise;
                    self.tube(4, 4, stalk, |v| d * l * 0.45 * v * v + Vec3::Y * rise * v, |_| 0.0022, |_, _, _| light);
                    self.leaf(from, d * l + Vec3::Y * l * 0.40, Vec3::Y, l * 0.44, 0.45, part, (dark, light));
                }
                // A pale hood round a cream spike.
                let h = 0.10 * size;
                let d = out(size * 11.0);
                self.tube(4, 4, stalk, |v| Vec3::Y * h * v + d * 0.012 * v, |_| 0.0024, |_, _, _| light);
                let foot = Vec3::Y * h + d * 0.012;
                self.tube(6, 5, stalk, |v| foot + Vec3::Y * 0.030 * v, |v| 0.0036 * (1.1 - v).powf(0.5), |_, _, _| rgb(0xf0dfa0));
                self.leaf(foot - d * 0.005, Vec3::Y * 0.046 - d * 0.004, d, 0.0130, -0.45, part, (rgb(0xb9c98a), rgb(0xe9ecc8)));
            }
            Form::KoalaFern => {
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
            Form::Heath => {
                // Wiry stems with small sharp leaves, hung with tubes.
                let (dark, light) = (rgb(0x3f6a42), rgb(0x7f9a58));
                let hue = [(rgb(0xc23f5e), rgb(0xf0a3b0)), (rgb(0xe3a9b6), rgb(0xfbeeee)), (rgb(0xa8304a), rgb(0xe58896))][k % 3];
                for s in 0..3 {
                    let h = 0.25 * size * [1.0, 0.78, 0.62][s];
                    let bend = out(size * 30.0 + s as f32 * 2.1) * [0.018, 0.045, 0.050][s];
                    let at = |v: f32| Vec3::Y * h * v + bend * v;
                    self.tube(5, 5, stalk, at, |v| 0.0028 * (1.2 - v), |_, _, _| rgb(0x7a6248));
                    for n in 0..26 {
                        let t = 0.08 + n as f32 * 0.036;
                        let d = out(n as f32 * 2.4 + s as f32);
                        self.leaf(at(t), (d + Vec3::Y * 0.7) * 0.0135, Vec3::Y, 0.0030, 0.1, part, (dark, light));
                    }
                    for n in 0..11 {
                        let t = 0.42 + n as f32 * 0.050;
                        let d = out(n as f32 * 2.4 + 0.4 + s as f32);
                        self.bell(at(t) + d * 0.004, d * 0.013 - Vec3::Y * 0.015, 0.0044, stalk, hue.0, hue.1);
                    }
                }
            }
            Form::Pitcher => {
                // Squat, ribbed jugs close to the ground, each with a lid.
                for n in 0..9 {
                    let d = out(n as f32 * 2.4 + size * 3.0);
                    let l = 0.058 * size * [1.0, 0.82, 0.66][n % 3];
                    let from = d * (0.012 + 0.0050 * n as f32);
                    let at = |v: f32| from + d * l * 0.32 * (v * PI * 0.8).sin() + Vec3::Y * l * v;
                    let (green, red) = (rgb(0x86a055), rgb(0x97323a));
                    self.tube(12, 9, stalk, at, |v| l * (0.10 + 0.25 * (v * 2.5 + 0.25).sin().max(0.0) + if v > 0.92 { 0.05 } else { 0.0 }), |u, v, _| {
                        if v > 0.90 { red * if (u * 12.0).fract() < 0.5 { 0.75 } else { 1.1 } } else { green.lerp(red, if (u * 4.0).fract() < 0.16 { 0.9 } else { 0.15 + 0.5 * v }) }
                    });
                    // The lid leans over the mouth, and has pale windows.
                    self.leaf(at(1.0) - d * l * 0.22, (Vec3::Y * 0.55 + d * 0.9) * l * 0.50, Vec3::Y, l * 0.26, -0.2, part, (red, rgb(0xf0d9c8)));
                }
                for n in 0..7 {
                    let d = out(n as f32 * 2.4 + size + 1.0);
                    self.leaf(d * 0.004, (d + Vec3::Y * 0.8) * 0.040 * size, Vec3::Y, 0.0085, 0.2, part, (rgb(0x4d7f4a), rgb(0x9dbb68)));
                }
            }
            Form::KangarooPaw => {
                for n in 0..13 {
                    let d = out(n as f32 * 2.4 + size);
                    let l = 0.115 * size * rng.range(0.8, 1.15);
                    self.leaf(d * 0.006, d * l * 0.55 + Vec3::Y * l, d, 0.0058, 0.35, part, (rgb(0x4d7350), rgb(0x93ab70)));
                }
                // Bare stems that fork, with a hand of furry flowers on each.
                let hue = [(rgb(0xb52a2e), rgb(0x6f9a48)), (rgb(0xc9502e), rgb(0xe0b24a)), (rgb(0x9a2438), rgb(0xd8706a))][k % 3];
                for s in 0..3 {
                    let lean = out(size * 21.0 + s as f32 * 2.1) * [0.020, 0.052, 0.060][s];
                    let h = 0.235 * size * [1.0, 0.84, 0.70][s];
                    let at = |v: f32| Vec3::Y * h * v + lean * v * v;
                    self.tube(5, 6, stalk, at, |v| 0.0028 * (1.2 - 0.5 * v), |_, _, _| hue.0 * 0.85);
                    for n in 0..7 {
                        let t = 0.76 + n as f32 * 0.040;
                        let d = (out(size * 21.0 + s as f32 * 2.1 + (n as f32 - 3.0) * 0.55) * 0.9 + Vec3::Y * 0.55).normalize();
                        let l = 0.031 * size;
                        self.tube(6, 5, stalk, |v| at(t) + d * l * v + Vec3::Y * l * 0.25 * v * v, |v| 0.0042 * (0.45 + 0.75 * v), |_, v, _| hue.0.lerp(hue.1, (v * 1.5 - 0.35).clamp(0.0, 1.0)));
                        let tip = at(t) + d * l + Vec3::Y * l * 0.25;
                        for i in 0..5 {
                            self.leaf(tip, (out(i as f32 * TAU / 5.0) + d * 0.6) * 0.0068, d, 0.0019, 0.2, part, (hue.1, rgb(0xe9e2a8)));
                        }
                    }
                }
            }
            _ => self.fern(part, size, k, rng),
        }
    }

    /// A small tree: the upper level. `size` is about 0.7 to 1.
    pub(super) fn tree(&mut self, form: Form, root: Vec3, rank: f32, size: f32, k: usize) {
        let mut rng = Rng::new(k as u64 * 77 + (size * 1e4) as u64);
        let rng = &mut rng;
        // The higher the leaf, the further it sways.
        let part = |sway: f32, finish: f32| Part { params: [FERN, rank, sway, 0.0], ..Part::new(root, FERN, rank, finish) };
        let turn = rng.f() * TAU;
        let lean = out(turn) * 0.030 * size;
        match form {
            Form::TreeFern => {
                let h = 0.30 * size;
                let trunk = |v: f32| Vec3::Y * h * v + lean * v * v;
                self.tube(10, 26, part(0.002, PLAIN), trunk, |v| (0.0165 - 0.004 * v) * size * (1.0 + 0.16 * (v * 26.0).fract()), |u, v, _| rgb(0x5b4634).lerp(rgb(0x80664a), noise(u * 14.0, v * 40.0)));
                for n in 0..15 {
                    let young = n >= 11;
                    let d = out(n as f32 * 2.4 + turn);
                    let len = if young { 0.090 } else { 0.185 } * size * rng.range(0.88, 1.08);
                    let rise = if young { 1.3 } else { 0.55 };
                    let at = |p: f32| trunk(1.0) + d * len * p + Vec3::Y * len * (rise * p - (rise + 0.42) * p * p * 0.8);
                    let (dark, light) = (rgb(0x3f7046), rgb(0x8fb25f));
                    self.tube(4, 6, part(0.006, PLAIN), at, |p| len * 0.018 * (1.1 - p), |_, p, _| rgb(0x6b5a38).lerp(light, p));
                    for i in 1..=12 {
                        let p = i as f32 / 12.5;
                        let ahead = (at(p + 0.03) - at(p - 0.03)).normalize();
                        let side = ahead.cross(Vec3::Y).normalize();
                        let l = len * 0.30 * (1.0 - p).powf(0.6) * (p * 5.0).min(1.0) + len * 0.03;
                        for s in [-1.0, 1.0] {
                            self.leaf(at(p), (side * s * 0.92 + ahead * 0.38) * l, side.cross(ahead), l * 0.17, 0.25, part(0.008, LEAFY), (dark.lerp(light, 0.4 * p), light));
                        }
                    }
                }
            }
            Form::GrassTree => {
                // A black trunk, a skirt of dead leaves, a fountain of green
                // ones and a tall spear of flowers.
                let h = 0.17 * size;
                let trunk = |v: f32| Vec3::Y * h * v + lean * v * v * 0.6;
                self.tube(10, 18, part(0.001, PLAIN), trunk, |v| 0.0230 * size * (1.0 + 0.12 * (v * 18.0).fract()), |u, v, _| rgb(0x2c2826).lerp(rgb(0x5a4a40), noise(u * 16.0, v * 30.0)));
                let top = trunk(1.0);
                for n in 0..46 {
                    let d = out(n as f32 * 2.4 + turn);
                    let l = 0.075 * size * rng.range(0.7, 1.15);
                    self.leaf(top + d * 0.016 * size, d * l * 0.45 - Vec3::Y * l, d, 0.0024, 0.15, part(0.003, LEAFY), (rgb(0x8a7450), rgb(0xc2a878)));
                }
                for n in 0..150 {
                    let f = n as f32 / 150.0;
                    let d = out(n as f32 * 2.4 + turn);
                    let l = 0.150 * size * rng.range(0.85, 1.1);
                    let rise = 1.5 * (1.0 - f) - 0.12;
                    self.leaf(top + Vec3::Y * 0.006, (d + Vec3::Y * rise).normalize() * l, Vec3::Y, 0.0021, 0.55, part(0.010, LEAFY), (rgb(0x4f7a4e), rgb(0xa3bd78)));
                }
                let up = |v: f32| top + Vec3::Y * 0.32 * size * v + lean * 0.4 * v * v;
                self.tube(6, 5, part(0.004, PLAIN), |v| up(v * 0.45), |_| 0.0046 * size, |_, _, _| rgb(0x7d7a48));
                self.tube(10, 24, part(0.006, PLAIN), |v| up(0.42 + 0.58 * v), |v| 0.0100 * size * (1.0 - v.powi(6)).max(0.02), |u, v, _| rgb(0x7a5a3c).lerp(rgb(0xf0e6c4), if noise(u * 22.0, v * 60.0) > 0.45 { 0.85 } else { 0.15 }));
            }
            Form::Gum => {
                // Smooth pale bark in patches, and leaves that hang.
                let h = 0.36 * size;
                let bend = out(turn + 1.4) * 0.030;
                let trunk = |v: f32| Vec3::Y * h * v + lean * v + bend * (v * PI * 1.2).sin();
                let bark = |u: f32, v: f32, _: Vec3| {
                    let n = noise(u * 5.0 + 3.0, v * 5.0);
                    if n > 0.62 { rgb(0xc58f72) } else if n < 0.34 { rgb(0x9a9f98) } else { rgb(0xeae3d3) }
                };
                self.tube(10, 16, part(0.002, PLAIN), trunk, |v| 0.0150 * size * (1.15 - 0.9 * v), bark);
                for n in 0..9 {
                    let v = 0.46 + 0.065 * n as f32;
                    let d = out(n as f32 * 2.4 + turn);
                    let l = 0.110 * size * (1.2 - 0.6 * (n as f32 / 8.0));
                    let hub = trunk(v.min(1.0)) + d * l * if n == 8 { 0.1 } else { 0.75 } + Vec3::Y * l * 0.60;
                    let from = trunk(v.min(1.0) - 0.10);
                    self.tube(6, 6, part(0.003, PLAIN), |t| from.lerp(hub, t) - Vec3::Y * 0.010 * (t * PI).sin(), |t| 0.0058 * size * (1.15 - 0.85 * t), bark);
                    let r = l * 0.62;
                    for i in 0..40 {
                        let f = ((i as f32 + 0.5) / 40.0).sqrt();
                        let a = i as f32 * 2.4 + n as f32;
                        let at = hub + out(a) * r * f + Vec3::Y * r * (0.55 * (1.0 - f * f) + rng.range(-0.15, 0.15));
                        let way = out(a + rng.range(-0.9, 0.9)) * 0.55 - Vec3::Y * rng.range(0.5, 1.0);
                        let c = [(rgb(0x5c7f66), rgb(0x9fb795)), (rgb(0x6d8a68), rgb(0xb4c096)), (rgb(0x8a7a58), rgb(0xc79a78))][if i % 11 == 0 { 2 } else { i % 2 }];
                        self.leaf(at, way * 0.040 * size, out(a), 0.0058 * size, 0.35, part(0.010, LEAFY), c);
                    }
                    // Tufts of cream blossom.
                    for i in 0..3 {
                        let at = hub + out(i as f32 * 2.1 + n as f32) * r * 0.7 + Vec3::Y * r * 0.35;
                        for q in 0..9 {
                            self.leaf(at, (out(q as f32 * 0.7) + Vec3::Y * 0.6) * 0.0090, Vec3::Y, 0.0014, 0.1, part(0.009, LEAFY), (rgb(0xe9dfae), rgb(0xfffbe8)));
                        }
                    }
                }
            }
            _ => {
                // The wattle: a slim trunk, and green clouds full of gold.
                let h = 0.34 * size;
                let bend = out(turn + 1.4) * 0.028;
                let trunk = |v: f32| Vec3::Y * h * v + lean * v + bend * (v * PI).sin();
                let bark = |u: f32, v: f32, _: Vec3| rgb(0x5a4a40).lerp(rgb(0x82705f), noise(u * 7.0, v * 9.0));
                self.tube(9, 12, part(0.002, PLAIN), trunk, |v| 0.0120 * size * (1.15 - 0.95 * v), bark);
                for n in 0..8 {
                    let v = 0.44 + 0.07 * n as f32;
                    let d = out(n as f32 * 2.4 + turn);
                    let l = 0.115 * size * (1.25 - 0.75 * (n as f32 / 7.0));
                    let hub = trunk(v.min(1.0)) + d * l * if n == 7 { 0.1 } else { 0.72 } + Vec3::Y * l * 0.42;
                    let from = trunk(v.min(1.0) - 0.08);
                    self.tube(5, 5, part(0.003, PLAIN), |t| from.lerp(hub, t) + Vec3::Y * 0.012 * (t * PI).sin(), |t| 0.0050 * size * (1.15 - 0.8 * t), bark);
                    let r = l * 0.60;
                    for i in 0..56 {
                        let a = i as f32 * 2.4 + n as f32;
                        let f = ((i as f32 + 0.5) / 56.0).sqrt();
                        let at = hub + out(a) * r * f + Vec3::Y * r * (0.62 * (1.0 - f * f) + rng.range(-0.12, 0.12));
                        if i % 2 == 0 {
                            let way = out(a + rng.range(-0.6, 0.6)) * 0.9 + Vec3::Y * rng.range(-0.45, 0.35);
                            self.leaf(at, way * 0.036 * size, Vec3::Y, 0.0062 * size, 0.4, part(0.009, LEAFY), (rgb(0x4a7347), rgb(0x9bb86a)));
                        } else {
                            let gold = rgb(0xe8a81e).lerp(rgb(0xffd84a), rng.f());
                            self.ball(at + Vec3::Y * 0.006, Vec3::splat(0.0068 * size * rng.range(0.8, 1.2)), 5, part(0.009, PLAIN), gold);
                        }
                    }
                }
            }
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
            Form::Milfoil => {
                let at = |p: f32| vec3((p * 5.0 + turn).sin() * 0.012, tall * p, (p * 4.0 + turn).cos() * 0.012);
                self.stem(at, tall, rgb(0x5b5a36), &part);
                for w in 1..16 {
                    let p = w as f32 / 16.0;
                    let l = 0.036 * size * (1.15 - 0.6 * p);
                    for i in 0..8 {
                        let d = out(i as f32 / 8.0 * TAU + w as f32 * 0.6);
                        self.leaf(at(p), d * l + Vec3::Y * l * 0.5, Vec3::Y, 0.0015, -0.35, part(p), (rgb(0x3c6a45), rgb([0xa9a052, 0xc0664a][k % 2])));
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
                    let petal = if k % 3 == 1 { (rgb(0xc9d3f2), rgb(0x6f86d6)) } else { (rgb(0xe8ecf8), rgb(0x9fb0ea)) };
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
                    self.tube(9, 8, body, |v| at(0.74 + 0.18 * v), |v| 0.0082 * (v * PI).sin().max(0.0).powf(0.3) + 0.0004, |u, v, _| rgb(0x8a5a34) * (0.85 + 0.3 * noise(u * 30.0, v * 30.0)));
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
        let h = if form == Form::Pigface { h.min(0.022) } else { h };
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
            Form::Sunray => {
                for i in 0..13 {
                    self.leaf(head, (around(i, 13) + face * 0.12) * 0.0175, face, 0.0030, 0.1, part, (rgb(0xf6ecdc), rgb(0xfffdf4)));
                }
                self.ball(head + face * 0.002, vec3(0.0062, 0.0048, 0.0062), 8, solid, rgb(0xd9a53c));
            }
            Form::Bluebell => {
                for i in 0..5 {
                    self.leaf(head, (around(i, 5) + face * 0.45) * 0.0155, face, 0.0058, 0.15, part, (rgb(0xdfe6f6), rgb(0x5f79c4)));
                }
                self.ball(head + face * 0.003, Vec3::splat(0.0020), 6, solid, rgb(0xf6f0d8));
            }
            Form::DesertPea => {
                // Long red petals up and down, with a shining black boss.
                for n in 0..4 {
                    let d = out(a + n as f32 * TAU / 4.0);
                    let at = head + d * 0.006;
                    self.leaf(at, (d * 0.45 + Vec3::Y) * 0.0170, d, 0.0062, 0.15, part, (rgb(0xb0181c), rgb(0xe23a2a)));
                    self.leaf(at, (d * 0.65 - Vec3::Y) * 0.0190, d, 0.0055, 0.10, part, (rgb(0xb0181c), rgb(0xe23a2a)));
                    self.ball(at + d * 0.004, Vec3::splat(0.0042), 7, solid, rgb(0x1c1719));
                }
            }
            Form::Violet => {
                let face = (way + Vec3::Y * 0.25).normalize();
                let x = face.cross(Vec3::Y).normalize();
                for (dx, dy, w) in [(-0.45, 0.9, 0.0062), (0.45, 0.9, 0.0062), (-0.95, -0.05, 0.0056), (0.95, -0.05, 0.0056), (0.0, -1.0, 0.0070f32)] {
                    self.leaf(head, (x * dx + Vec3::Y * dy + face * 0.15) * 0.0150, face, w, 0.1, part, (rgb(0x6a4b96), rgb(0xf4effa)));
                }
                self.ball(head + face * 0.002, Vec3::splat(0.0024), 6, solid, rgb(0xd9a53c));
            }
            Form::MullaMulla => {
                // A soft pink brush.
                for i in 0..44 {
                    let up = i as f32 / 43.0;
                    let from = head + Vec3::Y * 0.030 * (up - 0.3);
                    let d = out(i as f32 * 2.4 + a) * (1.0 - 0.65 * up * up) + Vec3::Y * (0.5 + 0.6 * up);
                    self.leaf(from, d * 0.0115, Vec3::Y, 0.0014, 0.1, part, (rgb(0xb77aa6), rgb(0xf6dcea)));
                }
            }
            Form::Pigface => {
                // Fat fingers along the ground, and a bright many-rayed flower.
                for n in 0..11 {
                    let d = out(a + n as f32 * 2.4);
                    let from = d * (0.004 + 0.0022 * n as f32);
                    self.tube(4, 4, solid, |v| from + d * 0.018 * v + Vec3::Y * (0.002 + 0.015 * v * v), |v| 0.0034 * (1.05 - v).powf(0.4), |_, v, _| rgb(0x6f9a62).lerp(rgb(0xc77a6a), v * v * 0.7));
                }
                let low = way * 0.004 + Vec3::Y * h.min(0.022);
                for i in 0..20 {
                    self.leaf(low, (around(i, 20) + face * 0.25) * 0.0165, face, 0.0017, 0.1, part, (rgb(0xfbeaf2), rgb(0xd0338a)));
                }
                self.ball(low + face * 0.002, vec3(0.0042, 0.0028, 0.0042), 7, solid, rgb(0xf3e08a));
            }
            _ => {
                // Billy buttons: a golden ball on a bare stem.
                self.ball(head, Vec3::splat(0.0105), 10, solid, rgb(0xf0c02c));
                for i in 0..26 {
                    let up = 1.0 - i as f32 / 13.0;
                    let d = out(i as f32 * 2.4) * (1.0 - up * up).max(0.0).sqrt() + Vec3::Y * up;
                    self.leaf(head + d * 0.0095, d * 0.0030 + Vec3::Y * 0.0008, Vec3::X, 0.0018, 0.0, part, (rgb(0xd9a01c), rgb(0xffe06a)));
                }
            }
        }
    }
}
