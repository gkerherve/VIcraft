//! The signal palette: one table from a block's name to what it does.
use crate::filters::{self, Ask, C};
use crate::formula::Formula;
use crate::maths::{Rule::{self, *}, arr, gaussian, i, many, mat, mean, n, nonlinear, nums, percentile, put, var};
use crate::ops::random;
use crate::signal;
use crate::value::*;
use rustfft::FftPlanner;
use std::f64::consts::{PI, TAU};

fn need(ok: bool, what: &str) -> Result<(), String> { if ok { Ok(()) } else { Err(what.into()) } }
fn wave(x: &[&Value], f: impl Fn(f64) -> f64) -> Value { arr((0..many(x[0])).map(|k| f(k as f64)).collect()) }
/// Where in its turn a wave is, from 0 to 1.
fn turn(k: f64, x: &[&Value]) -> f64 { (k * x[2].num() / x[3].num() + x[4].num() / 360.0).rem_euclid(1.0) }

pub fn fft(v: &[C], back: bool) -> Vec<C> {
    let mut v = v.to_vec();
    if v.is_empty() { return v; }
    let mut p = FftPlanner::new();
    if back { p.plan_fft_inverse(v.len()) } else { p.plan_fft_forward(v.len()) }.process(&mut v);
    if back { let k = 1.0 / v.len() as f64; v.iter_mut().for_each(|c| *c *= k); }
    v
}
pub fn complex(v: &[f64]) -> Vec<C> { v.iter().map(|&x| C::new(x, 0.0)).collect() }
fn parts(v: &[C]) -> (Value, Value) { (arr(v.iter().map(|c| c.re).collect()), arr(v.iter().map(|c| c.im).collect())) }
/// As if through a filter that treats each frequency by its own.
fn by_frequency(v: &[f64], rate: f64, f: impl Fn(f64) -> f64) -> Vec<f64> {
    let l = v.len();
    let mut c = fft(&complex(v), false);
    c.iter_mut().enumerate().for_each(|(k, c)| *c *= f(k.min(l - k) as f64 * rate / l as f64));
    fft(&c, true).iter().map(|c| c.re).collect()
}
pub fn convolve(a: &[f64], b: &[f64]) -> Vec<f64> {
    if a.is_empty() || b.is_empty() { return vec![]; }
    let l = a.len() + b.len() - 1;
    if a.len().min(b.len()) < 40 {
        let mut out = vec![0.0; l];
        for (k, x) in a.iter().enumerate() { for (o, y) in out[k..].iter_mut().zip(b) { *o += x * y; } }
        return out;
    }
    let long = |v: &[f64]| { let mut c = complex(v); c.resize(l.next_power_of_two(), C::default()); fft(&c, false) };
    let c: Vec<C> = long(a).iter().zip(long(b)).map(|(a, b)| a * b).collect();
    fft(&c, true)[..l].iter().map(|c| c.re).collect()
}
/// How alike they are for each shift, from −(len b − 1) on.
fn correlate(a: &[f64], b: &[f64]) -> Vec<f64> { convolve(a, &b.iter().rev().copied().collect::<Vec<_>>()) }

/// The windows, in the order of their names in the catalogue.
pub fn window(kind: i32, l: usize, p: f64) -> Vec<f64> {
    let sum = |t: f64, c: &[f64]| c.iter().enumerate().map(|(k, c)| if k % 2 == 0 { c * (TAU * k as f64 * t).cos() } else { -c * (TAU * k as f64 * t).cos() }).sum::<f64>();
    (0..l).map(|k| {
        let t = k as f64 / l as f64;
        let u = 2.0 * t - 1.0;
        match kind {
            0 => 1.0,
            2 => sum(t, &[0.54, 0.46]),
            3 => sum(t, &[0.42, 0.5, 0.08]),
            4 => sum(t, &[0.35875, 0.48829, 0.14128, 0.01168]),
            5 => sum(t, &[0.21557895, 0.41663158, 0.277263158, 0.083578947, 0.006947368]),
            6 => 1.0 - u.abs(),
            7 => (PI * t).sin(),
            8 => { let b = if p > 0.0 { p } else { 8.6 }; crate::special::bessel_i(0.0, b * (1.0 - u * u).sqrt()) / crate::special::bessel_i(0.0, b) }
            9 => { let s = if p > 0.0 { p } else { 0.4 }; (-0.5 * (u / s).powi(2)).exp() }
            10 => { let a = if p > 0.0 { p.min(1.0) } else { 0.5 }; let e = t.min(1.0 - t); if e < a / 2.0 { 0.5 - 0.5 * (TAU * e / a).cos() } else { 1.0 } }
            _ => sum(t, &[0.5, 0.5]),
        }
    }).collect()
}
/// The pieces of a signal, each through the window and turned into its
/// spectrum up to half the rate.
fn pieces(v: &[f64], l: usize, step: usize, w: &[f64], flat: bool) -> Vec<Vec<C>> {
    let plan = FftPlanner::new().plan_fft_forward(l);
    (0..).map(|k| k * step).take_while(|a| a + l <= v.len()).map(|a| {
        let s = &v[a..a + l];
        let m = if flat { mean(s) } else { 0.0 };
        let mut c: Vec<C> = s.iter().zip(w).map(|(x, w)| C::new((x - m) * w, 0.0)).collect();
        plan.process(&mut c);
        c.truncate(l / 2 + 1);
        c
    }).collect()
}
struct Cut { l: usize, w: Vec<f64>, rate: f64 }
impl Cut {
    fn new(len: usize, rate: &Value, segment: &Value, kind: &Value) -> Result<Cut, String> {
        need(len > 1, "The signal is too short.")?;
        let l = if segment.int() < 2 { len } else { (segment.int() as usize).min(len) };
        Ok(Cut { l, w: window(kind.int(), l, 0.0), rate: rate.num() })
    }
    fn cut(&self, v: &[f64]) -> Vec<Vec<C>> { pieces(v, self.l, (self.l / 2).max(1), &self.w, true) }
    fn frequencies(&self) -> Vec<f64> { (0..=self.l / 2).map(|k| k as f64 * self.rate / self.l as f64).collect() }
    /// The mean over the pieces of what `f` makes of each frequency.
    fn mean(&self, a: &[Vec<C>], b: &[Vec<C>]) -> Vec<C> { (0..=self.l / 2).map(|k| a.iter().zip(b).map(|(a, b)| a[k].conj() * b[k]).sum::<C>() / a.len() as f64).collect() }
}
fn db(p: f64) -> f64 { 10.0 * p.log10() }

