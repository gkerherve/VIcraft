//! Format Into String, Match Pattern and Search 1D Array, as LabVIEW has them.
use crate::value::Value;
use std::collections::HashSet;

/// The text with each % code filled with the next value.
pub fn format(pattern: &str, values: &[&Value]) -> String {
    let c: Vec<char> = pattern.chars().collect();
    let (mut out, mut k, mut next) = (String::new(), 0, values.iter());
    while k < c.len() {
        match c[k] {
            '\\' if k + 1 < c.len() => {
                out.push(match c[k + 1] { 'n' => '\n', 't' => '\t', 'r' => '\r', 's' => ' ', q => q });
                k += 2;
            }
            '%' if c.get(k + 1) == Some(&'%') => {
                out.push('%');
                k += 2;
            }
            '%' => {
                let from = k;
                k += 1;
                let mut flags = String::new();
                while let Some(q) = c.get(k).filter(|q| "-+0 #^".contains(**q)) { flags.push(*q); k += 1 }
                let whole = |k: &mut usize| {
                    let a = *k;
                    while c.get(*k).is_some_and(char::is_ascii_digit) { *k += 1 }
                    c[a..*k].iter().collect::<String>().parse::<usize>().ok()
                };
                let wide = whole(&mut k).unwrap_or(0).min(10_000);
                let digits = if c.get(k) == Some(&'.') { k += 1; Some(whole(&mut k).unwrap_or(0).min(100)) } else { None };
                let code = c.get(k).copied().unwrap_or(' ');
                if !"dioxXbufFeEgGsp".contains(code) {
                    // Not a code: it stands as it was written.
                    out.extend(&c[from..k.min(c.len())]);
                    continue;
                }
                k += 1;
                if let Some(v) = next.next() { out += &one(v, code, &flags, wide, digits) }
            }
            q => {
                out.push(q);
                k += 1;
            }
        }
    }
    out
}

/// C writes at least two digits of an exponent, and its sign.
fn power(v: f64, digits: usize) -> String {
    let s = format!("{v:.digits$e}");
    match s.split_once('e') {
        Some((m, e)) => format!("{m}E{}{:0>2}", if e.starts_with('-') { '-' } else { '+' }, e.trim_start_matches('-')),
        None => s,
    }
}
fn one(v: &Value, code: char, flags: &str, wide: usize, digits: Option<usize>) -> String {
    let (left, zero) = (flags.contains('-'), flags.contains('0'));
    let short = |s: &str| if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s.to_string() };
    let text = match v {
        Value::Str(s) => digits.map_or(s.to_string(), |d| s.chars().take(d).collect()),
        Value::Bool(b) if code == 's' => if *b { "TRUE" } else { "FALSE" }.into(),
        v => {
            let f = if let Value::Bool(b) = v { *b as i32 as f64 } else { v.num() };
            let n = f.round_ties_even() as i64;
            let lower = code.is_ascii_lowercase();
            match code {
                _ if f.is_nan() => "NaN".into(),
                _ if f.is_infinite() => if f > 0.0 { "Inf" } else { "-Inf" }.into(),
                'd' | 'i' => n.to_string(),
                'u' => if n < 0 { (n as i32 as u32).to_string() } else { n.to_string() },
                'x' | 'X' => format!("{:X}", if n < 0 { n as i32 as u32 as i64 } else { n }),
                'o' => format!("{:o}", if n < 0 { n as i32 as u32 as i64 } else { n }),
                'b' => format!("{:b}", if n < 0 { n as i32 as u32 as i64 } else { n }),
                'e' | 'E' => power(f, digits.unwrap_or(6)),
                'g' | 'G' => {
                    let d = digits.unwrap_or(6).max(1);
                    let e = if f == 0.0 { 0 } else { format!("{:.*e}", d - 1, f).split_once('e').and_then(|q| q.1.parse().ok()).unwrap_or(0) };
                    if e < -4 || e >= d as i32 {
                        let s = power(f, d - 1);
                        let (m, e) = s.split_once('E').unwrap();
                        format!("{}E{e}", short(m))
                    } else { short(&format!("{f:.*}", (d as i32 - 1 - e).max(0) as usize)) }
                }
                's' if lower && digits.is_none() => short(&format!("{f:.6}")),
                'p' => {
                    let e = if f == 0.0 { 0 } else { (f.abs().log10() / 3.0).floor().clamp(-6.0, 6.0) as i32 };
                    format!("{:.*}{}", digits.unwrap_or(6), f / 1000f64.powi(e), ["a", "f", "p", "n", "u", "m", "", "k", "M", "G", "T", "P", "E"][(e + 6) as usize])
                }
                _ => format!("{f:.*}", digits.unwrap_or(6)),
            }
        }
    };
    let text = if flags.contains('+') && !text.starts_with('-') && !matches!(v, Value::Str(_)) { format!("+{text}") } else { text };
    let gap = wide.saturating_sub(text.chars().count());
    if left { text + &" ".repeat(gap) } else if zero && !matches!(v, Value::Str(_)) {
        let sign = text.starts_with(['-', '+']) as usize;
        format!("{}{}{}", &text[..sign], "0".repeat(gap), &text[sign..])
    } else { " ".repeat(gap) + &text }
}

