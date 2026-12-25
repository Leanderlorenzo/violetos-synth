//! Saved files: what is kept, and what a crash or damage can do.
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use synth::looper::Saves;
use synth::store::{load, save};
use synth::types::*;

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() >> 8) as usize % n
    }
    fn part(&mut self) -> f64 {
        self.below(1 << 30) as f64 / f64::from(1 << 30)
    }
    fn sound(&mut self) -> Sound {
        let mut below = |n| self.below(n) as u8;
        Sound {
            key: below(12),
            voice: below(8),
            mode: below(4),
            color: below(3),
            tone: below(101),
            space: below(101),
            reverb: below(151),
        }
    }
    fn track(&mut self, name: &str, layers: u8, notes: usize) -> Track {
        let length = 0.06 + self.part() * 23.94;
        let mut events = Vec::new();
        for layer in 0..layers {
            for _ in 0..notes {
                let Sound { key, voice, mode, color, .. } = self.sound();
                let at = self.part() * length * 0.9999;
                let gate = Some((self.part() * (length - at)).max(0.001));
                events.push(Event { i: self.below(7) as u8, key, voice, mode, color, layer, at, gate });
            }
        }
        let muted = (0..layers).map(|_| self.below(2) == 1).collect();
        Track { name: name.into(), events, length, muted, sound: self.sound() }
    }
}

/// A new folder for each run of a test, where `cargo clean` finds it.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Folder {
        let tests = Path::new(env!("CARGO_TARGET_TMPDIR"));
        let free = (0..).map(|n| tests.join(format!("{test}-{n}"))).find(|dir| fs::create_dir(dir).is_ok());
        Folder(free.unwrap())
    }
    fn keep(&self, tracks: &[Arc<Track>]) {
        save(&self.0, &Saves { sound: None, tracks: Some(tracks.to_vec()) }).unwrap();
    }
    fn names(&self) -> Vec<String> {
        load(&self.0).1.into_iter().map(|t| t.name).collect()
    }
    fn files(&self) -> BTreeMap<String, Vec<u8>> {
        let file = |f: fs::DirEntry| (f.file_name().into_string().unwrap(), fs::read(f.path()).unwrap());
        fs::read_dir(&self.0).unwrap().map(|f| file(f.unwrap())).collect()
    }
    fn put(&self, files: &BTreeMap<String, Vec<u8>>) {
        for (name, data) in files {
            fs::write(self.0.join(name), data).unwrap();
        }
        assert_eq!(self.files(), *files);
    }
}

/// The same but for the rounding of times, which is less than 0.2 ms.
fn assert_same(kept: &Track, track: &Track) {
    assert_eq!((&kept.name, kept.length, &kept.muted), (&track.name, track.length, &track.muted));
    assert_eq!((kept.sound, kept.events.len()), (track.sound, track.events.len()));
    for (a, b) in kept.events.iter().zip(&track.events) {
        assert_eq!(*a, Event { at: a.at, gate: a.gate, ..*b });
        let close = track.length / 131072.0 + 1e-9;
        assert!((a.at - b.at).abs() <= 2.0 * close && (a.gate.unwrap() - b.gate.unwrap()).abs() <= close);
        assert!(a.at < track.length && a.gate.unwrap() > 0.0);
    }
}

fn checksum(data: &[u8]) -> [u8; 4] {
    data.iter().fold(0x811c_9dc5u32, |sum, &b| (sum ^ u32::from(b)).wrapping_mul(0x0100_0193)).to_le_bytes()
}

