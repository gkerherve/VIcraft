//! From graph to steps. Each diagram (the top one, the inside of a loop,
//! each frame of a case) becomes a `Block` with numbered slots for the values
//! on its wires. Its steps are put in an order that respects the wires.
use crate::expand;
use crate::model::*;
use crate::ops::{self, Fun};
use crate::panel::{Draw, PanelSpec};
use crate::types::{self, Types};
use crate::value::*;
use serde::Serialize;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

/// An output: node and port. A structure's inner outputs count as its own.
pub type Source = (usize, String);
/// An input: node, port and, for a case's output tunnels, the frame.
pub type Sink = (usize, String, usize);

pub struct Feed {
    pub source: Source,
    pub wire: String,
}

pub struct Graph<'a> {
    pub nodes: &'a [Node],
    pub feed: HashMap<Sink, Feed>,
}

impl Graph<'_> {
    pub fn type_at<'t>(&self, t: &'t HashMap<Source, Type>, node: usize, port: &str) -> Option<&'t Type> {
        t.get(&self.feed.get(&(node, port.to_string(), 0))?.source)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Fun(Fun),
    ToDbl, ToI32, ToCpx, /// What an open serial port is called.
    PortName,
    Wait, Metronome, Tick, Time,
    /// Generate User Event.
    Send,
    /// A Formula Node: one of `Compiled::scripts`.
    Script(u32),
    ReadNum(u32), ReadInt(u32), ReadBool(u32), Latch(u32), ReadVal(u32),
    ShowNum(u32), ShowBool(u32), ShowVal(u32), Chart(u32),
    Dev(Dev),
    Loop(u32),
    Case(u32),
    /// The two halves of a Feedback Node: what it was given before, and what it is given now.
    Recall(u32), Keep(u32),
    /// Elapsed Time, which remembers when it started. Stop.
    Elapsed(u32), End,
    /// One of `extras::KEEPS`, and where it keeps what it remembers.
    Point(u32, u32),
    /// A place in memory, for local variables in a sub-VI.
    Look(u32), Put(u32),
    /// Changes a map or a set; true: nobody else reads what it was, so it is changed in place.
    Hold(crate::maps::Act, bool),
    /// A graph's cursor: the list of them, what the graph shows, which one (or the active one), which of its numbers.
    CursorGet(u32, u32, i8, u8), CursorSet(u32, u32, i8, u8),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dev {
    SerialOpen(u32), SerialWrite, SerialRead, SerialReadLine, SerialWaiting, SerialFlush, Close,
    BoardOpen(u32), AnalogRead, AnalogMany, DigitalRead, DigitalWrite, Pwm, Servo, Tone, StreamStart, StreamRead, StreamStop,
    Pulse, Distance, Count, I2cScan, I2cRead, I2cWrite, Command, Info, Spi, Thermometers, Health,
    FileWrite, FileRead, FileRow, FileTable, FileVamas,
    Daq(crate::daq::Daq),
    Visa(Visa),
    /// One of `files::ALL`, and one of `ASKS`.
    File(u16), Ask(u16),
    /// The next picture, for this node; and to let go of the camera.
    Camera(u32), CameraClose,
    /// One of `Compiled::pythons`; System Exec.
    Python(u32), Exec,
    /// One of `Compiled::calls`: a function of a shared library.
    Dll(u32),
    /// A queue or a notifier, and which node asks.
    Queue(crate::queue::Act, u32),
    /// The web; true: something is sent.
    Http(bool),
}

/// Instruments and the network.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Visa { Open, Query, Numbers, Block, Command, Status, Clear, Trigger, Find, TcpOpen, TcpListen, UdpOpen, UdpWrite, UdpRead, ModbusRead, ModbusWrite }
impl Visa {
    fn of(kind: &str) -> Option<Visa> {
        use Visa::*;
        Some(match kind {
            "visa_open" => Open, "visa_query" => Query, "visa_query_numbers" => Numbers, "visa_query_block" => Block, "visa_command" => Command,
            "visa_status" => Status, "visa_clear" => Clear, "visa_trigger" => Trigger, "visa_find" => Find,
            "tcp_open" => TcpOpen, "tcp_listen" => TcpListen, "udp_open" => UdpOpen, "udp_write" => UdpWrite, "udp_read" => UdpRead,
            "modbus_read" => ModbusRead, "modbus_write" => ModbusWrite,
            _ => return None,
        })
    }
    /// The first output is its own, not the connection it was given.
    pub fn opens(self) -> bool { matches!(self, Visa::Open | Visa::Find | Visa::TcpOpen | Visa::TcpListen | Visa::UdpOpen) }
}

/// The questions a program can put to whoever sits before it.
pub const ASKS: [&str; 6] = ["dlg_message", "dlg_choice", "dlg_three", "dlg_text", "dlg_values", "dlg_file"];

#[derive(Debug)]
pub struct Step {
    pub op: Op,
    pub ins: Box<[u32]>,
    pub out: Box<[u32]>,
    pub blank: Box<[Value]>,
    /// Index into `Compiled::ids`, to say where an error happened.
    pub node: u32,
    /// Devices: a wire takes the error on, so it does not stop the program.
    pub caught: bool,
    /// May take a while: worth its own thread beside another such step.
    pub heavy: bool,
}

#[derive(Debug, Default)]
pub struct Block {
    pub steps: Vec<Step>,
    pub slots: Vec<Value>,
    /// What each slot is: an index into `Compiled::labels`.
    pub label: Vec<u32>,
    /// How many steps each step waits for, and which ones wait for it.
    pub waits: Vec<u32>,
    pub next: Vec<Vec<u32>>,
    /// Two heavy steps do not depend on each other.
    pub parallel: bool,
}

#[derive(Debug)]
pub struct Tunnelled {
    pub from: u32,
    pub to: u32,
    pub index: bool,
    /// Outputs: arrays one after the other; and the slot that says whether
    /// this turn counts.
    pub join: bool,
    pub when: Option<u32>,
    /// The type's default value; for an indexing tunnel, of an element.
    pub blank: Value,
    pub ty: Type,
}

#[derive(Debug)]
pub struct Shift {
    pub init: Option<u32>,
    pub get: u32,
    pub put: u32,
    /// None: a value of more than one turn ago.
    pub out: Option<u32>,
    pub blank: Value,
}

