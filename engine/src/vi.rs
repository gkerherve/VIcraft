//! Opens LabVIEW's `.vi` files. National Instruments does not describe the
//! format; this follows what is found in files, and says what it could not
//! take over. `vi_write.rs` writes them.
//!
//! A `.vi` is a list of blocks of data with four-letter names. `BDHb` holds
//! the block diagram and `FPHb` the front panel, each a tree of objects packed
//! with zlib; `VCTP` holds the data types. The numbers of the objects' classes
//! and fields are the ones the pylabview project gives names to.
use crate::value::hide;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// How much larger things are drawn than in LabVIEW, whose blocks are smaller.
pub(crate) const SCALE: f64 = 1.6;

mod field {
    pub const BOUNDS: i32 = 14;
    pub const DEFAULT_CASE: i32 = 565;
    pub const DCO: i32 = 48;
    pub const DDO: i32 = 52;
    pub const FRAMES: i32 = 63;
    pub const TUNNEL_MODE: i32 = 607;
    pub const INNER_TUNNEL: i32 = 117;
    pub const LABEL: i32 = 127;
    pub const NODES: i32 = 164;
    pub const FLAGS: i32 = 172;
    pub const PARM: i32 = 191;
    pub const PARTS: i32 = 194;
    pub const PRIMITIVE: i32 = 203;
    pub const ROOT: i32 = 214;
    pub const RIGHT_SHIFT: i32 = 216;
    pub const SIGNALS: i32 = 233;
    pub const TERM_BOUNDS: i32 = 266;
    pub const TERMS: i32 = 268;
    pub const TEXT: i32 = 270;
    pub const TYPE: i32 = 283;
    pub const LAYERS: i32 = 303;
    pub const LEFT_SHIFTS: i32 = 140;
    pub const RANGES: i32 = 567;
    pub const STRINGS: i32 = 569;
    pub const CONSTANT: i32 = 589;
    /// What a control starts with.
    pub const START: i32 = 571;
    pub const CODE: i32 = 86;
    pub const NAME: i32 = 287;
    pub const FLAT_FRAMES: i32 = 230;
    pub const ELEMENT: i32 = 107;
    pub const SHOWN: i32 = 46;
    pub const EVENTS: i32 = 570;
}
use field::*;

// ---- the file ----

fn u16_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_be_bytes(b.get(at..at + 2)?.try_into().ok()?) as usize)
}
fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_be_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}
fn whole(b: &[u8]) -> i64 {
    b.iter().take(8).fold(0, |v, &q| v << 8 | q as i64)
}
fn text(b: &[u8]) -> String {
    // Written on Windows or on a Mac, mostly plain letters.
    std::str::from_utf8(b).map_or_else(|_| b.iter().map(|&c| c as char).collect(), str::to_string)
}

fn sections(b: &[u8]) -> Option<HashMap<(String, i32), &[u8]>> {
    if !b.starts_with(b"RSRC") {
        return None;
    }
    let (info, data) = (u32_at(b, 16)?, u32_at(b, 24)?);
    let base = info.checked_add(u32_at(b, info.checked_add(44)?)?)?;
    let mut out = HashMap::new();
    for k in 0..u32_at(b, base)?.checked_add(1)?.min(4096) {
        let q = base + 4 + 12 * k;
        let (name, count, from) = (text(b.get(q..q + 4)?), u32_at(b, q + 4)?, u32_at(b, q + 8)?);
        for j in 0..count.checked_add(1)?.min(65536) {
            let q = base.checked_add(from)? + 20 * j;
            let at = data.checked_add(u32_at(b, q + 12)?)?;
            let part = b.get(at + 4..(at + 4).checked_add(u32_at(b, at)?)?)?;
            out.insert((name.clone(), u32_at(b, q)? as u32 as i32), part);
        }
    }
    Some(out)
}
fn unpack(b: &[u8]) -> Option<Vec<u8>> {
    miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(b.get(4..)?, 256 << 20).ok()
}

// ---- the tree of objects ----

#[derive(Default)]
struct Obj {
    tag: i32,
    class: Option<i32>,
    id: Option<i32>,
    /// Which of a list, where some are left out.
    place: Option<i32>,
    data: Vec<u8>,
    kids: Vec<usize>,
}
struct Tree {
    all: Vec<Obj>,
    /// Objects by number; others only refer to them.
    by_id: HashMap<i32, usize>,
}

impl Tree {
    fn read(d: &[u8]) -> Option<Tree> {
        let mut p = 4;
        let (mut all, mut open) = (vec![Obj::default()], vec![0usize]);
        let mut by_id = HashMap::new();
        fn size(d: &[u8], p: &mut usize) -> Option<usize> {
            let mut v = *d.get(*p)? as usize;
            *p += 1;
            // Two marks: a longer number of two bytes, or of four.
            if v == 0xff {
                v = u16_at(d, *p)?;
                *p += 2;
            } else if v == 0xfe {
                v = u32_at(d, *p)?;
                *p += 4;
            }
            Some(v)
        }
        while p < d.len() {
            let h = u16_at(d, p)?;
            p += 2;
            let (len, scope) = (h >> 13, h >> 10 & 3);
            let mut o = Obj { tag: (h & 0x3ff) as i32 - 31, ..Obj::default() };
            if h & 0x3ff == 0x3ff {
                o.tag = u32_at(d, p)? as u32 as i32;
                p += 4;
            }
            if h >> 12 & 1 == 1 {
                for _ in 0..size(d, &mut p)? {
                    let mut k = *d.get(p)? as i8 as i32;
                    p += 1;
                    if k == -128 {
                        k = u16_at(d, p)? as u16 as i16 as i32;
                        p += 2;
                    }
                    let mut v = u16_at(d, p)? as u16 as i16 as i32;
                    p += 2;
                    if v == -32768 {
                        v = u32_at(d, p)? as u32 as i32;
                        p += 4;
                    }
                    match k {
                        -2 => o.class = Some(v),
                        -3 => o.id = Some(v),
                        -6 => o.place = Some(v),
                        _ => {}
                    }
                }
            }
            let n = match len {
                0 | 7 => 0,
                5 => 8,
                6 => size(d, &mut p)?,
                n => n,
            };
            o.data = d.get(p..p.checked_add(n)?)?.to_vec();
            if len == 7 {
                o.data = vec![1];
            }
            p += n;
            if scope == 2 {
                (open.len() > 1 && all[*open.last()?].tag == o.tag).then_some(())?;
                open.pop();
                continue;
            }
            let k = all.len();
            if let (Some(_), Some(id)) = (o.class, o.id) {
                by_id.insert(id, k);
            }
            all[*open.last()?].kids.push(k);
            all.push(o);
            if scope == 0 {
                open.push(k);
            }
        }
        (open.len() == 1).then_some(Tree { all, by_id })
    }
    fn field(&self, k: usize, tag: i32) -> Option<usize> {
        self.all[k].kids.iter().copied().find(|&q| self.all[q].tag == tag)
    }
    fn data(&self, k: usize, tag: i32) -> &[u8] {
        self.field(k, tag).map_or(&[], |q| &self.all[q].data)
    }
    /// The object itself where only its number stands.
    fn real(&self, k: usize) -> usize {
        match (self.all[k].class, self.all[k].id) {
            (None, Some(id)) => self.by_id.get(&id).copied().unwrap_or(k),
            _ => k,
        }
    }
    fn list(&self, k: usize, tag: i32) -> Vec<usize> {
        self.field(k, tag).map_or(vec![], |q| self.all[q].kids.iter().map(|&q| self.real(q)).collect())
    }
    fn object(&self, k: usize, tag: i32) -> Option<usize> {
        self.field(k, tag).map(|q| self.real(q))
    }
    fn class(&self, k: usize) -> i32 {
        self.all[k].class.unwrap_or(0)
    }
    /// Left, top, right, bottom.
    fn bounds(&self, k: usize, tag: i32) -> Option<[f64; 4]> {
        let d = self.data(k, tag);
        let v = |at| u16_at(d, at).map(|v| v as u16 as i16 as f64);
        Some([v(2)?, v(0)?, v(6)?, v(4)?])
    }
    fn flags(&self, k: usize) -> i64 {
        whole(self.data(k, FLAGS))
    }
    fn words(&self, label: usize) -> Option<String> {
        let t = self.field(self.field(label, TEXT)?, 3)?;
        Some(text(&self.all[t].data).trim_matches(|c: char| c == '\0' || c.is_whitespace()).to_string()).filter(|t| !t.is_empty())
    }
}

// ---- the types ----

#[derive(Clone, Debug, PartialEq)]
enum Ty {
    Num(u8),
    Enum(u8, Vec<String>),
    Bool(usize),
    Str,
    Path,
    Time,
    /// An open file: VIcraft goes by its path.
    File,
    /// A VISA resource: a serial port.
    Visa,
    /// A task of NI-DAQmx, and a waveform: start, spacing and samples.
    Task,
    Wave,
    Arr(usize, Box<Ty>),
    Cluster(Vec<(String, Ty)>),
    Ref,
    /// LabVIEW's picture: here a plot, which an XY graph shows.
    Picture,
    /// An image of NI Vision, and a camera of IMAQdx: here a picture, and the camera's name.
    Image,
    Camera,
    /// A queue (true: a notifier), and a connection of TCP or UDP.
    Queue(Box<Ty>, bool),
    Net,
    Variant,
    Other,
}
struct Types {
    list: Vec<(Ty, String)>,
    top: Vec<usize>,
    shift: usize,
}
fn short(d: &[u8], p: &mut usize) -> Option<usize> {
    let v = u16_at(d, *p)?;
    *p += 2;
    if v & 0x8000 == 0 {
        return Some(v);
    }
    let low = u16_at(d, *p)?;
    *p += 2;
    Some((v & 0x7fff) << 16 | low)
}
impl Types {
    fn read(d: &[u8], map: &[u8]) -> Option<Types> {
        let count = u32_at(d, 0)?;
        let (mut p, mut raw) = (4, vec![]);
        for _ in 0..count {
            let n = u16_at(d, p)?;
            raw.push(d.get(p..p + n.max(4))?);
            p += n.max(4);
        }
        let mut top = vec![];
        for _ in 0..short(d, &mut p)? {
            top.push(short(d, &mut p)?);
        }
        let mut p = 0;
        let shift = if short(map, &mut p).unwrap_or(0) > 0 { short(map, &mut p).unwrap_or(0) } else { 0 };
        let list = raw.iter().map(|r| (Types::one(&raw, r, 0).unwrap_or(Ty::Other), Types::name(r))).collect();
        Some(Types { list, top, shift })
    }
    /// The name stands at the end, its length before it, one more byte to make the length even.
    fn name(r: &[u8]) -> String {
        if r[2] & 0x40 == 0 {
            return String::new();
        }
        let n = r.len();
        (4..n).rev().filter(|&q| r[q] > 0).find(|&q| r[q] as usize == n - q - 1 || r[q] as usize + 1 == n - q - 1 && r[n - 1] == 0).map_or(String::new(), |q| text(&r[q + 1..q + 1 + r[q] as usize]).trim_matches('\0').to_string())
    }
    fn one(raw: &[&[u8]], r: &[u8], deep: usize) -> Option<Ty> {
        if deep > 12 {
            return None;
        }
        let b = &r[4..];
        let at = |k: usize| raw.get(k).and_then(|r| Some((Types::name(r), Types::one(raw, r, deep + 1)?)));
        Some(match r[3] {
            t @ 1..=11 => Ty::Num(t),
            t @ 0x15..=0x17 => {
                let (mut p, mut items) = (2, vec![]);
                for _ in 0..u16_at(b, 0)? {
                    let n = *b.get(p)? as usize;
                    items.push(text(b.get(p + 1..p + 1 + n)?));
                    p += 1 + n;
                }
                Ty::Enum(t - 0x10, items)
            }
            0x20 => Ty::Bool(2),
            0x21 => Ty::Bool(1),
            // 0x37: names of channels and the like.
            0x30 | 0x3f | 0x37 => Ty::Str,
            0x32 => Ty::Path,
            0x33 => Ty::Picture,
            0x40 | 0x4f => {
                let (dims, mut p) = (u16_at(b, 0)?, 2);
                p += 4 * dims;
                Ty::Arr(dims, Box::new(at(short(b, &mut p)?)?.1))
            }
            0x50 => {
                let mut p = 0;
                Ty::Cluster((0..short(b, &mut p)?).map(|_| at(short(b, &mut p)?)).collect::<Option<_>>()?)
            }
            0x53 => Ty::Variant,
            0x54 if u16_at(b, 0) == Some(6) => Ty::Time,
            0x54 if u16_at(b, 0) == Some(3) => Ty::Wave,
            0x70 => match u16_at(b, 0) {
                Some(2) => Ty::File, Some(14) => Ty::Visa, Some(5 | 16) => Ty::Net,
                // One element, and what type it is of.
                Some(n @ (17 | 18)) if u16_at(b, 2) == Some(1) => short(b, &mut 4).and_then(at).map_or(Ty::Ref, |t| Ty::Queue(Box::new(t.1), n == 17)),
                Some(0x15) if b.get(3..).is_some_and(|q| q.starts_with(b"Task") || q.starts_with(b"DAQmx")) => Ty::Task,
                Some(0x15) if b.get(3..).is_some_and(|q| q.starts_with(b"IMAQdx")) => Ty::Camera,
                Some(29) if b.get(3..).is_some_and(|q| q.starts_with(b"IMAQImage")) => Ty::Image,
                _ => Ty::Ref,
            },
            0xf1 => {
                let mut p = 8;
                for _ in 0..u32_at(b, 4)? {
                    p += 1 + *b.get(p)? as usize;
                }
                Types::one(raw, b.get(p..).filter(|q| q.len() >= 4)?, deep + 1)?
            }
            _ => Ty::Other,
        })
    }
    fn of(&self, t: &Tree, o: usize) -> Option<&(Ty, String)> {
        let k = (whole(&t.all[t.field(o, TYPE)?].data) as usize + self.shift).checked_sub(2)?;
        self.list.get(*self.top.get(k)?)
    }
}

/// The type a wire of VIcraft carries for it.
fn wire_type(t: &Ty) -> Option<String> {
    Some(match t {
        Ty::Num(1..=3 | 5 | 6) | Ty::Enum(..) => "i32".into(),
        Ty::Num(12..=14) => "cdb".into(),
        Ty::Variant => "variant".into(),
        Ty::Num(_) | Ty::Time => "dbl".into(),
        Ty::Bool(_) => "bool".into(),
        // A serial port goes by its name until it is opened.
        Ty::Str | Ty::Path | Ty::File | Ty::Visa | Ty::Picture | Ty::Camera => "str".into(),
        Ty::Image => "img".into(),
        Ty::Task => "task".into(),
        Ty::Wave => "{t0:dbl,dt:dbl,Y:[dbl]}".into(),
        Ty::Arr(n, t) => format!("{}{}{}", "[".repeat(*n), wire_type(t)?, "]".repeat(*n)),
        Ty::Cluster(_) if is_error(t) => "err".into(),
        // A reference among the elements (a camera, an image, a control) stands as its name, so that the rest still works.
        Ty::Cluster(q) => format!("{{{}}}", q.iter().map(|q| wire_type(&q.1).unwrap_or_else(|| "str".into())).collect::<Vec<_>>().join(",")),
        Ty::Net => "serial".into(),
        Ty::Queue(t, note) => format!("{}[{}]", if *note { "notifier" } else { "queue" }, wire_type(t)?),
        Ty::Ref | Ty::Other => return None,
    })
}
/// The same with the names of a cluster's elements, for what lies on the front panel.
fn named(t: &Ty) -> Option<String> {
    Some(match t {
        Ty::Arr(n, t) => format!("{}{}{}", "[".repeat(*n), named(t)?, "]".repeat(*n)),
        Ty::Cluster(q) if !is_error(t) => format!("{{{}}}", q.iter().map(|q| { let inner = named(&q.1).unwrap_or_else(|| "str".into()); Some(if q.0.is_empty() { inner } else { format!("{}:{}", hide(&q.0), inner) }) }).collect::<Option<Vec<_>>>()?.join(",")),
        t => wire_type(t)?,
    })
}
/// What VIcraft's cluster and array controls can hold.
fn shown(t: &Ty) -> bool {
    match t {
        Ty::Num(_) | Ty::Enum(..) | Ty::Bool(_) | Ty::Str | Ty::Path | Ty::Visa => true,
        Ty::Arr(1 | 2, t) => shown(t) && !matches!(**t, Ty::Arr(..)),
        Ty::Cluster(q) => !is_error(t) && !q.is_empty() && q.iter().all(|q| shown(&q.1)),
        _ => false,
    }
}
fn nothing(t: &Ty) -> Value {
    match t {
        Ty::Bool(_) => json!(false),
        Ty::Str | Ty::Path | Ty::Visa | Ty::File | Ty::Picture | Ty::Camera | Ty::Ref | Ty::Queue(..) | Ty::Net | Ty::Variant | Ty::Other => json!(""),
        Ty::Image => Value::Null,
        Ty::Arr(..) => json!([]),
        Ty::Cluster(q) => json!(q.iter().map(|q| nothing(&q.1)).collect::<Vec<_>>()),
        _ => json!(0),
    }
}
fn is_error(t: &Ty) -> bool {
    matches!(t, Ty::Cluster(q) if matches!(&q[..], [(a, Ty::Bool(_)), (_, Ty::Num(3)), (_, Ty::Str)] if a == "status" || a.is_empty()))
}

fn number(kind: u8, b: &[u8]) -> Option<(f64, usize)> {
    let n = match kind { 1 | 5 => 1, 2 | 6 => 2, 3 | 7 | 9 => 4, _ => 8 };
    let zero = [0u8; 8];
    let b = if b.is_empty() { &zero[..n] } else { b.get(..n)? };
    let raw = whole(b);
    let v = match kind {
        1 => raw as i8 as f64,
        2 => raw as i16 as f64,
        3 => raw as i32 as f64,
        4 => raw as f64,
        5..=7 => raw as f64,
        8 => raw as u64 as f64,
        9 => f32::from_bits(raw as u32) as f64,
        10 => f64::from_bits(raw as u64),
        _ => return None,
    };
    Some((v, n))
}
/// JSON has no infinity; the engine reads these words.
fn plain(v: f64) -> Value {
    if v.is_nan() { json!("NaN") } else if v.is_infinite() { json!(if v > 0.0 { "Inf" } else { "-Inf" }) } else if v.fract() == 0.0 && v.abs() < 1e15 { json!(v as i64) } else { json!(v) }
}
/// A constant's value and how many bytes it took.
fn constant(t: &Ty, b: &[u8]) -> Option<(Value, usize)> {
    Some(match t {
        // The real part, then the imaginary one.
        Ty::Num(k @ (12 | 13)) => {
            let (a, n) = number(k - 3, b)?;
            let (i, _) = number(k - 3, b.get(n..).unwrap_or(&[]))?;
            (json!(crate::complex::text(a, i)), 2 * n)
        }
        Ty::Num(k) | Ty::Enum(k, _) => {
            let (v, n) = number(*k, b)?;
            (plain(v), n)
        }
        Ty::Bool(n) => (json!(b.iter().take(*n).any(|&q| q != 0)), *n),
        Ty::Str => {
            let n = u32_at(b, 0).unwrap_or(0);
            (json!(text(b.get(4..4 + n).unwrap_or(&[]))), 4 + n)
        }
        // One without a name is only four or six zeros.
        Ty::Visa => {
            let n = u32_at(b, 0).unwrap_or(0);
            (json!(b.get(4..4 + n).map_or(String::new(), text)), (4 + n).min(b.len()))
        }
        Ty::Path => {
            if b.len() < 12 {
                return Some((json!(""), b.len()));
            }
            let (n, mut p, mut parts) = (u32_at(b, 4)?, 12, vec![]);
            let absolute = u16_at(b, 8)? == 0;
            for _ in 0..u16_at(b, 10)? {
                let n = *b.get(p)? as usize;
                parts.push(text(b.get(p + 1..p + 1 + n)?));
                p += 1 + n;
            }
            let path = parts.join("/");
            (json!(if absolute && !path.is_empty() && !path[1..].starts_with([':', '/']) { format!("/{path}") } else { path }), 8 + n)
        }
        Ty::Arr(1, t) => {
            let n = u32_at(b, 0).unwrap_or(0);
            let (mut p, mut all) = (4, vec![]);
            for _ in 0..n.min(b.len()) {
                let (v, n) = constant(t, b.get(p..).filter(|q| !q.is_empty())?)?;
                all.push(v);
                p += n;
            }
            (json!(all), p)
        }
        // Rows of rows: the two sizes, then all elements.
        Ty::Arr(2, t) => {
            let (rows, wide) = (u32_at(b, 0).unwrap_or(0), u32_at(b, 4).unwrap_or(0));
            if rows.saturating_mul(wide) > b.len() { return None }
            let (mut p, mut all) = (8, vec![]);
            for _ in 0..rows {
                let mut row = vec![];
                for _ in 0..wide {
                    let (v, n) = constant(t, b.get(p..)?)?;
                    row.push(v);
                    p += n;
                }
                all.push(json!(row));
            }
            (json!(all), p)
        }
        Ty::Cluster(q) if !b.is_empty() => {
            let (mut p, mut all) = (0, vec![]);
            for (_, t) in q {
                let (v, n) = constant(t, b.get(p..)?)?;
                all.push(v);
                p += n;
            }
            (json!(all), p)
        }
        _ => return None,
    })
}

// ---- the blocks both have ----

