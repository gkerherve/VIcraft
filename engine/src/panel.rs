//! What the running program and the front panel share: the controls' values,
//! the indicators' last values and the charts' histories.
use crate::value::Value;
use serde::Serialize;
use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard};

/// How the front panel shows a value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Draw {
    /// As it is.
    Plain,
    Curves,
    /// A 2D array, as a map or a surface.
    Grid,
    /// An array or several, by what they add up to.
    Groups,
    /// A picture, sent only when it is a new one.
    Picture,
    /// A property of something else on the panel; one that is only read.
    Look,
    Unseen,
}

#[derive(Debug, Default)]
pub struct PanelSpec {
    pub nums: Vec<(String, f64)>,
    pub flags: Vec<(String, bool)>,
    pub vals: Vec<(String, Value, Draw)>,
    /// The types of the array controls.
    pub lists: Vec<(String, crate::value::Type)>,
    pub charts: Vec<(String, usize)>,
    pub loops: Vec<String>,
}

impl PanelSpec {
    // Local variables ask for the place of something that may be there already.
    pub fn num(&mut self, id: &str, v: f64) -> u32 {
        if let Some(k) = self.nums.iter().position(|n| n.0 == id) { return k as u32 }
        self.nums.push((id.into(), v));
        self.nums.len() as u32 - 1
    }
    pub fn flag(&mut self, id: &str, v: bool) -> u32 {
        if let Some(k) = self.flags.iter().position(|n| n.0 == id) { return k as u32 }
        self.flags.push((id.into(), v));
        self.flags.len() as u32 - 1
    }
    pub fn val(&mut self, id: &str, v: Value, draw: Draw) -> u32 {
        if let Some(k) = self.vals.iter().position(|n| n.0 == id) { return k as u32 }
        self.vals.push((id.into(), v, draw));
        self.vals.len() as u32 - 1
    }
    pub fn chart(&mut self, id: &str, history: f64) -> u32 {
        if let Some(k) = self.charts.iter().position(|n| n.0 == id) { return k as u32 }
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
    going: Vec<AtomicU64>,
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
            going: s.loops.iter().map(|_| AtomicU64::new(0)).collect(),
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
    /// Loops at work now; in a sub-VI that several call, more than once.
    pub fn going(&self, k: u32, on: bool) {
        if on { self.going[k as usize].fetch_add(1, Relaxed); } else { self.going[k as usize].fetch_sub(1, Relaxed); }
    }
    pub fn at_work(&self, k: u32) -> bool { self.going[k as usize].load(Relaxed) > 0 }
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
    // A plot put together by the Plot blocks says itself what the graph wants.
    if let Value::Str(s) = v {
        return serde_json::from_str::<serde_json::Value>(s).ok().filter(|p| p["xy"].is_array()).unwrap_or_else(|| json!({ "xy": [] }));
    }
    let pair = |g: &[Value]| {
        let (x, y) = (g[0].floats(), g[1].floats());
        // A third array says how far each may be off.
        let err = g.get(2).map(|e| e.floats());
        let n = x.len().min(y.len());
        let step = n.div_ceil(20_000).max(1);
        let pick = |v: &[f64]| (0..n).step_by(step).map(|k| v.get(k).copied().unwrap_or(f64::NAN)).collect::<Vec<_>>();
        let mut all = vec![pick(&x), pick(&y)];
        all.extend(err.map(|e| pick(&e)));
        all
    };
    // Waveforms: a start, a spacing and an array each. Like LabVIEW's graph,
    // it begins at nought, not at so many seconds since 1970.
    let start = |t: f64| if t > 1e8 { 0.0 } else { t };
    if let Value::List(l) = v && let Some(Value::Group(g)) = l.first() && g.len() == 3 && !g[0].is_array() {
        let all: Vec<_> = l.iter().filter_map(|v| if let Value::Group(g) = v { Some(Trace::new(0, &g[2].floats(), width)) } else { None }).collect();
        return json!({ "x0": start(g[0].num()), "dx": g[1].num(), "plots": all });
    }
    if let Value::List(l) = v && matches!(l.first(), Some(Value::Group(_))) {
        return json!({ "xy": l.iter().filter_map(|v| if let Value::Group(g) = v { Some(pair(g)) } else { None }).collect::<Vec<_>>() });
    }
    let (mut x0, mut dx, mut y) = (0.0, 1.0, v.clone());
    if let Value::Group(g) = v {
        if g.len() == 2 || g.first().is_some_and(|v| v.is_array()) {
            return json!({ "xy": [pair(g)] });
        }
        (x0, dx, y) = (start(g[0].num()), g[1].num(), g[2].clone());
    }
    let plots = if let Value::List(l) = &y { l.to_vec() } else { vec![y] };
    json!({ "x0": x0, "dx": dx, "plots": plots.iter().map(|p| Trace::new(0, &p.floats(), width)).collect::<Vec<_>>() })
}

/// A picture as bytes in base 64. `have` is the number of the one the panel
/// shows already.
pub fn picture(v: &Value, width: usize, have: u64) -> serde_json::Value {
    let Value::Img(m) = v else { return serde_json::Value::Null };
    if m.id == have { return json!({ "id": m.id }) }
    let (w, h, px) = m.small(width.clamp(64, 2048));
    let (lo, hi) = m.range();
    json!({ "id": m.id, "w": m.w, "h": m.h, "sw": w, "sh": h, "n": m.n, "lo": lo, "hi": hi, "px": base64(&px) })
}
pub fn base64(b: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 { out.push(if k > c.len() { b'=' } else { ABC[(v >> (18 - 6 * k) & 63) as usize] }) }
    }
    String::from_utf8(out).unwrap()
}

