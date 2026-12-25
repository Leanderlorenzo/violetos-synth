//! The notes of a chord and its name: `voicing`, `pulse` and `expand` of synth-voice.js.
use crate::types::{Event, Note, KEYS};

pub const BLOOM: u8 = 5;
pub const TINES: u8 = 6;
pub const STRUM: u8 = 1;
pub const ARP: u8 = 2;
pub const PULSE: u8 = 3;
/// Four of them make one beat at 69 BPM.
pub const PULSE_STEP: f64 = 15.0 / 69.0;
const ARP_STEP: f64 = 0.1875;

const SCALE: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
/// Triads in a narrow register above a separate bass.
const CHORDS: [[i32; 5]; 7] = [
    [-12, 0, 4, 7, 12],
    [-10, 2, 5, 9, 14],
    [-8, -1, 4, 7, 11],
    [-7, 0, 5, 9, 12],
    [-17, -1, 2, 7, 11],
    [-15, 0, 4, 9, 12],
    [-13, -1, 2, 5, 11],
];

/// Tines play a lead, one note or two, except in Pulse.
pub fn melodic(voice: u8, mode: u8) -> bool {
    voice == TINES && mode != PULSE
}

pub fn name(e: &Event) -> String {
    let i = usize::from(e.i);
    let root = KEYS[(usize::from(e.key) + SCALE[i] as usize) % 12];
    if melodic(e.voice, e.mode) {
        return root.into();
    }
    match e.color {
        0 => format!("{root}{}", ["", "m", "m", "", "", "m", "dim"][i]),
        color => format!("{root}{}{}", ["maj", "m", "m", "maj", "", "m", "ø"][i], if color == 1 { 7 } else { 9 }),
    }
}

/// The pitch of a scale degree, in semitones from the middle octave's root.
fn degree(i: usize) -> i32 {
    SCALE[i % 7] + 12 * (i / 7) as i32 - 12
}

/// The `j`th pitch of a chord, or None after its last.
fn pitch(e: &Event, j: usize) -> Option<i32> {
    let i = usize::from(e.i);
    match (e.voice, e.color) {
        (TINES, color) => {
            // The seven pads stay in one singing register.
            let root = SCALE[i] + if i < 3 { 12 } else { 0 };
            match (j, color) {
                (0, _) => Some(root),
                (1, 1) => Some(root + 7),
                (1, 2) => Some(root + 12),
                _ => None,
            }
        }
        (0..=3, 0) => CHORDS[i].get(j).copied(),
        // Its third degree is inverted, near the chords beside it.
        (BLOOM, 0) if i == 2 => [-5, -1, 4].get(j).copied(),
        (_, color) => (j < 3 + usize::from(color)).then(|| degree(i + 2 * j)),
    }
}

/// The pitches of a chord.
pub fn voicing(e: &Event) -> impl Iterator<Item = i32> + '_ {
    (0..).map_while(|j| pitch(e, j))
}

/// Seconds between the notes of a chord that is struck at once.
pub fn spread(mode: u8) -> f64 {
    if mode == STRUM { 0.047 } else { 0.006 }
}

/// One note of a held Arp or Pulse; `at` counts from the pad's start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub pitch: i32,
    pub j: u8,
    pub at: f64,
    pub gate: f64,
}

/// The `n`th note of a held Arp or Pulse.
pub fn pulse(e: &Event, n: usize) -> Step {
    if e.mode == PULSE {
        // A long root and two short upbeats.
        let k = n % 3;
        let third = [2, 4, 4][usize::from(e.color)];
        let fifth = [4, 6, 8][usize::from(e.color)];
        return Step {
            pitch: degree(usize::from(e.i) + [0, third, fifth][k]),
            j: k as u8,
            at: (4 * (n / 3) + [0, 2, 3][k]) as f64 * PULSE_STEP,
            gate: if k == 0 { 2.0 } else { 1.0 } * PULSE_STEP,
        };
    }
    let j = [0, 2, 3, 4, 1, 2, 4, 3][n % 8] % voicing(e).count();
    Step { pitch: pitch(e, j).unwrap_or(0), j: j as u8, at: n as f64 * ARP_STEP, gate: ARP_STEP }
}

/// A note of the loop: `note.at` counts from the loop's start.
#[derive(Clone, Copy, Debug)]
pub struct LoopNote {
    pub note: Note,
    pub gate: f64,
}

/// The note of an event; the loop's notes have a `bus`.
pub fn note(e: &Event, bus: Option<u8>, step: &Step, at: f64, tone: u8) -> Note {
    Note {
        bus,
        key: e.key,
        voice: e.voice,
        mode: e.mode,
        color: e.color,
        pitch: step.pitch,
        j: step.j,
        at,
        tone,
        short: e.mode >= ARP,
    }
}

/// The notes of a recorded event that ended, in order.
pub fn expand(e: &Event) -> Vec<LoopNote> {
    let Some(gate) = e.gate else { return Vec::new() };
    let play = |s: Step| LoopNote { note: note(e, Some(e.layer), &s, e.at + s.at, 0), gate: s.gate.min(gate - s.at) };
    if e.mode >= ARP {
        return (0..).map(|n| pulse(e, n)).take_while(|s| s.at < gate - 0.00001).map(play).collect();
    }
    voicing(e)
        .enumerate()
        .map(|(j, pitch)| Step { pitch, j: j as u8, at: j as f64 * spread(e.mode), gate })
        .take_while(|s| s.at < gate)
        .map(play)
        .collect()
}
