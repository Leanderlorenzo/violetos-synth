//! One sounding note: soundNote of synth-voice.js.
use super::curve::Curve;
use super::filter::Coefficients;
use super::wave::{add_sines, exp2, Shape, Waves, CYCLE};
use super::{Block, BLOCK, RATE};
use crate::types::{Note, NoteId};
use std::ops::Range;
use Shape::*;

const PULSE_STEP: f64 = 15.0 / 69.0;
/// Web Audio computes so many frames at a time.
const QUANTUM: u64 = 128;
/// An envelope starts and ends here, and a note that is let go ends at twice this: inaudible.
const FLOOR: f32 = 1e-5;

const SOFT_KEYS: u8 = 0;
const STRINGS: u8 = 1;
const HARP: u8 = 2;
const TWIN_SAW: u8 = 4;
const BLOOM: u8 = 5;
const TINES: u8 = 6;
const BRASS: u8 = 7;
const PULSE: u8 = 3;

/// The oscillators of each preset: shape, ratio to the note's frequency, level.
const PARTS: [&[(Shape, f64, f32)]; 8] = [
    &[(Sine, 1.0, 1.0), (Sine, 2.002, 0.093), (Sine, 0.997, 0.21)],
    &[(Saw, 0.997, 0.58), (Saw, 1.004, 0.49), (Triangle, 1.0, 0.67)],
    &[(Triangle, 1.0, 0.83), (Sine, 2.012, 0.22), (Sine, 3.002, 0.12)],
    &[(Sine, 1.0, 0.92), (Sine, 2.0, 0.5), (Sine, 3.0, 0.215), (Sine, 4.0, 0.18)],
    &[(Saw, 0.998, 0.48), (Saw, 1.004, 0.33), (Sine, 0.5, 0.82), (Triangle, 1.0, 0.3)],
    &[(Saw, 0.996, 0.44), (Saw, 1.004, 0.41), (Triangle, 1.0, 0.7), (Sine, 0.5, 0.24)],
    &[(Sine, 1.0, 0.93), (Triangle, 0.998, 0.37), (Saw, 1.004, 0.16), (Sine, 2.002, 0.09)],
    &[(Horn, 1.0, 0.93), (Saw, 1.004, 0.43), (Saw, 0.995, 0.46), (Sine, 0.5, 0.91)],
];

/// An oscillator that starts out of tune and settles.
#[derive(Clone, Copy)]
struct Part {
    shape: Shape,
    level: f32,
    phase: u32,
    step: f64, // of the phase per frame
    cents: f32,
}

/// A sine that moves the frequency of the note's first oscillator.
struct Strike {
    phase: u32,
    step: u32,
    depth: Curve, // steps of the phase per frame
    end: f32,
    /// Frames in which it does nothing, see `Voice::new`.
    lost: Range<u64>,
}

pub struct Voice {
    pub id: NoteId,
    pub bus: Option<u8>,
    /// Gains of the left and the right side.
    pub pan: [f32; 2],
    pub filter: Coefficients,
    pub memory: [f32; 4],
    start: f64,
    /// The first frame, and the first one after the end.
    first: u64,
    end: u64,
    length: f32,
    attack: f32,
    envelope: Curve,
    cutoff: Curve,
    q: f32,
    parts: [Option<Part>; 4],
    strike: Option<Strike>,
    settle: (f32, f32), // when the oscillators begin to come into tune, and the time constant
    release: (f32, f32), // the time constant, and how long the oscillators go on
    /// When it is let go. The loop says so in advance.
    drop: f32,
    hurried: bool,
}

fn frames(seconds: f64) -> f32 {
    (seconds * RATE as f64) as f32
}

/// The first frame at or after a time.
fn frame(at: f64) -> u64 {
    at.ceil().max(0.0) as u64
}