/// Phase without its jumps.
fn unwrap(v: &[f64], round: f64) -> Vec<f64> { let (mut add, mut before) = (0.0, f64::NAN); v.iter().map(|&x| { if before.is_finite() { add -= round * ((x - before) / round).round(); } before = x; x + add }).collect() }
/// The signal with a partner a quarter turn behind.
fn analytic(v: &[f64]) -> Vec<C> {
    let l = v.len();
    let mut c = fft(&complex(v), false);
    for (k, c) in c.iter_mut().enumerate() { if k > 0 && 2 * k < l { *c *= 2.0 } else if 2 * k > l { *c = C::default() } }
    fft(&c, true)
}
fn dct(v: &[f64]) -> Vec<f64> {
    let l = v.len();
    let c = fft(&complex(&v.iter().chain(v.iter().rev()).copied().collect::<Vec<_>>()), false);
    (0..l).map(|k| (c[k] * C::from_polar(0.5, -PI * k as f64 / (2 * l) as f64)).re * (if k == 0 { 1.0 } else { 2.0 } / l as f64).sqrt()).collect()
}
fn idct(v: &[f64]) -> Vec<f64> {
    let l = v.len();
    let mut c = vec![C::default(); 2 * l];
    for k in 0..l {
        let x = C::from_polar(2.0 * v[k] * (l as f64 / if k == 0 { 1.0 } else { 2.0 }).sqrt(), PI * k as f64 / (2 * l) as f64);
        c[k] = x;
        if k > 0 { c[2 * l - k] = x.conj(); }
    }
    fft(&c, true)[..l].iter().map(|c| c.re).collect()
}
/// The low-pass of the wavelets: Haar, and Daubechies with 4 and 8 numbers.
fn wavelet(kind: i32) -> Vec<f64> {
    match kind {
        1 => { let s = 3f64.sqrt(); [1.0 + s, 3.0 + s, 3.0 - s, 1.0 - s].iter().map(|v| v / 32f64.sqrt()).collect() }
        2 => vec![0.230_377_813_308_896_5, 0.714_846_570_552_915_6, 0.630_880_767_929_858_9, -0.027_983_769_416_859_85, -0.187_034_811_719_093_1, 0.030_841_381_835_560_76, 0.032_883_011_666_885_2, -0.010_597_401_785_069_03],
        _ => vec![0.5f64.sqrt(); 2],
    }
}
/// One level: what is smooth and what is left, each half as long.
fn halve(v: &[f64], h: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let (l, m) = (v.len(), h.len());
    (0..l / 2).map(|k| (0..m).fold((0.0, 0.0), |s, j| { let x = v[(2 * k + j) % l]; (s.0 + h[j] * x, s.1 + if j % 2 == 0 { h[m - 1 - j] } else { -h[m - 1 - j] } * x) })).unzip()
}
fn whole(a: &[f64], d: &[f64], h: &[f64]) -> Vec<f64> {
    let (l, m) = (2 * a.len(), h.len());
    let mut v = vec![0.0; l];
    for k in 0..a.len() { for j in 0..m { v[(2 * k + j) % l] += h[j] * a[k] + if j % 2 == 0 { h[m - 1 - j] } else { -h[m - 1 - j] } * d[k]; } }
    v
}
/// The levels, finest first, then what is left. The signal is first made as long as it takes, by holding its last value.
fn levels(v: &[f64], h: &[f64], most: usize) -> Result<Vec<Vec<f64>>, String> {
    need(v.len() >= 4, "The signal is too short.")?;
    let most = most.clamp(1, 20).min((v.len() as f64).log2() as usize - 1).max(1);
    let block = 1 << most;
    let mut a = v.to_vec();
    a.resize(v.len().div_ceil(block) * block, v[v.len() - 1]);
    let mut out = vec![];
    for _ in 0..most { let (s, d) = halve(&a, h); out.push(d); a = s; }
    out.push(a);
    Ok(out)
}
fn together(mut l: Vec<Vec<f64>>, h: &[f64]) -> Vec<f64> { let mut a = l.pop().unwrap_or_default(); while let Some(d) = l.pop() { a = whole(&a, &d, h); } a }

/// A smooth line under the signal (asymmetric least squares): points above it hardly count.
fn ground(y: &[f64], stiff: f64, up: f64) -> Vec<f64> {
    let l = y.len();
    if l < 3 { return y.to_vec(); }
    let mut w = vec![1.0; l];
    let mut z = y.to_vec();
    for _ in 0..30 {
        // W + stiff·D'D has five diagonals; taken apart as L·D·L'.
        let mut m = vec![[0.0; 3]; l];
        for k in 0..l - 2 { for (i, a) in [1.0, -2.0, 1.0].iter().enumerate() { for (j, b) in [1.0, -2.0, 1.0].iter().enumerate().skip(i) { m[k + i][j - i] += stiff * a * b; } } }
        for k in 0..l { m[k][0] += w[k]; }
        let mut r: Vec<f64> = y.iter().zip(&w).map(|(y, w)| y * w).collect();
        for k in 0..l { for s in 1..3 { if k + s < l { let f = m[k][s] / m[k][0]; for t in s..3 { let v = m[k][t]; if k + t < l { m[k + s][t - s] -= f * v; } } r[k + s] -= f * r[k]; } } }
        for k in (0..l).rev() { let rest: f64 = (1..3).filter(|s| k + s < l).map(|s| m[k][s] * r[k + s]).sum(); r[k] = (r[k] - rest) / m[k][0]; }
        z = r;
        let next: Vec<f64> = y.iter().zip(&z).map(|(y, z)| if y > z { up } else { 1.0 - up }).collect();
        if next == w { break; }
        w = next;
    }
    z
}

