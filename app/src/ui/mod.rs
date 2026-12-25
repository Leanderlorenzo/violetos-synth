//! The screen: draws the `View` as the web page looks at 360 x 800 with two pixels to each of its
//! own, and turns fingers into `Input`s.
use std::time::Instant;

use violet::keyboard::Key;
use violet::{Canvas, Rect};

use crate::types::{Input, Sheet, View};

mod dial;
mod field;
mod icons;
mod instrument;
mod layout;
mod motion;
mod paint;
mod scope;
mod sheets;
mod text;

use instrument::Instrument;
use layout::{Target, SCREEN};
use paint::Brush;
use sheets::{Grip, Panel};

/// What a finger did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    Down,
    /// It came down, and no other finger is on the glass.
    Alone,
    Move,
    Up,
    /// The system took it away: it lifts, and presses nothing.
    Cancel,
}

const FINGERS: usize = 16;
/// A dial's value goes this far for a pixel of the finger's way.
const DIAL_PIXEL: f32 = 0.88 / 2.0;

/// What a finger holds from where it came down until it lifts.
enum Hold {
    /// The pad it is on, or was on before it left the pads.
    Pad(u8),
    /// The value of the dial when the finger came down at `from`.
    Dial { index: u8, from: i32, value: u8 },
    /// The finger is `on` the button: lifted there, it presses it.
    Button { at: Rect, does: Input, on: bool },
    Sheet(Grip),
}

pub struct Ui {
    brush: Brush,
    instrument: Instrument,
    holds: [Option<Hold>; FINGERS],
    panel: Option<Panel>,
    /// While a sheet covers it the instrument goes on here, and the screen shows it darkened.
    /// It has no size until it is needed.
    stage: Canvas,
    covered: bool,
    /// The sheets have been got ready.
    ready: bool,
    /// What a held delete key wrote between two touches.
    late: Vec<Input>,
}

impl Default for Ui {
    fn default() -> Self {
        Ui::new()
    }
}

impl Ui {
    pub fn new() -> Ui {
        Ui {
            brush: Brush::new(),
            instrument: Instrument::new(),
            holds: [const { None }; FINGERS],
            panel: None,
            stage: Canvas::new(0, 0),
            covered: false,
            ready: false,
            late: Vec::new(),
        }
    }

    pub fn touch(&mut self, finger: u8, phase: Touch, x: i32, y: i32, view: &View, now: f64, out: &mut Vec<Input>) {
        // what still holds something then has lost its lift
        let lost = match phase {
            Touch::Down => finger..finger + 1,
            Touch::Alone => 0..FINGERS as u8,
            _ => 0..0,
        };
        lost.for_each(|finger| self.touch(finger, Touch::Cancel, x, y, view, now, out));
        out.append(&mut self.late);
        self.follow(view);
        let Some(hold) = self.holds.get_mut(finger as usize) else { return };
        if matches!(phase, Touch::Down | Touch::Alone) {
            *hold = match &mut self.panel {
                Some(panel) => panel.down(x, y, (Instant::now(), now), out).map(Hold::Sheet),
                None => press(finger, x, y, view, out),
            };
            return;
        }
        let lifted = matches!(phase, Touch::Up | Touch::Cancel);
        match hold {
            Some(Hold::Pad(on)) if !lifted => {
                // with a sheet over them the pads take no finger
                let pad = layout::pad_at(x, y, view).filter(|pad| self.panel.is_none() && pad != on);
                if let Some(pad) = pad {
                    *on = pad;
                    out.push(Input::Glide { finger, pad });
                }
            }
            Some(Hold::Pad(_)) => out.push(Input::Lift { finger }),
            Some(Hold::Dial { index, .. }) if lifted => out.push(Input::DialDone { index: *index }),
            Some(Hold::Dial { index, from, value }) if self.panel.is_none() => {
                out.push(Input::Dial { index: *index, value: *value as f32 + (*from - y) as f32 * DIAL_PIXEL });
            }
            Some(Hold::Button { at, does, on }) => {
                *on = layout::reaches(*at, x, y);
                if phase == Touch::Up && *on && self.panel.is_none() {
                    out.push(does.clone());
                }
            }
            Some(Hold::Sheet(grip)) => {
                if let Some(panel) = &mut self.panel {
                    panel.follow(grip, phase, (x, y), (Instant::now(), now), &mut self.brush.text, out);
                }
            }
            _ => {}
        }
        if lifted {
            *hold = None;
        }
    }

