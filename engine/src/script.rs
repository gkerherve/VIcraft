//! The Formula Node's language: C as LabVIEW's Formula Node has it, with
//! declarations, assignments, if, for, while, do, switch, break and continue.
//! `**` is the power and `^` works on bits, as there. Read once when the
//! program is checked, into steps on numbered places; those run fast.
//!
//! Whole numbers are kept in f64 too, which holds them exactly; they are cut
//! to their size when they are put into a variable.
use crate::formula;
use crate::value::{Type, Value};
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Real,
    Single,
    /// Bits, and whether it can be below zero.
    Int(u8, bool),
}
impl Kind {
    fn whole(self) -> bool {
        matches!(self, Kind::Int(..))
    }
}
const INT: Kind = Kind::Int(32, true);

#[derive(Clone, Copy, Debug, PartialEq)]
enum F { Add, Sub, Mul, IMul, Div, Rem, Pow, Lt, Le, Gt, Ge, Eq, Ne, BitAnd, BitOr, BitXor, Shl, Shr }
const COMPARE: [F; 6] = [F::Lt, F::Le, F::Gt, F::Ge, F::Eq, F::Ne];

type R = u32;
#[derive(Clone, Copy, Debug)]
enum Step {
    Two(F, R, R, R),
    Fn1(fn(f64) -> f64, R, R),
    Fn2(fn(f64, f64) -> f64, R, R, R),
    Rand(R),
    Copy(R, R),
    /// Counts an int32 up or down.
    Inc(R, f64),
    /// Into a variable of this kind; the last says that it was a whole number.
    Fit(Kind, R, R, bool),
    Jump(u32),
    /// To an earlier place: here the program can be stopped.
    Back(u32),
    IfNot(R, u32),
    If(R, u32),
    /// Goes there unless the comparison holds.
    Unless(F, R, R, u32),
    Get(R, u32, R), Get2(R, u32, R, R),
    Put(u32, R, R), Put2(u32, R, R, R),
    Dim(R, u32, R),
    New(u32, R), New2(u32, R, R),
}

#[derive(Clone, Debug)]
enum What {
    Number(R, Kind),
    /// Its number, what is in it, and whether it has two dimensions.
    Array(u32, Kind, bool),
}

#[derive(Debug)]
pub struct Script {
    steps: Vec<Step>,
    lines: Vec<u32>,
    /// What the places hold at the start: constants, then nothing.
    start: Vec<f64>,
    arrays: Vec<(String, bool)>,
    /// Arrays that are written to need a copy of their own.
    written: Vec<bool>,
    ins: Vec<What>,
    outs: Vec<What>,
}

