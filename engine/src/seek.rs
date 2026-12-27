//! Finds a piece of a picture in another one, wherever it is and however it
//! is turned: by how well the shades go up and down together, so that more or
//! less light does not matter. Coarse pictures first, then ever finer ones.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found { pub x: f64, pub y: f64, pub score: f64, pub angle: f64 }
pub struct Ask { pub least: f64, pub most: usize, pub turn: f64 }
/// A picture in shades.
#[derive(Clone)]
pub struct Shades { pub w: usize, pub h: usize, pub px: Vec<f32> }
impl Shades {
    fn half(&self) -> Shades {
        let (w, h) = (self.w / 2, self.h / 2);
        let at = |x: usize, y: usize| self.px[y * self.w + x];
        Shades { w, h, px: (0..w * h).map(|k| { let (x, y) = (k % w * 2, k / w * 2); (at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1)) / 4.0 }).collect() }
    }
    fn between(&self, x: f64, y: f64) -> Option<f32> {
        let e = 1e-6;
        if x < -e || y < -e || x > (self.w - 1) as f64 + e || y > (self.h - 1) as f64 + e { return None }
        let (x, y) = (x.max(0.0), y.max(0.0));
        let (a, b) = ((x as usize).min(self.w - 1), (y as usize).min(self.h - 1));
        let (a2, b2, u, v) = ((a + 1).min(self.w - 1), (b + 1).min(self.h - 1), (x - a as f64) as f32, (y - b as f64) as f32);
        let q = |x: usize, y: usize| self.px[y * self.w + x];
        Some((q(a, b) * (1.0 - u) + q(a2, b) * u) * (1.0 - v) + (q(a, b2) * (1.0 - u) + q(a2, b2) * u) * v)
    }
}

/// The pattern turned: for each row where it starts, and its shades, their
/// mean taken off and their squares adding up to 1.
struct Mask { rows: Vec<(i32, i32, Vec<f32>)>, n: f32, left: i32, right: i32, top: i32, low: i32, off: (f64, f64) }
fn mask(p: &Shades, angle: f64) -> Option<Mask> {
    let (cx, cy) = ((p.w / 2) as i32, (p.h / 2) as i32);
    let (s, c) = angle.to_radians().sin_cos();
    let far = if angle == 0.0 { p.w.max(p.h) as i32 } else { (p.w as f64).hypot(p.h as f64) as i32 / 2 + 2 };
    let (mx, my) = ((p.w - 1) as f64 / 2.0, (p.h - 1) as f64 / 2.0);
    let mut rows = vec![];
    for y in -far..=far {
        let (mut from, mut row) = (0, vec![]);
        for x in -far..=far {
            // Counted anticlockwise, as LabVIEW does; y goes down.
            let (u, v) = (x as f64 * c - y as f64 * s, x as f64 * s + y as f64 * c);
            let q = p.between(u + cx as f64, v + cy as f64);
            if let Some(q) = q { if row.is_empty() { from = x } row.push(q) } else if !row.is_empty() { break }
        }
        if !row.is_empty() { rows.push((y, from, row)) }
    }
    let n = rows.iter().map(|r| r.2.len()).sum::<usize>() as f32;
    let mean = rows.iter().flat_map(|r| &r.2).sum::<f32>() / n;
    rows.iter_mut().flat_map(|r| &mut r.2).for_each(|v| *v -= mean);
    let size = rows.iter().flat_map(|r| &r.2).map(|v| v * v).sum::<f32>().sqrt();
    if size < 1e-3 * n.sqrt() { return None }
    rows.iter_mut().flat_map(|r| &mut r.2).for_each(|v| *v /= size);
    let (dx, dy) = (mx - cx as f64, my - cy as f64);
    Some(Mask {
        n, left: -rows.iter().map(|r| r.1).min()?, right: rows.iter().map(|r| r.1 + r.2.len() as i32 - 1).max()?, top: -rows[0].0, low: rows.last()?.0,
        off: (dx * c + dy * s, -dx * s + dy * c), rows,
    })
}
/// Sums over a row of a·b, b and b², eight at a time.
#[inline]
fn sums(a: &[f32], b: &[f32]) -> [f32; 3] {
    let mut t = [[0f32; 8]; 3];
    let (ca, cb) = (a.chunks_exact(8), b.chunks_exact(8));
    let (ra, rb) = (ca.remainder(), cb.remainder());
    for (a, b) in ca.zip(cb) { for k in 0..8 { t[0][k] += a[k] * b[k]; t[1][k] += b[k]; t[2][k] += b[k] * b[k]; } }
    let mut s = t.map(|t| t.iter().sum::<f32>());
    for (a, b) in ra.iter().zip(rb) { s[0] += a * b; s[1] += b; s[2] += b * b; }
    s
}
impl Mask {
    fn fits(&self, i: &Shades, x: i32, y: i32) -> bool { x >= self.left && y >= self.top && x + self.right < i.w as i32 && y + self.low < i.h as i32 }
    /// From −1 to 1; `flat` is the least spread of the shades that counts.
    fn score(&self, i: &Shades, x: i32, y: i32) -> f32 {
        if !self.fits(i, x, y) { return -1.0 }
        let mut s = [0f32; 3];
        for (dy, dx, row) in &self.rows {
            let from = (y + dy) as usize * i.w + (x + dx) as usize;
            let q = sums(row, &i.px[from..from + row.len()]);
            for k in 0..3 { s[k] += q[k] }
        }
        let spread = s[2] - s[1] * s[1] / self.n;
        if spread <= self.n * 0.05 { 0.0 } else { (s[0] / spread.sqrt()).clamp(-1.0, 1.0) }
    }
}
/// How far the top of a hill is from its middle point.
fn top(a: f32, b: f32, c: f32) -> f64 { let d = a - 2.0 * b + c; if d >= -1e-9 { 0.0 } else { (0.5 * (a - c) / d).clamp(-0.5, 0.5) as f64 } }