fn ask(x: &[&Value], at: usize) -> Result<Vec<filters::Section>, String> {
    let rate = x[at + 2].num();
    filters::design(&Ask { band: x[at].int(), design: x[at + 1].int(), low: x[at + 3].num() / rate, high: x[at + 4].num() / rate, order: many(x[at + 5]), ripple: x[at + 6].num(), stop: x[at + 7].num() })
}
/// A filter as a list of weights: the ideal one, cut off by a window.
fn fir(band: i32, a: f64, b: f64, taps: usize, kind: i32) -> Result<Vec<f64>, String> {
    need(a > 0.0 && a < 0.5 && (band < 2 || b > a && b < 0.5), "The cutoffs must lie between 0 and half the sampling rate, the low one first.")?;
    need((3..=20001).contains(&taps), "A FIR filter needs 3 to 20001 taps.")?;
    let taps = taps | 1;
    let w = window(kind, taps + 1, 0.0);
    let low = |f: f64| -> Vec<f64> {
        let h: Vec<f64> = (0..taps).map(|k| { let t = k as f64 - (taps / 2) as f64; 2.0 * f * crate::special::sinc(TAU * f * t) * w[k + 1] }).collect();
        let s: f64 = h.iter().sum();
        h.iter().map(|v| v / s).collect()
    };
    let not = |h: Vec<f64>| -> Vec<f64> { h.iter().enumerate().map(|(k, v)| if k == taps / 2 { 1.0 - v } else { -v }).collect() };
    let band_pass = || -> Vec<f64> { low(b).iter().zip(low(a)).map(|(p, q)| p - q).collect() };
    Ok(match band { 1 => not(low(a)), 2 => band_pass(), 3 => not(band_pass()), _ => low(a) })
}
/// The filter's middle on each point; the ends as if the signal stayed where it was.
fn centred(v: &[f64], h: &[f64]) -> Vec<f64> {
    if v.is_empty() || h.is_empty() { return vec![]; }
    let half = h.len() / 2;
    let long: Vec<f64> = std::iter::repeat_n(v[0], half).chain(v.iter().copied()).chain(std::iter::repeat_n(v[v.len() - 1], h.len() - 1 - half)).collect();
    convolve(&long, h)[h.len() - 1..h.len() - 1 + v.len()].to_vec()
}

/// The strongest tone: frequency, amplitude, phase in degrees, offset.
fn tone(v: &[f64], rate: f64) -> Result<[f64; 4], String> {
    let l = v.len();
    need(l >= 8, "This needs at least 8 samples.")?;
    let m = mean(v);
    let w = window(1, l, 0.0);
    let c = fft(&v.iter().zip(&w).map(|(x, w)| C::new((x - m) * w, 0.0)).collect::<Vec<_>>(), false);
    let k = (1..=l / 2).max_by(|&a, &b| c[a].norm().total_cmp(&c[b].norm())).unwrap();
    let side = if k + 1 <= l / 2 && c[k + 1].norm() > c[k - 1].norm() { 1.0 } else { -1.0 };
    let r = c[(k as f64 + side) as usize].norm() / c[k].norm().max(1e-300);
    let at = (k as f64 + side * ((2.0 * r - 1.0) / (r + 1.0)).clamp(-0.5, 0.5)) / l as f64;
    let ts: Vec<f64> = (0..l).map(|k| k as f64).collect();
    let sines = [1, 0].map(|q| ts.iter().map(|t| if q == 1 { (TAU * at * t).sin() } else { (TAU * at * t).cos() }).collect::<Vec<f64>>());
    let (p, _) = crate::maths::least_squares(&vec![sines[0].clone(), sines[1].clone(), vec![1.0; l]], v)?;
    let (q, _) = nonlinear(&|t, p| p[0] * (TAU * p[2] * t).sin() + p[1] * (TAU * p[2] * t).cos() + p[3], &ts, v, &[p[0], p[1], at, p[2]])?;
    let q = if (q[2] - at).abs() < 1.0 / l as f64 { q } else { vec![p[0], p[1], at, p[2]] };
    Ok([q[2] * rate, q[0].hypot(q[1]), q[1].atan2(q[0]).to_degrees(), q[3]])
}
/// Low and high of a signal that goes between two levels.
fn two_levels(v: &[f64]) -> (f64, f64) {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let mid = (s[0] + s[s.len() - 1]) / 2.0;
    let k = s.partition_point(|x| *x < mid);
    (percentile(&s[..k.max(1)], 50.0), percentile(&s[k.min(s.len() - 1)..], 50.0))
}
/// Where the signal goes through a level, with a fraction; `up` or down.
fn crossings(v: &[f64], level: f64, up: bool, slack: f64) -> Vec<f64> {
    let (mut out, mut ready) = (vec![], false);
    let f = if up { 1.0 } else { -1.0 };
    for k in 0..v.len() {
        let d = f * (v[k] - level);
        if d < -slack || slack == 0.0 && d < 0.0 { ready = true; }
        if ready && d >= 0.0 && k > 0 { let b = f * (v[k - 1] - level); out.push(if d > b { k as f64 - d / (d - b) } else { k as f64 }); ready = false; }
    }
    out
}

