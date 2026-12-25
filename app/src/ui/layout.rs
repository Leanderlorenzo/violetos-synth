//! Where things stand on the 720 x 1600 screen, and their colours: synth.css at 360 x 800 with
//! two pixels to each of its own. The browser puts every box on whole pixels of the page, so here
//! on even ones.
use violet::{rgb, Color, Rect};

use super::icons;
use crate::types::{Input, Transport, View, MAX_LAYERS};

pub const WHITE: Color = rgb(0xff, 0xff, 0xff);
pub const BLACK: Color = rgb(0, 0, 0);
pub const INK: Color = rgb(0x10, 0x10, 0x10);
pub const TILE: Color = rgb(0xef, 0xef, 0xef);
pub const GLASS: Color = rgb(0x15, 0x15, 0x15);
pub const SMALL_PRINT: Color = rgb(0xee, 0xee, 0xee);
pub const PILL: Color = rgb(0x17, 0x17, 0x17);
pub const PRIMARY: Color = rgb(0x14, 0x14, 0x14);
pub const LAYER: Color = rgb(0x16, 0x16, 0x16);
pub const HELD: Color = rgb(0x12, 0x12, 0x12);
pub const RED: Color = rgb(0xed, 0x4c, 0x24);
pub const DELETE: Color = rgb(0xcf, 0x38, 0x1b);
pub const YELLOW: Color = rgb(0xff, 0xc7, 0x4a);

pub const SCREEN: Rect = Rect::new(0, 0, 720, 1600);

pub const NEW: Rect = Rect::new(18, 78, 138, 166);
pub const FOLDER: Rect = Rect::new(480, 78, 568, 166);
pub const SAVE: Rect = Rect::new(576, 78, 702, 166);
pub const VOICINGS: Rect = Rect::new(24, 198, 312, 498);
pub const SCREEN_GLASS: Rect = Rect::new(332, 198, 696, 498);
/// The dials' centres.
pub const DIALS: [(i32, i32); 3] = [(130, 612), (360, 612), (590, 612)];
/// Everything from here down moves when the strip of layers comes. It ends where the phone waits
/// for a swipe home.
pub const DECK: Rect = Rect::new(0, 764, 720, 1488);
/// The strip and the gap under it, through which it comes up.
pub const STRIP: Rect = Rect::new(18, DECK.y0, 702, DECK.y0 + 102);
const TAB: i32 = 92;
/// So close to something a finger still means it: the page's room at the screen's edges.
const REACH: i32 = 18;

/// The columns of three and of four in the page's width.
const THIRDS: [(i32, i32); 3] = [(18, 240), (248, 472), (480, 702)];
const QUARTERS: [(i32, i32); 4] = [(18, 184), (192, 356), (364, 530), (538, 702)];

const fn column((x0, x1): (i32, i32), y0: i32, y1: i32) -> Rect {
    Rect::new(x0, y0, x1, y1)
}

pub const fn voicing(i: usize) -> Rect {
    let y = 204 + i as i32 * 96;
    Rect::new(30, y, 306, y + 96)
}

/// The lines of a voicing's icon: a chord, or the interval of a lead.
pub const fn voicing_icon(i: usize, melodic: bool) -> &'static str {
    match (i, melodic) {
        (0, false) => "M10 8h9M15 13h9M10 18h9",
        (1, false) => "M10 5h9M15 10h9M10 15h9M15 20h9",
        (_, false) => "M10 3h9M15 8h9M10 13h9M15 18h9M10 23h9",
        (0, true) => "M10 12h9",
        (1, true) => "M10 7h9M15 18h9",
        (_, true) => "M10 3h9M15 22h9",
    }
}

/// Where a dial takes a finger.
const fn dial(i: usize) -> Rect {
    column(THIRDS[i], 522, 754)
}

/// The four buttons under the dials.
pub const fn bank(i: usize, strip: bool) -> Rect {
    let y = if strip { STRIP.y1 } else { DECK.y0 };
    column(QUARTERS[i], y, y + 150)
}

/// The pad of a scale degree: 4, 5 and 6 above 0 to 3.
pub const fn pad(degree: usize, strip: bool) -> Rect {
    let (top, middle, next) = if strip { (1026, 1208, 1216) } else { (924, 1146, 1154) };
    if degree >= 4 { column(THIRDS[degree - 4], top, middle) } else { column(QUARTERS[degree], next, DECK.y1) }
}

/// What a button of the strip is.
#[derive(Clone, Copy, PartialEq)]
pub enum Tab {
    Layer(usize),
    Add,
    Finish,
    Bin,
}

