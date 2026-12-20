//! VioletOS display, input and local storage.
#![allow(dead_code)]
use std::time::{Duration, Instant};
pub use violet::{mix, rgb, Canvas, Color, Fonts, Rect};
pub const WHITE: u32 = 0xfffaf9f4;
pub const INK: u32 = 0xff202123;
pub const GRAY: u32 = 0xff727476;
pub const PAPER: u32 = 0xffe8e8e5;
pub const DOWN: u16 = 1;
pub const MOVE: u16 = 2;
pub const UP: u16 = 3;
pub const TEXT: u16 = 8;
pub fn rect(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, col: u32) {
    if w > 0 && h > 0 {
        c.fill(Rect::new(x, y, x + w, y + h), col)
    }
}
pub fn rr(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, r: i32, col: u32) {
    if w > 0 && h > 0 {
        c.round_rect(Rect::new(x, y, x + w, y + h), r as f32, col)
    }
}
pub fn dot(c: &mut Canvas, x: i32, y: i32, r: i32, col: u32) {
    c.circle(x as f32, y as f32, r as f32, col)
}
pub fn line(c: &mut Canvas, x: i32, y: i32, u: i32, v: i32, w: i32, col: u32) {
    c.line(x as f32, y as f32, u as f32, v as f32, w as f32, col)
}
pub fn label(c: &mut Canvas, f: &Fonts, s: &str, x: i32, y: i32, size: i32, color: u32) {
    f.regular(size as f32).draw(c, s, x, y, color);
}
pub fn center(c: &mut Canvas, f: &Fonts, s: &str, x: i32, y: i32, size: i32, color: u32) {
    f.bold(size as f32).centered(c, s, 0, x * 2, y, color)
}
pub fn key(c: &mut Canvas, f: &Fonts, s: &str, x: i32, y: i32, w: i32, h: i32, col: u32, ink: u32) {
    rr(c, x, y, w, h, 16, col);
    let size = (h / 2)
        .min(32)
        .min((w - 8) * 16 / (s.chars().count() as i32 * 10).max(1))
        .max(15);
    center(c, f, s, x + w / 2, y + h / 2 + size / 3, size, ink);
}
pub fn hit(x: i32, y: i32, l: i32, t: i32, w: i32, h: i32) -> bool {
    x >= l && x < l + w && y >= t && y < t + h
}
pub fn short(s: &str, n: usize) -> String {
    let mut a = s.chars().take(n).collect::<String>();
    if a.len() < s.len() {
        a.push('…')
    }
    a
}
fn file(suffix: &str) -> String {
    let id = env!("CARGO_PKG_NAME");
    #[cfg(test)]
    return format!(
        "{}/{}-{}{suffix}",
        std::env::temp_dir().display(),
        id,
        std::process::id()
    );
    #[cfg(not(test))]
    format!("/data/{id}{suffix}")
}
pub fn load(suffix: &str) -> Vec<u8> {
    std::fs::read(file(suffix)).unwrap_or_default()
}
pub fn save(suffix: &str, data: &[u8]) -> bool {
    data.len() <= 4096 && std::fs::write(file(suffix), data).is_ok()
}
pub fn best() -> u32 {
    String::from_utf8_lossy(&load("")).parse().unwrap_or(0)
}
pub fn record(n: u32) {
    save("", n.to_string().as_bytes());
}
pub trait App {
    fn input(&mut self, k: u16, x: i32, y: i32);
    fn tick(&mut self, _dt: f32) -> bool {
        false
    }
    fn interval(&self) -> u64 {
        1000
    }
    fn blur(&mut self) {}
    fn draw(&self, c: &mut Canvas, f: &Fonts);
}
pub fn run(mut app: impl App) -> std::io::Result<()> {
    let mut screen = violet::Screen::open()?;
    let mut c = screen.canvas();
    let f = Fonts::faceplate();
    let events = violet::events()?;
    let mut active = true;
    let mut dirty = true;
    let mut last = Instant::now();
    loop {
        let delay = if !active {
            Duration::from_secs(10)
        } else if dirty {
            Duration::ZERO
        } else {
            Duration::from_millis(app.interval()).saturating_sub(last.elapsed())
        };
        let first = match events.recv_timeout(delay) {
            Ok(e) => Some(e),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Err(_) => None,
        };
        for e in first.into_iter().chain(events.try_iter().take(80)) {
            if e.kind == 7 {
                match e.value {
                    1 => {
                        active = true;
                        last = Instant::now();
                        dirty = true
                    }
                    2 => {
                        active = false;
                        app.blur()
                    }
                    3 => {
                        app.blur();
                        return Ok(());
                    }
                    _ => {}
                }
            } else if active {
                if (1..=3).contains(&e.kind) {
                    app.input(e.kind, e.x, e.y);
                    dirty = true
                } else if e.kind == TEXT {
                    app.input(TEXT, e.value, 0);
                    dirty = true
                } else if e.kind == 4 && (e.code == 0x128 || e.code == 0x12a) {
                    app.input(TEXT, if e.code == 0x128 { 10 } else { 8 }, 0);
                    dirty = true
                }
            }
        }
        if !active {
            continue;
        }
        if last.elapsed() >= Duration::from_millis(app.interval()) {
            dirty |= app.tick(last.elapsed().as_secs_f32().min(0.08));
            last = Instant::now()
        }
        if dirty {
            app.draw(&mut c, &f);
            rr(&mut c, 312, 1584, 96, 5, 2, 0xffb3b3b3);
            screen.show_all(&c);
            dirty = false
        }
    }
    app.blur();
    Ok(())
}
#[cfg(test)]
pub fn preview(app: &impl App, name: &str) {
    let mut c = Canvas::new(720, 1600);
    app.draw(&mut c, &Fonts::faceplate());
    assert!(c.px.iter().filter(|&&p| p != c.px[200 * 720]).count() > 2500);
    if let Ok(dir) = std::env::var("PREVIEWS") {
        let data: Vec<u8> = c.px.iter().flat_map(|&p| p.to_le_bytes()).collect();
        std::fs::write(
            format!("{dir}/{}-{name}.bgra", env!("CARGO_PKG_NAME")),
            data,
        )
        .unwrap();
    }
}
