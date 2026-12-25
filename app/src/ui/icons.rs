//! The page's SVG icons, drawn once each into coverage masks.
use violet::{Canvas, Color};

pub const FOLDER: &str = "M3 9V6Q3 4 5 4H12L15 8H25Q27 8 27 10V23Q27 25 25 25H5Q3 25 3 23V9M3 12H27";
pub const LOOP: &str = "M22 9H10a7 7 0 0 0-7 7M18 4l5 5-5 5M8 22h12a7 7 0 0 0 7-7M12 17l-5 5 5 5";
pub const STOP: &str = "M8 8H22V22H8Z";
pub const CROSS: &str = "M7 7L23 23M7 23L23 7";
pub const PLAY: &str = "M9 5L25 15L9 25Z";
pub const RECORD: &str = "M15 6A9 9 0 1 0 15 24A9 9 0 1 0 15 6Z";
pub const KEY: &str = "M16 18a6 6 0 1 1-12 0 6 6 0 0 1 12 0M14 14L24 4M22 6L26 10M19 9L22 12";
pub const SOUND: &str = "M3 15h4C11 15 8 5 13 5S15 25 20 25 21 15 25 15h2";
pub const MODE: &str = "M4 21h5M12 15h5M20 9h5M4 17h5M12 11h5M20 5h5";
pub const TICK: &str = "M5 15L12 22L25 8";
pub const TICK_SMALL: &str = "M6 15L12 21L24 8";
pub const PLUS: &str = "M15 6V24M6 15H24";
pub const BIN: &str = "M5 8H25M12 5H18M8 9L10 25H20L22 9M13 13L14 21M17 13V21";

/// Coverage of a small picture, 0 to 255, its first value at (x, y) from where it is drawn.
pub struct Mask {
    pub x: i32,
    pub y: i32,
    pub width: usize,
    pub cover: Vec<u8>,
}

impl Mask {
    pub fn draw(&self, c: &mut Canvas, x: i32, y: i32, color: Color) {
        for (row, cover) in self.cover.chunks(self.width.max(1)).enumerate() {
            c.blend_row(x + self.x, y + self.y + row as i32, cover, color);
        }
    }
}

/// An icon and how the page sets it.
#[derive(Clone, Copy, PartialEq)]
pub struct Icon {
    pub path: &'static str,
    /// Pixels per unit of the path.
    pub scale: f32,
    /// The stroke's width in units of the path.
    pub stroke: f32,
    pub filled: bool,
}

impl Icon {
    /// The mask of the icon with the path's origin at (x, y): the whole pixels of it are left
    /// to `Mask::draw`.
    pub fn mask(&self, x: f32, y: f32) -> Mask {
        let place = |p: (f32, f32)| (x + p.0 * self.scale, y + p.1 * self.scale);
        let lines: Vec<Vec<_>> = flatten(self.path).iter().map(|l| l.iter().map(|&p| place(p)).collect()).collect();
        stroke(&lines, self.stroke * self.scale / 2.0, self.filled)
    }
}

