//! The instrument itself. Each part remembers how it was drawn, and is drawn again when it should
//! look different.
use violet::{mix, rgb, Canvas, Color, Rect};

use super::dial::Face;
use super::icons::{self, Icon};
use super::layout::{self, *};
use super::motion::{Curve, Dress, Fade, Glide, EASE_OUT};
use super::paint::{home_bar, inner_shadow, outline, tile, Brush};
use super::scope::Scope;
use super::text::{style, Style};
use crate::types::{Input, Transport, View};

/// The transitions of synth.css: the voicing's pill and names, the dials, the strip, the buttons.
const PILL_WAY: (f64, Curve) = (0.23, Curve(0.17, 0.85, 0.21, 1.05));
const NAME_WAY: f64 = 0.16;
const DIAL_WAY: (f64, Curve) = (0.11, Curve(0.18, 1.37, 0.34, 1.0));
const STRIP_WAY: f64 = 0.24;
const PRESS_WAY: f64 = 0.04;
const BUTTON_WAY: f64 = 0.12;

const TITLE: Style = style(34);
const SMALL: Style = style(30);
const VOICING: Style = Style { size: 36, spacing: -0.03 };
const LARGE: Style = Style { size: 58, spacing: -0.035 };
const DIAL: Style = style(28);
const PAD: Style = style(38);

/// Where the texts on the glass stand, inside its round corners.
const LARGE_AREA: Rect = Rect::new(350, 212, 678, 302);
const SMALL_AREA: Rect = Rect::new(350, 428, 678, 480);
const CYCLE_BAR: i32 = 12;

const PLAIN: Dress = Dress { ground: TILE, ink: INK };

/// The buttons that are always there, by their place in `Instrument::keys`.
const NEW_KEY: usize = 0;
const FOLDER_KEY: usize = 1;
const SAVE_KEY: usize = 2;
const BANK: usize = 3;
const PADS: usize = 7;
const KEYS: usize = 14;

/// A button as it is drawn.
#[derive(Clone, PartialEq)]
pub struct Key {
    pub at: Rect,
    pub radius: i32,
    pub dress: Dress,
    pub pressed: bool,
    /// The loop sounds this pad: it has a dark edge.
    pub lit: bool,
    pub mark: Mark,
}

/// What stands on a button.
#[derive(Clone, PartialEq)]
pub enum Mark {
    /// A word and its baseline from the button's top.
    Word(String, Style, i32),
    /// An icon and its box's corner from the button's.
    Icon(Icon, f32, f32),
    /// A layer's number, with its lamp, struck through when it is muted.
    Layer { number: usize, lamp: Color, muted: bool },
}

#[derive(Clone, PartialEq)]
struct Voicings {
    pill: i32,
    inks: [Color; 3],
    pressed: [bool; 3],
    names: [&'static str; 3],
    melodic: bool,
}

pub struct Instrument {
    scope: Scope,
    face: Face,
    fades: [Fade; KEYS],
    names: [Fade; 3],
    pill: Glide,
    turns: [Glide; 3],
    /// The strip of layers comes up: 0 to 1.
    strip_way: Glide,
    /// A view has been drawn, so what changes from now on moves.
    begun: bool,

    // what the screen shows; nothing of it is known when `whole` is drawn next
    whole: bool,
    has_strip: bool,
    keys: [Option<Key>; KEYS],
    strip: Vec<Key>,
    voicings: Option<Voicings>,
    text: String,
    small: String,
    /// The angles of the dials' pointers.
    dials: [f32; 3],
    cycle: i32,
}

impl Instrument {
    pub fn new() -> Instrument {
        Instrument {
            scope: Scope::new(),
            face: Face::new(),
            fades: [Fade::new(PLAIN); KEYS],
            names: [Fade::new(PLAIN); 3],
            pill: Glide::new(0.0, PILL_WAY.0, PILL_WAY.1),
            turns: [Glide::new(0.0, DIAL_WAY.0, DIAL_WAY.1); 3],
            strip_way: Glide::new(0.0, STRIP_WAY, EASE_OUT),
            begun: false,
            whole: true,
            has_strip: false,
            keys: [const { None }; KEYS],
            strip: Vec::new(),
            voicings: None,
            text: String::new(),
            small: String::new(),
            dials: [0.0; 3],
            cycle: 0,
        }
    }

    /// The next `draw` paints everything.
    pub fn redraw(&mut self) {
        self.whole = true;
    }

    pub fn moving(&self, view: &View, now: f64) -> bool {
        view.sounding
            || view.transport == Transport::Play
            || !self.scope.resting()
            || self.pill.moving(now)
            || self.strip_way.moving(now)
            || self.turns.iter().any(|turn| turn.moving(now))
            || self.fades.iter().chain(&self.names).any(|fade| fade.moving(now))
    }

