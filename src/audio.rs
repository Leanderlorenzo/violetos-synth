//! The Violet audio device takes interleaved signed 16-bit PCM.
use std::io::Write;
use std::os::unix::io::AsRawFd;
use std::sync::mpsc::{sync_channel, SyncSender, TryRecvError};
pub struct Audio(Option<SyncSender<Note>>);
#[derive(Clone, Copy)]
pub struct Note {
    pub hz: f32,
    pub length: f32,
    pub level: f32,
    pub shape: u8,
}
struct Voice {
    n: Note,
    phase: f32,
    age: f32,
}
impl Voice {
    fn next(&mut self) -> f32 {
        let x = self.phase;
        let a = self.age;
        let v = match self.n.shape {
            0 => x.sin() + 0.27 * (2.0 * x).sin(),
            1 => x.sin().signum() * 0.58,
            2 => x.sin() + 0.45 * (3.0 * x + 1.5 * (x * 0.5).sin()).sin(),
            3 => (x + (5.0 * x).sin() * 3.0).sin() * 0.6 + (0.51 * x).sin() * 0.5,
            _ => x.sin() + 0.23 * (x * 4.01).sin(),
        };
        self.phase += self.n.hz * std::f32::consts::TAU / 48000.0;
        self.age += 1.0 / 48000.0;
        v * self.n.level * (a * 300.0).min(1.0) * (1.0 - a / self.n.length).max(0.0)
    }
}
impl Audio {
    pub fn new() -> Self {
        Self(None)
    }
    pub fn stop(&mut self) {
        self.0 = None
    }
    pub fn play(&mut self, hz: f32, length: f32, level: f32, shape: u8) {
        if self.0.is_none() {
            let (tx, rx) = sync_channel::<Note>(32);
            self.0 = Some(tx);
            std::thread::spawn(move || {
                let Ok(mut f) = std::fs::OpenOptions::new()
                    .write(true)
                    .open("/dev/violet/audio")
                else {
                    return;
                };
                extern "C" {
                    fn ioctl(fd: i32, cmd: usize, ...) -> i32;
                }
                let spec = [48000u32, 1, 1, 0];
                if unsafe { ioctl(f.as_raw_fd(), 0x5610usize, spec.as_ptr()) } < 0 {
                    return;
                }
                let mut voices: Vec<Voice> = Vec::new();
                let mut buf = [0u8; 960];
                loop {
                    if voices.is_empty() {
                        let Ok(n) = rx.recv() else { return };
                        voices.push(Voice {
                            n,
                            phase: 0.,
                            age: 0.,
                        })
                    }
                    loop {
                        match rx.try_recv() {
                            Ok(n) => {
                                if voices.len() >= 14 {
                                    voices.remove(0);
                                }
                                voices.push(Voice {
                                    n,
                                    phase: 0.,
                                    age: 0.,
                                })
                            }
                            Err(TryRecvError::Disconnected) => return,
                            Err(_) => break,
                        }
                    }
                    for pair in buf.chunks_exact_mut(2) {
                        let sample = voices.iter_mut().map(Voice::next).sum::<f32>();
                        pair.copy_from_slice(
                            &((sample.clamp(-1., 1.) * 30000.) as i16).to_le_bytes(),
                        )
                    }
                    voices.retain(|v| v.age < v.n.length);
                    if f.write_all(&buf).is_err() {
                        return;
                    }
                }
            });
        }
        let _ = self.0.as_ref().unwrap().try_send(Note {
            hz,
            length,
            level,
            shape,
        });
    }
}
#[test]
fn tone_has_sound_and_decays() {
    let mut v = Voice {
        n: Note {
            hz: 440.,
            length: 0.1,
            level: 0.5,
            shape: 0,
        },
        phase: 0.,
        age: 0.,
    };
    assert!((0..4800).map(|_| v.next().abs()).sum::<f32>() > 100.);
    for _ in 0..16 {
        v.next();
    }
    assert_eq!(v.next(), 0.)
}
