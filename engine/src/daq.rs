//! NI-DAQmx: tasks on National Instruments' hardware, through the driver NI
//! gives away, and on a pretend device whose name begins with "Sim".
use crate::value::Value;
use std::collections::HashMap;
use std::ffi::{CString, c_char, c_void};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Daq {
    Ai, Tc, Ao, Di, Do, Ci,
    Timing, Rate, Trigger, Start, Stop, Wait, Clear,
    Read, ReadAll, ReadSamples, ReadWave, ReadWaves, ReadTable, ReadBool, ReadBools, ReadCount,
    Write, WriteSamples, WriteBool, WriteBools,
}
impl Daq {
    pub fn of(kind: &str) -> Option<Daq> {
        use Daq::*;
        Some(match kind.strip_prefix("daq_")? {
            "ai" => Ai, "tc" => Tc, "ao" => Ao, "di" => Di, "do" => Do, "ci" => Ci,
            "timing" => Timing, "rate" => Rate, "trigger" => Trigger, "start" => Start, "stop" => Stop, "wait" => Wait, "clear" => Clear,
            "read" => Read, "read_all" => ReadAll, "read_samples" => ReadSamples, "read_wave" => ReadWave, "read_waves" => ReadWaves, "read_table" => ReadTable,
            "read_bool" => ReadBool, "read_bools" => ReadBools, "read_count" => ReadCount,
            "write" => Write, "write_samples" => WriteSamples, "write_bool" => WriteBool, "write_bools" => WriteBools,
            _ => return None,
        })
    }
    pub fn opens(self) -> bool {
        matches!(self, Daq::Ai | Daq::Tc | Daq::Ao | Daq::Di | Daq::Do | Daq::Ci)
    }
}

/// How samples are taken.
struct Clock { rate: f64, samples: usize, endless: bool }

pub struct Task {
    what: Daq,
    channels: Vec<String>,
    clock: Option<Clock>,
    running: bool,
    /// When it was started, by this computer's clock: seconds since 1970.
    began: f64,
    taken: usize,
    back: Back,
}
enum Back { Sim(Instant), Ni(Ni) }

/// "Dev1/ai0:2, Dev1/ai5": each channel by itself.
pub fn channels(s: &str) -> Vec<String> {
    let mut all = vec![];
    for p in s.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let digits = |s: &str| s.len() - s.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        let Some((a, b)) = p.split_once(':') else { all.push(p.to_string()); continue };
        let (na, nb) = (digits(a), digits(b));
        let (stem, from, to) = (&a[..a.len() - na], a[a.len() - na..].parse::<u32>(), b[b.len() - nb..].parse::<u32>());
        match (from, to) {
            (Ok(f), Ok(t)) if f.abs_diff(t) < 1024 => if f <= t { all.extend((f..=t).map(|k| format!("{stem}{k}"))) } else { all.extend((t..=f).rev().map(|k| format!("{stem}{k}"))) },
            _ => all.push(p.to_string()),
        }
    }
    all
}

/// What was put out on the pretend device: its inputs of the same number see it.
fn outputs() -> &'static Mutex<HashMap<String, f64>> {
    static ALL: OnceLock<Mutex<HashMap<String, f64>>> = OnceLock::new();
    ALL.get_or_init(Default::default)
}
fn number(channel: &str) -> u32 {
    let n = channel.trim_start_matches(|c: char| c != '/');
    let n = n.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    channel[channel.len() - (channel.trim_start_matches(|c: char| c != '/').len() - n)..].parse().unwrap_or(0)
}
/// What a pretend input gives at a time.
fn pretend(what: Daq, channel: &str, t: f64) -> f64 {
    let k = number(channel) as f64;
    let noise = crate::ops::random() - 0.5;
    let set = |of: &str| outputs().lock().unwrap().get(&channel.to_lowercase().replacen("/ai", of, 1)).copied();
    match what {
        Daq::Ai => set("/ao").unwrap_or_else(|| (2.0 + k) * (std::f64::consts::TAU * 5.0 * (k + 1.0) * t).sin()) + 0.05 * noise,
        // A room that slowly warms and cools.
        Daq::Tc => 22.0 + k + 3.0 * (std::f64::consts::TAU * t / 60.0).sin() + 0.1 * noise,
        Daq::Ci => (100.0 * t).floor(),
        // On for a second, off for a second.
        _ => set("").unwrap_or(if (t / (1.0 + k)) as i64 % 2 == 0 { 0.0 } else { 1.0 }),
    }
}

fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

impl Task {
    pub fn open(what: Daq, x: &[Value]) -> Result<Task, String> {
        let names = x[0].str().trim();
        let channels = channels(names);
        if channels.is_empty() {
            return Err("Say which channel, for example Dev1/ai0, or SimDev1/ai0 without any hardware.".into());
        }
        let sim = channels.iter().filter(|c| c.trim_start_matches('/').to_lowercase().starts_with("sim")).count();
        if sim > 0 && sim < channels.len() {
            return Err("One task cannot use the pretend device and a real one together.".into());
        }
        if matches!(what, Daq::Ai | Daq::Tc | Daq::Ao) && x[1].num() >= x[2].num() {
            return Err(format!("The smallest value, {}, must be below the largest, {}.", x[1].num(), x[2].num()));
        }
        let back = if sim > 0 { Back::Sim(Instant::now()) } else { Back::Ni(Ni::open(what, names, x)?) };
        Ok(Task { what, channels, clock: None, running: false, began: now(), taken: 0, back })
    }

    fn start(&mut self) -> Result<(), String> {
        if self.running { return Ok(()) }
        match &mut self.back {
            Back::Sim(at) => *at = Instant::now(),
            Back::Ni(t) => t.do_("DAQmxStartTask")?,
        }
        (self.running, self.began, self.taken) = (true, now(), 0);
        Ok(())
    }
    fn stop(&mut self) -> Result<(), String> {
        if let Back::Ni(t) = &mut self.back { t.do_("DAQmxStopTask")? }
        self.running = false;
        Ok(())
    }

