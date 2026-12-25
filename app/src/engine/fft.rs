//! A complex Fourier transform in separate steps, so that a large one can be spread over time.
use std::f64::consts::PI;

/// Complex numbers: the real parts and the imaginary parts.
#[derive(Clone)]
pub struct Complex {
    pub re: Vec<f32>,
    pub im: Vec<f32>,
}

impl Complex {
    pub fn new(size: usize) -> Complex {
        Complex { re: vec![0.0; size], im: vec![0.0; size] }
    }
}

/// Stockham's form: each step reads one buffer and writes another, and the last one leaves the
/// result in order. All steps are of radix 4, but for a last one of radix 2 if the size needs it.
pub struct Fft {
    size: usize,
    /// For each step of radix 4: the powers 1, 2 and 3 of its turns, each as re and im.
    turns: Vec<[Vec<f32>; 6]>,
}

impl Fft {
    pub fn new(size: usize) -> Fft {
        let mut turns = Vec::new();
        let mut n = size;
        while n >= 4 {
            turns.push(std::array::from_fn(|k| {
                let angle = |p: usize| -2.0 * PI * (p * (k / 2 + 1)) as f64 / n as f64;
                (0..n / 4).map(|p| if k % 2 == 0 { angle(p).cos() } else { angle(p).sin() } as f32).collect()
            }));
            n /= 4;
        }
        Fft { size, turns }
    }

    pub fn steps(&self) -> usize {
        self.size.ilog2().div_ceil(2) as usize
    }

    pub fn step(&self, step: usize, from: &Complex, to: &mut Complex) {
        let (from_re, from_im) = (&from.re[..self.size], &from.im[..self.size]);
        let (to_re, to_im) = (&mut to.re[..self.size], &mut to.im[..self.size]);
        let Some(turns) = self.turns.get(step) else {
            halves(from_re, to_re);
            return halves(from_im, to_im);
        };
        let pass = [first, pass::<4>, pass::<16>, pass::<64>, pass::<256>, pass::<1024>, pass::<4096>][step];
        pass(turns, from_re, from_im, to_re, to_im);
    }
}

/// The first step: neighbours have different turns, and their results lie four apart.
fn first(turns: &[Vec<f32>; 6], from_re: &[f32], from_im: &[f32], to_re: &mut [f32], to_im: &mut [f32]) {
    let ([ar, br, cr, dr], [ai, bi, ci, di]) = (quarters(from_re), quarters(from_im));
    let [w1r, w1i, w2r, w2i, w3r, w3i] = turns.each_ref().map(|w| &w[..ar.len()]);
    let (to_re, to_im) = (to_re.as_chunks_mut::<4>().0, to_im.as_chunks_mut::<4>().0);
    for (p, (re, im)) in to_re.iter_mut().zip(to_im).enumerate() {
        let y = butterfly([ar[p], ai[p], br[p], bi[p], cr[p], ci[p], dr[p], di[p]]);
        (re[0], im[0]) = y[0];
        (re[1], im[1]) = turn(y[1], w1r[p], w1i[p]);
        (re[2], im[2]) = turn(y[2], w2r[p], w2i[p]);
        (re[3], im[3]) = turn(y[3], w3r[p], w3i[p]);
    }
}

