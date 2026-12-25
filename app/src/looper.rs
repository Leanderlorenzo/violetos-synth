//! What the instrument decides: the pads, the loop and its layers, the sheets and the texts
//! (synth.js). The page started notes from timers, up to 95 ms ahead; here `advance` starts each
//! one in the block of sound where it falls, so an input acts on everything that comes after it.
use std::ops::Range;
use std::sync::Arc;

use crate::types::*;
use crate::voice::{self, LoopNote, Step, ARP, PULSE, TINES};

/// The longest take, in seconds.
const LIMIT: f64 = 24.0;
/// How long the glass moves after the last note was let go.
const TAIL: f64 = 7.0;
/// The most characters of a track's name.
const NAME: usize = 32;

/// What changed and must be written.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saves {
    pub sound: Option<Sound>,
    /// All of them, newest first.
    pub tracks: Option<Vec<Arc<Track>>>,
}

/// A pad under a finger.
struct Held {
    finger: u8,
    /// `at` is when it was struck, on the engine's clock.
    event: Event,
    /// Its place in the take, if it is recorded.
    recorded: Option<usize>,
    /// Notes of its Arp or Pulse so far.
    n: usize,
    notes: Vec<NoteId>,
}

/// A note of the loop which its pad still holds.
struct Ringing {
    id: NoteId,
    layer: u8,
    end: f64,
    /// Notes of an Arp ring on after the pad.
    rings_on: bool,
}

/// What follows once the take is saved or given up.
enum Then {
    Stay,
    New,
    Load(Arc<Track>),
}

enum Page {
    None,
    Confirm(Then),
    Name(String, Then),
    Library,
    Remove(Arc<Track>),
}

#[derive(Clone, Copy, PartialEq)]
enum Turning {
    No,
    Yes,
    /// Something else took over; the finger is still on the dial.
    Cut,
}

pub struct Looper {
    sound: Sound,
    tracks: Vec<Arc<Track>>,
    /// The saved track that the take came from.
    current: Option<Arc<Track>>,
    /// The take differs from `current`.
    dirty: bool,
    saves: Saves,
    page: Page,

    text: String,
    small: String,
    shown: u8,
    /// When the glass comes to rest.
    tail: f64,
    awake: bool,

    held: Vec<Held>,
    /// Of each dial.
    turning: [Turning; 3],

    transport: Transport,
    /// The loop closes when the last pad is let go.
    finishing: bool,
    committing: bool,
    events: Vec<Event>,
    muted: Vec<bool>,
    length: f64,
    /// When the take, or the loop's first pass, began.
    origin: f64,

    /// The notes of `events` in the order of the loop, and the next of them.
    queue: Vec<LoopNote>,
    cursor: usize,
    pass: f64,
    ringing: Vec<Ringing>,

    /// The layer being recorded and how many events it has.
    overdub: Option<u8>,
    taken: usize,
    erasing: bool,

    /// The time of what is being decided, and the end of the sound that was decided.
    now: f64,
    horizon: f64,
}

/// As in the original, `low` wins when the limits cross.
fn cap(x: f64, low: f64, high: f64) -> f64 {
    x.min(high).max(low)
}

/// One decimal. JavaScript rounds a half up, Rust to even.
fn tenths(x: f64) -> String {
    let half = (x * 4.0).fract() == 0.0;
    format!("{:.1}", if half { x + 1e-9 } else { x })
}

fn event_name(i: u8, sound: &Sound) -> String {
    voice::name(&event(i, sound, 0, 0.0))
}

fn event(i: u8, sound: &Sound, layer: u8, at: f64) -> Event {
    Event { i, key: sound.key, voice: sound.voice, mode: sound.mode, color: sound.color, layer, at, gate: None }
}

impl Looper {
    pub fn new(sound: Sound, tracks: Vec<Track>) -> Looper {
        let mut looper = Looper {
            sound,
            tracks: tracks.into_iter().map(Arc::new).collect(),
            current: None,
            dirty: false,
            saves: Saves::default(),
            page: Page::None,
            text: String::new(),
            small: String::new(),
            shown: 0,
            tail: 0.0,
            awake: false,
            held: Vec::new(),
            turning: [Turning::No; 3],
            transport: Transport::Idle,
            finishing: false,
            committing: false,
            events: Vec::new(),
            muted: Vec::new(),
            length: 0.0,
            origin: 0.0,
            queue: Vec::new(),
            cursor: 0,
            pass: 0.0,
            ringing: Vec::new(),
            overdub: None,
            taken: 0,
            erasing: false,
            now: 0.0,
            horizon: 0.0,
        };
        looper.paint();
        looper
    }

