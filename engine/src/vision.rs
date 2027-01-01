//! Pictures: making, changing, measuring and searching them.
use crate::image::Image;
use crate::maths::Rule::{self, Do};
use crate::maths::{arr, i, mat, n, put};
use crate::seek::{self, Shades};
use crate::value::*;
use crate::letters;
use rustfft::{FftPlanner, num_complex::Complex};
use std::f64::consts::PI;
use std::sync::Arc;
pub mod more;

type Made = Result<Vec<Value>, String>;
fn pic(v: &Value) -> Result<&Image, String> { if let Value::Img(m) = v { Ok(m) } else { Err("There is no picture on the wire.".into()) } }
fn out(w: usize, h: usize, n: usize, px: Vec<f32>) -> Made { Ok(vec![Value::Img(Arc::new(Image::new(w, h, n, px)))]) }
fn like(m: &Image, px: Vec<f32>) -> Made { out(m.w, m.h, m.n, px) }
fn each(m: &Image, f: impl Fn(f32) -> f32) -> Made { like(m, m.px.iter().map(|v| f(*v)).collect()) }
fn sized(w: &Value, h: &Value) -> Result<(usize, usize), String> {
    let (w, h) = (w.int(), h.int());
    if w < 1 || h < 1 || w as usize * h as usize > crate::image::MOST { return Err(format!("A picture of {w} × {h} pixels cannot be made.")) }
    Ok((w as usize, h as usize))
}
/// Works on each of the colours by itself.
fn planes(m: &Image, f: impl Fn(&[f32]) -> Vec<f32> + Sync) -> Vec<f32> {
    if m.n == 1 { return f(&m.px) }
    let one = |c: usize| f(&m.px.iter().skip(c).step_by(m.n).copied().collect::<Vec<_>>());
    // The colours do not need each other.
    let all: Vec<Vec<f32>> = if m.px.len() < 30_000 { (0..m.n).map(one).collect() } else { std::thread::scope(|s| { let t: Vec<_> = (0..m.n).map(|c| { let one = &one; s.spawn(move || one(c)) }).collect(); t.into_iter().map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect() }) };
    (0..m.w * m.h * m.n).map(|k| all[k % m.n][k / m.n]).collect()
}
fn shades(m: &Image) -> Shades { Shades { w: m.w, h: m.h, px: m.grey().into_owned() } }
fn colour(v: &Value) -> [f32; 3] { let c = v.int(); [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32] }
fn is_grey(c: [f32; 3]) -> bool { c[0] == c[1] && c[1] == c[2] }
/// Turned into a colour picture if what is drawn is no grey.
fn paper(m: &Image, c: [f32; 3]) -> Image {
    if m.n == 3 || is_grey(c) { return Image::new(m.w, m.h, m.n, m.px.clone()) }
    let (a, b) = m.range();
    Image::new(m.w, m.h, 3, m.px.iter().flat_map(|v| [if b > 255.0 { (v - a) * 255.0 / (b - a) } else { *v }; 3]).collect())
}
fn dot(m: &mut Image, x: i64, y: i64, c: [f32; 3], part: f32) {
    if x < 0 || y < 0 || x >= m.w as i64 || y >= m.h as i64 { return }
    let at = (y as usize * m.w + x as usize) * m.n;
    for k in 0..m.n { m.px[at + k] += (c[k] - m.px[at + k]) * part }
}
/// A line as thick as `t`, with soft edges.
fn line(m: &mut Image, (x1, y1, x2, y2): (f64, f64, f64, f64), t: f64, c: [f32; 3]) {
    if ![x1, y1, x2, y2, t].iter().all(|v| v.is_finite()) { return }
    let (r, dx, dy) = (t.max(1.0) / 2.0, x2 - x1, y2 - y1);
    let len = (dx * dx + dy * dy).max(1e-12);
    let clip = |v: f64, most: usize| v.clamp(-1.0, most as f64) as i64;
    for y in clip(y1.min(y2) - r - 1.0, m.h)..=clip(y1.max(y2) + r + 1.0, m.h) {
        for x in clip(x1.min(x2) - r - 1.0, m.w)..=clip(x1.max(x2) + r + 1.0, m.w) {
            let (px, py) = (x as f64 - x1, y as f64 - y1);
            let q = ((px * dx + py * dy) / len).clamp(0.0, 1.0);
            let part = r + 0.5 - (px - q * dx).hypot(py - q * dy);
            if part > 0.0 { dot(m, x, y, c, part.min(1.0) as f32) }
        }
    }
}
fn frame(m: &mut Image, (x, y, w, h): (f64, f64, f64, f64), t: f64, c: [f32; 3]) {
    let (a, b) = (x + w, y + h);
    for q in [(x, y, a, y), (a, y, a, b), (a, b, x, b), (x, b, x, y)] { line(m, q, t, c) }
}
/// Text with its middle, or its upper left corner, at a place; `size` high.
#[allow(clippy::too_many_arguments)]
fn text(m: &mut Image, s: &str, x: f64, y: f64, size: f64, turn: f64, middle: bool, c: [f32; 3]) {
    let all: Vec<char> = s.chars().collect();
    let k = 7.0 / size.max(3.0);
    let (sin, cos) = turn.to_radians().sin_cos();
    let (w, h) = (letters::wide(s), 7.0);
    let far = (w.hypot(h) / k) + 2.0;
    let (ox, oy) = if middle { (w / 2.0, h / 2.0) } else { (0.0, 0.0) };
    if !(x.is_finite() && y.is_finite()) { return }
    let clip = |v: f64, most: usize| v.clamp(0.0, most as f64) as i64;
    for py in clip(y - far, m.h)..clip(y + far + 1.0, m.h) {
        for px in clip(x - far, m.w)..clip(x + far + 1.0, m.w) {
            let hit = (0..9).filter(|q| {
                let (u, v) = (px as f64 - x + (q % 3) as f64 / 3.0 - 1.0 / 3.0, py as f64 - y + (q / 3) as f64 / 3.0 - 1.0 / 3.0);
                letters::ink(&all, (u * cos - v * sin) * k + ox, (u * sin + v * cos) * k + oy)
            }).count();
            if hit > 0 { dot(m, px, py, c, hit as f32 / 9.0) }
        }
    }
}
/// The shade between the pixels; outside, that of the edge.
fn soft(m: &Image, c: usize, x: f64, y: f64) -> f32 {
    let (x, y) = (x.clamp(0.0, (m.w - 1) as f64), y.clamp(0.0, (m.h - 1) as f64));
    let (a, b) = (x as usize, y as usize);
    let (a2, b2, u, v) = ((a + 1).min(m.w - 1), (b + 1).min(m.h - 1), (x - a as f64) as f32, (y - b as f64) as f32);
    let q = |x: usize, y: usize| m.px[(y * m.w + x) * m.n + c];
    (q(a, b) * (1.0 - u) + q(a2, b) * u) * (1.0 - v) + (q(a, b2) * (1.0 - u) + q(a2, b2) * u) * v
}

// Filters

