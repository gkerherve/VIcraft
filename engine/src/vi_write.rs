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
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::Path;

const PARTS: &str = include_str!("vi_parts.txt");
const FUNCTIONS: &str = include_str!("vi_functions.txt");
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
        if n < 0xff {
            out.push(n as u8);
        } else if n < 0xffff {
            out.push(0xff);
            out.extend((n as u16).to_be_bytes());
        } else {
            out.extend([0xff; 3]);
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
            Type::Serial | Type::Board => self.put(0, &[], ""),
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
    starts: Vec<String>,
    lost: usize,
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
        let lines: Vec<(usize, &str)> = PARTS.lines().skip_while(|l| l.strip_prefix("= ") != Some(name)).skip(1).take_while(|l| !l.starts_with('=')).map(|l| (l.len() - l.trim_start().len(), l.trim_start())).collect();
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
                if let Some(g) = props["was"].as_str() {
                    let s = format!("“{g}” is an XY graph in VIcraft and arrays of its X and Y values in the VI. In LabVIEW: bundle each pair and wire it to an XY Graph.");
                    if !self.notes.contains(&s) { self.notes.push(s) }
                }
                gets.unwrap_or(Type::Dbl.arr())
            }
            "graph" => {
                let t = gets.filter(|t| t.is_num() && t.item().is_some())?;
                self.notes.push(format!("“{label}” is a graph in VIcraft and an array of numbers in the VI. In LabVIEW: right-click ▸ Replace ▸ Graph."));
                t
            }
            "chart" => {
                let t = gets.filter(|t| t.is_num())?;
                self.notes.push(format!("“{label}” is a chart in VIcraft and shows only the latest value in the VI. In LabVIEW: right-click ▸ Replace ▸ Graph."));
                t
            }
            _ => return None,
        };
        let indicator = spec(kind).is_some_and(|s| s.outputs(&serde_json::from_value(n.clone()).unwrap()).is_empty());
        let item = ty.item().cloned();
        let part = match (&ty, &item) {
            (Type::Dbl | Type::I32, _) => "num",
            (Type::Bool, _) => "bool",
            (Type::Str, _) => "str",
            (_, Some(Type::Dbl | Type::I32)) => "arr",
            _ => return None,
        };
        let start = &props["value"];
        if !indicator && !matches!(start, Value::Null | Value::Bool(false)) && start.as_f64() != Some(0.0) && start.as_str() != Some("") && start.as_array().is_none_or(|q| !q.is_empty()) {
            self.starts.push(format!("{label} = {}", start.as_str().map_or(start.to_string(), str::to_string)));
        }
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
            Some(t) => vec![own, self.types.of(&Type::I32, ""), own, self.types.of(&t, "Numeric")],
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
        self.panel.push(object(ITEM, 18, id, kids));
        Some((id, ty, indicator))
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
                "bool_const" => (Type::Bool, "bool", vec![0, (*v == true) as u8], 1),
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
                let port = ports.iter().find(|p| p.0 == index).map(|p| p.1);
                let ty = match port {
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
                    self.end(id, p, None, term, [x + dx + m[0], y + dy + m[1]], ty);
                }
            }
            let mut kids = vec![];
            if flags != "-" { kids.push(raw(172, flags)) }
            kids.extend([list(268, terms), area(14, [x, y, x + 32.0, y + 32.0]), int(231, order), raw(27, "020003"), int(203, number), raw(202, icon)]);
            return Some(object(ITEM, 47, me, kids));
        }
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
            "array_index" => (68, 27.0, vec![one("array", false, "020000", "0000000000120010"), one("element", true, "01", "00000010001b0020"), one("index", false, "600000", "00120000001a0010")]),
            "array_subset" => (72, 35.0, vec![one("array", false, "010000", "0000000000120010"), one("subarray", true, "01", "0000001000230020"), one("index", false, "-", "00120000001a0010"), one("length", false, "020000", "001a000000220010")]),
            "array_init" => (276, 27.0, vec![one("element", false, "020000", "0000000000120010"), one("array", true, "01", "00000010001b0020"), one("size", false, "-", "00120000001a0010")]),
            "array_concat" => (58, 17.0, vec![one("array", true, "01", "0000001000110020"), one("a", false, "050000", "0000000000080010"), one("b", false, "050000", "0008000000100010")]),
            _ => return None,
        };
        let y = y(h);
        let mut dcos = vec![];
        let mut extra = None;
        for (port, out, flags, p) in &ports {
            let ty = if *out { self.output(n, port) } else { self.input(n, port) };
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
            terms.push(object(ITEM, 21, term, vec![raw(172, if *out { "1040" } else { "009040" }), object(48, class + 1, dco, kids)]));
            terms.extend(extra.take());
            let m = middle(*p);
            self.end(id, port, None, term, [x + m[0], y + m[1]], ty);
        }
        let mut kids = vec![list(268, terms), area(14, [x, y, x + 32.0, y + h]), int(231, order), raw(27, "020003")];
        let (rows, first) = if matches!(class, 68 | 72 | 276) { (dcos[2..3].to_vec(), dcos[1]) } else { (dcos[1..].to_vec(), if class == 52 { dcos[1] } else { dcos[0] }) };
        kids.push(list(51, rows.into_iter().map(|q| refer(ITEM, q)).collect()));
        kids.push(refer(49, first));
        match class {
            68 | 276 => kids.push(refer(244, dcos[0])),
            72 => kids.extend([refer(111, dcos[0]), list(131, vec![refer(ITEM, dcos[3])])]),
            _ => {}
        }
        Some(object(ITEM, class, me, kids))
    }

    fn structure(&mut self, n: &Value, [ox, oy]: [f64; 2], order: i64) -> Ob {
        let (id, kind) = (text(n, "id"), text(n, "kind"));
        let (ax, ay) = ((number(n, "x") / SCALE).round(), (number(n, "y") / SCALE).round());
        let (w, h) = ((number(n, "w") / SCALE).round().max(60.0), (number(n, "h") / SCALE).round().max(50.0));
        let (x, y) = (ax - ox, ay - oy);
        let me = self.id();
        let labels: Vec<String> = n["props"]["frames"].as_array().map_or(vec![], |q| q.iter().map(|q| q.as_str().unwrap_or("").to_string()).collect());
        let frames = if kind == "case" { labels.len().max(1) } else { 1 };
        let side = if kind == "case" { "42" } else { "22" };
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
            kids.push(s.typed(&r.ty));
            kids.push(area(266, r.place));
            kids.extend(r.more);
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
            _ => {}
        }
        if kind != "case" {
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
                        ("case", true, _, true) => "300801",
                        (_, true, true, _) => "01000801",
                        (_, false, true, _) => "01000800",
                        (_, true, ..) => "0801",
                        _ => "0800",
                    };
                    if q["when"] == true || q["join"] == true {
                        self.notes.push("A loop tunnel that joins arrays or takes values on a condition is an ordinary indexing tunnel in the VI.".into());
                    }
                    let inner = format!("{side}{}", if out { "8000" } else { "0000" });
                    let outside = format!("{}0{}", if kind == "case" { "4" } else { "2" }, if out { "0040" } else { "8040" });
                    let place = if out { [w - 9.0, y, w, y + 9.0] } else { [0.0, y, 9.0, y + 9.0] };
                    let own = index.then(|| (self.id(), self.typed(&inner_ty)));
                    let mut term = rim(self, d, Rim { class: if kind == "case" { 45 } else { 34 }, flags, place, inner: &inner, port_in: Some(port(a)), outer: Some((&outside, port(b))), ty, inner_ty, more: vec![] }).1.unwrap();
                    if let Some((q, ty)) = own {
                        let o = term.kids.last_mut().unwrap();
                        let same = o.kids.iter().find(|q| q.tag == 268).unwrap().clone();
                        o.kids.push(object(117, 35, q, vec![raw(172, if out { "01000001" } else { "01000000" }), same, ty, refer(139, d)]));
                    }
                    outer.push(term);
                    tunnels.push(refer(ITEM, d));
                }
            }
        }
        let diagrams = inside.into_iter().enumerate().map(|(f, terms)| self.diagram(Some((id, f)), [ax, ay], terms)).collect();
        let (class, flags) = match kind { "for" => (32, "10004000"), "while" => (33, "10004200"), _ => (44, "10010280") };
        let mut kids = vec![raw(172, flags), list(268, outer), area(14, [x, y, x + w, y + h]), int(231, order), raw(27, "020003"), area(43, [x + 6.0, y + 6.0, x + w - 6.0, y + h - 6.0]), list(280, tunnels)];
        if kind == "case" {
            let shown = n["show"].as_i64().unwrap_or(0).clamp(0, frames as i64 - 1);
            if shown > 0 { kids.push(int(46, shown)) }
        }
        kids.push(list(63, diagrams));
        if kind == "while" { kids.push(raw(250, "007f7f7f")) }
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

    /// Which value goes to which frame, from labels such as "1, 3..5, Default".
    fn cases(&mut self, labels: &[String], ty: &Type) -> Vec<Ob> {
        let label = object(227, 149, self.id(), vec![raw(172, "240131"), raw(192, "50"), raw(144, "09"), raw(106, "34"), raw(14, "0000005d00110099"), Ob { tag: 110, class: Some(600), kids: vec![raw(0, "f5")], ..Ob::default() }, raw(9, "00ffffff"), Ob { tag: 270, class: Some(1), kids: vec![raw(2, "4501"), leaf(3, letters(&format!(" {} ", labels.first().map_or("", |s| s)))), raw(5, "00ffffff")], ..Ob::default() }, raw(161, "0a")]);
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
        let mut blocks = vec![];
        let mut order = 0;
        for n in nodes {
            order += 2;
            let kind = text(n, "kind");
            let done = match kind {
                "decor" => continue,
                "while" | "for" | "case" => Some(self.structure(n, origin, order)),
                _ if kind.ends_with("_const") || spec(kind).is_some() && n["panel"].is_object() => match self.terminal(n, origin) {
                    Some(t) => { terms.push(t); continue }
                    None => None,
                },
                _ => self.block(n, origin, order),
            };
            match done {
                Some(o) => blocks.push(o),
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
            let (Some(a), Some(b)) = (find(&w["from"]), find(&w["to"])) else { self.lost += 1; continue };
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

/// A wire's colour and thickness, by its type.
fn look(t: &Type, constant: bool) -> Vec<u8> {
    let mut deep = 0;
    let mut q = t;
    while let Type::Arr(t) = q { deep += 1; q = t }
    let (a, b) = match q { Type::I32 => (1, 3), Type::Dbl => (1, 10), Type::Bool => (1, 0x21), Type::Str => (2, 0x30), Type::Cluster(_) | Type::Err => (0x83, 0x50), _ => (1, 0x70) };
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

/// Functions whose number is not known, put together from some that are, and XY
/// graphs as the arrays they show.
fn simpler(nodes: &mut Vec<Value>, wires: &mut Vec<Value>) {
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
            "square" => {
                let Some(x) = source(wires, &id, "x") else { continue };
                wires.push(wire(n, &x, &id, "y"));
                rename(wires, &id, "x²", out("x×y"));
                n["kind"] = json!("mul");
            }
            k @ ("gt0" | "lt0" | "eq0" | "ge0" | "le0" | "ne0") => {
                let kind = k[..2].to_string();
                n["kind"] = json!(kind);
                n["inputs"]["y"] = json!(0);
            }
            "xor" => n["kind"] = json!("ne"),
            "neg" => {
                wires.iter_mut().filter(|w| w["to"]["node"] == id.as_str()).for_each(|w| w["to"]["port"] = json!("y"));
                rename(wires, &id, "−x", out("x−y"));
                n["kind"] = json!("sub");
                n["inputs"] = json!({ "x": 0 });
            }
            "abs" => {
                let Some(x) = source(wires, &id, "x") else { continue };
                let minus = beside(n, "minus", "sub", json!({ "x": 0 }));
                rename(wires, &id, "|x|", out("max"));
                wires.push(wire(n, &x, text(&minus, "id"), "y"));
                wires.push(wire(n, &json!({ "node": minus["id"], "port": "x−y" }), &id, "y"));
                more.push(minus);
                n["kind"] = json!("maxmin");
                n["x"] = json!(number(n, "x") + 100.0);
            }
            k @ ("nand" | "nor") => {
                let not = beside(n, "not", "not", json!({}));
                rename(wires, &id, "result", json!({ "node": not["id"], "port": "not x" }));
                wires.push(wire(n, &out("result"), text(&not, "id"), "x"));
                let kind = k[1..].to_string();
                n["kind"] = json!(kind);
                more.push(not);
            }
            "mean" => {
                let Some(x) = source(wires, &id, "X") else { continue };
                let (sum, size) = (beside(n, "sum", "array_sum", json!({})), beside(n, "size", "array_size", json!({})));
                for (q, port, to) in [(&sum, "sum", "x"), (&size, "size", "y")] {
                    wires.push(wire(n, &x, text(q, "id"), "array"));
                    wires.push(wire(n, &json!({ "node": q["id"], "port": port }), &id, to));
                }
                wires.retain(|w| !(w["to"]["node"] == id.as_str() && w["to"]["port"] == "X"));
                rename(wires, &id, "mean", out("x÷y"));
                more.extend([sum, size]);
                n["kind"] = json!("div");
                n["x"] = json!(number(n, "x") + 100.0);
            }
            _ => {}
        }
    }
    // An XY graph's curves, each a bundle of two arrays.
    let kinds: HashMap<String, String> = nodes.iter().map(|n| (text(n, "id").into(), text(n, "kind").into())).collect();
    let mut gone = HashSet::new();
    for n in nodes.iter().filter(|n| text(n, "kind") == "xy_graph") {
        let id = text(n, "id");
        let Some(from) = source(wires, id, "value") else { continue };
        let from = text(&from, "node").to_string();
        let kind = |id: &str| kinds.get(id).map_or("", |k| k);
        let curves: Vec<String> = match kind(&from) {
            "bundle" => vec![from.clone()],
            "array_build" => (0..64).map_while(|k| source(wires, &from, &format!("element {k}"))).map(|e| text(&e, "node").to_string()).collect(),
            _ => continue,
        };
        let ends: Vec<(Value, Value)> = curves.iter().filter(|c| kind(c) == "bundle").filter_map(|c| Some((source(wires, c, "element 0")?, source(wires, c, "element 1")?))).collect();
        if ends.is_empty() || ends.len() != curves.len() {
            continue;
        }
        let name = Some(text(n, "label")).filter(|l| !l.is_empty()).unwrap_or("XY graph").to_string();
        let mut row = 0.0;
        for (k, (x, y)) in ends.iter().enumerate() {
            for (axis, from) in [("X", x), ("Y", y)] {
                let new = format!("{id}_{axis}{k}");
                let label = if curves.len() > 1 { format!("{name}, {axis} {}", k + 1) } else { format!("{name}, {axis}") };
                more.push(json!({ "id": new, "kind": "array_indicator", "label": label, "parent": n["parent"], "frame": n["frame"], "x": n["x"], "y": number(n, "y") + 30.0 * row, "props": { "was": name },
                    "panel": { "x": number(&n["panel"], "x") + 250.0 * (row % 2.0), "y": number(&n["panel"], "y") + 250.0 * (row / 2.0_f64).floor() } }));
                wires.push(wire(n, from, &new, "value"));
                row += 1.0;
            }
        }
        wires.retain(|w| w["to"]["node"] != id);
        gone.insert(id.to_string());
        // What only fed the graph goes with it.
        for q in std::iter::once(&from).chain(&curves) {
            if !wires.iter().any(|w| w["from"]["node"] == q.as_str()) {
                wires.retain(|w| w["to"]["node"] != q.as_str());
                gone.insert(q.clone());
            }
        }
    }
    nodes.retain(|n| !gone.contains(text(n, "id")));
    nodes.extend(more);
}

/// Values set on unwired inputs become constants, constant arrays are built,
/// and "continue if true" becomes "stop if not".
fn spelled_out(p: &Value) -> Value {
    let mut p = p.clone();
    let mut nodes = p["nodes"].as_array().cloned().unwrap_or_default();
    let mut wires = p["wires"].as_array().cloned().unwrap_or_default();
    simpler(&mut nodes, &mut wires);
    let mut out = vec![];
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
                set.push((port.clone(), v.clone(), if port == "N" || port == "?" { "i32" } else { "dbl" }.into()));
            }
        }
        for (k, (port, v, rep)) in set.into_iter().filter(|s| !fed.contains(&(id.clone(), s.0.clone()))).enumerate() {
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
    let p = spelled_out(program);
    let read: Program = serde_json::from_value(p.clone()).map_err(|e| format!("This is not a VIcraft program: {e}"))?;
    let given = check(&read).1.types.into_iter().filter_map(|(k, t)| Some((k, Type::parse(&t)?))).collect();
    let empty = vec![];
    let mut w = Writer { nodes: p["nodes"].as_array().unwrap_or(&empty), wires: p["wires"].as_array().unwrap_or(&empty), given, types: Types { all: vec![], heap: vec![] }, last: 30, panel: vec![], ends: HashMap::new(), notes: vec![], left_out: vec![], starts: vec![], lost: 0 };
    w.types.put(0, &[], "");
    // The connector pane: twelve places, none of them used.
    let pane = |used: u8| { let mut d = vec![0u8; 80]; d[1] = 12; d[26] = used; d[29] = 0x78; d };
    let ends = [w.types.put(0xf0, &pane(2), ""), w.types.put(0xf0, &pane(0), "")];
    let root = w.diagram(None, [0.0, 0.0], vec![]);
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
    if !w.starts.is_empty() {
        notes.push(format!("Controls start empty or at 0 in the VI. Set these in LabVIEW: {}.", w.starts.join(", ")));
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