    /// A character from a hardware keyboard, for the name field.
    pub fn text(&mut self, ch: char, view: &View, out: &mut Vec<Input>) {
        let Some(panel) = self.panel.as_mut().filter(|_| matches!(view.sheet, Sheet::Name { .. })) else { return };
        let key = match ch {
            '\n' | '\r' => Key::Go,
            '\u{8}' | '\u{7f}' => Key::Back,
            _ if ch.is_control() => return,
            _ => Key::Typed(ch),
        };
        panel.press(&[key], out);
    }

    /// In a pause, does a part of what the first sheet needs, so that it comes at once. Returns
    /// false when nothing is left to do.
    pub fn prepare(&mut self) -> bool {
        if self.covered || self.ready {
            return false;
        }
        if !self.set_stage() {
            sheets::warm(&mut self.stage);
            self.ready = true;
        }
        true
    }

    /// Returns false when the stage was there.
    fn set_stage(&mut self) -> bool {
        let new = self.stage.px.is_empty();
        if new {
            self.stage = Canvas::new(SCREEN.x1 as usize, SCREEN.y1 as usize);
        }
        new
    }

    /// Draws what changed since the last call and returns the rows to present.
    pub fn draw(&mut self, c: &mut Canvas, view: &View, wave: &[f32; 2048], now: f64) -> Option<Rect> {
        self.follow(view);
        if self.panel.is_some() {
            self.set_stage();
        }
        let presses = |hold: &Hold| match hold {
            Hold::Button { does, on: true, .. } => Some(does.clone()),
            Hold::Sheet(grip) => grip.presses(),
            _ => None,
        };
        let held: Vec<Input> = self.holds.iter().flatten().filter_map(presses).collect();
        let mut changed = Vec::new();
        let stage = if self.covered { &mut self.stage } else { &mut *c };
        self.instrument.draw(stage, &mut self.brush, view, &held, wave, now, &mut changed);
        match &mut self.panel {
            None => {
                if std::mem::take(&mut self.covered) {
                    c.copy_rows(&self.stage, 0, SCREEN.y1);
                    changed.push(SCREEN);
                }
            }
            Some(panel) => {
                if !std::mem::replace(&mut self.covered, true) {
                    self.stage.copy_rows(c, 0, SCREEN.y1);
                    changed.push(SCREEN);
                }
                panel.step(Instant::now(), &mut self.late);
                let top = panel.top();
                changed.retain_mut(|r| {
                    let whole = *r;
                    r.y1 = r.y1.min(top + sheets::CORNER);
                    paint::backdrop(c, &self.stage, Rect { y1: top.min(r.y1), ..*r });
                    whole.y0 < r.y1
                });
                let behind = changed.iter().any(|r| r.y1 > top);
                changed.push(panel.draw(c, &self.stage, &mut self.brush, held, behind));
            }
        }
        changed.into_iter().reduce(|a, b| a.union(b)).map(|r| r.intersect(SCREEN)).filter(|r| !r.is_empty())
    }

    /// Whether the next frame will differ with no new view and no touch.
    pub fn animating(&self, view: &View, now: f64) -> bool {
        self.instrument.moving(view, now) || self.panel.as_ref().is_some_and(Panel::moving)
    }

    /// The next `draw` paints everything.
    pub fn redraw(&mut self) {
        self.instrument.redraw();
        if let Some(panel) = &mut self.panel {
            panel.redraw();
        }
    }

    /// Opens, changes and closes the sheet as the view says.
    fn follow(&mut self, view: &View) {
        let kind = std::mem::discriminant::<Sheet>;
        match &mut self.panel {
            None if view.sheet == Sheet::None => return,
            None => self.panel = Some(Panel::new(view.sheet.clone())),
            Some(panel) if panel.shows == view.sheet => return,
            Some(panel) => {
                let same = kind(&panel.shows) == kind(&view.sheet);
                if view.sheet == Sheet::None {
                    self.panel = None;
                } else {
                    panel.show(view.sheet.clone());
                }
                if same {
                    return;
                }
            }
        }
        // a finger holds nothing of a sheet that is not there
        for hold in &mut self.holds {
            hold.take_if(|hold| matches!(hold, Hold::Sheet(_)));
        }
    }
}

