//! More to do with pictures: reading, finding, levelling, comparing.
use super::*;

/// The largest or the smallest shade in a square around each pixel.
fn extreme(p: &[f32], w: usize, r: usize, most: bool) -> Vec<f32> {
    let h = p.len() / w;
    let pick = |a: f32, b: f32| if most { a.max(b) } else { a.min(b) };
    // Van Herk: as quick for a wide one as for a narrow one.
    let along = |v: &[f32]| -> Vec<f32> {
        let (n, k) = (v.len(), 2 * r + 1);
        let at = |q: usize| v[q.saturating_sub(r).min(n - 1)];
        let m = (n + 2 * r).div_ceil(k) * k;
        let (mut a, mut b): (Vec<f32>, Vec<f32>) = ((0..m).map(at).collect(), (0..m).map(at).collect());
        for q in 1..m { if q % k != 0 { a[q] = pick(a[q], a[q - 1]) } }
        for q in (0..m - 1).rev() { if q % k != k - 1 { b[q] = pick(b[q], b[q + 1]) } }
        (0..n).map(|q| pick(b[q], a[q + 2 * r])).collect()
    };
    let rows: Vec<f32> = p.chunks_exact(w).flat_map(along).collect();
    let mut out = vec![0f32; p.len()];
    for x in 0..w { for (y, v) in along(&(0..h).map(|y| rows[y * w + x]).collect::<Vec<_>>()).into_iter().enumerate() { out[y * w + x] = v } }
    out
}
/// Peaks of a map: the highest pixel of each square around it.
fn peaks(p: &[f32], w: usize, r: usize, least: f32, most: usize) -> Vec<(f64, f64, f64)> {
    let top = extreme(p, w, r.max(1), true);
    let mut k: Vec<usize> = (0..p.len()).filter(|&k| p[k] > least && p[k] == top[k]).collect();
    k.sort_by(|a, b| p[*b].total_cmp(&p[*a]));
    let h = p.len() / w;
    let sub = |a: f32, b: f32, c: f32| { let d = a - 2.0 * b + c; if d < 0.0 { (0.5 * (a - c) / d).clamp(-0.5, 0.5) as f64 } else { 0.0 } };
    let mut out: Vec<(f64, f64, f64)> = vec![];
    for k in k {
        if out.len() >= most { break }
        let (x, y) = (k % w, k / w);
        // On a flat top there are many as high: one is enough.
        if out.iter().any(|o| (o.0 - x as f64).abs() <= r as f64 && (o.1 - y as f64).abs() <= r as f64) { continue }
        let dx = if x > 0 && x + 1 < w { sub(p[k - 1], p[k], p[k + 1]) } else { 0.0 };
        let dy = if y > 0 && y + 1 < h { sub(p[k - w], p[k], p[k + w]) } else { 0.0 };
        out.push((x as f64 + dx, y as f64 + dy, p[k] as f64));
    }
    out
}
fn three(f: &[(f64, f64, f64)]) -> [Value; 4] { [i(f.len()), arr(f.iter().map(|f| f.0).collect()), arr(f.iter().map(|f| f.1).collect()), arr(f.iter().map(|f| f.2).collect())] }
/// Least squares of a plane, or a bent one, through the shades.
fn sheet(p: &[f32], w: usize, bent: bool) -> Vec<f32> {
    let h = p.len() / w;
    let terms = |k: usize| { let (x, y) = ((k % w) as f64 / w as f64 - 0.5, (k / w) as f64 / h as f64 - 0.5); [1.0, x, y, x * x, x * y, y * y] };
    let n = if bent && w > 2 && h > 2 { 6 } else { 3 };
    let mut a = [[0f64; 7]; 6];
    for (k, v) in p.iter().enumerate() { let t = terms(k); for i in 0..n { for j in 0..n { a[i][j] += t[i] * t[j] } a[i][6] += t[i] * *v as f64 } }
    let mut c = [0f64; 6];
    for i in 0..n { a[i][i] += 1e-9 * p.len() as f64 }
    for i in 0..n { for j in i + 1..n { let f = a[j][i] / a[i][i]; for k in i..7 { a[j][k] -= f * a[i][k] } } }
    for i in (0..n).rev() { c[i] = (a[i][6] - (i + 1..n).map(|j| a[i][j] * c[j]).sum::<f64>()) / a[i][i] }
    (0..p.len()).map(|k| terms(k).iter().zip(&c).map(|(t, c)| t * c).sum::<f64>() as f32).collect()
}
/// One pixel wide lines through the middle of white pieces (Zhang and Suen).
fn thin(b: &[bool], w: usize) -> Vec<bool> {
    let h = b.len() / w;
    let mut b = b.to_vec();
    let mut on: Vec<usize> = (0..b.len()).filter(|k| b[*k]).collect();
    loop {
        let before = on.len();
        for turn in 0..2 {
            let gone: Vec<usize> = on.iter().copied().filter(|&k| {
                let (x, y) = ((k % w) as isize, (k / w) as isize);
                let at = |dx: isize, dy: isize| x + dx >= 0 && y + dy >= 0 && x + dx < w as isize && y + dy < h as isize && b[((y + dy) * w as isize + x + dx) as usize];
                let p = [at(0, -1), at(1, -1), at(1, 0), at(1, 1), at(0, 1), at(-1, 1), at(-1, 0), at(-1, -1)];
                let c = p.iter().filter(|p| **p).count();
                let s = (0..8).filter(|&q| !p[q] && p[(q + 1) % 8]).count();
                (2..=6).contains(&c) && s == 1 && if turn == 0 { !(p[0] && p[2] && p[4]) && !(p[2] && p[4] && p[6]) } else { !(p[0] && p[2] && p[6]) && !(p[0] && p[4] && p[6]) }
            }).collect();
            for k in &gone { b[*k] = false }
            on.retain(|k| b[*k]);
        }
        if on.len() == before { return b }
    }
}

// Reading letters