    pub fn take_saves(&mut self) -> Saves {
        std::mem::take(&mut self.saves)
    }

    /// What was shown as saved is not.
    pub fn not_saved(&mut self, why: &str) {
        self.text = "Not saved".into();
        self.small = why.into();
        self.dirty = true;
    }

    pub fn input(&mut self, sounds: &mut impl Sounds, input: Input) {
        self.now = sounds.now();
        match input {
            Input::Lift { finger } => self.release(sounds, finger),
            Input::DialDone { index } => {
                let turning = self.turning.get_mut(usize::from(index));
                if turning.is_some_and(|turning| std::mem::replace(turning, Turning::No) == Turning::Yes) {
                    self.paint();
                    self.save();
                }
            }
            Input::Leave => {
                self.page = Page::None;
                self.settle(sounds);
                self.turning = [Turning::No; 3];
            }
            _ if matches!(self.page, Page::None) => self.touch(sounds, input),
            // A sheet covers the instrument: a touch from before it was seen is not for a pad.
            _ => self.answer(sounds, input),
        }
    }

    /// An input to the instrument itself.
    fn touch(&mut self, sounds: &mut impl Sounds, input: Input) {
        match input {
            Input::Press { finger, pad } if pad < 7 => self.hit(sounds, finger, pad),
            Input::Glide { finger, pad } if pad < 7 && self.held.iter().any(|p| p.finger == finger) => {
                self.hit(sounds, finger, pad)
            }
            Input::Dial { index, value } => self.dial(sounds, index, value),
            Input::Voicing(color) if color < 3 && color != self.sound.color => self.revoice(sounds, color),
            Input::NextKey => self.change(sounds, |sound| sound.key = (sound.key + 7) % 12),
            Input::NextPreset => self.change(sounds, |sound| {
                sound.voice = (sound.voice + 1) % PRESETS.len() as u8;
                if sound.voice == TINES {
                    sound.color = 0;
                }
            }),
            Input::NextMode => self.change(sounds, |sound| sound.mode = (sound.mode + 1) % MODES.len() as u8),
            Input::Loop => match self.transport {
                Transport::Idle => self.arm(sounds),
                Transport::Armed => self.pause(sounds, true),
                Transport::Record if self.held.is_empty() => self.commit(sounds, true),
                Transport::Record => self.finishing = true,
                Transport::Play => self.pause(sounds, false),
                Transport::Paused => self.play(sounds),
            },
            Input::New => {
                self.settle(sounds);
                self.confirm(sounds, Then::New);
            }
            Input::Library => {
                if self.transport == Transport::Play {
                    self.finish_layer(sounds);
                    self.hush(sounds);
                } else {
                    self.settle(sounds);
                }
                self.page = Page::Library;
            }
            Input::Save if !self.events.is_empty() => {
                self.settle(sounds);
                if !self.events.is_empty() {
                    self.ask_name(Then::Stay);
                }
            }
            Input::Layer(layer) if usize::from(layer) < self.muted.len() && !self.queue.is_empty() => {
                if self.erasing {
                    self.erase(sounds, layer);
                } else if self.overdub != Some(layer) {
                    let muted = &mut self.muted[usize::from(layer)];
                    *muted = !*muted;
                    self.dirty = true;
                    self.mix(sounds);
                }
            }
            Input::AddLayer if self.can_add() => self.add_layer(sounds),
            Input::FinishLayer => self.finish_layer(sounds),
            Input::Trash if self.overdub.is_none() && !self.queue.is_empty() => self.erasing = !self.erasing,
            _ => {}
        }
    }

