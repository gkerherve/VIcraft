//! The mathematics palette beyond the common functions of `ops`: one table
//! from a block's name to what it does.
use crate::formula::Formula;
use crate::linear::{self as la, Mat};
use crate::ops::random;
use crate::special as sp;
use crate::value::*;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

type Done = Result<Vec<Value>, String>;
#[derive(Clone, Copy)]
pub enum Rule {
    /// Element by element, of one input or two.
    One(fn(f64) -> f64),
    Two(fn(f64, f64) -> f64),
    /// From the inputs to the outputs.
    Do(fn(&[&Value]) -> Done),
}
use Rule::*;

pub fn nums(v: &Value) -> Vec<f64> { v.floats().into_owned() }
pub fn mat(v: &Value) -> Mat { v.items().iter().map(nums).collect() }
pub fn n(v: f64) -> Value { Value::Num(v) }
pub fn i(v: usize) -> Value { Value::Int(v.min(i32::MAX as usize) as i32) }
pub fn put(m: Mat) -> Value { Value::List(Arc::new(m.into_iter().map(Value::nums).collect())) }
pub fn arr(v: Vec<f64>) -> Value { Value::nums(v) }
/// A whole number of things to make.
pub fn many(v: &Value) -> usize { (v.int().max(0) as usize).min(20_000_000) }
fn need(ok: bool, what: &str) -> Result<(), String> { if ok { Ok(()) } else { Err(what.into()) } }

pub fn mean(v: &[f64]) -> f64 { v.iter().sum::<f64>() / v.len() as f64 }
/// Of a sample: divided by n − 1.
pub fn var(v: &[f64]) -> f64 { let m = mean(v); v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / (v.len() as f64 - 1.0) }
fn sorted(v: &[f64]) -> Vec<f64> { let mut s = v.to_vec(); s.sort_by(f64::total_cmp); s }
/// Between the two nearest, as LabVIEW and most others do.
pub fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() || p.is_nan() { return f64::NAN; }
    let at = (p / 100.0).clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
    let k = at as usize;
    let next = sorted[(k + 1).min(sorted.len() - 1)];
    sorted[k] + (next - sorted[k]) * (at - k as f64)
}
fn cov(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    let (ma, mb) = (mean(&a[..n]), mean(&b[..n]));
    (0..n).map(|k| (a[k] - ma) * (b[k] - mb)).sum::<f64>() / (n as f64 - 1.0)
}
fn moment(v: &[f64], p: i32) -> f64 { let m = mean(v); v.iter().map(|x| (x - m).powi(p)).sum::<f64>() / v.len() as f64 }
/// Ranks from 1; equal ones share the mean of theirs.
fn ranks(v: &[f64]) -> Vec<f64> {
    let mut order: Vec<usize> = (0..v.len()).collect();
    order.sort_by(|&a, &b| v[a].total_cmp(&v[b]));
    let mut out = vec![0.0; v.len()];
    let mut k = 0;
    while k < order.len() {
        let end = (k..order.len()).take_while(|&j| v[order[j]] == v[order[k]]).last().unwrap();
        for &j in &order[k..=end] { out[j] = (k + end) as f64 / 2.0 + 1.0; }
        k = end + 1;
    }
    out
}

/// Polynomials: the coefficient of x⁰ first, as in LabVIEW.
pub fn poly(c: &[f64], x: f64) -> f64 { c.iter().rev().fold(0.0, |s, c| s * x + c) }
fn poly_times(a: &[f64], b: &[f64]) -> Vec<f64> {
    if a.is_empty() || b.is_empty() { return vec![]; }
    let mut out = vec![0.0; a.len() + b.len() - 1];
    for (k, x) in a.iter().enumerate() { for (j, y) in b.iter().enumerate() { out[k + j] += x * y; } }
    out
}
/// All roots together (Durand and Kerner), real and imaginary parts, by size.
pub fn roots(c: &[f64]) -> Result<Vec<(f64, f64)>, String> {
    let end = c.iter().rposition(|v| *v != 0.0).ok_or("The polynomial is 0 everywhere.")?;
    let zeros = c.iter().position(|v| *v != 0.0).unwrap();
    let c = &c[zeros..=end];
    let n = c.len() - 1;
    let c: Vec<f64> = c.iter().map(|v| v / c[n]).collect();
    let mul = |a: (f64, f64), b: (f64, f64)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
    let over = |a: (f64, f64), b: (f64, f64)| { let d = b.0 * b.0 + b.1 * b.1; ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d) };
    let far = (0..n).map(|k| c[k].abs().powf(1.0 / (n - k) as f64)).fold(0.0, f64::max);
    let mut z: Vec<(f64, f64)> = (0..n).map(|k| { let a = TAU * k as f64 / n as f64 + 0.4; (far * a.cos(), far * a.sin()) }).collect();
    for _ in 0..500 {
        let mut moved = 0.0f64;
        for k in 0..n {
            let top = c.iter().rev().fold((0.0, 0.0), |s, c| { let q = mul(s, z[k]); (q.0 + c, q.1) });
            let bottom = (0..n).filter(|&j| j != k).fold((1.0, 0.0), |s, j| mul(s, (z[k].0 - z[j].0, z[k].1 - z[j].1)));
            let d = over(top, bottom);
            if !(d.0.is_finite() && d.1.is_finite()) { continue; }
            z[k] = (z[k].0 - d.0, z[k].1 - d.1);
            moved = moved.max(d.0.hypot(d.1));
        }
        if moved < far * 1e-16 { break; }
    }
    // What is real but for rounding is real.
    z.iter_mut().filter(|q| q.1.abs() < 1e-9 * far.max(1e-300)).for_each(|q| q.1 = 0.0);
    z.extend(std::iter::repeat_n((0.0, 0.0), zeros));
    z.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    Ok(z)
}

/// The best sum of given columns: coefficients and their standard errors.
pub fn least_squares(columns: &Mat, y: &[f64]) -> Result<(Vec<f64>, Vec<f64>), String> {
    let (n, p) = (y.len(), columns.len());
    need(n >= p && p > 0, "There are fewer points than numbers to find.")?;
    // Of like size, so that no digits are lost.
    let scale: Vec<f64> = columns.iter().map(|c| la::dot(c, c).sqrt().max(1e-300)).collect();
    let a: Mat = (0..n).map(|k| (0..p).map(|j| columns[j][k] / scale[j]).collect()).collect();
    let (q, r) = la::qr(&a)?;
    need((0..p).all(|k| r[k][k] > 1e-13), "The points do not settle all the numbers: some columns say the same.")?;
    let qy: Vec<f64> = (0..p).map(|j| (0..n).map(|k| q[k][j] * y[k]).sum()).collect();
    let back = |b: &[f64]| { let mut x = vec![0.0; p]; for i in (0..p).rev() { x[i] = (b[i] - (i + 1..p).map(|j| r[i][j] * x[j]).sum::<f64>()) / r[i][i]; } x };
    let x = back(&qy);
    let rest: f64 = (0..n).map(|k| (y[k] - la::dot(&a[k], &x)).powi(2)).sum::<f64>() / (n - p).max(1) as f64;
    let mut e = vec![0.0; p];
    for j in 0..p { back(&la::unit(p)[j]).iter().enumerate().for_each(|(k, v)| e[k] += v * v); }
    Ok((x.iter().zip(&scale).map(|(x, s)| x / s).collect(), e.iter().zip(&scale).map(|(v, s)| (v * rest).sqrt() / s).collect()))
}
fn r2(y: &[f64], fit: &[f64]) -> f64 {
    let m = mean(y);
    1.0 - y.iter().zip(fit).map(|(a, b)| (a - b).powi(2)).sum::<f64>() / y.iter().map(|a| (a - m).powi(2)).sum::<f64>()
}
fn pairs(x: &[&Value]) -> (Vec<f64>, Vec<f64>) {
    let (mut a, mut b) = (nums(x[0]), nums(x[1]));
    let n = a.len().min(b.len());
    a.truncate(n);
    b.truncate(n);
    (a, b)
}
/// Any formula (Levenberg and Marquardt): the numbers and their errors.
pub fn nonlinear(f: &dyn Fn(f64, &[f64]) -> f64, x: &[f64], y: &[f64], start: &[f64]) -> Result<(Vec<f64>, Vec<f64>), String> {
    let p = start.len();
    need(x.len() >= p && p > 0, "There are fewer points than numbers to find.")?;
    let miss = |a: &[f64]| x.iter().zip(y).map(|(x, y)| (y - f(*x, a)).powi(2)).sum::<f64>();
    let (mut a, mut soft) = (start.to_vec(), 1e-3);
    let mut now = miss(&a);
    need(now.is_finite(), "With the first guess the formula gives no numbers. Choose another guess.")?;
    let slopes = |a: &[f64]| -> Mat { (0..p).map(|j| {
        let h = 1e-6 * a[j].abs().max(1e-4);
        let (mut u, mut l) = (a.to_vec(), a.to_vec());
        u[j] += h;
        l[j] -= h;
        x.iter().map(|x| (f(*x, &u) - f(*x, &l)) / (2.0 * h)).collect()
    }).collect() };
    let mut last;
    for _ in 0..200 {
        last = slopes(&a);
        let rest: Vec<f64> = x.iter().zip(y).map(|(x, y)| y - f(*x, &a)).collect();
        let g: Mat = last.iter().map(|c| vec![la::dot(c, &rest)]).collect();
        let h: Mat = last.iter().map(|c| last.iter().map(|d| la::dot(c, d)).collect()).collect();
        let (mut better, before) = (false, now);
        for _ in 0..30 {
            let mut m = h.clone();
            for k in 0..p { m[k][k] += soft * h[k][k].max(1e-30); }
            if let Ok(d) = la::solve(&m, &g) {
                let next: Vec<f64> = a.iter().zip(&d).map(|(a, d)| a + d[0]).collect();
                let v = miss(&next);
                if v.is_finite() && v <= now {
                    (a, now, better) = (next, v, true);
                    soft = (soft / 10.0).max(1e-12);
                    break;
                }
            }
            soft *= 10.0;
        }
        if !better || before - now <= 1e-14 * before { break; }
    }
    last = slopes(&a);
    let h: Mat = last.iter().map(|c| last.iter().map(|d| la::dot(c, d)).collect()).collect();
    let s2 = now / (x.len() - p).max(1) as f64;
    let e = la::pseudo(&h).map(|m| (0..p).map(|k| (m[k][k].max(0.0) * s2).sqrt()).collect()).unwrap_or(vec![f64::NAN; p]);
    Ok((a, e))
}