/// Pieces of ink, line by line and from left to right; a space where there is a gap.
fn signs(b: &[bool], w: usize) -> Vec<Vec<(usize, usize, usize, usize)>> {
    let (mark, count) = pieces(b, w, true);
    let mut e = vec![(usize::MAX, usize::MAX, 0, 0, 0usize); count + 1];
    for (k, m) in mark.iter().enumerate().filter(|m| *m.1 > 0) { let (x, y, q) = (k % w, k / w, &mut e[*m as usize]); *q = (q.0.min(x), q.1.min(y), q.2.max(x), q.3.max(y), q.4 + 1) }
    let mut e: Vec<_> = e.into_iter().skip(1).filter(|q| q.4 >= 6).collect();
    e.sort_by_key(|q| q.1);
    let mut rows: Vec<Vec<(usize, usize, usize, usize, usize)>> = vec![];
    // Tall ones make the lines, small ones go to the line they are in.
    let tall = { let mut t: Vec<usize> = e.iter().map(|q| q.3 - q.1).collect(); t.sort_unstable(); t.get(t.len() / 2).copied().unwrap_or(0) };
    for big in [true, false] {
        for q in e.iter().filter(|q| (2 * (q.3 - q.1) >= tall) == big) {
            let mid = (q.1 + q.3) / 2;
            match rows.iter_mut().find(|r| { let (a, b) = r.iter().fold((usize::MAX, 0), |s, p| (s.0.min(p.1), s.1.max(p.3))); let more = if big { 0 } else { tall / 2 }; mid + more >= a && mid <= b + more }) { Some(r) => r.push(*q), None => rows.push(vec![*q]) }
        }
    }
    rows.sort_by_key(|r| r.iter().map(|q| q.1).min());
    rows.into_iter().map(|mut r| {
        r.sort_by_key(|q| q.0);
        // A dot over its letter belongs to it.
        let mut out: Vec<(usize, usize, usize, usize)> = vec![];
        for q in r { match out.last_mut() { Some(l) if (q.0 + q.2) / 2 <= l.2 + 1 && (l.0 + l.2) / 2 + 1 >= q.0 => *l = (l.0.min(q.0), l.1.min(q.1), l.2.max(q.2), l.3.max(q.3)), _ => out.push((q.0, q.1, q.2, q.3)) } }
        out
    }).collect()
}
struct Sign { px: Vec<f32>, tall: f64, high: f64, wide: f64 }
/// A sign brought to one size; and how it stands in its line.
fn shape(g: &[f32], w: usize, q: (usize, usize, usize, usize), line: (usize, usize)) -> Sign {
    let (n, dw, dh) = (16usize, (q.2 - q.0 + 1) as f64, (q.3 - q.1 + 1) as f64);
    let mut px: Vec<f32> = (0..n * n).map(|k| {
        // A rim of ground all round, so that a full square is a shape too.
        let (a, b) = (k % n, k / n);
        if a == 0 || b == 0 || a == n - 1 || b == n - 1 { return 0.0 }
        let mut s = 0.0;
        for t in 0..16 { let (x, y) = (((a - 1) as f64 + ((t % 4) as f64 + 0.5) / 4.0) / (n - 2) as f64 * dw, ((b - 1) as f64 + ((t / 4) as f64 + 0.5) / 4.0) / (n - 2) as f64 * dh); s += g[(q.1 + y as usize).min(q.3) * w + (q.0 + x as usize).min(q.2)] }
        s / 16.0
    }).collect();
    px = gauss(&px, n, 0.8);
    let m = px.iter().sum::<f32>() / px.len() as f32;
    let s = px.iter().map(|v| (v - m).powi(2)).sum::<f32>().sqrt().max(1e-6);
    px.iter_mut().for_each(|v| *v = (*v - m) / s);
    let t = (line.1 - line.0 + 1) as f64;
    Sign { px, tall: dh / t, high: (q.1 - line.0) as f64 / t, wide: dw / dh }
}
fn alike(a: &Sign, b: &Sign) -> f64 { a.px.iter().zip(&b.px).map(|(a, b)| a * b).sum::<f32>() as f64 - 0.35 * (a.tall - b.tall).abs() - 0.35 * (a.high - b.high).abs() - 0.25 * (a.wide / b.wide).ln().abs().min(2.0) }
type Rows = Vec<Vec<((usize, usize, usize, usize), Sign)>>;
fn all_signs(m: &Image, dark: bool) -> Rows {
    let g = m.grey();
    let l = level(&g, m.range());
    let b: Vec<bool> = g.iter().map(|v| (*v > l) != dark).collect();
    let ink: Vec<f32> = b.iter().map(|b| *b as u8 as f32).collect();
    signs(&b, m.w).into_iter().map(|r| { let line = r.iter().fold((usize::MAX, 0), |s, q| (s.0.min(q.1), s.1.max(q.3))); r.into_iter().map(|q| (q, shape(&ink, m.w, q, line))).collect() }).collect()
}
fn read(m: &Image, dark: bool, known: &[(char, Sign)]) -> Made {
    let (mut text, mut score, mut c) = (String::new(), vec![], (vec![], vec![]));
    for (k, r) in all_signs(m, dark).iter().enumerate() {
        if k > 0 { text.push('\n') }
        let high = r.iter().map(|q| q.0.3 - q.0.1 + 1).max().unwrap_or(1);
        let mut end = None;
        for (q, s) in r {
            if end.is_some_and(|e| q.0 > e + 1 + high * 45 / 100) { text.push(' ') }
            end = Some(q.2);
            let Some((l, v)) = known.iter().map(|(l, t)| (*l, alike(s, t))).max_by(|a, b| a.1.total_cmp(&b.1)) else { continue };
            text.push(if v > 0.35 { l } else { '?' });
            score.push(v.max(0.0) * 1000.0);
            c.0.push((q.0 + q.2) as f64 / 2.0);
            c.1.push((q.1 + q.3) as f64 / 2.0);
        }
    }
    let least = score.iter().copied().fold(f64::INFINITY, f64::min);
    Ok(vec![Value::text(text), i(score.len()), n(if least.is_finite() { least.min(1000.0) } else { 0.0 }), arr(c.0), arr(c.1), arr(score)])
}

// Barcodes

