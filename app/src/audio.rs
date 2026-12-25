//! The sound thread. It alone has the looper and the engine: it takes `Input`s, renders sound a
//! little ahead of what is heard, and leaves the newest view for the screen.
use std::fs::File;
use std::io::{ErrorKind, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::engine::Engine;
use crate::looper::{Looper, Saves};
use crate::store;
use crate::types::{Input, Sounds, View, RATE};

const DEVICE: &str = "/dev/violet/audio";
const O_NONBLOCK: i32 = 0o4000;
/// AUDIO_IOC_AHEAD: the frames that can still pass until only `TAKEN` is left to write the next one.
const AHEAD: u32 = 0x5611;

/// Frames rendered at once. Writing them costs the phone about as much as a hundred more frames.
const BLOCK: usize = 512;
const BLOCK_TIME: Duration = Duration::from_nanos(BLOCK as u64 * 1_000_000_000 / RATE as u64);
/// So many blocks may be rendered before the next look at the inputs: they fill an empty queue.
const BLOCKS: usize = 5;
/// At least so much sound waits to be played, and more after it ran dry.
const QUEUE: Duration = Duration::from_millis(40);
const MORE: Duration = Duration::from_millis(10);
const MOST: Duration = Duration::from_millis(120);
/// So long it must not run dry before less waits again, and longer where less was too little.
const CALM: Duration = Duration::from_secs(5);
const MOST_CALM: Duration = Duration::from_secs(40);
/// The sound that the phone takes before it plays it.
const TAKEN: Duration = Duration::from_millis(30);
/// The sound that the phone has room for.
const FULL: Duration = Duration::from_millis(341);

/// How long the hall is left alone between two of its parts, for the first picture's sake.
const PAUSE: Duration = Duration::from_millis(20);
/// How long the screen waits for the answer to a touch before it draws without it.
const ANSWER: Duration = Duration::from_millis(10);

/// What the screen gets to see.
struct Shown {
    view: View,
    wave: [f32; 2048],
    /// The inputs that it shows.
    taken: usize,
}

type Slot = Arc<(Mutex<Shown>, Condvar)>;

/// The sound thread as the screen thread sees it.
pub struct Player {
    inputs: Sender<Input>,
    sent: usize,
    /// How many of those the last view had seen.
    seen: usize,
    slot: Slot,
    thread: JoinHandle<()>,
}

impl Player {
    /// Plays until `finish`, and saves what changes in `dir`.
    pub fn start(looper: Looper, dir: PathBuf) -> Player {
        let (inputs, waiting) = mpsc::channel();
        let slot = Arc::new((Mutex::new(Shown { view: looper.view(0.0), wave: [0.0; 2048], taken: 0 }), Condvar::new()));
        let shown = slot.clone();
        let thread = thread::spawn(move || {
            let (saves, changed) = mpsc::channel();
            let (failures, failed) = mpsc::channel();
            let saver = thread::spawn(move || save(dir, changed, failures));
            let queue = Queue::new(Instant::now());
            Desk { looper, engine: Engine::new(), slot: shown, saves, failed, taken: 0, device: None, queue }.run(waiting);
            let _ = saver.join();
        });
        Player { inputs, sent: 0, seen: 0, slot, thread }
    }

    pub fn send(&mut self, input: Input) {
        self.sent += 1;
        // It ends only with the app.
        let _ = self.inputs.send(input);
    }

    /// The newest view and the last sound.
    pub fn look(&mut self, view: &mut View, wave: &mut [f32; 2048]) {
        let (shown, answered) = &*self.slot;
        let shown = shown.lock().unwrap();
        let (shown, _) = answered.wait_timeout_while(shown, ANSWER, |shown| shown.taken != self.sent).unwrap();
        view.clone_from(&shown.view);
        *wave = shown.wave;
        self.seen = shown.taken;
    }

    /// The last view did not yet show all inputs.
    pub fn behind(&self) -> bool {
        self.seen != self.sent
    }

    /// Does what was sent, and ends when all is saved.
    pub fn finish(self) {
        drop(self.inputs);
        let _ = self.thread.join();
    }
}

struct Desk {
    looper: Looper,
    engine: Engine,
    slot: Slot,
    saves: Sender<Saves>,
    /// Why a save failed.
    failed: Receiver<&'static str>,
    taken: usize,
    /// Only while it sounds: an app that keeps it open is taken for one that plays.
    device: Option<File>,
    queue: Queue,
}

impl Desk {
    fn run(mut self, inputs: Receiver<Input>) {
        loop {
            if let Ok(why) = self.failed.try_recv() {
                self.looper.not_saved(why);
            }
            let now = Instant::now();
            self.queue.look(now, self.device.as_ref().and_then(ahead));
            // as it is heard, not as it is rendered
            let view = self.looper.view(self.engine.now() - self.queue.waiting(now).as_secs_f64());
            let input = if view.sounding || !self.engine.idle() {
                (0..BLOCKS).for_each(|_| self.render());
                self.show(view);
                inputs.recv_timeout(self.queue.pause(Instant::now()))
            } else {
                self.device = None;
                self.queue.end = None;
                self.show(view);
                if self.engine.prepare() {
                    inputs.recv_timeout(PAUSE)
                } else {
                    inputs.recv().map_err(|_| RecvTimeoutError::Disconnected)
                }
            };
            match input {
                Ok(input) => {
                    for input in std::iter::once(input).chain(inputs.try_iter()) {
                        self.looper.input(&mut self.engine, input);
                        self.taken += 1;
                    }
                    let saves = self.looper.take_saves();
                    if saves != Saves::default() {
                        let _ = self.saves.send(saves);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    /// Leaves the view for the screen.
    fn show(&mut self, view: View) {
        let (shown, answered) = &*self.slot;
        // The sound does not wait for the screen: after the next block it is shown as well.
        let shown = if self.queue.end.is_some() { shown.try_lock().ok() } else { shown.lock().ok() };
        if let Some(mut shown) = shown {
            shown.view = view;
            self.engine.scope(&mut shown.wave);
            if std::mem::replace(&mut shown.taken, self.taken) != self.taken {
                answered.notify_one();
            }
        }
    }

    /// Renders and writes a block, if one is due.
    fn render(&mut self) {
        if self.queue.end.is_none() {
            self.device = File::options().write(true).custom_flags(O_NONBLOCK).open(DEVICE).ok();
        }
        let now = Instant::now();
        if !self.queue.due(now) {
            return;
        }
        let mut frames = [[0.0; 2]; BLOCK];
        let until = self.engine.now() + BLOCK as f64 / f64::from(RATE);
        self.looper.advance(&mut self.engine, until);
        self.engine.render(&mut frames);
        let bytes: Vec<u8> = frames.iter().flatten().flat_map(|x| sample(*x).to_le_bytes()).collect();
        // without a device it goes on, so that the screen does
        let written = self.device.as_mut().map_or(bytes.len(), |device| device.write(&bytes).unwrap_or(0));
        self.queue.add(now);
        if written < bytes.len() {
            // There was no room: the phone plays more slowly than its clock goes.
            self.queue.end = Some(now + FULL);
        }
    }
}

/// How much sound can still pass until only `TAKEN` is left. An older system cannot say.
fn ahead(device: &File) -> Option<Duration> {
    let mut frames = 0u32;
    let told = unsafe { libc::ioctl(device.as_raw_fd(), AHEAD as _, &mut frames) } == 0;
    told.then(|| Duration::from_secs_f64(f64::from(frames) / f64::from(RATE)))
}

/// The sound that was rendered and not yet played. It goes by the clock, which the phone's mixer
/// goes by too. But a phone that stood still, as a page's often does, has played nothing of what it
/// had not taken yet, so what the phone says about that comes first.
struct Queue {
    /// When all will have been played. None at rest.
    end: Option<Instant>,
    /// At least so much shall wait.
    least: Duration,
    /// Since when it neither ran dry nor was made shorter, and how long that must last until it is
    /// made shorter again.
    since: Instant,
    calm: Duration,
    /// The last change made it shorter.
    shorter: bool,
}

impl Queue {
    fn new(now: Instant) -> Queue {
        Queue { end: None, least: QUEUE, since: now, calm: CALM, shorter: false }
    }

    fn waiting(&self, now: Instant) -> Duration {
        self.end.map_or(Duration::ZERO, |end| end.saturating_duration_since(now))
    }

    /// To be called before each pass. `ahead` is what the phone says.
    fn look(&mut self, now: Instant, ahead: Option<Duration>) {
        let Some(end) = self.end else { return };
        let (dry, calm) = (end < now, now.duration_since(self.since) > self.calm);
        let left = ahead.filter(|ahead| !ahead.is_zero());
        // With some of it left the whole phone stood still: more of it would not have helped.
        if dry && left.is_none() {
            if self.shorter && !calm {
                self.calm = (2 * self.calm).min(MOST_CALM);
            }
            self.least = (self.least + MORE).min(MOST);
            (self.since, self.shorter) = (now, false);
        } else if calm && self.least > QUEUE {
            self.least -= MORE;
            (self.since, self.shorter) = (now, true);
        }
        let waiting = match left {
            Some(left) if dry => left,
            Some(left) => left + TAKEN,
            None if ahead.is_some() => self.waiting(now).min(TAKEN),
            None => self.waiting(now),
        };
        self.end = Some(now + waiting);
    }

    /// Whether the next block shall be rendered now.
    fn due(&self, now: Instant) -> bool {
        self.waiting(now) <= self.least
    }

    fn add(&mut self, now: Instant) {
        self.end = Some(self.end.map_or(now, |end| end.max(now)) + BLOCK_TIME);
    }

    /// The time until the next pass. No longer than a block: when an empty queue was filled, the
    /// phone may not have taken its part before the next look.
    fn pause(&self, now: Instant) -> Duration {
        self.waiting(now).saturating_sub(self.least).min(BLOCK_TIME)
    }
}

/// Rounds to 16 bits. Near full scale it bends, so that nothing is cut off.
fn sample(x: f32) -> i16 {
    const KNEE: f32 = 0.95;
    let over = (x.abs() - KNEE).max(0.0);
    let y = x.abs().min(KNEE) + over / (1.0 + over / (1.0 - KNEE));
    (y.copysign(x) * 32767.0).round() as i16
}

/// Writes what changed until the sound thread ends. It may take most of a second.
fn save(dir: PathBuf, changed: Receiver<Saves>, failures: Sender<&'static str>) {
    while let Ok(mut saves) = changed.recv() {
        for newer in changed.try_iter() {
            saves = Saves { sound: newer.sound.or(saves.sound), tracks: newer.tracks.or(saves.tracks) };
        }
        if let Err(error) = store::save(&dir, &saves) {
            violet::log(&format!("synth cannot save: {error}"));
            // the settings alone are not worth a word
            if saves.tracks.is_some() {
                let full = matches!(error.kind(), ErrorKind::StorageFull | ErrorKind::QuotaExceeded);
                let _ = failures.send(if full { "The storage is full" } else { "The storage failed" });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_too_loud_is_bent() {
        for x in [0.0, 0.25, -0.6, 0.949] {
            assert_eq!(sample(x), (x * 32767.0).round() as i16);
        }
        let loud = [0.95, 1.0, 1.2, 3.0, 100.0].map(sample);
        assert!(loud.is_sorted() && loud[0] < loud[1] && loud[4] > 32700, "{loud:?}");
        assert_eq!(sample(-1.2), -sample(1.2));
    }

    const MS: Duration = Duration::from_millis(1);

    /// A phone whose mixer passes each millisecond, and takes the next 30 ms by the clock of what a
    /// queue lets render.
    struct Phone {
        queue: Queue,
        now: Instant,
        /// When the app looks next.
        next: Instant,
        /// What the mixer has not taken yet, and until when it can play what it has.
        ahead: Duration,
        taken: Instant,
        gaps: usize,
        /// An older one does not say what it has not taken.
        tells: bool,
    }

    impl Phone {
        fn new(tells: bool) -> Phone {
            let now = Instant::now();
            Phone { queue: Queue::new(now), now, next: now, ahead: Duration::ZERO, taken: now, gaps: 0, tells }
        }

        /// How long a new sound has to wait.
        fn delay(&self) -> Duration {
            self.taken.saturating_duration_since(self.now) + self.ahead
        }

        fn mix(&mut self) {
            if self.taken < self.now && !self.ahead.is_zero() {
                self.gaps += 1;
                self.taken = self.now;
            }
            let take = self.ahead.min((self.now + 30 * MS).saturating_duration_since(self.taken));
            self.taken += take;
            self.ahead -= take;
        }

        fn render(&mut self) {
            if self.now < self.next {
                return;
            }
            self.queue.look(self.now, self.tells.then_some(self.ahead));
            for _ in 0..BLOCKS {
                if self.queue.due(self.now) {
                    self.queue.add(self.now);
                    self.ahead += BLOCK_TIME;
                }
            }
            self.next = self.now + self.queue.pause(self.now);
        }

        /// Returns the longest delay in milliseconds.
        fn play(&mut self, ms: u32) -> u128 {
            let mut longest = Duration::ZERO;
            for _ in 0..ms {
                self.mix();
                self.render();
                longest = longest.max(self.delay());
                self.now += MS;
            }
            longest.as_millis()
        }
    }

    #[test]
    fn standstills_of_the_phone_do_not_add_up() {
        let mut phone = Phone::new(true);
        let usual = phone.play(2000);
        assert!(usual < 55 && phone.gaps == 1, "{usual} ms, {} gaps", phone.gaps);
        for ms in [35, 50, 80, 300].repeat(5) {
            phone.now += ms * MS;
            // the app or the mixer is first
            if phone.gaps.is_multiple_of(2) {
                phone.render();
            }
            phone.play(200);
            let after = phone.play(800);
            assert!(after <= 80, "{after} ms after {ms}");
        }
        // without them it gets as short again, while it plays
        let gaps = phone.gaps;
        phone.play(120_000);
        let again = phone.play(1000);
        assert!(again <= usual && phone.gaps == gaps, "{again} ms, {} more gaps", phone.gaps - gaps);
    }

    #[test]
    fn a_queue_that_ran_dry_gets_longer_and_stays_so_while_it_must() {
        let mut phone = Phone::new(true);
        phone.play(1000);
        for _ in 0..600 {
            // only the app stands still
            for _ in 0..70 {
                phone.mix();
                phone.now += MS;
            }
            phone.play(430);
        }
        assert!(phone.gaps <= 15, "{} gaps in five minutes", phone.gaps);
    }

    #[test]
    fn an_older_phone_plays_by_the_clock() {
        let mut phone = Phone::new(false);
        let usual = phone.play(60_000);
        assert!(usual < 55 && phone.gaps == 1, "{usual} ms, {} gaps", phone.gaps);
    }
}