    /// An input to the sheet that is open.
    fn answer(&mut self, sounds: &mut impl Sounds, input: Input) {
        match (std::mem::replace(&mut self.page, Page::None), input) {
            (_, Input::CloseSheet) => {}
            (Page::Name(_, then), Input::Name(name)) => {
                self.page = Page::Name(name.chars().take(NAME).collect(), then);
            }
            (Page::Name(name, then), Input::ConfirmSave) => {
                let trimmed = name.trim();
                if self.objection(trimmed).is_empty() {
                    self.keep(trimmed.into());
                    self.proceed(sounds, then);
                } else {
                    self.page = Page::Name(name, then);
                }
            }
            (Page::Confirm(then), Input::SaveFirst) => self.ask_name(then),
            (Page::Confirm(then), Input::Discard) => self.proceed(sounds, then),
            (Page::Library, Input::LoadTrack(n)) if n < self.tracks.len() => {
                self.confirm(sounds, Then::Load(self.tracks[n].clone()));
            }
            (Page::Library, Input::StackTrack(n)) if self.tracks.get(n).is_some_and(|t| self.can_stack(t)) => {
                let track = self.tracks[n].clone();
                self.combine(sounds, &track);
            }
            (Page::Library, Input::AskRemove(n)) if n < self.tracks.len() => {
                self.page = Page::Remove(self.tracks[n].clone());
            }
            (Page::Remove(track), Input::Remove) => {
                self.tracks.retain(|t| !Arc::ptr_eq(t, &track));
                if self.current.as_ref().is_some_and(|t| Arc::ptr_eq(t, &track)) {
                    self.current = None;
                }
                self.saves.tracks = Some(self.tracks.clone());
                self.page = Page::Library;
            }
            (Page::Remove(_), Input::Library) => self.page = Page::Library,
            (page, _) => self.page = page,
        }
    }

    /// Starts everything that falls before `until`.
    pub fn advance(&mut self, sounds: &mut impl Sounds, until: f64) {
        self.now = sounds.now();
        if let Some(text) = self.label(self.now) {
            self.text = text;
        }
        let limit = self.origin + LIMIT;
        if self.transport == Transport::Record && limit < until {
            self.patterns(sounds, limit);
            self.now = limit;
            self.commit(sounds, true);
        }
        self.patterns(sounds, until);
        if self.transport == Transport::Play {
            while let Some(at) = self.next().filter(|&at| at < until) {
                self.strike(sounds, at);
                self.step();
            }
        }
        self.ringing.retain(|note| {
            if note.end < until && !note.rings_on {
                sounds.release(note.id, note.end);
            }
            note.end >= until
        });
        self.horizon = until;
    }

    /// The notes of held Arp and Pulse pads.
    fn patterns(&mut self, sounds: &mut impl Sounds, until: f64) {
        for pad in self.held.iter_mut().filter(|p| p.event.mode >= ARP) {
            loop {
                let step = voice::pulse(&pad.event, pad.n);
                let at = pad.event.at + 0.003 + step.at;
                if at >= until {
                    break;
                }
                pad.n += 1;
                // They are short: at most the last four still sound.
                if pad.notes.len() == 4 {
                    pad.notes.remove(0);
                }
                pad.notes.push(sounds.note(&voice::note(&pad.event, None, &step, at, self.sound.tone)));
            }
        }
    }

    fn hit(&mut self, sounds: &mut impl Sounds, finger: u8, i: u8) {
        if self.held.iter().any(|p| p.finger == finger && p.event.i == i) {
            return;
        }
        self.release(sounds, finger);
        self.start(sounds);
        if self.transport == Transport::Armed {
            self.origin = self.now;
            self.state(Transport::Record);
        }
        let mut pad = Held {
            finger,
            event: event(i, &self.sound, 0, self.now),
            recorded: None,
            n: 0,
            notes: Vec::new(),
        };
        let at = (self.now - self.origin).max(0.0);
        if let Some(layer) = self.overdub.filter(|_| self.taken < MAX_NOTES) {
            self.taken += 1;
            pad.recorded = Some(self.events.len());
            self.events.push(event(i, &self.sound, layer, at % self.length));
        } else if self.transport == Transport::Record && self.events.len() < MAX_NOTES {
            pad.recorded = Some(self.events.len());
            self.events.push(event(i, &self.sound, 0, at));
        }
        self.shown = i;
        self.paint();
        if self.sound.mode < ARP {
            for (j, pitch) in voice::voicing(&pad.event).enumerate() {
                let step = Step { pitch, j: j as u8, at: 0.0, gate: 0.0 };
                let at = self.now + 0.004 + j as f64 * voice::spread(self.sound.mode);
                pad.notes.push(sounds.note(&voice::note(&pad.event, None, &step, at, self.sound.tone)));
            }
        }
        self.held.push(pad);
    }