#[derive(Clone, Debug, PartialEq)]
enum Tok { Name(String), Num(f64, bool), Sign(&'static str), End }
const SIGNS: [&str; 47] = ["<<=", ">>=", "**=", "**", "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "&&", "||", "==", "!=", "<=", ">=", "<<", ">>", "+", "-", "*", "/", "%", "=", "<", ">", "!", "~", "&", "|", "^", "?", ":", ";", ",", "(", ")", "[", "]", "{", "}", "−", "×"];

fn words(text: &str) -> Result<Vec<(Tok, u32)>, String> {
    let s: Vec<char> = text.chars().collect();
    let (mut k, mut line, mut out) = (0, 1u32, vec![]);
    let is = |k: usize, w: &str| w.chars().enumerate().all(|(j, c)| s.get(k + j) == Some(&c));
    while k < s.len() {
        let c = s[k];
        if c == '\n' { line += 1 }
        if c.is_whitespace() { k += 1; continue }
        if is(k, "//") {
            while k < s.len() && s[k] != '\n' { k += 1 }
        } else if is(k, "/*") {
            let from = line;
            k += 2;
            while !is(k, "*/") {
                match s.get(k) { None => return Err(format!("Line {from}: this comment has no end. Write */ after it.")), Some('\n') => line += 1, _ => {} }
                k += 1;
            }
            k += 2;
        } else if c.is_ascii_digit() || c == '.' && s.get(k + 1).is_some_and(char::is_ascii_digit) {
            let from = k;
            if c == '0' && matches!(s.get(k + 1), Some('x' | 'X')) {
                k += 2;
                while s.get(k).is_some_and(char::is_ascii_hexdigit) { k += 1 }
                let t: String = s[from + 2..k].iter().collect();
                out.push((Tok::Num(u32::from_str_radix(&t, 16).map_err(|_| format!("Line {line}: 0x{t} is no number of up to 32 bits."))? as f64, true), line));
                continue;
            }
            let mut whole = true;
            while s.get(k).is_some_and(|c| c.is_ascii_digit() || *c == '.') { whole &= s[k] != '.'; k += 1 }
            if matches!(s.get(k), Some('e' | 'E')) {
                let sign = matches!(s.get(k + 1), Some('+' | '-')) as usize;
                if s.get(k + 1 + sign).is_some_and(char::is_ascii_digit) {
                    whole = false;
                    k += 1 + sign;
                    while s.get(k).is_some_and(char::is_ascii_digit) { k += 1 }
                }
            }
            let t: String = s[from..k].iter().collect();
            let v: f64 = t.parse().map_err(|_| format!("Line {line}: “{t}” is no number."))?;
            out.push((Tok::Num(v, whole && v <= u32::MAX as f64), line));
        } else if c.is_alphabetic() || c == '_' {
            let from = k;
            while s.get(k).is_some_and(|c| c.is_alphanumeric() || *c == '_') { k += 1 }
            out.push((Tok::Name(s[from..k].iter().collect()), line));
        } else if let Some(w) = SIGNS.iter().find(|w| is(k, w)) {
            k += w.chars().count();
            out.push((Tok::Sign(match *w { "−" => "-", "×" => "*", w => w }), line));
        } else {
            return Err(format!("Line {line}: “{c}” is not understood."));
        }
    }
    out.push((Tok::End, line));
    Ok(out)
}

fn one(name: &str) -> Option<fn(f64) -> f64> {
    Some(match name {
        "int" => f64::round_ties_even,
        "intrz" => f64::trunc,
        "expm1" => f64::exp_m1,
        "lnp1" => f64::ln_1p,
        "sec" => |x| 1.0 / x.cos(),
        "csc" => |x| 1.0 / x.sin(),
        "cot" => |x| 1.0 / x.tan(),
        "getexp" => |x| if x == 0.0 { 0.0 } else { x.abs().log2().floor() },
        "getman" => |x| if x == 0.0 { 0.0 } else { x / x.abs().log2().floor().exp2() },
        _ => return formula::one(name),
    })
}
fn two(name: &str) -> Option<fn(f64, f64) -> f64> {
    Some(match name {
        "rem" => |a, b| a - b * (a / b).round_ties_even(),
        _ => return formula::two(name),
    })
}
/// These give a whole number for whole numbers.
const KEEP: [&str; 10] = ["abs", "min", "max", "mod", "int", "intrz", "sign", "floor", "ceil", "rem"];

fn kind(name: &str) -> Option<Kind> {
    Some(match name.to_ascii_lowercase().as_str() {
        "float" | "float64" | "double" => Kind::Real,
        "float32" => Kind::Single,
        "int" | "int32" => INT,
        "int16" => Kind::Int(16, true),
        "int8" => Kind::Int(8, true),
        "uint32" => Kind::Int(32, false),
        "uint16" => Kind::Int(16, false),
        "uint8" => Kind::Int(8, false),
        _ => return None,
    })
}
const TAKEN: [&str; 12] = ["if", "else", "for", "while", "do", "switch", "case", "default", "break", "continue", "pi", "return"];
/// Whether it can be the name of a variable.
pub fn is_name(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') && s.chars().all(|c| c.is_alphanumeric() || c == '_') && !TAKEN.contains(&s) && kind(s).is_none()
}

struct Reader<'a> {
    t: Vec<(Tok, u32)>,
    at: usize,
    code: Script,
    scopes: Vec<HashMap<String, What>>,
    outs: &'a [String],
    constants: HashMap<u64, R>,
    /// For each loop or switch: the jumps out, and those to its next turn (not for a switch).
    exits: Vec<(Vec<usize>, Option<Vec<usize>>)>,
    deep: usize,
    /// The last place a jump goes to.
    landed: u32,
}
type Res<T> = Result<T, String>;
/// What an expression gives: its place, whether it is a whole number, and
/// whether the place is free to be used again.
#[derive(Clone, Copy)]
struct Got { r: R, whole: bool, temp: bool }

impl Reader<'_> {
    fn bad<T>(&self, e: impl std::fmt::Display) -> Res<T> {
        Err(format!("Line {}: {e}", self.t[self.at.min(self.t.len() - 1)].1))
    }
    fn peek(&self) -> &Tok { &self.t[self.at].0 }
    fn after(&self) -> &Tok { &self.t[(self.at + 1).min(self.t.len() - 1)].0 }
    fn next(&mut self) -> Tok {
        let t = self.t[self.at].0.clone();
        if self.at + 1 < self.t.len() { self.at += 1 }
        t
    }
    fn take(&mut self, w: &str) -> bool {
        let yes = matches!(self.peek(), Tok::Sign(q) if *q == w);
        if yes { self.next(); }
        yes
    }
    fn word(&mut self, w: &str) -> bool {
        let yes = matches!(self.peek(), Tok::Name(q) if q == w);
        if yes { self.next(); }
        yes
    }
    fn seen(&self) -> String {
        match self.peek() { Tok::Name(n) => format!("“{n}”"), Tok::Num(v, _) => format!("“{v}”"), Tok::Sign(s) => format!("“{s}”"), Tok::End => "the end".into() }
    }
    fn need(&mut self, w: &str) -> Res<()> {
        if self.take(w) { return Ok(()) }
        // A forgotten semicolon is noticed one line too late.
        if w == ";" && self.at > 0 { return Err(format!("Line {}: a semicolon (;) is missing at the end.", self.t[self.at - 1].1)) }
        self.bad(format!("“{w}” should come before {}.", self.seen()))
    }
    fn put(&mut self, s: Step) -> usize {
        self.code.steps.push(s);
        self.code.lines.push(self.t[self.at.saturating_sub(1)].1);
        self.code.steps.len() - 1
    }
    fn here(&self) -> u32 { self.code.steps.len() as u32 }
    /// Lets a jump go here, or there.
    fn lead(&mut self, at: usize, to: u32) {
        self.landed = to;
        match &mut self.code.steps[at] { Step::Jump(t) | Step::IfNot(_, t) | Step::If(_, t) | Step::Unless(_, _, _, t) => *t = to, _ => unreachable!() }
    }
    fn place(&mut self) -> R {
        self.code.start.push(0.0);
        self.code.start.len() as R - 1
    }
    fn temp(&mut self, whole: bool) -> Got { Got { r: self.place(), whole, temp: true } }
    fn constant(&mut self, v: f64) -> R {
        if let Some(r) = self.constants.get(&v.to_bits()) { return *r }
        let r = self.place();
        self.code.start[r as usize] = v;
        self.constants.insert(v.to_bits(), r);
        r
    }
    fn array(&mut self, name: &str, k: Kind, flat: bool) -> What {
        self.code.arrays.push((name.into(), !flat));
        self.code.written.push(false);
        What::Array(self.code.arrays.len() as u32 - 1, k, !flat)
    }
    fn find(&mut self, name: &str) -> Res<What> {
        if let Some(w) = self.scopes.iter().rev().find_map(|s| s.get(name)) { return Ok(w.clone()) }
        // An output that is not declared is a DBL.
        if self.outs.iter().any(|o| o == name) {
            let w = What::Number(self.place(), Kind::Real);
            self.scopes[0].insert(name.into(), w.clone());
            return Ok(w);
        }
        let mut known: Vec<&str> = self.scopes.iter().flat_map(|s| s.keys()).chain(self.outs).map(String::as_str).collect();
        known.sort();
        known.dedup();
        self.at = self.at.saturating_sub(1);
        self.bad(format!("“{name}” is not known here. Declare it (float64 {name};) or add an input or output of this name.{}", if known.is_empty() { String::new() } else { format!(" Known are {}.", known.join(", ")) }))
    }

    // ---- expressions ----

    /// Assignments and what is under them; 
    fn expr(&mut self) -> Res<Got> {
        self.deep += 1;
        if self.deep > 100 { return self.bad("this is nested too deeply.") }
        let got = self.assigned();
        self.deep -= 1;
        got
    }
    fn assigned(&mut self) -> Res<Got> {
        if let Tok::Name(name) = self.peek().clone() && is_name(&name) && !matches!(self.after(), Tok::Sign("(")) {
            let from = self.at;
            self.next();
            // `a[i] =` can only be told from `a[i] +` after the brackets.
            let direct = matches!(self.peek(), Tok::Sign(s) if is_set(s));
            if direct || matches!(self.peek(), Tok::Sign("[")) && self.sets_after_brackets() {
                let what = self.find(&name)?;
                let ix = if direct { None } else { Some(self.index(&what, &name)?) };
                let Tok::Sign(sign) = self.next() else { unreachable!() };
                return self.set(&what, &name, ix, sign);
            }
            self.at = from;
        }
        self.choice()
    }
    fn sets_after_brackets(&self) -> bool {
        let (mut k, mut deep) = (self.at, 0);
        loop {
            match &self.t[k].0 {
                Tok::Sign("[") => deep += 1,
                Tok::Sign("]") => deep -= 1,
                Tok::Sign(s) if deep == 0 => return is_set(s),
                Tok::End => return false,
                _ if deep == 0 => return false,
                _ => {}
            }
            k += 1;
        }
    }
    fn index(&mut self, what: &What, name: &str) -> Res<(R, Option<R>)> {
        let What::Array(_, _, flat2) = what else { return self.bad(format!("“{name}” is a single number, not an array.")) };
        self.need("[")?;
        let a = self.held()?;
        self.need("]")?;
        let b = if self.take("[") { let b = self.held()?; self.need("]")?; Some(b) } else { None };
        if b.is_some() != *flat2 { return self.bad(format!("“{name}” has {}.", if *flat2 { "two dimensions: write [row][column]" } else { "one dimension" })) }
        Ok((a, b))
    }
    /// An expression whose value stays, whatever comes after it.
    fn held(&mut self) -> Res<R> {
        let g = self.expr()?;
        if g.temp { return Ok(g.r) }
        let r = self.place();
        self.put(Step::Copy(r, g.r));
        Ok(r)
    }
    fn read_at(&mut self, what: &What, (a, b): (R, Option<R>)) -> Got {
        let What::Array(k, kind, _) = what else { unreachable!() };
        let g = self.temp(kind.whole());
        self.put(match b { None => Step::Get(g.r, *k, a), Some(b) => Step::Get2(g.r, *k, a, b) });
        g
    }
    /// Puts a value where the name says; gives the value as it is there.
    fn store(&mut self, what: &What, ix: Option<(R, Option<R>)>, v: Got) -> Got {
        match (what, ix) {
            (What::Number(r, kind), _) => {
                if *kind == Kind::Real && self.redirect(v, *r) {
                    // The last step writes there by itself.
                } else if v.r != *r {
                    self.put(if *kind == Kind::Real { Step::Copy(*r, v.r) } else { Step::Fit(*kind, *r, v.r, v.whole) });
                }
                Got { r: *r, whole: kind.whole(), temp: false }
            }
            (What::Array(k, kind, _), Some((a, b))) => {
                let v = if *kind == Kind::Real || *kind == INT && v.whole && !v.temp { v } else { let g = self.temp(kind.whole()); self.put(Step::Fit(*kind, g.r, v.r, v.whole)); g };
                self.code.written[*k as usize] = true;
                self.put(match b { None => Step::Put(*k, a, v.r), Some(b) => Step::Put2(*k, a, b, v.r) });
                v
            }
            _ => unreachable!(),
        }
    }
    /// Lets the step that made a passing value put it into the variable.
    fn redirect(&mut self, v: Got, to: R) -> bool {
        if !v.temp || self.lands_here() { return false }
        match self.code.steps.last_mut() {
            Some(Step::Two(_, d, ..) | Step::Fn1(_, d, _) | Step::Fn2(_, d, ..) | Step::Rand(d) | Step::Copy(d, _) | Step::Get(d, ..) | Step::Get2(d, ..) | Step::Dim(d, ..)) if *d == v.r => { *d = to; true }
            _ => false,
        }
    }
    fn set(&mut self, what: &What, name: &str, ix: Option<(R, Option<R>)>, sign: &str) -> Res<Got> {
        let old = match (what, ix) {
            (What::Array(..), None) => { self.at -= 1; return self.bad(format!("“{name}” is an array: write {name}[0] for its first element.")) }
            (What::Number(r, k), _) => Some(Got { r: *r, whole: k.whole(), temp: false }),
            _ => None,
        };
        let v = if sign == "=" {
            self.expr()?
        } else {
            let old = match (old, ix) { (Some(o), _) => o, (_, Some(ix)) => self.read_at(what, ix), _ => unreachable!() };
            let v = self.expr()?;
            self.pair(&sign[..sign.len() - 1], old, v)?
        };
        Ok(self.store(what, ix, v))
    }
    fn choice(&mut self) -> Res<Got> {
        let c = self.chain(0)?;
        if !self.take("?") { return Ok(c) }
        let no = self.unless(c);
        let r = self.place();
        let a = self.expr()?;
        self.put(Step::Copy(r, a.r));
        self.need(":")?;
        let end = self.put(Step::Jump(0));
        let h = self.here();
        self.lead(no, h);
        let b = self.expr()?;
        self.put(Step::Copy(r, b.r));
        let h = self.here();
        self.lead(end, h);
        Ok(Got { r, whole: a.whole && b.whole, temp: true })
    }
    fn chain(&mut self, level: usize) -> Res<Got> {
        const LEVELS: [&[&str]; 10] = [&["||"], &["&&"], &["|"], &["^"], &["&"], &["==", "!="], &["<", "<=", ">", ">="], &["<<", ">>"], &["+", "-"], &["*", "/", "%"]];
        let Some(ops) = LEVELS.get(level) else { return self.sign() };
        let mut a = self.chain(level + 1)?;
        while let Tok::Sign(s) = *self.peek() && ops.contains(&s) {
            self.next();
            if level < 2 {
                // The second is only worked out if it matters.
                let r = self.place();
                let zero = self.constant(0.0);
                self.put(Step::Two(F::Ne, r, a.r, zero));
                let skip = self.put(if s == "&&" { Step::IfNot(r, 0) } else { Step::If(r, 0) });
                let b = self.chain(level + 1)?;
                self.put(Step::Two(F::Ne, r, b.r, zero));
                let h = self.here();
                self.lead(skip, h);
                a = Got { r, whole: true, temp: true };
            } else {
                let b = self.chain(level + 1)?;
                a = self.pair(s, a, b)?;
            }
        }
        Ok(a)
    }
    fn pair(&mut self, s: &str, a: Got, b: Got) -> Res<Got> {
        let both = a.whole && b.whole;
        let (f, whole) = match s {
            "+" => (F::Add, both), "-" => (F::Sub, both), "*" => (if both { F::IMul } else { F::Mul }, both),
            "/" => (F::Div, false), "%" => (F::Rem, both), "**" => (F::Pow, false),
            "<" => (F::Lt, true), "<=" => (F::Le, true), ">" => (F::Gt, true), ">=" => (F::Ge, true), "==" => (F::Eq, true), "!=" => (F::Ne, true),
            "^" if !both => return self.bad("“^” works on the bits of whole numbers here, as in LabVIEW. For a power write two stars: x**2."),
            "&" | "|" | "<<" | ">>" if !both => return self.bad(format!("“{s}” works on whole numbers only. {}", if s == "&" || s == "|" { "For “and” and “or” write && and ||." } else { "Declare them as int32." })),
            "&" => (F::BitAnd, true), "|" => (F::BitOr, true), "^" => (F::BitXor, true), "<<" => (F::Shl, true), ">>" => (F::Shr, true),
            _ => unreachable!("{s}"),
        };
        let g = self.temp(whole);
        self.put(Step::Two(f, g.r, a.r, b.r));
        Ok(g)
    }
    fn sign(&mut self) -> Res<Got> {
        self.deep += 1;
        if self.deep > 100 { return self.bad("this is nested too deeply.") }
        let got = self.signed();
        self.deep -= 1;
        got
    }
    fn signed(&mut self) -> Res<Got> {
        if self.take("-") {
            if let (Tok::Num(v, w), false) = (self.peek().clone(), matches!(self.after(), Tok::Sign("**"))) {
                self.next();
                return Ok(Got { r: self.constant(-v), whole: w, temp: false });
            }
            let a = self.sign()?;
            let g = self.temp(a.whole);
            self.put(Step::Fn1(|x| -x, g.r, a.r));
            return Ok(g);
        }
        if self.take("+") { return self.sign() }
        for (w, f) in [("!", (|x| (x == 0.0) as u8 as f64) as fn(f64) -> f64), ("~", |x| !(x as i64) as f64)] {
            if self.take(w) {
                let a = self.sign()?;
                if w == "~" && !a.whole { return self.bad("“~” works on whole numbers only. For “not” write !.") }
                let g = self.temp(true);
                self.put(Step::Fn1(f, g.r, a.r));
                return Ok(g);
            }
        }
        for (w, by) in [("++", 1.0), ("--", -1.0)] {
            if self.take(w) {
                let (what, ix) = self.target()?;
                return Ok(self.step(&what, ix, by));
            }
        }
        let a = self.atom()?;
        if self.take("**") {
            let b = self.sign()?;
            return self.pair("**", a, b);
        }
        Ok(a)
    }
    fn target(&mut self) -> Res<(What, Option<(R, Option<R>)>)> {
        let Tok::Name(name) = self.next() else { self.at -= 1; return self.bad("the name of a variable should come here.") };
        let what = self.find(&name)?;
        let ix = if matches!(what, What::Array(..)) { Some(self.index(&what, &name)?) } else { None };
        Ok((what, ix))
    }
    fn step(&mut self, what: &What, ix: Option<(R, Option<R>)>, by: f64) -> Got {
        let old = match (what, ix) { (What::Number(r, k), _) => Got { r: *r, whole: k.whole(), temp: false }, (_, Some(ix)) => self.read_at(what, ix), _ => unreachable!() };
        let one = self.constant(by);
        // The common i++ of an int32 or a float needs one step, not two.
        if let What::Number(r, Kind::Real) = what { self.put(Step::Two(F::Add, *r, *r, one)); return old }
        if let What::Number(r, INT) = what { self.put(Step::Inc(*r, by)); return old }
        let g = self.temp(old.whole);
        self.put(Step::Two(F::Add, g.r, old.r, one));
        self.store(what, ix, g)
    }
    fn atom(&mut self) -> Res<Got> {
        if self.take("(") {
            let g = self.expr()?;
            self.need(")")?;
            return Ok(g);
        }
        match self.next() {
            Tok::Num(v, whole) => Ok(Got { r: self.constant(v), whole, temp: false }),
            Tok::Name(name) if name == "pi" => Ok(Got { r: self.constant(std::f64::consts::PI), whole: false, temp: false }),
            Tok::Name(name) if matches!(self.peek(), Tok::Sign("(")) => self.call(&name),
            Tok::Name(name) if !is_name(&name) => { self.at -= 1; self.bad(format!("“{name}” cannot stand here.")) }
            Tok::Name(name) => {
                let what = self.find(&name)?;
                let ix = match &what {
                    What::Array(..) if matches!(self.peek(), Tok::Sign("[")) => Some(self.index(&what, &name)?),
                    What::Array(..) => return self.bad(format!("“{name}” is an array: write {name}[0] for its first element.")),
                    _ if matches!(self.peek(), Tok::Sign("[")) => return self.bad(format!("“{name}” is a single number, not an array.")),
                    _ => None,
                };
                for (w, by) in [("++", 1.0), ("--", -1.0)] {
                    if self.take(w) {
                        let g = match (&what, ix) { (What::Number(r, k), _) => { let g = self.temp(k.whole()); self.put(Step::Copy(g.r, *r)); g } (_, Some(ix)) => self.read_at(&what, ix), _ => unreachable!() };
                        self.step(&what, ix, by);
                        return Ok(g);
                    }
                }
                Ok(match (&what, ix) { (What::Number(r, k), _) => Got { r: *r, whole: k.whole(), temp: false }, (_, Some(ix)) => self.read_at(&what, ix), _ => unreachable!() })
            }
            t => { if t != Tok::End { self.at -= 1 } let s = self.seen(); self.bad(format!("a value should come before {s}.")) }
        }
    }
    fn call(&mut self, name: &str) -> Res<Got> {
        self.need("(")?;
        if name.eq_ignore_ascii_case("sizeofdim") {
            let Tok::Name(n) = self.next() else { return self.bad("sizeOfDim takes the name of an array and 0 or 1: sizeOfDim(x, 0).") };
            let What::Array(k, ..) = self.find(&n)? else { return self.bad(format!("“{n}” is a single number, not an array.")) };
            self.need(",")?;
            let d = self.expr()?;
            self.need(")")?;
            let g = self.temp(true);
            self.put(Step::Dim(g.r, k, d.r));
            return Ok(g);
        }
        if name == "rand" {
            self.need(")")?;
            let g = self.temp(false);
            self.put(Step::Rand(g.r));
            return Ok(g);
        }
        if let Some(f) = one(name) {
            let a = self.expr()?;
            self.need(")")?;
            let whole = matches!(name, "int" | "intrz" | "floor" | "ceil" | "sign") || a.whole && KEEP.contains(&name);
            let g = self.temp(whole);
            self.put(Step::Fn1(f, g.r, a.r));
            return Ok(g);
        }
        if let Some(f) = two(name) {
            let a = self.expr()?;
            self.need(",")?;
            let b = self.expr()?;
            self.need(")")?;
            let whole = a.whole && b.whole && KEEP.contains(&name);
            let g = self.temp(whole);
            self.put(Step::Fn2(f, g.r, a.r, b.r));
            return Ok(g);
        }
        self.at -= 1;
        self.bad(format!("there is no function “{name}”. There are abs, sqrt, exp, ln, log, log2, sin, cos, tan, asin, acos, atan, atan2, sinh, cosh, tanh, min, max, mod, rem, pow, int, intrz, floor, ceil, sign, rand and sizeOfDim."))
    }

    // ---- statements ----

    /// A jump that is taken if the condition does not hold.
    fn unless(&mut self, c: Got) -> usize {
        if let Some(Step::Two(f, r, a, b)) = self.code.steps.last().copied() && r == c.r && c.temp && COMPARE.contains(&f) && !self.lands_here() {
            self.code.steps.pop();
            self.code.lines.pop();
            return self.put(Step::Unless(f, a, b, 0));
        }
        self.put(Step::IfNot(c.r, 0))
    }
    /// Whether an earlier step jumps to the end: then the last one must stay.
    fn lands_here(&self) -> bool {
        self.landed == self.here()
    }
    fn block(&mut self) -> Res<()> {
        self.scopes.push(HashMap::new());
        self.deep += 1;
        if self.deep > 100 { return self.bad("this is nested too deeply.") }
        let r = self.statement();
        self.deep -= 1;
        self.scopes.pop();
        r
    }
    fn declare(&mut self, k: Kind) -> Res<()> {
        loop {
            let Tok::Name(name) = self.next() else { self.at -= 1; let s = self.seen(); return self.bad(format!("the name of a variable should come before {s}.")) };
            if !is_name(&name) { self.at -= 1; return self.bad(format!("“{name}” cannot be the name of a variable.")) }
            if self.scopes.last().unwrap().contains_key(&name) {
                self.at -= 1;
                return self.bad(format!("“{name}” is there already{}.", if self.scopes.len() == 1 { ", as an input or from an earlier declaration" } else { "" }));
            }
            if self.take("[") {
                let a = self.expr()?;
                self.need("]")?;
                let b = if self.take("[") { let b = self.expr()?; self.need("]")?; Some(b) } else { None };
                let what = self.array(&name, k, b.is_none());
                let What::Array(id, ..) = what else { unreachable!() };
                self.code.written[id as usize] = true;
                self.put(match b { None => Step::New(id, a.r), Some(b) => Step::New2(id, a.r, b.r) });
                self.scopes.last_mut().unwrap().insert(name, what);
            } else {
                let what = What::Number(self.place(), k);
                let v = if self.take("=") { self.expr()? } else { Got { r: self.constant(0.0), whole: true, temp: false } };
                self.store(&what, None, v);
                self.scopes.last_mut().unwrap().insert(name, what);
            }
            if !self.take(",") { return self.need(";") }
        }
    }
    fn statement(&mut self) -> Res<()> {
        if self.take(";") { return Ok(()) }
        if self.take("{") {
            self.scopes.push(HashMap::new());
            while !self.take("}") {
                if *self.peek() == Tok::End { return self.bad("a closing brace (}) is missing.") }
                self.statement()?;
            }
            self.scopes.pop();
            return Ok(());
        }
        if let Tok::Name(n) = self.peek().clone() && let Some(k) = kind(&n) && matches!(self.after(), Tok::Name(_)) {
            self.next();
            return self.declare(k);
        }
        if self.word("if") {
            let no = self.condition()?;
            self.block()?;
            if self.word("else") {
                let end = self.put(Step::Jump(0));
                let h = self.here();
                self.lead(no, h);
                self.block()?;
                let h = self.here();
                self.lead(end, h);
            } else {
                let h = self.here();
                self.lead(no, h);
            }
            return Ok(());
        }
        if self.word("while") {
            let top = self.here();
            let no = self.condition()?;
            self.exits.push((vec![no], Some(vec![])));
            self.block()?;
            self.put(Step::Back(top));
            self.leave(top);
            return Ok(());
        }
        if self.word("do") {
            let top = self.here();
            self.exits.push((vec![], Some(vec![])));
            self.block()?;
            if !self.word("while") { return self.bad("“while (…);” should come after the body of “do”.") }
            let ask = self.here();
            let no = self.condition()?;
            self.need(";")?;
            self.put(Step::Back(top));
            self.exits.last_mut().unwrap().0.push(no);
            self.leave(ask);
            return Ok(());
        }
        if self.word("for") {
            self.need("(")?;
            self.scopes.push(HashMap::new());
            if !self.take(";") {
                if let Tok::Name(n) = self.peek().clone() && let Some(k) = kind(&n) && matches!(self.after(), Tok::Name(_)) { self.next(); self.declare(k)? } else { self.list()?; self.need(";")? }
            }
            let top = self.here();
            let mut out = vec![];
            if !self.take(";") { let c = self.expr()?; out.push(self.unless(c)); self.need(";")? }
            // The step is written before the body and runs after it: read it later.
            let step = self.at;
            let mut deep = 0;
            while deep > 0 || !matches!(self.peek(), Tok::Sign(")")) {
                match self.next() { Tok::Sign("(") => deep += 1, Tok::Sign(")") => deep -= 1, Tok::End => return self.bad("“)” is missing after “for (”."), _ => {} }
            }
            self.need(")")?;
            self.exits.push((out, Some(vec![])));
            self.block()?;
            let (end, next) = (self.at, self.here());
            self.at = step;
            if !matches!(self.peek(), Tok::Sign(")")) { self.list()? }
            if !matches!(self.peek(), Tok::Sign(")")) { return self.need(")") }
            self.at = end;
            self.put(Step::Back(top));
            self.leave(next);
            self.scopes.pop();
            return Ok(());
        }
        if self.word("switch") { return self.switch() }
        for (w, last) in [("break", true), ("continue", false)] {
            if self.word(w) {
                self.need(";")?;
                let k = self.exits.iter().rposition(|e| last || e.1.is_some());
                let Some(k) = k else { return self.bad(format!("“{w}” only makes sense in a loop.")) };
                let at = self.put(Step::Jump(0));
                if last { self.exits[k].0.push(at) } else { self.exits[k].1.as_mut().unwrap().push(at) }
                return Ok(());
            }
        }
        self.list()?;
        self.need(";")
    }
    fn list(&mut self) -> Res<()> {
        loop {
            self.expr()?;
            if !self.take(",") { return Ok(()) }
        }
    }
    fn condition(&mut self) -> Res<usize> {
        self.need("(")?;
        let c = self.expr()?;
        self.need(")")?;
        Ok(self.unless(c))
    }
    /// Ends a loop: its breaks go here, its continues to `next`.
    fn leave(&mut self, next: u32) {
        let (out, on) = self.exits.pop().unwrap();
        let h = self.here();
        for j in out { self.lead(j, h) }
        for j in on.unwrap_or_default() {
            // Only this way back may be a plain jump: it goes to a step that leads to `Back`,
            // or, in a while loop, straight to the condition.
            if next as usize <= j { self.code.steps[j] = Step::Back(next) } else { self.lead(j, next) }
        }
    }
    fn switch(&mut self) -> Res<()> {
        self.need("(")?;
        let v = self.held()?;
        self.need(")")?;
        self.need("{")?;
        self.scopes.push(HashMap::new());
        self.exits.push((vec![], None));
        // The first jump leads to the comparisons, which come after the frames.
        let ask = self.put(Step::Jump(0));
        let (mut cases, mut other) = (vec![], None);
        while !self.take("}") {
            if *self.peek() == Tok::End { return self.bad("a closing brace (}) is missing.") }
            if self.word("case") {
                let minus = self.take("-");
                let Tok::Num(c, _) = self.next() else { self.at -= 1; return self.bad("a number should come after “case”.") };
                self.need(":")?;
                cases.push((if minus { -c } else { c }, self.here()));
            } else if self.word("default") {
                self.need(":")?;
                other = Some(self.here());
            } else {
                self.statement()?;
            }
        }
        let end = self.put(Step::Jump(0));
        self.exits.last_mut().unwrap().0.push(end);
        let h = self.here();
        self.lead(ask, h);
        for (c, to) in cases {
            let c = self.constant(c);
            self.put(Step::Unless(F::Ne, v, c, to));
        }
        if let Some(to) = other { self.put(Step::Jump(to)); }
        self.leave(0);
        self.scopes.pop();
        Ok(())
    }
}
fn is_set(s: &str) -> bool {
    s.ends_with('=') && !matches!(s, "==" | "!=" | "<=" | ">=")
}

impl Script {
    /// `ins`: the inputs with what reaches them; `outs`: the names of the outputs.
    pub fn read(text: &str, ins: &[(String, Type)], outs: &[String]) -> Result<Script, String> {
        for (k, name) in ins.iter().map(|i| &i.0).enumerate().chain(outs.iter().enumerate()) {
            if !is_name(name) { return Err(if name.is_empty() { "Give each input and output a name.".into() } else { format!("“{name}” cannot be the name of an input or output. Use letters, digits and _.") }) }
            if outs.iter().skip(k + 1).any(|o| o == name) && outs.get(k) == Some(name) || ins.iter().skip(k + 1).any(|o| o.0 == *name) && ins.get(k).is_some_and(|i| i.0 == *name) { return Err(format!("There are two of the name “{name}”.")) }
        }
        let empty = Script { steps: vec![], lines: vec![], start: vec![], arrays: vec![], written: vec![], ins: vec![], outs: vec![] };
        let mut r = Reader { t: words(text)?, at: 0, code: empty, scopes: vec![HashMap::new()], outs, constants: HashMap::new(), exits: vec![], deep: 0, landed: u32::MAX };
        for (name, t) in ins {
            let k = if *t.leaf() == Type::I32 { INT } else { Kind::Real };
            let what = match t.item() { None => What::Number(r.place(), k), Some(i) => r.array(name, k, i.item().is_none()) };
            r.code.ins.push(what.clone());
            r.scopes[0].insert(name.clone(), what);
        }
        while *r.peek() != Tok::End { r.statement()? }
        for name in outs {
            let what = r.find(name)?;
            r.code.outs.push(what);
        }
        Ok(r.code)
    }

