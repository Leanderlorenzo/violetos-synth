//! The looper with a recorder in place of the engine.
use synth::looper::Looper;
use synth::types::*;

struct Recorder {
    frames: u64,
    notes: Vec<(Note, Option<f64>)>,
    open: [bool; MAX_LAYERS],
}

impl Sounds for Recorder {
    fn now(&self) -> f64 {
        self.frames as f64 / f64::from(RATE)
    }
    fn note(&mut self, note: &Note) -> NoteId {
        assert!(note.at >= self.now());
        self.notes.push((*note, None));
        NoteId(self.notes.len() as u32 - 1)
    }
    fn release(&mut self, id: NoteId, at: f64) {
        assert!(at >= self.now());
        self.notes[id.0 as usize].1.get_or_insert(at);
    }
    fn effects(&mut self, _: u8, _: u8, _: u8) {}
    fn bus(&mut self, layer: u8, open: bool) {
        self.open[usize::from(layer)] = open;
    }
}

struct Rig {
    looper: Looper,
    sounds: Recorder,
    block: u64,
}

impl Rig {
    fn new(sound: Sound, tracks: Vec<Track>) -> Rig {
        let sounds = Recorder { frames: 0, notes: Vec::new(), open: [false; MAX_LAYERS] };
        Rig { looper: Looper::new(sound, tracks), sounds, block: 256 }
    }
    fn send(&mut self, input: Input) {
        self.looper.input(&mut self.sounds, input);
    }
    fn blocks(&mut self, n: u64) {
        for _ in 0..n {
            let end = self.sounds.frames + self.block;
            self.looper.advance(&mut self.sounds, end as f64 / f64::from(RATE));
            self.sounds.frames = end;
        }
    }
    fn wait(&mut self, seconds: f64) {
        self.blocks((seconds * f64::from(RATE) / self.block as f64).round() as u64);
    }
    fn tap(&mut self, pad: u8, seconds: f64) {
        self.send(Input::Press { finger: 0, pad });
        self.wait(seconds);
        self.send(Input::Lift { finger: 0 });
    }
    fn view(&self) -> View {
        self.looper.view(self.sounds.now())
    }
    /// Two chords, a second in all, that play as a loop.
    fn take(&mut self) {
        self.send(Input::Loop);
        self.tap(0, 0.4);
        self.wait(0.1);
        self.tap(3, 0.5);
        self.send(Input::Loop);
    }
    /// The bass notes of a layer: one for each chord.
    fn basses(&self, layer: Option<u8>) -> Vec<Note> {
        self.sounds.notes.iter().map(|n| n.0).filter(|n| n.bus == layer && n.j == 0).collect()
    }
}

fn rig() -> Rig {
    Rig::new(Sound::default(), Vec::new())
}