impl Voice {
    pub fn new(id: NoteId, note: &Note) -> Voice {
        let &Note { voice, pitch, short, .. } = note;
        let (j, tone) = (note.j as usize, note.tone as f32);
        let key = note.key as i32 - if note.key > 6 { 12 } else { 0 };
        let hz = 261.625565 * 2f64.powf((pitch + key) as f64 / 12.0);
        let beat = note.mode == PULSE;
        let (brass, bloom, tines) = (voice == BRASS, voice == BLOOM, voice == TINES);
        let root = j == 0;
        let pick = |root_value, value| if root { root_value } else { value };

        let pan: f32 = if beat { [0.0, -0.12, 0.12][j.min(2)] } else { [0.0, -0.28, 0.19, -0.11, 0.24][j.min(4)] };
        let peak = if beat {
            pick(0.175, 0.157) * if voice == STRINGS || bloom { 0.81 } else { 1.0 }
        } else if brass {
            pick(0.159, 0.108)
        } else if tines {
            pick(0.235, 0.09)
        } else if bloom {
            if note.color == 2 { 0.084 } else { 0.188 }
        } else {
            pick(0.143, 0.104) * if short { 1.18 } else { 1.0 } * [1.0, 0.48, 0.87, 0.72, 0.52][voice as usize]
        };
        let attack = frames(if beat { 0.017 } else { [0.006, 0.103, 0.003, 0.024, 0.011, 0.128, 0.037, 0.052][voice as usize] });
        let length = frames(if beat {
            pick(2.0, 1.0) as f64 * PULSE_STEP + 0.056
        } else if short {
            0.68
        } else if voice == HARP {
            2.5
        } else {
            26.0
        });

        let envelope = Curve::new(FLOOR).line(peak, attack);
        let envelope = if beat {
            envelope.line(peak * 0.82, length - frames(0.068))
        } else {
            let sings = voice == STRINGS || bloom || brass;
            let envelope = envelope.ramp(peak * if sings { 0.91 } else { 0.54 }, frames(0.34));
            if sings { envelope.line(peak * 0.68, length - frames(0.14)) } else { envelope }
        }.ramp(FLOOR, length);

        let sweep = |from, peak, at, to, end| Curve::new(from).ramp(peak, frames(at)).ramp(to, frames(end));
        let cutoff = 370.0 + tone * 25.0;
        let cutoff = match voice {
            // A gentle brass swell for each new chord, with a much shorter resonant sweep on the pulse.
            BRASS => sweep(290.0, 820.0 + tone * 29.0, if beat { 0.039 } else { 0.096 }, 480.0 + tone * 13.0, if beat { 0.2 } else { 0.41 }),
            TWIN_SAW | BLOOM | TINES if beat => sweep(380.0, cutoff, 0.032, cutoff * 0.29, 0.235),
            BLOOM => sweep(460.0, cutoff * 1.22, 0.19, cutoff * 0.56, 0.84),
            TWIN_SAW | TINES => sweep(1120.0, cutoff * 1.95, 0.066, cutoff * 0.83, 0.42),
            _ => Curve::new(580.0 + tone * tone * 0.91).ramp(510.0 + tone * 16.0, frames(0.61)),
        };
        let q = if beat || brass { 0.91 } else { 0.43 };

        let start = note.at * RATE as f64;
        let first = frame(start);
        let step = hz / RATE as f64 * CYCLE;
        // An oscillator that nothing moves is at its place in the first frame, a little after the
        // start of its cycle. Any other starts there, but Chrome reads what moves it from the wrong
        // end of the first 128 frames: `lost` of them get what was before the note. The phase stays
        // off for good, which can be heard in the tines and the soft keys.
        let place = |step: f64| (step * (first as f64 - start).max(0.0)) as u32;
        let into = first % QUANTUM;
        let lost = into.min(QUANTUM - into);
        let parts = std::array::from_fn(|i| {
            let &(shape, ratio, level) = PARTS[voice as usize].get(i)?;
            // Only the root has the brass's low octave.
            if brass && ratio == 0.5 && !root {
                return None;
            }
            let cents = match voice {
                BRASS => Some(if ratio == 0.5 { 0.0 } else if ratio > 1.0 { -27.0 } else { -47.0 }),
                BLOOM => Some(if beat { -31.0 } else { -13.0 }),
                TINES => Some(if ratio > 2.0 { 5.0 } else { -14.0 }),
                TWIN_SAW if beat => Some(-31.0),
                _ => None,
            };
            let step = step * ratio;
            let phase = match cents {
                Some(cents) => (lost as f64 * step * (1.0 - 2f64.powf(cents / 1200.0))) as i64 as u32,
                None if voice == SOFT_KEYS && i == 0 => 0,
                None => place(step),
            };
            Some(Part { shape, level, phase, step, cents: cents.unwrap_or(0.0) as f32 })
        });
        let settle = match voice {
            BRASS => (0.005, 0.026),
            TINES => (0.006, 0.023),
            _ if beat => (0.007, 0.025),
            _ => (0.007, 0.057),
        };
        // The bright strike decays independently of the longer, round fundamental.
        let strike = |ratio: f64, from: f32, to: f32, fall: f64, end: f64| Strike {
            phase: place(step * ratio),
            lost: first - into + QUANTUM - lost..first - into + QUANTUM,
            step: (step * ratio) as u32,
            depth: Curve::new(step as f32 * from).ramp(step as f32 * to, frames(fall)),
            end: frames(end),
        };
        let strike = match voice {
            SOFT_KEYS => Some(strike(2.003, 0.31 + tone * 0.016, 0.045, 0.46, 0.7)),
            TINES => Some(strike(2.006, 0.13 + tone * 0.005, 0.018, 0.24, 0.36)),
            _ => None,
        };

        let side = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        Voice {
            id,
            bus: note.bus,
            pan: [side.cos(), side.sin()],
            filter: Coefficients::lowpass(cutoff.value(0.0), q),
            memory: [0.0; 4],
            start,
            first,
            end: frame(start + length as f64),
            length,
            attack,
            envelope,
            cutoff,
            q,
            parts,
            strike,
            settle: (frames(settle.0), frames(settle.1)),
            release: if beat { (0.011, 1.2) } else if short { (0.075, 1.2) } else if bloom { (0.265, 1.9) } else { (0.16, 1.2) },
            drop: f32::INFINITY,
            hurried: false,
        }
    }

