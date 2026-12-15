//! Ambient sound, all of it synthesised when the game starts.
//!
//! Each layer is a loop that always plays; the state of the tank only moves
//! the volumes. Loops are built to join up with themselves without a click.

use crate::sim::Rng;
use macroquad::prelude::next_frame;
use macroquad::audio::{load_sound_from_bytes, play_sound, set_sound_volume, PlaySoundParams, Sound};
use std::f32::consts::TAU;

const RATE: usize = 22050;

/// One-off sounds.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    Glass,
    Plip,
    Splash,
    Chime,
}

pub const LAYERS: usize = 10;
/// Target volume of each layer: four seasonal chords, then water, pump, mist,
/// crickets, birds and wind.
pub type Mix = [f32; LAYERS];

pub struct Audio {
    layers: Vec<Sound>,
    now: Mix,
    cues: Vec<Sound>,
}

impl Audio {
    pub async fn load() -> Option<Audio> {
        let mut layers = vec![];
        for i in 0..LAYERS {
            let s = load_sound_from_bytes(&wav(&layer(i))).await.ok()?;
            next_frame().await; // spread the work so the picture never stalls
            play_sound(&s, PlaySoundParams { looped: true, volume: 0.0 });
            layers.push(s);
        }
        let mut cues = vec![];
        for c in [Cue::Glass, Cue::Plip, Cue::Splash, Cue::Chime] {
            cues.push(load_sound_from_bytes(&wav(&cue(c))).await.ok()?);
        }
        Some(Audio { layers, now: [0.0; LAYERS], cues })
    }

    pub fn update(&mut self, mix: Mix, dt: f32) {
        for i in 0..LAYERS {
            let next = self.now[i] + (mix[i] - self.now[i]) * (dt * 1.5).min(1.0);
            let next = if (next - mix[i]).abs() < 0.002 { mix[i] } else { next };
            if next != self.now[i] {
                set_sound_volume(&self.layers[i], next);
                self.now[i] = next;
            }
        }
    }
    pub fn play(&self, c: Cue) {
        let volume = match c {
            Cue::Glass => 0.30,
            Cue::Plip => 0.35,
            Cue::Splash => 0.35,
            Cue::Chime => 0.40,
        };
        play_sound(&self.cues[c as usize], PlaySoundParams { looped: false, volume });
    }
}

/// A loop that sounds can be added to; anything past the end wraps round.
struct Loop(Vec<f32>);
impl Loop {
    fn new(seconds: f32) -> Self {
        Loop(vec![0.0; (seconds * RATE as f32) as usize])
    }
    fn add(&mut self, at: f32, seconds: f32, f: impl Fn(f32) -> f32) {
        let n = self.0.len();
        let start = (at * RATE as f32) as usize;
        for i in 0..(seconds * RATE as f32) as usize {
            self.0[(start + i) % n] += f(i as f32 / RATE as f32);
        }
    }
    /// A tone that fits the loop a whole number of times, so it never clicks.
    fn hum(&mut self, hz: f32, loud: f32, swells: f32, phase: f32) {
        let n = self.0.len() as f64;
        let turns = (hz as f64 * n / RATE as f64).round();
        // Each tone is a point going round a circle, which is far quicker
        // than asking for a sine at every sample.
        let spin = |turns: f64| (turns * std::f64::consts::TAU / n).sin_cos();
        let ((ts, tc), (ss, sc)) = (spin(turns), spin(swells as f64));
        let (mut tone, mut swell) = ((phase as f64).sin_cos(), (phase as f64).sin_cos());
        for s in &mut self.0 {
            *s += loud * (0.6 + 0.4 * swell.0 as f32) * tone.0 as f32;
            tone = (tone.0 * tc + tone.1 * ts, tone.1 * tc - tone.0 * ts);
            swell = (swell.0 * sc + swell.1 * ss, swell.1 * sc - swell.0 * ss);
        }
    }
    /// Filtered noise, with the tail blended into the head to hide the join.
    fn hiss(&mut self, rng: &mut Rng, low: f32, high: f32, loud: impl Fn(f32) -> f32) {
        let n = self.0.len();
        let blend = RATE / 2;
        let k = |hz: f32| 1.0 - (-TAU * hz / RATE as f32).exp();
        let (a, b) = (k(low), k(high));
        let (mut x1, mut x, mut y) = (0.0, 0.0, 0.0);
        let mut raw = Vec::with_capacity(n + blend);
        for i in 0..n + blend + 4000 {
            let w = rng.f() * 2.0 - 1.0;
            x1 += (w - x1) * b;
            x += (x1 - x) * b;
            y += (x - y) * a;
            if i >= 4000 {
                raw.push(x - y);
            }
        }
        for i in 0..n {
            let s = if i < blend {
                let f = i as f32 / blend as f32;
                raw[i] * f.sqrt() + raw[n + i] * (1.0 - f).sqrt()
            } else {
                raw[i]
            };
            self.0[i] += s * loud(i as f32 / n as f32 * TAU);
        }
    }
}

