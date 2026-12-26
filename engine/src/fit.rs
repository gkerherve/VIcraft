//! Finds the peaks in a spectrum and fits them, all together, by least
//! squares (Levenberg-Marquardt).
use std::f64::consts::{LN_2, PI};

/// Shapes: 0 Gaussian, 1 Lorentzian, 2 pseudo-Voigt (a mix of the two).
/// Backgrounds: 0 none, 1 constant, 2 straight line, 3 Shirley.
#[derive(Clone, Copy, Debug)]
pub struct Ask {
    pub shape: i32,
    pub background: i32,
    /// How many peaks; 0 finds out.
    pub count: usize,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Peak {
    pub at: f64,
    /// Standard error of the position.
    pub off: f64,
    pub height: f64,
    /// Full width at half the height.
    pub width: f64,
    pub area: f64,
    mix: f64,
}

/// `fit` and `background` have a value for each point given; NaN where the
/// point itself is not a number.
#[derive(Debug, Default)]
pub struct Fitted {
    pub peaks: Vec<Peak>,
    pub fit: Vec<f64>,
    pub background: Vec<f64>,
    /// Each peak alone, without the background.
    pub parts: Vec<Vec<f64>>,
    pub r2: f64,
}

const MOST: usize = 24;

/// The shape at `u` widths from its middle, and what its slopes are made of.
fn shape(u: f64, mix: f64) -> (f64, f64, f64) {
    let (l, g) = (1.0 / (1.0 + 4.0 * u * u), (-4.0 * LN_2 * u * u).exp());
    (mix * l + (1.0 - mix) * g, 8.0 * u * (mix * l * l + (1.0 - mix) * g * LN_2), l - g)
}

/// Solves a x = b for a symmetric matrix; None if it cannot.
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for k in 0..n {
        let p = (k..n).max_by(|&i, &j| a[i][k].abs().total_cmp(&a[j][k].abs()))?;
        if !(a[p][k].abs() > 1e-300) {
            return None;
        }
        a.swap(k, p);
        b.swap(k, p);
        for i in k + 1..n {
            let f = a[i][k] / a[k][k];
            if f != 0.0 {
                let (up, down) = a.split_at_mut(i);
                for (x, y) in down[0][k..].iter_mut().zip(&up[k][k..]) {
                    *x -= f * y;
                }
                b[i] -= f * b[k];
            }
        }
    }
    for k in (0..n).rev() {
        let s: f64 = (k + 1..n).map(|j| a[k][j] * b[j]).sum();
        b[k] = (b[k] - s) / a[k][k];
    }
    b.iter().all(|v| v.is_finite()).then_some(b)
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

/// Rises by what lies above it on one side, from the level of one end to
/// that of the other.
fn shirley(x: &[f64], y: &[f64], left: f64, right: f64) -> Vec<f64> {
    let n = x.len();
    let mut b: Vec<f64> = (0..n).map(|k| left + (right - left) * k as f64 / (n - 1) as f64).collect();
    for _ in 0..50 {
        // The area above the background, from each point to the right end.
        let mut sum = vec![0.0; n];
        for k in (0..n - 1).rev() {
            sum[k] = sum[k + 1] + (y[k] - b[k] + y[k + 1] - b[k + 1]) / 2.0 * (x[k + 1] - x[k]);
        }
        if !(sum[0].abs() > 0.0) {
            break;
        }
        let new: Vec<f64> = sum.iter().map(|s| right + (left - right) * s / sum[0]).collect();
        let moved = new.iter().zip(&b).map(|(p, q)| (p - q).abs()).fold(0.0, f64::max);
        b = new;
        if moved <= 1e-6 * (left - right).abs() {
            break;
        }
    }
    b
}

/// Tops of `v` with how far each stands out, the best first.
fn tops(v: &[f64]) -> Vec<(usize, f64)> {
    let mut out: Vec<(usize, f64)> = crate::signal::peaks(v, f64::NEG_INFINITY, 1).into_iter().map(|k| {
        // Down to the lowest point on the way to anything higher, on both
        // sides; the shallower way counts.
        let side = |way: &mut dyn Iterator<Item = &f64>| {
            let mut low = v[k];
            for &q in way {
                if q > v[k] { return low }
                low = low.min(q);
            }
            low
        };
        (k, v[k] - side(&mut v[..k].iter().rev()).max(side(&mut v[k + 1..].iter())))
    }).collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1));
    out
}

