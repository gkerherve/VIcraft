//! Functions of LabVIEW's palettes that the other tables have not: bits,
//! arrays, text and numbers of other bases, dates, errors; blocks that
//! remember (PID and the Point By Point ones); and the web.
use crate::maths::Rule::{self, Do, One, Two};
use crate::maths::n;
use crate::ops::{SINCE_1904, pairwise};
use crate::value::*;
use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, TimeZone, Timelike, Utc};
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// An array of the same kind as `like`.
fn again(like: &Value, v: Vec<Value>) -> Value {
    match like { Value::Nums(_) => Value::array(&Type::Dbl, v), Value::Ints(_) => Value::array(&Type::I32, v), _ => Value::List(Arc::new(v)) }
}
/// What T an array holds is only seen from what is in it.
fn of(v: Vec<Value>) -> Value {
    match v.first() { Some(Value::Num(_)) => Value::array(&Type::Dbl, v), Some(Value::Int(_)) => Value::array(&Type::I32, v), _ => Value::List(Arc::new(v)) }
}
fn whole(a: &Value, b: &Value, f: fn(f64, f64) -> f64) -> Value { pairwise(a, b, f).to_i32() }
fn bits(v: f64) -> i32 { v as i64 as i32 }
fn yes(v: bool) -> Value { Value::Bool(v) }
fn each(v: &Value, f: &dyn Fn(f64) -> bool) -> Value { if v.is_array() { Value::List(Arc::new(v.items().iter().map(|v| each(v, f)).collect())) } else { yes(f(v.num())) } }
fn both(a: &Value, b: &Value, f: &dyn Fn(bool, bool) -> bool) -> Value {
    match (a.is_array(), b.is_array()) {
        (false, false) => yes(f(a.flag(), b.flag())),
        (x, y) => { let m = match (x, y) { (true, true) => a.len().min(b.len()), (true, _) => a.len(), _ => b.len() };
            let at = |v: &Value, k| if v.is_array() { v.item(k).unwrap() } else { v.clone() };
            Value::List(Arc::new((0..m).map(|k| both(&at(a, k), &at(b, k), f)).collect())) }
    }
}
fn first(v: &Value, f: fn(u8) -> bool) -> Result<Vec<Value>, String> { Ok(vec![yes(v.str().chars().next().is_some_and(|c| (c as u32) < 256 && f(c as u8)))]) }
/// The number at the start of a text in this base, and where it ends.
fn read(s: &str, base: u32, from: i32, blank: f64) -> Vec<Value> {
    let c: Vec<char> = s.chars().collect();
    let start = (from.max(0) as usize).min(c.len());
    let mut k = start + c[start..].iter().take_while(|c| c.is_whitespace()).count();
    if base == 16 && c.get(k) == Some(&'0') && matches!(c.get(k + 1), Some('x' | 'X')) { k += 2 }
    let digits: Vec<u32> = c[k..].iter().map_while(|c| c.to_digit(base)).collect();
    if digits.is_empty() { return vec![n(blank), Value::Int(start as i32)] }
    vec![n(digits.iter().fold(0.0, |a, d| a * base as f64 + *d as f64)), Value::Int((k + digits.len()) as i32)]
}
fn digits(v: &Value, wide: &Value, f: fn(u32) -> String) -> Result<Vec<Value>, String> {
    let s = f(v.num().round_ties_even() as i64 as u32);
    Ok(vec![Value::text("0".repeat((wide.int().clamp(0, 64) as usize).saturating_sub(s.len())) + &s)])
}
fn local(seconds: f64) -> Result<chrono::DateTime<Local>, String> {
    let s = if seconds == 0.0 { Utc::now() } else { Utc.timestamp_micros(((seconds - SINCE_1904) * 1e6) as i64).single().ok_or("This is no time of a calendar.")? };
    Ok(s.with_timezone(&Local))
}
fn stamp(t: NaiveDateTime, utc: bool) -> Result<Value, String> {
    let u = if utc { t.and_utc().timestamp_micros() } else { Local.from_local_datetime(&t).earliest().ok_or("This time does not exist: the clocks were put forward.")?.timestamp_micros() };
    Ok(n(u as f64 / 1e6 + SINCE_1904))
}
fn crc(data: &[u8], wide: u32, poly: u32, start: u32, end: u32) -> u32 {
    // All of these take the lowest bit first, but for CCITT below.
    let _ = wide;
    data.iter().fold(start, |c, b| (0..8).fold(c ^ *b as u32, |c, _| if c & 1 > 0 { c >> 1 ^ poly } else { c >> 1 })) ^ end
}
fn bytes(s: &str) -> Vec<u8> {
    // Text with letters beyond those of a byte goes as UTF-8.
    if s.chars().all(|c| (c as u32) < 256) { s.chars().map(|c| c as u8).collect() } else { s.as_bytes().to_vec() }
}
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub const ALL: &[(&str, Rule)] = &[
    // Bits
    ("shift_bits", Do(|x| Ok(vec![whole(x[0], x[1], |x, y| { let (x, y) = (bits(x) as u32, y as i32); (if y.abs() > 31 { 0 } else if y >= 0 { x << y } else { x >> -y }) as i32 as f64 })]))),
    ("rotate_bits", Do(|x| Ok(vec![whole(x[0], x[1], |x, y| bits(x).rotate_left((y as i32).rem_euclid(32) as u32) as f64)]))),
    ("bit_and", Do(|x| Ok(vec![whole(x[0], x[1], |x, y| (bits(x) & bits(y)) as f64)]))),
    ("bit_or", Do(|x| Ok(vec![whole(x[0], x[1], |x, y| (bits(x) | bits(y)) as f64)]))),
    ("bit_xor", Do(|x| Ok(vec![whole(x[0], x[1], |x, y| (bits(x) ^ bits(y)) as f64)]))),
    ("bit_not", Do(|x| Ok(vec![whole(x[0], &n(0.0), |x, _| !bits(x) as f64)]))),
    ("split_number", Do(|x| { let v = bits(x[0].num()) as u32; Ok(vec![Value::Int((v >> 16) as i32), Value::Int((v & 0xffff) as i32)]) })),
    ("join_numbers", Do(|x| Ok(vec![Value::Int((bits(x[0].num()) << 16) | (bits(x[1].num()) & 0xffff))]))),
    ("mantissa", Do(|x| { let v = x[0].num(); if v == 0.0 || !v.is_finite() { return Ok(vec![n(v), n(0.0)]) } let mut e = v.abs().log2().floor(); let mut m = v / e.exp2(); if m.abs() >= 2.0 { m /= 2.0; e += 1.0 } else if m.abs() < 1.0 { m *= 2.0; e -= 1.0 } Ok(vec![n(m), n(e)]) })),
    // Comparison
    ("ne0", Do(|x| Ok(vec![each(x[0], &|v| v != 0.0)]))),
    ("ge0", Do(|x| Ok(vec![each(x[0], &|v| v >= 0.0)]))),
    ("le0", Do(|x| Ok(vec![each(x[0], &|v| v <= 0.0)]))),
    ("is_nan", Do(|x| Ok(vec![each(x[0], &f64::is_nan)]))),
    ("is_empty", Do(|x| Ok(vec![yes(x[0].str().is_empty())]))),
    ("array_empty", Do(|x| Ok(vec![yes(x[0].is_empty())]))),
    ("near", Do(|x| { let (a, b) = (x[0].num(), x[1].num()); let t = if x[2].num() > 0.0 { x[2].num() } else { 4.0 * f64::EPSILON * a.abs().max(b.abs()) }; Ok(vec![yes(a == b || (a - b).abs() <= t)]) })),
    ("implies", Do(|x| Ok(vec![both(x[0], x[1], &|a, b| !a || b)]))),
    ("xnor", Do(|x| Ok(vec![both(x[0], x[1], &|a, b| a == b)]))),
    ("is_digit", Do(|x| first(x[0], |c| c.is_ascii_digit()))),
    ("is_hex", Do(|x| first(x[0], |c| c.is_ascii_hexdigit()))),
    ("is_space", Do(|x| first(x[0], |c| matches!(c, 9..=13 | 32)))),
    ("is_printable", Do(|x| first(x[0], |c| (32..127).contains(&c)))),
    // Array
    ("array_rotate", Do(|x| { let mut v = x[0].items(); if !v.is_empty() { let k = x[1].int().rem_euclid(v.len() as i32) as usize; v.rotate_right(k) } Ok(vec![again(x[0], v)]) })),
    ("array_split", Do(|x| { let mut v = x[0].items(); let b = v.split_off((x[1].int().max(0) as usize).min(v.len())); Ok(vec![again(x[0], v), again(x[0], b)]) })),
    ("array_insert", Do(|x| { let mut v = x[0].items(); let k = x[2].int(); if k < 0 { v.push(x[1].clone()) } else if k as usize <= v.len() { v.insert(k as usize, x[1].clone()) } Ok(vec![if x[0].is_empty() { of(v) } else { again(x[0], v) }]) })),
    ("array_insert_many", Do(|x| { let mut v = x[0].items(); let k = x[2].int(); let k = if k < 0 { v.len() } else { k as usize }; if k <= v.len() { v.splice(k..k, x[1].items()); } Ok(vec![again(if x[0].is_empty() { x[1] } else { x[0] }, v)]) })),
    ("array_interleave", Do(|x| { let m = x[0].len().min(x[1].len()); Ok(vec![again(x[0], (0..m).flat_map(|k| [x[0].item(k).unwrap(), x[1].item(k).unwrap()]).collect())]) })),
    ("array_deal", Do(|x| { let v = x[0].items(); let m = v.len() / 2; Ok(vec![again(x[0], (0..m).map(|k| v[2 * k].clone()).collect()), again(x[0], (0..m).map(|k| v[2 * k + 1].clone()).collect())]) })),
    ("array_reshape", Do(|x| {
        let (v, r, c) = (x[0].items(), x[1].int().max(0) as usize, x[2].int().max(0) as usize);
        if r.saturating_mul(c) > 50_000_000 { return Err("That is too large a table.".into()) }
        let blank = match v.first() { Some(Value::Num(_)) => n(0.0), Some(Value::Int(_)) => Value::Int(0), Some(Value::Bool(_)) => yes(false), Some(Value::Str(_)) => Value::text(""), Some(v) => v.clone(), None => match x[0] { Value::Ints(_) => Value::Int(0), Value::Nums(_) => n(0.0), _ => return Ok(vec![Value::List(Arc::new(vec![]))]) } };
        Ok(vec![Value::List(Arc::new((0..r).map(|k| again(x[0], (0..c).map(|j| v.get(k * c + j).cloned().unwrap_or_else(|| blank.clone())).collect())).collect()))])
    })),
    ("array_flatten", Do(|x| Ok(vec![x[0].item(0).map_or(Value::Empty, |like| again(&like, x[0].items().iter().flat_map(|r| r.items()).collect()))]))),
    ("array_unique", Do(|x| { let mut seen: Vec<Value> = vec![]; let mut set = std::collections::HashSet::new(); for v in x[0].items() { let new = match &v { Value::Num(f) => set.insert(f.to_bits().to_string()), Value::Int(i) => set.insert(i.to_string()), Value::Str(s) => set.insert(s.to_string()), v => !seen.contains(v) }; if new { seen.push(v) } } Ok(vec![again(x[0], seen)]) })),
    // Text
    ("num_to_hex", Do(|x| digits(x[0], x[1], |v| format!("{v:X}")))),
    ("num_to_oct", Do(|x| digits(x[0], x[1], |v| format!("{v:o}")))),
    ("num_to_bin", Do(|x| digits(x[0], x[1], |v| format!("{v:b}")))),
    ("num_to_exp", Do(|x| Ok(vec![Value::text(crate::texts::format(&format!("%.{}e", x[1].int().clamp(0, 20)), &[x[0]]))]))),
    ("num_to_eng", Do(|x| {
        let (v, p) = (x[0].num(), x[1].int().clamp(0, 20) as usize);
        if v == 0.0 || !v.is_finite() { return Ok(vec![Value::text(crate::texts::format(&format!("%.{p}f"), &[x[0]]) + if v == 0.0 { "E+0" } else { "" })]) }
        let mut e = (v.abs().log10() / 3.0).floor() as i32 * 3;
        // 999.9999 rounds to 1000: the next step.
        if format!("{:.p$}", v.abs() / 10f64.powi(e)).parse::<f64>().unwrap_or(0.0) >= 1000.0 { e += 3 }
        Ok(vec![Value::text(format!("{:.p$}E{e:+}", v / 10f64.powi(e)))])
    })),
    ("hex_to_num", Do(|x| Ok(read(x[0].str(), 16, x[1].int(), x[2].num())))),
    ("oct_to_num", Do(|x| Ok(read(x[0].str(), 8, x[1].int(), x[2].num())))),
    ("bin_to_num", Do(|x| Ok(read(x[0].str(), 2, x[1].int(), x[2].num())))),
    ("str_reverse", Do(|x| Ok(vec![Value::text(x[0].str().chars().rev().collect::<String>())]))),
    ("str_rotate", Do(|x| { let mut c: Vec<char> = x[0].str().chars().collect(); if !c.is_empty() { c.rotate_left(1) } Ok(vec![Value::text(c.into_iter().collect::<String>())]) })),
    ("str_pick", Do(|x| Ok(vec![Value::text(x[0].str().to_string() + x[if x[3].flag() { 1 } else { 2 }].str())]))),
    ("str_overwrite", Do(|x| {
        let (c, s, at) = (x[0].str().chars().collect::<Vec<_>>(), x[1].str(), x[2].int());
        let at = at.max(0) as usize;
        let len = if x[3].int() < 0 { s.chars().count() } else { x[3].int() as usize };
        if at > c.len() { return Ok(vec![x[0].clone(), Value::text("")]) }
        let end = (at + len).min(c.len());
        Ok(vec![Value::text(c[..at].iter().collect::<String>() + s + &c[end..].iter().collect::<String>()), Value::text(c[at..end].iter().collect::<String>())])
    })),
    ("str_scan", Do(|x| {
        let (nums, texts, rest, at) = scan(x[0].str(), x[1].str(), x[2].int())?;
        let (one, word) = (nums.first().copied().unwrap_or(0.0), texts.first().cloned().unwrap_or_default());
        Ok(vec![n(one), Value::text(word), Value::nums(nums), Value::List(Arc::new(texts.into_iter().map(Value::text).collect())), Value::text(rest), Value::Int(at as i32)])
    })),
    ("str_checksum", Do(|x| {
        let b = bytes(x[0].str());
        Ok(vec![n(match x[1].int() {
            0 => crc(&b, 16, 0xA001, 0xFFFF, 0) as f64,
            1 => b.iter().fold(0xFFFFu32, |c, b| (0..8).fold(c ^ (*b as u32) << 8, |c, _| if c & 0x8000 > 0 { (c << 1 ^ 0x1021) & 0xFFFF } else { c << 1 })) as f64,
            2 => crc(&b, 32, 0xEDB8_8320, u32::MAX, u32::MAX) as f64,
            3 => b.iter().fold(0u8, |c, b| c ^ b) as f64,
            _ => b.iter().fold(0u8, |c, b| c.wrapping_add(*b)) as f64,
        })])
    })),
    ("base64_write", Do(|x| Ok(vec![Value::text(bytes(x[0].str()).chunks(3).map(|c| {
        let v = (c[0] as usize) << 16 | (c.get(1).copied().unwrap_or(0) as usize) << 8 | c.get(2).copied().unwrap_or(0) as usize;
        (0..4).map(|k| if k > c.len() { '=' } else { B64[v >> (18 - 6 * k) & 63] as char }).collect::<String>()
    }).collect::<String>())]))),
    ("base64_read", Do(|x| {
        let d: Vec<u32> = x[0].str().bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=').map(|c| B64.iter().position(|b| *b == match c { b'-' => b'+', b'_' => b'/', c => c }).map(|k| k as u32)).collect::<Option<_>>().ok_or("This is not Base64.")?;
        Ok(vec![Value::text(d.chunks(4).flat_map(|c| { let v = (0..4).fold(0, |v, k| v << 6 | c.get(k).copied().unwrap_or(0)); (0..c.len().saturating_sub(1)).map(move |k| (v >> (16 - 8 * k)) as u8 as char) }).collect::<String>())])
    })),
    ("url_escape", Do(|x| Ok(vec![Value::text(x[0].str().bytes().map(|c| if c.is_ascii_alphanumeric() || b"-_.~".contains(&c) { (c as char).to_string() } else { format!("%{c:02X}") }).collect::<String>())]))),
    // Time
    ("date_parts", Do(|x| {
        let t = local(x[0].num())?;
        let t = if x[1].flag() { t.naive_utc() } else { t.naive_local() };
        let i = |v: u32| Value::Int(v as i32);
        Ok(vec![Value::Int(t.year()), i(t.month()), i(t.day()), i(t.hour()), i(t.minute()), n(t.second() as f64 + t.nanosecond() as f64 / 1e9), i(t.weekday().num_days_from_sunday() + 1), i(t.ordinal())])
    })),
    ("date_make", Do(|x| {
        let i = |k: usize| x[k].int();
        let s = x[5].num().clamp(0.0, 59.999_999);
        let t = NaiveDate::from_ymd_opt(i(0), i(1).max(0) as u32, i(2).max(0) as u32).and_then(|d| d.and_hms_micro_opt(i(3).max(0) as u32, i(4).max(0) as u32, s as u32, (s.fract() * 1e6) as u32)).ok_or("There is no such date or time.")?;
        Ok(vec![stamp(t, x[6].flag())?])
    })),
    ("date_read", Do(|x| {
        let (s, f) = (x[0].str().trim(), x[1].str());
        let t = NaiveDateTime::parse_from_str(s, f).or_else(|_| NaiveDate::parse_from_str(s, f).map(|d| d.and_hms_opt(0, 0, 0).unwrap())).map_err(|e| format!("“{s}” is not written as “{f}”: {e}."))?;
        Ok(vec![stamp(t, x[2].flag())?])
    })),
    // Errors
    ("err_make", Do(|x| Ok(vec![match x[2] { old @ Value::Err(Some(_)) => old.clone(), _ if x[1].flag() => Value::Err(Some(Arc::new(Fault { node: 0, message: x[0].str().to_string() }))), _ => Value::Err(None) }]))),
    ("err_clear", Do(|x| Ok(vec![yes(matches!(x[0], Value::Err(Some(_)))), Value::text(if let Value::Err(Some(e)) = x[0] { e.message.clone() } else { String::new() }), Value::Err(None)]))),
    ("dbm_to_v", One(|p| (10f64.powf(p / 10.0) * 1e-3 * 50.0).sqrt())),
    ("v_to_dbm", One(|v| 10.0 * (v * v / 50.0 / 1e-3).log10())),
    ("percent_of", Two(|x, y| 100.0 * x / y)),
];

