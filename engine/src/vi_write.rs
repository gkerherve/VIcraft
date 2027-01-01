//! Writes a program as a LabVIEW `.vi` file, the way `vi.rs` reads them: the
//! objects of the front panel and the diagram, the types and the few blocks
//! every VI has. The file holds no compiled code, like a VI saved with
//! "separate compiled code": LabVIEW 2021 or later compiles it when it opens.
//!
//! Rules found by taking existing VIs apart: a wire's path is its number of
//! corners, its turns and its lengths; the last length follows from its ends.
//! `MUID` is the highest object number. `BDPW` holds the MD5 of the (empty)
//! password and two checksums that LabVIEW compares.
use crate::compile::check;
use crate::md5::md5;
use crate::model::{Program, spec};
use crate::value::Type;
use crate::vi::{SCALE, primitive};
use crate::vi_formula;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::Path;

const PARTS: &str = include_str!("vi_parts.txt");
const FUNCTIONS: &str = include_str!("vi_functions.txt");
/// The graphs, in the same form.
const GRAPHS: &str = include_str!("vi_graphs.txt");
const VERSION: [u8; 4] = [0x21, 0, 0x80, 0];

// ---- objects ----

#[derive(Clone, Default)]
struct Ob {
    tag: i32,
    class: Option<i32>,
    id: Option<i32>,
    list: bool,
    data: Vec<u8>,
    kids: Vec<Ob>,
}
fn leaf(tag: i32, data: impl Into<Vec<u8>>) -> Ob {
    Ob { tag, data: data.into(), ..Ob::default() }
}
fn list(tag: i32, kids: Vec<Ob>) -> Ob {
    Ob { tag, kids, list: true, ..Ob::default() }
}
fn object(tag: i32, class: i32, id: i32, kids: Vec<Ob>) -> Ob {
    Ob { tag, class: Some(class), id: Some(id), kids, ..Ob::default() }
}
const ITEM: i32 = -6;
fn refer(tag: i32, id: i32) -> Ob {
    Ob { tag, id: Some(id), ..Ob::default() }
}
fn hex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).map(|k| u8::from_str_radix(&s[2 * k..2 * k + 2], 16).unwrap_or(0)).collect()
}
/// A field given as hexadecimal digits.
fn raw(tag: i32, s: &str) -> Ob {
    leaf(tag, hex(s))
}
/// In as few bytes as keep its sign.
fn int(tag: i32, v: i64) -> Ob {
    leaf(tag, small(v))
}
fn small(v: i64) -> Vec<u8> {
    let b = v.to_be_bytes();
    let n = (1..8).find(|&n| v >= -(1 << (8 * n - 1)) && v < 1 << (8 * n - 1)).unwrap_or(8);
    b[8 - n..].to_vec()
}
/// Left, top, right, bottom.
type Area = [f64; 4];
fn area(tag: i32, [l, t, r, b]: Area) -> Ob {
    leaf(tag, [t, l, b, r].iter().flat_map(|v| (v.round() as i16).to_be_bytes()).collect::<Vec<_>>())
}

fn encode(o: &Ob, out: &mut Vec<u8>) {
    fn size(n: usize, out: &mut Vec<u8>) {
        if n < 0xfe {
            out.push(n as u8);
        } else if n <= 0xffff {
            out.push(0xff);
            out.extend((n as u16).to_be_bytes());
        } else {
            out.push(0xfe);
            out.extend((n as u32).to_be_bytes());
        }
    }
    let mut attr = vec![];
    if let Some(c) = o.class { attr.push((-2i8, c)) }
    if let Some(i) = o.id { attr.push((-3, i)) }
    if o.list { attr.push((-5, o.kids.len() as i32)) }
    let head = |len: usize, scope: u16, attr: &[(i8, i32)], out: &mut Vec<u8>| {
        out.extend(((len as u16) << 13 | (!attr.is_empty() as u16) << 12 | scope << 10 | (o.tag + 31) as u16).to_be_bytes());
        if !attr.is_empty() {
            size(attr.len(), out);
        }
        for &(k, v) in attr {
            out.push(k as u8);
            match i16::try_from(v) {
                Ok(v) if v != i16::MIN => out.extend(v.to_be_bytes()),
                _ => { out.extend([0x80, 0]); out.extend(v.to_be_bytes()) }
            }
        }
    };
    if o.kids.is_empty() && !o.list && (o.class.is_none() || !o.data.is_empty()) {
        head(if o.data.len() <= 4 { o.data.len() } else { 6 }, 1, &attr, out);
        if o.data.len() > 4 {
            size(o.data.len(), out);
        }
        out.extend(&o.data);
    } else {
        head(0, 0, &attr, out);
        o.kids.iter().for_each(|k| encode(k, out));
        head(0, 2, &[], out);
    }
}

// ---- the types ----

struct Types {
    all: Vec<Vec<u8>>,
    /// The types of the objects; they count from 1.
    heap: Vec<usize>,
}
/// LabVIEW's paths are a type of their own. Arduino blocks become VISA calls
/// before they are written, so the type of a board stands for paths here.
const PATH: Type = Type::Board;
/// Types LabVIEW has and VIcraft has not.
const U32: u8 = 7;
const I16: u8 = 2;
impl Types {
    fn put(&mut self, kind: u8, body: &[u8], name: &str) -> usize {
        let mut d = vec![0, 0, if name.is_empty() { 0 } else { 0x40 }, kind];
        d.extend(body);
        if !name.is_empty() {
            let n: Vec<u8> = letters(name).into_iter().take(255).collect();
            d.push(n.len() as u8);
            d.extend(&n);
            if n.len() % 2 == 0 {
                d.push(0);
            }
        }
        let n = (d.len() as u16).to_be_bytes();
        d[..2].copy_from_slice(&n);
        self.all.iter().position(|q| *q == d).unwrap_or_else(|| { self.all.push(d); self.all.len() - 1 })
    }
    fn of(&mut self, t: &Type, name: &str) -> usize {
        let at = |k: usize| (k as u16).to_be_bytes();
        match t {
            Type::Dbl => self.put(10, &[0], name),
            Type::I32 => self.put(3, &[0], name),
            Type::Bool => self.put(0x21, &[], name),
            Type::Str => self.put(0x30, &[0xff; 4], name),
            Type::Arr(_) => {
                let (mut dims, mut q) = (0u16, t);
                while let Type::Arr(t) = q { dims += 1; q = t }
                let e = self.of(q, "Numeric");
                let body = [&dims.to_be_bytes()[..], &vec![0xff; 4 * dims as usize], &at(e)].concat();
                self.put(0x40, &body, name)
            }
            Type::Cluster(q) => {
                let named = q.clone();
                let q: Vec<usize> = q.iter().enumerate().map(|(k, t)| self.of(t, &named.name(k))).collect();
                let body = [&at(q.len())[..], &q.iter().flat_map(|&k| at(k)).collect::<Vec<_>>()].concat();
                self.put(0x50, &body, name)
            }
            Type::Err => {
                let q = [self.of(&Type::Bool, "status"), self.of(&Type::I32, "code"), self.of(&Type::Str, "source")];
                let body = [&at(3)[..], &q.iter().flat_map(|&k| at(k)).collect::<Vec<_>>()].concat();
                self.put(0x50, &body, name)
            }
            Type::Board => self.put(0x32, &[0xff; 4], name),
            Type::Serial => self.put(0x70, b"\0\x0e\x05Instr\0\0\x12\0\x80\x04\0\0\0\x01\0\x04\0\0\0\x01\0\0\0\0\0\0", name),
            // LabVIEW has pictures only with its Vision module.
            Type::Img | Type::Queue(..) | Type::Cpx | Type::Map(..) | Type::Set(_) | Type::Var => self.of(&Type::Str, name),
            Type::Task => self.put(0x70, b"\0\x15\x04Task\0\0\x01\0\x01\x05NIDAQ", name),
        }
    }
    /// What the legends and the palette of a graph are made of.
    fn graph(&mut self, name: &str) -> usize {
        let of = |q: &[usize]| [q.len()].iter().chain(q).flat_map(|&k| (k as u16).to_be_bytes()).collect::<Vec<_>>();
        if let Some(k) = name.strip_suffix("_list") {
            let e = self.graph(k);
            return self.put(0x40, &[&[0, 1, 0xff, 0xff, 0xff, 0xff][..], &(e as u16).to_be_bytes()].concat(), "");
        }
        match name {
            "u32" => self.put(U32, &[0], ""),
            "str" => self.of(&Type::Str, ""),
            "strs" => { let e = self.of(&Type::Str, ""); self.put(0x40, &[&[0, 1, 0xff, 0xff, 0xff, 0xff][..], &(e as u16).to_be_bytes()].concat(), "") }
            "box_" => self.of(&Type::Bool, "Checkbox"),
            "bool" => self.of(&Type::Bool, ""),
            _ => {
                let (s, b, c) = (self.of(&Type::Str, ""), self.of(&Type::Bool, ""), self.of(&Type::Bool, "Checkbox"));
                let q = match name { "three" => vec![s, b, c], "four" => vec![s, b, b, b], _ => vec![b; 4] };
                self.put(0x50, &of(&q), "")
            }
        }
    }
    fn next(&mut self, k: usize) -> i64 {
        self.heap.push(k);
        self.heap.len() as i64
    }
}
/// LabVIEW's texts have one byte for each letter.
fn letters(s: &str) -> Vec<u8> {
    const WORDS: [(char, &str); 22] = [
        ('−', "-"), ('–', "-"), ('—', "-"), ('…', "..."), ('’', "'"), ('‘', "'"), ('“', "\""), ('”', "\""), ('√', "sqrt "), ('∞', "inf"), ('≤', "<="), ('≥', ">="), ('≈', "~"), ('μ', "\u{b5}"),
        ('Ω', "Ohm"), ('π', "pi"), ('α', "alpha"), ('β', "beta"), ('σ', "sigma"), ('λ', "lambda"), ('Δ', "d"), ('θ', "theta"),
    ];
    s.chars().flat_map(|c| match WORDS.iter().find(|w| w.0 == c) {
        Some((_, w)) => w.chars().map(|c| c as u32 as u8).collect(),
        None => match c as u32 {
            u @ 0..256 => vec![u as u8],
            u @ 0x2080..0x208a => vec![b'0' + (u - 0x2080) as u8],
            _ => vec![b'?'],
        },
    }).collect()
}

// ---- from a program to objects ----

/// Where a wire can end: terminal, place, type.
#[derive(Clone)]
struct End {
    term: i32,
    at: [f64; 2],
    ty: Type,
    constant: bool,
}
struct Writer<'a> {
    nodes: &'a [Value],
    wires: &'a [Value],
    /// What each output gives.
    given: HashMap<String, Type>,
    types: Types,
    last: i32,
    panel: Vec<Ob>,
    /// By node, port and, inside a structure, its frame.
    ends: HashMap<(String, String, Option<usize>), End>,
    notes: Vec<String>,
    left_out: Vec<String>,
    locals: bool,
    /// The controls in the order in which they lie on the panel.
    places: Vec<String>,
    /// The number of what each control is made of, for the events.
    own_part: HashMap<String, i32>,
    /// The Event Data Node of each frame, until its diagram is made.
    told: HashMap<(String, usize), Ob>,
    lost: usize,
    /// The numbers of a graph's inner objects, by the ones they have in the text.
    inside: HashMap<i32, i32>,
    /// The second half of a Feedback Node.
    beside: Vec<Ob>,
}

fn text<'v>(n: &'v Value, f: &str) -> &'v str {
    n[f].as_str().unwrap_or("")
}
fn number(n: &Value, f: &str) -> f64 {
    n[f].as_f64().unwrap_or(0.0)
}
fn title(kind: &str) -> String {
    let all: Vec<Value> = serde_json::from_str(include_str!("../catalogue.json")).expect("catalogue.json");
    all.iter().find(|q| q["kind"] == kind).map_or(kind.to_string(), |q| text(q, "title").to_string())
}
fn middle(a: Area) -> [f64; 2] {
    [((a[0] + a[2]) / 2.0).floor(), ((a[1] + a[3]) / 2.0).floor()]
}
/// "a00150015" as LabVIEW writes places, less the zeros in front.
fn place(s: &str) -> Area {
    let d = hex(&format!("{s:0>16}"));
    let v = |k: usize| i16::from_be_bytes([d[2 * k], d[2 * k + 1]]) as f64;
    [v(1), v(0), v(3), v(2)]
}

/// VIcraft's kinds and the number of the function that does the same.
fn function(kind: &str) -> Option<(i64, &'static [(i64, &'static str)])> {
    match kind {
        // Blocks that are only needed in a VI; `files` puts them in.
        "vi_path" => return Some((1078, &[(1, "x"), (0, "path")])),
        "vi_table" => return Some((1539, &[(3, "string"), (4, "format"), (1, "delimiter"), (0, "rows")])),
        "vi_sheet" => return Some((1540, &[(2, "rows"), (3, "format"), (1, "delimiter"), (0, "text")])),
        "vi_visa" => return Some((2308, &[(11, "name"), (8, "error in"), (3, "port"), (0, "error out")])),
        "sheet_read" | "sheet_write" => return None,
        // Number To Engineering String has the same terminals, but another result.
        "num_to_str" => return Some((1506, primitive(1506)?.1)),
        _ => {}
    }
    FUNCTIONS.lines().filter_map(|l| l.split(' ').next()?.parse().ok()).find_map(|id| primitive(id).filter(|p| p.0 == kind).map(|p| (id, p.1)))
}

