//! The sheet that comes up from the foot: the library, the name of a track, and two questions.
use std::time::Instant;

use violet::device::{TOUCH_DOWN, TOUCH_MOVE, TOUCH_UP};
use violet::faceplate::scroll::Scroller;
use violet::keyboard::{Key, Keyboard, TOP, TRAY_CORNER};
use violet::{mix, rgb, Canvas, Color, Fonts, Rect};

use super::field::Field;
use super::layout::{LAYER, PRIMARY, SCREEN, TILE, WHITE};
use super::motion::Dress;
use super::paint::{backdrop, home_bar, outline, tile, Brush};
use super::text::{style, Style, Type};
use super::Touch;
use crate::types::{Input, Row, Sheet};

const RADIUS: i32 = 42;
pub const CORNER: i32 = 56;
/// The title and the cross above what a sheet holds, and the page's room at its foot.
const HEAD: i32 = 126;
const FOOT: i32 = 60;
const TALLEST: i32 = 1060;
/// The room between the last button and the keyboard, and how far over the keyboard the letter
/// above a finger reaches.
const ABOVE_KEYS: i32 = 24;
const LETTER: i32 = 80;
const KEY: i32 = 120;
const STEP: i32 = 128;
const NAME: Style = style(34);
const SMALL: Style = style(28);
const NOTE: Style = style(30);
const PRIMARY_KEY: Dress = Dress { ground: PRIMARY, ink: WHITE };
const PLAIN_KEY: Dress = Dress { ground: TILE, ink: PRIMARY };
const MARK: Color = rgb(0xac, 0xce, 0xf7);
/// A finger that goes this far on the list moves it.
const SLOP: i32 = 16;

/// What a finger does on the sheet.
#[derive(Clone, PartialEq)]
pub enum Grip {
    /// A tap above the sheet closes it.
    Backdrop,
    Button { at: Rect, does: Input, on: bool },
    /// The list, and the button under the finger until the list moves.
    List { from: i32, tap: Option<(Rect, Input)> },
    Field,
    Keys,
}

impl Grip {
    /// The button that is drawn pressed.
    pub fn presses(&self) -> Option<Input> {
        match self {
            Grip::Button { does, on: true, .. } | Grip::List { tap: Some((_, does)), .. } => Some(does.clone()),
            _ => None,
        }
    }
}

pub struct Panel {
    pub shows: Sheet,
    list: Scroller,
    field: Field,
    keyboard: Keyboard,
    fonts: Fonts,
    /// What the screen shows: the sheet's top edge, its pressed buttons and the list's place.
    edge: i32,
    drawn: Option<(Vec<Input>, i32)>,
    field_drawn: bool,
    keys_drawn: bool,
}

fn keyboard() -> Keyboard {
    Keyboard::with_action("done").without_emoji()
}

/// Reads what the keyboard is drawn with, so that the first sheet comes at once.
pub fn warm(c: &mut Canvas) {
    let mut keyboard = keyboard();
    keyboard.stand();
    keyboard.draw(c, &Fonts::faceplate());
}

impl Panel {
    pub fn new(shows: Sheet) -> Panel {
        let mut panel = Panel {
            shows: Sheet::None,
            list: Scroller::new(0.0, 0.0),
            field: Field::new(""),
            keyboard: keyboard(),
            fonts: Fonts::faceplate(),
            edge: SCREEN.y1,
            drawn: None,
            field_drawn: false,
            keys_drawn: false,
        };
        panel.show(shows);
        panel
    }

    /// Shows another sheet in its place.
    pub fn show(&mut self, shows: Sheet) {
        match (&self.shows, &shows) {
            (Sheet::Name { .. }, Sheet::Name { .. }) => {}
            (_, Sheet::Name { name, .. }) => {
                self.field = Field::new(name);
                self.keyboard.show();
            }
            (Sheet::Name { .. }, _) => self.keyboard = keyboard(),
            _ => {}
        }
        let is_list = |sheet: &Sheet| matches!(sheet, Sheet::Library(_));
        let stays = is_list(&self.shows) && is_list(&shows);
        self.shows = shows;
        let view = self.view().height() as f32 / 2.0;
        self.list.resize(view, (self.content() as f32 / 2.0 - view).max(0.0));
        if !stays {
            self.list.set(0.0);
        }
        self.redraw();
    }