/// LabVIEW's functions by their number: what they are in VIcraft, and which
/// terminal is which. Only those whose meaning is certain are here.
pub(crate) fn primitive(id: i64) -> Option<(&'static str, &'static [(i64, &'static str)])> {
    const TWO: [(i64, &str); 2] = [(2, "x"), (1, "y")];
    macro_rules! two { ($kind:literal, $out:literal) => { ($kind, &[TWO[0], TWO[1], (0, $out)] as &[_]) } }
    Some(match id {
        1044 => ("cpx_split", &[(0, "z"), (1, "x"), (2, "y")]),
        1045 => ("cpx_to_polar", &[(0, "z"), (1, "r"), (2, "theta")]),
        1046 => ("cpx_join", &[(2, "x"), (1, "y"), (0, "x + iy")]),
        1047 => ("cpx_from_polar", &[(2, "r"), (1, "theta"), (0, "r·e^iθ")]),
        1048 => ("cpx_conj", &[(1, "z"), (0, "x − iy")]),
        1151 | 1152 | 1154 => ("to_cpx", &[(1, "x"), (0, "cdb")]),
        23060 => ("cpx_re_polar", &[(3, "x"), (2, "y"), (1, "r"), (0, "theta")]),
        23061 => ("cpx_polar_re", &[(3, "r"), (2, "theta"), (1, "x"), (0, "y")]),
        2452 => ("set_put", &[(11, "set"), (10, "element"), (3, "set"), (2, "already included?")]),
        2453 => ("set_drop", &[(11, "set"), (10, "element"), (3, "set")]),
        2454 => ("set_has", &[(11, "set"), (10, "element"), (3, "found?")]),
        2455 => ("set_ends", &[(11, "set"), (1, "minimum"), (3, "maximum")]),
        2456 => ("map_put", &[(11, "map"), (10, "key"), (9, "value"), (3, "map"), (2, "replaced?")]),
        2457 => ("map_drop", &[(11, "map"), (10, "key"), (3, "map"), (1, "value")]),
        2458 => ("map_get", &[(11, "map"), (10, "key"), (9, "default value"), (1, "value")]),
        2459 => ("map_ends", &[(11, "map"), (1, "minimum"), (3, "maximum")]),
        8003 => ("variant_data", &[(8, "variant"), (9, "type"), (11, "data"), (0, "=error in"), (3, ">=error in")]),
        8201 => ("variant_make", &[(1, "value"), (0, "variant")]),
        8204 => ("variant_note", &[(7, "variant"), (6, "name"), (5, "value"), (4, "=error in"), (3, "variant"), (2, "replaced?"), (0, ">=error in")]),
        8205 => ("variant_note_get", &[(7, "variant"), (6, "name"), (5, "default value"), (4, "=error in"), (1, "value"), (2, "found?"), (0, ">=error in")]),
        8206 => ("variant_note_drop", &[(7, "variant"), (6, "name"), (4, "=error in"), (3, "variant"), (2, "found?"), (0, ">=error in")]),
        1050 => two!("add", "x+y"),
        1051 => two!("sub", "x−y"),
        1052 => two!("mul", "x×y"),
        1053 => two!("div", "x÷y"),
        1056 => ("quotient", &[(3, "x"), (2, "y"), (1, "remainder"), (0, "quotient")]),
        1049 => ("sign", &[(1, "x"), (0, "sign")]),
        1054 => ("abs", &[(1, "x"), (0, "|x|")]),
        1055 => ("round", &[(1, "x"), (0, "nearest")]),
        1059 => ("recip", &[(1, "x"), (0, "1/x")]),
        1060 => ("sqrt", &[(1, "x"), (0, "√x")]),
        1063 => two!("xor", "result"),
        1069 => ("neg", &[(1, "x"), (0, "−x")]),
        1071 => two!("nand", "result"),
        1072 => two!("nor", "result"),
        1074 => ("scale2", &[(1, "x"), (2, "n"), (0, "x2ⁿ")]),
        1075 => ("floor", &[(1, "x"), (0, "floor")]),
        1076 => ("ceil", &[(1, "x"), (0, "ceiling")]),
        // Paths are texts here.
        1077 | 1078 => ("", &[(1, "x"), (0, ">x")]),
        1424 => ("", &[(1, "x"), (0, ">x")]),
        1112 => ("eq", &[(1, "x"), (0, "result")]),
        1113 => ("eq0", &[(1, "x"), (0, "result")]),
        1114 => ("ge", &[(1, "x"), (0, "result")]),
        1115 => ("le", &[(1, "x"), (0, "result")]),
        1116 => ("ne", &[(1, "x"), (0, "result")]),
        1117 => ("gt0", &[(1, "x"), (0, "result")]),
        1118 => ("lt0", &[(1, "x"), (0, "result")]),
        1120 => ("array_sort", &[(1, "array"), (0, "sorted")]),
        1143 | 1140 | 1145 => ("to_i32", &[(1, "x"), (0, "i32")]),
        1146 | 1149 => ("to_dbl", &[(1, "x"), (0, "dbl")]),
        1188 => ("str_upper", &[(1, "string"), (0, "result")]),
        1189 => ("str_lower", &[(1, "string"), (0, "result")]),
        1200 => ("sin", &[(1, "x"), (0, "sin x")]),
        1201 => ("cos", &[(1, "x"), (0, "cos x")]),
        1202 => ("tan", &[(1, "x"), (0, "tan x")]),
        1203 => ("sec", &[(1, "x"), (0, "sec x")]),
        1204 => ("csc", &[(1, "x"), (0, "csc x")]),
        1205 => ("cot", &[(1, "x"), (0, "cot x")]),
        1206 => ("asin", &[(1, "x"), (0, "asin x")]),
        1207 => ("acos", &[(1, "x"), (0, "acos x")]),
        1208 => ("atan", &[(1, "x"), (0, "atan x")]),
        1209 => ("ln", &[(1, "x"), (0, "ln x")]),
        1210 => ("log10", &[(1, "x"), (0, "log x")]),
        1211 => ("exp", &[(1, "x"), (0, "eˣ x")]),
        1212 => ("exp10", &[(1, "x"), (0, "10ˣ")]),
        1213 => ("pow", &[(1, "x"), (2, "y"), (0, "x^y")]),
        1214 => ("sinh", &[(1, "x"), (0, "sinh x")]),
        1215 => ("cosh", &[(1, "x"), (0, "cosh x")]),
        1216 => ("tanh", &[(1, "x"), (0, "tanh x")]),
        1217 => ("asinh", &[(1, "x"), (0, "asinh x")]),
        1218 => ("acosh", &[(1, "x"), (0, "acosh x")]),
        1219 => ("atanh", &[(1, "x"), (0, "atanh x")]),
        1221 => ("ln1p", &[(1, "x"), (0, "ln(1+x)")]),
        1222 => ("expm1", &[(1, "x"), (0, "eˣ−1")]),
        1223 => ("exp2", &[(1, "x"), (0, "2ˣ")]),
        1224 => ("logb", &[(2, "x"), (1, "base"), (0, "log x")]),
        1225 => ("log2", &[(1, "x"), (0, "log₂ x")]),
        1227 => ("sinc", &[(1, "x"), (0, "sinc x")]),
        1228 => ("atan2", &[(2, "y"), (1, "x"), (0, "atan2")]),
        1300 => ("tick", &[(0, "ms")]),
        1181 => ("num_to_hex", &[(2, "number"), (1, "width"), (0, "string")]),
        1182 => ("num_to_oct", &[(2, "number"), (1, "width"), (0, "string")]),
        1185 => ("hex_to_num", &[(4, "string"), (3, "offset"), (2, "default"), (1, "offset past number"), (0, "number")]),
        1186 => ("oct_to_num", &[(4, "string"), (3, "offset"), (2, "default"), (1, "offset past number"), (0, "number")]),
        1073 => two!("xnor", "result"),
        1080 => ("implies", &[(2, "x"), (1, "y"), (0, "x implies y?")]),
        1081 => ("shift_bits", &[(1, "x"), (2, "y"), (0, "x ≪ y")]),
        1082 => ("rotate_bits", &[(1, "x"), (2, "y"), (0, "rotated")]),
        1083 => ("first_call", &[(0, "first call?")]),
        1119 => ("is_digit", &[(1, "char"), (0, "digit?")]),
        1123 => ("is_hex", &[(1, "char"), (0, "hex?")]),
        1124 => ("is_printable", &[(1, "char"), (0, "printable?")]),
        1125 => ("is_space", &[(1, "char"), (0, "space?")]),
        1128 => ("is_nan", &[(1, "x"), (0, "NaN?")]),
        1150 => ("mantissa", &[(0, "number"), (1, "mantissa"), (2, "exponent")]),
        1170 => ("split_number", &[(0, "x"), (1, "hi"), (2, "lo")]),
        1171 => ("join_numbers", &[(2, "hi"), (1, "lo"), (0, "x")]),
        1511 => ("str_pick", &[(4, "string"), (3, "true string"), (2, "false string"), (1, "selector"), (0, "output string")]),
        1536 => ("str_rotate", &[(1, "string"), (0, "first char last")]),
        1537 => ("str_reverse", &[(1, "string"), (0, "reversed")]),
        3913 => ("str_overwrite", &[(5, "string"), (4, "substring"), (3, "offset"), (2, "length"), (1, "result string"), (0, "replaced substring")]),
        1906 => ("array_rotate", &[(1, "array"), (2, "n"), (0, "rotated")]),
        1908 => ("array_split", &[(3, "array"), (2, "index"), (1, "first subarray"), (0, "second subarray")]),
        23063 => ("array_empty", &[(1, "array"), (0, "empty?")]),
        23064 => ("near", &[(3, "x"), (1, "y"), (2, "tolerance"), (0, "x ≈ y?")]),
        23065 => ("sort_clusters", &[(1, "array"), (0, "sorted")]),
        23050 => ("acsc", &[(1, "x"), (0, "acsc x")]),
        23051 => ("asec", &[(1, "x"), (0, "asec x")]),
        23052 => ("acot", &[(1, "x"), (0, "acot x")]),
        23053 => ("csch", &[(1, "x"), (0, "csch x")]),
        23054 => ("sech", &[(1, "x"), (0, "sech x")]),
        23055 => ("coth", &[(1, "x"), (0, "coth x")]),
        24201 => ("json_write", &[(0, "value"), (8, "JSON"), (3, "=error in"), (11, ">=error in")]),
        24202 => ("json_read", &[(0, "JSON"), (1, "type and defaults"), (8, "value"), (3, "=error in"), (11, ">=error in")]),
        // An address on the network is a text here.
        1710 => ("", &[(2, "x"), (0, ">x")]),
        1711 => ("", &[(1, "x"), (0, ">x")]),
        1713 | 1726 => ("serial_close", &[(11, "port"), (8, "error in"), (0, "error out")]),
        1714 => ("serial_write", &[(11, "port"), (10, "text"), (8, "error in"), (3, "port"), (2, "written"), (0, "error out")]),
        1715 => ("tcp_open", &[(11, "address"), (10, "remote port"), (9, "timeout ms"), (8, "error in"), (3, "port"), (0, "error out")]),
        1716 => ("serial_read", &[(11, "port"), (10, "byte count"), (9, "timeout ms"), (8, "error in"), (3, "port"), (2, "text"), (0, "error out")]),
        1723 => ("udp_open", &[(11, "local port"), (8, "error in"), (3, "port"), (0, "error out")]),
        1724 => ("udp_read", &[(11, "port"), (9, "timeout ms"), (8, "error in"), (3, "port"), (2, "text"), (6, "address"), (4, "from port"), (0, "error out")]),
        1725 => ("udp_write", &[(11, "port"), (7, "address"), (5, "remote port"), (10, "text"), (8, "error in"), (3, "port"), (0, "error out")]),
        1927 => ("visa_clear", &[(11, "port"), (8, "error in"), (3, "port"), (0, "error out")]),
        1928 => ("visa_status", &[(11, "port"), (8, "error in"), (3, "port"), (2, "status"), (0, "error out")]),
        1929 => ("visa_trigger", &[(11, "port"), (8, "error in"), (3, "port"), (0, "error out")]),
        9101 => ("notify_obtain", &[(0, "name"), (1, "element data type"), (3, "error in"), (8, "notifier"), (10, "created new?"), (11, "error out")]),
        9102 => ("notify_release", &[(0, "notifier"), (2, "force destroy?"), (3, "error in"), (8, "notifier name"), (9, "last notification"), (11, "error out")]),
        9104 => ("notify_send", &[(0, "notifier"), (1, "notification"), (3, "error in"), (8, "notifier"), (11, "error out")]),
        9105 => ("notify_wait", &[(0, "notifier"), (1, "ignore previous"), (2, "timeout ms"), (3, "error in"), (8, "notifier"), (9, "notification"), (10, "timed out?"), (11, "error out")]),
        9107 => ("notify_cancel", &[(0, "notifier"), (3, "error in"), (8, "notifier"), (9, "cancelled notification"), (11, "error out")]),
        9108 => ("queue_obtain", &[(4, "max queue size"), (0, "name"), (1, "element data type"), (3, "error in"), (8, "queue"), (10, "created new?"), (11, "error out")]),
        9109 => ("queue_release", &[(0, "queue"), (2, "force destroy?"), (3, "error in"), (8, "queue name"), (9, "remaining elements"), (11, "error out")]),
        9110 => ("queue_status", &[(0, "queue"), (3, "error in"), (4, "max queue size"), (6, "name"), (7, "elements in queue"), (8, "queue"), (9, "pending remove"), (10, "pending insert"), (11, "error out")]),
        9111 => ("queue_put", &[(0, "queue"), (1, "element"), (2, "timeout ms"), (3, "error in"), (8, "queue"), (10, "timed out?"), (11, "error out")]),
        9112 => ("queue_peek", &[(0, "queue"), (2, "timeout ms"), (3, "error in"), (8, "queue"), (9, "element"), (10, "timed out?"), (11, "error out")]),
        9113 => ("queue_get", &[(0, "queue"), (2, "timeout ms"), (3, "error in"), (8, "queue"), (9, "element"), (10, "timed out?"), (11, "error out")]),
        9114 => ("queue_flush", &[(0, "queue"), (3, "error in"), (8, "queue"), (9, "remaining elements"), (11, "error out")]),
        9129 => ("queue_put_front", &[(0, "queue"), (1, "element"), (2, "timeout ms"), (3, "error in"), (8, "queue"), (10, "timed out?"), (11, "error out")]),
        9130 => ("queue_put_lossy", &[(0, "queue"), (1, "element"), (3, "error in"), (8, "queue"), (9, "overflow element"), (10, "overflow?"), (11, "error out")]),
        1340 => ("dlg_message", &[(2, "message"), (1, "button")]),
        1341 => ("dlg_choice", &[(3, "message"), (2, "true button"), (1, "false button"), (0, "true?")]),
        1350 | 1352 => ("stop_all", &[(0, "stop?")]),
        1168 => ("array_to_cluster", &[(1, "array"), (0, "cluster")]),
        1814 => ("num_to_bits", &[(1, "number"), (0, "Boolean array")]),
        1815 => ("bits_to_num", &[(1, "Boolean array"), (0, "number")]),
        8058 => ("dlg_file", &[(7, "title"), (9, "name"), (8, "error in"), (3, "path"), (1, "cancelled?"), (0, "error out")]),
        1420 => ("path_strip", &[(0, "path"), (1, "folder"), (2, "name")]),
        1427 | 1435 => ("path_known", &[(0, "path")]),
        1505 => ("str_format", &[(4, "input 0"), (0, "string")]),
        1510 => ("str_pick_line", &[(3, "string"), (2, "multi-line string"), (1, "line index"), (0, "output string")]),
        1506 => ("num_to_str", &[(4, "number"), (2, "precision"), (0, "string")]),
        1512 => ("str_format", &[(1, "input 0"), (2, "format string"), (0, "string")]),
        1535 => ("str_match", &[(0, "string"), (1, "pattern"), (2, "offset"), (3, "before"), (4, "match"), (5, "after"), (6, "offset past match")]),
        1538 => ("str_match", &[(5, "string"), (4, "pattern"), (3, "offset"), (2, "before"), (1, "after")]),
        1539 => ("sheet_read", &[(3, "text"), (0, "rows")]),
        1540 => ("sheet_write", &[(2, "rows"), (0, "text")]),
        1608 => ("str_to_bytes", &[(1, "string"), (0, "bytes")]),
        1609 => ("bytes_to_str", &[(1, "bytes"), (0, "string")]),
        1900 => ("array_reverse", &[(1, "array"), (0, "reversed")]),
        1901 => ("array_find", &[(3, "array"), (2, "element"), (1, "start index"), (0, "index (−1: none)")]),
        1904 => ("array_product", &[(1, "X"), (0, "product")]),
        1905 => ("interpolate_index", &[(2, "array"), (1, "index"), (0, "value")]),
        1909 => ("threshold", &[(3, "array"), (2, "y"), (0, "index")]),
        1910 => ("any", &[(1, "array"), (0, "any")]),
        1911 => ("all", &[(1, "array"), (0, "all")]),
        3914 => ("str_replace", &[(0, "string"), (5, "search"), (7, "replace"), (4, "result"), (11, "=error in"), (15, ">=error in")]),
        8050 => ("file_write", &[(11, "path"), (8, "error in"), (3, ">path"), (0, "error out")]),
        8052 => ("", &[(7, "path"), (4, "error in"), (3, ">path"), (0, ">error in")]),
        8053 => ("file_copy", &[(11, "from"), (10, "to"), (9, "replace"), (8, "error in"), (3, "new path"), (0, "error out")]),
        8055 => ("file_folder_new", &[(11, "path"), (8, "error in"), (3, ">path"), (0, "error out")]),
        8056 => ("file_delete", &[(11, "path"), (8, "error in"), (3, ">path"), (0, "error out")]),
        8059 => ("", &[(7, "path"), (4, "error in"), (3, ">path"), (0, ">error in")]),
        8068 => ("file_move", &[(11, "from"), (10, "to"), (9, "replace"), (8, "error in"), (3, "new path"), (0, "error out")]),
        8070 => ("file_read", &[(11, "path"), (8, "error in"), (2, "text"), (3, ">path"), (0, "error out")]),
        8080 => ("file_write", &[(11, "path"), (10, "text"), (8, "error in"), (3, ">path"), (0, "error out")]),
        8083 => ("file_list", &[(11, "folder"), (6, "pattern"), (8, "error in"), (2, "files"), (1, "folders"), (3, ">folder"), (0, "error out")]),
        23059 => ("square", &[(1, "x"), (0, "x²")]),
        23062 => ("root", &[(1, "x"), (2, "n"), (0, "root")]),
        1057 => ("inc", &[(1, "x"), (0, "x+1")]),
        1058 => ("dec", &[(1, "x"), (0, "x−1")]),
        1061 => two!("and", "result"),
        1062 => two!("or", "result"),
        1064 => ("not", &[(1, "x"), (0, "not x")]),
        1070 => ("random", &[(0, "number")]),
        1102 => two!("eq", "result"),
        1103 => two!("ge", "result"),
        1104 => two!("le", "result"),
        1105 => two!("ne", "result"),
        1108 => ("maxmin", &[(3, "x"), (2, "y"), (1, "max"), (0, "min")]),
        1110 => two!("gt", "result"),
        1111 => two!("lt", "result"),
        1127 => ("in_range", &[(4, "upper"), (3, "x"), (2, "lower"), (1, "coerced"), (0, "in range?")]),
        1141 | 1142 | 1144 => ("to_i32", &[(1, "x"), (0, "i32")]),
        1147 => ("to_dbl", &[(1, "x"), (0, "dbl")]),
        1167 => ("bool_to_num", &[(1, "x"), (0, "0, 1")]),
        1180 => ("num_to_str", &[(2, "number"), (0, "string")]),
        1183 => ("num_to_str", &[(4, "number"), (2, "precision"), (0, "string")]),
        1184 => ("str_to_num", &[(4, "string"), (2, "default"), (0, "number")]),
        1187 => ("str_to_num", &[(5, "string"), (3, "default"), (0, "number")]),
        1302 => ("wait", &[(1, "milliseconds")]),
        1327 => ("metronome", &[(1, "millisecond multiple")]),
        1303 => ("date_time", &[(0, "current time")]),
        1419 => ("path_build", &[(2, "folder"), (1, "name"), (0, "path")]),
        1502 => ("str_len", &[(1, "string"), (0, "length")]),
        1503 => ("str_subset", &[(3, "string"), (2, "offset"), (1, "length"), (0, "substring")]),
        1516 => ("select", &[(3, "t"), (2, "s"), (1, "f"), (0, "s? t:f")]),
        1809 => ("array_size", &[(1, "array"), (0, "size")]),
        1902 => ("table_transpose", &[(1, "table"), (0, "transposed")]),
        1903 => ("array_sum", &[(1, "array"), (0, "sum")]),
        1907 => ("array_maxmin", &[(0, "array"), (1, "max"), (2, "max index"), (3, "min"), (4, "min index")]),
        2308 => ("", &[(11, "name"), (8, "error in"), (3, ">name"), (0, ">error in")]),
        1922 => ("serial_close", &[(11, "port"), (8, "error in"), (0, "error out")]),
        1925 => ("serial_read", &[(11, "port"), (10, "byte count"), (8, "error in"), (3, "port"), (2, "text"), (1, "read"), (0, "error out")]),
        1926 => ("serial_write", &[(11, "port"), (10, "text"), (8, "error in"), (3, "port"), (2, "written"), (0, "error out")]),
        2302 => ("serial_flush", &[(11, "port"), (8, "error in"), (3, "port"), (0, "error out")]),
        8100 => ("date_text", &[(3, "time format string"), (2, "time stamp"), (0, "date/time string")]),
        _ => return None,
    })
}
/// VIs that come with LabVIEW, by name: terminals by the start of theirs.
/// Its terminals go by their place on the connector pane: old files have no names.
/// ">x" hands on what goes into x; "" is left out.
fn library(name: &str) -> Option<(&'static str, &'static [(i64, &'static str)])> {
    Some(match name {
        "Mean.vi" => ("mean", &[(0, "X"), (1, "mean")]),
        "Trim Whitespace.vi" => ("str_trim", &[(0, "string"), (2, "trimmed")]),
        "VISA Configure Serial Port" | "VISA Configure Serial Port (Instr).vi" => ("serial_open", &[(11, "error in"), (15, "error out")]),
        "Open Config Data.vi" => ("", &[(11, "path"), (10, ""), (8, "error in"), (3, ">path"), (0, ">error in")]),
        "Close Config Data.vi" => ("", &[(11, "path"), (10, ""), (8, "error in"), (0, ">error in")]),
        "Read Key.vi" | "Read Key (String).vi" | "Read Key (I32).vi" | "Read Key (Double).vi" | "Read Key (U32).vi" => ("file_config_read", &[(11, "path"), (7, "section"), (10, "key"), (9, "default"), (8, "error in"), (0, "error out"), (1, "value"), (3, ">path")]),
        "Write Key.vi" | "Write Key (String).vi" | "Write Key (I32).vi" | "Write Key (Double).vi" | "Write Key (U32).vi" => ("file_config_write", &[(11, "path"), (7, "section"), (10, "key"), (9, "value"), (8, "error in"), (0, "error out"), (3, ">path")]),
        "Write Delimited Spreadsheet.vi" => ("file_write_sheet", &[(0, "path"), (4, ">path"), (5, "rows"), (9, "append"), (11, "error in"), (15, "error out")]),
        "Read Delimited Spreadsheet.vi" => ("file_read_sheet", &[(0, "path"), (4, ">path"), (6, "rows"), (11, "error in"), (15, "error out")]),
        "File Dialog" => ("dlg_file", &[(0, ""), (1, "title"), (7, "name"), (12, "endings"), (14, ""), (4, "path"), (10, "cancelled?"), (11, "error in"), (15, "error out")]),
        "Std Deviation and Variance.vi" => ("std", &[(0, "X"), (3, "σ")]),
        "Check if File or Folder Exists.vi" => ("file_info", &[(11, "path"), (8, "error in"), (3, ">path"), (2, "exists?"), (0, "error out")]),
        "Clear Errors.vi" => ("err_clear", &[(4, "error in"), (3, "error?"), (0, "no error")]),
        "High Resolution Relative Seconds.vi" => ("time", &[(0, "seconds")]),
        "Elapsed Time" => ("elapsed", &[(0, "time target"), (2, "reset"), (16, "elapsed time"), (17, "time has elapsed")]),
        _ => return None,
    })
}
/// Others, whose terminals go by the start of their names; "" is left out.
fn by_words(name: &str) -> Option<(&'static str, &'static [(&'static str, &'static str)])> {
    Some(match name {
        "Median.vi" => ("median", &[("x", "X"), ("median", "median"), ("error", "")]),
        "RMS.vi" => ("sig_rms", &[("x", "X"), ("rms value", "rms"), ("error", "")]),
        "Dot Product.vi" => ("dot", &[("x vector", "a"), ("y vector", "b"), ("x * y", "a·b"), ("error", "")]),
        "Linear Fit.vi" => ("sig_fit", &[("y", "Y"), ("x", "X"), ("best linear fit", "fit"), ("slope", "slope"), ("intercept", "intercept"), ("error", "")]),
        "TCP Listen.vi" => ("tcp_listen", &[("port", "local port"), ("timeout ms", "timeout ms"), ("error in", "error in"), ("connection id", "port"), ("remote address", "from"), ("error out", "error out")]),
        "PID.vi" | "PID (DBL).vi" => ("pid", &[("setpoint", "setpoint"), ("process variable", "process variable"), ("pid gains", "gains"), ("output range", "range"), ("dt (s)", "dt (s)"), ("reinitialize", "reinitialize?"), ("output", "output"), ("dt out", "dt out (s)")]),
        _ => return None,
    })
}
/// LabVIEW's name of an event by its number, and VIcraft's. The numbers are
/// those of the public LabVIEW Wiki, as lvkit lists them, and of real VIs.
fn event_name(code: i64, low: i64) -> (String, Option<&'static str>) {
    let (title, ours) = match low & 0xff {
        _ if code == 1000 => ("User Event", None),
        0x03 | 0x19 => ("Panel Close", None),
        0x05 | 0x1b => ("Menu Selection", None),
        0x07 if low == 7 => ("Mouse Down", Some("mouse_down")),
        0x08 => ("Mouse Up", Some("mouse_up")),
        0x09 => ("Mouse Move", Some("mouse_move")),
        0x0a if low == 10 => ("Key Down", Some("key_down")),
        0x0b if low == 11 => ("Key Repeat", Some("key_repeat")),
        0x0c => ("Key Up", Some("key_up")),
        0x0d | 0x16 => ("Double Click", Some("double_click")),
        0x0e => ("Mouse Leave", Some("mouse_leave")),
        0x0f => ("Mouse Enter", Some("mouse_enter")),
        0x12 => ("Mouse Down", Some("mouse_down")),
        0x13 | 0x3c => ("Panel Resize", Some("resize")),
        0x1a => ("Application Instance Close", None),
        0x1e => ("Item Open", None),
        0x1f => ("Item Close", None),
        0x21 => ("VI Activation", Some("activate")),
        0x27 | 0x29 => ("Cursor", None),
        0x33 | 0x34 | 0x36 => ("Shortcut Menu", None),
        0x37 | 0x38 => ("Edit Cell", None),
        k => return (format!("LabVIEW event {k}"), None),
    };
    (title.into(), ours)
}

/// What a function without a counterpart is called.
fn known_as(id: i64) -> Option<&'static str> {
    include_str!("vi_names.txt").lines().find_map(|l| l.split_once(' ').filter(|q| q.0.parse() == Ok(id)).map(|q| q.1))
}

// ---- from one to the other ----

/// Gives the bytes of a sub-VI by its name, with where it lies.
pub type Find<'a> = &'a mut dyn FnMut(&str, &Path) -> Option<(Vec<u8>, PathBuf)>;

struct Shared<'a> {
    find: Find<'a>,
    subs: Map<String, Value>,
    /// Sub-VIs already taken in: file, key, terminals by name.
    taken: HashMap<PathBuf, (String, Vec<Terminal>)>,
    notes: Vec<String>,
    /// What VIcraft has not got: needed, and not needed.
    missing: Vec<String>,
    idle: Vec<String>,
}
impl Shared<'_> {
    fn note(&mut self, s: String) {
        if !self.notes.contains(&s) {
            self.notes.push(s);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Place<'p> {
    parent: Option<&'p str>,
    frame: usize,
    x: f64,
    y: f64,
}

struct Import<'a, 's> {
    t: &'a Tree,
    panel: Option<&'a Tree>,
    types: Option<&'a Types>,
    name: &'a str,
    shared: &'a mut Shared<'s>,
    from: &'a Path,
    nodes: Vec<Value>,
    wires: Vec<Value>,
    /// Where each LabVIEW terminal went: node and port, for an input several.
    ends: HashMap<usize, Vec<(String, String)>>,
    wired: HashSet<usize>,
    /// Objects of the front panel that are on the diagram.
    shown: HashSet<usize>,
    /// The control or indicator on the diagram for each such object, by its number.
    on_panel: HashMap<i64, String>,
    /// What LabVIEW 8 calls each sub-VI, by the number of its block.
    called: HashMap<i32, String>,
    /// Terminals at the end of a wire whose sides LabVIEW 8 did not mark: the first gives.
    fed: HashSet<usize>,
    lost: usize,
    /// Blocks that only hand on what they get, such as Close File.
    pass: HashSet<String>,
    /// Terminals left out on purpose, such as a choice of serial port.
    mute: HashSet<usize>,
    /// References to controls, which stay only if something uses them.
    refs: Vec<String>,
    overlays: bool,
    outside: Vec<Terminal>,
}
/// A terminal of a VI: name, node, whether it is a control, and its place on the connector pane.
type Terminal = (String, String, bool, Option<i64>);

const INPUT: i64 = 0x8000;

impl Import<'_, '_> {
    fn put(&mut self, at: Place, id: &str, kind: &str, x: f64, y: f64, label: &str, props: Value) -> usize {
        self.nodes.push(json!({ "id": id, "kind": kind, "x": (at.x + x * SCALE).round(), "y": (at.y + y * SCALE).round(), "parent": at.parent, "frame": at.frame, "label": label, "props": props, "inputs": {} }));
        self.nodes.len() - 1
    }
    fn end(&mut self, term: usize, node: &str, port: impl Into<String>) {
        self.ends.entry(term).or_default().push((node.into(), port.into()));
    }
    fn type_of(&self, o: usize) -> Option<&(Ty, String)> {
        self.types?.of(self.t, o)
    }
    fn dco(&self, term: usize) -> Option<usize> {
        self.t.object(term, DCO)
    }
    fn is_input(&self, term: usize) -> bool {
        self.t.flags(term) & INPUT != 0 || self.fed.contains(&term)
    }
    fn say(&mut self, s: String) {
        let s = format!("{}: {s}", self.name);
        self.shared.note(s);
    }

    /// A block VIcraft has no counterpart for: a sub-VI with the same terminals
    /// and nothing in it, which stops the program from running.
    fn missing(&mut self, at: Place, id: &str, title: &str, [x, y]: [f64; 2], terms: &[usize]) {
        let (mut inner, mut y_in, mut y_out) = (vec![], 40, 40);
        let mut sign = title.to_string();
        let used: Vec<usize> = terms.iter().copied().filter(|q| self.wired.contains(q)).collect();
        let mut names = HashSet::new();
        for q in used {
            let input = self.is_input(q);
            let ty = self.dco(q).and_then(|d| self.type_of(d)).cloned();
            let wire = ty.as_ref().and_then(|t| wire_type(&t.0));
            let mut name = ty.map(|t| t.1).filter(|n| !n.is_empty()).unwrap_or_else(|| if wire.as_deref() == Some("err") { if input { "error in" } else { "error out" }.into() } else if input { "input".into() } else { "output".into() });
            let first = name.clone();
            for k in 2.. {
                if names.insert(name.clone()) {
                    break;
                }
                name = format!("{first} {k}");
            }
            let port = format!("{}{}", if input { "in" } else { "out" }, inner.len());
            sign += &format!("|{port}:{name}:{}", wire.as_deref().unwrap_or(""));
            let y = if input { &mut y_in } else { &mut y_out };
            inner.push(json!({ "id": port, "kind": if input { "wire_in" } else { "wire_out" }, "x": if input { 40 } else { 340 }, "y": *y, "label": name, "props": wire.map_or(json!({}), |t| json!({ "type": t })) }));
            *y += 50;
            self.end(q, id, port);
        }
        // These only show an error; without them a program does the same.
        let needed = !matches!(title, "Simple Error Handler.vi" | "General Error Handler.vi" | "Beep.vi");
        let key = match self.shared.subs.iter().find(|(_, p)| p["sign"] == json!(sign)) {
            Some((k, _)) => k.clone(),
            None => {
                let key = format!("lv{}", self.shared.subs.len() + 1);
                // An error handler hands its error on.
                let is = |n: &Value, kind: &str| n["kind"] == kind && n["props"]["type"] == "err";
                let from = inner.iter().find(|n| is(n, "wire_in")).filter(|_| !needed).map(|n| n["id"].clone());
                let wires: Vec<Value> = from.iter().flat_map(|from| inner.iter().filter(|n| is(n, "wire_out")).map(move |n| json!({ "id": format!("w{}", n["id"].as_str().unwrap_or("")), "from": { "node": from, "port": "value" }, "to": { "node": n["id"], "port": "value" } }))).collect();
                self.shared.subs.insert(key.clone(), json!({ "name": title, "nodes": inner, "wires": wires, "sign": sign }));
                key
            }
        };
        self.put(at, id, "subvi", x, y, title, json!({ "sub": key, "missing": needed }));
        let list = if needed { &mut self.shared.missing } else { &mut self.shared.idle };
        if !list.iter().any(|q| q == title) {
            list.push(title.to_string());
        }
    }

    /// Which block each thing on the panel becomes. Event Structures and
    /// Property Nodes name it by itself, by what it holds or by its type definition.
    fn panel_names(&mut self) {
        let (t, Some(p)) = (self.t, self.panel) else { return };
        for term in (0..t.all.len()).filter(|&k| t.class(k) == 22) {
            let Some(&dco) = t.field(term, DCO).and_then(|q| t.all[q].id).and_then(|q| p.by_id.get(&q)) else { continue };
            let mut q = dco;
            for _ in 0..6 {
                if let Some(k) = p.all[q].id { self.on_panel.insert(k as i64, format!("n{term}")); }
                match p.object(q, DDO).or_else(|| (p.class(q) == 100).then(|| p.list(q, PARTS).into_iter().find(|&q| (78..=105).contains(&p.class(q)))).flatten()) { Some(next) if next != q => q = next, _ => break }
            }
        }
    }

    fn control(&mut self, at: Place, term: usize) {
        let t = self.t;
        let id = format!("n{term}");
        let input = self.is_input(term);
        let [x, y, ..] = t.bounds(term, BOUNDS).unwrap_or_default();
        let of = t.field(term, DCO).and_then(|q| t.all[q].id);
        let found = self.panel.and_then(|p| Some((p, *p.by_id.get(&of?)?)));
        let Some((p, dco)) = found else {
            return self.missing(at, &id, "Control without a front panel", [x, y], &[term]);
        };
        self.shown.insert(dco);
        let indicator = p.flags(dco) & 1 == 1;
        let ty = self.types.and_then(|q| q.of(p, dco)).cloned();
        let mut ddo = p.object(dco, DDO).unwrap_or(dco);
        // A type definition holds the control it is about.
        for _ in 0..4 {
            if p.class(ddo) != 100 {
                break;
            }
            let Some(q) = p.object(ddo, DDO).or_else(|| p.list(ddo, PARTS).into_iter().find(|&q| (78..=105).contains(&p.class(q)))) else { break };
            ddo = q;
        }
        let class = p.class(ddo);
        let label = p.list(ddo, PARTS).into_iter().filter(|&q| p.class(q) == 10).find_map(|q| p.words(q)).or_else(|| ty.as_ref().map(|t| t.1.clone())).unwrap_or_default();
        let kind_of = ty.map(|t| t.0).unwrap_or_else(|| match class {
            79 => Ty::Bool(1),
            81 => Ty::Str,
            91 => Ty::Path,
            87 => Ty::Num(3),
            80 | 86 | 88 | 89 | 94 => Ty::Num(10),
            _ => Ty::Other,
        });
        let b = p.object(dco, DDO).and_then(|q| p.bounds(q, BOUNDS)).unwrap_or([0.0, 0.0, 80.0, 40.0]);
        let wide = b[2] - b[0] > b[3] - b[1];
        let side = if indicator { "indicator" } else { "control" };
        let mut props = json!({});
        let (kind, w, h) = match &kind_of {
            _ if class == 94 => {
                fn many(t: &Ty) -> bool { matches!(t, Ty::Arr(..)) }
                props = json!({ "auto": true });
                // The titles of its axes.
                let scales = p.list(ddo, 194).into_iter().filter(|&q| p.class(q) == 143);
                for (name, q) in ["xlabel", "ylabel", "zlabel"].iter().zip(scales) {
                    let title = p.list(q, 194).into_iter().find(|&q| p.class(q) == 10).and_then(|q| p.object(q, 270)).map_or(String::new(), |q| text(p.data(q, 3)));
                    if !title.trim().is_empty() { props[name] = json!(title) }
                }
                match &kind_of {
                    Ty::Arr(..) if whole(p.data(ddo, 90)) == 3 => ("intensity_graph".to_string(), 300.0, 240.0),
                    Ty::Arr(1, t) if whole(p.data(ddo, 90)) == 0x67 && matches!(&**t, Ty::Num(_)) => ("chart".into(), 300.0, 220.0),
                    Ty::Cluster(q) if q.len() == 2 && q.iter().all(|q| many(&q.1)) => ("xy_graph".to_string(), 300.0, 220.0),
                    Ty::Wave => ("graph".into(), 300.0, 220.0),
                    Ty::Arr(1, t) if matches!(&**t, Ty::Cluster(_)) => ("xy_graph".into(), 300.0, 220.0),
                    Ty::Arr(..) => ("graph".into(), 300.0, 220.0),
                    _ => ("chart".into(), 300.0, 220.0),
                }
            }
            Ty::Num(_) | Ty::Enum(..) | Ty::Time => {
                props = json!({ "rep": wire_type(&kind_of), "value": 0 });
                let style = match (&kind_of, class, indicator) {
                    (Ty::Enum(..), _, false) => "ring",
                    (_, 89, false) => "knob",
                    (_, 89, true) => "gauge",
                    (_, 88, false) => if wide { "slider" } else { "vslider" },
                    (_, 88, true) => if wide { "hprogress" } else { "vprogress" },
                    (_, _, true) => "digital",
                    _ => "numeric",
                };
                props["style"] = json!(style);
                if let (Ty::Enum(_, items), false) = (&kind_of, indicator) {
                    props["items"] = json!(items.iter().map(|q| q.replace(',', " ")).collect::<Vec<_>>().join(", "));
                }
                if let (Ty::Num(k), true) = (&kind_of, matches!(class, 88 | 89)) {
                    // The ends of its scale, if it has real ones.
                    for (name, tag) in [("min", 513), ("max", 514)] {
                        if let Some((v, _)) = number(*k, p.data(ddo, tag)).filter(|v| v.0.abs() < 1e9 && !p.data(ddo, tag).is_empty()) {
                            props[name] = json!(v);
                        }
                    }
                }
                let (w, h) = match style { "knob" | "gauge" => (130.0, 150.0), "vslider" | "vprogress" => (90.0, 190.0), "slider" | "hprogress" => (180.0, 84.0), "ring" => (150.0, 64.0), _ => (130.0, 70.0) };
                (format!("num_{side}"), w, h)
            }
            Ty::Bool(_) => {
                props = json!({ "value": false });
                if !indicator && label.to_lowercase().contains("stop") {
                    props["style"] = json!("stop");
                    props["action"] = json!("latch");
                } else {
                    props["style"] = json!(if indicator { "led" } else { "switch" });
                }
                (format!("bool_{side}"), 110.0, 70.0)
            }
            Ty::Image if indicator => {
                props = json!({ "region": [] });
                ("img_view".into(), 320.0, 260.0)
            }
            Ty::Str | Ty::Path | Ty::Visa | Ty::Camera => {
                props = json!({ "value": "", "style": if indicator { "shown" } else if kind_of == Ty::Visa { "port" } else if kind_of == Ty::Path { "path" } else { "text" } });
                (format!("str_{side}"), 200.0, 64.0)
            }
            Ty::Picture if indicator => {
                props = json!({ "auto": true });
                ("xy_graph".into(), 300.0, 240.0)
            }
            Ty::Variant if indicator => ("any_indicator".into(), 180.0, 90.0),
            Ty::Arr(..) if indicator => ("array_indicator".into(), 130.0, 180.0),
            Ty::Arr(..) if let Some(q @ ("[dbl]" | "[i32]" | "[bool]" | "[str]" | "[[dbl]]" | "[[i32]]" | "[[bool]]" | "[[str]]")) = wire_type(&kind_of).as_deref() => {
                props = json!({ "type": q, "value": [] });
                ("array_control".into(), 130.0, 180.0)
            }
            Ty::Cluster(q) if shown(&kind_of) => {
                props = json!({ "type": named(&kind_of), "value": nothing(&kind_of) });
                (format!("cluster_{side}"), 200.0, 30.0 + 34.0 * q.len() as f64)
            }
            _ => {
                let wire = wire_type(&kind_of);
                if wire.is_none() && !input {
                    self.outside.push((label.clone(), id.clone(), true, self.panel.and_then(|p| pane(p, t.all[t.field(term, DCO)?].id?))));
                    let title = if label.is_empty() { "Control".to_string() } else { format!("Control “{label}”") };
                    if matches!(kind_of, Ty::Ref | Ty::Other) { self.refs.push(id.clone()) }
                    return self.missing(at, &id, &title, [x, y], &[term]);
                }
                if wire.as_deref() != Some("err") {
                    self.say(format!("the cluster or reference “{}” has no place on the front panel; it is a plain terminal on the diagram.", if label.is_empty() { "without a name" } else { &label }));
                }
                props = wire.map_or(json!({}), |t| json!({ "type": t }));
                (if indicator { "wire_out" } else { "wire_in" }.to_string(), 0.0, 0.0)
            }
        };
        // What it starts with, if that is not simply nothing.
        if let (false, true, Some((v, _))) = (indicator, props["value"] != Value::Null, constant(&kind_of, p.data(dco, START)).filter(|_| !p.data(dco, START).is_empty())) {
            props["value"] = v;
        }
        if kind == "bool_control" {
            let action = p.flags(ddo);
            if action & 0x02_0000 != 0 { props["action"] = json!("latch") } else if props["action"] == "latch" { props["action"] = json!("switch") }
        }
        let k = self.put(at, &id, &kind, x, y, &label, props);
        if w > 0.0 {
            self.nodes[k]["panel"] = json!({ "x": (b[0] * SCALE).round(), "y": (b[1] * SCALE).round(), "w": ((b[2] - b[0]) * SCALE).round().max(w), "h": ((b[3] - b[1]) * SCALE).round().max(h) });
        }
        let place = self.panel.and_then(|p| pane(p, t.all[t.field(term, DCO)?].id?));
        self.outside.push((label, id.clone(), !indicator, place));
        self.end(term, &id, "value");
    }

    fn constant(&mut self, at: Place, term: usize, dco: usize) {
        let t = self.t;
        let id = format!("n{term}");
        let ddo = t.object(dco, DDO);
        let [x, y, ..] = ddo.and_then(|q| t.bounds(q, BOUNDS)).unwrap_or_default();
        let raw = t.data(dco, CONSTANT).to_vec();
        if !self.wired.contains(&term) { return }
        let ty = self.type_of(dco).map(|t| t.0.clone()).unwrap_or_else(|| match (ddo.map_or(0, |q| t.class(q)), raw.len()) {
            (79, _) => Ty::Bool(1),
            (81, _) => Ty::Str,
            (91, _) => Ty::Path,
            (80 | 87, 1) => Ty::Num(1),
            (80 | 87, 2) => Ty::Num(2),
            (80 | 87, 4 | 0) => Ty::Num(3),
            (80 | 87, 8) => Ty::Num(10),
            _ => Ty::Other,
        });
        let (kind, props) = match (&ty, constant(&ty, &raw)) {
            (Ty::Num(_) | Ty::Enum(..), Some((v, _))) => ("num_const", json!({ "rep": wire_type(&ty), "value": v })),
            (Ty::Bool(_), Some((v, _))) => ("bool_const", json!({ "value": v })),
            (Ty::Str | Ty::Path | Ty::Visa, Some((v, _))) => ("str_const", json!({ "value": v })),
            (Ty::Arr(1, q), v) if matches!(**q, Ty::Num(_) | Ty::Enum(..) | Ty::Bool(_) | Ty::Str | Ty::Path) => ("array_const", json!({ "type": wire_type(&ty), "value": v.map_or(json!([]), |v| v.0) })),
            (Ty::Arr(2, q), v) if matches!(**q, Ty::Num(_) | Ty::Bool(_) | Ty::Str) => ("array_const", json!({ "type": wire_type(&ty), "value": v.map_or(json!([]), |v| v.0) })),
            (Ty::Cluster(_), v) if shown(&ty) => ("cluster_const", json!({ "type": named(&ty), "value": v.map_or_else(|| nothing(&ty), |v| v.0) })),
            _ if is_error(&ty) => ("wire_in", json!({ "type": "err" })),
            (Ty::Time, _) => ("num_const", json!({ "rep": "dbl", "value": 0 })),
            // No task yet: the block it goes to makes one.
            (Ty::Task, _) if raw.iter().all(|&q| q == 0) => { self.mute.extend(self.led_to(term)); return }
            (Ty::Arr(1 | 2, _), v) if wire_type(&ty).is_some_and(|t| !t.contains("err") && !t.contains("task")) => ("array_const", json!({ "type": wire_type(&ty), "value": v.map_or(json!([]), |v| v.0) })),
            (Ty::Cluster(_), v) if wire_type(&ty).is_some_and(|t| !t.contains("err") && !t.contains("task")) => ("cluster_const", json!({ "type": named(&ty), "value": v.map_or_else(|| nothing(&ty), |v| v.0) })),
            _ => return self.missing(at, &id, "Constant", [x, y], &[term]),
        };
        let label = match &ty {
            Ty::Enum(_, items) => props["value"].as_u64().and_then(|k| items.get(k as usize)).cloned().unwrap_or_default(),
            _ => String::new(),
        };
        self.put(at, &id, kind, x, y, &label, props);
        self.end(term, &id, "value");
    }

    /// Terminals of a growing block, sorted from the top down: the one side, the other.
    fn sides(&self, terms: &[usize]) -> (Vec<usize>, Vec<usize>) {
        let mut all: Vec<(f64, bool, usize)> = terms.iter().filter_map(|&q| {
            let d = self.dco(q)?;
            Some((self.t.bounds(d, TERM_BOUNDS)?[1], self.t.flags(d) & 1 == 1, q))
        }).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        (all.iter().filter(|q| !q.1).map(|q| q.2).collect(), all.iter().filter(|q| q.1).map(|q| q.2).collect())
    }

    fn block(&mut self, at: Place, o: usize) {
        let ty_of = |s: &Self, q: usize| s.dco(q).and_then(|d| s.type_of(d)).map(|t| t.0.clone());
        let t = self.t;
        let id = format!("n{o}");
        let b = t.bounds(o, BOUNDS).unwrap_or_default();
        let place = [b[0], (b[1] + b[3]) / 2.0 - 20.0 / SCALE];
        let [x, y] = place;
        let terms = t.list(o, TERMS);
        let index = |q: usize| t.object(q, DCO).map_or(-1, |d| whole(t.data(d, PARM)));
        let name = t.field(o, LABEL).and_then(|q| t.words(q)).or_else(|| self.called.get(&t.all[o].id?).cloned()).unwrap_or_default();
        let (left, right) = self.sides(&terms);
        let array = |s: &Self, q: usize| s.dco(q).and_then(|d| s.type_of(d)).is_some_and(|t| matches!(t.0, Ty::Arr(..)));
        let flat = |s: &Self, q: usize| s.dco(q).and_then(|d| s.type_of(d)).is_none_or(|t| !matches!(t.0, Ty::Arr(2.., _)));
        let class = t.class(o);
        match class {
            47 => {
                let number = whole(t.data(o, PRIMITIVE));
                let found = primitive(number).filter(|(_, ports)| {
                    // Any wire on a terminal that VIcraft's block has not got makes it another block.
                    let all = terms.iter().filter(|q| self.wired.contains(q)).all(|&q| ports.iter().any(|p| p.0 == index(q)) || matches!((number, index(q)), (2453 | 2457 | 2458, 2) | (1180 | 1181 | 1182, 1) | (1183 | 1505 | 1506, 1 | 3) | (1538, 1) | (1539, 1 | 2 | 4) | (1540, 1 | 3) | (8050 | 8070 | 8080, 7) | (8050, 6 | 10) | (1427, _) | (1713, 3 | 10) | (1714 | 1725, 9) | (1715, 6) | (1716, 7) | (1723, 7 | 9) | (1724, 10) | (9101 | 9108, 2) | (24201 | 24202, 6)));
                    all
                });
                let Some((kind, ports)) = found else {
                    if number == 1426 && !terms.iter().any(|q| self.wired.contains(q)) { return }
                    let title = known_as(number).map_or_else(|| if name.is_empty() { format!("LabVIEW function {number}") } else { name.clone() }, str::to_string);
                    return self.missing(at, &id, &title, place, &terms);
                };
                let term = |i: i64| terms.iter().copied().find(|&q| index(q) == i);
                let on = |s: &Self, i: i64| term(i).filter(|q| s.wired.contains(q));
                let ty = |s: &Self, i: i64| term(i).and_then(|q| s.dco(q)).and_then(|d| s.type_of(d)).map(|t| t.0.clone());
                let (mut kind, mut ports) = (kind, ports.to_vec());
                // LabVIEW's takes arrays of texts too.
                if kind == "str_to_num" {
                    match ty(self, ports[0].0) { Some(Ty::Arr(1, t)) if *t == Ty::Str => kind = "strs_to_nums", Some(Ty::Arr(2, t)) if *t == Ty::Str => kind = "str_table_to_nums", _ => {} }
                }
                // How a file is opened must be known before the program runs.
                let mut how = Some(0);
                if number == 8050 {
                    how = match on(self, 10) { Some(q) => self.constant_into(q).and_then(|v| v.as_i64()), None => Some(0) };
                    if how == Some(0) {
                        kind = "";
                        ports.iter_mut().filter(|p| p.0 == 0).for_each(|p| p.1 = ">error in");
                    }
                }
                let lines = number == 8070 && t.flags(o) & 0x400_0000 != 0;
                let num = |t: Option<Ty>, good: &[u8]| matches!(t, Some(Ty::Num(n)) if good.contains(&n));
                let other = match number {
                    // Without a name it gives all attributes; a map from pairs, one element at a time.
                    8205 => on(self, 6).is_none(),
                    // VIcraft counts in 32 bits.
                    1082 | 1170 => !num(ty(self, if number == 1082 { 1 } else { 0 }), &[3, 7]),
                    1171 => !num(ty(self, 2), &[2, 6]),
                    1128 => !matches!(ty(self, 1), Some(Ty::Num(_))),
                    _ => false,
                };
                if other || how.is_none() || number == 3914 && t.flags(o) & 0x200_0000 != 0 || lines || number == 1901 && matches!(ty(self, 3), Some(Ty::Arr(2.., _))) {
                    return self.missing(at, &id, known_as(number).unwrap_or(""), place, &terms);
                }
                if number == 8080 && matches!(ty(self, 10), Some(Ty::Arr(..))) {
                    kind = "file_write_lines";
                    ports.iter_mut().filter(|p| p.0 == 10).for_each(|p| p.1 = "lines");
                }
                if matches!(number, 1539 | 1540) {
                    let of = ty(self, if number == 1539 { 0 } else { 2 });
                    let (deep, words) = match &of { Some(Ty::Arr(n, t)) => (*n, matches!(**t, Ty::Str)), _ => (2, false) };
                    if words {
                        kind = if number == 1539 { "sheet_cells" } else { "sheet_text" };
                        ports.iter_mut().filter(|p| p.1 == "rows").for_each(|p| p.1 = "cells");
                    }
                    // LabVIEW's makes a list from one line as well.
                    let table = if words { "cells" } else { "rows" };
                    if deep == 1 && number == 1539 {
                        let first = format!("{id}f");
                        self.put(at, &first, "array_index", x + 45.0, y, "", json!({}));
                        self.join(at, (&id, table), (&first, "array"));
                        if let Some(q) = term(0) { self.end(q, &first, "element") }
                        ports.retain(|p| p.0 != 0);
                    } else if deep == 1 {
                        let rows = format!("{id}f");
                        self.put(at, &rows, "array_build", x - 45.0, y, "", json!({ "n": 1 }));
                        self.join(at, (&rows, "array"), (&id, table));
                        if let Some(q) = term(2) { self.end(q, &rows, "element 0") }
                        ports.retain(|p| p.0 != 2);
                    } else if deep > 2 {
                        return self.missing(at, &id, known_as(number).unwrap_or(""), place, &terms);
                    }
                }
                if number == 1809 && matches!(ty(self, 1), Some(Ty::Arr(2.., _))) {
                    // Of a table LabVIEW gives both sizes, as an array; of more dimensions, all of them.
                    if !matches!(ty(self, 1), Some(Ty::Arr(2, t)) if matches!(*t, Ty::Num(_))) {
                        self.put(at, &id, "array_dims", x, y, "", json!({}));
                        if let Some(q) = term(1) { self.end(q, &id, "array") }
                        if let Some(q) = term(0) { self.end(q, &id, "sizes") }
                        return;
                    }
                    let k = self.put(at, &id, "formula_node", x, y, "", json!({ "code": "int32 n[2];\nn[0] = sizeOfDim(a, 0);\nn[1] = sizeOfDim(a, 1);", "ins": ["a"], "outs": ["n"] }));
                    (self.nodes[k]["w"], self.nodes[k]["h"]) = (json!(230), json!(80));
                    if let Some(q) = term(1) { self.end(q, &id, "in 0") }
                    if let Some(q) = term(0) { self.end(q, &id, "out 0") }
                    return;
                }
                if kind.is_empty() {
                    // Nothing to do here: what comes in goes on.
                    self.pass.insert(id.clone());
                } else {
                    self.put(at, &id, kind, x, y, "", json!({}));
                    // LabVIEW tells that the key was not there, VIcraft that it was.
                    if let Some(q) = on(self, 2).filter(|_| matches!(number, 2453 | 2457 | 2458)) {
                        let no = format!("{id}n");
                        self.put(at, &no, "not", x + 45.0, y + 20.0, "", json!({}));
                        self.join(at, (&id, "found?"), (&no, "x"));
                        self.end(q, &no, "not x");
                    }
                }
                let k = self.nodes.iter().rposition(|n| n["id"] == id.as_str()).unwrap_or(0);
                // Without a path LabVIEW asks for one.
                if matches!(number, 8050 | 8070 | 8080) && on(self, 11).is_none() {
                    let ask = format!("{id}d");
                    self.put(at, &ask, "dlg_file", x - 60.0, y - 10.0, "", json!({}));
                    self.nodes.last_mut().unwrap()["inputs"] = json!({ "what": (number == 8080 || how != Some(0)) as i32 });
                    self.join(at, (&ask, "path"), (&id, "path"));
                }
                match number {
                    // LabVIEW's List Folder gives names, not whole paths.
                    8083 => self.nodes[k]["inputs"] = json!({ "names only": true }),
                    // VISA Read ends at a line feed, and waits ten seconds.
                    1925 => self.nodes[k]["inputs"] = json!({ "line feed ends it": true, "timeout ms": 10000 }),
                    1539 | 1540 => {
                        let of = on(self, 1).map_or(Some(json!("\t")), |q| self.constant_into(q));
                        let first = if number == 1539 { 1 } else { 0 };
                        let way = [",", ";", "\t", " "].iter().position(|d| of.as_ref().and_then(|v| v.as_str()) == Some(d));
                        if way.is_none() { self.say(format!("{} separates its columns by something else here; look at its delimiter.", known_as(number).unwrap_or(""))) }
                        self.nodes[k]["inputs"] = json!({ "delimiter": way.map_or(if number == 1539 { 0 } else { 2 }, |w| w + first) });
                        // "%.3f": so many decimals.
                        if let Some(d) = term(if number == 1539 { 99 } else { 3 }).and_then(|q| self.constant_into(q)).and_then(|v| v.as_str()?.split_once('.')?.1.chars().next()?.to_digit(10)) { self.nodes[k]["inputs"]["decimals"] = json!(d) }
                    }
                    1112 => self.nodes[k]["inputs"] = json!({ "y": "" }),
                    1168 => if let Some(Ty::Cluster(q)) = ty(self, 0) { self.nodes[k]["props"] = json!({ "n": q.len() }) },
                    1814 => self.nodes[k]["inputs"] = json!({ "how many": match ty(self, 1) { Some(Ty::Num(1 | 5)) => 8, Some(Ty::Num(2 | 6)) => 16, _ => 32 } }),
                    8058 => {
                        let what = on(self, 9).is_some() as i32;
                        self.nodes[k]["inputs"] = json!({ "what": what });
                        self.say(format!("the File Dialog {}; change that at its input “what” if it is not right.", if what == 1 { "saves" } else { "opens a file" }));
                    }
                    1114..=1116 => self.nodes[k]["inputs"] = json!({ "y": 0 }),
                    // Standard: all the bytes asked for, or what there is when the time is over. CRLF: up to the end of a line.
                    1716 => {
                        let mode = on(self, 7).map_or(Some(0), |q| self.constant_into(q).and_then(|v| v.as_i64()));
                        self.nodes[k]["inputs"] = json!({ "timeout ms": 25000, "line feed ends it": mode == Some(2) });
                        if !matches!(mode, Some(0 | 1 | 2)) { self.say("TCP Read has another mode here; VIcraft waits for all the bytes asked for.".into()) }
                    }
                    1715 => self.nodes[k]["inputs"] = json!({ "timeout ms": 60000 }),
                    1724 => self.nodes[k]["inputs"] = json!({ "timeout ms": 25000 }),
                    1505 => self.nodes[k]["inputs"] = json!({ "format string": "%.6e" }),
                    1427 | 1435 => self.nodes[k]["inputs"] = json!({ "which": if number == 1435 { 1 } else { 3 } }),
                    // A new file is empty; "open or create" leaves what is there.
                    8050 if how != Some(0) => self.nodes[k]["inputs"] = json!({ "text": "", "append": how == Some(3) }),
                    8080 => self.nodes[k]["inputs"] = json!({ "append": ty(self, 11) == Some(Ty::File) }),
                    3914 if on(self, 1).is_none() => self.say("Search and Replace String replaces only the first in LabVIEW, unless told otherwise; VIcraft’s replaces all.".into()),
                    1538 => {
                        self.nodes[k]["inputs"] = json!({ "as it stands": true });
                        if let Some(q) = on(self, 1) {
                            // LabVIEW gives the match and what follows as one.
                            let both = format!("{id}b");
                            self.put(at, &both, "str_concat", x + 45.0, y + 20.0, "", json!({ "n": 2 }));
                            self.join(at, (&id, "match"), (&both, "string 0"));
                            self.join(at, (&id, "after"), (&both, "string 1"));
                            self.end(q, &both, "string");
                            ports.retain(|p| p.0 != 1);
                        }
                    }
                    1180 => self.nodes[k]["inputs"] = json!({ "precision": 0 }),
                    _ => {}
                }
                for &q in &terms {
                    if let Some(p) = ports.iter().find(|p| p.0 == index(q)) {
                        self.end(q, &id, p.1);
                    } else if self.ends.contains_key(&q) {
                        // Taken to a block beside this one.
                    } else if self.wired.contains(&q) && number != 1180 && number != 1183 {
                        // Its value is known by now, or does not matter.
                        self.mute.insert(q);
                    } else if self.wired.contains(&q) {
                        self.say("the width given to a number written as text is left out.".into());
                    }
                }
            }
            // Build Array of whole arrays and single elements: joined one by one.
            58 if right.len() == 1 && left.len() > 1 && {
                let whole = |q: &usize| t.flags(self.dco(*q).unwrap()) & 0x050000 == 0x050000 && array(self, *q);
                left.iter().any(whole) && !(left.len() == 2 && left.iter().all(whole))
            } => {
                let whole: Vec<bool> = left.iter().map(|&q| t.flags(self.dco(q).unwrap()) & 0x050000 == 0x050000 && array(self, q)).collect();
                // What there is so far; an element at the start is an array of one.
                let mut so_far: Option<String> = None;
                for (k, &q) in left.iter().enumerate() {
                    let node = if k + 1 == left.len() { id.clone() } else { format!("{id}s{k}") };
                    let spot = [x + 40.0 * (k as f64 - left.len() as f64 + 1.0), y + 12.0 * k as f64];
                    match (&so_far, whole[k]) {
                        (None, true) => {
                            // Joined with the next one.
                            let next = left[1];
                            let node = if left.len() == 2 { id.clone() } else { format!("{id}s1") };
                            self.simple(at, &node, if whole[1] { "array_concat" } else { "array_append" }, spot, &[(q, if whole[1] { "a" } else { "array" }), (next, if whole[1] { "b" } else { "element" })]);
                            so_far = Some(node);
                        }
                        (Some(_), _) if k == 1 && whole[0] => {}
                        (None, false) => {
                            self.put(at, &node, "array_build", spot[0], spot[1], "", json!({ "n": 1 }));
                            self.end(q, &node, "element 0");
                            so_far = Some(node);
                        }
                        (Some(before), array) => {
                            self.simple(at, &node, if array { "array_concat" } else { "array_append" }, spot, &[(q, if array { "b" } else { "element" })]);
                            self.join(at, (before, "array"), (&node, if array { "a" } else { "array" }));
                            so_far = Some(node);
                        }
                    }
                }
                self.end(right[0], &id, "array");
            }
            // Bundle, Concatenate Strings, Build Array: grow downwards.
            52 | 62 | 58 => {
                let from_left = |q: usize| t.bounds(self.dco(q).unwrap(), TERM_BOUNDS).map_or(0.0, |b| b[0]);
                // Old files count from the diagram's edge, newer ones from the block's.
                let edge = left.iter().map(|&q| from_left(q)).fold(f64::MAX, f64::min);
                let wired_middle = left.iter().any(|&q| self.wired.contains(&q) && class == 52 && from_left(q) > edge.max(0.0) + 4.0);
                let arrays = left.iter().filter(|&&q| t.flags(self.dco(q).unwrap()) & 0x050000 == 0x050000 && array(self, q)).count();
                let middle = terms.iter().any(|&q| self.wired.contains(&q) && self.is_input(q) && !left.contains(&q));
                // Bundle with a cluster in the middle changes some of its elements.
                let inner: Vec<usize> = terms.iter().copied().filter(|&q| self.is_input(q) && (!left.contains(&q) || class == 52 && from_left(q) > edge.max(0.0) + 4.0)).collect();
                let rows: Vec<usize> = left.iter().copied().filter(|q| !inner.contains(q)).collect();
                let outs: Vec<usize> = right.iter().copied().filter(|&q| !self.is_input(q)).collect();
                let size = outs.first().and_then(|&q| ty_of(self, q)).map_or(0, |t| if let Ty::Cluster(q) = t { q.len() } else { 0 });
                if let (52, [cluster], true) = (class, &inner[..], size == rows.len() && size > 0 && outs.len() == 1) {
                    let taken = format!("{id}u");
                    self.put(at, &taken, "unbundle", x - 45.0, y, "", json!({ "n": size }));
                    self.end(*cluster, &taken, "cluster");
                    self.put(at, &id, "bundle", x, y, "", json!({ "n": size }));
                    for (k, &q) in rows.iter().enumerate() {
                        let port = format!("element {k}");
                        if self.wired.contains(&q) { self.end(q, &id, port) } else { self.join(at, (&taken, &port), (&id, &port)) }
                    }
                    return self.end(outs[0], &id, "cluster");
                }
                let (kind, grow) = match class {
                    _ if wired_middle || middle => return self.missing(at, &id, "Bundle into a cluster", place, &terms),
                    52 => ("bundle", "element"),
                    62 if left.iter().any(|&q| array(self, q)) => return self.missing(at, &id, "Concatenate Strings (array)", place, &terms),
                    62 => ("str_concat", "string"),
                    _ if arrays == 0 => ("array_build", "element"),
                    _ if arrays == 2 && left.len() == 2 => ("array_concat", ""),
                    _ => return self.missing(at, &id, "Build Array", place, &terms),
                };
                self.put(at, &id, kind, x, y, "", if grow.is_empty() { json!({}) } else { json!({ "n": left.len() }) });
                for (k, &q) in left.iter().enumerate() {
                    let port = if grow.is_empty() { ["a", "b"][k].to_string() } else { format!("{grow} {k}") };
                    self.end(q, &id, port);
                }
                for &q in &right {
                    self.end(q, &id, ["array", "string", "cluster"][match class { 58 => 0, 62 => 1, _ => 2 }]);
                }
            }
            // The error, taken apart.
            54 if left.len() == 1 && right.len() == 3 && !self.wired.contains(&right[1]) && self.dco(left[0]).and_then(|d| self.type_of(d)).is_some_and(|t| is_error(&t.0)) => self.simple(at, &id, "error_status", place, &[(left[0], "error in"), (right[0], "error?"), (right[2], "message")]),
            54 if left.len() == 1 => {
                self.put(at, &id, "unbundle", x, y, "", json!({ "n": right.len() }));
                self.end(left[0], &id, "cluster");
                for (k, &q) in right.iter().enumerate() {
                    self.end(q, &id, format!("element {k}"));
                }
            }
            99 => self.by_name(at, o, &id, place, &terms),
            // Index Array of one row, Initialize Array, Array Subset.
            68 if left.len() == 2 && right.len() == 1 && flat(self, left[0]) => self.simple(at, &id, "array_index", place, &[(left[0], "array"), (left[1], "index"), (right[0], "element")]),
            // Index Array with several rows: one block for each.
            68 if left.len() == right.len() + 1 && flat(self, left[0]) => {
                let free = !left[1..].iter().any(|q| self.wired.contains(q));
                if !free && left[2..].iter().zip(&right[1..]).any(|(i, o)| self.wired.contains(o) && !self.wired.contains(i)) {
                    return self.missing(at, &id, "Index Array", place, &terms);
                }
                for (k, &out) in right.iter().enumerate() {
                    let one = format!("{id}r{k}");
                    let n = self.put(at, &one, "array_index", x, y + 32.0 * k as f64, "", json!({}));
                    if free {
                        self.nodes[n]["inputs"] = json!({ "index": k });
                    }
                    self.end(left[0], &one, "array");
                    self.end(left[k + 1], &one, "index");
                    self.end(out, &one, "element");
                }
            }
            // The two halves of a Feedback Node: what comes out and what it starts with; what goes in.
            330 => {
                let k = self.put(at, &format!("f{o}"), "feedback", x, y, "", json!({ "delay": whole(t.data(o, 577)).max(1) }));
                self.nodes[k]["y"] = json!((at.y + b[1] * SCALE).round());
                for &q in &terms { self.end(q, &format!("f{o}"), if self.is_input(q) { "initial value" } else { "value" }) }
            }
            368 => match (t.object(o, 596), terms.first()) {
                (Some(half), Some(&q)) => self.end(q, &format!("f{half}"), "new value"),
                _ => self.missing(at, &id, "Feedback Node", place, &terms),
            },
            // Replace Array Subset: each row an index and what goes there.
            185 | 189 if self.dco(terms[0]).is_some() && {
                let whole = |s: &Self, tag| t.object(o, tag).and_then(|d| s.dco_term(d, &terms)).is_some_and(|q| flat(s, q));
                whole(self, if class == 185 { 307 } else { 309 })
            } => {
                let term = |s: &Self, tag: i32| t.object(o, tag).and_then(|d| s.dco_term(d, &terms));
                let on = |s: &Self, q: Option<usize>| q.filter(|q| s.wired.contains(q));
                let rows: Vec<usize> = t.list(o, 51).into_iter().filter_map(|d| self.dco_term(d, &terms)).collect();
                if class == 185 {
                    let (from, to) = (term(self, 307), term(self, 49));
                    let pairs: Vec<(usize, usize)> = rows.chunks(2).filter(|c| c.len() == 2).map(|c| if self.dco(c[0]).is_some_and(|d| t.flags(d) & 0x40_0000 != 0) { (c[1], c[0]) } else { (c[0], c[1]) }).filter(|p| self.wired.contains(&p.0)).collect();
                    if pairs.is_empty() || pairs.iter().any(|p| !self.wired.contains(&p.1) || array(self, p.0)) {
                        return self.missing(at, &id, "Replace Array Subset", place, &terms);
                    }
                    let mut before = String::new();
                    for (k, (new, index)) in pairs.iter().enumerate() {
                        let one = if k == 0 { id.clone() } else { format!("{id}r{k}") };
                        self.put(at, &one, "array_replace", x + 40.0 * k as f64, y, "", json!({}));
                        if k > 0 { self.join(at, (&before, "array"), (&one, "array")) } else if let Some(q) = from { self.end(q, &one, "array") }
                        self.end(*new, &one, "new element");
                        self.end(*index, &one, "index");
                        before = one;
                    }
                    if let Some(q) = to { self.end(q, &before, "array") }
                } else {
                    let (from, to, gone, length) = (term(self, 309), term(self, 49), on(self, term(self, 57)), on(self, term(self, 130)));
                    let Some(&index) = rows.first().filter(|q| rows.len() == 1 && self.wired.contains(q)) else { return self.missing(at, &id, "Delete From Array", place, &terms) };
                    self.put(at, &id, "array_delete", x, y, "", json!({}));
                    for (q, p) in [(from, "array"), (to, "array"), (Some(index), "index"), (length, "length")] {
                        if let Some(q) = q { self.end(q, &id, p) }
                    }
                    if let Some(q) = gone.filter(|&q| array(self, q)) {
                        self.end(q, &id, "deleted");
                    } else if let Some(q) = gone {
                        let part = format!("{id}g");
                        self.put(at, &part, "array_index", x + 40.0, y + 34.0, "", json!({}));
                        for (q, p) in [(from, "array"), (Some(index), "index"), (Some(q), "element")] {
                            if let Some(q) = q { self.end(q, &part, p) }
                        }
                    }
                }
            }
            276 if left.len() == 2 && right.len() == 1 => self.simple(at, &id, "array_init", place, &[(left[0], "element"), (left[1], "size"), (right[0], "array")]),
            72 if left.len() == 3 && right.len() == 1 && flat(self, left[0]) => {
                self.simple(at, &id, "array_subset", place, &[(left[0], "array"), (left[1], "index"), (left[2], "length"), (right[0], "subarray")]);
                // LabVIEW's goes on to the end of the array when no length is wired.
                if !self.wired.contains(&left[2]) { self.nodes.last_mut().unwrap()["inputs"] = json!({ "length": i32::MAX }) }
            }
            74 => self.formula(at, o, &id, place, &terms),
            50 => {
                let Some(&q) = terms.first() else { return };
                let of = self.dco(q).and_then(|d| self.type_of(d)).map(|t| t.1.clone()).filter(|n| !n.is_empty()).or(Some(name)).filter(|n| !n.is_empty());
                let Some(of) = of else { return self.missing(at, &id, "Local variable", place, &terms) };
                self.put(at, &id, if self.is_input(q) { "local_write" } else { "local_read" }, x, y, "", json!({ "of": "", "called": of }));
                self.end(q, &id, "value");
            }
            140 => self.property(at, o, &id, place, &terms),
            108 => self.compound(at, o, &id, place, &terms),
            214 => self.event_data(at, o, &id, place, &terms),
            147 if terms.len() > 5 => {
                let texts = ["%f", "%d", "%s"];
                let code = |s: &Self, q: usize| match s.dco(q).and_then(|d| s.type_of(d)).map(|t| t.0.clone()) { Some(Ty::Str | Ty::Path | Ty::Bool(_)) => texts[2], Some(Ty::Num(1..=8)) => texts[1], _ => texts[0] };
                let usual: String = terms[5..].iter().map(|&q| code(self, q)).collect();
                self.put(at, &id, "str_format", x, y, "", json!({ "n": terms.len() - 5 }));
                self.nodes.last_mut().unwrap()["inputs"] = json!({ "format string": usual });
                self.end(terms[0], &id, "format string");
                if self.wired.contains(&terms[1]) {
                    let both = format!("{id}b");
                    self.put(at, &both, "str_concat", x + 45.0, y, "", json!({ "n": 2 }));
                    self.end(terms[1], &both, "string 0");
                    self.join(at, (&id, "string"), (&both, "string 1"));
                    self.end(terms[2], &both, "string");
                } else {
                    self.end(terms[2], &id, "string");
                }
                self.end(terms[3], &id, "=error in");
                self.end(terms[4], &id, ">=error in");
                for (k, &q) in terms[5..].iter().enumerate() {
                    self.end(q, &id, format!("input {k}"));
                }
            }
            // Scan From String: format, text, rest, where to begin, where it ended, error, then a default and a value for each %.
            144 | 146 if terms.len() >= 9 && terms.len() % 2 == 1 && terms[7..].chunks(2).all(|q| self.is_input(q[0]) && !self.is_input(q[1])) => {
                let texts = |s: &Self, q: usize| matches!(ty_of(s, q), Some(Ty::Str | Ty::Path));
                let usual: String = terms[7..].chunks(2).map(|q| if texts(self, q[1]) { "%s" } else { "%f" }).collect();
                let k = self.put(at, &id, "str_scan", x, y, "", json!({}));
                self.nodes[k]["inputs"] = json!({ "format string": usual });
                for (q, p) in [(0, "format string"), (1, "input string"), (2, "remaining string"), (3, "offset"), (4, "offset past scan"), (5, "=error in"), (6, ">=error in")] { self.end(terms[q], &id, p) }
                let (mut a, mut b) = (0, 0);
                for (j, q) in terms[7..].chunks(2).enumerate() {
                    let text = texts(self, q[1]);
                    let n = if text { &mut b } else { &mut a };
                    let one = format!("{id}r{j}");
                    let m = self.put(at, &one, "array_index", x + 45.0, y + 32.0 * j as f64, "", json!({}));
                    self.nodes[m]["inputs"] = json!({ "index": *n });
                    *n += 1;
                    self.join(at, (&id, if text { "texts" } else { "numbers" }), (&one, "array"));
                    self.end(q[1], &one, "element");
                    // What a default is for does not come up: without a number the program stops.
                    if self.wired.contains(&q[0]) { self.mute.insert(q[0]); }
                }
            }
            // One row, one column or one element of a table.
            68 if left.len() == 3 && right.len() == 1 && self.dco(left[0]).and_then(|d| self.type_of(d)).is_some_and(|t| matches!(t.0, Ty::Arr(2, _))) => {
                let (row, column) = (self.wired.contains(&left[1]), self.wired.contains(&left[2]));
                let number = self.dco(left[0]).and_then(|d| self.type_of(d)).is_some_and(|t| matches!(&t.0, Ty::Arr(_, t) if matches!(**t, Ty::Num(_))));
                match (row, column) {
                    (true, true) => {
                        let first = format!("{id}r");
                        self.simple(at, &first, "array_index", [x - 5.0, y], &[(left[0], "array"), (left[1], "index")]);
                        self.join(at, (&first, "element"), (&id, "array"));
                        self.simple(at, &id, "array_index", [x + 35.0, y], &[(left[2], "index"), (right[0], "element")]);
                    }
                    (true, false) => self.simple(at, &id, "array_index", place, &[(left[0], "array"), (left[1], "index"), (right[0], "element")]),
                    (false, true) if number => self.simple(at, &id, "table_column", place, &[(left[0], "table"), (left[2], "column"), (right[0], "values")]),
                    _ => self.missing(at, &id, "Index Array", place, &terms),
                }
            }
            // Of an array of three or more dimensions: the first indices pick, the rest stay.
            68 if right.len() == 1 && left.len() >= 3 && self.dco(left[0]).and_then(|d| self.type_of(d)).is_some_and(|t| matches!(t.0, Ty::Arr(d, _) if d as usize + 1 == left.len())) => {
                let on: Vec<bool> = left[1..].iter().map(|q| self.wired.contains(q)).collect();
                let lead = on.iter().take_while(|b| **b).count();
                if on[lead..].iter().any(|b| *b) { return self.missing(at, &id, "Index Array", place, &terms) }
                let n = lead.max(1);
                let mut last = String::new();
                for j in 0..n {
                    let me = if j + 1 == n { id.clone() } else { format!("{id}r{j}") };
                    self.put(at, &me, "array_index", x - 40.0 * (n - 1 - j) as f64, y, "", json!({}));
                    if j == 0 { self.end(left[0], &me, "array") } else { self.join(at, (&last, "element"), (&me, "array")) }
                    if j < lead { self.end(left[1 + j], &me, "index") }
                    last = me;
                }
                self.end(right[0], &id, "element");
            }
            49 | 197 if name.starts_with("DAQmx ") && self.daqmx(at, o, &id, &name, place, &terms) => {}
            49 | 197 => self.call(at, &id, &name, place, &terms),
            // A sub-VI that LabVIEW builds into its caller.
            260 if name.ends_with(".vi") => self.call(at, &id, &name, place, &terms),
            _ => {
                let title = match class {
                    68 => "Index Array",
                    72 => "Array Subset",
                    108 => "Compound Arithmetic",
                    140 => "Property Node",
                    145 | 147 => "Format Into String",
                    144 | 146 => "Scan From String",
                    182 | 183 => "Control reference",
                    106 => "Call Library Function Node",
                    74 => "Formula Node",
                    _ => "",
                };
                let title = if !name.is_empty() { name } else if title.is_empty() { format!("LabVIEW block {class}") } else { title.to_string() };
                if matches!(class, 182 | 183) { self.refs.push(id.clone()) }
                self.missing(at, &id, &title, place, &terms);
            }
        }
    }
    fn join(&mut self, at: Place, from: (&str, &str), to: (&str, &str)) {
        self.wires.push(json!({ "id": format!("{}_{}_{}", from.0, to.0, self.wires.len()), "parent": at.parent, "frame": at.frame, "from": { "node": from.0, "port": from.1 }, "to": { "node": to.0, "port": to.1 } }));
    }
    /// The other ends of the wire at a terminal, and the terminal itself.
    fn led_to(&self, term: usize) -> Vec<usize> {
        let t = self.t;
        (0..t.all.len()).filter(|&k| t.class(k) == 23).map(|k| t.list(k, TERMS)).find(|q| q.contains(&term)).unwrap_or_default()
    }
    /// The terminal of a block that belongs to this part of it.
    fn dco_term(&self, dco: usize, terms: &[usize]) -> Option<usize> {
        terms.iter().copied().find(|&q| self.dco(q) == Some(dco))
    }
    /// The constant wired to a terminal, if it is one.
    fn constant_into(&self, term: usize) -> Option<Value> {
        let t = self.t;
        let s = (0..t.all.len()).find(|&k| t.class(k) == 23 && t.list(k, TERMS).contains(&term))?;
        let from = t.list(s, TERMS).into_iter().find(|&q| !self.is_input(q))?;
        let d = self.dco(from).filter(|&d| t.class(d) == 19)?;
        let raw = t.data(d, CONSTANT);
        match &self.type_of(d)?.0 {
            Ty::Num(_) | Ty::Enum(..) if raw.is_empty() => Some(json!(0)),
            ty => constant(ty, raw).map(|v| v.0),
        }
    }
    fn formula(&mut self, at: Place, o: usize, id: &str, place: [f64; 2], terms: &[usize]) {
        let t = self.t;
        let code = t.field(o, CODE).and_then(|q| t.words(q).or_else(|| t.field(q, 3).map(|q| text(&t.all[q].data))));
        let mut rows: Vec<(f64, bool, String, String, usize)> = vec![];
        for &q in terms {
            let Some(d) = self.dco(q) else { continue };
            let name = t.field(d, NAME).and_then(|q| t.words(q).or_else(|| t.field(q, 3).map(|q| text(&t.all[q].data))));
            let ty = self.type_of(d).and_then(|t| wire_type(&t.0)).filter(|t| matches!(t.trim_matches(['[', ']']), "dbl" | "i32" | "bool"));
            let Some(name) = name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()) else { return self.missing(at, id, "Formula Node", place, terms) };
            rows.push((t.bounds(d, TERM_BOUNDS).map_or(0.0, |b| b[1]), self.is_input(q), name, ty.unwrap_or("dbl".into()), q));
        }
        let Some(code) = code else { return self.missing(at, id, "Formula Node", place, terms) };
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        let side = |input: bool| rows.iter().filter(move |r| r.1 == input);
        let list = |input: bool| side(input).map(|r| r.2.clone()).collect::<Vec<_>>();
        let b = t.bounds(o, BOUNDS).unwrap_or_default();
        let k = self.put(at, id, "formula_node", b[0], b[1], "", json!({ "code": code.replace("\r\n", "\n").replace('\r', "\n"), "ins": list(true), "outs": list(false), "types": side(false).map(|r| r.3.clone()).collect::<Vec<_>>() }));
        self.nodes[k]["w"] = json!(((b[2] - b[0]) * SCALE).round().max(160.0));
        self.nodes[k]["h"] = json!(((b[3] - b[1]) * SCALE).round().max(70.0));
        for input in [true, false] {
            let ends: Vec<usize> = side(input).map(|r| r.4).collect();
            for (k, q) in ends.into_iter().enumerate() {
                self.end(q, id, format!("{} {k}", if input { "in" } else { "out" }));
            }
        }
    }
    /// Compound Arithmetic: a row of blocks with two inputs, and what is turned round.
    fn compound(&mut self, at: Place, o: usize, id: &str, [x, y]: [f64; 2], terms: &[usize]) {
        let t = self.t;
        let (left, right) = self.sides(terms);
        let list = |k: i64| match k { 0 => Some(("add", "x+y", ("neg", "−x"))), 1 => Some(("mul", "x×y", ("recip", "1/x"))), 2 => Some(("and", "result", ("not", "not x"))), 3 => Some(("or", "result", ("not", "not x"))), 4 => Some(("xor", "result", ("not", "not x"))), _ => None };
        let (Some((kind, out, (other, turned))), true) = (list(t.flags(o) >> 16 & 7), left.len() > 1 && right.len() == 1) else { return self.missing(at, id, "Compound Arithmetic", [x, y], terms) };
        let inverted = |s: &Self, q: usize| s.t.flags(s.dco(q).unwrap()) & 0x01_0000 != 0;
        let step = 40.0;
        for (k, &q) in left.iter().enumerate() {
            let (node, port) = (format!("{id}s{}", k.max(1)), if k == 0 { "x" } else { "y" });
            if k > 0 {
                self.put(at, &node, kind, x + step * (k - 1) as f64, y + 8.0 * (k - 1) as f64, "", json!({}));
                if k > 1 { self.join(at, (&format!("{id}s{}", k - 1), out), (&node, "x")) }
            }
            if inverted(self, q) {
                let n = format!("{id}n{k}");
                self.put(at, &n, other, x - step, y + 24.0 * k as f64 - 12.0, "", json!({}));
                self.end(q, &n, "x");
                self.join(at, (&n, turned), (&node, port));
            } else {
                self.end(q, &node, port);
            }
        }
        let last = left.len() - 1;
        let node = format!("{id}s{last}");
        if inverted(self, right[0]) {
            let n = format!("{id}n");
            self.put(at, &n, other, x + step * last as f64, y + 8.0 * last as f64, "", json!({}));
            self.join(at, (&node, out), (&n, "x"));
            self.end(right[0], &n, turned);
        } else {
            self.end(right[0], &node, out);
        }
    }
    /// Joins what goes in to what comes out where a block only hands it on, and
    /// finds what each local variable stands for.
    fn finish(&mut self) {
        let into = |wires: &[Value], node: &str, port: &str| wires.iter().find(|w| w["to"]["node"] == node && w["to"]["port"].as_str().is_some_and(|p| p.trim_start_matches('=') == port)).map(|w| w["from"].clone());
        // Which cursor a Property Node means: the one that "Active Cursor" was
        // set to before it along the error wire, when that is a constant.
        let group = |id: &str| id.rfind('p').map(|k| id[..k].to_string());
        let text = |v: &Value| v.as_str().unwrap_or("").to_string();
        let before: HashMap<String, String> = self.wires.iter().filter(|w| w["from"]["port"] == ">error in" && self.pass.contains(w["to"]["node"].as_str().unwrap_or("")))
            .filter_map(|w| Some((text(&w["to"]["node"]).strip_suffix('e')?.to_string(), text(&w["from"]["node"]).strip_suffix('e')?.to_string()))).collect();
        let fixed: HashMap<String, i64> = self.nodes.iter().filter(|n| n["kind"] == "prop_set" && n["props"]["prop"] == "cursor").filter_map(|n| {
            let from = into(&self.wires, n["id"].as_str()?, "value")?;
            let c = self.nodes.iter().find(|q| q["id"] == from["node"] && q["kind"] == "num_const")?;
            Some((group(n["id"].as_str()?)?, c["props"]["value"].as_f64()? as i64))
        }).collect();
        if !fixed.is_empty() {
            for n in self.nodes.iter_mut().filter(|n| n["props"]["prop"].as_str().is_some_and(|p| p.starts_with("cursor_"))) {
                let Some(mut a) = n["id"].as_str().and_then(group) else { continue };
                for _ in 0..50 {
                    if let Some(k) = fixed.get(&a) { n["props"]["cursor"] = json!(k); break }
                    match before.get(&a) { Some(b) => a = b.clone(), None => break }
                }
            }
        }
        let cursors: HashMap<String, i64> = self.nodes.iter().filter(|n| n["props"]["prop"].as_str().is_some_and(|p| p.starts_with("cursor"))).fold(HashMap::new(), |mut m, n| {
            let most = m.entry(text(&n["props"]["of"])).or_insert(1);
            *most = (*most).max(n["props"]["cursor"].as_i64().unwrap_or(0) + 1).max(fixed.values().copied().max().unwrap_or(0) + 1);
            m
        });
        for n in self.nodes.iter_mut() {
            if let Some(k) = n["id"].as_str().and_then(|id| cursors.get(id)) { n["props"]["cursors"] = json!(k.clamp(&1, &8)) }
        }
        for k in 0..self.wires.len() {
            let mut from = self.wires[k]["from"].clone();
            for _ in 0..200 {
                let Some(port) = from["port"].as_str().and_then(|p| p.strip_prefix('>')) else { break };
                let node = from["node"].as_str().unwrap_or("").to_string();
                match into(&self.wires, &node, port.trim_start_matches('=')) { Some(f) => from = f, None => { from = Value::Null; break } }
            }
            self.wires[k]["from"] = from;
        }
        let pass = &self.pass;
        self.wires.retain(|w| !w["from"].is_null() && !w["from"]["port"].as_str().unwrap_or("").starts_with('>') && !w["to"]["port"].as_str().unwrap_or("").starts_with('=') && !pass.contains(w["to"]["node"].as_str().unwrap_or("")));
        if !self.refs.is_empty() {
            let touched: HashSet<&str> = self.wires.iter().flat_map(|w| [w["from"]["node"].as_str(), w["to"]["node"].as_str()]).flatten().collect();
            let gone: Vec<String> = self.refs.iter().filter(|r| !touched.contains(r.as_str())).cloned().collect();
            self.nodes.retain(|n| !gone.iter().any(|g| n["id"] == g.as_str()));
            self.outside.retain(|o| !gone.contains(&o.1));
        }
        if !self.mute.is_empty() {
            let used: HashSet<&str> = self.wires.iter().filter_map(|w| w["from"]["node"].as_str()).collect();
            self.nodes.retain(|n| !n["kind"].as_str().is_some_and(|k| k.ends_with("_const")) || used.contains(n["id"].as_str().unwrap_or("")));
        }
        let mut gone = false;
        for n in self.nodes.iter_mut().filter(|n| n["kind"] == "event") {
            let (mut seen, mut twice) = (HashSet::new(), false);
            for (k, f) in n["props"]["frames"].as_array_mut().into_iter().flatten().enumerate() {
                let words: Vec<String> = f.as_str().unwrap_or("").split(',').filter_map(|w| {
                    let w = match w.split_once(":@") {
                        None => w.to_string(),
                        Some((what, of)) => match of.parse().ok().and_then(|q: i64| self.on_panel.get(&q)) {
                            Some(id) => format!("{what}:{id}"),
                            None => { gone = true; return None }
                        }
                    };
                    let new = seen.insert(w.clone());
                    twice |= !new;
                    new.then_some(w)
                }).collect();
                *f = json!(if words.is_empty() { format!("user:LabVIEW frame {k}") } else { words.join(",") });
            }
            gone |= twice;
        }
        if gone { self.say("some frames of the Event Structure wait for a control that is not on the diagram. Click the frame's name and choose.".into()) }
        let plain = |s: &str| s.trim().to_lowercase();
        let known: Vec<(String, String)> = self.nodes.iter().filter(|n| n["panel"].is_object()).map(|n| (plain(n["label"].as_str().unwrap_or("")), n["id"].as_str().unwrap_or("").to_string())).collect();
        let (mut lost, mut switches) = (vec![], HashSet::new());
        for n in self.nodes.iter_mut().filter(|n| n["kind"].as_str().is_some_and(|k| k.starts_with("local_"))) {
            let name = n["props"]["called"].as_str().unwrap_or("").to_string();
            // A Property Node knew it by its number.
            if let Some(of) = n["props"]["of"].as_str().filter(|s| !s.is_empty()) {
                switches.insert(of.to_string());
                continue;
            }
            n["props"].as_object_mut().unwrap().remove("called");
            match known.iter().find(|k| k.0 == plain(&name)) {
                Some(k) => {
                    n["props"]["of"] = json!(k.1);
                    switches.insert(k.1.clone());
                }
                None => lost.push(name),
            }
        }
        // A button that springs back cannot be read in two places.
        for n in self.nodes.iter_mut().filter(|n| switches.contains(n["id"].as_str().unwrap_or("")) && n["props"]["action"] == "latch") {
            n["props"]["action"] = json!("switch");
        }
        lost.sort();
        lost.dedup();
        if !lost.is_empty() {
            self.say(format!("choose what these local variables stand for, by a right-click: {}.", lost.join(", ")));
        }
    }
    fn simple(&mut self, at: Place, id: &str, kind: &str, [x, y]: [f64; 2], ports: &[(usize, &str)]) {
        self.put(at, id, kind, x, y, "", json!({}));
        for (q, port) in ports {
            self.end(*q, id, *port);
        }
    }

    /// Bundle and Unbundle By Name: VIcraft goes by place, so all elements are
    /// taken out, and for Bundle put together again.
    fn by_name(&mut self, at: Place, o: usize, id: &str, place: [f64; 2], terms: &[usize]) {
        let t = self.t;
        // The cluster's two terminals share one object, which counts as an output.
        let mut cluster = vec![];
        let mut parts = vec![];
        let whole_one = t.object(o, 49);
        for &q in terms {
            if self.dco(q).is_some() && self.dco(q) == whole_one { cluster.push(q) } else if self.dco(q).is_some() { parts.push(q) }
        }
        let ty = whole_one.and_then(|d| self.type_of(d)).map(|t| t.0.clone());
        let places: Vec<i64> = parts.iter().map(|&q| whole(t.data(self.dco(q).unwrap(), ELEMENT))).collect();
        // A waveform is taken apart like a cluster of its start, its spacing and its samples.
        let ty = match ty { Some(Ty::Wave) => Some(Ty::Cluster(vec![("t0".into(), Ty::Time), ("dt".into(), Ty::Num(10)), ("Y".into(), Ty::Arr(1, Box::new(Ty::Num(10))))])), t => t };
        let Some(Ty::Cluster(list)) = ty else { return self.missing(at, id, "Cluster by name", place, terms) };
        // LabVIEW counts the elements through all clusters inside, each cluster before what it holds.
        fn count(list: &[(String, Ty)]) -> usize { list.iter().map(|q| 1 + if let Ty::Cluster(inner) = &q.1 { count(inner) } else { 0 }).sum() }
        fn way(list: &[(String, Ty)], k: usize) -> Option<Vec<usize>> {
            let mut at = 0;
            for (i, q) in list.iter().enumerate() {
                if at == k { return Some(vec![i]) }
                at += 1;
                if let Ty::Cluster(inner) = &q.1 {
                    let n = count(inner);
                    if k < at + n { return way(inner, k - at).map(|mut w| { w.insert(0, i); w }) }
                    at += n;
                }
            }
            None
        }
        fn inner<'a>(list: &'a [(String, Ty)], path: &[usize]) -> &'a [(String, Ty)] {
            path.iter().fold(list, |l, &i| if let Ty::Cluster(q) = &l[i].1 { q } else { &[] })
        }
        let ways: Option<Vec<Vec<usize>>> = places.iter().map(|&k| usize::try_from(k).ok().and_then(|k| way(&list, k))).collect();
        let n = list.len();
        let taking = parts.iter().all(|&q| t.flags(self.dco(q).unwrap()) & 1 == 1);
        // An error is taken apart by a block of its own; which place means which only holds for one level.
        if is_error(&Ty::Cluster(list.clone())) || ways.is_none() || cluster.is_empty() || (!taking && !cluster.iter().any(|&q| self.is_input(q))) {
            if taking && is_error(&Ty::Cluster(list.clone())) && places.iter().all(|&k| k == 0 || k == 2) {
                self.put(at, id, "error_status", place[0], place[1], "", json!({}));
                cluster.iter().for_each(|&q| self.end(q, id, "error in"));
                for (&q, &k) in parts.iter().zip(&places) {
                    self.end(q, id, if k == 0 { "error?" } else { "message" });
                }
                return;
            }
            return self.missing(at, id, if taking { "Unbundle By Name" } else { "Bundle By Name" }, place, terms);
        }
        let ways = ways.unwrap();
        let names: Vec<String> = ways.iter().map(|w| { let (last, before) = w.split_last().unwrap(); inner(&list, before)[*last].0.clone() }).collect();
        // One Unbundle for the cluster, and one more for each cluster inside that is gone into.
        let tag = |path: &[usize]| path.iter().map(|k| format!("_{k}")).collect::<String>();
        let join = |s: &mut Self, name: String, from: (String, String), to: (String, String)| s.wires.push(json!({ "id": name, "parent": at.parent, "frame": at.frame, "from": { "node": from.0, "port": from.1 }, "to": { "node": to.0, "port": to.1 } }));
        let mut open: Vec<Vec<usize>> = vec![vec![]];
        self.put(at, id, "unbundle", place[0], place[1], &names.join(", "), json!({ "n": n }));
        if !taking { self.put(at, &format!("{id}b"), "bundle", place[0] + 45.0, place[1], "", json!({ "n": n })); }
        for w in &ways {
            for d in 1..w.len() {
                let path = w[..d].to_vec();
                if open.contains(&path) { continue }
                let (up, size) = (tag(&path[..d - 1]), inner(&list, &path).len());
                let (u, b) = (format!("{id}u{}", tag(&path)), format!("{id}b{}", tag(&path)));
                self.put(at, &u, "unbundle", place[0], place[1] + 60.0 * open.len() as f64, "", json!({ "n": size }));
                join(self, format!("{u}i"), (if up.is_empty() { id.to_string() } else { format!("{id}u{up}") }, format!("element {}", path[d - 1])), (u.clone(), "cluster".into()));
                if !taking {
                    self.put(at, &b, "bundle", place[0] + 45.0, place[1] + 60.0 * open.len() as f64, "", json!({ "n": size }));
                    join(self, format!("{b}o"), (b.clone(), "cluster".into()), (format!("{id}b{up}"), format!("element {}", path[d - 1])));
                }
                open.push(path);
            }
        }
        let made = |path: &[usize], bundle: bool| if path.is_empty() { if bundle { format!("{id}b") } else { id.to_string() } } else { format!("{id}{}{}", if bundle { "b" } else { "u" }, tag(path)) };
        for &q in &cluster {
            if taking || self.is_input(q) { self.end(q, id, "cluster") } else { self.end(q, &made(&[], true), "cluster") }
        }
        for (&q, w) in parts.iter().zip(&ways) {
            let (last, before) = w.split_last().unwrap();
            self.end(q, &made(before, !taking), format!("element {last}"));
        }
        if taking { return }
        // What is not given goes through as it was.
        for path in &open {
            for k in 0..inner(&list, path).len() {
                let mut here = path.clone();
                here.push(k);
                let given = open.contains(&here) || ways.iter().zip(&parts).any(|(w, q)| *w == here && self.wired.contains(q));
                if !given { join(self, format!("{}k{k}", made(path, true)), (made(path, false), format!("element {k}")), (made(path, true), format!("element {k}"))); }
            }
        }
    }

    /// A VI of LabVIEW's library that VIcraft has a block for.
    fn from_library(&mut self, at: Place, id: &str, kind: &str, [x, y]: [f64; 2], mut found: Vec<(usize, &str)>) {
        let ty = |s: &Self, p: &str, found: &[(usize, &str)]| found.iter().find(|q| q.1 == p).and_then(|q| s.dco(q.0)).and_then(|d| s.type_of(d)).map(|t| t.0.clone());
        let is_text = |t: &Option<Ty>| matches!(t, Some(Ty::Str | Ty::Path));
        for (q, _) in found.iter().filter(|q| q.1.is_empty()) { self.mute.insert(*q); }
        found.retain(|q| !q.1.is_empty());
        if kind.is_empty() {
            self.pass.insert(id.to_string());
        } else {
            self.put(at, id, kind, x, y, "", json!({}));
        }
        let me = self.nodes.len().max(1) - 1;
        let words = matches!(ty(self, "rows", &found), Some(Ty::Arr(_, t)) if *t == Ty::Str);
        match kind {
            "file_config_read" if !is_text(&ty(self, "value", &found)) => found.iter_mut().filter(|q| q.1 == "value").for_each(|q| q.1 = "number"),
            "dlg_file" => {
                // Whether it opens or saves is hidden in LabVIEW's dialog.
                let what = found.iter().any(|q| q.1 == "name") as i32;
                self.nodes[me]["inputs"] = json!({ "what": what });
                self.say(format!("the File Dialog {}; change that at its input “what” if it is not right.", if what == 1 { "saves" } else { "opens a file" }));
            }
            "file_write_sheet" => self.nodes[me]["inputs"] = json!({ "delimiter": 2 }),
            _ => {}
        }
        if kind == "file_read_sheet" && words {
            let cells = format!("{id}c");
            self.nodes[me]["kind"] = json!("file_read");
            self.put(at, &cells, "sheet_cells", x + 50.0, y, "", json!({}));
            self.join(at, (id, "text"), (&cells, "text"));
            for &(q, _) in found.iter().filter(|q| q.1 == "rows") { self.end(q, &cells, "cells") }
            found.retain(|q| q.1 != "rows");
        } else if kind == "file_write_sheet" && words {
            let cells = format!("{id}c");
            self.nodes[me]["kind"] = json!("file_write");
            self.nodes[me]["inputs"] = json!({});
            self.put(at, &cells, "sheet_text", x - 50.0, y, "", json!({}));
            self.join(at, (&cells, "text"), (id, "text"));
            for &(q, _) in found.iter().filter(|q| q.1 == "rows") { self.end(q, &cells, "cells") }
            found.retain(|q| q.1 != "rows");
        }
        // Without a path LabVIEW asks for one.
        if kind.ends_with("_sheet") && !found.iter().any(|q| q.1 == "path") {
            let ask = format!("{id}d");
            self.put(at, &ask, "dlg_file", x - 60.0, y - 10.0, "", json!({}));
            self.nodes.last_mut().unwrap()["inputs"] = json!({ "what": (kind == "file_write_sheet") as i32 });
            self.join(at, (&ask, "path"), (id, "path"));
        }
        for (q, p) in found {
            // Settings are texts here.
            if kind.starts_with("file_config") && matches!(p, "value" | "default") && !is_text(&ty(self, p, &[(q, p)])) && self.is_input(q) {
                let words = format!("{id}n");
                self.put(at, &words, "str_format", x - 45.0, y + 10.0, "", json!({ "n": 1 }));
                self.nodes.last_mut().unwrap()["inputs"] = json!({ "format string": "%g" });
                self.end(q, &words, "input 0");
                self.join(at, (&words, "string"), (id, p));
            } else {
                self.end(q, id, p);
            }
        }
    }

    fn call(&mut self, at: Place, id: &str, name: &str, place: [f64; 2], terms: &[usize]) {
        let called = |s: &Self, q: usize| s.dco(q).and_then(|d| s.type_of(d)).map(|t| t.1.clone()).unwrap_or_default();
        if name == "Application Directory.vi" && terms.iter().filter(|q| self.wired.contains(q)).count() == 1 {
            self.put(at, id, "path_known", place[0], place[1], "", json!({}));
            self.nodes.last_mut().unwrap()["inputs"] = json!({ "which": 3 });
            for &q in terms { self.end(q, id, "path") }
            let s = "“Application Directory” is your Documents folder here; choose another at the block Known Folder.".to_string();
            return self.say(s);
        }
        // NI Vision and IMAQdx: a camera is the computer's own, and an image is a picture on a wire.
        let bare = name.trim_end_matches(".vi").replacen("Imaq ", "IMAQ ", 1);
        let bare = bare.as_str();
        let vision = match bare {
            "IMAQ Create" => Some("img_new"),
            "IMAQ Dispose" => Some("-"),
            "IMAQdx Grab" | "IMAQdx Grab2" | "IMAQdx Snap" | "IMAQdx Snap2" | "IMAQdx Get Image" | "IMAQdx Get Image2" => Some("img_live"),
            "IMAQdx Close Camera" => Some("img_live_close"),
            n if n.starts_with("IMAQdx Open Camera") || n.starts_with("IMAQdx Configure") || n.starts_with("IMAQdx Unconfigure") || n.starts_with("IMAQdx Start Acquisition") || n.starts_with("IMAQdx Stop Acquisition") => Some(""),
            n if n == "IMAQ Cast Image" || n.starts_with("IMAQ Overlay") || n == "IMAQ Clear Overlay" || n == "IMAQ Merge Overlay" || n.starts_with("IMAQ Learn Pattern") || n == "IMAQ Write String" => Some("="),
            "IMAQ Extract" | "IMAQ Extract 2" => Some("imaq_extract"),
            "IMAQ Find Edge" => Some("imaq_find_edge"),
            n if n.starts_with("IMAQ Match Pattern") => Some("imaq_match"),
            "IMAQ Lines Intersection" => Some("imaq_intersect"),
            n if n.starts_with("IMAQ Setup Learn Pattern") || n.starts_with("IMAQ Setup Match Pattern") => Some("str_const"),
            n if n.starts_with("IMAQ Write Image And Vision Info") || n.starts_with("IMAQ Write File") => Some("img_write"),
            "RGB to Color" => Some("rgb_to_color"),
            _ => None,
        };
        if let Some(kind) = vision {
            let used: Vec<usize> = terms.iter().copied().filter(|q| self.wired.contains(q)).collect();
            let ty = |s: &Self, q: usize| s.dco(q).and_then(|d| s.type_of(d)).map(|t| t.0.clone());
            let (errors, block) = (format!("{id}e"), !matches!(kind, "" | "-" | "="));
            if block {
                self.put(at, id, kind, place[0], place[1], "", if kind == "str_const" { json!({ "value": "" }) } else { json!({}) });
                if kind == "img_live" && !self.nodes.iter().any(|n| n["kind"] == "img_live" && n["id"] != id) {
                    self.say("the IMAQdx camera is this computer's camera here: the first one, unless you give Camera a name.".into());
                }
            } else {
                self.pass.insert(id.to_string());
                if kind == "=" && bare.contains("Overlay") && !self.overlays {
                    self.overlays = true;
                    self.say("IMAQ overlays are not drawn: the image goes through as it is. Draw On Image and Mark Places draw on a picture.".into());
                }
            }
            // Blocks without error terminals let the error go by.
            let aside = matches!(kind, "img_new" | "imaq_extract" | "imaq_find_edge" | "imaq_match" | "imaq_intersect" | "str_const" | "rgb_to_color");
            if aside { self.pass.insert(errors.clone()); }
            let mut image_in = false;
            // Of several images in, LabVIEW's last terminal is the source and the one before it the template.
            let pictures: Vec<usize> = terms.iter().rev().copied().filter(|&q| self.wired.contains(&q) && self.is_input(q) && ty(self, q) == Some(Ty::Image)).collect();
            for q in used {
                let (input, t, n) = (self.is_input(q), ty(self, q), called(self, q).to_lowercase());
                let port: Option<String> = match (&t, input) {
                    (Some(Ty::Cluster(_)), _) if t.as_ref().is_some_and(is_error) => Some(match (kind, input) {
                        (_, true) if aside || matches!(kind, "" | "-" | "=") => "error in".into(),
                        (_, false) if aside || matches!(kind, "" | "-" | "=") => ">error in".into(),
                        (_, true) => "error in".into(),
                        (_, false) => "error out".into(),
                    }),
                    (Some(Ty::Camera), true) if kind.is_empty() => Some("cam".into()),
                    (Some(Ty::Camera), false) if kind.is_empty() => Some(">cam".into()),
                    (Some(Ty::Image), false) => match kind { "img_new" | "img_live" => Some("image".into()), "=" => Some(">img".into()), "imaq_extract" | "imaq_find_edge" => Some("image out".into()), _ => None },
                    (Some(Ty::Image), true) if kind == "=" && !image_in => { image_in = true; Some("img".into()) }
                    (Some(Ty::Image), true) if matches!(kind, "imaq_extract" | "imaq_find_edge" | "imaq_match" | "img_write") && pictures.first() == Some(&q) => Some("image".into()),
                    (Some(Ty::Image), true) if kind == "imaq_match" && pictures.get(1) == Some(&q) => Some("template".into()),
                    (Some(Ty::Str), false) if kind == "str_const" => Some("value".into()),
                    // The picture as the bytes of a file: not made here.
                    (Some(Ty::Str), false) if kind == "=" && n == "filestring" => {
                        let text = format!("{id}s");
                        self.put(at, &text, "str_const", place[0], place[1] + 50.0, "", json!({ "value": "" }));
                        self.end(q, &text, "value");
                        self.say("IMAQ Write String gives no bytes here: use Write Image File to save a picture.".into());
                        continue;
                    }
                    (_, input) => match (kind, n.split(" (").next().unwrap_or(""), input) {
                        ("imaq_extract", "optional rectangle", true) => Some("rectangle".into()),
                        ("imaq_find_edge", "roi descriptor", true) => Some("roi".into()),
                        ("imaq_find_edge", "straight edges", false) => Some("straight edges".into()),
                        ("imaq_match", "matches", false) => Some("matches".into()),
                        ("imaq_match", "number of matches", false) => Some("number".into()),
                        ("imaq_match", "number of matches requested", true) => Some("number requested".into()),
                        ("imaq_match", "minimum match score", true) => Some("minimum score".into()),
                        ("imaq_intersect", l @ ("line 1" | "line 2"), true) => Some(l.into()),
                        ("imaq_intersect", "intersection point", false) => Some("point".into()),
                        ("imaq_intersect", "angle", false) => Some("angle".into()),
                        ("rgb_to_color", c @ ("r" | "g" | "b"), true) => Some(c.to_uppercase()),
                        ("rgb_to_color", "color", false) => Some("colour".into()),
                        ("img_write", "file path", true) => Some("path".into()),
                        ("img_live", b, false) if b.starts_with("buffer number") => Some("number".into()),
                        _ => None,
                    },
                };
                match port {
                    Some(p) if aside && p.ends_with("error in") => self.end(q, &errors, p),
                    Some(p) => self.end(q, id, p),
                    None => { self.mute.insert(q); }
                }
            }
            return;
        }
        // The Report Generation Toolkit's Excel blocks: read by VIcraft itself, without Excel.
        let excel = match name {
            "Create Report.vi" | "New Report.vi" => Some("xlsx_open"),
            "Excel Workbook Properties.vi" => Some("xlsx_info"),
            "Excel Get Worksheet.vi" => Some("xlsx_sheet"),
            "Excel Get Data.vi" => Some("xlsx_data"),
            "Excel Bring to Front.vi" | "Dispose Report.vi" | "Excel Quit.vi" => Some(""),
            _ => None,
        };
        if let Some(kind) = excel {
            let used: Vec<usize> = terms.iter().copied().filter(|q| self.wired.contains(q)).collect();
            let port = |s: &Self, q: usize| -> Option<&'static str> {
                let (n, input) = (called(s, q).to_lowercase(), s.is_input(q));
                Some(match (kind, n.as_str(), input) {
                    ("", n, true) if n.starts_with("report in") => "workbook",
                    ("", n, false) if n.starts_with("report out") => ">workbook",
                    ("", n, true) if n.starts_with("error in") => "error in",
                    ("", n, false) if n.starts_with("error out") => ">error in",
                    ("", _, true) => "",
                    ("xlsx_open", n, true) if n.starts_with("template") => "path",
                    ("xlsx_open", n, false) if n.starts_with("report out") => "workbook",
                    (_, n, true) if n.starts_with("report in") => "workbook",
                    (_, n, false) if n.starts_with("report out") => "workbook out",
                    (_, n, true) if n.starts_with("error in") => "error in",
                    (_, n, false) if n.starts_with("error out") => "error out",
                    ("xlsx_info", "worksheets count", false) => "sheets",
                    ("xlsx_info", "current worksheet name", false) => "sheet name",
                    ("xlsx_info", "worksheet names" | "worksheets names", false) => "names",
                    ("xlsx_sheet", n, true) if n.starts_with("worksheet index") => "sheet",
                    ("xlsx_data", "data", false) if s.dco(q).and_then(|d| s.type_of(d)).is_some_and(|t| matches!(&t.0, Ty::Arr(2, t) if **t == Ty::Str)) => "cells",
                    // Which kind of report, which kind of data, how its window stands.
                    ("xlsx_open", _, true) | ("xlsx_data", "data type", true) => "",
                    _ => return None,
                })
            };
            let found: Vec<(usize, Option<&str>)> = used.iter().map(|&q| (q, port(self, q))).collect();
            if found.iter().all(|q| q.1.is_some()) {
                if !kind.is_empty() && !self.nodes.iter().any(|n| n["kind"].as_str().is_some_and(|k| k.starts_with("xlsx_"))) {
                    self.say("Excel files are read by VIcraft itself: only .xlsx, and Excel is not opened.".into());
                }
                if kind.is_empty() { self.pass.insert(id.to_string()); } else { self.put(at, id, kind, place[0], place[1], "", json!({})); }
                for (q, p) in found {
                    if p == Some("") { self.mute.insert(q); } else { self.end(q, id, p.unwrap()) }
                }
                return;
            }
        }
        // A plotting toolkit: New, Line, the labels, the limits, View. Told by its terminals, as the names are common ones.
        let plot = match name {
            "New.vi" => Some(("plot_new", &[][..])),
            "Line.vi" => Some(("plot_line", &[("x data", "X"), ("y data", "Y")][..])),
            "XLabel.vi" => Some(("plot_xlabel", &[("label", "label")][..])),
            "YLabel.vi" => Some(("plot_ylabel", &[("label", "label")][..])),
            "Title.vi" => Some(("plot_title", &[("title", "title")][..])),
            "Limits.vi" => Some(("plot_limits", &[("x min", "x min"), ("x max", "x max"), ("y min", "y min"), ("y max", "y max")][..])),
            "Text.vi" => Some(("plot_text", &[("text", "text"), ("x position", "x"), ("y position", "y"), ("relative coordinates", "relative")][..])),
            "View.vi" | "Close.vi" => Some(("", &[][..])),
            _ => None,
        }.filter(|_| (self.shared.find)(name, self.from).is_none());
        if let Some((kind, ports)) = plot {
            let used: Vec<usize> = terms.iter().copied().filter(|q| self.wired.contains(q)).collect();
            let ty = |s: &Self, q: usize| s.dco(q).and_then(|d| s.type_of(d)).map(|t| t.0.clone());
            let port = |s: &Self, q: usize| -> Option<String> {
                let (n, input, t) = (called(s, q).to_lowercase(), s.is_input(q), ty(s, q));
                let n = n.split(" (").next().unwrap_or("").to_string();
                Some(match (n.as_str(), input, &t) {
                    ("error in", true, _) => "error in".into(),
                    ("error out", false, _) => ">error in".into(),
                    // The plot's number, in and out.
                    ("" | "plot id" | "plot", true, Some(Ty::Num(_))) => "plot".into(),
                    ("" | "plot id" | "plot", false, Some(Ty::Num(_))) | ("picture", false, _) => if kind.is_empty() { ">plot".into() } else { "plot out".into() },
                    // How a line or a title is to look, and what the picture is sized by: set at the graph.
                    (_, true, Some(Ty::Cluster(_) | Ty::Ref | Ty::Other) | None) => String::new(),
                    (n, true, _) => ports.iter().find(|p| p.0 == n)?.1.to_string(),
                    _ => return None,
                })
            };
            let found: Vec<(usize, Option<String>)> = used.iter().map(|&q| (q, port(self, q))).collect();
            let handles = found.iter().filter(|q| matches!(q.1.as_deref(), Some("plot" | "plot out" | ">plot"))).count();
            if found.iter().all(|q| q.1.is_some()) && handles > 0 {
                let errors = format!("{id}e");
                if kind.is_empty() { self.pass.insert(id.to_string()); } else { self.put(at, id, kind, place[0], place[1], "", json!({})); self.pass.insert(errors.clone()); }
                for (q, p) in found {
                    match p.as_deref() {
                        Some("") => { self.mute.insert(q); }
                        Some(p @ ("error in" | ">error in")) if !kind.is_empty() => self.end(q, &errors, p),
                        Some(p) => self.end(q, id, p),
                        None => {}
                    }
                }
                return;
            }
        }
        // Of BLAS: one array in, one number out.
        if name.starts_with("asum - ") {
            let used: Vec<usize> = terms.iter().copied().filter(|q| self.wired.contains(q)).collect();
            if used.iter().all(|&q| !self.is_input(q) || called(self, q) == "x") && used.iter().filter(|&&q| !self.is_input(q)).count() <= 1 {
                self.put(at, id, "array_abs_sum", place[0], place[1], "", json!({}));
                for q in used { self.end(q, id, if self.is_input(q) { "x" } else { "sum" }) }
                return;
            }
        }
        let spot = |s: &Self, q: usize| s.dco(q).map_or(-1, |d| whole(s.t.data(d, 189)));
        if let Some((kind, ports)) = library(name) {
            let used = terms.iter().filter(|q| self.wired.contains(q));
            let found: Vec<(usize, Option<&str>)> = used.map(|&q| (q, ports.iter().find(|p| p.0 == spot(self, q)).map(|p| p.1).or_else(|| (kind == "serial_open" && called(self, q).to_lowercase().starts_with("baud")).then_some("baud rate")))).collect();
            if kind == "serial_open" {
                return self.serial(at, id, place, &found);
            }
            if found.iter().all(|q| q.1.is_some()) {
                return self.from_library(at, id, kind, place, found.into_iter().map(|(q, p)| (q, p.unwrap())).collect());
            }
        }
        if let Some((kind, ports)) = by_words(name) {
            // The longest start that goes with it, and an exact one before all.
            let port = |s: &Self, q: usize| { let n = called(s, q).to_lowercase(); ports.iter().filter(|p| n == p.0 || p.0.len() > 1 && n.starts_with(p.0)).max_by_key(|p| p.0.len()).map(|p| p.1) };
            let found: Vec<(usize, Option<&str>)> = terms.iter().filter(|q| self.wired.contains(q)).map(|&q| (q, port(self, q))).collect();
            if !found.is_empty() && found.iter().all(|q| q.1.is_some()) {
                let mut found: Vec<(usize, &str)> = found.into_iter().map(|(q, p)| (q, p.unwrap())).collect();
                // The PID's settings come as clusters.
                for (what, parts) in [("gains", &["Kc", "Ti (min)", "Td (min)"][..]), ("range", &["output high", "output low"][..])] {
                    let Some(&(q, _)) = found.iter().find(|f| f.1 == what) else { continue };
                    let taken = format!("{id}{what}");
                    self.put(at, &taken, "unbundle", place[0] - 45.0, place[1] + if what == "range" { 40.0 } else { 0.0 }, "", json!({ "n": parts.len() }));
                    self.end(q, &taken, "cluster");
                    for (k, p) in parts.iter().enumerate() { self.join(at, (&taken, &format!("element {k}")), (id, p)) }
                    found.retain(|f| f.1 != what);
                }
                return self.from_library(at, id, kind, place, found);
            }
        }
        if let Some((bytes, path)) = (self.shared.find)(name, self.from) {
            if !self.shared.taken.contains_key(&path) {
                let key = format!("vi{}", self.shared.taken.len() + 1);
                // Put down first: a VI may be called from inside itself.
                self.shared.taken.insert(path.clone(), (key.clone(), vec![]));
                match part(&bytes, name.trim_end_matches(".vi"), &path, self.shared) {
                    Ok((v, ports)) => {
                        self.shared.subs.insert(key.clone(), v);
                        self.shared.taken.insert(path.clone(), (key, ports));
                    }
                    Err(e) => {
                        self.shared.taken.insert(path.clone(), (String::new(), vec![]));
                        self.shared.note(format!("{name}: {e}"));
                    }
                }
            }
            let (key, ports) = self.shared.taken[&path].clone();
            let used: Vec<usize> = terms.iter().copied().filter(|q| self.wired.contains(q)).collect();
            // By its place on the connector pane, as LabVIEW does; a file may hold no pane, then by name.
            let port = |s: &Self, q: usize| ports.iter().filter(|p| p.2 == s.is_input(q)).find(|p| p.3 == Some(spot(s, q))).or_else(|| ports.iter().find(|p| p.3.is_none() && !p.0.is_empty() && p.0 == called(s, q) && p.2 == s.is_input(q)));
            // A reference that the sub-VI has no more use for is not handed to it.
            let spare = |s: &Self, q: usize| s.is_input(q) && s.dco(q).and_then(|d| s.type_of(d)).is_none_or(|t| matches!(t.0, Ty::Ref | Ty::Other));
            let found: Option<Vec<String>> = used.iter().map(|&q| port(self, q).map(|p| p.1.clone()).or_else(|| spare(self, q).then(String::new))).collect();
            if let (false, Some(found)) = (key.is_empty(), found) {
                self.put(at, id, "subvi", place[0], place[1], "", json!({ "sub": key }));
                for (q, p) in used.into_iter().zip(found) {
                    if p.is_empty() { self.mute.insert(q); } else { self.end(q, id, p) }
                }
                return;
            }
        }
        self.missing(at, id, if name.is_empty() { "Sub-VI" } else { name }, place, terms);
    }

    /// A Property Node: one block of VIcraft's for each of its rows.
    fn property(&mut self, at: Place, o: usize, id: &str, place: [f64; 2], terms: &[usize]) {
        let t = self.t;
        let class = String::from_utf8_lossy(t.data(o, 165)).into_owned();
        let class = class.trim_end_matches(" (strict)").to_string();
        let rows: Vec<usize> = terms.iter().copied().filter(|&q| self.dco(q).is_some_and(|d| t.class(d) == 141)).collect();
        let others: Vec<usize> = terms.iter().copied().filter(|q| !rows.contains(q)).collect();
        let on = |s: &Self, q: usize| s.wired.contains(&q);
        // Which it belongs to: linked, or by a wire from a reference.
        let of = t.field(o, 52).and_then(|q| t.all[q].id).and_then(|k| self.on_panel.get(&(k as i64)).cloned());
        let by_wire = others.first().is_some_and(|&q| on(self, q));
        let path = |s: &Self, q: usize| -> (String, String) {
            let parts = s.dco(q).map(|d| t.list(d, 206)).unwrap_or_default();
            let names: Vec<String> = parts.iter().map(|&p| String::from_utf8_lossy(t.data(p, 530)).into_owned()).collect();
            // Before LabVIEW 2010 or so only the terminal's name says it.
            let own = s.dco(q).and_then(|d| s.type_of(d)).map(|t| t.1.clone()).unwrap_or_default();
            (if names.iter().all(String::is_empty) { own } else { names.join(".") }, parts.iter().map(|&p| whole(t.data(p, 531)).to_string()).collect::<Vec<_>>().join("."))
        };
        let read = |s: &Self, q: usize| !s.is_input(q);
        let errors = |s: &mut Self, id: &str| for &q in &others {
            if on(s, q) && s.dco(q).and_then(|d| s.type_of(d)).is_some_and(|t| is_error(&t.0)) { s.end(q, id, if s.is_input(q) { "error in" } else { "error out" }) }
        };
        if class == "DAQmx Timing" && rows.len() == 1 && path(self, rows[0]).1 == "4932" && read(self, rows[0]) {
            self.put(at, id, "daq_rate", place[0], place[1], "", json!({}));
            self.end(rows[0], id, "rate Hz");
            for &q in &others {
                if on(self, q) && self.dco(q).and_then(|d| self.type_of(d)).is_some_and(|t| t.0 == Ty::Task) { self.end(q, id, "task") }
            }
            return errors(self, id);
        }
        // VISA: how long it waits is said at the Read block, how much came has a block.
        let (names, codes): (Vec<_>, Vec<_>) = rows.iter().map(|&q| path(self, q)).unzip();
        // An image display's ROI is the region drawn on it; which tool draws it is VIcraft's own business.
        let passing = |s: &mut Self, id: &str| {
            s.pass.insert(id.to_string());
            for &q in &others {
                if !on(s, q) { continue }
                let t = s.dco(q).and_then(|d| s.type_of(d)).map(|t| t.0.clone());
                match (t.as_ref().is_some_and(is_error), s.is_input(q)) {
                    (true, true) => s.end(q, id, "error in"), (true, false) => s.end(q, id, ">error in"),
                    (false, true) => s.end(q, id, "ref"), (false, false) => s.end(q, id, ">ref"),
                }
            }
        };
        if class.starts_with("ImageControl") && rows.len() == 1 && names[0].trim_start_matches('=') == "ROI" && let Some(of) = of.clone().filter(|_| !by_wire) {
            let (q, turn) = (rows[0], format!("{id}c"));
            let wire = |s: &mut Self, from: (&str, &str), to: (&str, &str)| s.wires.push(json!({ "id": format!("{id}w"), "parent": at.parent, "frame": at.frame, "from": { "node": from.0, "port": from.1 }, "to": { "node": to.0, "port": to.1 } }));
            if read(self, q) {
                self.put(at, id, "prop_get", place[0], place[1], "", json!({ "of": of, "prop": "region" }));
                self.put(at, &turn, "imaq_roi", place[0] + 45.0, place[1], "", json!({}));
                wire(self, (id, "value"), (&turn, "region"));
                self.end(q, &turn, "roi");
            } else {
                self.put(at, &turn, "imaq_roi_region", place[0] - 45.0, place[1], "", json!({}));
                self.put(at, id, "prop_set", place[0], place[1], "", json!({ "of": of, "prop": "region" }));
                wire(self, (&turn, "region"), (id, "value"));
                self.end(q, &turn, "roi");
            }
            return errors(self, id);
        }
        if (class.starts_with("ImageControl") && names.iter().all(|n| n.contains("ROI Tool")) || class.starts_with("IMAQdx")) && rows.iter().all(|&q| !read(self, q)) {
            for &q in &rows { self.mute.insert(q); }
            return passing(self, id);
        }
        let port = |s: &mut Self, id: &str, to: &str| for &q in &others {
            if on(s, q) && s.dco(q).and_then(|d| s.type_of(d)).is_some_and(|t| t.0 == Ty::Visa) { s.end(q, id, if s.is_input(q) { "port" } else { to }) }
        };
        if class == "Instr" && rows.len() == 1 && (codes[0] == "1073676460" || names[0].contains("Bytes at Port")) && read(self, rows[0]) {
            self.put(at, id, "serial_waiting", place[0], place[1], "", json!({}));
            self.end(rows[0], id, "bytes");
            port(self, id, "port");
            return errors(self, id);
        }
        // The speed of a port that VISA Open gave: Configure Serial Port, here.
        let speed = |c: &str, n: &str| c == "1073676321" || n.contains("Baud");
        if class == "Instr" && !rows.is_empty() && rows.iter().all(|&q| !read(self, q)) && codes.iter().zip(&names).any(|(c, n)| speed(c, n)) {
            self.put(at, id, "serial_open", place[0], place[1], "", json!({}));
            self.nodes.last_mut().unwrap()["props"] = json!({ "port": "", "data": 8, "parity": "none", "stop": 1, "flow": "none" });
            let mut left = vec![];
            for ((&q, c), n) in rows.iter().zip(&codes).zip(&names) {
                if speed(c, n) { self.end(q, id, "baud rate"); continue }
                self.mute.insert(q);
                if c != "1073676314" && !n.contains("Timeout") { left.push(n.rsplit(':').next().unwrap_or(n).to_string()) }
            }
            if !left.is_empty() { self.say(format!("Configure Serial Port takes these from its right-click menu, not from a wire: {}.", left.join(", "))) }
            for &q in &others {
                if on(self, q) && self.dco(q).and_then(|d| self.type_of(d)).is_some_and(|t| t.0 == Ty::Visa) { self.end(q, id, if self.is_input(q) { "port name" } else { "port" }) }
            }
            return errors(self, id);
        }
        if class == "Instr" && !rows.is_empty() && rows.iter().zip(&codes).zip(&names).all(|((&q, c), n)| !read(self, q) && (c == "1073676314" || n.contains("Timeout"))) {
            self.say("the time a VISA block waits is an input of the Read block here; the Property Node that sets it was left out.".into());
            rows.iter().for_each(|&q| { self.mute.insert(q); });
            self.pass.extend([format!("{id}v"), format!("{id}e")]);
            port(self, &format!("{id}v"), ">port");
            for &q in &others {
                if on(self, q) && self.dco(q).and_then(|d| self.type_of(d)).is_some_and(|t| is_error(&t.0)) { self.end(q, &format!("{id}e"), if self.is_input(q) { "error in" } else { ">error in" }) }
            }
            return;
        }
        let known = |s: &Self, q: usize| -> Option<&'static str> {
            let (name, code) = path(s, q);
            if class.contains("Graph") {
                let n = name.trim_start_matches('=');
                if n == "Active Cursor" { return Some("cursor") }
                if n.starts_with("Cursor.") {
                    if n.ends_with("Cursor X") { return Some("cursor_x") }
                    if n.ends_with("Cursor Y") { return Some("cursor_y") }
                    if n.ends_with("Cursor Index") { return Some("cursor_index") }
                }
            }
            let name = if code.contains(|c: char| c.is_ascii_digit() && c != '0') || name.contains('.') || name.is_empty() { name } else { format!("={name}") };
            Some(match (code.as_str(), name.as_str()) {
                ("104013842" | "104093696" | "104099840" | "104032256" | "104016896", _) => "value",
                ("104013860" | "104032270" | "104093708", _) => "signal",
                ("104013824", _) => "visible",
                ("104013885", _) => "disabled",
                ("104013844", _) => "tip",
                (_, "=Value") => "value",
                (_, "=Visible") => "visible",
                (_, "=Disabled" | "=DisabledEnum") => "disabled",
                (_, "=Strings [4]") => "texts",
                (_, "=Item Names" | "=Strings[]") => "items",
                (_, "Blinking" | "=Blinking") => "blink",
                (_, "Label.Text" | "Caption.Text") => "label",
                ("104019972", _) => "texts",
                ("104099843" | "104056839" | "104035337", _) => "items",
                ("104078347.104001541", _) => "xmin",
                ("104078347.104001542", _) => "xmax",
                ("104078348.104001541" | "104075264.104001541" | "104072195.104001541", _) => "min",
                ("104078348.104001542" | "104075264.104001542" | "104072195.104001542", _) => "max",
                ("104078347.104007686.103995392", _) => "xlabel",
                ("104078348.104007686.103995392", _) => "ylabel",
                _ => return None,
            })
        };
        let all: Vec<_> = rows.iter().map(|&q| known(self, q)).collect();
        let linked = of.is_some() || t.field(o, 52).is_none();
        let Some(of) = of.filter(|_| !by_wire && !all.is_empty() && all.iter().all(Option::is_some)) else {
            let names: Vec<String> = rows.iter().map(|&q| path(self, q).0).filter(|n| !n.is_empty()).collect();
            return self.missing(at, id, &if names.is_empty() { "Property Node".to_string() } else { format!("Property Node: {class} {}{}", names.join(", "), if linked { "" } else { " (?)" }) }, place, terms);
        };
        for (k, (&q, what)) in rows.iter().zip(all).enumerate() {
            let (me, what) = (format!("{id}p{k}"), what.unwrap());
            let [x, y] = [place[0], place[1] + 28.0 * k as f64];
            if what == "value" || what == "signal" {
                if what == "signal" { self.say("a value put in with “Value (Signaling)” makes no event here.".into()) }
                self.put(at, &me, if read(self, q) { "local_read" } else { "local_write" }, x, y, "", json!({ "of": of }));
            } else {
                self.put(at, &me, if read(self, q) { "prop_get" } else { "prop_set" }, x, y, "", json!({ "of": of, "prop": what }));
            }
            self.end(q, &me, "value");
        }
        // An error goes past them.
        self.pass.insert(format!("{id}e"));
        for &q in &others {
            if on(self, q) && self.dco(q).and_then(|d| self.type_of(d)).is_some_and(|t| is_error(&t.0)) { self.end(q, &format!("{id}e"), if self.is_input(q) { "error in" } else { ">error in" }) }
        }
    }

    /// The blocks of NI-DAQmx. All of one name have their terminals in the same
    /// places, and the node says which of the many it is.
    fn daqmx(&mut self, at: Place, o: usize, id: &str, name: &str, place: [f64; 2], terms: &[usize]) -> bool {
        let t = self.t;
        let which = whole(t.data(o, 201));
        let what = name.trim_start_matches("DAQmx ").trim_end_matches(".vi");
        let ty = |s: &Self, k: usize| terms.get(k).and_then(|&q| s.dco(q)).and_then(|d| s.type_of(d)).map_or(Ty::Other, |t| t.0.clone());
        let on = |s: &Self, k: usize| terms.get(k).copied().filter(|q| s.wired.contains(q));
        // LabVIEW's own numbers: a constant becomes a choice.
        let (edges, modes, kinds) = ([10280, 10171], [10178, 10123], [10072, 10073, 10077, 10082, 10085, 10086, 10047, 10055]);
        let mut inputs = json!({});
        let mut say = vec![];
        let (kind, ports): (&str, Vec<(usize, &str)>) = match what {
            "Create Virtual Channel" => {
                if on(self, 0).is_some() { return false }
                if on(self, 3).is_some() { say.push("how an input is wired (differential or not) is left to the device") }
                let ends = vec![(1, "maximum"), (2, "minimum"), (5, "channels")];
                match which {
                    -1 | 0 | 0xff => { inputs = json!({ "minimum": -5, "maximum": 5 }); ("daq_ai", ends) }
                    2 => {
                        if on(self, 9).and_then(|q| self.constant_into(q)).is_some_and(|v| v != 10143 && v != 0) { say.push("a thermocouple is read in °C, whatever the unit was") }
                        inputs = json!({ "type": 0 });
                        ("daq_tc", [ends, vec![(13, "type")]].concat())
                    }
                    30 => ("daq_ao", ends),
                    33 => ("daq_di", vec![(5, "lines")]),
                    34 => ("daq_do", vec![(5, "lines")]),
                    _ => return false,
                }
            }
            "Timing" if matches!(which, -1 | 0 | 0xff) => {
                if on(self, 7).is_some() { say.push("the sample clock is the device’s own, not another source") }
                ("daq_timing", vec![(5, "rate Hz"), (2, "samples per channel"), (1, "sample mode")])
            }
            "Trigger" if which == 1 => ("daq_trigger", vec![(5, "source"), (7, "edge")]),
            "Read" => {
                let kind = match ty(self, 6) {
                    Ty::Num(9 | 10) => "daq_read",
                    Ty::Num(_) => "daq_read_count",
                    Ty::Bool(_) => "daq_read_bool",
                    Ty::Wave => "daq_read_wave",
                    Ty::Arr(1, t) if *t == Ty::Wave => "daq_read_waves",
                    Ty::Arr(1, t) if matches!(*t, Ty::Bool(_)) => "daq_read_bools",
                    Ty::Arr(1, t) if *t == Ty::Num(10) => if matches!(ty(self, 7), Ty::Num(_)) { "daq_read_samples" } else { "daq_read_all" },
                    Ty::Arr(2, t) if *t == Ty::Num(10) => "daq_read_table",
                    _ => return false,
                };
                let out = match kind { "daq_read" => "value", "daq_read_count" => "count", "daq_read_bool" => "line", "daq_read_bools" => "lines", "daq_read_all" => "values", "daq_read_wave" => "waveform", "daq_read_waves" => "waveforms", _ => "samples" };
                (kind, vec![(6, out), (7, "samples per channel"), (9, "timeout s")])
            }
            "Write" => {
                let (kind, port) = match ty(self, 7) {
                    Ty::Num(_) => ("daq_write", "value"),
                    Ty::Bool(_) => ("daq_write_bool", "line"),
                    Ty::Arr(1, t) if matches!(*t, Ty::Bool(_)) => ("daq_write_bools", "lines"),
                    Ty::Arr(1, t) if matches!(*t, Ty::Num(_)) => ("daq_write_samples", "samples"),
                    _ => return false,
                };
                if on(self, 10).is_some() { return false }
                (kind, vec![(7, port), (9, "timeout s")])
            }
            "Start Task" => ("daq_start", vec![]),
            "Stop Task" => ("daq_stop", vec![]),
            "Clear Task" => ("daq_clear", vec![]),
            "Wait Until Done" => ("daq_wait", vec![]),
            _ => return false,
        };
        // An output that VIcraft's block has not got.
        if kind == "daq_clear" && terms.iter().any(|&q| self.wired.contains(&q) && !self.is_input(q) && self.dco(q).and_then(|d| self.type_of(d)).is_some_and(|t| t.0 == Ty::Task)) { return false }
        self.put(at, id, kind, place[0], place[1], "", json!({}));
        let me = self.nodes.len() - 1;
        for (k, &q) in terms.iter().enumerate().filter(|q| self.wired.contains(q.1)).collect::<Vec<_>>() {
            let t = self.dco(q).and_then(|d| self.type_of(d)).map_or(Ty::Other, |t| t.0.clone());
            if t == Ty::Task {
                self.end(q, id, "task");
            } else if is_error(&t) {
                self.end(q, id, if self.is_input(q) { "error in" } else { "error out" });
            } else if let Some(p) = ports.iter().find(|p| p.0 == k).map(|p| p.1).or((kind == "daq_wait" && t == Ty::Num(10)).then_some("timeout s")) {
                let all: &[i64] = match p { "edge" => &edges, "sample mode" => &modes, "type" => &kinds, _ => &[] };
                match all.iter().position(|&n| self.constant_into(q).is_some_and(|v| v == n)) {
                    Some(k) => { inputs[p] = json!(k); self.mute.insert(q); }
                    None => self.end(q, id, p),
                }
            } else if self.is_input(q) {
                self.mute.insert(q);
            }
        }
        self.nodes[me]["inputs"] = inputs;
        for s in say { self.say(format!("{s}.")) }
        true
    }

    /// VISA Configure Serial Port. How the port is set up must be known before
    /// the program runs, but for its name and speed.
    fn serial(&mut self, at: Place, id: &str, place: [f64; 2], found: &[(usize, Option<&str>)]) {
        let mut props = json!({ "port": "", "data": 8, "parity": "none", "stop": 1, "flow": "none" });
        let mut left = vec![];
        self.put(at, id, "serial_open", place[0], place[1], "", json!({}));
        let me = self.nodes.len() - 1;
        for &(q, p) in found {
            let (ty, name) = self.dco(q).and_then(|d| self.type_of(d)).map(|t| (t.0.clone(), t.1.to_lowercase())).unwrap_or((Ty::Other, String::new()));
            if ty == Ty::Visa {
                self.end(q, id, if self.is_input(q) { "port name" } else { "port" });
            } else if let Some(p) = p {
                self.end(q, id, p);
            } else if self.is_input(q) {
                let v = self.constant_into(q).and_then(|v| v.as_f64());
                match (v.map(|v| v as i64), name.split([' ', '(']).next().unwrap_or("")) {
                    (Some(v @ 5..=8), "data") => props["data"] = json!(v),
                    (Some(v @ 0..=2), "parity") => props["parity"] = json!(["none", "odd", "even"][v as usize]),
                    (Some(v), "stop") => props["stop"] = json!(if v == 20 { 2 } else { 1 }),
                    (Some(v @ (0 | 1 | 2)), "flow") => props["flow"] = json!(["none", "software", "hardware"][v as usize]),
                    (_, "timeout" | "enable" | "termination") => {}
                    _ => left.push(name),
                }
                self.mute.insert(q);
            }
        }
        self.nodes[me]["props"] = props;
        if !left.is_empty() {
            self.say(format!("Configure Serial Port takes these from its right-click menu, not from a wire: {}.", left.join(", ")));
        }
    }

    /// While and For Loop, Case and Stacked Sequence.
    fn structure(&mut self, at: Place, o: usize, kind: &str) {
        let t = self.t;
        let id = format!("n{o}");
        let b = t.bounds(o, BOUNDS).unwrap_or_default();
        let diagrams = t.list(o, FRAMES);
        let k = self.put(at, &id, kind, b[0], b[1], "", json!({}));
        self.nodes[k]["w"] = json!(((b[2] - b[0]) * SCALE).round());
        self.nodes[k]["h"] = json!(((b[3] - b[1]) * SCALE).round());
        let outer: HashSet<usize> = t.list(o, TERMS).into_iter().collect();
        let mut tunnels = vec![];
        let mut selector = None;
        for &q in &outer {
            let Some(d) = self.dco(q) else { continue };
            let tb = t.bounds(d, TERM_BOUNDS).unwrap_or_default();
            let y = ((tb[1] + tb[3]) / 2.0 * SCALE).round();
            let out = t.flags(d) & 1 == 1;
            let tunnel = format!("t{d}");
            let inside = |s: &Self| t.list(d, TERMS).into_iter().filter(|q| !outer.contains(q)).filter(|&q| s.t.class(q) == 21).collect::<Vec<_>>();
            match t.class(d) {
                34 | 45 | 42 | 293 | 294 => {
                    // 1: one element each turn; 2: the arrays of all turns in one.
                    let mode = if t.class(d) == 34 && kind != "case" && kind != "event" { whole(t.data(d, TUNNEL_MODE)).max((t.object(d, INNER_TUNNEL).map_or(0, |q| t.flags(q)) & 0x40_0000 != 0 || t.flags(d) & 0x0100_0000 != 0) as i64) } else { 0 };
                    tunnels.push(json!({ "id": tunnel, "kind": if out { "out" } else { "in" }, "y": y, "index": mode == 1 || mode == 2 && !out, "join": mode == 2 && out }));
                    self.end(q, &id, format!("{tunnel}:{}", if out { "b" } else { "a" }));
                    for q in inside(self) {
                        self.end(q, &id, format!("{tunnel}:{}", if out { "a" } else { "b" }));
                    }
                }
                40 => {
                    let lefts = t.list(d, LEFT_SHIFTS);
                    tunnels.push(json!({ "id": tunnel, "kind": "shift", "y": y, "index": false, "more": lefts.len().saturating_sub(1) }));
                    self.end(q, &id, format!("{tunnel}:out"));
                    for q in inside(self) {
                        self.end(q, &id, format!("{tunnel}:put"));
                    }
                }
                39 => {
                    let Some(r) = t.object(d, RIGHT_SHIFT) else { continue };
                    let back = t.list(r, LEFT_SHIFTS).iter().position(|&l| l == d).unwrap_or(0);
                    let back = if back == 0 { String::new() } else { (back + 1).to_string() };
                    self.end(q, &id, format!("t{r}:init{back}"));
                    for q in inside(self) {
                        self.end(q, &id, format!("t{r}:get{back}"));
                    }
                }
                38 => {
                    self.end(q, &id, "N");
                    for q in inside(self) {
                        self.end(q, &id, "n");
                    }
                }
                // The dynamic event terminals of an Event Structure.
                215 => {}
                216 => self.end(q, &id, "timeout"),
                46 => {
                    self.end(q, &id, "?");
                    selector = Some(d);
                    // Used inside as well: VIcraft needs a tunnel of its own for that.
                    let used: Vec<usize> = inside(self).into_iter().filter(|q| self.wired.contains(q)).collect();
                    if !used.is_empty() {
                        tunnels.push(json!({ "id": tunnel, "kind": "in", "y": y + 24.0, "index": false }));
                        self.end(q, &id, format!("{tunnel}:a"));
                        used.into_iter().for_each(|q| self.end(q, &id, format!("{tunnel}:b")));
                    }
                }
                _ => {}
            }
        }
        // The turn's number, and what ends the loop.
        for (tag, port) in [(137, "i"), (415, "stop")] {
            if let Some(d) = t.object(o, tag) {
                // LabVIEW keeps which way the terminal is turned: stop if true, or continue if true.
                if port == "stop" && kind == "while" && t.flags(d) & 0x10000 == 0 { self.nodes[k]["props"]["go_on"] = json!(true) }
                for q in t.list(d, TERMS) {
                    if port == "stop" && kind == "for" {
                        if self.wired.contains(&q) {
                            self.say("a For Loop that can end early: VIcraft's has no stop terminal.".into());
                        }
                        continue;
                    }
                    self.end(q, &id, port);
                }
            }
        }
        // Not in the order of their numbers in the file, which follow no rule.
        tunnels.sort_by(|a, b| a["y"].as_f64().unwrap().total_cmp(&b["y"].as_f64().unwrap()).then(a["id"].as_str().cmp(&b["id"].as_str())));
        self.nodes[k]["tunnels"] = json!(tunnels);
        match kind {
            "case" => {
                let ty = selector.and_then(|d| self.type_of(d)).map(|t| t.0.clone());
                self.nodes[k]["props"]["frames"] = json!(self.labels(o, diagrams.len(), ty.as_ref()));
            }
            "event" => self.nodes[k]["props"]["frames"] = json!(self.events(o, &diagrams)),
            "sequence" => self.nodes[k]["props"]["frames"] = json!((0..diagrams.len()).map(|k| k.to_string()).collect::<Vec<_>>()),
            _ => {}
        }
        if diagrams.len() > 1 {
            self.nodes[k]["show"] = json!((whole(t.data(o, SHOWN)) as usize).min(diagrams.len() - 1));
        }
        let inner = [at.x + b[0] * SCALE, at.y + b[1] * SCALE];
        for (frame, &d) in diagrams.iter().enumerate() {
            self.diagram(Place { parent: Some(&id), frame, x: inner[0], y: inner[1] }, d);
        }
    }

    /// What each frame of an Event Structure is for. Controls go by "@" and the
    /// number of their object, until all of them are known: see `finish`.
    fn events(&mut self, o: usize, diagrams: &[usize]) -> Vec<String> {
        let t = self.t;
        let mut words: Vec<Vec<String>> = vec![vec![]; diagrams.len()];
        let Some(list) = t.field(o, EVENTS).map(|q| t.all[q].kids.clone()) else {
            // Before LabVIEW 2010 the file does not say. A frame with one control in it is most likely for that.
            for (k, &d) in diagrams.iter().enumerate() {
                let inside: Vec<i64> = t.list(d, NODES).into_iter().filter(|&n| t.class(n) == 29).flat_map(|n| t.list(n, TERMS)).filter(|&q| t.class(q) == 22 && !self.is_input(q))
                    .filter_map(|q| t.field(q, DCO).and_then(|q| t.all[q].id)).map(|q| q as i64).collect();
                words[k].push(match inside[..] { [one] => format!("change:@{one}"), _ => format!("user:LabVIEW frame {k}") });
            }
            self.say("an old LabVIEW saved the Event Structure without what its frames are for. Frames with one control in them now wait for its change; for the others click the frame's name and choose.".into());
            return words.iter().map(|w| w.join(",")).collect();
        };
        let mut none = vec![];
        for e in list {
            let v = |tag| t.field(e, tag).map_or(0, |q| whole(&t.all[q].data));
            let (frame, code, of) = (v(0) as usize, v(4) & 0xffff_ffff, v(6));
            let Some(w) = words.get_mut(frame) else { continue };
            // Those that ask before (with a “?”) come here as those that tell.
            let word = match (code, code & 0x7fff_ffff) {
                (0x4000_0001, _) => "timeout".to_string(),
                (0x4000_0002, _) => format!("change:@{of}"),
                (_, low) => match event_name(code, low) {
                    (_, Some(name)) if of > 0 => format!("{name}:@{of}"),
                    (_, Some(name @ ("focus" | "blur"))) => format!("user:{name}"),
                    (_, Some(name)) => format!("{name}:*"),
                    (title, None) => {
                        none.push(title.clone());
                        format!("user:{title}")
                    }
                }
            };
            if code & 0x8000_0000 != 0 && !word.starts_with("user:") { none.push(format!("{} (the event comes, but cannot be discarded)", event_name(code, code & 0x7fff_ffff).0)) }
            if !w.contains(&word) { w.push(word) }
        }
        for (k, w) in words.iter_mut().enumerate() {
            if w.is_empty() { w.push(format!("user:LabVIEW frame {k}")) }
        }
        if !none.is_empty() {
            none.sort();
            none.dedup();
            self.say(format!("events VIcraft has not got: {}. Their frames are there, and wait for a user event of that name.", none.join(", ")));
        }
        words.iter().map(|w| w.join(",")).collect()
    }

    /// The Event Data Node: what the event tells.
    fn event_data(&mut self, at: Place, o: usize, id: &str, place: [f64; 2], terms: &[usize]) {
        let t = self.t;
        let (Some(parent), frame) = (at.parent, at.frame) else { return };
        let whole_one = t.object(o, 49);
        let Some(Ty::Cluster(list)) = whole_one.and_then(|d| self.type_of(d)).map(|t| t.0.clone()) else { return self.missing(at, id, "Event Data Node", place, terms) };
        let label = self.nodes.iter().find(|n| n["id"] == parent).and_then(|n| n["props"]["frames"][frame].as_str()).unwrap_or("").to_string();
        let change = label.split(',').all(|w| w.starts_with("change:"));
        let gives: Vec<String> = crate::model::gives(&label).into_iter().map(|g| g.0).collect();
        let mut lost = vec![];
        let used: Vec<usize> = terms.iter().copied().filter(|q| self.wired.contains(q)).collect();
        for q in used {
            let Some(d) = self.dco(q).filter(|&d| Some(d) != whole_one) else { continue };
            let k = whole(t.data(d, ELEMENT)) as usize;
            let n = list.len();
            let name = list.get(k).map_or("", |q| q.0.as_str());
            let port = match (k, name) {
                (2, _) => Some("time".to_string()),
                (_, "NewVal") if change => Some(format!("new:{frame}")),
                (_, "OldVal") if change => Some(format!("old:{frame}")),
                _ if change && k >= 4 && k + 1 == n => Some(format!("new:{frame}")),
                _ if change && k >= 4 && k + 2 == n => Some(format!("old:{frame}")),
                (_, "Button") if gives.iter().any(|g| g == "button") => Some(format!("button:{frame}")),
                (_, "Char") if gives.iter().any(|g| g == "code") => Some(format!("code:{frame}")),
                _ => None,
            };
            match port {
                Some(p) if self.is_input(q) => { self.mute.insert(q); lost.push(p) }
                Some(p) => self.end(q, parent, p),
                None => lost.push(if name.is_empty() { format!("element {k}") } else { name.to_string() }),
            }
            if !self.ends.contains_key(&q) { self.mute.insert(q); }
        }
        if !lost.is_empty() { self.say(format!("what an event tells was left out: {}.", lost.join(", "))) }
    }

    fn labels(&self, o: usize, count: usize, ty: Option<&Ty>) -> Vec<String> {
        let t = self.t;
        let mut words = vec![vec![]; count];
        let strings: Vec<String> = t.field(o, STRINGS).map_or(vec![], |q| t.all[q].kids.iter().map(|&q| text(&t.all[q].data)).collect());
        for r in t.field(o, RANGES).map_or(vec![], |q| t.all[q].kids.clone()) {
            let v = |tag| t.field(r, tag).map_or(0, |q| match &t.all[q].data[..] { d @ [_, _, _, _] => whole(d) as i32 as i64, d => whole(d) });
            let (a, b, to) = (v(0), v(1), v(4) as usize);
            let Some(list) = words.get_mut(to) else { continue };
            list.push(match ty {
                Some(Ty::Bool(_)) | None if count == 2 => if to == 0 { "False" } else { "True" }.to_string(),
                Some(q) if is_error(q) => if to == 0 { "No Error" } else { "Error" }.into(),
                Some(Ty::Str) => format!("\"{}\"", strings.get(a as usize).map_or("", |s| s)),
                _ if a == b => a.to_string(),
                _ => format!("{}..{}", if a <= i32::MIN as i64 { String::new() } else { a.to_string() }, if b >= i32::MAX as i64 { String::new() } else { b.to_string() }),
            });
        }
        // Old files leave out what is as usual: False first, then True.
        if count == 2 && words.iter().all(|w| w.is_empty()) && ty.is_none_or(|q| is_error(q) || matches!(q, Ty::Bool(_))) {
            let error = ty.is_some_and(is_error);
            words = [["No Error", "False"], ["Error", "True"]].map(|w| vec![w[!error as usize].to_string()]).to_vec();
        }
        let plain = matches!(ty, Some(Ty::Bool(_))) || ty.is_some_and(is_error);
        let default = match t.data(o, DEFAULT_CASE) { [] => 0, [q] => *q as i8 as i64, d => whole(d) };
        words.iter_mut().enumerate().map(|(k, list)| {
            list.dedup();
            if !plain && !(ty.is_none() && count == 2) && (k as i64 == default || default < 0 && k == 0) {
                list.push("Default".into());
            }
            list.join(", ")
        }).collect()
    }

    fn diagram(&mut self, at: Place, d: usize) {
        let t = self.t;
        let mut seen = HashSet::new();
        for o in [t.list(d, NODES), t.list(d, LAYERS)].concat() {
            if !seen.insert(o) {
                continue;
            }
            match t.class(o) {
                29 => for q in t.list(o, TERMS) {
                    if t.class(q) == 22 {
                        self.control(at, q);
                    } else if let Some(c) = self.dco(q).filter(|&c| t.class(c) == 19) {
                        self.constant(at, q, c);
                    } else if let (Some(c), Some(parent)) = (self.dco(q), at.parent) {
                        match t.class(c) {
                            // Old files keep a loop's stop terminal here.
                            37 if !self.ends.contains_key(&q) => self.end(q, parent, "stop"),
                            // A sequence local carries a value to later frames: a shift register here.
                            43 if self.wired.contains(&q) => {
                                self.end(q, parent, format!("t{c}:{}", if self.is_input(q) { "put" } else { "get" }));
                                let shell = self.nodes.iter_mut().rfind(|n| n["id"] == parent).and_then(|n| n["tunnels"].as_array_mut());
                                if let Some(all) = shell && !all.iter().any(|q| q["id"] == format!("t{c}")) {
                                    let y = all.iter().filter_map(|q| q["y"].as_f64()).fold(0.0, f64::max) + 24.0;
                                    all.push(json!({ "id": format!("t{c}"), "kind": "shift", "y": y, "index": false }));
                                }
                            }
                            _ => {}
                        }
                    }
                },
                21 | 22 | 23 | 24 | 10 | 0 => {}
                33 => self.structure(at, o, "while"),
                32 => self.structure(at, o, "for"),
                44 => self.structure(at, o, "case"),
                213 => self.structure(at, o, "event"),
                41 => self.structure(at, o, "sequence"),
                // The frames of a flat sequence stand here as well.
                289 => {}
                202 => {
                    // A flat sequence: its frames side by side, each waiting for the one before.
                    let b = t.bounds(o, BOUNDS).unwrap_or_default();
                    let inside = Place { x: at.x + b[0] * SCALE, y: at.y + b[1] * SCALE, ..at };
                    let frames = t.list(o, FLAT_FRAMES);
                    for &f in &frames {
                        self.structure(inside, f, "sequence");
                    }
                    for (k, q) in frames.windows(2).enumerate() {
                        let (a, b) = (format!("n{}", q[0]), format!("n{}", q[1]));
                        let done = format!("{a}done");
                        let tall = |s: &Self, id: &str| s.nodes.iter().find(|n| n["id"] == id).map_or((0.0, 0.0, 0.0, 0.0), |n| (n["x"].as_f64().unwrap_or(0.0), n["y"].as_f64().unwrap_or(0.0), n["w"].as_f64().unwrap_or(0.0), n["h"].as_f64().unwrap_or(0.0)));
                        let r = tall(self, &a);
                        self.nodes.push(json!({ "id": done, "kind": "bool_const", "x": r.0 + r.2 - 60.0, "y": r.1 + r.3 - 40.0, "parent": a, "frame": 0, "label": "", "props": { "value": true }, "inputs": {} }));
                        for (id, kind) in [(&a, "out"), (&b, "in")] {
                            if let Some(n) = self.nodes.iter_mut().find(|n| n["id"] == id.as_str()) {
                                n.get_mut("tunnels").and_then(Value::as_array_mut).into_iter().for_each(|l| l.push(json!({ "id": format!("order{k}{kind}"), "kind": kind, "y": r.3 - 24.0, "index": false })));
                            }
                        }
                        self.wires.push(json!({ "id": format!("{done}w"), "parent": a, "frame": 0, "from": { "node": done, "port": "value" }, "to": { "node": a, "port": format!("order{k}out:a") } }));
                        self.join(at, (&a, &format!("order{k}out:b")), (&b, &format!("order{k}in:a")));
                    }
                }
                class => {
                    if t.field(o, FRAMES).is_some()  {
                        let title = match class { 261 => "Timed Structure", 205 => "Diagram Disable Structure", 333 => "In Place Element Structure", _ => "Structure" };
                        self.say(format!("the {title} was not taken over, nor what is inside it."));
                        let [x, y, ..] = t.bounds(o, BOUNDS).unwrap_or_default();
                        self.missing(at, &format!("n{o}"), title, [x, y], &t.list(o, TERMS));
                    } else if t.field(o, TERMS).is_some() {
                        self.block(at, o);
                    }
                }
            }
        }
        for s in t.list(d, SIGNALS) {
            let mut terms = t.list(s, TERMS);
            terms.retain(|q| !self.mute.contains(q));
            let Some(&from) = terms.iter().find(|&&q| !self.is_input(q)) else { continue };
            let Some((node, port)) = self.ends.get(&from).and_then(|e| e.first()).cloned() else {
                self.lost += terms.len().saturating_sub(1);
                continue;
            };
            for &q in terms.iter().filter(|&&q| q != from) {
                let to = self.ends.get(&q).cloned().unwrap_or_default();
                self.lost += to.is_empty() as usize;
                for (k, (n, p)) in to.into_iter().enumerate() {
                    // LabVIEW takes an error where a Boolean belongs.
                    let error = |s: &Self, q: usize| s.dco(q).and_then(|d| s.type_of(d)).is_some_and(|t| is_error(&t.0));
                    if (error(self, from) || error(self, q)) && self.nodes.iter().any(|b| b["id"] == n.as_str() && match b["kind"].as_str().unwrap_or("") { "while" => p == "stop", "or" | "and" | "not" | "nor" | "nand" | "xor" => true, "select" => p == "s", _ => false }) {
                        let id = format!("e{s}_{q}_{k}");
                        let spot = self.nodes.iter().find(|b| b["id"] == node.as_str()).map_or((at.x, at.y), |b| (b["x"].as_f64().unwrap_or(0.0) + 60.0, b["y"].as_f64().unwrap_or(0.0) + 60.0));
                        let spot = if at.parent == Some(node.as_str()) { (at.x + 40.0, at.y + 40.0) } else { spot };
                        self.nodes.push(json!({ "id": id, "kind": "error_status", "x": spot.0, "y": spot.1, "parent": at.parent, "frame": at.frame, "label": "", "props": {}, "inputs": {} }));
                        self.wires.push(json!({ "id": format!("w{s}_{q}_{k}"), "parent": at.parent, "frame": at.frame, "from": { "node": node, "port": port }, "to": { "node": id, "port": "error in" } }));
                        self.wires.push(json!({ "id": format!("w{s}_{q}_{k}b"), "parent": at.parent, "frame": at.frame, "from": { "node": id, "port": "error?" }, "to": { "node": n, "port": p } }));
                        continue;
                    }
                    self.wires.push(json!({ "id": format!("w{s}_{q}_{k}"), "parent": at.parent, "frame": at.frame, "from": { "node": node, "port": port }, "to": { "node": n, "port": p } }));
                }
            }
        }
    }

    /// Outputs of a case that some frame leaves unwired give the default there.
    fn defaults(&mut self) {
        let fed: HashSet<(String, String, u64)> = self.wires.iter().map(|w| (w["to"]["node"].as_str().unwrap().into(), w["to"]["port"].as_str().unwrap().into(), w["frame"].as_u64().unwrap())).collect();
        for n in self.nodes.iter_mut().filter(|n| n["kind"] == "case" || n["kind"] == "event") {
            let (id, count) = (n["id"].as_str().unwrap().to_string(), n["props"]["frames"].as_array().map_or(0, Vec::len));
            for q in n["tunnels"].as_array_mut().unwrap().iter_mut().filter(|q| q["kind"] == "out") {
                let port = format!("{}:a", q["id"].as_str().unwrap());
                if (0..count).any(|f| !fed.contains(&(id.clone(), port.clone(), f as u64))) {
                    q["default"] = json!(true);
                }
            }
        }
    }
    /// The front panel starts at its top left, and nothing lies on anything.
    fn settle(&mut self) {
        let mut on: Vec<usize> = (0..self.nodes.len()).filter(|&k| self.nodes[k]["panel"].is_object()).collect();
        let v = |n: &Value, f: &str| n["panel"][f].as_f64().unwrap();
        let low = |f: &str| on.iter().map(|&k| v(&self.nodes[k], f)).fold(f64::MAX, f64::min);
        let (x0, y0) = (low("x"), low("y"));
        on.sort_by(|&a, &b| (v(&self.nodes[a], "y"), v(&self.nodes[a], "x")).partial_cmp(&(v(&self.nodes[b], "y"), v(&self.nodes[b], "x"))).unwrap());
        let mut placed: Vec<[f64; 4]> = vec![];
        for k in on {
            let p = &self.nodes[k];
            let (x, mut y, w, h) = (v(p, "x") - x0 + 20.0, v(p, "y") - y0 + 20.0, v(p, "w"), v(p, "h"));
            while let Some(q) = placed.iter().find(|q| x < q[2] && x + w > q[0] && y < q[3] && y + h > q[1]) {
                y = q[3] + 10.0;
            }
            placed.push([x, y, x + w, y + h]);
            self.nodes[k]["panel"]["x"] = json!(x);
            self.nodes[k]["panel"]["y"] = json!(y);
        }
    }
}