/// Second derivatives of the natural spline.
fn bends(x: &[f64], y: &[f64]) -> Vec<f64> {
    let n = x.len();
    let (mut c, mut d) = (vec![0.0; n], vec![0.0; n]);
    for k in 1..n.max(1) - 1 {
        let (h, g) = (x[k] - x[k - 1], x[k + 1] - x[k]);
        let m = 2.0 * (h + g) - h * c[k - 1];
        c[k] = g / m;
        d[k] = (6.0 * ((y[k + 1] - y[k]) / g - (y[k] - y[k - 1]) / h) - h * d[k - 1]) / m;
    }
    for k in (0..n.max(1) - 1).rev() { d[k] -= c[k] * d[k + 1]; }
    d
}
/// Steepness at each point that adds no waves (Fritsch and Carlson).
fn gentle(x: &[f64], y: &[f64]) -> Vec<f64> {
    let n = x.len();
    let s: Vec<f64> = (1..n).map(|k| (y[k] - y[k - 1]) / (x[k] - x[k - 1])).collect();
    (0..n).map(|k| if k == 0 { s[0] } else if k == n - 1 { s[n - 2] } else if s[k - 1] * s[k] <= 0.0 { 0.0 } else {
        let (h, g) = (x[k] - x[k - 1], x[k + 1] - x[k]);
        3.0 * (h + g) / ((2.0 * g + h) / s[k - 1] + (g + 2.0 * h) / s[k])
    }).collect()
}
/// Points in rising order, none twice.
fn tidy(x: &[&Value]) -> Result<(Vec<f64>, Vec<f64>), String> {
    let (a, b) = pairs(x);
    let mut p: Vec<(f64, f64)> = a.into_iter().zip(b).filter(|p| p.0.is_finite()).collect();
    p.sort_by(|a, b| a.0.total_cmp(&b.0));
    p.dedup_by(|a, b| a.0 == b.0);
    need(p.len() > 1, "This needs at least two points with different X.")?;
    Ok(p.into_iter().unzip())
}
fn between(x: &[f64], y: &[f64], method: i32) -> impl Fn(f64) -> f64 {
    let (x, y) = (x.to_vec(), y.to_vec());
    let more = match method { 2 => bends(&x, &y), 3 => gentle(&x, &y), _ => vec![] };
    move |q| {
        let k = x.partition_point(|v| *v <= q).clamp(1, x.len() - 1) - 1;
        let h = x[k + 1] - x[k];
        let t = (q - x[k]) / h;
        match method {
            0 => y[if t < 0.5 { k } else { k + 1 }],
            2 => (1.0 - t) * y[k] + t * y[k + 1] + h * h / 6.0 * (((1.0 - t).powi(3) - (1.0 - t)) * more[k] + (t.powi(3) - t) * more[k + 1]),
            3 => { let (a, b) = (t * t, t * t * t); (2.0 * b - 3.0 * a + 1.0) * y[k] + (b - 2.0 * a + t) * h * more[k] + (3.0 * a - 2.0 * b) * y[k + 1] + (b - a) * h * more[k + 1] }
            _ => y[k] + (y[k + 1] - y[k]) * t,
        }
    }
}
/// The shape of `like` with each number changed.
fn each(like: &Value, f: &dyn Fn(f64) -> f64) -> Value {
    match like {
        Value::Nums(v) => arr(v.iter().map(|x| f(*x)).collect()),
        v if v.is_array() => { let l: Vec<Value> = v.items().iter().map(|v| each(v, f)).collect(); if matches!(l.first(), Some(Value::Num(_)) | None) { arr(l.iter().map(Value::num).collect()) } else { Value::List(Arc::new(l)) } }
        v => n(f(v.num())),
    }
}

