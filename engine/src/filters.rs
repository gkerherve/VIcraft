//! Digital filters: the classical designs, as sections of second order.
use crate::{linear as la, maths};
use rustfft::num_complex::Complex;
use std::f64::consts::{FRAC_PI_2, PI};

pub type C = Complex<f64>;
const J: C = C { re: 0.0, im: 1.0 };
fn re(v: f64) -> C { C::new(v, 0.0) }

/// b0 b1 b2 and a1 a2; a0 is 1.
#[derive(Clone, Copy, Debug)]
pub struct Section { b: [f64; 3], a: [f64; 2] }
impl Section {
    pub fn at(&self, turn: C) -> C {
        let q = turn.conj();
        (self.b[0] + q * (self.b[1] + q * self.b[2])) / (1.0 + q * (self.a[0] + q * self.a[1]))
    }
}

/// What a filter shall do. Frequencies are parts of the sampling rate.
pub struct Ask { pub band: i32, pub design: i32, pub order: usize, pub low: f64, pub high: f64, pub ripple: f64, pub stop: f64 }

/// Moduli that go to 0 quickly (Landen); for the elliptic design.
fn landen(mut k: f64) -> Vec<f64> { (0..8).map(|_| { k = (k / (1.0 + (1.0 - k * k).max(0.0).sqrt())).powi(2); k }).take_while(|k| *k > 1e-17).collect() }
fn grown(k: f64, w: C) -> C { landen(k).iter().rev().fold(w, |w, v| (1.0 + v) * w / (1.0 + w * w * *v)) }
fn cde(u: C, k: f64) -> C { grown(k, (u * FRAC_PI_2).cos()) }
fn sne(u: C, k: f64) -> C { grown(k, (u * FRAC_PI_2).sin()) }
fn asne(mut w: C, k: f64) -> C {
    let mut before = k;
    for v in landen(k) { w = w / (1.0 + (1.0 - w * w * before * before).sqrt()) * 2.0 / (1.0 + v); before = v; }
    1.0 - w.acos() / FRAC_PI_2
}

/// Zeros and poles of the low-pass with its edge at 1, and its gain at 0.
fn prototype(q: &Ask) -> Result<(Vec<C>, Vec<C>, f64), String> {
    let n = q.order;
    let turn = |k: usize| PI * (2 * k + 1) as f64 / (2 * n) as f64;
    let part = |db: f64| (10f64.powf(db / 10.0) - 1.0).sqrt();
    if q.design != 0 && q.design != 3 && !(q.ripple > 0.0 && q.stop > q.ripple) { return Err("The ripple must be above 0 dB, and the attenuation larger than the ripple.".into()); }
    Ok(match q.design {
        1 | 2 => {
            let e = if q.design == 1 { part(q.ripple) } else { 1.0 / part(q.stop) };
            let m = (1.0 / e).asinh() / n as f64;
            let p: Vec<C> = (0..n).map(|k| C::new(-m.sinh() * turn(k).sin(), m.cosh() * turn(k).cos())).collect();
            if q.design == 1 { (vec![], p, if n % 2 == 0 { 1.0 / (1.0 + e * e).sqrt() } else { 1.0 }) }
            else { ((0..n).filter(|k| 2 * k + 1 != n).map(|k| J / turn(k).cos()).collect(), p.iter().map(|p| 1.0 / p).collect(), 1.0) }
        }
        3 => {
            // Reverse Bessel polynomial, then the edge at −3 dB.
            let mut c = vec![1.0; n + 1];
            for k in (0..n).rev() { c[k] = c[k + 1] * ((2 * n - k) * (k + 1)) as f64 / (2 * (n - k)) as f64; }
            let p: Vec<C> = maths::roots(&c)?.into_iter().map(|(a, b)| C::new(a, b)).collect();
            let size = |w: f64| p.iter().map(|p| (p / (J * w - p)).norm()).product::<f64>();
            let (mut a, mut b) = (0.0, 100.0);
            for _ in 0..100 { let m = (a + b) / 2.0; if size(m) > 0.5f64.sqrt() { a = m } else { b = m } }
            (vec![], p.iter().map(|p| p / a).collect(), 1.0)
        }
        4 => {
            let (e, k1) = (part(q.ripple), part(q.ripple) / part(q.stop));
            let us: Vec<f64> = (1..=n / 2).map(|i| (2 * i - 1) as f64 / n as f64).collect();
            // The degree equation gives the steepness.
            let kc = (1.0 - k1 * k1).sqrt();
            let kp = kc.powi(n as i32) * us.iter().map(|u| sne(re(*u), kc).re.powi(4)).product::<f64>();
            let k = if n == 1 { k1 } else { (1.0 - kp * kp).sqrt() };
            let v = -J * asne(J / e, k1) / n as f64;
            let (mut z, mut p) = (vec![], vec![]);
            for u in us {
                let a = J / (k * cde(re(u), k));
                let b = J * cde(u - J * v, k);
                z.extend([a, a.conj()]);
                p.extend([b, b.conj()]);
            }
            if n % 2 == 1 { p.push(re((J * sne(J * v, k)).re)); }
            (z, p, if n % 2 == 0 { 10f64.powf(-q.ripple / 20.0) } else { 1.0 })
        }
        _ => (vec![], (0..n).map(|k| C::new(-turn(k).sin(), turn(k).cos())).collect(), 1.0),
    })
}

