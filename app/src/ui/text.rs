//! Text as the page sets it in Inter: quarter-pixel places, kerning, letter-spacing, figures of
//! one width, and the closer setting Inter has at larger sizes.
use std::collections::HashMap;
use std::rc::Rc;

use violet::{rgb, Canvas, Color, Fonts, Rect};

use super::icons::{Icon, Mask};

/// A size in pixels and its letter-spacing in ems.
#[derive(Clone, Copy, PartialEq)]
pub struct Style {
    pub size: u32,
    pub spacing: f32,
}

pub const fn style(size: u32) -> Style {
    Style { size, spacing: 0.0 }
}

/// Font units in an em.
const EM: f32 = 2048.0;
/// The tabular figures, and with them the signs + and ×.
const FIGURE: f32 = 1328.0;
/// Glyphs are drawn this much larger and averaged, so that they can stand on parts of a pixel.
const FINE: usize = 4;
/// The room for one glyph, in pixels.
const WIDEST: usize = 96;

/// The pairs of Inter's kerning that show in names and labels, in font units.
const KERNING: [(&str, &[(i32, &str)]); 27] = [
    ("A", &[(-174, "T"), (-151, "Y"), (-140, "V"), (-139, "vwy"), (-116, "W"), (-70, "CGOQ"), (-40, "Ut"), (30, "A")]),
    ("B", &[(-116, "T")]),
    ("C", &[(-40, "A")]),
    ("DOQ", &[(-70, "AX"), (-69, "VY"), (-61, "T")]),
    ("F", &[(-186, "A"), (-174, "…"), (-139, "J"), (-81, "cdegoqø"), (-69, "uvyz"), (-60, "mnpr"), (-50, "a")]),
    ("G", &[(-61, "T"), (-46, "AVY")]),
    ("HIMNdl", &[(30, "t")]),
    ("JU", &[(-40, "A")]),
    ("K", &[(-128, "w"), (-81, "cdegoqvyø"), (-69, "CGOQu"), (32, "i")]),
    ("L", &[(-197, "T"), (-139, "Vvy"), (-69, "Y"), (-58, "CGOQ"), (-46, "t")]),
    ("P", &[(-197, "J…"), (-151, "A")]),
    ("R", &[(-49, "Y"), (-34, "V"), (-30, "cdegoqø")]),
    ("T", &[(-209, "t"), (-186, "J"), (-174, "A…"), (-160, "cdegoqø"), (-151, "su"), (-150, "a"), (-128, "vwxy"), (-116, "mnpr"), (-93, "z"), (-61, "CGOQ"), (40, "Y")]),
    ("V", &[(-197, "J…"), (-140, "A"), (-104, "acdegoqø"), (-93, "s"), (-69, "CGOQ"), (30, "V")]),
    ("W", &[(-197, "…"), (-128, "J"), (-116, "A"), (-104, "acdegoqø"), (-70, "mnpr"), (-69, "s"), (50, "W")]),
    ("XZ", &[(-70, "CGOQ")]),
    ("Y", &[(-197, "…"), (-157, "cdegoqø"), (-151, "A"), (-145, "a"), (-139, "s"), (-81, "ux"), (-80, "mnpr"), (-69, "CGJOQ"), (-58, "i"), (40, "T")]),
    ("ahmn", &[(-151, "Y"), (-140, "T"), (-104, "VW"), (-30, "vy")]),
    ("bceopø", &[(-174, "Y"), (-160, "T"), (-104, "VW"), (-69, "A"), (-58, "X"), (-46, "x"), (-40, "vy"), (-37, "w"), (-30, "z")]),
    ("f", &[(-116, "…"), (-80, "f"), (-70, "t"), (-60, "cdegoqø"), (-46, "s"), (-32, "a"), (30, "w")]),
    ("k", &[(-116, "T"), (-46, "cdegoqø")]),
    ("r", &[(-128, "…"), (-116, "JT"), (-81, "A"), (-34, "cdegoqø"), (32, "bfhijklmnprtvxy")]),
    ("s", &[(-151, "TY"), (-93, "V"), (-69, "W")]),
    ("t", &[(-50, "f"), (30, "w"), (40, "vy")]),
    ("vwy", &[(-151, "…"), (-139, "A"), (-38, "cdegoqø")]),
    ("x", &[(-128, "T"), (-46, "cdegoqø"), (40, "ft")]),
    ("z", &[(-69, "T"), (-30, "cdegoqø")]),
];