    /// `drop` of soundNote. A note that did not begin yet never does.
    pub fn release(&mut self, at: f64) {
        let at = (at * RATE as f64 - self.start) as f32;
        if at >= self.length {
            return;
        }
        if at <= 0.0 {
            self.end = self.first;
            return;
        }
        self.drop = at.max(frames(0.04));
        self.envelope.release(self.drop, frames(0.004), frames(self.release.0 as f64));
        self.end = frame(self.start + (self.drop + frames(self.release.1 as f64)).min(self.length) as f64);
    }

    /// Ends the note within milliseconds, to make room.
    pub fn hurry(&mut self, now: u64) {
        self.drop = (now as f64 - self.start) as f32;
        self.envelope.release(self.drop, 0.0, frames(0.003));
        self.hurried = true;
    }

    pub fn released(&self, now: u64) -> bool {
        (now as f64 - self.start) as f32 >= self.drop
    }

    /// It began, and nobody made it hurry.
    pub fn sounds(&self, now: u64) -> bool {
        (self.first..self.end).contains(&now) && !self.hurried
    }

    pub fn ended(&self, now: u64) -> bool {
        now >= self.end
    }

    pub fn starts_after(&self, frame: u64) -> bool {
        self.first > frame
    }

    /// The height of its envelope, and before the peak that of the peak.
    pub fn loudness(&self, now: u64) -> f32 {
        self.envelope.value(((now as f64 - self.start) as f32).max(self.attack))
    }

    /// The next `frames` of the oscillators under the envelope, before the filter, whose
    /// coefficients at the end of the block it returns.
    pub fn render(&mut self, waves: &Waves, now: u64, frames: usize, out: &mut Block) -> Coefficients {
        *out = [0.0; BLOCK];
        let from = self.first.saturating_sub(now) as usize;
        if from >= frames || self.ended(now) {
            return self.filter;
        }
        let at = (now as f64 - self.start) as f32;
        let middle = at + frames as f32 / 2.0;
        let flat = exp2(-std::f32::consts::LOG2_E * (middle - self.settle.0).max(0.0) / self.settle.1);
        for (i, part) in self.parts.iter_mut().flatten().enumerate() {
            let cents = part.cents * flat;
            let step = if cents.abs() < 1e-3 { part.step } else { part.step * exp2(cents / 1200.0) as f64 };
            let step = step as u32;
            // So that the first frame is the start of a cycle.
            let begin = part.phase.wrapping_sub(step.wrapping_mul(from as u32));
            match &mut self.strike {
                Some(strike) if i == 0 => {
                    let phases = strike.bend(now, at, from, frames, &mut part.phase, step);
                    add_sines(&phases, part.level, out);
                }
                _ => {
                    waves.add(part.shape, begin, step, part.level, out);
                    part.phase = begin.wrapping_add(step.wrapping_mul(frames as u32));
                }
            }
        }
        if self.strike.as_ref().is_some_and(|s| at >= s.end) {
            self.strike = None;
        }

        let mut envelope = [0.0; BLOCK];
        self.envelope.fill(at, &mut envelope);
        out.iter_mut().zip(&envelope).for_each(|(y, e)| *y *= e);
        out[..from].fill(0.0);
        if self.end < now + frames as u64 {
            out[(self.end - now) as usize..].fill(0.0);
        }
        if at >= self.drop && envelope[frames - 1] < 2.0 * FLOOR {
            self.end = now;
        }
        Coefficients::lowpass(self.cutoff.value(at + frames as f32), self.q)
    }
}

impl Strike {
    /// The phases of an oscillator with this step, moved by the strike.
    fn bend(&mut self, now: u64, at: f32, from: usize, frames: usize, phase: &mut u32, step: u32) -> [u32; BLOCK] {
        let mut depth = [0.0; BLOCK];
        self.depth.fill(at, &mut depth);
        let last = ((self.end - at).ceil().max(0.0) as usize).min(BLOCK);
        depth[last..].fill(0.0);
        depth[..from].fill(0.0);
        let [lost, found] = [self.lost.start, self.lost.end].map(|frame| (frame.saturating_sub(now) as usize).min(BLOCK));
        depth[lost..found].fill(0.0);

        let begin = self.phase.wrapping_sub(self.step.wrapping_mul(from as u32));
        let phases = std::array::from_fn(|i| begin.wrapping_add(self.step.wrapping_mul(i as u32)));
        self.phase = begin.wrapping_add(self.step.wrapping_mul(frames as u32));
        let mut bend = [0.0; BLOCK];
        add_sines(&phases, 1.0, &mut bend);

        // Two loops: only adding up depends on the frame before.
        let moves: [i32; BLOCK] = std::array::from_fn(|i| (bend[i] * depth[i]) as i32);
        let mut bent = [0; BLOCK];
        let mut place = phase.wrapping_sub(step.wrapping_mul(from as u32));
        for i in 0..BLOCK {
            bent[i] = place;
            place = place.wrapping_add(step).wrapping_add(moves[i] as u32);
        }
        *phase = if frames < BLOCK { bent[frames] } else { place };
        bent
    }
}