/// Code 128: widths of bars and gaps for each of its values.
const BARS: &str = "212222222122222221121223121322131222122213122312132212221213221312231212112232122132122231113222123122123221223211221132221231213212223112312131311222321122321221312212322112322211212123212321232121111323131123131321112313132113132311211313231113231311112133112331132131113123113321133121313121211331231131213113213311213131311123311321331121312113312311332111314111221411431111111224111422121124121421141122141221112214112412122114122411142112142211241211221114413111241112134111111242121142121241114212124112124211411212421112421211212141214121412121111143111341131141114113114311411113411311113141114131311141411131211412211214211232";
const ENDS: [u8; 7] = [2, 3, 3, 1, 1, 1, 2];
const DIGITS: [&str; 10] = ["3211", "2221", "2122", "1411", "1132", "1231", "1114", "1312", "1213", "3112"];
fn bars(k: usize) -> Vec<u8> { BARS.as_bytes()[k * 6..k * 6 + 6].iter().map(|b| b - b'0').collect() }
/// How far widths are from a pattern of `n` units, each unit counted.
fn apart(w: &[f64], p: impl Iterator<Item = u8>, n: f64) -> f64 { let s: f64 = w.iter().sum(); w.iter().zip(p).map(|(w, p)| (w / s * n - p as f64).abs()).fold(0.0, f64::max) }
fn code128(r: &[f64]) -> Option<String> {
    for at in 0..r.len().saturating_sub(18) {
        let of = |q: &[f64]| (0..106).map(|k| (k, apart(q, bars(k).into_iter(), 11.0))).min_by(|a, b| a.1.total_cmp(&b.1)).filter(|b| b.1 < 0.6).map(|b| b.0);
        let Some(first @ 103..=105) = of(&r[at..at + 6]) else { continue };
        let mut all = vec![first];
        let mut k = at + 6;
        while k + 7 <= r.len() {
            if all.len() >= 3 && apart(&r[k..k + 7], ENDS.into_iter(), 13.0) < 0.6 {
                let last = all.pop()?;
                if all.iter().enumerate().map(|(k, v)| v * k.max(1)).sum::<usize>() % 103 != last { return None }
                let (mut set, mut out, mut once) = (all[0] - 103, String::new(), None);
                for &v in &all[1..] {
                    let now = once.take().unwrap_or(set);
                    match (now, v) {
                        (2, 0..=99) => out += &format!("{v:02}"),
                        (_, 102) => {}
                        (2, 100) => set = 1, (2, 101) => set = 0,
                        (_, 99) => set = 2,
                        (0, 100) => set = 1, (1, 101) => set = 0,
                        (0, 98) => once = Some(1), (1, 98) => once = Some(0),
                        (0, 64..=95) => out.push((v as u8 - 64) as char),
                        (_, 0..=95) => out.push((v as u8 + 32) as char),
                        _ => {}
                    }
                }
                return Some(out);
            }
            all.push(of(&r[k..k + 6])?);
            k += 6;
        }
    }
    None
}
fn ean(r: &[f64]) -> Option<String> {
    for at in 0..r.len().saturating_sub(58) {
        let r = &r[at..at + 59];
        let unit = r.iter().sum::<f64>() / 95.0;
        if ![0, 1, 2, 27, 28, 29, 30, 31, 56, 57, 58].iter().all(|k| (r[*k] / unit - 1.0).abs() < 0.6) { continue }
        let mut d = vec![];
        let mut odd = 0;
        for q in 0..12 {
            let w = &r[if q < 6 { 3 + q * 4 } else { 8 + q * 4 }..][..4];
            // On the left a digit may also be the other way round.
            let (_, v, turned) = (0..10).flat_map(|v| [(apart(w, DIGITS[v].bytes().map(|b| b - b'0'), 7.0), v, false), (apart(w, DIGITS[v].bytes().rev().map(|b| b - b'0'), 7.0), v, true)]).filter(|c| q < 6 || !c.2).min_by(|a, b| a.0.total_cmp(&b.0)).filter(|c| c.0 < 0.7)?;
            d.push(v);
            if q < 6 { odd = odd * 2 + turned as usize }
        }
        let first = [0b000000, 0b001011, 0b001101, 0b001110, 0b010011, 0b011001, 0b011100, 0b010101, 0b010110, 0b011010].iter().position(|p| *p == odd)?;
        d.insert(0, first);
        if d.iter().enumerate().map(|(k, v)| v * if k % 2 == 1 { 3 } else { 1 }).sum::<usize>() % 10 == 0 { return Some(d.iter().map(|d| (b'0' + *d as u8) as char).collect()) }
    }
    None
}
/// Bars and gaps along a line, beginning with a bar.
fn runs(p: &[f64]) -> Vec<f64> {
    let (a, b) = p.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
    if b - a < 25.0 { return vec![] }
    let half = (a + b) / 2.0;
    let mut cut = vec![];
    for k in 1..p.len() { if (p[k - 1] < half) != (p[k] < half) { cut.push(k as f64 - 1.0 + (half - p[k - 1]) / (p[k] - p[k - 1])) } }
    if p[0] < half { cut.insert(0, 0.0) }
    cut.windows(2).map(|w| w[1] - w[0]).collect()
}

/// From four corners to a rectangle: the eight numbers of the view.
fn view(from: [(f64, f64); 4], to: [(f64, f64); 4]) -> Option<[f64; 8]> {
    let mut a = [[0f64; 9]; 8];
    for k in 0..4 {
        let ((x, y), (u, v)) = (from[k], to[k]);
        a[2 * k] = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u];
        a[2 * k + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v];
    }
    for k in 0..8 {
        let best = (k..8).max_by(|p, q| a[*p][k].abs().total_cmp(&a[*q][k].abs()))?;
        a.swap(k, best);
        if a[k][k].abs() < 1e-9 { return None }
        for j in 0..8 { if j != k { let f = a[j][k] / a[k][k]; for q in k..9 { a[j][q] -= f * a[k][q] } } }
    }
    Some(std::array::from_fn(|k| a[k][8] / a[k][k]))
}

