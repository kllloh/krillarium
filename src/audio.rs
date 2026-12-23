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
            let next = self.now[i] + (mix[i] - self.now[i]) * (dt * 0.7).min(1.0);
            let next = if (next - mix[i]).abs() < 0.001 { mix[i] } else { next };
            if next != self.now[i] {
                set_sound_volume(&self.layers[i], next);
                self.now[i] = next;
            }
        }
    }
    pub fn play(&self, c: Cue) {
        let volume = match c {
            Cue::Glass => 0.26,
            Cue::Plip => 0.24,
            Cue::Splash => 0.26,
            Cue::Chime => 0.30,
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
    /// A soft tone that swells up and dies away over `seconds`. Two of these,
    /// half a length apart, add up to a steady loudness. Each is a point going
    /// round a circle, which is far quicker than asking for a sine every time.
    fn pad(&mut self, at: f32, seconds: f32, hz: f32, loud: f32) {
        let len = self.0.len();
        let n = (seconds * RATE as f32) as usize;
        let start = ((at * RATE as f32) as i64).rem_euclid(len as i64) as usize;
        let spin = |turns: f64| (turns * std::f64::consts::TAU).sin_cos();
        let ((ts, tc), (ws, wc)) = (spin(hz as f64 / RATE as f64), spin(1.0 / n as f64));
        let (mut tone, mut swell) = ((0.0f64, 1.0f64), (0.0f64, 1.0f64));
        for i in 0..n {
            // A trace of the octave above, for warmth.
            let wave = tone.0 + 0.10 * 2.0 * tone.0 * tone.1;
            self.0[(start + i) % len] += loud * (0.5 - 0.5 * swell.1 as f32) * wave as f32;
            tone = (tone.0 * tc + tone.1 * ts, tone.1 * tc - tone.0 * ts);
            swell = (swell.0 * wc + swell.1 * ws, swell.1 * wc - swell.0 * ws);
        }
    }
    /// One mellow struck note.
    fn bell(&mut self, at: f32, hz: f32, loud: f32) {
        self.add(at, 4.0, |t| loud * ping(t, 0.045, 1.05, 4.0) * ((TAU * hz * t).sin() + 0.12 * (-t * 2.5).exp() * (TAU * hz * 2.0 * t).sin()));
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

/// A gentle swell in, then a long fade that truly reaches zero by `end`.
fn ping(t: f32, attack: f32, fade: f32, end: f32) -> f32 {
    let rise = (t / attack).min(1.0);
    rise * rise * (3.0 - 2.0 * rise) * (-t / fade).exp() * ((end - t) / (end * 0.2)).clamp(0.0, 1.0)
}

/// Every note in here belongs to D major, and most to its five-note scale, so
/// whatever plays together agrees.
const D: f32 = 146.83;
fn note(steps: i32) -> f32 {
    D * 2f32.powf(steps as f32 / 12.0)
}
/// Seconds that each chord lasts, and how many there are in a loop.
const BAR: f32 = 8.0;
const BARS: usize = 4;

/// One season's music: soft chords that melt into one another, and now and then
/// a single low, bell-like note with a faint echo.
fn music(season: usize, rng: &mut Rng) -> Vec<f32> {
    // Semitones above D. Neighbouring chords share notes, so little moves.
    let chords: [[i32; 4]; BARS] = [
        [[-12, 0, 7, 14], [-7, 0, 9, 14], [-12, 0, 7, 16], [-5, 2, 7, 14]], // spring: open
        [[-7, 0, 9, 12], [-12, 0, 4, 9], [-7, 2, 5, 12], [-12, 0, 7, 9]],   // summer: warm
        [[-3, 0, 4, 9], [-7, 0, 4, 12], [-12, 0, 7, 9], [-5, 2, 7, 11]],    // autumn: wistful
        [[-12, -5, 2, 7], [-7, 0, 2, 9], [-12, -5, 0, 7], [-7, 0, 5, 9]],   // winter: low and bare
    ][season];
    let mut l = Loop::new(BAR * BARS as f32);
    for (n, chord) in chords.iter().enumerate() {
        for (k, steps) in chord.iter().enumerate() {
            let loud = 0.085 / (1.0 + k as f32 * 0.30);
            // Chords overlap by half, and always add up to the same loudness.
            l.pad(n as f32 * BAR - BAR * 0.5, BAR * 2.0, note(*steps), loud);
            l.pad(n as f32 * BAR - BAR * 0.5, BAR * 2.0, note(*steps) * 1.0009, loud * 0.5);
        }
        for _ in 0..[2, 2, 1, 1][season] {
            // An unhurried tune made of the chord's own upper notes.
            let steps = chord[1 + (rng.f() * 3.0) as usize % 3] + 12;
            let at = n as f32 * BAR + rng.range(1.0, BAR - 1.0);
            for (echo, loud) in [(0.0, 0.050), (0.62, 0.020), (1.24, 0.008f32)] {
                l.bell(at + echo, note(steps), loud);
            }
        }
    }
    l.0
}

fn layer(i: usize) -> Vec<f32> {
    let mut rng = Rng::new(i as u64 * 31 + 7);
    match i {
        0..=3 => music(i, &mut rng),
        // Water moving in the globe, slow as breathing.
        4 => {
            let mut l = Loop::new(20.0);
            l.hiss(&mut rng, 70.0, 260.0, |p| 1.5 + 0.55 * (p * 2.0).sin() + 0.25 * (p * 3.0 + 1.0).sin());
            l.0
        }
        // The air stone: a few round, low bubbles.
        5 => {
            let mut l = Loop::new(14.0);
            for _ in 0..52 {
                let (at, hz, loud) = (rng.range(0.0, 14.0), rng.range(190.0, 430.0), rng.range(0.03, 0.10));
                l.add(at, 0.26, |t| loud * ping(t, 0.022, 0.060, 0.26) * (TAU * (hz * t + hz * 0.9 * t * t)).sin());
            }
            l.0
        }
        // Fine mist, like far-off rain.
        6 => {
            let mut l = Loop::new(16.0);
            l.hiss(&mut rng, 350.0, 1300.0, |p| 0.22 + 0.05 * (p * 2.0).sin());
            l.0
        }
        // Night insects: a soft, slow purr from two of them, far away.
        7 => {
            let mut l = Loop::new(16.0);
            for (hz, gap, loud, at) in [(1760.0, 3.2, 0.050, 0.4), (1480.0, 5.333, 0.034, 2.1f32)] {
                for n in 0..(16.0 / gap + 0.1) as i32 {
                    l.add(at + n as f32 * gap, 1.3, |t| {
                        let swell = (t / 1.3 * TAU / 2.0).sin().powi(2);
                        loud * swell * (0.62 - 0.38 * (TAU * 13.0 * t).cos()) * (TAU * hz * t).sin()
                    });
                }
            }
            l.0
        }
        // A distant bird, with a low two-note call.
        8 => {
            let mut l = Loop::new(32.0);
            for (n, (high, low)) in [(31, 28), (28, 24), (33, 31), (28, 26)].into_iter().enumerate() {
                let at = n as f32 * 8.0 + rng.range(0.5, 5.0);
                for (k, steps) in [(0.0, high), (0.42, low)] {
                    let hz = note(steps);
                    l.add(at + k, 0.55, |t| 0.055 * (t / 0.55 * TAU / 2.0).sin().powi(2) * (TAU * hz * t + 0.25 * (TAU * 4.5 * t).sin()).sin());
                }
            }
            l.0
        }
        // Winter wind outside, well beyond the window.
        _ => {
            let mut l = Loop::new(24.0);
            l.hiss(&mut rng, 110.0, 360.0, |p| 1.2 + 0.55 * (p * 2.0).sin() + 0.25 * (p * 3.0 + 2.0).sin());
            l.0
        }
    }
}

fn cue(c: Cue) -> Vec<f32> {
    let mut rng = Rng::new(5);
    let mut l = Loop::new(match c {
        Cue::Plip => 0.5,
        Cue::Splash => 1.2,
        Cue::Glass => 1.0,
        Cue::Chime => 3.2,
    });
    match c {
        // A fingertip on thick glass.
        Cue::Glass => {
            for (hz, loud, fade) in [(note(12), 0.34, 0.16), (note(24), 0.10, 0.09), (note(31), 0.04, 0.05f32)] {
                l.add(0.0, 0.98, |t| loud * ping(t, 0.012, fade, 0.98) * (TAU * hz * t).sin());
            }
        }
        Cue::Plip => l.add(0.0, 0.48, |t| 0.42 * ping(t, 0.016, 0.075, 0.48) * (TAU * (300.0 * t + 420.0 * t * t)).sin()),
        Cue::Splash => {
            let (mut low, mut lower) = (0.0, 0.0);
            for (i, s) in l.0.iter_mut().enumerate() {
                low += (rng.f() * 2.0 - 1.0 - low) * 0.10;
                lower += (low - lower) * 0.10;
                *s = 2.6 * lower * ping(i as f32 / RATE as f32, 0.12, 0.26, 1.18);
            }
        }
        Cue::Chime => {
            for (k, steps) in [12, 16, 19].into_iter().enumerate() {
                l.add(k as f32 * 0.24, 2.6, |t| 0.17 * ping(t, 0.030, 0.75, 2.6) * ((TAU * note(steps) * t).sin() + 0.08 * (TAU * note(steps) * 2.0 * t).sin()));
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
            // How bright it is: the pitch of a plain tone that moves as fast.
            let quick = (s.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>() / s.len() as f32).sqrt();
            let bright = quick / rms * RATE as f32 / TAU;
            println!("layer {i}: peak {peak:.2} rms {rms:.3} step {step:.3} seam {seam:.3} bright {bright:.0} Hz");
            assert!(bright < 1900.0, "layer {i} is shrill: {bright}");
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