#[derive(Debug)]
pub struct Loop {
    pub body: usize,
    pub counted: bool,
    pub n: Option<u32>,
    pub i: u32,
    pub n_inside: u32,
    pub stop: u32,
    /// The stop terminal is turned round: goes on while it gets True.
    pub go_on: bool,
    pub enter: Vec<Tunnelled>,
    pub leave: Vec<Tunnelled>,
    pub shifts: Vec<Shift>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Match {
    Bool(bool),
    Int(i32, i32),
    Text(String),
    Error(bool),
}

#[derive(Debug)]
pub struct Frame {
    pub body: usize,
    pub when: Vec<Match>,
    pub enter: Vec<(u32, u32)>,
    pub leave: Vec<(u32, u32)>,
}

/// An event structure waits before it picks a frame.
#[derive(Debug)]
pub struct Waits {
    /// Its place in `Compiled::events`.
    pub queue: u32,
    pub timeout: u32,
    pub on_timeout: Option<usize>,
    /// The slots in each frame for what the event tells: "time", "new", "x"…
    pub gives: Vec<Vec<(String, u32)>>,
}

/// A control whose changes an event structure waits for.
#[derive(Debug)]
pub struct Watched {
    /// "change", or one of `model::events`.
    pub event: String,
    /// The control's id, "*" for the panel, or a user event's name.
    pub control: String,
    pub ty: Type,
    pub frame: usize,
}

#[derive(Debug)]
pub struct Case {
    pub pick: u32,
    pub frames: Vec<Frame>,
    pub default: usize,
    /// A sequence: every frame runs, one after the other.
    pub all: bool,
    /// Its registers, which carry values from frame to frame in the slots
    /// they come out at: that slot, and what it starts with.
    pub carry: Vec<(u32, Option<u32>, Value)>,
    pub waits: Option<Waits>,
}

#[derive(Debug, Default)]
pub struct Compiled {
    /// Block 0 is the top diagram.
    pub blocks: Vec<Block>,
    pub loops: Vec<Loop>,
    pub cases: Vec<Case>,
    /// Of each block that remembers something, how many values: a Feedback Node as many as its delay.
    pub delays: Vec<usize>,
    /// What each event structure waits for.
    pub events: Vec<Vec<Watched>>,
    pub ids: Vec<String>,
    /// The structure or sub-VI that each node is in.
    pub within: Vec<Option<u32>>,
    pub labels: Vec<String>,
    /// The labels of outputs with a wire on the diagram shown: not those in sub-VIs.
    pub wired: HashSet<String>,
    pub ports: Vec<crate::serial::Settings>,
    pub panel: PanelSpec,
    pub scripts: Vec<crate::script::Script>,
    pub pythons: Vec<crate::outside::Text>,
    pub calls: Vec<crate::dll::Call>,
    /// Nodes with a breakpoint.
    pub stops: Vec<u32>,
    /// Nodes that are in a sub-VI, and its name.
    pub inside: HashMap<String, String>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Problem {
    pub node: Option<String>,
    pub wire: Option<String>,
    pub message: String,
}

/// What the editor shows of a program: its problems, the type on each output
/// ("node:port") and the inputs that convert what they get.
#[derive(Serialize, Default, Debug)]
pub struct Report {
    pub problems: Vec<Problem>,
    pub types: HashMap<String, String>,
    pub coerced: Vec<String>,
}

const TOP: usize = usize::MAX;
type Diagram = (usize, usize);

pub fn compile(p: &Program) -> Result<Compiled, Vec<Problem>> {
    let (c, r) = check(p);
    c.ok_or(r.problems)
}

pub fn check(p: &Program) -> (Option<Compiled>, Report) {
    // What only decorates the front panel does nothing.
    // Nor does the end of a wire that goes nowhere: its wire is then told to have a loose end.
    let decor = |n: &Node| n.kind == "decor" || n.kind == "wire_end";
    if p.nodes.iter().chain(p.subs.values().flat_map(|q| &q.nodes)).any(decor) {
        let mut p = p.clone();
        p.nodes.retain(|n| !decor(n));
        p.subs.values_mut().for_each(|q| q.nodes.retain(|n| !decor(n)));
        return check(&p);
    }
    let mut bad = vec![];
    let mut report = Report::default();
    let whole = p.nodes.iter().any(|n| n.kind == "subvi").then(|| expand::expand(p, &mut bad));
    let mut done = build(whole.as_ref().unwrap_or(p), &mut bad, &mut report);
    if let Some(whole) = whole {
        outside_view(p, &whole, &mut bad, &mut report, done.as_mut());
        // Of what is missing altogether, that is all there is to say.
        let gone: HashSet<String> = p.nodes.iter().filter(|n| expand::missing(n, p)).map(|n| n.id.clone()).collect();
        let mut said = HashSet::new();
        bad.retain(|b| b.node.as_ref().is_none_or(|n| !gone.contains(n) || said.insert(n.clone())));
    }
    if let Some(done) = &mut done {
        done.wired = p.wires.iter().map(|w| format!("{}:{}", w.from.node, w.from.port)).collect();
    }
    let done = if bad.is_empty() { done } else { None };
    report.problems = bad;
    (done, report)
}

/// Says everything about what is in a sub-VI of the sub-VI itself.
fn outside_view(p: &Program, whole: &Program, bad: &mut [Problem], report: &mut Report, done: Option<&mut Compiled>) {
    let subs: HashMap<&str, &str> = p.nodes.iter().filter(|n| n.kind == "subvi").map(|n| (n.id.as_str(), p.subs.get(n.text("sub")).map_or("", |s| s.name.as_str()))).collect();
    // "node:port" of a sub-VI: its tunnels are its ports.
    let port = |k: &str| {
        let (node, port) = k.split_once(':')?;
        if node.contains('/') {
            return None;
        }
        Some(if subs.contains_key(node) { format!("{node}:{}", port.rsplit_once(':').map_or(port, |p| p.0)) } else { k.to_string() })
    };
    for b in bad.iter_mut() {
        let Some(id) = b.node.as_ref().or(b.wire.as_ref()).filter(|id| id.contains('/')).cloned() else { continue };
        let node = expand::seen_as(&id).to_string();
        // Named after the control or the like, where that says more.
        b.message = format!("In “{}”: {}", subs.get(node.as_str()).unwrap_or(&""), b.message);
        *b = Problem { node: Some(node), wire: None, message: std::mem::take(&mut b.message) };
    }
    report.types = std::mem::take(&mut report.types).into_iter().filter_map(|(k, t)| Some((port(&k)?, t))).collect();
    report.coerced = report.coerced.iter().filter_map(|k| port(k)).collect();
    if let Some(done) = done {
        for l in &mut done.labels {
            *l = port(l).unwrap_or_default();
        }
        done.inside = whole.nodes.iter().filter(|n| n.id.contains('/')).filter_map(|n| {
            Some((n.id.clone(), subs.get(expand::seen_as(&n.id))?.to_string()))
        }).collect();
    }
}

fn at(n: &Node, message: impl Into<String>) -> Problem {
    Problem { node: Some(n.id.clone()), wire: None, message: message.into() }
}

fn build(p: &Program, bad: &mut Vec<Problem>, report: &mut Report) -> Option<Compiled> {
    // Trouble inside a sub-VI does not hide the types of the wires.
    let before = bad.len();
    let nodes = &p.nodes;
    let mut index: HashMap<&str, usize> = HashMap::new();
    for (k, n) in nodes.iter().enumerate() {
        if index.insert(&n.id, k).is_some() {
            bad.push(at(n, "Two nodes have the same id."));
        }
        if spec(&n.kind).is_none() {
            bad.push(at(n, format!("This version of VIcraft has no node called “{}”.", n.kind)));
        }
        let mut seen = HashSet::new();
        if n.tunnels.iter().any(|t| !seen.insert(&t.id)) {
            bad.push(at(n, "Two tunnels have the same id."));
        }
        if matches!(n.kind.as_str(), "case" | "event") && n.tunnels.iter().any(|t| t.kind == TunnelKind::Shift) || !n.is_loop() && n.tunnels.iter().any(|t| t.index || t.join || t.when || t.more > 0) {
            bad.push(at(n, "Only loops have shift registers and indexing tunnels."));
        }
    }
    // The diagram each node and wire is in.
    let diagram = |parent: &Option<String>, frame: usize| -> Option<Diagram> {
        let Some(q) = parent else { return Some((TOP, 0)) };
        let &q = index.get(q.as_str())?;
        (nodes[q].is_structure() && frame < nodes[q].frames().len()).then_some((q, if nodes[q].has_frames() { frame } else { 0 }))
    };
    let mut home = vec![(TOP, 0); nodes.len()];
    for (k, n) in nodes.iter().enumerate() {
        match diagram(&n.parent, n.frame) {
            Some(d) => home[k] = d,
            None => bad.push(at(n, "The structure it is in is missing.")),
        }
    }
    for (k, n) in nodes.iter().enumerate() {
        let (mut q, mut steps) = (k, 0);
        while q != TOP && steps <= nodes.len() {
            q = home[q].0;
            steps += 1;
        }
        if q != TOP {
            bad.push(at(n, "This structure is inside itself."));
        }
    }
    if bad.len() > before {
        return None;
    }

    let mut g = Graph { nodes, feed: HashMap::new() };
    for w in &p.wires {
        let mut on = |m: &str| bad.push(Problem { node: None, wire: Some(w.id.clone()), message: m.into() });
        let (Some(d), Some(&a), Some(&b)) = (diagram(&w.parent, w.frame), index.get(w.from.node.as_str()), index.get(w.to.node.as_str())) else {
            on("This wire has a loose end.");
            continue;
        };
        let from = if home[a] == d && outer(&nodes[a]).1.contains(&w.from.port) || d.0 == a && inner(&nodes[a], d.1).1.contains(&w.from.port) {
            (a, w.from.port.clone())
        } else {
            on("This wire has a loose end.");
            continue;
        };
        let to = if home[b] == d && outer(&nodes[b]).0.contains(&w.to.port) {
            (b, w.to.port.clone(), 0)
        } else if d.0 == b && inner(&nodes[b], d.1).0.contains(&w.to.port) {
            (b, w.to.port.clone(), d.1)
        } else {
            on("This wire has a loose end.");
            continue;
        };
        if g.feed.contains_key(&to) {
            on("Two wires go to the same input.");
            continue;
        }
        g.feed.insert(to, Feed { source: from, wire: w.id.clone() });
    }

    let types = types::infer(&g, bad);
    for ((k, port), t) in &types.source {
        report.types.insert(format!("{}:{port}", nodes[*k].id), t.to_string());
    }

    let mut c = Builder {
        g: &g, home: &home, types: &types, bad, report,
        done: Compiled { ids: nodes.iter().map(|n| n.id.clone()).collect(), within: { let at: HashMap<&str, u32> = nodes.iter().enumerate().map(|(k, n)| (n.id.as_str(), k as u32)).collect(); nodes.iter().map(|n| at.get(n.parent.as_deref()?).copied()).collect() }, stops: (0..nodes.len() as u32).filter(|&k| nodes[k as usize].stop).collect(), ..Default::default() },
        number: HashMap::new(),
        cells: HashMap::new(),
        outside: HashMap::new(),
    };
    c.block((TOP, 0));
    Some(c.done)
}

/// The ports of a node seen from the diagram it is in: inputs, outputs.
fn outer(n: &Node) -> (Vec<String>, Vec<String>) {
    if !n.is_structure() {
        let s = spec(&n.kind).unwrap();
        return (s.inputs(n).into_iter().map(|p| p.name).collect(), s.outputs(n).into_iter().map(|p| p.name).collect());
    }
    let (mut a, mut b) = (vec![], vec![]);
    match n.kind.as_str() {
        "for" => a.push("N".into()),
        "case" => a.push("?".into()),
        "event" => a.push("timeout".into()),
        _ => {}
    }
    for t in &n.tunnels {
        match t.kind {
            TunnelKind::In => a.push(format!("{}:a", t.id)),
            TunnelKind::Out => b.push(format!("{}:b", t.id)),
            TunnelKind::Shift => {
                a.extend(t.turns_back().map(|k| format!("{}:init{k}", t.id)));
                b.push(format!("{}:out", t.id));
            }
        }
    }
    (a, b)
}

/// The ports of a structure seen from inside one of its frames: inputs, outputs.
fn inner(n: &Node, frame: usize) -> (Vec<String>, Vec<String>) {
    let (mut a, mut b) = (vec![], vec![]);
    if n.is_loop() {
        b.push("i".into());
    }
    match n.kind.as_str() {
        "while" => a.push("stop".into()),
        "for" => b.push("n".into()),
        "event" => {
            b.push("time".into());
            if changes(&n.frames()[frame]).next().is_some() {
                b.extend([format!("new:{frame}"), format!("old:{frame}")]);
            }
            b.extend(gives(&n.frames()[frame]).into_iter().map(|g| format!("{}:{frame}", g.0)));
        }
        _ => {}
    }
    for t in &n.tunnels {
        match t.kind {
            TunnelKind::In => b.push(format!("{}:b", t.id)),
            TunnelKind::Out => {
                a.push(format!("{}:a", t.id));
                if t.when {
                    a.push(format!("{}:when", t.id));
                }
            }
            TunnelKind::Shift => {
                b.extend(t.turns_back().map(|k| format!("{}:get{k}", t.id)));
                a.push(format!("{}:put", t.id));
            }
        }
    }
    (a, b)
}

struct Draft {
    slots: Vec<Value>,
    label: Vec<u32>,
    made_by: Vec<Option<usize>>,
    of: HashMap<Source, u32>,
    steps: Vec<Step>,
}

impl Draft {
    fn slot(&mut self, v: Value, label: u32, made_by: Option<usize>) -> u32 {
        self.slots.push(v);
        self.label.push(label);
        self.made_by.push(made_by);
        self.slots.len() as u32 - 1
    }
}

struct Builder<'a> {
    g: &'a Graph<'a>,
    home: &'a [Diagram],
    types: &'a Types,
    bad: &'a mut Vec<Problem>,
    report: &'a mut Report,
    done: Compiled,
    /// The loop or case of each structure node.
    number: HashMap<usize, usize>,
    cells: HashMap<String, u32>,
    /// Sequences: the slots of their outer ports.
    outside: HashMap<Source, u32>,
}

impl Builder<'_> {
    fn label(&mut self, node: usize, port: &str) -> u32 {
        self.done.labels.push(format!("{}:{port}", self.g.nodes[node].id));
        self.done.labels.len() as u32 - 1
    }
    fn blank(&self, node: usize, port: &str) -> Value {
        self.types.source.get(&(node, port.to_string())).map_or(Value::Empty, |t| t.blank())
    }

