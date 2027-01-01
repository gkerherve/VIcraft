//! Complex numbers: how they are written, and what can be worked out with them.
use crate::maths::Rule::{self, Do};
use crate::ops::{Fun, map, zip};
use crate::value::*;
use rustfft::num_complex::Complex;
use std::sync::Arc;

type C = Complex<f64>;
fn of(v: &Value) -> C { if let Value::Cpx(a, b) = v { C::new(*a, *b) } else { C::new(v.num(), 0.0) } }
fn to(c: C) -> Value { Value::Cpx(c.re, c.im) }
fn list(v: &Value) -> Vec<C> { v.items().iter().map(of).collect() }
fn pack(v: Vec<C>) -> Value { Value::List(Arc::new(v.into_iter().map(to).collect())) }

/// "3 + 4i", with no more digits than needed.
pub fn text(a: f64, b: f64) -> String {
    let n = |v: f64| if v.is_nan() { "NaN".into() } else if v.is_infinite() { if v > 0.0 { "Inf".into() } else { "-Inf".to_string() } } else if v != 0.0 && !(1e-4..1e15).contains(&v.abs()) { format!("{v:e}") } else { format!("{v}") };
    format!("{} {} {}i", n(a), if b.is_sign_negative() && !b.is_nan() { "-" } else { "+" }, n(if b.is_nan() { b } else { b.abs() }))
}
/// Reads "3+4i", "-2.5 - i", "4i", "1e-3", with i or j.
pub fn read(s: &str) -> Option<Value> {
    // "3 4i" is no number.
    let figure = |w: &str, end: bool| if end { w.ends_with(|c: char| c.is_ascii_digit() || c == '.') } else { w.starts_with(|c: char| c.is_ascii_digit() || c == '.') };
    if s.split_whitespace().zip(s.split_whitespace().skip(1)).any(|(a, b)| figure(a, true) && figure(b, false)) { return None }
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase().replace('−', "-");
    let real = |s: &str| match s.trim_start_matches('+') { "inf" => Some(f64::INFINITY), "-inf" => Some(f64::NEG_INFINITY), "nan" => Some(f64::NAN), t if t.starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == '.') => t.parse().ok(), _ => None };
    let Some(t) = s.strip_suffix(['i', 'j']) else { return real(&s).map(|v| Value::Cpx(v, 0.0)) };
    // The last sign that is not one of an exponent parts the two.
    let b = t.as_bytes();
    let at = (1..b.len()).rev().find(|&k| matches!(b[k], b'+' | b'-') && !(b[k - 1] == b'e' && k > 1 && (b[k - 2].is_ascii_digit() || b[k - 2] == b'.'))).unwrap_or(0);
    let im = match &t[at..] { "" | "+" => 1.0, "-" => -1.0, q => real(q)? };
    Some(Value::Cpx(if at > 0 { real(&t[..at])? } else { 0.0 }, im))
}

/// Whether there is one in it: an array is all of one kind.
pub fn has(v: &Value) -> bool {
    match v { Value::Cpx(..) => true, Value::List(l) => l.first().is_some_and(has), Value::Group(g) => g.iter().any(has), _ => false }
}
/// What a function of the palette does with complex numbers.
pub fn apply(f: Fun, x: &[&Value]) -> Option<Value> {
    let two = |g: fn(C, C) -> C| Some(zip(x[0], *x.get(1)?, &|a, b| to(g(of(a), of(b)))));
    let one = |g: fn(C) -> C| Some(map(x[0], &|a| to(g(of(a)))));
    let same = |yes: bool| Some(zip(x[0], *x.get(1)?, &move |a, b| Value::Bool((of(a) == of(b)) == yes)));
    match f {
        Fun::Add => two(|a, b| a + b), Fun::Sub => two(|a, b| a - b), Fun::Mul => two(|a, b| a * b), Fun::Div => two(|a, b| a / b),
        Fun::Pow => two(|a, b| if b.im == 0.0 && b.re.fract() == 0.0 && b.re.abs() < 1024.0 { a.powi(b.re as i32) } else if a == C::new(0.0, 0.0) { a } else { a.powc(b) }),
        Fun::Neg => one(|a| -a), Fun::Inc => one(|a| a + 1.0), Fun::Dec => one(|a| a - 1.0), Fun::Square => one(|a| a * a), Fun::Sqrt => one(|a| a.sqrt()),
        Fun::Recip => one(|a| a.inv()), Fun::Exp => one(|a| a.exp()), Fun::Ln => one(|a| a.ln()), Fun::Log10 => one(|a| a.ln() / std::f64::consts::LN_10),
        Fun::Sin => one(|a| a.sin()), Fun::Cos => one(|a| a.cos()), Fun::Tan => one(|a| a.tan()),
        Fun::Abs => Some(map(x[0], &|a| Value::Num(of(a).norm()))),
        Fun::Eq => same(true), Fun::Ne => same(false),
        _ => None,
    }
}