/// A finger comes down on the instrument: pads sound at once, buttons wait until it lifts.
fn press(finger: u8, x: i32, y: i32, view: &View, out: &mut Vec<Input>) -> Option<Hold> {
    Some(match layout::target_at(x, y, view)? {
        (_, Target::Pad(pad)) => {
            out.push(Input::Press { finger, pad });
            Hold::Pad(pad)
        }
        (_, Target::Dial(index)) => {
            let value = [view.sound.tone, view.sound.space, view.sound.reverb][index as usize];
            out.push(Input::Dial { index, value: value as f32 });
            Hold::Dial { index, from: y, value }
        }
        (at, Target::Button(does)) => Hold::Button { at, does: does?, on: true },
    })
}

#[cfg(test)]
mod tests {
    use super::Touch::{Alone, Cancel, Down, Move, Up};
    use super::*;
    use crate::types::{Layer, Row, Sound, Transport};
    use std::time::Duration;

    const PAD_C: (i32, i32) = (100, 1400);
    const PAD_D: (i32, i32) = (270, 1400);
    const PAD_G: (i32, i32) = (120, 1000);
    const KEY: (i32, i32) = (270, 840);
    const TONE: (i32, i32) = (130, 612);
    const REVERB: (i32, i32) = (590, 612);

    fn view() -> View {
        View {
            pads: ["C", "Dm", "Em", "F", "G", "Am", "Bdim"].map(String::from),
            voicings: ["Triad", "7th", "9th"],
            text: "C".into(),
            small: "Soft keys · Chord".into(),
            can_add: true,
            ..View::default()
        }
    }

    /// What a finger's way gives.
    fn go(ui: &mut Ui, view: &View, finger: u8, way: &[(Touch, (i32, i32))]) -> Vec<Input> {
        let mut out = Vec::new();
        for &(phase, (x, y)) in way {
            ui.touch(finger, phase, x, y, view, 10.0, &mut out);
        }
        out
    }

    fn tap(ui: &mut Ui, view: &View, at: (i32, i32)) -> Vec<Input> {
        go(ui, view, 0, &[(Down, at), (Up, at)])
    }

    /// A screen whose sheet has come to rest.
    fn opened(sheet: Sheet) -> (Ui, View) {
        let view = View { sheet, ..view() };
        let mut ui = Ui::new();
        settle(&mut ui, &mut Canvas::new(720, 1600), &view, &mut 9.0);
        (ui, view)
    }

    /// Draws until nothing moves. All that changes must lie in what `draw` says to present.
    fn settle(ui: &mut Ui, c: &mut Canvas, view: &View, now: &mut f64) {
        let mut shown = c.px.to_vec();
        loop {
            if let Some(r) = ui.draw(c, view, &[0.0; 2048], *now) {
                for y in r.y0..r.y1 {
                    let row = (y * 720 + r.x0) as usize..(y * 720 + r.x1) as usize;
                    shown[row.clone()].copy_from_slice(&c.px[row]);
                }
            }
            assert!(shown[..] == c.px[..], "something is drawn and not presented");
            if !ui.animating(view, *now) {
                return;
            }
            // the keyboard goes by the clock of the wall
            std::thread::sleep(Duration::from_millis(2));
            *now += 0.02;
        }
    }

    #[test]
    fn a_finger_plays_at_once_and_glides_from_pad_to_pad() {
        let within = (PAD_C.0 + 20, PAD_C.1 - 40);
        let way = [(Down, PAD_C), (Move, within), (Move, PAD_D), (Move, TONE), (Move, PAD_D), (Move, PAD_G), (Up, PAD_G)];
        let played = [Input::Press { finger: 3, pad: 0 }, Input::Glide { finger: 3, pad: 1 }, Input::Glide { finger: 3, pad: 4 }, Input::Lift { finger: 3 }];
        assert_eq!(go(&mut Ui::new(), &view(), 3, &way), played);
    }