    /// The slot an input reads, through a conversion if it needs one.
    fn wired(&mut self, b: &mut Draft, node: usize, port: &str, frame: usize) -> Option<u32> {
        let key = (node, port.to_string(), frame);
        let f = self.g.feed.get(&key)?;
        let slot = *b.of.get(&f.source)?;
        let (Some(have), Some(want)) = (self.types.source.get(&f.source), self.types.sink.get(&key)) else { return Some(slot) };
        let name = (have, want) == (&Type::Serial, &Type::Str);
        if have == want || !have.is_num() && !name {
            return Some(slot);
        }
        self.report.coerced.push(format!("{}:{port}", self.g.nodes[node].id));
        let op = if name { Op::PortName } else if *want.leaf() == Type::I32 { Op::ToI32 } else if *want.leaf() == Type::Cpx { Op::ToCpx } else { Op::ToDbl };
        let out = b.slot(want.blank(), u32::MAX, Some(b.steps.len()));
        b.steps.push(Step { op, ins: [slot].into(), out: [out].into(), blank: [].into(), node: node as u32, caught: false, heavy: false });
        Some(out)
    }

    fn block(&mut self, d: Diagram) -> usize {
        let me = self.done.blocks.len();
        self.done.blocks.push(Block::default());
        let nodes = self.g.nodes;
        let members: Vec<usize> = (0..nodes.len()).filter(|&k| self.home[k] == d).collect();
        let mut b = Draft { slots: vec![], label: vec![], made_by: vec![], of: HashMap::new(), steps: vec![] };

        // A slot for each output, and a place for the step that fills it.
        if d.0 != TOP {
            for port in inner(&nodes[d.0], d.1).1 {
                let label = self.label(d.0, &port);
                let s = b.slot(self.blank(d.0, &port), label, None);
                b.of.insert((d.0, port), s);
            }
        }
        let mut place = HashMap::new();
        for &k in &members {
            let n = &nodes[k];
            let constant = n.kind.ends_with("_const") || n.kind == "wire_in";
            if !constant {
                place.insert(k, b.steps.len());
                b.steps.push(Step { op: Op::Tick, ins: [].into(), out: [].into(), blank: [].into(), node: k as u32, caught: false, heavy: false });
            }
            for port in outer(n).1 {
                let v = match (constant, self.types.source.get(&(k, port.clone()))) {
                    (true, Some(t)) => Value::from_json(t, n.props.get("value").unwrap_or(&serde_json::Value::Null)),
                    _ => self.blank(k, &port),
                };
                let label = self.label(k, &port);
                let s = b.slot(v, label, place.get(&k).copied());
                b.of.insert((k, port), s);
            }
        }
        for &k in &members {
            if let Some(&at) = place.get(&k) {
                if nodes[k].kind == "feedback" {
                    self.feedback(&mut b, k, at);
                    continue;
                }
                let step = if nodes[k].is_structure() { self.structure(&mut b, k) } else { self.function(&mut b, k) };
                b.steps[at] = step;
            }
        }
        // The owner reads its inner inputs from the finished block.
        if d.0 != TOP {
            self.owner(&mut b, d);
        }
        self.order(me, b);
        me
    }