/// Where on the connector pane a control or an indicator is.
fn pane(p: &Tree, id: i32) -> Option<i64> {
    let list = p.field((0..p.all.len()).find(|&k| p.class(k) == 127)?, 42)?;
    let mut at = -1;
    p.all[list].kids.iter().find_map(|&k| {
        at = p.all[k].place.map_or(at + 1, i64::from);
        (p.all[p.field(k, 0)?].id? == id).then_some(at)
    })
}
/// The names of the VIs that a diagram calls, by the number of each block. A list of
/// links: "IUVI" (or "PUPV", for one that comes in several kinds), names, a path, and
/// after a count the blocks, before the next path.
fn called(d: &[u8]) -> HashMap<i32, String> {
    let start = |at: usize| {
        let word = d.get(at..at + 4)?;
        if !word.iter().all(u8::is_ascii_uppercase) || word == b"PTH0" { return None }
        let zeros = d[at + 4..].iter().take(10).take_while(|&&q| q == 0).count();
        let (count, mut p) = (*d.get(at + 4 + zeros)? as usize, at + 5 + zeros);
        if !(3..10).contains(&zeros) || !(1..5).contains(&count) { return None }
        let mut name = &d[..0];
        for _ in 0..count {
            let n = *d.get(p)? as usize;
            name = d.get(p + 1..p + 1 + n).filter(|q| n > 2 && q.iter().all(|&c| c >= 32))?;
            p += 1 + n;
        }
        Some((word, text(name), p))
    };
    let all: Vec<(usize, (&[u8], String, usize))> = (0..d.len()).filter_map(|k| Some((k, start(k)?))).collect();
    let mut out: HashMap<i32, String> = HashMap::new();
    for (k, (_, (word, name, from))) in all.iter().enumerate() {
        if !matches!(*word, b"IUVI" | b"PUPV") { continue }
        let end = all.get(k + 1).map_or(d.len(), |q| q.0);
        for e in (*from..end).filter(|&e| d[e..].starts_with(b"PTH0")) {
            let Some(n) = (1..(e - from) / 4).find(|&n| u32_at(d, e - 4 * n - 4) == Some(n)) else { continue };
            for q in 0..n {
                let id = u32_at(d, e - 4 * n + 4 * q).unwrap_or(0) as i32;
                if *word == b"IUVI" { out.insert(id, name.clone()); } else { out.entry(id).or_insert_with(|| name.clone()); }
            }
        }
    }
    out
}