fn track(name: &str, layers: u8) -> Track {
    let event = |layer| Event { i: 4, key: 0, voice: 2, mode: 0, color: 0, layer, at: 1.0, gate: Some(1.0) };
    Track {
        name: name.into(),
        events: (0..layers).map(event).collect(),
        length: 2.0,
        muted: vec![false; usize::from(layers)],
        sound: Sound { voice: 2, ..Sound::default() },
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn a_take_repeats_with_its_rests() {
    let mut rig = rig();
    rig.take();
    let start = rig.sounds.now() + 0.004;
    rig.wait(3.0);
    let loops = rig.basses(Some(0));
    assert_eq!(loops.iter().map(|n| n.pitch).collect::<Vec<_>>(), [-12, -7, -12, -7, -12, -7]);
    let length = loops[2].at - loops[0].at;
    assert!(near(loops[0].at, start) && near(loops[4].at - start, 2.0 * length));
    assert!((length - 1.0).abs() < 0.01 && (loops[1].at - start - 0.5).abs() < 0.01, "{length}");
    // The first chord ends where its finger left, before the second starts.
    let release = rig.sounds.notes.iter().find(|n| n.0.bus.is_some()).unwrap().1.unwrap();
    assert!((release - start - 0.4).abs() < 0.01);
}

#[test]
fn layers_never_double_or_lose_a_note() {
    // With blocks of 192 frames the loop's notes fall exactly between two blocks.
    for block in [64, 192, 256, 1024] {
        for wait in 0..40 {
            let mut rig = rig();
            rig.block = block;
            rig.take();
            rig.wait(1.7);
            rig.blocks(wait);
            rig.send(Input::AddLayer);
            rig.blocks(3);
            rig.tap(5, 0.3);
            rig.send(Input::FinishLayer);
            rig.wait(2.0);
            rig.send(Input::Trash);
            rig.send(Input::Layer(1));
            rig.wait(1.0);
            let loops = rig.basses(Some(0));
            for (n, pair) in loops.windows(2).enumerate() {
                assert_eq!(pair[0].pitch, [-12, -7][n % 2]);
                assert!((pair[1].at - pair[0].at - 0.5).abs() < 0.05, "block {block}, wait {wait}, {pair:?}");
            }
            assert_eq!(rig.basses(Some(1)).len(), 2);
        }
    }
}

#[test]
fn a_mute_acts_at_once() {
    let mut rig = rig();
    rig.take();
    rig.blocks(30);
    let before = rig.basses(Some(0)).len();
    rig.send(Input::Layer(0));
    assert!(!rig.sounds.open[0] && !rig.view().layers[0].on);
    rig.wait(2.0);
    assert_eq!(rig.basses(Some(0)).len(), before);
    rig.send(Input::Layer(0));
    rig.wait(1.0);
    assert!(rig.sounds.open[0]);
    assert_eq!(rig.basses(Some(0)).len(), before + 2);
}

#[test]
fn held_pads_are_struck_again_in_a_new_voicing() {
    let mut rig = rig();
    rig.send(Input::Loop);
    rig.send(Input::Press { finger: 3, pad: 0 });
    rig.send(Input::Press { finger: 1, pad: 2 });
    rig.wait(0.2);
    rig.send(Input::Voicing(1));
    assert_eq!((rig.view().pressed, rig.view().text.as_str()), (0b101, "Rec · 0.2s"));
    rig.wait(0.2);
    rig.send(Input::Lift { finger: 3 });
    rig.send(Input::Lift { finger: 1 });
    rig.send(Input::Save);
    rig.send(Input::ConfirmSave);
    let track = rig.looper.take_saves().tracks.unwrap().remove(0);
    let what: Vec<_> = track.events.iter().map(|e| (e.i, e.color)).collect();
    assert_eq!(what, [(0, 0), (2, 0), (0, 1), (2, 1)]);
    assert!(rig.sounds.notes.iter().all(|n| n.1.is_some()));
}

#[test]
fn a_finger_glides_from_pad_to_pad() {
    let mut rig = rig();
    rig.send(Input::Glide { finger: 0, pad: 1 });
    assert_eq!(rig.view().pressed, 0);
    rig.send(Input::Press { finger: 0, pad: 0 });
    rig.send(Input::Press { finger: 1, pad: 6 });
    rig.send(Input::Glide { finger: 0, pad: 1 });
    assert_eq!((rig.view().pressed, rig.view().text.as_str()), (0b100_0010, "Dm"));
    // A change of the key lets go of everything; the fingers do nothing until they press again.
    rig.send(Input::NextKey);
    rig.send(Input::Glide { finger: 0, pad: 2 });
    assert_eq!((rig.view().pressed, rig.view().text.as_str()), (0, "G"));
}

#[test]
fn arps_run_while_held() {
    let mut rig = Rig::new(Sound { mode: 2, ..Sound::default() }, Vec::new());
    rig.tap(0, 0.5);
    let start = rig.sounds.notes[0].0.at;
    assert!(near(start, 0.003));
    rig.wait(1.0);
    let at: Vec<_> = rig.sounds.notes.iter().map(|n| n.0.at - start).collect();
    assert!(at.len() == 3 && near(at[2], 0.375), "{at:?}");
    assert!(rig.sounds.notes.iter().all(|n| n.0.short && n.1.is_some()));
}

#[test]
fn the_loop_waits_for_the_last_finger() {
    let mut rig = rig();
    rig.send(Input::Loop);
    rig.send(Input::Press { finger: 0, pad: 0 });
    rig.wait(0.2);
    rig.send(Input::Loop);
    rig.send(Input::Press { finger: 1, pad: 1 });
    rig.send(Input::Lift { finger: 0 });
    assert_eq!(rig.view().transport, Transport::Record);
    rig.send(Input::Lift { finger: 1 });
    assert_eq!(rig.view().transport, Transport::Play);
}

#[test]
fn a_take_ends_after_24_seconds_or_160_notes() {
    let mut long = rig();
    long.send(Input::Loop);
    long.send(Input::Press { finger: 0, pad: 0 });
    long.wait(24.5);
    assert_eq!((long.view().transport, long.view().pressed), (Transport::Play, 0));
    assert!(near(long.basses(Some(0))[0].at, 24.004));

    let mut full = rig();
    full.send(Input::Loop);
    for n in 0..MAX_NOTES {
        assert_eq!(full.view().transport, if n == 0 { Transport::Armed } else { Transport::Record });
        full.tap(n as u8 % 7, 0.02);
    }
    assert_eq!(full.view().transport, Transport::Play);
}

#[test]
fn the_glass_says_what_happens() {
    let mut rig = rig();
    let text = |rig: &Rig| (rig.view().text, rig.view().small);
    let is = |rig: &Rig, large: &str, small: &str| assert_eq!(text(rig), (large.into(), small.into()));
    is(&rig, "C", "Soft keys · Chord");
    rig.send(Input::Loop);
    is(&rig, "Play a chord", "Soft keys · Chord");
    rig.send(Input::Press { finger: 0, pad: 1 });
    rig.wait(0.25);
    is(&rig, "Rec · 0.3s", "Soft keys · Chord");
    rig.send(Input::Lift { finger: 0 });
    rig.send(Input::Loop);
    rig.wait(0.1);
    is(&rig, "Dm", "Soft keys · Chord");
    rig.send(Input::AddLayer);
    is(&rig, "Play a chord", "Soft keys · Chord");
    assert_eq!(rig.view().overdub, Some(false));
    rig.tap(0, 0.1);
    is(&rig, "Layer 2 · Rec", "Soft keys · Chord");
    rig.send(Input::Loop);
    is(&rig, "Paused", "Soft keys · Chord");
    rig.send(Input::Dial { index: 0, value: 55.0 });
    rig.send(Input::Dial { index: 0, value: 57.4 });
    is(&rig, "Paused", "Soft keys · Chord");
    rig.send(Input::Dial { index: 0, value: 57.5 });
    is(&rig, "Tone 60", "Soft keys · Chord");
    rig.send(Input::Dial { index: 0, value: 999.0 });
    is(&rig, "Tone 100", "Soft keys · Chord");
    rig.send(Input::DialDone { index: 0 });
    is(&rig, "C", "Soft keys · Chord");
    rig.send(Input::Save);
    rig.send(Input::ConfirmSave);
    is(&rig, "Saved", "Track 01");
    for _ in 0..6 {
        rig.send(Input::NextPreset);
    }
    is(&rig, "C", "Tines · Lead");
    assert_eq!(rig.view().voicings, ["Solo", "5th", "Oct"]);
    rig.send(Input::Voicing(1));
    is(&rig, "5th", "Tines · Lead");
}

#[test]
fn a_dial_that_was_cut_off_does_nothing() {
    let mut rig = rig();
    rig.send(Input::Dial { index: 1, value: 35.0 });
    rig.send(Input::Dial { index: 1, value: 50.0 });
    rig.send(Input::NextMode);
    rig.looper.take_saves();
    rig.send(Input::Dial { index: 1, value: 90.0 });
    // another one can be turned while the finger stays there
    rig.send(Input::Dial { index: 0, value: 55.0 });
    rig.send(Input::Dial { index: 0, value: 70.0 });
    rig.send(Input::DialDone { index: 0 });
    let saved = rig.looper.take_saves().sound.map(|s| (s.tone, s.space));
    assert_eq!(saved, Some((70, 50)));
    rig.send(Input::Dial { index: 1, value: 90.0 });
    rig.send(Input::DialDone { index: 1 });
    assert_eq!((rig.view().sound.space, rig.looper.take_saves().sound), (50, None));
    rig.send(Input::Dial { index: 1, value: 90.0 });
    rig.send(Input::DialDone { index: 1 });
    assert_eq!(rig.looper.take_saves().sound.map(|s| s.space), Some(90));
}

#[test]
fn new_asks_about_an_unsaved_take() {
    let mut rig = rig();
    rig.send(Input::New);
    assert_eq!(rig.view().transport, Transport::Armed);
    rig.tap(0, 0.3);
    rig.send(Input::New);
    assert_eq!((rig.view().sheet, rig.view().transport), (Sheet::Confirm, Transport::Paused));
    // The sheet covers the pads.
    rig.send(Input::Press { finger: 0, pad: 1 });
    assert_eq!(rig.view().pressed, 0);
    rig.send(Input::SaveFirst);
    let name = |name: &str, status, button| Sheet::Name {
        name: name.into(),
        status,
        can_save: status.is_empty(),
        button,
    };
    assert_eq!(rig.view().sheet, name("Track 01", "", "Save track"));
    rig.send(Input::Name("  ".into()));
    assert_eq!(rig.view().sheet, name("  ", "Give the track a name.", "Save track"));
    rig.send(Input::ConfirmSave);
    rig.send(Input::Name(" One ".into()));
    rig.send(Input::ConfirmSave);
    assert_eq!((rig.view().sheet, rig.view().transport), (Sheet::None, Transport::Armed));
    assert_eq!(rig.looper.take_saves().tracks.unwrap()[0].name, "One");

    rig.tap(0, 0.3);
    rig.send(Input::Save);
    rig.send(Input::Name("One".into()));
    assert_eq!(rig.view().sheet, name("One", "This name is already taken.", "Save track"));
    rig.send(Input::Name("Two".into()));
    rig.send(Input::ConfirmSave);
    rig.send(Input::Save);
    assert_eq!(rig.view().sheet, name("Two", "", "Save changes"));
    rig.send(Input::CloseSheet);
    // Nothing changed: nothing is asked.
    rig.send(Input::New);
    assert_eq!((rig.view().sheet, rig.view().transport), (Sheet::None, Transport::Armed));
}

#[test]
fn the_library_loads_stacks_and_removes() {
    let mut rig = Rig::new(Sound::default(), vec![track("Three", 3), track("One", 1)]);
    let row = |name: &str, line: &str, can_stack| Row { name: name.into(), line: line.into(), can_stack };
    rig.send(Input::Library);
    let rows = |a, b| Sheet::Library(vec![row("Three", "3 layers · 2.0 s", a), row("One", "Harp · 2.0 s", b)]);
    assert_eq!(rig.view().sheet, rows(false, false));
    rig.send(Input::LoadTrack(1));
    assert_eq!((rig.view().transport, rig.view().sound.voice), (Transport::Play, 2));
    assert_eq!(rig.looper.take_saves().sound.map(|s| s.voice), Some(2));
    rig.wait(0.5);
    rig.send(Input::Library);
    // The loop plays on under the sheet.
    assert_eq!((rig.view().sheet, rig.view().transport), (rows(true, true), Transport::Play));
    rig.send(Input::StackTrack(0));
    assert_eq!(rig.view().layers.len(), 4);
    rig.wait(2.0);
    assert!((0..4).all(|layer| rig.basses(Some(layer)).len() == 1));

    rig.send(Input::Library);
    assert_eq!(rig.view().sheet, rows(false, false));
    rig.send(Input::AskRemove(0));
    assert_eq!(rig.view().sheet, Sheet::Remove { name: "Three".into() });
    rig.send(Input::Library);
    rig.send(Input::AskRemove(0));
    rig.send(Input::Remove);
    assert_eq!(rig.view().sheet, Sheet::Library(vec![row("One", "Harp · 2.0 s", false)]));
    assert_eq!(rig.looper.take_saves().tracks.unwrap().len(), 1);
}

#[test]
fn a_full_library_takes_only_changes() {
    let mut rig = Rig::new(Sound::default(), (1..=16).map(|n| track(&format!("Track {n:02}"), 1)).collect());
    rig.take();
    rig.send(Input::Save);
    let Sheet::Name { name, status, .. } = rig.view().sheet else { panic!() };
    assert_eq!((name.as_str(), status), ("Track 17", "Library full. Remove a saved track first."));
}

#[test]
fn an_erased_layer_leaves_the_others() {
    let mut rig = rig();
    rig.take();
    for pad in [4, 5] {
        rig.send(Input::AddLayer);
        rig.tap(pad, 0.2);
        rig.send(Input::FinishLayer);
    }
    rig.send(Input::Trash);
    assert!(rig.view().erasing && !rig.view().can_add);
    rig.send(Input::Layer(1));
    assert_eq!((rig.view().layers.len(), rig.view().erasing), (2, false));
    let before = rig.basses(Some(1)).len();
    rig.wait(1.0);
    let above = rig.basses(Some(1))[before..].iter().map(|n| n.pitch).collect::<Vec<_>>();
    assert_eq!(above, [-15]);
    for _ in 0..2 {
        rig.send(Input::Trash);
        rig.send(Input::Layer(0));
    }
    assert_eq!((rig.view().transport, rig.view().can_save), (Transport::Idle, false));
}

#[test]
fn leaving_lets_go_of_everything() {
    let mut rig = rig();
    rig.take();
    rig.send(Input::AddLayer);
    rig.send(Input::Press { finger: 0, pad: 0 });
    rig.wait(0.2);
    rig.send(Input::Leave);
    let view = rig.view();
    assert_eq!((view.transport, view.pressed, view.playing, view.overdub), (Transport::Paused, 0, 0, None));
    assert_eq!(view.layers.len(), 2);
    let notes = rig.sounds.notes.len();
    rig.wait(2.0);
    assert!(rig.sounds.notes.len() == notes && rig.sounds.notes.iter().all(|n| n.1.is_some()));
    assert!(rig.view().sounding);
    rig.wait(6.0);
    assert!(!rig.view().sounding);
}

#[test]
fn a_looper_can_move_to_the_thread_that_plays() {
    fn moves(_: impl Send) {}
    moves(rig().looper);
}
