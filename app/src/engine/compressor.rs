//! The master DynamicsCompressorNode, after its description in the Web Audio specification. What the
//! specification leaves open (the curve of the knee, how the release adapts) follows measurements
//! of Chrome's.
use super::wave::sine;
use super::{Block, BLOCK, RATE};
use std::f32::consts::{FRAC_2_PI, FRAC_PI_2};

const THRESHOLD: f32 = -14.0;
const KNEE: f32 = 13.0;
const RATIO: f32 = 4.0;
const ATTACK: f32 = 0.004;
const RELEASE: f32 = 0.21;

/// The gain is the loudness 6 ms from now.
const AHEAD: usize = 288;
const RING: usize = 512;
/// Its course is planned for so many frames.
const PLAN: usize = 32;
/// Levels up to 8, in steps of 1/128.
const LEVELS: usize = 1024;
const STEPS: f32 = 128.0;

fn decibels(gain: f32) -> f32 {
    20.0 * gain.log10()
}

fn gain(decibels: f32) -> f32 {
    10f32.powf(decibels / 20.0)
}

/// The level that leaves for a level that comes in.
struct Knee {
    from: f32,
    to: f32,
    bend: f32,
}

impl Knee {
    fn new() -> Knee {
        let (mut low, mut high) = (0.1, 100.0);
        let mut knee = Knee { from: gain(THRESHOLD), to: gain(THRESHOLD + KNEE), bend: 0.0 };
        // The knee ends where it is as steep as the straight line after it.
        for _ in 0..40 {
            knee.bend = (low + high) / 2.0;
            let steepness = knee.to * (-knee.bend * (knee.to - knee.from)).exp() / knee.bent(knee.to);
            if steepness > 1.0 / RATIO { low = knee.bend } else { high = knee.bend }
        }
        knee
    }

    fn bent(&self, level: f32) -> f32 {
        self.from + (1.0 - (-self.bend * (level - self.from)).exp()) / self.bend
    }

    fn level(&self, level: f32) -> f32 {
        if level < self.from {
            level
        } else if level < self.to {
            self.bent(level)
        } else {
            self.bent(self.to) * (level / self.to).powf(1.0 / RATIO)
        }
    }
}

pub struct Compressor {
    /// For each level the gain it asks for, and how fast the detector goes back up to it.
    curve: Vec<[f32; 2]>,
    makeup: f32,
    ring: [[f32; RING]; 2],
    at: usize,
    detector: f32,
    /// Before the sine that shapes it.
    gain: f32,
    plan: Plan,
    planned: usize,
    /// The most decibels the gain had to fall in this attack.
    fall: f32,
}

/// The gain moves by the same factor in every frame: up to 1, or towards a target.
#[derive(Clone, Copy)]
struct Plan {
    target: f32,
    factor: f32,
}

impl Compressor {
    pub fn new() -> Compressor {
        let knee = Knee::new();
        let curve = (0..=LEVELS).map(|i| {
            let level = i as f32 / STEPS;
            let asked = if level < 1e-4 { 1.0 } else { knee.level(level) / level };
            [asked, gain((-decibels(asked)).max(2.0) / (0.0025 * RATE as f32)) - 1.0]
        }).collect();
        Compressor {
            curve, makeup: (1.0 / knee.level(1.0)).powf(0.6), ring: [[0.0; RING]; 2], at: 0, detector: 1.0, gain: 1.0,
            plan: Plan { target: 0.0, factor: 1.0 }, planned: 0, fall: 0.0,
        }
    }

    pub fn silence(&mut self) {
        self.ring = [[0.0; RING]; 2];
        (self.detector, self.gain, self.planned) = (1.0, 1.0, 0);
    }