/// One VI, and its terminals: name, node, whether it is a control.
fn part(bytes: &[u8], name: &str, path: &Path, shared: &mut Shared) -> Result<(Value, Vec<Terminal>), String> {
    let s = sections(bytes).ok_or("this is not a LabVIEW VI, or it is damaged.")?;
    let get = |n: &str| s.get(&(n.to_string(), 0)).copied();
    let read = |n: &str| get(n).and_then(unpack).and_then(|d| Tree::read(&d));
    let Some(diagram) = read("BDHb") else {
        return Err(if get("BDHP").is_some() || get("BDHc").is_some() { "it was saved by a version of LabVIEW whose diagrams VIcraft cannot read yet. Save it again from LabVIEW 8.6 to 2023." } else if get("BDHb").is_some() { "its block diagram could not be read." } else { "it was saved without its block diagram, so there is nothing to open." }.into());
    };
    let panel = read("FPHb");
    let types = get("VCTP").and_then(unpack).and_then(|d| Types::read(&d, get("DTHP").unwrap_or(&[])))
        // LabVIEW 8 keeps the diagram's types in a list of their own, counted from 1.
        .or_else(|| get("DTHP").filter(|_| get("VCTP").is_none()).and_then(|d| Types::read(d, &[])).map(|t| Types { shift: 1, ..t }));
    if types.is_none() {
        shared.note(format!("{name}: it was saved by an old LabVIEW, so some types are guessed. Look at the numbers and names."));
    }
    let root = (0..diagram.all.len()).find(|&k| diagram.all[k].tag == ROOT && diagram.class(k) == 27).ok_or("it has no block diagram.")?;
    let wired = (0..diagram.all.len()).filter(|&k| diagram.class(k) == 23).flat_map(|k| diagram.list(k, TERMS)).collect();
    let fed = (0..diagram.all.len()).filter(|&k| diagram.class(k) == 23).map(|k| diagram.list(k, TERMS)).filter(|q| !q.iter().any(|&q| diagram.flags(q) & INPUT != 0)).flat_map(|q| q.into_iter().skip(1)).collect();
    let mut i = Import { fed, t: &diagram, panel: panel.as_ref(), types: types.as_ref(), name, shared, from: path, nodes: vec![], wires: vec![], ends: HashMap::new(), wired, shown: HashSet::new(), on_panel: HashMap::new(), called: get("LIbd").map(called).unwrap_or_default(), lost: 0, pass: HashSet::new(), mute: HashSet::new(), refs: vec![], overlays: false, outside: vec![] };
    i.panel_names();
    i.diagram(Place { parent: None, frame: 0, x: 40.0, y: 40.0 }, root);
    if i.lost > 0 {
        i.say(format!("{} wire{} could not be taken over.", i.lost, if i.lost == 1 { "" } else { "s" }));
    }
    i.finish();
    i.defaults();
    i.settle();
    let (mut nodes, mut wires, ports) = (i.nodes, i.wires, i.outside);
    turned(&mut nodes, &mut wires);
    Ok((json!({ "name": name, "nodes": nodes, "wires": wires }), ports))
}