#[test]
fn everything_comes_back_in_order() {
    let folder = Folder::new("back");
    assert_eq!(load(&folder.0), (Sound::default(), vec![]));
    fs::write(folder.0.join("synth.0"), "version 1").unwrap();
    let mut random = Random(7);
    let mut tracks: Vec<Arc<Track>> = Vec::new();
    for n in 0..200 {
        // Saves a new track or a change of one, or removes one.
        let full = tracks.len() == MAX_TRACKS;
        let old = (!tracks.is_empty() && (full || random.below(2) == 0)).then(|| random.below(tracks.len()));
        let old = old.map(|n| tracks.remove(n));
        if old.is_none() || random.below(3) > 0 {
            let name = old.map_or_else(|| format!("Мелодия {n}"), |t| t.name.clone());
            let (layers, notes) = (1 + random.below(4) as u8, 1 + random.below(MAX_NOTES));
            tracks.insert(0, Arc::new(random.track(&name, layers, notes)));
        }
        let sound = random.sound();
        save(&folder.0, &Saves { sound: Some(sound), tracks: Some(tracks.clone()) }).unwrap();
        let (kept_sound, kept) = load(&folder.0);
        assert_eq!((kept_sound, kept.len()), (sound, tracks.len()));
        kept.iter().zip(&tracks).for_each(|(kept, track)| assert_same(kept, track));
        assert_eq!(folder.files().len(), tracks.len() + 2);
    }
    assert_eq!(folder.files()["synth.0"], b"version 1");
}

#[test]
fn the_largest_track_fits_in_a_file() {
    let folder = Folder::new("largest");
    let track = Random(1).track(&"𝄞".repeat(32), 4, MAX_NOTES);
    folder.keep(&[Arc::new(track.clone())]);
    assert_same(&load(&folder.0).1[0], &track);
    let files = folder.files();
    assert_eq!(files["synth.a"].len(), 3994);
    assert!(files.iter().all(|(name, data)| name.len() <= 16 && data.len() <= 4096));
}

#[test]
fn an_unchanged_track_is_not_written_again() {
    let folder = Folder::new("unchanged");
    let mut random = Random(3);
    folder.keep(&["B", "A"].map(|name| Arc::new(random.track(name, 2, 40))));
    let before = folder.files();
    let mut tracks: Vec<_> = load(&folder.0).1.into_iter().map(Arc::new).collect();
    tracks.insert(0, Arc::new(random.track("C", 1, 5)));
    folder.keep(&tracks);
    let after = folder.files();
    assert!(before.iter().all(|(name, data)| after[name] == *data));
    assert_eq!(folder.names(), ["C", "B", "A"]);
}

#[test]
fn a_crash_while_saving_loses_no_track() {
    let folder = Folder::new("crash");
    let mut random = Random(5);
    let mut tracks: Vec<_> = (0..MAX_TRACKS).map(|n| Arc::new(random.track(&format!("{n}"), 1, 9))).collect();
    folder.keep(&tracks);
    let before = folder.files();
    let names = folder.names();
    // The ninth is saved again.
    let changed = Arc::new(random.track("8", 2, 9));
    tracks.remove(8);
    tracks.insert(0, changed.clone());
    folder.keep(&tracks);
    let after = folder.files();
    let new = after.keys().find(|name| !before.contains_key(*name)).unwrap().clone();
    assert_eq!((before.len(), after.len()), (16, 16));

    for size in 0..after[&new].len() {
        // The new file is not whole and the old one is still there.
        let mut cut = before.clone();
        cut.insert(new.clone(), after[&new][..size].to_vec());
        folder.put(&cut);
        assert_eq!(folder.names(), names);
    }
    // Both are there. The new one counts, and the next save removes the old one.
    let mut both = before.clone();
    both.insert(new.clone(), after[&new].clone());
    folder.put(&both);
    assert_eq!((folder.names().len(), &folder.names()[0]), (16, &changed.name));
    assert_same(&load(&folder.0).1[0], &changed);
    tracks.remove(0);
    folder.keep(&tracks);
    assert_eq!((folder.files().len(), folder.names().contains(&changed.name)), (15, false));
}

#[test]
fn a_folder_that_takes_nothing_keeps_what_it_has() {
    let folder = Folder::new("closed");
    let mut random = Random(13);
    let mut tracks = vec![Arc::new(random.track("A", 1, 9))];
    folder.keep(&tracks);
    let before = folder.files();
    // The same track again, and a new one.
    tracks[0] = Arc::new(random.track("A", 2, 9));
    tracks.insert(0, Arc::new(random.track("B", 1, 9)));
    let saves = Saves { sound: None, tracks: Some(tracks.clone()) };
    let writable = |on: bool| {
        fs::set_permissions(&folder.0, fs::Permissions::from_mode(if on { 0o755 } else { 0o555 })).unwrap();
    };
    writable(false);
    let refused = save(&folder.0, &saves);
    writable(true);
    assert!(refused.is_err());
    assert_eq!(folder.files(), before);
    folder.keep(&tracks);
    assert_eq!(folder.names(), ["B", "A"]);
}

