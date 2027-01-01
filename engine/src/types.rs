//! Works out what every wire carries, and says which wires cannot work.
//!
//! Port types in the catalogue: a plain type, or
//! N number or array of them · L Boolean or array of them · E anything that
//! can be compared · T any one type, [T] an array of it · rep as the node's
//! `rep` property says · plot, curve, xy, grid, groups what the charts take. Outputs also:
//! D, I, B as N but DBL, I32, Boolean · bundle · #k the k-th of a cluster ·
//! @k the one with the k-th of the block's `names` · same as the input “cluster” ·
//! figures numbers in up to two dimensions · data what can be written down ·
//! script what the text of the node says.
use crate::compile::{Graph, Problem, Sink, Source};
use crate::model::{called as called_port, *};
use crate::script::Script;
use crate::clusters::chosen;
use crate::value::{Parts, Type};
use std::collections::HashMap;

pub struct Types {
    pub source: HashMap<Source, Type>,
    /// The type an input turns what it gets into, if it has one of its own.
    pub sink: HashMap<Sink, Type>,
}

fn widest(a: &Type, b: &Type) -> Type {
    let shape = if depth(a) >= depth(b) { a } else { b };
    if *a.leaf() == Type::Cpx || *b.leaf() == Type::Cpx { return shape.reshaped(Type::Cpx) }
    if *a.leaf() == Type::I32 && *b.leaf() == Type::I32 { shape.clone() } else { shape.reshaped(Type::Dbl) }
}
/// Numbers, arrays of them, or clusters of nothing but those: what LabVIEW's arithmetic takes.
fn numbers(t: &Type) -> bool {
    match t.leaf() { Type::Dbl | Type::I32 | Type::Cpx => true, Type::Cluster(p) => !p.is_empty() && p.iter().all(numbers), _ => false }
}
/// Single numbers of any kind, or arrays of them.
fn figure(t: &Type) -> bool { t.is_num() || *t.leaf() == Type::Cpx }
fn complex(t: &Type) -> bool { match t.leaf() { Type::Cpx => true, Type::Cluster(p) => p.iter().any(complex), _ => false } }
/// What can be worked out with complex numbers.
const COMPLEX: [&str; 22] = ["add", "sub", "mul", "div", "neg", "inc", "dec", "square", "sqrt", "recip", "exp", "ln", "log10", "pow", "sin", "cos", "tan", "abs", "eq", "ne", "cpx_split", "cpx_to_polar"];
fn takes_complex(kind: &str) -> bool { COMPLEX.contains(&kind) || matches!(kind, "cpx_conj" | "to_cpx") }
fn depth(t: &Type) -> usize {
    t.item().map_or(0, |t| 1 + depth(t))
}
/// Both types, or the wider of two numbers of the same shape.
fn meet(a: &Type, b: &Type) -> Option<Type> {
    if a == b {
        Some(a.clone())
    } else if figure(a) && figure(b) && depth(a) == depth(b) {
        Some(widest(a, b))
    } else {
        None
    }
}
fn fits(have: &Type, want: &Type) -> bool {
    // A serial port also goes by its name.
    matches!((have, want), (Type::Str, Type::Serial) | (Type::Serial, Type::Str)) || have == want || have.is_num() && figure(want) && depth(have) == depth(want)
}

fn rep(n: &Node) -> Type {
    if n.text("rep") == "i32" { Type::I32 } else if n.text("rep") == "cdb" { Type::Cpx } else { Type::Dbl }
}

/// What a control on the front panel gives.
pub fn control(n: &Node) -> Option<Type> {
    match n.kind.as_str() {
        "num_control" => Some(rep(n)),
        "bool_control" => Some(Type::Bool),
        "str_control" => Some(Type::Str),
        "array_control" | "cluster_control" => Type::parse(n.text("type")),
        _ => None,
    }
}