/// A VI as a VIcraft program, and what the user should know about it.
pub fn open(bytes: &[u8], name: &str, path: &Path, find: Find) -> Result<Value, String> {
    // A VI may hold what nobody has foreseen: that must not take the program down.
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| read(bytes, name, path, find))).unwrap_or(Err("something in it could not be read.".into()))
}
fn read(bytes: &[u8], name: &str, path: &Path, find: Find) -> Result<Value, String> {
    let mut shared = Shared { find, subs: Map::new(), taken: HashMap::from([(path.to_path_buf(), (String::new(), vec![]))]), notes: vec![], missing: vec![], idle: vec![] };
    let (mut v, _) = part(bytes, name, path, &mut shared)?;
    for p in shared.subs.values_mut() {
        p.as_object_mut().unwrap().remove("sign");
    }
    v["format"] = json!("vicraft");
    v["version"] = json!(1);
    v["subs"] = json!(shared.subs);
    let mut notes = vec![];
    if !shared.missing.is_empty() {
        notes.push(format!("Not in VIcraft, so they stand empty with their wires, to be replaced or filled in before it can run: {}.", shared.missing.join(", ")));
    }
    if !shared.idle.is_empty() {
        notes.push(format!("Not in VIcraft, and left empty; it runs without: {}.", shared.idle.join(", ")));
    }
    notes.extend(shared.notes);
    Ok(json!({ "program": v, "notes": notes }))
}