    /// The other blocks; the task itself is the first input.
    pub fn call(&mut self, d: Daq, x: &[Value], halt: &AtomicBool) -> Result<Vec<Value>, String> {
        let input = matches!(self.what, Daq::Ai | Daq::Tc);
        let need = |ok: bool, what: &str| if ok { Ok(()) } else { Err(format!("This task has {}, so it cannot {what}.", match self.what { Daq::Ai | Daq::Tc => "analog inputs", Daq::Ao => "analog outputs", Daq::Di => "digital inputs", Daq::Do => "digital outputs", _ => "a counter" })) };
        Ok(match d {
            Daq::Timing => {
                let (rate, samples) = (x[1].num(), x[2].int().max(1) as usize);
                if !(rate > 0.0 && rate.is_finite()) { return Err(format!("{rate} is not a sample rate.")) }
                // LabVIEW's own numbers mean the same.
                let endless = matches!(x[3].int(), 1 | 10123);
                if let Back::Ni(t) = &self.back { t.timing(rate, samples, endless)? }
                self.clock = Some(Clock { rate, samples, endless });
                vec![]
            }
            Daq::Rate => vec![Value::Num(self.rate()?)],
            Daq::Trigger => {
                if let Back::Ni(t) = &self.back { t.trigger(x[1].str(), matches!(x[2].int(), 1 | 10171))? }
                vec![]
            }
            Daq::Start => { self.start()?; vec![] }
            Daq::Stop | Daq::Clear => { self.stop()?; vec![] }
            Daq::Wait => {
                let end = Instant::now() + seconds(x[1].num());
                while !self.done()? {
                    if halt.load(Relaxed) || Instant::now() > end { return Err("The task was not done in time.".into()) }
                    std::thread::sleep(Duration::from_millis(2));
                }
                vec![]
            }
            Daq::Read => { need(input, "read a voltage or temperature")?; vec![Value::Num(self.one(x[1].num(), halt)?.first().copied().unwrap_or(f64::NAN))] }
            Daq::ReadAll => { need(input, "read voltages or temperatures")?; vec![Value::nums(self.one(x[1].num(), halt)?)] }
            Daq::ReadSamples | Daq::ReadWave | Daq::ReadWaves | Daq::ReadTable => {
                need(input, "read samples")?;
                let (from, rate) = (self.taken as f64, self.rate()?);
                let rows = self.many(x[1].int(), x[2].num(), halt)?;
                let wave = |y: Vec<f64>| Value::Group(Arc::new(vec![Value::Num(self.began + from / rate), Value::Num(1.0 / rate), Value::nums(y)]));
                vec![match d {
                    Daq::ReadSamples => Value::nums(rows.into_iter().next().unwrap_or_default()),
                    Daq::ReadWave => wave(rows.into_iter().next().unwrap_or_default()),
                    Daq::ReadWaves => Value::List(Arc::new(rows.into_iter().map(wave).collect())),
                    _ => Value::List(Arc::new(rows.into_iter().map(Value::nums).collect())),
                }]
            }
            Daq::ReadBool | Daq::ReadBools => {
                need(matches!(self.what, Daq::Di | Daq::Do), "read digital lines")?;
                let v: Vec<bool> = match &self.back {
                    Back::Sim(at) => self.channels.iter().map(|c| pretend(Daq::Di, c, at.elapsed().as_secs_f64()) != 0.0).collect(),
                    Back::Ni(t) => t.lines(x[1].num())?,
                };
                vec![if d == Daq::ReadBool { Value::Bool(v.first().copied().unwrap_or(false)) } else { Value::array(&crate::value::Type::Bool, v.into_iter().map(Value::Bool).collect()) }]
            }
            Daq::ReadCount => {
                need(self.what == Daq::Ci, "count")?;
                self.start()?;
                vec![Value::Int(match &self.back { Back::Sim(at) => pretend(Daq::Ci, &self.channels[0], at.elapsed().as_secs_f64()) as i32, Back::Ni(t) => t.count(x[1].num())? })]
            }
            Daq::Write | Daq::WriteSamples => {
                need(self.what == Daq::Ao, "put out a voltage")?;
                let one = d == Daq::Write;
                let v = if one { vec![x[1].num(); self.channels.len()] } else { x[1].floats().to_vec() };
                if v.iter().any(|v| !v.is_finite()) { return Err("A voltage to put out is not a number.".into()) }
                match &self.back {
                    Back::Sim(_) => if let Some(last) = v.last() { self.channels.iter().for_each(|c| { outputs().lock().unwrap().insert(c.to_lowercase(), *last); }) },
                    // Several samples wait for the clock and the start; one goes out at once.
                    Back::Ni(t) => {
                        if !one && self.channels.len() > 1 { return Err("Write Samples puts out on one channel.".into()) }
                        t.write(&v, if one { 1 } else { v.len() }, one || self.clock.is_none(), x[2].num())?;
                    }
                }
                vec![]
            }
            Daq::WriteBool | Daq::WriteBools => {
                need(self.what == Daq::Do, "switch digital lines")?;
                let v: Vec<bool> = if d == Daq::WriteBool { vec![x[1].flag(); self.channels.len()] } else { x[1].items().iter().map(Value::flag).collect() };
                match &self.back {
                    Back::Sim(_) => self.channels.iter().zip(&v).for_each(|(c, on)| { outputs().lock().unwrap().insert(c.to_lowercase(), *on as u8 as f64); }),
                    Back::Ni(t) => t.switch(&v, x[2].num())?,
                }
                vec![]
            }
            _ => return Err("This block makes a task and takes none.".into()),
        })
    }

    fn rate(&self) -> Result<f64, String> {
        match (&self.back, &self.clock) {
            (Back::Ni(t), Some(_)) => t.rate(),
            (_, Some(c)) => Ok(c.rate),
            _ => Ok(1.0),
        }
    }
    fn done(&self) -> Result<bool, String> {
        match (&self.back, &self.clock) {
            _ if !self.running => Ok(true),
            (Back::Ni(t), _) => t.done(),
            (Back::Sim(at), Some(c)) if !c.endless => Ok(at.elapsed().as_secs_f64() * c.rate >= c.samples as f64),
            (_, Some(_)) => Ok(false),
            _ => Ok(true),
        }
    }

    /// One value of each channel: now, or the next if a clock takes them.
    fn one(&mut self, wait: f64, halt: &AtomicBool) -> Result<Vec<f64>, String> {
        if self.clock.is_some() {
            return Ok(self.many(1, wait, halt)?.into_iter().map(|c| c.first().copied().unwrap_or(f64::NAN)).collect());
        }
        match &self.back {
            Back::Sim(_) => { let t = now() % 86400.0; Ok(self.channels.iter().map(|c| pretend(self.what, c, t)).collect()) }
            Back::Ni(t) => Ok(t.read(self.channels.len(), 1, wait)?.into_iter().flatten().collect()),
        }
    }