    /// A Feedback Node first gives what it holds, then takes the new value: two
    /// steps, so that a wire may lead from the one to the other.
    fn feedback(&mut self, b: &mut Draft, k: usize, at_step: usize) {
        let n = &self.g.nodes[k];
        let next = self.done.delays.len() as u32;
        let q = if n.text("held").is_empty() { next } else { *self.cells.entry(n.text("held").into()).or_insert(next) };
        if q == next { self.done.delays.push(n.num("delay", 1.0).clamp(1.0, 1e6) as usize) }
        let value = (k, "value".to_string());
        let start = self.wired(b, k, "initial value", 0).unwrap_or_else(|| {
            let v = match (n.inputs.get("initial value"), self.types.source.get(&value)) { (Some(v), Some(t)) => Value::from_json(t, v), _ => self.blank(k, "value") };
            b.slot(v, u32::MAX, None)
        });
        let out = b.of[&value];
        // One value for every place that calls the sub-VI, also when two loops call it at once.
        if !n.text("held").is_empty() && self.wired(b, k, "initial value", 0).is_none() {
            let first = match (n.inputs.get("initial value"), self.types.source.get(&value)) { (Some(v), Some(t)) => Value::from_json(t, v), _ => self.blank(k, "value") };
            b.steps[at_step] = Step { op: Op::Look(q), ins: [].into(), out: [out].into(), blank: [first].into(), node: k as u32, caught: false, heavy: false };
            match self.wired(b, k, "new value", 0) {
                Some(new) => b.steps.push(Step { op: Op::Put(q), ins: [new].into(), out: [].into(), blank: [].into(), node: k as u32, caught: false, heavy: false }),
                None if self.g.feed.contains_key(&(k, "new value".into(), 0)) => {}
                None => self.bad.push(at(n, "The input “new value” is not wired.")),
            }
            return;
        }
        b.steps[at_step] = Step { op: Op::Recall(q), ins: [start].into(), out: [out].into(), blank: [].into(), node: k as u32, caught: false, heavy: false };
        match self.wired(b, k, "new value", 0) {
            Some(new) => b.steps.push(Step { op: Op::Keep(q), ins: [new, out].into(), out: [].into(), blank: [].into(), node: k as u32, caught: false, heavy: false }),
            None if self.g.feed.contains_key(&(k, "new value".into(), 0)) => {}
            None => self.bad.push(at(n, "The input “new value” is not wired.")),
        }
    }

    fn function(&mut self, b: &mut Draft, k: usize) -> Step {
        let n = &self.g.nodes[k];
        let s = spec(&n.kind).unwrap();
        let mut ins = vec![];
        for port in s.inputs(n) {
            let slot = match (self.wired(b, k, &port.name, 0), &port.default) {
                (Some(s), _) => s,
                (None, _) if self.g.feed.contains_key(&(k, port.name.clone(), 0)) => 0, // broken upstream
                (None, Some(v)) => {
                    // One of any type stays empty.
                    b.slot(Type::parse(&port.ty).map_or(Value::Empty, |t| Value::from_json(&t, n.inputs.get(&port.name).unwrap_or(v))), u32::MAX, None)
                }
                // An indicator that nothing writes to is not a mistake.
                (None, None) if expand::is_output(&n.kind) => {
                    self.show(n, k);
                    return Step { op: Op::ToDbl, ins: [b.slot(Value::Empty, u32::MAX, None)].into(), out: [b.slot(Value::Empty, u32::MAX, None)].into(), blank: [].into(), node: k as u32, caught: false, heavy: false };
                }
                // A value was given in place of a wire.
                (None, None) if n.inputs.get(&port.name).is_some_and(|v| !v.is_null()) && Type::parse(&port.ty).is_some() => {
                    b.slot(Value::from_json(&Type::parse(&port.ty).unwrap(), &n.inputs[&port.name]), u32::MAX, None)
                }
                (None, None) => {
                    self.bad.push(at(n, format!("The input “{}” is not wired.", called(n, &port.name))));
                    0
                }
            };
            ins.push(slot);
        }
        match crate::clusters::hidden(n, |port| self.g.type_at(&self.types.source, k, port)) {
            Ok(Some(v)) => {
                // "error in" stays last.
                let end = ins.len() - s.inputs(n).last().is_some_and(|p| p.ty == "err") as usize;
                ins.insert(end, b.slot(v, u32::MAX, None));
            }
            Ok(None) => {}
            Err(e) => self.bad.push(at(n, e)),
        }
        let outs = s.outputs(n);
        let out: Vec<u32> = outs.iter().map(|p| b.of[&(k, p.name.clone())]).collect();
        let op = self.op(n, k);
        let error_out = (k, "error out".to_string());
        Step {
            op,
            ins: ins.into(),
            out: out.into(),
            blank: outs.iter().map(|p| self.blank(k, &p.name)).collect(),
            node: k as u32,
            caught: self.g.feed.values().any(|f| f.source == error_out),
            heavy: matches!(op, Op::Dev(_)),
        }
    }

    fn show(&mut self, n: &Node, k: usize) -> Op {
        if matches!(n.kind.as_str(), "graph" | "xy_graph") && crate::looks::cursor_count(self.g, n) > 0 { self.cursors(n); }
        let p = &mut self.done.panel;
        let ty = types::held(self.g, &self.types.source, k);
        match n.kind.as_str() {
            "num_indicator" if n.text("rep") != "cdb" => Op::ShowNum(p.num(&n.id, 0.0)),
            "bool_indicator" => Op::ShowBool(p.flag(&n.id, false)),
            "chart" => Op::Chart(p.chart(&n.id, n.num("history", 1024.0))),
            kind => {
                let draw = match kind {
                    "graph" | "xy_graph" => Draw::Curves,
                    "intensity_graph" => Draw::Grid,
                    "img_view" => Draw::Picture,
                    "stat_graph" => Draw::Groups,
                    _ => Draw::Plain,
                };
                Op::ShowVal(p.val(&n.id, ty.map_or_else(|| if kind == "str_indicator" { Value::text("") } else { Value::Empty }, |t| t.blank()), draw))
            }
        }
    }

