//! The dials: a face with its ring of ticks, drawn once, and a pointer that turns over it.
use violet::{mix, rgb, Canvas, Color, Rect};

use super::layout::{BLACK, GLASS, WHITE};
use super::paint::{inside, soft};

/// The ring's radius; the face's is 68.
const RING: i32 = 80;
const FACE: f32 = 68.0;
/// The pointer: half its width, half its length, and how far its middle stands from the centre.
const POINTER: (f32, f32, f32) = (3.0, 14.0, 42.0);
/// Angles between two ticks and of the first one, in degrees from the top.
const TICK: f32 = 13.8;
const FIRST: f32 = -139.0;

pub struct Face {
    pixels: Vec<Color>,
}

impl Face {
    pub fn new() -> Face {
        let pixel = |i: i32| {
            let (x, y) = ((i % (2 * RING) - RING) as f32 + 0.5, (i / (2 * RING) - RING) as f32 + 0.5);
            let away = x.hypot(y);
            // the shadows, only outside the face: a hard one all round, a soft one below
            let mut around = mix(WHITE, BLACK, 0.067 * inside(away - FACE - 2.0));
            around = mix(around, BLACK, 0.133 * soft((FACE - x.hypot(y - 4.0)) / 2.0));
            if away > FACE {
                around = mix(around, rgb(0x11, 0x11, 0x11), 0.533 * tick(x, y, away));
            }
            // the face, lit from above, with a bright upper rim
            let down = 0.5 + (x * 0.1736 + y * 0.9848) / (2.0 * FACE * 1.1584);
            let face = mix(rgb(0xf7, 0xf7, 0xf7), rgb(0xe8, 0xe8, 0xe8), down);
            let face = mix(face, WHITE, 0.6 * (1.0 - inside(x.hypot(y - 4.0) - FACE)));
            mix(around, face, inside(away - FACE))
        };
        Face { pixels: (0..4 * RING * RING).map(pixel).collect() }
    }

    /// The whole dial round (x, y), its pointer at an angle from the top.
    pub fn draw(&self, c: &mut Canvas, (x, y): (i32, i32), degrees: f32) {
        self.restore(c, (x, y), Rect::new(x - RING, y - RING, x + RING, y + RING));
        pointer(c, (x, y), degrees);
    }

    /// Only the pointer, from the angle it was drawn at.
    pub fn turn(&self, c: &mut Canvas, at: (i32, i32), from: f32, to: f32) -> Rect {
        let area = reach(at, from).union(reach(at, to));
        self.restore(c, at, area);
        pointer(c, at, to);
        area
    }

    fn restore(&self, c: &mut Canvas, (x, y): (i32, i32), area: Rect) {
        let area = area.intersect(c.clip());
        for row in area.y0..area.y1 {
            let from = ((row - y + RING) * 2 * RING + area.x0 - x + RING) as usize;
            let to = row as usize * c.w + area.x0 as usize;
            let width = area.width().max(0) as usize;
            c.px[to..to + width].copy_from_slice(&self.pixels[from..from + width]);
        }
    }
}

/// How much of the pixel a tick covers.
fn tick(x: f32, y: f32, away: f32) -> f32 {
    let degrees = x.atan2(-y).to_degrees();
    if degrees.abs() > 140.0 {
        return 0.0;
    }
    let middle = (degrees - FIRST).rem_euclid(TICK) - 1.05;
    let across = inside((middle.abs() - 1.05).to_radians() * away);
    across * ((away - 74.4) / 0.8).clamp(0.0, 1.0) * inside(away - RING as f32)
}

/// The rectangle that holds the pointer.
fn reach((x, y): (i32, i32), degrees: f32) -> Rect {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (across, along, out) = POINTER;
    let (cx, cy) = (x as f32 + out * sin, y as f32 - out * cos);
    let (w, h) = (across * cos.abs() + along * sin.abs() + 1.0, across * sin.abs() + along * cos.abs() + 1.0);
    Rect::new((cx - w).floor() as i32, (cy - h).floor() as i32, (cx + w).ceil() as i32, (cy + h).ceil() as i32)
}

fn pointer(c: &mut Canvas, at: (i32, i32), degrees: f32) {
    const ONE: i32 = 1 << 14;
    let (sin, cos) = degrees.to_radians().sin_cos();
    // half pixels times these are parts of a pixel
    let (sin, cos) = ((sin * (ONE / 2) as f32) as i32, (cos * (ONE / 2) as f32) as i32);
    let part = |v: f32| (v * ONE as f32) as i32;
    let (across, along, out) = POINTER;
    let area = reach(at, degrees);
    for y in area.y0..area.y1 {
        for x in area.x0..area.x1 {
            let (dx, dy) = (2 * (x - at.0) + 1, 2 * (y - at.1) + 1);
            let aside = part(across + 0.5) - (dx * cos + dy * sin).abs();
            let ahead = part(along + 0.5) - (dy * cos - dx * sin + part(out)).abs();
            let cover = (aside.clamp(0, ONE) >> 7) * (ahead.clamp(0, ONE) >> 7);
            c.blend8(x, y, GLASS, ((cover * 255) >> 14) as u8);
        }
    }
}
