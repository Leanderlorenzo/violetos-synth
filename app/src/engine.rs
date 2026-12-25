//! The instrument's sound: soundNote and effects of synth-voice.js, computed as Chrome's Web Audio
//! would do it, for one core of an emulated phone.
mod compressor;
mod curve;
mod fft;
mod filter;
mod hall;
mod voice;
mod wave;

use crate::types::{Note, NoteId, Sounds, MAX_LAYERS, RATE};
use compressor::Compressor;
use curve::Glide;
use filter::{Coefficients, Filters};
use hall::Hall;
use voice::Voice;
use wave::{sine, Waves};

/// Envelopes and filters move from block to block; everything inside is a plain loop over arrays.
const BLOCK: usize = 64;
type Block = [f32; BLOCK];

/// So many notes may sound at once, see `steal`.
const NOTES: usize = 48;
/// Room for these, for others that just had to end, and for those that the loop announced.
const ROOM: usize = 160;
/// After the last note the hall is heard for so long.
const TAIL: u64 = 7 * RATE as u64;

const SCOPE: usize = 2048;

/// Input's Q, in decibels.
const Q: f32 = -2.0;

pub struct Engine {
    frame: u64,
    waves: Waves,
    voices: Vec<Voice>,
    ids: u32,
    /// The loop's channels.
    buses: [Glide; MAX_LAYERS],
    /// The effects: `input`'s frequency, and the gains `dry`, `chorus` and `send`.
    cutoff: Glide,
    dry: Glide,
    chorus: Glide,
    send: Glide,
    filter: Coefficients,
    memory: [[f32; 2]; 4],
    taps: Taps,
    hall: Hall,
    master: Compressor,
    scope: [f32; SCOPE],
    /// Frames since the last note.
    rest: u64,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    pub fn new() -> Engine {
        // What an AudioParam is before the first `set`.
        const HZ: f32 = 350.0;
        Engine {
            frame: 0,
            waves: Waves::new(),
            voices: Vec::with_capacity(ROOM),
            ids: 0,
            buses: [Glide::new(1.0, 0.009); MAX_LAYERS],
            cutoff: Glide::new(HZ, 0.012),
            dry: Glide::new(1.0, 0.024),
            chorus: Glide::new(1.0, 0.022),
            send: Glide::new(1.0, 0.032),
            filter: Coefficients::lowpass(HZ, Q),
            memory: [[0.0; 2]; 4],
            taps: Taps::new(),
            hall: Hall::new(),
            master: Compressor::new(),
            scope: [0.0; SCOPE],
            rest: TAIL,
        }
    }

    /// Gets a part of the hall ready that will be needed later. Returns false when there is none left.
    pub fn prepare(&mut self) -> bool {
        self.hall.prepare()
    }

    /// The next frames, any number.
    pub fn render(&mut self, out: &mut [[f32; 2]]) {
        for out in out.chunks_mut(BLOCK) {
            let frames = out.len();
            let (mut left, mut right) = ([0.0; BLOCK], [0.0; BLOCK]);
            self.notes(frames, &mut left, &mut right);
            self.process(frames, &mut left, &mut right);
            self.master.run(&mut left, &mut right, frames);
            for (i, out) in out.iter_mut().enumerate() {
                *out = [left[i], right[i]];
                self.scope[(self.frame as usize + i) % SCOPE] = (left[i] + right[i]) * 0.5;
            }
            self.frame += frames as u64;
        }
    }

    /// Cuts everything at once, with all tails.
    pub fn silence(&mut self) {
        self.voices.clear();
        self.memory = [[0.0; 2]; 4];
        self.taps.silence();
        self.hall.silence();
        self.master.silence();
        self.scope = [0.0; SCOPE];
        self.rest = TAIL;
    }

    /// Nothing can be heard any more, tails included: rendering can stop until the next note.
    pub fn idle(&self) -> bool {
        self.rest >= TAIL
    }

    /// What getFloatTimeDomainData of an AnalyserNode after the compressor gives: the last frames,
    /// both sides together, the newest at the end.
    pub fn scope(&self, wave: &mut [f32; SCOPE]) {
        let at = self.frame as usize % SCOPE;
        wave[..SCOPE - at].copy_from_slice(&self.scope[at..]);
        wave[SCOPE - at..].copy_from_slice(&self.scope[..at]);
    }