/// Takes a text apart as the format says: %d %f %e %g %x %o %s %c %[…] and %*….
fn scan(s: &str, format: &str, from: i32) -> Result<(Vec<f64>, Vec<String>, String, usize), String> {
    let (c, f): (Vec<char>, Vec<char>) = (s.chars().collect(), format.chars().collect());
    let (mut at, mut k) = ((from.max(0) as usize).min(c.len()), 0);
    let (mut nums, mut texts) = (vec![], vec![]);
    let blank = |at: &mut usize| while c.get(*at).is_some_and(|c| c.is_whitespace()) { *at += 1 };
    while k < f.len() {
        if f[k].is_whitespace() { blank(&mut at); k += 1; continue }
        if f[k] != '%' || f.get(k + 1) == Some(&'%') {
            k += (f[k] == '%') as usize;
            if c.get(at) != Some(&f[k]) { return Err(format!("The text does not go with the format: “{}” was to come at character {at}.", f[k])) }
            at += 1;
            k += 1;
            continue;
        }
        k += 1;
        let skip = f.get(k) == Some(&'*');
        if skip { k += 1 }
        let mut wide = 0;
        while let Some(d) = f.get(k).and_then(|c| c.to_digit(10)) { wide = wide * 10 + d as usize; k += 1 }
        if f.get(k) == Some(&'.') { k += 1; while f.get(k).is_some_and(|c| c.is_ascii_digit()) { k += 1 } }
        let code = *f.get(k).ok_or("The format ends in the middle of a %.")?;
        k += 1;
        if !matches!(code, 'c' | '[') { blank(&mut at) }
        let rest = &c[at..if wide > 0 { (at + wide).min(c.len()) } else { c.len() }];
        let miss = || format!("The text does not go with the format: there is no “%{code}” at character {at}.");
        let used = match code {
            'd' | 'i' | 'u' | 'f' | 'e' | 'g' | 'E' | 'G' => {
                let sign = matches!(rest.first(), Some('+' | '-')) as usize;
                let mut m = sign + rest[sign..].iter().take_while(|c| c.is_ascii_digit()).count();
                if !matches!(code, 'd' | 'i' | 'u') {
                    if rest.get(m) == Some(&'.') { m += 1 + rest[m + 1..].iter().take_while(|c| c.is_ascii_digit()).count() }
                    if matches!(rest.get(m), Some('e' | 'E')) {
                        let g = m + 1 + matches!(rest.get(m + 1), Some('+' | '-')) as usize;
                        let d = rest.get(g..).map_or(0, |r| r.iter().take_while(|c| c.is_ascii_digit()).count());
                        if d > 0 { m = g + d }
                    }
                }
                let v: f64 = rest[..m].iter().collect::<String>().parse().map_err(|_| miss())?;
                if !skip { nums.push(v) }
                m
            }
            'x' | 'X' | 'o' | 'b' => {
                let base = match code { 'o' => 8, 'b' => 2, _ => 16 };
                let m = rest.iter().take_while(|c| c.is_digit(base)).count();
                if m == 0 { return Err(miss()) }
                if !skip { nums.push(rest[..m].iter().fold(0.0, |a, c| a * base as f64 + c.to_digit(base).unwrap() as f64)) }
                m
            }
            's' | 'c' | '[' => {
                let m = match code {
                    's' => rest.iter().take_while(|c| !c.is_whitespace()).count(),
                    'c' => wide.max(1).min(rest.len()),
                    _ => {
                        let no = f.get(k) == Some(&'^');
                        k += no as usize;
                        let end = (k + 1..f.len()).find(|&q| f[q] == ']').ok_or("The format has a [ without its ].")?;
                        let set = &f[k..end];
                        k = end + 1;
                        let has = |c: char| (0..set.len()).any(|q| if q + 2 < set.len() && set[q + 1] == '-' { (set[q]..=set[q + 2]).contains(&c) } else { set[q] == c });
                        rest.iter().take_while(|c| has(**c) != no).count()
                    }
                };
                if m == 0 && code != 's' { return Err(miss()) }
                if !skip { texts.push(rest[..m].iter().collect()) }
                m
            }
            c => return Err(format!("“%{c}” is not known here. There are %d %f %e %g %x %o %b %s %c and %[…].")),
        };
        at += used;
    }
    Ok((nums, texts, c[at..].iter().collect(), at))
}