fn range<'a>(v: impl Iterator<Item = &'a f64>) -> (f64, f64) {
    v.filter(|v| v.is_finite()).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &v| (a.min(v), b.max(v)))
}

/// A 2D array, one row for each of its arrays; blocks of a big one become
/// their mean, as no screen shows more.
pub fn grid(v: &Value) -> serde_json::Value {
    const MOST: usize = 240;
    let rows: Vec<_> = v.items().into_iter().map(|r| r.floats().into_owned()).collect();
    let (ny, nx) = (rows.len(), rows.iter().map(Vec::len).max().unwrap_or(0));
    let (lo, hi) = range(rows.iter().flatten());
    let (sy, sx) = (ny.div_ceil(MOST).max(1), nx.div_ceil(MOST).max(1));
    let z: Vec<Vec<f32>> = rows.chunks(sy).map(|b| {
        (0..nx).step_by(sx).map(|k| {
            let (mut sum, mut n) = (0.0, 0);
            for v in b.iter().flat_map(|r| r.iter().skip(k).take(sx)).filter(|v| v.is_finite()) {
                sum += v;
                n += 1;
            }
            (sum / n as f64) as f32
        }).collect()
    }).collect();
    json!({ "z": z, "nx": nx, "ny": ny, "lo": lo, "hi": hi })
}

/// What histograms, boxes, violins and pies show: of one array or of each
/// row, its numbers in short and how they spread between the ends of all.
pub fn groups(v: &Value, bins: usize) -> serde_json::Value {
    let rows: Vec<Vec<f64>> = if let Value::List(l) = v { l.iter().map(|r| r.floats().into_owned()).collect() } else { vec![v.floats().into_owned()] };
    let (lo, hi) = range(rows.iter().flatten());
    let w = if hi > lo { hi - lo } else { 1.0 };
    let all: Vec<_> = rows.iter().take(64).map(|r| {
        let spread = |bins: usize| {
            let mut n = vec![0u32; bins];
            for v in r.iter().filter(|v| v.is_finite()) {
                n[(((v - lo) / w * bins as f64) as usize).min(bins - 1)] += 1;
            }
            n
        };
        let mut s: Vec<f64> = r.iter().copied().filter(|v| v.is_finite()).collect();
        s.sort_by(f64::total_cmp);
        let (mean, sd, _) = crate::signal::stats(&s);
        let at = |f: f64| {
            let k = f * s.len().saturating_sub(1) as f64;
            let (a, b) = (k.floor() as usize, k.ceil() as usize);
            s.get(a).zip(s.get(b)).map_or(f64::NAN, |(x, y)| x + (y - x) * k.fract())
        };
        let q = [0.0, 0.25, 0.5, 0.75, 1.0].map(at);
        // Tukey: as far as one and a half boxes beyond the box.
        let far = 1.5 * (q[3] - q[1]);
        let inside = |v: &&f64| **v >= q[1] - far && **v <= q[3] + far;
        let out: Vec<f64> = s.iter().copied().filter(|v| !inside(&v)).collect();
        let step = out.len().div_ceil(200).max(1);
        json!({
            "n": s.len(), "mean": mean, "sd": sd, "q": q, "reach": [s.iter().find(inside), s.iter().rev().find(inside)],
            "out": out.into_iter().step_by(step).collect::<Vec<_>>(), "bins": spread(bins.clamp(1, 1000)), "fine": spread(48), "data": &r[..r.len().min(200)],
        })
    }).collect();
    json!({ "groups": all, "lo": lo, "hi": hi })
}
