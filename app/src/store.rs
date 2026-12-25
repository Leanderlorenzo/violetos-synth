//! Saved settings and tracks, in small files of their own.
//!
//! `synth` holds the settings and `synth.a` to `synth.q` one track each (version 1 of the app
//! used digits). A track is never written over: a new version goes to a free file, with a higher
//! number, before the old file is removed. So there is a file more than there can be tracks, and
//! the numbers are also their order.
//!
//! All of them start with a format byte and end with a checksum. A damaged file is skipped.
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::looper::Saves;
use crate::types::*;

const FORMAT: u8 = 1;
const FILES: RangeInclusive<char> = 'a'..='q';
/// The unit of an event's times: this part of the track's length.
const TICKS: f64 = 65536.0;

/// The settings, and the tracks from the newest to the oldest.
pub fn load(dir: &Path) -> (Sound, Vec<Track>) {
    let sound = read(&dir.join("synth")).filter(|b| b.len() == 7).map_or_else(Sound::default, |b| sound(&b));
    let mut tracks: Vec<Track> = Vec::new();
    for file in files(dir) {
        // An older one of the same name is left from a save that was cut short.
        if tracks.len() < MAX_TRACKS && tracks.iter().all(|t| t.name != file.track.name) {
            tracks.push(file.track);
        }
    }
    (sound, tracks)
}

/// Writes what changed. Slow on a phone: not for the thread that plays.
pub fn save(dir: &Path, saves: &Saves) -> io::Result<()> {
    let tracks = saves.tracks.as_ref().map_or(Ok(()), |tracks| save_tracks(dir, tracks));
    let sound = saves.sound.as_ref().map_or(Ok(()), |sound| fs::write(dir.join("synth"), sealed(pack_sound(sound).to_vec())));
    tracks.and(sound)
}

fn save_tracks(dir: &Path, tracks: &[Arc<Track>]) -> io::Result<()> {
    let mut files = files(dir);
    let mut n = 0;
    while n < files.len() {
        let name = &files[n].track.name;
        if tracks.iter().any(|t| t.name == *name) && files[..n].iter().all(|f| f.track.name != *name) {
            n += 1;
        } else {
            fs::remove_file(files.remove(n).path)?;
        }
    }
    let mut number = files.first().map_or(0, |f| f.number);
    let mut newest = 0;
    for track in tracks.iter().rev() {
        let body = pack(track);
        let old = files.iter().position(|f| f.track.name == track.name);
        if let Some(file) = old.map(|n| &files[n]).filter(|f| f.number > newest && f.body == body) {
            newest = file.number;
            continue;
        }
        number += 1;
        newest = number;
        let free = FILES.map(|c| path(dir, c)).filter(|path| files.iter().all(|f| f.path != *path));
        // A name without a file rather than a damaged file.
        let path = free.min_by_key(|path| path.exists()).ok_or(ErrorKind::StorageFull)?;
        // The new one is on the disk before the old one goes.
        if let Err(error) = write(&path, &sealed([&number.to_le_bytes()[..], &body].concat())) {
            let _ = fs::remove_file(&path);
            return Err(error);
        }
        if let Some(n) = old {
            fs::remove_file(files.remove(n).path)?;
        }
        files.push(Saved { path, number, body, track: Track::clone(track) });
    }
    Ok(())
}

/// The phone says only in `sync_all` that the volume is full. Not every volume can say so.
fn write(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(data)?;
    file.sync_all().or_else(|error| match error.kind() {
        ErrorKind::InvalidInput | ErrorKind::Unsupported => Ok(()),
        _ => Err(error),
    })
}

struct Saved {
    path: PathBuf,
    number: u32,
    body: Vec<u8>,
    track: Track,
}

/// The files that hold a valid track, the newest first.
fn files(dir: &Path) -> Vec<Saved> {
    let mut files: Vec<Saved> = FILES
        .filter_map(|c| {
            let path = path(dir, c);
            let data = read(&path)?;
            let (number, body) = data.split_first_chunk()?;
            Some(Saved { path, number: u32::from_le_bytes(*number), body: body.to_vec(), track: unpack(body)? })
        })
        .collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.number));
    files
}

fn path(dir: &Path, letter: char) -> PathBuf {
    dir.join(format!("synth.{letter}"))
}

/// FNV-1a.
fn checksum(data: &[u8]) -> [u8; 4] {
    data.iter().fold(0x811c_9dc5u32, |sum, &b| (sum ^ u32::from(b)).wrapping_mul(0x0100_0193)).to_le_bytes()
}