    /// The sum of the notes at the input of the effects.
    fn notes(&mut self, frames: usize, left: &mut Block, right: &mut Block) {
        let buses = self.buses.map(|bus| bus.value);
        let after = self.buses.each_mut().map(|bus| bus.slide(frames));
        self.steal();
        self.voices.retain(|voice| !voice.ended(self.frame));
        self.rest = if self.voices.is_empty() { self.rest + frames as u64 } else { 0 };
        for voices in self.voices.chunks_mut(4) {
            if voices.iter().all(|voice| voice.starts_after(self.frame + frames as u64 - 1)) {
                continue;
            }
            let mut signals = [[0.0; BLOCK]; 4];
            let mut memory = [[0.0; 4]; 4];
            let mut from = [self.filter; 4];
            let mut to = from;
            for (lane, voice) in voices.iter_mut().enumerate() {
                from[lane] = voice.filter;
                to[lane] = voice.render(&self.waves, self.frame, frames, &mut signals[lane]);
                voice.filter = to[lane];
                (0..4).for_each(|i| memory[i][lane] = voice.memory[i]);
            }
            // Filled in place: with `from_fn` the compiler filters only two notes at a time.
            let mut fours = [[0.0; 4]; BLOCK];
            for (i, four) in fours.iter_mut().enumerate() {
                (0..4).for_each(|lane| four[lane] = signals[lane][i]);
            }
            let mut filters = Filters::new(memory, from, to, frames);
            filters.run(&mut fours[..frames]);
            for (i, four) in fours.iter().enumerate() {
                (0..4).for_each(|lane| signals[lane][i] = four[lane]);
            }
            for (lane, voice) in voices.iter_mut().enumerate() {
                (0..4).for_each(|i| voice.memory[i] = filters.memory[i][lane]);
                let bus = voice.bus.map_or([1.0; 2], |bus| [buses[bus as usize], after[bus as usize]]);
                for (out, pan) in [&mut *left, &mut *right].into_iter().zip(voice.pan) {
                    Slope::new(pan * bus[0], pan * bus[1], frames).add(&signals[lane], out);
                }
            }
        }
    }

    /// From `input` to the compressor.
    fn process(&mut self, frames: usize, left: &mut Block, right: &mut Block) {
        let target = Coefficients::lowpass(self.cutoff.slide(frames), Q);
        let mut filters = Filters::new(self.memory, [self.filter; 2], [target; 2], frames);
        self.filter = target;
        let mut signals: [[f32; 2]; BLOCK] = std::array::from_fn(|i| [left[i], right[i]]);
        filters.run(&mut signals[..frames]);
        // After the last note these would become so small that many processors slow down.
        self.memory = filters.memory.map(|row| row.map(|x| if x.abs() < 1e-20 { 0.0 } else { x }));

        let mut taps = [[0.0; BLOCK]; 2];
        self.taps.run(self.frame, &signals, frames, &mut taps);
        let [dry, chorus, send] = [&mut self.dry, &mut self.chorus, &mut self.send].map(|glide| Slope::new(glide.value, glide.slide(frames), frames));
        for i in 0..BLOCK {
            left[i] = signals[i][0] * dry.at(i) + taps[0][i] * chorus.at(i);
            right[i] = signals[i][1] * dry.at(i) + taps[1][i] * chorus.at(i);
        }
        let mut hall = [[0.0; BLOCK]; 2];
        let [hall_left, hall_right] = &mut hall;
        self.hall.run(&left[..frames], &right[..frames], [&mut hall_left[..frames], &mut hall_right[..frames]]);
        for i in 0..BLOCK {
            left[i] += hall[0][i] * send.at(i);
            right[i] += hall[1][i] * send.at(i);
        }
    }

    /// While nothing sounds perhaps nothing is rendered either, so the dials have no time to slide.
    fn settle(&mut self) {
        if self.idle() {
            let effects = [&mut self.cutoff, &mut self.dry, &mut self.chorus, &mut self.send];
            effects.into_iter().chain(&mut self.buses).for_each(|glide| glide.value = glide.target);
            self.filter = Coefficients::lowpass(self.cutoff.value, Q);
        }
    }

    /// Ends notes early while too many sound: the quietest that was let go, or else the quietest.
    fn steal(&mut self) {
        let now = self.frame;
        for _ in NOTES..self.voices.iter().filter(|voice| voice.sounds(now)).count() {
            // A held note ranks above all others, because no envelope reaches 1.
            let rank = |voice: &Voice| voice.loudness(now) + !voice.released(now) as u8 as f32;
            let sounding = self.voices.iter_mut().filter(|voice| voice.sounds(now));
            if let Some(voice) = sounding.min_by(|a, b| rank(a).total_cmp(&rank(b))) {
                voice.hurry(now);
            }
        }
    }
}

impl Sounds for Engine {
    fn now(&self) -> f64 {
        self.frame as f64 / RATE as f64
    }

    fn note(&mut self, note: &Note) -> NoteId {
        self.ids = self.ids.wrapping_add(1);
        let id = NoteId(self.ids);
        if self.voices.len() < ROOM {
            self.voices.push(Voice::new(id, &Note { at: note.at.max(self.now()), ..*note }));
        }
        self.rest = 0;
        id
    }

