//! The reverb: a convolution with 6.8 seconds of the decaying noise that `room` of synth-voice.js makes.
//!
//! The noise begins after 29 ms, so the sound can go through it in pieces of 1024 frames without
//! being late. What lies further back than a third of a second goes in pieces of 8192, which is much
//! less work. Each piece's work is cut into steps of similar size and spread until its result is due.
//!
//! The spectra of the noise take the phone too long to compute them all at the start. The pieces
//! that are not needed for the first third of a second are computed later: `prepare` takes one
//! each time, and while there is sound each comes, in steps as well, before it is needed.
//!
//! The instrument has next to nothing above 12 kHz (at most -69 dB, with every dial at its end), so
//! the hall leaves that out: only the lower half of each spectrum is kept and computed.
use super::fft::{quarters, quarters_mut, Complex, Fft};

const LENGTH: usize = 326_400; // 6.8 s
const SILENCE: usize = 1392; // 29 ms
const EARLY: usize = 1024;
const LATE: usize = 8192;
/// As many as give the late pieces a whole piece's time to compute them.
const EARLY_PIECES: usize = 15;
const TURN: usize = SILENCE + EARLY_PIECES * EARLY;

pub struct Hall {
    sections: [Section; 2],
    /// The response from the first piece on that is not ready.
    response: Response,
}

type Response = Box<dyn Iterator<Item = [f32; 2]> + Send>;

impl Hall {
    pub fn new() -> Hall {
        let mut response: Response = Box::new(response());
        let mut early = Section::new(EARLY, SILENCE, EARLY_PIECES);
        while early.prepare(&mut response) {}
        let mut late = Section::new(LATE, TURN, (LENGTH - TURN).div_ceil(LATE));
        late.prepare(&mut response);
        Hall { sections: [early, late], response }
    }

    /// Gets one more piece ready. Returns false when there is none left.
    pub fn prepare(&mut self) -> bool {
        self.sections[1].prepare(&mut self.response)
    }

    /// Takes in the next frames and gives the hall's answer.
    pub fn run(&mut self, left: &[f32], right: &[f32], out: [&mut [f32]; 2]) {
        let [out_left, out_right] = out;
        out_left.fill(0.0);
        out_right.fill(0.0);
        for section in &mut self.sections {
            section.run([left, right], [out_left, out_right], &mut self.response);
        }
    }

    pub fn silence(&mut self) {
        self.sections.iter_mut().for_each(Section::silence);
    }
}

fn random(seed: u32) -> u32 {
    seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223)
}

/// Scales the noise like a ConvolverNode with `normalize` does it.
const SCALE: f32 = 0.011_813_866;

/// The left and the right side of the impulse response after its silence, frame by frame: it would
/// take 2.6 MB, and new memory is slow on the phone.
fn response() -> impl Iterator<Item = [f32; 2]> {
    noise().map(|sides| sides.map(|x| x * SCALE))
}

fn noise() -> impl Iterator<Item = [f32; 2]> {
    // The right side's numbers follow the left side's.
    let right = (SILENCE..LENGTH).fold(2543, |seed, _| random(seed));
    let mut sides = [(2543, 0.0, 0.0), (right, 0.0, 0.0)];
    // The power is slow to compute, and nearly straight for 64 frames.
    let fall = |i: usize| (1.0 - i as f64 / LENGTH as f64).powf(3.4);
    let mut falls = (0.0, 0.0);
    (SILENCE..LENGTH).map(move |i| {
        if i == SILENCE || i % 64 == 0 {
            falls = (fall(i - i % 64), fall(i - i % 64 + 64));
        }
        let x = i as f64 / LENGTH as f64;
        let level = ((x - 0.004) * 124.0).min(1.0) * (falls.0 + (falls.1 - falls.0) * (i % 64) as f64 / 64.0);
        sides.each_mut().map(|(seed, dark, light)| {
            *seed = random(*seed);
            let white = *seed as f64 / 2_147_483_648.0 - 1.0;
            *dark += 0.19 * (white - *dark);
            *light += 0.64 * (white - *light);
            ((*dark + 0.32 * *light * (1.0 - x)) * level) as f32
        })
    })
}

