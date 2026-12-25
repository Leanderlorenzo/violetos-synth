//! What the parts of the screen are drawn with: rounded tiles, pressed buttons, icons and text.
use violet::canvas::mix_w;
use violet::{rgb, Canvas, Color, Rect};

use super::icons::{Icon, Mask};
use super::layout::{BLACK, SCREEN, WHITE};
use super::motion::Dress;
use super::text::{Style, Type};

/// Coverage of a pixel whose centre is `away` outside an edge.
pub fn inside(away: f32) -> f32 {
    (0.5 - away).clamp(0.0, 1.0)
}

/// Coverage `deep` deviations inside an edge that a Gaussian blurs.
pub fn soft(deep: f32) -> f32 {
    1.0 / (1.0 + (-1.702 * deep).exp())
}

/// A rounded rectangle over one drawn at the same place before: its corners are cleared to
/// `behind` first, so that their soft edges do not add up.
pub fn tile(c: &mut Canvas, r: Rect, radius: i32, color: Color, behind: Color) {
    for (x, y) in [(r.x0, r.y0), (r.x1 - radius, r.y0), (r.x0, r.y1 - radius), (r.x1 - radius, r.y1 - radius)] {
        c.fill(Rect::new(x, y, x + radius, y + radius), behind);
    }
    c.round_rect(r, radius as f32, color);
}

/// A line of `width` along the inside of a tile's edge.
pub fn outline(c: &mut Canvas, r: Rect, radius: i32, width: i32, color: Color) {
    c.fill(Rect::new(r.x0 + radius, r.y0, r.x1 - radius, r.y0 + width), color);
    c.fill(Rect::new(r.x0 + radius, r.y1 - width, r.x1 - radius, r.y1), color);
    c.fill(Rect::new(r.x0, r.y0 + radius, r.x0 + width, r.y1 - radius), color);
    c.fill(Rect::new(r.x1 - width, r.y0 + radius, r.x1, r.y1 - radius), color);
    let clip = c.clip();
    for (x, y, right, low) in [(r.x0, r.y0, 1, 1), (r.x1 - radius, r.y0, 0, 1), (r.x0, r.y1 - radius, 1, 0), (r.x1 - radius, r.y1 - radius, 0, 0)] {
        c.set_clip(Rect::new(x, y, x + radius, y + radius).intersect(clip));
        c.ring((x + radius * right) as f32, (y + radius * low) as f32, radius as f32 - width as f32 / 2.0, width as f32, color);
    }
    c.set_clip(clip);
}

/// The page's `inset 0 2px 4px` of a button under a finger.
pub fn inner_shadow(c: &mut Canvas, r: Rect, radius: i32) {
    let clip = r.intersect(c.clip());
    let edge = |x: i32, y: i32, down: f32| {
        let half = |a: i32, b: i32, at: f32| ((at - (a + b) as f32 / 2.0).abs() - (b - a) as f32 / 2.0) + radius as f32;
        let (x, y) = (half(r.x0, r.x1, x as f32 + 0.5), half(r.y0, r.y1, y as f32 + 0.5 - down));
        x.max(y).min(0.0) + x.max(0.0).hypot(y.max(0.0)) - radius as f32
    };
    let shade = |x: i32, y: i32| 0.133 * soft(edge(x, y, 4.0) / 4.0) * inside(edge(x, y, 0.0));
    for y in clip.y0..clip.y1 {
        for x in (clip.x0..r.x0 + radius).chain(r.x1 - radius..clip.x1) {
            c.blend(x, y, BLACK, shade(x, y));
        }
        // between the corners a row is all alike
        c.blend_span_weight(y, r.x0 + radius, r.x1 - radius, BLACK, (shade((r.x0 + r.x1) / 2, y) * 256.0) as u32);
    }
}

/// What stands behind a sheet: the instrument of `stage`, darkened.
pub fn backdrop(c: &mut Canvas, stage: &Canvas, r: Rect) {
    let r = r.intersect(SCREEN);
    for y in r.y0..r.y1 {
        let row = (y * SCREEN.x1 + r.x0) as usize..(y * SCREEN.x1 + r.x1.max(r.x0)) as usize;
        for (to, &from) in c.px[row.clone()].iter_mut().zip(&stage.px[row]) {
            *to = mix_w(from, BLACK, 0x55);
        }
    }
}

/// The bar at the foot from which a swipe goes home.
pub fn home_bar(c: &mut Canvas) {
    tile(c, Rect::new(312, 1570, 410, 1576), 3, rgb(0xaa, 0xaa, 0xaa), WHITE);
}

pub struct Brush {
    pub text: Type,
    icons: Vec<(Icon, [i32; 2], Mask)>,
}

impl Brush {
    pub fn new() -> Brush {
        Brush { text: Type::new(), icons: Vec::new() }
    }

    /// A button's tile, shadowed while pressed.
    pub fn button(&self, c: &mut Canvas, r: Rect, radius: i32, ground: Color, pressed: bool) {
        tile(c, r, radius, ground, WHITE);
        if pressed {
            inner_shadow(c, r, radius);
        }
    }

    /// An icon with its box's corner at (x, y).
    pub fn icon(&mut self, c: &mut Canvas, icon: Icon, x: f32, y: f32, color: Color) {
        let part = [x, y].map(|v| (v.fract() * 8.0).round() as i32);
        let known = self.icons.iter().position(|(i, p, _)| *i == icon && *p == part).unwrap_or_else(|| {
            self.icons.push((icon, part, icon.mask(part[0] as f32 / 8.0, part[1] as f32 / 8.0)));
            self.icons.len() - 1
        });
        self.icons[known].2.draw(c, x as i32, y as i32, color);
    }

    /// A button of one word, its baseline `down` from its top.
    pub fn labelled(&mut self, c: &mut Canvas, r: Rect, radius: i32, label: (&str, Style, i32), dress: Dress, pressed: bool) {
        self.button(c, r, radius, dress.ground, pressed);
        let (text, style, down) = label;
        self.text.centred(c, text, (r.x0 + r.x1) as f32 / 2.0, r.y0 + down, style, dress.ink);
    }
}