/// What something on the front panel holds: an indicator what is wired to it,
/// or what a local variable puts there.
pub fn held(g: &Graph, t: &HashMap<Source, Type>, k: usize) -> Option<Type> {
    let n = &g.nodes[k];
    control(n).or_else(|| match n.kind.as_str() {
        "num_indicator" => Some(rep(n)),
        "bool_indicator" => Some(Type::Bool),
        "str_indicator" => Some(Type::Str),
        _ => g.type_at(t, k, "value").cloned().or_else(|| (0..g.nodes.len()).filter(|q| g.nodes[*q].kind == "local_write" && g.nodes[*q].text("of") == n.id).find_map(|q| g.type_at(t, q, "value").cloned())),
    })
}
/// What a place in memory holds: a control or an indicator of a sub-VI with local variables.
fn cell(g: &Graph, t: &HashMap<Source, Type>, n: &Node) -> Option<Type> {
    Type::parse(n.text("type")).or_else(|| (0..g.nodes.len()).filter(|&q| g.nodes[q].kind == "local_write" && g.nodes[q].text("cell") == n.text("cell")).find_map(|q| g.type_at(t, q, "value").cloned()))
}
/// Which node a local variable stands for.
pub fn target(g: &Graph, n: &Node) -> Option<usize> {
    let of = n.text("of");
    g.nodes.iter().position(|q| q.id == of && (crate::expand::is_output(&q.kind) || crate::expand::is_input(&q.kind)))
}