fn fft(v: &Value, back: bool) -> Value {
    let mut v = list(v);
    if v.is_empty() { return pack(v) }
    let n = v.len() as f64;
    let mut p = rustfft::FftPlanner::new();
    if back { p.plan_fft_inverse(v.len()) } else { p.plan_fft_forward(v.len()) }.process(&mut v);
    if back { v.iter_mut().for_each(|c| *c /= n) }
    pack(v)
}

pub const ALL: &[(&str, Rule)] = &[
    ("cpx_join", Do(|x| Ok(vec![zip(x[0], x[1], &|a, b| Value::Cpx(a.num(), b.num()))]))),
    ("cpx_split", Do(|x| Ok(vec![map(x[0], &|a| Value::Num(of(a).re)), map(x[0], &|a| Value::Num(of(a).im))]))),
    ("cpx_from_polar", Do(|x| Ok(vec![zip(x[0], x[1], &|r, t| to(C::from_polar(r.num(), t.num())))]))),
    ("cpx_to_polar", Do(|x| Ok(vec![map(x[0], &|a| Value::Num(of(a).norm())), map(x[0], &|a| Value::Num(of(a).arg()))]))),
    ("cpx_re_polar", Do(|x| Ok(vec![zip(x[0], x[1], &|a, b| Value::Num(a.num().hypot(b.num()))), zip(x[0], x[1], &|a, b| Value::Num(b.num().atan2(a.num())))]))),
    ("cpx_polar_re", Do(|x| Ok(vec![zip(x[0], x[1], &|r, t| Value::Num(r.num() * t.num().cos())), zip(x[0], x[1], &|r, t| Value::Num(r.num() * t.num().sin()))]))),
    ("to_cpx", Do(|x| Ok(vec![x[0].to_cpx()]))),
    ("cpx_conj", Do(|x| Ok(vec![map(x[0], &|a| to(of(a).conj()))]))),
    ("cpx_sum", Do(|x| Ok(vec![to(list(x[0]).into_iter().sum())]))),
    ("cpx_fft", Do(|x| Ok(vec![fft(x[0], false)]))),
    ("cpx_ifft", Do(|x| Ok(vec![fft(x[0], true)]))),
    ("cpx_poly", Do(|x| { let (p, z) = (list(x[0]), of(x[1])); Ok(vec![to(p.iter().rev().fold(C::new(0.0, 0.0), |a, c| a * z + c))]) })),
    ("cpx_read", Do(|x| { let v = read(x[0].str()); Ok(vec![v.clone().unwrap_or(Value::Cpx(0.0, 0.0)), Value::Bool(v.is_some())]) })),
    ("cpx_write", Do(|x| { let (c, d) = (of(x[0]), x[1].int()); let r = |v: f64| if d < 0 { v } else { let p = 10f64.powi(d.min(15)); (v * p).round() / p }; Ok(vec![Value::text(text(r(c.re), r(c.im)))]) })),
];
