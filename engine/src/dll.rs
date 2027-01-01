//! Calls a function of a shared library (.dll, .dylib, .so), as it is written in C:
//! `double hypot(double x, double y);`. A single star is one value that the
//! function may change, `x[]` an array, `const` something it only reads.
use crate::model::Port;
use crate::value::*;
use serde_json::{Value as Json, json};
use std::collections::HashMap;
use std::ffi::{CString, c_char};
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum C { Void, Bool, I(u8), U(u8), F32, F64, Ptr }
impl C {
    fn size(self) -> usize { match self { C::Void => 1, C::Bool => 1, C::I(n) | C::U(n) => n as usize, C::F32 => 4, C::F64 | C::Ptr => 8 } }
    /// What it is on a wire: numbers too large for an I32 go as DBL.
    fn ty(self) -> Type { match self { C::Bool => Type::Bool, C::I(_) | C::U(1 | 2) => if self == C::I(8) { Type::Dbl } else { Type::I32 }, _ => Type::Dbl } }
    fn bytes(self, v: &Value) -> Vec<u8> {
        let x = match v { Value::Bool(b) => *b as i32 as f64, v => v.num() };
        let whole = || x.round_ties_even();
        match self {
            C::F32 => (x as f32).to_ne_bytes().to_vec(),
            C::F64 => x.to_ne_bytes().to_vec(),
            C::Bool => vec![(x != 0.0) as u8],
            C::U(n) => (whole() as u64).to_le_bytes()[..n as usize].to_vec(),
            C::Ptr => (whole() as u64).to_le_bytes().to_vec(),
            C::I(n) => (whole() as i64).to_le_bytes()[..n as usize].to_vec(),
            C::Void => vec![0],
        }
    }
    /// Spread over a whole register.
    fn wide(self, v: &Value) -> u64 {
        let b = self.bytes(v);
        let fill = if matches!(self, C::I(_)) && b.last().is_some_and(|b| b & 0x80 > 0) { 0xff } else { 0 };
        u64::from_le_bytes(std::array::from_fn(|k| b.get(k).copied().unwrap_or(fill)))
    }
    fn read(self, b: &[u8]) -> Value {
        let n = self.size();
        let u = u64::from_le_bytes(std::array::from_fn(|k| if k < n { b[k] } else { 0 }));
        let i = (u << (64 - 8 * n)) as i64 >> (64 - 8 * n);
        match self {
            C::Bool => Value::Bool(u != 0),
            C::F32 => Value::Num(f32::from_bits(u as u32) as f64),
            C::F64 => Value::Num(f64::from_bits(u)),
            C::I(8) => Value::Num(i as f64),
            C::I(_) => Value::Int(i as i32),
            C::U(1 | 2) => Value::Int(u as i32),
            _ => Value::Num(u as f64),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    Plain,
    /// One value it points at; it may be changed.
    One,
    /// Elements; with a count: only an output, with room for so many.
    Many(Option<usize>),
    Text(Option<usize>),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Param { pub name: String, pub c: C, pub how: How, pub reads: bool }
#[derive(Clone, Debug)]
pub struct Call { name: String, back: Option<(C, bool)>, params: Vec<Param> }
impl Param {
    fn goes_in(&self) -> bool { !matches!(self.how, How::Many(Some(_)) | How::Text(Some(_))) }
    fn comes_out(&self) -> bool { self.how != How::Plain && !self.reads }
    fn ty(&self) -> Type { match self.how { How::Text(_) => Type::Str, How::Many(_) => self.c.ty().arr(), _ => self.c.ty() } }
}

fn base(words: &[&str]) -> Option<C> {
    let long = size_of::<std::ffi::c_long>() as u8;
    let whole = match words.join(" ").as_str() {
        "void" => return Some(C::Void), "float" | "sgl" => return Some(C::F32), "double" | "float64" => return Some(C::F64),
        "bool" | "_Bool" => return Some(C::Bool), "BOOL" => return Some(C::I(4)), "HANDLE" | "HWND" | "uintptr_t" | "intptr_t" => return Some(C::Ptr),
        "size_t" | "uint64_t" | "uint64" | "UINT64" => return Some(C::U(8)), "ssize_t" | "int64_t" | "int64" | "INT64" => return Some(C::I(8)),
        "int8_t" | "int8" => return Some(C::I(1)), "uint8_t" | "uint8" | "BYTE" | "byte" | "uchar" => return Some(C::U(1)),
        "int16_t" | "int16" => return Some(C::I(2)), "uint16_t" | "uint16" | "WORD" | "ushort" => return Some(C::U(2)),
        "int32_t" | "int32" | "INT32" | "LONG" => return Some(C::I(4)), "uint32_t" | "uint32" | "UINT32" | "DWORD" | "UINT" | "ULONG" | "uint" => return Some(C::U(4)),
        _ => words,
    };
    let count = |w: &str| whole.iter().filter(|q| **q == w).count();
    if whole.is_empty() || whole.iter().any(|w| !["unsigned", "signed", "int", "long", "short", "char"].contains(w)) { return None }
    let n = if count("char") > 0 { 1 } else if count("short") > 0 { 2 } else if count("long") > 1 { 8 } else if count("long") > 0 { long } else { 4 };
    Some(if count("unsigned") > 0 { C::U(n) } else { C::I(n) })
}
/// A type and a name, such as `const double *x`: the type, the stars, the name, `[n]`, and `const`.
fn piece(s: &str) -> Option<(C, usize, String, Option<Option<usize>>, bool, bool)> {
    let s = s.trim();
    let (s, room) = match s.split_once('[') {
        Some((a, b)) => { let n = b.trim().strip_suffix(']')?.trim(); (a, Some(if n.is_empty() { None } else { Some(n.parse().ok()?) })) }
        None => (s, None),
    };
    let stars = s.matches('*').count();
    let s = s.replace('*', " ");
    let mut words: Vec<&str> = s.split_whitespace().filter(|w| !["struct", "extern", "static", "inline", "__stdcall", "__cdecl", "WINAPI", "CALLBACK", "volatile", "restrict"].contains(w)).collect();
    let reads = words.contains(&"const");
    words.retain(|w| *w != "const");
    let letter = |w: &[&str]| w.contains(&"char") && !w.contains(&"unsigned") && !w.contains(&"signed");
    if let Some(c) = base(&words) { return Some((c, stars, String::new(), room, reads, letter(&words))) }
    let name = words.pop()?.to_string();
    Some((base(&words)?, stars, name, room, reads, letter(&words)))
}

impl Call {
    pub fn read(code: &str) -> Result<Call, String> {
        let mut s = String::new();
        // Remarks go.
        let mut rest = code;
        while let Some(k) = rest.find("/*") { s += &rest[..k]; rest = rest[k..].find("*/").map_or("", |e| &rest[k + e + 2..]); s.push(' ') }
        s += rest;
        let s = s.lines().map(|l| l.split("//").next().unwrap()).collect::<Vec<_>>().join(" ");
        // What only a compiler needs: __declspec(dllexport), extern "C".
        let mut s = s.replace("\"C\"", " ");
        for w in ["__declspec", "__attribute__"] {
            while let Some(k) = s.find(w) {
                let mut deep = 0;
                let end = s[k..].char_indices().find_map(|(i, c)| { deep += (c == '(') as i32 - (c == ')') as i32; (c == ')' && deep <= 0).then_some(k + i + 1) }).unwrap_or(s.len());
                s.replace_range(k..end, " ");
            }
        }
        let s = s.trim().trim_end_matches(';').trim();
        if s.is_empty() { return Err("Write the function as it stands in the library's header, for example: double hypot(double x, double y);".into()) }
        let (head, inside) = s.strip_suffix(')').and_then(|s| s.split_once('(')).ok_or("This is not one function of C. Write it as in the library's header, for example: double hypot(double x, double y);")?;
        if inside.contains(['(', '{', ';']) { return Err("Only one function, and none that takes another function.".into()) }
        let no = |what: &str| format!("“{}” is not a type that can be passed. There are: int, unsigned, long, short, char, int8_t to int64_t, uint8_t to uint64_t, size_t, float, double, bool, void*, char* for texts, and arrays such as double x[].", what.trim());
        let (c, stars, name, _, _, letters) = piece(head).ok_or_else(|| no(head))?;
        if name.is_empty() { return Err("The function has no name.".into()) }
        let back = match (c, stars) { (C::Void, 0) => None, (_, 0) => Some((c, false)), (_, 1) if letters => Some((C::Ptr, true)), _ => Some((C::Ptr, false)) };
        let mut params: Vec<Param> = vec![];
        let list: Vec<&str> = if matches!(inside.trim(), "" | "void") { vec![] } else { inside.split(',').collect() };
        for (k, q) in list.iter().enumerate() {
            if q.trim() == "..." { return Err("A function with any number of inputs (…) cannot be called.".into()) }
            let (c, stars, name, room, reads, letters) = piece(q).ok_or_else(|| no(q))?;
            let name = if name.is_empty() { format!("input {}", k + 1) } else { name };
            let (c, how) = match (c, stars, room) {
                (C::Void, 0, _) => return Err(no(q)),
                (C::Void, 1, None) => (C::Ptr, How::Plain),
                (_, 0, None) => (c, How::Plain),
                (_, 1, None) if letters => (c, How::Text(None)),
                (_, 0, Some(n)) if letters => (c, How::Text(n)),
                (_, 1, None) => (c, How::One),
                (_, 0, Some(n)) => (c, How::Many(n)),
                (_, 2, None) => (C::Ptr, How::One),
                _ => return Err(no(q)),
            };
            if matches!(how, How::Many(Some(n)) | How::Text(Some(n)) if n == 0 || n > 100_000_000) { return Err(format!("“{name}” has no sensible size.")) }
            if matches!(name.as_str(), "library" | "error in" | "error out" | "result") || params.iter().any(|p| p.name == name) { return Err(format!("Give the input “{name}” another name: this one is taken.")) }
            params.push(Param { name, c, how, reads });
        }
        Ok(Call { name, back, params })
    }
    pub fn ports(code: &str) -> (Vec<Port>, Vec<Port>) {
        let p = |name: &str, ty: String, default: Option<Json>| Port { name: name.into(), ty, default };
        let (mut ins, mut outs) = (vec![p("library", "str".into(), Some(json!("")))], vec![]);
        if let Ok(c) = Call::read(code) {
            if let Some((b, text)) = c.back { outs.push(p("result", if text { "str".into() } else { b.ty().to_string() }, None)) }
            for q in &c.params {
                let blank = match (q.how, q.c) { (How::Text(_), _) => json!(""), (How::Many(_), _) => json!([]), (_, C::Bool) => json!(false), _ => json!(0) };
                if q.goes_in() { ins.push(p(&q.name, q.ty().to_string(), (q.how == How::One).then_some(blank))) }
                if q.comes_out() { outs.push(p(&q.name, q.ty().to_string(), None)) }
            }
        }
        ins.push(p("error in", "err".into(), Some(Json::Null)));
        outs.push(p("error out", "err".into(), None));
        (ins, outs)
    }

    pub fn run(&self, x: &[Value]) -> Result<Vec<Value>, String> {
        let lib = library(x[0].str())?;
        let sign = CString::new(self.name.as_str()).map_err(|_| "This is no name of a function.")?;
        // SAFETY: only looks the name up; the address is used as the text of the block says.
        let f = unsafe { lib.get::<*const ()>(sign.as_bytes_with_nul()) }.map_err(|_| format!("There is no function “{}” in this library. Names are told apart by capitals; those of C++ need extern \"C\".", self.name))?;
        let f = *f;
        // What the pointers point at, kept until the call is over. Eight bytes each, so that all lie well.
        let (mut rooms, mut args, mut given): (Vec<Vec<u64>>, Vec<(u64, C)>, _) = (vec![], vec![], x[1..].iter());
        for p in &self.params {
            let v = if p.goes_in() { given.next().cloned().unwrap_or(Value::Empty) } else { Value::Empty };
            let bytes = match p.how {
                How::Plain => { args.push((p.c.wide(&v), p.c)); continue }
                How::One => p.c.bytes(&v),
                How::Many(Some(n)) => vec![0; n * p.c.size()],
                How::Text(Some(n)) => vec![0; n],
                How::Many(None) => v.items().iter().flat_map(|v| p.c.bytes(v)).collect(),
                // Room to grow, as functions that fill in a text expect it.
                How::Text(None) => { let mut b = crate::ops::bytes(v.str()); let n = b.len() + 1; b.resize(if p.reads { n } else { n.max(4096) }, 0); b }
            };
            let mut room = vec![0u64; bytes.len() / 8 + 1];
            // SAFETY: the room is at least as long.
            unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), room.as_mut_ptr() as *mut u8, bytes.len()) };
            args.push((room.as_mut_ptr() as u64, C::Ptr));
            rooms.push(room);
        }
        // SAFETY: as far as the text of the block is what the library really has; nobody can check that.
        let (whole, real) = unsafe { call(f, &args, matches!(self.back, Some((C::F32 | C::F64, _))))? };
        let mut out = vec![];
        match self.back {
            // SAFETY: a text of C ends with a zero; the function says that it gives one.
            Some((_, true)) => out.push(Value::text(if whole == 0 { String::new() } else { letters(unsafe { std::ffi::CStr::from_ptr(whole as *const c_char) }.to_bytes()) })),
            Some((c @ (C::F32 | C::F64), _)) => out.push(c.read(&real.to_bits().to_le_bytes())),
            Some((c, _)) => out.push(c.read(&whole.to_le_bytes())),
            None => {}
        }
        let (mut rooms, mut given) = (rooms.iter(), x[1..].iter());
        for p in &self.params {
            let v = if p.goes_in() { given.next() } else { None };
            if p.how == How::Plain { continue }
            let room = rooms.next().unwrap();
            // SAFETY: the same bytes, read one by one.
            let b = unsafe { std::slice::from_raw_parts(room.as_ptr() as *const u8, room.len() * 8) };
            if !p.comes_out() { continue }
            let many = |n: usize| Value::array(&p.c.ty(), (0..n).map(|k| p.c.read(&b[k * p.c.size()..])).collect());
            out.push(match p.how {
                How::One => p.c.read(b),
                How::Many(n) => many(n.unwrap_or_else(|| v.map_or(0, |v| v.len()))),
                _ => { let n = if let How::Text(Some(n)) = p.how { n } else { b.len() }; Value::text(letters(b[..n].split(|b| *b == 0).next().unwrap())) }
            });
        }
        Ok(out)
    }
}
/// As UTF-8 where it is that, else byte by byte.
fn letters(b: &[u8]) -> String { std::str::from_utf8(b).map_or_else(|_| b.iter().map(|b| *b as char).collect(), str::to_string) }