    /// Reads or writes the place on the front panel that another block has.
    fn local(&mut self, n: &Node) -> Op {
        if !n.text("cell").is_empty() {
            let next = self.done.delays.len() as u32;
            let q = *self.cells.entry(n.text("cell").into()).or_insert(next);
            if q == next { self.done.delays.push(1) }
            return if n.kind == "local_read" { Op::Look(q) } else { Op::Put(q) };
        }
        let Some(k) = types::target(self.g, n) else {
            self.bad.push(at(n, if n.id.contains('/') { "Local variables work in the main program, not yet in a sub-VI." } else if n.text("of").is_empty() { "Right-click this local variable and choose which control or indicator it stands for." } else { "What this local variable stands for is not on the front panel any more. Right-click it to choose another." }));
            return Op::Tick;
        };
        let (q, read) = (&self.g.nodes[k], n.kind == "local_read");
        if read && matches!(q.kind.as_str(), "chart" | "graph" | "xy_graph" | "intensity_graph" | "stat_graph") {
            self.bad.push(at(n, "A chart or a graph can be written by a local variable, not read."));
            return Op::Tick;
        }
        match self.op(q, k) {
            Op::Latch(_) => {
                self.bad.push(at(n, format!("“{}” springs back when it is read, which does not go together with a local variable. Give the button another action: Switch.", q.label)));
                Op::Tick
            }
            Op::ReadNum(s) | Op::ReadInt(s) | Op::ShowNum(s) => if !read { Op::ShowNum(s) } else if q.text("rep") == "i32" { Op::ReadInt(s) } else { Op::ReadNum(s) },
            Op::ReadBool(s) | Op::ShowBool(s) => if read { Op::ReadBool(s) } else { Op::ShowBool(s) },
            Op::ReadVal(s) | Op::ShowVal(s) => if read { Op::ReadVal(s) } else { Op::ShowVal(s) },
            op => op,
        }
    }

    /// The place of a graph's cursors, which the mouse moves too.
    fn cursors(&mut self, of: &Node) -> u32 {
        let (key, count) = (crate::looks::cursors_key(&of.id), crate::looks::cursor_count(self.g, of));
        if !self.done.panel.lists.iter().any(|l| l.0 == key) { self.done.panel.lists.push((key.clone(), Type::Dbl.arr())) }
        self.done.panel.val(&key, crate::looks::cursors_start(count), Draw::Look)
    }

    /// Reads or writes how something on the front panel looks.
    fn look(&mut self, n: &Node) -> Op {
        let what = match types::target(self.g, n) {
            // Nobody sees a sub-VI's panel.
            None if n.id.contains('/') && n.kind == "prop_set" => { self.done.delays.push(1); return Op::Put(self.done.delays.len() as u32 - 1) }
            None if n.id.contains('/') => "Property Nodes work in the main program, not yet in a sub-VI.",
            None => "Right-click this Property Node and choose which control or indicator it belongs to.",
            Some(_) if crate::looks::type_of(n).is_none() => "Right-click this Property Node and choose a property.",
            Some(k) if crate::looks::cursor_field(n.text("prop")).is_some() => {
                let q = &self.g.nodes[k];
                match self.op(q, k) {
                    Op::ShowVal(graph) if matches!(q.kind.as_str(), "graph" | "xy_graph") => {
                        let (list, f) = (self.cursors(q), crate::looks::cursor_field(n.text("prop")).unwrap());
                        let which = n.num("cursor", -1.0).clamp(-1.0, 7.0) as i8;
                        return if n.kind == "prop_get" { Op::CursorGet(list, graph, which, f) } else { Op::CursorSet(list, graph, which, f) };
                    }
                    _ => "Only a graph or an XY graph has cursors.",
                }
            }
            Some(k) => {
                // The region is drawn with the mouse while the program runs.
                if n.text("prop") == "region" { let key = crate::looks::key(n); if !self.done.panel.lists.iter().any(|l| l.0 == key) { self.done.panel.lists.push((key, Type::Dbl.arr())) } }
                let s = self.done.panel.val(&crate::looks::key(n), crate::looks::start(&self.g.nodes[k], n.text("prop")), crate::looks::draw(self.g, n));
                return if n.kind == "prop_get" { Op::ReadVal(s) } else { Op::ShowVal(s) };
            }
        };
        self.bad.push(at(n, what));
        Op::Tick
    }

