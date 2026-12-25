//! Values of the original synth-voice.js.
use synth::types::Event;
use synth::voice::{expand, name, pulse, voicing};

fn event(i: u8, voice: u8, mode: u8, color: u8) -> Event {
    Event { i, key: 2, voice, mode, color, layer: 0, at: 0.0, gate: Some(1.0) }
}

#[test]
fn chords_are_voiced_for_their_sound() {
    let pitches = |i, voice, color| voicing(&event(i, voice, 0, color)).collect::<Vec<_>>();
    assert_eq!(pitches(4, 0, 0), [-17, -1, 2, 7, 11]);
    assert_eq!(pitches(2, 4, 0), [-8, -5, -1]);
    assert_eq!(pitches(2, 5, 0), [-5, -1, 4]);
    assert_eq!(pitches(6, 1, 1), [-1, 2, 5, 9]);
    assert_eq!(pitches(6, 7, 2), [-1, 2, 5, 9, 12]);
    assert_eq!([pitches(2, 6, 0), pitches(3, 6, 1), pitches(0, 6, 2)], [vec![16], vec![5, 12], vec![12, 24]]);
}

#[test]
fn names_follow_the_key_and_the_voicing() {
    let names = |voice, mode, color| (0..7).map(|i| name(&event(i, voice, mode, color))).collect::<Vec<_>>().join(" ");
    assert_eq!(names(0, 0, 0), "D Em F♯m G A Bm D♭dim");
    assert_eq!(names(0, 0, 1), "Dmaj7 Em7 F♯m7 Gmaj7 A7 Bm7 D♭ø7");
    assert_eq!(names(6, 0, 2), "D E F♯ G A B D♭");
    assert_eq!(names(6, 3, 2), "Dmaj9 Em9 F♯m9 Gmaj9 A9 Bm9 D♭ø9");
}

#[test]
fn patterns_step_through_the_chord() {
    let arp = event(0, 0, 2, 0);
    let steps: Vec<_> = (0..9).map(|n| pulse(&arp, n)).collect();
    assert_eq!(steps.iter().map(|s| s.j).collect::<Vec<_>>(), [0, 2, 3, 4, 1, 2, 4, 3, 0]);
    assert_eq!((steps[8].at, steps[8].gate, steps[1].pitch), (1.5, 0.1875, 4));
    let beat: Vec<_> = (0..4).map(|n| pulse(&event(1, 4, 3, 2), n)).collect();
    assert_eq!(beat.iter().map(|s| s.pitch).collect::<Vec<_>>(), [-10, -3, 4, -10]);
    assert_eq!(beat.iter().map(|s| (s.at * 4.6).round()).collect::<Vec<_>>(), [0.0, 2.0, 3.0, 4.0]);
}

#[test]
fn an_event_becomes_notes_that_end_with_it() {
    let mut strum = Event { at: 2.0, layer: 1, ..event(0, 0, 1, 0) };
    let notes = expand(&strum);
    assert_eq!((notes.len(), notes[4].note.bus), (5, Some(1)));
    assert!(notes.iter().all(|n| (n.note.at + n.gate - 3.0).abs() < 1e-9));
    strum.gate = Some(0.1);
    assert_eq!(expand(&strum).len(), 3);
    strum.gate = None;
    assert!(expand(&strum).is_empty());
    // A step that would start at the very end does not.
    assert_eq!(expand(&Event { gate: Some(0.375), ..event(0, 0, 2, 0) }).len(), 2);
}