    /// So many samples of each channel; −1: all there are to be, or that are there.
    fn many(&mut self, count: i32, wait: f64, halt: &AtomicBool) -> Result<Vec<Vec<f64>>, String> {
        let wide = self.channels.len();
        let Some(&Clock { rate, samples, endless }) = self.clock.as_ref() else {
            // Without a clock they come as fast as they are asked for.
            let mut rows = vec![vec![]; wide];
            for _ in 0..count.max(1) {
                if halt.load(Relaxed) { break }
                for (r, v) in rows.iter_mut().zip(self.one(wait, halt)?) { r.push(v) }
            }
            return Ok(rows);
        };
        self.start()?;
        let end = Instant::now() + seconds(wait);
        let there = |s: &Self| -> Result<usize, String> {
            Ok(match &s.back {
                Back::Sim(at) => { let n = (at.elapsed().as_secs_f64() * rate) as usize; if endless { n } else { n.min(samples) } }.saturating_sub(s.taken),
                Back::Ni(t) => t.waiting()?,
            })
        };
        let n = match (usize::try_from(count), endless) { (Ok(n), _) => n, (_, false) => samples - self.taken.min(samples), _ => there(self)? };
        if !endless && n > samples - self.taken.min(samples) {
            return Err(format!("The task takes {samples} samples, and {} of them were read already. Ask for fewer, or let it run continuously.", self.taken));
        }
        while there(self)? < n {
            if halt.load(Relaxed) { return Err("The program was stopped.".into()) }
            if Instant::now() > end { return Err(format!("Not all {n} samples came within {wait} s.")) }
            std::thread::sleep(Duration::from_millis(1));
        }
        let rows = match &self.back {
            Back::Sim(_) => self.channels.iter().map(|c| (0..n).map(|k| pretend(self.what, c, (self.taken + k) as f64 / rate)).collect()).collect(),
            Back::Ni(t) => t.read(wide, n, wait)?,
        };
        self.taken += n;
        Ok(rows)
    }
}
/// A time to wait; less than nothing means for ever.
fn seconds(s: f64) -> Duration {
    Duration::from_secs_f64(if (0.0..1e6).contains(&s) { s } else { 1e6 })
}

// ---- NI's driver ----