    fn op(&mut self, n: &Node, k: usize) -> Op {
        if n.kind.starts_with("prop_") {
            return self.look(n);
        }
        if n.kind.starts_with("local_") {
            return self.local(n);
        }
        if let Some(f) = ops::named(&n.kind) {
            return Op::Fun(f);
        }
        if let Some(f) = crate::files::place_of(&n.kind) {
            return Op::Dev(Dev::File(f));
        }
        if let Some(q) = ASKS.iter().position(|q| *q == n.kind) {
            return Op::Dev(Dev::Ask(q as u16));
        }
        let port = |done: &mut Compiled| {
            done.ports.push(crate::serial::Settings::of(n));
            done.ports.len() as u32 - 1
        };
        let p = &mut self.done.panel;
        match n.kind.as_str() {
            "wait" => Op::Wait,
            "event_send" => Op::Send,
            "sys_exec" => Op::Dev(Dev::Exec),
            "img_live" => Op::Dev(Dev::Camera(k as u32)),
            "img_live_close" => Op::Dev(Dev::CameraClose),
            "python_node" => {
                let (ins, outs) = (names(n, "ins"), names(n, "outs"));
                // What Python takes for a name, less a few words of its own that it will tell itself.
                let good = |s: &String| s.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') && s.chars().all(|c| c.is_alphanumeric() || c == '_');
                if let Some(s) = ins.iter().chain(&outs).find(|s| !good(s)) {
                    self.bad.push(at(n, if s.is_empty() { "Give each input and output a name.".into() } else { format!("“{s}” cannot be the name of an input or output. Use letters, digits and _.") }));
                }
                if let Some(s) = ins.iter().enumerate().find(|(k, s)| ins[..*k].contains(s)).or(outs.iter().enumerate().find(|(k, s)| outs[..*k].contains(s))) {
                    self.bad.push(at(n, format!("There are two of the name “{}”.", s.1)));
                }
                let types = names(n, "types");
                let outs = outs.into_iter().enumerate().map(|(k, s)| (s, types.get(k).and_then(|t| Type::parse(t)).unwrap_or(Type::Dbl))).collect();
                self.done.pythons.push(crate::outside::Text { code: n.text("code").into(), ins, outs, python: n.text("python").into(), folder: n.text("folder").into() });
                Op::Dev(Dev::Python(self.done.pythons.len() as u32 - 1))
            }
            "dll_node" => {
                match crate::dll::Call::read(n.text("code")) {
                    Ok(c) => self.done.calls.push(c),
                    Err(e) => { self.bad.push(at(n, e)); return Op::Tick }
                }
                Op::Dev(Dev::Dll(self.done.calls.len() as u32 - 1))
            }
            "formula_node" => {
                match types::script(self.g, &self.types.source, k) {
                    Ok(s) => self.done.scripts.push(s),
                    Err(e) => self.bad.push(at(n, e)),
                }
                Op::Script(self.done.scripts.len().max(1) as u32 - 1)
            }
            q if let Some(a) = crate::maps::Act::of(q) => {
                let from = self.g.feed.get(&(k, if q.starts_with("map") { "map" } else { "set" }.to_string(), 0)).map(|f| &f.source);
                Op::Hold(a, from.is_some_and(|s| !self.g.nodes[s.0].kind.ends_with("_const") && self.g.feed.values().filter(|f| f.source == *s).count() == 1))
            }
            "metronome" => Op::Metronome,
            "tick" => Op::Tick,
            "elapsed" => { self.done.delays.push(1); Op::Elapsed(self.done.delays.len() as u32 - 1) }
            k if let Some(q) = crate::extras::KEEPS.iter().position(|q| *q == k) => { self.done.delays.push(1); Op::Point(q as u32, self.done.delays.len() as u32 - 1) }
            "http_get" => Op::Dev(Dev::Http(false)),
            "http_post" => Op::Dev(Dev::Http(true)),
            "stop_all" => Op::End,
            "time" => Op::Time,
            "num_control" if n.text("rep") == "cdb" => {
                let v = Value::from_json(&Type::Cpx, n.props.get("value").unwrap_or(&serde_json::Value::Null));
                p.lists.push((n.id.clone(), Type::Cpx));
                Op::ReadVal(p.val(&n.id, v, Draw::Plain))
            }
            "num_control" if n.text("rep") == "i32" => Op::ReadInt(p.num(&n.id, n.num("value", 0.0))),
            "num_control" => Op::ReadNum(p.num(&n.id, n.num("value", 0.0))),
            "bool_control" if n.text("action") == "latch" => Op::Latch(p.flag(&n.id, false)),
            "bool_control" => Op::ReadBool(p.flag(&n.id, n.flag("value"))),
            "str_control" => Op::ReadVal(p.val(&n.id, Value::text(n.text("value")), Draw::Plain)),
            "array_control" | "cluster_control" => {
                let t = types::control(n).unwrap_or(Type::Dbl.arr());
                let v = Value::from_json(&t, n.props.get("value").unwrap_or(&serde_json::Value::Null));
                p.lists.push((n.id.clone(), t));
                Op::ReadVal(p.val(&n.id, v, Draw::Plain))
            }
            "serial_open" => Op::Dev(Dev::SerialOpen(port(&mut self.done))),
            k if let Some(d) = crate::daq::Daq::of(k) => Op::Dev(Dev::Daq(d)),
            q if let Some(a) = crate::queue::Act::of(q) => Op::Dev(Dev::Queue(a, k as u32)),
            k if let Some(v) = Visa::of(k) => Op::Dev(Dev::Visa(v)),
            "serial_write" => Op::Dev(Dev::SerialWrite),
            "serial_read" => Op::Dev(Dev::SerialRead),
            "serial_read_line" => Op::Dev(Dev::SerialReadLine),
            "serial_waiting" => Op::Dev(Dev::SerialWaiting),
            "serial_flush" => Op::Dev(Dev::SerialFlush),
            "serial_close" | "arduino_close" | "pi_close" => Op::Dev(Dev::Close),
            "arduino_open" | "pi_open" => Op::Dev(Dev::BoardOpen(port(&mut self.done))),
            "arduino_analog_read" | "pi_analog_read" => Op::Dev(Dev::AnalogRead),
            "arduino_analog_many" | "pi_analog_many" => Op::Dev(Dev::AnalogMany),
            "arduino_digital_read" | "pi_digital_read" => Op::Dev(Dev::DigitalRead),
            "arduino_digital_write" | "pi_digital_write" => Op::Dev(Dev::DigitalWrite),
            "arduino_pwm" | "pi_pwm" => Op::Dev(Dev::Pwm),
            "arduino_servo" | "pi_servo" => Op::Dev(Dev::Servo),
            "arduino_tone" | "pi_tone" => Op::Dev(Dev::Tone),
            "arduino_stream_start" => Op::Dev(Dev::StreamStart),
            "arduino_stream_read" => Op::Dev(Dev::StreamRead),
            "arduino_stream_stop" => Op::Dev(Dev::StreamStop),
            "arduino_pulse" => Op::Dev(Dev::Pulse),
            "arduino_distance" | "pi_distance" => Op::Dev(Dev::Distance),
            "arduino_count" | "pi_count" => Op::Dev(Dev::Count),
            "arduino_i2c_scan" | "pi_i2c_scan" => Op::Dev(Dev::I2cScan),
            "arduino_i2c_read" | "pi_i2c_read" => Op::Dev(Dev::I2cRead),
            "arduino_i2c_write" | "pi_i2c_write" => Op::Dev(Dev::I2cWrite),
            "arduino_command" => Op::Dev(Dev::Command),
            "pi_spi" => Op::Dev(Dev::Spi),
            "pi_thermometers" => Op::Dev(Dev::Thermometers),
            "pi_health" => Op::Dev(Dev::Health),
            "arduino_info" => Op::Dev(Dev::Info),
            "file_write" => Op::Dev(Dev::FileWrite),
            "file_read" => Op::Dev(Dev::FileRead),
            "file_row" => Op::Dev(Dev::FileRow),
            "file_table" => Op::Dev(Dev::FileTable),
            "file_vamas" => Op::Dev(Dev::FileVamas),
            _ => self.show(n, k),
        }
    }

    fn structure(&mut self, b: &mut Draft, k: usize) -> Step {
        let n = &self.g.nodes[k];
        let (ins, outs) = outer(n);
        let out: Vec<u32> = outs.iter().map(|p| b.of[&(k, p.clone())]).collect();
        let mut from: HashMap<String, u32> = HashMap::new();
        for port in &ins {
            match self.wired(b, k, port, 0) {
                Some(s) => {
                    from.insert(port.clone(), s);
                }
                None if self.g.feed.contains_key(&(k, port.clone(), 0)) || port.ends_with(":init") || port == "N" || port == "timeout" => {}
                None if port == "?" => self.bad.push(at(n, "Wire something to the case selector (?).")),
                None => self.bad.push(at(n, "Nothing is wired to one of its input tunnels.")),
            }
        }
        // The loop or case is described from outside here; `owner` adds the
        // slots inside, once each block is drafted.
        let op = if n.is_loop() {
            let counted = n.kind == "for";
            if counted && !from.contains_key("N") && !n.tunnels.iter().any(|t| t.kind == TunnelKind::In && t.index) {
                self.bad.push(at(n, "Wire the count (N), or an array to an indexing tunnel."));
            }
            let mut l = Loop { body: 0, counted, n: from.get("N").copied(), i: 0, n_inside: 0, stop: 0, go_on: n.props.get("go_on").is_some_and(|v| v == true), enter: vec![], leave: vec![], shifts: vec![] };
            for t in &n.tunnels {
                let ty = |p: &str| self.types.source.get(&(k, format!("{}:{p}", t.id))).cloned().unwrap_or(Type::Dbl);
                let outside = |p: &str| b.of.get(&(k, format!("{}:{p}", t.id))).copied().unwrap_or(0);
                match t.kind {
                    TunnelKind::In => l.enter.push(Tunnelled { from: from.get(&format!("{}:a", t.id)).copied().unwrap_or(0), to: 0, index: t.index, join: false, when: None, blank: ty("b").blank(), ty: ty("b") }),
                    TunnelKind::Out => l.leave.push(Tunnelled { from: 0, to: outside("b"), index: t.index, join: t.join, when: None, blank: ty("b").blank(), ty: ty("b").item().cloned().unwrap_or(Type::Dbl) }),
                    TunnelKind::Shift => l.shifts.extend(t.turns_back().map(|k| Shift { init: from.get(&format!("{}:init{k}", t.id)).copied(), get: 0, put: 0, out: k.is_empty().then(|| outside("out")), blank: ty("get").blank() })),
                }
            }
            let at = self.done.loops.len();
            self.done.loops.push(l);
            self.number.insert(k, at);
            self.done.panel.loops.push(n.id.clone());
            let body = self.block((k, 0));
            self.done.loops[at].body = body;
            Op::Loop(at as u32)
        } else {
            let labels = n.frames();
            let all = n.kind == "sequence";
            let mut waits = None;
            let (frames, default) = if n.kind == "event" {
                let (frames, w) = self.events(b, k, &labels, from.get("timeout").copied());
                waits = Some(w);
                (frames, 0)
            } else if all {
                (labels.iter().map(|_| Frame { body: 0, when: vec![], enter: vec![], leave: vec![] }).collect(), 0)
            } else {
                let pick = self.g.type_at(&self.types.source, k, "?").cloned();
                self.frames(n, &labels, pick.as_ref())
            };
            let mut c = Case { pick: from.get("?").copied().unwrap_or(0), frames, default, all, carry: vec![], waits };
            for t in n.tunnels.iter().filter(|_| all) {
                let port = |p: &str| format!("{}:{p}", t.id);
                let writers = |p: &str| (0..labels.len()).filter(|&f| self.g.feed.contains_key(&(k, port(p), f))).count();
                match t.kind {
                    TunnelKind::Shift => c.carry.push((b.of[&(k, port("out"))], from.get(&port("init")).copied(), self.blank(k, &port("get")))),
                    TunnelKind::Out if writers("a") != 1 => self.bad.push(at(n, "Exactly one frame must give each output tunnel its value.")),
                    _ => {}
                }
            }
            for t in n.tunnels.iter().filter(|_| !all) {
                for f in &mut c.frames {
                    match t.kind {
                        TunnelKind::In => f.enter.push((from.get(&format!("{}:a", t.id)).copied().unwrap_or(0), 0)),
                        _ => f.leave.push((0, b.of[&(k, format!("{}:b", t.id))])),
                    }
                }
            }
            if all {
                for port in &ins {
                    self.outside.insert((k, port.clone()), from.get(port).copied().unwrap_or(0));
                }
                for port in &outs {
                    self.outside.insert((k, port.clone()), b.of[&(k, port.clone())]);
                }
            }
            let at = self.done.cases.len();
            self.done.cases.push(c);
            self.number.insert(k, at);
            for f in 0..labels.len() {
                let body = self.block((k, f));
                self.done.cases[at].frames[f].body = body;
            }
            Op::Case(at as u32)
        };
        let heavy = match op {
            Op::Case(c) => self.done.cases[c as usize].waits.is_some() || self.done.cases[c as usize].frames.iter().any(|f| self.done.blocks[f.body].steps.iter().any(|s| s.heavy || matches!(s.op, Op::Wait | Op::Metronome))),
            _ => true,
        };
        let mut reads: Vec<u32> = from.into_values().collect();
        reads.sort();
        Step { op, ins: reads.into(), out: out.into(), blank: [].into(), node: k as u32, caught: false, heavy }
    }