pub const ALL: &[(&str, Rule)] = &[
    // Generation
    ("sig_square", Do(|x| { let d = x[5].num() / 100.0; Ok(vec![wave(x, |k| if turn(k, x) < d { x[1].num() } else { -x[1].num() })]) })), ("sig_triangle", Do(|x| Ok(vec![wave(x, |k| { let t = turn(k, x); x[1].num() * if t < 0.25 { 4.0 * t } else if t < 0.75 { 2.0 - 4.0 * t } else { 4.0 * t - 4.0 } })]))), ("sig_sawtooth", Do(|x| Ok(vec![wave(x, |k| x[1].num() * (2.0 * (turn(k, x) + 0.5).fract() - 1.0))]))),
    ("sig_formula", Do(|x| { let f = Formula::read(x[0].str(), &["t"])?; let r = x[2].num(); Ok(vec![arr((0..many(x[1])).map(|k| k as f64 / r).collect()), arr((0..many(x[1])).map(|k| f.at(&[k as f64 / r])).collect())]) })),
    ("sig_chirp", Do(|x| { let (l, a, b, r) = (many(x[0]) as f64, x[2].num(), x[3].num(), x[4].num()); let long = l / r; Ok(vec![wave(x, |k| { let t = k / r; x[1].num() * (TAU * if x[5].int() == 1 && a > 0.0 && b > 0.0 && a != b { let q = (b / a).ln() / long; a * ((q * t).exp() - 1.0) / q } else { a * t + (b - a) * t * t / (2.0 * long) }).sin() })]) })),
    ("sig_tones", Do(|x| { let (a, f, r) = (nums(x[1]), nums(x[2]), x[3].num()); Ok(vec![wave(x, |k| a.iter().zip(&f).map(|(a, f)| a * (TAU * f * k / r).sin()).sum())]) })),
    ("sig_impulse", Do(|x| Ok(vec![wave(x, |k| if k == x[2].int() as f64 { x[1].num() } else { 0.0 })]))), ("sig_step", Do(|x| Ok(vec![wave(x, |k| if k >= x[2].int() as f64 { x[1].num() } else { 0.0 })]))), ("sig_pulse", Do(|x| Ok(vec![wave(x, |k| { let d = x[2].int() as f64; if k >= d && k < d + x[3].int() as f64 { x[1].num() } else { 0.0 } })]))),
    ("sig_sinc", Do(|x| Ok(vec![wave(x, |k| x[1].num() * crate::special::sinc(PI * (k - x[2].num()) / x[3].num()))]))), ("sig_gauss_pulse", Do(|x| Ok(vec![wave(x, |k| x[1].num() * (-0.5 * ((k - x[2].num()) / x[3].num()).powi(2)).exp())]))), ("sig_damped", Do(|x| Ok(vec![wave(x, |k| { let t = k / x[3].num(); x[1].num() * (-t / x[4].num()).exp() * (TAU * x[2].num() * t).sin() })]))),
    ("sig_gnoise", Do(|x| Ok(vec![wave(x, |_| x[1].num() * gaussian())]))), ("sig_pink", Do(|x| { let v: Vec<f64> = (0..many(x[0])).map(|_| gaussian()).collect(); let v = by_frequency(&v, 1.0, |f| if f > 0.0 { f.powf(-x[2].num() / 2.0) } else { 0.0 }); let s = var(&v).sqrt(); Ok(vec![arr(v.iter().map(|v| v / s * x[1].num()).collect())]) })), ("sig_prbs", Do(|x| Ok(vec![wave(x, |_| 0.0)]).map(|_| { let (w, mut hold, mut on) = (x[2].int().max(1), 0, 0.0); vec![arr((0..many(x[0])).map(|_| { if hold == 0 { on = if random() < 0.5 { -x[1].num() } else { x[1].num() }; hold = w; } hold -= 1; on }).collect())] }))),
    // Operation
    ("sig_convolve", Do(|x| { let (a, b) = (nums(x[0]), nums(x[1])); let c = convolve(&a, &b); Ok(vec![arr(if x[2].int() == 1 && !b.is_empty() { let s = (b.len() - 1) / 2; c[s..s + a.len()].to_vec() } else { c })]) })),
    ("sig_deconvolve", Do(|x| { let (y, h) = (nums(x[0]), nums(x[1])); need(!h.is_empty() && y.len() >= h.len(), "The signal must be at least as long as the response.")?; let long = |v: &[f64]| { let mut c = complex(v); c.resize(y.len(), C::default()); fft(&c, false) }; let (a, b) = (long(&y), long(&h)); let soft = x[2].num() * b.iter().map(|b| b.norm_sqr()).fold(0.0, f64::max); let c: Vec<C> = a.iter().zip(&b).map(|(a, b)| a * b.conj() / (b.norm_sqr() + soft)).collect(); Ok(vec![arr(fft(&c, true)[..y.len() - h.len() + 1].iter().map(|c| c.re).collect())]) })),
    ("sig_correlate", Do(|x| { let (a, b) = (nums(x[0]), nums(x[1])); let e = |v: &[f64]| v.iter().map(|v| v * v).sum::<f64>(); let s = if x[2].flag() { 1.0 / (e(&a) * e(&b)).sqrt() } else { 1.0 }; let c = correlate(&a, &b); Ok(vec![arr((0..c.len()).map(|k| k as f64 - b.len() as f64 + 1.0).collect()), arr(c.iter().map(|c| c * s).collect())]) })),
    ("sig_autocorrelate", Do(|x| { let v = nums(x[0]); let m = if v.is_empty() { 0.0 } else { mean(&v) }; let v: Vec<f64> = v.iter().map(|x| x - m).collect(); let c = correlate(&v, &v); let k = v.len().max(1) - 1; Ok(vec![arr(c.get(k..).unwrap_or(&[]).iter().map(|v| v / c[k]).collect())]) })),
    ("sig_find_delay", Do(|x| { let (a, b) = (nums(x[0]), nums(x[1])); need(a.len() > 2 && b.len() > 2, "The signals are too short.")?; let (ma, mb) = (mean(&a), mean(&b)); let (a, b): (Vec<f64>, Vec<f64>) = (a.iter().map(|v| v - ma).collect(), b.iter().map(|v| v - mb).collect()); let c = correlate(&b, &a); let k = (0..c.len()).max_by(|&i, &j| c[i].total_cmp(&c[j])).unwrap(); let fine = if k > 0 && k + 1 < c.len() { let d = c[k - 1] - 2.0 * c[k] + c[k + 1]; if d < 0.0 { (c[k - 1] - c[k + 1]) / (2.0 * d) } else { 0.0 } } else { 0.0 }; let e = |v: &[f64]| v.iter().map(|v| v * v).sum::<f64>(); Ok(vec![n((k as f64 + fine - a.len() as f64 + 1.0) / x[2].num()), n(c[k] / (e(&a) * e(&b)).sqrt())]) })),
    ("sig_shift", Do(|x| { let v = nums(x[0]); let d = x[1].int() as i64; Ok(vec![arr((0..v.len() as i64).map(|k| if x[2].flag() { v[(k - d).rem_euclid(v.len() as i64) as usize] } else { *v.get((k - d) as usize).filter(|_| k >= d).unwrap_or(&0.0) }).collect())]) })),
    ("sig_pad", Do(|x| { let mut v = nums(x[0]); let l = if x[1].int() > 0 { many(x[1]) } else { v.len().next_power_of_two() }; if l > v.len() { v.resize(l, 0.0); } Ok(vec![arr(v)]) })), ("sig_clip", Do(|x| { let (lo, hi) = (x[1].num(), x[2].num()); need(lo <= hi, "The lower limit is above the upper one.")?; let v = nums(x[0]); Ok(vec![arr(v.iter().map(|v| v.clamp(lo, hi)).collect()), i(v.iter().filter(|v| **v < lo || **v > hi).count())]) })),
    ("sig_detrend", Do(|x| { let v = nums(x[0]); let t: Vec<f64> = (0..v.len()).map(|k| k as f64).collect(); let (m, c) = if x[1].int() == 0 { (0.0, mean(&v)) } else { signal::line(&t, &v) }; Ok(vec![arr(v.iter().zip(&t).map(|(v, t)| v - m * t - c).collect()), n(m), n(c)]) })),
    ("sig_decimate", Do(|x| { let (v, f) = (nums(x[0]), x[1].int().max(1) as usize); let v = match x[2].int() { 1 => v.chunks(f).map(mean).collect(), 2 if f > 1 => centred(&v, &fir(0, 0.45 / f as f64, 0.0, 20 * f + 1, 2)?).into_iter().step_by(f).collect(), _ => v.into_iter().step_by(f).collect() }; Ok(vec![arr(v)]) })),
    ("sig_resample", Do(|x| { let (v, a, b) = (nums(x[0]), x[1].num(), x[2].num()); need(a > 0.0 && b > 0.0 && v.len() as f64 * b / a < 2e7, "The rates must be above 0.")?; let (f, l) = ((b / a).min(1.0), v.len()); let wide = 16.0 / f; Ok(vec![arr((0..(l as f64 * b / a).round() as usize).map(|k| { let t = k as f64 * a / b; let (mut s, mut w) = (0.0, 0.0); for j in (t - wide).ceil() as i64..=(t + wide).floor() as i64 { let d = j as f64 - t; let q = crate::special::sinc(PI * f * d) * (0.5 + 0.5 * (PI * d / wide).cos()); s += q * v[j.clamp(0, l as i64 - 1) as usize]; w += q; } s / w }).collect())]) })),
    ("sig_unwrap", Do(|x| Ok(vec![arr(unwrap(&nums(x[0]), if x[1].int() == 1 { 360.0 } else { TAU }))]))), ("sig_quantize", Do(|x| { let (b, lo, hi) = (x[1].int().clamp(1, 32), x[2].num(), x[3].num()); let s = (hi - lo) / 2f64.powi(b); Ok(vec![arr(nums(x[0]).iter().map(|v| (lo + ((v - lo) / s).round_ties_even() * s).clamp(lo.min(hi - s), lo.max(hi - s))).collect()), n(s)]) })),
    ("sig_segments", Do(|x| { let (v, l, s) = (nums(x[0]), x[1].int().max(1) as usize, x[2].int().max(1) as usize); Ok(vec![put(v.windows(l).step_by(s).map(<[f64]>::to_vec).collect())]) })), ("sig_average", Do(|x| { let m = mat(x[0]); crate::linear::even(&m)?; let t = crate::linear::flip(&m); Ok(vec![arr(t.iter().map(|c| mean(c)).collect()), arr(t.iter().map(|c| var(c).sqrt()).collect())]) })), ("sig_envelope", Do(|x| { let v = nums(x[0]); let h = (x[1].int().max(1) / 2) as usize; let of = |f: fn(f64, f64) -> f64, s: f64| (0..v.len()).map(|k| v[k.saturating_sub(h)..(k + h + 1).min(v.len())].iter().copied().fold(s, f)).collect::<Vec<_>>(); Ok(vec![arr(signal::smooth(&of(f64::max, f64::NEG_INFINITY), 2 * h + 1)), arr(signal::smooth(&of(f64::min, f64::INFINITY), 2 * h + 1))]) })),
    // Windows
    ("sig_window", Do(|x| { let v = nums(x[0]); let w = window(x[1].int(), v.len(), x[2].num()); let (s, q) = (w.iter().sum::<f64>(), w.iter().map(|w| w * w).sum::<f64>()); Ok(vec![arr(v.iter().zip(&w).map(|(v, w)| v * w).collect()), n(s / v.len() as f64), n(v.len() as f64 * q / (s * s))]) })), ("sig_window_make", Do(|x| Ok(vec![arr(window(x[1].int(), many(x[0]), x[2].num()))]))),
    // Filters
    ("sig_iir", Do(|x| { let f = ask(x, 1)?; let v = nums(x[0]); Ok(vec![arr(if x[9].flag() { filters::both_ways(&f, &v) } else { filters::run(&f, &v, false) })]) })),
    ("sig_iir_response", Do(|x| { let f = ask(x, 0)?; let k = many(x[8]).max(2); let fs: Vec<f64> = (0..k).map(|j| 0.5 * j as f64 / (k - 1) as f64).collect(); let h: Vec<C> = fs.iter().map(|q| filters::answer(&f, *q)).collect(); Ok(vec![arr(fs.iter().map(|q| q * x[2].num()).collect()), arr(h.iter().map(|h| (2.0 * db(h.norm())).max(-300.0)).collect()), arr(unwrap(&h.iter().map(|h| h.arg()).collect::<Vec<_>>(), TAU).iter().map(|p| p.to_degrees()).collect())]) })),
    ("sig_fir", Do(|x| { let r = x[2].num(); let h = fir(x[1].int(), x[3].num() / r, x[4].num() / r, many(x[5]), x[6].int())?; Ok(vec![arr(centred(&nums(x[0]), &h)), arr(h)]) })), ("sig_fir_apply", Do(|x| Ok(vec![arr(centred(&nums(x[0]), &nums(x[1])))]))),
    ("sig_iir_apply", Do(|x| { let (v, b, a) = (nums(x[0]), nums(x[1]), nums(x[2])); need(a.first().is_some_and(|a| *a != 0.0), "The first backward coefficient must not be 0.")?; let mut y: Vec<f64> = Vec::with_capacity(v.len()); for k in 0..v.len() { let f: f64 = b.iter().take(k + 1).enumerate().map(|(j, b)| b * v[k - j]).sum(); let g: f64 = a.iter().take(k + 1).enumerate().skip(1).map(|(j, a)| a * y[k - j]).sum(); y.push((f - g) / a[0]); } Ok(vec![arr(y)]) })),
    ("sig_notch", Do(|x| { let p = x[2].num() / x[1].num(); need(p > 0.0 && p < 0.5 && x[3].num() > 0.0, "The frequency must lie between 0 and half the sampling rate, and the sharpness above 0.")?; Ok(vec![arr(filters::both_ways(&[filters::notch(p, x[3].num())], &nums(x[0])))]) })),
    ("sig_median", Do(|x| { let v = nums(x[0]); let h = (x[1].int().clamp(1, 10001) / 2) as usize; let mut w = vec![]; Ok(vec![arr((0..v.len()).map(|k| { w.clear(); w.extend_from_slice(&v[k.saturating_sub(h)..(k + h + 1).min(v.len())]); w.sort_by(f64::total_cmp); percentile(&w, 50.0) }).collect())]) })),
    ("sig_savgol", Do(|x| { let v = nums(x[0]); let (w, o, d) = ((x[1].int().clamp(3, 501) | 1) as usize, x[2].int().clamp(0, 10) as usize, x[3].int().clamp(0, 4) as usize); need(o < w && d <= o && v.len() >= w, "This needs order < width ≤ number of samples, and an order no lower than the derivative.")?; let h = w / 2; let c = (0..w).map(|a| filters::savgol(w, o, d, a)).collect::<Result<Vec<_>, _>>()?; let s = x[4].num().powi(d as i32); Ok(vec![arr((0..v.len()).map(|k| { let from = k.saturating_sub(h).min(v.len() - w); crate::linear::dot(&c[k - from], &v[from..from + w]) / s }).collect())]) })),
    ("sig_exp_smooth", Do(|x| { let a = x[1].num(); let mut s = f64::NAN; Ok(vec![arr(nums(x[0]).iter().map(|v| { s = if s.is_nan() { *v } else { s + a * (v - s) }; s }).collect())]) })), ("sig_gauss_smooth", Do(|x| { let s = x[1].num().abs().clamp(1e-9, 1e5); let h = (4.0 * s).ceil(); let w: Vec<f64> = (0..=2 * h as usize).map(|k| (-0.5 * ((k as f64 - h) / s).powi(2)).exp()).collect(); let t: f64 = w.iter().sum(); Ok(vec![arr(centred(&nums(x[0]), &w.iter().map(|w| w / t).collect::<Vec<_>>()))]) })),
    ("sig_band", Do(|x| { let (a, b) = (x[2].num(), x[3].num()); Ok(vec![arr(by_frequency(&nums(x[0]), x[1].num(), |f| if (f >= a && f <= b) != x[4].flag() { 1.0 } else { 0.0 }))]) })),
    ("sig_hampel", Do(|x| { let v = nums(x[0]); let h = (x[1].int().clamp(3, 10001) / 2) as usize; let mut c = 0; let mut w: Vec<f64> = vec![]; let y = (0..v.len()).map(|k| { w.clear(); w.extend_from_slice(&v[k.saturating_sub(h)..(k + h + 1).min(v.len())]); w.sort_by(f64::total_cmp); let m = percentile(&w, 50.0); w.iter_mut().for_each(|q| *q = (*q - m).abs()); w.sort_by(f64::total_cmp); if (v[k] - m).abs() > x[2].num() * 1.4826 * percentile(&w, 50.0) { c += 1; m } else { v[k] } }).collect(); Ok(vec![arr(y), i(c)]) })),
    ("sig_kalman", Do(|x| { let (q, r) = (x[1].num(), x[2].num()); let (mut s, mut p) = (f64::NAN, r); Ok(vec![arr(nums(x[0]).iter().map(|v| { if s.is_nan() { s = *v; } else { p += q; let k = p / (p + r); s += k * (v - s); p *= 1.0 - k; } s }).collect())]) })), ("sig_baseline", Do(|x| { let v = nums(x[0]); let b = ground(&v, 10f64.powf(x[1].num()), x[2].num().clamp(1e-6, 0.5)); Ok(vec![arr(v.iter().zip(&b).map(|(v, b)| v - b).collect()), arr(b)]) })),
    // Spectral analysis
    ("sig_power", Do(|x| { let v = nums(x[0]); let c = Cut::new(v.len(), x[1], x[2], x[3])?; let p = c.cut(&v); let s: f64 = c.w.iter().map(|w| w * w).sum::<f64>() * c.rate; let d: Vec<f64> = c.mean(&p, &p).iter().enumerate().map(|(k, q)| q.re / s * if k == 0 || 2 * k == c.l { 1.0 } else { 2.0 }).collect(); Ok(vec![arr(c.frequencies()), arr(d.clone()), arr(d.iter().map(|d| db(*d)).collect())]) })),
    ("sig_amp_phase", Do(|x| { let v = nums(x[0]); let l = v.len(); let w = window(x[2].int(), l, 0.0); let s: f64 = w.iter().sum(); let c = fft(&v.iter().zip(&w).map(|(v, w)| C::new(v * w, 0.0)).collect::<Vec<_>>(), false); let c = &c[..(l / 2 + 1).min(l)]; Ok(vec![arr((0..c.len()).map(|k| k as f64 * x[1].num() / l as f64).collect()), arr(c.iter().enumerate().map(|(k, c)| c.norm() / s * if k == 0 || 2 * k == l { 1.0 } else { 2.0 }).collect()), arr(c.iter().map(|c| c.arg().to_degrees()).collect())]) })),
    ("sig_spectrogram", Do(|x| { let v = nums(x[0]); let l = (x[2].int().max(8) as usize).min(v.len()); need(l >= 8, "The signal is too short.")?; let step = ((l as f64 * (1.0 - x[3].num().clamp(0.0, 99.0) / 100.0)) as usize).max(1); need((v.len() / step) * l < 40_000_000, "That makes too large a picture. Use a smaller overlap.")?; let w = window(x[4].int(), l, 0.0); let s: f64 = w.iter().sum::<f64>() / 2.0; let p = pieces(&v, l, step, &w, false); let t = p.iter().map(|c| c.iter().map(|c| { let a = c.norm() / s; if x[5].flag() { (2.0 * db(a)).max(-200.0) } else { a } }).collect()).collect::<Vec<_>>(); Ok(vec![put(crate::linear::flip(&t)), arr((0..p.len()).map(|k| (k * step + l / 2) as f64 / x[1].num()).collect()), arr((0..=l / 2).map(|k| k as f64 * x[1].num() / l as f64).collect())]) })),
    ("sig_transfer", Do(|x| { let (a, b) = (nums(x[0]), nums(x[1])); let l = a.len().min(b.len()); let c = Cut::new(l, x[2], x[3], x[4])?; let (p, q) = (c.cut(&a[..l]), c.cut(&b[..l])); let (xx, yy, xy) = (c.mean(&p, &p), c.mean(&q, &q), c.mean(&p, &q)); let h: Vec<C> = xy.iter().zip(&xx).map(|(a, b)| a / b.re).collect(); Ok(vec![arr(c.frequencies()), arr(h.iter().map(|h| 2.0 * db(h.norm())).collect()), arr(h.iter().map(|h| h.arg().to_degrees()).collect()), arr((0..h.len()).map(|k| xy[k].norm_sqr() / (xx[k].re * yy[k].re)).collect())]) })),
    ("sig_cepstrum", Do(|x| { let v = nums(x[0]); let c = fft(&complex(&v), false); let l: Vec<C> = c.iter().map(|c| C::new(c.norm().max(1e-300).ln(), 0.0)).collect(); let q = fft(&l, true); let half = (v.len() / 2 + 1).min(v.len()); Ok(vec![arr((0..half).map(|k| k as f64 / x[1].num()).collect()), arr(q[..half].iter().map(|c| c.re).collect())]) })),
    ("sig_goertzel", Do(|x| { let v = nums(x[0]); let w = TAU * x[2].num() / x[1].num(); let c: C = v.iter().enumerate().map(|(k, v)| C::from_polar(*v, -w * k as f64)).sum::<C>() * 2.0 / v.len() as f64; Ok(vec![n(c.norm()), n(c.arg().to_degrees())]) })),
    ("sig_zoom", Do(|x| { let v = nums(x[0]); let (r, a, b, k) = (x[1].num(), x[2].num(), x[3].num(), many(x[4])); need(k * v.len() <= 400_000_000, "That is too much. Take fewer points or a shorter signal.")?; let w = window(1, v.len(), 0.0); let s: f64 = w.iter().sum::<f64>() / 2.0; let f: Vec<f64> = (0..k).map(|j| a + (b - a) * j as f64 / k.saturating_sub(1).max(1) as f64).collect(); let y = f.iter().map(|f| { let turn = C::from_polar(1.0, -TAU * f / r); let mut q = C::new(1.0, 0.0); let mut c = C::default(); for (j, (v, w)) in v.iter().zip(&w).enumerate() { if j % 1024 == 0 { q = C::from_polar(1.0, -TAU * f / r * j as f64); } c += q * (v * w); q *= turn; } c.norm() / s }).collect(); Ok(vec![arr(f), arr(y)]) })),
    ("sig_lomb", Do(|x| { let (t, y) = (nums(x[0]), nums(x[1])); let l = t.len().min(y.len()); need(l > 2, "This needs at least three points.")?; let (t, y) = (&t[..l], &y[..l]); let (m, s) = (mean(y), var(y)); let (a, b, k) = (x[2].num(), x[3].num(), many(x[4])); need(k * l <= 100_000_000, "That is too much. Take fewer points.")?; let f: Vec<f64> = (0..k).map(|j| a + (b - a) * j as f64 / k.saturating_sub(1).max(1) as f64).collect(); let p = f.iter().map(|f| { let w = TAU * f; let (p, q) = t.iter().fold((0.0, 0.0), |s, t| (s.0 + (2.0 * w * t).sin(), s.1 + (2.0 * w * t).cos())); let d = p.atan2(q) / 2.0; let (mut yc, mut ys, mut cc, mut ss) = (0.0, 0.0, 0.0, 0.0); for (t, y) in t.iter().zip(y) { let (s, c) = (w * t - d).sin_cos(); yc += (y - m) * c; ys += (y - m) * s; cc += c * c; ss += s * s; } (if cc > 1e-9 { yc * yc / cc } else { 0.0 } + if ss > 1e-9 { ys * ys / ss } else { 0.0 }) / (2.0 * s) }).collect(); Ok(vec![arr(f), arr(p)]) })),
    // Transforms
    ("sig_fft_complex", Do(|x| { let (a, b) = (nums(x[0]), nums(x[1])); let c: Vec<C> = a.iter().enumerate().map(|(k, a)| C::new(*a, *b.get(k).unwrap_or(&0.0))).collect(); let (a, b) = parts(&fft(&c, false)); Ok(vec![a, b]) })), ("sig_ifft", Do(|x| { let (a, b) = (nums(x[0]), nums(x[1])); let c: Vec<C> = a.iter().enumerate().map(|(k, a)| C::new(*a, *b.get(k).unwrap_or(&0.0))).collect(); let (a, b) = parts(&fft(&c, true)); Ok(vec![a, b]) })),
    ("sig_fft_2d", Do(|x| { let m = mat(x[0]); crate::linear::even(&m)?; let turn = |m: Vec<Vec<C>>| -> Vec<Vec<C>> { let m: Vec<Vec<C>> = m.iter().map(|r| fft(r, false)).collect(); (0..m.first().map_or(0, Vec::len)).map(|c| m.iter().map(|r| r[c]).collect()).collect() }; let c = turn(turn(m.iter().map(|r| complex(r)).collect())); let (h, w) = (c.len(), c.first().map_or(0, Vec::len)); Ok(vec![put((0..h).map(|r| (0..w).map(|q| { let a = c[(r + h.div_ceil(2)) % h][(q + w.div_ceil(2)) % w].norm() / (h * w) as f64; if x[1].flag() { (2.0 * db(a)).max(-200.0) } else { a } }).collect()).collect())]) })),
    ("sig_hilbert", Do(|x| { let c = analytic(&nums(x[0])); let p = unwrap(&c.iter().map(|c| c.arg()).collect::<Vec<_>>(), TAU); Ok(vec![arr(c.iter().map(|c| c.norm()).collect()), arr(p.iter().map(|p| p.to_degrees()).collect()), arr(signal::derivative(&p, TAU / x[1].num())), arr(c.iter().map(|c| c.im).collect())]) })), ("sig_dct", Do(|x| Ok(vec![arr(dct(&nums(x[0])))]))), ("sig_idct", Do(|x| Ok(vec![arr(idct(&nums(x[0])))]))),
    ("sig_wavelet", Do(|x| Ok(vec![put(levels(&nums(x[0]), &wavelet(x[1].int()), many(x[2]))?)]))), ("sig_wavelet_back", Do(|x| { let l = mat(x[0]); let k = l.len(); need(k > 1 && (1..k - 1).all(|j| 2 * l[j].len() == l[j - 1].len()) && l[k - 1].len() == l[k - 2].len(), "This is not what Wavelet Transform gives.")?; Ok(vec![arr(together(l, &wavelet(x[1].int())))]) })),
    ("sig_wavelet_denoise", Do(|x| { let v = nums(x[0]); let h = wavelet(x[1].int());
        // Followed by its mirror image, so that its two ends do not pull at each other.
        let twice: Vec<f64> = v.iter().chain(v.iter().rev()).copied().collect();
        let mut l = levels(&twice, &h, many(x[2]))?; let mut fine: Vec<f64> = l[0].iter().map(|v| v.abs()).collect(); fine.sort_by(f64::total_cmp); let t = x[3].num() * percentile(&fine, 50.0) / 0.6745 * (2.0 * (v.len() as f64).ln()).sqrt(); let last = l.len() - 1; for d in &mut l[..last] { d.iter_mut().for_each(|v| *v = v.signum() * (v.abs() - t).max(0.0)); } let mut y = together(l, &h); y.truncate(v.len()); Ok(vec![arr(y)]) })),
    ("sig_scalogram", Do(|x| { let v = nums(x[0]); let (r, a, b, k) = (x[1].num(), x[2].num(), x[3].num(), many(x[4])); need(a > 0.0 && b > a && k > 1, "This needs 0 < lowest < highest frequency, and at least two rows.")?; need(k * v.len() <= 20_000_000, "That makes too large a picture.")?; let l = v.len(); let c = fft(&complex(&v), false); let f: Vec<f64> = (0..k).map(|j| a * (b / a).powf(j as f64 / (k - 1) as f64)).collect(); let t = f.iter().map(|f| { let q: Vec<C> = c.iter().enumerate().map(|(j, c)| if 2 * j > l { C::default() } else { c * 2.0 * (-0.5 * (6.0 * (j as f64 * r / l as f64 / f - 1.0)).powi(2)).exp() }).collect(); fft(&q, true).iter().map(|c| c.norm()).collect() }).collect(); Ok(vec![put(t), arr(f)]) })),
    ("sig_walsh", Do(|x| { let mut v = nums(x[0]); let l = v.len().max(1).next_power_of_two(); v.resize(l, 0.0); let mut h = 1; while h < l { for a in (0..l).step_by(2 * h) { for k in a..a + h { (v[k], v[k + h]) = (v[k] + v[k + h], v[k] - v[k + h]); } } h *= 2; } Ok(vec![arr(v.iter().map(|v| v / l as f64).collect())]) })),
    // Measurement
    ("sig_amplitude", Do(|x| { let v = nums(x[0]); let (a, b) = v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |s, v| (s.0.min(*v), s.1.max(*v))); let m = mean(&v); let r = (v.iter().map(|v| v * v).sum::<f64>() / v.len() as f64).sqrt(); Ok(vec![n(a), n(b), n(b - a), n(m), n(r), n((r * r - m * m).max(0.0).sqrt()), n(a.abs().max(b.abs()) / r)]) })),
    ("sig_tone", Do(|x| { let t = tone(&nums(x[0]), x[1].num())?; Ok(t.iter().map(|v| n(*v)).collect()) })),
    ("sig_distortion", Do(|x| { let v = nums(x[0]); let l = v.len(); need(l >= 64, "This needs at least 64 samples.")?; let r = x[1].num(); let m = mean(&v); let w = window(4, l, 0.0); let p: Vec<f64> = fft(&v.iter().zip(&w).map(|(v, w)| C::new((v - m) * w, 0.0)).collect::<Vec<_>>(), false)[..l / 2 + 1].iter().map(|c| c.norm_sqr()).collect(); let f = tone(&v, r)?[0]; let mut left = p.clone(); left[..5].fill(0.0); let mut lobe = |f: f64| { let k = (f * l as f64 / r).round() as usize; let (a, b) = (k.saturating_sub(4), (k + 5).min(left.len())); if a >= b { return 0.0; } let s = left[a..b].iter().sum(); left[a..b].fill(0.0); s }; let one = lobe(f); let more: f64 = (2..=x[2].int().max(2)).map(|k| f * k as f64).filter(|q| *q < r / 2.0).map(&mut lobe).sum(); let noise: f64 = left.iter().sum(); Ok(vec![n(f), n(100.0 * (more / one).sqrt()), n(db(one / noise)), n(db(one / (noise + more)))]) })),
    ("sig_transitions", Do(|x| { let v = nums(x[0]); need(v.len() > 2, "The signal is too short.")?; let r = x[1].num(); let (a, b) = two_levels(&v); let (d, mid) = (b - a, (a + b) / 2.0); let (up, down) = (crossings(&v, mid, true, 0.2 * d), crossings(&v, mid, false, 0.2 * d)); let period = if up.len() > 1 { (up[up.len() - 1] - up[0]) / (up.len() - 1) as f64 / r } else { f64::NAN }; let width = up.first().and_then(|u| down.iter().find(|d| *d > u).map(|d| (d - u) / r)).unwrap_or(f64::NAN);
        let edge = |at: Option<&f64>, rise: bool| { let Some(k) = at.map(|k| *k as usize) else { return f64::NAN; }; let (p, q) = if rise { (a + 0.1 * d, a + 0.9 * d) } else { (a + 0.9 * d, a + 0.1 * d) }; let s = if rise { 1.0 } else { -1.0 }; let cut = |i: usize, y: f64| i as f64 + (y - v[i]) / (v[i + 1] - v[i]); let Some(i) = (0..=k.min(v.len() - 2)).rev().find(|&i| s * (v[i] - p) <= 0.0) else { return f64::NAN; }; let Some(j) = (i..v.len() - 1).find(|&j| s * (v[j + 1] - q) >= 0.0) else { return f64::NAN; }; (cut(j, q) - cut(i, p)) / r };
        Ok(vec![n(a), n(b), n(period), n(1.0 / period), n(100.0 * width / period), n(width), n(edge(up.first(), true)), n(edge(down.first(), false))]) })),
    ("sig_crossings", Do(|x| { let v = nums(x[0]); let (l, h) = (x[1].num(), x[3].num().abs()); let mut c = if x[2].int() == 1 { vec![] } else { crossings(&v, l, true, h) }; if x[2].int() != 0 { c.extend(crossings(&v, l, false, h)); } c.sort_by(f64::total_cmp); Ok(vec![arr(c.clone()), i(c.len())]) })),
    ("sig_trigger", Do(|x| { let v = nums(x[0]); let c = crossings(&v, x[1].num(), x[2].int() == 0, x[3].num().abs()); let a = c.first().map(|c| (c.ceil() as i64 - x[4].int() as i64).max(0) as usize); Ok(vec![arr(a.map_or(vec![], |a| v[a..].to_vec())), Value::Bool(a.is_some()), n(c.first().copied().unwrap_or(f64::NAN))]) })),
    ("sig_limits", Do(|x| { let (v, lo, hi) = (nums(x[0]), nums(x[1]), nums(x[2])); let of = |l: &[f64], k: usize, none: f64| l.get(k).or(l.last()).copied().unwrap_or(none); let bad: Vec<f64> = (0..v.len()).filter(|&k| !(v[k] >= of(&lo, k, f64::NEG_INFINITY) && v[k] <= of(&hi, k, f64::INFINITY))).map(|k| k as f64).collect(); Ok(vec![Value::Bool(bad.is_empty()), arr(bad)]) })),
    ("sig_octaves", Do(|x| { let v = nums(x[0]); let l = v.len(); need(l > 8, "The signal is too short.")?; let r = x[1].num(); let per = if x[2].int() == 0 { 1.0 } else { 3.0 }; let w = window(1, l, 0.0); let s: f64 = w.iter().map(|w| w * w).sum::<f64>() * l as f64; let p: Vec<f64> = fft(&v.iter().zip(&w).map(|(v, w)| C::new(v * w, 0.0)).collect::<Vec<_>>(), false)[..l / 2 + 1].iter().map(|c| 2.0 * c.norm_sqr() / s).collect(); let half = 2f64.powf(0.5 / per); let first = (per * (20.0 / 1000f64).log2()).ceil() as i32; let f: Vec<f64> = (first..).map(|k| 1000.0 * 2f64.powf(k as f64 / per)).take_while(|f| f * half < r / 2.0 && *f < 21000.0).collect(); let y = f.iter().map(|f| db(p.iter().enumerate().filter(|(k, _)| { let q = *k as f64 * r / l as f64; q >= f / half && q < f * half }).map(|p| p.1).sum::<f64>()).max(-200.0)).collect(); Ok(vec![arr(f), arr(y)]) })),
    ("sig_a_weight", Do(|x| { let a = |f: f64| { let q = f * f; 12194f64.powi(2) * q * q / ((q + 20.6f64.powi(2)) * ((q + 107.7f64.powi(2)) * (q + 737.9f64.powi(2))).sqrt() * (q + 12194f64.powi(2))) }; let s = a(1000.0); Ok(vec![arr(by_frequency(&nums(x[0]), x[1].num(), |f| a(f) / s))]) })),
];