    #[test]
    fn a_dial_goes_with_the_finger_while_others_play() {
        let (mut ui, view) = (Ui::new(), View { sound: Sound { tone: 50, reverb: 100, ..Sound::default() }, ..view() });
        assert_eq!(go(&mut ui, &view, 0, &[(Down, TONE)]), [Input::Dial { index: 0, value: 50.0 }]);
        assert_eq!(go(&mut ui, &view, 1, &[(Down, PAD_G)]), [Input::Press { finger: 1, pad: 4 }]);
        assert_eq!(go(&mut ui, &view, 2, &[(Down, REVERB)]), [Input::Dial { index: 2, value: 100.0 }]);
        // 25 px of the page up is 22 more, wherever else the finger goes
        assert_eq!(go(&mut ui, &view, 0, &[(Move, (500, TONE.1 - 50))]), [Input::Dial { index: 0, value: 72.0 }]);
        assert_eq!(go(&mut ui, &view, 2, &[(Move, (590, REVERB.1 + 100))]), [Input::Dial { index: 2, value: 56.0 }]);
        assert_eq!(go(&mut ui, &view, 0, &[(Up, PAD_C)]), [Input::DialDone { index: 0 }]);
        assert_eq!(go(&mut ui, &view, 1, &[(Move, TONE), (Up, TONE)]), [Input::Lift { finger: 1 }]);
    }

    #[test]
    fn between_two_a_finger_means_the_nearest() {
        let (mut ui, view) = (Ui::new(), view());
        for (at, pad, next) in [((186, 1360), 0, 1), ((189, 1360), 1, 0), ((300, 1148), 5, 1), ((300, 1151), 1, 5), ((2, 1000), 4, 5), ((719, 1487), 3, 6)] {
            let on = layout::pad(next, false);
            let slid = go(&mut ui, &view, 0, &[(Down, at), (Move, (on.x0 + 80, on.y0 + 80)), (Up, at)]);
            assert_eq!(slid, [Input::Press { finger: 0, pad }, Input::Glide { finger: 0, pad: next as u8 }, Input::Lift { finger: 0 }], "{at:?}");
        }
        assert_eq!(tap(&mut ui, &view, (360, 840)), [Input::NextPreset]);
        assert_eq!(tap(&mut ui, &view, (532, 840)), [Input::NextPreset]);
        assert_eq!(tap(&mut ui, &view, (535, 840)), [Input::NextMode]);
        assert_eq!(tap(&mut ui, &view, (450, 920)), [Input::Press { finger: 0, pad: 5 }, Input::Lift { finger: 0 }]);
        assert_eq!(tap(&mut ui, &view, (243, 612))[0], Input::Dial { index: 0, value: 55.0 });
        // what does nothing now gives its finger to no other, and where a swipe home begins nothing plays
        assert_eq!(tap(&mut ui, &view, (577, 120)), []);
        assert_eq!(tap(&mut ui, &view, (100, layout::DECK.y1)), []);
    }

    #[test]
    fn a_finger_alone_lets_go_of_what_lost_its_lift() {
        let (mut ui, view) = (Ui::new(), view());
        go(&mut ui, &view, 1, &[(Down, PAD_G)]);
        go(&mut ui, &view, 2, &[(Down, KEY)]);
        assert_eq!(go(&mut ui, &view, 0, &[(Alone, PAD_C)]), [Input::Lift { finger: 1 }, Input::Press { finger: 0, pad: 0 }]);
        assert_eq!(go(&mut ui, &view, 2, &[(Up, KEY)]), []);
        assert_eq!(go(&mut ui, &view, 0, &[(Move, PAD_D)]), [Input::Glide { finger: 0, pad: 1 }]);
    }

    #[test]
    fn a_button_acts_when_it_is_released_on_it() {
        let (mut ui, view) = (Ui::new(), view());
        assert_eq!(go(&mut ui, &view, 0, &[(Down, KEY)]), []);
        assert_eq!(go(&mut ui, &view, 0, &[(Move, PAD_D), (Move, KEY), (Up, KEY)]), [Input::NextKey]);
        // it plays no pad on its way
        assert_eq!(go(&mut ui, &view, 0, &[(Down, KEY), (Move, PAD_D), (Up, PAD_D)]), []);
        assert_eq!(tap(&mut ui, &view, (60, 120)), [Input::New]);
        assert_eq!(tap(&mut ui, &view, (520, 120)), [Input::Library]);
        assert_eq!(tap(&mut ui, &view, (160, 350)), [Input::Voicing(1)]);
        // nothing is there to save yet
        assert_eq!(tap(&mut ui, &view, (640, 120)), []);
        assert_eq!(tap(&mut ui, &View { can_save: true, ..view }, (640, 120)), [Input::Save]);
    }