    fn release(&mut self, sounds: &mut impl Sounds, finger: u8) {
        let Some(n) = self.held.iter().position(|p| p.finger == finger) else { return };
        let pad = self.held.remove(n);
        self.tail = self.now + TAIL;
        let longest = if self.transport == Transport::Record { LIMIT } else { self.length };
        if let Some(n) = pad.recorded {
            self.events[n].gate = Some(cap(self.now - pad.event.at, 0.001, longest));
            if self.overdub.is_some() {
                self.enqueue(n..n + 1);
            }
        }
        for id in pad.notes {
            sounds.release(id, self.now);
        }
        if self.held.is_empty() {
            let full = self.events.len() == MAX_NOTES;
            if self.transport == Transport::Record && (self.finishing || full) && !self.committing {
                self.commit(sounds, true);
            } else if self.taken == MAX_NOTES {
                self.finish_layer(sounds);
            }
        }
    }

    fn hush(&mut self, sounds: &mut impl Sounds) {
        while let Some(pad) = self.held.first() {
            self.release(sounds, pad.finger);
        }
        for turning in self.turning.iter_mut().filter(|turning| **turning == Turning::Yes) {
            *turning = Turning::Cut;
        }
    }

    fn dial(&mut self, sounds: &mut impl Sounds, index: u8, value: f32) {
        match self.turning.get_mut(usize::from(index)) {
            None | Some(Turning::Cut) => return,
            Some(turning) => *turning = Turning::Yes,
        }
        let Sound { tone, space, reverb, .. } = &mut self.sound;
        let (label, max, dial) = match index {
            0 => ("Tone", 100, tone),
            1 => ("Space", 100, space),
            _ => ("Reverb", 150, reverb),
        };
        let value = (5.0 * (value / 5.0 + 0.5).floor()).clamp(0.0, max as f32) as u8;
        if *dial == value {
            return;
        }
        *dial = value;
        self.effects(sounds);
        self.show(format!("{label} {value}"));
    }

    /// The key, the sound or the playing style changes.
    fn change(&mut self, sounds: &mut impl Sounds, how: impl Fn(&mut Sound)) {
        self.hush(sounds);
        how(&mut self.sound);
        self.shown = 0;
        self.paint();
        self.save();
    }

    /// Held pads are struck again in the new voicing: a real change in the recorded take.
    fn revoice(&mut self, sounds: &mut impl Sounds, color: u8) {
        self.sound.color = color;
        let struck: Vec<_> = self.held.iter().map(|p| (p.finger, p.event.i)).collect();
        for &(finger, i) in &struck {
            self.release(sounds, finger);
            self.hit(sounds, finger, i);
        }
        if struck.is_empty() {
            self.show(self.voicings()[usize::from(color)].into());
        }
        self.save();
    }

    fn arm(&mut self, sounds: &mut impl Sounds) {
        self.start(sounds);
        self.state(Transport::Armed);
    }

    fn start(&mut self, sounds: &mut impl Sounds) {
        if !self.awake {
            self.awake = true;
            self.effects(sounds);
        }
        self.tail = self.now + TAIL;
    }

    fn effects(&self, sounds: &mut impl Sounds) {
        sounds.effects(self.sound.tone, self.sound.space, self.sound.reverb);
    }

    fn mix(&self, sounds: &mut impl Sounds) {
        for layer in 0..MAX_LAYERS {
            sounds.bus(layer as u8, self.muted.get(layer) == Some(&false));
        }
    }

    fn play(&mut self, sounds: &mut impl Sounds) {
        self.start(sounds);
        self.mix(sounds);
        self.state(Transport::Play);
        self.origin = self.now + 0.004;
        self.pass = 0.0;
        self.cursor = 0;
    }

    fn pause(&mut self, sounds: &mut impl Sounds, clear: bool) {
        // Not after a rest: the glass is still then, and nothing sounds.
        if self.sounding(self.now) {
            self.tail = self.now + TAIL;
        }
        self.finish_layer(sounds);
        self.erasing = false;
        self.finishing = false;
        self.quiet(sounds, 0);
        if clear {
            self.queue.clear();
            self.events.clear();
            self.muted.clear();
            self.current = None;
            self.dirty = false;
        }
        self.state(if self.queue.is_empty() { Transport::Idle } else { Transport::Paused });
    }