impl Writer<'_> {
    fn id(&mut self) -> i32 {
        self.last += 1;
        self.last
    }
    fn typed(&mut self, t: &Type) -> Ob {
        let k = self.types.of(t, "");
        int(283, self.types.next(k))
    }
    /// One of the standard parts, filled in.
    fn part(&mut self, name: &str, fill: &dyn Fn(&str) -> Vec<u8>, types: &[usize]) -> Vec<Ob> {
        self.inside.clear();
        let lines: Vec<(usize, &str)> = PARTS.lines().chain(GRAPHS.lines()).skip_while(|l| l.strip_prefix("= ") != Some(name)).skip(1).take_while(|l| !l.starts_with(['=', '#'])).map(|l| (l.len() - l.trim_start().len(), l.trim_start())).collect();
        self.grown(&lines, &mut 0, 0, fill, types)
    }
    fn grown(&mut self, lines: &[(usize, &str)], at: &mut usize, deep: usize, fill: &dyn Fn(&str) -> Vec<u8>, types: &[usize]) -> Vec<Ob> {
        let mut out = vec![];
        while let Some(&(d, line)) = lines.get(*at).filter(|l| l.0 >= deep) {
            debug_assert_eq!(d, deep);
            *at += 1;
            let mut words = line.split(' ');
            let mut o = Ob { tag: words.next().unwrap().parse().unwrap(), ..Ob::default() };
            for w in words {
                if w == "#" {
                    o.id = Some(self.id());
                } else if w == "n" {
                    o.list = true;
                } else if let Some(c) = w.strip_prefix('c').and_then(|c| c.parse().ok()).filter(|_| o.id.is_none() && o.class.is_none()) {
                    o.class = Some(c);
                } else if let Some(k) = w.strip_prefix(['#', '@']).and_then(|k| k.parse().ok()) {
                    let new = match self.inside.get(&k) { Some(k) => *k, None => self.id() };
                    self.inside.insert(k, new);
                    o.id = Some(new);
                } else if let Some(k) = w.strip_prefix('%') {
                    let k = if k == "own" { types[0] } else { self.types.graph(k) };
                    o.data = small(self.types.next(k));
                } else if let Some(k) = w.strip_prefix("$type") {
                    o.data = small(self.types.next(types[k.parse::<usize>().unwrap()]));
                } else if let Some(n) = w.strip_prefix('$') {
                    o.data = fill(n);
                } else {
                    o.data = hex(w);
                }
            }
            o.kids = self.grown(lines, at, deep + 1, fill, types);
            out.push(o);
        }
        out
    }

    /// A control or indicator on the front panel; gives its number and type.
    fn control(&mut self, n: &Value) -> Option<(i32, Type, bool)> {
        let (kind, props) = (text(n, "kind"), &n["props"]);
        let label = Some(text(n, "label")).filter(|l| !l.is_empty()).map_or_else(|| title(kind), str::to_string);
        let gets = self.feed(text(n, "id"), "value", None);
        let ty = match kind {
            "num_control" | "num_indicator" => if text(props, "rep") == "i32" { Type::I32 } else { Type::Dbl },
            "bool_control" | "bool_indicator" => Type::Bool,
            "str_control" | "str_indicator" => Type::Str,
            "array_control" => Type::parse(text(props, "type"))?,
            "array_indicator" => {
                gets.unwrap_or(Type::Dbl.arr())
            }
            "intensity_graph" | "stat_graph" | "graph" | "xy_graph" | "chart" => return self.graph(n, kind, &label, gets?),
            _ => return None,
        };
        let indicator = spec(kind).is_some_and(|s| s.outputs(&serde_json::from_value(n.clone()).unwrap()).is_empty());
        let item = ty.item().cloned();
        let part = match (&ty, &item) {
            (Type::Dbl | Type::I32, _) => "num",
            (Type::Bool, _) => "bool",
            (Type::Str, _) => "str",
            (_, Some(Type::Dbl | Type::I32)) => "arr",
            (_, Some(Type::Arr(t))) if matches!(**t, Type::Dbl | Type::I32) => "arr",
            _ => return None,
        };
        let start = if indicator { None } else { flat(&ty, &props["value"]).filter(|b| b.iter().any(|b| *b != 0)) };
        let (x, y) = ((number(&n["panel"], "x") / SCALE).round() + 10.0, (number(&n["panel"], "y") / SCALE).round() + 10.0);
        let (w, h) = match part { "num" => (72.0, 42.0), "bool" => (72.0, if indicator { 42.0 } else { 24.0 }), "str" => (150.0, 42.0), _ => (152.0, 152.0) };
        let name = letters(&label);
        let int32 = *ty.leaf() == Type::I32;
        let fill = |what: &str| -> Vec<u8> {
            match what {
                "box" => area(0, [x, y, x + w, y + h]).data,
                "line" => area(0, [0.0, 0.0, 7.0 + 6.0 * name.len() as f64, 17.0]).data,
                "label" => name.clone(),
                "text" => [&[name.len().min(255) as u8][..], &name[..name.len().min(255)]].concat(),
                "min" => if int32 { i32::MIN.to_be_bytes().to_vec() } else { f64::NEG_INFINITY.to_be_bytes().to_vec() },
                "max" => if int32 { i32::MAX.to_be_bytes().to_vec() } else { f64::INFINITY.to_be_bytes().to_vec() },
                "step" => if int32 { vec![0] } else { vec![0; 8] },
                _ => vec![],
            }
        };
        let own = self.types.of(&ty, &label);
        let types = match item {
            Some(_) => vec![own, self.types.of(&Type::I32, ""), own, self.types.of(ty.leaf(), "Numeric")],
            None => vec![own, own],
        };
        let id = self.id();
        let mut kids = self.part(&format!("{} {part}", if indicator && part != "arr" { "indicator" } else { "control" }), &fill, &types);
        if indicator && part == "arr" {
            kids.insert(0, raw(172, "01"));
            if let Some(q) = kids.iter_mut().find(|q| q.tag == 52) {
                q.kids.insert(0, raw(172, "01"));
                if let Some(f) = q.kids.iter_mut().find(|q| q.tag == 52).and_then(|q| q.kids.iter_mut().find(|q| q.tag == 172)) {
                    f.data = vec![6, 0x10, 1];
                }
            }
        }
        if ty.item().is_some_and(|t| t.item().is_some()) { self.second_index(&mut kids) }
        if let Some(b) = start { kids.push(leaf(571, b)) }
        if let Some(k) = kids.iter().find(|q| q.tag == 52).and_then(|q| q.id) { self.own_part.insert(text(n, "id").to_string(), k); }
        self.places.push(text(n, "id").to_string());
        self.panel.push(object(ITEM, 18, id, kids));
        Some((id, ty, indicator))
    }

    /// One of LabVIEW's graphs.
    fn graph(&mut self, n: &Value, kind: &str, label: &str, ty: Type) -> Option<(i32, Type, bool)> {
        let props = &n["props"];
        let numbers = |t: &Type| matches!(t, Type::Dbl | Type::I32);
        let row = |t: &Type| matches!(t, Type::Arr(t) if numbers(t));
        let pair = |t: &Type| matches!(t, Type::Cluster(q) if q.len() == 2 && q.iter().all(row));
        let deep = |t: &Type| matches!(t, Type::Arr(t) if row(t));
        let wave = |q: &[Type]| q.len() == 3 && q[..2].iter().all(numbers);
        let part = match kind {
            "chart" if numbers(&ty) || row(&ty) || matches!(&ty, Type::Cluster(q) if q.iter().all(numbers)) => "chart",
            "intensity_graph" if deep(&ty) => "intensity",
            "xy_graph" if pair(&ty) || ty.item().is_some_and(pair) => "graph",
            "graph" | "stat_graph" if row(&ty) || deep(&ty) || matches!(&ty, Type::Cluster(q) if wave(&q[..]) && (row(&q[2]) || deep(&q[2]))) || matches!(ty.item(), Some(Type::Cluster(q)) if wave(&q[..]) && row(&q[2])) => "graph",
            _ => { if std::env::var("VI_LOST").is_ok() { eprintln!("graph {kind} {label}: {ty}") } return None }
        };
        if kind == "stat_graph" && !matches!(text(props, "view"), "columns" | "rows") {
            self.notes.push(format!("“{label}” is a statistics plot, which LabVIEW does not have: the VI shows its values in a Waveform Graph."));
        }
        let own = self.types.of(&ty, label);
        let id = self.id();
        let (x, y) = ((number(&n["panel"], "x") / SCALE).round() + 10.0, (number(&n["panel"], "y") / SCALE).round() + 10.0);
        let (name, axes) = (letters(label), ["xlabel", "ylabel", "zlabel"].map(|k| letters(text(props, k))));
        let mut kids = self.part(part, &|what| match what {
            "label" => name.clone(),
            "box" => area(0, [x, y, x + 1.0, y + 1.0]).data,
            "x" => axes[0].clone(),
            "y" => axes[1].clone(),
            _ => axes[2].clone(),
        }, &[own]);
        if let Some(own) = kids.iter_mut().find(|q| q.tag == 52) {
            if kind == "xy_graph" { own.kids.retain(|q| q.tag != 90) }
            // As large as its parts are.
            let far = own.kids.iter().find(|q| q.tag == 194).into_iter().flat_map(|q| &q.kids).filter_map(|q| q.kids.iter().find(|q| q.tag == 14)).map(|q| place(&q.data.iter().map(|b| format!("{b:02x}")).collect::<String>())).fold([0.0f64; 2], |m, a| [m[0].max(a[2]), m[1].max(a[3])]);
            if let Some(b) = own.kids.iter_mut().find(|q| q.tag == 14) { *b = area(14, [x, y, x + far[0], y + far[1]]) }
            if let Some(k) = own.id { self.own_part.insert(text(n, "id").to_string(), k); }
        }
        self.places.push(text(n, "id").to_string());
        self.panel.push(object(ITEM, 18, id, kids));
        Some((id, ty, true))
    }

    /// A table shows two indices, one above the other.
    fn second_index(&mut self, kids: &mut [Ob]) {
        fn moved(o: &mut Ob, by: f64, down: bool) {
            if let Some(b) = o.kids.iter_mut().find(|q| q.tag == 14) {
                let a = place(&b.data.iter().map(|b| format!("{b:02x}")).collect::<String>());
                *b = area(14, [a[0], a[1] + if down { by } else { 0.0 }, a[2], a[3] + by]);
            }
        }
        fn anew(w: &mut Writer, o: &mut Ob) {
            if o.id.is_some() { o.id = Some(w.id()) }
            if o.tag == 283 { let k = w.types.heap[o.data.iter().fold(0usize, |a, b| a << 8 | *b as usize) - 1]; o.data = small(w.types.next(k)) }
            o.kids.iter_mut().for_each(|k| anew(w, k));
        }
        let Some(own) = kids.iter_mut().find(|q| q.tag == 52) else { return };
        if let Some(parts) = own.kids.iter_mut().find(|q| q.tag == 194) {
            let role = |o: &Ob| o.kids.iter().find(|q| q.tag == 192).map_or(0, |q| q.data.iter().fold(0, |a, b| a << 8 | *b as i64));
            if let Some(k) = parts.kids.iter().position(|q| q.class == Some(80)) {
                let mut lower = parts.kids[k].clone();
                anew(self, &mut lower);
                moved(&mut lower, 28.0, true);
                let at = lower.kids.iter().position(|q| q.tag == 192).map_or(0, |q| q + 1);
                lower.kids.insert(at, raw(193, "01"));
                parts.kids.insert(k, lower);
            }
            if let Some(q) = parts.kids.iter_mut().find(|q| role(q) == 0x1e) { moved(q, 28.0, false) }
        }
        for q in own.kids.iter_mut().filter(|q| matches!(q.tag, 502..=504)) {
            let first = q.kids[0].clone();
            q.kids.push(first);
        }
    }

    /// The type of what reaches an input.
    fn feed(&self, node: &str, port: &str, frame: Option<usize>) -> Option<Type> {
        let w = self.wires.iter().find(|w| w["to"]["node"] == node && w["to"]["port"] == port && frame.is_none_or(|f| w["frame"].as_u64().unwrap_or(0) as usize == f))?;
        self.given.get(&format!("{}:{}", text(&w["from"], "node"), text(&w["from"], "port"))).cloned()
    }
    fn end(&mut self, node: &str, port: &str, frame: Option<usize>, term: i32, at: [f64; 2], ty: Type) {
        self.ends.insert((node.into(), port.into(), frame), End { term, at, ty, constant: false });
    }

    /// A terminal of the front panel or a constant; both lie in a list of their own.
    fn terminal(&mut self, n: &Value, [ox, oy]: [f64; 2]) -> Option<Ob> {
        let (id, kind) = (text(n, "id"), text(n, "kind"));
        let (x, y) = ((number(n, "x") / SCALE - ox).round(), (number(n, "y") / SCALE - oy).round());
        if let "num_const" | "bool_const" | "str_const" = kind {
            let v = &n["props"]["value"];
            let (ty, part, value, shown) = match kind {
                "bool_const" => (Type::Bool, "bool", if *v == true { vec![1] } else { vec![0, 0] }, 1),
                "str_const" => { let s = letters(v.as_str().unwrap_or("")); (Type::Str, "str", [&(s.len() as u32).to_be_bytes()[..], &s].concat(), s.len()) }
                _ => {
                    let f = v.as_f64().or_else(|| Some(match v.as_str()? { "Inf" => f64::INFINITY, "-Inf" => f64::NEG_INFINITY, _ => f64::NAN })).unwrap_or(0.0);
                    if text(&n["props"], "rep") == "i32" { (Type::I32, "num", (f as i32).to_be_bytes().to_vec(), v.to_string().len()) } else { (Type::Dbl, "num", f.to_be_bytes().to_vec(), v.to_string().len()) }
                }
            };
            let (w, h) = if kind == "bool_const" { (16.0, 14.0) } else { (12.0 + 7.0 * (shown.clamp(1, 40) as f64), 19.0) };
            let k = self.types.of(&ty, "");
            let fill = |what: &str| if what == "box" { area(0, [x, y, x + w, y + h]).data } else { value.clone() };
            let (term, dco) = (self.id(), self.id());
            let mut kids = self.part(&format!("const {part}"), &fill, &[k, k]);
            fit(&mut kids, w);
            self.ends.insert((id.into(), "value".into(), None), End { term, at: [x + w / 2.0, y + (h / 2.0).floor()], ty, constant: true });
            return Some(object(ITEM, 21, term, vec![raw(172, "020040"), object(48, 19, dco, kids)]));
        }
        let (dco, ty, indicator) = self.control(n)?;
        let term = self.id();
        let label = object(127, 10, self.id(), vec![raw(172, "170142"), raw(192, "10"), raw(106, "1000"), raw(14, "ffef000000000040"), Ob { tag: 110, class: Some(600), kids: vec![raw(0, "fd95")], ..Ob::default() }, raw(80, "01000000"), raw(9, "01000000"), Ob { tag: 270, class: Some(1), kids: vec![raw(1, "008200"), raw(2, "4404"), raw(5, "01000000")], ..Ob::default() }]);
        self.end(id, "value", None, term, [x + 16.0, y + 8.0], ty);
        Some(object(ITEM, 22, term, vec![raw(172, if indicator { "028040" } else { "020040" }), refer(48, dco), area(14, [x, y, x + 32.0, y + 16.0]), label]))
    }

    /// The type an input takes: what reaches it, or what VIcraft's block says.
    fn input(&self, n: &Value, port: &str) -> Type {
        self.feed(text(n, "id"), port, None).unwrap_or_else(|| {
            let p = spec(text(n, "kind")).and_then(|s| s.inputs(&serde_json::from_value(n.clone()).ok()?).into_iter().find(|p| p.name == port));
            p.and_then(|p| Type::parse(&p.ty)).unwrap_or(Type::Dbl)
        })
    }
    fn output(&self, n: &Value, port: &str) -> Type {
        self.given.get(&format!("{}:{port}", text(n, "id"))).cloned().unwrap_or(Type::Dbl)
    }

    /// A function with a fixed picture, or one that grows; None if LabVIEW's is not known here.
    fn block(&mut self, n: &Value, [ox, oy]: [f64; 2], order: i64) -> Option<Ob> {
        let (id, kind) = (text(n, "id"), text(n, "kind"));
        let x = (number(n, "x") / SCALE - ox).round();
        let y = |h: f64| ((number(n, "y") + 20.0) / SCALE - oy - h / 2.0).round();
        if n["other"] == true { return None }
        let me = self.id();
        let mut terms = vec![];
        if let Some((number, ports)) = function(kind) {
            let line = FUNCTIONS.lines().find(|l| l.starts_with(&format!("{number} ")))?;
            let mut words = line.split(' ').skip(1);
            let (icon, flags) = (words.next()?, words.next()?);
            let shape: Vec<Vec<&str>> = words.map(|w| w.split(':').collect()).collect();
            // A picture smaller than the block lies in its middle.
            let far = |k: usize| shape.iter().map(|s| place(s[3])[k]).fold(0.0, f64::max);
            let (dx, dy, y) = (((32.0 - far(2)) / 2.0).round(), ((32.0 - far(3)) / 2.0).round(), y(32.0));
            for s in &shape {
                let index: i64 = s[1].parse().ok()?;
                let out = s[2] == "01";
                let port = ports.iter().find(|p| p.0 == index).map(|p| p.1).filter(|p| !p.starts_with('>'));
                let ty = match port {
                    None if number >= 8000 && matches!(index, 3 | 7 | 6) => PATH,
                    Some(p) if out => self.output(n, p),
                    Some(p) => self.input(n, p),
                    None => Type::I32,
                };
                let k = match (number, out) {
                    (1302 | 1327, _) => self.types.put(U32, &[0], ""),
                    (1167, true) => self.types.put(I16, &[0], ""),
                    _ => self.types.of(&ty, ""),
                };
                let (term, dco) = (self.id(), self.id());
                let mut kids = vec![];
                if s[2] != "-" { kids.push(raw(172, s[2])) }
                kids.push(int(283, self.types.next(k)));
                if s[4] != "-" { kids.push(raw(50, s[4])) }
                kids.push(area(266, place(s[3])));
                kids.push(raw(202, icon));
                if index > 0 { kids.push(int(191, index)) }
                if s[5] != "-" { kids.push(raw(120, s[5])) }
                if s[0] == "331" { kids.extend([raw(417, "40"), raw(418, "03"), raw(419, "02"), raw(420, "03")]) }
                terms.push(object(ITEM, 21, term, vec![raw(172, if out { "1000" } else { "009000" }), object(48, s[0].parse().ok()?, dco, kids)]));
                if let Some(p) = port {
                    let m = middle(place(s[3]));
                    let p = p.trim_start_matches('=');
                    let both = ports.iter().filter(|q| q.1 == p).count() == 2;
                    self.end(id, &if out && both { format!(">{p}") } else { p.to_string() }, None, term, [x + dx + m[0], y + dy + m[1]], ty);
                }
            }
            let mut kids = vec![];
            if flags != "-" { kids.push(raw(172, flags)) }
            kids.extend([list(268, terms), area(14, [x, y, x + 32.0, y + 32.0]), int(231, order), raw(27, "020003"), int(203, number), raw(202, icon)]);
            return Some(object(ITEM, 47, me, kids));
        }
        match kind {
            "formula_node" => return self.formula(n, [ox, oy], order, me),
            "vi_baud" | "serial_waiting" => return self.visa_property(n, [ox, oy], order, me),
            "feedback" => return self.feedback(n, [ox, oy], order, me),
            "local_read" | "local_write" => return self.local(n, [ox, oy], order, me),
            _ => {}
        }
        let table = |s: &Self, port: &str| s.input(n, port).item().is_some_and(|t| t.item().is_some());
        if kind == "array_subset" && table(self, "array") { return None }
        // Blocks that grow downwards: class, class of a terminal, height, then
        // each terminal's port, whether it is an output, flags and place.
        let count = n["props"]["n"].as_u64().unwrap_or(2).clamp(1, 64) as usize;
        let grow = |name: &str, left: bool| -> Vec<(String, bool, &str, Area)> {
            (0..count).map(|k| (format!("{name} {k}"), !left, if left { "-" } else { "01" }, [if left { 0.0 } else { 16.0 }, 8.0 * k as f64, if left { 16.0 } else { 32.0 }, 8.0 * (k + 1) as f64])).collect()
        };
        let whole = |name: &str, left: bool| (name.to_string(), !left, if left { "-" } else { "01" }, [if left { 0.0 } else { 16.0 }, 0.0, if left { 16.0 } else { 32.0 }, 8.0 * count as f64 + 1.0]);
        let one = |name: &str, out: bool, flags: &'static str, p: &str| (name.to_string(), out, flags, place(p));
        let (class, h, ports): (i32, f64, Vec<_>) = match kind {
            "array_build" => (58, 8.0 * count as f64 + 1.0, [vec![whole("array", false)], grow("element", true)].concat()),
            "str_concat" => (62, 8.0 * count as f64 + 1.0, [vec![whole("string", false)], grow("string", true)].concat()),
            "bundle" => (52, 8.0 * count as f64 + 1.0, [vec![(whole("cluster", false).0, true, "01", [24.0, 0.0, 32.0, 8.0 * count as f64 + 1.0])], grow("element", true)].concat()),
            "unbundle" => (54, 8.0 * count as f64 + 1.0, [vec![whole("cluster", true)], grow("element", false)].concat()),
            "array_index" if table(self, "array") => (68, 35.0, vec![one("array", false, "020000", "0000000000120010"), one("element", true, "01", "0000001000230020"), one("index", false, "200000", "00120000001a0010"), one("", false, "410000", "001a000000220010")]),
            "array_index" => (68, 27.0, vec![one("array", false, "020000", "0000000000120010"), one("element", true, "01", "00000010001b0020"), one("index", false, "600000", "00120000001a0010")]),
            "array_subset" => (72, 35.0, vec![one("array", false, "010000", "0000000000120010"), one("subarray", true, "01", "0000001000230020"), one("index", false, "-", "00120000001a0010"), one("length", false, "020000", "001a000000220010")]),
            "array_init" => (276, 27.0, vec![one("element", false, "020000", "0000000000120010"), one("array", true, "01", "00000010001b0020"), one("size", false, "-", "00120000001a0010")]),
            // One column of a table; the row is left open.
            "table_column" => (68, 35.0, vec![one("table", false, "020000", "0000000000120010"), one("values", true, "01", "0000001000230020"), one("", false, "210000", "00120000001a0010"), one("column", false, "400000", "001a000000220010")]),
            "array_append" => (58, 17.0, vec![one("array", true, "01", "0000001000110020"), one("array", false, "050000", "0000000000080010"), one("element", false, "-", "0008000000100010")]),
            "array_concat" => (58, 17.0, vec![one("array", true, "01", "0000001000110020"), one("a", false, "050000", "0000000000080010"), one("b", false, "050000", "0008000000100010")]),
            _ => return None,
        };
        let y = y(h);
        let mut dcos = vec![];
        let mut extra = None;
        for (port, out, flags, p) in &ports {
            let open = port.is_empty();
            let ty = if open { Type::I32 } else if *out { self.output(n, port) } else { self.input(n, port) };
            let k = self.types.of(&ty, "");
            let (term, dco) = (self.id(), self.id());
            dcos.push(dco);
            let mut kids = vec![];
            if *flags != "-" { kids.push(raw(172, flags)) }
            if class == 52 && *out {
                // Bundle's cluster has a second terminal, in its middle.
                let q = self.id();
                kids.push(list(268, vec![refer(ITEM, q), refer(ITEM, term)]));
                extra = Some(object(ITEM, 21, q, vec![raw(172, "020040"), refer(48, dco)]));
            }
            kids.push(int(283, self.types.next(k)));
            kids.push(area(266, *p));
            if class == 68 && *out { kids.push(raw(267, "00090000")) }
            terms.push(object(ITEM, 21, term, vec![raw(172, if *out || open { "1040" } else { "009040" }), object(48, class + 1, dco, kids)]));
            terms.extend(extra.take());
            let m = middle(*p);
            // Append To Array has an input and an output of one name.
            let name = if *out { format!(">{port}") } else { port.clone() };
            if !open { self.end(id, &name, None, term, [x + m[0], y + m[1]], ty) }
        }
        let mut kids = vec![list(268, terms), area(14, [x, y, x + 32.0, y + h]), int(231, order), raw(27, "020003")];
        let (rows, first) = if matches!(class, 68 | 72 | 276) { (dcos[2..if class == 68 { dcos.len() } else { 3 }].to_vec(), dcos[1]) } else { (dcos[1..].to_vec(), if class == 52 { dcos[1] } else { dcos[0] }) };
        kids.push(list(51, rows.into_iter().map(|q| refer(ITEM, q)).collect()));
        kids.push(refer(49, first));
        match class {
            68 | 276 => kids.push(refer(244, dcos[0])),
            72 => kids.extend([refer(111, dcos[0]), list(131, vec![refer(ITEM, dcos[3])])]),
            _ => {}
        }
        Some(object(ITEM, class, me, kids))
    }

    /// A Property Node of a VISA session: sets its speed, or tells how much has come.
    fn visa_property(&mut self, n: &Value, [ox, oy]: [f64; 2], order: i64, me: i32) -> Option<Ob> {
        let id = text(n, "id");
        let (row, name, code, shown, out) = if text(n, "kind") == "vi_baud" { ("baud rate", "Serial Settings:Baud Rate", "3fff0021", "Baud Rate", false) } else { ("bytes", "Serial Settings:Number of Bytes at Serial Port", "3fff00ac", "Bytes at Port", true) };
        let (x, y) = ((number(n, "x") / SCALE - ox).round(), (number(n, "y") / SCALE - oy).round());
        let w = 24.0 + 6.0 * shown.len() as f64;
        let rows: [(&str, bool, Type, &str, Area); 4] = [
            ("port", false, Type::Serial, "010000", [0.0, 0.0, 13.0, 9.0]), ("port", true, Type::Serial, "040001", [w - 13.0, 0.0, w, 9.0]),
            ("error in", false, Type::Err, "020000", [0.0, 9.0, 13.0, 18.0]), ("error out", true, Type::Err, "080001", [w - 13.0, 9.0, w, 18.0])];
        let (mut terms, mut numbers) = (vec![], vec![]);
        for (port, given, ty, flags, a) in rows {
            let (term, dco) = (self.id(), self.id());
            numbers.push(dco);
            let kind = self.typed(&ty);
            let mut kids = if given { vec![] } else { vec![raw(172, "008000")] };
            kids.push(object(48, 142, dco, vec![raw(172, flags), kind, area(266, a)]));
            terms.push(object(ITEM, 21, term, kids));
            let m = middle(a);
            self.end(id, &if given { format!(">{port}") } else { port.to_string() }, None, term, [x + m[0], y + m[1]], ty);
        }
        let (term, dco, item) = (self.id(), self.id(), self.id());
        let k = self.types.put(U32, &[0], shown);
        let types = [self.types.next(k), self.types.next(k), self.types.next(k)];
        let a = [0.0, 18.0, w, 35.0];
        let mut kids = vec![];
        if out { kids.push(raw(172, "01")) }
        kids.extend([int(283, types[0]), area(266, a), list(205, vec![]), list(206, vec![object(ITEM, 272, item, vec![raw(172, "1000"), int(175, types[1]), int(316, types[2]), leaf(530, name.as_bytes()), raw(531, code)])])]);
        let row_term = if out { vec![] } else { vec![raw(172, "008000")] };
        terms.push(object(ITEM, 21, term, row_term.into_iter().chain([object(48, 141, dco, kids)]).collect()));
        self.end(id, &if out { format!(">{row}") } else { row.to_string() }, None, term, [x + if out { w - 3.0 } else { 3.0 }, y + 26.0], Type::I32);
        let refs = |q: &[i32]| q.iter().map(|&q| refer(ITEM, q)).collect::<Vec<_>>();
        Some(object(ITEM, 140, me, vec![raw(172, "200280"), list(268, terms), area(14, [x, y, x + w, y + 35.0]), int(231, order), raw(27, "130003"), list(51, refs(&[dco])), list(197, refs(&numbers)), leaf(165, *b"Instr"), int(170, 0x01b4)]))
    }

    /// A Formula Node: its text, and a terminal with a name for each variable.
    fn formula(&mut self, n: &Value, [ox, oy]: [f64; 2], order: i64, me: i32) -> Option<Ob> {
        let id = text(n, "id");
        let names = |f: &str| n["props"][f].as_array().map_or(vec![], |q| q.iter().map(|q| q.as_str().unwrap_or("").to_string()).collect::<Vec<_>>());
        let (ins, outs) = (names("ins"), names("outs"));
        let code = letters(&n["props"]["code"].as_str().unwrap_or("").replace("\r\n", "\n").replace('\n', "\r"));
        let (x, y) = ((number(n, "x") / SCALE - ox).round(), (number(n, "y") / SCALE - oy).round());
        let (w, h) = ((number(n, "w") / SCALE).round().max(100.0), (number(n, "h") / SCALE).round().max(19.0 * ins.len().max(outs.len()) as f64 + 10.0));
        let words = |s: Vec<u8>, flags: &str, place: &str, colour: &str| Ob { class: Some(1), kids: vec![raw(1, "0600"), raw(2, flags), leaf(3, s), raw(4, place), raw(5, "00ffffff"), list(6, vec![Ob { tag: ITEM, class: Some(0), kids: vec![raw(10, colour)], ..Ob::default() }])], ..Ob::default() };
        let mut terms = vec![];
        for (k, name, out) in ins.iter().enumerate().map(|(k, q)| (k, q, false)).chain(outs.iter().enumerate().map(|(k, q)| (k, q, true))) {
            let port = format!("{} {k}", if out { "out" } else { "in" });
            let ty = if out { self.output(n, &port) } else { self.input(n, &port) };
            let (term, dco) = (self.id(), self.id());
            let wide = 8.0 + 6.0 * name.len() as f64;
            let top = 5.0 + 19.0 * k as f64;
            let place = if out { [w - wide, top, w, top + 19.0] } else { [0.0, top, wide, top + 19.0] };
            let mut kids = if out { vec![raw(172, "05")] } else { vec![] };
            let t = self.types.of(&ty, "");
            kids.extend([int(283, self.types.next(t)), area(266, place), Ob { tag: 287, ..words(letters(name), if out { "4413" } else { "4403" }, "00010001ffffffff", if *ty.leaf() == Type::I32 { "000000ff" } else { "00ff7f00" }) }]);
            terms.push(object(ITEM, 21, term, vec![raw(172, if out { "1040" } else { "009040" }), object(48, 75, dco, kids)]));
            let m = middle(place);
            self.end(id, &port, None, term, [x + if out { w - 1.0 } else { m[0].min(4.0) }, y + m[1]], ty);
        }
        let mut text = words(code, "014402", "00070011ffedff91", "00000000");
        text.kids.truncate(5);
        let mut empty = words(vec![0], "010012", "00070011ffedff91", "007f7f7f");
        empty.kids[0] = raw(1, "20");
        Some(object(ITEM, 74, me, vec![raw(172, "010000"), list(268, terms), area(14, [x, y, x + w, y + h]), int(231, order), Ob { tag: 391, ..empty }, Ob { tag: 86, ..text }, area(43, [x + 8.0, y + 8.0, x + w - 8.0, y + h - 8.0]), raw(76, "1d"), raw(80, "007f7f7f"), raw(9, "00ffffff")]))
    }
    /// A Feedback Node: an arrow that gives and, in a node of its own, takes.
    fn feedback(&mut self, n: &Value, [ox, oy]: [f64; 2], order: i64, me: i32) -> Option<Ob> {
        let id = text(n, "id");
        let ty = self.output(n, "value");
        let (x, y) = ((number(n, "x") / SCALE - ox).round(), (number(n, "y") / SCALE - oy).round());
        let k = self.types.of(&ty, "");
        let [get, start, put, get_dco, start_dco, put_dco, half] = [0; 7].map(|_| self.id());
        let types = [0; 3].map(|_| self.types.next(k));
        let delay = n["props"]["delay"].as_i64().unwrap_or(1).max(1);
        let place = [x, y, x + 32.0, y + 24.0];
        // LabVIEW's arrow points to the left: what is new comes in at the right.
        for (port, term, at, out) in [("new value", put, [x + 28.0, y + 6.0], false), ("initial value", start, [x + 16.0, y + 20.0], false), ("value", get, [x + 4.0, y + 6.0], true)] {
            self.end(id, &if out { format!(">{port}") } else { port.to_string() }, None, term, at, ty.clone());
        }
        self.beside.push(object(ITEM, 368, half, vec![
            list(268, vec![object(ITEM, 21, put, vec![raw(172, "029000"), object(48, 325, put_dco, vec![raw(172, "01"), int(283, types[2]), area(266, [0.0, 0.0, 32.0, 12.0]), raw(267, "00000004"), raw(265, "00d2"), list(140, vec![refer(ITEM, get_dco), refer(ITEM, start_dco)])])])]),
            area(14, place), int(231, order + 1), refer(596, me)]));
        Some(object(ITEM, 330, me, vec![raw(172, "200200"),
            list(268, vec![
                object(ITEM, 21, get, vec![raw(172, "021100"), object(48, 324, get_dco, vec![int(283, types[0]), area(266, [x, y, x + 16.0, y + 12.0]), raw(267, "0000fffc"), raw(265, "00d1"), refer(216, put_dco)])]),
                object(ITEM, 21, start, vec![raw(172, "1100"), object(48, 326, start_dco, vec![int(283, types[1]), area(266, [x, y + 12.0, x + 32.0, y + 24.0]), raw(267, "00020000"), raw(265, "00d5"), refer(216, put_dco)])])]),
            area(14, place), int(231, order), int(577, delay), refer(595, half)]))
    }
    /// A local variable; which control it means is known once all are placed.
    fn local(&mut self, n: &Value, [ox, oy]: [f64; 2], order: i64, me: i32) -> Option<Ob> {
        let of = text(&n["props"], "of");
        let c = self.nodes.iter().find(|q| q["id"] == of)?;
        let writes = text(n, "kind") == "local_write";
        let ty = if writes { self.input(n, "value") } else { self.output(n, "value") };
        let label = Some(text(c, "label")).filter(|l| !l.is_empty()).map_or_else(|| title(text(c, "kind")), str::to_string);
        let (x, y, w) = ((number(n, "x") / SCALE - ox).round(), (number(n, "y") / SCALE - oy).round(), 20.0 + 7.0 * label.chars().count() as f64);
        let (term, dco) = (self.id(), self.id());
        let k = self.types.of(&ty, &label);
        let mut kids = if writes { vec![] } else { vec![raw(172, "01")] };
        // Replaced in `write` by its place in the list of controls.
        kids.extend([int(283, self.types.next(k)), area(266, [0.0, 0.0, w, 19.0]), leaf(189, of.as_bytes().to_vec())]);
        self.end(text(n, "id"), "value", None, term, [x + if writes { 4.0 } else { w - 4.0 }, y + 9.0], ty);
        self.locals = true;
        Some(object(ITEM, 50, me, vec![raw(172, "0200"), list(268, vec![object(ITEM, 21, term, vec![raw(172, if writes { "009000" } else { "1000" }), object(48, 103, dco, kids)])]), area(14, [x, y, x + w, y + 19.0]), int(231, order), raw(27, "020003")]))
    }

    fn structure(&mut self, n: &Value, [ox, oy]: [f64; 2], order: i64) -> Ob {
        let (id, kind) = (text(n, "id"), text(n, "kind"));
        let (ax, ay) = ((number(n, "x") / SCALE).round(), (number(n, "y") / SCALE).round());
        let (w, h) = ((number(n, "w") / SCALE).round().max(60.0), (number(n, "h") / SCALE).round().max(50.0));
        let (x, y) = (ax - ox, ay - oy);
        let me = self.id();
        let labels: Vec<String> = n["props"]["frames"].as_array().map_or(vec![], |q| q.iter().map(|q| q.as_str().unwrap_or("").to_string()).collect());
        // Both show one frame of several.
        let event = kind == "event";
        let many = kind == "case" || event;
        let frames = if many { labels.len().max(1) } else { 1 };
        let side = if many { "42" } else { "22" };
        // What each frame's own list of terminals gets.
        let mut inside: Vec<Vec<Ob>> = vec![vec![]; frames];
        let (mut outer, mut tunnels, mut shifts, mut fields) = (vec![], vec![], vec![], vec![]);
        // One thing on the border: its terminals inside, the one outside, and what it is.
        struct Rim<'s> { class: i32, flags: &'s str, place: Area, inner: &'s str, port_in: Option<String>, outer: Option<(&'s str, String)>, ty: Type, inner_ty: Type, more: Vec<Ob> }
        let mut rim = |s: &mut Self, dco: i32, r: Rim| -> (Ob, Option<Ob>) {
            let m = middle(r.place);
            let mut all = vec![];
            for (f, list) in inside.iter_mut().enumerate() {
                let q = s.id();
                all.push(refer(ITEM, q));
                list.push(object(ITEM, 21, q, vec![raw(172, r.inner), refer(48, dco)]));
                if let Some(p) = &r.port_in { s.end(id, p, Some(f), q, m, r.inner_ty.clone()) }
            }
            let out = r.outer.map(|(flags, port)| {
                let q = s.id();
                all.push(refer(ITEM, q));
                s.end(id, &port, None, q, [x + m[0], y + m[1]], r.ty.clone());
                (q, flags)
            });
            let mut kids = vec![];
            if r.flags != "-" { kids.push(raw(172, r.flags)) }
            kids.push(list(268, all));
            let mut more = r.more;
            let own = more.iter().position(|q| q.tag == 283).map(|k| more.remove(k));
            kids.push(match own { Some(q) => q, None => s.typed(&r.ty) });
            kids.push(area(266, r.place));
            kids.extend(more);
            let o = Ob { tag: 48, class: Some(r.class), id: Some(dco), kids, ..Ob::default() };
            match out {
                Some((q, flags)) => (refer(48, dco), Some(object(ITEM, 21, q, vec![raw(172, flags), o]))),
                None => (o, None),
            }
        };
        let hang = |y: f64, high: f64| y.clamp(0.0, h - high).round();
        match kind {
            "for" => {
                let d = self.id();
                outer.extend(rim(self, d, Rim { class: 38, flags: "-", place: [0.0, 0.0, 16.0, 16.0], inner: "020000", port_in: Some("n".into()), outer: Some(("8040", "N".into())), ty: Type::I32, inner_ty: Type::I32, more: vec![raw(50, "0200"), raw(265, "02")] }).1);
                fields.push(refer(414, d));
            }
            "case" => {
                let d = self.id();
                let ty = self.feed(id, "?", None).unwrap_or(Type::Bool);
                let ty = if ty == Type::Dbl { Type::I32 } else { ty };
                let m = (h / 2.0).round();
                outer.extend(rim(self, d, Rim { class: 46, flags: "-", place: [0.0, m - 6.0, 8.0, m + 6.0], inner: "420000", port_in: None, outer: Some(("400040", "?".into())), ty: ty.clone(), inner_ty: ty.clone(), more: vec![raw(265, "05")] }).1);
                fields.push(refer(21, d));
                fields.extend(self.cases(&labels, &ty));
            }
            "event" => {
                // Where events could be registered while it runs: a pair, unused.
                let (a, b) = (self.id(), self.id());
                for (d, other, flags, inner, place) in [(a, b, "010000", "00820000", [0.0, 20.0, 14.0, 32.0]), (b, a, "01", "00820000", [w - 14.0, 20.0, w, 32.0])] {
                    let k = self.types.put(0x70, &[0, 0x17, 0, 0, 0, 0], "Event Registration Refnum");
                    let ty = int(283, self.types.next(k));
                    outer.extend(rim(self, d, Rim { class: 215, flags, place, inner, port_in: None, outer: Some(("00801040", format!("events {d}"))), ty: Type::I32, inner_ty: Type::I32, more: vec![ty, raw(265, "00d6"), refer(178, other)] }).1);
                }
                let d = self.id();
                outer.extend(rim(self, d, Rim { class: 216, flags: "-", place: [0.0, 0.0, 14.0, 15.0], inner: "020000", port_in: None, outer: Some(("009040", "timeout".into())), ty: Type::I32, inner_ty: Type::I32, more: vec![raw(265, "00d7")] }).1);
                fields.push(refer(21, a));
                let shown = (n["show"].as_i64().unwrap_or(0).max(0) as usize).min(frames - 1);
                fields.push(self.frame_name(&format!(" [{shown}] {} ", labels.get(shown).map_or("", |s| s).split(',').map(|w| w.split(':').next().unwrap_or("")).collect::<Vec<_>>().join("; "))));
                fields.push(refer(275, d));
            }
            _ => {}
        }
        if !many {
            let d = self.id();
            let mut o = rim(self, d, Rim { class: 36, flags: "-", place: [10.0, h - 26.0, 26.0, h - 10.0], inner: "020140", port_in: Some("i".into()), outer: None, ty: Type::I32, inner_ty: Type::I32, more: vec![raw(265, "01")] }).0;
            o.tag = 137;
            fields.push(o);
        }
        if kind == "while" {
            let d = self.id();
            let mut o = rim(self, d, Rim { class: 37, flags: "010001", place: [w - 34.0, h - 30.0, w - 18.0, h - 14.0], inner: "028140", port_in: Some("stop".into()), outer: None, ty: Type::Bool, inner_ty: Type::Bool, more: vec![raw(265, "00c0")] }).0;
            o.tag = 415;
            fields.push(o);
        }
        for q in n["tunnels"].as_array().into_iter().flatten() {
            let (t, at) = (text(q, "id"), (number(q, "y") / SCALE).round());
            let port = |s: &str| format!("{t}:{s}");
            let given = |s: &Self, p: &str| s.given.get(&format!("{id}:{t}:{p}")).cloned().unwrap_or(Type::Dbl);
            match text(q, "kind") {
                "shift" => {
                    let y = hang(at - 6.0, 12.0);
                    let (right, left) = (self.id(), self.id());
                    let ty = given(self, "get");
                    if q["more"].as_u64().unwrap_or(0) > 0 {
                        self.notes.push("A shift register that goes back several turns has only its first left side.".into());
                    }
                    outer.extend(rim(self, right, Rim { class: 40, flags: "01", place: [w - 16.0, y, w, y + 12.0], inner: "028000", port_in: Some(port("put")), outer: Some(("40", port("out"))), ty: ty.clone(), inner_ty: ty.clone(), more: vec![raw(267, "0000fffc"), raw(265, "04"), list(140, vec![refer(ITEM, left)])] }).1);
                    outer.extend(rim(self, left, Rim { class: 39, flags: "-", place: [0.0, y, 16.0, y + 12.0], inner: "020000", port_in: Some(port("get")), outer: Some(("008040", port("init"))), ty: ty.clone(), inner_ty: ty, more: vec![raw(267, "00000004"), raw(265, "03"), refer(216, right)] }).1);
                    shifts.push(refer(ITEM, right));
                }
                way => {
                    let out = way == "out";
                    let y = hang(at - 4.0, 9.0);
                    let d = self.id();
                    let index = q["index"] == true;
                    let (a, b) = if out { ("a", "b") } else { ("b", "a") };
                    let ty = if out { given(self, "b") } else { self.feed(id, &port("a"), None).unwrap_or(Type::Dbl) };
                    let inner_ty = if index { ty.item().cloned().unwrap_or(ty.clone()) } else { ty.clone() };
                    let flags = match (kind, out, index, q["default"] == true) {
                        ("case" | "event", true, _, true) => "300801",
                        (_, true, true, _) => "01000801",
                        (_, false, true, _) => "01000800",
                        (_, true, ..) => "0801",
                        _ => "0800",
                    };
                    if q["when"] == true || q["join"] == true {
                        self.notes.push("A loop tunnel that joins arrays or takes values on a condition is an ordinary indexing tunnel in the VI.".into());
                    }
                    let inner = format!("{side}{}", if out { "8000" } else { "0000" });
                    let outside = format!("{}0{}", if many { "4" } else { "2" }, if out { "0040" } else { "8040" });
                    let place = if out { [w - 9.0, y, w, y + 9.0] } else { [0.0, y, 9.0, y + 9.0] };
                    let own = (index || kind == "for").then(|| (self.id(), self.typed(&inner_ty)));
                    let mut term = rim(self, d, Rim { class: if many { 45 } else { 34 }, flags, place, inner: &inner, port_in: Some(port(a)), outer: Some((&outside, port(b))), ty, inner_ty, more: vec![] }).1.unwrap();
                    if let Some((q, ty)) = own {
                        let o = term.kids.last_mut().unwrap();
                        let same = o.kids.iter().find(|q| q.tag == 268).unwrap().clone();
                        o.kids.push(object(117, 35, q, if index { vec![raw(172, if out { "01000001" } else { "01000000" }), same, ty, refer(139, d)] } else { vec![same, ty, refer(139, d)] }));
                        // One element each turn, not the last value only.
                        if index { o.kids.push(raw(607, "01")) }
                        o.kids.push(raw(608, "01"));
                    }
                    outer.push(term);
                    tunnels.push(refer(ITEM, d));
                }
            }
        }
        let mut told = vec![];
        if event {
            for f in 0..frames { let q = self.event_data(n, f, [x, y], h); told.push(q) }
        }
        let diagrams = inside.into_iter().enumerate().map(|(f, terms)| self.diagram(Some((id, f)), [ax, ay], terms)).collect();
        let (class, flags) = match kind { "for" => (32, "10004000"), "while" => (33, "10004200"), "event" => (213, "10014280"), _ => (44, "10010280") };
        let mut kids = vec![raw(172, flags), list(268, outer), area(14, [x, y, x + w, y + h]), int(231, order), raw(27, "020003"), area(43, [x + 6.0, y + 6.0, x + w - 6.0, y + h - 6.0]), list(280, tunnels)];
        if many {
            let shown = n["show"].as_i64().unwrap_or(0).clamp(0, frames as i64 - 1);
            if shown > 0 { kids.push(int(46, shown)) }
        }
        kids.push(list(63, diagrams));
        if kind == "while" { kids.push(raw(250, "007f7f7f")) }
        if event {
            kids.push(raw(250, "00ffffe5"));
            kids.extend(fields);
            kids.push(list(47, told.iter().map(|q| refer(ITEM, *q)).collect()));
            kids.push(list(82, vec![refer(ITEM, 0); frames]));
            kids.push(self.event_list(&labels));
            kids.push(raw(591, "009c"));
            return object(ITEM, class, me, kids);
        }
        if kind != "case" {
            // The order LabVIEW keeps them in.
            fields.sort_by_key(|o| [137, 415, 414].iter().position(|&t| t == o.tag));
            fields.push(list(243, shifts));
            fields.push(list(611, vec![]));
            if kind == "while" { fields.push(list(51, vec![])) } else { fields.extend([raw(573, "00"), raw(580, "00"), raw(594, ""), raw(600, "")]) }
        }
        kids.extend(fields);
        object(ITEM, class, me, kids)
    }

    /// The text on top of a structure that shows one frame of several.
    fn frame_name(&mut self, text: &str) -> Ob {
        object(227, 149, self.id(), vec![raw(172, "240131"), raw(192, "50"), raw(144, "09"), raw(106, "34"), raw(14, "0000005d00110099"), Ob { tag: 110, class: Some(600), kids: vec![raw(0, "f5")], ..Ob::default() }, raw(9, "00ffffff"), Ob { tag: 270, class: Some(1), kids: vec![raw(2, "4501"), leaf(3, letters(text)), raw(5, "00ffffff")], ..Ob::default() }, raw(161, "0a")])
    }

    /// What each frame of an Event Structure waits for. A control goes by the
    /// number of what it is made of; that is put in last, see `point`.
    fn event_list(&mut self, labels: &[String]) -> Ob {
        let mut all: Vec<[Ob; 9]> = vec![];
        for (f, label) in labels.iter().enumerate() {
            for w in label.split(',').map(str::trim).filter(|w| !w.is_empty()) {
                let (what, of) = w.split_once(':').unwrap_or((w, ""));
                let panel = of == "*";
                let code: i64 = match what {
                    "timeout" => 1, "change" => 2, "mouse_up" => 8, "mouse_move" => 9, "key_up" => 12, "mouse_leave" => 14, "mouse_enter" => 15, "mouse_down" => 18, "resize" if panel => 19, "activate" if panel => 33,
                    _ => 0,
                };
                if code == 0 || panel && !matches!(what, "resize" | "activate") {
                    let title = crate::model::events().get(what).map_or(what, |e| &e.title);
                    let s = format!("An Event Structure waits for {}, which VIcraft cannot write yet. In LabVIEW: right-click its frame ▸ Edit Events.", if what == "user" { format!("the user event “{of}”") } else if panel { format!("“{title}” on the whole panel") } else { format!("“{title}”") });
                    if !self.notes.contains(&s) { self.notes.push(s) }
                    continue;
                }
                let (source, wide) = match what { "timeout" => (4, "01"), _ if panel => (5, "02"), _ => (3, "04") };
                let of = if source == 3 { self.locals = true; leaf(6, [b"@", of.as_bytes()].concat()) } else { raw(6, "00") };
                all.push([int(0, f as i64), int(1, source), raw(2, "01"), raw(3, "00"), leaf(4, (0x4000_0000 + code as u32).to_be_bytes().to_vec()), raw(5, wide), of, raw(7, ""), raw(8, "00")]);
            }
        }
        if let Some(q) = all.last_mut() { q[2] = raw(2, "80000001") }
        list(570, all.into_iter().map(|kids| Ob { tag: ITEM, class: Some(929), kids: kids.into(), ..Ob::default() }).collect())
    }

    /// The node in a frame that gives what the event tells; its number.
    fn event_data(&mut self, n: &Value, f: usize, [x, y]: [f64; 2], h: f64) -> i32 {
        let id = text(n, "id").to_string();
        let label = text_at(&n["props"]["frames"], f);
        let used = |p: &str| self.wires.iter().any(|w| w["from"]["node"] == id.as_str() && w["from"]["port"] == p && w["frame"].as_u64().unwrap_or(0) as usize == f);
        let (old, new) = (format!("old:{f}"), format!("new:{f}"));
        let changes = !label.is_empty() && label.split(',').all(|w| w.trim().starts_with("change:"));
        let value = self.given.get(&format!("{id}:{new}")).or(self.given.get(&format!("{id}:{old}"))).cloned().filter(|_| changes);
        let time = used("time");
        let ports: Vec<(i64, String, Type)> = [(2, "time".to_string(), Type::I32)].into_iter().filter(|_| time)
            .chain(value.iter().flat_map(|t| [(5, old.clone(), t.clone()), (6, new.clone(), t.clone())]).filter(|q| used(&q.1))).collect();
        if self.wires.iter().any(|w| w["from"]["node"] == id.as_str() && w["frame"].as_u64().unwrap_or(0) as usize == f && w["parent"] == id.as_str() && w["from"]["port"].as_str().is_some_and(|p| crate::model::gives(label).iter().any(|g| p == format!("{}:{f}", g.0)))) {
            let s = "Where the mouse is, which key it was and the like come from the Event Data Node in LabVIEW: VIcraft leaves those wires out.".to_string();
            if !self.notes.contains(&s) { self.notes.push(s) }
        }
        // Event Data: Source, Type, Time, CtlRef, one that does not show, OldVal, NewVal.
        let source = [&[0, 0, 0, 0, 0, 0, 0, 1, 15][..], b"eventsource.ctl", &[0, 0x11, 0x40, U32, 0, 6], b"Source\0"].concat();
        let mut parts = vec![self.types.put(0xf1, &source, ""), self.types.put(U32, &[0], "Type"), self.types.put(U32, &[0], "Time")];
        if let Some(t) = &value {
            parts.push(self.types.put(0x70, &[0, 8, 0, 0, 0, 6, 0, 0], "CtlRef"));
            parts.push(self.types.put(0x65, &[0, 0x2c], ""));
            parts.push(self.types.of(t, "OldVal"));
            parts.push(self.types.of(t, "NewVal"));
        }
        let body: Vec<u8> = std::iter::once(parts.len()).chain(parts.iter().copied()).flat_map(|k| (k as u16).to_be_bytes()).collect();
        let cluster = self.types.put(0x50, &body, "Event Data");
        let (me, agg) = (self.id(), self.id());
        let term = self.id();
        let mut terms = vec![object(ITEM, 21, term, vec![raw(172, "00801040"), object(48, 98, agg, vec![int(283, self.types.next(cluster)), area(266, [-330.0, -44.0, -330.0, -44.0])])])];
        let ports = if ports.is_empty() { vec![(0, String::new(), Type::I32)] } else { ports };
        let (left, top) = (8.0, (h - 17.0 * ports.len() as f64 - 14.0).max(20.0));
        let mut shown = vec![];
        for (row, (element, port, ty)) in ports.iter().enumerate() {
            let (term, d) = (self.id(), self.id());
            let k = self.types.next(parts[*element as usize]);
            let place = [8.0, 17.0 * row as f64, 52.0, 17.0 * (row + 1) as f64];
            let mut kids = vec![raw(172, "01"), int(283, k), area(266, place)];
            if *element > 0 { kids.push(int(107, *element)) }
            terms.push(object(ITEM, 21, term, vec![raw(172, "1040"), object(48, 98, d, kids)]));
            shown.push(refer(ITEM, d));
            let m = middle(place);
            if !port.is_empty() { self.end(&id, port, Some(f), term, [x + left + m[0], y + top + m[1]], ty.clone()) }
        }
        let high = 17.0 * ports.len() as f64 + 1.0;
        let node = object(ITEM, 214, me, vec![raw(172, "150000"), list(268, terms), area(14, [left, top, left + 52.0, top + high]), raw(231, "02"), list(51, shown), refer(49, agg)]);
        self.told.insert((id, f), node);
        me
    }

    /// Which value goes to which frame, from labels such as "1, 3..5, Default".
    fn cases(&mut self, labels: &[String], ty: &Type) -> Vec<Ob> {
        let label = self.frame_name(&format!(" {} ", labels.first().map_or("", |s| s)));
        let (mut ranges, mut words, mut default) = (vec![], vec![], None);
        for (f, l) in labels.iter().enumerate() {
            for w in l.split(',').map(str::trim).filter(|w| !w.is_empty()) {
                let plain = w.trim_matches('"');
                let (a, b) = match ty {
                    _ if w.eq_ignore_ascii_case("default") => { default = Some(f as i64); continue }
                    Type::Bool => { let v = plain.eq_ignore_ascii_case("true") as i64; (v, v) }
                    Type::Err => { let v = plain.to_lowercase().starts_with("error") as i64; (v, v) }
                    Type::Str => { words.push(leaf(ITEM, letters(plain))); let v = words.len() as i64 - 1; (v, v) }
                    _ => match w.split_once("..") {
                        Some((a, b)) => (a.trim().parse().unwrap_or(i32::MIN as i64), b.trim().parse().unwrap_or(i32::MAX as i64)),
                        None => { let v = w.parse().unwrap_or(0); (v, v) }
                    },
                };
                ranges.push(Ob { tag: ITEM, class: Some(930), kids: vec![int(0, a), int(1, b), raw(2, "00"), raw(3, "00"), int(4, f as i64)], ..Ob::default() });
            }
        }
        let mut out = vec![label, int(566, labels.len() as i64)];
        if let Some(d) = default { out.push(int(565, d)) }
        out.extend([list(567, ranges), list(569, words), raw(583, "109c")]);
        out
    }

    fn diagram(&mut self, home: Option<(&str, usize)>, origin: [f64; 2], mut terms: Vec<Ob>) -> Ob {
        let me = if home.is_none() { 3 } else { self.id() };
        let here = |q: &&Value| q["parent"].as_str() == home.map(|h| h.0) && (home.is_none() || q["frame"].as_u64().unwrap_or(0) as usize == home.unwrap().1);
        let nodes: Vec<&Value> = self.nodes.iter().filter(here).collect();
        let mut blocks: Vec<Ob> = home.and_then(|h| self.told.remove(&(h.0.to_string(), h.1))).into_iter().collect();
        let mut order = 2 * blocks.len() as i64;
        for n in nodes {
            order += 2;
            let kind = text(n, "kind");
            let done = match kind {
                "decor" | "wire_end" => continue,
                "while" | "for" | "case" | "event" => Some(self.structure(n, origin, order)),
                _ if kind.ends_with("_const") || spec(kind).is_some() && n["panel"].is_object() => match self.terminal(n, origin) {
                    Some(t) => { terms.push(t); continue }
                    None => None,
                },
                _ => self.block(n, origin, order),
            };
            match done {
                Some(o) => { blocks.push(o); blocks.append(&mut self.beside) }
                None => {
                    let t = if kind == "subvi" { format!("the sub-VI “{}”", text(n, "label")) } else { title(kind) };
                    if !self.left_out.contains(&t) { self.left_out.push(t) }
                }
            }
        }
        // One wire for all that hangs on an output.
        let mut signals: Vec<(End, Vec<End>)> = vec![];
        let mut known: HashMap<String, usize> = HashMap::new();
        for w in self.wires.iter().filter(here) {
            let find = |e: &Value| {
                let inside = home.filter(|h| e["node"] == h.0).map(|h| h.1);
                self.ends.get(&(text(e, "node").to_string(), text(e, "port").to_string(), inside)).cloned()
            };
            let out = json!({ "node": w["from"]["node"], "port": format!(">{}", text(&w["from"], "port")) });
            let (Some(a), Some(b)) = (find(&out).or_else(|| find(&w["from"])), find(&w["to"])) else { self.lost += 1; continue };
            let key = format!("{}", a.term);
            let k = *known.entry(key).or_insert_with(|| { signals.push((a, vec![])); signals.len() - 1 });
            signals[k].1.push(b);
        }
        let mut wires = vec![];
        for (from, to) in signals {
            let (path, to) = path(&from, to);
            let ends = std::iter::once(from.term).chain(to.iter().map(|e| e.term)).map(|t| refer(ITEM, t)).collect();
            wires.push(object(ITEM, 23, self.id(), vec![list(268, ends), raw(246, if from.constant { "21" } else { "01" }), leaf(456, path), leaf(128, look(&from.ty, from.constant))]));
        }
        let front = if home.is_none() { 7 } else { self.id() };
        let layers = blocks.iter().map(|b| b.id.unwrap()).chain(terms.iter().filter(|t| t.class == Some(22) || matches!(&t.kids[..], [_, o] if o.class == Some(19))).map(|t| t.id.unwrap())).map(|q| refer(ITEM, q)).collect();
        let [ox, oy] = origin;
        let list_of = object(ITEM, 29, front, vec![raw(172, "4000"), list(268, terms), area(14, [-ox, -oy, -ox, -oy]), raw(231, "01"), raw(27, "020003")]);
        blocks.insert(0, list_of);
        let kids = vec![raw(172, if home.is_none() { "084000" } else { "4000" }), list(303, layers), list(164, blocks), list(233, wires), raw(9, "00ffffff"), raw(83, if home.is_none() { "01" } else { "03" })];
        object(if home.is_none() { 214 } else { ITEM }, 27, me, kids)
    }
}

