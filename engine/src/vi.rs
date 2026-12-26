//! Opens LabVIEW's `.vi` files. National Instruments does not describe the
//! format; this follows what is found in files, and says what it could not
//! take over. `vi_write.rs` writes them.
//!
//! A `.vi` is a list of blocks of data with four-letter names. `BDHb` holds
//! the block diagram and `FPHb` the front panel, each a tree of objects packed
//! with zlib; `VCTP` holds the data types. The numbers of the objects' classes
//! and fields are the ones the pylabview project gives names to.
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
    pub const ELEMENT: i32 = 107;
    pub const SHOWN: i32 = 46;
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
            if v == 0xff {
                v = u16_at(d, *p)?;
                *p += 2;
                if v == 0xffff {
                    v = u32_at(d, *p)?;
                    *p += 4;
                }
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
    Arr(usize, Box<Ty>),
    Cluster(Vec<(String, Ty)>),
    Ref,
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
        (4..n).rev().find(|&q| r[q] as usize == n - q - 1 || r[q] as usize + 1 == n - q - 1 && r[n - 1] == 0).map_or(String::new(), |q| text(&r[q + 1..q + 1 + r[q] as usize]).trim_matches('\0').to_string())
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
            0x30 | 0x3f => Ty::Str,
            0x32 => Ty::Path,
            0x40 | 0x4f => {
                let (dims, mut p) = (u16_at(b, 0)?, 2);
                p += 4 * dims;
                Ty::Arr(dims, Box::new(at(short(b, &mut p)?)?.1))
            }
            0x50 => {
                let mut p = 0;
                Ty::Cluster((0..short(b, &mut p)?).map(|_| at(short(b, &mut p)?)).collect::<Option<_>>()?)
            }
            0x54 if u16_at(b, 0) == Some(6) => Ty::Time,
            0x70 => Ty::Ref,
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

/// The type a wire of LabCraft carries for it.
fn wire_type(t: &Ty) -> Option<String> {
    Some(match t {
        Ty::Num(1..=3 | 5 | 6) | Ty::Enum(..) => "i32".into(),
        Ty::Num(_) | Ty::Time => "dbl".into(),
        Ty::Bool(_) => "bool".into(),
        Ty::Str | Ty::Path => "str".into(),
        Ty::Arr(n, t) => format!("{}{}{}", "[".repeat(*n), wire_type(t)?, "]".repeat(*n)),
        Ty::Cluster(_) if is_error(t) => "err".into(),
        Ty::Cluster(q) => format!("{{{}}}", q.iter().map(|q| wire_type(&q.1)).collect::<Option<Vec<_>>>()?.join(",")),
        Ty::Ref | Ty::Other => return None,
    })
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
        Ty::Num(k) | Ty::Enum(k, _) => {
            let (v, n) = number(*k, b)?;
            (plain(v), n)
        }
        Ty::Bool(n) => (json!(b.iter().take(*n).any(|&q| q != 0)), *n),
        Ty::Str => {
            let n = u32_at(b, 0).unwrap_or(0);
            (json!(text(b.get(4..4 + n).unwrap_or(&[]))), 4 + n)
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

/// LabVIEW's functions by their number: what they are in LabCraft, and which
/// terminal is which. Only those whose meaning is certain are here.
pub(crate) fn primitive(id: i64) -> Option<(&'static str, &'static [(i64, &'static str)])> {
    const TWO: [(i64, &str); 2] = [(2, "x"), (1, "y")];
    macro_rules! two { ($kind:literal, $out:literal) => { ($kind, &[TWO[0], TWO[1], (0, $out)] as &[_]) } }
    Some(match id {
        1050 => two!("add", "x+y"),
        1051 => two!("sub", "x−y"),
        1052 => two!("mul", "x×y"),
        1053 => two!("div", "x÷y"),
        1056 => ("quotient", &[(3, "x"), (2, "y"), (1, "remainder"), (0, "quotient")]),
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
        1419 => ("str_concat", &[(2, "string 0"), (1, "string 2"), (0, "string")]),
        1502 => ("str_len", &[(1, "string"), (0, "length")]),
        1503 => ("str_subset", &[(3, "string"), (2, "offset"), (1, "length"), (0, "substring")]),
        1516 => ("select", &[(3, "t"), (2, "s"), (1, "f"), (0, "s? t:f")]),
        1809 => ("array_size", &[(1, "array"), (0, "size")]),
        1902 => ("table_transpose", &[(1, "table"), (0, "transposed")]),
        1903 => ("array_sum", &[(1, "array"), (0, "sum")]),
        1907 => ("array_maxmin", &[(0, "array"), (1, "max"), (2, "max index"), (3, "min"), (4, "min index")]),
        1922 => ("serial_close", &[(11, "port"), (8, "error in"), (0, "error out")]),
        1925 => ("serial_read", &[(11, "port"), (10, "byte count"), (8, "error in"), (3, "port"), (2, "text"), (1, "read"), (0, "error out")]),
        1926 => ("serial_write", &[(11, "port"), (10, "text"), (8, "error in"), (3, "port"), (1, "written"), (0, "error out")]),
        2302 => ("serial_flush", &[(11, "port"), (8, "error in"), (3, "port"), (0, "error out")]),
        8100 => ("date_text", &[(3, "time format string"), (2, "time stamp"), (0, "date/time string")]),
        _ => return None,
    })
}
/// VIs that come with LabVIEW, by name: terminals by the start of theirs.
fn library(name: &str) -> Option<(&'static str, &'static [(&'static str, &'static str)])> {
    Some(match name {
        "Mean.vi" => ("mean", &[("X", "X"), ("mean", "mean")]),
        "Trim Whitespace.vi" => ("str_trim", &[("string", "string"), ("trimmed", "trimmed")]),
        "VISA Configure Serial Port" => ("serial_open", &[("baud", "baud rate"), ("error in", "error in"), ("error out", "error out"), ("VISA resource name out", "port"), ("duplicate", "port")]),
        _ => return None,
    })
}
/// What a function without a counterpart is, where that much is known.
fn known_as(id: i64) -> Option<&'static str> {
    Some(match id {
        1340 => "Two Button Dialog",
        1341 => "Three Button Dialog",
        1350 => "Stop",
        1535 => "Match Pattern",
        1538 => "Search/Split String",
        1539 => "Spreadsheet String To Array",
        1540 => "Array To Spreadsheet String",
        1901 => "Search 1D Array",
        8050 => "Open/Create/Replace File",
        8052 => "Close File",
        8070 => "Read from Text File",
        8080 => "Write to Text File",
        2308 => "VISA Open",
        _ => return None,
    })
}

// ---- from one to the other ----

/// Gives the bytes of a sub-VI by its name, with where it lies.
pub type Find<'a> = &'a mut dyn FnMut(&str, &Path) -> Option<(Vec<u8>, PathBuf)>;

struct Shared<'a> {
    find: Find<'a>,
    subs: Map<String, Value>,
    /// Sub-VIs already taken in: file, key, terminals by name.
    taken: HashMap<PathBuf, (String, Vec<(String, String, bool)>)>,
    notes: Vec<String>,
    /// What LabCraft has not got: needed, and not needed.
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
    lost: usize,
    outside: Vec<(String, String, bool)>,
}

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
        self.t.flags(term) & INPUT != 0
    }
    fn say(&mut self, s: String) {
        let s = format!("{}: {s}", self.name);
        self.shared.note(s);
    }

    /// A block LabCraft has no counterpart for: a sub-VI with the same terminals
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
        let needed = !matches!(title, "Simple Error Handler.vi" | "General Error Handler.vi");
        let key = match self.shared.subs.iter().find(|(_, p)| p["sign"] == json!(sign)) {
            Some((k, _)) => k.clone(),
            None => {
                let key = format!("lv{}", self.shared.subs.len() + 1);
                self.shared.subs.insert(key.clone(), json!({ "name": title, "nodes": inner, "wires": [], "sign": sign }));
                key
            }
        };
        self.put(at, id, "subvi", x, y, title, json!({ "sub": key, "missing": needed }));
        let list = if needed { &mut self.shared.missing } else { &mut self.shared.idle };
        if !list.iter().any(|q| q == title) {
            list.push(title.to_string());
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
                match &kind_of {
                    Ty::Cluster(q) if q.len() == 2 && q.iter().all(|q| many(&q.1)) => ("xy_graph".to_string(), 300.0, 220.0),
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
            Ty::Str | Ty::Path => {
                props = json!({ "value": "", "style": if indicator { "shown" } else if kind_of == Ty::Path { "path" } else { "text" } });
                (format!("str_{side}"), 200.0, 64.0)
            }
            Ty::Arr(..) if indicator => ("array_indicator".into(), 130.0, 180.0),
            Ty::Arr(..) if let Some(q @ ("[dbl]" | "[i32]" | "[bool]" | "[str]")) = wire_type(&kind_of).as_deref() => {
                props = json!({ "type": q, "value": [] });
                ("array_control".into(), 130.0, 180.0)
            }
            _ => {
                let wire = wire_type(&kind_of);
                if wire.is_none() && !input {
                    self.outside.push((label.clone(), id.clone(), true));
                    let title = if label.is_empty() { "Control".to_string() } else { format!("Control “{label}”") };
                    return self.missing(at, &id, &title, [x, y], &[term]);
                }
                if wire.as_deref() != Some("err") {
                    self.say(format!("the cluster or reference “{}” has no place on the front panel; it is a plain terminal on the diagram.", if label.is_empty() { "without a name" } else { &label }));
                }
                props = wire.map_or(json!({}), |t| json!({ "type": t }));
                (if indicator { "wire_out" } else { "wire_in" }.to_string(), 0.0, 0.0)
            }
        };
        let k = self.put(at, &id, &kind, x, y, &label, props);
        if w > 0.0 {
            self.nodes[k]["panel"] = json!({ "x": (b[0] * SCALE).round(), "y": (b[1] * SCALE).round(), "w": ((b[2] - b[0]) * SCALE).round().max(w), "h": ((b[3] - b[1]) * SCALE).round().max(h) });
        }
        self.outside.push((label, id.clone(), !indicator));
        self.end(term, &id, "value");
    }

    fn constant(&mut self, at: Place, term: usize, dco: usize) {
        let t = self.t;
        let id = format!("n{term}");
        let ddo = t.object(dco, DDO);
        let [x, y, ..] = ddo.and_then(|q| t.bounds(q, BOUNDS)).unwrap_or_default();
        let raw = t.data(dco, CONSTANT).to_vec();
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
            (Ty::Str | Ty::Path, Some((v, _))) => ("str_const", json!({ "value": v })),
            (Ty::Arr(1, q), v) if matches!(**q, Ty::Num(_) | Ty::Enum(..) | Ty::Bool(_) | Ty::Str | Ty::Path) => ("array_const", json!({ "type": wire_type(&ty), "value": v.map_or(json!([]), |v| v.0) })),
            // A bundle of constants, one for each element.
            (Ty::Cluster(list), v) if !is_error(&ty) && !list.is_empty() && list.iter().all(|q| matches!(q.1, Ty::Num(_) | Ty::Enum(..) | Ty::Bool(_) | Ty::Str | Ty::Path)) => {
                let v = v.map(|v| v.0);
                for (k, (name, t)) in list.iter().enumerate() {
                    let one = format!("{id}c{k}");
                    let empty = match t { Ty::Bool(_) => json!(false), Ty::Str | Ty::Path => json!(""), _ => json!(0) };
                    let kind = match t { Ty::Bool(_) => "bool_const", Ty::Str | Ty::Path => "str_const", _ => "num_const" };
                    self.put(at, &one, kind, x - 60.0, y + 20.0 * k as f64, name, json!({ "rep": wire_type(t), "value": v.as_ref().map_or(empty, |v| v[k].clone()) }));
                    self.wires.push(json!({ "id": format!("{one}w"), "parent": at.parent, "frame": at.frame, "from": { "node": one, "port": "value" }, "to": { "node": id, "port": format!("element {k}") } }));
                }
                self.put(at, &id, "bundle", x, y, "", json!({ "n": list.len() }));
                return self.end(term, &id, "cluster");
            }
            _ if is_error(&ty) => ("wire_in", json!({ "type": "err" })),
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
        let t = self.t;
        let id = format!("n{o}");
        let b = t.bounds(o, BOUNDS).unwrap_or_default();
        let place = [b[0], (b[1] + b[3]) / 2.0 - 20.0 / SCALE];
        let [x, y] = place;
        let terms = t.list(o, TERMS);
        let index = |q: usize| t.object(q, DCO).map_or(-1, |d| whole(t.data(d, PARM)));
        let name = t.field(o, LABEL).and_then(|q| t.words(q)).unwrap_or_default();
        let (left, right) = self.sides(&terms);
        let array = |s: &Self, q: usize| s.dco(q).and_then(|d| s.type_of(d)).is_some_and(|t| matches!(t.0, Ty::Arr(..)));
        let flat = |s: &Self, q: usize| s.dco(q).and_then(|d| s.type_of(d)).is_none_or(|t| !matches!(t.0, Ty::Arr(2.., _)));
        let class = t.class(o);
        match class {
            47 => {
                let number = whole(t.data(o, PRIMITIVE));
                let found = primitive(number).filter(|(kind, ports)| {
                    // Any wire on a terminal that LabCraft's block has not got makes it another block.
                    let all = terms.iter().filter(|q| self.wired.contains(q)).all(|&q| ports.iter().any(|p| p.0 == index(q)) || matches!((*kind, number, index(q)), ("num_to_str", 1180, 1) | ("num_to_str", 1183, 3)));
                    all && (*kind != "array_size" || terms.iter().all(|&q| flat(self, q)))
                });
                let Some((kind, ports)) = found else {
                    let title = known_as(number).map_or_else(|| if name.is_empty() { format!("LabVIEW function {number}") } else { name.clone() }, str::to_string);
                    return self.missing(at, &id, &title, place, &terms);
                };
                let k = self.put(at, &id, kind, x, y, "", json!({}));
                match number {
                    1419 => {
                        self.nodes[k]["props"] = json!({ "n": 3 });
                        let sep = format!("{id}s");
                        self.put(at, &sep, "str_const", x - 30.0, y + 30.0, "", json!({ "value": "/" }));
                        self.wires.push(json!({ "id": format!("{id}w"), "parent": at.parent, "frame": at.frame, "from": { "node": sep, "port": "value" }, "to": { "node": id, "port": "string 1" } }));
                    }
                    1180 => self.nodes[k]["inputs"] = json!({ "precision": 0 }),
                    _ => {}
                }
                for &q in &terms {
                    if let Some(p) = ports.iter().find(|p| p.0 == index(q)) {
                        self.end(q, &id, p.1);
                    } else if self.wired.contains(&q) {
                        self.say("the width given to a number written as text is left out.".into());
                    }
                }
            }
            // Bundle, Concatenate Strings, Build Array: grow downwards.
            52 | 62 | 58 => {
                let wired_middle = left.iter().any(|&q| self.wired.contains(&q) && class == 52 && t.bounds(self.dco(q).unwrap(), TERM_BOUNDS).is_some_and(|b| b[0] > 4.0));
                let arrays = left.iter().filter(|&&q| t.flags(self.dco(q).unwrap()) & 0x050000 == 0x050000 && array(self, q)).count();
                let middle = terms.iter().any(|&q| self.wired.contains(&q) && self.is_input(q) && !left.contains(&q));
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
            276 if left.len() == 2 && right.len() == 1 => self.simple(at, &id, "array_init", place, &[(left[0], "element"), (left[1], "size"), (right[0], "array")]),
            72 if left.len() == 3 && right.len() == 1 && flat(self, left[0]) => self.simple(at, &id, "array_subset", place, &[(left[0], "array"), (left[1], "index"), (left[2], "length"), (right[0], "subarray")]),
            49 | 197 => self.call(at, &id, &name, place, &terms),
            _ => {
                let title = match class {
                    50 => "Local variable",
                    68 => "Index Array",
                    72 => "Array Subset",
                    108 => "Compound Arithmetic",
                    140 => "Property Node",
                    145 | 147 => "Format Into String",
                    144 | 146 => "Scan From String",
                    368 => "Feedback Node",
                    182 | 183 => "Control reference",
                    106 => "Call Library Function Node",
                    74 => "Formula Node",
                    _ => "",
                };
                let title = if !name.is_empty() { name } else if title.is_empty() { format!("LabVIEW block {class}") } else { title.to_string() };
                self.missing(at, &id, &title, place, &terms);
            }
        }
    }
    fn simple(&mut self, at: Place, id: &str, kind: &str, [x, y]: [f64; 2], ports: &[(usize, &str)]) {
        self.put(at, id, kind, x, y, "", json!({}));
        for (q, port) in ports {
            self.end(*q, id, *port);
        }
    }

    /// Bundle and Unbundle By Name: LabCraft goes by place, so all elements are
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
        let Some(Ty::Cluster(list)) = ty else { return self.missing(at, id, "Cluster by name", place, terms) };
        let n = list.len();
        let taking = parts.iter().all(|&q| t.flags(self.dco(q).unwrap()) & 1 == 1);
        // An error is taken apart by a block of its own; which place means which only holds for one level.
        if is_error(&Ty::Cluster(list.clone())) || places.iter().any(|&k| k < 0 || k as usize >= n) || cluster.is_empty() || (!taking && !cluster.iter().any(|&q| self.is_input(q))) {
            if taking && is_error(&Ty::Cluster(list)) && places.iter().all(|&k| k == 0 || k == 2) {
                self.put(at, id, "error_status", place[0], place[1], "", json!({}));
                cluster.iter().for_each(|&q| self.end(q, id, "error in"));
                for (&q, &k) in parts.iter().zip(&places) {
                    self.end(q, id, if k == 0 { "error?" } else { "message" });
                }
                return;
            }
            return self.missing(at, id, if taking { "Unbundle By Name" } else { "Bundle By Name" }, place, terms);
        }
        let names: Vec<&str> = places.iter().map(|&k| list[k as usize].0.as_str()).collect();
        self.put(at, id, "unbundle", place[0], place[1], &names.join(", "), json!({ "n": n }));
        if taking {
            cluster.iter().for_each(|&q| self.end(q, id, "cluster"));
            for (&q, &k) in parts.iter().zip(&places) {
                self.end(q, id, format!("element {k}"));
            }
            return;
        }
        let made = format!("{id}b");
        self.put(at, &made, "bundle", place[0] + 45.0, place[1], "", json!({ "n": n }));
        for &q in &cluster {
            if self.is_input(q) { self.end(q, id, "cluster") } else { self.end(q, &made, "cluster") }
        }
        for (&q, &k) in parts.iter().zip(&places) {
            self.end(q, &made, format!("element {k}"));
        }
        for k in (0..n).filter(|k| !places.iter().zip(&parts).any(|(p, q)| *p as usize == *k && self.wired.contains(q))) {
            self.wires.push(json!({ "id": format!("{made}{k}"), "parent": at.parent, "frame": at.frame, "from": { "node": id, "port": format!("element {k}") }, "to": { "node": made, "port": format!("element {k}") } }));
        }
    }

    fn call(&mut self, at: Place, id: &str, name: &str, place: [f64; 2], terms: &[usize]) {
        let called = |s: &Self, q: usize| s.dco(q).and_then(|d| s.type_of(d)).map(|t| t.1.clone()).unwrap_or_default();
        if let Some((kind, ports)) = library(name) {
            let found: Vec<(usize, Option<&str>)> = terms.iter().filter(|q| self.wired.contains(q)).map(|&q| (q, ports.iter().find(|p| called(self, q).to_lowercase().starts_with(&p.0.to_lowercase())).map(|p| p.1))).collect();
            let port_name = |s: &Self, q: usize| s.is_input(q) && called(s, q).to_lowercase().starts_with("visa");
            // One in, one out: there the names, which some files leave out, are not needed.
            let mut found = found;
            if kind == "str_trim" && found.len() == 2 && self.is_input(found[0].0) != self.is_input(found[1].0) && found.iter().all(|&(q, _)| self.dco(q).and_then(|d| self.type_of(d)).is_some_and(|t| t.0 == Ty::Str)) {
                for f in &mut found {
                    f.1 = Some(if self.is_input(f.0) { "string" } else { "trimmed" });
                }
            }
            if found.iter().all(|&(q, p)| p.is_some() || kind == "serial_open" && self.is_input(q)) {
                self.put(at, id, kind, place[0], place[1], "", json!({}));
                for (q, p) in found {
                    match p {
                        Some(p) if !(port_name(self, q)) => self.end(q, id, p),
                        _ => {}
                    }
                }
                if kind == "serial_open" {
                    self.say("choose the serial port on Configure Serial Port: right-click it. Data bits, parity and flow control are left out.".into());
                }
                return;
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
            let found: Option<Vec<String>> = used.iter().map(|&q| ports.iter().find(|p| p.0 == called(self, q) && p.2 == self.is_input(q)).map(|p| p.1.clone())).collect();
            if let (false, Some(found)) = (key.is_empty(), found) {
                self.put(at, id, "subvi", place[0], place[1], "", json!({ "sub": key }));
                for (q, p) in used.into_iter().zip(found) {
                    self.end(q, id, p);
                }
                return;
            }
        }
        self.missing(at, id, if name.is_empty() { "Sub-VI" } else { name }, place, terms);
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
                    let inner_flags = t.object(d, INNER_TUNNEL).map_or(0, |q| t.flags(q));
                    tunnels.push(json!({ "id": tunnel, "kind": if out { "out" } else { "in" }, "y": y, "index": kind != "case" && t.flags(d) & 0x0100_0000 != 0 }));
                    if inner_flags & 0x40_0000 != 0 && inner_flags & 0x0100_0000 == 0 && out {
                        self.say("a loop tunnel takes values only on a condition; that condition was not taken over. Right-click the tunnel.".into());
                    }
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
                46 => {
                    self.end(q, &id, "?");
                    selector = Some(d);
                    // Used inside as well: LabCraft needs a tunnel of its own for that.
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
                for q in t.list(d, TERMS) {
                    if port == "stop" && kind == "for" {
                        if self.wired.contains(&q) {
                            self.say("a For Loop that can end early: LabCraft's has no stop terminal.".into());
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
                    }
                },
                21 | 22 | 23 | 24 | 10 | 0 => {}
                33 => self.structure(at, o, "while"),
                32 => self.structure(at, o, "for"),
                44 => self.structure(at, o, "case"),
                41 => self.structure(at, o, "sequence"),
                class => {
                    if t.field(o, FRAMES).is_some() || matches!(class, 289 | 291) {
                        let title = match class { 213 => "Event Structure", 289 | 291 | 261 => "Flat Sequence", 205 => "Diagram Disable Structure", 333 => "In Place Element Structure", _ => "Structure" };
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
            let terms = t.list(s, TERMS);
            let Some(&from) = terms.iter().find(|&&q| !self.is_input(q)) else { continue };
            let Some((node, port)) = self.ends.get(&from).and_then(|e| e.first()).cloned() else {
                self.lost += terms.len().saturating_sub(1);
                continue;
            };
            for &q in terms.iter().filter(|&&q| q != from) {
                let to = self.ends.get(&q).cloned().unwrap_or_default();
                self.lost += to.is_empty() as usize;
                for (k, (n, p)) in to.into_iter().enumerate() {
                    self.wires.push(json!({ "id": format!("w{s}_{q}_{k}"), "parent": at.parent, "frame": at.frame, "from": { "node": node, "port": port }, "to": { "node": n, "port": p } }));
                }
            }
        }
    }

    /// Outputs of a case that some frame leaves unwired give the default there.
    fn defaults(&mut self) {
        let fed: HashSet<(String, String, u64)> = self.wires.iter().map(|w| (w["to"]["node"].as_str().unwrap().into(), w["to"]["port"].as_str().unwrap().into(), w["frame"].as_u64().unwrap())).collect();
        for n in self.nodes.iter_mut().filter(|n| n["kind"] == "case") {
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

/// One VI, and its terminals: name, node, whether it is a control.
fn part(bytes: &[u8], name: &str, path: &Path, shared: &mut Shared) -> Result<(Value, Vec<(String, String, bool)>), String> {
    let s = sections(bytes).ok_or("this is not a LabVIEW VI, or it is damaged.")?;
    let get = |n: &str| s.get(&(n.to_string(), 0)).copied();
    let read = |n: &str| get(n).and_then(unpack).and_then(|d| Tree::read(&d));
    let Some(diagram) = read("BDHb") else {
        return Err(if get("BDHP").is_some() || get("BDHc").is_some() { "it was saved by a version of LabVIEW whose diagrams LabCraft cannot read yet. Save it again from LabVIEW 8.6 to 2023." } else if get("BDHb").is_some() { "its block diagram could not be read." } else { "it was saved without its block diagram, so there is nothing to open." }.into());
    };
    let panel = read("FPHb");
    let types = get("VCTP").and_then(unpack).and_then(|d| Types::read(&d, get("DTHP").unwrap_or(&[])));
    if types.is_none() {
        shared.note(format!("{name}: it was saved by an old LabVIEW, so some types are guessed. Look at the numbers and names."));
    }
    let root = (0..diagram.all.len()).find(|&k| diagram.all[k].tag == ROOT && diagram.class(k) == 27).ok_or("it has no block diagram.")?;
    let wired = (0..diagram.all.len()).filter(|&k| diagram.class(k) == 23).flat_map(|k| diagram.list(k, TERMS)).collect();
    let mut i = Import { t: &diagram, panel: panel.as_ref(), types: types.as_ref(), name, shared, from: path, nodes: vec![], wires: vec![], ends: HashMap::new(), wired, shown: HashSet::new(), lost: 0, outside: vec![] };
    i.diagram(Place { parent: None, frame: 0, x: 40.0, y: 40.0 }, root);
    if i.lost > 0 {
        i.say(format!("{} wire{} could not be taken over.", i.lost, if i.lost == 1 { "" } else { "s" }));
    }
    i.defaults();
    i.settle();
    let (nodes, wires, ports) = (i.nodes, i.wires, i.outside);
    Ok((json!({ "name": name, "nodes": nodes, "wires": wires }), ports))
}

/// A VI as a LabCraft program, and what the user should know about it.
pub fn open(bytes: &[u8], name: &str, path: &Path, find: Find) -> Result<Value, String> {
    let mut shared = Shared { find, subs: Map::new(), taken: HashMap::from([(path.to_path_buf(), (String::new(), vec![]))]), notes: vec![], missing: vec![], idle: vec![] };
    let (mut v, _) = part(bytes, name, path, &mut shared)?;
    for p in shared.subs.values_mut() {
        p.as_object_mut().unwrap().remove("sign");
    }
    v["format"] = json!("labcraft");
    v["version"] = json!(1);
    v["subs"] = json!(shared.subs);
    let mut notes = vec![];
    if !shared.missing.is_empty() {
        notes.push(format!("Not in LabCraft, so they stand empty with their wires, to be replaced or filled in before it can run: {}.", shared.missing.join(", ")));
    }
    if !shared.idle.is_empty() {
        notes.push(format!("Not in LabCraft, and left empty; it runs without: {}.", shared.idle.join(", ")));
    }
    notes.extend(shared.notes);
    Ok(json!({ "program": v, "notes": notes }))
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
