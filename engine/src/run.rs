//! Runs a compiled program. A diagram's steps go in order on one thread;
//! slow ones that do not depend on each other each get a thread of their own.
use crate::board::{self, Board};
use crate::compile::*;
use crate::file;
use crate::ops::{self, Fun};
use crate::outside::Python;
use crate::panel::{Panel, lock};
use crate::serial::Line;
use crate::value::*;
use serde::Serialize;
use serde_json::{Value as Json, json};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[derive(Serialize, Clone, Debug)]
pub struct Failure {
    pub node: Option<String>,
    pub message: String,
}

/// The program is to end now: it was stopped, or a step failed.
struct Halt;

enum Device {
    Task(crate::daq::Task),
    Serial(Line),
    Udp(std::net::UdpSocket),
    Board(Box<dyn Board>),
}
type DeviceSlot = Arc<Mutex<Option<Device>>>;

/// Something that happened and an event structure waits for.
struct Event {
    frame: usize,
    /// A mouse on its way: only where it is now counts.
    passing: bool,
    /// What it tells, by name: "time", "new", "x"…
    tells: Vec<(String, Value)>,
}
/// More than this in the queue of one structure is not kept.
const WAITING: usize = 10_000;

/// Seconds that all threads of the engine have kept a processor busy.
fn processor_time() -> Option<f64> {
    #[cfg(unix)]
    {
        let mut u = std::mem::MaybeUninit::<libc::rusage>::zeroed();
        // SAFETY: getrusage fills in the struct it is given.
        let u = unsafe { (libc::getrusage(libc::RUSAGE_SELF, u.as_mut_ptr()) == 0).then(|| u.assume_init()) }?;
        let s = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 / 1e6;
        Some(s(u.ru_utime) + s(u.ru_stime))
    }
    #[cfg(not(unix))]
    None
}

pub struct Run {
    pub program: Compiled,
    pub panel: Panel,
    pub camera: crate::camera::Camera,
    /// The slots of each block. A block never runs twice at once.
    slots: Vec<Mutex<Vec<Value>>>,
    /// What shift registers that nobody initialises held last.
    kept: Vec<Mutex<Vec<Value>>>,
    /// What Feedback Nodes and the like remember, the oldest first.
    held: Vec<Mutex<VecDeque<Value>>>,
    /// What has happened and is still to be dealt with, by event structure.
    events: Vec<(Mutex<VecDeque<Event>>, Condvar)>,
    halt: AtomicBool,
    /// Paused: loops, waits and frames stand still until this is false.
    hold: AtomicBool,
    over: AtomicBool,
    /// Breakpoints, by node.
    stops: Mutex<HashSet<u32>>,
    /// Pause before the next node, whichever it is.
    single: AtomicBool,
    /// Where the next pause may be: not inside this node (Step Over, Step Out).
    beyond: Mutex<Option<u32>>,
    /// Values on wires that pause the program, by label; and the one that did.
    conditions: Mutex<HashMap<u32, Condition>>,
    conditional: AtomicBool,
    because: Mutex<Option<u32>>,
    /// There are breakpoints or `single` is set, so each step is looked at.
    close: AtomicBool,
    /// The node it is paused before.
    at: Mutex<Option<u32>>,
    failure: Mutex<Option<Failure>>,
    devices: Mutex<Vec<DeviceSlot>>,
    /// The serial ports by name, the newest last.
    names: Mutex<Vec<(String, u32)>>,
    /// The queues and notifiers with a name.
    queues: crate::queue::All,
    pythons: Mutex<HashMap<u32, Arc<Mutex<Option<Python>>>>>,
    /// What the program asks, and the answer.
    question: Mutex<Option<(Json, Option<Json>)>>,
    asked: AtomicU64,
    start: Instant,
    /// How long it ran, once it is over, and the processor time it took.
    took: Mutex<Option<(f64, Option<f64>)>>,
    cpu: Option<f64>,
    /// 0 nothing, 1 keep the values on wires for probes, 2 also go slowly
    /// and tell which node runs (highlight execution).
    pub watch: AtomicU8,
    seen: Mutex<HashMap<u32, Value>>,
    lit: Mutex<Vec<u32>>,
    /// Highlighting: the values that set out along their wires, oldest first.
    flow: Mutex<Vec<(u32, Value)>>,
}

/// Highlighting: how long a block is lit before it works, and how long a value
/// is on its way. The page's film (src/Film.tsx) takes as long.
const LIT: Duration = Duration::from_millis(250);
const WAY: Duration = Duration::from_millis(600);
/// More than this is not kept, should nobody look.
const KEPT: usize = 2000;

impl Run {
    pub fn start(program: Compiled, watch: u8) -> (Arc<Run>, JoinHandle<()>) {
        Run::start_with(program, watch, &Json::Null)
    }
    /// With values on wires that pause it: see `set_conditions`.
    pub fn start_with(program: Compiled, watch: u8, conditions: &Json) -> (Arc<Run>, JoinHandle<()>) {
        let run = Arc::new(Run {
            question: Mutex::default(),
            camera: Default::default(),
            asked: AtomicU64::new(0),
            panel: Panel::new(&program.panel),
            slots: program.blocks.iter().map(|b| Mutex::new(b.slots.clone())).collect(),
            kept: program.loops.iter().map(|l| Mutex::new(l.shifts.iter().map(|s| s.blank.clone()).collect())).collect(),
            held: program.delays.iter().map(|_| Mutex::default()).collect(),
            events: program.events.iter().map(|_| Default::default()).collect(),
            stops: Mutex::new(program.stops.iter().copied().collect()),
            single: AtomicBool::new(false),
            beyond: Mutex::default(),
            conditions: Mutex::default(),
            conditional: AtomicBool::new(false),
            because: Mutex::default(),
            close: AtomicBool::new(!program.stops.is_empty()),
            at: Mutex::new(None),
            program,
            halt: AtomicBool::new(false),
            hold: AtomicBool::new(false),
            over: AtomicBool::new(false),
            failure: Mutex::new(None),
            devices: Mutex::new(vec![]),
            names: Mutex::new(vec![]),
            queues: Default::default(),
            pythons: Mutex::default(),
            start: Instant::now(),
            took: Mutex::default(),
            cpu: processor_time(),
            watch: AtomicU8::new(watch),
            seen: Mutex::default(),
            lit: Mutex::default(),
            flow: Mutex::default(),
        });
        run.set_conditions(conditions);
        let r = run.clone();
        let t = thread::spawn(move || {
            let work = std::panic::AssertUnwindSafe(|| r.block(0, &mut lock(&r.slots[0])));
            if std::panic::catch_unwind(work).is_err() {
                r.fail(None, "VIcraft's engine failed. This is a fault in VIcraft, not in the program.".into());
            }
            lock(&r.devices).clear(); // lets go of the ports
            lock(&r.pythons).clear();
            let took = r.work();
            *lock(&r.took) = Some(took);
            r.over.store(true, Relaxed);
        });
        (run, t)
    }

