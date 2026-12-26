//! What the running program and the front panel share: the controls' values,
//! the indicators' last values and the charts' histories.
use crate::value::Value;
use serde::Serialize;
use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard};

#[derive(Debug, Default)]
pub struct PanelSpec {
    pub nums: Vec<(String, f64)>,
    pub flags: Vec<(String, bool)>,
    /// The last says that it is a graph, to be drawn rather than listed.
    pub vals: Vec<(String, Value, bool)>,
    /// The types of the array controls.
    pub lists: Vec<(String, crate::value::Type)>,
    pub charts: Vec<(String, usize)>,
    pub loops: Vec<String>,
}

impl PanelSpec {
    pub fn num(&mut self, id: &str, v: f64) -> u32 {
        self.nums.push((id.into(), v));
        self.nums.len() as u32 - 1
    }
    pub fn flag(&mut self, id: &str, v: bool) -> u32 {
        self.flags.push((id.into(), v));
        self.flags.len() as u32 - 1
    }
    pub fn val(&mut self, id: &str, v: Value, graph: bool) -> u32 {
        self.vals.push((id.into(), v, graph));
        self.vals.len() as u32 - 1
    }
    pub fn chart(&mut self, id: &str, history: f64) -> u32 {
        self.charts.push((id.into(), history.clamp(2.0, 5_000_000.0) as usize));
        self.charts.len() as u32 - 1
    }
}

pub struct Panel {
    nums: Vec<AtomicU64>,
    flags: Vec<AtomicBool>,
    vals: Vec<Mutex<Value>>,
    charts: Vec<Mutex<Chart>>,
    loops: Vec<AtomicU64>,
}

pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Panel {
    pub fn new(s: &PanelSpec) -> Panel {
        Panel {
            nums: s.nums.iter().map(|n| AtomicU64::new(n.1.to_bits())).collect(),
            flags: s.flags.iter().map(|n| AtomicBool::new(n.1)).collect(),
            vals: s.vals.iter().map(|n| Mutex::new(n.1.clone())).collect(),
            charts: s.charts.iter().map(|c| Mutex::new(Chart { plots: vec![], room: c.1, total: 0 })).collect(),
            loops: s.loops.iter().map(|_| AtomicU64::new(0)).collect(),
        }
    }
    pub fn num(&self, k: u32) -> f64 {
        f64::from_bits(self.nums[k as usize].load(Relaxed))
    }
    pub fn set_num(&self, k: u32, v: f64) {
        self.nums[k as usize].store(v.to_bits(), Relaxed)
    }
    pub fn flag(&self, k: u32) -> bool {
        self.flags[k as usize].load(Relaxed)
    }
    pub fn set_flag(&self, k: u32, v: bool) {
        self.flags[k as usize].store(v, Relaxed)
    }
    /// Reads a button and lets it spring back.
    pub fn latch(&self, k: u32) -> bool {
        self.flag(k) && self.flags[k as usize].swap(false, Relaxed)
    }
    pub fn val(&self, k: u32) -> Value {
        lock(&self.vals[k as usize]).clone()
    }
    pub fn set_val(&self, k: u32, v: Value) {
        *lock(&self.vals[k as usize]) = v
    }
    /// One sample, an array of them, or a cluster with one for each plot.
    pub fn plot(&self, k: u32, v: &Value) {
        let mut c = lock(&self.charts[k as usize]);
        match v {
            Value::Group(g) => c.push(g.iter().map(|v| v.num())),
            v if v.is_array() => v.floats().iter().for_each(|v| c.push(std::iter::once(*v))),
            v => c.push(std::iter::once(v.num())),
        }
    }
    pub fn traces(&self, k: u32, width: usize) -> Vec<Trace> {
        let copy = lock(&self.charts[k as usize]).copy();
        copy.iter().map(|(first, data)| Trace::new(*first, data, width)).collect()
    }
    pub fn turns(&self, k: u32) -> u64 {
        self.loops[k as usize].load(Relaxed)
    }
    pub fn set_turns(&self, k: u32, n: u64) {
        self.loops[k as usize].store(n, Relaxed)
    }
}

struct Chart {
    plots: Vec<Vec<f64>>,
    room: usize,
    total: u64,
}

impl Chart {
    fn push(&mut self, v: impl ExactSizeIterator<Item = f64>) {
        if self.plots.len() != v.len() {
            self.plots = vec![vec![]; v.len()];
            self.total = 0;
        }
        let k = (self.total % self.room as u64) as usize;
        for (p, v) in self.plots.iter_mut().zip(v) {
            if p.len() < self.room { p.push(v) } else { p[k] = v }
        }
        self.total += 1;
    }
    /// Each plot, oldest sample first, with that sample's number.
    fn copy(&self) -> Vec<(u64, Vec<f64>)> {
        let k = if self.total > self.room as u64 { (self.total % self.room as u64) as usize } else { 0 };
        self.plots.iter().map(|p| (self.total - p.len() as u64, [&p[k..], &p[..k]].concat())).collect()
    }
}

/// A curve cut down to what a picture `width` wide can show: the lowest and
/// highest of each `step` samples, so that no spike is lost. `hi` is empty
/// when nothing was cut.
#[derive(Serialize, Debug)]
pub struct Trace {
    pub first: u64,
    pub count: usize,
    pub step: usize,
    pub lo: Vec<f64>,
    pub hi: Vec<f64>,
}

impl Trace {
    pub fn new(first: u64, data: &[f64], width: usize) -> Trace {
        let step = data.len().div_ceil(width.clamp(50, 400_000)).max(1);
        if step == 1 {
            return Trace { first, count: data.len(), step, lo: data.to_vec(), hi: vec![] };
        }
        // Groups start at multiples of `step`, so they stay the same as the
        // chart scrolls and the trace does not shimmer.
        let lead = (step - (first % step as u64) as usize) % step;
        let (head, rest) = data.split_at(lead.min(data.len()));
        let (mut lo, mut hi) = (vec![], vec![]);
        for g in std::iter::once(head).filter(|h| !h.is_empty()).chain(rest.chunks(step)) {
            lo.push(g.iter().copied().fold(f64::INFINITY, f64::min));
            hi.push(g.iter().copied().fold(f64::NEG_INFINITY, f64::max));
        }
        Trace { first, count: data.len(), step, lo, hi }
    }
}

/// What a waveform graph or an XY graph shows of its value.
pub fn curves(v: &Value, width: usize) -> serde_json::Value {
    let pair = |g: &[Value]| {
        let (x, y) = (g[0].floats(), g[1].floats());
        let n = x.len().min(y.len());
        let step = n.div_ceil(20_000).max(1);
        let pick = |v: &[f64]| (0..n).step_by(step).map(|k| v[k]).collect::<Vec<_>>();
        [pick(&x), pick(&y)]
    };
    if let Value::List(l) = v && matches!(l.first(), Some(Value::Group(_))) {
        return json!({ "xy": l.iter().filter_map(|v| if let Value::Group(g) = v { Some(pair(g)) } else { None }).collect::<Vec<_>>() });
    }
    let (mut x0, mut dx, mut y) = (0.0, 1.0, v.clone());
    if let Value::Group(g) = v {
        if g.len() == 2 {
            return json!({ "xy": [pair(g)] });
        }
        (x0, dx, y) = (g[0].num(), g[1].num(), g[2].clone());
    }
    let plots = if let Value::List(l) = &y { l.to_vec() } else { vec![y] };
    json!({ "x0": x0, "dx": dx, "plots": plots.iter().map(|p| Trace::new(0, &p.floats(), width)).collect::<Vec<_>>() })
}