/// Quick attack, then an exponential fade that truly reaches zero by `end`.
fn ping(t: f32, attack: f32, fade: f32, end: f32) -> f32 {
    (t / attack).min(1.0) * (-t / fade).exp() * ((end - t) / (end * 0.2)).clamp(0.0, 1.0)
}

fn layer(i: usize) -> Vec<f32> {
    let mut rng = Rng::new(i as u64 * 31 + 7);
    match i {
        // Slow chords: open in spring, warm in summer, minor in autumn, bare in winter.
        0..=3 => {
            let notes: &[f32] = [
                &[146.8, 220.0, 293.7, 329.6, 440.0][..],
                &[98.0, 196.0, 246.9, 293.7, 440.0][..],
                &[110.0, 164.8, 246.9, 261.6, 392.0][..],
                &[123.5, 185.0, 293.7, 554.4][..],
            ][i];
            let mut l = Loop::new(16.0);
            for (k, &hz) in notes.iter().enumerate() {
                let loud = 0.16 / (1.0 + k as f32 * 0.35);
                let (swells, phase) = ((1 + k % 3) as f32, k as f32 * 1.9);
                l.hum(hz, loud, swells, phase);
                l.hum(hz * 1.0018, loud * 0.7, swells, phase + 1.0);
                l.hum(hz * 2.0, loud * 0.12, swells, phase);
            }
            l.0
        }
        // Water moving in the globe.
        4 => {
            let mut l = Loop::new(12.0);
            l.hiss(&mut rng, 120.0, 420.0, |p| 1.5 + 0.6 * (p * 2.0).sin() + 0.4 * (p * 5.0 + 1.0).sin());
            l.0
        }
        // The air stone: a patter of small rising blips.
        5 => {
            let mut l = Loop::new(9.0);
            for _ in 0..150 {
                let (at, hz, loud) = (rng.range(0.0, 9.0), rng.range(320.0, 900.0), rng.range(0.04, 0.16));
                l.add(at, 0.09, |t| loud * ping(t, 0.004, 0.022, 0.09) * (TAU * (hz * t + hz * 4.0 * t * t)).sin());
            }
            l.0
        }
        // Fine mist.
        6 => {
            let mut l = Loop::new(8.0);
            l.hiss(&mut rng, 1500.0, 5000.0, |p| 0.16 + 0.03 * (p * 3.0).sin());
            for _ in 0..90 {
                let (at, hz, loud) = (rng.range(0.0, 8.0), rng.range(1800.0, 3600.0), rng.range(0.01, 0.05));
                l.add(at, 0.03, |t| loud * ping(t, 0.001, 0.007, 0.03) * (TAU * hz * t).sin());
            }
            l.0
        }
        // Night insects: three of them, each keeping its own time.
        7 => {
            let mut l = Loop::new(12.0);
            for (hz, gap, loud, at) in [(3900.0, 1.0, 0.10, 0.1), (4350.0, 1.5, 0.07, 0.6), (3500.0, 2.4, 0.05, 1.1f32)] {
                for n in 0..(12.0 / gap) as i32 {
                    for pulse in 0..4 {
                        let at = at + n as f32 * gap + pulse as f32 * 0.055;
                        l.add(at, 0.045, |t| loud * (t / 0.045 * TAU / 2.0).sin().powi(2) * (TAU * hz * t).sin());
                    }
                }
            }
            l.0
        }
        // A few distant birds.
        8 => {
            let mut l = Loop::new(20.0);
            for _ in 0..9 {
                let (at, base) = (rng.range(0.0, 20.0), rng.range(2100.0, 3100.0));
                let bend = rng.range(-900.0, 1400.0);
                for k in 0..2 + (rng.f() * 3.0) as i32 {
                    let loud = 0.10 / (1.0 + k as f32 * 0.4);
                    l.add(at + k as f32 * 0.17, 0.13, |t| {
                        loud * (t / 0.13 * TAU / 2.0).sin().powi(2) * (TAU * (base * t + bend * t * t)).sin()
                    });
                }
            }
            l.0
        }
        // Winter wind outside.
        _ => {
            let mut l = Loop::new(16.0);
            l.hiss(&mut rng, 220.0, 620.0, |p| 1.2 + 0.6 * (p * 2.0).sin() + 0.35 * (p * 3.0 + 2.0).sin());
            l.0
        }
    }
}

