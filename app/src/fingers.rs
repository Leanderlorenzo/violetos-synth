//! Tells the fingers apart. The phone reports each by its slot (`MT_*`), and the first of them also
//! as `TOUCH_*`. One that comes down alone at the foot of the screen, where a swipe home begins, is
//! first only `TOUCH_*`: its slot is named when it moves or when another finger joins it.
//!
//! After the phone stood still a press and its lift are read at once, and a note that ends as it
//! begins is not heard. So each finger stays for at least the time of a tap.
use std::time::{Duration, Instant};

use synth::ui::Touch;
use violet::device::*;

/// The number of the first finger. The others have those of their slots, which are below SLOTS.
pub const FIRST: u8 = 15;
pub const SLOTS: u8 = 8;
/// Two reports this close (px) are of one finger.
const NEAR: i32 = 64;
/// No note is shorter, so what is heard of a longer tap is not changed.
const TAP: Duration = Duration::from_millis(40);

/// What a finger did, and where.
pub type Told = (u8, Touch, i32, i32);

struct First {
    at: (i32, i32),
    slot: Option<u8>,
}

/// The last touch of a finger: until when it lasts at least, and its lift if that came sooner.
#[derive(Clone, Copy, Default)]
struct Tap {
    until: Option<Instant>,
    lift: Option<Told>,
}

#[derive(Default)]
pub struct Fingers {
    first: Option<First>,
    /// The other slots with a finger, a bit for each.
    others: u8,
    taps: [Tap; FIRST as usize + 1],
}

impl Fingers {
    /// Adds what an event tells.
    pub fn follow(&mut self, event: &Event, now: Instant, out: &mut Vec<Told>) {
        let Some((finger, phase)) = self.name(event) else { return };
        let told = (finger, phase, event.x, event.y);
        let tap = &mut self.taps[usize::from(finger)];
        match phase {
            Touch::Down | Touch::Alone => {
                out.extend(tap.lift.take());
                tap.until = Some(now + TAP);
            }
            Touch::Up if tap.until > Some(now) => {
                tap.lift = Some(told);
                return;
            }
            _ => {}
        }
        out.push(told);
    }

    /// The lifts whose time has come.
    pub fn late(&mut self, now: Instant) -> Vec<Told> {
        self.taps.iter_mut().filter(|tap| tap.until <= Some(now)).filter_map(|tap| tap.lift.take()).collect()
    }

    /// When the next of them comes.
    pub fn next_late(&self) -> Option<Instant> {
        self.taps.iter().filter(|tap| tap.lift.is_some()).filter_map(|tap| tap.until).min()
    }

    /// The finger an event is about, and what it did. None when that is known from another event.
    fn name(&mut self, event: &Event) -> Option<(u8, Touch)> {
        let at = (event.x, event.y);
        let slot = u8::try_from(event.code).ok().filter(|slot| *slot < SLOTS)?;
        let bit = 1 << slot;
        let unnamed = self.first.as_mut().filter(|first| first.slot.is_none());
        match event.kind {
            // When the first finger lifts, the next one is reported as if it came down.
            TOUCH_DOWN if self.others != 0 => None,
            TOUCH_DOWN => {
                self.first = Some(First { at, slot: None });
                Some((FIRST, Touch::Down))
            }
            TOUCH_MOVE => {
                unnamed?.at = at;
                Some((FIRST, Touch::Move))
            }
            TOUCH_UP => self.first.take().map(|_| (FIRST, Touch::Up)),
            MT_DOWN => {
                if let Some(first) = unnamed.filter(|first| near(first.at, at)) {
                    first.slot = Some(slot);
                    return None;
                }
                // The low byte is how many are on the glass. A finger alone is the first one, unless
                // the lift of another was never reported.
                let alone = event.value & 0xff == 1;
                if alone {
                    (self.first, self.others) = (None, 0);
                }
                self.others |= bit;
                Some((slot, if alone { Touch::Alone } else { Touch::Down }))
            }
            MT_MOVE | MT_UP => {
                let known = self.others & bit != 0;
                if let Some(first) = unnamed.filter(|_| !known) {
                    first.slot = Some(slot);
                }
                let phase = if event.kind == MT_UP { Touch::Up } else { Touch::Move };
                if self.first.as_ref().is_some_and(|first| first.slot == Some(slot)) {
                    self.first.take_if(|_| phase == Touch::Up);
                    return Some((FIRST, phase));
                }
                if phase == Touch::Up {
                    self.others &= !bit;
                    return Some((slot, phase));
                }
                // One that lands as soon as the first lifts gets its slot, and the slot only moves.
                self.others |= bit;
                Some((slot, if known { phase } else { Touch::Down }))
            }
            _ => None,
        }
    }
}