/// Roots two by two, the complex ones with their mirror image.
fn twos(roots: &[C], far: bool) -> Vec<(C, C)> {
    let line = |r: &C| r.im.abs() < 1e-10 * (1.0 + r.norm());
    let mut out: Vec<(C, C)> = roots.iter().filter(|r| !line(r) && r.im > 0.0).map(|r| (*r, r.conj())).collect();
    let mut on: Vec<f64> = roots.iter().filter(|r| line(r)).map(|r| r.re).collect();
    on.sort_by(f64::total_cmp);
    while let Some(a) = on.pop() { let b = if on.is_empty() { 0.0 } else if far { on.remove(0) } else { on.pop().unwrap() }; out.push((re(a), re(b))); }
    out
}

pub fn design(q: &Ask) -> Result<Vec<Section>, String> {
    if !(1..=20).contains(&q.order) { return Err("The order of a filter goes from 1 to 20.".into()); }
    let ok = |f: f64| f > 0.0 && f < 0.5;
    let both = q.band >= 2;
    if !ok(q.low) || both && !(ok(q.high) && q.high > q.low) { return Err(if both { "A band needs 0 < low cutoff < high cutoff < half the sampling rate." } else { "The cutoff must lie between 0 and half the sampling rate." }.into()); }
    let (z, p, gain) = prototype(q)?;
    let w = |f: f64| (PI * f).tan();
    let (a, b) = (w(q.low), if both { w(q.high) } else { 0.0 });
    let (mid, wide) = ((a * b).sqrt(), b - a);
    let split = |s: C| { let h = s * wide / 2.0; let d = (h * h - mid * mid).sqrt(); [h + d, h - d] };
    let move_ = |s: &C| -> Vec<C> { match q.band { 1 => vec![a / s], 2 => split(*s).to_vec(), 3 => split(1.0 / s).to_vec(), _ => vec![s * a] } };
    let round = |s: C| (1.0 + s) / (1.0 - s);
    let poles: Vec<C> = p.iter().flat_map(move_).map(round).collect();
    let mut zeros: Vec<C> = z.iter().flat_map(move_).map(round).collect();
    // The others lie at infinity, and go where the kind of filter puts them.
    for _ in z.len()..p.len() { match q.band { 1 => zeros.push(re(1.0)), 2 => zeros.extend([re(1.0), re(-1.0)]), 3 => zeros.extend([round(J * mid), round(-J * mid)]), _ => zeros.push(re(-1.0)) } }
    let at = match q.band { 1 => re(-1.0), 2 => round(J * mid), _ => re(1.0) };
    let mut free = twos(&zeros, true);
    let mut poles = twos(&poles, false);
    // The sharpest pole takes the zeros nearest to it.
    poles.sort_by(|a, b| b.0.norm().total_cmp(&a.0.norm()));
    let mut out: Vec<Section> = poles.iter().map(|p| {
        let k = (0..free.len()).min_by(|&i, &j| (free[i].0 - p.0).norm().total_cmp(&(free[j].0 - p.0).norm())).unwrap();
        let z = free.swap_remove(k);
        let mut s = Section { b: [1.0, -(z.0 + z.1).re, (z.0 * z.1).re], a: [-(p.0 + p.1).re, (p.0 * p.1).re] };
        let g = s.at(at).norm();
        s.b.iter_mut().for_each(|b| *b /= g);
        s
    }).collect();
    out[0].b.iter_mut().for_each(|b| *b *= gain);
    out.reverse();
    Ok(out)
}

