//! The file format, as far as the engine needs it. Positions and sizes are
//! the editor's business and are ignored here.
//!
//! Wires never cross the border of a structure. They end at its tunnels:
//! data goes in at port `<tunnel>:a` and comes out at `<tunnel>:b`. A shift
//! register has `:init` and `:out` outside the loop, `:get` and `:put` inside.
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Deserialize, Clone, Debug)]
pub struct Program {
    pub nodes: Vec<Node>,
    pub wires: Vec<Wire>,
    /// The programs its sub-VIs hold, by the `sub` property of their nodes.
    #[serde(default)]
    pub subs: HashMap<String, Part>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Part {
    pub name: String,
    pub nodes: Vec<Node>,
    pub wires: Vec<Wire>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Node {
    pub id: String,
    #[serde(default)]
    pub label: String,
    pub kind: String,
    /// The structure it is in, and which frame of it (Case only).
    #[serde(default)]
    pub parent: Option<String>,
    #[serde(default)]
    pub frame: usize,
    #[serde(default)]
    pub props: HashMap<String, serde_json::Value>,
    /// Values of the inputs that no wire reaches.
    #[serde(default)]
    pub inputs: HashMap<String, serde_json::Value>,
    #[serde(default)]
    pub tunnels: Vec<Tunnel>,
    /// A breakpoint: the program pauses before it.
    #[serde(default)]
    pub stop: bool,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum TunnelKind {
    In,
    Out,
    Shift,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Tunnel {
    pub id: String,
    pub kind: TunnelKind,
    /// Loops: one array element per turn.
    #[serde(default)]
    pub index: bool,
    /// Case outputs: frames that leave it unwired give the type's default.
    #[serde(default)]
    pub default: bool,
    /// Loop outputs: the arrays of all turns, one after the other.
    #[serde(default)]
    pub join: bool,
    /// Loop outputs: takes the value only in turns where `<tunnel>:when` is true.
    #[serde(default)]
    pub when: bool,
    /// Shift registers: how many more left sides, for values of 2, 3… turns
    /// ago, at `:get2` and `:init2` and so on.
    #[serde(default)]
    pub more: u32,
}

impl Tunnel {
    /// The names of a shift register's left sides: "", "2", "3"…
    pub fn turns_back(&self) -> impl Iterator<Item = String> + use<> {
        std::iter::once(String::new()).chain((2..self.more.min(20) + 2).map(|k| k.to_string()))
    }
}

impl Node {
    pub fn num(&self, prop: &str, default: f64) -> f64 {
        self.props.get(prop).and_then(|v| v.as_f64()).unwrap_or(default)
    }
    pub fn flag(&self, prop: &str) -> bool {
        self.props.get(prop).and_then(|v| v.as_bool()).unwrap_or(false)
    }
    pub fn text(&self, prop: &str) -> &str {
        self.props.get(prop).and_then(|v| v.as_str()).unwrap_or("")
    }
    pub fn is_loop(&self) -> bool {
        self.kind == "while" || self.kind == "for"
    }
    pub fn is_structure(&self) -> bool {
        self.is_loop() || self.has_frames()
    }
    pub fn has_frames(&self) -> bool {
        matches!(self.kind.as_str(), "case" | "sequence" | "event")
    }
    pub fn frames(&self) -> Vec<String> {
        if !self.has_frames() {
            return vec![String::new()];
        }
        let list = self.props.get("frames").and_then(|v| v.as_array());
        list.into_iter().flatten().map(|v| v.as_str().unwrap_or("").to_string()).collect()
    }
}

/// The events there are besides a change and the timeout, and what each tells.
pub struct EventKind {
    pub title: String,
    pub on: Vec<String>,
    /// Names and types, as "i32".
    pub gives: Vec<(String, String)>,
}
pub fn events() -> &'static HashMap<String, EventKind> {
    static ALL: OnceLock<HashMap<String, EventKind>> = OnceLock::new();
    ALL.get_or_init(|| {
        let all: serde_json::Value = serde_json::from_str(include_str!("../events.json")).expect("events.json");
        let text = |v: &serde_json::Value| v.as_str().unwrap().to_string();
        let list = |v: &serde_json::Value| v.as_array().unwrap().iter().map(text).collect::<Vec<_>>();
        all["events"].as_array().unwrap().iter().map(|e| {
            let gives = list(&e["gives"]).into_iter().map(|g| { let t = text(&all["data"][&g][0]); (g, t) }).collect();
            (text(&e["id"]), EventKind { title: text(&e["title"]), on: list(&e["on"]), gives })
        }).collect()
    })
}
/// What a frame's events all tell: only what they have in common, as in
/// LabVIEW, and nothing beside a value change.
pub fn gives(label: &str) -> Vec<(String, String)> {
    let words: Vec<&str> = label.split(',').map(str::trim).filter(|w| !w.is_empty() && *w != "timeout").collect();
    let kinds: Option<Vec<_>> = words.iter().map(|w| events().get(w.split_once(':')?.0)).collect();
    match kinds.as_deref() {
        Some([first, rest @ ..]) => first.gives.iter().filter(|g| rest.iter().all(|k| k.gives.contains(g))).cloned().collect(),
        _ => vec![],
    }
}

/// What a frame of an event structure is for: "timeout", "change:<id>" for a
/// control that the user changes, or another of `events` as "mouse_down:<id>",
/// "key_down:*" for the panel, "user:<name>"; several with commas between.
pub fn changes(label: &str) -> impl Iterator<Item = &str> {
    label.split(',').filter_map(|w| w.trim().strip_prefix("change:"))
}

#[derive(Deserialize, Clone, Debug)]
pub struct Wire {
    pub id: String,
    /// The diagram it lies in, as for a node.
    #[serde(default)]
    pub parent: Option<String>,
    #[serde(default)]
    pub frame: usize,
    pub from: End,
    pub to: End,
}

#[derive(Deserialize, Clone, Debug)]
pub struct End {
    pub node: String,
    pub port: String,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Port {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
    /// Present, even if null, when the input may stay unwired.
    #[serde(default, deserialize_with = "present")]
    pub default: Option<serde_json::Value>,
}

fn present<'d, D: serde::Deserializer<'d>>(d: D) -> Result<Option<serde_json::Value>, D::Error> {
    serde_json::Value::deserialize(d).map(Some)
}

#[derive(Deserialize, Clone, Debug)]
pub struct Spec {
    pub kind: String,
    #[serde(rename = "in")]
    inputs: Vec<Port>,
    #[serde(rename = "out")]
    outputs: Vec<Port>,
    /// The name of an input that repeats `props.n` times.
    grow: Option<String>,
}

/// Blocks with a text of their own and the inputs and outputs the user gave
/// them: `props.ins` and `props.outs` are lists of names, `props.types` says
/// what the outputs are where the text does not.
pub fn is_coded(kind: &str) -> bool {
    matches!(kind, "formula_node" | "python_node" | "dll_node")
}
pub fn names(n: &Node, which: &str) -> Vec<String> {
    n.props.get(which).and_then(|v| v.as_array()).into_iter().flatten().take(64).map(|v| v.as_str().unwrap_or("").to_string()).collect()
}
/// What a port is called, where that is not its own name.
pub fn called(n: &Node, port: &str) -> String {
    let own = || {
        if !is_coded(&n.kind) { return None }
        let (side, k) = port.split_once(' ')?;
        names(n, if side == "in" { "ins" } else { "outs" }).get(k.parse::<usize>().ok()?).cloned()
    };
    own().unwrap_or_else(|| port.to_string())
}

fn by_name(n: &Node) -> Vec<Port> {
    (0..crate::clusters::chosen(n).len()).map(|k| Port { name: format!("element {k}"), ty: format!("@{k}"), default: None }).collect()
}

impl Spec {
    pub fn inputs(&self, n: &Node) -> Vec<Port> {
        match &self.grow {
            Some(name) => {
                let ty = match n.kind.as_str() { "str_concat" => "str", "bundle" | "str_format" => "any", "index_bundle" => "[any]", _ => "T" };
                self.inputs.iter().cloned().chain((0..n.num("n", 2.0).clamp(1.0, 64.0) as usize).map(|k| Port { name: format!("{name} {k}"), ty: ty.into(), default: None })).collect()
            }
            None if n.kind == "dll_node" => crate::dll::Call::ports(n.text("code")).0,
            None if is_coded(&n.kind) => (0..names(n, "ins").len()).map(|k| Port { name: format!("in {k}"), ty: if n.kind == "formula_node" { "figures" } else { "data" }.into(), default: None }).chain(self.inputs.iter().cloned()).collect(),
            None if n.kind == "bundle_name" => self.inputs.iter().cloned().chain(by_name(n)).collect(),
            None => self.inputs.clone(),
        }
    }
    pub fn outputs(&self, n: &Node) -> Vec<Port> {
        if n.kind == "dll_node" { return crate::dll::Call::ports(n.text("code")).1 }
        if is_coded(&n.kind) {
            let types = names(n, "types");
            return (0..names(n, "outs").len()).map(|k| Port { name: format!("out {k}"), ty: if n.kind == "formula_node" { "script".into() } else { types.get(k).cloned().unwrap_or("dbl".into()) }, default: None }).chain(self.outputs.iter().cloned()).collect();
        }
        if n.kind == "unbundle_name" {
            return by_name(n);
        }
        if n.kind == "unbundle" {
            return (0..n.num("n", 2.0).clamp(1.0, 64.0) as usize)
                .map(|k| Port { name: format!("element {k}"), ty: format!("#{k}"), default: None })
                .collect();
        }
        self.outputs.clone()
    }
}

pub fn spec(kind: &str) -> Option<&'static Spec> {
    static ALL: OnceLock<HashMap<String, Spec>> = OnceLock::new();
    ALL.get_or_init(|| {
        let list: Vec<Spec> = serde_json::from_str(include_str!("../catalogue.json")).expect("catalogue.json");
        list.into_iter().map(|s| (s.kind.clone(), s)).collect()
    })
    .get(kind)
}