/// LabVIEW's intensity graph counts the first index along X, VIcraft's along Y.
fn turned(nodes: &mut Vec<Value>, wires: &mut Vec<Value>) {
    let mut more = vec![];
    for n in nodes.iter().filter(|n| n["kind"] == "intensity_graph") {
        let Some(k) = wires.iter().position(|w| w["to"]["node"] == n["id"]) else { continue };
        let from = wires[k]["from"].clone();
        let is_turned = nodes.iter().any(|q| q["id"] == from["node"] && q["kind"] == "table_transpose");
        let alone = wires.iter().filter(|w| w["from"]["node"] == from["node"]).count() == 1;
        let before = wires.iter().find(|w| w["to"]["node"] == from["node"]).map(|w| w["from"].clone());
        if let (true, true, Some(before)) = (is_turned, alone, before) {
            wires.retain(|w| w["to"]["node"] != from["node"]);
            if let Some(w) = wires.iter_mut().find(|w| w["to"]["node"] == n["id"]) { w["from"] = before }
            more.push(json!({ "gone": from["node"] }));
        } else {
            let id = format!("{}_turned", n["id"].as_str().unwrap_or(""));
            wires[k]["to"] = json!({ "node": id, "port": "table" });
            wires.push(json!({ "id": format!("{id}w"), "parent": n["parent"], "frame": n["frame"], "from": { "node": id, "port": "transposed" }, "to": { "node": n["id"], "port": "value" } }));
            more.push(json!({ "id": id, "kind": "table_transpose", "label": "", "parent": n["parent"], "frame": n["frame"], "x": n["x"].as_f64().unwrap_or(0.0) - 70.0, "y": n["y"], "props": {}, "inputs": {} }));
        }
    }
    nodes.retain(|n| !more.iter().any(|m| m["gone"] == n["id"]));
    nodes.extend(more.into_iter().filter(|m| m["gone"].is_null()));
}

