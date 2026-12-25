//! Synth for VioletOS. This is the screen thread: it turns what the phone reports into `Input`s
//! and draws what the sound thread shows, once a frame while something moves.
use std::path::PathBuf;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use synth::audio::Player;
use synth::looper::Looper;
use synth::store;
use synth::types::{Input, Sheet, View};
use synth::ui::{Touch, Ui};
use violet::device::*;
use violet::Canvas;

mod fingers;

use fingers::{Fingers, Told, FIRST, SLOTS};

// Not in the tests on a Mac: a lock itself needs memory there.
#[cfg(target_os = "linux")]
#[global_allocator]
static HEAP: synth::heap::Heap = synth::heap::Heap::new();

/// The keys 1 to 7 play as fingers of their own.
const FIRST_KEY: u8 = SLOTS;
/// A key reports only that it was pressed, so its pad is held for this time.
const KEY_TIME: Duration = Duration::from_millis(480);

struct App {
    screen: Screen,
    canvas: Canvas,
    /// None while the app is behind others and the phone is short of memory.
    ui: Option<Ui>,
    player: Player,
    view: View,
    wave: [f32; 2048],
    start: Instant,
    front: bool,
    fingers: Fingers,
    /// A finger did something since the last frame.
    touched: bool,
    /// When the pads of the keys are let go.
    keys: [Option<Instant>; 7],
    out: Vec<Input>,
}

fn main() -> std::io::Result<()> {
    let dir = PathBuf::from("/data");
    let (sound, tracks) = store::load(&dir);
    // Its thread gets the engine ready while this one draws.
    let player = Player::start(Looper::new(sound, tracks), dir);
    let events = events()?;
    // Without it there is still the first finger.
    enable_multitouch();
    let mut screen = Screen::open()?;
    let mut app = App {
        canvas: screen.canvas(),
        screen,
        ui: Some(Ui::new()),
        player,
        view: View::default(),
        wave: [0.0; 2048],
        start: Instant::now(),
        front: true,
        fingers: Fingers::default(),
        touched: false,
        keys: [None; 7],
        out: Vec::new(),
    };
    app.draw();
    app.run(&events);
    app.player.send(Input::Leave);
    app.player.finish();
    Ok(())
}