    /// What each frame of an event structure waits for.
    fn events(&mut self, b: &mut Draft, k: usize, labels: &[String], timeout: Option<u32>) -> (Vec<Frame>, Waits) {
        let n = &self.g.nodes[k];
        let (mut list, mut on_timeout): (Vec<Watched>, _) = (vec![], None);
        for (frame, label) in labels.iter().enumerate() {
            let mut some = false;
            for word in label.split(',').map(str::trim).filter(|w| !w.is_empty()) {
                some = true;
                if word == "timeout" {
                    if on_timeout.replace(frame).is_some() {
                        self.bad.push(at(n, "Two frames are for the timeout."));
                    }
                    continue;
                }
                let (what, id) = word.split_once(':').unwrap_or(("change", word));
                if what != "change" {
                    let Some(kind) = events().get(what) else {
                        self.bad.push(at(n, format!("There is no event “{what}”.")));
                        continue;
                    };
                    let is = |on: &str| kind.on.iter().any(|o| o == on);
                    let target = self.g.nodes.iter().find(|c| c.id == id);
                    if what != "user" && n.id.contains('/') {
                        self.bad.push(at(n, "In a sub-VI nobody can use the front panel, so an event structure there can only wait for user events and its timeout."));
                    } else if list.iter().any(|w| w.event == what && w.control == id) {
                        self.bad.push(at(n, format!("Two frames wait for “{}”.", kind.title)));
                    } else if !(is("user") || id == "*" && is("pane") || is("control") && target.is_some()) {
                        self.bad.push(at(n, format!("The control that frame {frame} waits for is gone. Click the frame's name to choose another.")));
                    } else {
                        list.push(Watched { event: what.into(), control: id.into(), ty: Type::Bool, frame });
                    }
                    continue;
                }
                match self.g.nodes.iter().find(|c| c.id == id).and_then(|c| Some((c, types::control(c)?))) {
                    Some((c, _)) if list.iter().any(|w| w.event == "change" && w.control == id) => self.bad.push(at(n, format!("Two frames wait for “{}”.", c.label))),
                    Some((_, ty)) => list.push(Watched { event: what.into(), control: id.into(), ty, frame }),
                    None if id.contains('/') => self.bad.push(at(n, "In a sub-VI nobody can change the controls, so an event structure there can only wait for its timeout.")),
                    None => self.bad.push(at(n, format!("The control that frame {frame} waits for is gone. Click the frame's name to choose another."))),
                }
            }
            if !some {
                self.bad.push(at(n, format!("Frame {frame} waits for nothing yet. Click its name to choose what it is for.")));
            }
            for port in [format!("new:{frame}"), format!("old:{frame}")] {
                let source = (k, port);
                if !self.types.source.contains_key(&source) && self.g.feed.values().any(|f| f.source == source) && changes(label).all(|c| self.g.nodes.iter().any(|q| q.id == c)) {
                    self.bad.push(at(n, format!("Frame {frame} is for controls of different types, so it cannot give their value. Read the controls themselves.")));
                }
            }
        }
        let fixed = n.inputs.get("timeout").and_then(|v| v.as_i64()).unwrap_or(-1);
        if on_timeout.is_none() && (timeout.is_some() || fixed >= 0) {
            self.bad.push(at(n, "It has a timeout but no frame for it."));
        }
        let timeout = timeout.unwrap_or_else(|| b.slot(Value::Int(fixed as i32), u32::MAX, None));
        self.done.events.push(list);
        let frames = labels.iter().map(|_| Frame { body: 0, when: vec![], enter: vec![], leave: vec![] }).collect();
        (frames, Waits { queue: self.done.events.len() as u32 - 1, timeout, on_timeout, gives: vec![vec![]; labels.len()] })
    }

    /// Reads the frames' labels: "True", "0", "1, 2", "3..5", "abc", "Default".
    fn frames(&mut self, n: &Node, labels: &[String], pick: Option<&Type>) -> (Vec<Frame>, usize) {
        let mut default = None;
        let mut frames: Vec<Frame> = vec![];
        for (f, label) in labels.iter().enumerate() {
            let mut when = vec![];
            for word in label.split(',').map(str::trim).filter(|w| !w.is_empty()) {
                if word.eq_ignore_ascii_case("default") {
                    if default.replace(f).is_some() {
                        self.bad.push(at(n, "Two frames are marked Default."));
                    }
                    continue;
                }
                let text = word.trim_matches('"');
                let m = match pick {
                    Some(Type::Bool) => word.to_lowercase().parse().ok().map(Match::Bool),
                    Some(Type::I32 | Type::Dbl) => match word.split_once("..") {
                        Some((a, b)) => Some((a.trim(), b.trim())).and_then(|(a, b)| {
                            Some(Match::Int(if a.is_empty() { i32::MIN } else { a.parse().ok()? }, if b.is_empty() { i32::MAX } else { b.parse().ok()? }))
                        }),
                        None => word.parse().ok().map(|v| Match::Int(v, v)),
                    },
                    Some(Type::Err) => match text.to_lowercase().as_str() {
                        "error" => Some(Match::Error(true)),
                        "no error" => Some(Match::Error(false)),
                        _ => None,
                    },
                    _ => Some(Match::Text(text.into())),
                };
                match m {
                    Some(m) if frames.iter().any(|q| q.when.contains(&m)) || when.contains(&m) => self.bad.push(at(n, format!("Two frames have the value “{word}”."))),
                    Some(m) => when.push(m),
                    None => self.bad.push(at(n, format!("The frame “{label}” does not suit the selector, which is {}.", pick.map_or("unknown".into(), |t| t.plain())))),
                }
            }
            frames.push(Frame { body: 0, when, enter: vec![], leave: vec![] });
        }
        let has = |m: Match| frames.iter().any(|f| f.when.contains(&m));
        let complete = has(Match::Bool(true)) && has(Match::Bool(false)) || has(Match::Error(true)) && has(Match::Error(false));
        if default.is_none() && !complete && pick.is_some() {
            self.bad.push(at(n, "Mark one frame Default, for the values no other frame has."));
        }
        (frames, default.unwrap_or(0))
    }