/// Each pixel by itself, on all the processor's cores if there is enough to do.
fn shared(n: usize, much: usize, f: impl Fn(usize) -> f32 + Sync) -> Vec<f32> {
    let many = std::thread::available_parallelism().map_or(1, |n| n.get()).min(n * much / 200_000);
    if many < 2 { return (0..n).map(f).collect() }
    let mut out = vec![0f32; n];
    let part = n.div_ceil(many);
    std::thread::scope(|s| for (k, o) in out.chunks_mut(part).enumerate() { let f = &f; s.spawn(move || o.iter_mut().enumerate().for_each(|(q, o)| *o = f(k * part + q))); });
    out
}
/// Along the rows, then along the columns.
fn separable(p: &[f32], w: usize, k: &[f32]) -> Vec<f32> {
    let (h, r) = (p.len() / w, k.len() / 2);
    let mut a = vec![0f32; p.len()];
    let mut row = vec![0f32; w + 2 * r];
    for (o, l) in a.chunks_exact_mut(w).zip(p.chunks_exact(w)) {
        row[..r].fill(l[0]);
        row[r..r + w].copy_from_slice(l);
        row[r + w..].fill(l[w - 1]);
        for (q, k) in k.iter().enumerate() { for (o, v) in o.iter_mut().zip(&row[q..]) { *o += v * k } }
    }
    let mut b = vec![0f32; p.len()];
    for (y, o) in b.chunks_exact_mut(w).enumerate() {
        for (q, k) in k.iter().enumerate() {
            let from = (y + q).saturating_sub(r).min(h - 1) * w;
            for (o, v) in o.iter_mut().zip(&a[from..from + w]) { *o += v * k }
        }
    }
    b
}
fn gauss(p: &[f32], w: usize, sigma: f64) -> Vec<f32> {
    if sigma.is_nan() || sigma <= 0.05 { return p.to_vec() }
    let h = p.len() / w;
    // Wider than the picture makes no difference.
    let sigma = sigma.min(w.max(h) as f64);
    // A wide one works just as well on a smaller picture.
    if sigma > 8.0 && w > 32 && h > 32 {
        let (hw, hh) = (w.div_ceil(2), h.div_ceil(2));
        let s: Vec<f32> = (0..hw * hh).map(|k| { let (x, y) = (k % hw * 2, k / hw * 2); let (a, b) = ((x + 1).min(w - 1), (y + 1).min(h - 1)); (p[y * w + x] + p[y * w + a] + p[b * w + x] + p[b * w + a]) / 4.0 }).collect();
        let s = Image::new(hw, hh, 1, gauss(&s, hw, sigma / 2.0));
        return shared(p.len(), 8, |k| soft(&s, 0, (k % w) as f64 / 2.0 - 0.25, (k / w) as f64 / 2.0 - 0.25));
    }
    let r = (sigma * 3.5).ceil() as i32;
    let k: Vec<f32> = (-r..=r).map(|q| (-(q * q) as f64 / (2.0 * sigma * sigma)).exp() as f32).collect();
    let s: f32 = k.iter().sum();
    separable(p, w, &k.iter().map(|v| v / s).collect::<Vec<_>>())
}
/// Sums over boxes, `r` to each side; fewer pixels at the edge.
fn boxes(p: &[f32], w: usize, r: usize) -> Vec<f32> {
    let h = p.len() / w;
    let mut t = vec![0f64; (w + 1) * (h + 1)];
    for y in 0..h { let mut s = 0.0; for x in 0..w { s += p[y * w + x] as f64; t[(y + 1) * (w + 1) + x + 1] = t[y * (w + 1) + x + 1] + s } }
    (0..p.len()).map(|k| {
        let (x, y) = (k % w, k / w);
        let (a, b, c, d) = (x.saturating_sub(r), (x + r + 1).min(w), y.saturating_sub(r), (y + r + 1).min(h));
        ((t[d * (w + 1) + b] - t[c * (w + 1) + b] - t[d * (w + 1) + a] + t[c * (w + 1) + a]) / ((b - a) * (d - c)) as f64) as f32
    }).collect()
}
/// The window slides along each row: what leaves it and what comes in is counted
/// by its place among all values of the picture, in steps of 64 and 4096 too.
fn median(p: &[f32], w: usize, r: usize) -> Vec<f32> {
    let h = p.len() / w;
    let mut all = p.to_vec();
    all.sort_unstable_by(f32::total_cmp);
    all.dedup_by(|a, b| a.to_bits() == b.to_bits());
    let rank: Vec<u32> = p.iter().map(|v| all.partition_point(|q| q.total_cmp(v).is_lt()) as u32).collect();
    let (mut fine, mut mid, mut wide) = (vec![0u32; all.len()], vec![0u32; all.len() / 64 + 1], vec![0u32; all.len() / 4096 + 1]);
    let mut out = Vec::with_capacity(p.len());
    for y in 0..h {
        let (top, end) = (y.saturating_sub(r), (y + r).min(h - 1));
        let (mut from, mut to) = (0, 0);
        for x in 0..w + 1 {
            // After the last pixel of a row the window is emptied.
            let (a, b) = if x < w { (x.saturating_sub(r), (x + r + 1).min(w)) } else { (to, to) };
            while to < b { for q in top..=end { let k = rank[q * w + to] as usize; fine[k] += 1; mid[k / 64] += 1; wide[k / 4096] += 1 } to += 1 }
            while from < a { for q in top..=end { let k = rank[q * w + from] as usize; fine[k] -= 1; mid[k / 64] -= 1; wide[k / 4096] -= 1 } from += 1 }
            if x == w { break }
            let (mut left, mut k) = (((to - from) * (end - top + 1) / 2) as u32, 0);
            while wide[k] <= left { left -= wide[k]; k += 1 }
            k *= 64;
            while mid[k] <= left { left -= mid[k]; k += 1 }
            k *= 64;
            while fine[k] <= left { left -= fine[k]; k += 1 }
            out.push(all[k]);
        }
    }
    out
}
fn slopes(p: &[f32], w: usize) -> Vec<(f32, f32)> {
    let h = p.len() / w;
    let at = |x: isize, y: isize| p[y.clamp(0, h as isize - 1) as usize * w + x.clamp(0, w as isize - 1) as usize];
    (0..p.len()).map(|k| {
        let (x, y) = ((k % w) as isize, (k / w) as isize);
        let q = |a, b| at(x + a, y + b);
        ((q(1, -1) + 2.0 * q(1, 0) + q(1, 1) - q(-1, -1) - 2.0 * q(-1, 0) - q(-1, 1)) / 8.0, (q(-1, 1) + 2.0 * q(0, 1) + q(1, 1) - q(-1, -1) - 2.0 * q(0, -1) - q(1, -1)) / 8.0)
    }).collect()
}
fn fft2(v: &mut [Complex<f64>], w: usize, back: bool) {
    let h = v.len() / w;
    let mut p = FftPlanner::new();
    let (fw, fh) = if back { (p.plan_fft_inverse(w), p.plan_fft_inverse(h)) } else { (p.plan_fft_forward(w), p.plan_fft_forward(h)) };
    v.chunks_exact_mut(w).for_each(|r| fw.process(r));
    let mut c = vec![Complex::default(); h];
    for x in 0..w { for y in 0..h { c[y] = v[y * w + x] } fh.process(&mut c); for y in 0..h { v[y * w + x] = c[y] } }
}
/// Less towards the edges, so that they make no lines of their own.
fn faded(m: &Image) -> Vec<Complex<f64>> {
    let g = m.grey();
    let mean = g.iter().map(|v| *v as f64).sum::<f64>() / g.len() as f64;
    let win = |k: usize, n: usize| 0.5 - 0.5 * (2.0 * PI * (k as f64 + 0.5) / n as f64).cos();
    g.iter().enumerate().map(|(k, v)| Complex::new((*v as f64 - mean) * win(k % m.w, m.w) * win(k / m.w, m.h), 0.0)).collect()
}

// Black and white

/// Which pixels count: all above half.
fn lit(m: &Image) -> Vec<bool> { let half = m.range().1 / 2.0; m.grey().iter().map(|v| *v > half).collect() }
fn black(w: usize, b: &[bool]) -> Made { out(w, b.len() / w, 1, b.iter().map(|b| if *b { 255.0 } else { 0.0 }).collect()) }
/// How far each pixel is from the next dark one (or lit one), squared.
fn distance(b: &[bool], w: usize, edge: bool) -> Vec<f32> {
    let h = b.len() / w;
    // After Felzenszwalb and Huttenlocher: the lowest of many parabolas.
    let lowest = |f: &[f64]| -> Vec<f64> {
        let n = f.len();
        let (mut v, mut z, mut k) = (vec![0usize; n], vec![0f64; n + 1], 0);
        (z[0], z[1]) = (f64::NEG_INFINITY, f64::INFINITY);
        for q in 1..n {
            let cut = |p: usize| ((f[q] + (q * q) as f64) - (f[p] + (p * p) as f64)) / (2 * (q - p)) as f64;
            let mut s = cut(v[k]);
            while s <= z[k] && k > 0 { k -= 1; s = cut(v[k]) }
            if s > z[k] { k += 1 }
            v[k] = q;
            (z[k], z[k + 1]) = (if k == 0 { f64::NEG_INFINITY } else { s }, f64::INFINITY);
        }
        k = 0;
        (0..n).map(|q| { while z[k + 1] < q as f64 { k += 1 } (q as f64 - v[k] as f64).powi(2) + f[v[k]] }).collect()
    };
    let far = 1e12;
    let mut d: Vec<f64> = b.iter().map(|b| if *b { far } else { 0.0 }).collect();
    for x in 0..w { let c = lowest(&(0..h).map(|y| d[y * w + x]).collect::<Vec<_>>()); for y in 0..h { d[y * w + x] = c[y] } }
    for r in d.chunks_exact_mut(w) { let c = lowest(r); r.copy_from_slice(&c) }
    d.iter().enumerate().map(|(k, v)| {
        let (x, y) = (k % w, k / w);
        let rim = if edge { (x + 1).min(y + 1).min(w - x).min(h - y).pow(2) as f64 } else { far };
        v.min(rim) as f32
    }).collect()
}
fn grown(b: &[bool], w: usize, r: f64) -> Vec<bool> { let d = distance(&b.iter().map(|b| !b).collect::<Vec<_>>(), w, false); d.iter().map(|d| *d as f64 <= r * r + 1e-3).collect() }
fn shrunk(b: &[bool], w: usize, r: f64) -> Vec<bool> { distance(b, w, false).iter().map(|d| *d as f64 > r * r + 1e-3).collect() }
/// Numbers for each piece that hangs together, from 1; and how many.
fn pieces(b: &[bool], w: usize, corners: bool) -> (Vec<u32>, usize) {
    let h = b.len() / w;
    let (mut mark, mut count, mut open) = (vec![0u32; b.len()], 0, vec![]);
    for k in 0..b.len() {
        if !b[k] || mark[k] > 0 { continue }
        count += 1;
        mark[k] = count;
        open.push(k);
        while let Some(k) = open.pop() {
            let (x, y) = (k % w, k / w);
            for q in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for p in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    let j = q * w + p;
                    if b[j] && mark[j] == 0 && (corners || p == x || q == y) { mark[j] = count; open.push(j) }
                }
            }
        }
    }
    (mark, count as usize)
}
fn holes(b: &[bool], w: usize) -> Vec<bool> {
    let h = b.len() / w;
    let (m, c) = pieces(&b.iter().map(|b| !b).collect::<Vec<_>>(), w, false);
    let mut out = vec![false; c + 1];
    for (k, v) in m.iter().enumerate() { if k % w == 0 || k % w == w - 1 || k / w == 0 || k / w == h - 1 { out[*v as usize] = true } }
    out[0] = false;
    m.iter().zip(b).map(|(m, b)| *b || !out[*m as usize]).collect()
}
/// Cuts pieces that touch where they are narrow: from their inner points outward.
fn split(b: &[bool], w: usize, soft: f64) -> Vec<bool> {
    let h = b.len() / w;
    let d: Vec<f32> = gauss(&distance(b, w, true).iter().map(|d| d.sqrt()).collect::<Vec<_>>(), w, soft);
    let mut order: Vec<usize> = (0..b.len()).filter(|k| b[*k]).collect();
    order.sort_by(|a, b| d[*b].total_cmp(&d[*a]));
    let around = |k: usize| { let (x, y) = (k % w, k / w); (y.saturating_sub(1)..=(y + 1).min(h - 1)).flat_map(move |q| (x.saturating_sub(1)..=(x + 1).min(w - 1)).map(move |p| q * w + p)) };
    let (mut mark, mut peak): (Vec<u32>, Vec<f32>) = (vec![0; b.len()], vec![0.0]);
    let mut into: Vec<u32> = vec![0];
    fn root(into: &[u32], mut k: u32) -> u32 { while into[k as usize] != k { k = into[k as usize] } k }
    let mut cut = vec![false; b.len()];
    for k in order {
        let mut near: Vec<u32> = around(k).map(|j| mark[j]).filter(|m| *m > 0).map(|m| root(&into, m)).collect();
        near.sort_unstable();
        near.dedup();
        match near[..] {
            [] => { peak.push(d[k]); into.push(into.len() as u32); mark[k] = into.len() as u32 - 1 }
            [one] => mark[k] = one,
            _ => {
                // A small hill beside a higher one is not a piece of its own.
                let main = *near.iter().max_by(|a, b| peak[**a as usize].total_cmp(&peak[**b as usize])).unwrap();
                let mut apart = 0;
                for q in near { if q != main { if peak[q as usize] - d[k] < 0.75 + 0.1 * peak[q as usize] { into[q as usize] = main } else { apart += 1 } } }
                if apart > 0 { cut[k] = true } else { mark[k] = main }
            }
        }
    }
    b.iter().zip(&cut).map(|(b, c)| *b && !c).collect()
}
/// The level that parts dark and bright best (Otsu).
fn level(p: &[f32], (a, b): (f32, f32)) -> f32 {
    let mut count = [0f64; 256];
    for v in p { count[((v - a) / (b - a) * 255.0) as usize] += 1.0 }
    let (n, sum) = (p.len() as f64, count.iter().enumerate().map(|(k, c)| k as f64 * c).sum::<f64>());
    let (mut w, mut s, mut best) = (0.0, 0.0, (0.0, 0.0, 0.0));
    for (k, c) in count.iter().enumerate() {
        w += c;
        s += k as f64 * c;
        if w == 0.0 || w == n { continue }
        let q = w * (n - w) * (s / w - (sum - s) / (n - w)).powi(2);
        // Between two hills far apart many levels are as good: their middle.
        if q > best.0 * (1.0 + 1e-9) { best = (q, k as f64, k as f64) } else if q >= best.0 * (1.0 - 1e-9) { best.2 = k as f64 }
    }
    a + ((best.1 + best.2) / 2.0 + 0.5) as f32 * (b - a) / 255.0
}