/// A later step, in which so many neighbours have the same turns.
fn pass<const SAME: usize>(turns: &[Vec<f32>; 6], from_re: &[f32], from_im: &[f32], to_re: &mut [f32], to_im: &mut [f32]) {
    let ([ar, br, cr, dr], [ai, bi, ci, di]) = (quarters(from_re), quarters(from_im));
    let from = [ar, ai, br, bi, cr, ci, dr, di].map(|x| x.as_chunks::<SAME>().0);
    let [to_re, to_im] = [to_re, to_im].map(|x| x.as_chunks_mut::<SAME>().0.as_chunks_mut::<4>().0);
    for (p, ([r0, r1, r2, r3], [i0, i1, i2, i3])) in to_re.iter_mut().zip(to_im).enumerate() {
        let [ar, ai, br, bi, cr, ci, dr, di] = from.map(|x| &x[p]);
        let [w1r, w1i, w2r, w2i, w3r, w3i] = turns.each_ref().map(|w| w[p]);
        for q in 0..SAME {
            let y = butterfly([ar[q], ai[q], br[q], bi[q], cr[q], ci[q], dr[q], di[q]]);
            (r0[q], i0[q]) = y[0];
            (r1[q], i1[q]) = turn(y[1], w1r, w1i);
            (r2[q], i2[q]) = turn(y[2], w2r, w2i);
            (r3[q], i3[q]) = turn(y[3], w3r, w3i);
        }
    }
}

#[inline(always)]
fn butterfly([ar, ai, br, bi, cr, ci, dr, di]: [f32; 8]) -> [(f32, f32); 4] {
    let (sr, si, tr, ti) = (ar + cr, ai + ci, ar - cr, ai - ci);
    let (ur, ui, vr, vi) = (br + dr, bi + di, br - dr, bi - di);
    [(sr + ur, si + ui), (tr + vi, ti - vr), (sr - ur, si - ui), (tr - vi, ti + vr)]
}

#[inline(always)]
fn turn((re, im): (f32, f32), wr: f32, wi: f32) -> (f32, f32) {
    (re * wr - im * wi, re * wi + im * wr)
}

fn halves(from: &[f32], to: &mut [f32]) {
    let half = from.len() / 2;
    let ((a, b), (sum, difference)) = (from.split_at(half), to.split_at_mut(half));
    for i in 0..half {
        (sum[i], difference[i]) = (a[i] + b[i], a[i] - b[i]);
    }
}

pub fn quarters(x: &[f32]) -> [&[f32]; 4] {
    let quarter = x.len() / 4;
    std::array::from_fn(|i| &x[i * quarter..][..quarter])
}

pub fn quarters_mut(x: &mut [f32]) -> [&mut [f32]; 4] {
    let quarter = x.len() / 4;
    let (a, x) = x.split_at_mut(quarter);
    let (b, x) = x.split_at_mut(quarter);
    let (c, d) = x.split_at_mut(quarter);
    [a, b, c, d]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transform(fft: &Fft, x: &mut Complex) {
        let mut y = x.clone();
        for step in 0..fft.steps() {
            fft.step(step, x, &mut y);
            std::mem::swap(x, &mut y);
        }
    }

    #[test]
    fn matches_the_definition_and_inverts() {
        for size in [64, 128, 2048] {
            let fft = Fft::new(size);
            let mut x = Complex::new(size);
            for i in 0..size {
                (x.re[i], x.im[i]) = ((i * i % 13) as f32 - 6.0, (i * 7 % 11) as f32 - 5.0);
            }
            let given = x.clone();
            transform(&fft, &mut x);
            for k in (0..size).step_by(size / 64) {
                let (mut re, mut im) = (0.0, 0.0);
                for i in 0..size {
                    let (s, c) = (-2.0 * PI * (i * k % size) as f64 / size as f64).sin_cos();
                    re += given.re[i] as f64 * c - given.im[i] as f64 * s;
                    im += given.re[i] as f64 * s + given.im[i] as f64 * c;
                }
                assert!((x.re[k] as f64 - re).abs() < 3e-3 && (x.im[k] as f64 - im).abs() < 3e-3, "{size} {k}");
            }
            // With the parts swapped, before and after, it is the inverse transform.
            std::mem::swap(&mut x.re, &mut x.im);
            transform(&fft, &mut x);
            std::mem::swap(&mut x.re, &mut x.im);
            for i in 0..size {
                assert!((x.re[i] / size as f32 - given.re[i]).abs() < 1e-5 && (x.im[i] / size as f32 - given.im[i]).abs() < 1e-5);
            }
        }
    }
}