/// A part of the response, cut into pieces of one size. The spectrum of a piece is four rows of
/// `size / 2` numbers: left re and im, right re and im.
struct Section {
    size: usize,
    first: usize,
    pieces: usize,
    /// So many of them are ready: `response` and `heard` have the room of these.
    ready: usize,
    fft: Fft,
    response: Vec<f32>,
    /// The spectra of the last `pieces` inputs, a ring, and which of them are not silent.
    heard: Vec<f32>,
    loud: Vec<bool>,
    newest: usize,
    /// The last two pieces of input.
    input: Complex,
    /// The answer that is played now, and the one that is computed.
    playing: Complex,
    next: Complex,
    frame: usize,
    step: usize,
    work: [Complex; 2],
    sum: Vec<f32>,
}

impl Section {
    /// Of `pieces` pieces, of which the first one begins at frame `first`. None is ready.
    fn new(size: usize, first: usize, pieces: usize) -> Section {
        let mut section = Section {
            size,
            first,
            pieces,
            ready: 0,
            fft: Fft::new(2 * size),
            response: Vec::with_capacity(pieces * 2 * size),
            heard: Vec::with_capacity(pieces * 2 * size),
            loud: vec![false; pieces],
            newest: pieces - 1,
            input: Complex::new(2 * size),
            playing: Complex::new(size),
            next: Complex::new(size),
            frame: 0,
            step: 0,
            work: [Complex::new(2 * size), Complex::new(2 * size)],
            sum: vec![0.0; 2 * size],
        };
        section.step = section.steps();
        section
    }

    /// The steps after a piece of input: forward, split, the products, join, and back. Then one more
    /// piece of the response is got ready, as the next input may need it.
    fn steps(&self) -> usize {
        self.answer_steps() + if self.ready < self.pieces { self.fft.steps() + 2 } else { 0 }
    }

    fn answer_steps(&self) -> usize {
        2 * self.fft.steps() + self.pieces + 2
    }

    /// Gets the next piece ready, after the steps that are not yet due. False if all were.
    fn prepare(&mut self, response: &mut Response) -> bool {
        if self.ready == self.pieces {
            return false;
        }
        if self.step == self.steps() {
            self.step = self.answer_steps();
        }
        for step in self.step..self.steps() {
            self.advance(step, response);
        }
        self.step = self.steps();
        true
    }

    /// A step of `prepare`.
    fn piece(&mut self, step: usize, response: &mut Response) {
        if step == 0 {
            let [work, _] = &mut self.work;
            work.re.fill(0.0);
            work.im.fill(0.0);
            for (i, [left, right]) in response.take(self.size).enumerate() {
                (work.re[i], work.im[i]) = (left, right);
            }
        } else if step <= self.fft.steps() {
            self.transform(step - 1);
        } else {
            // Twice the spectrum, here and in `split` of the input; and the inverse transform's size.
            let scale = 1.0 / (8 * self.size) as f32;
            let from = self.response.len();
            self.response.resize(from + 2 * self.size, 0.0);
            self.heard.resize(from + 2 * self.size, 0.0);
            split(&self.work[0], &mut self.response[from..]);
            self.response[from..].iter_mut().for_each(|x| *x *= scale);
            self.ready += 1;
        }
    }

    fn transform(&mut self, step: usize) {
        let [from, to] = &mut self.work;
        self.fft.step(step, from, to);
        self.work.swap(0, 1);
    }

    fn run(&mut self, input: [&[f32]; 2], out: [&mut [f32]; 2], response: &mut Response) {
        let (size, frames) = (self.size, input[0].len());
        let [out_left, out_right] = out;
        let slack = (self.first - size).min(size);
        let mut done = 0;
        while done < frames {
            let at = self.frame % size;
            let play = (self.frame + size - self.first % size) % size;
            if play == 0 {
                std::mem::swap(&mut self.playing, &mut self.next);
            }
            let some = (frames - done).min(size - at).min(size - play);
            for (out, from) in [(&mut *out_left, &self.playing.re), (&mut *out_right, &self.playing.im)] {
                out[done..done + some].iter_mut().zip(&from[play..play + some]).for_each(|(y, x)| *y += x);
            }
            for (to, from) in [(&mut self.input.re, input[0]), (&mut self.input.im, input[1])] {
                to[size + at..][..some].copy_from_slice(&from[done..done + some]);
            }
            done += some;
            self.frame += some;
            let since = self.frame % size;
            if since == 0 {
                self.begin();
            }
            let due = (self.steps() * since).div_ceil(slack).min(self.steps());
            while self.step < due {
                self.advance(self.step, response);
                self.step += 1;
            }
        }
    }