    pub fn redraw(&mut self) {
        self.drawn = None;
        self.keys_drawn = false;
    }

    fn typing(&self) -> bool {
        matches!(self.shows, Sheet::Name { .. })
    }

    fn content(&self) -> i32 {
        match &self.shows {
            Sheet::None => 0,
            Sheet::Confirm | Sheet::Name { status: "", .. } => 2 * STEP - 8,
            Sheet::Name { .. } | Sheet::Remove { .. } => 362,
            Sheet::Library(rows) if rows.is_empty() => 106,
            Sheet::Library(rows) => rows.len() as i32 * STEP - 8,
        }
    }

    fn height(&self) -> i32 {
        (HEAD + self.content() + if self.typing() { ABOVE_KEYS } else { FOOT }).min(TALLEST)
    }

    /// The keyboard's top edge now.
    fn keys_top(&self) -> i32 {
        (self.keyboard.top() * 2.0) as i32
    }

    /// The sheet's top edge now: it comes up with the keyboard.
    pub fn top(&self) -> i32 {
        (if self.typing() { self.keys_top() } else { SCREEN.y1 }) - self.height()
    }

    /// The sheet's top edge at rest. A finger means what comes to rest where it is.
    fn rest(&self) -> i32 {
        (if self.typing() { TOP } else { SCREEN.y1 }) - self.height()
    }

    /// Where a list is seen.
    fn view(&self) -> Rect {
        let top = self.rest();
        Rect::new(18, top + HEAD, 702, top + self.height() - FOOT)
    }

    /// How far the list is scrolled.
    fn place(&self) -> i32 {
        (self.list.shown() * 2.0) as i32
    }

    pub fn moving(&self) -> bool {
        self.list.moving() || self.keyboard.moving() || self.keyboard.next_tick().is_some()
    }

    /// What can be tapped.
    fn buttons(&self) -> Vec<(Rect, Input)> {
        let top = self.rest();
        let wide = |row: i32| Rect::new(18, top + HEAD + row, 702, top + HEAD + row + KEY);
        let mut buttons = vec![(Rect::new(614, top + 28, 702, top + 116), Input::CloseSheet)];
        match &self.shows {
            Sheet::Confirm => buttons.extend([(wide(0), Input::SaveFirst), (wide(STEP), Input::Discard)]),
            Sheet::Name { can_save: true, .. } => buttons.push((wide(self.content() - KEY), Input::ConfirmSave)),
            Sheet::Remove { .. } => buttons.extend([(wide(114), Input::Remove), (wide(242), Input::Library)]),
            Sheet::Library(rows) => {
                let view = self.view();
                for (i, row) in rows.iter().enumerate() {
                    let [track, stack, remove] = columns(row, view.y0 - self.place() + i as i32 * STEP);
                    let does = [(track, Input::LoadTrack(i)), (stack, Input::StackTrack(i)), (remove, Input::AskRemove(i))];
                    buttons.extend(does.into_iter().map(|(at, does)| (at.intersect(view), does)));
                }
            }
            _ => {}
        }
        buttons
    }

    /// A finger comes down. The grip says what it holds.
    pub fn down(&mut self, x: i32, y: i32, at: (Instant, f64), out: &mut Vec<Input>) -> Option<Grip> {
        if self.typing() && y >= TOP {
            self.keys(TOUCH_DOWN, x, y, out);
            return Some(Grip::Keys);
        }
        if y < self.rest() {
            return Some(Grip::Backdrop);
        }
        let button = self.buttons().into_iter().find(|(at, _)| at.contains(x, y));
        if matches!(self.shows, Sheet::Library(_)) && self.view().contains(x, y) {
            let caught = self.list.down(y as f32 / 2.0, stamp(at.1), at.0);
            return Some(Grip::List { from: y, tap: button.filter(|_| !caught) });
        }
        if let Some((at, does)) = button {
            return Some(Grip::Button { at, does, on: true });
        }
        (self.typing() && input(self.rest()).contains(x, y)).then_some(Grip::Field)
    }