fn cue(c: Cue) -> Vec<f32> {
    let mut rng = Rng::new(5);
    let mut l = Loop::new(match c {
        Cue::Plip => 0.2,
        Cue::Splash => 0.7,
        Cue::Glass => 0.6,
        Cue::Chime => 1.6,
    });
    match c {
        Cue::Glass => {
            for (hz, loud, fade) in [(1870.0, 0.35, 0.10), (3120.0, 0.18, 0.06), (4790.0, 0.08, 0.03f32)] {
                l.add(0.0, 0.59, |t| loud * ping(t, 0.002, fade, 0.59) * (TAU * hz * t).sin());
            }
        }
        Cue::Plip => l.add(0.0, 0.19, |t| 0.5 * ping(t, 0.004, 0.04, 0.19) * (TAU * (480.0 * t + 2600.0 * t * t)).sin()),
        Cue::Splash => {
            let mut low = 0.0;
            for (i, s) in l.0.iter_mut().enumerate() {
                low += (rng.f() * 2.0 - 1.0 - low) * 0.22;
                *s = 1.1 * low * ping(i as f32 / RATE as f32, 0.03, 0.16, 0.69);
            }
        }
        Cue::Chime => {
            for (k, hz) in [587.3, 740.0, 880.0f32].into_iter().enumerate() {
                l.add(k as f32 * 0.13, 1.3, |t| 0.22 * ping(t, 0.006, 0.35, 1.3) * ((TAU * hz * t).sin() + 0.2 * (TAU * hz * 3.0 * t).sin()));
            }
        }
    }
    l.0
}

/// 16-bit mono WAV.
fn wav(samples: &[f32]) -> Vec<u8> {
    let bytes = samples.len() as u32 * 2;
    let mut v = Vec::with_capacity(44 + bytes as usize);
    v.extend(b"RIFF");
    v.extend((36 + bytes).to_le_bytes());
    v.extend(b"WAVEfmt ");
    v.extend(16u32.to_le_bytes());
    v.extend([1, 0, 1, 0]);
    v.extend((RATE as u32).to_le_bytes());
    v.extend((RATE as u32 * 2).to_le_bytes());
    v.extend([2, 0, 16, 0]);
    v.extend(b"data");
    v.extend(bytes.to_le_bytes());
    for s in samples {
        v.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loops_are_audible_and_never_click_or_clip() {
        for i in 0..LAYERS {
            let s = layer(i);
            let peak = s.iter().fold(0.0f32, |a, b| a.max(b.abs()));
            let rms = (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
            let step = s.windows(2).fold(0.0f32, |a, w| a.max((w[1] - w[0]).abs()));
            let seam = (s[0] - s[s.len() - 1]).abs();
            println!("layer {i}: peak {peak:.2} rms {rms:.3} step {step:.3} seam {seam:.3}");
            assert!(s.iter().all(|x| x.is_finite()) && peak < 0.95, "layer {i} peak {peak}");
            assert!(rms > 0.002, "layer {i} is silent");
            assert!(seam <= step, "layer {i} clicks: {seam} against {step}");
        }
        for c in [Cue::Glass, Cue::Plip, Cue::Splash, Cue::Chime] {
            let s = cue(c);
            let peak = s.iter().fold(0.0f32, |a, b| a.max(b.abs()));
            assert!(peak > 0.1 && peak < 0.95, "{c:?} {peak}");
            assert!(s[0].abs() < 0.02 && s[s.len() - 1].abs() < 0.02, "{c:?} starts or ends abruptly");
        }
    }
}
