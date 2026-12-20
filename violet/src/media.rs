use std::{
    io::{self, Write},
    os::fd::AsRawFd,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Sender, SyncSender},
        Arc,
    },
    thread,
    time::Duration,
};
use violet::Canvas;

pub fn frame(c: &mut Canvas, jpeg: &[u8]) -> io::Result<()> {
    let mut decoder = jpeg_decoder::Decoder::new(jpeg);
    decoder.set_max_decoding_buffer_size(720 * 1600 * 4);
    decoder.read_info().map_err(io::Error::other)?;
    let meta = decoder
        .info()
        .ok_or_else(|| io::Error::other("Missing frame header"))?;
    let (w, h) = (meta.width as usize, meta.height as usize);
    if w == 0
        || h == 0
        || w > 720
        || h > 1600
        || meta.pixel_format != jpeg_decoder::PixelFormat::RGB24
    {
        return Err(io::Error::other("Unexpected frame size"));
    }
    let px = decoder.decode().map_err(io::Error::other)?;
    for y in 0..1600 {
        let sy = y * h / 1600;
        let row = &px[sy * w * 3..(sy + 1) * w * 3];
        let dest = &mut c.px[y * 720..(y + 1) * 720];
        for (x, d) in dest.iter_mut().enumerate() {
            let i = x * w / 720 * 3;
            *d = violet::rgb(row[i], row[i + 1], row[i + 2]);
        }
    }
    Ok(())
}
pub fn audio() -> SyncSender<Vec<u8>> {
    let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(5);
    thread::spawn(move || {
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
        while let Ok(data) = rx.recv() {
            if data.len() <= 8192 && data.len() % 2 == 0 && f.write_all(&data).is_err() {
                break;
            }
        }
    });
    tx
}
pub struct Feed {
    stop: Arc<AtomicBool>,
    ready: Arc<AtomicBool>,
}
impl Drop for Feed {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release)
    }
}
impl Feed {
    pub fn ack(&self) {
        self.ready.store(true, Ordering::Release)
    }
    pub fn start(tx: Sender<(u8, Vec<u8>)>) -> Self {
        let feed = Self {
            stop: Arc::new(AtomicBool::new(false)),
            ready: Arc::new(AtomicBool::new(true)),
        };
        let stop = feed.stop.clone();
        let ready = feed.ready.clone();
        thread::spawn(move || {
            let run = || -> io::Result<()> {
                if !super::allow("camera") {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
                let mut cam = violet::camera::Camera::open()?;
                while !stop.load(Ordering::Acquire) {
                    if !ready.swap(false, Ordering::AcqRel) {
                        thread::sleep(Duration::from_millis(15));
                        continue;
                    }
                    let raw = cam.next()?;
                    let (w, h, grey) = violet::camera::grey(&raw);
                    if w == 0 || h == 0 {
                        return Err(io::Error::other("Empty camera frame"));
                    }
                    let rotated = w > h;
                    let (cw, ch) = if rotated { (h, w) } else { (w, h) };
                    let dh = ch.min(1000);
                    let dw = cw.min(780);
                    let mut p = Vec::with_capacity(4 + dw * dh);
                    p.extend_from_slice(&(dw as u16).to_be_bytes());
                    p.extend_from_slice(&(dh as u16).to_be_bytes());
                    for y in 0..dh {
                        for x in 0..dw {
                            let sx = x * cw / dw;
                            let sy = y * ch / dh;
                            p.push(
                                grey[if rotated {
                                    (h - 1 - sx) * w + sy
                                } else {
                                    sy * w + sx
                                }],
                            )
                        }
                    }
                    if stop.load(Ordering::Acquire) || tx.send((b'C', p)).is_err() {
                        break;
                    }
                    thread::sleep(Duration::from_millis(90))
                }
                Ok(())
            };
            if run().is_err() && !stop.load(Ordering::Acquire) {
                let _ = tx.send((b'C', vec![]));
            }
        });
        feed
    }
}