    /// The finger that holds `grip` moves, lifts, or is taken away.
    pub fn follow(&mut self, grip: &mut Grip, phase: Touch, (x, y): (i32, i32), at: (Instant, f64), text: &mut Type, out: &mut Vec<Input>) {
        match grip {
            Grip::Backdrop if phase == Touch::Up && y < self.rest() => out.push(Input::CloseSheet),
            Grip::Button { at, does, on } => {
                *on = at.contains(x, y);
                if phase == Touch::Up && *on {
                    out.push(does.clone());
                }
            }
            Grip::List { from, tap } => match phase {
                Touch::Up if tap.is_some() => {
                    self.list.cancel(at.0);
                    out.extend(tap.take().filter(|(at, _)| at.contains(x, y)).map(|(_, does)| does));
                }
                Touch::Up => self.list.up(stamp(at.1), at.0),
                Touch::Cancel => self.list.cancel(at.0),
                _ if tap.is_some() && (y - *from).abs() < SLOP => self.list.sample(y as f32 / 2.0, stamp(at.1)),
                _ => {
                    *tap = None;
                    self.list.moved(y as f32 / 2.0, stamp(at.1));
                }
            },
            Grip::Field if phase == Touch::Up => {
                let from = self.text_from(text);
                self.field.point(x as f32 - from, |part| text.width(part, NAME));
                self.field_drawn = false;
            }
            Grip::Keys => match phase {
                Touch::Move => self.keys(TOUCH_MOVE, x, y, out),
                Touch::Up => self.keys(TOUCH_UP, x, y, out),
                _ => {
                    self.keyboard.cancel();
                    self.keys_drawn = false;
                }
            },
            _ => {}
        }
    }

    fn keys(&mut self, kind: u16, x: i32, y: i32, out: &mut Vec<Input>) {
        let pressed = self.keyboard.touch(kind, x, y, &self.field.text[..self.field.caret]);
        self.keys_drawn = false;
        self.press(&pressed, out);
    }

    /// Writes keys into the name; Enter saves when that can be done.
    pub fn press(&mut self, keys: &[Key], out: &mut Vec<Input>) {
        for &key in keys {
            if key == Key::Go {
                if matches!(self.shows, Sheet::Name { can_save: true, .. }) {
                    out.push(Input::ConfirmSave);
                }
            } else if self.field.press(&mut self.keyboard, key) {
                out.push(Input::Name(self.field.text.clone()));
            }
            // shift lets go after a letter
            self.keys_drawn = false;
            self.field_drawn = false;
        }
    }

    /// One frame of the list and the keyboard; delete repeats while it is held.
    pub fn step(&mut self, at: Instant, out: &mut Vec<Input>) {
        self.list.step(at);
        if self.keyboard.moving() {
            self.keyboard.advance(at);
            self.keys_drawn = false;
        }
        let (keys, redraw) = self.keyboard.tick();
        self.keys_drawn &= !redraw;
        self.press(&keys, out);
    }

    /// Where the name starts: a long one goes left to keep the caret in the field.
    fn text_from(&self, text: &mut Type) -> f32 {
        58.0 - (text.width(&self.field.text[..self.field.caret], NAME) - 602.0).max(0.0)
    }