struct Model<'a> {
    x: &'a [f64],
    y: &'a [f64],
    peaks: usize,
    /// Pseudo-Voigt: a mix to fit for each peak.
    mixed: bool,
    lorentz: bool,
    /// Terms of the background: 0, 1 or 2.
    back: usize,
}
impl Model<'_> {
    fn each(&self) -> usize {
        3 + self.mixed as usize
    }
    fn mix(&self, p: &[f64], k: usize) -> f64 {
        if self.mixed { p[k * 4 + 3] } else { self.lorentz as u8 as f64 }
    }
    fn middle(&self) -> f64 {
        (self.x[0] + self.x[self.x.len() - 1]) / 2.0
    }
    fn at(&self, p: &[f64], x: f64) -> f64 {
        let e = self.each();
        let sum: f64 = (0..self.peaks).map(|k| p[k * e] * shape((x - p[k * e + 1]) / p[k * e + 2], self.mix(p, k)).0).sum();
        sum + self.base(p, x)
    }
    fn base(&self, p: &[f64], x: f64) -> f64 {
        let b = &p[self.peaks * self.each()..];
        b.first().unwrap_or(&0.0) + b.get(1).map_or(0.0, |s| s * (x - self.middle()))
    }
    fn miss(&self, p: &[f64]) -> f64 {
        self.x.iter().zip(self.y).map(|(&x, y)| (y - self.at(p, x)).powi(2)).sum()
    }
    /// The normal equations.
    fn slopes(&self, p: &[f64]) -> (Vec<Vec<f64>>, Vec<f64>) {
        let (e, n) = (self.each(), p.len());
        let (mut a, mut b, mut row) = (vec![vec![0.0; n]; n], vec![0.0; n], vec![0.0; n]);
        for (&x, y) in self.x.iter().zip(self.y) {
            let mut fit = self.base(p, x);
            for k in 0..self.peaks {
                let (h, w, u) = (p[k * e], p[k * e + 2], (x - p[k * e + 1]) / p[k * e + 2]);
                let (s, d, m) = shape(u, self.mix(p, k));
                fit += h * s;
                row[k * e] = s;
                row[k * e + 1] = h * d / w;
                row[k * e + 2] = h * d * u / w;
                if self.mixed {
                    row[k * e + 3] = h * m;
                }
            }
            let t = self.peaks * e;
            if self.back > 0 { row[t] = 1.0 }
            if self.back > 1 { row[t + 1] = x - self.middle() }
            for i in (0..n).filter(|&i| row[i] != 0.0) {
                for j in 0..=i {
                    a[i][j] += row[i] * row[j];
                }
                b[i] += row[i] * (y - fit);
            }
        }
        for i in 0..n {
            for j in 0..i {
                a[j][i] = a[i][j];
            }
        }
        (a, b)
    }
    /// Keeps to what a peak can be.
    fn tame(&self, p: &mut [f64], fine: f64) {
        let (lo, hi, e) = (self.x[0], self.x[self.x.len() - 1], self.each());
        for q in p[..self.peaks * e].chunks_mut(e) {
            q[0] = q[0].max(0.0);
            q[1] = q[1].clamp(lo, hi);
            q[2] = q[2].abs().clamp(fine, 2.0 * (hi - lo));
            if self.mixed { q[3] = q[3].clamp(0.0, 1.0) }
        }
    }
    fn run(&self, p: &mut Vec<f64>, fine: f64) {
        let (mut miss, mut damp) = (self.miss(p), 1e-3);
        for _ in 0..80 {
            let (a, b) = self.slopes(p);
            let mut better = false;
            for _ in 0..12 {
                let mut m = a.clone();
                for (k, r) in m.iter_mut().enumerate() {
                    r[k] += damp * r[k] + 1e-12 * (1.0 + a[k][k]);
                }
                if let Some(step) = solve(m, b.clone()) {
                    let mut q: Vec<f64> = p.iter().zip(&step).map(|(p, s)| p + s).collect();
                    self.tame(&mut q, fine);
                    let now = self.miss(&q);
                    if now < miss {
                        let done = miss - now <= 1e-9 * miss;
                        (*p, miss, damp) = (q, now, (damp * 0.2).max(1e-12));
                        better = !done;
                        break;
                    }
                }
                damp *= 6.0;
            }
            if !better {
                break;
            }
        }
    }
}