pub fn infer(g: &Graph, bad: &mut Vec<Problem>) -> Types {
    let mut t: HashMap<Source, Type> = HashMap::new();
    // Types flow along wires, and round loops through shift registers, so
    // go over the program until nothing new turns up.
    loop {
        let before = t.len();
        let mut changed = false;
        for (k, n) in g.nodes.iter().enumerate() {
            let found: Vec<(String, Type)> = if n.is_structure() { structure(g, &t, k, n) } else { function(g, &t, k, n) };
            for (port, ty) in found {
                changed |= t.insert((k, port), ty.clone()) != Some(ty);
            }
        }
        if !changed && t.len() == before {
            break;
        }
    }

    let mut want: HashMap<Sink, Type> = HashMap::new();
    for (k, n) in g.nodes.iter().enumerate() {
        let mut sink = |name: &str, frame: usize, ok: &dyn Fn(&Type) -> Result<Option<Type>, String>| {
            let key = (k, name.to_string(), frame);
            let Some(have) = g.feed.get(&key).and_then(|f| t.get(&f.source)) else { return };
            match ok(have) {
                Ok(Some(w)) => {
                    want.insert(key, w);
                }
                Ok(None) => {}
                Err(e) => bad.push(Problem {
                    node: None,
                    wire: Some(g.feed[&key].wire.clone()),
                    message: format!("This wire carries {}, but the input “{}” takes {e}.", have.plain(), called_port(n, name.split(':').next().unwrap())),
                }),
            }
        };
        let fixed = |w: Type| move |h: &Type| if fits(h, &w) { Ok(Some(w.clone())) } else { Err(w.plain()) };
        if n.is_structure() {
            for q in &n.tunnels {
                match q.kind {
                    TunnelKind::In if q.index => sink(&format!("{}:a", q.id), 0, &|h| if h.item().is_some() { Ok(None) } else { Err("an array, as this tunnel is indexing".into()) }),
                    TunnelKind::In => {}
                    TunnelKind::Out if n.is_loop() => {
                        if q.when {
                            sink(&format!("{}:when", q.id), 0, &fixed(Type::Bool));
                        }
                        if q.join {
                            sink(&format!("{}:a", q.id), 0, &|h| if h.item().is_some() { Ok(None) } else { Err("an array, as this tunnel puts arrays together".into()) });
                        }
                    }
                    TunnelKind::Out => {
                        if let Some(w) = t.get(&(k, format!("{}:b", q.id))) {
                            for f in 0..n.frames().len() {
                                sink(&format!("{}:a", q.id), f, &fixed(w.clone()));
                            }
                        }
                    }
                    TunnelKind::Shift => {
                        if let Some(w) = t.get(&(k, format!("{}:get", q.id))) {
                            for b in q.turns_back() {
                                sink(&format!("{}:init{b}", q.id), 0, &fixed(w.clone()));
                            }
                            for f in 0..n.frames().len() {
                                sink(&format!("{}:put", q.id), f, &fixed(w.clone()));
                            }
                        }
                    }
                }
            }
            match n.kind.as_str() {
                "while" => sink("stop", 0, &fixed(Type::Bool)),
                "for" => sink("N", 0, &fixed(Type::I32)),
                "sequence" => {}
                "event" => sink("timeout", 0, &fixed(Type::I32)),
                _ => sink("?", 0, &|h| match h {
                    Type::Bool | Type::I32 | Type::Str | Type::Err => Ok(None),
                    Type::Dbl => Ok(Some(Type::I32)),
                    _ => Err("a Boolean, a number, a string or an error".into()),
                }),
            }
            continue;
        }
        let s = spec(&n.kind).unwrap();
        let ins = s.inputs(n);
        let (elem, _) = generic(g, &t, k, &ins);
        let key = keyed(g, &t, k, &ins);
        let first = ins.iter().find(|p| p.ty == "E").and_then(|p| g.type_at(&t, k, &p.name));
        for p in &ins {
            // A local variable takes what the one it stands for would take.
            let there = if p.ty == "local" { target(g, n) } else { None };
            let own = there.and_then(|q| held(g, &t, q));
            let ty = match (&there, &own) {
                (Some(q), _) if control(&g.nodes[*q]).is_none() && !matches!(g.nodes[*q].kind.as_str(), "num_indicator" | "array_indicator" | "cluster_indicator") => spec(&g.nodes[*q].kind).unwrap().inputs(&g.nodes[*q])[0].ty.clone(),
                _ => p.ty.clone(),
            };
            sink(&p.name, 0, &|h| match ty.as_str() {
                "local" if !n.text("cell").is_empty() => match cell(g, &t, n) { Some(w) => fixed(w)(h), None => Ok(None) },
                "local" => match (&own, there.map(|q| g.nodes[q].kind.as_str())) {
                    (_, Some("array_indicator")) if h.item().is_none() => Err("an array".into()),
                    (_, Some("cluster_indicator")) if !matches!(h, Type::Cluster(_)) => Err("a cluster".into()),
                    (Some(w), _) => fixed(w.clone())(h),
                    _ => Ok(None),
                },
                "prop" => match crate::looks::type_of(n) { Some(w) => fixed(w)(h), None => Ok(None) },
                "N" => if complex(h) && !takes_complex(&n.kind) { Err("a real number. Take a complex one apart first (Complex To Re/Im)".into()) } else if numbers(h) { Ok(None) } else { Err("a number".into()) },
                "L" => if *h.leaf() == Type::Bool { Ok(None) } else { Err("a Boolean".into()) },
                "E" => {
                    let f = first.unwrap_or(h);
                    let one = matches!(h.leaf(), Type::Dbl | Type::I32 | Type::Bool | Type::Str);
                    if complex(h) || complex(f) { return if takes_complex(&n.kind) && figure(h) && figure(f) { Ok(None) } else { Err("a real number or a text here; a complex number has no order".into()) } }
                    if one && (h.is_num() && f.is_num() || h.leaf() == f.leaf()) { Ok(None) } else { Err(f.plain()) }
                }
                "T" => match &elem {
                    Some(w) if !fits(h, w) => Err(w.plain()),
                    w => Ok(w.clone()),
                },
                "[T]" => match (&elem, h.item()) {
                    (_, None) => Err("an array".into()),
                    (Some(w), Some(i)) if !fits(i, w) => Err(w.clone().arr().plain()),
                    (w, _) => Ok(w.clone().map(Type::arr)),
                },
                "K" => match &key { Some(w) => fixed(w.clone())(h), None => Ok(None) },
                "[K]" => match (&key, h.item()) { (_, None) => Err("an array".into()), (Some(w), _) => fixed(w.clone().arr())(h), _ => Ok(None) },
                "map[K,T]" => match h { Type::Map(a, b) if key.as_ref().is_none_or(|k| **a == *k) && elem.as_ref().is_none_or(|e| **b == *e) => Ok(None), Type::Map(..) => Err("a map of the same kind".into()), _ => Err("a map".into()) },
                "set[K]" => match (h, &key) { (Type::Set(k), Some(w)) if **k == *w => Ok(None), (Type::Set(_), Some(w)) => Err(Type::Set(Box::new(w.clone())).plain() + " of the same kind"), _ => Err("a set".into()) },
                "any" => Ok(None),
                "queue[T]" => if matches!(h, Type::Queue(_, false)) { Ok(None) } else { Err("a queue".into()) },
                "notifier[T]" => if matches!(h, Type::Queue(_, true)) { Ok(None) } else { Err("a notifier".into()) },
                "[[T]]" => if depth(h) > 1 { Ok(None) } else { Err("a 2D array".into()) },
                "cluster" => match h {
                    Type::Cluster(_) if n.kind != "unbundle" => match &elements(h) {
                        None if n.kind == "cluster_to_array" => Err("a cluster whose elements are all of one type".into()),
                        _ => Ok(None),
                    },
                    Type::Cluster(c) if c.len() >= n.num("n", 2.0) as usize => Ok(None),
                    Type::Cluster(c) => Err(format!("a cluster of at least {} elements (this one has {})", n.num("n", 2.0), c.len())),
                    _ => Err("a cluster".into()),
                },
                "figures" => if h.is_num() && depth(h) < 3 { Ok(None) } else { Err("a number, or an array of numbers with one or two dimensions".into()) },
                "data" => if written(h) { Ok(None) } else { Err("numbers, Booleans, texts, and arrays or clusters of them".into()) },
                "[any]" => if h.item().is_some() { Ok(None) } else { Err("an array".into()) },
                w if w.starts_with('@') => match named(g, &t, k, n, w) {
                    Some(w) => fixed(w)(h),
                    None => Ok(None),
                },
                "rep" => fixed(rep(n))(h),
                "plot" => match h {
                    h if h.is_num() && depth(h) < 2 => Ok(None),
                    Type::Cluster(c) if c.iter().all(|t| t.is_num() && depth(t) == 0) => Ok(None),
                    _ => Err("a number, an array of numbers, or a cluster of numbers (one plot each)".into()),
                },
                "curve" => match h {
                    h if h.is_num() && (1..=2).contains(&depth(h)) => Ok(None),
                    // Waveforms, one curve each.
                    Type::Arr(c) if matches!(&**c, Type::Cluster(c) if c.len() == 3 && c.iter().all(Type::is_num) && depth(&c[0]) == 0 && depth(&c[1]) == 0 && depth(&c[2]) == 1) => Ok(None),
                    Type::Cluster(c) if c.len() == 3 && c.iter().all(Type::is_num) && depth(&c[0]) == 0 && depth(&c[1]) == 0 && (1..=2).contains(&depth(&c[2])) => Ok(None),
                    _ => Err("an array of numbers, or a cluster of x0, dx and that array".into()),
                },
                "grid" => if h.is_num() && depth(h) == 2 { Ok(None) } else { Err("a 2D array of numbers".into()) },
                "groups" => if h.is_num() && (1..=2).contains(&depth(h)) { Ok(None) } else { Err("an array of numbers, or a 2D array with a row for each group".into()) },
                "xy" => match h {
                    // A plot put together by the Plot blocks.
                    Type::Str => Ok(None),
                    Type::Cluster(c) if (2..=3).contains(&c.len()) && c.iter().all(|t| t.is_num() && depth(t) == 1) => Ok(None),
                    Type::Arr(c) if matches!(&**c, Type::Cluster(c) if (2..=3).contains(&c.len()) && c.iter().all(|t| t.is_num() && depth(t) == 1)) => Ok(None),
                    _ => Err("a cluster of two arrays, X and Y (a third is for error bars), or an array of such clusters (one curve each)".into()),
                },
                w => fixed(Type::parse(w).unwrap())(h),
            });
        }
    }
    Types { source: t, sink: want }
}