fn kerning(left: char, right: char) -> f32 {
    let row = KERNING.iter().find(|(lefts, _)| lefts.contains(left));
    row.and_then(|(_, pairs)| pairs.iter().find(|(_, rights)| rights.contains(right))).map_or(0.0, |&(units, _)| units as f32)
}

/// The signs of the keys, which Inter lacks: their outlines from the pen and how far they move it,
/// in hundredths of an em.
const SHARP: (&str, f32) = ("M4.1-52L10.8-53.2V-66.8L17.6-68V-54.5L29.6-56.6V-69.4L36-70.8V-57.8L42.6-59V-52.1L36-50.9V-35.4\
    L42.6-36.6V-29.7L36-28.5V-15.8L29.6-14.9V-27.3L17.6-25.2V-12.6L10.8-11.6V-23.9L4.1-22.7V-29.6L10.8-30.8V-46.3L4.1-45.1Z\
    M17.6-47.6L29.6-49.7V-34.2L17.6-32.1Z", 46.9);
const FLAT: (&str, f32) = ("M6.6-15.3V-71.5H12.6V-49C15-51 18-52.1 21.6-52.1C30-52.1 35.5-47 35.5-38.9C35.5-27 25-15.3 12-15.3Z\
    M12.8-41.6V-20.5C22-22.5 27.7-30 27.7-38C27.7-42.5 25-45.3 20.3-45.3C17.5-45.3 14.5-44 12.8-41.6Z", 39.9);

fn sign(ch: char) -> Option<(&'static str, f32)> {
    match ch {
        '♯' => Some(SHARP),
        '♭' => Some(FLAT),
        _ => None,
    }
}

/// Whether the page's `tabular-nums` gives it the width of a figure.
fn tabular(ch: char) -> bool {
    ch.is_ascii_digit() || ch == '+' || ch == '×'
}

/// How far a size is from 14 CSS px towards the 29 of the page's largest text. The page's Inter has
/// an optical size, which the font here does not have: above 14 px its text is set closer.
fn optical(size: u32) -> f32 {
    (size as f32 / 2.0 - 14.0) / 15.0
}

/// How much closer that is at 29 px, in ems. The dots of an ellipsis lose the most.
const ELLIPSIS: f32 = 0.171;

fn closer(ch: char) -> f32 {
    match ch {
        _ if tabular(ch) || sign(ch).is_some() => 0.0,
        '…' => ELLIPSIS,
        'B' | 'C' | 'G' | 'O' | 'Q' | 'R' => 0.010,
        'A'..='Z' | ' ' | 'i' | 'j' | 'l' | 'm' => 0.029,
        _ => 0.040,
    }
}

pub struct Type {
    fonts: Fonts,
    /// Advances in font units.
    advances: HashMap<char, f32>,
    /// Where a glyph is drawn large.
    fine: Canvas,
    /// Masks by character, size, phase and whether the ink is light.
    glyphs: HashMap<(char, u32, u8, bool), Rc<Mask>>,
}

impl Type {
    pub fn new() -> Type {
        Type { fonts: Fonts::faceplate(), advances: HashMap::new(), fine: Canvas::new(FINE * WIDEST, FINE * 84), glyphs: HashMap::new() }
    }

    fn units(&mut self, ch: char) -> f32 {
        if let Some((_, width)) = sign(ch) {
            return width / 100.0 * EM;
        }
        let fonts = &self.fonts;
        *self.advances.entry(ch).or_insert_with(|| fonts.regular(EM).width(ch.encode_utf8(&mut [0; 4])) as f32)
    }

    /// How far the pen goes on after `ch`.
    fn advance(&mut self, ch: char, next: Option<char>, style: Style) -> f32 {
        let size = style.size as f32;
        let units = match ch {
            _ if tabular(ch) => FIGURE,
            '.' | ',' => 550.0,
            _ => self.units(ch) + next.map_or(0.0, |next| kerning(ch, next)),
        };
        size * (units / EM + style.spacing - closer(ch) * optical(style.size))
    }

    pub fn width(&mut self, text: &str, style: Style) -> f32 {
        self.pens(text, style).last().map_or(0.0, |&(_, end)| end)
    }

    /// Every character and where the pen is after it.
    fn pens(&mut self, text: &str, style: Style) -> Vec<(char, f32)> {
        let mut pen = 0.0;
        let next = text.chars().skip(1).map(Some).chain([None]);
        text.chars().zip(next).map(|(ch, next)| {
            pen += self.advance(ch, next, style);
            (ch, pen)
        }).collect()
    }