    /// Draws what changed and adds its place to `changed`. `held`: what the buttons under fingers do.
    pub fn draw(&mut self, c: &mut Canvas, brush: &mut Brush, view: &View, held: &[Input], wave: &[f32; 2048], now: f64, changed: &mut Vec<Rect>) {
        self.aim(view, held, now);
        let has_strip = !view.layers.is_empty();
        let whole = std::mem::take(&mut self.whole);
        if whole {
            self.background(c, brush);
            changed.push(SCREEN);
            self.has_strip = has_strip;
        } else if has_strip != self.has_strip {
            // the bank and the pads move
            self.has_strip = has_strip;
            c.fill(DECK, WHITE);
            self.keys[BANK..].fill(None);
            self.strip.clear();
            changed.push(DECK);
        }
        for (i, key) in self.buttons(view, held, now).into_iter().enumerate() {
            if self.keys[i].as_ref() != Some(&key) {
                draw_key(c, brush, &key);
                changed.push(key.at);
                self.keys[i] = Some(key);
                self.cycle = if i == BANK { 0 } else { self.cycle };
            }
        }
        self.draw_cycle(c, view, changed);
        self.draw_strip(c, brush, view, held, now, changed);
        self.draw_voicings(c, brush, view, held, now, changed);
        self.draw_texts(c, brush, view, changed);
        for i in 0..3 {
            let degrees = self.turns[i].at(now);
            let old = std::mem::replace(&mut self.dials[i], degrees);
            if whole {
                self.draw_dial(c, brush, i, degrees);
            } else if degrees != old {
                changed.push(self.face.turn(c, layout::DIALS[i], old, degrees));
            }
        }
        changed.extend(self.scope.draw(c, view.sounding.then_some(wave), now));
    }

    /// Sends everything that moves to where the view wants it.
    fn aim(&mut self, view: &View, held: &[Input], now: f64) {
        for (i, fade) in self.fades.iter_mut().enumerate() {
            let pressed = if i >= PADS { view.pressed >> (i - PADS) & 1 == 1 } else { held.contains(&BUTTONS[i]) };
            fade.aim(dress(i, view), if pressed { PRESS_WAY } else { BUTTON_WAY }, now);
        }
        for (i, fade) in self.names.iter_mut().enumerate() {
            fade.aim(Dress { ground: TILE, ink: if i == view.sound.color as usize { WHITE } else { INK } }, NAME_WAY, now);
        }
        self.pill.aim(view.sound.color as f32, now);
        for (turn, degrees) in self.turns.iter_mut().zip(turns(view)) {
            turn.aim(degrees, now);
        }
        if view.layers.is_empty() {
            self.strip_way.aim(0.0, now);
            self.strip_way.settle();
        } else {
            self.strip_way.aim(1.0, now);
        }
        if !std::mem::replace(&mut self.begun, true) {
            self.fades.iter_mut().chain(&mut self.names).for_each(Fade::settle);
            [&mut self.pill, &mut self.strip_way].into_iter().chain(&mut self.turns).for_each(Glide::settle);
        }
    }

    /// What never changes. All the rest is drawn after it.
    fn background(&mut self, c: &mut Canvas, brush: &mut Brush) {
        c.fill(SCREEN, WHITE);
        brush.text.centred(c, "Synth", 360.0, 132, TITLE, INK);
        tile(c, SCREEN_GLASS, 46, GLASS, WHITE);
        home_bar(c);
        self.keys.fill(None);
        self.strip.clear();
        self.voicings = None;
        self.text.clear();
        self.small.clear();
        self.scope.redraw();
    }

    /// A dial and its name.
    fn draw_dial(&self, c: &mut Canvas, brush: &mut Brush, i: usize, degrees: f32) {
        self.face.draw(c, layout::DIALS[i], degrees);
        brush.text.centred(c, ["Tone", "Space", "Reverb"][i], 129.3 + 230.7 * i as f32, 724, DIAL, INK);
    }

