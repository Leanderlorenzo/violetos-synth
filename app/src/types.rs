//! What the parts share. Times are seconds on the engine's clock: frames rendered / RATE.

pub const RATE: u32 = 48_000;
pub const KEYS: [&str; 12] = ["C", "D♭", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];
pub const PRESETS: [&str; 8] = ["Soft keys", "Strings", "Harp", "Organ", "Twin saw", "Bloom", "Tines", "Brass"];
pub const MODES: [&str; 4] = ["Chord", "Strum", "Arp", "Pulse"];
pub const MAX_TRACKS: usize = 16;
pub const MAX_LAYERS: usize = 4;
pub const MAX_NOTES: usize = 160;

/// The instrument's settings (`defaults` and `instrument()` in synth.js).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sound {
    pub key: u8,    // 0..=11
    pub voice: u8,  // index into PRESETS
    pub mode: u8,   // index into MODES
    pub color: u8,  // 0 triad, 1 7th, 2 9th
    pub tone: u8,   // 0..=100
    pub space: u8,  // 0..=100
    pub reverb: u8, // 0..=150
}
impl Default for Sound {
    fn default() -> Self {
        Sound { key: 0, voice: 0, mode: 0, color: 0, tone: 55, space: 35, reverb: 35 }
    }
}

/// One held pad, as recorded. `gate` is None while the pad is still held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub i: u8, // pad 0..=6, the scale degree
    pub key: u8,
    pub voice: u8,
    pub mode: u8,
    pub color: u8,
    pub layer: u8,
    pub at: f64,
    pub gate: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub name: String, // up to 32 characters
    pub events: Vec<Event>,
    pub length: f64,
    pub muted: Vec<bool>, // one per layer
    pub sound: Sound,
}

/// The arguments of `soundNote` in synth-voice.js.
#[derive(Clone, Copy, Debug)]
pub struct Note {
    pub bus: Option<u8>, // None: a finger. Some(layer): the loop's channel, which can be muted
    pub key: u8,
    pub voice: u8,
    pub mode: u8,
    pub color: u8,
    pub pitch: i32,
    pub j: u8, // which voice of the chord
    pub at: f64,
    pub tone: u8,
    pub short: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NoteId(pub u32);

/// What the looper asks of the sound engine. `engine::Engine` implements it; tests use a recorder.
pub trait Sounds {
    /// Seconds rendered so far.
    fn now(&self) -> f64;
    fn note(&mut self, note: &Note) -> NoteId;
    /// `drop(at)` of soundNote: lets the note go at that time. Unknown or finished ids are ignored.
    fn release(&mut self, id: NoteId, at: f64);
    /// `fx.set`.
    fn effects(&mut self, tone: u8, space: u8, reverb: u8);
    /// The gain of a loop layer's channel.
    fn bus(&mut self, layer: u8, open: bool);
}

/// What the user does. Fingers on pads and dials are told apart by `finger` (0..16).
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Press { finger: u8, pad: u8 },
    /// The finger moved onto this pad (glide). Moving within a pad or off the pads sends nothing.
    Glide { finger: u8, pad: u8 },
    Lift { finger: u8 },
    /// A dial's new value while it is turned; the looper rounds to 5 and clamps.
    /// Also when a finger takes hold of it, with the value it has.
    Dial { index: u8, value: f32 },
    DialDone { index: u8 },
    Voicing(u8),
    NextKey,
    NextPreset,
    NextMode,
    Loop,
    New,
    Library,
    Save,
    Layer(u8), // mutes, or deletes while `erasing`
    AddLayer,
    FinishLayer,
    Trash,
    CloseSheet,
    /// The text of the name field changed.
    Name(String),
    /// The primary key of the Save sheet (or Enter).
    ConfirmSave,
    /// Confirm sheet: "Save track" / "Discard changes".
    SaveFirst,
    Discard,
    LoadTrack(usize),
    StackTrack(usize),
    AskRemove(usize),
    Remove,
    /// The app left the front: `onClose` + `blur` (lift everything, settle, stop the loop).
    Leave,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Transport {
    #[default]
    Idle,
    Armed,
    Record,
    Play,
    Paused,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layer {
    pub on: bool,
    pub recording: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub name: String,
    pub line: String, // "2 layers · 6.9 s" or "Harp · 3.1 s"
    pub can_stack: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Sheet {
    #[default]
    None,
    /// "Save this track?"
    Confirm,
    Name { name: String, status: &'static str, can_save: bool, button: &'static str },
    Library(Vec<Row>),
    Remove { name: String },
}

/// Everything the screen shows of the instrument. The screen draws only this and its own
/// animations; it never decides what the instrument does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub sound: Sound,
    pub pads: [String; 7],      // by scale degree 0..=6
    pub pressed: u8,            // bit per pad: under a finger
    pub playing: u8,            // bit per pad: sounded by the loop
    pub voicings: [&'static str; 3],
    pub melodic: bool,          // the voicing icons change with it
    pub text: String,           // the large text on the glass
    pub small: String,          // the line at its foot
    pub transport: Transport,
    pub cycle: f32,             // 0..1, the loop's place while it plays
    pub layers: Vec<Layer>,     // empty: no strip
    pub erasing: bool,
    pub overdub: Option<bool>,  // recording a layer; true once it has notes (tick, else cross)
    pub can_add: bool,
    pub can_save: bool,
    pub sheet: Sheet,
    pub sounding: bool,         // the scope moves
}