/// A file's contents around its data.
fn sealed(mut data: Vec<u8>) -> Vec<u8> {
    data.insert(0, FORMAT);
    data.extend(checksum(&data));
    data
}

/// The data of a file, if it is whole.
fn read(path: &Path) -> Option<Vec<u8>> {
    let mut file = fs::read(path).ok()?;
    let sum = file.split_off(file.len().checked_sub(4)?);
    (file.first() == Some(&FORMAT) && checksum(&file)[..] == sum[..]).then(|| file.split_off(1))
}

fn pack_sound(s: &Sound) -> [u8; 7] {
    [s.key, s.voice, s.mode, s.color, s.tone, s.space, s.reverb]
}

/// What is out of range becomes the default.
fn sound(b: &[u8]) -> Sound {
    let d = Sound::default();
    let within = |n: usize, max: usize, default: u8| if usize::from(b[n]) <= max { b[n] } else { default };
    Sound {
        key: within(0, KEYS.len() - 1, d.key),
        voice: within(1, PRESETS.len() - 1, d.voice),
        mode: within(2, MODES.len() - 1, d.mode),
        color: within(3, 2, d.color),
        tone: within(4, 100, d.tone),
        space: within(5, 100, d.space),
        reverb: within(6, 150, d.reverb),
    }
}

/// Sound (7 bytes), length (8), a bit for each muted layer (1), the name after its size (1 to
/// 129) and 6 bytes for each event: with the most events a file has 3994 bytes.
fn pack(track: &Track) -> Vec<u8> {
    let mut b = pack_sound(&track.sound).to_vec();
    b.extend(track.length.to_le_bytes());
    b.push(track.muted.iter().enumerate().fold(0, |bits, (i, &off)| bits | u8::from(off) << i));
    let name: String = track.name.chars().take(32).collect();
    b.push(name.len() as u8);
    b.extend(name.bytes());
    for e in &track.events {
        let fields = [(e.i, 0), (e.key, 3), (e.voice, 7), (e.mode, 10), (e.color, 12), (e.layer, 14)];
        let what = fields.iter().fold(0, |bits, &(field, at)| bits | u16::from(field) << at);
        let at = (e.at / track.length * TICKS).round().min(TICKS - 1.0) as u16;
        let gate = (e.gate.unwrap_or(0.0) / track.length * TICKS).round().clamp(1.0, TICKS) - 1.0;
        for part in [what, at, gate as u16] {
            b.extend(part.to_le_bytes());
        }
    }
    b
}

/// The track, by the rules of `readTracks` in synth.js.
fn unpack(b: &[u8]) -> Option<Track> {
    let (head, b) = b.split_first_chunk::<7>()?;
    let (length, b) = b.split_first_chunk()?;
    let length = f64::from_le_bytes(*length);
    let (&muted, b) = b.split_first()?;
    let (&size, b) = b.split_first()?;
    let (name, b) = b.split_at_checked(usize::from(size))?;
    let name = std::str::from_utf8(name).ok().filter(|name| name.chars().count() <= 32)?;
    let (packed, rest) = b.as_chunks::<6>();
    if !(0.06..=24.0).contains(&length) || packed.is_empty() || !rest.is_empty() {
        return None;
    }
    let mut counts = [0; MAX_LAYERS];
    let mut events = Vec::with_capacity(packed.len());
    for &[a, b, c, d, e, f] in packed {
        let [what, at, gate] = [[a, b], [c, d], [e, f]].map(u16::from_le_bytes);
        let field = |at: u16, bits: u16| (what >> at & ((1 << bits) - 1)) as u8;
        let e = Event {
            i: field(0, 3),
            key: field(3, 4),
            voice: field(7, 3),
            mode: field(10, 2),
            color: field(12, 2),
            layer: field(14, 2),
            at: f64::from(at) / TICKS * length,
            gate: Some((f64::from(gate) + 1.0) / TICKS * length),
        };
        let count = &mut counts[usize::from(e.layer)];
        *count += 1;
        if e.i > 6 || usize::from(e.key) >= KEYS.len() || e.color > 2 || *count > MAX_NOTES {
            return None;
        }
        events.push(e);
    }
    // No layer without events under another.
    let layers = counts.iter().filter(|&&n| n > 0).count();
    if counts[..layers].contains(&0) {
        return None;
    }
    let muted = (0..layers).map(|i| muted >> i & 1 == 1).collect();
    Some(Track { name: name.into(), events, length, muted, sound: sound(head) })
}