fn near(a: (i32, i32), b: (i32, i32)) -> bool {
    (a.0 - b.0).abs() < NEAR && (a.1 - b.1).abs() < NEAR
}

#[cfg(test)]
mod tests {
    use super::Touch::{Alone, Down, Move, Up};
    use super::*;

    const FOOT: (i32, i32) = (100, 1500);
    const PAD: (i32, i32) = (450, 1300);

    fn follow(events: &[(u16, u16, (i32, i32))]) -> Vec<(u8, Touch)> {
        let mut fingers = Fingers::default();
        events.iter().filter_map(|&(kind, code, (x, y))| fingers.name(&Event { t_us: 0, kind, code, x, y, value: 0 })).collect()
    }

    /// Two fingers rest: the first at the foot, the other on a pad.
    const TWO: [(u16, u16, (i32, i32)); 3] = [(TOUCH_DOWN, 0, FOOT), (MT_DOWN, 0, FOOT), (MT_DOWN, 1, PAD)];
    const TOP: (i32, i32) = (130, 1040);

    #[test]
    fn a_finger_reported_in_both_ways_is_one() {
        let glide = [(TOUCH_DOWN, 0, PAD), (MT_DOWN, 2, PAD), (TOUCH_MOVE, 0, FOOT), (MT_MOVE, 2, FOOT), (TOUCH_UP, 0, FOOT), (MT_UP, 2, FOOT)];
        assert_eq!(follow(&glide)[..3], [(FIRST, Down), (FIRST, Move), (FIRST, Up)]);
        // and where only one of the ways is there
        assert_eq!(follow(&[glide[0], glide[2], glide[4]]), [(FIRST, Down), (FIRST, Move), (FIRST, Up)]);
        assert_eq!(follow(&[glide[1], glide[3], glide[5]]), [(2, Down), (2, Move), (2, Up)]);
    }

    #[test]
    fn a_finger_at_the_foot_is_named_later() {
        assert_eq!(follow(&[(TOUCH_DOWN, 0, FOOT), (TOUCH_UP, 0, FOOT)]), [(FIRST, Down), (FIRST, Up)]);
        let alone = [(TOUCH_DOWN, 0, FOOT), (TOUCH_MOVE, 0, PAD), (MT_MOVE, 0, PAD), (TOUCH_MOVE, 0, FOOT), (MT_MOVE, 0, FOOT)];
        assert_eq!(follow(&alone), [(FIRST, Down), (FIRST, Move), (FIRST, Move), (FIRST, Move)]);
        let joined = [(TOUCH_DOWN, 0, FOOT), (MT_DOWN, 0, FOOT), (MT_DOWN, 1, PAD), (MT_MOVE, 1, FOOT), (MT_UP, 0, FOOT)];
        assert_eq!(follow(&joined), [(FIRST, Down), (1, Down), (1, Move), (FIRST, Up)]);
    }

    #[test]
    fn the_first_finger_leaves_the_others_alone() {
        let way = [
            (TOUCH_DOWN, 0, FOOT),
            (MT_DOWN, 0, FOOT),
            (MT_DOWN, 1, PAD),
            (TOUCH_UP, 0, FOOT),
            (TOUCH_DOWN, 0, PAD),
            (MT_UP, 0, FOOT),
            (TOUCH_MOVE, 0, FOOT),
            (MT_MOVE, 1, FOOT),
            (TOUCH_UP, 0, FOOT),
            (MT_UP, 1, FOOT),
            (TOUCH_DOWN, 0, PAD),
        ];
        let told: Vec<_> = follow(&way).into_iter().filter(|&(finger, _)| finger != 0).collect();
        assert_eq!(told, [(FIRST, Down), (1, Down), (FIRST, Up), (1, Move), (1, Up), (FIRST, Down)]);
    }