    /// Draws what changed over the darkened `stage` and returns where. `behind`: what is behind
    /// the round corners has changed.
    pub fn draw(&mut self, c: &mut Canvas, stage: &Canvas, brush: &mut Brush, pressed: Vec<Input>, behind: bool) -> Rect {
        let (top, edge) = (self.top(), self.edge);
        let new = (pressed, self.place());
        let mut changed = Rect::new(0, 0, 0, 0);
        if top != edge || self.drawn.as_ref() != Some(&new) {
            let scrolled = top == edge && self.drawn.as_ref().is_some_and(|old| old.0 == new.0);
            changed = if scrolled { self.view() } else { Rect::new(0, top, SCREEN.x1, SCREEN.y1) };
            c.set_clip(changed);
            c.fill(Rect::new(CORNER, top, SCREEN.x1 - CORNER, SCREEN.y1), WHITE);
            c.fill(Rect::new(0, top + CORNER, SCREEN.x1, SCREEN.y1), WHITE);
            self.fill(c, brush, top, &new.0);
            c.reset_clip();
            if !scrolled {
                corners(c, stage, top);
            }
            if top > edge {
                changed.y0 = edge;
                backdrop(c, stage, Rect { y1: top, ..changed });
            }
            self.edge = top;
            self.drawn = Some(new);
            self.field_drawn = false;
        } else if behind {
            corners(c, stage, top);
        }
        if self.typing() {
            if !self.field_drawn {
                changed = changed.union(self.name(c, brush, top));
                self.field_drawn = true;
            }
            if !self.keys_drawn || changed.y1 > self.keys_top() {
                changed = changed.union(self.tray(c, brush, top));
                self.keys_drawn = true;
            }
        }
        changed
    }

    fn fill(&self, c: &mut Canvas, brush: &mut Brush, top: i32, pressed: &[Input]) {
        let title = match &self.shows {
            Sheet::None => return,
            Sheet::Confirm => "Save this track?",
            Sheet::Name { .. } => "Save track",
            Sheet::Library(_) => "Saved tracks",
            Sheet::Remove { .. } => "Remove track?",
        };
        brush.text.centred(c, title, 360.0, top + 82, NAME, PRIMARY);
        let held = |does: &Input| pressed.contains(does);
        let cross = Dress { ground: WHITE, ink: PRIMARY };
        brush.labelled(c, Rect::new(614, top + 28, 702, top + 116), 32, ("×", style(46), 60), cross, held(&Input::CloseSheet));
        let from = top + HEAD;
        let key = |c: &mut Canvas, brush: &mut Brush, row: i32, label: &str, dress, does| {
            let at = Rect::new(18, from + row, 702, from + row + KEY);
            brush.labelled(c, at, RADIUS, (label, NAME, 70), dress, held(&does));
        };
        match &self.shows {
            Sheet::Confirm => {
                key(c, brush, 0, "Save track", PRIMARY_KEY, Input::SaveFirst);
                key(c, brush, STEP, "Discard changes", PLAIN_KEY, Input::Discard);
            }
            Sheet::Name { status, can_save, button, .. } => {
                let ground = if *can_save { PRIMARY } else { mix(WHITE, PRIMARY, 0.45) };
                key(c, brush, self.content() - KEY, button, Dress { ground, ink: WHITE }, Input::ConfirmSave);
                brush.text.centred(c, status, 360.0, from + 192, NOTE, PRIMARY);
            }
            Sheet::Remove { name } => {
                key(c, brush, 114, "Remove", PRIMARY_KEY, Input::Remove);
                key(c, brush, 242, "Cancel", PLAIN_KEY, Input::Library);
                let name = brush.text.fit(name, 620.0, NOTE);
                brush.text.centred(c, &name, 360.0, from + 64, NOTE, PRIMARY);
            }
            Sheet::Library(rows) if rows.is_empty() => {
                brush.text.centred(c, "Tap New, play a few chords, then tap Save.", 360.0, from + 64, NOTE, PRIMARY);
            }
            Sheet::Library(rows) => self.rows(c, brush, rows, from, pressed),
            Sheet::None => {}
        }
        if !self.typing() {
            home_bar(c);
        }
    }

