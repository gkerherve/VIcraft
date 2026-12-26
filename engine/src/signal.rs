//! Signal processing.
use rustfft::{FftPlanner, num_complex::Complex};
use std::f64::consts::{PI, SQRT_2};

/// Single-sided amplitude spectrum: a sine of amplitude A that fits whole
/// periods gives a peak of height A.
pub fn spectrum(v: &[f64], rate: f64) -> (Vec<f64>, Vec<f64>) {
    let n = v.len();
    if n == 0 {
        return (vec![], vec![]);
    }
    let mut c: Vec<Complex<f64>> = v.iter().map(|&x| Complex::new(x, 0.0)).collect();
    FftPlanner::new().plan_fft_forward(n).process(&mut c);
    (0..=n / 2).map(|k| {
        // The bins at 0 Hz and at half the rate have no twin.
        let twice = if k == 0 || 2 * k == n { 1.0 } else { 2.0 };
        (k as f64 * rate / n as f64, twice * c[k].norm() / n as f64)
    }).unzip()
}

/// Each sample becomes the mean of those around it; fewer at the ends.
pub fn smooth(v: &[f64], width: usize) -> Vec<f64> {
    let half = width / 2;
    let mut sums = Vec::with_capacity(v.len() + 1);
    sums.push(0.0);
    for x in v {
        sums.push(sums[sums.len() - 1] + x);
    }
    (0..v.len()).map(|k| {
        let (a, b) = (k.saturating_sub(half), (k + half + 1).min(v.len()));
        (sums[b] - sums[a]) / (b - a) as f64
    }).collect()
}

/// Second order; `cutoff` as a fraction of the sampling rate. NaN if that is
/// not between 0 and one half.
pub fn butterworth(v: &[f64], cutoff: f64, high: bool) -> Vec<f64> {
    if !(cutoff > 0.0 && cutoff < 0.5) {
        return vec![f64::NAN; v.len()];
    }
    let k = (PI * cutoff).tan();
    let norm = 1.0 / (1.0 + SQRT_2 * k + k * k);
    let (b0, b1) = if high { (norm, -2.0 * norm) } else { (k * k * norm, 2.0 * k * k * norm) };
    let (a1, a2) = (2.0 * (k * k - 1.0) * norm, (1.0 - SQRT_2 * k + k * k) * norm);
    let (mut z1, mut z2) = (0.0, 0.0);
    v.iter().map(|&x| {
        let y = b0 * x + z1;
        z1 = b1 * x - a1 * y + z2;
        z2 = b0 * x - a2 * y;
        y
    }).collect()
}

pub fn derivative(v: &[f64], dt: f64) -> Vec<f64> {
    let n = v.len();
    if n < 2 {
        return vec![0.0; n];
    }
    (0..n).map(|k| {
        let (a, b) = (k.saturating_sub(1), (k + 1).min(n - 1));
        (v[b] - v[a]) / ((b - a) as f64 * dt)
    }).collect()
}

/// Running trapezium sum, from 0.
pub fn integral(v: &[f64], dt: f64) -> Vec<f64> {
    let mut sum = 0.0;
    (0..v.len()).map(|k| {
        if k > 0 {
            sum += (v[k - 1] + v[k]) / 2.0 * dt;
        }
        sum
    }).collect()
}

/// Least squares: slope and intercept.
pub fn line(x: &[f64], y: &[f64]) -> (f64, f64) {
    let n = x.len().min(y.len());
    let mean = |v: &[f64]| v[..n].iter().sum::<f64>() / n as f64;
    let (mx, my) = (mean(x), mean(y));
    let sxy: f64 = (0..n).map(|k| (x[k] - mx) * (y[k] - my)).sum();
    let sxx: f64 = x[..n].iter().map(|x| (x - mx) * (x - mx)).sum();
    let m = sxy / sxx;
    (m, my - m * mx)
}

/// Tops above the threshold, each the highest point for `width` samples to
/// either side, so that noise on a peak does not count as more peaks. A flat
/// top counts once, at its start.
pub fn peaks(v: &[f64], threshold: f64, width: usize) -> Vec<usize> {
    let mut out: Vec<usize> = vec![];
    let mut rise = None;
    for k in 1..v.len() {
        if v[k] > v[k - 1] {
            rise = Some(k);
        } else if v[k] < v[k - 1] {
            let Some(r) = rise.take().filter(|&r| v[r] > threshold) else { continue };
            let around = &v[r.saturating_sub(width)..r.saturating_add(width).saturating_add(1).min(v.len())];
            // Of two equal tops close together, the first.
            let twin = out.last().is_some_and(|&p| r - p <= width && v[p] == v[r]);
            if !twin && around.iter().all(|&a| !(a > v[r])) {
                out.push(r);
            }
        }
    }
    out
}

pub fn histogram(v: &[f64], bins: usize) -> (Vec<f64>, Vec<f64>) {
    let lo = v.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if !(lo.is_finite() && hi.is_finite()) {
        return (vec![], vec![]);
    }
    let w = if hi > lo { (hi - lo) / bins as f64 } else { 1.0 };
    let mut n = vec![0.0; bins];
    for x in v.iter().filter(|x| x.is_finite()) {
        n[(((x - lo) / w) as usize).min(bins - 1)] += 1.0;
    }
    ((0..bins).map(|k| lo + (k as f64 + 0.5) * w).collect(), n)
}

/// Mean, sample standard deviation and median; what is not a number is left out.
pub fn stats(v: &[f64]) -> (f64, f64, f64) {
    let mut v: Vec<f64> = v.iter().copied().filter(|x| !x.is_nan()).collect();
    v.sort_by(f64::total_cmp);
    let n = v.len();
    let mean = v.iter().sum::<f64>() / n as f64;
    if n == 0 {
        return (f64::NAN, f64::NAN, f64::NAN);
    }
    let sd = if n > 1 { (v.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / (n - 1) as f64).sqrt() } else { 0.0 };
    (mean, sd, (v[(n - 1) / 2] + v[n / 2]) / 2.0)
}
