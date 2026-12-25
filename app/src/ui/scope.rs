//! The trace on the glass: `instrumentScreen` of synth-screen.js. A short sweep that starts at a
//! rising crossing, so that a held note stands still, smoothed and scaled to its own peak.
//!
//! It is drawn up to 60 times a second beside the sound engine, so the stroke is not made of
//! shapes: the curve goes one way in x, and the pen that follows it covers one span in each
//! column. Only the curve's 129 points are floats.
use std::ops::Range;

use violet::canvas::mix_w;
use violet::{Canvas, Color, Rect};

use super::layout::{GLASS, WHITE};
use crate::types::RATE;

pub const AREA: Rect = Rect::new(362, 304, 666, 418);
const WIDTH: usize = AREA.x1 as usize - AREA.x0 as usize;
const HEIGHT: usize = AREA.y1 as usize - AREA.y0 as usize;
/// The page draws it on a canvas of 504 x 162, which is shown at the size of `AREA`.
const PAGE: (f32, f32) = (504.0, 162.0);
const POINTS: usize = 128;
/// A column is the average of this many spans.
const FINE: usize = 4;
const COLUMNS: usize = WIDTH * FINE;
/// The pen reaches this many fine columns to each side.
const REACH: usize = 6;
/// Heights are in parts of a pixel.
const ONE: i32 = 256;

pub struct Scope {
    last: f64,
    peak: f32,
    resting: bool,
    window: [f32; POINTS + 1],
    trace: [f32; POINTS + 1],
    /// For each fine column the point it is nearest to and the weights of that and its neighbours.
    spline: Vec<(usize, [i32; 3])>,
    /// Coverage of each pixel, nothing between two frames.
    cover: Vec<u16>,
    /// The rows that hold the trace on the screen; none when all of it has to be drawn.
    rows: Option<Range<usize>>,
    bright: [Color; ONE as usize + 1],
    dim: [Color; ONE as usize + 1],
}

impl Scope {
    pub fn new() -> Scope {
        let spline = (0..COLUMNS).map(|column| {
            let at = (column as f32 + 0.5) * POINTS as f32 / COLUMNS as f32 + 0.5;
            let (point, t) = (at as usize, at.fract());
            (point, [(1.0 - t) * (1.0 - t) / 2.0, 0.5 + t * (1.0 - t), t * t / 2.0].map(|w| (w * 4096.0).round() as i32))
        });
        Scope {
            last: 0.0,
            peak: 0.0,
            resting: false,
            window: std::array::from_fn(|i| ((i as f32 / POINTS as f32 * std::f32::consts::PI).sin() * 4.0).min(1.0)),
            trace: [0.0; POINTS + 1],
            spline: spline.collect(),
            cover: vec![0; WIDTH * HEIGHT],
            rows: None,
            bright: std::array::from_fn(|w| mix_w(GLASS, WHITE, w as u32)),
            dim: std::array::from_fn(|w| mix_w(GLASS, WHITE, w as u32 * 0x88 / 0xff)),
        }
    }

    /// The next call draws all of it.
    pub fn redraw(&mut self) {
        self.rows = None;
    }

    /// Only the line is on the glass.
    pub fn resting(&self) -> bool {
        self.resting
    }

    /// Draws the sweep of `wave`, or the line at rest without one. Returns what it changed.
    pub fn draw(&mut self, c: &mut Canvas, wave: Option<&[f32; 2048]>, now: f64) -> Option<Rect> {
        let seconds = (now - self.last).clamp(0.001, 0.1) as f32;
        self.last = now;
        let (mut top, mut start) = (0.0f32, 0);
        if let Some(wave) = wave {
            for i in 1..=wave.len() / 2 {
                top = top.max(wave[i].abs());
                if start == 0 && wave[i - 1] <= 0.0 && wave[i] > 0.0 && wave[i + 3] > 0.001 {
                    start = i;
                }
            }
            let slew = if top > self.peak { 0.013 } else { 0.21 };
            self.peak -= (top - self.peak) * (-seconds / slew).exp_m1();
        } else {
            self.peak = 0.0;
        }
        let silent = self.peak < 0.0006;
        if self.resting && silent && self.rows.is_some() {
            return None;
        }
        self.resting = silent;
        let gain = 1.55 / (0.044 + self.peak);
        let step = RATE as f32 * 0.015 / POINTS as f32;
        let blend = 1.0 - (-seconds / 0.021).exp();
        let (scale, middle) = (HEIGHT as f32 / PAGE.1, PAGE.1 / 2.0);
        // the curve starts and ends on the middle line, straight: as if it went on turned over
        let mut heights = [0i32; POINTS + 3];
        for i in 0..=POINTS {
            self.trace[i] = match wave {
                Some(wave) if !silent => {
                    let j = (start + (i as f32 * step).round() as usize).min(wave.len() - 3);
                    let v = (wave[j] + wave[j + 1] * 2.0 + wave[j + 2]) * 0.25;
                    self.trace[i] + ((v * gain).tanh() - self.trace[i]) * blend
                }
                _ => 0.0,
            };
            heights[i + 1] = ((middle - self.window[i] * self.trace[i] * (middle - 6.0)) * scale * ONE as f32) as i32;
        }
        heights[0] = 2 * heights[1] - heights[2];
        heights[POINTS + 2] = 2 * heights[POINTS + 1] - heights[POINTS];

        let rows = self.stroke(&heights, if silent { 2.8 } else { 5.2 });
        let shades = if silent { &self.dim } else { &self.bright };
        let drawn = self.rows.replace(rows.clone()).map_or(0..HEIGHT, |old| old.start.min(rows.start)..old.end.max(rows.end));
        let stride = c.w;
        for y in drawn.clone() {
            let covers = &mut self.cover[y * WIDTH..][..WIDTH];
            let at = (AREA.y0 as usize + y) * stride + AREA.x0 as usize;
            for (pixel, cover) in c.px[at..at + WIDTH].iter_mut().zip(covers) {
                *pixel = shades[*cover as usize / FINE];
                *cover = 0;
            }
        }
        Some(Rect::new(AREA.x0, AREA.y0 + drawn.start as i32, AREA.x1, AREA.y0 + drawn.end as i32))
    }

