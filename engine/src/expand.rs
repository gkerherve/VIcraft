//! Sub-VIs. Before a program is checked, each one becomes a sequence of one
//! frame with the sub-VI's own program in it: controls that are wired turn
//! into input tunnels, indicators into output tunnels. What is inside gets
//! the id "<sub-VI node>/<its own id>".
use crate::compile::Problem;
use crate::model::*;
use serde_json::{Value, json};
use std::collections::HashMap;

pub fn is_input(kind: &str) -> bool {
    kind.ends_with("_control") || kind == "wire_in"
}
pub fn is_output(kind: &str) -> bool {
    kind.ends_with("_indicator") || matches!(kind, "chart" | "graph" | "xy_graph" | "intensity_graph" | "stat_graph" | "img_view" | "wire_out")
}
/// The node in the program as the user sees it.
pub fn seen_as(id: &str) -> &str {
    id.split('/').next().unwrap()
}

pub fn expand(p: &Program, bad: &mut Vec<Problem>) -> Program {
    let (nodes, wires) = level(&p.nodes, &p.wires, &p.subs, &mut vec![], bad);
    Program { nodes, wires, subs: HashMap::new() }
}

fn plain(id: String, kind: &str, parent: Option<String>, props: &[(&str, Value)]) -> Node {
    Node { id, label: String::new(), kind: kind.into(), parent, frame: 0, props: props.iter().map(|(k, v)| (k.to_string(), v.clone())).collect(), inputs: HashMap::new(), tunnels: vec![], stop: false }
}
/// The place in memory of a sub-VI's control or indicator, and what it holds if that is fixed.
fn cell(c: &Node, id: &str) -> HashMap<String, Value> {
    let ty = match c.kind.as_str() {
        "num_control" | "num_indicator" => if c.text("rep") == "i32" { "i32" } else if c.text("rep") == "cdb" { "cdb" } else { "dbl" },
        "bool_control" | "bool_indicator" => "bool",
        "str_control" | "str_indicator" => "str",
        k if k.ends_with("_control") => c.text("type"),
        _ => "",
    };
    HashMap::from([("cell".into(), json!(id)), ("type".into(), json!(ty))])
}
fn tunnel(id: &str, kind: TunnelKind, default: bool) -> Tunnel {
    Tunnel { id: id.into(), kind, index: false, default, join: false, when: false, more: 0 }
}