#[test]
fn settings_that_cannot_be_written_do_not_stop_a_track() {
    let folder = Folder::new("settings");
    fs::create_dir(folder.0.join("synth")).unwrap();
    let track = Arc::new(Random(15).track("A", 1, 9));
    assert!(save(&folder.0, &Saves { sound: Some(Sound::default()), tracks: Some(vec![track]) }).is_err());
    assert_eq!(folder.names(), ["A"]);
}

#[test]
fn damaged_files_are_skipped() {
    let folder = Folder::new("damage");
    let mut random = Random(9);
    let sound = Sound { key: 7, ..Sound::default() };
    let tracks = ["C", "B", "A"].map(|name| Arc::new(random.track(name, 3, 20)));
    save(&folder.0, &Saves { sound: Some(sound), tracks: Some(tracks.to_vec()) }).unwrap();
    let good = folder.files();
    let name = good.iter().find(|(_, data)| data.windows(2).any(|w| w == [1, b'B'])).unwrap().0;
    for _ in 0..3000 {
        let mut files = good.clone();
        let data = files.get_mut(name).unwrap();
        match random.below(3) {
            0 => data.truncate(random.below(data.len())),
            1 => data.extend((0..1 + random.below(9)).map(|n| n as u8)),
            _ => {
                let n = random.below(data.len());
                data[n] ^= 1 << random.below(8);
            }
        }
        folder.put(&files);
        assert_eq!(folder.names(), ["C", "A"]);
    }
    let mut files = good.clone();
    files.get_mut("synth").unwrap()[3] ^= 1;
    folder.put(&files);
    assert_eq!((load(&folder.0).0, folder.names().len()), (Sound::default(), 3));
}

#[test]
fn whatever_a_file_holds_a_track_keeps_the_rules() {
    let folder = Folder::new("rules");
    let mut random = Random(11);
    let path = folder.0.join("synth.a");
    folder.keep(&[Arc::new(random.track("A", 2, 4))]);
    let good = fs::read(&path).unwrap();
    let mut valid = 0;
    for n in 0..20_000 {
        let mut data = good[..good.len() - 4].to_vec();
        if n % 4 == 0 {
            data = (0..random.below(200)).map(|_| random.below(256) as u8).collect();
            data.insert(0, 1);
        }
        for _ in 0..1 + random.below(3) {
            let n = random.below(data.len());
            data[n] = random.below(256) as u8;
        }
        data.extend(checksum(&data));
        fs::write(&path, &data).unwrap();
        for track in load(&folder.0).1 {
            valid += 1;
            assert!((0.06..=24.0).contains(&track.length) && track.name.chars().count() <= 32);
            assert!(!track.events.is_empty() && track.events.len() <= MAX_LAYERS * MAX_NOTES);
            let Sound { key, voice, mode, color, tone, space, reverb } = track.sound;
            assert!(key < 12 && voice < 8 && mode < 4 && color < 3 && tone <= 100 && space <= 100 && reverb <= 150);
            for layer in 0..track.muted.len() {
                let notes = track.events.iter().filter(|e| usize::from(e.layer) == layer).count();
                assert!((1..=MAX_NOTES).contains(&notes));
            }
            for e in &track.events {
                assert!(e.i < 7 && e.key < 12 && e.voice < 8 && e.mode < 4 && e.color < 3);
                assert!(usize::from(e.layer) < track.muted.len());
                assert!((0.0..track.length).contains(&e.at) && e.gate.is_some_and(|g| g > 0.0 && g <= 24.0));
            }
        }
    }
    // Most changes are to times, which can have any value.
    assert!(valid > 5000, "{valid}");
}
