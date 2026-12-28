//! Property Nodes: what a program can change of the look of its own front
//! panel while it runs. The front end draws it; here it is only kept.
use crate::model::Node;
use crate::panel::Draw;
use crate::compile::Graph;
use crate::value::{Type, Value};
use std::sync::OnceLock;

/// Name, type and title of each, also read by the front end.
pub fn all() -> &'static [(String, Type)] {
    static ALL: OnceLock<Vec<(String, Type)>> = OnceLock::new();
    ALL.get_or_init(|| {
        let v: Vec<[String; 3]> = serde_json::from_str(include_str!("../looks.json")).unwrap();
        v.into_iter().map(|[name, ty, _]| (name, Type::parse(&ty).unwrap())).collect()
    })
}
pub fn type_of(n: &Node) -> Option<Type> {
    let p = n.text("prop");
    all().iter().find(|q| q.0 == p).map(|q| q.1.clone())
}
/// Between the one it belongs to and its name.
pub const MARK: char = '\u{1f}';
pub fn key(n: &Node) -> String {
    format!("{}{MARK}{}", n.text("of"), n.text("prop"))
}
/// What is only read is not sent to the panel.
pub fn draw(g: &Graph, n: &Node) -> Draw {
    if g.nodes.iter().any(|q| q.kind == "prop_set" && key(q) == key(n)) { Draw::Look } else { Draw::Unseen }
}

/// What it is before the program changes it.
pub fn start(of: &Node, prop: &str) -> Value {
    let words = |s: &str| Value::array(&Type::Str, s.split(',').map(|t| Value::text(t.trim().to_string())).filter(|t| !t.str().is_empty()).collect());
    match prop {
        "visible" => Value::Bool(true),
        "region" => Value::from_json(&Type::Dbl.arr(), of.props.get("region").unwrap_or(&serde_json::Value::Null)),
        "blink" => Value::Bool(false),
        "disabled" => Value::Int(0),
        "colour" => Value::Int(i32::from_str_radix(of.text("tone").trim_start_matches('#'), 16).unwrap_or(0)),
        "label" => Value::text(of.label.clone()),
        "texts" => { let t = of.text("text"); Value::array(&Type::Str, vec![Value::text(t.to_string()), Value::text(t.to_string())]) }
        "items" | "names" => words(of.text(prop)),
        "min" | "xmin" => Value::Num(of.num(prop, 0.0)),
        "max" | "xmax" => Value::Num(of.num(prop, 10.0)),
        _ => Value::text(of.text(prop).to_string()),
    }
}