/// Tells each local variable which control it means: they are counted from the last.
fn point(o: &mut Ob, places: &[String]) {
    if o.tag == 189 && o.data.len() > 1 {
        let k = places.iter().position(|p| p.as_bytes() == &o.data[..]).unwrap_or(0);
        o.data = small((places.len() - 1 - k) as i64);
    }
    o.kids.iter_mut().for_each(|k| point(k, places));
}
/// The same for Event Structures: by the number of the control's own part.
fn point_event(o: &mut Ob, parts: &HashMap<String, i32>) {
    if o.tag == 6 && o.data.first() == Some(&b'@') {
        let k = std::str::from_utf8(&o.data[1..]).ok().and_then(|n| parts.get(n)).copied().unwrap_or(0);
        o.data = small(k as i64);
    }
    o.kids.iter_mut().for_each(|k| point_event(k, parts));
}
fn text_at(v: &Value, k: usize) -> &str { v[k].as_str().unwrap_or("") }

/// A constant is as wide as its text: so are the parts it is made of.
fn fit(kids: &mut [Ob], w: f64) {
    let Some(q) = kids.iter_mut().find(|q| q.tag == 52) else { return };
    let Some(parts) = q.kids.iter_mut().find(|q| q.tag == 194) else { return };
    for p in &mut parts.kids {
        let role = p.kids.iter().find(|q| q.tag == 192).map_or(0, |q| q.data[0]);
        if let Some(b) = p.kids.iter_mut().find(|q| q.tag == 14) {
            let a = place(&b.data.iter().map(|b| format!("{b:02x}")).collect::<String>());
            match role {
                9 => *b = area(14, [0.0, a[1], w, a[3]]),
                10 | 11 => *b = area(14, [a[0].min(3.0), a[1], w - 1.0, a[3]]),
                _ => {}
            }
        }
    }
}