impl App {
    fn run(&mut self, events: &Events) {
        let mut frame = None;
        loop {
            let now = Instant::now();
            if !self.moves() {
                frame = None;
            } else if frame.is_none() {
                frame = Some(now + self.screen.vsync_due().unwrap_or_else(violet::frame::due));
            }
            let late = self.keys.into_iter().flatten().chain(self.fingers.next_late());
            let first = match late.chain(frame).min() {
                Some(at) => events.recv_timeout(at.saturating_duration_since(now)),
                None if self.ui.as_mut().is_some_and(Ui::prepare) => events.recv_timeout(Duration::ZERO),
                None => events.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            let first = match first {
                Err(RecvTimeoutError::Disconnected) => return,
                first => first.ok(),
            };
            let waiting: Vec<Event> = first.into_iter().chain(events.try_iter()).collect();
            for (i, event) in waiting.iter().enumerate() {
                if !outdated(event, &waiting[i + 1..]) && !self.handle(event) {
                    return;
                }
            }
            self.lift_late();
            if frame.is_some_and(|at| at <= Instant::now()) {
                self.draw();
                frame = None;
            }
        }
    }

    /// Whether the next frame will differ.
    fn moves(&self) -> bool {
        let animating = |ui: &Ui| ui.animating(&self.view, self.now());
        self.front && (self.touched || self.view.sounding || self.player.behind() || self.ui.as_ref().is_some_and(animating))
    }

    fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    fn draw(&mut self) {
        let now = self.now();
        self.touched = false;
        let Some(ui) = &mut self.ui else { return };
        self.screen.begin_frame();
        self.player.look(&mut self.view, &mut self.wave);
        match ui.draw(&mut self.canvas, &self.view, &self.wave, now) {
            Some(rows) => self.screen.show(&self.canvas, rows),
            None => self.screen.skip_frame(),
        }
    }

    /// Returns false when the app shall end.
    fn handle(&mut self, event: &Event) -> bool {
        match event.kind {
            TOUCH_DOWN..=TOUCH_UP | MT_DOWN..=MT_UP => {
                let mut told = Vec::new();
                self.fingers.follow(event, Instant::now(), &mut told);
                self.touch(told);
            }
            KEY_DOWN if event.code == KEY_ENTER => self.typed('\n'),
            KEY_DOWN if event.code == KEY_BACKSPACE => self.typed('\u{8}'),
            TEXT => {
                if let Some(ch) = u32::try_from(event.value).ok().and_then(char::from_u32) {
                    self.typed(ch);
                }
            }
            LIFECYCLE => match event.value {
                FOCUS_GAINED => {
                    self.front = true;
                    self.ui.get_or_insert_with(Ui::new).redraw();
                    self.draw();
                }
                FOCUS_LOST => self.leave(),
                LOW_MEMORY if !self.front => self.ui = None,
                QUIT => return false,
                _ => {}
            },
            _ => {}
        }
        true
    }

    fn touch(&mut self, told: impl IntoIterator<Item = Told>) {
        let now = self.now();
        for (finger, phase, x, y) in told {
            if let Some(ui) = &mut self.ui {
                ui.touch(finger, phase, x, y, &self.view, now, &mut self.out);
            }
            self.touched = true;
        }
        self.send();
    }

    /// A character of a hardware keyboard.
    fn typed(&mut self, ch: char) {
        if let ('1'..='7', Sheet::None) = (ch, &self.view.sheet) {
            let pad = ch as u8 - b'1';
            let finger = FIRST_KEY + pad;
            if self.keys[usize::from(pad)].replace(Instant::now() + KEY_TIME).is_some() {
                self.out.push(Input::Lift { finger });
            }
            self.out.push(Input::Press { finger, pad });
        } else if let Some(ui) = &mut self.ui {
            ui.text(ch, &self.view, &mut self.out);
        }
        self.send();
    }

    /// Ends the taps and the keys whose time is over.
    fn lift_late(&mut self) {
        let now = Instant::now();
        let taps = self.fingers.late(now);
        self.touch(taps);
        for (finger, key) in (FIRST_KEY..).zip(&mut self.keys) {
            if key.take_if(|until| *until <= now).is_some() {
                self.out.push(Input::Lift { finger });
            }
        }
        self.send();
    }

    /// Another app comes to the front: everything is let go and the loop stops.
    fn leave(&mut self) {
        self.touch((0..SLOTS).chain([FIRST]).map(|finger| (finger, Touch::Cancel, 0, 0)));
        self.fingers = Fingers::default();
        self.keys = [None; 7];
        self.out.push(Input::Leave);
        self.send();
        self.front = false;
    }

    fn send(&mut self) {
        self.out.drain(..).for_each(|input| self.player.send(input));
    }
}

/// Only the last move of a finger counts among those that waited.
fn outdated(event: &Event, later: &[Event]) -> bool {
    // Down, move and up have neighbouring numbers, in both ways that fingers are reported.
    let same = |other: &&Event| other.code == event.code && other.kind.abs_diff(event.kind) <= 1;
    matches!(event.kind, TOUCH_MOVE | MT_MOVE) && later.iter().find(same).is_some_and(|next| next.kind == event.kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_of_a_fingers_moves_counts() {
        let ways = [
            (MT_MOVE, 0, true),
            (MT_MOVE, 1, false),
            (MT_MOVE, 0, false),
            (MT_UP, 1, false),
            (MT_UP, 0, false),
            (MT_MOVE, 1, false),
            (MT_DOWN, 1, false),
            (MT_MOVE, 1, true),
            (KEY_DOWN, 1, false),
            (TOUCH_MOVE, 1, false),
            (MT_MOVE, 1, false),
        ];
        let events = ways.map(|(kind, code, _)| Event { t_us: 0, kind, code, x: 0, y: 0, value: 0 });
        let skipped: Vec<bool> = (0..events.len()).map(|i| outdated(&events[i], &events[i + 1..])).collect();
        assert_eq!(skipped, ways.map(|(_, _, skipped)| skipped));
    }
}