    /// A piece of input is complete.
    fn begin(&mut self) {
        let size = self.size;
        self.newest = (self.newest + 1) % self.pieces;
        self.loud[self.newest] = [&self.input.re, &self.input.im].into_iter().flatten().any(|x| x.abs() > 1e-8);
        self.work[0].re.copy_from_slice(&self.input.re);
        self.work[0].im.copy_from_slice(&self.input.im);
        self.input.re.copy_within(size.., 0);
        self.input.im.copy_within(size.., 0);
        self.sum.fill(0.0);
        self.step = 0;
    }

    fn advance(&mut self, step: usize, response: &mut Response) {
        let (size, transform, pieces) = (self.size, self.fft.steps(), self.pieces);
        let quiet = !self.loud.contains(&true);
        if step >= self.answer_steps() {
            self.piece(step - self.answer_steps(), response);
        } else if step < transform {
            if self.loud[self.newest] {
                self.transform(step);
            }
        } else if step == transform {
            if self.loud[self.newest] {
                split(&self.work[0], &mut self.heard[self.newest * 2 * size..][..2 * size]);
            }
        } else if step <= transform + pieces {
            let piece = step - transform - 1;
            let heard = (self.newest + pieces - piece) % pieces;
            if self.loud[heard] {
                multiply(&self.heard[heard * 2 * size..][..2 * size], &self.response[piece * 2 * size..][..2 * size], &mut self.sum);
            }
        } else if quiet {
            self.next.re.fill(0.0);
            self.next.im.fill(0.0);
        } else if step == transform + pieces + 1 {
            join(&self.sum, &mut self.work[0]);
        } else {
            self.transform(step - transform - pieces - 2);
            if step + 1 == self.answer_steps() {
                // The parts are swapped, see `join`. The first half is not a part of the answer.
                self.next.re.copy_from_slice(&self.work[0].im[size..]);
                self.next.im.copy_from_slice(&self.work[0].re[size..]);
            }
        }
    }

    fn silence(&mut self) {
        self.loud.fill(false);
        for buffer in [&mut self.input, &mut self.playing, &mut self.next] {
            buffer.re.fill(0.0);
            buffer.im.fill(0.0);
        }
    }
}

/// Twice the lower halves of the spectra of two real signals, from the one of `left + i right`.
fn split(both: &Complex, spectra: &mut [f32]) {
    let [left_re, left_im, right_re, right_im] = quarters_mut(spectra);
    let (bins, all) = (left_re.len(), both.re.len());
    (left_re[0], left_im[0]) = (2.0 * both.re[0], 0.0);
    (right_re[0], right_im[0]) = (2.0 * both.im[0], 0.0);
    for k in 1..bins {
        let (re, im, other_re, other_im) = (both.re[k], both.im[k], both.re[all - k], both.im[all - k]);
        (left_re[k], left_im[k]) = (re + other_re, im - other_im);
        (right_re[k], right_im[k]) = (im + other_im, other_re - re);
    }
}

/// The reverse of `split`, with the real and the imaginary part swapped for an inverse transform.
fn join(spectra: &[f32], both: &mut Complex) {
    let [left_re, left_im, right_re, right_im] = quarters(spectra);
    let (bins, all) = (left_re.len(), both.re.len());
    both.re.fill(0.0);
    both.im.fill(0.0);
    (both.re[0], both.im[0]) = (right_re[0], left_re[0]);
    for k in 1..bins {
        (both.im[k], both.re[k]) = (left_re[k] - right_im[k], left_im[k] + right_re[k]);
        (both.im[all - k], both.re[all - k]) = (left_re[k] + right_im[k], right_re[k] - left_im[k]);
    }
}