/// A value as LabVIEW stores what a control starts with.
fn flat(t: &Type, v: &Value) -> Option<Vec<u8>> {
    let many = |q: &[u8], n: usize| [&(n as u32).to_be_bytes()[..], q].concat();
    Some(match t {
        Type::Dbl => v.as_f64().or_else(|| Some(match v.as_str()? { "Inf" => f64::INFINITY, "-Inf" => f64::NEG_INFINITY, "NaN" => f64::NAN, _ => return None }))?.to_be_bytes().to_vec(),
        Type::I32 => (v.as_f64()? as i32).to_be_bytes().to_vec(),
        Type::Bool => vec![v.as_bool()? as u8],
        Type::Str => { let q = letters(v.as_str()?); many(&q, q.len()) }
        Type::Arr(t) if **t == Type::Dbl || **t == Type::I32 => { let q = v.as_array()?; many(&q.iter().map(|v| flat(t, v)).collect::<Option<Vec<_>>>()?.concat(), q.len()) }
        Type::Arr(t) => {
            // A table: its two lengths, then row by row.
            let Type::Arr(e) = &**t else { return None };
            let rows = v.as_array()?;
            let wide = rows.first()?.as_array()?.len();
            let all = rows.iter().map(|r| r.as_array().filter(|r| r.len() == wide)?.iter().map(|v| flat(e, v)).collect::<Option<Vec<_>>>()).collect::<Option<Vec<_>>>()?;
            [&(rows.len() as u32).to_be_bytes()[..], &(wide as u32).to_be_bytes(), &all.concat().concat()].concat()
        }
        _ => return None,
    })
}