/// Whether it can be written down and read again: no connection to a device.
fn written(t: &Type) -> bool {
    match t { Type::Err | Type::Serial | Type::Board | Type::Task | Type::Img | Type::Queue(..) | Type::Map(..) | Type::Set(_) | Type::Var => false, Type::Arr(t) => written(t), Type::Cluster(c) => c.iter().all(written), _ => true }
}
/// The text of a Formula Node, read for what is wired to it.
pub fn script(g: &Graph, t: &HashMap<Source, Type>, k: usize) -> Result<Script, String> {
    let n = &g.nodes[k];
    let ins: Vec<(String, Type)> = names(n, "ins").into_iter().enumerate().map(|(q, name)| (name, g.type_at(t, k, &format!("in {q}")).filter(|t| t.is_num() && depth(t) < 3).cloned().unwrap_or(Type::Dbl))).collect();
    Script::read(n.text("code"), &ins, &names(n, "outs"))
}

/// What K stands for: what the map or the set was made for, or what comes first.
fn keyed(g: &Graph, t: &HashMap<Source, Type>, k: usize, ins: &[Port]) -> Option<Type> {
    let all = || ins.iter().filter_map(|p| Some((p.ty.as_str(), g.type_at(t, k, &p.name)?)));
    all().find_map(|(_, h)| match h { Type::Map(k, _) => Some((**k).clone()), Type::Set(k) => Some((**k).clone()), _ => None })
        .or_else(|| all().find_map(|(ty, h)| match ty { "K" => Some(h.clone()), "[K]" => h.item().cloned(), _ => None }))
}
/// What T and N stand for in a node, from what reaches its inputs.
fn generic(g: &Graph, t: &HashMap<Source, Type>, k: usize, ins: &[Port]) -> (Option<Type>, Option<Type>) {
    let n_kind = &g.nodes[k].kind;
    let (mut elem, mut n): (Option<Type>, Option<Type>) = (None, None);
    for p in ins {
        let Some(have) = g.type_at(t, k, &p.name) else { continue };
        match p.ty.as_str() {
            // A queue takes only what it was made for.
            "queue[T]" | "notifier[T]" => if let Type::Queue(t, _) = have { elem = Some((**t).clone()) },
            "map[K,T]" => if let Type::Map(_, t) = have { elem = Some((**t).clone()) },
            "T" | "[T]" => {
                let e = if p.ty == "T" { Some(have.clone()) } else { have.item().cloned() };
                elem = match (elem, e) {
                    // An array keeps its type when one of its elements is replaced.
                    (Some(a), Some(_)) if n_kind == "array_replace" || n_kind.starts_with("map_") || n_kind.starts_with("queue_") || n_kind.starts_with("notify_") => Some(a),
                    (Some(a), Some(b)) => Some(meet(&a, &b).unwrap_or(a)),
                    (a, b) => a.or(b),
                };
            }
            "N" if !numbers(have) => {}
            // A cluster of numbers with a number, or with one like it, stays that cluster.
            "N" if !figure(have) || n.as_ref().is_some_and(|n| !figure(n) && numbers(n)) => n = Some(match n { Some(n) if !figure(&n) && numbers(&n) => n, _ => have.clone() }),
            "N" | "L" | "E" => n = Some(n.map_or(have.clone(), |n| if figure(&n) && figure(have) { widest(&n, have) } else if depth(&n) >= depth(have) { n } else { have.clone() })),
            _ => {}
        }
    }
    (elem, n)
}