    pub fn types(&self) -> Vec<Type> {
        self.outs.iter().map(|w| {
            let leaf = |k: &Kind| if k.whole() { Type::I32 } else { Type::Dbl };
            match w { What::Number(_, k) => leaf(k), What::Array(_, k, false) => leaf(k).arr(), What::Array(_, k, true) => leaf(k).arr().arr() }
        }).collect()
    }

    pub fn run(&self, x: &[&Value], halt: &AtomicBool) -> Result<Vec<Value>, String> {
        struct Array<'a> { v: Cow<'a, [f64]>, rows: usize, cols: usize }
        let mut s = self.start.clone();
        let mut arrays: Vec<Array> = self.arrays.iter().map(|_| Array { v: vec![].into(), rows: 0, cols: 0 }).collect();
        for (w, x) in self.ins.iter().zip(x) {
            match w {
                What::Number(r, _) => s[*r as usize] = x.num(),
                What::Array(k, _, two) => {
                    let a = &mut arrays[*k as usize];
                    if *two {
                        let rows = x.items();
                        (a.rows, a.cols) = (rows.len(), rows.iter().map(Value::len).max().unwrap_or(0));
                        let mut all = Vec::with_capacity(a.rows * a.cols);
                        for r in &rows { all.extend_from_slice(&r.floats()); all.resize(all.len() + a.cols - r.len(), 0.0) }
                        a.v = all.into();
                    } else {
                        a.v = x.floats();
                        a.rows = a.v.len();
                        if self.written[*k as usize] { a.v = std::mem::take(&mut a.v).into_owned().into() }
                    }
                }
            }
        }
        let (mut at, mut turns) = (0usize, 0u32);
        let place = |a: &Array, k: u32, i: f64, j: Option<f64>, at: usize| -> Result<usize, String> {
            let (i, j_) = (i.round_ties_even(), j.unwrap_or(0.0).round_ties_even());
            if i >= 0.0 && j_ >= 0.0 && (i as usize) < a.rows && (j.is_none() || (j_ as usize) < a.cols) { return Ok(if j.is_some() { i as usize * a.cols + j_ as usize } else { i as usize }) }
            let (name, size) = (&self.arrays[k as usize].0, if j.is_some() { format!("{} rows of {}", a.rows, a.cols) } else { format!("{} elements", a.rows) });
            Err(format!("Line {}: {name}[{i}]{} is not there: “{name}” has {size}, counted from 0.", self.lines[at], j.map_or(String::new(), |_| format!("[{j_}]"))))
        };
        let size = |v: f64, w: f64, at: usize| -> Result<(usize, usize), String> {
            let (a, b) = (v.round_ties_even(), w.round_ties_even());
            if a >= 0.0 && b >= 0.0 && a * b <= 2e8 { Ok((a as usize, b as usize)) } else { Err(format!("Line {}: an array cannot have {} elements.", self.lines[at], a * b)) }
        };
        let two = |f: F, a: f64, b: f64| -> f64 {
            let t = |b: bool| if b { 1.0 } else { 0.0 };
            match f {
                F::Add => a + b, F::Sub => a - b, F::Mul => a * b, F::Div => a / b, F::Rem => a % b,
                F::IMul => { let p = a * b; if p.abs() < 9e15 { p } else { (a as i64).wrapping_mul(b as i64) as i32 as f64 } }
                F::Pow => if b == 2.0 { a * a } else { a.powf(b) },
                F::Lt => t(a < b), F::Le => t(a <= b), F::Gt => t(a > b), F::Ge => t(a >= b), F::Eq => t(a == b), F::Ne => t(a != b),
                F::BitAnd => (a as i64 & b as i64) as f64, F::BitOr => (a as i64 | b as i64) as f64, F::BitXor => (a as i64 ^ b as i64) as f64,
                F::Shl => ((a as i64) << (b as i64).clamp(0, 31)) as f64, F::Shr => ((a as i64) >> (b as i64).clamp(0, 31)) as f64,
            }
        };
        macro_rules! v { ($r:expr) => { s[$r as usize] } }
        while let Some(step) = self.steps.get(at) {
            let me = at;
            at += 1;
            match *step {
                Step::Two(f, d, a, b) => v!(d) = two(f, v!(a), v!(b)),
                Step::Fn1(f, d, a) => v!(d) = f(v!(a)),
                Step::Fn2(f, d, a, b) => v!(d) = f(v!(a), v!(b)),
                Step::Rand(d) => v!(d) = crate::ops::random(),
                Step::Copy(d, a) => v!(d) = v!(a),
                Step::Inc(d, by) => { let v = v!(d) + by; v!(d) = if v.abs() < 2147483648.0 { v } else { fit(INT, v, true) } }
                Step::Fit(k, d, a, whole) => v!(d) = fit(k, v!(a), whole),
                Step::Jump(t) => at = t as usize,
                Step::Back(t) => {
                    at = t as usize;
                    turns = turns.wrapping_add(1);
                    if turns & 0xfff == 0 && halt.load(Relaxed) { return Err("The program was stopped.".into()) }
                }
                Step::IfNot(a, t) => if v!(a) == 0.0 { at = t as usize },
                Step::If(a, t) => if v!(a) != 0.0 { at = t as usize },
                Step::Unless(f, a, b, t) => {
                    let (a, b) = (v!(a), v!(b));
                    let yes = match f { F::Lt => a < b, F::Le => a <= b, F::Gt => a > b, F::Ge => a >= b, F::Eq => a == b, _ => a != b };
                    if !yes { at = t as usize }
                }
                Step::Get(d, k, i) => { let a = &arrays[k as usize]; v!(d) = a.v[place(a, k, v!(i), None, me)?] }
                Step::Get2(d, k, i, j) => { let a = &arrays[k as usize]; v!(d) = a.v[place(a, k, v!(i), Some(v!(j)), me)?] }
                Step::Put(k, i, x) => { let a = &mut arrays[k as usize]; let p = place(a, k, v!(i), None, me)?; if let Cow::Owned(o) = &mut a.v { o[p] = v!(x) } }
                Step::Put2(k, i, j, x) => { let a = &mut arrays[k as usize]; let p = place(a, k, v!(i), Some(v!(j)), me)?; if let Cow::Owned(o) = &mut a.v { o[p] = v!(x) } }
                Step::Dim(d, k, n) => v!(d) = match (v!(n) as i64, self.arrays[k as usize].1) { (0, _) => arrays[k as usize].rows, (1, true) => arrays[k as usize].cols, _ => 0 } as f64,
                Step::New(k, n) => { let (n, _) = size(v!(n), 1.0, me)?; arrays[k as usize] = Array { v: vec![0.0; n].into(), rows: n, cols: 1 } }
                Step::New2(k, n, m) => { let (n, m) = size(v!(n), v!(m), me)?; arrays[k as usize] = Array { v: vec![0.0; n * m].into(), rows: n, cols: m } }
            }
        }
        Ok(self.outs.iter().map(|w| match w {
            What::Number(r, k) => if k.whole() { Value::Int(s[*r as usize] as i64 as i32) } else { Value::Num(s[*r as usize]) },
            What::Array(k, kind, two) => {
                let a = &mut arrays[*k as usize];
                let row = |v: &[f64]| if kind.whole() { Value::Ints(Arc::new(v.iter().map(|v| *v as i64 as i32).collect())) } else { Value::nums(v.to_vec()) };
                if *two { Value::List(Arc::new((0..a.rows).map(|r| row(&a.v[r * a.cols..(r + 1) * a.cols])).collect())) } else { row(&a.v) }
            }
        }).collect())
    }
}

/// A number as a variable of this kind holds it. Halves go to the even
/// neighbour and what is too large to the limit; whole numbers start again
/// at the other end, as in LabVIEW.
fn fit(k: Kind, v: f64, whole: bool) -> f64 {
    match k {
        Kind::Real => v,
        Kind::Single => v as f32 as f64,
        Kind::Int(bits, signed) => {
            let (lo, hi) = if signed { (-(2f64.powi(bits as i32 - 1)), 2f64.powi(bits as i32 - 1) - 1.0) } else { (0.0, 2f64.powi(bits as i32) - 1.0) };
            if v >= lo && v <= hi { return v.round_ties_even() }
            if v.is_nan() { return 0.0 }
            if !whole { return v.clamp(lo, hi).round_ties_even() }
            let span = 1i64 << bits;
            let q = (v as i64).rem_euclid(span);
            (if signed && q > hi as i64 { q - span } else { q }) as f64
        }
    }
}