    /// Everything stops; a take becomes a loop that waits.
    fn settle(&mut self, sounds: &mut impl Sounds) {
        self.finishing = false;
        self.hush(sounds);
        if self.transport == Transport::Record {
            self.commit(sounds, false);
        } else {
            self.pause(sounds, false);
        }
    }

    /// The take becomes a loop.
    fn commit(&mut self, sounds: &mut impl Sounds, play: bool) {
        self.finishing = false;
        self.committing = true;
        self.hush(sounds);
        self.committing = false;
        if self.events.is_empty() {
            return self.pause(sounds, true);
        }
        // From the first note, where the take began, to the end of the last. Overlapping notes
        // can end in any order, and a rest between two chords belongs to the player.
        let last = self.events.iter().map(|e| e.at + e.gate.unwrap_or(LIMIT)).fold(0.0, f64::max);
        self.length = last.min(self.now - self.origin).clamp(0.06, LIMIT);
        for e in &mut self.events {
            let rest = self.length - e.at;
            e.gate = Some(cap(e.gate.unwrap_or(rest), 0.001, rest));
        }
        self.muted = vec![false];
        self.dirty = true;
        self.events.retain(|e| e.at < self.length);
        self.prepare();
        if play {
            self.play(sounds);
        } else {
            self.pause(sounds, false);
        }
    }

    /// Makes the loop's notes from its events.
    fn prepare(&mut self) {
        self.queue.clear();
        self.enqueue(0..self.events.len());
    }

    /// Adds the notes of some events to the loop. While it plays it goes on where it is.
    fn enqueue(&mut self, events: Range<usize>) {
        for mut note in self.events[events].iter().flat_map(voice::expand) {
            note.note.at %= self.length;
            self.queue.push(note);
        }
        self.queue.sort_by(|a, b| a.note.at.total_cmp(&b.note.at));
        if self.transport == Transport::Play {
            // From one pass early: the division can round, but `next` is compared as in
            // `advance`, so that no note is lost or played twice.
            self.pass = (((self.horizon - self.origin) / self.length).floor() - 1.0).max(0.0);
            self.cursor = 0;
            while self.next().is_some_and(|at| at < self.horizon) {
                self.step();
            }
        }
    }

    /// When the next note of the loop starts.
    fn next(&self) -> Option<f64> {
        self.queue.get(self.cursor).map(|n| self.origin + self.pass * self.length + n.note.at)
    }

    fn step(&mut self) {
        self.cursor += 1;
        if self.cursor == self.queue.len() {
            self.cursor = 0;
            self.pass += 1.0;
        }
    }

    /// Starts the loop's next note, unless its layer is muted.
    fn strike(&mut self, sounds: &mut impl Sounds, at: f64) {
        let LoopNote { note, gate } = self.queue[self.cursor];
        let layer = note.bus.unwrap_or(0);
        if self.muted.get(usize::from(layer)) == Some(&false) {
            let id = sounds.note(&Note { at, tone: self.sound.tone, ..note });
            self.ringing.push(Ringing { id, layer, end: at + gate, rings_on: note.short && note.mode != PULSE });
        }
    }

    /// Lets go the loop's notes from a layer up.
    fn quiet(&mut self, sounds: &mut impl Sounds, from: u8) {
        self.ringing.retain(|note| {
            if note.layer >= from {
                sounds.release(note.id, self.now);
            }
            note.layer < from
        });
    }

    fn can_add(&self) -> bool {
        !self.queue.is_empty() && self.overdub.is_none() && !self.erasing && self.muted.len() < MAX_LAYERS
    }

    fn add_layer(&mut self, sounds: &mut impl Sounds) {
        self.hush(sounds);
        if self.transport != Transport::Play {
            self.play(sounds);
        }
        self.overdub = Some(self.muted.len() as u8);
        self.taken = 0;
        self.muted.push(false);
        self.mix(sounds);
        self.show("Play a chord".into());
    }

    fn finish_layer(&mut self, sounds: &mut impl Sounds) {
        if self.overdub.is_none() {
            return;
        }
        let taken = std::mem::take(&mut self.taken);
        self.hush(sounds);
        if taken == 0 {
            self.muted.pop();
        } else {
            self.dirty = true;
        }
        self.overdub = None;
        self.mix(sounds);
        self.paint();
    }