/// Lines with round caps and joins, `half` a width to each side, and what they enclose if `filled`.
fn stroke(lines: &[Vec<(f32, f32)>], half: f32, filled: bool) -> Mask {
    let points = || lines.iter().flatten();
    let low = |v: fn(&(f32, f32)) -> f32| (points().map(v).fold(f32::MAX, f32::min) - half - 0.5).floor() as i32;
    let high = |v: fn(&(f32, f32)) -> f32| (points().map(v).fold(f32::MIN, f32::max) + half + 0.5).ceil() as i32;
    let (x0, y0, x1, y1) = (low(|p| p.0), low(|p| p.1), high(|p| p.0), high(|p| p.1));
    let width = (x1 - x0) as usize;
    let mut cover = vec![0u8; width * (y1 - y0) as usize];
    for line in lines {
        for ends in line.windows(2) {
            let (a, b) = (ends[0], ends[1]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let length = (dx * dx + dy * dy).max(1e-9);
            // only the pixels round this piece, so a curve of many short ones stays cheap
            let span = |a: f32, b: f32, from: i32| ((a.min(b) - half - 1.0) as i32 - from, (a.max(b) + half + 2.0) as i32 - from);
            let ((left, right), (top, bottom)) = (span(a.0, b.0, x0), span(a.1, b.1, y0));
            for row in top.max(0)..bottom.min(y1 - y0) {
                for column in left.max(0)..right.min(x1 - x0) {
                    let (px, py) = ((x0 + column) as f32 + 0.5 - a.0, (y0 + row) as f32 + 0.5 - a.1);
                    let t = ((px * dx + py * dy) / length).clamp(0.0, 1.0);
                    let away = (px - t * dx).hypot(py - t * dy) - half;
                    let value = ((0.5 - away).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                    let old = &mut cover[row as usize * width + column as usize];
                    *old = value.max(*old);
                }
            }
        }
    }
    if filled {
        // the stroke covers the edge, so a pixel is inside or not
        for (row, covers) in cover.chunks_mut(width).enumerate() {
            let y = y0 as f32 + row as f32 + 0.5;
            for (column, value) in covers.iter_mut().enumerate() {
                let x = x0 as f32 + column as f32 + 0.5;
                let crossings = lines.iter().flat_map(|l| l.windows(2)).filter(|e| {
                    let (a, b) = (e[0], e[1]);
                    (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0
                });
                if crossings.count() % 2 == 1 {
                    *value = 255;
                }
            }
        }
    }
    Mask { x: x0, y: y0, width, cover }
}

/// An SVG path as lines of points. It knows the commands the page's icons use.
fn flatten(path: &str) -> Vec<Vec<(f32, f32)>> {
    let mut lines: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut scan = Scan { rest: path };
    let (mut at, mut start, mut turn) = ((0.0, 0.0), (0.0, 0.0), (0.0, 0.0));
    let mut command = 'M';
    while let Some(next) = scan.command(command) {
        command = next;
        let by = if command.is_ascii_lowercase() { at } else { (0.0, 0.0) };
        let mut to = at;
        let mut curve = None;
        match command.to_ascii_uppercase() {
            'M' => {
                at = scan.point(by);
                start = at;
                turn = at;
                lines.push(vec![at]);
                command = if by == (0.0, 0.0) { 'L' } else { 'l' };
                continue;
            }
            'Z' => to = start,
            'L' => to = scan.point(by),
            'H' => to.0 = scan.number() + by.0,
            'V' => to.1 = scan.number() + by.1,
            'Q' => {
                let bend = scan.point(by);
                to = scan.point(by);
                let toward = |p: (f32, f32)| (p.0 + (bend.0 - p.0) * 2.0 / 3.0, p.1 + (bend.1 - p.1) * 2.0 / 3.0);
                curve = Some((toward(at), toward(to)));
            }
            'C' | 'S' => {
                // S goes on from the last curve's direction
                let first = if command.eq_ignore_ascii_case(&'C') { scan.point(by) } else { (2.0 * at.0 - turn.0, 2.0 * at.1 - turn.1) };
                let second = scan.point(by);
                to = scan.point(by);
                curve = Some((first, second));
            }
            'A' => {
                let radius = scan.number();
                scan.number();
                scan.number();
                let (large, sweep) = (scan.number() != 0.0, scan.number() != 0.0);
                to = scan.point(by);
                arc(lines.last_mut().unwrap(), at, to, radius, large, sweep);
            }
            other => unreachable!("path command {other}"),
        }
        let line = lines.last_mut().unwrap();
        turn = to;
        if let Some((first, second)) = curve {
            turn = second;
            for step in 1..16 {
                let t = step as f32 / 16.0;
                let u = 1.0 - t;
                let mixed = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
                line.push((mixed(at.0, first.0, second.0, to.0), mixed(at.1, first.1, second.1, to.1)));
            }
        }
        line.push(to);
        at = to;
    }
    lines
}

/// Points on a circle's arc from `a` to `b`, without its ends.
fn arc(line: &mut Vec<(f32, f32)>, a: (f32, f32), b: (f32, f32), radius: f32, large: bool, sweep: bool) {
    let (half_x, half_y) = ((b.0 - a.0) / 2.0, (b.1 - a.1) / 2.0);
    let half = half_x.hypot(half_y);
    let radius = radius.max(half);
    let off = (radius * radius - half * half).max(0.0).sqrt() / half * if large == sweep { -1.0 } else { 1.0 };
    let (cx, cy) = (a.0 + half_x - half_y * off, a.1 + half_y + half_x * off);
    let from = (a.1 - cy).atan2(a.0 - cx);
    let mut angle = (b.1 - cy).atan2(b.0 - cx) - from;
    let whole = std::f32::consts::TAU;
    if sweep && angle < 0.0 {
        angle += whole;
    } else if !sweep && angle > 0.0 {
        angle -= whole;
    }
    let steps = (angle.abs() / 0.2).ceil();
    for step in 1..steps as i32 {
        let (sin, cos) = (from + angle * step as f32 / steps).sin_cos();
        line.push((cx + radius * cos, cy + radius * sin));
    }
}

struct Scan<'a> {
    rest: &'a str,
}

impl Scan<'_> {
    /// The next command, or `last` again where only its numbers follow.
    fn command(&mut self, last: char) -> Option<char> {
        self.rest = self.rest.trim_start();
        let first = self.rest.chars().next()?;
        if first.is_ascii_alphabetic() {
            self.rest = &self.rest[1..];
            return Some(first);
        }
        Some(last)
    }

    fn number(&mut self) -> f32 {
        self.rest = self.rest.trim_start();
        let end = self.rest.char_indices().skip(1).find(|(_, c)| !c.is_ascii_digit() && *c != '.').map_or(self.rest.len(), |(i, _)| i);
        let (number, rest) = self.rest.split_at(end);
        self.rest = rest;
        number.parse().expect("a number in a path")
    }

    fn point(&mut self, by: (f32, f32)) -> (f32, f32) {
        (self.number() + by.0, self.number() + by.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_read_as_svg_reads_it() {
        assert_eq!(flatten("M8 8H22V22H8Z"), [vec![(8.0, 8.0), (22.0, 8.0), (22.0, 22.0), (8.0, 22.0), (8.0, 8.0)]]);
        // numbers with no space between them, relative commands, and commands left out
        assert_eq!(flatten("M18 4l5 5-5 5"), [vec![(18.0, 4.0), (23.0, 9.0), (18.0, 14.0)]]);
        assert_eq!(flatten("M7 7 23 23M1 2h3").len(), 2);
    }

    #[test]
    fn an_arc_keeps_to_its_circle_on_the_side_its_flags_say() {
        // the loop's left end: a quarter from (10, 9) down to (3, 16), about (10, 16)
        let line = &flatten("M10 9a7 7 0 0 0-7 7")[0];
        assert!(line.iter().all(|p| ((p.0 - 10.0).hypot(p.1 - 16.0) - 7.0).abs() < 1e-3));
        // the record dot goes all the way round
        let dot = &flatten(RECORD)[0];
        assert!(dot.iter().any(|p| p.0 < 6.01) && dot.iter().any(|p| p.0 > 23.99));
    }

    #[test]
    fn every_icon_has_ink_and_a_filled_one_has_more() {
        for path in [FOLDER, LOOP, STOP, CROSS, PLAY, RECORD, KEY, SOUND, MODE, TICK, TICK_SMALL, PLUS, BIN] {
            let ink = |filled| Icon { path, scale: 1.8, stroke: 1.75, filled }.mask(0.0, 0.0).cover.iter().map(|&v| v as u32).sum::<u32>();
            assert!(ink(false) > 5_000);
            assert!(ink(true) >= ink(false));
        }
    }
}