/// Of one shade only: there is nothing in it to look for.
pub fn bare(pattern: &Shades) -> bool { mask(pattern, 0.0).is_none() }

/// Best first. The place is that of the pattern's middle, counted from the
/// middle of the first pixel.
pub fn find(image: &Shades, pattern: &Shades, ask: &Ask) -> Result<Vec<Found>, String> {
    if pattern.w < 3 || pattern.h < 3 { return Err("The pattern is too small: it needs 3 × 3 pixels at least.".into()) }
    if mask(pattern, 0.0).is_none() { return Err("The pattern has only one shade, so there is nothing to look for.".into()) }
    if ask.turn <= 0.0 && (pattern.w > image.w || pattern.h > image.h) { return Ok(vec![]) }
    let (mut images, mut patterns) = (vec![image.clone()], vec![pattern.clone()]);
    while patterns.last().unwrap().w.min(patterns.last().unwrap().h) >= 16 && images.len() < 6 {
        let (i, p) = (images.last().unwrap().half(), patterns.last().unwrap().half());
        // Fine stripes may be gone in the coarser picture.
        if mask(&p, 0.0).is_none() || spread(&p) < 0.35 * spread(pattern) { break }
        images.push(i);
        patterns.push(p);
    }
    let last = images.len() - 1;
    let (i, p) = (&images[last], &patterns[last]);
    // A step turns the pattern's edge by about a pixel.
    let step = |p: &Shades| (1.2f64 / (p.w.max(p.h) as f64 / 2.0)).atan().to_degrees();
    let turn = ask.turn.min(180.0);
    let many = if turn <= 0.0 { 0 } else { (turn / step(p)).ceil() as i32 };
    let mut wide = if many == 0 { 0.0 } else { turn / many as f64 };
    let angles: Vec<f64> = (-many..=many).filter(|k| turn < 180.0 || *k > -many).map(|k| k as f64 * wide).collect();
    let gate = (ask.least as f32 * if last > 0 { 0.7 } else { 0.95 }).max(0.1);

    // Everywhere in the coarsest picture.
    let work = i.w * i.h * p.w * p.h * angles.len();
    let hands = if work < 20_000_000 { 1 } else { std::thread::available_parallelism().map_or(2, |n| n.get()).div_ceil(2).clamp(1, 4) };
    let masks: Vec<(f64, Mask)> = angles.iter().filter_map(|&a| Some((a, mask(p, a)?))).collect();
    let line = |y: usize| -> Vec<(f32, u16)> { (0..i.w).map(|x| masks.iter().enumerate().fold((-1.0, 0), |b, (k, m)| { let s = m.1.score(i, x as i32, y as i32); if s > b.0 { (s, k as u16) } else { b } })).collect() };
    let mut map: Vec<Vec<(f32, u16)>> = vec![];
    std::thread::scope(|t| {
        let all: Vec<_> = (0..hands).map(|q| { let line = &line; t.spawn(move || (q..i.h).step_by(hands).map(line).collect::<Vec<_>>()) }).collect();
        let mut parts: Vec<_> = all.into_iter().map(|t| t.join().unwrap().into_iter()).collect();
        for y in 0..i.h { map.push(parts[y % hands].next().unwrap()) }
    });
    let mut all: Vec<(f32, i32, i32, f64)> = vec![];
    for y in 0..i.h {
        for x in 0..i.w {
            let (s, k) = map[y][x];
            if s < gate { continue }
            let around = (y.saturating_sub(1)..=(y + 1).min(i.h - 1)).flat_map(|q| (x.saturating_sub(1)..=(x + 1).min(i.w - 1)).map(move |p| (q, p)));
            if around.into_iter().all(|(q, p)| map[q][p].0 < s || map[q][p].0 == s && (q, p) >= (y, x)) { all.push((s, x as i32, y as i32, masks[k as usize].0)) }
        }
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    all.truncate(ask.most.saturating_mul(4).saturating_add(12).min(4000));

    // Then finer and finer, near each of them.
    let mut done: Vec<Found> = vec![];
    let near = |f: &[Found], x: f64, y: f64| f.iter().any(|f| (f.x - x).abs() < pattern.w as f64 * 0.5 && (f.y - y).abs() < pattern.h as f64 * 0.5);
    let start = wide;
    for (mut s, mut x, mut y, mut a) in all {
        if done.len() >= ask.most.saturating_mul(2).saturating_add(2) { break }
        wide = start;
        for l in (0..last).rev() {
            (x, y, s) = (x * 2, y * 2, -1.0);
            let (i, p) = (&images[l], &patterns[l]);
            wide /= 2.0;
            let mut best = (s, x, y, a);
            for da in if start > 0.0 { &[-1.0, 0.0, 1.0][..] } else { &[0.0] } {
                let Some(m) = mask(p, a + da * wide) else { continue };
                for dy in -2..=2 { for dx in -2..=2 { let s = m.score(i, x + dx, y + dy); if s > best.0 { best = (s, x + dx, y + dy, a + da * wide) } } }
            }
            (s, x, y, a) = best;
            if s < gate { break }
        }
        if s < gate { continue }
        let (mut a, mut b) = (a, wide);
        // The angle to a small part of a step.
        while b > 0.05 {
            b /= 2.0;
            for q in [a - b, a + b] {
                let Some(m) = mask(pattern, q) else { continue };
                for (dx, dy) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] { let v = m.score(image, x + dx, y + dy); if v > s { (s, a, x, y) = (v, q, x + dx, y + dy) } }
            }
        }
        if (s as f64) < ask.least { continue }
        let Some(m) = mask(pattern, a) else { continue };
        let q = |dx: i32, dy: i32| m.score(image, x + dx, y + dy);
        let (l, r, u, d) = (q(-1, 0), q(1, 0), q(0, -1), q(0, 1));
        let (fx, fy) = (x as f64 + m.off.0 + if l.min(r) > -1.0 { top(l, s, r) } else { 0.0 }, y as f64 + m.off.1 + if u.min(d) > -1.0 { top(u, s, d) } else { 0.0 });
        if !near(&done, fx, fy) { done.push(Found { x: fx, y: fy, score: s as f64, angle: if a > 180.0 { a - 360.0 } else if a <= -180.0 { a + 360.0 } else { a } }) }
    }
    done.sort_by(|a, b| b.score.total_cmp(&a.score));
    done.truncate(ask.most);
    Ok(done)
}
fn spread(p: &Shades) -> f32 {
    let n = p.px.len() as f32;
    let m = p.px.iter().sum::<f32>() / n;
    (p.px.iter().map(|v| (v - m) * (v - m)).sum::<f32>() / n).sqrt()
}
