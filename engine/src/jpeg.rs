//! Reads JPEG pictures, those that come row by row and those that come
//! blurred first and sharper after.
use crate::image::Image;

const CUT: &str = "The JPEG picture is damaged.";
const ZIG: [usize; 64] = [0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63];

/// Codes by length: the first of each, how many end there, and where their
/// values begin.
#[derive(Clone, Default)]
struct Codes { count: [i32; 17], values: Vec<u8> }
struct Part { id: u8, h: usize, v: usize, q: usize, bw: usize, bh: usize, data: Vec<i32>, dc: usize, ac: usize, last: i32 }

/// The bits of a scan. After its end it gives noughts.
struct Bits<'a> { b: &'a [u8], at: usize, held: u32, n: u32 }
impl Bits<'_> {
    fn bit(&mut self) -> i32 {
        if self.n == 0 {
            let c = self.b.get(self.at).copied().unwrap_or(0);
            // A marker stops it; 0xff 0x00 is a plain 0xff.
            if c == 0xff && self.b.get(self.at + 1).copied().unwrap_or(0xd9) != 0 { self.held = 0 } else { self.held = c as u32; if self.at < self.b.len() { self.at += 1 + (c == 0xff) as usize } }
            self.n = 8;
        }
        self.n -= 1;
        (self.held >> self.n & 1) as i32
    }
    fn bits(&mut self, n: u32) -> i32 { (0..n).fold(0, |v, _| v << 1 | self.bit()) }
    /// A number told by its size and its bits.
    fn signed(&mut self, n: u32) -> i32 { let v = self.bits(n); if n > 0 && v < 1 << (n - 1) { v - (1 << n) + 1 } else { v } }
    fn code(&mut self, c: &Codes) -> u8 {
        let (mut code, mut first, mut index) = (0, 0, 0);
        for n in 1..=16 {
            code |= self.bit();
            if code - first < c.count[n] { return c.values.get((index + code - first) as usize).copied().unwrap_or(0) }
            index += c.count[n];
            first = (first + c.count[n]) << 1;
            code <<= 1;
        }
        0
    }
}

pub fn read(b: &[u8]) -> Result<Image, String> {
    let two = |at: usize| b.get(at..at + 2).map(|c| (c[0] as usize) << 8 | c[1] as usize).ok_or(CUT);
    let (mut quant, mut codes) = ([[1i32; 64]; 4], vec![Codes::default(); 8]);
    let (mut w, mut h, mut parts, mut slow, mut again, mut adobe) = (0, 0, Vec::<Part>::new(), false, 0usize, None);
    let mut at = 2;
    while at + 4 <= b.len() {
        if b[at] != 0xff { at += 1; continue }
        let mark = b[at + 1];
        if matches!(mark, 0xff) { at += 1; continue }
        if matches!(mark, 0 | 1 | 0xd0..=0xd8) { at += 2; continue }
        if mark == 0xd9 { break }
        let len = two(at + 2)?;
        let d = b.get(at + 4..at + 2 + len.max(2)).ok_or(CUT)?;
        at += 2 + len;
        match mark {
            0xdb => { let mut q = 0; while q < d.len() {
                let (wide, t) = (d[q] >> 4 > 0, (d[q] & 3) as usize);
                let v = d.get(q + 1..q + 1 + if wide { 128 } else { 64 }).ok_or(CUT)?;
                for k in 0..64 { quant[t][ZIG[k]] = if wide { (v[2 * k] as i32) << 8 | v[2 * k + 1] as i32 } else { v[k] as i32 } }
                q += 1 + v.len();
            } }
            0xc4 => { let mut q = 0; while q + 17 <= d.len() {
                let mut c = Codes::default();
                for k in 1..=16 { c.count[k] = d[q + k] as i32 }
                let n = c.count.iter().sum::<i32>() as usize;
                c.values = d.get(q + 17..q + 17 + n).ok_or(CUT)?.to_vec();
                codes[(d[q] >> 4 & 1) as usize * 4 + (d[q] & 3) as usize] = c;
                q += 17 + n;
            } }
            0xc0..=0xc2 => {
                if d.len() < 6 || d.len() < 6 + 3 * d[5] as usize || !parts.is_empty() { return Err(CUT.into()) }
                if d[0] != 8 { return Err("Only JPEG pictures with 8 bits can be read.".into()) }
                (h, w, slow) = ((d[1] as usize) << 8 | d[2] as usize, (d[3] as usize) << 8 | d[4] as usize, mark == 0xc2);
                if w * h == 0 || w * h > crate::image::MOST { return Err("The JPEG picture is empty or too large.".into()) }
                for c in d[6..].chunks_exact(3).take(d[5] as usize) { parts.push(Part { id: c[0], h: (c[1] >> 4) as usize, v: (c[1] & 15) as usize, q: (c[2] & 3) as usize, bw: 0, bh: 0, data: vec![], dc: 0, ac: 0, last: 0 }) }
                if parts.iter().any(|p| !(1..=4).contains(&p.h) || !(1..=4).contains(&p.v)) || !matches!(parts.len(), 1 | 3 | 4) { return Err(CUT.into()) }
                let (mh, mv) = most(&parts);
                for p in &mut parts {
                    (p.bw, p.bh) = (w.div_ceil(8 * mh) * p.h, h.div_ceil(8 * mv) * p.v);
                    p.data = vec![0; p.bw * p.bh * 64];
                }
            }
            0xc3 | 0xc5..=0xc7 | 0xc9..=0xcf => return Err("This kind of JPEG picture is rare and cannot be read. Save it as PNG.".into()),
            0xdd => again = two(at - len + 2)?,
            0xee if d.starts_with(b"Adobe") => adobe = d.get(11).copied(),
            0xda => {
                let n = *d.first().ok_or(CUT)? as usize;
                if d.len() < 4 + 2 * n || parts.is_empty() || n == 0 { return Err(CUT.into()) }
                let mut on = vec![];
                for c in d[1..].chunks_exact(2).take(n) {
                    let k = parts.iter().position(|p| p.id == c[0]).ok_or(CUT)?;
                    (parts[k].dc, parts[k].ac) = ((c[1] >> 4 & 3) as usize, 4 + (c[1] & 3) as usize);
                    on.push(k);
                }
                let e = &d[1 + 2 * n..];
                let how = if slow { How { from: e[0] as usize, to: (e[1] as usize).min(63), high: (e[2] >> 4) as u32, low: (e[2] & 15) as u32, slow } } else { How { from: 0, to: 63, high: 0, low: 0, slow } };
                at = scan(b, at, &mut parts, &on, &codes, &how, again, (w, h));
            }
            _ => {}
        }
    }
    if parts.is_empty() { return Err(CUT.into()) }
    Ok(paint(&parts, &quant, w, h, adobe))
}
struct How { from: usize, to: usize, high: u32, low: u32, slow: bool }
fn most(p: &[Part]) -> (usize, usize) { (p.iter().map(|p| p.h).max().unwrap(), p.iter().map(|p| p.v).max().unwrap()) }