/// A wire's colour and thickness, by its type.
fn look(t: &Type, constant: bool) -> Vec<u8> {
    let mut deep = 0;
    let mut q = t;
    while let Type::Arr(t) = q { deep += 1; q = t }
    let (a, b) = match q { Type::I32 => (1, 3), Type::Dbl => (1, 10), Type::Bool => (1, 0x21), Type::Str => (2, 0x30), Type::Board => (2, 0x32), Type::Cluster(_) | Type::Err => (0x83, 0x50), _ => (1, 0x70) };
    vec![(a + deep) | if constant { 0x40 } else { 0 }, b]
}

/// The corners of a wire, and its ends in the order in which it meets them.
/// 8: it starts to the right. 0, 1: it turns down or right, up or left. 5, 6: it
/// branches down or up, and goes on to the right. 3: an end. An end's place is
/// known from its terminal, so what leads to the last one is not written.
fn path(from: &End, mut to: Vec<End>) -> (Vec<u8>, Vec<End>) {
    let [x, y] = from.at;
    // The one level with the source comes last: the wire just goes on to it.
    to.sort_by(|a, b| ((a.at[1] - y).abs() < 1.0).cmp(&((b.at[1] - y).abs() < 1.0)).then(a.at[0].total_cmp(&b.at[0])));
    let (mut codes, mut sizes) = (vec![8u8], vec![]);
    let all = to.len();
    let least = to.iter().map(|e| e.at[0]).fold(f64::MAX, f64::min);
    let mut now = x;
    let mut corners = 1;
    for (k, e) in to.iter().enumerate() {
        let last = k + 1 == all;
        let [ex, ey] = e.at;
        if last && (ey - y).abs() < 1.0 && ex > now {
            sizes.push(ex - now);
            codes.push(3);
            corners += 1;
            continue;
        }
        // Where it leaves the level it started on.
        let room = (least - x).max(8.0);
        let turn = (x + (room * (k + 1) as f64 / (all + 1) as f64).floor().max(4.0 * (k + 1) as f64)).max(now + 1.0);
        let up = ey < y;
        sizes.push(turn - now);
        now = turn;
        codes.push(match (last, up) { (true, up) => up as u8, (_, true) => 6, _ => 5 });
        sizes.push((ey - y).abs().max(1.0));
        codes.push((ex < turn) as u8);
        sizes.push((ex - turn).abs().max(1.0));
        codes.push(3);
        corners += 3;
    }
    codes.pop();
    let mut out = vec![corners as u8];
    if all == 1 {
        sizes.pop();
    } else {
        out.push(0);
    }
    out.extend(codes);
    for s in sizes {
        let s = s.round().clamp(0.0, 65535.0) as u16;
        if s < 0xff { out.push(s as u8) } else { out.push(0xff); out.extend(s.to_be_bytes()) }
    }
    (out, to)
}

// ---- before that: what LabVIEW wants to have as blocks ----

/// LabVIEW's XY graph has no error bars: a curve of X, Y and errors goes without them.
fn without_errors(nodes: &mut [Value], wires: &mut Vec<Value>, given: &HashMap<String, Type>) {
    let graphs: Vec<String> = nodes.iter().filter(|n| text(n, "kind") == "xy_graph").map(|n| text(n, "id").to_string()).collect();
    for n in nodes.iter_mut().filter(|n| text(n, "kind") == "bundle" && n["props"]["n"] == 3) {
        let id = text(n, "id");
        let rows = matches!(given.get(&format!("{id}:cluster")), Some(Type::Cluster(q)) if q.len() == 3 && q.iter().all(|t| *t == Type::Dbl.arr()));
        let mut out = wires.iter().filter(|w| w["from"]["node"] == id).peekable();
        if !rows || out.peek().is_none() || !out.all(|w| graphs.iter().any(|g| w["to"]["node"] == g.as_str())) { continue }
        wires.retain(|w| !(w["to"]["node"] == id && w["to"]["port"] == "element 2"));
        n["props"]["n"] = json!(2);
        n["errors"] = json!(true);
    }
}

/// Makes room at the right of a place: what lies there moves on, and the
/// structures around it grow.
fn widen(nodes: &mut [Value], parent: &Value, x: f64, by: f64) {
    let mut moved: Vec<String> = vec![];
    for n in nodes.iter_mut().filter(|n| n["parent"] == *parent && number(n, "x") > x) {
        n["x"] = json!(number(n, "x") + by);
        moved.push(text(n, "id").to_string());
    }
    while let Some(id) = moved.pop() {
        for n in nodes.iter_mut().filter(|n| n["parent"] == id.as_str()) {
            n["x"] = json!(number(n, "x") + by);
            moved.push(text(n, "id").to_string());
        }
    }
    let Some(p) = parent.as_str() else { return };
    let Some(n) = nodes.iter_mut().find(|n| n["id"] == p) else { return };
    n["w"] = json!(number(n, "w") + by);
    let (up, x) = (n["parent"].clone(), number(n, "x"));
    widen(nodes, &up, x, by);
}

