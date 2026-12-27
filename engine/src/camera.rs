//! The live camera. The window's page holds it, as a web page does on every
//! system; here the program says which one it wants, and waits for pictures.
use crate::image::Image;
use crate::value::Value;
use serde_json::{Value as Json, json};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

#[derive(Clone, PartialEq)]
struct Want { name: String, w: usize, h: usize }

#[derive(Default)]
struct Now {
    want: Option<Want>,
    /// Counts what was wanted, so that a picture for the one before is told apart.
    id: u64,
    /// The page that has the camera, and when it was heard last.
    by: Option<(String, Instant)>,
    /// The user is being asked whether the camera may be used.
    asking: bool,
    fault: Option<String>,
    names: Vec<String>,
    frame: Option<(u64, Instant, Arc<Image>)>,
    count: u64,
    /// The last picture that a block took, and by block.
    taken: u64,
    seen: HashMap<u32, u64>,
}
#[derive(Default)]
pub struct Camera { now: Mutex<Now>, news: Condvar }

/// A page that has not been heard for so long has lost the camera.
const GONE: Duration = Duration::from_secs(4);

impl Camera {
    fn lock(&self) -> MutexGuard<'_, Now> { self.now.lock().unwrap_or_else(|e| e.into_inner()) }
    fn wait<'a>(&self, g: MutexGuard<'a, Now>) -> MutexGuard<'a, Now> { self.news.wait_timeout(g, Duration::from_millis(50)).unwrap_or_else(|e| e.into_inner()).0 }

    /// The next picture that this block has not had: name, width, height,
    /// mirrored, seconds to wait at most.
    pub fn take(&self, block: u32, x: &[Value], halt: &AtomicBool) -> Result<Vec<Value>, String> {
        let (w, h) = (x[1].int(), x[2].int());
        if !(16..=4096).contains(&w) || !(16..=4096).contains(&h) { return Err(format!("A camera picture of {w} × {h} is not possible. Each side can be 16 to 4096 pixels.")) }
        let want = Want { name: x[0].str().trim().to_string(), w: w as usize, h: h as usize };
        let most = Duration::from_secs_f64(if x[4].num().is_finite() { x[4].num().clamp(0.0, 3600.0) } else { 3600.0 });
        let mut now = self.lock();
        if now.want.as_ref() != Some(&want) {
            *now = Now { id: now.id + 1, want: Some(want.clone()), names: std::mem::take(&mut now.names), count: now.count, seen: std::mem::take(&mut now.seen), taken: now.count, ..Now::default() };
            self.news.notify_all();
        }
        let id = now.id;
        let mut begin = Instant::now();
        loop {
            if halt.load(Relaxed) { return Err("The program was stopped.".into()) }
            // Closed, or another block wants another one.
            if now.id != id { return Err("The camera was closed, or set up differently, while a block waited for its picture.".into()) }
            if let Some(f) = now.fault.take() {
                // The next try opens it anew.
                (now.want, now.by) = (None, None);
                return Err(f);
            }
            let seen = now.seen.get(&block).copied().unwrap_or(0);
            if let Some((n, at, m)) = now.frame.clone().filter(|f| f.0 > seen) {
                now.seen.insert(block, n);
                now.taken = now.taken.max(n);
                self.news.notify_all();
                let names = Value::from_json(&crate::value::Type::Str.arr(), &json!(now.names));
                drop(now);
                let m = if x[3].flag() { Arc::new(mirrored(&m)) } else { m };
                return Ok(vec![Value::Img(m), Value::Int(n.min(i32::MAX as u64) as i32), Value::Num(at.elapsed().as_secs_f64()), names]);
            }
            if now.asking { begin = Instant::now() }
            if begin.elapsed() > most { return Err(format!("No picture came from the camera within {} s.", (most.as_secs_f64() * 10.0).round() / 10.0)) }
            now = self.wait(now);
        }
    }
    pub fn close(&self) {
        let mut now = self.lock();
        *now = Now { id: now.id + 1, count: now.count, taken: now.count, ..Now::default() };
        self.news.notify_all();
    }
    /// For the pages: what is wanted, and whether one of them has it in hand.
    pub fn wanted(&self) -> Option<Json> {
        let now = self.lock();
        now.want.as_ref().map(|w| json!({ "id": now.id, "name": w.name, "w": w.w, "h": w.h, "held": now.by.as_ref().is_some_and(|b| b.1.elapsed() < GONE) }))
    }
    /// What a page says: that it takes the camera, that it is asking, what went
    /// wrong, or a picture. The answer: whether it is to go on. After a picture
    /// it comes once that was taken, so that none is sent for nothing, but
    /// soon enough that a slow loop still gets a fresh one.
    pub fn told(&self, a: &Json, over: impl Fn() -> bool) -> Result<bool, String> {
        let page = a["page"].as_str().unwrap_or("");
        let picture = match a["px"].as_str() {
            Some(px) => {
                let (w, h) = (a["w"].as_u64().unwrap_or(0) as usize, a["h"].as_u64().unwrap_or(0) as usize);
                let px = bytes(px).filter(|b| (1..=4096).contains(&w) && (1..=4096).contains(&h) && b.len() == w * h * 3).ok_or("This is not a whole picture.")?;
                Some(Arc::new(Image::new(w, h, 3, px.iter().map(|v| *v as f32).collect())))
            }
            None => None,
        };
        let mut now = self.lock();
        let mine = |now: &Now| now.want.is_some() && now.id == a["id"].as_u64().unwrap_or(0) && now.by.as_ref().is_none_or(|b| b.0 == page || b.1.elapsed() > GONE) && !over();
        if !mine(&now) { return Ok(false) }
        now.by = Some((page.into(), Instant::now()));
        now.asking = a["asking"] == true;
        if let Some(l) = a["names"].as_array() { now.names = l.iter().filter_map(Json::as_str).map(String::from).collect() }
        if let Some(f) = a["fault"].as_str() { now.fault = Some(f.into()); self.news.notify_all(); return Ok(false) }
        let Some(m) = picture else { return Ok(true) };
        now.count += 1;
        let n = now.count;
        now.frame = Some((n, Instant::now(), m));
        self.news.notify_all();
        let late = Instant::now() + Duration::from_millis(250);
        while now.taken < n && mine(&now) && Instant::now() < late { now = self.wait(now) }
        Ok(mine(&now))
    }
}

fn mirrored(m: &Image) -> Image {
    Image::new(m.w, m.h, m.n, m.px.chunks_exact(m.w * m.n).flat_map(|r| r.chunks_exact(m.n).rev().flatten().copied()).collect())
}
/// Out of base64.
fn bytes(s: &str) -> Option<Vec<u8>> {
    let s = s.trim_end_matches('=').as_bytes();
    let mut out = Vec::with_capacity(s.len() * 3 / 4 + 3);
    for c in s.chunks(4) {
        let mut v = 0u32;
        for q in c {
            v = v << 6 | match q { b'A'..=b'Z' => q - b'A', b'a'..=b'z' => q - b'a' + 26, b'0'..=b'9' => q - b'0' + 52, b'+' => 62, b'/' => 63, _ => return None } as u32;
        }
        if c.len() == 1 { return None }
        v <<= 6 * (4 - c.len());
        out.extend_from_slice(&v.to_be_bytes()[1..c.len()]);
    }
    Some(out)
}