    fn plan(&mut self) {
        let target = self.detector.asin() * FRAC_2_PI;
        self.plan = if target > self.gain {
            self.fall = 0.0;
            // The deeper the gain is down, the faster it recovers: the time for 5 dB, as a part of
            // the release time, is 0.09 at 12 dB, 0.16 at 8 dB, 0.42 at 4 dB and 0.98 at the end.
            let x = decibels(self.gain / target).clamp(-12.0, 0.0) / 4.0 + 3.0;
            let time = 0.09 + x * (0.07 + (x - 1.0) * (0.095 + (x - 2.0) * 0.11 / 6.0));
            Plan { target: 0.0, factor: gain(5.0 / (time * RELEASE * RATE as f32)) }
        } else {
            self.fall = self.fall.max(decibels(self.gain / target));
            Plan { target, factor: (0.25 / self.fall.max(0.5)).powf(1.0 / (ATTACK * RATE as f32)) }
        };
    }

    pub fn run(&mut self, left: &mut Block, right: &mut Block, frames: usize) {
        let mut done = 0;
        while done < frames {
            if self.planned == 0 {
                self.plan();
                self.planned = PLAN;
            }
            let some = (frames - done).min(self.planned).min(RING - self.at);
            for i in done..done + some {
                let level = (left[i].abs().max(right[i].abs()) * STEPS).min(LEVELS as f32 - 1.0);
                let below = level as usize;
                let ([asked, rate], [asked_next, rate_next]) = (self.curve[below], self.curve[below + 1]);
                let rest = level - below as f32;
                let asked = asked + (asked_next - asked) * rest;
                // Down at once, and back up slowly.
                self.detector = if asked > self.detector {
                    (self.detector + (asked - self.detector) * (rate + (rate_next - rate) * rest)).min(1.0)
                } else {
                    asked
                };
            }
            let mut gains = [0.0; BLOCK];
            let mut rest = self.gain - self.plan.target;
            for gain in &mut gains[..some] {
                rest *= self.plan.factor;
                *gain = (self.plan.target + rest).min(1.0);
            }
            self.gain = gains[some - 1];
            for gain in &mut gains[..some] {
                *gain = self.makeup * sine(*gain * FRAC_PI_2);
            }
            for (side, ring) in [&mut *left, &mut *right].into_iter().zip(&mut self.ring) {
                ring[self.at..self.at + some].copy_from_slice(&side[done..done + some]);
                for (i, (y, gain)) in side[done..done + some].iter_mut().zip(&gains).enumerate() {
                    *y = ring[(self.at + i + RING - AHEAD) % RING] * gain;
                }
            }
            self.at = (self.at + some) % RING;
            self.planned -= some;
            done += some;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(compressor: &mut Compressor, sound: impl Fn(usize) -> f32, frames: usize) -> Vec<f32> {
        (0..frames).step_by(BLOCK).flat_map(|from| {
            let mut left: Block = std::array::from_fn(|i| sound(from + i));
            let mut right = left.map(|x| x * -0.5);
            compressor.run(&mut left, &mut right, BLOCK);
            assert!(left.iter().zip(&right).all(|(left, right)| *right == left * -0.5));
            left
        }).collect()
    }

    #[test]
    fn a_quiet_sound_is_only_late() {
        let mut compressor = Compressor::new();
        let sound = |i: usize| (i % 7) as f32 * 0.02;
        let out = run(&mut compressor, sound, 6400);
        for (i, y) in out[AHEAD..].iter().enumerate() {
            assert!((y - sound(i) * compressor.makeup).abs() < 1e-6, "{i}: {y}");
        }
        assert!(out[..AHEAD].iter().all(|&y| y == 0.0));
    }

    #[test]
    fn a_loud_sound_becomes_quieter_and_recovers() {
        let mut compressor = Compressor::new();
        let knee = Knee::new();
        let out = run(&mut compressor, |_| 1.0, 19_200);
        let expected = knee.level(1.0) * compressor.makeup;
        assert!((out[19_199] / expected - 1.0).abs() < 1e-3, "{} {expected}", out[19_199]);
        // As steep as the ratio says, above the knee.
        assert!((knee.level(16.0) / knee.level(1.0) - 2.0).abs() < 1e-4);
        let quiet = run(&mut compressor, |_| 0.1, 48_000);
        assert!(quiet[AHEAD + 480] < 0.09 * compressor.makeup);
        assert!((quiet[47_999] / (0.1 * compressor.makeup) - 1.0).abs() < 1e-3);
    }
}