    #[test]
    fn a_finger_that_lands_as_the_first_one_lifts_comes_down() {
        // the phone reads both at once: the slot is taken again, and it only moves
        let landed = [(TOUCH_UP, 0, FOOT), (TOUCH_DOWN, 0, PAD), (MT_MOVE, 0, TOP), (MT_MOVE, 0, PAD), (MT_UP, 0, PAD)];
        let told = follow(&[&TWO[..], &landed].concat());
        assert_eq!(told, [(FIRST, Down), (1, Down), (FIRST, Up), (0, Down), (0, Move), (0, Up)]);
        // and when the other one lifts between them
        let after_both = [(TOUCH_UP, 0, FOOT), (TOUCH_DOWN, 0, PAD), (TOUCH_UP, 0, PAD), (TOUCH_DOWN, 0, TOP), (MT_MOVE, 0, TOP), (MT_UP, 1, PAD)];
        let told = follow(&[&TWO[..], &after_both].concat());
        assert_eq!(told, [(FIRST, Down), (1, Down), (FIRST, Up), (0, Down), (1, Up)]);
    }

    #[test]
    fn a_finger_alone_on_the_glass_is_told_so() {
        let mut fingers = Fingers::default();
        let mut follow = |kind, code, value| fingers.name(&Event { t_us: 0, kind, code, x: 100, y: 1500, value });
        assert_eq!(follow(TOUCH_DOWN, 0, 0), Some((FIRST, Down)));
        assert_eq!(follow(MT_DOWN, 0, 1), None);
        // the high byte is how hard it presses
        assert_eq!(follow(MT_DOWN, 1, 0x3002), Some((1, Down)));
        assert_eq!(follow(TOUCH_UP, 0, 0), Some((FIRST, Up)));
        // the second finger's lift is never reported
        assert_eq!(follow(TOUCH_DOWN, 0, 0), None);
        assert_eq!(follow(MT_DOWN, 0, 0x3001), Some((0, Alone)));
        assert_eq!(follow(MT_UP, 0, 0), Some((0, Up)));
        assert_eq!(follow(TOUCH_DOWN, 0, 0), Some((FIRST, Down)));
    }

    #[test]
    fn a_finger_stays_for_the_time_of_a_tap() {
        let (mut fingers, start) = (Fingers::default(), Instant::now());
        let mut read = |ms: u64, kinds: &[u16]| -> Vec<Touch> {
            let (now, mut out) = (start + Duration::from_millis(ms), Vec::new());
            for &kind in kinds {
                fingers.follow(&Event { t_us: 0, kind, code: 0, x: 100, y: 1500, value: 0 }, now, &mut out);
            }
            out.extend(fingers.late(now));
            out.into_iter().map(|(finger, phase, ..)| if finger == FIRST { phase } else { panic!("finger {finger}") }).collect()
        };
        // both reports of a tap at once
        assert_eq!(read(0, &[TOUCH_DOWN, MT_DOWN, TOUCH_UP]), [Down]);
        assert_eq!(read(39, &[]), []);
        assert_eq!(read(40, &[]), [Up]);
        // two taps at once, and one that lasts
        assert_eq!(read(100, &[TOUCH_DOWN, TOUCH_UP, TOUCH_DOWN, TOUCH_UP]), [Down, Up, Down]);
        assert_eq!(read(120, &[TOUCH_DOWN]), [Up, Down]);
        assert_eq!(read(160, &[TOUCH_UP]), [Up]);
        assert_eq!(read(200, &[TOUCH_DOWN, TOUCH_UP]), [Down]);
        assert_eq!(fingers.next_late(), Some(start + Duration::from_millis(240)));
    }
}