/// A library stays loaded once it is: what it has started may still be at work.
fn library(name: &str) -> Result<Arc<libloading::Library>, String> {
    static ALL: OnceLock<Mutex<HashMap<String, Arc<libloading::Library>>>> = OnceLock::new();
    let name = name.trim();
    let mut all = ALL.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    if let Some(l) = all.get(name) { return Ok(l.clone()) }
    // Without a name: the library of C itself.
    let names: Vec<String> = if name.is_empty() {
        ["ucrtbase.dll", "/usr/lib/libSystem.B.dylib", "libm.so.6", "libc.so.6"].map(String::from).into()
    } else {
        // With a folder in its name it is a place; without one the system looks for it.
        let place = if name.contains(['/', '\\']) || name.starts_with('~') { crate::file::place(name)?.to_string_lossy().into_owned() } else { name.to_string() };
        if name.contains(['/', '\\']) && !std::path::Path::new(&place).exists() && !place.ends_with(".dylib") { return Err(format!("There is no library at {place}.")) }
        vec![place]
    };
    let mut why = String::new();
    for n in names {
        // SAFETY: loading it runs its own start, as the user asks for.
        match unsafe { libloading::Library::new(&n) } {
            Ok(l) => { let l = Arc::new(l); all.insert(name.into(), l.clone()); return Ok(l) }
            Err(e) => why = e.to_string(),
        }
    }
    Err(format!("The library {name} could not be loaded. It must be made for this computer ({} {}). {why}", std::env::consts::OS, std::env::consts::ARCH))
}