/// Looks for a sub-VI beside the one that calls it: in its folder and those
/// inside it, then in the folder above.
fn beside(name: &str, caller: &Path) -> Option<(Vec<u8>, PathBuf)> {
    fn look(dir: &Path, name: &str, deep: usize, left: &mut usize) -> Option<PathBuf> {
        let mut inside = vec![];
        for e in std::fs::read_dir(dir).ok()?.flatten() {
            *left = left.checked_sub(1)?;
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() { inside.push(e.path()) } else if e.file_name().to_string_lossy().eq_ignore_ascii_case(name) { return Some(e.path()) }
        }
        if deep == 0 { return None }
        inside.iter().find_map(|d| look(d, name, deep - 1, left))
    }
    let dir = caller.parent()?;
    let mut left = 4000;
    let path = look(dir, name, 3, &mut left).or_else(|| look(dir.parent()?, name, 1, &mut left))?;
    if path == caller {
        return None;
    }
    Some((std::fs::read(&path).ok().filter(|b| b.len() < 64 << 20)?, path))
}
pub fn open_file(path: &Path) -> Result<Value, String> {
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("vi")) {
        return Err("LabVIEW programs end in .vi.".into());
    }
    let bytes = std::fs::read(path).map_err(|e| format!("Could not open {}: {e}", path.display()))?;
    let name = path.file_stem().map_or("VI".into(), |n| n.to_string_lossy().into_owned());
    open(&bytes, &name, path, &mut beside).map_err(|e| format!("{name}: {e}"))
}