// Pictures to try things with

struct Dice(u64);
impl Dice {
    fn new(s: i64) -> Dice { Dice((s as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x5851_f42d_4c95_7f2d) }
    fn next(&mut self) -> f64 { self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15); let mut z = self.0; z = (z ^ z >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9); z = (z ^ z >> 27).wrapping_mul(0x94d0_49bb_1331_11eb); (z ^ z >> 31) as f64 / u64::MAX as f64 }
    fn between(&mut self, a: f64, b: f64) -> f64 { a + (b - a) * self.next() }
    fn bell(&mut self) -> f64 { (-2.0 * self.next().max(1e-12).ln()).sqrt() * (2.0 * PI * self.next()).cos() }
}
fn noisy(px: &mut [f32], much: f64, d: &mut Dice) { if much > 0.0 { px.iter_mut().for_each(|v| *v = (*v as f64 + d.bell() * much).clamp(0.0, 255.0) as f32) } }
/// A round spot with a soft edge.
fn disc(m: &mut Image, x: f64, y: f64, r: f64, c: [f32; 3]) { line(m, (x, y, x, y), 2.0 * r, c) }
fn sample(which: i32, seed: i64) -> Image {
    let mut d = Dice::new(seed);
    let blank = |w: usize, h: usize, v: f32| Image::new(w, h, 1, vec![v; w * h]);
    match which {
        // Letters all over, one word of each.
        1 => {
            let mut m = blank(400, 300, 232.0);
            for (k, s) in ["VICRAFT", "SAMPLE A7", "LabVIEW", "XPS 42", "TiO2", "Arduino", "10 um", "STOP"].iter().enumerate() {
                let (x, y) = (105.0 + 195.0 * (k % 2) as f64 + d.between(-18.0, 18.0), 42.0 + 72.0 * (k / 2) as f64 + d.between(-9.0, 9.0));
                text(&mut m, s, x, y, d.between(17.0, 25.0), 0.0, true, [30.0; 3]);
            }
            noisy(&mut m.px, 5.0, &mut d);
            m
        }
        // Bright coins, some of them touching.
        2 => {
            let mut m = blank(400, 300, 48.0);
            let mut all: Vec<(f64, f64, f64)> = vec![];
            for _ in 0..900 {
                let r = [17.0, 22.0, 27.0][(d.next() * 2.999) as usize];
                let (x, y) = (d.between(r + 4.0, 396.0 - r), d.between(r + 4.0, 296.0 - r));
                if all.len() < 24 && all.iter().all(|c| (c.0 - x).hypot(c.1 - y) > c.2 + r - 1.5) { all.push((x, y, r)) }
            }
            for (x, y, r) in all { disc(&mut m, x, y, r, [d.between(165.0, 215.0) as f32; 3]); disc(&mut m, x, y, r * 0.72, [d.between(150.0, 180.0) as f32; 3]) }
            m.px = gauss(&m.px, 400, 0.8);
            noisy(&mut m.px, 6.0, &mut d);
            m
        }
        // Grains of a metal, dark lines between them.
        3 => {
            let all: Vec<(f64, f64, f64)> = (0..70).map(|_| (d.between(0.0, 400.0), d.between(0.0, 300.0), d.between(120.0, 215.0))).collect();
            let mut m = blank(400, 300, 0.0);
            for k in 0..m.px.len() {
                let (x, y) = ((k % 400) as f64, (k / 400) as f64);
                let (mut a, mut b) = ((1e9, 0), (1e9, 0));
                for (q, g) in all.iter().enumerate() { let r = (g.0 - x).hypot(g.1 - y); if r < a.0 { b = a; a = (r, q) } else if r < b.0 { b = (r, q) } }
                m.px[k] = if b.0 - a.0 < 2.6 { 40.0 } else { all[a.1].2 as f32 };
            }
            m.px = gauss(&m.px, 400, 0.8);
            noisy(&mut m.px, 5.0, &mut d);
            m
        }
        // Small particles, as in an electron microscope, on an uneven ground.
        4 => {
            let mut m = blank(400, 300, 0.0);
            for k in 0..m.px.len() { let (x, y) = ((k % 400) as f64 / 400.0, (k / 400) as f64 / 300.0); m.px[k] = (170.0 + 45.0 * x - 30.0 * y) as f32 }
            let mut all: Vec<(f64, f64, f64)> = vec![];
            for _ in 0..3000 {
                let r = (6.0 + 1.6 * d.bell()).clamp(3.0, 11.0);
                let (x, y) = (d.between(r, 400.0 - r), d.between(r, 300.0 - r));
                if all.len() < 85 && all.iter().all(|c| (c.0 - x).hypot(c.1 - y) > c.2 + r + 2.5) { all.push((x, y, r)) }
            }
            for (x, y, r) in all { let c = m.px[y as usize * 400 + x as usize] - 95.0; disc(&mut m, x, y, r, [c; 3]) }
            m.px = gauss(&m.px, 400, 0.9);
            noisy(&mut m.px, 9.0, &mut d);
            m
        }
        // Rows of atoms.
        5 => {
            let mut m = blank(256, 256, 0.0);
            let turn = d.between(0.1, 0.5);
            for k in 0..m.px.len() {
                let (x, y) = ((k % 256) as f64, (k / 256) as f64);
                let s: f64 = (0..3).map(|q| { let a = turn + q as f64 * PI / 3.0; (2.0 * PI * (x * a.cos() + y * a.sin()) / 12.0).cos() }).sum();
                m.px[k] = (95.0 + 40.0 * s) as f32;
            }
            noisy(&mut m.px, 22.0, &mut d);
            m
        }
        // Coloured things.
        6 => {
            let mut m = Image::new(400, 300, 3, vec![236.0; 400 * 300 * 3]);
            let ink = [[206.0, 44.0, 44.0], [36.0, 142.0, 62.0], [32.0, 92.0, 200.0], [240.0, 186.0, 32.0]];
            for k in 0..24 {
                let (x, y) = (42.0 + 63.0 * (k % 6) as f64 + d.between(-7.0, 7.0), 42.0 + 72.0 * (k / 6) as f64 + d.between(-8.0, 8.0));
                disc(&mut m, x, y, d.between(13.0, 23.0), ink[(d.next() * 3.999) as usize]);
            }
            noisy(&mut m.px, 4.0, &mut d);
            m
        }
        // Steps of grey, and lines ever closer together.
        _ => {
            let mut m = blank(400, 300, 0.0);
            for k in 0..m.px.len() {
                let (x, y) = (k % 400, k / 400);
                m.px[k] = if y < 90 { (x / 40) as f32 * 255.0 / 9.0 } else if y < 180 { x as f32 * 255.0 / 399.0 } else { 127.5 + 127.5 * (0.05 * x as f32 + 0.0016 * (x * x) as f32).sin() };
            }
            m
        }
    }
}
/// What a camera would see at a time; where the thing to follow is, and how
/// it is turned.
fn camera(which: i32, t: f64, noise: f64) -> (Image, f64, f64, f64) {
    let (w, h) = (320usize, 240usize);
    let mut m = Image::new(w, h, 1, (0..w * h).map(|k| { let (x, y) = ((k % w) as f32, (k / w) as f32); 205.0 + 16.0 * (x * 0.021).sin() * (y * 0.027).cos() }).collect());
    let mut d = Dice::new((t * 1000.0) as i64);
    let (x, y, a);
    match which {
        1 => {
            (x, y, a) = (160.0 + 105.0 * (t * 0.7).sin(), 120.0 + 74.0 * (t * 0.53 + 1.0).sin(), 25.0 * (t * 0.9).sin());
            for (s, p, q) in [("KLM", 52.0, 34.0), ("Q9", 262.0, 206.0), ("XY", 270.0, 38.0), ("H2O", 56.0, 204.0)] { text(&mut m, s, p, q, 20.0, 0.0, true, [95.0; 3]) }
            text(&mut m, "ABC", x, y, 26.0, a, true, [18.0; 3]);
        }
        2 => {
            // Off the walls, as light in a box of mirrors.
            let fold = |v: f64, a: f64, b: f64| { let q = (v - a).rem_euclid(2.0 * (b - a)); a + if q > b - a { 2.0 * (b - a) - q } else { q } };
            (x, y, a) = (fold(60.0 + 83.0 * t, 16.0, 304.0), fold(90.0 + 61.0 * t, 16.0, 224.0), 0.0);
            for (k, c) in [(1.0, 120.0), (2.0, 145.0)] { disc(&mut m, fold(130.0 * k + 47.0 * t * k, 12.0, 308.0), fold(70.0 * k - 39.0 * t, 12.0, 228.0), 11.0, [c; 3]) }
            disc(&mut m, x, y, 13.0, [25.0; 3]);
        }
        3 => {
            // Small steps in all directions, always the same ones for the same time.
            let walk = |k: i64, t: f64| { let mut s = (0.0, 0.0); for (q, f) in [0.31, 0.83, 1.9, 4.3, 9.7].iter().enumerate() { let mut e = Dice::new(k * 97 + q as i64); let r = 26.0 / f64::powf(1.0 + *f, 1.1); s.0 += r * (t * f * 2.0 + e.between(0.0, 6.3)).sin(); s.1 += r * (t * f * 2.0 + e.between(0.0, 6.3)).sin() } s };
            m.px.iter_mut().for_each(|v| *v = 22.0);
            for k in (0..14).rev() {
                let mut e = Dice::new(k + 11);
                let s = walk(k, t);
                let (p, q) = (e.between(40.0, 280.0) + s.0, e.between(40.0, 200.0) + s.1);
                disc(&mut m, p, q, 4.5, [225.0; 3]);
            }
            let (mut e, s) = (Dice::new(11), walk(0, t));
            (x, y, a) = (e.between(40.0, 280.0) + s.0, e.between(40.0, 200.0) + s.1, 0.0);
            m.px = gauss(&m.px, w, 1.4);
        }
        _ => {
            // A sample under a microscope that creeps away as it warms up.
            let (dx, dy) = (32.0 * (1.0 - (-t / 12.0).exp()) + 1.2 * (t * 1.7).sin(), -20.0 * (1.0 - (-t / 9.0).exp()) + 1.0 * (t * 1.3).cos());
            let big = sample(4, 5);
            (x, y, a) = (dx, dy, 0.0);
            m.px = (0..w * h).map(|k| soft(&big, 0, (k % w) as f64 + 40.0 - dx, (k / w) as f64 + 30.0 - dy)).collect();
        }
    }
    noisy(&mut m.px, noise, &mut d);
    (m, x, y, a)
}