    fn buttons(&self, view: &View, held: &[Input], now: f64) -> [Key; KEYS] {
        let strip = !view.layers.is_empty();
        std::array::from_fn(|i| {
            let plain = |at, radius, mark| Key { at, radius, dress: self.fades[i].at(now), pressed: i < PADS && held.contains(&BUTTONS[i]), lit: false, mark };
            match i {
                NEW_KEY => plain(NEW, 32, Mark::Word("New".into(), SMALL, 54)),
                FOLDER_KEY => plain(FOLDER, 32, Mark::Icon(Icon { path: icons::FOLDER, scale: 22.0 / 15.0, stroke: 2.0, filled: false }, 22.0, 22.0)),
                SAVE_KEY => plain(SAVE, 32, Mark::Word("Save".into(), SMALL, 54)),
                BANK..PADS => {
                    let ((path, filled), stroke, x) = match i - BANK {
                        0 => (loop_icon(view.transport), 1.75, 56.0),
                        1 => ((icons::KEY, false), 1.75, 54.0),
                        2 => ((icons::SOUND, false), 1.75, 56.0),
                        _ => ((icons::MODE, false), 3.5, 54.0),
                    };
                    plain(bank(i - BANK, strip), 42, Mark::Icon(Icon { path, scale: 1.8, stroke, filled }, x, 48.0))
                }
                _ => {
                    let pad = i - PADS;
                    let at = layout::pad(pad, strip);
                    let pressed = view.pressed >> pad & 1 == 1;
                    let lit = !pressed && view.playing >> pad & 1 == 1;
                    Key { pressed: false, lit, ..plain(at, 42, Mark::Word(view.pads[pad].clone(), PAD, at.height() - 46)) }
                }
            }
        })
    }

    /// The bar at the foot of the loop's button: how far the loop has come.
    fn draw_cycle(&mut self, c: &mut Canvas, view: &View, changed: &mut Vec<Rect>) {
        let at = bank(0, self.has_strip);
        let cycle = if view.transport == Transport::Play { (view.cycle * at.width() as f32).round() as i32 } else { 0 };
        if cycle == self.cycle {
            return;
        }
        self.cycle = cycle;
        let area = Rect { y0: at.y1 - CYCLE_BAR, ..at };
        let ground = self.keys[BANK].as_ref().map_or(PRIMARY, |key| key.dress.ground);
        for (clip, color) in [(area, ground), (Rect { x1: at.x0 + cycle, ..area }, YELLOW)] {
            c.set_clip(clip);
            tile(c, at, 42, color, WHITE);
        }
        c.reset_clip();
        changed.push(area);
    }

    fn draw_strip(&mut self, c: &mut Canvas, brush: &mut Brush, view: &View, held: &[Input], now: f64, changed: &mut Vec<Rect>) {
        let shown = self.strip_way.at(now);
        let lower = ((1.0 - shown) * 10.0).round() as i32;
        let strip: Vec<Key> = layout::strip(view).into_iter().map(|(at, tab)| {
            let (dress, mark) = tab_look(view, tab);
            let faint = |color| mix(WHITE, color, shown);
            Key {
                at: at.offset(0, lower),
                radius: 32,
                dress: Dress { ground: faint(dress.ground), ink: faint(dress.ink) },
                pressed: tab_does(tab, view).is_some_and(|does| held.contains(&does)),
                lit: false,
                mark,
            }
        }).collect();
        if strip != self.strip {
            c.fill(STRIP, WHITE);
            strip.iter().for_each(|key| draw_key(c, brush, key));
            changed.push(STRIP);
            self.strip = strip;
        }
    }

    fn draw_voicings(&mut self, c: &mut Canvas, brush: &mut Brush, view: &View, held: &[Input], now: f64, changed: &mut Vec<Rect>) {
        let look = Voicings {
            pill: (self.pill.at(now) * 96.0).round() as i32,
            inks: std::array::from_fn(|i| self.names[i].at(now).ink),
            pressed: std::array::from_fn(|i| held.contains(&Input::Voicing(i as u8))),
            names: view.voicings,
            melodic: view.melodic,
        };
        if self.voicings.as_ref() == Some(&look) {
            return;
        }
        tile(c, VOICINGS, 46, TILE, WHITE);
        c.round_rect(voicing(0).offset(0, look.pill), 40.0, PILL);
        for i in 0..3 {
            let (at, ink) = (voicing(i), look.inks[i]);
            if look.pressed[i] {
                inner_shadow(c, at, 40);
            }
            let icon = Icon { path: voicing_icon(i, look.melodic), scale: 29.0 / 15.0, stroke: 2.8, filled: false };
            brush.icon(c, icon, at.x0 as f32 + 28.0, at.y0 as f32 + 22.87, ink);
            brush.text.draw(c, look.names[i], at.x0 as f32 + 108.0, at.y0 + 58, VOICING, ink);
        }
        changed.push(VOICINGS);
        self.voicings = Some(look);
    }

