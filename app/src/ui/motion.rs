//! CSS transitions: values on their way from one to another along a `cubic-bezier`.
use violet::{mix, Color};

#[derive(Clone, Copy)]
pub struct Curve(pub f32, pub f32, pub f32, pub f32);

pub const EASE: Curve = Curve(0.25, 0.1, 0.25, 1.0);
pub const EASE_OUT: Curve = Curve(0.0, 0.0, 0.58, 1.0);

impl Curve {
    /// How much of the way is done after the share `x` of the time.
    fn at(&self, x: f32) -> f32 {
        if x <= 0.0 || x >= 1.0 {
            return x.clamp(0.0, 1.0);
        }
        let bezier = |a: f32, b: f32, t: f32| ((1.0 + 3.0 * (a - b)) * t + 3.0 * (b - 2.0 * a)) * t * t + 3.0 * a * t;
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..16 {
            let t = (low + high) / 2.0;
            if bezier(self.0, self.2, t) < x { low = t } else { high = t }
        }
        bezier(self.1, self.3, low)
    }
}

/// A number on its way.
#[derive(Clone, Copy)]
pub struct Glide {
    from: f32,
    to: f32,
    began: f64,
    seconds: f64,
    curve: Curve,
}

impl Glide {
    pub fn new(at: f32, seconds: f64, curve: Curve) -> Glide {
        Glide { from: at, to: at, began: f64::MIN, seconds, curve }
    }

    /// Goes to `to` from wherever it is now, unless it is on its way there.
    pub fn aim(&mut self, to: f32, now: f64) {
        if to != self.to {
            *self = Glide { from: self.at(now), to, began: now, ..*self };
        }
    }

    /// Is at once where it goes.
    pub fn settle(&mut self) {
        self.from = self.to;
    }

    pub fn at(&self, now: f64) -> f32 {
        self.from + (self.to - self.from) * self.curve.at(((now - self.began) / self.seconds) as f32)
    }

    pub fn moving(&self, now: f64) -> bool {
        self.from != self.to && now < self.began + self.seconds
    }
}

/// The colours of a button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dress {
    pub ground: Color,
    pub ink: Color,
}

/// Colours on their way.
#[derive(Clone, Copy)]
pub struct Fade {
    from: Dress,
    to: Dress,
    way: Glide,
}

impl Fade {
    pub fn new(dress: Dress) -> Fade {
        Fade { from: dress, to: dress, way: Glide::new(1.0, 0.0, EASE) }
    }

    /// Changes to `to` within `seconds`.
    pub fn aim(&mut self, to: Dress, seconds: f64, now: f64) {
        if to != self.to {
            let way = Glide { from: 0.0, to: 1.0, began: now, seconds, curve: EASE };
            *self = Fade { from: self.at(now), to, way };
        }
    }

    pub fn settle(&mut self) {
        self.from = self.to;
    }

    pub fn at(&self, now: f64) -> Dress {
        let t = self.way.at(now);
        Dress { ground: mix(self.from.ground, self.to.ground, t), ink: mix(self.from.ink, self.to.ink, t) }
    }

    pub fn moving(&self, now: f64) -> bool {
        self.from != self.to && self.way.moving(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_curve_is_the_browsers() {
        // values of the CSS `ease` as browsers compute them
        for (x, y) in [(0.25, 0.4085), (0.5, 0.8024), (0.75, 0.9605)] {
            assert!((EASE.at(x) - y).abs() < 1e-3, "{x}: {}", EASE.at(x));
        }
        // the dial's goes past its end and comes back
        let dial = Curve(0.18, 1.37, 0.34, 1.0);
        assert!((1..100).any(|i| dial.at(i as f32 / 100.0) > 1.0) && dial.at(1.0) == 1.0);
    }

    #[test]
    fn a_glide_turns_round_from_where_it_is() {
        let mut glide = Glide::new(0.0, 1.0, EASE);
        assert!(!glide.moving(0.0));
        glide.aim(10.0, 5.0);
        let half = glide.at(5.5);
        assert!(half > 0.0 && half < 10.0 && glide.moving(5.5));
        glide.aim(0.0, 5.5);
        assert_eq!(glide.at(5.5), half);
        assert_eq!(glide.at(6.5), 0.0);
        assert!(!glide.moving(6.5));
    }
}