pub fn peaks(xs: &[f64], ys: &[f64], ask: Ask) -> Fitted {
    let all = xs.len().min(ys.len());
    let mut order: Vec<usize> = (0..all).filter(|&k| xs[k].is_finite() && ys[k].is_finite()).collect();
    order.sort_by(|&a, &b| xs[a].total_cmp(&xs[b]));
    let (x, y): (Vec<f64>, Vec<f64>) = order.iter().map(|&k| (xs[k], ys[k])).unzip();
    let n = x.len();
    let blank = || vec![f64::NAN; all];
    if n < 5 || !(x[n - 1] > x[0]) {
        return Fitted { fit: blank(), background: blank(), r2: f64::NAN, ..Default::default() };
    }
    // The levels at the two ends.
    let few = (n / 30).max(1);
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let (left, right) = (mean(&y[..few]), mean(&y[n - few..]));
    let fixed = if ask.background == 3 { shirley(&x, &y, left, right) } else { vec![0.0; n] };
    let over: Vec<f64> = y.iter().zip(&fixed).map(|(y, b)| y - b).collect();
    let back = match ask.background { 1 => 1, 2 => 2, _ => 0 };
    let guess = |k: usize| match back {
        1 => left.min(right),
        2 => left + (right - left) * (x[k] - x[0]) / (x[n - 1] - x[0]),
        _ => 0.0,
    };
    let bare: Vec<f64> = (0..n).map(|k| over[k] - guess(k)).collect();

    // Where the peaks are, on a smoothed copy, above what chance gives.
    let wide = (n / 80).clamp(1, 12) * 2 + 1;
    let soft = crate::signal::smooth(&bare, wide);
    let noise = median(y.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).collect()) / 0.6745 / 6f64.sqrt() / (wide as f64).sqrt();
    let top = soft.iter().copied().fold(0.0, f64::max);
    let found: Vec<usize> = tops(&soft).into_iter().filter(|t| t.1 > (6.0 * noise).max(0.03 * top)).map(|t| t.0).take(if ask.count > 0 { ask.count.min(MOST) } else { MOST }).collect();
    let fine = (x[n - 1] - x[0]) / (n - 1) as f64;
    let (mixed, lorentz) = (ask.shape == 2, ask.shape == 1);
    // Half its height away on the steeper side: a neighbour lifts the other.
    let start = |v: &[f64], k: usize| {
        let half = v[k] / 2.0;
        let a = (0..k).rev().find(|&j| v[j] < half).map(|j| x[k] - x[j]);
        let b = (k + 1..n).find(|&j| v[j] < half).map(|j| x[j] - x[k]);
        let w = 2.0 * a.unwrap_or(f64::INFINITY).min(b.unwrap_or(f64::INFINITY));
        let w = if w.is_finite() { w } else { (x[n - 1] - x[0]) / 4.0 };
        let mut p = vec![v[k].max(0.0), x[k], w.max(2.0 * fine)];
        if mixed { p.push(0.3) }
        p
    };
    let ends = |p: &mut Vec<f64>| {
        if back == 1 { p.push(guess(0)) }
        if back == 2 { p.extend([(left + right) / 2.0, (right - left) / (x[n - 1] - x[0])]) }
    };
    let mut p: Vec<f64> = found.iter().flat_map(|&k| start(&soft, k)).collect();
    ends(&mut p);
    let mut m = Model { x: &x, y: &over, peaks: found.len(), mixed, lorentz, back };
    m.run(&mut p, fine);
    // More were asked for than stand out: where the fit misses the most.
    while m.peaks < ask.count.min(MOST) {
        let rest = crate::signal::smooth(&(0..n).map(|k| over[k] - m.at(&p, x[k])).collect::<Vec<_>>(), wide);
        let k = (0..n).max_by(|&a, &b| rest[a].total_cmp(&rest[b])).unwrap();
        let tail = p.split_off(m.peaks * m.each());
        p.extend(start(&rest, k));
        p.extend(tail);
        m.peaks += 1;
        m.run(&mut p, fine);
    }

    let e = m.each();
    let miss = m.miss(&p);
    let (a, _) = m.slopes(&p);
    let spread = miss / (n.saturating_sub(p.len()).max(1)) as f64;
    let mut out: Vec<Peak> = (0..m.peaks).map(|k| {
        let q = &p[k * e..(k + 1) * e];
        let mix = m.mix(&p, k);
        let mut one = vec![0.0; p.len()];
        one[k * e + 1] = 1.0;
        let off = solve(a.clone(), one).map_or(f64::NAN, |s| (s[k * e + 1] * spread).sqrt());
        Peak { at: q[1], off, height: q[0], width: q[2], area: q[0] * q[2] * (mix * PI / 2.0 + (1.0 - mix) * (PI / LN_2).sqrt() / 2.0), mix }
    }).collect();
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    // Back in the order the points came in.
    let put = |f: &dyn Fn(usize) -> f64| {
        let mut v = blank();
        for (j, &k) in order.iter().enumerate() {
            v[k] = f(j);
        }
        v
    };
    let middle = mean(&y);
    Fitted {
        fit: put(&|j| m.at(&p, x[j]) + fixed[j]),
        background: put(&|j| m.base(&p, x[j]) + fixed[j]),
        parts: out.iter().map(|q| put(&|j| q.height * shape((x[j] - q.at) / q.width, q.mix).0)).collect(),
        r2: 1.0 - miss / y.iter().map(|v| (v - middle).powi(2)).sum::<f64>(),
        peaks: out,
    }
}