const MAPS: [&[[f32; 3]]; 6] = [
    &[[0.0, 0.0, 0.0], [120.0, 0.0, 90.0], [220.0, 40.0, 20.0], [255.0, 170.0, 0.0], [255.0, 255.0, 255.0]],
    &[[68.0, 1.0, 84.0], [59.0, 82.0, 139.0], [33.0, 145.0, 140.0], [94.0, 201.0, 98.0], [253.0, 231.0, 37.0]],
    &[[0.0, 0.0, 143.0], [0.0, 96.0, 255.0], [32.0, 255.0, 223.0], [255.0, 223.0, 0.0], [255.0, 32.0, 0.0], [128.0, 0.0, 0.0]],
    &[[0.0, 0.0, 0.0], [0.0, 255.0, 0.0]], &[[0.0, 0.0, 0.0], [255.0, 0.0, 0.0]], &[[0.0, 0.0, 0.0], [60.0, 120.0, 255.0]],
];

fn region(v: &Value, m: &Image) -> Result<(usize, usize, usize, usize), String> {
    let r = v.floats();
    if r.is_empty() || r.len() == 4 && (r[2] == 0.0 || r[3] == 0.0) { return Ok((0, 0, m.w, m.h)) }
    if r.len() < 4 || r.iter().any(|v| !v.is_finite()) { return Err("A region has four numbers: x, y, width and height.".into()) }
    // Drawn from any corner.
    let (x, y, a, b) = (r[0].min(r[0] + r[2]), r[1].min(r[1] + r[3]), r[0].max(r[0] + r[2]), r[1].max(r[1] + r[3]));
    let (x, y, a, b) = (x.round().max(0.0) as usize, y.round().max(0.0) as usize, (a.round().max(0.0) as usize).min(m.w), (b.round().max(0.0) as usize).min(m.h));
    if a <= x || b <= y { return Err("The region lies outside the picture.".into()) }
    Ok((x, y, a - x, b - y))
}
fn cut(m: &Image, (x, y, w, h): (usize, usize, usize, usize)) -> Image {
    Image::new(w, h, m.n, (y..y + h).flat_map(|q| m.px[(q * m.w + x) * m.n..(q * m.w + x + w) * m.n].iter().copied()).collect())
}
fn profile(m: &Image, x: &[&Value]) -> Vec<f64> {
    let (a, b, c, d) = (x[0].num(), x[1].num(), x[2].num(), x[3].num());
    let g = Image::new(m.w, m.h, 1, m.grey().into_owned());
    let len = ((c - a).hypot(d - b)).clamp(1.0, 1e5) as usize;
    let k = x[4].num().clamp(1.0, 500.0).round() as i32;
    let (ux, uy) = (-(d - b) / len as f64, (c - a) / len as f64);
    (0..=len).map(|q| {
        let f = q as f64 / len as f64;
        (0..k).map(|s| { let o = s as f64 - (k - 1) as f64 / 2.0; soft(&g, 0, a + (c - a) * f + ux * o, b + (d - b) * f + uy * o) as f64 }).sum::<f64>() / k as f64
    }).collect()
}
fn hsv(c: &[f32]) -> [f32; 3] {
    let (a, b) = (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
    let d = b - a;
    let h = if d == 0.0 { 0.0 } else if b == c[0] { ((c[1] - c[2]) / d).rem_euclid(6.0) } else if b == c[1] { (c[2] - c[0]) / d + 2.0 } else { (c[0] - c[1]) / d + 4.0 };
    [h * 255.0 / 6.0, if b == 0.0 { 0.0 } else { d / b * 255.0 }, b]
}
fn same(a: &Image, b: &Image) -> Result<(), String> { if a.w == b.w && a.h == b.h { Ok(()) } else { Err(format!("The pictures are not the same size: {} × {} and {} × {}.", a.w, a.h, b.w, b.h)) } }
fn found(f: &[seek::Found]) -> Vec<Value> {
    let best = f.first().copied().unwrap_or(seek::Found { x: f64::NAN, y: f64::NAN, score: 0.0, angle: 0.0 });
    vec![Value::Bool(!f.is_empty()), n(best.x), n(best.y), n(best.score * 1000.0), n(best.angle), i(f.len()), arr(f.iter().map(|f| f.x).collect()), arr(f.iter().map(|f| f.y).collect()), arr(f.iter().map(|f| f.score * 1000.0).collect()), arr(f.iter().map(|f| f.angle).collect())]
}

/// Those that open and save files, for the file blocks.
pub fn open(x: &[Value]) -> Made {
    let b = if let Some(name) = x[0].str().trim().strip_prefix("example:") { let k = NAMES.iter().position(|q| *q == name).ok_or_else(|| format!("VIcraft has no example picture called “{name}”."))?; Err(sample(k as i32 + 1, 1)) } else { Ok(crate::file::bytes(x[0].str())?) };
    let m = match b { Ok(b) => crate::image::read(&b).map_err(|e| format!("{}: {e}", x[0].str()))?, Err(m) => m };
    let (w, h) = (m.w, m.h);
    Ok(vec![Value::Img(Arc::new(m)), i(w), i(h)])
}
const NAMES: [&str; 7] = ["letters", "coins", "grains", "particles", "lattice", "colours", "greys"];
pub fn save(x: &[Value]) -> Made {
    let b = crate::image::write(pic(&x[1])?, x[0].str().trim())?;
    std::fs::write(crate::file::place(x[0].str())?, b).map(|_| vec![]).map_err(|e| format!("Could not write {}: {e}", x[0].str()))
}

pub const ALL: &[(&str, Rule)] = &[
    // Making
    ("img_sample", Do(|x| Ok(vec![Value::Img(Arc::new(sample(x[0].int() + 1, x[1].int() as i64)))]))),
    ("img_camera", Do(|x| { let (m, a, b, c) = camera(x[1].int() + 1, x[0].num(), x[2].num()); Ok(vec![Value::Img(Arc::new(m)), n(a), n(b), n(c)]) })),
    ("img_new", Do(|x| { let (w, h) = sized(x[0], x[1])?; let c = colour(x[2]); if is_grey(c) { out(w, h, 1, vec![c[0]; w * h]) } else { out(w, h, 3, c.repeat(w * h)) } })),
    ("img_info", Do(|x| { let m = pic(x[0])?; Ok(vec![i(m.w), i(m.h), Value::Bool(m.n == 3), n(m.range().1 as f64)]) })),
    ("img_to_array", Do(|x| { let m = pic(x[0])?; Ok(vec![put(m.grey().chunks_exact(m.w).map(|r| r.iter().map(|v| *v as f64).collect()).collect())]) })),
    ("img_from_array", Do(|x| {
        let r = mat(x[0]);
        let w = r.iter().map(Vec::len).max().unwrap_or(0);
        if w == 0 { return Err("The array is empty.".into()) }
        let mut px: Vec<f32> = r.iter().flat_map(|r| (0..w).map(|k| r.get(k).copied().filter(|v| v.is_finite()).unwrap_or(0.0) as f32)).collect();
        if x[1].flag() { let (a, b) = px.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v))); px.iter_mut().for_each(|v| *v = if b > a { (*v - a) * 255.0 / (b - a) } else { 0.0 }) }
        out(w, r.len(), 1, px)
    })),
    // Drawing
    ("img_text", Do(|x| { let c = colour(x[6]); let mut m = paper(pic(x[0])?, c); text(&mut m, x[1].str(), x[2].num(), x[3].num(), x[4].num().min(2000.0), x[5].num(), true, c); Ok(vec![Value::Img(Arc::new(m))]) })),
    ("img_draw", Do(|x| {
        let c = colour(x[7]);
        let mut m = paper(pic(x[0])?, c);
        let (a, b, p, q, t) = (x[2].num(), x[3].num(), x[4].num(), x[5].num(), x[6].num());
        if ![a, b, p, q].iter().all(|v| v.is_finite()) { return Err("A shape needs numbers for its place.".into()) }
        let (l, r, u, d) = (a.min(p), a.max(p), b.min(q), b.max(q));
        let clip = |v: f64, most: usize| v.clamp(0.0, most as f64) as i64;
        let round = |m: &mut Image, full: bool| {
            let (mx, my, rx, ry) = ((l + r) / 2.0, (u + d) / 2.0, (r - l) / 2.0, (d - u) / 2.0);
            let rim = t.max(1.0) / 2.0;
            for y in clip(u - rim - 1.0, m.h)..clip(d + rim + 2.0, m.h) { for x in clip(l - rim - 1.0, m.w)..clip(r + rim + 2.0, m.w) {
                let (e, f) = ((x as f64 - mx) / rx.max(0.5), (y as f64 - my) / ry.max(0.5));
                let k = e.hypot(f);
                // About how far it is to the rim.
                let far = if k < 1e-9 { -rx.min(ry) } else { (k - 1.0) * k / (e / rx.max(0.5)).hypot(f / ry.max(0.5)) };
                let part = if full { 0.5 - far } else { rim + 0.5 - far.abs() };
                if part > 0.0 { dot(m, x, y, c, part.min(1.0) as f32) }
            } }
        };
        match x[1].int() {
            1 => frame(&mut m, (l, u, r - l, d - u), t, c),
            2 => round(&mut m, false),
            3 => for y in clip(u.round(), m.h)..clip(d.round() + 1.0, m.h) { for x in clip(l.round(), m.w)..clip(r.round() + 1.0, m.w) { dot(&mut m, x, y, c, 1.0) } },
            4 => round(&mut m, true),
            5 => { line(&mut m, (l, (u + d) / 2.0, r, (u + d) / 2.0), t, c); line(&mut m, ((l + r) / 2.0, u, (l + r) / 2.0, d), t, c) }
            _ => line(&mut m, (a, b, p, q), t, c),
        }
        Ok(vec![Value::Img(Arc::new(m))])
    })),
    ("img_mark", Do(|x| {
        let c = colour(x[5]);
        let mut m = paper(pic(x[0])?, c);
        let (xs, ys, w, h) = (x[1].floats(), x[2].floats(), x[3].num().max(1.0), x[4].num().max(1.0));
        for (k, (a, b)) in xs.iter().zip(ys.iter()).enumerate().filter(|(_, q)| q.0.is_finite() && q.1.is_finite()).take(5000) {
            if x[7].flag() { let mut r = Image::new(1, 1, 1, vec![0.0]); std::mem::swap(&mut r, &mut m); m = ring(r, *a, *b, w / 2.0, c) } else { frame(&mut m, (a - w / 2.0, b - h / 2.0, w, h), 1.5, c) }
            line(&mut m, (a - 3.0, *b, a + 3.0, *b), 1.0, c);
            line(&mut m, (*a, b - 3.0, *a, b + 3.0), 1.0, c);
            if x[6].flag() { text(&mut m, &(k + 1).to_string(), a + w / 2.0 + 3.0, b - h / 2.0 - 4.0, 9.0, 0.0, false, c) }
        }
        Ok(vec![Value::Img(Arc::new(m))])
    })),
    // Size and place
    ("img_crop", Do(|x| { let m = pic(x[0])?; Ok(vec![Value::Img(Arc::new(cut(m, region(x[1], m)?)))]) })),
    ("img_resize", Do(|x| {
        let (m, (w, h)) = (pic(x[0])?, sized(x[1], x[2])?);
        let (kx, ky) = (m.w as f64 / w as f64, m.h as f64 / h as f64);
        // Made smaller, each pixel is the mean of those it stands for.
        let (sx, sy) = (kx.ceil().max(1.0) as usize, ky.ceil().max(1.0) as usize);
        out(w, h, m.n, (0..w * h * m.n).map(|k| {
            let (c, x, y) = (k % m.n, (k / m.n % w) as f64, (k / m.n / w) as f64);
            (0..sx * sy).map(|q| soft(m, c, (x + ((q % sx) as f64 + 0.5) / sx as f64) * kx - 0.5, (y + ((q / sx) as f64 + 0.5) / sy as f64) * ky - 0.5)).sum::<f32>() / (sx * sy) as f32
        }).collect())
    })),
    ("img_rotate", Do(|x| {
        let m = pic(x[0])?;
        // An angle that is no number turns nothing.
        let (s, c) = Some(x[1].num()).filter(|a| a.is_finite()).unwrap_or(0.0).to_radians().sin_cos();
        let (cx, cy) = ((m.w - 1) as f64 / 2.0, (m.h - 1) as f64 / 2.0);
        let (w, h) = if x[2].flag() { ((m.w as f64 * c.abs() + m.h as f64 * s.abs() - 1e-6).ceil() as usize, (m.w as f64 * s.abs() + m.h as f64 * c.abs() - 1e-6).ceil() as usize) } else { (m.w, m.h) };
        let (ox, oy) = ((w - 1) as f64 / 2.0, (h - 1) as f64 / 2.0);
        let ground = x[3].num() as f32;
        out(w, h, m.n, (0..w * h * m.n).map(|k| {
            let (a, b) = ((k / m.n % w) as f64 - ox, (k / m.n / w) as f64 - oy);
            let (u, v) = (a * c - b * s + cx, a * s + b * c + cy);
            if u < -0.5 || v < -0.5 || u > m.w as f64 - 0.5 || v > m.h as f64 - 0.5 { ground } else { soft(m, k % m.n, u, v) }
        }).collect())
    })),
    ("img_move", Do(|x| { let (m, dx, dy) = (pic(x[0])?, x[1].num(), x[2].num()); like(m, (0..m.px.len()).map(|k| soft(m, k % m.n, (k / m.n % m.w) as f64 - dx, (k / m.n / m.w) as f64 - dy)).collect()) })),
    ("img_flip", Do(|x| {
        let m = pic(x[0])?;
        let at = |a: usize, b: usize| &m.px[(b * m.w + a) * m.n..][..m.n];
        match x[1].int() {
            1 => like(m, (0..m.w * m.h).flat_map(|k| at(k % m.w, m.h - 1 - k / m.w)).copied().collect()),
            2 => out(m.h, m.w, m.n, (0..m.w * m.h).flat_map(|k| at(k / m.h, k % m.h)).copied().collect()),
            _ => like(m, (0..m.w * m.h).flat_map(|k| at(m.w - 1 - k % m.w, k / m.w)).copied().collect()),
        }
    })),
    // Shades and colours
    ("img_plane", Do(|x| {
        let (m, k) = (pic(x[0])?, x[1].int().clamp(0, 6));
        if m.n == 1 { return if matches!(k, 4 | 5) { each(m, |_| 0.0) } else { each(m, |v| v) } }
        out(m.w, m.h, 1, if k == 0 { m.grey().into_owned() } else { m.px.chunks_exact(3).map(|c| if k < 4 { c[k as usize - 1] } else { hsv(c)[(k as usize - 4).min(2)] }).collect() })
    })),
    ("img_colours", Do(|x| {
        let p = [pic(x[0])?, pic(x[1])?, pic(x[2])?];
        same(p[0], p[1])?;
        same(p[0], p[2])?;
        let g = p.map(|p| p.grey());
        out(p[0].w, p[0].h, 3, (0..p[0].w * p[0].h).flat_map(|k| [g[0][k], g[1][k], g[2][k]]).collect())
    })),
    ("img_paint", Do(|x| {
        let (m, map) = (pic(x[0])?, MAPS[x[1].int().clamp(0, 5) as usize]);
        let (a, b) = m.range();
        out(m.w, m.h, 3, m.grey().iter().flat_map(|v| { let q = ((v - a) / (b - a)).clamp(0.0, 1.0) * (map.len() - 1) as f32; let k = (q as usize).min(map.len() - 2); let f = q - k as f32; [0, 1, 2].map(|c| map[k][c] * (1.0 - f) + map[k + 1][c] * f) }).collect())
    })),
    ("img_adjust", Do(|x| {
        let (m, more, k, g) = (pic(x[0])?, x[1].num() as f32, x[2].num() as f32, x[3].num().max(0.01) as f32);
        let top = m.range().1;
        each(m, |v| { let v = ((v / top - 0.5) * k + 0.5 + more / 255.0).clamp(0.0, 1.0); top * if g == 1.0 { v } else { v.powf(1.0 / g) } })
    })),
    ("img_stretch", Do(|x| {
        let (m, cut) = (pic(x[0])?, x[1].num().clamp(0.0, 49.0) / 100.0);
        let mut s = m.grey().into_owned();
        let at = |s: &mut Vec<f32>, f: f64| { let k = ((s.len() - 1) as f64 * f).round() as usize; *s.select_nth_unstable_by(k, f32::total_cmp).1 };
        let (a, b) = (at(&mut s, cut), at(&mut s, 1.0 - cut));
        each(m, |v| if b > a { ((v - a) * 255.0 / (b - a)).clamp(0.0, 255.0) } else { v })
    })),
    ("img_equalize", Do(|x| {
        let m = pic(x[0])?;
        let (a, b) = m.range();
        let mut c = vec![0f64; 1024];
        let at = |v: f32| ((v - a) / (b - a) * 1023.0).clamp(0.0, 1023.0) as usize;
        for v in m.grey().iter() { c[at(*v)] += 1.0 }
        let first = c.iter().copied().find(|c| *c > 0.0).unwrap_or(0.0);
        for k in 1..c.len() { c[k] += c[k - 1] }
        let n = (c[1023] - first).max(1.0);
        each(m, |v| (((c[at(v)] - first) / n).max(0.0) * 255.0) as f32)
    })),
    ("img_invert", Do(|x| { let m = pic(x[0])?; let (a, b) = m.range(); each(m, |v| a + b - v) })),
    ("img_background", Do(|x| {
        let (m, s, bright) = (pic(x[0])?, x[1].num().clamp(1.0, 1000.0), x[2].int());
        let top = m.range().1;
        like(m, planes(m, |p| {
            let b = gauss(p, m.w, s);
            let mean = b.iter().map(|v| *v as f64).sum::<f64>() as f32 / b.len() as f32;
            p.iter().zip(&b).map(|(v, b)| (if bright == 1 { v * mean / b.max(1e-3) } else { v - b + mean }).clamp(0.0, top)).collect()
        }))
    })),
    ("img_math", Do(|x| {
        let (a, b, k) = (pic(x[0])?, pic(x[1])?, x[2].int());
        same(a, b)?;
        let n = a.n.max(b.n);
        let (at, bt) = (|k: usize| a.px[if a.n == n { k } else { k / n }], |k: usize| b.px[if b.n == n { k } else { k / n }]);
        let top = a.range().1.max(b.range().1);
        out(a.w, a.h, n, (0..a.w * a.h * n).map(|q| { let (u, v) = (at(q), bt(q)); (match k { 0 => u + v, 1 => u - v, 2 => (u - v).abs(), 3 => (u + v) / 2.0, 4 => u * v / top, 5 => u.min(v), 6 => u.max(v), _ => u / v.max(1.0) * top / 2.0 }).clamp(0.0, top) }).collect())
    })),
    // Filters
    ("img_blur", Do(|x| { let (m, s) = (pic(x[0])?, x[1].num().min(1000.0)); like(m, planes(m, |p| gauss(p, m.w, s))) })),
    ("img_median", Do(|x| { let (m, r) = (pic(x[0])?, (x[1].int().clamp(1, 31) / 2) as usize); like(m, planes(m, |p| median(p, m.w, r))) })),
    ("img_sharpen", Do(|x| { let (m, k, s) = (pic(x[0])?, x[1].num() as f32, x[2].num().min(100.0)); let top = m.range().1; like(m, planes(m, |p| p.iter().zip(gauss(p, m.w, s)).map(|(v, b)| (v + k * (v - b)).clamp(0.0, top)).collect())) })),
    ("img_noise", Do(|x| { let m = pic(x[0])?; let mut d = Dice::new(x[2].int() as i64); let mut px = m.px.clone(); let s = x[1].num(); let top = m.range().1 as f64; px.iter_mut().for_each(|v| *v = (*v as f64 + d.bell() * s).clamp(0.0, top) as f32); like(m, px) })),
    ("img_edges", Do(|x| {
        let m = pic(x[0])?;
        let s = slopes(&gauss(&m.grey(), m.w, x[1].num().min(100.0)), m.w);
        let all: Vec<f32> = s.iter().map(|(a, b)| a.hypot(*b)).collect();
        // Only the ridges, where it is steepest across.
        let (w, h, least) = (m.w as isize, m.h as isize, x[2].num() as f32);
        let at = |x: isize, y: isize| if x < 0 || y < 0 || x >= w || y >= h { 0.0 } else { all[(y * w + x) as usize] };
        let thin: Vec<bool> = (0..all.len()).map(|k| {
            let (x, y, (a, b), v) = ((k % m.w) as isize, (k / m.w) as isize, s[k], all[k]);
            let (dx, dy) = if a.abs() > 2.414 * b.abs() { (1, 0) } else if b.abs() > 2.414 * a.abs() { (0, 1) } else if a * b > 0.0 { (1, 1) } else { (1, -1) };
            v >= least && v > at(x - dx, y - dy) && v >= at(x + dx, y + dy)
        }).collect();
        let mut o = out(m.w, m.h, 1, all.iter().map(|v| (v * 4.0).min(255.0)).collect())?;
        o.extend(black(m.w, &thin)?);
        Ok(o)
    })),
    ("img_kernel", Do(|x| {
        let (m, k) = (pic(x[0])?, mat(x[1]));
        let (kh, kw) = (k.len(), k.first().map_or(0, Vec::len));
        if kh * kw == 0 || k.iter().any(|r| r.len() != kw) || kh * kw > 2500 { return Err("The kernel must be a small table of numbers, such as 3 × 3.".into()) }
        let (sum, add, top) = (k.iter().flatten().sum::<f64>(), x[2].num() as f32, m.range().1);
        let by = if sum.abs() < 1e-9 { 1.0 } else { sum };
        like(m, planes(m, |p| (0..p.len()).map(|q| {
            let (x, y) = ((q % m.w) as isize, (q / m.w) as isize);
            let mut s = 0.0;
            for (j, r) in k.iter().enumerate() { for (i, c) in r.iter().enumerate() { s += c * p[(y + j as isize - (kh / 2) as isize).clamp(0, m.h as isize - 1) as usize * m.w + (x + i as isize - (kw / 2) as isize).clamp(0, m.w as isize - 1) as usize] as f64 } }
            ((s / by) as f32 + add).clamp(0.0, top)
        }).collect()))
    })),
    ("img_fft", Do(|x| {
        let m = pic(x[0])?;
        let mut v = faded(m);
        fft2(&mut v, m.w, false);
        let l: Vec<f64> = (0..v.len()).map(|k| { let (a, b) = ((k % m.w + m.w.div_ceil(2)) % m.w, (k / m.w + m.h.div_ceil(2)) % m.h); (1.0 + v[b * m.w + a].norm()).ln() }).collect();
        let (mut s, n) = (l.clone(), l.len());
        s.sort_by(f64::total_cmp);
        let (a, b) = (s[n / 2], s[n - 1]);
        out(m.w, m.h, 1, l.iter().map(|v| ((v - a) / (b - a).max(1e-9)).clamp(0.0, 1.0) as f32 * 255.0).collect())
    })),
    // Black and white
    ("img_threshold", Do(|x| { let (m, a, b) = (pic(x[0])?, x[1].num() as f32, x[2].num() as f32); black(m.w, &m.grey().iter().map(|v| *v >= a && *v <= b).collect::<Vec<_>>()) })),
    ("img_auto_threshold", Do(|x| { let m = pic(x[0])?; let g = m.grey(); let l = level(&g, m.range()); let dark = x[1].flag(); let mut o = black(m.w, &g.iter().map(|v| (*v > l) != dark).collect::<Vec<_>>())?; o.push(n(l as f64)); Ok(o) })),
    ("img_local_threshold", Do(|x| { let m = pic(x[0])?; let (g, dark, by) = (m.grey(), x[3].flag(), x[2].num() as f32); let b = boxes(&g, m.w, (x[1].int().clamp(3, 2001) / 2) as usize); black(m.w, &g.iter().zip(&b).map(|(v, b)| if dark { *v < b - by } else { *v > b + by }).collect::<Vec<_>>()) })),
    ("img_morph", Do(|x| {
        let (m, r) = (pic(x[0])?, x[2].num().clamp(0.0, 500.0));
        let b = lit(m);
        black(m.w, &match x[1].int() { 0 => shrunk(&b, m.w, r), 1 => grown(&b, m.w, r), 2 => grown(&shrunk(&b, m.w, r), m.w, r), 3 => shrunk(&grown(&b, m.w, r), m.w, r), _ => { let s = shrunk(&b, m.w, r.max(1.0)); b.iter().zip(&s).map(|(b, s)| *b && !s).collect() } })
    })),
    ("img_fill", Do(|x| { let m = pic(x[0])?; black(m.w, &holes(&lit(m), m.w)) })),
    ("img_split", Do(|x| { let m = pic(x[0])?; black(m.w, &split(&lit(m), m.w, x[1].num().clamp(0.0, 20.0))) })),
    ("img_distance", Do(|x| { let m = pic(x[0])?; out(m.w, m.h, 1, distance(&lit(m), m.w, true).iter().map(|v| v.sqrt()).collect()) })),
    ("img_mask", Do(|x| { let (m, k) = (pic(x[0])?, pic(x[1])?); same(m, k)?; let b = lit(k); let v = x[2].num() as f32; like(m, m.px.iter().enumerate().map(|(q, p)| if b[q / m.n] { *p } else { v }).collect()) })),
    ("img_particles", Do(|x| {
        let m = pic(x[0])?;
        let (mark, count) = pieces(&lit(m), m.w, true);
        // Area, sums of x, y, x², y², xy; the rim; whether it touches the edge; its box.
        let mut s = vec![[0f64; 7]; count + 1];
        let mut ends = vec![(usize::MAX, usize::MAX, 0, 0); count + 1];
        for (k, q) in mark.iter().enumerate().filter(|q| *q.1 > 0) {
            let (x, y, s, e) = (k % m.w, k / m.w, &mut s[*q as usize], &mut ends[*q as usize]);
            let (a, b) = (x as f64, y as f64);
            for (s, v) in s.iter_mut().zip([1.0, a, b, a * a, b * b, a * b]) { *s += v }
            *e = (e.0.min(x), e.1.min(y), e.2.max(x), e.3.max(y));
            // The way round, by what the pixels beside it are (Benkrid).
            let on = |dx: isize, dy: isize| { let (p, r) = (x as isize + dx, y as isize + dy); p >= 0 && r >= 0 && p < m.w as isize && r < m.h as isize && mark[r as usize * m.w + p as usize] == *q };
            let rim = |x: isize, y: isize| on(x, y) && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| !on(x + a, y + b));
            if rim(0, 0) {
                let straight = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter(|(a, b)| rim(*a, *b)).count();
                let across = [(1, 1), (-1, 1), (1, -1), (-1, -1)].iter().filter(|(a, b)| rim(*a, *b)).count();
                s[6] += match (straight, across) { (2.., _) => 1.0, (1, 1..) => (1.0 + 2f64.sqrt()) / 2.0, (0, 2..) => 2f64.sqrt(), (0, _) => 1.2, _ => 1.0 };
            }
        }
        let (least, most, whole) = (x[1].num(), if x[2].num() > 0.0 { x[2].num() } else { f64::INFINITY }, x[3].flag());
        let good: Vec<usize> = (1..=count).filter(|&k| s[k][0] >= least && s[k][0] <= most && !(whole && (ends[k].0 == 0 || ends[k].1 == 0 || ends[k].2 == m.w - 1 || ends[k].3 == m.h - 1))).collect();
        let of = |f: &dyn Fn(&[f64; 7]) -> f64| arr(good.iter().map(|&k| f(&s[k])).collect());
        let axes = |s: &[f64; 7]| { let (a, x, y) = (s[0], s[1] / s[0], s[2] / s[0]); let (p, q, r) = (s[3] / a - x * x + 1.0 / 12.0, s[4] / a - y * y + 1.0 / 12.0, s[5] / a - x * y); let d = ((p - q) / 2.0).hypot(r); (((p + q) / 2.0 + d).sqrt() * 4.0, ((p + q) / 2.0 - d).max(0.0).sqrt() * 4.0, 0.5 * (-2.0 * r).atan2(p - q).to_degrees()) };
        let mut keep = vec![false; count + 1];
        good.iter().for_each(|k| keep[*k] = true);
        let shown = black(m.w, &mark.iter().map(|q| keep[*q as usize]).collect::<Vec<_>>())?.remove(0);
        Ok(vec![i(good.len()), of(&|s| s[1] / s[0]), of(&|s| s[2] / s[0]), of(&|s| s[0]), of(&|s| (4.0 * s[0] / PI).sqrt()), of(&|s| (4.0 * PI * s[0] / (s[6] * s[6]).max(1.0)).min(1.0)), of(&|s| axes(s).0), of(&|s| axes(s).1), of(&|s| axes(s).2), shown])
    })),
    // Measuring
    ("img_stats", Do(|x| { let m = pic(x[0])?; let c = cut(m, region(x[1], m)?); let v: Vec<f64> = c.grey().iter().map(|v| *v as f64).collect(); let (mean, sd, _) = crate::signal::stats(&v); let (a, b) = v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v))); Ok(vec![n(mean), n(sd), n(a), n(b), n(v.iter().sum())]) })),
    ("img_histogram", Do(|x| { let m = pic(x[0])?; let (a, b) = m.range(); let k = x[1].int().clamp(2, 65536) as usize; let mut c = vec![0f64; k]; for v in m.grey().iter() { c[(((v - a) / (b - a + if b > 255.0 { 0.0 } else { 1.0 })) as f64 * k as f64).clamp(0.0, k as f64 - 1.0) as usize] += 1.0 } let step = (b - a + if b > 255.0 { 0.0 } else { 1.0 }) as f64 / k as f64; Ok(vec![arr((0..k).map(|q| a as f64 + q as f64 * step).collect()), arr(c)]) })),
    ("img_profile", Do(|x| Ok(vec![arr(profile(pic(x[0])?, &x[1..]))]))),
    ("img_line_edges", Do(|x| {
        let p = profile(pic(x[0])?, &x[1..]);
        let g: Vec<f64> = (0..p.len()).map(|k| { let q = |d: isize| p[(k as isize + d).clamp(0, p.len() as isize - 1) as usize]; (q(1) - q(-1)) / 2.0 + (q(2) - q(-2)) / 4.0 }).collect();
        let (mut at, mut up) = (vec![], vec![]);
        for k in 1..g.len().saturating_sub(1) {
            let (a, b, c) = (g[k - 1].abs(), g[k].abs(), g[k + 1].abs());
            if b < x[6].num().max(1e-6) || b < a || b <= c || g[k - 1] * g[k] < 0.0 && a > b { continue }
            let d = a - 2.0 * b + c;
            at.push(k as f64 + if d < 0.0 { (0.5 * (a - c) / d).clamp(-0.5, 0.5) } else { 0.0 });
            up.push(Value::Bool(g[k] > 0.0));
        }
        let wide = if at.len() > 1 { at[at.len() - 1] - at[0] } else { f64::NAN };
        Ok(vec![i(at.len()), arr(at), Value::List(Arc::new(up)), n(wide), arr(p)])
    })),
    ("img_radial", Do(|x| {
        let m = pic(x[0])?;
        let place = |v: &Value, w: usize| if v.num() < 0.0 { (w / 2) as f64 } else { v.num() };
        let (cx, cy) = (place(x[1], m.w), place(x[2], m.h));
        let most = cx.max(m.w as f64 - cx).hypot(cy.max(m.h as f64 - cy)).min(1e5) as usize + 1;
        let mut s = vec![(0f64, 0f64); most + 1];
        for (k, v) in m.grey().iter().enumerate() { let r = ((k % m.w) as f64 - cx).hypot((k / m.w) as f64 - cy); let q = &mut s[(r.round() as usize).min(most)]; q.0 += *v as f64; q.1 += 1.0 }
        while s.last().is_some_and(|q| q.1 == 0.0) { s.pop(); }
        Ok(vec![arr(s.iter().map(|q| if q.1 > 0.0 { q.0 / q.1 } else { f64::NAN }).collect())])
    })),
    ("img_centroid", Do(|x| { let m = pic(x[0])?; let least = x[1].num(); let (mut s, mut a, mut b) = (0.0, 0.0, 0.0); for (k, v) in m.grey().iter().enumerate() { let v = (*v as f64 - least).max(0.0); s += v; a += v * (k % m.w) as f64; b += v * (k / m.w) as f64 } Ok(vec![n(a / s), n(b / s), n(s)]) })),
    ("img_focus", Do(|x| { let m = pic(x[0])?; let s = slopes(&m.grey(), m.w); Ok(vec![n(s.iter().map(|(a, b)| (a * a + b * b) as f64).sum::<f64>() / s.len() as f64)]) })),
    ("img_compare", Do(|x| {
        let (a, b) = (pic(x[0])?, pic(x[1])?);
        same(a, b)?;
        let (p, q) = (a.grey(), b.grey());
        let k = p.len() as f64;
        let d: f64 = p.iter().zip(q.iter()).map(|(a, b)| ((a - b) as f64).powi(2)).sum::<f64>() / k;
        let (ma, mb) = (p.iter().map(|v| *v as f64).sum::<f64>() / k, q.iter().map(|v| *v as f64).sum::<f64>() / k);
        let (mut u, mut v, mut w) = (0.0, 0.0, 0.0);
        for (a, b) in p.iter().zip(q.iter()) { let (a, b) = (*a as f64 - ma, *b as f64 - mb); u += a * b; v += a * a; w += b * b }
        Ok(vec![n(d.sqrt()), n(if d == 0.0 { 1.0 } else { u / (v * w).sqrt().max(1e-12) })])
    })),
    // Searching
    ("img_match", Do(|x| {
        let (m, p) = (pic(x[0])?, pic(x[1])?);
        Ok(found(&seek::find(&shades(m), &shades(p), &seek::Ask { least: x[2].num() / 1000.0, most: x[3].int().clamp(1, 1000) as usize, turn: x[4].num().abs() })?))
    })),
    ("img_follow", Do(|x| {
        let (m, p) = (pic(x[0])?, pic(x[1])?);
        let (lx, ly, reach) = (x[2].num(), x[3].num(), x[4].num());
        let ask = seek::Ask { least: x[5].num() / 1000.0, most: 1, turn: x[6].num().abs() };
        let mut f = vec![];
        // A piece of a bare wall is nowhere; that does not end a program that follows a camera.
        let bare = seek::bare(&shades(p));
        // First near the last place; if it is gone from there, everywhere.
        if lx.is_finite() && ly.is_finite() && lx >= 0.0 && ly >= 0.0 && reach > 0.0 && !bare {
            let (rx, ry) = (p.w as f64 / 2.0 + reach, p.h as f64 / 2.0 + reach);
            if let Ok(r) = region(&arr(vec![lx - rx, ly - ry, 2.0 * rx, 2.0 * ry]), m) && r.2 >= p.w && r.3 >= p.h {
                f = seek::find(&shades(&cut(m, r)), &shades(p), &ask)?;
                f.iter_mut().for_each(|f| { f.x += r.0 as f64; f.y += r.1 as f64 });
            }
        }
        let near = !f.is_empty();
        if !near && !bare { f = seek::find(&shades(m), &shades(p), &ask)? }
        let q = f.first();
        // While it is hidden, the last place stays.
        Ok(vec![Value::Bool(q.is_some()), n(q.map_or(lx, |f| f.x)), n(q.map_or(ly, |f| f.y)), n(q.map_or(0.0, |f| f.score * 1000.0)), n(q.map_or(0.0, |f| f.angle))])
    })),
    ("img_drift", Do(|x| {
        let (a, b) = (pic(x[0])?, pic(x[1])?);
        same(a, b)?;
        let (mut p, mut q) = (faded(a), faded(b));
        fft2(&mut p, a.w, false);
        fft2(&mut q, a.w, false);
        let top = p.iter().zip(&q).map(|(a, b)| (a * b).norm()).fold(0.0, f64::max).max(1e-12);
        // Mostly the phases count: a sharp peak, whatever the light.
        let mut r: Vec<Complex<f64>> = p.iter().zip(&q).map(|(a, b)| { let c = a.conj() * b; c / (c.norm().sqrt() * c.norm().sqrt().sqrt() + 1e-6 * top.sqrt()) }).collect();
        fft2(&mut r, a.w, true);
        let (k, _) = r.iter().enumerate().max_by(|a, b| a.1.re.total_cmp(&b.1.re)).unwrap();
        let (w, h, x, y) = (a.w, a.h, k % a.w, k / a.w);
        let at = |x: usize, y: usize| r[y % h * w + x % w].re;
        let sub = |a: f64, b: f64, c: f64| { let d = a - 2.0 * b + c; if d < 0.0 { (0.5 * (a - c) / d).clamp(-0.5, 0.5) } else { 0.0 } };
        let (fx, fy) = (x as f64 + sub(at(x + w - 1, y), at(x, y), at(x + 1, y)), y as f64 + sub(at(x, y + h - 1), at(x, y), at(x, y + 1)));
        Ok(vec![n(if x > w / 2 { fx - w as f64 } else { fx }), n(if y > h / 2 { fy - h as f64 } else { fy })])
    })),
    ("img_circles", Do(|x| {
        let m = pic(x[0])?;
        let (least, most) = (x[1].num().clamp(2.0, 2000.0), x[2].num().clamp(2.0, 2000.0));
        if most < least { return Err("The largest radius is smaller than the smallest.".into()) }
        let s = slopes(&gauss(&m.grey(), m.w, 1.2), m.w);
        let steep = s.iter().map(|(a, b)| a.hypot(*b)).fold(0f32, f32::max) * 0.2;
        let edge: Vec<(f64, f64, f64, f64, f64)> = s.iter().enumerate().filter_map(|(k, (a, b))| { let g = a.hypot(*b); (g > steep.max(1.0)).then(|| ((k % m.w) as f64, (k / m.w) as f64, (a / g) as f64, (b / g) as f64, (g * g) as f64)) }).collect();
        // Each edge votes for the middles it may belong to, along its slope.
        let mut vote = vec![0f32; m.w * m.h];
        let mut r = least;
        while r <= most {
            for (x, y, a, b, _) in &edge { for d in [-r, r] { let (p, q) = ((x + a * d).round(), (y + b * d).round()); if p >= 0.0 && q >= 0.0 && p < m.w as f64 && q < m.h as f64 { vote[q as usize * m.w + p as usize] += (1.0 / r) as f32 } } }
            r += 1.0;
        }
        let vote = gauss(&vote, m.w, 1.5);
        let mut order: Vec<usize> = (0..vote.len()).filter(|&k| { let (x, y) = (k % m.w, k / m.w); vote[k] > 0.02 && (y.saturating_sub(2)..=(y + 2).min(m.h - 1)).all(|q| (x.saturating_sub(2)..=(x + 2).min(m.w - 1)).all(|p| vote[q * m.w + p] <= vote[k])) }).collect();
        order.sort_by(|a, b| vote[*b].total_cmp(&vote[*a]));
        order.truncate(3000);
        let mut all: Vec<(f64, f64, f64, f64)> = vec![];
        for k in order {
            let (cx, cy) = ((k % m.w) as f64, (k / m.w) as f64);
            // The radius at which most of the way round is an edge.
            let mut at = vec![[false; 72]; (most - least) as usize + 1];
            for (x, y, a, b, _) in &edge { let (dx, dy) = (x - cx, y - cy); let r = dx.hypot(dy); if r >= least - 0.5 && r < most + 0.5 && (dx * a + dy * b).abs() > 0.9 * r { at[((r - least).round() as usize).min((most - least) as usize)][(((dy.atan2(dx) + PI) / (2.0 * PI) * 72.0) as usize).min(71)] = true } }
            let full = |q: usize| (0..72).filter(|t| (q.saturating_sub(1)..=(q + 1).min(at.len() - 1)).any(|q| at[q][*t])).count();
            let Some((q, c)) = (0..at.len()).map(|q| (q, full(q))).max_by_key(|q| q.1) else { continue };
            let part = c as f64 / 72.0;
            if part * 1000.0 < x[4].num() { continue }
            // Middle and radius that suit all those points best.
            let (mut px, mut py, mut pr) = (cx, cy, least + q as f64);
            // Where it is steepest counts most.
            let mut some: Vec<(f64, f64, f64)> = vec![];
            for turn in 0..18 {
                // Those near the rim, and again once it is known better.
                if turn % 6 == 0 {
                    let next: Vec<_> = edge.iter().filter(|e| { let (dx, dy) = (e.0 - px, e.1 - py); let r = dx.hypot(dy); (r - pr).abs() < 2.0 && (dx * e.2 + dy * e.3).abs() > 0.9 * r }).map(|e| (e.0, e.1, e.4)).collect();
                    if next.len() < 8 { break }
                    some = next;
                }
                let k = some.iter().map(|p| p.2).sum::<f64>();
                let (mx, my) = (some.iter().map(|p| p.0 * p.2).sum::<f64>() / k, some.iter().map(|p| p.1 * p.2).sum::<f64>() / k);
                pr = some.iter().map(|p| (p.0 - px).hypot(p.1 - py) * p.2).sum::<f64>() / k;
                let (lx, ly) = some.iter().fold((0.0, 0.0), |s, p| { let l = (p.0 - px).hypot(p.1 - py).max(1e-9); (s.0 + (px - p.0) / l * p.2, s.1 + (py - p.1) / l * p.2) });
                (px, py) = (mx + pr * lx / k, my + pr * ly / k);
            }
            if all.iter().all(|c| (c.0 - px).hypot(c.1 - py) > 0.6 * c.2.max(pr)) { all.push((px, py, pr, part * 1000.0)) }
        }
        all.sort_by(|a, b| b.3.total_cmp(&a.3));
        all.truncate(x[3].int().clamp(1, 1000) as usize);
        Ok(vec![i(all.len()), arr(all.iter().map(|c| c.0).collect()), arr(all.iter().map(|c| c.1).collect()), arr(all.iter().map(|c| c.2).collect()), arr(all.iter().map(|c| c.3).collect())])
    })),
    // From one picture to the next
    ("img_link", Do(|x| {
        let (ox, oy, nx, ny, reach) = (x[0].floats(), x[1].floats(), x[2].floats(), x[3].floats(), x[4].num());
        let (a, b) = (ox.len().min(oy.len()), nx.len().min(ny.len()));
        // The closest two first, each only once.
        let mut all: Vec<(f64, usize, usize)> = (0..a).flat_map(|p| (0..b).map(move |q| (p, q))).map(|(p, q)| ((ox[p] - nx[q]).hypot(oy[p] - ny[q]), p, q)).filter(|d| d.0 <= reach).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut from, mut used) = (vec![-1; b], vec![false; a]);
        for (_, p, q) in all { if !used[p] && from[q] < 0 { used[p] = true; from[q] = p as i32 } }
        let d = |f: &dyn Fn(usize, usize) -> f64| arr(from.iter().enumerate().map(|(q, p)| if *p < 0 { f64::NAN } else { f(*p as usize, q) }).collect());
        Ok(vec![d(&|p, q| nx[q] - ox[p]), d(&|p, q| ny[q] - oy[p]), Value::Ints(Arc::new(from.clone())), i(from.iter().filter(|p| **p >= 0).count())])
    })),
];
fn ring(mut m: Image, x: f64, y: f64, r: f64, c: [f32; 3]) -> Image {
    let clip = |v: f64, most: usize| v.clamp(0.0, most as f64) as i64;
    for q in clip(y - r - 2.0, m.h)..clip(y + r + 3.0, m.h) { for p in clip(x - r - 2.0, m.w)..clip(x + r + 3.0, m.w) { let part = 1.2 - ((p as f64 - x).hypot(q as f64 - y) - r).abs(); if part > 0.0 { dot(&mut m, p, q, c, part.min(1.0) as f32) } } }
    m
}