fn level(nodes: &[Node], wires: &[Wire], subs: &HashMap<String, Part>, chain: &mut Vec<String>, bad: &mut Vec<Problem>) -> (Vec<Node>, Vec<Wire>) {
    let mut out: Vec<Node> = nodes.iter().filter(|n| n.kind != "subvi").cloned().collect();
    let mut links = wires.to_vec();
    for n in nodes.iter().filter(|n| n.kind == "subvi") {
        let mut wrong = |message: String| bad.push(Problem { node: Some(n.id.clone()), wire: None, message });
        let key = n.text("sub");
        let Some(part) = subs.get(key) else {
            wrong("The program inside this sub-VI is missing.".into());
            continue;
        };
        if chain.iter().any(|c| c == key) {
            wrong(format!("“{}” contains itself.", part.name));
            continue;
        }
        // It stands for something of a LabVIEW VI, and nobody has filled it in.
        let missing = unfilled(n, part);
        if missing {
            wrong(format!("VIcraft has no “{}”. Put something else in its place, or open it and draw what it does.", part.name));
        }
        chain.push(key.into());
        let mut within = vec![];
        let (mut own, mut ways) = level(&part.nodes, &part.wires, subs, chain, &mut within);
        chain.pop();
        for b in within {
            wrong(format!("In “{}”: {}", part.name, b.message));
        }

        // A shift register with nothing wired to its start keeps what it held when the
        // sub-VI was last called, from wherever: so a sub-VI remembers, as a driver does.
        let mut held = vec![];
        for l in own.iter().filter(|q| matches!(q.kind.as_str(), "while" | "for") && !q.id.contains('/')) {
            for t in l.tunnels.iter().filter(|t| t.kind == TunnelKind::Shift) {
                let to = |w: &Wire, port: &str| w.to.node == l.id && w.to.port == format!("{}:{port}", t.id);
                if ways.iter().any(|w| to(w, "init")) || !ways.iter().any(|w| to(w, "put")) { continue }
                held.push((l.id.clone(), l.parent.clone(), l.frame, t.id.clone()));
            }
        }
        for (k, (l, parent, frame, t)) in held.into_iter().enumerate() {
            let place = [("cell", json!(format!("@{key}/{l}/{t}"))), ("type", json!(""))];
            let (read, write) = (format!("{l}~{t}r"), format!("{l}~{t}w"));
            for (id, kind) in [(&read, "local_read"), (&write, "local_write")] {
                own.push(Node { frame, ..plain(id.clone(), kind, parent.clone(), &place) });
            }
            let end = |node: &str, port: String| End { node: node.into(), port };
            ways.push(Wire { id: format!("{l}~{t}a{k}"), parent: parent.clone(), frame, from: end(&read, "value".into()), to: end(&l, format!("{t}:init")) });
            ways.push(Wire { id: format!("{l}~{t}b{k}"), parent, frame, from: end(&l, format!("{t}:out")), to: end(&write, "value".into()) });
        }
        // A feedback node too holds one value for the sub-VI, not one for each place that calls it.
        for q in own.iter_mut().filter(|q| q.kind == "feedback" && !q.props.contains_key("held")) {
            q.props.insert("held".into(), json!(format!("@{key}/{}", q.id)));
        }
        let inside = |id: &str| format!("{}/{id}", n.id);
        for q in &mut own {
            q.id = inside(&q.id);
            // A place that begins with @ is the same one for every call.
            if let Some(Value::String(c)) = q.props.get_mut("cell") && !c.starts_with('@') { *c = inside(c) }
            if q.kind == "event" {
                let frames = q.frames().iter().map(|l| l.split(',').map(|w| match w.trim().split_once(':') {
                    Some((what, id)) if what != "user" && id != "*" => format!("{what}:{}", inside(id)),
                    _ => w.trim().to_string(),
                }).collect::<Vec<_>>().join(",")).collect::<Vec<_>>();
                q.props.insert("frames".into(), json!(frames));
            }
            q.parent = Some(q.parent.as_ref().map_or(n.id.clone(), |p| inside(p)));
        }
        for w in &mut ways {
            w.id = inside(&w.id);
            w.parent = Some(w.parent.as_ref().map_or(n.id.clone(), |p| inside(p)));
            w.from.node = inside(&w.from.node);
            w.to.node = inside(&w.to.node);
        }
        // Controls and indicators with local variables become places in memory, which are
        // filled in a frame before the program and read in one after it.
        let kept: Vec<&Node> = part.nodes.iter().filter(|c| (is_input(&c.kind) || is_output(&c.kind)) && part.nodes.iter().any(|q| q.kind.starts_with("local_") && q.text("of") == c.id)).collect();
        let main = !kept.is_empty() as usize;
        if main > 0 {
            for q in own.iter_mut().filter(|q| q.parent.as_ref() == Some(&n.id)) { q.frame = main }
            for w in ways.iter_mut().filter(|w| w.parent.as_ref() == Some(&n.id)) { w.frame = main }
            for q in &mut own {
                let Some(c) = kept.iter().find(|c| inside(&c.id) == q.id || q.kind.starts_with("local_") && !q.id[n.id.len() + 1..].contains('/') && q.text("of") == c.id) else { continue };
                if !q.kind.starts_with("local_") { q.kind = if is_input(&c.kind) { "local_read" } else { "local_write" }.into() }
                q.props = cell(c, &inside(&c.id));
            }
            own.retain(|q| !(q.kind == "local_write" && kept.iter().any(|c| inside(&c.id) == q.id)) || ways.iter().any(|w| w.to.node == q.id));
        }
        let mut shell = plain(n.id.clone(), "sequence", n.parent.clone(), &[("frames", if main > 0 { json!(["0", "1", "2"]) } else { json!(["0"]) })]);
        shell.frame = n.frame;
        shell.stop = n.stop;
        // The structures from a diagram out to the sub-VI's own.
        let up = |own: &[Node], from: &Option<String>| {
            let mut path = vec![];
            let mut at = from.clone();
            while let Some(id) = at.filter(|id| *id != n.id) {
                let Some(q) = own.iter().find(|q| q.id == id) else { break };
                path.push((id, q.frame));
                at = q.parent.clone();
            }
            path
        };
        let mut count = 0;
        let mut wire = |ways: &mut Vec<Wire>, parent: &str, frame: usize, from: (&str, String), to: (&str, String)| {
            count += 1;
            let end = |e: (&str, String)| End { node: e.0.into(), port: e.1 };
            ways.push(Wire { id: format!("{}/+{count}", n.id), parent: Some(parent.into()), frame, from: end(from), to: end(to) });
        };

        for c in part.nodes.iter().filter(|c| is_input(&c.kind)) {
            let id = inside(&c.id);
            if kept.iter().any(|q| q.id == c.id) {
                let first = Node { props: cell(c, &id), ..plain(format!("{id}/first"), "local_write", Some(n.id.clone()), &[]) };
                if wires.iter().any(|w| w.to.node == n.id && w.to.port == c.id) {
                    shell.tunnels.push(tunnel(&c.id, TunnelKind::In, false));
                    wire(&mut ways, &n.id, 0, (&n.id, format!("{}:b", c.id)), (&first.id, "value".into()));
                } else {
                    let mut value = Node { id: format!("{id}/start"), kind: c.kind.replace("_control", "_const"), parent: Some(n.id.clone()), frame: 0, ..c.clone() };
                    if let Some(v) = n.inputs.get(&c.id) { value.props.insert("value".into(), v.clone()); }
                    wire(&mut ways, &n.id, 0, (&value.id, "value".into()), (&first.id, "value".into()));
                    own.push(value);
                }
                own.push(first);
                continue;
            }
            if !wires.iter().any(|w| w.to.node == n.id && w.to.port == c.id) {
                let q = own.iter_mut().find(|q| q.id == id).unwrap();
                match c.kind.as_str() {
                    // No wire is no error, as on any other block.
                    // No wire is no error, as on any other block; into a loop or a case goes "no error".
                    "wire_in" if c.text("type") == "err" && !ways.iter().any(|w| w.from.node == id && w.to.port.ends_with(":a")) => {
                        own.retain(|q| q.id != id);
                        ways.retain(|w| w.from.node != id);
                    }
                    // What has a type starts as nothing of that type: nought, no text, an empty array.
                    "wire_in" if !c.text("type").is_empty() => {}
                    "wire_in" => wrong(format!("The input “{}” is not wired.", c.label)),
                    kind => {
                        q.kind = kind.replace("_control", "_const");
                        if let Some(v) = n.inputs.get(&c.id) {
                            q.props.insert("value".into(), v.clone());
                        }
                    }
                }
                continue;
            }
            shell.tunnels.push(tunnel(&c.id, TunnelKind::In, false));
            own.retain(|q| q.id != id);
            // A number takes on the control's representation.
            let mut from = (n.id.clone(), format!("{}:b", c.id));
            if c.kind == "num_control" {
                let whole = c.text("rep") == "i32";
                own.push(plain(id.clone(), if whole { "to_i32" } else { "to_dbl" }, Some(n.id.clone()), &[]));
                let ports = spec(&own.last().unwrap().kind).unwrap();
                let (a, b) = (ports.inputs(own.last().unwrap())[0].name.clone(), ports.outputs(own.last().unwrap())[0].name.clone());
                own.last_mut().unwrap().frame = main;
                wire(&mut ways, &n.id, main, (&from.0, from.1.clone()), (&id, a));
                from = (id.clone(), b);
            }
            for k in 0..ways.len() {
                if ways[k].from.node != id || ways[k].from.port != "value" {
                    continue;
                }
                // In through each structure around the place it is used.
                let mut cur = from.clone();
                let mut at = (n.id.clone(), main);
                let mut path = up(&own, &ways[k].parent);
                path.reverse();
                let last = ways[k].frame;
                for (i, (s, frame)) in path.iter().enumerate() {
                    let q = own.iter_mut().find(|q| q.id == *s).unwrap();
                    if !q.tunnels.iter().any(|t| t.id == id) {
                        q.tunnels.push(tunnel(&id, TunnelKind::In, false));
                        wire(&mut ways, &at.0, *frame, (&cur.0, cur.1.clone()), (s, format!("{id}:a")));
                    }
                    cur = (s.clone(), format!("{id}:b"));
                    at = (s.clone(), path.get(i + 1).map_or(last, |p| p.1));
                }
                ways[k].from = End { node: cur.0, port: cur.1 };
            }
        }

        for c in part.nodes.iter().filter(|c| is_output(&c.kind)) {
            let id = inside(&c.id);
            if kept.iter().any(|q| q.id == c.id) {
                if wires.iter().any(|w| w.from.node == n.id && w.from.port == c.id) {
                    let last = Node { props: cell(c, &id), frame: 2, ..plain(format!("{id}/last"), "local_read", Some(n.id.clone()), &[]) };
                    shell.tunnels.push(tunnel(&c.id, TunnelKind::Out, false));
                    wire(&mut ways, &n.id, 2, (&last.id, "value".into()), (&n.id, format!("{}:a", c.id)));
                    own.push(last);
                }
                continue;
            }
            let feed = ways.iter().position(|w| w.to.node == id).map(|k| ways.remove(k));
            let frame = own.iter().find(|q| q.id == id).map_or(0, |q| q.frame);
            own.retain(|q| q.id != id);
            if !wires.iter().any(|w| w.from.node == n.id && w.from.port == c.id) {
                continue;
            }
            let feed = feed.or_else(|| {
                // Its wires still have their types.
                missing.then(|| {
                    let made = format!("{id}/value");
                    own.push(plain(made.clone(), "wire_in", Some(n.id.clone()), &[("type", json!(c.text("type")))]));
                    own.last_mut().unwrap().frame = main;
                    let end = |node: &str| End { node: node.into(), port: "value".into() };
                    Wire { id: format!("{id}/wire"), parent: Some(n.id.clone()), frame: main, from: end(&made), to: end(&id) }
                })
            });
            let Some(feed) = feed else {
                wrong(format!("In “{}”: nothing is wired to the output “{}”.", part.name, c.label));
                continue;
            };
            shell.tunnels.push(tunnel(&c.id, TunnelKind::Out, false));
            let (mut cur, mut at) = ((feed.from.node, feed.from.port), (feed.parent.clone().unwrap(), frame));
            for (s, outside) in up(&own, &feed.parent) {
                let q = own.iter_mut().find(|q| q.id == s).unwrap();
                let case = q.kind == "case" || q.kind == "event";
                q.tunnels.push(tunnel(&id, TunnelKind::Out, case));
                let parent = q.parent.clone().unwrap();
                wire(&mut ways, &at.0, at.1, (&cur.0, cur.1.clone()), (&s, format!("{id}:a")));
                cur = (s, format!("{id}:b"));
                at = (parent, outside);
            }
            wire(&mut ways, &n.id, main, (&cur.0, cur.1.clone()), (&n.id, format!("{}:a", c.id)));
        }
        out.push(shell);
        out.append(&mut own);
        links.append(&mut ways);
        for w in &mut links {
            if w.id.contains('/') {
                continue;
            }
            if w.to.node == n.id {
                w.to.port += ":a";
            }
            if w.from.node == n.id {
                w.from.port += ":b";
            }
        }
    }
    (out, links)
}

/// Stands for something of a LabVIEW VI, with nothing drawn in it yet.
fn unfilled(n: &Node, part: &crate::model::Part) -> bool {
    n.flag("missing") && part.wires.is_empty()
}
pub fn missing(n: &Node, p: &Program) -> bool {
    n.kind == "subvi" && p.subs.get(n.text("sub")).is_some_and(|q| unfilled(n, q))
}