/// Whole numbers and pointers go in registers of their own, real ones in others, in order;
/// what has no room there lies on the stack. So one shape of function fits every call.
/// Gives the whole number and the real one that come back; only one of them means something.
#[cfg(not(windows))]
unsafe fn call(f: *const (), args: &[(u64, C)], real: bool) -> Result<(u64, f64), String> {
    const WHOLE: usize = if cfg!(target_arch = "aarch64") { 8 } else { 6 };
    const DEEP: usize = 12;
    let (mut a, mut d, mut s) = ([0u64; 8], [0f64; 8], [0u8; DEEP * 8]);
    let (mut na, mut nd, mut at) = (0usize, 0usize, 0usize);
    for &(v, c) in args {
        if matches!(c, C::F32 | C::F64) && nd < 8 { d[nd] = f64::from_bits(v); nd += 1 }
        else if !matches!(c, C::F32 | C::F64) && na < WHOLE { a[na] = v; na += 1 }
        else {
            // Apple packs them on the stack; others give each eight bytes.
            let n = if cfg!(all(target_vendor = "apple", target_arch = "aarch64")) { c.size() } else { 8 };
            at = at.next_multiple_of(n);
            if at + n > s.len() { return Err("This function takes too many inputs.".into()) }
            s[at..at + n].copy_from_slice(&v.to_le_bytes()[..n]);
            at += n;
        }
    }
    let s: [u64; DEEP] = std::array::from_fn(|k| u64::from_le_bytes(s[k * 8..k * 8 + 8].try_into().unwrap()));
    macro_rules! go { ($back:ty; $($a:literal)*) => {{
        type F = unsafe extern "C" fn($(one!($a u64),)* f64, f64, f64, f64, f64, f64, f64, f64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64) -> $back;
        // SAFETY: the caller's promise; what the function does not take it does not look at.
        unsafe { std::mem::transmute::<*const (), F>(f)($(a[$a],)* d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7], s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7], s[8], s[9], s[10], s[11]) }
    }} }
    macro_rules! one { ($a:literal $t:ty) => { $t } }
    #[cfg(target_arch = "aarch64")]
    return Ok(if real { (0, go!(f64; 0 1 2 3 4 5 6 7)) } else { (go!(u64; 0 1 2 3 4 5 6 7), 0.0) });
    #[cfg(not(target_arch = "aarch64"))]
    return Ok(if real { (0, go!(f64; 0 1 2 3 4 5)) } else { (go!(u64; 0 1 2 3 4 5), 0.0) });
}
/// On Windows each of the first four has its own register, whole or real by its place;
/// the others lie on the stack, eight bytes each, where a real one is its bits.
#[cfg(windows)]
unsafe fn call(f: *const (), args: &[(u64, C)], real: bool) -> Result<(u64, f64), String> {
    if args.len() > 16 { return Err("This function takes too many inputs.".into()) }
    let a: [u64; 16] = std::array::from_fn(|k| args.get(k).map_or(0, |a| a.0));
    let which = (0..4).filter(|&k| args.get(k).is_some_and(|a| matches!(a.1, C::F32 | C::F64))).fold(0, |w, k| w | 1 << k);
    macro_rules! w { (u $k:literal) => { a[$k] }; (f $k:literal) => { f64::from_bits(a[$k]) } }
    macro_rules! t { (u) => { u64 }; (f) => { f64 } }
    macro_rules! go { ($back:ty; $p:tt $q:tt $r:tt $s:tt) => {{
        type F = unsafe extern "C" fn(t!($p), t!($q), t!($r), t!($s), u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64) -> $back;
        // SAFETY: the caller's promise; what the function does not take it does not look at.
        unsafe { std::mem::transmute::<*const (), F>(f)(w!($p 0), w!($q 1), w!($r 2), w!($s 3), a[4], a[5], a[6], a[7], a[8], a[9], a[10], a[11], a[12], a[13], a[14], a[15]) }
    }} }
    macro_rules! all { ($back:ty) => { match which {
        0 => go!($back; u u u u), 1 => go!($back; f u u u), 2 => go!($back; u f u u), 3 => go!($back; f f u u),
        4 => go!($back; u u f u), 5 => go!($back; f u f u), 6 => go!($back; u f f u), 7 => go!($back; f f f u),
        8 => go!($back; u u u f), 9 => go!($back; f u u f), 10 => go!($back; u f u f), 11 => go!($back; f f u f),
        12 => go!($back; u u f f), 13 => go!($back; f u f f), 14 => go!($back; u f f f), _ => go!($back; f f f f),
    } } }
    Ok(if real { (0, all!(f64)) } else { (all!(u64), 0.0) })
}