// ---- As NI Vision gives them, for VIs that came from LabVIEW ----

fn group(v: Vec<Value>) -> Value { Value::Group(Arc::new(v)) }
fn point(x: f64, y: f64) -> Value { group(vec![n(x), n(y)]) }
fn xy(v: &Value) -> (f64, f64) { let q = v.items(); (q.first().map_or(f64::NAN, Value::num), q.get(1).map_or(f64::NAN, Value::num)) }
/// Left, top, right and bottom of an ROI (its first element) or of a plain rectangle.
fn rect(v: &Value) -> Option<[f64; 4]> {
    let r = match v { Value::Group(g) => g.first().map(|q| q.floats().into_owned()).unwrap_or_default(), v => v.floats().into_owned() };
    (r.len() >= 4 && r[2] > r[0] && r[3] > r[1]).then(|| [r[0], r[1], r[2], r[3]])
}
fn part(m: &Image, v: &Value) -> (usize, usize, usize, usize) {
    let Some([l, t, r, b]) = rect(v) else { return (0, 0, m.w, m.h) };
    let (x, y) = ((l.max(0.0) as usize).min(m.w.saturating_sub(1)), (t.max(0.0) as usize).min(m.h.saturating_sub(1)));
    (x, y, (r as usize).min(m.w).saturating_sub(x).max(1), (b as usize).min(m.h).saturating_sub(y).max(1))
}
/// The straight edge in a part of a picture: where each row (or column) steps most, and the line through those places.
fn straight(m: &Image, (x0, y0, w, h): (usize, usize, usize, usize)) -> Option<([f64; 4], f64, f64)> {
    let g = m.grey();
    let at = |x: usize, y: usize| g[y * m.w + x] as f64;
    // Along rows an upright edge is found, along columns a lying one.
    let search = |rows: bool| -> Option<([f64; 4], f64, f64)> {
        let (across, along) = if rows { (w, h) } else { (h, w) };
        if across < 3 || along < 2 { return None }
        let mut found = vec![];
        for k in 0..along {
            let v = |q: usize| if rows { at(x0 + q, y0 + k) } else { at(x0 + k, y0 + q) };
            let (mut best, mut where_) = (0.0, 0.0);
            for q in 1..across - 1 {
                let step = (v(q + 1) - v(q - 1)).abs();
                if step > best {
                    // To a part of a pixel, by the steps on either side.
                    let (a, c) = (if q > 1 { (v(q) - v(q - 2)).abs() } else { 0.0 }, if q + 2 < across { (v(q + 2) - v(q)).abs() } else { 0.0 });
                    let d = a - 2.0 * step + c;
                    (best, where_) = (step, q as f64 + if d < 0.0 { (0.5 * (a - c) / d).clamp(-0.5, 0.5) } else { 0.0 });
                }
            }
            found.push((k as f64, where_, best));
        }
        let mut strong: Vec<f64> = found.iter().map(|f| f.2).collect();
        strong.sort_by(f64::total_cmp);
        let least = strong[strong.len() / 2] * 0.5;
        if strong[strong.len() / 2] < 2.0 { return None }
        let kept: Vec<&(f64, f64, f64)> = found.iter().filter(|f| f.2 >= least).collect();
        let count = kept.len() as f64;
        let (sk, sq) = (kept.iter().map(|f| f.0).sum::<f64>() / count, kept.iter().map(|f| f.1).sum::<f64>() / count);
        let (up, down) = (kept.iter().map(|f| (f.0 - sk) * (f.1 - sq)).sum::<f64>(), kept.iter().map(|f| (f.0 - sk).powi(2)).sum::<f64>());
        let slope = if down > 0.0 { up / down } else { 0.0 };
        let line = |k: f64| sq + slope * (k - sk);
        let off = (kept.iter().map(|f| (f.1 - line(f.0)).powi(2)).sum::<f64>() / count).sqrt();
        let (a, b) = (0.0, (along - 1) as f64);
        let ends = if rows { [x0 as f64 + line(a), y0 as f64 + a, x0 as f64 + line(b), y0 as f64 + b] } else { [x0 as f64 + a, y0 as f64 + line(a), x0 as f64 + b, y0 as f64 + line(b)] };
        Some((ends, off, kept.iter().map(|f| f.2).sum::<f64>() / count))
    };
    // The one whose places lie best on a line; of two as good, the stronger.
    match (search(true), search(false)) {
        (Some(a), Some(b)) => Some(if (a.1 - b.1).abs() < 0.25 { if a.2 >= b.2 { a } else { b } } else if a.1 < b.1 { a } else { b }),
        (a, b) => a.or(b),
    }
}
pub const LABVIEW: &[(&str, Rule)] = &[
    ("imaq_roi", Do(|x| {
        let r = x[0].floats();
        if r.len() < 4 || r[2] == 0.0 || r[3] == 0.0 || r.iter().any(|v| !v.is_finite()) { return Ok(vec![group(vec![Value::Ints(Arc::new(vec![])), Value::List(Arc::new(vec![]))])]) }
        let (l, t) = (r[0].min(r[0] + r[2]), r[1].min(r[1] + r[3]));
        let q: Vec<i32> = [l, t, l + r[2].abs(), t + r[3].abs()].iter().map(|v| v.round() as i32).collect();
        Ok(vec![group(vec![Value::Ints(Arc::new(q.clone())), Value::List(Arc::new(vec![group(vec![n(0.0), n(3.0), Value::Ints(Arc::new(q))])]))])])
    })),
    ("imaq_roi_region", Do(|x| Ok(vec![match rect(x[0]) { Some([l, t, r, b]) => arr(vec![l, t, r - l, b - t]), None => arr(vec![]) }]))),
    ("imaq_extract", Do(|x| { let m = pic(x[0])?; Ok(vec![Value::Img(Arc::new(cut(m, part(m, x[1]))))]) })),
    ("imaq_find_edge", Do(|x| {
        let m = pic(x[0])?;
        let edges = match straight(m, part(m, x[1])) {
            Some((e, off, _)) => {
                let (a, b) = (point(e[0], e[1]), point(e[2], e[3]));
                let angle = (-(e[3] - e[1])).atan2(e[2] - e[0]).to_degrees();
                vec![group(vec![a.clone(), b.clone(), a, b, n(angle), n(angle), n((1000.0 * (1.0 - off / 5.0)).clamp(0.0, 1000.0)), n(off), n(0.0), Value::Bool(false)])]
            }
            None => vec![],
        };
        Ok(vec![Value::List(Arc::new(edges)), x[0].clone()])
    })),
    ("imaq_match", Do(|x| {
        let (m, p) = (pic(x[0])?, pic(x[1])?);
        let f = seek::find(&shades(m), &shades(p), &seek::Ask { least: x[3].num().clamp(0.0, 1000.0) / 1000.0, most: x[2].int().clamp(1, 1000) as usize, turn: 0.0 })?;
        let (w, h) = (p.w as f64 / 2.0, p.h as f64 / 2.0);
        let all = f.iter().map(|f| group(vec![point(f.x, f.y), n(f.angle), n(100.0), n(f.score * 1000.0), Value::List(Arc::new(vec![point(f.x - w, f.y - h), point(f.x + w, f.y - h), point(f.x + w, f.y + h), point(f.x - w, f.y + h)]))])).collect();
        Ok(vec![Value::List(Arc::new(all)), i(f.len())])
    })),
    ("imaq_intersect", Do(|x| {
        let ends = |v: &Value| { let q = v.items(); (q.first().map_or((f64::NAN, f64::NAN), xy), q.get(1).map_or((f64::NAN, f64::NAN), xy)) };
        let ((a, b), (c, d)) = (ends(x[0]), ends(x[1]));
        let (r, s) = ((b.0 - a.0, b.1 - a.1), (d.0 - c.0, d.1 - c.1));
        let cross = r.0 * s.1 - r.1 * s.0;
        let t = ((c.0 - a.0) * s.1 - (c.1 - a.1) * s.0) / cross;
        let angle = (cross.atan2(r.0 * s.0 + r.1 * s.1)).to_degrees().abs();
        Ok(vec![if cross == 0.0 { point(f64::NAN, f64::NAN) } else { point(a.0 + t * r.0, a.1 + t * r.1) }, n(if angle.is_finite() { angle } else { 0.0 })])
    })),
    ("rgb_to_color", Do(|x| Ok(vec![Value::Int((x[0].int().clamp(0, 255) << 16) | (x[1].int().clamp(0, 255) << 8) | x[2].int().clamp(0, 255))]))),
];