    fn erase(&mut self, sounds: &mut impl Sounds, layer: u8) {
        self.erasing = false;
        if self.muted.len() == 1 {
            return self.pause(sounds, true);
        }
        // The loop runs on. The layers above move down a channel, so their notes end too.
        self.quiet(sounds, layer);
        self.events.retain(|e| e.layer != layer);
        for e in self.events.iter_mut().filter(|e| e.layer > layer) {
            e.layer -= 1;
        }
        self.muted.remove(usize::from(layer));
        self.dirty = true;
        self.mix(sounds);
        self.prepare();
        self.paint();
    }

    fn can_stack(&self, track: &Track) -> bool {
        !self.muted.is_empty() && self.muted.len() + track.muted.len() <= MAX_LAYERS
    }

    /// Lays a saved track over the loop, fitted to its length without changing the pitches.
    fn combine(&mut self, sounds: &mut impl Sounds, track: &Track) {
        let base = self.muted.len() as u8;
        let ratio = self.length / track.length;
        self.events.extend(track.events.iter().map(|e| Event {
            at: (e.at * ratio).min(self.length - 1e-8),
            gate: e.gate.map(|gate| (gate * ratio).min(self.length)),
            layer: base + e.layer,
            ..*e
        }));
        self.muted.extend(&track.muted);
        self.dirty = true;
        self.prepare();
        if self.transport == Transport::Play {
            self.mix(sounds);
        } else {
            self.play(sounds);
        }
    }

    /// Asks first if the take is not saved.
    fn confirm(&mut self, sounds: &mut impl Sounds, then: Then) {
        let saved = self.current.as_ref().is_some_and(|t| !self.dirty && t.sound == self.sound);
        if self.events.is_empty() || saved {
            self.proceed(sounds, then);
        } else {
            self.page = Page::Confirm(then);
        }
    }

    fn proceed(&mut self, sounds: &mut impl Sounds, then: Then) {
        self.page = Page::None;
        match then {
            Then::Stay => {}
            Then::New => {
                self.pause(sounds, true);
                self.arm(sounds);
            }
            Then::Load(track) => {
                self.pause(sounds, true);
                self.sound = track.sound;
                self.events = track.events.clone();
                self.muted = track.muted.clone();
                self.length = track.length;
                self.current = Some(track);
                self.save();
                self.effects(sounds);
                self.prepare();
                self.play(sounds);
            }
        }
    }

    fn ask_name(&mut self, then: Then) {
        let mut name = self.current.as_ref().map(|t| t.name.clone()).unwrap_or_default();
        let mut number = 0;
        while name.is_empty() || !self.replaces(&name) && self.has(&name) {
            number += 1;
            name = format!("Track {number:02}");
        }
        self.page = Page::Name(name, then);
    }

    fn has(&self, name: &str) -> bool {
        self.tracks.iter().any(|t| t.name == name)
    }

    /// Does saving under this name replace the track the take came from?
    fn replaces(&self, name: &str) -> bool {
        self.current.as_ref().is_some_and(|t| t.name == name)
    }

