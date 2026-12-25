//! Single cycles of the oscillators, and the approximations that run for every block.
use super::{Block, BLOCK, RATE};
use std::f32::consts::{FRAC_PI_2, TAU};
use std::f64::consts::PI;

/// Phases are 32-bit fractions of a cycle, which wrap by themselves.
pub const CYCLE: f64 = 4_294_967_296.0;
const POINTS: usize = 2048;
const LOW: usize = 32 - POINTS.ilog2() as usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Sine,
    Saw,
    Triangle,
    /// A single-cycle brass sample. Staggered partials put the bite in the upper mids.
    Horn,
}

/// Each point with the slope to the next one, per step of the phase's low bits.
type Table = [[f32; 2]; POINTS];

pub struct Waves {
    saws: Vec<Table>,
    triangles: Vec<Table>,
    horn: Table,
}

/// The tables hold 256, 203, 161, 128 ... partials, so that a note never folds back over 24 kHz.
const TABLES: usize = 16;
const PARTIALS: usize = 256;
fn partials(table: usize) -> usize {
    (PARTIALS as f64 * 2f64.powf(table as f64 / -3.0)).round() as usize
}

const HORN: [f64; 15] = [1.0, 0.79, 0.68, 0.45, 0.29, 0.36, 0.26, 0.18, 0.11, 0.08, 0.09, 0.054, 0.04, 0.021, 0.019];

impl Waves {
    pub fn new() -> Waves {
        let sines: Vec<f64> = (0..POINTS).map(|i| (2.0 * PI * i as f64 / POINTS as f64).sin()).collect();
        // The browser scales each wave to a peak of 1, measured with all its partials.
        let saws = series(&sines, |n| if n % 2 == 1 { 1.0 } else { -1.0 } * 2.0 / (PI * n as f64) / 1.178_491_4);
        let triangles = series(&sines, |n| [0.0, 1.0, 0.0, -1.0][n % 4] * 8.0 / (PI * n as f64).powi(2) / 0.999_802_1);
        let mut horn = [0.0; POINTS];
        for (n, level) in (1..).zip(HORN) {
            let turn = (n * n) as f64 * 0.137;
            for (i, y) in horn.iter_mut().enumerate() {
                let (s, c) = (sines[i * n % POINTS], sines[(i * n + POINTS / 4) % POINTS]);
                *y += level * (turn.cos() * s + turn.sin() * c) / 3.321_284_5;
            }
        }
        Waves { saws, triangles, horn: table(&horn) }
    }

    fn table(&self, shape: Shape, step: u32) -> &Table {
        // Between 0.71 and 0.89 of the partials that fit, as the browser's crossfaded tables on average.
        let hz = step as f64 / CYCLE * RATE as f64;
        let table = (3.0 * (hz * PARTIALS as f64 * 2.0 / RATE as f64).log2() + 1.0).round().clamp(0.0, TABLES as f64 - 1.0);
        match shape {
            Shape::Saw => &self.saws[table as usize],
            Shape::Triangle => &self.triangles[table as usize],
            _ => &self.horn,
        }
    }

    /// Adds a block of a wave to `out`.
    pub fn add(&self, shape: Shape, phase: u32, step: u32, level: f32, out: &mut Block) {
        if shape == Shape::Sine {
            let phases = std::array::from_fn(|i| phase.wrapping_add(step.wrapping_mul(i as u32)));
            return add_sines(&phases, level, out);
        }
        let table = self.table(shape, step);
        for (four, out) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let phases: [u32; 4] = std::array::from_fn(|i| phase.wrapping_add(step.wrapping_mul((four * 4 + i) as u32)));
            let points = phases.map(|p| table[(p >> LOW) as usize]);
            for i in 0..4 {
                let rest = (phases[i] & ((1 << LOW) - 1)) as i32 as f32;
                out[i] += (points[i][0] + points[i][1] * rest) * level;
            }
        }
    }
}

