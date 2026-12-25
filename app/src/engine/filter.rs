//! The lowpass BiquadFilterNode, four notes at a time.
use super::wave::{exp2, sine};
use super::RATE;
use std::f32::consts::{FRAC_PI_2, PI};

/// A lowpass has a gain of 1 at 0 Hz, so two numbers describe it. The usual
/// `y = b0 (x + 2 x1 + x2) - a1 y1 - a2 y2` is the same as `y = y1 + d`, with
/// `d = keep d1 + gain (x + 2 x1 + x2 - 4 y1)`, which 32-bit floats hold precisely at low cutoffs.
#[derive(Clone, Copy, Debug)]
pub struct Coefficients {
    keep: f32,
    gain: f32,
}

impl Coefficients {
    /// `q` in decibels
    pub fn lowpass(hz: f32, q: f32) -> Coefficients {
        let half = PI * (hz / RATE as f32).min(0.499);
        let (sin, cos) = (sine(half), sine(FRAC_PI_2 - half));
        // sin(w) / 2Q, over 1 - cos(w)
        let alpha = sin * cos * exp2(q * -0.166_096_4);
        Coefficients { keep: (1.0 - alpha) / (1.0 + alpha), gain: sin * sin / (1.0 + alpha) }
    }
}

/// Filters `N` signals at once: `x`, the sum of the last two inputs, `d` and `y` are its memory.
pub struct Filters<const N: usize> {
    pub memory: [[f32; N]; 4],
    keep: [[f32; N]; 2],
    gain: [[f32; N]; 2],
}

impl<const N: usize> Filters<N> {
    /// The coefficients slide from `from` to `to` in so many frames.
    pub fn new(memory: [[f32; N]; 4], from: [Coefficients; N], to: [Coefficients; N], frames: usize) -> Self {
        let slide = |pick: fn(&Coefficients) -> f32| {
            [std::array::from_fn(|i| pick(&from[i])), std::array::from_fn(|i| (pick(&to[i]) - pick(&from[i])) / frames as f32)]
        };
        Filters { memory, keep: slide(|c| c.keep), gain: slide(|c| c.gain) }
    }

    #[inline(always)]
    pub fn run(&mut self, signals: &mut [[f32; N]]) {
        let [mut last, mut sum, mut d, mut y] = self.memory;
        let ([mut keep, keep_step], [mut gain, gain_step]) = (self.keep, self.gain);
        for x in signals.iter_mut() {
            for i in 0..N {
                keep[i] += keep_step[i];
                gain[i] += gain_step[i];
                let next = x[i] + last[i];
                d[i] = keep[i] * d[i] + gain[i] * (next + sum[i] - 4.0 * y[i]);
                y[i] += d[i];
                (last[i], sum[i]) = (x[i], next);
                x[i] = y[i];
            }
        }
        self.memory = [last, sum, d, y];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_gain_is_1_at_the_bottom_and_q_at_the_cutoff() {
        for (hz, q) in [(100.0, 0.43), (3000.0, 0.91), (13_000.0, -2.0)] {
            let at = [Coefficients::lowpass(hz, q); 2];
            let mut filters = Filters::new([[0.0; 2]; 4], at, at, 1);
            // A constant, and a sine at the cutoff. Two seconds, of which the last one counts.
            let step = 2.0 * std::f64::consts::PI * hz as f64 / RATE as f64;
            let mut signals: Vec<[f32; 2]> = (0..2 * RATE).map(|i| [1.0, (i as f64 * step).sin() as f32]).collect();
            filters.run(&mut signals);
            let last = &signals[RATE as usize..];
            let power = last.iter().map(|x| x[1] * x[1]).sum::<f32>() / last.len() as f32;
            assert!((last[0][0] - 1.0).abs() < 1e-3, "{hz}: {}", last[0][0]);
            assert!((10.0 * (2.0 * power).log10() - q).abs() < 0.01, "{hz}: {power}");
        }
    }
}