    /// What is wrong with a name, or "".
    fn objection(&self, name: &str) -> &'static str {
        if name.is_empty() {
            "Give the track a name."
        } else if self.replaces(name) {
            ""
        } else if self.has(name) {
            "This name is already taken."
        } else if self.tracks.len() >= MAX_TRACKS {
            "Library full. Remove a saved track first."
        } else {
            ""
        }
    }

    /// Saves the take as the newest track.
    fn keep(&mut self, name: String) {
        let track = Arc::new(Track {
            name,
            events: self.events.clone(),
            length: self.length,
            muted: self.muted.clone(),
            sound: self.sound,
        });
        self.tracks.retain(|t| t.name != track.name);
        self.tracks.insert(0, track.clone());
        self.saves.tracks = Some(self.tracks.clone());
        self.dirty = false;
        // The glass moves until it is known whether the phone could store it.
        self.tail = self.now + TAIL;
        self.show("Saved".into());
        self.small = track.name.clone();
        self.current = Some(track);
    }

    fn save(&mut self) {
        self.saves.sound = Some(self.sound);
    }

    fn state(&mut self, next: Transport) {
        self.transport = next;
        self.paint();
        if next == Transport::Paused {
            self.text = "Paused".into();
            if let Some(track) = &self.current {
                self.small = track.name.clone();
            }
        }
    }

    fn paint(&mut self) {
        self.show(event_name(self.shown, &self.sound));
    }

    fn show(&mut self, text: String) {
        let Sound { voice, mode, .. } = self.sound;
        let style = if voice::melodic(voice, mode) && mode == 0 { "Lead" } else { MODES[usize::from(mode)] };
        self.text = text;
        self.small = format!("{} · {style}", PRESETS[usize::from(voice)]);
    }

    fn voicings(&self) -> [&'static str; 3] {
        if voice::melodic(self.sound.voice, self.sound.mode) {
            ["Solo", "5th", "Oct"]
        } else {
            ["Triad", "7th", "9th"]
        }
    }

    /// Does the glass move?
    fn sounding(&self, now: f64) -> bool {
        !self.held.is_empty() || matches!(self.transport, Transport::Play | Transport::Record) || now < self.tail
    }

    /// The loop's place, in seconds.
    fn place(&self, now: f64) -> f64 {
        (now - self.origin).max(0.0) % self.length
    }

    /// The loop's events that are heard now.
    fn lit(&self, now: f64) -> impl Iterator<Item = &Event> {
        let playing = self.transport == Transport::Play;
        let place = if playing { self.place(now) } else { 0.0 };
        self.events.iter().filter(move |e| {
            let since = (place - e.at + self.length) % self.length;
            playing && self.muted.get(usize::from(e.layer)) == Some(&false) && e.gate.is_some_and(|gate| since < gate)
        })
    }

    /// What the glass shows by itself, while it moves.
    fn label(&self, now: f64) -> Option<String> {
        if !self.sounding(now) {
            return None;
        }
        match (self.overdub, self.transport) {
            (Some(layer), _) if self.taken > 0 => Some(format!("Layer {} · Rec", layer + 1)),
            (Some(_), _) | (None, Transport::Armed) => Some("Play a chord".into()),
            (None, Transport::Record) => Some(format!("Rec · {}s", tenths((now - self.origin).max(0.0)))),
            (None, Transport::Play) if self.held.is_empty() && !self.turning.contains(&Turning::Yes) => {
                self.lit(now).last().map(voice::name)
            }
            _ => None,
        }
    }

    pub fn view(&self, now: f64) -> View {
        let bits = |pads: &mut dyn Iterator<Item = u8>| pads.fold(0, |bits, i| bits | 1 << i);
        View {
            sound: self.sound,
            pads: std::array::from_fn(|i| event_name(i as u8, &self.sound)),
            pressed: bits(&mut self.held.iter().map(|p| p.event.i)),
            playing: bits(&mut self.lit(now).map(|e| e.i)),
            voicings: self.voicings(),
            melodic: voice::melodic(self.sound.voice, self.sound.mode),
            text: self.label(now).unwrap_or_else(|| self.text.clone()),
            small: self.small.clone(),
            transport: self.transport,
            cycle: if self.transport == Transport::Play { (self.place(now) / self.length) as f32 } else { 0.0 },
            layers: self.layers(),
            erasing: self.erasing,
            overdub: self.overdub.map(|_| self.taken > 0),
            can_add: self.can_add(),
            can_save: !self.events.is_empty(),
            sheet: self.sheet(),
            sounding: self.sounding(now),
        }
    }

    fn layers(&self) -> Vec<Layer> {
        if self.queue.is_empty() {
            return Vec::new();
        }
        let layer = |(i, off): (usize, &bool)| Layer { on: !off, recording: self.overdub == Some(i as u8) };
        self.muted.iter().enumerate().map(layer).collect()
    }

    fn sheet(&self) -> Sheet {
        match &self.page {
            Page::None => Sheet::None,
            Page::Confirm(_) => Sheet::Confirm,
            Page::Name(name, _) => {
                let status = self.objection(name.trim());
                let button = if self.replaces(name.trim()) { "Save changes" } else { "Save track" };
                Sheet::Name { name: name.clone(), status, can_save: status.is_empty(), button }
            }
            Page::Library => Sheet::Library(self.tracks.iter().map(|t| self.row(t)).collect()),
            Page::Remove(track) => Sheet::Remove { name: track.name.clone() },
        }
    }

    fn row(&self, track: &Track) -> Row {
        let what = match track.muted.len() {
            0 | 1 => PRESETS[usize::from(track.sound.voice)].to_string(),
            layers => format!("{layers} layers"),
        };
        Row {
            name: track.name.clone(),
            line: format!("{what} · {} s", tenths(track.length)),
            can_stack: self.can_stack(track),
        }
    }
}