/// Its functions are looked up by name, so VIcraft needs no NI software to
/// be built or to run.
struct Driver(libloading::Library);
fn driver() -> Result<&'static Driver, String> {
    static ONE: OnceLock<Option<Driver>> = OnceLock::new();
    ONE.get_or_init(|| {
        let own = std::env::var("VICRAFT_NIDAQMX").ok();
        let names: Vec<&str> = own.as_deref().into_iter().chain(["nicaiu.dll", "libnidaqmx.so.1", "libnidaqmx.so"]).collect();
        names.iter().find_map(|n| unsafe { libloading::Library::new(n) }.ok()).map(Driver)
    }).as_ref().ok_or_else(|| {
        let where_ = if cfg!(target_os = "macos") { "NI has no DAQmx driver for the Mac." } else { "NI’s DAQmx driver is not installed on this computer; it is free, from ni.com." };
        format!("{where_} Channels whose name begins with “Sim”, such as SimDev1/ai0, work without it.")
    })
}
type Handle = *mut c_void;
struct Ni { task: Handle, driver: &'static Driver }
// The driver may be called from any thread.
unsafe impl Send for Ni {}
macro_rules! ni {
    ($s:expr, $name:literal, ($($t:ty),*), ($($v:expr),*)) => {{
        type F = unsafe extern "C" fn($($t),*) -> i32;
        let f = unsafe { $s.0.get::<F>($name.as_bytes()) }.map_err(|_| format!("This version of NI’s driver has no {}.", $name))?;
        let code = unsafe { f($($v),*) };
        if code < 0 { Err($s.said(code)) } else { Ok(()) }
    }};
}
const NONE: *mut u32 = std::ptr::null_mut();
impl Driver {
    fn said(&self, code: i32) -> String {
        type F = unsafe extern "C" fn(*mut c_char, u32) -> i32;
        let mut b = vec![0u8; 2048];
        if let Ok(f) = unsafe { self.0.get::<F>(b"DAQmxGetExtendedErrorInfo") } { unsafe { f(b.as_mut_ptr() as *mut c_char, b.len() as u32) }; }
        let text = String::from_utf8_lossy(&b[..b.iter().position(|b| *b == 0).unwrap_or(0)]).trim().to_string();
        format!("NI-DAQmx error {code}{}{text}", if text.is_empty() { "" } else { ": " })
    }
}
fn c(s: &str) -> Result<CString, String> {
    CString::new(s).map_err(|_| "A channel’s name has a character it cannot have.".into())
}
impl Ni {
    fn open(what: Daq, names: &str, x: &[Value]) -> Result<Ni, String> {
        let driver = driver()?;
        let mut task: Handle = std::ptr::null_mut();
        let (names, none) = (c(names)?, c("")?);
        ni!(driver, "DAQmxCreateTask", (*const c_char, *mut Handle), (none.as_ptr(), &mut task))?;
        // From here on it is cleared whatever happens.
        let t = Ni { task, driver };
        type S = *const c_char;
        let null: S = std::ptr::null();
        match what {
            Daq::Ai => ni!(driver, "DAQmxCreateAIVoltageChan", (Handle, S, S, i32, f64, f64, i32, S), (task, names.as_ptr(), none.as_ptr(), -1, x[1].num(), x[2].num(), 10348, null))?,
            Daq::Ao => ni!(driver, "DAQmxCreateAOVoltageChan", (Handle, S, S, f64, f64, i32, S), (task, names.as_ptr(), none.as_ptr(), x[1].num(), x[2].num(), 10348, null))?,
            Daq::Tc => {
                // J K N R S T B E, by their place in the menu or by NI's number.
                let all = [10072, 10073, 10077, 10082, 10085, 10086, 10047, 10055];
                let kind = x[3].int();
                let kind = if all.contains(&kind) { kind } else { *usize::try_from(kind).ok().and_then(|k| all.get(k)).ok_or("There is no such thermocouple type.")? };
                ni!(driver, "DAQmxCreateAIThrmcplChan", (Handle, S, S, f64, f64, i32, i32, i32, f64, S), (task, names.as_ptr(), none.as_ptr(), x[1].num(), x[2].num(), 10143, kind, 10200, 25.0, null))?
            }
            Daq::Di => ni!(driver, "DAQmxCreateDIChan", (Handle, S, S, i32), (task, names.as_ptr(), none.as_ptr(), 0))?,
            Daq::Do => ni!(driver, "DAQmxCreateDOChan", (Handle, S, S, i32), (task, names.as_ptr(), none.as_ptr(), 0))?,
            _ => ni!(driver, "DAQmxCreateCICountEdgesChan", (Handle, S, S, i32, u32, i32), (task, names.as_ptr(), none.as_ptr(), if matches!(x[1].int(), 1 | 10171) { 10171 } else { 10280 }, 0, 10128))?,
        }
        Ok(t)
    }
    fn do_(&self, name: &str) -> Result<(), String> {
        type F = unsafe extern "C" fn(Handle) -> i32;
        let f = unsafe { self.driver.0.get::<F>(name.as_bytes()) }.map_err(|_| format!("This version of NI’s driver has no {name}."))?;
        let code = unsafe { f(self.task) };
        if code < 0 { Err(self.driver.said(code)) } else { Ok(()) }
    }
    fn timing(&self, rate: f64, samples: usize, endless: bool) -> Result<(), String> {
        ni!(self.driver, "DAQmxCfgSampClkTiming", (Handle, *const c_char, f64, i32, i32, u64), (self.task, std::ptr::null(), rate, 10280, if endless { 10123 } else { 10178 }, samples as u64))
    }
    fn trigger(&self, source: &str, falling: bool) -> Result<(), String> {
        let s = c(source)?;
        ni!(self.driver, "DAQmxCfgDigEdgeStartTrig", (Handle, *const c_char, i32), (self.task, s.as_ptr(), if falling { 10171 } else { 10280 }))
    }
    fn rate(&self) -> Result<f64, String> {
        let mut v = 0.0;
        ni!(self.driver, "DAQmxGetSampClkRate", (Handle, *mut f64), (self.task, &mut v))?;
        Ok(v)
    }
    fn done(&self) -> Result<bool, String> {
        let mut v = 0;
        ni!(self.driver, "DAQmxIsTaskDone", (Handle, *mut u32), (self.task, &mut v))?;
        Ok(v != 0)
    }
    fn waiting(&self) -> Result<usize, String> {
        let mut v = 0;
        ni!(self.driver, "DAQmxGetReadAvailSampPerChan", (Handle, *mut u32), (self.task, &mut v))?;
        Ok(v as usize)
    }
    /// A row for each channel.
    fn read(&self, wide: usize, n: usize, wait: f64) -> Result<Vec<Vec<f64>>, String> {
        let mut b = vec![0.0; wide * n.max(1)];
        let mut got = 0;
        if n > 0 {
            ni!(self.driver, "DAQmxReadAnalogF64", (Handle, i32, f64, u32, *mut f64, u32, *mut i32, *mut u32), (self.task, n as i32, wait, 0, b.as_mut_ptr(), b.len() as u32, &mut got, NONE))?;
        }
        Ok(b.chunks(n.max(1)).map(|r| r[..(got.max(0) as usize).min(n)].to_vec()).collect())
    }
    fn lines(&self, wait: f64) -> Result<Vec<bool>, String> {
        let mut b = vec![0u8; 4096];
        let (mut got, mut wide) = (0, 0);
        ni!(self.driver, "DAQmxReadDigitalLines", (Handle, i32, f64, u32, *mut u8, u32, *mut i32, *mut i32, *mut u32), (self.task, 1, wait, 0, b.as_mut_ptr(), b.len() as u32, &mut got, &mut wide, NONE))?;
        let mut n = 0;
        ni!(self.driver, "DAQmxGetTaskNumChans", (Handle, *mut u32), (self.task, &mut n))?;
        Ok(b[..(n as usize * wide.max(1) as usize).min(b.len())].iter().map(|b| *b != 0).collect())
    }
    fn count(&self, wait: f64) -> Result<i32, String> {
        let mut v = 0u32;
        ni!(self.driver, "DAQmxReadCounterScalarU32", (Handle, f64, *mut u32, *mut u32), (self.task, wait, &mut v, NONE))?;
        Ok(v.min(i32::MAX as u32) as i32)
    }
    fn write(&self, v: &[f64], n: usize, start: bool, wait: f64) -> Result<(), String> {
        let mut done = 0;
        ni!(self.driver, "DAQmxWriteAnalogF64", (Handle, i32, u32, f64, u32, *const f64, *mut i32, *mut u32), (self.task, n as i32, start as u32, wait, 0, v.as_ptr(), &mut done, NONE))
    }
    fn switch(&self, v: &[bool], wait: f64) -> Result<(), String> {
        let mut wide = 0;
        ni!(self.driver, "DAQmxGetTaskNumChans", (Handle, *mut u32), (self.task, &mut wide))?;
        if v.len() != wide as usize { return Err(format!("The task has {wide} lines, and {} values came.", v.len())) }
        let b: Vec<u8> = v.iter().map(|b| *b as u8).collect();
        let mut done = 0;
        ni!(self.driver, "DAQmxWriteDigitalLines", (Handle, i32, u32, f64, u32, *const u8, *mut i32, *mut u32), (self.task, 1, 1, wait, 0, b.as_ptr(), &mut done, NONE))
    }
}
impl Drop for Ni {
    fn drop(&mut self) {
        let _ = self.do_("DAQmxClearTask");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn channel_names() {
        assert_eq!(channels("Dev1/ai0:2, Dev1/ai5"), ["Dev1/ai0", "Dev1/ai1", "Dev1/ai2", "Dev1/ai5"]);
        assert_eq!(channels("Dev1/port0/line3:2"), ["Dev1/port0/line3", "Dev1/port0/line2"]);
        assert_eq!(channels("Dev1/ai0:Dev1/ai1"), ["Dev1/ai0", "Dev1/ai1"]);
        assert_eq!(channels(" "), Vec::<String>::new());
        assert_eq!((number("SimDev1/ai12"), number("SimDev1/port0/line3"), number("Sim")), (12, 3, 0));
    }
}