/// Adds the products of two pairs of spectra to a third.
fn multiply(a: &[f32], b: &[f32], sum: &mut [f32]) {
    let ([a0, a1, a2, a3], [b0, b1, b2, b3], [s0, s1, s2, s3]) = (quarters(a), quarters(b), quarters_mut(sum));
    for (a_re, a_im, b_re, b_im, re, im) in [(a0, a1, b0, b1, s0, s1), (a2, a3, b2, b3, s2, s3)] {
        // Slices of one length: the compiler needs no checks inside and computes four at a time.
        let row = re.len();
        let (a_re, a_im, b_re, b_im, im) = (&a_re[..row], &a_im[..row], &b_re[..row], &b_im[..row], &mut im[..row]);
        for k in 0..row {
            re[k] += a_re[k] * b_re[k] - a_im[k] * b_im[k];
            im[k] += a_re[k] * b_im[k] + a_im[k] * b_re[k];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::RATE;

    #[test]
    fn the_noise_is_normalized() {
        let power: f64 = noise().flatten().map(|x| x as f64 * x as f64).sum();
        let scale = 0.00125 * 44100.0 / RATE as f64 / (power / (2 * LENGTH) as f64).sqrt();
        assert_eq!(SCALE, scale as f32);
    }

    /// All ready before the first sound, some of it in its pauses, or all of it only when it is due.
    #[test]
    fn it_sounds_the_same_whenever_it_was_got_ready() {
        let sound = |rest: usize| {
            let mut hall = Hall::new();
            let mut out = vec![[0.0; 100]; 2];
            while rest == 0 && hall.prepare() {}
            let mut all = Vec::new();
            for n in 0..3400 {
                let input: [f32; 100] = std::array::from_fn(|i| if n < 3000 { (i * n % 97) as f32 / 97.0 - 0.5 } else { 0.0 });
                let [left, right] = &mut out[..] else { unreachable!() };
                hall.run(&input, &input, [left, right]);
                all.extend(out.iter().flatten().map(|x| x.to_bits()));
                if n % rest.max(1) == 0 {
                    hall.prepare();
                }
            }
            all
        };
        let ready = sound(0);
        assert!(ready == sound(150));
        assert!(ready == sound(usize::MAX));
    }

    /// A hall that is wrong anywhere, late or early, is not this close to the definition.
    #[test]
    fn it_is_the_convolution() {
        // A short sound without anything above 12 kHz, different on both sides.
        let sound = |i: usize| -> [f32; 2] {
            let x = i as f32 / 3000.0;
            let swell = if x < 1.0 { (x * std::f32::consts::PI).sin().powi(2) } else { 0.0 };
            [0.06, 0.171].map(|step| swell * (step * i as f32).sin())
        };
        let mut hall = Hall::new();
        let mut out = Vec::new();
        for (n, frames) in [64, 1, 63, 100, 28].into_iter().cycle().take(6000).enumerate() {
            let from = out.len();
            let input: Vec<[f32; 2]> = (from..from + frames).map(sound).collect();
            let (left, right): (Vec<f32>, Vec<f32>) = input.iter().map(|x| (x[0], x[1])).unzip();
            let (mut a, mut b) = (vec![n as f32; frames], vec![0.0; frames]);
            hall.run(&left, &right, [&mut a, &mut b]);
            out.extend(a.into_iter().zip(b));
        }
        let response: Vec<[f32; 2]> = std::iter::repeat_n([0.0; 2], SILENCE).chain(response()).collect();
        assert!(out.len() > LENGTH - 20_000);
        // Piece by piece, because the last ones are very quiet.
        for piece in 0..out.len() / LATE {
            let (mut power, mut error) = (0.0, 0.0);
            for at in (piece * LATE..(piece + 1) * LATE).step_by(331) {
                let mut sum = [0.0; 2];
                for i in 0..3000.min(at + 1) {
                    let (x, y) = (sound(i), response[at - i]);
                    (0..2).for_each(|side| sum[side] += (x[side] * y[side]) as f64);
                }
                power += sum[0] * sum[0] + sum[1] * sum[1];
                error += (sum[0] - out[at].0 as f64).powi(2) + (sum[1] - out[at].1 as f64).powi(2);
            }
            assert!(error < 1e-4 * power, "{piece}: {}", error / power);
        }
    }
}