fn function(g: &Graph, t: &HashMap<Source, Type>, k: usize, n: &Node) -> Vec<(String, Type)> {
    let s = spec(&n.kind).unwrap();
    let ins = s.inputs(n);
    let (elem, num) = generic(g, t, k, &ins);
    let key = keyed(g, t, k, &ins);
    let script = if n.kind == "formula_node" { script(g, t, k).map(|s| s.types()).unwrap_or_default() } else { vec![] };
    let out = |p: Port| {
        let ty = match p.ty.as_str() {
            "script" => script.get(p.name[4..].parse::<usize>().unwrap()).cloned(),
            "rep" => Some(rep(n)),
            "local" if !n.text("cell").is_empty() => cell(g, t, n),
            "local" => target(g, n).and_then(|q| held(g, t, q)),
            "prop" => crate::looks::type_of(n),
            "given" => Type::parse(n.text("type")),
            "T" => elem.clone(),
            "[T]" => elem.clone().map(Type::arr),
            "[[T]]" => elem.clone().map(|t| t.arr().arr()),
            "row" => g.type_at(t, k, "table").and_then(Type::item).cloned(),
            "queue[T]" => elem.clone().map(|t| Type::Queue(Box::new(t), false)),
            "notifier[T]" => elem.clone().map(|t| Type::Queue(Box::new(t), true)),
            "K" => key.clone(),
            "[K]" => key.clone().map(Type::arr),
            "set[K]" => key.clone().map(|k| Type::Set(Box::new(k))),
            "map[K,T]" => key.clone().zip(elem.clone()).map(|(k, t)| Type::Map(Box::new(k), Box::new(t))),
            // Of the shape of the number, but real or complex.
            "R" => num.as_ref().map(|t| t.reshaped(Type::Dbl)),
            "C" => num.as_ref().map(|t| t.reshaped(Type::Cpx)),
            "N" if n.kind == "abs" && num.as_ref().is_some_and(|t| *t.leaf() == Type::Cpx) => num.as_ref().map(|t| t.reshaped(Type::Dbl)),
            "N" | "L" => num.clone(),
            "D" | "I" if num.as_ref().is_some_and(|t| !t.is_num() && numbers(t)) => num.clone(),
            "D" if num.as_ref().is_some_and(complex) => num.clone(),
            "D" => num.as_ref().map(|t| t.reshaped(Type::Dbl)),
            "I" => num.as_ref().map(|t| t.reshaped(Type::I32)),
            "B" => num.as_ref().map(|t| t.reshaped(Type::Bool)),
            "bundle" => ins.iter().map(|p| g.type_at(t, k, &p.name).cloned()).collect::<Option<Vec<_>>>().map(|v| Type::Cluster(Parts::new(v, called(g, k, &ins)))),
            "[bundle]" => ins.iter().map(|p| g.type_at(t, k, &p.name)?.item().cloned()).collect::<Option<Vec<_>>>().map(|v| Type::Cluster(Parts::new(v, called(g, k, &ins))).arr()),
            "[{T}]" => elem.clone().map(|t| Type::Cluster(Parts::new(vec![t], vec![])).arr()),
            "{T}" => elem.clone().map(|t| Type::Cluster(Parts::new(vec![t; n.num("n", 2.0).clamp(1.0, 256.0) as usize], vec![]))),
            "elements" => g.type_at(t, k, "cluster").and_then(elements).map(Type::arr),
            "same" => g.type_at(t, k, "cluster").cloned(),
            s if s.starts_with('@') => named(g, t, k, n, s),
            s if s.starts_with('#') => match g.type_at(t, k, "cluster") {
                Some(Type::Cluster(c)) => c.get(s[1..].parse::<usize>().unwrap()).cloned(),
                _ => None,
            },
            s => Type::parse(s),
        };
        ty.map(|t| (p.name, t))
    };
    s.outputs(n).into_iter().filter_map(out).collect()
}