    fn rows(&self, c: &mut Canvas, brush: &mut Brush, rows: &[Row], from: i32, pressed: &[Input]) {
        let clip = c.clip();
        c.set_clip(self.view().offset(0, from - self.view().y0).intersect(clip));
        let held = |does| pressed.contains(&does);
        for (i, row) in rows.iter().enumerate() {
            let y = from - self.place() + i as i32 * STEP;
            let [track, stack, remove] = columns(row, y);
            if !track.touches(c.clip()) {
                continue;
            }
            brush.button(c, track, RADIUS, PLAIN_KEY.ground, held(Input::LoadTrack(i)));
            let room = (track.width() - 80) as f32;
            let name = brush.text.fit(&row.name, room, NAME);
            brush.text.draw(c, &name, 58.0, y + 50, NAME, PLAIN_KEY.ink);
            let line = brush.text.fit(&row.line, room, SMALL);
            brush.text.draw(c, &line, 58.0, y + 94, SMALL, rgb(0x64, 0x64, 0x64));
            if row.can_stack {
                brush.labelled(c, stack, RADIUS, ("+ Layer", NOTE, 70), Dress { ground: LAYER, ink: WHITE }, held(Input::StackTrack(i)));
            }
            brush.labelled(c, remove, RADIUS, ("×", style(42), 74), PLAIN_KEY, held(Input::AskRemove(i)));
        }
        c.set_clip(clip);
    }

    /// The field with the name, its caret or its mark.
    fn name(&self, c: &mut Canvas, brush: &mut Brush, top: i32) -> Rect {
        let input = input(top);
        tile(c, input, RADIUS - 2, TILE, WHITE);
        outline(c, input, RADIUS - 2, 4, rgb(0x11, 0x11, 0x11));
        let from = self.text_from(&mut brush.text);
        let caret = (from + brush.text.width(&self.field.text[..self.field.caret], NAME)) as i32 & !1;
        let clip = c.clip();
        c.set_clip(Rect::new(input.x0 + 36, input.y0, input.x1 - 36, input.y1));
        let (upper, lower) = (input.y0 + 38, input.y0 + 76);
        if self.field.marked {
            c.fill(Rect::new(from as i32, upper, caret, lower + 2), MARK);
        }
        let empty = self.field.text.is_empty();
        let (text, color) = if empty { ("Track name", rgb(0x75, 0x75, 0x75)) } else { (&*self.field.text, PRIMARY) };
        brush.text.draw(c, text, from, input.y0 + 68, NAME, color);
        if !self.field.marked {
            c.fill(Rect::new(caret, upper, caret + 2, lower), PRIMARY);
        }
        c.set_clip(clip);
        input
    }

    /// The keyboard, and before it what of the sheet it can cover.
    fn tray(&self, c: &mut Canvas, brush: &mut Brush, top: i32) -> Rect {
        let keys = self.keys_top();
        let area = Rect::new(0, keys - LETTER, SCREEN.x1, SCREEN.y1);
        c.set_clip(Rect { y1: keys + TRAY_CORNER, ..area });
        c.fill(area, WHITE);
        self.fill(c, brush, top, self.drawn.as_ref().map_or(&[], |(pressed, _)| pressed));
        c.reset_clip();
        self.keyboard.draw(c, &self.fonts);
        area
    }
}

/// The sheet's two round corners over what stands behind them.
fn corners(c: &mut Canvas, stage: &Canvas, top: i32) {
    for x in [0, SCREEN.x1 - CORNER] {
        let at = Rect::new(x, top, x + CORNER, top + CORNER);
        backdrop(c, stage, at);
        c.set_clip(at);
        c.round_rect(Rect::new(0, top, SCREEN.x1, top + 2 * CORNER), CORNER as f32, WHITE);
    }
    c.reset_clip();
}

fn input(top: i32) -> Rect {
    Rect::new(20, top + HEAD + 2, 700, top + HEAD + KEY - 2)
}

/// A row's three buttons: the track, "+ Layer" and "×".
fn columns(row: &Row, y: i32) -> [Rect; 3] {
    let column = |x0, x1| Rect::new(x0, y, x1, y + KEY);
    if row.can_stack {
        [column(18, 426), column(434, 586), column(594, 702)]
    } else {
        [column(18, 586), column(0, 0), column(594, 702)]
    }
}

fn stamp(now: f64) -> u64 {
    (now * 1e6) as u64 + 1
}