    fn release(&mut self, id: NoteId, at: f64) {
        let at = at.max(self.now());
        if let Some(voice) = self.voices.iter_mut().find(|voice| voice.id == id) {
            voice.release(at);
        }
    }

    fn effects(&mut self, tone: u8, space: u8, reverb: u8) {
        let (s, r) = (space as f32 / 100.0, reverb as f32 / 100.0);
        self.cutoff.target = 430.0 * 31f32.powf(tone as f32 / 100.0);
        self.dry.target = (1.0 - 0.24 * s) * (1.0 - 0.27 * r);
        self.chorus.target = 0.57 * s.powf(1.55);
        self.send.target = r * (0.39 + 0.28 * r);
        self.settle();
    }

    fn bus(&mut self, layer: u8, open: bool) {
        self.buses[layer as usize].target = open as u8 as f32;
        self.settle();
    }
}

/// A gain within a block.
struct Slope {
    from: f32,
    step: f32,
}

impl Slope {
    fn new(from: f32, to: f32, frames: usize) -> Slope {
        Slope { from, step: (to - from) / frames as f32 }
    }

    #[inline(always)]
    fn at(&self, frame: usize) -> f32 {
        self.from + self.step * frame as i32 as f32
    }

    /// Not inlined, or it is unrolled into hundreds of instructions that are slower.
    #[inline(never)]
    fn add(&self, signal: &Block, out: &mut Block) {
        for i in 0..BLOCK {
            out[i] += signal[i] * self.at(i);
        }
    }
}

/// The chorus: two readings of one delay line, moved by two slow sines, give Space a moving stereo
/// image even when the hall is completely off.
struct Taps {
    line: [f32; LINE],
}

const LINE: usize = 2048;

impl Taps {
    fn new() -> Taps {
        Taps { line: [0.0; LINE] }
    }

    fn silence(&mut self) {
        self.line = [0.0; LINE];
    }