    #[test]
    fn a_strip_of_layers_moves_the_rest_down() {
        let layers = vec![Layer { on: true, recording: false }, Layer { on: true, recording: true }];
        let (mut ui, view) = (Ui::new(), View { layers, overdub: Some(true), ..view() });
        assert_eq!(tap(&mut ui, &view, (100, 800)), [Input::Layer(0)]);
        // the layer that is recorded is no button
        assert_eq!(tap(&mut ui, &view, (300, 800)), []);
        assert_eq!(tap(&mut ui, &view, (600, 800)), [Input::FinishLayer]);
        assert_eq!(tap(&mut ui, &view, (100, 950)), [Input::Loop]);
        assert_eq!(go(&mut ui, &view, 0, &[(Down, (100, 1200))]), [Input::Press { finger: 0, pad: 4 }]);
    }

    #[test]
    fn a_finger_taken_away_lifts_and_presses_nothing() {
        let (mut ui, view) = (Ui::new(), view());
        assert_eq!(go(&mut ui, &view, 0, &[(Down, PAD_C), (Cancel, PAD_D)]), [Input::Press { finger: 0, pad: 0 }, Input::Lift { finger: 0 }]);
        assert_eq!(go(&mut ui, &view, 0, &[(Down, KEY), (Cancel, KEY)]), []);
        assert_eq!(go(&mut ui, &view, 0, &[(Down, TONE), (Cancel, TONE)]), [Input::Dial { index: 0, value: 55.0 }, Input::DialDone { index: 0 }]);
        // nor does a second touch without a lift leave a pad sounding
        let twice = go(&mut ui, &view, 0, &[(Down, PAD_C), (Down, PAD_D)]);
        assert_eq!(twice, [Input::Press { finger: 0, pad: 0 }, Input::Lift { finger: 0 }, Input::Press { finger: 0, pad: 1 }]);
    }

    #[test]
    fn a_sheet_covers_the_instrument() {
        let (mut ui, open) = opened(Sheet::Confirm);
        // above it a tap closes, and plays nothing
        assert_eq!(go(&mut ui, &open, 0, &[(Down, PAD_G)]), []);
        assert_eq!(go(&mut ui, &open, 0, &[(Up, PAD_G)]), [Input::CloseSheet]);
        assert_eq!(tap(&mut ui, &open, TONE), [Input::CloseSheet]);
        assert_eq!(tap(&mut ui, &open, (360, 1350)), [Input::SaveFirst]);
        assert_eq!(tap(&mut ui, &open, (360, 1480)), [Input::Discard]);
        assert_eq!(tap(&mut ui, &open, (658, 1238)), [Input::CloseSheet]);
        assert_eq!(tap(&mut ui, &open, (200, 1238)), []);
        assert_eq!(tap(&mut ui, &view(), KEY), [Input::NextKey]);
    }

    #[test]
    fn a_sheet_is_the_same_whatever_was_got_ready() {
        let naming = Sheet::Name { name: "Track 01".into(), status: "", can_save: true, button: "Save track" };
        let drawn = |pauses: usize| {
            let (mut ui, mut c, mut now) = (Ui::new(), Canvas::new(720, 1600), 9.0);
            settle(&mut ui, &mut c, &view(), &mut now);
            assert_eq!((0..pauses).filter(|_| ui.prepare()).count(), pauses.min(2));
            settle(&mut ui, &mut c, &View { sheet: naming.clone(), ..view() }, &mut now);
            c.px.to_vec()
        };
        let unready = drawn(0);
        assert!(drawn(1) == unready && drawn(3) == unready);
    }

    #[test]
    fn a_sheet_can_be_tapped_as_soon_as_it_opens() {
        let rows = (0..6).map(|i| Row { name: format!("Track {i}"), line: String::new(), can_stack: false }).collect();
        let naming = Sheet::Name { name: "Track 01".into(), status: "", can_save: true, button: "Save track" };
        for (sheet, at, does) in [(Sheet::Library(rows), (200, 950), Input::LoadTrack(1)), (naming, (360, 1060), Input::ConfirmSave)] {
            let (mut ui, mut c, open) = (Ui::new(), Canvas::new(720, 1600), View { sheet, ..view() });
            ui.draw(&mut c, &view(), &[0.0; 2048], 9.0);
            ui.draw(&mut c, &open, &[0.0; 2048], 10.0);
            assert_eq!(tap(&mut ui, &open, at), [does]);
        }
    }