// ---- blocks that remember ----

pub const KEEPS: &[&str] = &["first_call", "pid", "rate_limit", "hysteresis", "pt_mean", "pt_low", "pt_diff", "pt_int", "pt_max", "counter", "edge", "on_delay", "ramp_to"];

/// `m` is what this block kept from its last turn; `now` the seconds since the start.
pub fn point(kind: u32, x: &[&Value], m: &mut VecDeque<Value>, now: f64) -> Vec<Value> {
    let v = |k: usize| x[k].num();
    let old = |m: &VecDeque<Value>, k: usize| m.get(k).map(|v| v.num());
    let keep = |m: &mut VecDeque<Value>, all: &[f64]| { m.clear(); m.extend(all.iter().map(|v| n(*v))) };
    match KEEPS[kind as usize] {
        "first_call" => { let first = m.is_empty(); keep(m, &[1.0]); vec![yes(first)] }
        // LabVIEW's: proportional, integral with the trapezoid, derivative of the process variable, and no wind-up.
        "pid" => {
            let (sp, pv, kc, ti, td, low, high) = (v(0), v(1), v(2), v(3) * 60.0, v(4) * 60.0, v(5), v(6));
            if x[8].flag() { m.clear() }
            let first = m.is_empty();
            let dt = if v(7) > 0.0 { v(7) } else { old(m, 3).map_or(0.0, |t| now - t) };
            let e = sp - pv;
            let (e0, pv0) = (old(m, 1).unwrap_or(e), old(m, 2).unwrap_or(pv));
            let p = kc * e;
            let d = if first || dt <= 0.0 { 0.0 } else { -kc * td * (pv - pv0) / dt };
            let mut i = old(m, 0).unwrap_or(0.0) + if ti > 0.0 && !first { kc / ti * (e + e0) / 2.0 * dt } else { 0.0 };
            let out = (p + i + d).clamp(low.min(high), high.max(low));
            // At its limit the integral goes no further than the output needs.
            if ti > 0.0 && out != p + i + d { i = (out - p).clamp(low.min(high), high.max(low)) }
            keep(m, &[i, e, pv, now]);
            vec![n(out), n(dt)]
        }
        "rate_limit" | "ramp_to" => {
            let dt = old(m, 1).map_or(0.0, |t| now - t);
            let from = old(m, 0).unwrap_or(if KEEPS[kind as usize] == "ramp_to" { v(2) } else { v(0) });
            let step = v(1).abs() * dt;
            let y = if v(0).is_nan() { from } else { v(0).clamp(from - step, from + step) };
            keep(m, &[y, now]);
            vec![n(y), yes(y == v(0))]
        }
        "hysteresis" => { let on = if v(0) >= v(2) { true } else if v(0) <= v(1) { false } else { old(m, 0) == Some(1.0) }; keep(m, &[on as i32 as f64]); vec![yes(on)] }
        "pt_mean" => {
            if x[2].flag() { m.clear() }
            m.push_back(n(v(0)));
            while m.len() > x[1].int().max(1) as usize { m.pop_front(); }
            let all: Vec<f64> = m.iter().map(|v| v.num()).collect();
            let mean = all.iter().sum::<f64>() / all.len() as f64;
            let sd = if all.len() < 2 { 0.0 } else { (all.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (all.len() - 1) as f64).sqrt() };
            vec![n(mean), n(sd)]
        }
        "pt_low" => {
            if x[2].flag() { m.clear() }
            let dt = old(m, 1).map_or(0.0, |t| now - t);
            let y = old(m, 0).map_or(v(0), |y| y + (v(0) - y) * (1.0 - (-dt / v(1).max(1e-12)).exp()));
            keep(m, &[y, now]);
            vec![n(y)]
        }
        "pt_diff" => { let y = match (old(m, 0), old(m, 1)) { (Some(a), Some(t)) if now > t => (v(0) - a) / (now - t), _ => 0.0 }; keep(m, &[v(0), now]); vec![n(y)] }
        "pt_int" => {
            if x[1].flag() { m.clear() }
            let y = match (old(m, 0), old(m, 1), old(m, 2)) { (Some(s), Some(a), Some(t)) => s + (v(0) + a) / 2.0 * (now - t), _ => 0.0 };
            keep(m, &[y, v(0), now]);
            vec![n(y)]
        }
        "pt_max" => {
            if x[1].flag() { m.clear() }
            let (a, b) = (old(m, 0).unwrap_or(v(0)).max(v(0)), old(m, 1).unwrap_or(v(0)).min(v(0)));
            keep(m, &[a, b]);
            vec![n(a), n(b)]
        }
        "counter" => { if x[1].flag() { m.clear() } let c = old(m, 0).unwrap_or(0.0) + x[0].flag() as i32 as f64; keep(m, &[c]); vec![Value::Int(c as i32)] }
        "edge" => { let (on, was) = (x[0].flag(), old(m, 0) == Some(1.0)); let first = m.is_empty(); keep(m, &[on as i32 as f64]); vec![yes(!first && on && !was), yes(!first && !on && was)] }
        _ => { // on_delay
            let from = if x[0].flag() { old(m, 0).filter(|t| !t.is_nan()).unwrap_or(now) } else { f64::NAN };
            keep(m, &[from]);
            vec![yes(x[0].flag() && now - from >= v(1)), n(if from.is_nan() { 0.0 } else { now - from })]
        }
    }
}