/// The element that the k-th of the block's names stands for: "@k".
fn named(g: &Graph, t: &HashMap<Source, Type>, k: usize, n: &Node, place: &str) -> Option<Type> {
    let Type::Cluster(c) = g.type_at(t, k, "cluster")? else { return None };
    c.get(c.find(chosen(n).get(place[1..].parse::<usize>().ok()?)?)?).cloned()
}
/// The one type all elements of a cluster have.
fn elements(t: &Type) -> Option<Type> {
    let Type::Cluster(c) = t else { return None };
    c.iter().cloned().map(Some).reduce(|a, b| meet(&a?, &b?)).flatten()
}
/// The elements of a bundle are called after what is wired to it.
fn called(g: &Graph, k: usize, ins: &[Port]) -> Vec<String> {
    let mut names: Vec<String> = vec![];
    for p in ins {
        let name = g.feed.get(&(k, p.name.clone(), 0)).map_or(String::new(), |f| {
            // Back through the tunnels it came by.
            let mut f = f;
            while let Some(id) = f.source.1.strip_suffix(":b") {
                let Some(q) = g.feed.get(&(f.source.0, format!("{id}:a"), 0)) else { break };
                f = q;
            }
            let (from, port) = &f.source;
            let n = &g.nodes[*from];
            if n.is_structure() || port.starts_with("element ") { String::new() } else if port == "value" { n.label.clone() } else { port.clone() }
        });
        // Each only once, or it could not be told from the other.
        names.push(if names.contains(&name) { String::new() } else { name });
    }
    names
}