    pub fn abort(&self) {
        self.halt.store(true, Relaxed)
    }
    /// A block does not come to an end, so the program is over without it.
    /// Its thread ends by itself, should the block ever return.
    pub fn leave(&self) {
        lock(&self.failure).get_or_insert(Failure { node: None, message: "Stopped, but one block has not ended: a file or a device does not answer. If macOS asks whether VIcraft may read a folder, answer that first.".into() });
        self.over.store(true, Relaxed);
    }
    pub fn pause(&self, on: bool) {
        if !on { *lock(&self.because) = None }
        self.hold.store(on, Relaxed)
    }
    /// The user changes a control.
    pub fn set(&self, id: &str, v: &serde_json::Value) {
        let s = &self.program.panel;
        fn find<'a>(mut ids: impl Iterator<Item = &'a String>, id: &str) -> Option<u32> {
            ids.position(|n| n == id).map(|k| k as u32)
        }
        // A cursor dragged on a graph: which one, and to which x.
        if let Some(of) = id.strip_suffix(crate::looks::CURSORS).and_then(|i| i.strip_suffix(crate::looks::MARK)) {
            if let (Some(l), Some(g), Some(k), Some(x)) = (find(s.vals.iter().map(|n| &n.0), id), find(s.vals.iter().map(|n| &n.0), of), v[0].as_i64(), v[1].as_f64()) {
                crate::looks::cursor_write(&self.panel, l, g, 0, 0, k as f64);
                crate::looks::cursor_write(&self.panel, l, g, k as i32, 1, x);
            }
            return;
        }
        let now = |ty: &Type| -> Option<Value> {
            if let Some(k) = find(s.nums.iter().map(|n| &n.0), id) {
                let v = Value::Num(self.panel.num(k));
                return Some(if *ty == Type::I32 { v.to_i32() } else { v });
            }
            find(s.flags.iter().map(|n| &n.0), id).map(|k| Value::Bool(self.panel.flag(k)))
                .or_else(|| find(s.vals.iter().map(|n| &n.0), id).map(|k| self.panel.val(k)))
        };
        let watched = |w: &&Watched| w.event == "change" && w.control == id;
        let ty = self.program.events.iter().flatten().find(watched).map(|w| &w.ty);
        let old = ty.and_then(now);
        if let (Some(k), Some(v)) = (find(s.nums.iter().map(|n| &n.0), id), v.as_f64()) {
            self.panel.set_num(k, v);
        } else if let (Some(k), Some(v)) = (find(s.flags.iter().map(|n| &n.0), id), v.as_bool()) {
            self.panel.set_flag(k, v);
        } else if let Some(k) = find(s.vals.iter().map(|n| &n.0), id) {
            if let Some(t) = s.lists.iter().find(|l| l.0 == id && l.1 == Type::Cpx) {
                self.panel.set_val(k, Value::from_json(&t.1, v));
            } else if let Some(v) = v.as_str() {
                self.panel.set_val(k, Value::text(v));
            } else if let Some(t) = s.lists.iter().find(|l| l.0 == id) {
                self.panel.set_val(k, Value::from_json(&t.1, v));
            }
        }
        let (Some(old), Some(new)) = (old, ty.and_then(now)) else { return };
        if old.to_json() == new.to_json() {
            return;
        }
        self.happened("change", id, vec![("new".into(), new), ("old".into(), old)]);
    }
    /// Tells the event structures that wait for it.
    fn happened(&self, event: &str, id: &str, mut tells: Vec<(String, Value)>) {
        tells.push(("time".into(), Value::Num(self.start.elapsed().as_secs_f64())));
        let passing = event == "mouse_move";
        for (list, (queue, bell)) in self.program.events.iter().zip(&self.events) {
            for w in list.iter().filter(|w| w.event == event && w.control == id) {
                let mut q = lock(queue);
                if passing && q.back().is_some_and(|e| e.passing && e.frame == w.frame) {
                    q.pop_back();
                }
                if q.len() < WAITING {
                    q.push_back(Event { frame: w.frame, passing, tells: tells.clone() });
                }
                bell.notify_one();
            }
        }
    }
    /// The mouse, a key or the window did something on the front panel.
    pub fn event(&self, event: &str, id: &str, data: &serde_json::Value) {
        let Some(kind) = crate::model::events().get(event) else { return };
        let tells = kind.gives.iter().filter_map(|(name, ty)| Some((name.clone(), Value::from_json(&Type::parse(ty)?, &data[name])))).collect();
        self.happened(event, id, tells);
    }
    /// Lets the next node run, then pauses again.
    /// "into": to the next node, wherever it is; "over": not one inside the node
    /// it is paused before; "out": one outside the structure or sub-VI it is in.
    pub fn step_on(&self, how: &str) {
        self.watch.fetch_max(1, Relaxed);
        let at = *lock(&self.at);
        let out = at.and_then(|k| self.program.within[k as usize]);
        *lock(&self.beyond) = match how { "over" => at, "out" => out, _ => None };
        // Out of the program itself: on to the end.
        if how == "out" && at.is_some() && out.is_none() { return self.pause(false) }
        self.single.store(true, Relaxed);
        self.close.store(true, Relaxed);
        self.pause(false);
    }
    pub fn set_stop(&self, id: &str, on: bool) {
        let Some(k) = self.program.ids.iter().position(|i| i == id) else { return };
        let mut stops = lock(&self.stops);
        if on { stops.insert(k as u32) } else { stops.remove(&(k as u32)) };
        self.close.store(!stops.is_empty() || self.single.load(Relaxed), Relaxed);
    }
    /// The node the program is paused before, as the user sees it.
    pub fn at(&self) -> Option<String> {
        if !self.paused() {
            return None;
        }
        lock(&self.at).map(|k| crate::expand::seen_as(&self.program.ids[k as usize]).into())
    }
    fn look(&self, node: u32) -> Result<(), Halt> {
        if self.close.load(Relaxed) {
            let stops = lock(&self.stops);
            let single = self.single.load(Relaxed) && !lock(&self.beyond).is_some_and(|k| self.inside(node, k));
            if single || stops.contains(&node) {
                self.single.store(false, Relaxed);
                self.close.store(!stops.is_empty(), Relaxed);
                *lock(&self.at) = Some(node);
                self.hold.store(true, Relaxed);
            }
            drop(stops);
            self.may_go()?;
            let mut at = lock(&self.at);
            if *at == Some(node) {
                *at = None;
            }
        }
        Ok(())
    }
    fn inside(&self, node: u32, of: u32) -> bool {
        std::iter::successors(self.program.within[node as usize], |k| self.program.within[*k as usize]).any(|k| k == of)
    }
    /// {"node:port": {"op": "gt", "value": 5}}
    pub fn set_conditions(&self, v: &Json) {
        let all: HashMap<u32, Condition> = v.as_object().into_iter().flatten().filter_map(|(k, c)| {
            let label = self.program.labels.iter().position(|l| l == k)? as u32;
            Some((label, Condition { op: c["op"].as_str()?.into(), value: c["value"].clone() }))
        }).collect();
        self.conditional.store(!all.is_empty(), Relaxed);
        *lock(&self.conditions) = all;
    }
    /// The wire whose value paused the program.
    pub fn because(&self) -> Option<String> {
        if !self.paused() { return None }
        lock(&self.because).map(|k| self.program.labels[k as usize].clone())
    }
    /// The node it is paused before, with the sub-VIs it is in: "a/b".
    pub fn deep(&self) -> Option<String> {
        if !self.paused() { return None }
        lock(&self.at).map(|k| self.program.ids[k as usize].clone())
    }
    pub fn paused(&self) -> bool {
        self.hold.load(Relaxed) && self.running()
    }
    /// Asked wherever a program can stand still or end.
    #[inline]
    fn may_go(&self) -> Result<(), Halt> {
        while self.hold.load(Relaxed) && !self.halt.load(Relaxed) {
            thread::sleep(Duration::from_millis(5));
        }
        if self.halt.load(Relaxed) { Err(Halt) } else { Ok(()) }
    }
    /// Seconds since the start, and of processor time used in them.
    pub fn work(&self) -> (f64, Option<f64>) {
        if let Some(t) = *lock(&self.took) {
            return t;
        }
        (self.start.elapsed().as_secs_f64(), processor_time().zip(self.cpu).map(|(a, b)| a - b))
    }
    pub fn running(&self) -> bool {
        !self.over.load(Relaxed)
    }
    pub fn failure(&self) -> Option<Failure> {
        let mut f = lock(&self.failure).clone()?;
        if let Some((id, name)) = f.node.as_ref().and_then(|id| Some((id.clone(), self.program.inside.get(id)?))) {
            f.message = format!("In “{name}”: {}", f.message);
            f.node = Some(crate::expand::seen_as(&id).into());
        }
        Some(f)
    }
    /// The last value on each output, and the nodes that ran since last asked.
    pub fn watched(&self) -> (HashMap<String, Value>, Vec<String>) {
        let seen = lock(&self.seen).iter().map(|(k, v)| (self.program.labels[*k as usize].clone(), v.clone())).collect();
        let lit = std::mem::take(&mut *lock(&self.lit)).iter().map(|k| crate::expand::seen_as(&self.program.ids[*k as usize]).into()).collect();
        (seen, lit)
    }
    /// What has set out along the wires since last asked.
    pub fn flowed(&self) -> Vec<(&str, Value)> {
        std::mem::take(&mut *lock(&self.flow)).into_iter().map(|(k, v)| (self.program.labels[k as usize].as_str(), v)).collect()
    }
    /// Shows these values on their way, and waits until they are there.
    fn film(&self, b: &Block, s: &[Value], slots: impl Iterator<Item = u32>) -> Result<(), Halt> {
        let mut flow = lock(&self.flow);
        let before = flow.len();
        for k in slots {
            let l = b.label[k as usize];
            if l != u32::MAX && self.program.wired.contains(&self.program.labels[l as usize]) && flow.len() < KEPT {
                flow.push((l, s[k as usize].clone()));
            }
        }
        let any = flow.len() > before;
        drop(flow);
        if any { self.sleep(Instant::now() + WAY) } else { Ok(()) }
    }

    fn fail(&self, node: Option<u32>, message: String) -> Halt {
        // A device that gives up because the user stopped is no failure.
        if !self.halt.load(Relaxed) {
            lock(&self.failure).get_or_insert(Failure { node: node.map(|k| self.program.ids[k as usize].clone()), message });
        }
        self.abort();
        Halt
    }

    fn block(&self, me: usize, s: &mut [Value]) -> Result<(), Halt> {
        let b = &self.program.blocks[me];
        // A diagram ends when all in it has ended, so a wait, which nothing
        // reads, only sets the earliest moment for that. This is what lets a
        // wait and a measurement in the same loop overlap.
        let mut until = None;
        let watch = self.watch.load(Relaxed);
        if watch > 0 {
            self.note(b, s, 0..s.len() as u32);
            if watch == 2 {
                // What is there from the start: constants, and what came in through the border.
                let made: std::collections::HashSet<u32> = b.steps.iter().flat_map(|t| t.out.iter().copied()).collect();
                self.film(b, s, (0..s.len() as u32).filter(|k| !made.contains(k)))?;
            }
        }
        if b.parallel {
            self.parallel(b, s, &mut until)?;
        } else if watch == 0 && !self.close.load(Relaxed) {
            for step in &b.steps {
                self.step(step, s, &mut until)?;
            }
        } else {
            for step in &b.steps {
                self.watched_step(b, step, s, &mut until)?;
            }
        }
        match until {
            Some(t) => self.sleep(t),
            None => Ok(()),
        }
    }

    fn note(&self, b: &Block, s: &[Value], slots: impl Iterator<Item = u32>) {
        let mut seen = lock(&self.seen);
        for k in slots {
            if b.label[k as usize] != u32::MAX {
                let (label, v) = (b.label[k as usize], &s[k as usize]);
                seen.insert(label, v.clone());
                if self.conditional.load(Relaxed) && lock(&self.conditions).get(&label).is_some_and(|c| c.met(v)) {
                    // The next node that is to work finds it paused.
                    *lock(&self.because) = Some(label);
                    *lock(&self.beyond) = None;
                    self.single.store(true, Relaxed);
                    self.close.store(true, Relaxed);
                }
            }
        }
    }

    fn watched_step(&self, b: &Block, st: &Step, s: &mut [Value], until: &mut Option<Instant>) -> Result<(), Halt> {
        // A conversion on a wire is no step of its own.
        if !matches!(st.op, Op::ToI32 | Op::ToDbl | Op::PortName) {
            self.look(st.node)?;
        }
        let film = self.watch.load(Relaxed) == 2 && !matches!(st.op, Op::ToI32 | Op::ToDbl | Op::PortName);
        if film {
            let mut lit = lock(&self.lit);
            if lit.len() < KEPT {
                lit.push(st.node);
            }
            drop(lit);
            if !self.program.ids[st.node as usize].contains('/') {
                self.sleep(Instant::now() + LIT)?;
            }
        }
        self.step(st, s, until)?;
        if self.watch.load(Relaxed) > 0 {
            self.note(b, s, st.out.iter().copied());
        }
        if film && self.watch.load(Relaxed) == 2 {
            self.film(b, s, st.out.iter().copied())?;
        }
        Ok(())
    }

    fn parallel(&self, b: &Block, s: &mut [Value], until: &mut Option<Instant>) -> Result<(), Halt> {
        thread::scope(|scope| {
            let (tx, rx) = mpsc::channel();
            let mut waits = b.waits.clone();
            let mut ready: BinaryHeap<Reverse<u32>> =
                (0..b.steps.len() as u32).filter(|&k| waits[k as usize] == 0).map(Reverse).collect();
            let mut busy = 0;
            loop {
                let k = if let Some(Reverse(k)) = ready.pop() {
                    let step = &b.steps[k as usize];
                    if step.heavy {
                        // It works on a copy; its outputs come back.
                        let mut own = s.to_vec();
                        let tx = tx.clone();
                        scope.spawn(move || {
                            let mut until = None;
                            let end = self.watched_step(b, step, &mut own, &mut until);
                            let _ = tx.send((k, end.map(|_| step.out.iter().map(|&o| (o, own[o as usize].clone())).collect::<Vec<_>>())));
                        });
                        busy += 1;
                        continue;
                    }
                    self.watched_step(b, step, s, until)?;
                    k
                } else if busy > 0 {
                    // Look up now and then: a thread that panics sends nothing.
                    let (k, end) = loop {
                        match rx.recv_timeout(Duration::from_millis(100)) {
                            Ok(m) => break m,
                            Err(_) if self.halt.load(Relaxed) => return Err(Halt),
                            Err(_) => {}
                        }
                    };
                    busy -= 1;
                    for (o, v) in end? {
                        s[o as usize] = v;
                    }
                    k
                } else {
                    return Ok(());
                };
                for &r in &b.next[k as usize] {
                    waits[r as usize] -= 1;
                    if waits[r as usize] == 0 {
                        ready.push(Reverse(r));
                    }
                }
            }
        })
    }

    fn turns(&self, k: u32, s: &mut [Value]) -> Result<(), Halt> {
        self.panel.going(k, true);
        let end = self.turn_by_turn(k, s);
        self.panel.going(k, false);
        end
    }
    fn turn_by_turn(&self, k: u32, s: &mut [Value]) -> Result<(), Halt> {
        let l = &self.program.loops[k as usize];
        let mut inner = lock(&self.slots[l.body]);
        let t = &mut inner[..];
        let mut count = l.n.map(|n| s[n as usize].int().max(0) as u64);
        for e in &l.enter {
            let v = &s[e.from as usize];
            if !e.index {
                t[e.to as usize] = v.clone();
            } else if l.counted {
                count = Some(count.unwrap_or(u64::MAX).min(v.len() as u64));
            }
        }
        let count = count.unwrap_or(u64::MAX);
        if l.counted {
            t[l.n_inside as usize] = Value::Int(count.min(i32::MAX as u64) as i32);
        }
        for (q, h) in l.shifts.iter().enumerate() {
            t[h.get as usize] = match h.init {
                Some(i) => s[i as usize].clone(),
                None => lock(&self.kept[k as usize])[q].clone(),
            };
        }
        let mut gathered: Vec<Gather> = l.leave.iter().map(|e| Gather::new(e, count)).collect();
        let mut held: Vec<Value> = Vec::with_capacity(l.shifts.len());
        let mut i = 0u64;
        while !l.counted || i < count {
            self.may_go()?;
            t[l.i as usize] = Value::Int(i as i32);
            for e in l.enter.iter().filter(|e| e.index) {
                t[e.to as usize] = s[e.from as usize].item(i as usize).unwrap_or_else(|| e.blank.clone());
            }
            self.block(l.body, t)?;
            for (e, g) in l.leave.iter().zip(&mut gathered) {
                if e.when.is_none_or(|w| t[w as usize].flag()) {
                    g.add(&t[e.from as usize]);
                }
            }
            // All right sides are read before any left side changes: one
            // register may feed another.
            held.extend(l.shifts.iter().map(|h| t[h.put as usize].clone()));
            for (h, v) in l.shifts.iter().zip(held.drain(..)) {
                t[h.get as usize] = v;
            }
            i += 1;
            self.panel.set_turns(k, i);
            if !l.counted && t[l.stop as usize].flag() != l.go_on {
                break;
            }
        }
        for (e, g) in l.leave.iter().zip(gathered) {
            s[e.to as usize] = match g {
                Gather::Last if i == 0 => e.blank.clone(),
                Gather::Last => t[e.from as usize].clone(),
                Gather::Kept(v) => v,
                Gather::Nums(v) | Gather::JoinNums(v) => Value::nums(v),
                Gather::Items(v) | Gather::Join(v) => Value::array(&e.ty, v),
            };
        }
        for (q, h) in l.shifts.iter().enumerate() {
            if let Some(out) = h.out {
                s[out as usize] = t[h.get as usize].clone();
            }
            if h.init.is_none() {
                lock(&self.kept[k as usize])[q] = t[h.get as usize].clone();
            }
        }
        Ok(())
    }

    fn frame(&self, f: &Frame, s: &mut [Value]) -> Result<(), Halt> {
        let mut t = lock(&self.slots[f.body]);
        for &(from, to) in &f.enter {
            t[to as usize] = s[from as usize].clone();
        }
        self.block(f.body, &mut t)?;
        for &(from, to) in &f.leave {
            s[to as usize] = t[from as usize].clone();
        }
        Ok(())
    }

    /// An event structure: waits for the first thing that one of its frames
    /// is for. What happens while it is busy waits in the queue.
    fn await_event(&self, c: &Case, w: &Waits, s: &mut [Value]) -> Result<(), Halt> {
        let (queue, bell) = &self.events[w.queue as usize];
        let limit = s[w.timeout as usize].int();
        let end = (limit >= 0).then(|| Instant::now() + Duration::from_millis(limit as u64));
        let e = loop {
            self.may_go()?;
            let mut q = lock(queue);
            if let Some(e) = q.pop_front() {
                break Some(e);
            }
            // Now and then it looks whether the program is to stop.
            let left = end.map_or(Duration::MAX, |t| t.saturating_duration_since(Instant::now()));
            if left.is_zero() {
                break None;
            }
            drop(bell.wait_timeout(q, left.min(Duration::from_millis(20))));
        };
        let k = e.as_ref().map_or(w.on_timeout.unwrap_or(0), |e| e.frame);
        let f = &c.frames[k];
        let tells = e.map_or_else(|| vec![("time".to_string(), Value::Num(self.start.elapsed().as_secs_f64()))], |e| e.tells);
        {
            let mut t = lock(&self.slots[f.body]);
            for (name, v) in tells {
                if let Some((_, slot)) = w.gives[k].iter().find(|g| g.0 == name) {
                    t[*slot as usize] = v;
                }
            }
        }
        self.frame(f, s)
    }

    fn case(&self, c: &Case, s: &mut [Value]) -> Result<(), Halt> {
        if let Some(w) = &c.waits {
            return self.await_event(c, w, s);
        }
        if c.all {
            for (slot, first, blank) in &c.carry {
                s[*slot as usize] = first.map_or_else(|| blank.clone(), |f| s[f as usize].clone());
            }
            return c.frames.iter().try_for_each(|f| {
                self.may_go()?;
                self.frame(f, s)
            });
        }
        let v = &s[c.pick as usize];
        let hit = |m: &Match| match (m, v) {
            (Match::Bool(a), Value::Bool(b)) => a == b,
            (Match::Int(a, b), Value::Int(v)) => (a..=b).contains(&v),
            (Match::Text(a), Value::Str(b)) => a == b.as_str(),
            (Match::Error(a), Value::Err(e)) => *a == e.is_some(),
            _ => false,
        };
        let f = &c.frames[c.frames.iter().position(|f| f.when.iter().any(hit)).unwrap_or(c.default)];
        self.frame(f, s)
    }

    fn sleep(&self, until: Instant) -> Result<(), Halt> {
        loop {
            self.may_go()?;
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(());
            }
            thread::sleep(left.min(Duration::from_millis(20)));
        }
    }

    #[inline]
    fn step(&self, st: &Step, s: &mut [Value], until: &mut Option<Instant>) -> Result<(), Halt> {
        let v = |k: usize| &s[st.ins[k] as usize];
        let out = match st.op {
            Op::Fun(f) => {
                // Single numbers, by far the most common, take a short way.
                if let (2, Some(Value::Num(a)), Some(Value::Num(b))) = (st.ins.len(), st.ins.first().map(|&k| &s[k as usize]), st.ins.last().map(|&k| &s[k as usize])) {
                    let (a, b) = (*a, *b);
                    let quick = match f {
                        Fun::Add => Value::Num(a + b),
                        Fun::Sub => Value::Num(a - b),
                        Fun::Mul => Value::Num(a * b),
                        Fun::Div => Value::Num(a / b),
                        Fun::Gt => Value::Bool(a > b),
                        Fun::Lt => Value::Bool(a < b),
                        Fun::Ge => Value::Bool(a >= b),
                        Fun::Le => Value::Bool(a <= b),
                        Fun::Eq => Value::Bool(a == b),
                        Fun::Ne => Value::Bool(a != b),
                        _ => return self.function(f, st, s),
                    };
                    s[st.out[0] as usize] = quick;
                    return Ok(());
                }
                return self.function(f, st, s);
            }
            Op::ToDbl => v(0).to_dbl(),
            Op::ToI32 => v(0).to_i32(),
            Op::ToCpx => v(0).to_cpx(),
            Op::PortName => match v(0) {
                Value::Dev(k) => Value::text(lock(&self.names).iter().find(|q| q.1 == *k).map_or("", |q| &q.0).to_string()),
                name => name.clone(),
            },
            Op::Time => Value::Num(self.start.elapsed().as_secs_f64()),
            Op::Tick => Value::Int(self.start.elapsed().as_millis() as i32),
            Op::ReadNum(k) => Value::Num(self.panel.num(k)),
            Op::ReadInt(k) => Value::Num(self.panel.num(k)).to_i32(),
            Op::ReadBool(k) => Value::Bool(self.panel.flag(k)),
            Op::Latch(k) => Value::Bool(self.panel.latch(k)),
            Op::ReadVal(k) => self.panel.val(k),
            Op::CursorGet(l, g, k, f) => crate::looks::cursor_read(&self.panel, l, g, k as i32, f),
            Op::CursorSet(l, g, k, f) => {
                crate::looks::cursor_write(&self.panel, l, g, k as i32, f, v(0).num());
                return Ok(());
            }
            Op::ShowNum(k) => {
                self.panel.set_num(k, v(0).num());
                return Ok(());
            }
            Op::ShowBool(k) => {
                self.panel.set_flag(k, v(0).flag());
                return Ok(());
            }
            Op::ShowVal(k) => {
                self.panel.set_val(k, v(0).clone());
                return Ok(());
            }
            Op::Chart(k) => {
                self.panel.plot(k, v(0));
                return Ok(());
            }
            Op::Wait | Op::Metronome => {
                let ms = v(0).int().max(0) as u64;
                let t = if st.op == Op::Wait {
                    Instant::now() + Duration::from_millis(ms)
                } else if ms == 0 {
                    return Ok(());
                } else {
                    let every = ms as u128 * 1_000_000;
                    self.start + Duration::from_nanos(((self.start.elapsed().as_nanos() / every + 1) * every) as u64)
                };
                *until = Some(until.map_or(t, |u| u.max(t)));
                return Ok(());
            }
            Op::Send => {
                self.happened("user", v(0).str(), vec![("value".into(), Value::Num(v(1).num())), ("text".into(), v(2).clone())]);
                v(3).clone()
            }
            Op::Script(k) => {
                let x: Vec<&Value> = st.ins.iter().map(|&i| &s[i as usize]).collect();
                let got = self.program.scripts[k as usize].run(&x, &self.halt).map_err(|e| self.fail(Some(st.node), e))?;
                for (o, v) in st.out.iter().zip(got) { s[*o as usize] = v }
                return Ok(());
            }
            Op::Recall(k) => {
                let mut held = lock(&self.held[k as usize]);
                if held.len() == self.program.delays[k as usize] { held.pop_front().unwrap() } else { v(0).clone() }
            }
            Op::Elapsed(k) => {
                let now = self.start.elapsed().as_secs_f64();
                let mut held = lock(&self.held[k as usize]);
                let from = held.pop_front().filter(|_| !v(1).flag()).map_or(now, |v| v.num());
                let (gone, over) = (now - from, now - from >= v(0).num());
                held.push_back(Value::Num(if over && v(2).flag() { now } else { from }));
                s[st.out[0] as usize] = Value::Num(gone);
                s[st.out[1] as usize] = Value::Bool(over);
                return Ok(());
            }
            Op::Point(kind, k) => {
                let x: Vec<&Value> = st.ins.iter().map(|&i| &s[i as usize]).collect();
                let got = crate::extras::point(kind, &x, &mut lock(&self.held[k as usize]), self.start.elapsed().as_secs_f64());
                for (o, v) in st.out.iter().zip(got) { s[*o as usize] = v }
                return Ok(());
            }
            Op::End => {
                if !v(0).flag() { return Ok(()) }
                self.abort();
                return Err(Halt);
            }
            Op::Look(k) => lock(&self.held[k as usize]).back().cloned().unwrap_or_else(|| st.blank[0].clone()),
            Op::Put(k) => {
                *lock(&self.held[k as usize]) = VecDeque::from([v(0).clone()]);
                return Ok(());
            }
            Op::Hold(a, own) => {
                let at = st.ins[0] as usize;
                // What a wire is looked at must stay on it.
                let whole = if own && self.watch.load(Relaxed) == 0 { s[st.out[0] as usize] = Value::Empty; std::mem::take(&mut s[at]) } else { s[at].clone() };
                let x: Vec<Value> = st.ins[1..].iter().map(|&i| s[i as usize].clone()).collect();
                let got = a.act(whole, &x);
                for (k, (o, v)) in st.out.iter().zip(got).enumerate() { s[*o as usize] = if v == Value::Empty { st.blank[k].clone() } else { v } }
                return Ok(());
            }
            Op::Keep(k) => {
                lock(&self.held[k as usize]).push_back(v(0).clone());
                return Ok(());
            }
            Op::Loop(k) => return self.turns(k, s),
            Op::Case(k) => return self.case(&self.program.cases[k as usize], s),
            Op::Dev(d) => return self.device_step(d, st, s),
        };
        s[st.out[0] as usize] = out;
        Ok(())
    }

    fn function(&self, f: Fun, st: &Step, s: &mut [Value]) -> Result<(), Halt> {
        let mut out = [const { Value::Empty }; 4];
        let mut many;
        let out = if st.out.len() <= 4 { &mut out[..st.out.len()] } else { many = vec![Value::Empty; st.out.len()]; &mut many[..] };
        let few: [&Value; 4];
        let more: Vec<&Value>;
        let x: &[&Value] = if st.ins.len() <= 4 {
            few = std::array::from_fn(|k| st.ins.get(k).map_or(&Value::Empty, |&i| &s[i as usize]));
            &few[..st.ins.len()]
        } else {
            more = st.ins.iter().map(|&i| &s[i as usize]).collect();
            &more
        };
        if let Fun::More(t, k) = f {
            ops::more(t, k, x, out).map_err(|e| self.fail(Some(st.node), e))?;
            // What is not there, or an array of nothing, is the blank of its type.
            for (o, b) in out.iter_mut().zip(&st.blank) { if matches!(o, Value::Empty) || matches!(o, Value::List(v) if v.is_empty()) { *o = b.clone() } }
        } else {
            ops::apply(f, x, &st.blank, out);
        }
        for (o, v) in st.out.iter().zip(out) {
            s[*o as usize] = std::mem::replace(v, Value::Empty);
        }
        Ok(())
    }

    /// Devices have "error in" last among their inputs and "error out" last
    /// among their outputs. An error that comes in is passed on and nothing
    /// is done. One that arises stops the program unless a wire takes it on.
    fn device_step(&self, d: Dev, st: &Step, s: &mut [Value]) -> Result<(), Halt> {
        let (last, given) = st.ins.split_last().unwrap();
        let mut error = s[*last as usize].clone();
        let mut got = vec![];
        if matches!(error, Value::Err(None)) {
            let args: Vec<Value> = given.iter().map(|&i| s[i as usize].clone()).collect();
            match self.device(d, &args) {
                Ok(v) => got = v,
                Err(message) => {
                    if !st.caught {
                        return Err(self.fail(Some(st.node), message));
                    }
                    if self.halt.load(Relaxed) {
                        return Err(Halt);
                    }
                    error = Value::Err(Some(Arc::new(Fault { node: st.node, message })));
                }
            }
        }
        let (end, outs) = st.out.split_last().unwrap();
        // The others pass their connection on as the first output.
        let opens = matches!(d, Dev::Daq(d) if d.opens()) || matches!(d, Dev::Visa(v) if v.opens()) || matches!(d, Dev::Queue(a, _) if a.opens()) || matches!(d, Dev::Http(_) | Dev::Dll(_)) || matches!(d, Dev::SerialOpen(_) | Dev::BoardOpen(_) | Dev::Camera(_) | Dev::CameraClose | Dev::FileWrite | Dev::FileRead | Dev::FileRow | Dev::FileTable | Dev::FileVamas | Dev::File(_) | Dev::Ask(_) | Dev::Python(_) | Dev::Exec);
        let mut got = got.into_iter();
        for (q, &o) in outs.iter().enumerate() {
            s[o as usize] = if q == 0 && !opens { s[given[0] as usize].clone() } else { got.next().filter(|v| *v != Value::Empty).unwrap_or_else(|| st.blank[q].clone()) };
        }
        s[*end as usize] = error;
        Ok(())
    }

    /// Puts a question to the Front Panel and waits for the answer. One at a time.
    fn ask(&self, kind: &str, x: &[Value]) -> Result<Vec<Value>, String> {
        let words = |from: usize| x[from..].iter().map(|v| json!(v.str())).collect::<Vec<_>>();
        let what = ["open", "save", "folder"][x.get(1).map_or(0, |v| v.int()).clamp(0, 2) as usize];
        let q = match kind {
            "dlg_message" => json!({"buttons": words(1)}),
            "dlg_choice" | "dlg_three" => json!({"buttons": words(1)}),
            "dlg_text" => json!({"value": x[1].str()}),
            "dlg_values" => json!({"value": x[1].to_json(), "type": x[2].str()}),
            _ => json!({"what": what, "value": x[2].str(), "kinds": x[3].str()}),
        };
        let id = self.asked.fetch_add(1, Relaxed) + 1;
        let mut q = Some(json!({"id": id, "kind": kind, "message": x[0].str(), "q": q}));
        let said = loop {
            if self.halt.load(Relaxed) {
                lock(&self.question).take_if(|q| q.0["id"] == id);
                return Err("The program was stopped.".into());
            }
            {
                let mut now = lock(&self.question);
                if now.is_none() && let Some(q) = q.take() {
                    *now = Some((q, None));
                }
                if let Some((_, said)) = now.take_if(|q| q.0["id"] == id && q.1.is_some()) {
                    break said.unwrap();
                }
            }
            thread::sleep(Duration::from_millis(5));
        };
        let gone = said.is_null();
        Ok(match kind {
            "dlg_message" => vec![],
            "dlg_choice" => vec![Value::Bool(said == 0)],
            "dlg_three" => vec![Value::Int(said.as_i64().unwrap_or(2) as i32)],
            "dlg_values" => vec![if gone { x[1].clone() } else { crate::clusters::from_json(&Type::parse(x[2].str()).ok_or("These values cannot be asked for.")?, &said, &x[1]) }, Value::Bool(gone)],
            "dlg_text" => vec![Value::text(said.as_str().unwrap_or(x[1].str())), Value::Bool(gone)],
            _ => vec![Value::text(said.as_str().unwrap_or("")), Value::Bool(gone)],
        })
    }
    /// What the program asks at the moment.
    pub fn question(&self) -> Option<Json> {
        lock(&self.question).as_ref().filter(|q| q.1.is_none()).map(|q| q.0.clone())
    }
    /// null: the question was put away.
    pub fn reply(&self, id: u64, value: Json) {
        if let Some(q) = lock(&self.question).as_mut().filter(|q| q.0["id"] == id) {
            q.1.get_or_insert(value);
        }
    }

    /// Each node has a Python of its own, for as long as the program runs.
    fn python(&self, k: u32, x: &[Value]) -> Result<Vec<Value>, String> {
        let own = lock(&self.pythons).entry(k).or_default().clone();
        let mut own = lock(&own);
        if own.is_none() { *own = Some(Python::start(&self.program.pythons[k as usize].python, &self.halt)?) }
        let got = own.as_mut().unwrap().run(&self.program.pythons[k as usize], x, &self.halt);
        // One that was stopped in the middle, or ended, is of no more use.
        if got.as_ref().is_err_and(|e| e.starts_with("Python ended") || self.halt.load(Relaxed)) { *own = None }
        got
    }

    /// Waits for somebody to connect.
    fn listen(&self, port: u16, ms: i32) -> Result<(std::net::TcpStream, String), String> {
        let l = std::net::TcpListener::bind(("0.0.0.0", port)).map_err(|e| format!("Could not listen at port {port}: {e}."))?;
        l.set_nonblocking(true).map_err(|e| e.to_string())?;
        let end = Instant::now() + Duration::from_millis(ms.max(0) as u64);
        loop {
            if let Ok((s, from)) = l.accept() {
                s.set_nonblocking(false).map_err(|e| e.to_string())?;
                let _ = s.set_nodelay(true);
                return Ok((s, from.ip().to_string()));
            }
            if self.halt.load(Relaxed) { return Err("The program was stopped.".into()) }
            if Instant::now() > end { return Err(format!("Timeout: nobody connected within {ms} ms.")) }
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Opens a serial port. One that is open already is set up anew, and
    /// stays the same connection.
    fn serial(&self, set: &crate::serial::Settings, baud: i32) -> Result<u32, String> {
        let known = lock(&self.names).iter().find(|q| q.0 == set.port && q.0 != crate::serial::LOOPBACK).map(|q| q.1);
        let slot = match known {
            Some(k) => { let s = lock(&self.devices)[k as usize].clone(); *lock(&s) = None; Some((k, s)) }
            None => None,
        };
        let new = Line::open(set, baud);
        if let Some((k, slot)) = slot {
            match new {
                Ok(l) => { *lock(&slot) = Some(Device::Serial(l)); return Ok(k) }
                Err(e) => { lock(&self.names).retain(|q| q.1 != k); return Err(e) }
            }
        }
        let mut all = lock(&self.devices);
        all.push(Arc::new(Mutex::new(Some(Device::Serial(new?)))));
        let k = all.len() as u32 - 1;
        lock(&self.names).push((set.port.clone(), k));
        Ok(k)
    }

    fn device(&self, d: Dev, x: &[Value]) -> Result<Vec<Value>, String> {
        match d {
            Dev::FileWrite => return file::write(x[0].str(), x[1].str(), x[2].flag()).map(|_| vec![]),
            Dev::FileRead => return Ok(vec![Value::text(file::read(x[0].str())?)]),
            Dev::FileRow => return file::row(x[0].str(), &x[1].floats(), x[2].str()).map(|_| vec![]),
            Dev::FileTable => return Ok(vec![file::table(x[0].str())?]),
            Dev::File(k) => return crate::files::ALL[k as usize].1(x),
            Dev::Camera(k) => return self.camera.take(k, x, &self.halt),
            Dev::CameraClose => { self.camera.close(); return Ok(vec![]) }
            Dev::Queue(a, node) => return crate::queue::act(a, node, x, &self.queues, &self.halt),
            Dev::Http(post) => return crate::extras::http(post, x, &self.halt),
            Dev::Exec => return crate::outside::exec(x, &self.halt),
            Dev::Dll(k) => return self.program.calls[k as usize].run(x),
            Dev::Python(k) => return self.python(k, x),
            Dev::Ask(k) => return self.ask(ASKS[k as usize], x),
            Dev::FileVamas => return file::vamas(x[0].str(), x[1].int() == 0),
            _ => {}
        }
        let port = |k: u32| &self.program.ports[k as usize];
        let mut who = None;
        let new = match d {
            Dev::SerialOpen(p) => {
                let mut set = port(p).clone();
                if !x[1].str().is_empty() { set.port = crate::serial::plain(x[1].str()) }
                return self.serial(&set, x[0].int()).map(|k| vec![Value::Dev(k)]);
            }
            Dev::Daq(d) if d.opens() => Some(Device::Task(crate::daq::Task::open(d, x)?)),
            Dev::Visa(Visa::Open) => {
                let name = crate::serial::plain(x[0].str());
                if name.is_empty() { return Err("Say which instrument, for example TCPIP::192.168.0.5::INSTR, or SimInstrument without any.".into()) }
                return self.serial(&crate::serial::Settings::named(&name), 9600).map(|k| vec![Value::Dev(k)]);
            }
            Dev::Visa(Visa::Find) => {
                let mut all = crate::serial::ports();
                all.extend(crate::visa::find(Duration::from_secs_f64(x[0].num().clamp(0.0, 30.0))));
                return Ok(vec![Value::array(&Type::Str, all.into_iter().map(Value::text).collect())]);
            }
            Dev::Visa(Visa::TcpOpen) => {
                let port = port_number(x[1].int())?;
                Some(Device::Serial(Line::linked(Box::new(crate::visa::Socket(crate::visa::connect(x[0].str(), port, Duration::from_millis(x[2].int().max(1) as u64))?)))))
            }
            Dev::Visa(Visa::TcpListen) => {
                let (s, from) = self.listen(port_number(x[0].int())?, x[1].int())?;
                who = Some(from);
                Some(Device::Serial(Line::linked(Box::new(crate::visa::Socket(s)))))
            }
            Dev::Visa(Visa::UdpOpen) => {
                let s = std::net::UdpSocket::bind(("0.0.0.0", port_number(x[0].int())?)).map_err(|e| format!("Could not open UDP port {}: {e}.", x[0].int()))?;
                let _ = s.set_broadcast(true);
                Some(Device::Udp(s))
            }
            Dev::BoardOpen(p) => Some(Device::Board(board::open(&port(p).port, &self.halt)?)),
            _ => None,
        };
        if let Some(new) = new {
            let mut all = lock(&self.devices);
            all.push(Arc::new(Mutex::new(Some(new))));
            return Ok(std::iter::once(Value::Dev(all.len() as u32 - 1)).chain(who.map(Value::text)).collect());
        }
        let k = match &x[0] {
            Value::Dev(k) => *k,
            // By its name: the one that is open, or it is opened now, as VISA does it.
            Value::Str(_) => {
                let name = crate::serial::plain(x[0].str());
                let known = lock(&self.names).iter().rev().find(|q| q.0 == name).map(|q| q.1);
                match known {
                    Some(k) => k,
                    None if d == Dev::Close => return Ok(vec![]),
                    None => self.serial(&crate::serial::Settings::named(&name), 9600)?,
                }
            }
            _ => return Err(if matches!(d, Dev::Daq(_)) { "There is no task here: it was not made." } else { "Nothing is connected here: the port was not opened." }.into()),
        };
        let slot = lock(&self.devices)[k as usize].clone();
        let mut slot = lock(&slot);
        if d == Dev::Daq(crate::daq::Daq::Clear) {
            *slot = None;
            return Ok(vec![]);
        }
        if d == Dev::Close {
            *slot = None;
            lock(&self.names).retain(|q| q.1 != k);
            return Ok(vec![]);
        }
        match slot.as_mut().ok_or("This connection was already closed.")? {
            Device::Task(t) => match d {
                Dev::Daq(d) => t.call(d, x, &self.halt),
                _ => Err("This is a DAQmx task.".into()),
            },
            Device::Udp(s) => match d {
                Dev::Visa(Visa::UdpWrite) => s.send_to(&ops::bytes(x[1].str()), (x[2].str().trim(), port_number(x[3].int())?)).map(|_| vec![]).map_err(|e| format!("The datagram was not sent: {e}.")),
                Dev::Visa(Visa::UdpRead) => {
                    let (end, mut b) = (Instant::now() + Duration::from_millis(x[1].int().max(0) as u64), vec![0; 65536]);
                    s.set_read_timeout(Some(Duration::from_millis(20))).map_err(|e| e.to_string())?;
                    loop {
                        match s.recv_from(&mut b) {
                            Ok((n, from)) => break Ok(vec![Value::text(b[..n].iter().map(|b| *b as char).collect::<String>()), Value::text(from.ip().to_string()), Value::Int(from.port() as i32)]),
                            // Windows tells here that an earlier datagram found nobody.
                            Err(e) if matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted | std::io::ErrorKind::ConnectionReset) => {}
                            Err(e) => break Err(format!("UDP: {e}.")),
                        }
                        if Instant::now() > end || self.halt.load(Relaxed) { break Err(format!("Timeout: no datagram arrived within {} ms.", x[1].int())) }
                    }
                }
                _ => Err("This is a UDP socket: use UDP Write and UDP Read.".into()),
            },
            Device::Serial(l) => Ok(match d {
                Dev::Visa(v) => {
                    let halt = &self.halt;
                    match v {
                        Visa::Query => vec![Value::text(l.answer(x[1].str(), x[2].int(), halt)?)],
                        Visa::Numbers => vec![Value::nums(crate::visa::numbers(&l.answer(x[1].str(), x[2].int(), halt)?))],
                        Visa::Block => vec![Value::nums(crate::visa::decode(&l.block(x[1].str(), x[3].int(), halt)?, x[2].int()))],
                        Visa::Command => {
                            let c = x[1].str();
                            l.write(&if c.ends_with('\n') { c.to_string() } else { format!("{c}\n") }, halt)?;
                            if x[2].flag() {
                                let said = l.answer("SYST:ERR?", 5000, halt)?;
                                if crate::visa::numbers(&said).first().is_none_or(|n| *n != 0.0) { return Err(format!("The instrument says to “{}”: {said}", c.trim())) }
                            }
                            vec![]
                        }
                        Visa::Status => vec![Value::Int(l.link()?.status()? as i32)],
                        Visa::Clear => { l.link()?.clear()?; l.flush()?; vec![] }
                        Visa::Trigger => { l.link()?.trigger()?; vec![] }
                        Visa::ModbusRead => vec![Value::nums(l.modbus_read(x[1].int(), x[2].int(), x[3].int(), x[4].int(), x[5].int(), x[6].flag(), x[7].int(), halt)?)],
                        Visa::ModbusWrite => { l.modbus_write(x[1].int(), x[2].int() == 0, x[3].int(), &x[4].floats(), x[5].int(), x[6].flag(), x[7].int(), halt)?; vec![] }
                        _ => return Err("This is no UDP socket.".into()),
                    }
                }
                Dev::SerialWrite => vec![Value::Int(l.write(x[1].str(), &self.halt)? as i32)],
                Dev::SerialRead => {
                    let t = l.read(x[1].int(), x[2].int(), x[3].flag(), &self.halt)?;
                    let n = t.chars().count() as i32;
                    vec![Value::text(t), Value::Int(n)]
                }
                Dev::SerialReadLine => vec![Value::text(l.read_line(x[1].str(), x[2].int(), &self.halt)?)],
                Dev::SerialWaiting => vec![Value::Int(l.waiting()? as i32)],
                _ => {
                    l.flush()?;
                    vec![]
                }
            }),
            Device::Board(b) => {
                let pin = || u8::try_from(x[1].int()).map_err(|_| format!("{} is not a pin number.", x[1].int()));
                let amount = |what: &str| if x[2].num().is_nan() { Err(format!("The {what} is not a number.")) } else { Ok(x[2].num()) };
                Ok(match d {
                    Dev::AnalogRead => vec![Value::Num(b.analog_read(pin()?)?)],
                    Dev::AnalogMany => vec![Value::nums((0..pin()?).map(|p| b.analog_read(p)).collect::<Result<_, _>>()?)],
                    Dev::DigitalRead => vec![Value::Bool(b.digital_read(pin()?, x[2].flag())?)],
                    Dev::Pulse => vec![Value::Num(b.pulse(None, pin()?, x[2].flag())?)],
                    Dev::Distance => {
                        let echo = u8::try_from(x[2].int()).map_err(|_| format!("{} is not a pin number.", x[2].int()))?;
                        let us = b.pulse(Some(pin()?), echo, true)?;
                        vec![Value::Num(if us > 0.0 { us * board::CM_PER_US } else { f64::NAN })]
                    }
                    Dev::Count => vec![Value::Int(b.count(pin()?)? as i32)],
                    Dev::I2cScan => {
                        // The other addresses are reserved.
                        let mut found = vec![];
                        for a in 8..120 {
                            if b.i2c(a, &[], 0)?.is_some() {
                                found.push(a as i32);
                            }
                        }
                        vec![Value::Ints(Arc::new(found))]
                    }
                    Dev::I2cRead | Dev::I2cWrite => {
                        let small = |v: i32, what: &str, most: i32| if (0..=most).contains(&v) { Ok(v as u8) } else { Err(format!("The {what} is {v}; it goes from 0 to {most}.")) };
                        let address = small(x[1].int(), "I²C address", 127)?;
                        let mut write = vec![small(x[2].int(), "register", 255)?];
                        let mut read = 0;
                        if d == Dev::I2cRead {
                            read = small(x[3].int(), "number of bytes", 15)?;
                        } else {
                            for v in x[3].floats().iter() {
                                write.push(small(*v as i32, "byte", 255)?);
                            }
                            if write.len() > 14 {
                                return Err("At most 13 bytes can be written at once.".into());
                            }
                        }
                        let got = b.i2c(address, &write, read)?.ok_or_else(|| format!("No I²C device answers at address {address}. Check its wiring, or look with I²C Find Devices."))?;
                        if got.len() < read as usize {
                            return Err(format!("The I²C device at {address} sent {} bytes instead of {read}.", got.len()));
                        }
                        if d == Dev::I2cRead { vec![Value::Ints(Arc::new(got.iter().map(|&b| b as i32).collect()))] } else { vec![] }
                    }
                    Dev::Command => {
                        let byte = |v: i32, what: &str| u8::try_from(v).map_err(|_| format!("The {what} is {v}; it goes from 0 to 255."));
                        let data = x[2].floats().iter().map(|v| byte(*v as i32, "byte")).collect::<Result<Vec<_>, _>>()?;
                        let got = b.command(byte(x[1].int(), "command")?, &data)?;
                        vec![Value::Ints(Arc::new(got.iter().map(|&b| b as i32).collect()))]
                    }
                    Dev::Spi => {
                        let device = u8::try_from(x[1].int()).ok().filter(|d| *d < 2).ok_or_else(|| format!("There is no SPI device {}: they are 0 and 1.", x[1].int()))?;
                        let bytes = x[2].floats().iter().map(|v| u8::try_from(*v as i32).map_err(|_| format!("A byte is {v}; it goes from 0 to 255."))).collect::<Result<Vec<_>, _>>()?;
                        vec![Value::Ints(Arc::new(b.spi(device, &bytes)?.iter().map(|&b| b as i32).collect()))]
                    }
                    Dev::Thermometers => vec![Value::nums(b.thermometers()?)],
                    Dev::Health => b.health()?.map(Value::Num).to_vec(),
                    Dev::Info => {
                        let (analog, digital, step) = b.info();
                        vec![Value::Int(analog as i32), Value::Int(digital as i32), Value::Num(step)]
                    }
                    Dev::StreamStart => vec![Value::Num(b.stream_start(pin()?, x[2].num())?)],
                    Dev::StreamRead => vec![Value::nums(b.stream_read(x[1].int().max(0) as usize, &self.halt)?)],
                    _ => {
                        match d {
                            Dev::DigitalWrite => b.digital_write(pin()?, x[2].flag())?,
                            Dev::Pwm => b.pwm(pin()?, (amount("duty")? / 100.0).clamp(0.0, 1.0))?,
                            Dev::Servo => b.servo(pin()?, amount("angle")?)?,
                            Dev::Tone => b.tone(pin()?, amount("frequency")?)?,
                            _ => b.stream_stop()?,
                        }
                        vec![]
                    }
                })
            }
        }
    }
}