    #[test]
    fn a_held_pad_stops_when_its_finger_lifts_over_a_sheet() {
        let mut ui = Ui::new();
        go(&mut ui, &view(), 0, &[(Down, PAD_C)]);
        go(&mut ui, &view(), 1, &[(Down, KEY)]);
        let open = View { sheet: Sheet::Confirm, ..view() };
        assert_eq!(go(&mut ui, &open, 0, &[(Move, PAD_D), (Up, PAD_D)]), [Input::Lift { finger: 0 }]);
        assert_eq!(go(&mut ui, &open, 1, &[(Up, KEY)]), []);
    }

    #[test]
    fn a_list_is_tapped_or_scrolled() {
        let row = |i: usize| Row { name: format!("Track {i}"), line: "Harp · 3.1 s".into(), can_stack: i.is_multiple_of(2) };
        let (mut ui, view) = opened(Sheet::Library((0..12).map(row).collect()));
        assert_eq!(tap(&mut ui, &view, (200, 730)), [Input::LoadTrack(0)]);
        assert_eq!(tap(&mut ui, &view, (500, 730)), [Input::StackTrack(0)]);
        assert_eq!(tap(&mut ui, &view, (500, 850)), [Input::LoadTrack(1)]);
        assert_eq!(tap(&mut ui, &view, (650, 850)), [Input::AskRemove(1)]);
        for y in [1400, 1380, 1300, 1200, 1144] {
            let phase = if y == 1400 { Down } else { Move };
            assert_eq!(go(&mut ui, &view, 0, &[(phase, (200, y))]), []);
        }
        assert_eq!(go(&mut ui, &view, 0, &[(Up, (200, 1144))]), []);
        settle(&mut ui, &mut Canvas::new(720, 1600), &view, &mut 11.0);
        // the rows went up with the finger, two of them at least
        let first = tap(&mut ui, &view, (200, 730));
        assert!(matches!(first[..], [Input::LoadTrack(2..)]), "{first:?}");
        let (mut ui, view) = opened(Sheet::Library(vec![row(1)]));
        assert_eq!(tap(&mut ui, &view, (200, 1480)), [Input::LoadTrack(0)]);
    }

    #[test]
    fn a_name_is_typed_and_enter_saves_it() {
        let name = |can_save| Sheet::Name { name: "Track 01".into(), status: "", can_save, button: "Save track" };
        let (mut ui, mut view) = opened(name(true));
        let mut out = Vec::new();
        "Hi\u{8}\n".chars().for_each(|ch| ui.text(ch, &view, &mut out));
        assert_eq!(out, [Input::Name("H".into()), Input::Name("Hi".into()), Input::Name("H".into()), Input::ConfirmSave]);
        view.sheet = name(false);
        out.clear();
        ui.touch(0, Move, 0, 0, &view, 10.0, &mut out);
        ui.text('\n', &view, &mut out);
        assert_eq!(out, []);
        // and the letters of the screen's own keyboard
        let typed = tap(&mut ui, &view, (42, 1218));
        assert!(matches!(&typed[..], [Input::Name(name)] if name.eq_ignore_ascii_case("Hq")), "{typed:?}");
        // without the sheet nothing is typed
        out.clear();
        ui.text('x', &self::view(), &mut out);
        assert_eq!(out, []);
    }

    /// Each change drawn over the last must leave what a fresh drawing gives.
    #[test]
    fn what_a_finger_holds_keeps_its_colours() {
        let (mut ui, mut c, view, mut now) = (Ui::new(), Canvas::new(720, 1600), View { can_save: true, ..view() }, 1.0);
        settle(&mut ui, &mut c, &view, &mut now);
        let before = c.px.to_vec();
        for at in [KEY, TONE, (60, 120), (640, 120), (160, 350)] {
            go(&mut ui, &view, 0, &[(Down, at)]);
            settle(&mut ui, &mut c, &view, &mut now);
            // a shadow falls on a button: nothing of it gets lighter
            let lighter = |(now, old): (&u32, &u32)| now.to_le_bytes().iter().zip(old.to_le_bytes()).any(|(now, old)| *now > old);
            assert_eq!(c.px.iter().zip(&before).position(lighter), None, "a finger at {at:?}");
            go(&mut ui, &view, 0, &[(Cancel, at)]);
        }
    }