pub fn answer(f: &[Section], part: f64) -> C { let t = C::from_polar(1.0, 2.0 * PI * part); f.iter().map(|s| s.at(t)).product() }

/// `rest`: as if the first value had been there for ever; else from nothing.
pub fn run(f: &[Section], v: &[f64], rest: bool) -> Vec<f64> {
    let mut v = v.to_vec();
    for s in f {
        let (b, a) = (s.b, s.a);
        let (mut z1, mut z2) = (0.0, 0.0);
        if rest && !v.is_empty() {
            let y = v[0] * (b[0] + b[1] + b[2]) / (1.0 + a[0] + a[1]);
            z2 = b[2] * v[0] - a[1] * y;
            z1 = b[1] * v[0] - a[0] * y + z2;
        }
        for x in &mut v {
            let y = b[0] * *x + z1;
            z1 = b[1] * *x - a[0] * y + z2;
            z2 = b[2] * *x - a[1] * y;
            *x = y;
        }
    }
    v
}
/// Forwards and backwards, so that nothing is delayed.
pub fn both_ways(f: &[Section], v: &[f64]) -> Vec<f64> {
    let n = v.len();
    if n < 2 { return v.to_vec(); }
    let pad = (n - 1).min(6 * f.len() + 9).max(1);
    let mut w: Vec<f64> = (1..=pad).rev().map(|k| 2.0 * v[0] - v[k]).chain(v.iter().copied()).chain((1..=pad).map(|k| 2.0 * v[n - 1] - v[n - 1 - k])).collect();
    for _ in 0..2 { w = run(f, &w, true); w.reverse(); }
    w[pad..pad + n].to_vec()
}
/// One that takes a single frequency out, `sharp` times narrower than it is high.
pub fn notch(part: f64, sharp: f64) -> Section {
    let (w, q) = (2.0 * PI * part, (2.0 * PI * part).sin() / (2.0 * sharp));
    let n = 1.0 / (1.0 + q);
    Section { b: [n, -2.0 * w.cos() * n, n], a: [-2.0 * w.cos() * n, (1.0 - q) * n] }
}

/// Weights of the points in a window for the polynomial through them, or its
/// slope, at the point `at` (Savitzky and Golay).
pub fn savgol(width: usize, order: usize, slope: usize, at: usize) -> Result<Vec<f64>, String> {
    let half = (width as f64 / 2.0).max(1.0);
    let v: la::Mat = (0..width).map(|k| (0..=order).map(|p| ((k as f64 - at as f64) / half).powi(p as i32)).collect()).collect();
    let grow = (1..=slope).map(|k| k as f64 / half).product::<f64>();
    Ok(la::pseudo(&v)?.swap_remove(slope).into_iter().map(|w| w * grow).collect())
}
