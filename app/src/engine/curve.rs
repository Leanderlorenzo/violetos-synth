//! What an AudioParam's schedule does, as far as the instrument needs it.
use super::{wave::exp2, Block, BLOCK};

/// From `at` on, in frames, until the next piece.
#[derive(Clone, Copy, Default)]
struct Piece {
    at: f32,
    value: f32,
    /// Added per frame, or the power of two that multiplies per frame.
    slope: f32,
    exponential: bool,
}

impl Piece {
    #[inline(always)]
    fn value(&self, at: f32) -> f32 {
        let turn = self.slope * (at - self.at);
        if self.exponential { self.value * exp2(turn) } else { self.value + turn }
    }
}

const PIECES: usize = 8;

/// A value over time: straight and exponential ramps from point to point.
#[derive(Clone, Copy)]
pub struct Curve {
    pieces: [Piece; PIECES],
    len: usize,
}

impl Curve {
    /// Holds `value` from the first frame on.
    pub fn new(value: f32) -> Curve {
        let mut pieces = [Piece::default(); PIECES];
        pieces[0].value = value;
        Curve { pieces, len: 1 }
    }

    /// linearRampToValueAtTime
    pub fn line(mut self, value: f32, at: f32) -> Curve {
        let last = &mut self.pieces[self.len - 1];
        last.slope = (value - last.value) / (at - last.at);
        self.hold(value, at)
    }

    /// exponentialRampToValueAtTime
    pub fn ramp(mut self, value: f32, at: f32) -> Curve {
        let last = &mut self.pieces[self.len - 1];
        last.slope = (value / last.value).log2() / (at - last.at);
        last.exponential = true;
        self.hold(value, at)
    }

    /// setValueAtTime, after everything else.
    pub fn hold(mut self, value: f32, at: f32) -> Curve {
        self.pieces[self.len] = Piece { at, value, slope: 0.0, exponential: false };
        self.len += 1;
        self
    }

    /// Holds the value it has at `at` for a while, then falls to nothing with this time constant.
    pub fn release(&mut self, at: f32, hold: f32, constant: f32) {
        let value = self.value(at);
        while self.len > 1 && self.pieces[self.len - 1].at >= at {
            self.len -= 1;
        }
        // Full only when the same note is let go again and again, each time later.
        if self.len + 2 <= PIECES {
            *self = self.hold(value, at).hold(value, at + hold);
            let last = &mut self.pieces[self.len - 1];
            (last.slope, last.exponential) = (-std::f32::consts::LOG2_E / constant, true);
        }
    }

    fn piece(&self, at: f32) -> usize {
        (1..self.len).rev().find(|&i| self.pieces[i].at <= at).unwrap_or(0)
    }

    pub fn value(&self, at: f32) -> f32 {
        self.pieces[self.piece(at)].value(at.max(0.0))
    }

    /// The values of a block that begins at `at`, which may lie before the curve.
    pub fn fill(&self, at: f32, out: &mut Block) {
        let (mut from, mut i) = (0, self.piece(at));
        while from < BLOCK {
            let piece = &self.pieces[i];
            let mut to = BLOCK;
            if i + 1 < self.len {
                to = (((self.pieces[i + 1].at - at).ceil()) as usize).clamp(from, BLOCK);
            }
            let start = at + from as f32;
            if piece.exponential {
                exponential(piece.value(start), piece.slope, &mut out[from..to]);
            } else {
                let value = piece.value(start);
                out[from..to].iter_mut().enumerate().for_each(|(k, y)| *y = value + piece.slope * k as i32 as f32);
            }
            (from, i) = (to, i + 1);
        }
    }
}

fn exponential(value: f32, slope: f32, out: &mut [f32]) {
    let step = exp2(slope);
    let mut four = [value, value * step, value * step * step, value * step * step * step];
    let step = exp2(slope * 4.0);
    for out in out.chunks_mut(4) {
        out.copy_from_slice(&four[..out.len()]);
        four = four.map(|y| y * step);
    }
}

/// setTargetAtTime: a value that slides to its target.
#[derive(Clone, Copy)]
pub struct Glide {
    pub value: f32,
    pub target: f32,
    /// Powers of two per frame.
    slope: f32,
}

impl Glide {
    /// `constant` in seconds
    pub fn new(value: f32, constant: f32) -> Glide {
        Glide { value, target: value, slope: -std::f32::consts::LOG2_E / (constant * super::RATE as f32) }
    }

    /// The value after so many frames.
    pub fn slide(&mut self, frames: usize) -> f32 {
        let rest = self.value - self.target;
        self.value = if rest.abs() < 1e-6 * self.target.abs().max(1.0) { self.target } else { self.target + rest * exp2(self.slope * frames as f32) };
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() <= 2e-5 * b.abs()
    }

    #[test]
    fn ramps_go_from_point_to_point() {
        let curve = Curve::new(1.0).line(3.0, 100.0).ramp(0.75, 300.0);
        for (at, value) in [(-5.0, 1.0), (0.0, 1.0), (50.0, 2.0), (100.0, 3.0), (200.0, 1.5), (300.0, 0.75), (1e6, 0.75)] {
            assert!(near(curve.value(at), value), "{at}: {}", curve.value(at));
        }
    }

    #[test]
    fn a_release_begins_where_the_curve_is() {
        let mut curve = Curve::new(1.0).line(3.0, 100.0).ramp(0.75, 300.0);
        curve.release(50.0, 20.0, 10.0);
        for (at, value) in [(40.0, 1.8), (50.0, 2.0), (69.0, 2.0), (80.0, 2.0 / std::f32::consts::E)] {
            assert!(near(curve.value(at), value), "{at}: {}", curve.value(at));
        }
    }

    #[test]
    fn a_block_has_the_value_of_each_frame() {
        let mut curve = Curve::new(1.0).line(3.0, 100.5).ramp(0.75, 130.25);
        curve.release(120.0, 3.0, 40.0);
        for from in [-30.0, 0.0, 60.25, 90.0, 121.0, 200.0] {
            let mut block = [0.0; BLOCK];
            curve.fill(from, &mut block);
            for (i, value) in block.into_iter().enumerate().filter(|(i, _)| from + *i as f32 >= 0.0) {
                assert!(near(value, curve.value(from + i as f32)), "{from} {i}: {value}");
            }
        }
    }

    #[test]
    fn a_glide_arrives() {
        let mut glide = Glide::new(1.0, 0.01);
        glide.target = 2.0;
        assert!(near(glide.slide(480), 2.0 - 1.0 / std::f32::consts::E));
        for _ in 0..20 {
            glide.slide(480);
        }
        assert_eq!(glide.value, 2.0);
    }
}