/// An output tunnel at work.
enum Gather {
    Last,
    /// The last of those that count.
    Kept(Value),
    Nums(Vec<f64>),
    Items(Vec<Value>),
    JoinNums(Vec<f64>),
    Join(Vec<Value>),
}

impl Gather {
    fn new(e: &Tunnelled, count: u64) -> Gather {
        let room = count.min(1 << 16) as usize;
        match (e.index, &e.ty) {
            _ if e.join && e.ty == Type::Dbl => Gather::JoinNums(vec![]),
            _ if e.join => Gather::Join(vec![]),
            (false, _) if e.when.is_some() => Gather::Kept(e.blank.clone()),
            (false, _) => Gather::Last,
            (true, Type::Dbl) => Gather::Nums(Vec::with_capacity(if count == u64::MAX { 0 } else { room })),
            _ => Gather::Items(vec![]),
        }
    }
    #[inline]
    fn add(&mut self, v: &Value) {
        match self {
            Gather::Last => {}
            Gather::Kept(k) => *k = v.clone(),
            Gather::JoinNums(n) => n.extend_from_slice(&v.floats()),
            Gather::Join(l) => l.extend(v.items()),
            Gather::Nums(n) => n.push(v.num()),
            Gather::Items(l) => l.push(v.clone()),
        }
    }
}
fn port_number(v: i32) -> Result<u16, String> {
    u16::try_from(v).map_err(|_| format!("{v} is not a port number: they go from 0 to 65535."))
}

/// A value on a wire that pauses the program.
struct Condition { op: String, value: Json }
impl Condition {
    fn met(&self, v: &Value) -> bool {
        let n = match v { Value::Num(v) => Some(*v), Value::Int(v) => Some(*v as f64), _ => None };
        let want = self.value.as_f64().unwrap_or(f64::NAN);
        match self.op.as_str() {
            "gt" => n.is_some_and(|n| n > want),
            "lt" => n.is_some_and(|n| n < want),
            "eq" => n.is_some_and(|n| n == want),
            "nan" => n.is_some_and(f64::is_nan),
            "true" => matches!(v, Value::Bool(true)),
            "false" => matches!(v, Value::Bool(false)),
            "has" => matches!(v, Value::Str(_)) && self.value.as_str().is_some_and(|t| !t.is_empty() && v.str().contains(t)),
            "error" => matches!(v, Value::Err(Some(_))),
            _ => false,
        }
    }
}