enum Is { Any, This(char), Of(bool, Vec<(char, char)>), Start, End }
struct Piece { is: Is, least: usize, most: usize }
fn pieces(p: &str) -> Vec<Piece> {
    let c: Vec<char> = p.chars().collect();
    let (mut out, mut k): (Vec<Piece>, usize) = (vec![], 0);
    // A character after a backslash.
    let escaped = |k: &mut usize| {
        *k += 1;
        let q = c.get(*k).copied().unwrap_or('\\');
        let hex: String = c.iter().skip(*k).take(2).collect();
        if hex.len() == 2 && hex.chars().all(|q| q.is_ascii_digit() || ('A'..='F').contains(&q)) {
            *k += 1;
            return u8::from_str_radix(&hex, 16).unwrap() as char;
        }
        match q { 'n' => '\n', 't' => '\t', 'r' => '\r', 's' => ' ', 'f' => '\x0c', 'b' => '\x08', q => q }
    };
    while k < c.len() {
        let is = match c[k] {
            '.' => Is::Any,
            '^' if k == 0 => Is::Start,
            '$' if k + 1 == c.len() => Is::End,
            '*' | '+' | '?' if !out.is_empty() && out.last().is_some_and(|q| (q.least, q.most) == (1, 1) && !matches!(q.is, Is::Start)) => {
                let q = out.last_mut().unwrap();
                (q.least, q.most) = match c[k] { '*' => (0, usize::MAX), '+' => (1, usize::MAX), _ => (0, 1) };
                k += 1;
                continue;
            }
            '[' if c[k + 1..].contains(&']') => {
                k += 1;
                let not = matches!(c[k], '~' | '^');
                k += not as usize;
                let mut list = vec![];
                while k < c.len() && c[k] != ']' {
                    let a = if c[k] == '\\' { escaped(&mut k) } else { c[k] };
                    k += 1;
                    if c.get(k) == Some(&'-') && c.get(k + 1).is_some_and(|q| *q != ']') {
                        k += 1;
                        list.push((a, if c[k] == '\\' { escaped(&mut k) } else { c[k] }));
                        k += 1;
                    } else { list.push((a, a)) }
                }
                Is::Of(!not, list)
            }
            '\\' => Is::This(escaped(&mut k)),
            q => Is::This(q),
        };
        k += 1;
        out.push(Piece { is, least: 1, most: 1 });
    }
    out
}
fn fits(p: &Is, c: char) -> bool {
    match p {
        Is::Any => true,
        Is::This(q) => *q == c,
        Is::Of(yes, list) => list.iter().any(|q| (q.0..=q.1).contains(&c)) == *yes,
        _ => false,
    }
}
/// Where the match from here ends; places known to fail are not tried again.
fn end(p: &[Piece], at: usize, c: &[char], from: usize, failed: &mut HashSet<(usize, usize)>) -> Option<usize> {
    let Some(q) = p.get(at) else { return Some(from) };
    if failed.contains(&(at, from)) { return None }
    let got = match q.is {
        Is::Start => if from == 0 { end(p, at + 1, c, from, failed) } else { None },
        Is::End => if from == c.len() { Some(from) } else { None },
        _ => {
            let most = c[from..].iter().take(q.most).take_while(|k| fits(&q.is, **k)).count();
            (q.least..=most).rev().find_map(|n| end(p, at + 1, c, from + n, failed))
        }
    };
    if got.is_none() { failed.insert((at, from)); }
    got
}
/// The first match at or after a place, in characters.
pub fn find(text: &[char], pattern: &str, from: usize, plain: bool) -> Option<(usize, usize)> {
    if from > text.len() { return None }
    if plain {
        let p: Vec<char> = pattern.chars().collect();
        if p.is_empty() { return Some((from, from)) }
        return text[from..].windows(p.len()).position(|w| w == p).map(|k| (from + k, from + k + p.len()));
    }
    let (p, mut failed) = (pieces(pattern), HashSet::new());
    (from..=text.len()).find_map(|k| end(&p, 0, text, k, &mut failed).map(|e| (k, e)))
}

/// Whether an element is the one looked for.
pub fn equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Num(_) | Value::Int(_), Value::Num(_) | Value::Int(_)) => a.num() == b.num(),
        _ => a == b,
    }
}