/// The strip's buttons, from the left. While layers are deleted the room of "+" stays empty.
pub fn strip(view: &View) -> Vec<(Rect, Tab)> {
    let count = view.layers.len();
    if count == 0 {
        return Vec::new();
    }
    let recording = view.overdub.is_some();
    let add = !recording && count < MAX_LAYERS;
    let shares = count + (recording || add) as usize;
    let room = if recording { 684.0 } else { 684.0 - 100.0 };
    let share = (room + 8.0) / shares as f32;
    let even = |x: f32| (x / 2.0).round() as i32 * 2;
    let place = |i: usize| {
        let x = STRIP.x0 as f32 + share * i as f32;
        Rect::new(even(x), STRIP.y0, even(x + share - 8.0), STRIP.y0 + TAB)
    };
    let mut tabs: Vec<_> = (0..count).map(|i| (place(i), Tab::Layer(i))).collect();
    if recording {
        tabs.push((place(count), Tab::Finish));
    } else {
        if add && view.can_add && !view.erasing {
            tabs.push((place(count), Tab::Add));
        }
        tabs.push((Rect::new(610, STRIP.y0, 702, STRIP.y0 + TAB), Tab::Bin));
    }
    tabs
}

/// What a button of the strip does; nothing for the layer that is recorded.
pub fn tab_does(tab: Tab, view: &View) -> Option<Input> {
    match tab {
        Tab::Layer(i) if view.layers[i].recording => None,
        Tab::Layer(i) => Some(Input::Layer(i as u8)),
        Tab::Add => Some(Input::AddLayer),
        Tab::Finish => Some(Input::FinishLayer),
        Tab::Bin => Some(Input::Trash),
    }
}

/// What a finger can come down on.
pub enum Target {
    Pad(u8),
    Dial(u8),
    /// What the button does, if it does something now.
    Button(Option<Input>),
}

/// What a finger that comes down at a point means: the nearest, as a browser finds it.
pub fn target_at(x: i32, y: i32, view: &View) -> Option<(Rect, Target)> {
    let strip = !view.layers.is_empty();
    let pads = (0..7).map(|i| (pad(i as usize, strip), Target::Pad(i)));
    let dials = (0..3).map(|i| (dial(i as usize), Target::Dial(i)));
    let buttons = buttons(view).into_iter().map(|(at, does)| (at, Target::Button(does)));
    let near = pads.chain(dials).chain(buttons).filter(|(at, _)| y < DECK.y1 && reaches(*at, x, y));
    near.min_by_key(|(at, _)| away(*at, x, y))
}

/// Whether a finger at a point can still mean what is there.
pub fn reaches(at: Rect, x: i32, y: i32) -> bool {
    away(at, x, y) <= REACH * REACH
}

/// The square of a point's distance.
fn away(at: Rect, x: i32, y: i32) -> i32 {
    let (dx, dy) = (x - x.clamp(at.x0, at.x1 - 1), y - y.clamp(at.y0, at.y1 - 1));
    dx * dx + dy * dy
}

/// The pad at a point.
pub fn pad_at(x: i32, y: i32, view: &View) -> Option<u8> {
    let strip = !view.layers.is_empty();
    (0..7).find(|&i| pad(i as usize, strip).contains(x, y))
}

/// The buttons of the instrument and what each does now.
fn buttons(view: &View) -> Vec<(Rect, Option<Input>)> {
    let has_strip = !view.layers.is_empty();
    let mut buttons = vec![(NEW, Some(Input::New)), (FOLDER, Some(Input::Library)), (SAVE, view.can_save.then_some(Input::Save))];
    buttons.extend((0..3).map(|i| (voicing(i), Some(Input::Voicing(i as u8)))));
    let bank_does = [Input::Loop, Input::NextKey, Input::NextPreset, Input::NextMode];
    buttons.extend(bank_does.into_iter().enumerate().map(|(i, does)| (bank(i, has_strip), Some(does))));
    buttons.extend(strip(view).into_iter().map(|(at, tab)| (at, tab_does(tab, view))));
    buttons
}

/// The icon of the loop's button and whether it is filled.
pub fn loop_icon(transport: Transport) -> (&'static str, bool) {
    match transport {
        Transport::Idle => (icons::LOOP, false),
        Transport::Armed => (icons::CROSS, false),
        Transport::Record => (icons::RECORD, true),
        Transport::Play => (icons::STOP, true),
        Transport::Paused => (icons::PLAY, true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Layer;

    #[test]
    fn the_strip_shares_its_width() {
        let mut view = View { layers: vec![Layer::default(); 2], can_add: true, ..View::default() };
        let edges = |view: &View| strip(view).iter().map(|(r, _)| (r.x0, r.x1)).collect::<Vec<_>>();
        assert_eq!(edges(&view), [(18, 208), (216, 404), (412, 602), (610, 702)]);
        view.erasing = true;
        assert_eq!(edges(&view), [(18, 208), (216, 404), (610, 702)]);
        view.erasing = false;
        view.overdub = Some(false);
        assert_eq!(edges(&view), [(18, 240), (248, 472), (480, 702)]);
        view.overdub = None;
        view.layers = vec![Layer::default(); 4];
        assert_eq!(edges(&view), [(18, 158), (166, 306), (314, 454), (462, 602), (610, 702)]);
        view.layers.clear();
        assert!(edges(&view).is_empty());
    }
}