/// Blocks for the Arduino and the serial port as calls of VISA. The board gets
/// plain lines, which its firmware understands beside VIcraft's own frames.
fn devices(nodes: &mut Vec<Value>, wires: &mut Vec<Value>) {
    let ids: Vec<String> = nodes.iter().filter(|n| matches!(text(n, "kind"), k if k.starts_with("arduino_") || k.starts_with("serial_"))).map(|n| text(n, "id").to_string()).collect();
    for id in ids {
        let Some(k) = nodes.iter().position(|n| text(n, "id") == id) else { continue };
        let n = nodes[k].clone();
        let kind = text(&n, "kind").to_string();
        let mut made: Vec<Value> = vec![];
        let mut links: Vec<Value> = vec![];
        let feed = |port: &str| wires.iter().find(|w| w["to"]["node"] == id.as_str() && w["to"]["port"] == port).map(|w| w["from"].clone());
        let normal = spec(&kind).and_then(|s| Some(s.inputs(&serde_json::from_value(n.clone()).ok()?))).unwrap_or_default();
        let typed = |port: &str| n["inputs"].get(port).cloned().filter(|v| !v.is_null()).or(normal.iter().find(|p| p.name == port).and_then(|p| p.default.clone())).unwrap_or(json!(0));
        let mut add = |kind: &str, dy: f64, props: Value, inputs: Value, gives: Value| -> String {
            let new = format!("{id}_d{}", made.len());
            made.push(json!({ "id": new, "kind": kind, "label": "", "parent": n["parent"], "frame": n["frame"], "x": 0.0, "y": number(&n, "y") + dy, "props": props, "inputs": inputs, "gives": gives }));
            new
        };
        let at = |node: &str, port: &str| json!({ "node": node, "port": port });
        let mut link = |from: Value, node: &str, port: &str| links.push(json!({ "id": format!("{id}_l{}", links.len()), "parent": n["parent"], "frame": n["frame"], "from": from, "to": { "node": node, "port": port } }));
        // What each output of the old block has become.
        let mut out: Vec<(&str, Value)> = vec![];
        let session = || json!({ "port": "serial", "error out": "err" });
        if matches!(kind.as_str(), "arduino_open" | "serial_open") {
            let board = kind == "arduino_open";
            let own = Some(typed("port name")).filter(|v| v.as_str().is_some_and(|v| !v.is_empty())).unwrap_or(n["props"]["port"].clone());
            let open = add("vi_visa", 0.0, json!({}), json!({}), session());
            let baud = add("vi_baud", 0.0, json!({}), json!({}), session());
            if let Some(f) = feed("port name").filter(|_| !board) { link(f, &open, "name") } else {
                // On the front panel, where it is easily changed.
                let name = add("str_control", 40.0, json!({ "value": own }), json!({}), json!({ "value": "str" }));
                link(at(&name, "value"), &open, "name");
            }
            if let Some(f) = feed("error in") { link(f, &open, "error in") }
            link(at(&open, "port"), &baud, "port");
            link(at(&open, "error out"), &baud, "error in");
            let set = made_input(&mut link, feed("baud rate").filter(|_| !board), &baud, "baud rate");
            let mut last = baud.clone();
            if board {
                // A board that has just been restarted says hello by itself, any other answers.
                let ask = add("serial_write", 0.0, json!({}), json!({ "text": "?\n" }), json!({ "port": "serial", "written": "i32", "error out": "err" }));
                let hear = add("serial_read", 0.0, json!({}), json!({ "byte count": 200 }), json!({ "port": "serial", "text": "str", "read": "i32", "error out": "err" }));
                for (a, b) in [(&baud, &ask), (&ask, &hear)] {
                    link(at(a, "port"), b, "port");
                    link(at(a, "error out"), b, "error in");
                }
                last = hear;
            }
            out.extend([(if board { "board" } else { "port" }, at(&last, "port")), ("error out", at(&last, "error out"))]);
            if !set { for m in made.iter_mut().filter(|m| m["id"] == baud.as_str()) { m["inputs"]["baud rate"] = if board { json!(500_000) } else { typed("baud rate") } } }
            for m in made.iter_mut().filter(|m| m["kind"] == "str_control") {
                m["label"] = json!(Some(text(&n, "label")).filter(|l| !l.is_empty()).unwrap_or(if board { "Arduino port" } else { "Serial port" }));
                m["panel"] = json!({ "x": 0.0, "y": -90.0 });
            }
        } else if kind == "arduino_close" {
            let shut = add("serial_close", 0.0, json!({}), json!({}), json!({ "error out": "err" }));
            for (a, b) in [("board", "port"), ("error in", "error in")] { if let Some(f) = feed(a) { link(f, &shut, b) } }
            out.push(("error out", at(&shut, "error out")));
        } else if kind == "serial_read_line" && feed("end").is_none() && typed("end") == "\n" {
            let read = add("serial_read", 0.0, json!({}), json!({ "byte count": 4096 }), json!({ "port": "serial", "text": "str", "read": "i32", "error out": "err" }));
            for p in ["port", "error in"] { if let Some(f) = feed(p) { link(f, &read, p) } }
            let cut = add("str_match", 40.0, json!({}), json!({ "pattern": "[\r\n]" }), json!({ "before": "str" }));
            link(at(&read, "text"), &cut, "string");
            out.extend([("port", at(&read, "port")), ("error out", at(&read, "error out")), ("line", at(&cut, "before"))]);
        } else {
            // Each word is written out, or comes from a wire: a number, or a level.
            let (letter, words, answer): (&str, &[(&str, i32)], &str) = match kind.as_str() {
                "arduino_analog_read" => ("A", &[("pin", 0)], "volts"),
                "arduino_analog_many" => ("M", &[("pins", 0)], "volts"),
                "arduino_digital_read" => ("D", &[("pin", 0), ("pull-up", -1)], "level"),
                "arduino_digital_write" => ("W", &[("pin", 0), ("level", -1)], ""),
                "arduino_pwm" => ("P", &[("pin", 0), ("duty %", 2)], ""),
                "arduino_servo" => ("S", &[("pin", 0), ("angle °", 1)], ""),
                "arduino_tone" => ("T", &[("pin", 0), ("Hz (0: off)", 0)], ""),
                "arduino_pulse" => ("U 255", &[("pin", 0), ("high pulse", -1)], "µs (0: none)"),
                "arduino_distance" => ("U", &[("trigger pin", 0), ("echo pin", 0), ("=1", 0)], "cm (NaN: none)"),
                "arduino_count" => ("C", &[("pin", 0)], "count"),
                "arduino_i2c_scan" => ("I", &[], "addresses"),
                "arduino_i2c_read" => ("R", &[("address", 0), ("register", 0), ("bytes", 0)], "data"),
                "arduino_info" => ("?", &[], "analog pins"),
                _ => continue,
            };
            let mut parts: Vec<Result<String, Value>> = vec![Ok(letter.to_string())];
            let say = |s: String, parts: &mut Vec<Result<String, Value>>| match parts.last_mut() { Some(Ok(l)) => l.push_str(&s), _ => parts.push(Ok(s)) };
            for (j, &(port, digits)) in words.iter().enumerate() {
                say(" ".into(), &mut parts);
                if let Some(v) = port.strip_prefix('=') { say(v.into(), &mut parts); continue }
                let Some(mut from) = feed(port) else {
                    let v = typed(port);
                    say(match &v { Value::Bool(b) => (*b as u8).to_string(), v if digits > 0 => format!("{:.*}", digits as usize, v.as_f64().unwrap_or(0.0)), v => (v.as_f64().unwrap_or(0.0).round()).to_string() }, &mut parts);
                    continue;
                };
                if digits < 0 {
                    let number = add("bool_to_num", 30.0 + 50.0 * j as f64, json!({}), json!({}), json!({ "0, 1": "i32" }));
                    link(from, &number, "x");
                    from = at(&number, "0, 1");
                }
                let word = add("num_to_str", 30.0 + 50.0 * j as f64, json!({}), json!({ "precision": digits.max(0) }), json!({ "string": "str" }));
                link(from, &word, "number");
                parts.push(Err(at(&word, "string")));
            }
            say("\n".into(), &mut parts);
            let line = if let [Ok(all)] = &parts[..] { Ok(all.clone()) } else {
                let mut typed = json!({});
                for (j, p) in parts.iter().enumerate() { if let Ok(s) = p { typed[format!("string {j}")] = json!(s) } }
                let all = add("str_concat", 40.0, json!({ "n": parts.len() }), typed, json!({ "string": "str" }));
                for (j, p) in parts.into_iter().enumerate() { if let Err(f) = p { link(f, &all, &format!("string {j}")) } }
                Err(at(&all, "string"))
            };
            let ask = add("serial_write", 0.0, json!({}), json!({ "text": line.clone().unwrap_or_default() }), json!({ "port": "serial", "written": "i32", "error out": "err" }));
            if let Err(f) = line { link(f, &ask, "text") }
            for (a, b) in [("board", "port"), ("error in", "error in")] { if let Some(f) = feed(a) { link(f, &ask, b) } }
            let hear = add("serial_read", 0.0, json!({}), json!({ "byte count": 200 }), json!({ "port": "serial", "text": "str", "read": "i32", "error out": "err" }));
            link(at(&ask, "port"), &hear, "port");
            link(at(&ask, "error out"), &hear, "error in");
            out.extend([("board", at(&hear, "port")), ("error out", at(&hear, "error out"))]);
            let heard = at(&hear, "text");
            let heard = if kind == "arduino_info" {
                // "VIcraft 2 6 20 0.00488759"
                let rest = add("str_match", 40.0, json!({}), json!({ "pattern": "VIcraft " }), json!({ "after": "str" }));
                link(heard, &rest, "string");
                at(&rest, "after")
            } else { heard };
            if matches!(kind.as_str(), "arduino_analog_many" | "arduino_i2c_scan" | "arduino_i2c_read" | "arduino_info") {
                let table = add("vi_table", 40.0, json!({}), json!({ "format": "%f", "delimiter": " " }), json!({ "rows": "[[dbl]]" }));
                link(heard, &table, "string");
                let row = add("array_index", 40.0, json!({}), json!({ "index": 0 }), json!({ "element": "[dbl]" }));
                link(at(&table, "rows"), &row, "array");
                let row = at(&row, "element");
                if kind == "arduino_info" {
                    // The version of the protocol, then what is asked for.
                    for (j, port) in ["analog pins", "digital pins", "volts per step"].into_iter().enumerate() {
                        let one = add("array_index", 40.0 + 50.0 * j as f64, json!({}), json!({ "index": j + 1 }), json!({ "element": "dbl" }));
                        link(row.clone(), &one, "array");
                        if j == 2 { out.push((port, at(&one, "element"))); continue }
                        let whole = add("to_i32", 40.0 + 50.0 * j as f64, json!({}), json!({}), json!({ "i32": "i32" }));
                        link(at(&one, "element"), &whole, "x");
                        out.push((port, at(&whole, "i32")));
                    }
                } else if kind == "arduino_analog_many" {
                    out.push((answer, row));
                } else {
                    let whole = add("to_i32", 40.0, json!({}), json!({}), json!({ "i32": "[i32]" }));
                    link(row, &whole, "x");
                    out.push((answer, at(&whole, "i32")));
                }
            } else if !answer.is_empty() {
                let value = add("str_to_num", 40.0, json!({}), json!({}), json!({ "number": "dbl" }));
                link(heard, &value, "string");
                let value = at(&value, "number");
                match kind.as_str() {
                    "arduino_digital_read" => {
                        let level = add("gt", 40.0, json!({}), json!({ "y": 0.5 }), json!({ "result": "bool" }));
                        link(value, &level, "x");
                        out.push((answer, at(&level, "result")));
                    }
                    "arduino_count" => {
                        let whole = add("to_i32", 40.0, json!({}), json!({}), json!({ "i32": "i32" }));
                        link(value, &whole, "x");
                        out.push((answer, at(&whole, "i32")));
                    }
                    "arduino_distance" => {
                        let far = add("mul", 40.0, json!({}), json!({ "y": crate::board::CM_PER_US }), json!({ "x×y": "dbl" }));
                        let none = add("gt", 90.0, json!({}), json!({ "y": 0.0 }), json!({ "result": "bool" }));
                        let cm = add("select", 40.0, json!({}), json!({ "f": "NaN" }), json!({ "s? t:f": "dbl" }));
                        link(value.clone(), &far, "x");
                        link(value, &none, "x");
                        link(at(&none, "result"), &cm, "s");
                        link(at(&far, "x×y"), &cm, "t");
                        out.push((answer, at(&cm, "s? t:f")));
                    }
                    _ => out.push((answer, value)),
                }
            }
        }
        // They lie in a row where the one block was.
        let (x, step) = (number(&n, "x"), 85.0);
        let many = made.len() as f64;
        let parent = n["parent"].clone();
        nodes.remove(k);
        widen(nodes, &parent, x, step * (many - 1.0));
        for (j, m) in made.iter_mut().enumerate() { m["x"] = json!(x + step * j as f64) }
        nodes.extend(made);
        wires.retain(|w| w["to"]["node"] != id.as_str());
        for w in wires.iter_mut().filter(|w| w["from"]["node"] == id.as_str()) {
            if let Some((_, new)) = out.iter().find(|o| w["from"]["port"] == o.0) { w["from"] = new.clone() }
        }
        wires.extend(links);
    }
}
/// What to know about them in LabVIEW.
fn about_devices(p: &Value) -> Vec<String> {
    let nodes: Vec<&Value> = p["nodes"].as_array().into_iter().flatten().collect();
    let any = |f: &dyn Fn(&Value) -> bool| nodes.iter().any(|n| f(n));
    let mut notes = vec![];
    if any(&|n| text(n, "kind") == "arduino_open") {
        notes.push("The Arduino blocks are VISA calls in the VI and need NI-VISA. Upload VIcraft's sketch to the board once more (menu Operate, Get the Arduino Sketch): older ones do not understand LabVIEW. Then type the port of the board, such as COM3, into the text control on the front panel.".to_string());
    }
    if any(&|n| { let q = &n["props"]; text(n, "kind") == "serial_open" && (q["data"].as_i64().unwrap_or(8) != 8 || !matches!(text(q, "parity"), "" | "none") || q["stop"].as_i64().unwrap_or(1) != 1 || !matches!(text(q, "flow"), "" | "none")) }) {
        notes.push("The VI sets only the speed of the serial port. Data bits, parity, stop bits and flow control are to be set in LabVIEW, in the Property Node after VISA Open.".into());
    }
    if any(&|n| text(n, "kind") == "serial_read" && n["inputs"]["line feed ends it"] != true) {
        notes.push("In LabVIEW, VISA Read also ends at a line feed, and waits up to 10 s.".into());
    }
    notes
}
/// Whether an input has a wire, which then goes to the new block.
fn made_input(link: &mut dyn FnMut(Value, &str, &str), from: Option<Value>, node: &str, port: &str) -> bool {
    let is = from.is_some();
    if let Some(f) = from { link(f, node, port) }
    is
}

/// A histogram of one array: its bins are counted and drawn as an XY graph.
fn histograms(nodes: &mut Vec<Value>, wires: &mut Vec<Value>, given: &HashMap<String, Type>) {
    let mut more = vec![];
    for n in nodes.iter_mut().filter(|n| text(n, "kind") == "stat_graph" && matches!(text(&n["props"], "view"), "" | "histogram")) {
        let id = text(n, "id").to_string();
        let Some(w) = wires.iter_mut().find(|w| w["to"]["node"] == id.as_str() && w["to"]["port"] == "value") else { continue };
        if given.get(&format!("{}:{}", text(&w["from"], "node"), text(&w["from"], "port"))) != Some(&Type::Dbl.arr()) { continue }
        let (count, pair) = (format!("{id}_bins"), format!("{id}_pair"));
        w["to"] = json!({ "node": count, "port": "X" });
        for (from, port, to, end) in [(&count, "centres", &pair, "element 0"), (&count, "counts", &pair, "element 1"), (&pair, "cluster", &id, "value")] {
            wires.push(json!({ "id": format!("{to}_{end}"), "parent": n["parent"], "frame": n["frame"], "from": { "node": from, "port": port }, "to": { "node": to, "port": end } }));
        }
        let (x, y) = (number(n, "x"), number(n, "y"));
        more.push(json!({ "id": count, "kind": "sig_hist", "label": "", "parent": n["parent"], "frame": n["frame"], "x": x, "y": y, "props": {}, "inputs": { "bins": n["props"]["bins"].as_i64().unwrap_or(20) }, "gives": { "out 0": "[dbl]", "out 1": "[dbl]" } }));
        more.push(json!({ "id": pair, "kind": "bundle", "label": "", "parent": n["parent"], "frame": n["frame"], "x": x + 340.0, "y": y, "props": { "n": 2 }, "inputs": {}, "gives": { "cluster": "{[dbl],[dbl]}" } }));
        n["x"] = json!(x + 420.0);
        n["kind"] = json!("xy_graph");
    }
    nodes.extend(more);
}

/// Functions whose number is not known, put together from some that are.
/// Elapsed Time is made of a clock and a Feedback Node, and LabVIEW's file blocks ask
/// for a file themselves when no path is wired.
fn remembering(p: &Value) -> Value {
    let mut p = p.clone();
    let mut nodes = p["nodes"].as_array().cloned().unwrap_or_default();
    let mut wires = p["wires"].as_array().cloned().unwrap_or_default();
    let is = |nodes: &[Value], id: &Value, kinds: &[&str]| nodes.iter().any(|n| n["id"] == *id && kinds.contains(&text(n, "kind")));
    let asked: Vec<Value> = nodes.iter().filter(|n| text(n, "kind") == "dlg_file" && !wires.iter().any(|w| w["to"]["node"] == n["id"])).filter(|n| {
        let from: Vec<&Value> = wires.iter().filter(|w| w["from"]["node"] == n["id"]).collect();
        matches!(from[..], [w] if w["from"]["port"] == "path" && w["to"]["port"] == "path" && is(&nodes, &w["to"]["node"], &["file_read", "file_write"]))
    }).map(|n| n["id"].clone()).collect();
    nodes.retain(|n| !asked.contains(&n["id"]));
    wires.retain(|w| !asked.contains(&w["from"]["node"]));
    let mut more = vec![];
    for n in nodes.iter().filter(|n| matches!(text(n, "kind"), "elapsed" | "time")) {
        // The program's own clock starts at its first look and is never reset.
        let clock = text(n, "kind") == "time";
        let id = text(n, "id").to_string();
        let mut add = |k: &str, kind: &str, x: f64, y: f64, props: Value, inputs: Value| more.push(json!({ "id": format!("{id}_{k}"), "kind": kind, "label": "", "parent": n["parent"], "frame": n["frame"], "x": number(n, "x") + x, "y": number(n, "y") + y, "props": props, "inputs": inputs }));
        let given = |port: &str, otherwise: Value| n["inputs"].get(port).cloned().unwrap_or(otherwise);
        // From when: kept from turn to turn, -1 before the first.
        add("now", "date_time", -330.0, 0.0, json!({}), json!({}));
        add("kept", "feedback", -270.0, 70.0, json!({ "delay": 1 }), json!({}));
        add("none", "num_const", -330.0, 110.0, json!({ "rep": "dbl", "value": -1 }), json!({}));
        add("first", "lt0", -210.0, 100.0, json!({}), json!({}));
        if !clock {
        add("anew", "or", -150.0, 100.0, json!({}), json!({ "y": given("reset", json!(false)) }));
        add("over", "ge", 30.0, 20.0, json!({}), json!({ "y": given("time target", json!(1)) }));
        add("again", "and", 90.0, 60.0, json!({}), json!({ "y": given("auto reset", json!(false)) }));
        add("keep", "select", 150.0, 90.0, json!({}), json!({}));
        }
        add("start", "select", -90.0, 50.0, json!({}), json!({}));
        add("gone", "sub", -30.0, 0.0, json!({}), json!({}));
        let own = ["first.result > start.s", "start.s? t:f > kept.new value"];
        for (k, w) in ["none.value > kept.initial value", "kept.value > first.x", "now.current time > start.t", "kept.value > start.f",
            "now.current time > gone.x", "start.s? t:f > gone.y", "first.result > anew.x", "anew.result > start.s", "gone.x−y > over.x", "over.result > again.x", "now.current time > keep.t", "again.result > keep.s", "start.s? t:f > keep.f", "keep.s? t:f > kept.new value"].iter().take(if clock { 6 } else { 14 }).chain(own.iter().filter(|_| clock)).enumerate() {
            let end = |q: &str| { let (a, b) = q.split_once('.').unwrap(); json!({ "node": format!("{id}_{a}"), "port": b }) };
            let (a, b) = w.split_once(" > ").unwrap();
            wires.push(json!({ "id": format!("{id}_w{k}"), "parent": n["parent"], "frame": n["frame"], "from": end(a), "to": end(b) }));
        }
        for w in &mut wires {
            for (port, k, to) in [("elapsed time", "gone", "x−y"), ("seconds", "gone", "x−y"), ("time has elapsed", "over", "result")] {
                if w["from"]["node"] == id.as_str() && w["from"]["port"] == port { w["from"] = json!({ "node": format!("{id}_{k}"), "port": to }) }
            }
            for (port, k) in [("time target", "over"), ("reset", "anew"), ("auto reset", "again")] {
                if w["to"]["node"] == id.as_str() && w["to"]["port"] == port { w["to"] = json!({ "node": format!("{id}_{k}"), "port": "y" }) }
            }
        }
    }
    nodes.retain(|n| !matches!(text(n, "kind"), "elapsed" | "time"));
    nodes.extend(more);
    p["nodes"] = json!(nodes);
    p["wires"] = json!(wires);
    p
}