/// The tables of a wave with these partials, from the richest to the plainest.
fn series(sines: &[f64], level: impl Fn(usize) -> f64) -> Vec<Table> {
    let mut wave = [0.0; POINTS];
    let mut have = 0;
    let mut tables: Vec<Table> = (0..TABLES).rev().map(|t| {
        for n in have + 1..=partials(t) {
            let level = level(n);
            if level != 0.0 {
                wave.iter_mut().enumerate().for_each(|(i, y)| *y += level * sines[i * n % POINTS]);
            }
        }
        have = partials(t);
        table(&wave)
    }).collect();
    tables.reverse();
    tables
}

fn table(wave: &[f64; POINTS]) -> Table {
    std::array::from_fn(|i| [wave[i] as f32, ((wave[(i + 1) % POINTS] - wave[i]) / (1u64 << LOW) as f64) as f32])
}

/// The cosine of the square root of `w`, within 5e-8 for angles up to a quarter of a cycle.
#[inline(always)]
fn cosine(w: f32) -> f32 {
    0.999_999_95 + w * (-0.499_999_05 + w * (0.041_663_58 + w * (-0.001_385_366 + w * 2.315_317e-5)))
}

/// Adds sines of these phases, `level` high.
#[inline(always)]
pub fn add_sines(phases: &[u32; BLOCK], level: f32, out: &mut Block) {
    for (out, phase) in out.iter_mut().zip(phases) {
        let angle = *phase as i32 as f32 * (TAU / CYCLE as f32);
        let from_peak = angle.abs() - FRAC_PI_2;
        *out += cosine(from_peak * from_peak) * level.copysign(angle);
    }
}

/// The sine of an angle from -pi to pi.
pub fn sine(angle: f32) -> f32 {
    let from_peak = angle.abs() - FRAC_PI_2;
    cosine(from_peak * from_peak).copysign(angle)
}

/// 2 to the power of x, within 1e-7 of it; 0 below the smallest normal number.
#[inline(always)]
pub fn exp2(x: f32) -> f32 {
    if x < -126.0 {
        return 0.0;
    }
    let whole = x.floor();
    let f = x - whole;
    let part = 0.999_999_9 + f * (0.693_154_6 + f * (0.240_140_77 + f * (0.055_863_283 + f * (0.008_946_215 + f * 0.001_895_107_3))));
    part * f32::from_bits(((whole as i32 + 127) << 23) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_approximations_are_close() {
        for i in -1000..=1000 {
            let x = i as f32 / 1000.0 * std::f32::consts::PI;
            assert!((sine(x) as f64 - (x as f64).sin()).abs() < 3e-7, "{x}");
            let x = i as f32 / 10.0;
            assert!((exp2(x) as f64 / (x as f64).exp2() - 1.0).abs() < 5e-7, "{x}");
        }
        assert_eq!(exp2(-200.0), 0.0);
    }

    #[test]
    fn waves_are_as_high_as_the_browser_makes_them() {
        let waves = Waves::new();
        for shape in [Shape::Saw, Shape::Triangle, Shape::Horn] {
            let table = waves.table(shape, (20.0 / RATE as f64 * CYCLE) as u32);
            let peak = table.iter().fold(0.0, |peak: f32, [x, _]| peak.max(x.abs()));
            assert!((peak - 1.0).abs() < 0.02, "{shape:?}: {peak}");
        }
    }

    #[test]
    fn no_partial_is_above_the_highest_frequency() {
        let waves = Waves::new();
        for hz in 20..2000 {
            let table = waves.table(Shape::Saw, (hz as f64 / RATE as f64 * CYCLE) as u32);
            let index = waves.saws.iter().position(|other| std::ptr::eq(other, table)).unwrap();
            let highest = partials(index) * hz;
            assert!(highest < RATE as usize / 2 && (index == 0 || highest > RATE as usize / 3), "{hz}: {highest}");
        }
    }
}