    fn run(&mut self, now: u64, input: &[[f32; 2]; BLOCK], frames: usize, out: &mut [Block; 2]) {
        for (i, [left, right]) in input[..frames].iter().enumerate() {
            self.line[(now as usize + i) % LINE] = left + right;
        }
        for (out, (delay, depth, hz)) in out.iter_mut().zip([(0.015, -0.0018, 0.219), (0.027, 0.0018, 0.31)]) {
            let delay = |frame: u64| {
                let turn = (frame as f64 * (hz / RATE as f64)).fract() as f32;
                (delay + depth * sine((turn - turn.round()) * std::f32::consts::TAU)) * RATE as f32
            };
            let (from, to) = (delay(now), delay(now + frames as u64));
            let step = (to - from) / frames as f32;
            for (i, y) in out[..frames].iter_mut().enumerate() {
                let back = from + step * i as i32 as f32;
                let whole = back as usize;
                let rest = back - whole as i32 as f32;
                let at = now as usize + i + LINE - whole;
                let (near, far) = (self.line[at % LINE], self.line[(at + LINE - 1) % LINE]);
                *y = near + (far - near) * rest;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the compressor adds to every time.
    const AHEAD: usize = 288;

    fn note(voice: u8, at: usize) -> Note {
        Note { bus: None, key: 0, voice, mode: 0, color: 0, pitch: 0, j: 0, at: at as f64 / RATE as f64, tone: 55, short: false }
    }

    fn render(engine: &mut Engine, frames: usize, block: usize) -> Vec<[f32; 2]> {
        let mut out = vec![[0.0; 2]; frames];
        out.chunks_mut(block).for_each(|out| engine.render(out));
        out
    }

    fn power(sound: impl Iterator<Item = [f32; 2]>) -> f32 {
        sound.map(|[left, right]| left * left + right * right).sum()
    }

    #[test]
    fn any_block_size_sounds_the_same() {
        let sound = |block| {
            let mut engine = Engine::new();
            engine.effects(55, 35, 35);
            for voice in 0..8 {
                engine.note(&note(voice, 100 + 777 * voice as usize));
            }
            render(&mut engine, 24_000, block)
        };
        let (a, b) = (sound(1024), sound(100));
        let difference = a.iter().zip(&b).map(|(a, b)| [a[0] - b[0], a[1] - b[1]]);
        assert!(power(difference) < 1e-6 * power(a.iter().copied()));
    }

    #[test]
    fn notes_start_and_end_on_their_frame() {
        let sound = |release: bool| {
            let mut engine = Engine::new();
            engine.effects(55, 0, 0);
            let id = engine.note(&note(0, 1000));
            if release {
                engine.release(id, 5000.0 / RATE as f64);
            }
            render(&mut engine, 9000, 512)
        };
        let (held, released) = (sound(false), sound(true));
        let start = held.iter().position(|&x| x != [0.0; 2]).unwrap() - AHEAD;
        assert!((1000..1003).contains(&start), "{start}");
        let end = (0..9000).find(|&i| held[i] != released[i]).unwrap() - AHEAD;
        assert!((5000..5003).contains(&end), "{end}");
    }

    #[test]
    fn a_note_may_begin_with_the_last_frame_of_a_block() {
        let mut engine = Engine::new();
        let id = engine.note(&note(1, BLOCK - 1));
        engine.release(id, 0.5);
        assert!(power(render(&mut engine, 4800, 512).into_iter()) > 0.1);
    }

    #[test]
    fn times_in_the_past_mean_now() {
        let mut engine = Engine::new();
        render(&mut engine, 4096, 512);
        let id = engine.note(&note(0, 10));
        let sound = render(&mut engine, 4096, 512);
        assert!((AHEAD..AHEAD + 3).contains(&sound.iter().position(|&x| x != [0.0; 2]).unwrap()));
        let before = engine.voices[0].loudness(engine.frame);
        engine.release(id, 4500.0 / RATE as f64);
        assert_eq!(engine.voices[0].loudness(engine.frame), before);
        render(&mut engine, 2 * RATE as usize, 512);
        assert!(engine.voices.is_empty());
    }

    #[test]
    fn it_is_idle_after_the_tail_and_after_silence() {
        let mut engine = Engine::new();
        assert!(engine.idle());
        engine.effects(55, 35, 100);
        engine.note(&Note { mode: 3, j: 1, short: true, ..note(3, 0) });
        assert!(!engine.idle());
        render(&mut engine, 5 * RATE as usize, 512);
        assert!(!engine.idle());
        let last = render(&mut engine, 5 * RATE as usize / 2, 512);
        assert!(engine.idle());
        assert!(last[last.len() - 512..].iter().flatten().all(|x| x.abs() < 1e-5));

        engine.note(&Note { at: engine.now(), ..note(1, 0) });
        render(&mut engine, 24_000, 512);
        engine.silence();
        assert!(engine.idle());
        assert!(render(&mut engine, 24_000, 512).iter().all(|&x| x == [0.0; 2]));
    }

    #[test]
    fn the_scope_shows_the_last_frames() {
        let mut engine = Engine::new();
        engine.note(&note(4, 0));
        let sound = render(&mut engine, 5000, 333);
        let mut wave = [0.0; SCOPE];
        engine.scope(&mut wave);
        for (x, [left, right]) in wave.iter().zip(&sound[5000 - SCOPE..]) {
            assert_eq!(*x, (left + right) * 0.5);
        }
    }

    #[test]
    fn a_layer_can_be_muted_at_any_time() {
        let mut engine = Engine::new();
        engine.effects(55, 0, 0);
        engine.bus(1, false);
        engine.note(&Note { bus: Some(1), ..note(3, 0) });
        assert!(render(&mut engine, 4800, 512).iter().all(|&x| x == [0.0; 2]));
        engine.note(&Note { bus: Some(0), ..note(3, 4800) });
        assert!(power(render(&mut engine, 4800, 512).into_iter()) > 0.1);
        engine.bus(0, false);
        engine.bus(1, true);
        render(&mut engine, 9600, 512);
        engine.bus(1, false);
        render(&mut engine, 9600, 512);
        assert!(power(render(&mut engine, 4800, 512).into_iter()) < 1e-10);
    }

    #[test]
    fn too_many_notes_end_those_that_were_let_go() {
        let mut engine = Engine::new();
        let ids: Vec<NoteId> = (0..NOTES).map(|_| engine.note(&note(1, 0))).collect();
        render(&mut engine, 9600, 512);
        engine.release(ids[5], 0.2);
        engine.release(ids[9], 0.2);
        // Announced a little early, like the loop does it.
        let new = [engine.note(&note(2, 9700)), engine.note(&note(2, 9800))];
        render(&mut engine, 4800, 512);
        let left: Vec<NoteId> = engine.voices.iter().map(|voice| voice.id).collect();
        assert_eq!(left.len(), NOTES);
        assert!(new.iter().all(|id| left.contains(id)) && !left.contains(&ids[5]) && !left.contains(&ids[9]));
        // One that still rises is not the quietest.
        let new = engine.note(&note(1, 0));
        render(&mut engine, 4800, 512);
        assert!(engine.voices.len() == NOTES && engine.voices.iter().any(|voice| voice.id == new));
        for _ in 0..500 {
            engine.note(&note(2, 0));
        }
        render(&mut engine, 4800, 512);
        assert_eq!((engine.voices.len(), engine.voices.capacity()), (NOTES, ROOM));
    }
}