#[allow(clippy::too_many_arguments)]
fn scan(b: &[u8], from: usize, parts: &mut [Part], on: &[usize], codes: &[Codes], how: &How, again: usize, (w, h): (usize, usize)) -> usize {
    let mut r = Bits { b, at: from, held: 0, n: 0 };
    let (mh, mv) = most(parts);
    // One part alone has only the blocks that are in the picture.
    let (across, down) = if let [k] = on { let p = &parts[*k]; ((w * p.h).div_ceil(8 * mh), (h * p.v).div_ceil(8 * mv)) } else { (w.div_ceil(8 * mh), h.div_ceil(8 * mv)) };
    let mut run = 0;
    parts.iter_mut().for_each(|p| p.last = 0);
    for m in 0..across * down {
        if again > 0 && m > 0 && m % again == 0 {
            // On to the marker, and past it.
            r.n = 0;
            while r.at + 1 < b.len() && !(b[r.at] == 0xff && matches!(b[r.at + 1], 0xd0..=0xd7)) {
                if b[r.at] == 0xff && !matches!(b[r.at + 1], 0 | 0xff) { return r.at }
                r.at += 1;
            }
            r.at += 2;
            run = 0;
            parts.iter_mut().for_each(|p| p.last = 0);
        }
        for &k in on {
            let p = &mut parts[k];
            let (ph, pv) = if on.len() == 1 { (1, 1) } else { (p.h, p.v) };
            for q in 0..ph * pv {
                let (x, y) = (m % across * ph + q % ph, m / across * pv + q / ph);
                let from = (y * p.bw + x) * 64;
                block(&mut r, &mut p.data[from..from + 64], &codes[p.dc], &codes[p.ac], &mut p.last, how, &mut run);
            }
        }
    }
    r.at
}

