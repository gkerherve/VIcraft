//! Queues and notifiers: what loops that run side by side give each other.
//! A queue keeps what is put in until it is taken out; a notifier only the
//! last thing it was told, which all who wait for it get.
use crate::value::*;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act { Obtain, Put, PutFront, PutLossy, Get, Peek, Flush, Status, Release, NoteObtain, NoteSend, NoteWait, NoteCancel, NoteRelease }
impl Act {
    pub fn of(kind: &str) -> Option<Act> {
        use Act::*;
        Some(match kind {
            "queue_obtain" => Obtain, "queue_put" => Put, "queue_put_front" => PutFront, "queue_put_lossy" => PutLossy, "queue_get" => Get,
            "queue_peek" => Peek, "queue_flush" => Flush, "queue_status" => Status, "queue_release" => Release,
            "notify_obtain" => NoteObtain, "notify_send" => NoteSend, "notify_wait" => NoteWait, "notify_cancel" => NoteCancel, "notify_release" => NoteRelease,
            _ => return None,
        })
    }
    /// The first output is its own, not what it was given.
    pub fn opens(self) -> bool { matches!(self, Act::Obtain | Act::Release | Act::NoteObtain | Act::NoteRelease) }
}

#[derive(Default)]
struct Now {
    items: VecDeque<Value>,
    /// How often a notifier was told something, and up to where each node has heard it.
    sent: u64,
    heard: HashMap<u32, u64>,
    users: u32,
    closed: bool,
    taking: i32,
    putting: i32,
}
pub struct Queue {
    name: String,
    most: usize,
    now: Mutex<Now>,
    bell: Condvar,
}
/// What the wire carries.
#[derive(Clone)]
pub struct Ref(Arc<Queue>);
impl PartialEq for Ref { fn eq(&self, o: &Ref) -> bool { Arc::ptr_eq(&self.0, &o.0) } }
impl std::fmt::Debug for Ref { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "queue {}", self.0.name) } }
impl Ref { pub fn shown(&self) -> String { if self.0.name.is_empty() { "a queue".into() } else { format!("queue “{}”", self.0.name) } } }

/// The named ones of a program.
#[derive(Default)]
pub struct All(Mutex<HashMap<(bool, String), Ref>>);

fn array(v: Vec<Value>) -> Value {
    match v.first() { Some(Value::Num(_)) => Value::array(&Type::Dbl, v), Some(Value::Int(_)) => Value::array(&Type::I32, v), Some(_) => Value::List(Arc::new(v)), None => Value::Empty }
}

impl Queue {
    /// Waits until `f` has something to give; −1 ms: for ever. None: the time is over.
    fn wait<R>(&self, ms: i32, halt: &AtomicBool, count: fn(&mut Now) -> &mut i32, mut f: impl FnMut(&mut Now) -> Option<R>) -> Result<Option<R>, String> {
        let end = (ms >= 0).then(|| Instant::now() + Duration::from_millis(ms as u64));
        let mut now = self.now.lock().unwrap();
        *count(&mut now) += 1;
        let got = loop {
            if now.closed { break Err("The queue or notifier was released.".to_string()) }
            if let Some(r) = f(&mut now) { break Ok(Some(r)) }
            if halt.load(Relaxed) { break Err("The program was stopped.".into()) }
            let left = end.map_or(Duration::from_millis(20), |e| e.saturating_duration_since(Instant::now()).min(Duration::from_millis(20)));
            if left.is_zero() { break Ok(None) }
            now = self.bell.wait_timeout(now, left).unwrap().0;
        };
        *count(&mut now) -= 1;
        drop(now);
        if matches!(got, Ok(Some(_))) { self.bell.notify_all() }
        got
    }
}