#[cfg(test)]
mod ports {
    use super::*;
    /// Each port named here is one of the block's.
    #[test]
    fn the_blocks_have_them() {
        let bad = |kind: &str, port: &str, own: bool| {
            if kind.is_empty() { return false }
            let n: crate::model::Node = serde_json::from_value(json!({ "id": "a", "kind": kind, "props": {}, "inputs": {} })).unwrap();
            let s = crate::model::spec(kind).unwrap_or_else(|| panic!("no block {kind}"));
            own && !port.starts_with(['=', '>']) && !port.is_empty() && !s.inputs(&n).iter().chain(s.outputs(&n).iter()).any(|p| p.name == port)
        };
        let mut all = vec![];
        for id in 1000..25000 { if let Some((kind, ports)) = primitive(id) { all.extend(ports.iter().filter(|p| bad(kind, p.1, true)).map(|p| format!("{id} {kind}: {}", p.1))) } }
        for name in ["Median.vi", "RMS.vi", "Dot Product.vi", "Linear Fit.vi", "TCP Listen.vi", "PID.vi"] {
            let (kind, ports) = by_words(name).unwrap();
            all.extend(ports.iter().filter(|p| !matches!(p.1, "gains" | "range") && bad(kind, p.1, true)).map(|p| format!("{name}: {}", p.1)));
        }
        for name in ["Std Deviation and Variance.vi", "Check if File or Folder Exists.vi", "Clear Errors.vi", "High Resolution Relative Seconds.vi"] {
            let (kind, ports) = library(name).unwrap();
            all.extend(ports.iter().filter(|p| bad(kind, p.1, true)).map(|p| format!("{name}: {}", p.1)));
        }
        assert!(all.is_empty(), "{all:#?}");
    }
}
