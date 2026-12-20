mod link;
mod media;
#[cfg(test)]
mod tests;
mod title;
use link::Link;
use std::{
    io,
    net::Ipv4Addr,
    thread,
    time::{Duration, Instant},
};
use title::TITLE;
use violet::{
    keyboard::{self, Key, Keyboard},
    Canvas, Fonts, Rect,
};
const ID: &str = env!("CARGO_PKG_NAME");
fn allow(cap: &str) -> bool {
    if cfg!(test) {
        return true;
    }
    for _ in 0..240 {
        match violet::sys(&format!("consent {cap}")).trim() {
            "allow" => return true,
            "pending" => thread::sleep(Duration::from_millis(250)),
            _ => return false,
        }
    }
    false
}
const BG: u32 = 0xfff9f8f5;
const INK: u32 = 0xff18181a;
const SOFT: u32 = 0xffe8e8e7;
const MUTED: u32 = 0xff626166;
fn text(c: &mut Canvas, f: &Fonts, s: &str, x: i32, y: i32, size: f32, ink: u32) {
    f.regular(size).centered(c, s, 0, x * 2, y, ink)
}
fn button(c: &mut Canvas, f: &Fonts, s: &str, x: i32, y: i32, w: i32, h: i32, solid: bool) {
    c.round_rect(
        Rect::new(x, y, x + w, y + h),
        29.,
        if solid { INK } else { SOFT },
    );
    text(
        c,
        f,
        s,
        x + w / 2,
        y + h / 2 + 13,
        if w < 300 { 40. } else { 35. },
        if solid { BG } else { INK },
    );
}
const KEYS: [&str; 12] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", ".", "0", "⌫"];
fn setup(c: &mut Canvas, f: &Fonts, addr: &str, note: &str, pair: &str, waiting: bool) {
    c.fill(Rect::new(0, 0, 720, 1600), BG);
    // Paired screens
    for (x, y, w, h) in [(282, 132, 128, 84), (367, 154, 62, 105)] {
        c.round_rect(Rect::new(x - 5, y - 5, x + w + 5, y + h + 5), 18., BG);
        c.round_rect(Rect::new(x, y, x + w, y + h), 14., INK);
        c.round_rect(Rect::new(x + 6, y + 6, x + w - 6, y + h - 6), 10., BG);
    }
    c.line(391., 245., 405., 245., 3., INK);
    f.bold(56.).centered(c, TITLE, 0, 720, 347, INK);
    if !pair.is_empty() {
        text(c, f, "Check the code on your Mac", 360, 499, 38., INK);
        f.bold(95.).centered(c, pair, 0, 720, 682, INK);
        text(
            c,
            f,
            "If the numbers match, tap Pair.",
            360,
            820,
            32.,
            MUTED,
        );
        text(c, f, "Enter the same code in the Mac", 360, 875, 32., MUTED);
        text(c, f, "window and press Return.", 360, 917, 32., MUTED);
        button(c, f, "Pair", 59, 1140, 602, 116, true);
        button(c, f, "Cancel", 59, 1274, 602, 105, false);
    } else {
        text(
            c,
            f,
            if waiting {
                "Violet Apps on Mac"
            } else {
                "Open Violet Apps on your Mac."
            },
            360,
            441,
            32.,
            MUTED,
        );
        text(
            c,
            f,
            if note.is_empty() {
                "Enter the address shown there."
            } else {
                note
            },
            360,
            493,
            30.,
            MUTED,
        );
        f.bold(51.).centered(
            c,
            if addr.is_empty() {
                "Wi-Fi address"
            } else {
                addr
            },
            0,
            720,
            617,
            if addr.is_empty() { MUTED } else { INK },
        );
        if !waiting {
            for (i, s) in KEYS.iter().enumerate() {
                let x = 59 + (i as i32 % 3) * 205;
                let y = 697 + (i as i32 / 3) * 136;
                button(c, f, if i == 11 { "Del" } else { s }, x, y, 192, 122, false)
            }
            button(c, f, "Connect", 59, 1263, 602, 120, true);
        } else {
            button(c, f, "Cancel", 59, 1263, 602, 120, false);
        }
    }
}
fn address(s: &str) -> Option<Ipv4Addr> {
    let ip = s.parse::<Ipv4Addr>().ok()?;
    (ip.is_private() || ip.is_loopback()).then_some(ip)
}
fn main() -> io::Result<()> {
    let mut screen = violet::Screen::open()?;
    let mut c = screen.canvas();
    let f = Fonts::faceplate();
    let events = violet::events()?;
    let mt = violet::enable_multitouch();
    let state = format!("/data/{ID}.v");
    let saved = std::fs::read_to_string(&state).unwrap_or_default();
    let mut saved = saved.lines();
    let mut addr = saved
        .next()
        .filter(|s| address(s).is_some())
        .unwrap_or("")
        .to_string();
    let mut credentials = saved.next().unwrap_or("").to_string();
    let mut link: Option<Link> = None;
    let mut note = String::new();
    let mut code = String::new();
    let mut live = false;
    let mut dirty = true;
    let mut focused = true;
    let mut feed = None::<media::Feed>;
    let mut audio = None;
    let mut ask = false;
    let mut keyboard = Keyboard::with_action("Done");
    let mut typing = false;
    let mut typed = String::new();
    let mut pressed = [false; 16];
    let mut seen_mt = false;
    loop {
        let mut close = false;
        let mut present = false;
        if let Some(conn) = link.as_ref() {
            for (k, data) in conn.rx.try_iter().take(8) {
                match k {
                    b'P' => {
                        code = String::from_utf8_lossy(&data).into();
                        dirty = true
                    }
                    b'K' => {
                        credentials = String::from_utf8_lossy(&data).into();
                        let _ = std::fs::write(&state, format!("{addr}\n{credentials}"));
                        code.clear();
                        note = "Opening on Mac…".into();
                        dirty = true
                    }
                    b'E' => {
                        note = String::from_utf8_lossy(&data).into();
                        close = true;
                        break;
                    }
                    b'L' => {
                        note = "Opening on Mac…".into();
                        dirty = true
                    }
                    b'F' => {
                        if !ask && media::frame(&mut c, &data).is_ok() {
                            live = true;
                            present = true
                        }
                        conn.send(b'A', vec![])
                    }
                    b'S' if live
                        && matches!(ID, "mad-max" | "mulholland-d" | "synth" | "scanner") =>
                    {
                        let _ = audio.get_or_insert_with(media::audio).try_send(data);
                    }
                    b'X' if live => {
                        violet::home();
                        return Ok(());
                    }
                    b'B' if ID == "synth" => {
                        typing = true;
                        typed.clear();
                        present = true
                    }
                    b'b' => typing = false,
                    b'C' if ID == "scanner" && live => {
                        ask = true;
                        present = true;
                    }
                    b'D' => {
                        feed = None;
                        ask = false;
                    }
                    b'c' => {
                        if let Some(x) = &feed {
                            x.ack()
                        }
                    }
                    _ => {}
                }
            }
        }
        if present && focused {
            if typing {
                keyboard.draw(&mut c, &f)
            }
            if ask {
                c.round_rect(Rect::new(26, 515, 694, 1100), 38., BG);
                text(&mut c, &f, "Use this camera?", 360, 619, 44., INK);
                text(
                    &mut c,
                    &f,
                    "Scanner will send the live image",
                    360,
                    708,
                    31.,
                    MUTED,
                );
                text(
                    &mut c,
                    &f,
                    "to your paired Mac until you stop.",
                    360,
                    752,
                    31.,
                    MUTED,
                );
                button(&mut c, &f, "Allow", 61, 810, 598, 105, true);
                button(&mut c, &f, "Cancel", 61, 933, 598, 105, false);
            }
            screen.show_all(&c);
        }
        if dirty && focused && !live && !close {
            setup(&mut c, &f, &addr, &note, &code, link.is_some());
            screen.show_all(&c);
            dirty = false
        }
        let e = events.recv_timeout(Duration::from_millis(if link.is_some() { 4 } else { 300 }));
        if matches!(e, Err(std::sync::mpsc::RecvTimeoutError::Disconnected)) {
            return Ok(());
        }
        for e in e.into_iter().chain(events.try_iter().take(64)) {
            if e.kind == 7 {
                match e.value {
                    1 => {
                        focused = true;
                        dirty = true
                    }
                    2 => {
                        focused = false;
                        if live {
                            close = true;
                            note = "Session paused".into()
                        }
                    }
                    3 => return Ok(()),
                    _ => {}
                }
                continue;
            }
            if !focused || close {
                continue;
            }
            let (k, x, y) = (e.kind, e.x, e.y);
            if live {
                let Some(conn) = link.as_ref() else { continue };
                if ask {
                    if k == 1 && (61..659).contains(&x) {
                        if (810..915).contains(&y) {
                            feed = Some(media::Feed::start(conn.tx.clone()));
                            ask = false
                        } else if (933..1038).contains(&y) {
                            conn.send(b'C', vec![]);
                            ask = false
                        }
                    }
                    continue;
                }
                if typing {
                    if (1..=3).contains(&k) && y >= keyboard::TOP {
                        for key in keyboard.touch(k, x, y, &typed) {
                            let before = typed.len();
                            keyboard.press(key, &mut typed, 120);
                            let word = match key {
                                Key::Back => "Backspace",
                                Key::Go => "Enter",
                                _ if typed.len() > before => &typed[before..],
                                _ => "",
                            };
                            if !word.is_empty() {
                                conn.send(b'K', word.as_bytes().to_vec())
                            }
                        }
                        keyboard.draw(&mut c, &f);
                        screen.show_all(&c);
                        continue;
                    }
                    if k == 8 {
                        if let Some(ch) = char::from_u32(e.value as u32) {
                            conn.send(b'K', ch.to_string().into_bytes())
                        }
                        continue;
                    }
                    if k == 4 {
                        if e.code == 0x128 {
                            conn.send(b'K', b"Enter".to_vec())
                        } else if e.code == 0x12a {
                            conn.send(b'K', b"Backspace".to_vec())
                        }
                        continue;
                    }
                }
                let (action, slot) = match k {
                    10..=12 if mt => {
                        seen_mt = true;
                        (k - 9, e.code as usize)
                    }
                    1..=3 if !seen_mt => (k, 0),
                    _ => continue,
                };
                if slot >= 16 || action == 1 && pressed[slot] || action != 1 && !pressed[slot] {
                    continue;
                }
                pressed[slot] = action != 3;
                let mut p = vec![action as u8, slot as u8];
                p.extend_from_slice(&(x.clamp(0, 719) as u16).to_be_bytes());
                p.extend_from_slice(&(y.clamp(0, 1599) as u16).to_be_bytes());
                if ID == "sketch" {
                    p.extend_from_slice(&e.t_us.to_be_bytes());
                }
                conn.send(b'T', p);
            } else if k == 1 && (59..661).contains(&x) {
                if let Some(l) = &link {
                    if !code.is_empty() && (1140..1256).contains(&y) {
                        l.send(b'Y', vec![]);
                        code.clear();
                        note = "Confirm the code on your Mac".into();
                        dirty = true
                    } else if (1263..1384).contains(&y) {
                        note.clear();
                        close = true
                    }
                    continue;
                }
                if (697..1241).contains(&y) {
                    let i = ((y - 697) / 136 * 3 + (x - 59) / 205) as usize;
                    if i == 11 {
                        addr.pop();
                    } else if addr.len() < 15 {
                        addr.push_str(KEYS[i])
                    }
                    note.clear();
                    dirty = true
                }
                if (1263..1383).contains(&y) {
                    if let Some(ip) = address(&addr) {
                        link = Some(Link::connect(ip, credentials.clone()));
                        note = "Connecting…".into()
                    } else {
                        note = "Use a local Wi-Fi address".into()
                    }
                    dirty = true
                }
            }
        }
        if close {
            link = None;
            feed = None;
            audio = None;
            code.clear();
            pressed.fill(false);
            seen_mt = false;
            dirty = true;
            live = false;
            typing = false;
            ask = false
        }
    }
}