/// Does what the block says. Empty stands for the default of the output's type.
pub fn act(a: Act, node: u32, x: &[Value], all: &All, halt: &AtomicBool) -> Result<Vec<Value>, String> {
    use Act::*;
    if matches!(a, Obtain | NoteObtain) {
        let (notes, name) = (a == NoteObtain, x[1].str().to_string());
        let new = || Ref(Arc::new(Queue { name: name.clone(), most: x.get(2).map_or(-1, |v| v.int()).try_into().ok().filter(|n| *n > 0).unwrap_or(usize::MAX), now: Mutex::default(), bell: Condvar::new() }));
        let (q, made) = if name.is_empty() { (new(), true) } else {
            let mut all = all.0.lock().unwrap();
            let old = all.get(&(notes, name.clone())).filter(|q| !q.0.now.lock().unwrap().closed).cloned();
            let made = old.is_none();
            let q = old.unwrap_or_else(new);
            all.insert((notes, name.clone()), q.clone());
            (q, made)
        };
        q.0.now.lock().unwrap().users += 1;
        return Ok(vec![Value::Queue(q), Value::Bool(made)]);
    }
    let Value::Queue(Ref(q)) = &x[0] else { return Err("There is no queue here. Was Obtain Queue run before?".into()) };
    let open = || { let now = q.now.lock().unwrap(); if now.closed { Err("The queue or notifier was released.".to_string()) } else { Ok(now) } };
    let over = |r: Option<Value>| vec![r.clone().unwrap_or(Value::Empty), Value::Bool(r.is_none())];
    Ok(match a {
        Put | PutFront => {
            let done = q.wait(x[2].int(), halt, |n| &mut n.putting, |n| (n.items.len() < q.most).then(|| if a == Put { n.items.push_back(x[1].clone()) } else { n.items.push_front(x[1].clone()) }))?;
            vec![Value::Bool(done.is_none())]
        }
        PutLossy => {
            let mut now = open()?;
            let lost = if now.items.len() >= q.most { now.items.pop_front() } else { None };
            now.items.push_back(x[1].clone());
            drop(now);
            q.bell.notify_all();
            vec![lost.clone().unwrap_or(Value::Empty), Value::Bool(lost.is_some())]
        }
        Get => over(q.wait(x[1].int(), halt, |n| &mut n.taking, |n| n.items.pop_front())?),
        Peek => over(q.wait(x[1].int(), halt, |n| &mut n.taking, |n| n.items.front().cloned())?),
        Flush => { let v = std::mem::take(&mut open()?.items); q.bell.notify_all(); vec![array(v.into())] }
        Status => {
            let now = open()?;
            vec![Value::Int(now.items.len() as i32), Value::Int(i32::try_from(q.most).unwrap_or(-1)), Value::Int(now.taking), Value::Int(now.putting), Value::text(q.name.clone())]
        }
        Release | NoteRelease => {
            let mut now = open()?;
            now.users = now.users.saturating_sub(1);
            if x[1].flag() || now.users == 0 { now.closed = true }
            let rest: Vec<Value> = if now.closed { std::mem::take(&mut now.items).into() } else { now.items.iter().cloned().collect() };
            drop(now);
            q.bell.notify_all();
            vec![Value::text(q.name.clone()), if a == Release { array(rest) } else { rest.into_iter().next().unwrap_or(Value::Empty) }]
        }
        NoteSend => {
            let mut now = open()?;
            now.items = VecDeque::from([x[1].clone()]);
            now.sent += 1;
            drop(now);
            q.bell.notify_all();
            vec![]
        }
        NoteWait => {
            if x[2].flag() { let mut now = open()?; let s = now.sent; now.heard.insert(node, s); }
            over(q.wait(x[1].int(), halt, |n| &mut n.taking, |n| {
                if n.sent <= n.heard.get(&node).copied().unwrap_or(0) { return None }
                let v = n.items.front().cloned()?;
                n.heard.insert(node, n.sent);
                Some(v)
            })?)
        }
        NoteCancel => vec![open()?.items.pop_front().unwrap_or(Value::Empty)],
        Obtain | NoteObtain => unreachable!(),
    })
}