    /// Each change drawn over the last must leave what a fresh drawing gives.
    #[test]
    fn what_is_drawn_in_parts_is_the_whole() {
        let base = view();
        let layers = vec![Layer { on: true, recording: false }, Layer { on: false, recording: false }];
        let row = Row { name: "Evening".into(), line: "Harp · 3.1 s".into(), can_stack: true };
        let naming = |status, can_save| Sheet::Name { name: "Track 01".into(), status, can_save, button: "Save track" };
        let views = [
            base.clone(),
            View { pressed: 0b10001, text: "G".into(), ..base.clone() },
            View { playing: 0b1000, can_save: true, transport: Transport::Paused, layers: layers.clone(), ..base.clone() },
            View { sound: Sound { color: 2, tone: 0, reverb: 150, ..Sound::default() }, erasing: true, layers: layers.clone(), ..base.clone() },
            View { sheet: Sheet::Library(vec![row; 7]), layers, ..base.clone() },
            View { sheet: Sheet::Remove { name: "Evening".into() }, ..base.clone() },
            View { sheet: naming("", true), ..base.clone() },
            View { sheet: naming("This name is already taken.", false), pressed: 1, ..base.clone() },
            View { sheet: Sheet::Library(Vec::new()), ..base.clone() },
            View { transport: Transport::Armed, ..base.clone() },
            base,
        ];
        let (mut ui, mut c, mut now) = (Ui::new(), Canvas::new(720, 1600), 1.0);
        for (i, view) in views.iter().enumerate() {
            settle(&mut ui, &mut c, view, &mut now);
            assert_eq!(ui.draw(&mut c, view, &[0.0; 2048], now), None, "view {i} is drawn again with no change");
            let parts = c.px.to_vec();
            ui.redraw();
            assert_eq!(ui.draw(&mut c, view, &[0.0; 2048], now), Some(SCREEN));
            let wrong = parts.iter().zip(c.px.iter()).position(|(a, b)| a != b).map(|at| (at % 720, at / 720));
            assert_eq!(wrong, None, "view {i} differs from a fresh drawing first at");
        }
    }

    #[test]
    fn a_text_on_the_glass_leaves_its_corners_round() {
        let (mut ui, mut c, glass) = (Ui::new(), Canvas::new(720, 1600), layout::SCREEN_GLASS);
        settle(&mut ui, &mut c, &view(), &mut 1.0);
        let at = |x: i32, y: i32| c.px[(y * 720 + x) as usize];
        // the texts begin 30 px from the edge
        for (x, y) in (0..30).flat_map(|x| (0..46).map(move |y| (x, y))) {
            let corners = [at(glass.x0 + x, glass.y0 + y), at(glass.x1 - 1 - x, glass.y0 + y), at(glass.x0 + x, glass.y1 - 1 - y), at(glass.x1 - 1 - x, glass.y1 - 1 - y)];
            assert_eq!(corners, [corners[0]; 4], "{x} and {y} from the edges");
        }
    }

    #[test]
    fn what_a_finger_presses_is_drawn_and_drawn_back() {
        let naming = Sheet::Name { name: "Track 01".into(), status: "", can_save: true, button: "Save track" };
        let (mut ui, mut c, mut now) = (Ui::new(), Canvas::new(720, 1600), 1.0);
        for (sheet, places) in [(Sheet::None, [KEY, (520, 120), (60, 120), (160, 350)]), (naming, [(42, 1218), (460, 1218), (360, 1060), (658, 810)])] {
            let view = View { sheet, ..view() };
            settle(&mut ui, &mut c, &view, &mut now);
            let before = c.px.to_vec();
            for at in places {
                go(&mut ui, &view, 0, &[(Down, at)]);
                settle(&mut ui, &mut c, &view, &mut now);
                assert!(c.px[..] != before[..], "the press at {at:?} is not seen");
                go(&mut ui, &view, 0, &[(Cancel, at)]);
                settle(&mut ui, &mut c, &view, &mut now);
                assert!(c.px[..] == before[..], "the press at {at:?} left a trace");
            }
        }
    }
}