// Cursors of a graph. One list holds them all: which one is active, then the
// x, the y and the point's index of each. A cursor sits on a point of the
// first curve, as LabVIEW's does when it is locked to a plot.
pub const CURSORS: &str = "cursors";
/// Which of a cursor's numbers a property is: active, x, y, index.
pub fn cursor_field(prop: &str) -> Option<u8> {
    Some(match prop { "cursor" => 0, "cursor_x" => 1, "cursor_y" => 2, "cursor_index" => 3, _ => return None })
}
pub fn cursors_key(of: &str) -> String {
    format!("{of}{MARK}{CURSORS}")
}
/// How many the graph has: as many as it is set to, and as the Property Nodes speak of.
pub fn cursor_count(g: &Graph, of: &Node) -> usize {
    let named = g.nodes.iter().filter(|q| q.kind.starts_with("prop_") && q.text("of") == of.id && cursor_field(q.text("prop")).is_some());
    let most = named.map(|q| q.num("cursor", 0.0).max(0.0) as usize + 1).max().unwrap_or(0);
    (of.num("cursors", 0.0).clamp(0.0, 8.0) as usize).max(most.min(8))
}
pub fn cursors_start(count: usize) -> Value {
    let mut v = vec![0.0];
    (0..count).for_each(|_| v.extend([f64::NAN, f64::NAN, -1.0]));
    Value::nums(v)
}
/// The points of the first curve of what a graph shows.
pub fn first_curve(v: &Value) -> (Vec<f64>, Vec<f64>) {
    let start = |t: f64| if t > 1e8 { 0.0 } else { t };
    let wave = |x0: f64, dx: f64, y: &Value| { let y = y.floats().to_vec(); ((0..y.len()).map(|k| x0 + dx * k as f64).collect(), y) };
    let group = |g: &[Value]| match g {
        [x0, dx, y] if !x0.is_array() => wave(start(x0.num()), dx.num(), if let Value::List(l) = y && let Some(f) = l.first() { f } else { y }),
        [x, y, ..] => { let (x, y) = (x.floats(), y.floats()); let n = x.len().min(y.len()); (x[..n].to_vec(), y[..n].to_vec()) }
        _ => (vec![], vec![]),
    };
    match v {
        Value::Group(g) => group(g),
        Value::List(l) => match l.first() { Some(Value::Group(g)) => group(g), Some(f) if f.is_array() => wave(0.0, 1.0, f), _ => (vec![], vec![]) },
        v if v.is_array() => wave(0.0, 1.0, v),
        _ => (vec![], vec![]),
    }
}
/// The cursors as they stand on what the graph shows now: one that was never
/// placed gets a place, and each follows its point.
pub fn settled(p: &crate::panel::Panel, list: u32, graph: u32) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let mut c = p.val(list).floats().to_vec();
    let (x, y) = first_curve(&p.val(graph));
    let (n, before) = ((c.len().max(1) - 1) / 3, c.clone());
    if !x.is_empty() {
        for k in 0..n {
            let at = &mut c[1 + 3 * k..4 + 3 * k];
            if at[0].is_nan() && at[2] < 0.0 { at[2] = ((k + 1) * x.len() / (n + 1)) as f64 }
            let i = at[2];
            if i >= 0.0 && (i as usize) < x.len() { (at[0], at[1]) = (x[i as usize], y[i as usize]) }
        }
    }
    if c.iter().zip(&before).any(|(a, b)| a.to_bits() != b.to_bits()) { p.set_val(list, Value::nums(c.clone())) }
    (c, x, y)
}
fn which(c: &[f64], k: i32) -> Option<usize> {
    let n = (c.len().max(1) - 1) / 3;
    if n == 0 { return None }
    Some((if k < 0 { c[0] as i64 } else { k as i64 }).clamp(0, n as i64 - 1) as usize)
}
pub fn cursor_read(p: &crate::panel::Panel, list: u32, graph: u32, k: i32, field: u8) -> Value {
    let (c, ..) = settled(p, list, graph);
    let Some(k) = which(&c, k) else { return if field == 1 || field == 2 { Value::Num(0.0) } else { Value::Int(0) } };
    match field {
        0 => Value::Int(k as i32),
        3 => Value::Int(c[3 + 3 * k] as i32),
        f => Value::Num(Some(c[f as usize + 3 * k]).filter(|v| v.is_finite()).unwrap_or(0.0)),
    }
}
/// A new x goes to the nearest point; a new index to that point.
pub fn cursor_write(p: &crate::panel::Panel, list: u32, graph: u32, k: i32, field: u8, v: f64) {
    let (mut c, x, y) = settled(p, list, graph);
    if field == 0 {
        let n = (c.len().max(1) - 1) / 3;
        if n > 0 { c[0] = v.clamp(0.0, n as f64 - 1.0).round() }
    } else if let Some(k) = which(&c, k) {
        let at = &mut c[1 + 3 * k..4 + 3 * k];
        let near = || x.iter().enumerate().filter(|q| q.1.is_finite()).min_by(|a, b| (a.1 - v).abs().total_cmp(&(b.1 - v).abs())).map(|q| q.0);
        match (field, if field == 3 { Some(v.max(0.0) as usize).filter(|_| !x.is_empty()).map(|i| i.min(x.len() - 1)) } else { near() }) {
            (1 | 3, Some(i)) => at.copy_from_slice(&[x[i], y[i], i as f64]),
            (1, None) => at[0] = v,
            (3, None) => at[2] = v.max(0.0).floor(),
            (2, _) => at[1] = v,
            _ => {}
        }
    }
    p.set_val(list, Value::nums(c));
}