    /// Fills `cover` with a pen of the page's width along the curve. Returns the rows it touched.
    fn stroke(&mut self, heights: &[i32; POINTS + 3], width: f32) -> Range<usize> {
        let mut curve = [0i32; COLUMNS + 2 * REACH];
        for (y, (point, weights)) in curve[REACH..].iter_mut().zip(&self.spline) {
            let near = &heights[*point..point + 3];
            *y = (near[0] * weights[0] + near[1] * weights[1] + near[2] * weights[2]) >> 12;
        }
        let ends = (curve[REACH], curve[REACH + COLUMNS - 1]);
        curve[..REACH].fill(ends.0);
        curve[REACH + COLUMNS..].fill(ends.1);

        // the page's round pen, as wide and high as it comes out in the size it is shown
        let half = (width / 2.0 * AREA.width() as f32 / PAGE.0 * FINE as f32, width / 2.0 * HEIGHT as f32 / PAGE.1 * ONE as f32);
        let (mut above, mut below) = ([i32::MAX; COLUMNS], [i32::MIN; COLUMNS]);
        for aside in 0..=2 * REACH {
            let part = (aside as f32 - REACH as f32) / half.0;
            if part.abs() > 1.0 {
                continue;
            }
            let pen = (half.1 * (1.0 - part * part).sqrt()) as i32;
            for ((above, below), y) in above.iter_mut().zip(&mut below).zip(&curve[aside..]) {
                *above = (*above).min(y - pen);
                *below = (*below).max(y + pen);
            }
        }

        let (mut first, mut last) = (HEIGHT, 0);
        for (i, (&above, &below)) in above.iter().zip(&below).enumerate() {
            let (above, below) = (above.max(0), below.min(HEIGHT as i32 * ONE));
            let (from, to) = ((above / ONE) as usize, ((below - 1) / ONE) as usize);
            (first, last) = (first.min(from), last.max(to + 1));
            let mut at = from * WIDTH + i / FINE;
            // whole pixels, then what the span leaves of the first and the last
            for _ in from..=to {
                self.cover[at] += ONE as u16;
                at += WIDTH;
            }
            self.cover[from * WIDTH + i / FINE] -= (above - from as i32 * ONE) as u16;
            self.cover[to * WIDTH + i / FINE] -= ((to as i32 + 1) * ONE - below) as u16;
        }
        first..last
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(level: f32) -> [f32; 2048] {
        std::array::from_fn(|i| level * (i as f32 * std::f32::consts::TAU * 220.0 / RATE as f32 + 2.0).sin())
    }

    fn lit(c: &Canvas) -> usize {
        (AREA.y0..AREA.y1).flat_map(|y| (AREA.x0..AREA.x1).map(move |x| (x, y))).filter(|&(x, y)| c.get(x, y) != GLASS).count()
    }

    #[test]
    fn it_rests_on_a_line_and_is_drawn_once() {
        let mut c = Canvas::new(720, 1600);
        let mut scope = Scope::new();
        assert_eq!(scope.draw(&mut c, None, 1.0), Some(AREA));
        assert!((WIDTH * 2..=WIDTH * 3).contains(&lit(&c)), "{}", lit(&c));
        assert_eq!(scope.draw(&mut c, None, 1.1), None);
        scope.redraw();
        assert_eq!(scope.draw(&mut c, None, 1.2), Some(AREA));
    }

    #[test]
    fn a_tone_moves_it_and_leaves_nothing_behind() {
        let mut c = Canvas::new(720, 1600);
        let mut scope = Scope::new();
        scope.draw(&mut c, None, 0.0);
        let rest = lit(&c);
        for frame in 1..40 {
            let changed = scope.draw(&mut c, Some(&tone(0.4)), frame as f64 / 60.0).unwrap();
            assert_eq!(changed.union(AREA), AREA);
        }
        assert!(lit(&c) > 2 * rest);
        // loud and faint tones fill the glass alike, and a full one stays on it
        assert!(scope.draw(&mut c, Some(&tone(1.0)), 0.7).unwrap().height() > 90);
        for frame in 45..400 {
            scope.draw(&mut c, Some(&tone(0.0)), frame as f64 / 60.0);
        }
        assert_eq!(lit(&c), rest);
        assert!(scope.cover.iter().all(|&v| v == 0));
    }

    #[test]
    fn a_held_note_starts_at_its_crossing() {
        let mut c = Canvas::new(720, 1600);
        let mut scope = Scope::new();
        let shifted: [f32; 2048] = std::array::from_fn(|i| tone(0.4)[(i + 57) % 1024]);
        for frame in 0..60 {
            scope.draw(&mut c, Some(&tone(0.4)), frame as f64 / 60.0);
        }
        let held = scope.trace;
        scope.draw(&mut c, Some(&shifted), 1.0);
        let moved = held.iter().zip(&scope.trace).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        assert!(moved < 0.1, "{moved}");
    }
}