    /// Text from x, its baseline at y.
    pub fn draw(&mut self, c: &mut Canvas, text: &str, x: f32, y: i32, style: Style, color: Color) {
        // set closer, the first letter too stands nearer to where the text starts
        let aside = style.size as f32 * 0.013 * optical(style.size);
        let light = (color >> 8) & 0xff > 127;
        let mut pen = x - aside;
        for (ch, end) in self.pens(text, style) {
            let fine = (pen * FINE as f32).round() as i32;
            self.glyph(ch, style.size, fine.rem_euclid(FINE as i32) as u8, light).draw(c, fine.div_euclid(FINE as i32), y, color);
            pen = x - aside + end;
        }
    }

    pub fn centred(&mut self, c: &mut Canvas, text: &str, middle: f32, y: i32, style: Style, color: Color) {
        let x = middle - self.width(text, style) / 2.0;
        self.draw(c, text, x, y, style, color);
    }

    /// Text shortened with an ellipsis until it is no wider than `width`.
    pub fn fit(&mut self, text: &str, width: f32, style: Style) -> String {
        if self.width(text, style) <= width {
            return text.to_string();
        }
        let mut short: String = text.into();
        while short.pop().is_some() {
            let trial = format!("{short}…");
            if self.width(&trial, style) <= width {
                return trial;
            }
        }
        "…".into()
    }

    /// The coverage of a glyph that starts `phase` quarters into a pixel.
    fn glyph(&mut self, ch: char, size: u32, phase: u8, light: bool) -> Rc<Mask> {
        if let Some(mask) = self.glyphs.get(&(ch, size, phase, light)) {
            return mask.clone();
        }
        let mask = Rc::new(match sign(ch) {
            Some((path, _)) => Icon { path, scale: size as f32 / 100.0, stroke: 2.2, filled: true }.mask(phase as f32 / FINE as f32, 0.0),
            None => self.letter(ch, size, phase, light),
        });
        self.glyphs.insert((ch, size, phase, light), mask.clone());
        mask
    }

    fn letter(&mut self, ch: char, size: u32, phase: u8, light: bool) -> Mask {
        // room for what stands out of the glyph's own advance, above and below the baseline
        let (side, above, below) = (size as i32 / 6 + 1, size as i32 * 11 / 10, size as i32 / 3);
        let large = (size as usize * FINE) as f32;
        let units = |units: f32| (units * large / EM).round() as i32;
        let width = (units(self.units(ch)) as usize / FINE + 2 * side as usize + 3).min(WIDEST - 1);
        let height = (above + below) as usize;
        let (white, baseline) = (rgb(255, 255, 255), above * FINE as i32);
        let aside = match ch {
            '1' => 129.0,
            '.' | ',' => -16.0,
            _ if tabular(ch) => (FIGURE - self.units(ch)) / 2.0,
            _ => 0.0,
        };
        let x = side * FINE as i32 + phase as i32 + units(aside);
        let face = self.fonts.regular(large);
        let pitch = units((self.units(ch) - EM * ELLIPSIS * optical(size)) / 3.0);
        let fine = &mut self.fine;
        fine.fill(fine.bounds(), 0);
        match ch {
            '…' => (0..3).for_each(|dot| { face.draw(fine, ".", x + pitch * dot, baseline, white); }),
            // the tabular 1 stands on a foot
            '1' => fine.fill(Rect::new(x + units(96.0), baseline - units(160.0), x + units(1017.0), baseline), white),
            _ => {}
        }
        if ch != '…' {
            face.draw(fine, ch.encode_utf8(&mut [0; 4]), x, baseline, white);
        }
        // a little heavier than the font, light ink more so, as text is on a Mac
        let heavy = |x: usize, y: usize| {
            let row = |y: usize| fine.px[y * fine.w + x..][..2 + light as usize].iter().map(|p| p & 0xff).max().unwrap_or(0);
            row(y).max(row(y + 1))
        };
        let mut cover = Vec::with_capacity(width * height);
        for y in (0..height).map(|y| y * FINE) {
            for x in (0..width).map(|x| x * FINE) {
                let sum: u32 = (0..FINE * FINE).map(|i| heavy(x + i % FINE, y + i / FINE)).sum();
                cover.push((sum / (FINE * FINE) as u32) as u8);
            }
        }
        Mask { x: -side, y: -above, width, cover }
    }
}
