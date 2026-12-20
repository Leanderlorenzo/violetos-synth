mod audio;
mod ui;
use audio::Audio;
use ui::*;
const NAMES: [&str; 7] = ["C", "Dm", "Em", "F", "G", "Am", "Bdim"];
const ORANGE: u32 = 0xffef4821;
const GOLD: u32 = 0xffffc951;
#[derive(Default)]
struct Song {
    notes: Vec<(u16, u8, u8, u8)>,
    length: u16,
}
impl Song {
    fn bytes(&self) -> Vec<u8> {
        let mut b = self.length.to_le_bytes().to_vec();
        for &(t, i, s, h) in &self.notes {
            b.extend_from_slice(&t.to_le_bytes());
            b.extend_from_slice(&[i, s, h])
        }
        b
    }
    fn read(n: usize) -> Self {
        let b = load(&format!(".{n}"));
        if b.len() < 2 {
            return Self::default();
        }
        Self {
            length: u16::from_le_bytes([b[0], b[1]]),
            notes: b[2..]
                .chunks_exact(5)
                .filter(|a| a[2] < 7 && a[3] < 3 && a[4] < 4)
                .map(|a| (u16::from_le_bytes([a[0], a[1]]), a[2], a[3], a[4]))
                .collect(),
        }
    }
}
#[derive(Default)]
struct Synth {
    song: Song,
    time: f32,
    playing: bool,
    armed: bool,
    pad: usize,
    shape: u8,
    harmony: u8,
    down: bool,
    knob: Option<(usize, i32, f32)>,
    tone: [f32; 3],
    age: f32,
    mode: u8,
    saved: bool,
}
struct Instrument {
    a: Audio,
    s: Synth,
}
impl Instrument {
    fn new() -> Self {
        Self {
            a: Audio::new(),
            s: Synth {
                tone: [0.55, 0.38, 0.24],
                age: 3.,
                ..Default::default()
            },
        }
    }
    fn sound(&mut self, p: usize, h: u8, shape: u8) {
        let s = &mut self.s;
        s.pad = p;
        s.age = 0.;
        for n in 0..3 + h as usize {
            let i = p + n * 2;
            let semi = [0, 2, 4, 5, 7, 9, 11][i % 7] + 12 * (i / 7) as i32;
            let freq = 130.8128 * 2f32.powf(semi as f32 / 12.);
            let t = 0.35 + s.tone[1] * 1.2;
            let amp = 0.17 * (1. - 0.07 * n as f32);
            self.a.play(freq, t, amp, shape);
            self.a.play(
                freq * 2.0 + 0.8,
                s.tone[2] + 0.2,
                amp * 0.6 * s.tone[0],
                shape,
            );
            if s.tone[2] > 0.1 {
                self.a.play(freq * 1.006, t + 1.1, amp * s.tone[2] * 0.5, 0)
            }
        }
    }
    fn pad(&mut self, p: usize) {
        let s = &mut self.s;
        let h = s.harmony;
        let instrument = s.shape;
        if s.armed && s.song.notes.len() < 800 {
            s.song.notes.push((s.time as u16, p as u8, h, instrument));
            s.saved = false
        }
        self.sound(p, h, instrument)
    }
    fn toggle(&mut self) {
        let s = &mut self.s;
        if s.armed {
            if s.song.length == 0 {
                s.song.length = (s.time.ceil() as u16).max(40)
            }
            s.time = 0.;
            s.playing = true;
        }
        s.armed = !s.armed;
        if s.armed {
            s.playing = true
        }
    }
}
impl App for Instrument {
    fn input(&mut self, k: u16, x: i32, y: i32) {
        if k == UP {
            self.s.down = false;
            self.s.knob = None;
            return;
        }
        if k == MOVE {
            if let Some((i, start, v)) = self.s.knob {
                self.s.tone[i] = (v + (start - y) as f32 / 250.).clamp(0., 1.)
            }
            return;
        }
        if k != DOWN {
            return;
        }
        let s = &mut self.s;
        if s.mode != 0 {
            if (340..1230).contains(&y) {
                let n = ((y - 340) / 178) as usize;
                if s.mode == 2 {
                    s.saved = save(&format!(".{n}"), &s.song.bytes());
                } else {
                    let song = Song::read(n);
                    if song.notes.is_empty() {
                        return;
                    }
                    s.song = song;
                    s.time = 0.;
                    s.playing = true;
                    s.armed = false;
                    s.saved = true
                }
            }
            s.mode = 0;
            return;
        }
        if y < 205 {
            if x < 166 {
                *self = Self::new()
            } else if x > 548 {
                if !s.song.notes.is_empty() {
                    if s.armed {
                        self.toggle()
                    }
                    self.s.mode = 2
                }
            } else if x > 394 {
                s.mode = 1
            }
        } else if y < 477 && x < 310 {
            s.harmony = ((y - 205) / 91) as u8
        } else if (500..748).contains(&y) {
            let n = (x.clamp(0, 719) / 240) as usize;
            s.knob = Some((n, y, s.tone[n]))
        } else if (754..914).contains(&y) {
            match x / 180 {
                0 => self.toggle(),
                1 => {
                    if s.armed {
                        self.toggle()
                    } else {
                        s.playing = !s.playing && s.song.length > 0;
                        s.time = 0.
                    }
                }
                2 => s.shape = (s.shape + 1) % 4,
                _ => {
                    if s.song.notes.pop().is_some() {
                        s.saved = false
                    }
                }
            }
        } else if (920..1490).contains(&y) {
            let p = if y < 1150 {
                4 + x.clamp(0, 719) / 240
            } else {
                x.clamp(0, 719) / 180
            };
            s.down = true;
            self.pad(p as usize)
        }
    }
    fn blur(&mut self) {
        self.s.down = false;
        self.s.playing = false;
        self.s.armed = false;
        self.a.stop()
    }
    fn interval(&self) -> u64 {
        if self.s.down || self.s.playing || self.s.age < 1.3 {
            16
        } else {
            500
        }
    }
    fn tick(&mut self, dt: f32) -> bool {
        self.s.age += dt;
        if self.s.down && self.s.age > 0.59 {
            self.sound(self.s.pad, self.s.harmony, self.s.shape)
        }
        let s = &mut self.s;
        if !s.playing {
            return s.age < 1.45;
        }
        let len = s.song.length as f32;
        let end = s.time + dt * 100.;
        let mut hits = Vec::new();
        if len > 0. {
            for &(t, p, h, i) in &s.song.notes {
                let x = t as f32;
                if x >= s.time && x < end || x < end - len {
                    hits.push((p, h, i))
                }
            }
        }
        s.time = if len > 0. { end % len } else { end };
        if end >= 3000. && len == 0. {
            self.toggle()
        }
        for (p, h, i) in hits {
            self.sound(p as usize, h, i)
        }
        true
    }
    fn draw(&self, c: &mut Canvas, f: &Fonts) {
        let s = &self.s;
        let paper = 0xffeeeeee;
        rect(c, 0, 0, 720, 1600, 0xffffffff);
        center(c, f, "Synth", 324, 157, 43, INK);
        key(c, f, "New", 18, 96, 132, 88, paper, INK);
        key(c, f, "Tracks", 422, 96, 132, 88, paper, INK);
        key(
            c,
            f,
            if s.saved { "Saved" } else { "Save" },
            565,
            96,
            137,
            88,
            paper,
            INK,
        );
        if s.mode > 0 {
            center(
                c,
                f,
                if s.mode == 2 {
                    "Save to a track"
                } else {
                    "Your loops"
                },
                360,
                283,
                46,
                INK,
            );
            for i in 0..5 {
                let a = Song::read(i);
                let y = 340 + i as i32 * 178;
                rr(c, 28, y, 664, 154, 34, paper);
                label(c, f, &format!("Track {}", i + 1), 60, y + 89, 42, INK);
                label(
                    c,
                    f,
                    &if a.notes.is_empty() {
                        "Empty".into()
                    } else {
                        format!("{} chords", a.notes.len())
                    },
                    422,
                    y + 88,
                    32,
                    GRAY,
                )
            }
            key(c, f, "Close", 225, 1310, 270, 98, INK, WHITE);
            return;
        }
        rr(c, 18, 205, 281, 272, 36, paper);
        for (n, name) in ["Triad", "7th", "9th"].iter().enumerate() {
            let on = s.harmony == n as u8;
            key(
                c,
                f,
                name,
                25,
                211 + n as i32 * 87,
                267,
                84,
                if on { INK } else { paper },
                if on { WHITE } else { INK },
            )
        }
        rr(c, 316, 205, 386, 272, 44, 0xff151515);
        label(c, f, NAMES[s.pad], 346, 282, 58, WHITE);
        let mut y = 350;
        for i in 0..314 {
            let z = i as f32 * 0.081 + s.age * 7.;
            let v = 350 + ((z.sin() * 36. + (z * 3.2).sin() * 9.) * (-3. * s.age).exp()) as i32;
            line(c, 345 + i, y, 346 + i, v, 3, WHITE);
            y = v
        }
        label(
            c,
            f,
            if s.armed {
                "Recording"
            } else if s.playing {
                "Loop playing"
            } else {
                "Soft keys"
            },
            346,
            440,
            30,
            if s.armed { GOLD } else { WHITE },
        );
        if s.song.length > 0 {
            rect(
                c,
                345,
                452,
                (315. * s.time / s.song.length as f32) as i32,
                4,
                GOLD,
            )
        }
        for i in 0..3 {
            let x = 120 + i * 240;
            dot(c, x, 588, 78, paper);
            for j in 0..27 {
                let r = j as f32 * 0.18 - 2.34;
                dot(
                    c,
                    x + (r.sin() * 88.) as i32,
                    588 - (r.cos() * 88.) as i32,
                    2,
                    GRAY,
                )
            }
            let a = s.tone[i as usize] * 4.68 - 2.34;
            line(
                c,
                x + (a.sin() * 39.) as i32,
                588 - (a.cos() * 39.) as i32,
                x + (a.sin() * 67.) as i32,
                588 - (a.cos() * 67.) as i32,
                8,
                INK,
            );
            center(
                c,
                f,
                ["Tone", "Space", "Reverb"][i as usize],
                x,
                725,
                30,
                INK,
            )
        }
        for (i, t) in [
            if s.armed {
                "End loop"
            } else if s.song.length > 0 {
                "Layer"
            } else {
                "Record"
            },
            if s.playing { "Stop" } else { "Play" },
            ["Soft", "Pulse", "Reed", "Bell"][s.shape as usize],
            "Undo",
        ]
        .iter()
        .enumerate()
        {
            key(
                c,
                f,
                t,
                10 + i as i32 * 179,
                760,
                163,
                139,
                [
                    if s.armed { ORANGE } else { paper },
                    paper,
                    GOLD,
                    0xfff3d7d2,
                ][i],
                INK,
            )
        }
        for i in 0..7 {
            let (x, y, w, h) = if i < 4 {
                (i * 179 + 8, 1154, 167, 330)
            } else {
                ((i - 4) * 238 + 8, 918, 226, 222)
            };
            let on = s.pad == i as usize && s.age < 0.29;
            rr(c, x, y, w, h, 44, if on { GOLD } else { paper });
            center(c, f, NAMES[i as usize], x + w / 2, y + h - 44, 40, INK)
        }
    }
}
fn main() -> std::io::Result<()> {
    run(Instrument::new())
}
#[test]
fn loop_and_reopen() {
    let mut a = Instrument::new();
    a.toggle();
    a.pad(0);
    for _ in 0..20 {
        a.tick(0.05);
    }
    a.pad(4);
    a.toggle();
    a.tick(0.01);
    assert_eq!(a.s.pad, 0);
    a.input(DOWN, 623, 151);
    a.input(DOWN, 402, 378);
    assert_eq!(Song::read(0).notes.len(), 2);
    preview(&a, "loop")
}