// ---- the web ----

/// Asks a web address with curl, which every system has: body, number, headers.
pub fn http(post: bool, x: &[Value], halt: &AtomicBool) -> Result<Vec<Value>, String> {
    use std::io::{Read, Write};
    use std::process::{Command, Stdio};
    let url = x[0].str().trim();
    if !(url.starts_with("http://") || url.starts_with("https://")) || url.contains(char::is_whitespace) { return Err("The address begins with http:// or https:// and has no spaces.".into()) }
    let (body, kind, headers, wait) = if post { (x[1].str(), x[2].str(), x[3].str(), x[4].int()) } else { ("", "", x[1].str(), x[2].int()) };
    let mut c = Command::new("curl");
    c.args(["-sS", "-L", "--max-redirs", "10", "--proto", "=http,https", "--max-filesize", "500000000", "--max-time", &format!("{:.3}", wait.max(1) as f64 / 1e3), "-w", "\n%{http_code}"]);
    for h in headers.lines().map(str::trim).filter(|h| !h.is_empty() && !h.starts_with('@')) { c.args(["-H", h]); }
    if post { c.args(["-H", &format!("Content-Type: {kind}"), "--data-binary", "@-"]); }
    c.args(["--", url]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    let mut child = c.spawn().map_err(|e| format!("curl, which fetches web pages, could not be started: {e}."))?;
    let (mut to, body) = (child.stdin.take().unwrap(), bytes(body));
    std::thread::spawn(move || { let _ = to.write_all(&body); });
    let (mut a, mut b) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let out = std::thread::spawn(move || { let mut v = vec![]; let _ = a.read_to_end(&mut v); v });
    let bad = std::thread::spawn(move || { let mut v = vec![]; let _ = b.read_to_end(&mut v); v });
    let end = loop {
        if halt.load(Relaxed) { let _ = child.kill(); let _ = child.wait(); return Err("The program was stopped.".into()) }
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? { break s }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    let (out, bad) = (out.join().unwrap_or_default(), bad.join().unwrap_or_default());
    if !end.success() { return Err(format!("No answer from the web: {}", String::from_utf8_lossy(&bad).trim().trim_start_matches("curl: "))) }
    let cut = out.iter().rposition(|b| *b == b'\n').unwrap_or(0);
    let code = String::from_utf8_lossy(&out[cut..]).trim().parse().unwrap_or(0);
    let text = match std::str::from_utf8(&out[..cut]) { Ok(s) => s.to_string(), Err(_) => out[..cut].iter().map(|b| *b as char).collect() };
    Ok(vec![Value::text(text), Value::Int(code)])
}