fn simpler(nodes: &mut Vec<Value>, wires: &mut Vec<Value>, given: &HashMap<String, Type>) {
    let mut fresh = 0;
    let mut more: Vec<Value> = vec![];
    let mut wire = |home: &Value, from: &Value, node: &str, port: &str| {
        fresh += 1;
        json!({ "id": format!("vi_s{fresh}"), "parent": home["parent"], "frame": home["frame"], "from": from, "to": { "node": node, "port": port } })
    };
    let source = |wires: &[Value], node: &str, port: &str| wires.iter().find(|w| w["to"]["node"] == node && w["to"]["port"] == port).map(|w| w["from"].clone());
    let rename = |wires: &mut [Value], node: &str, port: &str, to: Value| wires.iter_mut().filter(|w| w["from"]["node"] == node && w["from"]["port"] == port).for_each(|w| w["from"] = to.clone());
    for n in nodes.iter_mut() {
        let id = text(n, "id").to_string();
        let out = |p: &str| json!({ "node": id, "port": p });
        // A block of its own beside this one.
        let beside = |n: &Value, k: &str, kind: &str, inputs: Value| json!({ "id": format!("{id}_{k}"), "kind": kind, "label": "", "parent": n["parent"], "frame": n["frame"], "x": number(n, "x") + 50.0, "y": n["y"], "props": {}, "inputs": inputs });
        match text(n, "kind") {
            k @ ("gt0" | "lt0" | "eq0" | "ge0" | "le0" | "ne0") => {
                let kind = k[..2].to_string();
                n["kind"] = json!(kind);
                n["inputs"]["y"] = json!(0);
            }
            // LabVIEW counts the first index along X, VIcraft along Y.
            "intensity_graph" => if let Some(from) = source(wires, &id, "value") {
                let mut turn = beside(n, "turned", "table_transpose", json!({}));
                turn["gives"] = json!({ "transposed": "[[dbl]]" });
                wires.retain(|w| w["to"]["node"] != id.as_str());
                wires.push(wire(n, &from, text(&turn, "id"), "table"));
                wires.push(wire(n, &json!({ "node": turn["id"], "port": "transposed" }), &id, "value"));
                more.push(turn);
                n["x"] = json!(number(n, "x") + 120.0);
            },
            "xor" => n["kind"] = json!("ne"),
            k @ ("nand" | "nor") => {
                let not = beside(n, "not", "not", json!({}));
                rename(wires, &id, "result", json!({ "node": not["id"], "port": "not x" }));
                wires.push(wire(n, &out("result"), text(&not, "id"), "x"));
                let kind = k[1..].to_string();
                n["kind"] = json!(kind);
                more.push(not);
            }
            // A table that is given: an array of its rows.
            "array_const" if n["props"]["value"].as_array().is_some_and(|q| (1..=32).contains(&q.len()) && q.iter().all(|r| r.as_array().is_some_and(|r| (1..=64).contains(&r.len())))) => {
                let rows = n["props"]["value"].as_array().cloned().unwrap_or_default();
                let of = text(&n["props"], "type").strip_prefix('[').and_then(|t| t.strip_suffix(']')).unwrap_or("[dbl]").to_string();
                for (k, r) in rows.iter().enumerate() {
                    let row = json!({ "id": format!("{id}_row{k}"), "kind": "array_const", "label": "", "parent": n["parent"], "frame": n["frame"], "x": number(n, "x") - 90.0, "y": number(n, "y") + 34.0 * (k * r.as_array().unwrap().len()) as f64, "props": { "type": of, "value": r }, "inputs": {} });
                    wires.push(wire(n, &json!({ "node": row["id"], "port": "value" }), &id, &format!("element {k}")));
                    more.push(row);
                }
                rename(wires, &id, "value", out("array"));
                n["kind"] = json!("array_build");
                n["props"] = json!({ "n": rows.len() });
            }
            // LabVIEW searches for a pattern: signs that mean something there get a \.
            "str_match" if n["inputs"]["as it stands"] == true && source(wires, &id, "pattern").is_none() => {
                let plain: String = text(&n["inputs"], "pattern").chars().flat_map(|c| if ".?*+^$[]~\\".contains(c) { vec!['\\', c] } else { vec![c] }).collect();
                n["inputs"]["pattern"] = json!(plain);
                n["inputs"]["as it stands"] = json!(false);
            }
            "path_build" => {
                // As texts: a path only becomes LabVIEW's own type where a file needs it.
                wires.iter_mut().filter(|w| w["to"]["node"] == id.as_str()).for_each(|w| w["to"]["port"] = json!(if w["to"]["port"] == "folder" { "string 0" } else { "string 2" }));
                rename(wires, &id, "path", out("string"));
                let old = n["inputs"].take();
                n["inputs"] = json!({ "string 0": old["folder"].as_str().unwrap_or(""), "string 1": "\\", "string 2": old["name"].as_str().unwrap_or("") });
                n["kind"] = json!("str_concat");
                n["props"] = json!({ "n": 3 });
            }
            "file_write_lines" => {
                wires.iter_mut().filter(|w| w["to"]["node"] == id.as_str() && w["to"]["port"] == "lines").for_each(|w| w["to"]["port"] = json!("text"));
                n["kind"] = json!("file_write");
            }
            "error_status" => {
                rename(wires, &id, "error?", out("element 0"));
                rename(wires, &id, "message", out("element 2"));
                wires.iter_mut().filter(|w| w["to"]["node"] == id.as_str()).for_each(|w| w["to"]["port"] = json!("cluster"));
                n["kind"] = json!("unbundle");
                n["props"] = json!({ "n": 3 });
            }
            // LabVIEW reads the text first and then makes a table of it.
            "file_table" => {
                let read = json!({ "id": format!("{id}_read"), "kind": "file_read", "label": "", "parent": n["parent"], "frame": n["frame"], "x": number(n, "x") - 60.0, "y": n["y"], "props": {}, "inputs": { "path": n["inputs"]["path"] } });
                wires.iter_mut().filter(|w| w["to"]["node"] == id.as_str()).for_each(|w| w["to"]["node"] = read["id"].clone());
                rename(wires, &id, "error out", json!({ "node": read["id"], "port": "error out" }));
                wires.push(wire(n, &json!({ "node": read["id"], "port": "text" }), &id, "string"));
                n["kind"] = json!("vi_table");
                n["x"] = json!(number(n, "x") + 30.0);
                n["inputs"] = json!({ "format": "%f", "delimiter": "," });
                more.push(read);
            }
            k @ ("sheet_read" | "sheet_write") if source(wires, &id, "delimiter").is_none() && source(wires, &id, "decimals").is_none() && !wires.iter().any(|w| w["from"]["node"] == id.as_str() && w["from"]["port"] == "header") => {
                let read = k == "sheet_read";
                let way = n["inputs"]["delimiter"].as_u64().unwrap_or(if read { 0 } else { 2 }) as usize;
                let digits = n["inputs"]["decimals"].as_i64().filter(|d| *d >= 0).map_or("%g".to_string(), |d| format!("%.{d}f"));
                let of = if read { [",", ",", ";", "\t", " "] } else { [",", ";", "\t", " ", " "] }[way.min(4)];
                if read { wires.iter_mut().filter(|w| w["to"]["node"] == id.as_str()).for_each(|w| w["to"]["port"] = json!("string")) }
                let typed = n["inputs"]["text"].clone();
                n["inputs"] = json!({ "format": if read { "%f".into() } else { digits }, "delimiter": of });
                if read && !typed.is_null() { n["inputs"]["string"] = typed }
                n["kind"] = json!(if read { "vi_table" } else { "vi_sheet" });
            }
            _ => {}
        }
    }
    conditions(nodes, wires, &mut more, given);
    nodes.extend(more);
}

/// Loop tunnels that only take a value on a condition: a shift register keeps
/// what there is, and Select decides whether the new value goes in.
fn conditions(nodes: &mut [Value], wires: &mut Vec<Value>, more: &mut Vec<Value>, given: &HashMap<String, Type>) {
    for n in nodes.iter_mut() {
        let id = text(n, "id").to_string();
        let (x, y, w, h) = (number(n, "x"), number(n, "y"), number(n, "w"), number(n, "h"));
        let home = json!({ "parent": n["parent"], "frame": n["frame"] });
        for (k, q) in n.get_mut("tunnels").and_then(Value::as_array_mut).into_iter().flatten().enumerate() {
            let join = q["join"] == true;
            if q["when"] != true && !join || q["kind"] != "out" { continue }
            let t = text(q, "id").to_string();
            let list = join || q["index"] == true;
            let Some(ty) = given.get(&format!("{id}:{t}:b")) else { continue };
            if !matches!(if list { ty.item().unwrap_or(ty) } else { ty }, Type::Dbl | Type::I32) { continue }
            let port = |p: &str| format!("{t}:{p}");
            let takes = |p: &str| wires.iter().position(|w| w["to"]["node"] == id.as_str() && w["to"]["port"] == port(p).as_str());
            let (Some(value), when) = (takes("a"), takes("when")) else { continue };
            if when.is_none() && q["when"] == true { continue }
            let (value, when) = (wires[value]["from"].clone(), when.map(|k| wires[k]["from"].clone()));
            wires.retain(|w| !(w["to"]["node"] == id.as_str() && [port("a"), port("when")].iter().any(|p| w["to"]["port"] == p.as_str())));
            wires.iter_mut().filter(|w| w["from"]["node"] == id.as_str() && w["from"]["port"] == port("b").as_str()).for_each(|w| w["from"]["port"] = json!(port("out")));
            let (pick, add, start) = (format!("{id}_{t}pick"), format!("{id}_{t}add"), format!("{id}_{t}start"));
            let row = y + h - 70.0 - 60.0 * k as f64;
            let kept = json!({ "node": id, "port": port("get") });
            let mut wire = |inside: bool, from: Value, to: &str, port: String| {
                let n = wires.len();
                wires.push(json!({ "id": format!("vi_c{n}_{to}"), "parent": if inside { json!(id) } else { home["parent"].clone() }, "frame": if inside { json!(0) } else { home["frame"].clone() }, "from": from, "to": { "node": to, "port": port } }));
            };
            let always = when.is_none();
            if let Some(when) = when {
                wire(true, when, &pick, "s".into());
                wire(true, kept.clone(), &pick, "f".into());
            }
            if list {
                wire(true, kept, &add, if join { "a" } else { "array" }.into());
                wire(true, value, &add, if join { "b" } else { "element" }.into());
                if !always { wire(true, json!({ "node": add, "port": "array" }), &pick, "t".into()) }
                more.push(json!({ "id": add, "kind": if join { "array_concat" } else { "array_append" }, "label": "", "parent": id, "frame": 0, "x": x + w - 190.0, "y": row, "props": {}, "inputs": {} }));
                more.push(json!({ "id": start, "kind": "array_init", "label": "", "parent": home["parent"], "frame": home["frame"], "x": x - 80.0, "y": row, "props": {}, "inputs": { "element": 0, "size": 0 } }));
                wire(false, json!({ "node": start, "port": "array" }), &id, port("init"));
            } else {
                wire(true, value, &pick, "t".into());
                more.push(json!({ "id": start, "kind": "num_const", "label": "", "parent": home["parent"], "frame": home["frame"], "x": x - 70.0, "y": row, "props": { "value": 0, "rep": if *ty == Type::I32 { "i32" } else { "dbl" } }, "inputs": {} }));
                wire(false, json!({ "node": start, "port": "value" }), &id, port("init"));
            }
            wire(true, if always { json!({ "node": add, "port": "array" }) } else { json!({ "node": pick, "port": "s? t:f" }) }, &id, port("put"));
            if !always { more.push(json!({ "id": pick, "kind": "select", "label": "", "parent": id, "frame": 0, "x": x + w - 100.0, "y": row, "props": {}, "inputs": {} })) }
            *q = json!({ "id": t, "kind": "shift", "y": q["y"], "index": false });
        }
    }
}

/// Values set on unwired inputs become constants, constant arrays are built,
/// and "continue if true" becomes "stop if not".
fn spelled_out(p: &Value, given: &HashMap<String, Type>) -> Value {
    let mut p = p.clone();
    let mut nodes = p["nodes"].as_array().cloned().unwrap_or_default();
    let mut wires = p["wires"].as_array().cloned().unwrap_or_default();
    for q in nodes.iter_mut().chain(wires.iter_mut()).filter(|q| q["frame"].is_null()) { q["frame"] = json!(0) }
    devices(&mut nodes, &mut wires);
    histograms(&mut nodes, &mut wires, given);
    without_errors(&mut nodes, &mut wires, given);
    vi_formula::rewrite(&mut nodes, &mut wires, given, &|k| function(k).is_some());
    simpler(&mut nodes, &mut wires, given);
    let mut out = vec![];
    let mut strange = HashSet::new();
    let mut fresh = 0;
    let mut name = |s: &str| { fresh += 1; format!("vi{fresh}_{s}") };
    let fed: HashSet<(String, String)> = wires.iter().map(|w| (text(&w["to"], "node").into(), text(&w["to"], "port").into())).collect();
    let constant = |id: &str, v: &Value, rep: &str, home: &Value, x: f64, y: f64| {
        let kind = match v { Value::Bool(_) => "bool_const", Value::String(s) if rep != "dbl" || !matches!(s.as_str(), "NaN" | "Inf" | "-Inf") => "str_const", _ => "num_const" };
        json!({ "id": id, "kind": kind, "label": "", "parent": home["parent"], "frame": home["frame"], "x": x, "y": y, "props": { "value": v, "rep": rep } })
    };
    // Beside the block, but never across the border of the structure it is in.
    let boxes: HashMap<String, [f64; 4]> = nodes.iter().filter(|n| n["w"].is_number()).map(|n| (text(n, "id").to_string(), [number(n, "x"), number(n, "y"), number(n, "w"), number(n, "h")])).collect();
    let spot = |n: &Value, x: f64, y: f64| match n["parent"].as_str().and_then(|p| boxes.get(p)) {
        Some([l, t, w, h]) => {
            let (y, x) = if x < l + 14.0 { (y - 40.0, number(n, "x")) } else { (y, x) };
            let y = if y < t + 14.0 { number(n, "y") + 62.0 } else { y };
            (x.min(l + w - 60.0), y.min(t + h - 44.0))
        }
        None => (x, y),
    };
    let wire = |id: String, home: &Value, a: (&str, &str), b: (&str, &str)| json!({ "id": id, "parent": home["parent"], "frame": home["frame"], "from": { "node": a.0, "port": a.1 }, "to": { "node": b.0, "port": b.1 } });
    for mut n in nodes.clone() {
        let id = text(&n, "id").to_string();
        let kind = text(&n, "kind").to_string();
        let (x, y) = (number(&n, "x"), number(&n, "y"));
        if kind == "array_const" {
            let items = n["props"]["value"].as_array().cloned().unwrap_or_default();
            if !items.is_empty() && items.len() <= 64 && !items[0].is_array() {
                let rep = text(&n["props"], "type").trim_matches(['[', ']']).to_string();
                for (k, v) in items.iter().enumerate() {
                    let c = name("item");
                    let (a, b) = spot(&n, x - 90.0, y + 34.0 * k as f64);
                    out.push(constant(&c, v, &rep, &n, a, b));
                    wires.push(wire(name("w"), &n, (&c, "value"), (&id, &format!("element {k}"))));
                }
                wires.iter_mut().filter(|w| w["from"]["node"] == id.as_str()).for_each(|w| w["from"]["port"] = json!("array"));
                n["kind"] = json!("array_build");
                n["props"] = json!({ "n": items.len() });
                n["y"] = json!(y + 17.0 * items.len() as f64);
                out.push(n);
                continue;
            }
        }
        // What LabVIEW's function has no terminal for must be as usual.
        let all = spec(&kind).and_then(|s| Some(s.inputs(&serde_json::from_value(n.clone()).ok()?)));
        if let (Some((_, ports)), Some(all)) = (function(&kind), all) {
            let usual = |p: &str| all.iter().find(|q| q.name == p).and_then(|q| q.default.clone()).unwrap_or(Value::Null);
            let odd: Vec<String> = all.iter().map(|q| q.name.clone()).filter(|p| !ports.iter().any(|q| q.1 == p.as_str())).collect();
            for p in odd {
                let set = n["inputs"].as_object_mut().and_then(|q| q.remove(&p)).unwrap_or(Value::Null);
                if fed.contains(&(id.clone(), p.clone())) || !set.is_null() && set != usual(&p) { n["other"] = json!(true) }
                strange.insert((id.clone(), p));
            }
        }
        // Inputs with a value and without a wire.
        let mut set: Vec<(String, Value, String)> = vec![];
        if let Some(q) = spec(&kind).and_then(|s| Some(s.inputs(&serde_json::from_value(n.clone()).ok()?))) {
            for q in q {
                let v = n["inputs"].get(&q.name).cloned().or(q.default.clone()).filter(|v| !v.is_null());
                if let Some(v) = v {
                    set.push((q.name, v, if q.ty == "i32" { "i32" } else { "dbl" }.into()));
                }
            }
        }
        for (port, v) in n["inputs"].as_object().into_iter().flatten() {
            if !v.is_null() && !set.iter().any(|s| s.0 == *port) {
                set.push((port.clone(), v.clone(), if matches!(port.as_str(), "N" | "?" | "baud rate") { "i32" } else { "dbl" }.into()));
            }
        }
        // To wait for ever, LabVIEW wants no wire.
        if kind == "event" { set.retain(|q| q.0 != "timeout" || q.1 != -1) }
        for (k, (port, v, rep)) in set.into_iter().filter(|s| !fed.contains(&(id.clone(), s.0.clone())) && !strange.contains(&(id.clone(), s.0.clone()))).enumerate() {
            let c = name("value");
            let (a, b) = spot(&n, x - 70.0, y + 34.0 * k as f64);
            out.push(constant(&c, &v, &rep, &n, a, b));
            wires.push(wire(name("w"), &n, (&c, "value"), (&id, &port)));
        }
        if kind == "while" && n["props"]["go_on"] == true && fed.contains(&(id.clone(), "stop".into())) {
            let not = name("not");
            let home = json!({ "parent": id, "frame": 0 });
            out.push(json!({ "id": not, "kind": "not", "label": "", "parent": id, "frame": 0, "x": x + number(&n, "w") - 110.0, "y": y + number(&n, "h") - 50.0, "props": {} }));
            wires.iter_mut().filter(|w| w["to"]["node"] == id.as_str() && w["to"]["port"] == "stop").for_each(|w| w["to"] = json!({ "node": not, "port": "x" }));
            wires.push(wire(name("w"), &home, (&not, "not x"), (&id, "stop")));
            n["props"]["go_on"] = json!(false);
        }
        out.push(n);
    }
    p["nodes"] = json!(out);
    p["wires"] = json!(wires);
    p
}