    fn draw_texts(&mut self, c: &mut Canvas, brush: &mut Brush, view: &View, changed: &mut Vec<Rect>) {
        let mut line = |old: &mut String, new: &String, area: Rect, y: i32, style: Style, color: Color| {
            if old != new {
                c.fill(area, GLASS);
                let text = brush.text.fit(new, 304.0, style);
                brush.text.draw(c, &text, 362.0, y, style, color);
                changed.push(area);
                old.clone_from(new);
            }
        };
        line(&mut self.text, &view.text, LARGE_AREA, 278, LARGE, WHITE);
        line(&mut self.small, &view.small, SMALL_AREA, 462, SMALL, SMALL_PRINT);
    }
}

/// What the buttons do that stand still, in the order of `Instrument::keys`.
const BUTTONS: [Input; PADS] = [Input::New, Input::Library, Input::Save, Input::Loop, Input::NextKey, Input::NextPreset, Input::NextMode];

/// The colours a button should have.
fn dress(i: usize, view: &View) -> Dress {
    let on = |ground| Dress { ground, ink: WHITE };
    match i {
        FOLDER_KEY => Dress { ground: WHITE, ink: INK },
        SAVE_KEY if view.can_save => on(PRIMARY),
        SAVE_KEY => Dress { ground: TILE, ink: rgb(0x77, 0x77, 0x77) },
        BANK => match view.transport {
            Transport::Armed | Transport::Record => on(RED),
            Transport::Play => on(PRIMARY),
            Transport::Idle | Transport::Paused => PLAIN,
        },
        5 => Dress { ground: YELLOW, ink: INK },
        6 => on(RED),
        PADS.. if view.pressed >> (i - PADS) & 1 == 1 => on(HELD),
        PADS.. if view.playing >> (i - PADS) & 1 == 1 => Dress { ground: WHITE, ink: INK },
        _ => PLAIN,
    }
}

/// The angles of the dials' pointers in degrees.
fn turns(view: &View) -> [f32; 3] {
    let sound = &view.sound;
    [(sound.tone, 100.0), (sound.space, 100.0), (sound.reverb, 150.0)].map(|(value, most)| value as f32 * 276.0 / most - 138.0)
}

/// The colours of a button of the strip and what stands on it.
fn tab_look(view: &View, tab: Tab) -> (Dress, Mark) {
    let icon = |path| Mark::Icon(Icon { path, scale: 1.4, stroke: 2.1, filled: false }, 0.0, 26.0);
    match tab {
        Tab::Layer(i) if view.erasing => (Dress { ground: DELETE, ink: WHITE }, Mark::Word(format!("× {}", i + 1), SMALL, 56)),
        Tab::Layer(i) => {
            let layer = &view.layers[i];
            let (ground, ink) = match layer {
                layer if layer.recording => (RED, WHITE),
                layer if layer.on => (LAYER, WHITE),
                _ => (TILE, rgb(0x68, 0x68, 0x68)),
            };
            let muted = !layer.on;
            (Dress { ground, ink }, Mark::Layer { number: i + 1, lamp: if muted { ink } else { YELLOW }, muted })
        }
        Tab::Add => (PLAIN, icon(icons::PLUS)),
        Tab::Finish => (Dress { ground: RED, ink: WHITE }, icon(if view.overdub == Some(true) { icons::TICK } else { icons::CROSS })),
        Tab::Bin => (PLAIN, icon(if view.erasing { icons::TICK_SMALL } else { icons::BIN })),
    }
}

fn draw_key(c: &mut Canvas, brush: &mut Brush, key: &Key) {
    let ink = key.dress.ink;
    brush.button(c, key.at, key.radius, key.dress.ground, key.pressed);
    if key.lit {
        outline(c, key.at, key.radius, 4, GLASS);
    }
    let middle = (key.at.x0 + key.at.x1) as f32 / 2.0;
    match &key.mark {
        Mark::Word(word, style, down) => brush.text.centred(c, word, middle, key.at.y0 + down, *style, ink),
        // an icon of the strip stands in the middle, whatever the button's width, on a whole CSS px
        Mark::Icon(icon, x, y) => {
            let x = if *x == 0.0 { ((middle - 15.0 * icon.scale) / 2.0).round() * 2.0 } else { key.at.x0 as f32 + x };
            brush.icon(c, *icon, x, key.at.y0 as f32 + y, ink);
        }
        Mark::Layer { number, lamp, muted } => {
            let number = number.to_string();
            let width = brush.text.width(&number, SMALL);
            let from = middle - (width + 24.0) / 2.0;
            c.circle(from + 6.0, key.at.y0 as f32 + 46.0, 6.0, if *muted { ink } else { *lamp });
            brush.text.draw(c, &number, from + 24.0, key.at.y0 + 56, SMALL, ink);
            if *muted {
                let from = (from + 24.0).round() as i32;
                c.fill(Rect::new(from, key.at.y0 + 44, from + width.round() as i32, key.at.y0 + 47), ink);
            }
        }
    }
}