pub const ALL: &[(&str, Rule)] = &[
    // Reading
    ("img_read_text", Do(|x| {
        let m = pic(x[0])?;
        let only = x[2].str();
        // The known letters are drawn, and then looked at as those in the picture are.
        let all: Vec<char> = (33u8..127).map(|c| c as char).filter(|c| if only.is_empty() { c.is_ascii_alphanumeric() || ".-+/%()=".contains(*c) } else { only.contains(*c) }).collect();
        let known: Vec<(char, Sign)> = all.iter().filter_map(|c| {
            let mut m = Image::new(110, 60, 1, vec![0.0; 6600]);
            // An H and a p beside it give the line its height.
            text(&mut m, &format!("H{c}p"), 55.0, 30.0, 28.0, 0.0, true, [255.0; 3]);
            let mut r = all_signs(&m, false);
            let r = r.remove(0);
            (r.len() == 3).then(|| { let mut r = r; (*c, r.remove(1).1) })
        }).collect();
        // Without a letter below the line, the line is shorter.
        let short: Vec<(char, Sign)> = all.iter().filter(|c| !"gjpqy()/%,;Q".contains(**c)).filter_map(|c| { let mut m = Image::new(110, 60, 1, vec![0.0; 6600]); text(&mut m, &format!("H{c}H"), 55.0, 30.0, 28.0, 0.0, true, [255.0; 3]); let mut r = all_signs(&m, false).remove(0); (r.len() == 3).then(|| (*c, r.remove(1).1)) }).collect();
        read(m, x[1].flag(), &known.into_iter().chain(short).collect::<Vec<_>>())
    })),
    ("img_read_learnt", Do(|x| {
        let (m, e) = (pic(x[0])?, pic(x[1])?);
        let s: Vec<Sign> = all_signs(e, x[3].flag()).into_iter().flatten().map(|q| q.1).collect();
        let c: Vec<char> = x[2].str().chars().filter(|c| !c.is_whitespace()).collect();
        if s.len() != c.len() { return Err(format!("The example picture shows {} letters, but the example text has {}.", s.len(), c.len())) }
        read(m, x[3].flag(), &c.into_iter().zip(s).collect::<Vec<_>>())
    })),
    ("img_barcode", Do(|x| {
        let t = x[0].str();
        if t.is_empty() || !t.bytes().all(|b| (32..127).contains(&b)) { return Err("A barcode holds plain letters, digits and signs.".into()) }
        let mut v: Vec<usize> = vec![104];
        v.extend(t.bytes().map(|b| b as usize - 32));
        v.push(v.iter().enumerate().map(|(k, v)| v * k.max(1)).sum::<usize>() % 103);
        let (unit, h) = (x[1].int().clamp(1, 20) as usize, x[2].int().clamp(8, 2000) as usize);
        let mut row = vec![255f32; 10 * unit];
        let mut dark = true;
        for w in v.iter().flat_map(|k| bars(*k)).chain(ENDS) { row.extend(std::iter::repeat_n(if dark { 0.0 } else { 255.0 }, w as usize * unit)); dark = !dark }
        row.extend(vec![255.0; 10 * unit]);
        let quiet = vec![255f32; row.len() * 5];
        out(row.len(), h + 10, 1, [quiet.clone(), row.repeat(h), quiet].concat())
    })),
    ("img_read_barcode", Do(|x| {
        let m = pic(x[0])?;
        let g = Image::new(m.w, m.h, 1, m.grey().into_owned());
        // Lines across the picture in all directions, until one can be read.
        let far = (m.w as f64).hypot(m.h as f64) / 2.0;
        for turn in 0..12 {
            let (s, c) = (turn as f64 * 15.0).to_radians().sin_cos();
            for k in 0..41 {
                let off = (k + 1) as f64 / 2.0 * if k % 2 == 0 { 1.0 } else { -1.0 } * far / 22.0;
                let (cx, cy) = (m.w as f64 / 2.0 + s * off, m.h as f64 / 2.0 + c * off);
                let p: Vec<f64> = (0..(4.0 * far) as usize).filter_map(|q| { let t = q as f64 / 2.0 - far; let (a, b) = (cx + c * t, cy - s * t); (a >= 0.0 && b >= 0.0 && a <= (m.w - 1) as f64 && b <= (m.h - 1) as f64).then(|| soft(&g, 0, a, b) as f64) }).collect();
                if p.len() < 60 { continue }
                let mut r = runs(&p);
                for _ in 0..2 {
                    if let Some(t) = code128(&r) { return Ok(vec![Value::Bool(true), Value::text(t), Value::text("Code 128")]) }
                    if let Some(t) = ean(&r) { return Ok(vec![Value::Bool(true), Value::text(t), Value::text("EAN-13")]) }
                    if r.len() % 2 == 0 { r.pop(); }
                    r.reverse();
                }
            }
        }
        Ok(vec![Value::Bool(false), Value::text(""), Value::text("")])
    })),
    // Finding
    ("img_find_colour", Do(|x| {
        let (m, c, by) = (pic(x[0])?, colour(x[1]), x[2].num());
        let b: Vec<bool> = m.px.chunks_exact(m.n).map(|p| { let d = |k: usize| (p[k % m.n] - c[k]) as f64; (0..3).map(|k| d(k) * d(k)).sum::<f64>().sqrt() <= by }).collect();
        let (mut s, mut a, mut q) = (0.0, 0.0, 0.0);
        for (k, _) in b.iter().enumerate().filter(|b| *b.1) { s += 1.0; a += (k % m.w) as f64; q += (k / m.w) as f64 }
        let mut o = black(m.w, &b)?;
        o.extend([n(a / s), n(q / s), n(100.0 * s / b.len() as f64)]);
        Ok(o)
    })),
    ("img_lines", Do(|x| {
        let m = pic(x[0])?;
        let s = slopes(&gauss(&m.grey(), m.w, 1.0), m.w);
        let steep = (s.iter().map(|(a, b)| a.hypot(*b)).fold(0f32, f32::max) * 0.25).max(1.0);
        let (cx, cy) = ((m.w - 1) as f64 / 2.0, (m.h - 1) as f64 / 2.0);
        let half = cx.hypot(cy).ceil() as usize + 2;
        let turns = 360usize;
        let wide = 2 * half + 1;
        let mut vote = vec![0f32; wide * turns];
        for (k, (a, b)) in s.iter().enumerate() {
            let g = a.hypot(*b);
            if g < steep { continue }
            let (px, py) = ((k % m.w) as f64 - cx, (k / m.w) as f64 - cy);
            // Only the directions near its own slope.
            let t = (*b as f64).atan2(*a as f64).to_degrees() * 2.0;
            for d in -6..=6 {
                let q = (t.round() as i64 + d).rem_euclid(2 * turns as i64);
                let q = q as usize % turns;
                let (sn, cs) = (q as f64 / 2.0).to_radians().sin_cos();
                vote[q * wide + (px * cs + py * sn + half as f64).round() as usize] += 1.0;
            }
        }
        let vote = gauss(&vote, wide, 0.8);
        let top = vote.iter().copied().fold(0f32, f32::max);
        let least = (x[2].num() as f32 * 0.35).max(top * 0.02);
        let mut f: Vec<(f64, f64)> = vec![];
        let (mut o, mut angles) = ([vec![], vec![], vec![], vec![]], vec![]);
        for (r, t, _) in peaks(&vote, wide, 6, least, 400) {
            if angles.len() >= x[1].int().clamp(1, 200) as usize { break }
            let (t, r) = (t / 2.0, r - half as f64);
            // The two sides of 0° are neighbours.
            if f.iter().any(|(a, b)| { let d = (a - t).abs(); d < 4.0 && (b - r).abs() < 7.0 || d > 176.0 && (b + r).abs() < 7.0 }) { continue }
            let (sn, cs) = t.to_radians().sin_cos();
            // The longest stretch along it that is really an edge.
            let on = |q: f64| [-1.0, 0.0, 1.0].iter().any(|e| { let (a, b) = ((cx + (r + e) * cs - q * sn).round(), (cy + (r + e) * sn + q * cs).round()); a >= 0.0 && b >= 0.0 && a < m.w as f64 && b < m.h as f64 && { let (u, v) = s[b as usize * m.w + a as usize]; u.hypot(v) >= steep && ((u as f64 * cs + v as f64 * sn).abs() > 0.9 * u.hypot(v) as f64) } });
            let (mut best, mut from, mut last) = ((0.0, 0.0), None, 0.0);
            for q in -(half as i64)..=half as i64 {
                let q = q as f64;
                if on(q) { if from.is_none() { from = Some(q) } last = q; let a = from.unwrap(); if q - a > best.1 - best.0 { best = (a, q) } } else if from.is_some() && q - last > 5.0 { from = None }
            }
            if best.1 - best.0 < x[2].num() { continue }
            f.push((t, r));
            // A straight line through its edge pixels, the steep ones more.
            let (mut q0, mut q1, mut q2, mut d0, mut d1) = (0f64, 0f64, 0f64, 0f64, 0f64);
            let mut q = best.0;
            while q <= best.1 {
                for e in -3..=3 {
                    let e = e as f64;
                    let (a, b) = (cx + (r + e) * cs - q * sn, cy + (r + e) * sn + q * cs);
                    if a < 0.0 || b < 0.0 || a > (m.w - 1) as f64 || b > (m.h - 1) as f64 { continue }
                    let (u, v) = s[b.round() as usize * m.w + a.round() as usize];
                    let g = (u as f64 * cs + v as f64 * sn).powi(2);
                    let (dx, dy) = (a.round() - cx, b.round() - cy);
                    let (along, off) = (dy * cs - dx * sn, dx * cs + dy * sn - r);
                    q0 += g; q1 += g * along; q2 += g * along * along; d0 += g * off; d1 += g * off * along;
                }
                q += 1.0;
            }
            let det = q0 * q2 - q1 * q1;
            let (r, t) = if det > 1e-6 { let k = (q0 * d1 - q1 * d0) / det; (r + (d0 - k * q1) / q0, t - k.atan().to_degrees()) } else { (r, t) };
            let (sn, cs) = t.to_radians().sin_cos();
            for (k, v) in [cx + r * cs - best.0 * sn, cy + r * sn + best.0 * cs, cx + r * cs - best.1 * sn, cy + r * sn + best.1 * cs].into_iter().enumerate() { o[k].push(v) }
            let a = (90.0 - t).rem_euclid(180.0);
            angles.push(if a > 90.0 { a - 180.0 } else { a });
        }
        let [a, b, c, d] = o;
        Ok(vec![i(angles.len()), arr(a), arr(b), arr(c), arr(d), arr(angles)])
    })),
    ("img_corners", Do(|x| {
        let m = pic(x[0])?;
        let s = slopes(&gauss(&m.grey(), m.w, 1.0), m.w);
        let g = |f: &dyn Fn(&(f32, f32)) -> f32| gauss(&s.iter().map(f).collect::<Vec<_>>(), m.w, 1.5);
        let (a, b, c) = (g(&|s| s.0 * s.0), g(&|s| s.1 * s.1), g(&|s| s.0 * s.1));
        // The weaker of the two directions: a corner is steep both ways.
        let q: Vec<f32> = (0..a.len()).map(|k| ((a[k] + b[k]) / 2.0 - ((a[k] - b[k]) / 2.0).hypot(c[k])).max(0.0).sqrt()).collect();
        let top = q.iter().copied().fold(0f32, f32::max);
        Ok(three(&peaks(&q, m.w, x[2].num().clamp(1.0, 500.0) as usize, (x[3].num() / 100.0) as f32 * top + 1e-3, x[1].int().clamp(1, 5000) as usize)).to_vec())
    })),
    ("img_spots", Do(|x| {
        let (m, d, dark) = (pic(x[0])?, x[1].num().clamp(1.0, 500.0), x[4].flag());
        let g = m.grey();
        // As large as the spot, less what is around it.
        let s = d / 2.0 / 2f64.sqrt();
        let (a, b) = (gauss(&g, m.w, s), gauss(&g, m.w, s * 1.6));
        let q: Vec<f32> = a.iter().zip(&b).map(|(a, b)| if dark { b - a } else { a - b }).collect();
        Ok(three(&peaks(&q, m.w, (d * 0.6).round().max(1.0) as usize, x[2].num() as f32, x[3].int().clamp(1, 20000) as usize)).to_vec())
    })),
    ("img_faults", Do(|x| {
        let (a, b, by, least) = (pic(x[0])?, pic(x[1])?, x[2].num() as f32, x[3].num());
        same(a, b)?;
        let (p, q) = (a.grey(), b.grey());
        // Edges a pixel off are no faults: the darkest and brightest beside count too.
        let (lo, hi) = (extreme(&q, a.w, 1, false), extreme(&q, a.w, 1, true));
        let bad: Vec<bool> = (0..p.len()).map(|k| p[k] < lo[k] - by || p[k] > hi[k] + by).collect();
        let (mark, count) = pieces(&bad, a.w, true);
        let mut s = vec![[0f64; 3]; count + 1];
        for (k, m) in mark.iter().enumerate().filter(|m| *m.1 > 0) { let s = &mut s[*m as usize]; s[0] += 1.0; s[1] += (k % a.w) as f64; s[2] += (k / a.w) as f64 }
        let good: Vec<usize> = (1..=count).filter(|k| s[*k][0] >= least).collect();
        let mut o = vec![Value::Bool(good.is_empty()), i(good.len()), arr(good.iter().map(|k| s[*k][1] / s[*k][0]).collect()), arr(good.iter().map(|k| s[*k][2] / s[*k][0]).collect())];
        o.extend(black(a.w, &mark.iter().map(|m| *m > 0 && s[*m as usize][0] >= least).collect::<Vec<_>>())?);
        Ok(o)
    })),
    ("img_flow", Do(|x| {
        let (a, b) = (pic(x[0])?, pic(x[1])?);
        same(a, b)?;
        let (step, reach) = (x[2].int().clamp(8, 512) as usize, x[3].num().clamp(1.0, 200.0) as usize);
        let (p, q) = (shades(a), shades(b));
        let (nx, ny) = (a.w / step, a.h / step);
        let mut o = [vec![], vec![], vec![], vec![], vec![]];
        for k in 0..nx * ny {
            let (l, t) = (k % nx * step, k / nx * step);
            let part = |s: &Shades, x: usize, y: usize, w: usize, h: usize| Shades { w, h, px: (y..y + h).flat_map(|r| s.px[r * s.w + x..r * s.w + x + w].iter().copied()).collect() };
            let (fx, fy) = (l.saturating_sub(reach), t.saturating_sub(reach));
            let (tx, ty) = ((l + step + reach).min(a.w), (t + step + reach).min(a.h));
            // A piece with nothing in it cannot be found again.
            let f = seek::find(&part(&q, fx, fy, tx - fx, ty - fy), &part(&p, l, t, step, step), &seek::Ask { least: 0.4, most: 1, turn: 0.0 }).unwrap_or_default();
            let mid = (step - 1) as f64 / 2.0;
            o[0].push(l as f64 + mid);
            o[1].push(t as f64 + mid);
            let (dx, dy) = f.first().map_or((f64::NAN, f64::NAN), |f| (f.x + fx as f64 - l as f64 - mid, f.y + fy as f64 - t as f64 - mid));
            o[2].push(dx);
            o[3].push(dy);
            o[4].push(dx.hypot(dy));
        }
        let some: Vec<f64> = o[4].iter().copied().filter(|v| v.is_finite()).collect();
        let mean = some.iter().sum::<f64>() / some.len() as f64;
        Ok(o.into_iter().map(arr).chain([n(mean)]).collect())
    })),
    ("img_arrows", Do(|x| {
        let c = colour(x[6]);
        let mut m = paper(pic(x[0])?, c);
        let (a, b, u, v, k) = (x[1].floats(), x[2].floats(), x[3].floats(), x[4].floats(), x[5].num());
        for q in 0..a.len().min(b.len()).min(u.len()).min(v.len()).min(20000) {
            let (x, y, dx, dy) = (a[q], b[q], u[q] * k, v[q] * k);
            if ![x, y, dx, dy].iter().all(|v| v.is_finite()) { continue }
            line(&mut m, (x, y, x + dx, y + dy), 1.2, c);
            let l = dx.hypot(dy);
            if l > 1.5 { let h = (l * 0.35).clamp(2.0, 7.0); let t = dy.atan2(dx); for s in [2.6, -2.6] { line(&mut m, (x + dx, y + dy, x + dx + h * (t + s).cos(), y + dy + h * (t + s).sin()), 1.2, c) } }
        }
        Ok(vec![Value::Img(Arc::new(m))])
    })),
    // Filters
    ("img_bilateral", Do(|x| {
        let (m, s, by) = (pic(x[0])?, x[1].num().clamp(0.3, 12.0), x[2].num().max(0.1));
        let r = (s * 2.0).ceil() as isize;
        let near: Vec<(isize, isize, f32)> = (-r..=r).flat_map(|b| (-r..=r).map(move |a| (a, b))).map(|(a, b)| (a, b, (-((a * a + b * b) as f64) / (2.0 * s * s)).exp() as f32)).collect();
        // How much a shade that is so far off still counts.
        let like_: Vec<f32> = (0..1024).map(|k| (-(k as f64 / 1024.0 * 16.0) / 2.0).exp() as f32).collect();
        let k = (1024.0 / 16.0 / (by * by)) as f32;
        let (w, h) = (m.w as isize, m.h as isize);
        like(m, planes(m, |p| shared(p.len(), near.len(), |q| {
            let (x, y, v) = (q as isize % w, q as isize / w, p[q]);
            let (mut a, mut b) = (0f32, 0f32);
            for (dx, dy, g) in &near { let (x, y) = (x + dx, y + dy); if x < 0 || y < 0 || x >= w || y >= h { continue } let u = p[(y * w + x) as usize]; let d = (u - v) * (u - v) * k; if d < 1023.0 { let g = g * like_[d as usize]; a += g * u; b += g } }
            if b > 0.0 { a / b } else { v }
        })))
    })),
    ("img_band", Do(|x| {
        let (m, small, large) = (pic(x[0])?, x[1].num().max(0.0), x[2].num().max(0.0));
        let top = m.range().1;
        like(m, planes(m, |p| {
            let a = gauss(p, m.w, small / 2.355);
            if large <= 0.0 { return a }
            let b = gauss(p, m.w, large / 2.355);
            let mean = p.iter().map(|v| *v as f64).sum::<f64>() as f32 / p.len() as f32;
            a.iter().zip(&b).map(|(a, b)| (a - b + mean).clamp(0.0, top)).collect()
        }))
    })),
    ("img_grey_morph", Do(|x| {
        let (m, r) = (pic(x[0])?, x[2].num().clamp(1.0, 300.0) as usize);
        let k = x[1].int();
        let top = m.range().1;
        like(m, planes(m, |p| {
            let (lo, hi) = (|p: &[f32]| extreme(p, m.w, r, false), |p: &[f32]| extreme(p, m.w, r, true));
            let less = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| (a - b).clamp(0.0, top)).collect::<Vec<_>>();
            match k { 0 => lo(p), 1 => hi(p), 2 => hi(&lo(p)), 3 => lo(&hi(p)), 4 => less(p, &hi(&lo(p))), 5 => less(&lo(&hi(p)), p), _ => less(&hi(p), &lo(p)) }
        }))
    })),
    ("img_deblur", Do(|x| {
        let (m, s, k) = (pic(x[0])?, x[1].num().clamp(0.2, 30.0), x[2].int().clamp(1, 200));
        let top = m.range().1;
        // Richardson and Lucy.
        like(m, planes(m, |p| {
            let p: Vec<f32> = p.iter().map(|v| v.max(0.0) + 1e-2).collect();
            let mut u = p.clone();
            for _ in 0..k { let b = gauss(&u, m.w, s); let r = gauss(&p.iter().zip(&b).map(|(p, b)| p / b.max(1e-4)).collect::<Vec<_>>(), m.w, s); u.iter_mut().zip(&r).for_each(|(u, r)| *u = (*u * r).clamp(1e-6, 1e9)) }
            u.iter().map(|v| v.clamp(0.0, top)).collect()
        }))
    })),
    ("img_local_contrast", Do(|x| {
        let (m, r, most) = (pic(x[0])?, (x[1].int().clamp(8, 2000) / 2) as usize, x[2].num().clamp(1.0, 50.0) as f32);
        let g = m.grey();
        let mean = boxes(&g, m.w, r);
        let dev = boxes(&g.iter().zip(&mean).map(|(v, m)| (v - m) * (v - m)).collect::<Vec<_>>(), m.w, r);
        let new: Vec<f32> = (0..g.len()).map(|k| (127.5 + (g[k] - mean[k]) * (50.0 / dev[k].sqrt().max(1e-3)).min(most)).clamp(0.0, 255.0)).collect();
        if m.n == 1 { return like(m, new) }
        like(m, (0..m.px.len()).map(|k| (m.px[k] * new[k / 3] / g[k / 3].max(1.0)).clamp(0.0, 255.0)).collect())
    })),
    ("img_variation", Do(|x| { let (m, r) = (pic(x[0])?, (x[1].int().clamp(3, 2001) / 2) as usize); let g = m.grey(); let a = boxes(&g, m.w, r); let b = boxes(&g.iter().map(|v| v * v).collect::<Vec<_>>(), m.w, r); out(m.w, m.h, 1, a.iter().zip(&b).map(|(a, b)| (b - a * a).max(0.0).sqrt()).collect()) })),
    // Scans
    ("img_level", Do(|x| {
        let (m, how) = (pic(x[0])?, x[1].int());
        let g = m.grey();
        let f = match how {
            0 | 1 => sheet(&g, m.w, how == 1),
            // Each line of a scan has its own offset, and slope.
            2 => g.chunks_exact(m.w).flat_map(|r| { let mut s = r.to_vec(); let k = s.len() / 2; let v = *s.select_nth_unstable_by(k, f32::total_cmp).1; vec![v; m.w] }).collect(),
            _ => g.chunks_exact(m.w).flat_map(|r| {
                let k = r.len() as f64;
                let (mx, my) = ((k - 1.0) / 2.0, r.iter().map(|v| *v as f64).sum::<f64>() / k);
                let (a, b) = r.iter().enumerate().fold((0.0, 0.0), |s, (q, v)| (s.0 + (q as f64 - mx) * (*v as f64 - my), s.1 + (q as f64 - mx).powi(2)));
                let slope = if b > 0.0 { a / b } else { 0.0 };
                (0..r.len()).map(move |q| (my + slope * (q as f64 - mx)) as f32).collect::<Vec<_>>()
            }).collect(),
        };
        let mean = g.iter().map(|v| *v as f64).sum::<f64>() as f32 / g.len() as f32;
        out(m.w, m.h, 1, g.iter().zip(&f).map(|(v, f)| (v - f + mean).max(0.0)).collect())
    })),
    // Shape and place
    ("img_straighten", Do(|x| {
        let m = pic(x[0])?;
        let (a, b, (w, h)) = (x[1].floats(), x[2].floats(), sized(x[3], x[4])?);
        if a.len() != 4 || b.len() != 4 || a.iter().chain(b.iter()).any(|v| !v.is_finite()) { return Err("Give four corners: upper left, upper right, lower right, lower left.".into()) }
        let (r, d) = ((w - 1).max(1) as f64, (h - 1).max(1) as f64);
        let v = view([(0.0, 0.0), (r, 0.0), (r, d), (0.0, d)], std::array::from_fn(|k| (a[k], b[k]))).ok_or("The four corners lie on a line.")?;
        out(w, h, m.n, (0..w * h * m.n).map(|k| { let (x, y) = ((k / m.n % w) as f64, (k / m.n / w) as f64); let q = v[6] * x + v[7] * y + 1.0; let q = if q.abs() < 1e-9 { 1e-9 } else { q }; soft(m, k % m.n, (v[0] * x + v[1] * y + v[2]) / q, (v[3] * x + v[4] * y + v[5]) / q) }).collect())
    })),
    ("img_unwrap", Do(|x| {
        let m = pic(x[0])?;
        let (cx, cy, a, b) = (x[1].num(), x[2].num(), x[3].num().max(0.0), x[4].num().min(1e4));
        if !(b > a && cx.is_finite() && cy.is_finite()) { return Err("The outer radius must be larger than the inner one.".into()) }
        let (w, h) = (((2.0 * PI * b).ceil() as usize).clamp(4, 8192), (b - a).ceil().max(1.0) as usize);
        out(w, h, m.n, (0..w * h * m.n).map(|k| { let (t, r) = ((k / m.n % w) as f64 / w as f64 * 2.0 * PI, b - (k / m.n / w) as f64); soft(m, k % m.n, cx + r * t.cos(), cy - r * t.sin()) }).collect())
    })),
    ("img_beside", Do(|x| {
        let (a, b, below, gap) = (pic(x[0])?, pic(x[1])?, x[2].flag(), x[3].int().clamp(0, 500) as usize);
        let nn = a.n.max(b.n);
        let (w, h) = if below { (a.w.max(b.w), a.h + gap + b.h) } else { (a.w + gap + b.w, a.h.max(b.h)) };
        let mut px = vec![255f32; w * h * nn];
        for (m, ox, oy) in [(a, 0, 0), (b, if below { 0 } else { a.w + gap }, if below { a.h + gap } else { 0 })] { for k in 0..m.w * m.h * nn { let (x, y) = (k / nn % m.w + ox, k / nn / m.w + oy); px[(y * w + x) * nn + k % nn] = m.px[k / nn * m.n + (k % nn) % m.n] } }
        out(w, h, nn, px)
    })),
    ("img_stitch", Do(|x| {
        let (a, b) = (pic(x[0])?, pic(x[1])?);
        let (dx, dy) = (x[2].num(), x[3].num());
        if !(dx.abs() < 2e4 && dy.abs() < 2e4) { return Err("The place of the other picture is not a number of pixels.".into()) }
        let (l, t) = (dx.min(0.0).floor(), dy.min(0.0).floor());
        let (w, h) = (((a.w as f64).max(dx + b.w as f64) - l).ceil() as usize, ((a.h as f64).max(dy + b.h as f64) - t).ceil() as usize);
        if w * h > crate::image::MOST { return Err("The joined picture would be too large.".into()) }
        let nn = a.n.max(b.n);
        // Where both are, the one further from its own edge counts more.
        let part = |m: &Image, x: f64, y: f64| if x < 0.0 || y < 0.0 || x > (m.w - 1) as f64 || y > (m.h - 1) as f64 { 0.0 } else { (x + 1.0).min(y + 1.0).min(m.w as f64 - x).min(m.h as f64 - y) as f32 };
        out(w, h, nn, (0..w * h * nn).map(|k| {
            let (x, y) = ((k / nn % w) as f64 + l, (k / nn / w) as f64 + t);
            let (p, q) = (part(a, x, y), part(b, x - dx, y - dy));
            if p + q == 0.0 { 0.0 } else { (if p > 0.0 { p * soft(a, k % nn % a.n, x, y) } else { 0.0 } + if q > 0.0 { q * soft(b, k % nn % b.n, x - dx, y - dy) } else { 0.0 }) / (p + q) }
        }).collect())
    })),
    ("img_blend", Do(|x| {
        let (a, b, k) = (pic(x[0])?, pic(x[1])?, x[2].num().clamp(0.0, 1.0) as f32);
        same(a, b)?;
        let nn = a.n.max(b.n);
        out(a.w, a.h, nn, (0..a.w * a.h * nn).map(|q| a.px[if a.n == nn { q } else { q / nn }] * (1.0 - k) + b.px[if b.n == nn { q } else { q / nn }] * k).collect())
    })),
    ("img_overlay", Do(|x| {
        let (m, b, c, k) = (pic(x[0])?, pic(x[1])?, colour(x[2]), x[3].num().clamp(0.0, 1.0) as f32);
        same(m, b)?;
        let mut m = paper(m, c);
        for (q, _) in lit(b).iter().enumerate().filter(|b| *b.1) { let (x, y) = ((q % m.w) as i64, (q / m.w) as i64); dot(&mut m, x, y, c, k) }
        Ok(vec![Value::Img(Arc::new(m))])
    })),
    ("img_scale_bar", Do(|x| {
        let c = colour(x[4]);
        let mut m = paper(pic(x[0])?, c);
        let (one, long) = (x[1].num(), x[2].num());
        if !(one > 0.0 && long > 0.0 && (long / one).is_finite()) { return Err("The size of a pixel and the length of the bar must be above zero.".into()) }
        let (w, h) = (m.w as f64, m.h as f64);
        let t = (h / 60.0).max(3.0);
        let size = (h / 18.0).max(9.0);
        let (r, y) = (w - w / 25.0, h - h / 20.0);
        for q in 0..t as i64 { for p in (r - long / one).max(0.0) as i64..r as i64 { dot(&mut m, p, y as i64 - q, c, 1.0) } }
        text(&mut m, &format!("{long} {}", x[3].str()), r - long / one / 2.0, y - t - size * 0.75, size, 0.0, true, c);
        Ok(vec![Value::Img(Arc::new(m))])
    })),
    // Black and white
    ("img_skeleton", Do(|x| { let m = pic(x[0])?; let b = thin(&lit(m), m.w); let k = b.iter().filter(|b| **b).count(); let mut o = black(m.w, &b)?; o.push(i(k)); Ok(o) })),
    ("img_largest", Do(|x| {
        let m = pic(x[0])?;
        let (mark, count) = pieces(&lit(m), m.w, true);
        let mut c = vec![0usize; count + 1];
        mark.iter().for_each(|k| c[*k as usize] += 1);
        c[0] = 0;
        let mut o: Vec<usize> = (1..=count).collect();
        o.sort_by(|a, b| c[*b].cmp(&c[*a]));
        o.truncate(x[1].int().max(0) as usize);
        black(m.w, &mark.iter().map(|k| *k > 0 && o.contains(&(*k as usize))).collect::<Vec<_>>())
    })),
    ("img_outline", Do(|x| {
        let m = pic(x[0])?;
        let b = lit(m);
        let (mark, count) = pieces(&b, m.w, true);
        let mut c = vec![0usize; count + 1];
        mark.iter().for_each(|k| c[*k as usize] += 1);
        let Some(best) = (1..=count).max_by_key(|k| c[*k]) else { return Ok(vec![arr(vec![]), arr(vec![]), n(0.0)]) };
        // Round its rim, always with the ground on the left.
        let on = |x: i64, y: i64| x >= 0 && y >= 0 && x < m.w as i64 && y < m.h as i64 && mark[(y * m.w as i64 + x) as usize] as usize == best;
        let k = mark.iter().position(|k| *k as usize == best).unwrap();
        let from = ((k % m.w) as i64, (k / m.w) as i64);
        const WAY: [(i64, i64); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
        let (mut at, mut d, mut o, mut long) = (from, 7usize, vec![from], 0.0);
        for _ in 0..4 * c[best] + 8 {
            let Some(q) = (0..8).map(|q| (d + 6 + q) % 8).find(|q| on(at.0 + WAY[*q].0, at.1 + WAY[*q].1)) else { break };
            at = (at.0 + WAY[q].0, at.1 + WAY[q].1);
            d = q;
            long += if q % 2 == 0 { 1.0 } else { 2f64.sqrt() };
            if at == from && o.len() > 1 && !(0..8).map(|q| (d + 6 + q) % 8).find(|q| on(at.0 + WAY[*q].0, at.1 + WAY[*q].1)).is_some_and(|q| { let p = (at.0 + WAY[q].0, at.1 + WAY[q].1); !o[1..].contains(&p) }) { break }
            o.push(at);
        }
        Ok(vec![arr(o.iter().map(|p| p.0 as f64).collect()), arr(o.iter().map(|p| p.1 as f64).collect()), n(long)])
    })),
    // Measuring
    ("img_pixel", Do(|x| {
        let m = pic(x[0])?;
        let (a, b) = (x[1].num(), x[2].num());
        if !(a >= -0.5 && b >= -0.5 && a < m.w as f64 - 0.5 && b < m.h as f64 - 0.5) { return Err("That place lies outside the picture.".into()) }
        let v = [0, 1, 2].map(|k| soft(m, k % m.n, a, b));
        let q = v.map(|v| v.clamp(0.0, 255.0).round() as i32);
        let g = if m.n == 1 { v[0] } else { 0.299 * v[0] + 0.587 * v[1] + 0.114 * v[2] };
        Ok(vec![n(g as f64), n(v[0] as f64), n(v[1] as f64), n(v[2] as f64), Value::Int(q[0] << 16 | q[1] << 8 | q[2])])
    })),
    ("img_colour_stats", Do(|x| {
        let m = pic(x[0])?;
        let c = cut(m, region(x[1], m)?);
        let k = (c.w * c.h) as f64;
        let v = [0, 1, 2].map(|q| c.px.iter().skip(q % c.n).step_by(c.n).map(|v| *v as f64).sum::<f64>() / k);
        let h = hsv(&v.map(|v| v as f32));
        let q = v.map(|v| v.clamp(0.0, 255.0).round() as i32);
        Ok(vec![n(v[0]), n(v[1]), n(v[2]), n(h[0] as f64 * 360.0 / 255.0), n(h[1] as f64 / 2.55), Value::Int(q[0] << 16 | q[1] << 8 | q[2])])
    })),
    ("img_direction", Do(|x| {
        let m = pic(x[0])?;
        let c = cut(m, region(x[1], m)?);
        let s = slopes(&gauss(&c.grey(), c.w, 1.0), c.w);
        let (a, b, d) = s.iter().fold((0f64, 0f64, 0f64), |t, s| (t.0 + (s.0 * s.0) as f64, t.1 + (s.1 * s.1) as f64, t.2 + (s.0 * s.1) as f64));
        // Lines run across the way in which the shades change.
        let t = (90.0 - 0.5 * (2.0 * d).atan2(a - b).to_degrees()).rem_euclid(180.0);
        Ok(vec![n(if t > 90.0 { t - 180.0 } else { t }), n(if a + b > 0.0 { ((a - b).hypot(2.0 * d)) / (a + b) } else { 0.0 })])
    })),
    ("img_texture", Do(|x| {
        let m = pic(x[0])?;
        let d = x[1].int().clamp(1, 500) as usize;
        let (a, b) = m.range();
        let q: Vec<usize> = m.grey().iter().map(|v| ((v - a) / (b - a) * 31.99).clamp(0.0, 31.0) as usize).collect();
        // How often two shades are side by side (Haralick).
        let mut c = vec![0f64; 1024];
        for y in 0..m.h { for x in 0..m.w { let k = y * m.w + x; if x + d < m.w { c[q[k] * 32 + q[k + d]] += 1.0; c[q[k + d] * 32 + q[k]] += 1.0 } if y + d < m.h { let j = k + d * m.w; c[q[k] * 32 + q[j]] += 1.0; c[q[j] * 32 + q[k]] += 1.0 } } }
        let s = c.iter().sum::<f64>().max(1.0);
        c.iter_mut().for_each(|v| *v /= s);
        let mean: f64 = c.iter().enumerate().map(|(k, p)| (k / 32) as f64 * p).sum();
        let var: f64 = c.iter().enumerate().map(|(k, p)| ((k / 32) as f64 - mean).powi(2) * p).sum();
        let of = |f: &dyn Fn(f64, f64, f64) -> f64| n(c.iter().enumerate().map(|(k, p)| f((k / 32) as f64, (k % 32) as f64, *p)).sum());
        Ok(vec![of(&|i, j, p| (i - j).powi(2) * p), of(&|i, j, p| p / (1.0 + (i - j).powi(2))), of(&|_, _, p| p * p), of(&|_, _, p| if p > 0.0 { -p * p.log2() } else { 0.0 }), of(&|i, j, p| if var > 1e-12 { (i - mean) * (j - mean) * p / var } else { 0.0 })])
    })),
    ("img_autocorrelation", Do(|x| {
        let m = pic(x[0])?;
        let mut v = faded(m);
        fft2(&mut v, m.w, false);
        v.iter_mut().for_each(|v| *v = Complex::new(v.norm_sqr(), 0.0));
        fft2(&mut v, m.w, true);
        let top = v[0].re.max(1e-12);
        out(m.w, m.h, 1, (0..v.len()).map(|k| { let (a, b) = ((k % m.w + m.w.div_ceil(2)) % m.w, (k / m.w + m.h.div_ceil(2)) % m.h); (127.5 + 127.5 * v[b * m.w + a].re / top).clamp(0.0, 255.0) as f32 }).collect())
    })),
    ("img_colocalize", Do(|x| {
        let (a, b, la, lb) = (pic(x[0])?, pic(x[1])?, x[2].num(), x[3].num());
        same(a, b)?;
        let (p, q) = (a.grey(), b.grey());
        let (mut sa, mut sb, mut ia, mut ib, mut both, mut any) = (0f64, 0f64, 0f64, 0f64, 0f64, 0f64);
        for (u, v) in p.iter().zip(q.iter()) { let (u, v) = (*u as f64, *v as f64); let (s, t) = (u > la, v > lb); if s { sa += u; if t { ia += u } } if t { sb += v; if s { ib += v } } both += (s && t) as u8 as f64; any += (s || t) as u8 as f64 }
        let (pa, pb) = (p.iter().map(|v| *v as f64).collect::<Vec<_>>(), q.iter().map(|v| *v as f64).collect::<Vec<_>>());
        let (ma, mb) = (crate::maths::mean(&pa), crate::maths::mean(&pb));
        let (u, v, w) = pa.iter().zip(&pb).fold((0.0, 0.0, 0.0), |s, (a, b)| (s.0 + (a - ma) * (b - mb), s.1 + (a - ma).powi(2), s.2 + (b - mb).powi(2)));
        let share = |a: f64, b: f64| n(if b > 0.0 { a / b } else { 0.0 });
        Ok(vec![n(u / (v * w).sqrt().max(1e-12)), share(ia, sa), share(ib, sb), share(both, any)])
    })),
];