fn formula_x(v: &Value) -> Result<Formula, String> { Formula::read(v.str(), &["x"]) }
/// Halves the way to the zero between a and b, faster where it can (Brent's idea with the secant).
fn zero(f: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64) -> Option<f64> {
    let (mut fa, mut fb) = (f(a), f(b));
    if fa == 0.0 { return Some(a); }
    if fb == 0.0 { return Some(b); }
    if fa * fb > 0.0 || !(fa * fb).is_finite() { return None; }
    for k in 0..300 {
        let s = b - fb * (b - a) / (fb - fa);
        let m = if k % 3 == 2 || !(s > a.min(b) && s < a.max(b)) { (a + b) / 2.0 } else { s };
        let fm = f(m);
        if fm == 0.0 || (b - a).abs() <= 1e-15 * (a.abs() + b.abs()) { return Some(m); }
        if fa * fm < 0.0 { (b, fb) = (m, fm) } else { (a, fa) = (m, fm) }
    }
    Some((a + b) / 2.0)
}
/// Downhill with a simplex (Nelder and Mead).
fn lowest(f: &dyn Fn(&[f64]) -> f64, start: &[f64]) -> (Vec<f64>, f64) {
    let p = start.len();
    let mut s: Vec<(Vec<f64>, f64)> = (0..=p).map(|k| { let mut v = start.to_vec(); if k > 0 { v[k - 1] += if v[k - 1] == 0.0 { 0.1 } else { 0.1 * v[k - 1].abs() }; } let y = f(&v); (v, y) }).collect();
    let safe = |y: f64| if y.is_nan() { f64::INFINITY } else { y };
    for _ in 0..4000 {
        s.sort_by(|a, b| safe(a.1).total_cmp(&safe(b.1)));
        if (safe(s[p].1) - safe(s[0].1)).abs() <= 1e-15 * s[0].1.abs() + 1e-300 { break; }
        let mid: Vec<f64> = (0..p).map(|j| s[..p].iter().map(|v| v.0[j]).sum::<f64>() / p as f64).collect();
        let go = |t: f64| { let v: Vec<f64> = (0..p).map(|j| mid[j] + t * (s[p].0[j] - mid[j])).collect(); let y = safe(f(&v)); (v, y) };
        let r = go(-1.0);
        if r.1 < s[0].1 { let e = go(-2.0); s[p] = if e.1 < r.1 { e } else { r }; }
        else if r.1 < safe(s[p - 1].1) { s[p] = r; }
        else {
            let c = if r.1 < safe(s[p].1) { go(-0.5) } else { go(0.5) };
            if c.1 < safe(s[p].1).min(r.1) { s[p] = c; } else {
                let best = s[0].0.clone();
                for q in &mut s[1..] { q.0.iter_mut().zip(&best).for_each(|(a, b)| *a = (*a + b) / 2.0); q.1 = f(&q.0); }
            }
        }
    }
    s.sort_by(|a, b| safe(a.1).total_cmp(&safe(b.1)));
    s.swap_remove(0)
}
/// The solution at even steps, fourth order (Runge and Kutta), ten finer steps to each.
fn ode(f: &dyn Fn(f64, &[f64]) -> Vec<f64>, start: &[f64], a: f64, b: f64, steps: usize) -> (Vec<f64>, Mat) {
    const FINE: usize = 10;
    let h = (b - a) / (steps * FINE) as f64;
    let (mut y, mut ts, mut out) = (start.to_vec(), vec![a], vec![start.to_vec()]);
    for k in 0..steps * FINE {
        let t = a + k as f64 * h;
        let go = |d: &[f64], c: f64| y.iter().zip(d).map(|(y, d)| y + c * d).collect::<Vec<_>>();
        let k1 = f(t, &y);
        let k2 = f(t + h / 2.0, &go(&k1, h / 2.0));
        let k3 = f(t + h / 2.0, &go(&k2, h / 2.0));
        let k4 = f(t + h, &go(&k3, h));
        for j in 0..y.len() { y[j] += h / 6.0 * (k1[j] + 2.0 * k2[j] + 2.0 * k3[j] + k4[j]); }
        if (k + 1) % FINE == 0 { ts.push(a + (k + 1) as f64 * h); out.push(y.clone()); }
    }
    (ts, la::flip(&out))
}
fn is_prime(v: f64) -> bool {
    let n = v as u64;
    v >= 2.0 && v == v.floor() && v < 9e15 && (n < 4 || (n % 2 != 0 && (3..).step_by(2).take_while(|d| d * d <= n).all(|d| n % d != 0)))
}
fn gcd(a: f64, b: f64) -> f64 { let (mut a, mut b) = (a.round().abs(), b.round().abs()); while b > 0.0 { (a, b) = (b, a % b); } a }
pub fn gaussian() -> f64 { (-2.0 * (1.0 - random()).ln()).sqrt() * (TAU * random()).cos() }
fn poisson(m: f64) -> f64 {
    if m > 500.0 { return (m + m.sqrt() * gaussian()).round().max(0.0); }
    let (end, mut p, mut k) = ((-m).exp(), random(), 0.0);
    while p > end { p *= random(); k += 1.0; }
    k
}
fn two_tails(p: f64) -> f64 { (2.0 * p.min(1.0 - p)).min(1.0) }
fn rows_of(v: &Value) -> Vec<Vec<f64>> { mat(v).into_iter().filter(|r| !r.is_empty()).collect() }
fn fitted(y: &[f64], fit: Vec<f64>, mut first: Vec<Value>) -> Done { let r = r2(y, &fit); first.extend([arr(fit), n(r)]); Ok(first) }