    fn owner(&mut self, b: &mut Draft, d: Diagram) {
        let (k, frame) = d;
        let n = &self.g.nodes[k];
        let inside = |b: &Draft, port: String| b.of.get(&(k, port)).copied().unwrap_or(0);
        if n.is_loop() {
            let at_loop = self.number[&k];
            self.done.loops[at_loop].i = inside(b, "i".into());
            self.done.loops[at_loop].n_inside = inside(b, "n".into());
            if n.kind == "while" {
                match self.wired(b, k, "stop", 0) {
                    Some(s) => self.done.loops[at_loop].stop = s,
                    None if self.g.feed.contains_key(&(k, "stop".into(), 0)) => {}
                    None => self.bad.push(at(n, "Wire something to the loop's stop terminal, or it would never end.")),
                }
            }
            let (mut e, mut l, mut s) = (0, 0, 0);
            for t in &n.tunnels {
                match t.kind {
                    TunnelKind::In => {
                        self.done.loops[at_loop].enter[e].to = inside(b, format!("{}:b", t.id));
                        e += 1;
                    }
                    TunnelKind::Out => {
                        match self.wired(b, k, &format!("{}:a", t.id), 0) {
                            Some(v) => self.done.loops[at_loop].leave[l].from = v,
                            None => self.bad.push(at(n, "Nothing is wired to one of its output tunnels.")),
                        }
                        if t.when {
                            match self.wired(b, k, &format!("{}:when", t.id), 0) {
                                Some(v) => self.done.loops[at_loop].leave[l].when = Some(v),
                                None => self.bad.push(at(n, "Wire True or False to the “?” of its conditional tunnel.")),
                            }
                        }
                        l += 1;
                    }
                    TunnelKind::Shift => {
                        self.done.loops[at_loop].shifts[s].get = inside(b, format!("{}:get", t.id));
                        match self.wired(b, k, &format!("{}:put", t.id), 0) {
                            Some(v) => self.done.loops[at_loop].shifts[s].put = v,
                            None => self.bad.push(at(n, "Nothing is wired to the right side of a shift register.")),
                        }
                        s += 1;
                        // Each further one takes what the one before it had.
                        for k in t.turns_back().skip(1) {
                            self.done.loops[at_loop].shifts[s].get = inside(b, format!("{}:get{k}", t.id));
                            self.done.loops[at_loop].shifts[s].put = self.done.loops[at_loop].shifts[s - 1].get;
                            s += 1;
                        }
                    }
                }
            }
            return;
        }
        let c = self.number[&k];
        if n.kind == "sequence" {
            for t in &n.tunnels {
                let port = |p: &str| format!("{}:{p}", t.id);
                let (get, put) = if t.kind == TunnelKind::Shift { ("get", "put") } else { ("b", "a") };
                if t.kind != TunnelKind::Out {
                    let to = inside(b, port(get));
                    self.done.cases[c].frames[frame].enter.push((self.outside[&(k, port(if get == "get" { "out" } else { "a" }))], to));
                }
                if t.kind != TunnelKind::In && let Some(s) = self.wired(b, k, &port(put), frame) {
                    let to = self.outside[&(k, port(if put == "put" { "out" } else { "b" }))];
                    self.done.cases[c].frames[frame].leave.push((s, to));
                }
            }
            return;
        }
        if let Some(w) = &mut self.done.cases[c].waits {
            w.gives[frame] = inner(n, frame).1.into_iter().filter(|p| !p.ends_with(":b")).filter_map(|p| {
                let slot = *b.of.get(&(k, p.clone()))?;
                Some((p.split(':').next().unwrap().to_string(), slot))
            }).collect();
        }
        let (mut e, mut l) = (0, 0);
        for t in &n.tunnels {
            if t.kind == TunnelKind::In {
                self.done.cases[c].frames[frame].enter[e].1 = inside(b, format!("{}:b", t.id));
                e += 1;
            } else {
                let s = match self.wired(b, k, &format!("{}:a", t.id), frame) {
                    Some(s) => s,
                    None => {
                        if !t.default && !self.g.feed.contains_key(&(k, format!("{}:a", t.id), frame)) {
                            self.bad.push(at(n, format!("The frame “{}” gives nothing to one of the output tunnels.", n.frames()[frame])));
                        }
                        b.slot(self.blank(k, &format!("{}:b", t.id)), u32::MAX, None)
                    }
                };
                self.done.cases[c].frames[frame].leave[l].0 = s;
                l += 1;
            }
        }
    }

    /// Puts the steps in order: of those that could go next, quick ones
    /// first, so that nothing sits behind a slow one without needing it.
    fn order(&mut self, me: usize, b: Draft) {
        let count = b.steps.len();
        let needs: Vec<HashSet<usize>> = b.steps.iter()
            .map(|s| s.ins.iter().filter_map(|&i| b.made_by.get(i as usize).copied().flatten()).collect()).collect();
        let mut readers = vec![vec![]; count];
        for (k, from) in needs.iter().enumerate() {
            for &f in from {
                readers[f].push(k);
            }
        }
        let mut left: Vec<usize> = needs.iter().map(|n| n.len()).collect();
        let class = |k: usize| match b.steps[k].op {
            Op::Loop(_) => 2,
            _ => b.steps[k].heavy as u8,
        };
        let mut ready: BinaryHeap<Reverse<(u8, usize)>> = (0..count).filter(|&k| left[k] == 0).map(|k| Reverse((class(k), k))).collect();
        let mut order = vec![];
        while let Some(Reverse((_, k))) = ready.pop() {
            order.push(k);
            for &r in &readers[k] {
                left[r] -= 1;
                if left[r] == 0 {
                    ready.push(Reverse((class(r), r)));
                }
            }
        }
        if order.len() < count {
            let done: HashSet<usize> = order.iter().copied().collect();
            let mut named = HashSet::new();
            for k in (0..count).filter(|k| !done.contains(k)) {
                if named.insert(b.steps[k].node) {
                    let n = &self.g.nodes[b.steps[k].node as usize];
                    self.bad.push(at(n, "This is part of a circle of wires: it waits for its own result. Use a shift register to carry a value to the next turn."));
                }
            }
            return;
        }
        let mut place = vec![0; count];
        for (i, &k) in order.iter().enumerate() {
            place[k] = i;
        }
        // Which steps come, by wires, before each step.
        let mut before: Vec<HashSet<usize>> = vec![HashSet::new(); count];
        for &k in &order {
            let all: HashSet<usize> = needs[k].iter().flat_map(|&f| before[f].iter().copied().chain([f])).collect();
            before[k] = all;
        }
        let heavy: Vec<usize> = (0..count).filter(|&k| b.steps[k].heavy).collect();
        let parallel = heavy.iter().any(|&x| heavy.iter().any(|&y| x != y && !before[x].contains(&y) && !before[y].contains(&x)));
        let mut steps: Vec<Option<Step>> = b.steps.into_iter().map(Some).collect();
        self.done.blocks[me] = Block {
            steps: order.iter().map(|&k| steps[k].take().unwrap()).collect(),
            slots: b.slots,
            label: b.label,
            waits: order.iter().map(|&k| needs[k].len() as u32).collect(),
            next: order.iter().map(|&k| readers[k].iter().map(|&r| place[r] as u32).collect()).collect(),
            parallel,
        };
    }
}