fn block(r: &mut Bits, d: &mut [i32], dc: &Codes, ac: &Codes, last: &mut i32, how: &How, run: &mut i32) {
    let bit = 1 << how.low;
    let mut k = how.from;
    if k == 0 {
        if how.high == 0 { let n = r.code(dc) as u32; *last += r.signed(n.min(16)); d[0] = *last * bit } else if r.bit() == 1 { d[0] |= bit }
        k = 1;
        if how.slow { return }
    }
    if how.high == 0 {
        if *run > 0 { *run -= 1; return }
        while k <= how.to {
            let c = r.code(ac);
            let (skip, n) = ((c >> 4) as usize, (c & 15) as u32);
            if n == 0 {
                if skip == 15 { k += 16; continue }
                if how.slow { *run = (1 << skip) - 1 + r.bits(skip as u32) }
                return;
            }
            k += skip;
            let v = r.signed(n);
            if k < 64 { d[ZIG[k]] = v * bit }
            k += 1;
        }
        return;
    }
    // One more bit for what is there already, and new ones between.
    let finer = |r: &mut Bits, v: &mut i32| if r.bit() == 1 && *v & bit == 0 { *v += if *v > 0 { bit } else { -bit } };
    if *run == 0 {
        while k <= how.to {
            let c = r.code(ac);
            let (mut skip, n) = ((c >> 4) as i32, c & 15);
            let mut new = 0;
            if n == 0 {
                if skip < 15 { *run = (1 << skip) + r.bits(skip as u32); break }
            } else { new = if r.bit() == 1 { bit } else { -bit } }
            while k <= how.to {
                let v = &mut d[ZIG[k]];
                k += 1;
                if *v != 0 { finer(r, v) } else if skip == 0 { *v = new; break } else { skip -= 1 }
            }
        }
    }
    if *run > 0 {
        while k <= how.to { let v = &mut d[ZIG[k]]; if *v != 0 { finer(r, v) } k += 1 }
        *run -= 1;
    }
}

fn paint(parts: &[Part], quant: &[[i32; 64]; 4], w: usize, h: usize, adobe: Option<u8>) -> Image {
    let mut wave = [[0f32; 8]; 8];
    for (x, l) in wave.iter_mut().enumerate() { for (u, v) in l.iter_mut().enumerate() { *v = ((2 * x + 1) as f32 * u as f32 * std::f32::consts::PI / 16.0).cos() * if u == 0 { 0.125f32.sqrt() } else { 0.5 } } }
    let planes: Vec<Vec<f32>> = parts.iter().map(|p| {
        let mut out = vec![0f32; p.bw * p.bh * 64];
        for (k, d) in p.data.chunks_exact(64).enumerate() {
            let (left, top) = (k % p.bw * 8, k / p.bw * 8);
            let mut half = [[0f32; 8]; 8];
            for v in 0..8 {
                let row: [f32; 8] = std::array::from_fn(|u| (d[v * 8 + u] * quant[p.q][v * 8 + u]) as f32);
                if row.iter().all(|c| *c == 0.0) { continue }
                for x in 0..8 { half[v][x] = (0..8).map(|u| row[u] * wave[x][u]).sum() }
            }
            for y in 0..8 {
                let to = &mut out[(top + y) * p.bw * 8 + left..][..8];
                for (x, o) in to.iter_mut().enumerate() { *o = (0..8).map(|v| half[v][x] * wave[y][v]).sum::<f32>() + 128.0 }
            }
        }
        out
    }).collect();
    let (mh, mv) = most(parts);
    let at = |k: usize, x: usize, y: usize| {
        let p = &parts[k];
        let row = p.bw * 8;
        if p.h == mh && p.v == mv { return planes[k][y * row + x] }
        // Between the coarser points of the colours.
        let (fx, fy) = (((x as f32 + 0.5) * p.h as f32 / mh as f32 - 0.5).max(0.0), ((y as f32 + 0.5) * p.v as f32 / mv as f32 - 0.5).max(0.0));
        let (a, b) = (fx as usize, fy as usize);
        let (a2, b2) = ((a + 1).min((w * p.h).div_ceil(mh) - 1).max(a), (b + 1).min((h * p.v).div_ceil(mv) - 1).max(b));
        let (u, v) = (fx - a as f32, fy - b as f32);
        let q = |x: usize, y: usize| planes[k][y * row + x];
        (q(a, b) * (1.0 - u) + q(a2, b) * u) * (1.0 - v) + (q(a, b2) * (1.0 - u) + q(a2, b2) * u) * v
    };
    let round = |v: f32| v.round().clamp(0.0, 255.0);
    if parts.len() == 1 { return Image::new(w, h, 1, (0..w * h).map(|k| round(at(0, k % w, k / w))).collect()) }
    let rgb = adobe == Some(0) || adobe.is_none() && parts[0].id == b'R';
    let mut px = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        for x in 0..w {
            let (a, b, c) = (at(0, x, y), at(1, x, y), at(2, x, y));
            let mut q = if rgb { [a, b, c] } else { [a + 1.402 * (c - 128.0), a - 0.344_136 * (b - 128.0) - 0.714_136 * (c - 128.0), a + 1.772 * (b - 128.0)] };
            // Inks, as print shops use them, written the other way round.
            if parts.len() == 4 { let k = at(3, x, y) / 255.0; q = q.map(|v| v.clamp(0.0, 255.0) * k) }
            px.extend(q.map(round));
        }
    }
    Image::new(w, h, 3, px)
}