pub const ALL: &[(&str, Rule)] = &[
    // Constants
    ("c_pi", Do(|_| Ok(vec![n(PI)]))), ("c_2pi", Do(|_| Ok(vec![n(TAU)]))), ("c_e", Do(|_| Ok(vec![n(std::f64::consts::E)]))), ("c_inf", Do(|_| Ok(vec![n(f64::INFINITY)]))), ("c_nan", Do(|_| Ok(vec![n(f64::NAN)]))), ("c_eps", Do(|_| Ok(vec![n(f64::EPSILON)]))),
    ("c_light", Do(|_| Ok(vec![n(299_792_458.0)]))), ("c_planck", Do(|_| Ok(vec![n(6.626_070_15e-34)]))), ("c_boltzmann", Do(|_| Ok(vec![n(1.380_649e-23)]))), ("c_avogadro", Do(|_| Ok(vec![n(6.022_140_76e23)]))), ("c_charge", Do(|_| Ok(vec![n(1.602_176_634e-19)]))), ("c_gas", Do(|_| Ok(vec![n(8.314_462_618_153_24)]))), ("c_gravity", Do(|_| Ok(vec![n(6.674_30e-11)]))), ("c_faraday", Do(|_| Ok(vec![n(96_485.332_123_310_02)]))), ("c_electron", Do(|_| Ok(vec![n(9.109_383_713_9e-31)]))),
    // Numeric
    ("sign", One(|x| if x == 0.0 || x.is_nan() { x } else { x.signum() })), ("trunc", One(f64::trunc)), ("frac", One(f64::fract)), ("cbrt", One(f64::cbrt)), ("round_to", Two(|x, s| if s == 0.0 { x } else { (x / s).round_ties_even() * s })), ("scale2", Two(|x, k| x * 2f64.powf(k.round()))),
    // Trigonometry
    ("asin", One(f64::asin)), ("acos", One(f64::acos)), ("atan", One(f64::atan)), ("sec", One(|x| 1.0 / x.cos())), ("csc", One(|x| 1.0 / x.sin())), ("cot", One(|x| 1.0 / x.tan())), ("asec", One(|x| (1.0 / x).acos())), ("acsc", One(|x| (1.0 / x).asin())), ("acot", One(|x| PI / 2.0 - x.atan())), ("sinc", One(sp::sinc)),
    ("sincos", Do(|x| Ok(vec![each(x[0], &f64::sin), each(x[0], &f64::cos)]))), ("deg2rad", One(f64::to_radians)), ("rad2deg", One(f64::to_degrees)), ("hypot", Two(f64::hypot)), ("wrap_angle", One(|a| a - TAU * ((a + PI) / TAU).floor())),
    ("sinh", One(f64::sinh)), ("cosh", One(f64::cosh)), ("tanh", One(f64::tanh)), ("asinh", One(f64::asinh)), ("acosh", One(f64::acosh)), ("atanh", One(f64::atanh)), ("sech", One(|x| 1.0 / x.cosh())), ("csch", One(|x| 1.0 / x.sinh())), ("coth", One(|x| 1.0 / x.tanh())),
    // Exponentials
    ("exp2", One(f64::exp2)), ("exp10", One(|x| 10f64.powf(x))), ("expm1", One(f64::exp_m1)), ("log2", One(f64::log2)), ("ln1p", One(f64::ln_1p)), ("logb", Two(|x, b| x.ln() / b.ln())), ("root", Two(|x, k| if x < 0.0 && k.rem_euclid(2.0) == 1.0 { -(-x).powf(1.0 / k) } else { x.powf(1.0 / k) })), ("logistic", One(|x| 1.0 / (1.0 + (-x).exp()))), ("to_db", One(|x| 20.0 * x.log10())), ("from_db", One(|x| 10f64.powf(x / 20.0))),
    // Whole numbers
    ("gcd", Two(gcd)), ("lcm", Two(|a, b| { let g = gcd(a, b); if g == 0.0 { 0.0 } else { (a.round() * b.round()).abs() / g } })), ("factorial", One(|x| if x < 0.0 { f64::NAN } else { sp::gamma(x.round() + 1.0) })), ("binomial", Two(sp::choose)), ("permutations", Two(|a, k| if k > a || k < 0.0 { 0.0 } else { (0..k.round().min(1e6) as u64).map(|i| a.round() - i as f64).product() })), ("mod", Two(|a, b| a - b * (a / b).floor())), ("rem", Two(|a, b| a % b)),
    ("is_prime", Do(|x| Ok(vec![Value::Bool(is_prime(x[0].num()))]))),
    ("factors", Do(|x| { let (mut v, mut d, mut out) = (x[0].num().round().abs(), 2.0, vec![]); need(v < 1e14, "The number is too large to take apart.")?; while d * d <= v { while v % d == 0.0 { out.push(d); v /= d; } d += if d == 2.0 { 1.0 } else { 2.0 }; } if v > 1.0 { out.push(v); } Ok(vec![arr(out)]) })),
    ("primes", Do(|x| { let m = many(x[0]); let mut on = vec![true; m + 1]; let mut out = vec![]; for k in 2..=m { if on[k] { out.push(k as f64); let mut j = k * k; while j <= m { on[j] = false; j += k; } } } Ok(vec![arr(out)]) })),
    // Special functions
    ("gamma", One(sp::gamma)), ("ln_gamma", One(sp::ln_gamma)), ("digamma", One(sp::digamma)), ("beta", Two(sp::beta)), ("gamma_inc", Two(|a, x| sp::gamma_pq(a, x).0)), ("erf", One(sp::erf)), ("erfc", One(sp::erfc)),
    ("bessel_j", Two(sp::bessel_j)), ("bessel_y", Two(sp::bessel_y)), ("bessel_i", Two(sp::bessel_i)), ("bessel_k", Two(sp::bessel_k)), ("sin_int", One(sp::si)), ("cos_int", One(sp::ci)), ("exp_int", One(sp::ei)), ("elliptic_k", One(|m| sp::elliptic(m).0)), ("elliptic_e", One(|m| sp::elliptic(m).1)),
    ("chebyshev", Two(sp::chebyshev)), ("legendre", Two(sp::legendre)), ("hermite", Two(sp::hermite)), ("laguerre", Two(sp::laguerre)),
    // Formulas
    ("formula", Do(|x| { let f = Formula::read(x[0].str(), &["x", "a", "b", "c"])?; let (a, b, c) = (x[2].num(), x[3].num(), x[4].num()); Ok(vec![each(x[1], &|x| f.at(&[x, a, b, c]))]) })),
    ("formula_plot", Do(|x| { let f = formula_x(x[0])?; let (a, b, k) = (x[1].num(), x[2].num(), many(x[3])); let xs: Vec<f64> = (0..k).map(|j| if k < 2 { a } else { a + (b - a) * j as f64 / (k - 1) as f64 }).collect(); let ys = xs.iter().map(|x| f.at(&[*x])).collect(); Ok(vec![arr(xs.clone()), arr(ys), ]).map(|v| { let g = Value::Group(Arc::new(vec![v[0].clone(), v[1].clone()])); vec![v[0].clone(), v[1].clone(), g] }) })),
    ("formula_xy", Do(|x| { let f = Formula::read(x[0].str(), &["x", "y"])?; let (a, b) = (nums(x[1]), nums(x[2])); need(a.len() * b.len() <= 20_000_000, "That is too many points.")?; Ok(vec![put(b.iter().map(|y| a.iter().map(|x| f.at(&[*x, *y])).collect()).collect())]) })),
    // Arrays of numbers
    ("range", Do(|x| { let (a, b, s) = (x[0].num(), x[1].num(), x[2].num()); need(s != 0.0 && ((b - a) / s) < 2e7, "The step is 0, or far too small.")?; let k = ((b - a) / s + 1e-9).floor(); Ok(vec![arr(if k < 0.0 { vec![] } else { (0..=k as usize).map(|j| a + j as f64 * s).collect() })]) })),
    ("logspace", Do(|x| { let (a, b, k) = (x[0].num().log10(), x[1].num().log10(), many(x[2])); Ok(vec![arr((0..k).map(|j| 10f64.powf(a + (b - a) * j as f64 / k.saturating_sub(1).max(1) as f64)).collect())]) })),
    ("cumsum", Do(|x| { let mut s = 0.0; Ok(vec![arr(nums(x[0]).iter().map(|v| { s += v; s }).collect())]) })), ("cumprod", Do(|x| { let mut s = 1.0; Ok(vec![arr(nums(x[0]).iter().map(|v| { s *= v; s }).collect())]) })), ("array_product", Do(|x| Ok(vec![n(nums(x[0]).iter().product())]))),
    ("diff", Do(|x| Ok(vec![arr(nums(x[0]).windows(2).map(|w| w[1] - w[0]).collect())]))), ("normalise", Do(|x| { let v = nums(x[0]); let (lo, hi) = v.iter().filter(|v| v.is_finite()).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v))); Ok(vec![arr(v.iter().map(|v| (v - lo) / (hi - lo)).collect())]) })), ("zscore", Do(|x| { let v = nums(x[0]); let (m, s) = (mean(&v), var(&v).sqrt()); Ok(vec![arr(v.iter().map(|v| (v - m) / s).collect()), n(m), n(s)]) })),
    // Linear algebra
    ("mat_mul", Do(|x| Ok(vec![put(la::times(&mat(x[0]), &mat(x[1]))?)]))), ("mat_vec", Do(|x| { let v: Mat = nums(x[1]).into_iter().map(|v| vec![v]).collect(); Ok(vec![arr(la::times(&mat(x[0]), &v)?.into_iter().map(|r| r[0]).collect())]) })), ("dot", Do(|x| { let (a, b) = pairs(x); Ok(vec![n(la::dot(&a, &b))]) })),
    ("outer", Do(|x| { let b = nums(x[1]); Ok(vec![put(nums(x[0]).iter().map(|a| b.iter().map(|b| a * b).collect()).collect())]) })), ("cross", Do(|x| { let (a, b) = pairs(x); need(a.len() == 3, "The cross product is for vectors of three numbers.")?; Ok(vec![arr(vec![a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]])]) })),
    ("unit_vector", Do(|x| { let v = nums(x[0]); let l = la::dot(&v, &v).sqrt(); Ok(vec![arr(v.iter().map(|x| x / l).collect()), n(l)]) })), ("identity", Do(|x| { let k = many(x[0]); need(k <= 4000, "That is too large.")?; Ok(vec![put(la::unit(k))]) })), ("diag", Do(|x| { let v = nums(x[0]); need(v.len() <= 4000, "That is too large.")?; let mut m = la::unit(v.len()); for (k, v) in v.iter().enumerate() { m[k][k] = *v; } Ok(vec![put(m)]) })), ("diag_of", Do(|x| Ok(vec![arr(mat(x[0]).iter().enumerate().filter_map(|(k, r)| r.get(k).copied()).collect())]))),
    ("inverse", Do(|x| { let a = mat(x[0]); let k = la::square(&a)?; Ok(vec![put(la::solve(&a, &la::unit(k))?)]) })), ("pseudo_inverse", Do(|x| Ok(vec![put(la::pseudo(&mat(x[0]))?)]))), ("det", Do(|x| Ok(vec![n(la::det(&mat(x[0]))?)]))), ("trace", Do(|x| { let a = mat(x[0]); let k = la::square(&a)?; Ok(vec![n((0..k).map(|k| a[k][k]).sum())]) })), ("mat_rank", Do(|x| Ok(vec![i(la::rank(&mat(x[0]))?)]))),
    ("mat_norm", Do(|x| { let a = mat(x[0]); let abs = |m: &Mat| m.iter().map(|r| r.iter().map(|v| v.abs()).sum::<f64>()).fold(0.0, f64::max); la::even(&a)?; Ok(vec![n(match x[1].int() { 1 => abs(&la::flip(&a)), 2 => abs(&a), 3 => la::svd(&a)?.1.first().copied().unwrap_or(0.0), _ => a.iter().flatten().map(|v| v * v).sum::<f64>().sqrt() })]) })), ("mat_cond", Do(|x| { let s = la::svd(&mat(x[0]))?.1; Ok(vec![n(s.first().copied().unwrap_or(f64::NAN) / s.last().copied().unwrap_or(f64::NAN))]) })),
    ("solve", Do(|x| { let b: Mat = nums(x[1]).into_iter().map(|v| vec![v]).collect(); let a = mat(x[0]); let (r, c) = la::size(&a); need(r == b.len(), "The matrix needs a row for each number on the right side.")?; Ok(vec![arr(if r == c { la::solve(&a, &b)? } else { la::times(&la::pseudo(&a)?, &b)? }.into_iter().map(|r| r[0]).collect())]) })),
    ("lu", Do(|x| { let (f, order, _) = la::lu(&mat(x[0]))?; let k = f.len(); let l = (0..k).map(|i| (0..k).map(|j| if i == j { 1.0 } else if j < i { f[i][j] } else { 0.0 }).collect()).collect(); let u = (0..k).map(|i| (0..k).map(|j| if j >= i { f[i][j] } else { 0.0 }).collect()).collect(); let e = la::unit(k); Ok(vec![put(l), put(u), put(order.iter().map(|&k| e[k].clone()).collect())]) })), ("qr", Do(|x| { let (q, r) = la::qr(&mat(x[0]))?; Ok(vec![put(q), put(r)]) })), ("cholesky", Do(|x| Ok(vec![put(la::cholesky(&mat(x[0]))?)]))), ("svd", Do(|x| { let (u, s, v) = la::svd(&mat(x[0]))?; Ok(vec![put(u), arr(s), put(v)]) })),
    ("eigen", Do(|x| { let (v, m) = la::eigen(&mat(x[0]))?; Ok(vec![arr(v), put(m)]) })), ("eigen_any", Do(|x| { let a = mat(x[0]); need(a.len() <= 30, "This works for up to 30 rows. For a larger symmetric matrix use Eigenvalues and Vectors.")?; let (re, im) = roots(&la::characteristic(&a)?)?.into_iter().unzip(); Ok(vec![arr(re), arr(im)]) })),
    ("mat_power", Do(|x| { let mut a = mat(x[0]); let mut k = x[1].int(); let m = la::square(&a)?; if k < 0 { a = la::solve(&a, &la::unit(m))?; k = -k; } let mut out = la::unit(m); while k > 0 { if k & 1 == 1 { out = la::times(&out, &a)?; } a = la::times(&a, &a)?; k >>= 1; } Ok(vec![put(out)]) })), ("mat_exp", Do(|x| Ok(vec![put(la::exp(&mat(x[0]))?)]))), ("kronecker", Do(|x| { let (a, b) = (mat(x[0]), mat(x[1])); Ok(vec![put(a.iter().flat_map(|r| b.iter().map(move |q| r.iter().flat_map(|u| q.iter().map(move |v| u * v)).collect())).collect())]) })),
    // Fitting
    ("fit_poly", Do(|x| { let (a, b) = pairs(x); let d = x[2].int().clamp(0, 30) as usize; let m = mean(&a); let s = a.iter().map(|v| (v - m).abs()).fold(1e-300, f64::max); let cols: Mat = (0..=d).map(|k| a.iter().map(|v| ((v - m) / s).powi(k as i32)).collect()).collect(); let (c, _) = least_squares(&cols, &b)?; let step = [-m / s, 1.0 / s]; let mut own = vec![0.0; d + 1]; let mut pow = vec![1.0]; for v in &c { pow.iter().enumerate().for_each(|(k, p)| own[k] += v * p); pow = poly_times(&pow, &step); } let fit = a.iter().map(|v| poly(&c, (v - m) / s)).collect(); fitted(&b, fit, vec![arr(own)]) })),
    ("fit_exp", Do(|x| { let (a, b) = pairs(x); let up = mean(&b) >= 0.0; let lg: Vec<(f64, f64)> = a.iter().zip(&b).filter(|p| (*p.1 > 0.0) == up && *p.1 != 0.0).map(|p| (*p.0, p.1.abs().ln())).collect(); let (u, v): (Vec<_>, Vec<_>) = lg.into_iter().unzip(); let (m, c) = crate::signal::line(&u, &v); let first = [if up { c.exp() } else { -c.exp() }, m, 0.0]; let base = x[2].flag(); let f = |x: f64, p: &[f64]| p[0] * (p[1] * x).exp() + p.get(2).unwrap_or(&0.0); let (p, e) = nonlinear(&f, &a, &b, &first[..if base { 3 } else { 2 }])?; let fit = a.iter().map(|x| f(*x, &p)).collect(); fitted(&b, fit, vec![n(p[0]), n(p[1]), n(*p.get(2).unwrap_or(&0.0)), arr(e)]) })),
    ("fit_power", Do(|x| { let (a, b) = pairs(x); let (u, v): (Vec<_>, Vec<_>) = a.iter().zip(&b).filter(|p| *p.0 > 0.0 && *p.1 > 0.0).map(|p| (p.0.ln(), p.1.ln())).unzip(); need(u.len() > 1, "A power fit needs points with X and Y above 0.")?; let (m, c) = crate::signal::line(&u, &v); let f = |x: f64, p: &[f64]| p[0] * x.powf(p[1]); let (p, e) = nonlinear(&f, &a, &b, &[c.exp(), m])?; let fit = a.iter().map(|x| f(*x, &p)).collect(); fitted(&b, fit, vec![n(p[0]), n(p[1]), arr(e)]) })),
    ("fit_log", Do(|x| { let (a, b) = pairs(x); need(a.iter().all(|v| *v > 0.0), "A logarithm fit needs X above 0.")?; let (c, e) = least_squares(&vec![vec![1.0; a.len()], a.iter().map(|v| v.ln()).collect()], &b)?; let fit = a.iter().map(|x| c[0] + c[1] * x.ln()).collect(); fitted(&b, fit, vec![n(c[0]), n(c[1]), arr(e)]) })),
    ("fit_gauss", Do(|x| { let (a, b) = tidy(x)?; let (lo, k) = (b.iter().copied().fold(f64::INFINITY, f64::min), (0..b.len()).fold(0, |m, k| if b[k] > b[m] { k } else { m })); let w: f64 = (1..a.len()).map(|k| (b[k] - lo) * (a[k] - a[k - 1])).sum::<f64>() / (b[k] - lo).max(1e-300) / 2.5; let f = |x: f64, p: &[f64]| p[0] * (-0.5 * ((x - p[1]) / p[2]).powi(2)).exp() + p[3]; let (p, e) = nonlinear(&f, &a, &b, &[b[k] - lo, a[k], w.max(1e-12), lo])?; let (xs, ys) = pairs(x); let fit = xs.iter().map(|x| f(*x, &p)).collect(); fitted(&ys, fit, vec![n(p[0]), n(p[1]), n(p[2].abs()), n(p[3]), arr(e)]) })),
    ("fit_formula", Do(|x| { let (a, b) = pairs(x); let start = nums(x[3]); need((1..=8).contains(&start.len()), "Give a first guess for each of a, b, c… : one to eight numbers.")?; let names = ["x", "a", "b", "c", "d", "f", "g", "h", "k"]; let q = Formula::read(x[2].str(), &names[..=start.len()])?; let f = |x: f64, p: &[f64]| { let mut v = [0.0; 9]; v[0] = x; v[1..=p.len()].copy_from_slice(p); q.at(&v) }; let (p, e) = nonlinear(&f, &a, &b, &start)?; let fit = a.iter().map(|x| f(*x, &p)).collect(); fitted(&b, fit, vec![arr(p), arr(e)]) })),
    ("fit_linear", Do(|x| { let (cols, y) = (mat(x[0]), nums(x[1])); need(cols.iter().all(|c| c.len() == y.len()), "Each row of H must be as long as Y.")?; let (c, e) = least_squares(&cols, &y)?; let fit = (0..y.len()).map(|k| cols.iter().zip(&c).map(|(h, c)| c * h[k]).sum()).collect(); fitted(&y, fit, vec![arr(c), arr(e)]) })),
    ("fit_robust", Do(|x| { let (a, b) = pairs(x); need(a.len() <= 5000, "This fit takes up to 5000 points.")?; let mid = |v: Vec<f64>| percentile(&sorted(&v), 50.0); let m = mid((0..a.len()).flat_map(|i| (0..i).map(move |j| (i, j))).filter(|&(i, j)| a[i] != a[j]).map(|(i, j)| (b[i] - b[j]) / (a[i] - a[j])).collect()); let c = mid(a.iter().zip(&b).map(|(x, y)| y - m * x).collect()); fitted(&b, a.iter().map(|x| m * x + c).collect(), vec![n(m), n(c)]) })),
    ("fit_quality", Do(|x| { let (y, f) = pairs(x); let s: f64 = y.iter().zip(&f).map(|(a, b)| (a - b).powi(2)).sum(); let k = y.len() as f64; Ok(vec![n(r2(&y, &f)), n((s / k).sqrt()), n(s), arr(y.iter().zip(&f).map(|(a, b)| a - b).collect())]) })),
    // Interpolation
    ("interpolate", Do(|x| { let (a, b) = tidy(x)?; let f = between(&a, &b, x[3].int()); let (lo, hi, out) = (a[0], a[a.len() - 1], x[4].int()); Ok(vec![each(x[2], &|q| if out == 0 && !(lo..=hi).contains(&q) { f64::NAN } else { f(if out == 1 { q.clamp(lo, hi) } else { q }) })]) })),
    ("resample", Do(|x| { let (a, b) = tidy(x)?; let f = between(&a, &b, x[3].int()); let k = many(x[2]); let (lo, hi) = (a[0], a[a.len() - 1]); let xs: Vec<f64> = (0..k).map(|j| if j + 1 == k { hi } else { lo + (hi - lo) * j as f64 / k.saturating_sub(1).max(1) as f64 }).collect(); let ys = xs.iter().map(|x| f(*x)).collect(); Ok(vec![arr(xs), arr(ys)]) })),
    ("interpolate_poly", Do(|x| { let (a, b) = tidy(x)?; need(a.len() <= 60, "A polynomial through so many points makes no sense. Use a spline.")?; Ok(vec![each(x[2], &|q| { let mut c = b.clone(); for m in 1..a.len() { for k in 0..a.len() - m { c[k] = ((q - a[k + m]) * c[k] + (a[k] - q) * c[k + 1]) / (a[k] - a[k + m]); } } c[0] })]) })),
    ("threshold", Do(|x| { let (v, t) = (nums(x[0]), x[1].num()); Ok(vec![n(v.windows(2).position(|w| (w[0] <= t) != (w[1] <= t)).map_or(f64::NAN, |k| k as f64 + (t - v[k]) / (v[k + 1] - v[k])))]) })), ("interpolate_index", Do(|x| { let v = nums(x[0]); Ok(vec![each(x[1], &|q| percentile(&v, 100.0 * q / v.len().saturating_sub(1).max(1) as f64))]) })),
    ("interpolate_2d", Do(|x| { let m = mat(x[0]); la::even(&m)?; let (h, w) = la::size(&m); need(h > 0 && w > 0, "The table is empty.")?; let (r, c) = (x[1].num().clamp(0.0, (h - 1) as f64), x[2].num().clamp(0.0, (w - 1) as f64)); let (i, j) = (r as usize, c as usize); let (p, q) = (r - i as f64, c - j as f64); let (k, l) = ((i + 1).min(h - 1), (j + 1).min(w - 1)); Ok(vec![n((1.0 - p) * ((1.0 - q) * m[i][j] + q * m[i][l]) + p * ((1.0 - q) * m[k][j] + q * m[k][l]))]) })),
    // Integration and differentiation
    ("area_xy", Do(|x| { let (a, b) = pairs(x); Ok(vec![n((1..a.len()).map(|k| (a[k] - a[k - 1]) * (b[k] + b[k - 1]) / 2.0).sum())]) })),
    ("area_steps", Do(|x| { let (v, h) = (nums(x[0]), x[1].num()); let k = v.len(); if k < 2 { return Ok(vec![n(0.0)]); } let trap = |v: &[f64]| (v.iter().sum::<f64>() - (v[0] + v[v.len() - 1]) / 2.0) * h; let simpson = |v: &[f64]| h / 3.0 * v.iter().enumerate().map(|(j, y)| y * if j == 0 || j == v.len() - 1 { 1.0 } else if j % 2 == 1 { 4.0 } else { 2.0 }).sum::<f64>(); Ok(vec![n(if x[2].int() == 0 || k < 3 { trap(&v) } else if k % 2 == 1 { simpson(&v) } else { simpson(&v[..k - 1]) + h / 12.0 * (5.0 * v[k - 1] + 8.0 * v[k - 2] - v[k - 3]) })]) })),
    ("area_formula", Do(|x| { let f = formula_x(x[0])?; Ok(vec![n(sp::area(|x| f.at(&[x]), x[1].num(), x[2].num(), 2000))]) })), ("slope_formula", Do(|x| { let f = formula_x(x[0])?; Ok(vec![each(x[1], &|x| { let h = 1e-3 * x.abs().max(1e-2); let g = |h: f64| (f.at(&[x + h]) - f.at(&[x - h])) / (2.0 * h); (4.0 * g(h / 2.0) - g(h)) / 3.0 })]) })),
    ("slope_xy", Do(|x| { let (a, b) = pairs(x); let k = a.len(); Ok(vec![arr((0..k).map(|j| { let (u, v) = (j.saturating_sub(1), (j + 1).min(k - 1)); (b[v] - b[u]) / (a[v] - a[u]) }).collect())]) })), ("second_diff", Do(|x| { let (v, h) = (nums(x[0]), x[1].num()); let k = v.len(); Ok(vec![arr(if k < 3 { vec![0.0; k] } else { (0..k).map(|j| { let j = j.clamp(1, k - 2); (v[j - 1] - 2.0 * v[j] + v[j + 1]) / (h * h) }).collect() })]) })), ("arc_length", Do(|x| { let (a, b) = pairs(x); Ok(vec![n((1..a.len()).map(|k| (a[k] - a[k - 1]).hypot(b[k] - b[k - 1])).sum())]) })),
    ("ode", Do(|x| { let text: Vec<String> = x[0].items().iter().map(|s| s.str().to_string()).filter(|s| !s.trim().is_empty()).collect(); let start = nums(x[1]); need(text.len() == start.len() && !text.is_empty(), "Give one formula and one starting value for each of y0, y1…")?; let own: Vec<String> = (0..start.len()).map(|k| format!("y{k}")).collect(); let mut names = vec!["t"]; names.extend(own.iter().map(String::as_str)); let f = text.iter().map(|s| Formula::read(s, &names)).collect::<Result<Vec<_>, _>>()?; let k = many(x[4]).clamp(1, 1_000_000); let (t, y) = ode(&|t, y| { let mut v = vec![t]; v.extend(y); f.iter().map(|f| f.at(&v)).collect() }, &start, x[2].num(), x[3].num(), k); Ok(vec![arr(t), put(y)]) })),
    // Statistics
    ("median", Do(|x| Ok(vec![n(percentile(&sorted(&nums(x[0])), 50.0))]))), ("mode", Do(|x| { let v = sorted(&nums(x[0])); let (mut best, mut at, mut k) = (0, f64::NAN, 0); while k < v.len() { let m = v[k..].iter().take_while(|q| **q == v[k]).count().max(1); if m > best { (best, at) = (m, v[k]); } k += m; } Ok(vec![n(at), i(best)]) })), ("variance", Do(|x| { let v = nums(x[0]); let k = v.len() as f64; Ok(vec![n(var(&v)), n(var(&v) * (k - 1.0) / k)]) })), ("std_error", Do(|x| { let v = nums(x[0]); Ok(vec![n((var(&v) / v.len() as f64).sqrt())]) })),
    ("percentile", Do(|x| { let v = sorted(&nums(x[0])); Ok(vec![each(x[1], &|p| percentile(&v, p))]) })), ("quartiles", Do(|x| { let v = sorted(&nums(x[0])); let q = |p| percentile(&v, p); Ok(vec![n(q(25.0)), n(q(50.0)), n(q(75.0)), n(q(75.0) - q(25.0))]) })), ("spread", Do(|x| { let v = sorted(&nums(x[0])); let (a, b) = (percentile(&v, 0.0), percentile(&v, 100.0)); Ok(vec![n(b - a), n(a), n(b)]) })),
    ("skewness", Do(|x| { let v = nums(x[0]); Ok(vec![n(moment(&v, 3) / moment(&v, 2).powf(1.5))]) })), ("kurtosis", Do(|x| { let v = nums(x[0]); Ok(vec![n(moment(&v, 4) / moment(&v, 2).powi(2))]) })), ("moment", Do(|x| Ok(vec![n(moment(&nums(x[0]), x[1].int()))]))), ("mean_geo", Do(|x| Ok(vec![n(mean(&nums(x[0]).iter().map(|v| v.ln()).collect::<Vec<_>>()).exp())]))), ("mean_harm", Do(|x| Ok(vec![n(1.0 / mean(&nums(x[0]).iter().map(|v| 1.0 / v).collect::<Vec<_>>()))]))),
    ("mean_weighted", Do(|x| { let (v, w) = pairs(x); let s: f64 = w.iter().sum(); let m = la::dot(&v, &w) / s; Ok(vec![n(m), n((v.iter().zip(&w).map(|(v, w)| w * (v - m).powi(2)).sum::<f64>() / s).sqrt())]) })), ("mean_trimmed", Do(|x| { let v = sorted(&nums(x[0])); let cut = (v.len() as f64 * x[1].num().clamp(0.0, 99.0) / 200.0) as usize; Ok(vec![n(mean(&v[cut..v.len() - cut]))]) })), ("mad", Do(|x| { let v = nums(x[0]); let m = percentile(&sorted(&v), 50.0); Ok(vec![n(percentile(&sorted(&v.iter().map(|x| (x - m).abs()).collect::<Vec<_>>()), 50.0))]) })),
    ("covariance", Do(|x| { let (a, b) = pairs(x); Ok(vec![n(cov(&a, &b))]) })), ("correlation", Do(|x| { let (a, b) = pairs(x); let r = cov(&a, &b) / (var(&a) * var(&b)).sqrt(); let d = a.len() as f64 - 2.0; let (p, q) = (ranks(&a), ranks(&b)); Ok(vec![n(r), n(two_tails(sp::t_cdf(r * (d / (1.0 - r * r)).sqrt(), d))), n(cov(&p, &q) / (var(&p) * var(&q)).sqrt())]) })), ("cov_matrix", Do(|x| { let m = rows_of(x[0]); let k = |a: &Vec<f64>, b: &Vec<f64>| cov(a, b); Ok(vec![put(m.iter().map(|a| m.iter().map(|b| k(a, b)).collect()).collect()), put(m.iter().map(|a| m.iter().map(|b| k(a, b) / (var(a) * var(b)).sqrt()).collect()).collect())]) })), ("rank_values", Do(|x| Ok(vec![arr(ranks(&nums(x[0])))]))),
    ("confidence", Do(|x| { let v = nums(x[0]); let (m, k) = (mean(&v), v.len() as f64); let t = sp::inverse(0.5 + x[1].num() / 200.0, false, |t| sp::t_cdf(t, k - 1.0)); let h = t * (var(&v) / k).sqrt(); Ok(vec![n(m - h), n(m), n(m + h)]) })),
    ("t_test_one", Do(|x| { let v = nums(x[0]); let d = v.len() as f64 - 1.0; let t = (mean(&v) - x[1].num()) / (var(&v) / v.len() as f64).sqrt(); Ok(vec![n(t), n(two_tails(sp::t_cdf(t, d))), n(d)]) })),
    ("t_test_two", Do(|x| { let (a, b) = (nums(x[0]), nums(x[1])); let (t, d) = if x[2].int() == 2 { let v: Vec<f64> = a.iter().zip(&b).map(|(a, b)| a - b).collect(); (mean(&v) / (var(&v) / v.len() as f64).sqrt(), v.len() as f64 - 1.0) } else { let (k, m) = (a.len() as f64, b.len() as f64); let (p, q) = (var(&a) / k, var(&b) / m); if x[2].int() == 1 { let s = ((k - 1.0) * var(&a) + (m - 1.0) * var(&b)) / (k + m - 2.0); ((mean(&a) - mean(&b)) / (s * (1.0 / k + 1.0 / m)).sqrt(), k + m - 2.0) } else { ((mean(&a) - mean(&b)) / (p + q).sqrt(), (p + q).powi(2) / (p * p / (k - 1.0) + q * q / (m - 1.0))) } }; Ok(vec![n(t), n(two_tails(sp::t_cdf(t, d))), n(d)]) })),
    ("f_test", Do(|x| { let (a, b) = (nums(x[0]), nums(x[1])); let f = var(&a) / var(&b); Ok(vec![n(f), n(two_tails(sp::f_cdf(f, a.len() as f64 - 1.0, b.len() as f64 - 1.0)))]) })),
    ("chi2_test", Do(|x| { let (o, e) = pairs(x); let s: f64 = o.iter().zip(&e).map(|(o, e)| (o - e).powi(2) / e).sum(); let d = o.len() as f64 - 1.0; Ok(vec![n(s), n(sp::chi2_tail(s, d)), n(d)]) })),
    ("anova", Do(|x| { let g = rows_of(x[0]); need(g.len() > 1, "This compares two or more groups, one in each row.")?; let all = g.concat(); let m = mean(&all); let (d1, d2) = (g.len() as f64 - 1.0, (all.len() - g.len()) as f64); let b: f64 = g.iter().map(|r| r.len() as f64 * (mean(r) - m).powi(2)).sum(); let w: f64 = g.iter().map(|r| { let m = mean(r); r.iter().map(|v| (v - m).powi(2)).sum::<f64>() }).sum(); let f = b / d1 / (w / d2); Ok(vec![n(f), n(sp::f_tail(f, d1, d2)), n(d1), n(d2)]) })),
    // Probability
    ("normal_pdf", Do(|x| { let (m, s) = (x[1].num(), x[2].num()); Ok(vec![each(x[0], &|v| sp::normal_pdf((v - m) / s) / s)]) })), ("normal_cdf", Do(|x| { let (m, s) = (x[1].num(), x[2].num()); Ok(vec![each(x[0], &|v| sp::normal_cdf((v - m) / s))]) })), ("normal_inv", Do(|x| { let (m, s) = (x[1].num(), x[2].num()); Ok(vec![each(x[0], &|p| m + s * sp::inverse(p, false, sp::normal_cdf))]) })),
    ("t_cdf", Two(sp::t_cdf)), ("t_inv", Two(|p, d| sp::inverse(p, false, |t| sp::t_cdf(t, d)))), ("chi2_cdf", Two(sp::chi2_cdf)), ("chi2_inv", Two(|p, d| sp::inverse(p, true, |x| sp::chi2_cdf(x, d)))), ("f_cdf", Do(|x| { let (a, b) = (x[1].num(), x[2].num()); Ok(vec![each(x[0], &|v| sp::f_cdf(v, a, b))]) })), ("f_inv", Do(|x| { let (a, b) = (x[1].num(), x[2].num()); Ok(vec![each(x[0], &|p| sp::inverse(p, true, |v| sp::f_cdf(v, a, b)))]) })), ("exp_cdf", Two(|x, m| if x < 0.0 { 0.0 } else { -(-x / m).exp_m1() })), ("weibull_cdf", Do(|x| { let (k, l) = (x[1].num(), x[2].num()); Ok(vec![each(x[0], &|v| if v < 0.0 { 0.0 } else { -(-(v / l).powf(k)).exp_m1() })]) })),
    ("binomial_p", Do(|x| { let (m, p) = (x[1].num().round(), x[2].num()); let one = |k: f64| if k < 0.0 || k > m { 0.0 } else if p <= 0.0 { if k == 0.0 { 1.0 } else { 0.0 } } else if p >= 1.0 { if k == m { 1.0 } else { 0.0 } } else { (sp::ln_gamma(m + 1.0) - sp::ln_gamma(k + 1.0) - sp::ln_gamma(m - k + 1.0) + k * p.ln() + (m - k) * (-p).ln_1p()).exp() }; let k = x[0].num().round(); Ok(vec![n(one(k)), n(if k < 0.0 { 0.0 } else if k >= m { 1.0 } else { sp::beta_i(1.0 - p, m - k, k + 1.0) })]) })), ("poisson_p", Do(|x| { let (k, m) = (x[0].num().round(), x[1].num()); Ok(vec![n(if k < 0.0 { 0.0 } else { (k * m.ln() - m - sp::ln_gamma(k + 1.0)).exp() }), n(if k < 0.0 { 0.0 } else { sp::gamma_pq(k + 1.0, m).1 })]) })),
    ("rand_uniform", Do(|x| { let (a, b) = (x[1].num(), x[2].num()); Ok(vec![arr((0..many(x[0])).map(|_| a + (b - a) * random()).collect())]) })), ("rand_normal", Do(|x| { let (m, s) = (x[1].num(), x[2].num()); Ok(vec![arr((0..many(x[0])).map(|_| m + s * gaussian()).collect())]) })), ("rand_exp", Do(|x| { let m = x[1].num(); Ok(vec![arr((0..many(x[0])).map(|_| -m * (1.0 - random()).ln()).collect())]) })), ("rand_poisson", Do(|x| { let m = x[1].num(); Ok(vec![arr((0..many(x[0])).map(|_| poisson(m)).collect())]) })), ("rand_whole", Do(|x| { let (a, b) = (x[0].int() as f64, x[1].int() as f64); Ok(vec![Value::Int((a.min(b) + (random() * ((b - a).abs() + 1.0)).floor()) as i32)]) })), ("shuffle", Do(|x| { let mut v = nums(x[0]); for k in (1..v.len()).rev() { let j = (random() * (k + 1) as f64) as usize; v.swap(k, j); } Ok(vec![arr(v)]) })),
    // Polynomials
    ("poly_value", Do(|x| { let c = nums(x[0]); Ok(vec![each(x[1], &|x| poly(&c, x))]) })), ("poly_add", Do(|x| { let (a, b) = (nums(x[0]), nums(x[1])); Ok(vec![arr((0..a.len().max(b.len())).map(|k| a.get(k).unwrap_or(&0.0) + b.get(k).unwrap_or(&0.0)).collect())]) })), ("poly_mul", Do(|x| Ok(vec![arr(poly_times(&nums(x[0]), &nums(x[1])))]))),
    ("poly_div", Do(|x| { let (mut a, b) = (nums(x[0]), nums(x[1])); let d = b.iter().rposition(|v| *v != 0.0).ok_or("The polynomial to divide by is 0.")?; let mut q = vec![0.0; a.len().saturating_sub(d).max(1)]; for k in (d..a.len()).rev() { let f = a[k] / b[d]; q[k - d] = f; for j in 0..=d { a[k - d + j] -= f * b[j]; } } a.truncate(d.max(1)); if d == 0 { a = vec![0.0]; } Ok(vec![arr(q), arr(a)]) })), ("poly_slope", Do(|x| Ok(vec![arr(nums(x[0]).iter().enumerate().skip(1).map(|(k, c)| k as f64 * c).collect())]))), ("poly_area", Do(|x| Ok(vec![arr(std::iter::once(0.0).chain(nums(x[0]).iter().enumerate().map(|(k, c)| c / (k + 1) as f64)).collect())]))),
    ("poly_roots", Do(|x| { let (re, im) = roots(&nums(x[0]))?.into_iter().unzip(); Ok(vec![arr(re), arr(im)]) })), ("poly_from_roots", Do(|x| Ok(vec![arr(nums(x[0]).iter().fold(vec![1.0], |p, r| poly_times(&p, &[-r, 1.0])))]))), ("quadratic", Do(|x| { let (re, im): (Vec<_>, Vec<_>) = roots(&[x[2].num(), x[1].num(), x[0].num()])?.into_iter().unzip(); Ok(vec![arr(re), arr(im)]) })),
    // Solving and optimising
    ("find_zero", Do(|x| { let f = formula_x(x[0])?; let (a, b) = (x[1].num(), x[2].num()); Ok(vec![n(zero(&|x| f.at(&[x]), a, b).ok_or("The formula has the same sign at the start and the end, so no zero is sure to lie between them.")?)]) })),
    ("all_zeros", Do(|x| { let f = formula_x(x[0])?; let (a, b, k) = (x[1].num(), x[2].num(), 5000); let g = |x: f64| f.at(&[x]); let at = |j: usize| a + (b - a) * j as f64 / k as f64; let mut out: Vec<f64> = vec![]; for j in 0..k { let (p, q) = (at(j), at(j + 1)); if let Some(z) = zero(&g, p, q) { let size = |x: f64| g(x).abs(); if size(z) <= size(p).max(size(q)) && out.last().is_none_or(|l| (l - z).abs() > 1e-9 * (b - a).abs()) { out.push(z); } } } Ok(vec![arr(out)]) })),
    ("minimum", Do(|x| { let f = formula_x(x[0])?; let (a, b) = (x[1].num(), x[2].num()); let g = |x: f64| { let y = f.at(&[x]); if y.is_nan() { f64::INFINITY } else { y } }; let k = 1000; let at = |j: usize| a + (b - a) * j as f64 / k as f64; let best = (0..=k).fold(0, |m, j| if g(at(j)) < g(at(m)) { j } else { m }); let (mut l, mut r) = (at(best.saturating_sub(1)), at((best + 1).min(k))); for _ in 0..100 { let (p, q) = (l + (r - l) * 0.381_966, l + (r - l) * 0.618_034); if g(p) <= g(q) { r = q } else { l = p } } let m = (l + r) / 2.0; Ok(vec![n(m), n(g(m))]) })),
    ("minimum_many", Do(|x| { let start = nums(x[1]); need((1..=10).contains(&start.len()), "Give a starting value for each of x0, x1… : one to ten numbers.")?; let own: Vec<String> = (0..start.len()).map(|k| format!("x{k}")).collect(); let f = Formula::read(x[0].str(), &own.iter().map(String::as_str).collect::<Vec<_>>())?; let (v, _) = lowest(&|v| f.at(v), &start); let (v, y) = lowest(&|v| f.at(v), &v); Ok(vec![arr(v), n(y)]) })),
    // Geometry
    ("to_polar", Do(|x| { let two = |f: fn(f64, f64) -> f64| crate::ops::pairwise(x[0], x[1], f); Ok(vec![two(f64::hypot), two(|a, b| b.atan2(a))]) })), ("from_polar", Do(|x| { let two = |f: fn(f64, f64) -> f64| crate::ops::pairwise(x[0], x[1], f); Ok(vec![two(|r, a| r * a.cos()), two(|r, a| r * a.sin())]) })), ("to_sphere", Do(|x| { let (a, b, c) = (x[0].num(), x[1].num(), x[2].num()); let r = a.hypot(b).hypot(c); Ok(vec![n(r), n(a.hypot(b).atan2(c)), n(b.atan2(a))]) })), ("from_sphere", Do(|x| { let (r, t, p) = (x[0].num(), x[1].num(), x[2].num()); Ok(vec![n(r * t.sin() * p.cos()), n(r * t.sin() * p.sin()), n(r * t.cos())]) })),
    ("rotate_2d", Do(|x| { let (s, c) = x[2].num().to_radians().sin_cos(); let (a, b) = pairs(x); Ok(vec![arr(a.iter().zip(&b).map(|(x, y)| c * x - s * y).collect()), arr(a.iter().zip(&b).map(|(x, y)| s * x + c * y).collect())]) })), ("rotate_3d", Do(|x| { let mut v = nums(x[0]); need(v.len() == 3, "A point in space has three numbers.")?; for (k, a) in [(0, x[1]), (1, x[2]), (2, x[3])] { let (s, c) = a.num().to_radians().sin_cos(); let (p, q) = ((k + 1) % 3, (k + 2) % 3); (v[p], v[q]) = (c * v[p] - s * v[q], s * v[p] + c * v[q]); } Ok(vec![arr(v)]) })),
    ("distance", Do(|x| { let (a, b) = pairs(x); Ok(vec![n(a.iter().zip(&b).map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt())]) })), ("angle_between", Do(|x| { let (a, b) = pairs(x); Ok(vec![n((la::dot(&a, &b) / (la::dot(&a, &a) * la::dot(&b, &b)).sqrt()).clamp(-1.0, 1.0).acos().to_degrees())]) })), ("polygon", Do(|x| { let (a, b) = pairs(x); let k = a.len(); need(k > 2, "A polygon has at least three corners.")?; let part = |j: usize| a[j] * b[(j + 1) % k] - a[(j + 1) % k] * b[j]; let s: f64 = (0..k).map(part).sum::<f64>() / 2.0; let mid = |v: &[f64]| (0..k).map(|j| (v[j] + v[(j + 1) % k]) * part(j)).sum::<f64>() / (6.0 * s); let round = (0..k).map(|j| (a[(j + 1) % k] - a[j]).hypot(b[(j + 1) % k] - b[j])).sum(); Ok(vec![n(s.abs()), n(round), n(mid(&a)), n(mid(&b))]) })),
    ("inside_polygon", Do(|x| { let (a, b) = pairs(x); let (p, q) = (x[2].num(), x[3].num()); let k = a.len(); Ok(vec![Value::Bool((0..k).filter(|&j| { let m = (j + 1) % k; (b[j] > q) != (b[m] > q) && p < (a[m] - a[j]) * (q - b[j]) / (b[m] - b[j]) + a[j] }).count() % 2 == 1)]) })),
];