fn structure(g: &Graph, t: &HashMap<Source, Type>, k: usize, n: &Node) -> Vec<(String, Type)> {
    let at = |port: String, frame: usize| g.feed.get(&(k, port, frame)).and_then(|f| t.get(&f.source)).cloned();
    let mut out = vec![];
    if n.is_loop() {
        out.push(("i".into(), Type::I32));
    }
    if n.kind == "for" {
        out.push(("n".into(), Type::I32));
    }
    if n.kind == "event" {
        out.push(("time".into(), Type::Dbl));
        for (f, label) in n.frames().iter().enumerate() {
            out.extend(gives(label).into_iter().filter_map(|(name, ty)| Some((format!("{name}:{f}"), Type::parse(&ty)?))));
            // The value before and after, if all its controls are of one type.
            let all: Vec<_> = changes(label).map(|id| g.nodes.iter().find(|c| c.id == id).and_then(control)).collect();
            if let Some(Some(ty)) = all.first() && all.iter().all(|t| t.as_ref() == Some(ty)) {
                out.push((format!("new:{f}"), ty.clone()));
                out.push((format!("old:{f}"), ty.clone()));
            }
        }
    }
    for q in &n.tunnels {
        let b = format!("{}:b", q.id);
        match q.kind {
            TunnelKind::In => {
                let a = at(format!("{}:a", q.id), 0);
                if let Some(ty) = if q.index { a.and_then(|a| a.item().cloned()) } else { a } {
                    out.push((b, ty));
                }
            }
            TunnelKind::Out => {
                let all: Vec<Type> = (0..n.frames().len()).filter_map(|f| at(format!("{}:a", q.id), f)).collect();
                if let Some(ty) = all.into_iter().reduce(|a, b| meet(&a, &b).unwrap_or(a)) {
                    out.push((b, if q.index { ty.arr() } else { ty }));
                }
            }
            TunnelKind::Shift => {
                if let Some(ty) = at(format!("{}:init", q.id), 0).or_else(|| (0..n.frames().len()).find_map(|f| at(format!("{}:put", q.id), f))) {
                    out.extend(q.turns_back().map(|b| (format!("{}:get{b}", q.id), ty.clone())));
                    out.push((format!("{}:out", q.id), ty));
                }
            }
        }
    }
    out
}