/// Files are named by paths in LabVIEW, not by texts: String To Path goes between.
fn files(p: &mut Value, given: &mut HashMap<String, Type>) {
    let nodes = p["nodes"].as_array().cloned().unwrap_or_default();
    let mut more = vec![];
    for w in p["wires"].as_array_mut().into_iter().flatten() {
        let Some(n) = nodes.iter().find(|n| n["id"] == w["to"]["node"]) else { continue };
        let port = text(&w["to"], "port").to_string();
        if !matches!((text(n, "kind"), port.as_str()), ("file_read" | "file_write" | "file_delete" | "file_folder_new", "path") | ("file_list", "folder") | ("file_copy" | "file_move", "from" | "to")) { continue }
        let id = format!("{}_{port}", text(n, "id"));
        let lower = if port == "to" { 50.0 } else { 0.0 };
        more.push((json!({ "id": id, "kind": "vi_path", "label": "", "parent": n["parent"], "frame": n["frame"], "x": number(n, "x") - 60.0, "y": number(n, "y") - 10.0 + lower, "props": {}, "inputs": {} }),
            json!({ "id": format!("{id}w"), "parent": w["parent"], "frame": w["frame"], "from": w["from"], "to": { "node": id, "port": "x" } })));
        given.insert(format!("{id}:path"), PATH);
        w["from"] = json!({ "node": id, "port": "path" });
    }
    for (n, w) in more {
        p["nodes"].as_array_mut().unwrap().push(n);
        p["wires"].as_array_mut().unwrap().push(w);
    }
    // LabVIEW's Array Size gives both sizes of a table: the rows are the first.
    let mut firsts = vec![];
    for n in nodes.iter().filter(|n| text(n, "kind") == "array_size") {
        let id = text(n, "id");
        let feeds = p["wires"].as_array().and_then(|w| w.iter().find(|w| w["to"]["node"] == id)).map(|w| format!("{}:{}", text(&w["from"], "node"), text(&w["from"], "port")));
        if !feeds.and_then(|f| given.get(&f)).and_then(|t| t.item()).is_some_and(|t| t.item().is_some()) { continue }
        let (first, zero) = (format!("{id}_rows"), format!("{id}_zero"));
        let new = |id: &str, kind: &str, dx: f64, dy: f64, props: Value| json!({ "id": id, "kind": kind, "label": "", "parent": n["parent"], "frame": n["frame"], "x": number(n, "x") + dx, "y": number(n, "y") + dy, "props": props, "inputs": {} });
        let wire = |a: &str, b: &str, c: &str, d: &str| json!({ "id": format!("{a}_{c}"), "parent": n["parent"], "frame": n["frame"], "from": { "node": a, "port": b }, "to": { "node": c, "port": d } });
        for w in p["wires"].as_array_mut().into_iter().flatten().filter(|w| w["from"]["node"] == id) { w["from"] = json!({ "node": first, "port": "element" }) }
        p["wires"].as_array_mut().unwrap().extend([wire(id, "size", &first, "array"), wire(&zero, "value", &first, "index")]);
        firsts.extend([new(&first, "array_index", 60.0, 0.0, json!({})), new(&zero, "num_const", 20.0, 50.0, json!({ "value": 0, "rep": "i32" }))]);
        given.insert(format!("{id}:size"), Type::I32.arr());
        given.insert(format!("{first}:element"), Type::I32);
        given.insert(format!("{zero}:value"), Type::I32);
    }
    p["nodes"].as_array_mut().unwrap().extend(firsts);
    for n in nodes.iter().filter(|n| text(n, "kind") == "unbundle" && n["props"]["n"] == 3) {
        for (k, t) in [Type::Bool, Type::I32, Type::Str].into_iter().enumerate() { given.entry(format!("{}:element {k}", text(n, "id"))).or_insert(t); }
    }
}

// ---- the file ----

fn heap(root: &Ob) -> Vec<u8> {
    let mut d = vec![];
    encode(root, &mut d);
    [&(d.len() as u32).to_be_bytes()[..], &d].concat()
}
fn pack(d: &[u8]) -> Vec<u8> {
    [&(d.len() as u32).to_be_bytes()[..], &miniz_oxide::deflate::compress_to_vec_zlib(d, 6)].concat()
}
/// The front panel's window with nothing in it but `items`.
fn window(w: &mut Writer, items: Vec<Ob>) -> Ob {
    let refs = |q: &[Ob]| q.iter().map(|o| refer(ITEM, o.id.unwrap())).collect::<Vec<_>>();
    let picture = |s: &str| Ob { tag: 110, class: Some(600), kids: vec![raw(0, s)], ..Ob::default() };
    let mut parts = vec![object(ITEM, 10, w.id(), vec![raw(172, "17114a"), raw(192, "10"), raw(144, "1c"), raw(106, "05"), raw(14, "000000000011001d"), picture("f7"), raw(80, "01000000"), raw(9, "01000000"), Ob { tag: 270, class: Some(1), kids: vec![raw(2, "0404"), leaf(3, *b"Pane"), raw(5, "01000000")], ..Ob::default() }])];
    for (flags, role, grows, at, p, front) in [("0d72", "27", "00c2", "000002590262026a", "00", None), ("0d72", "26", "38", "0262000002730259", "00", None), ("0d73", "2c", "0a", "026202590273026a", "fe93", Some("00b3b3b3")), ("73", "1c", "78", "0000000002620259", "fd40", Some("00ffffff"))] {
        let mut kids = vec![raw(172, flags), raw(192, role)];
        if role != "1c" { kids.push(raw(144, "1c")) }
        kids.extend([raw(106, grows), raw(14, at), picture(p)]);
        kids.extend(front.map(|c| raw(80, c)));
        kids.push(raw(9, front.unwrap_or("00b3b3b3")));
        parts.push(object(ITEM, 9, w.id(), kids));
    }
    parts.push(object(ITEM, 104, w.id(), vec![raw(192, "42")]));
    let (a, b) = (w.id(), w.id());
    let pane = object(188, 284, 12, vec![raw(172, "260830"), raw(106, "00f0"), raw(14, "002e000002a1026a"), list(194, parts), raw(187, "050d51"), raw(152, "00010001"), raw(177, "ffe20000"), raw(64, "001e000002800259"), list(303, items.clone()), picture("00")]);
    let inner = object(214, 76, 10, vec![raw(172, "010000"), raw(14, "0000000000000000"), raw(615, "00"), list(54, refs(&items)), pane, raw(598, "0000000000000000"), object(38, 127, a, vec![raw(36, "12cf"), list(42, vec![])]), object(126, 257, b, vec![])]);
    object(-7, 126, 1, vec![inner, raw(183, "002e000002a1026a"), raw(45, "0000000000000000"), raw(177, "0051000c"), raw(123, "1f"), list(11, vec![])])
}
/// A plain icon: a frame and the letters VI.
fn icon() -> (Vec<u8>, Vec<u8>) {
    let on = |x: usize, y: usize| {
        let edge = x == 0 || y == 0 || x == 31 || y == 31;
        let v = (10..22).contains(&y) && { let d = (y - 10) / 2; x == 7 + d || x == 8 + d || x == 17 - d || x == 18 - d };
        let i = (10..22).contains(&y) && (22..24).contains(&x);
        edge || v || i
    };
    let wide = (0..1024).map(|k| if on(k % 32, k / 32) { 0xff } else { 0 }).collect();
    let bits = (0..128).map(|k| (0..8).fold(0, |v, b| v << 1 | on((k % 4) * 8 + b, k / 4) as u8)).collect();
    (bits, wide)
}
/// Sixteen bytes that no other file has.
fn unique(salt: &[u8]) -> [u8; 16] {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    md5(&[&now.to_be_bytes()[..], &crate::ops::random().to_be_bytes(), salt].concat())
}
fn container(parts: &[(&str, i32, Vec<u8>)], name: &str) -> Vec<u8> {
    let (mut data, mut rows) = (vec![], vec![]);
    for (k, (_, id, d)) in parts.iter().enumerate() {
        rows.extend(id.to_be_bytes());
        for v in [if k == 0 { 0 } else { u32::MAX }, 0, data.len() as u32, 0] { rows.extend(v.to_be_bytes()) }
        data.extend((d.len() as u32).to_be_bytes());
        data.extend(d);
        while data.len() % 4 != 0 { data.push(0) }
    }
    let mut table = (parts.len() as u32 - 1).to_be_bytes().to_vec();
    for (k, (n, ..)) in parts.iter().enumerate() {
        table.extend(n.as_bytes());
        for v in [0, 4 + 12 * parts.len() as u32 + 20 * k as u32] { table.extend(v.to_be_bytes()) }
    }
    table.extend(rows);
    let title: Vec<u8> = letters(name).into_iter().take(255).collect();
    let mut head = b"RSRC\r\n\0\x03LVINLBVW".to_vec();
    for v in [32 + data.len(), 52 + table.len() + 1 + title.len(), 32, data.len()] { head.extend((v as u32).to_be_bytes()) }
    let mut out = [&head[..], &data, &head].concat();
    for v in [0, 0, 32, 52, 52 + table.len()] { out.extend((v as u32).to_be_bytes()) }
    out.extend(table);
    out.push(title.len() as u8);
    out.extend(title);
    out
}

/// A program as the bytes of a VI, and what the user should know about it.
pub fn write(program: &Value, name: &str) -> Result<(Vec<u8>, Vec<String>), String> {
    let types = |p: &Value| -> Result<HashMap<String, Type>, String> {
        let read: Program = serde_json::from_value(p.clone()).map_err(|e| format!("This is not a VIcraft program: {e}"))?;
        Ok(check(&read).1.types.into_iter().filter_map(|(k, t)| Some((k, Type::parse(&t)?))).collect())
    };
    let program = &remembering(program);
    let before = types(program)?;
    let mut p = spelled_out(program, &before);
    // What a block without a counterpart in VIcraft gives is known from before.
    let mut given = types(&p)?;
    for (k, t) in before { given.entry(k).or_insert(t); }
    for n in p["nodes"].as_array().into_iter().flatten() {
        // New blocks say what they give: VIcraft does not know them all, nor what comes after those.
        for (port, t) in n["gives"].as_object().into_iter().flatten() {
            if let Some(t) = t.as_str().and_then(Type::parse) { given.entry(format!("{}:{port}", text(n, "id"))).or_insert(t); }
        }
    }
    files(&mut p, &mut given);
    let empty = vec![];
    let mut w = Writer { nodes: p["nodes"].as_array().unwrap_or(&empty), wires: p["wires"].as_array().unwrap_or(&empty), given, types: Types { all: vec![], heap: vec![] }, last: 30, panel: vec![], ends: HashMap::new(), notes: vec![], left_out: vec![], locals: false, places: vec![], own_part: HashMap::new(), told: HashMap::new(), lost: 0, inside: HashMap::new(), beside: vec![] };
    w.notes = about_devices(program);
    w.types.put(0, &[], "");
    // The connector pane: twelve places, none of them used.
    let pane = |used: u8| { let mut d = vec![0u8; 80]; d[1] = 12; d[26] = used; d[29] = 0x78; d };
    let ends = [w.types.put(0xf0, &pane(2), ""), w.types.put(0xf0, &pane(0), "")];
    let root = w.diagram(None, [0.0, 0.0], vec![]);
    let mut root = root;
    if w.locals {
        point(&mut root, &w.places);
        point_event(&mut root, &w.own_part);
    }
    let items = std::mem::take(&mut w.panel);
    let front = window(&mut w, items);
    let back = object(-7, 126, 2, vec![root, raw(183, "002e000002900259"), raw(45, "002e000002900259"), raw(177, "0051028a"), raw(123, "1f")]);

    let mut types = (w.types.all.len() as u32).to_be_bytes().to_vec();
    w.types.all.iter().for_each(|t| types.extend(t));
    let top: Vec<usize> = ends.into_iter().chain(w.types.heap.iter().copied()).collect();
    if top.len() > 0x7fff || w.types.all.len() > 0x7fff {
        return Err("This program is too large for a VI.".into());
    }
    for v in std::iter::once(top.len()).chain(top.iter().copied()) { types.extend((v as u16).to_be_bytes()) }

    let nothing = md5(b"");
    let title = if name.to_lowercase().ends_with(".vi") { name.to_string() } else { format!("{name}.vi") };
    let mut settings = VERSION.to_vec();
    settings.extend(hex("0000000020000600000000040003003c0000001f408002000000000100010002ffffffff"));
    settings.extend([0; 12]);
    settings.extend(unique(b"1"));
    settings.extend(hex("0000000c0000001000000000"));
    settings.extend(unique(b"2"));
    settings.extend(nothing);
    settings.extend([0; 8]);
    settings.extend(unique(b"3"));
    settings.extend(hex("00000000ffffffff"));
    settings.extend(nothing);
    // About how many objects each holds.
    fn count(o: &Ob) -> u32 { o.id.is_some() as u32 + o.kids.iter().map(count).sum::<u32>() }
    let sizes = [count(&front) + 4, count(&back) + 4];
    let (front, back) = (heap(&front), heap(&back));
    // No password, no library, and no numbers, strings or paths on the connector pane.
    let first = md5(&[&nothing[..], &settings, &[0; 12]].concat());
    let second = md5(&[first, md5(&back[4..])].concat());
    let four = |v: u32| v.to_be_bytes().to_vec();
    let link = |s: &[u8; 4]| [&[0, 1][..], s, &hex("000000000003")].concat();
    let (bits, wide) = icon();
    let mark = |n: &str| [&four(1)[..], &four(n.len() as u32), n.as_bytes(), &four(21), &VERSION, &hex("0000000100040021000100000100000000")].concat();
    let file = container(&[
        ("LVSR", 0, settings),
        ("RTSG", 0, unique(b"4").to_vec()),
        ("vers", 4, [&VERSION[..], &hex("0000000432312e3000")].concat()),
        ("CONP", 0, vec![0, 1]),
        ("LIvi", 0, link(b"LVIN")),
        ("BDPW", 0, [nothing, first, second].concat()),
        ("ICON", 0, bits),
        ("icl8", 0, wide),
        ("CPC2", 0, vec![0, 2]),
        ("LIfp", 0, link(b"FPHP")),
        ("FPEx", 0, four(0)),
        ("FPHb", 0, pack(&front)),
        ("FPSE", 0, four(sizes[0])),
        ("VPDP", 0, four(0)),
        ("LIbd", 0, link(b"BDHP")),
        ("BDEx", 0, four(0)),
        ("BDHb", 0, pack(&back)),
        ("BDSE", 0, four(sizes[1])),
        ("VITS", 0, mark("NI.LV.All.SourceOnly")),
        ("DTHP", 0, if w.types.heap.is_empty() { vec![0, 0] } else { [(w.types.heap.len() as u16).to_be_bytes(), [0, 3]].concat() }),
        ("MUID", 0, four(w.last as u32)),
        ("HIST", 0, hex("00000002000004000000000200000000000000000000000000000000000000000000000000000000")),
        ("VCTP", 0, pack(&types)),
        ("FTAB", 128, hex("000100020003000400000048000f04000000000f00d900d400000051000f04000000000f00d900d40000005a000f04000000000f00d900d400000063800084008000000f00d900d4085365676f65205549085365676f65205549085365676f652055490130")),
    ], &title);

    let mut notes = vec![];
    if !w.left_out.is_empty() {
        notes.push(format!("Left out, with {} wire{}, because VIcraft cannot write it to a VI yet: {}.", w.lost, if w.lost == 1 { "" } else { "s" }, w.left_out.join(", ")));
    } else if w.lost > 0 {
        notes.push(format!("{} wire{} could not be written.", w.lost, if w.lost == 1 { "" } else { "s" }));
    }
    let mut seen = HashSet::new();
    notes.extend(w.notes.into_iter().filter(|n| seen.insert(n.clone())));
    Ok((file, notes))
}

/// Saves it as a file. A VI that came from LabVIEW holds more than VIcraft can
/// write, so only VIcraft's own are replaced.
pub fn save(program: &Value, path: &Path, fresh: bool) -> Result<Value, String> {
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("vi")) {
        return Err("LabVIEW VIs end in .vi.".into());
    }
    let shown = path.display();
    if path.exists() {
        if fresh {
            return Err(format!("There is a file {shown} already. Ask the user whether it may be replaced, then give replace: true."));
        }
        let old = std::fs::read(path).map_err(|e| format!("Could not look at {shown}: {e}"))?;
        let mark = icon().1;
        if !old.windows(mark.len()).any(|w| w == mark) {
            return Err(format!("{shown} was not written by VIcraft, and may hold what VIcraft cannot write. It was left as it is: choose another name."));
        }
    }
    let (bytes, notes) = write(program, &path.file_stem().unwrap_or_default().to_string_lossy())?;
    let new = path.with_extension("vi-new");
    std::fs::write(&new, bytes).and_then(|_| std::fs::rename(&new, path)).map_err(|e| format!("Could not save {shown}: {e}"))?;
    Ok(json!({ "path": path, "notes": notes }))
}
