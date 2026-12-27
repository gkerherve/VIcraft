//! Pictures: what an image wire carries, and the files they come from.
//! PNG, JPEG, BMP, TIFF and PGM/PPM are read; PNG, BMP and PGM/PPM written.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Rows from the top down. Shades go from 0 to 255; pictures of 16 bits
/// keep their own numbers.
#[derive(Debug)]
pub struct Image {
    pub w: usize,
    pub h: usize,
    /// Numbers for each pixel: 1, or 3 for red, green and blue.
    pub n: usize,
    pub px: Vec<f32>,
    /// Another one for each picture made, so that nobody is sent the same twice.
    pub id: u64,
}
impl PartialEq for Image {
    fn eq(&self, o: &Image) -> bool {
        self.w == o.w && self.h == o.h && self.n == o.n && self.px == o.px
    }
}
/// As many pixels as a picture may have.
pub const MOST: usize = 100_000_000;

impl Image {
    pub fn new(w: usize, h: usize, n: usize, px: Vec<f32>) -> Image {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        debug_assert_eq!(px.len(), w * h * n);
        Image { w, h, n, px, id: NEXT.fetch_add(1, Relaxed) }
    }
    pub fn grey(&self) -> std::borrow::Cow<'_, [f32]> {
        if self.n == 1 { return self.px.as_slice().into() }
        self.px.chunks_exact(3).map(|c| 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]).collect::<Vec<_>>().into()
    }
    /// How bright the brightest can be: more than 255 only in deeper pictures.
    pub fn range(&self) -> (f32, f32) {
        let (a, b) = self.px.iter().filter(|v| v.is_finite()).fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), &v| (a.min(v), b.max(v)));
        if a >= -0.5 && b <= 255.5 || a > b { (0.0, 255.0) } else { (a, b.max(a + 1e-6)) }
    }
    /// For the screen: at most `most` pixels wide, a byte for each number.
    pub fn small(&self, most: usize) -> (usize, usize, Vec<u8>) {
        let step = self.w.max(self.h).div_ceil(most.max(16)).max(1);
        let (w, h) = (self.w.div_ceil(step), self.h.div_ceil(step));
        let (a, b) = self.range();
        let byte = |v: f32| ((v - a) * 255.0 / (b - a) + 0.5) as u8;
        if step == 1 { return (w, h, self.px.iter().map(|&v| byte(v)).collect()) }
        let mut out = Vec::with_capacity(w * h * self.n);
        for y in 0..h {
            for x in 0..w {
                for c in 0..self.n {
                    let (mut sum, mut k) = (0.0, 0.0);
                    for q in (y * step..((y + 1) * step).min(self.h)).step_by(step.div_ceil(4)) {
                        for p in (x * step..((x + 1) * step).min(self.w)).step_by(step.div_ceil(4)) {
                            sum += self.px[(q * self.w + p) * self.n + c];
                            k += 1.0;
                        }
                    }
                    out.push(byte(sum / k));
                }
            }
        }
        (w, h, out)
    }
}

type Made = Result<Image, String>;
fn sized(w: usize, h: usize) -> Result<(), String> {
    if w == 0 || h == 0 { return Err("The picture is empty.".into()) }
    if w.checked_mul(h).is_none_or(|n| n > MOST) { return Err(format!("The picture is too large: {w} × {h} pixels.")) }
    Ok(())
}

pub fn read(b: &[u8]) -> Made {
    match b {
        [0x89, b'P', b'N', b'G', ..] => png_in(b),
        [0xff, 0xd8, ..] => crate::jpeg::read(b),
        [b'B', b'M', ..] => bmp_in(b),
        [b'I', b'I', 42, 0, ..] | [b'M', b'M', 0, 42, ..] => tiff_in(b),
        [b'P', b'1'..=b'6', ..] => pnm_in(b),
        _ => Err("This is not a picture VIcraft can read. It reads PNG, JPEG, BMP, TIFF, PGM and PPM.".into()),
    }
}
/// By the end of its name.
pub fn write(m: &Image, name: &str) -> Result<Vec<u8>, String> {
    let deep = m.range().1 > 255.0;
    let end = name.rsplit('.').next().unwrap_or("").to_lowercase();
    match end.as_str() {
        "png" => {
            let mut out = vec![];
            let mut e = png::Encoder::new(&mut out, m.w as u32, m.h as u32);
            e.set_color(if m.n == 1 { png::ColorType::Grayscale } else { png::ColorType::Rgb });
            e.set_depth(if deep { png::BitDepth::Sixteen } else { png::BitDepth::Eight });
            let data: Vec<u8> = if deep { m.px.iter().flat_map(|v| ((v + 0.5) as u16).to_be_bytes()).collect() } else { m.px.iter().map(|v| (v + 0.5) as u8).collect() };
            e.write_header().and_then(|mut w| w.write_image_data(&data)).map_err(|e| e.to_string())?;
            Ok(out)
        }
        "pgm" | "ppm" => {
            let mut out = format!("P{}\n{} {}\n{}\n", if m.n == 1 { 5 } else { 6 }, m.w, m.h, if deep { 65535 } else { 255 }).into_bytes();
            if deep { out.extend(m.px.iter().flat_map(|v| ((v + 0.5) as u16).to_be_bytes())) } else { out.extend(m.px.iter().map(|v| (v + 0.5) as u8)) }
            Ok(out)
        }
        "bmp" => {
            let line = (m.w * 3).next_multiple_of(4);
            let (_, _, px) = m.small(usize::MAX);
            let mut out = b"BM".to_vec();
            for v in [54 + line * m.h, 0, 54, 40, m.w, m.h] { out.extend((v as u32).to_le_bytes()) }
            out.extend([1, 0, 24, 0]);
            for v in [0, line * m.h, 2835, 2835, 0, 0] { out.extend((v as u32).to_le_bytes()) }
            for y in (0..m.h).rev() {
                for x in 0..m.w {
                    let at = (y * m.w + x) * m.n;
                    out.extend(if m.n == 1 { [px[at]; 3] } else { [px[at + 2], px[at + 1], px[at]] });
                }
                while (out.len() - 54) % line != 0 { out.push(0) }
            }
            Ok(out)
        }
        _ => Err("Give the picture a name that ends in .png, .bmp, .pgm or .ppm.".into()),
    }
}

/// Grey if its three colours are all the same.
fn plain(w: usize, h: usize, px: Vec<f32>) -> Image {
    if px.chunks_exact(3).all(|c| c[0] == c[1] && c[1] == c[2]) { Image::new(w, h, 1, px.into_iter().step_by(3).collect()) } else { Image::new(w, h, 3, px) }
}

fn png_in(b: &[u8]) -> Made {
    let bad = |e: png::DecodingError| format!("The PNG picture is damaged: {e}");
    let mut d = png::Decoder::new(std::io::Cursor::new(b));
    d.set_transformations(png::Transformations::EXPAND);
    let mut r = d.read_info().map_err(bad)?;
    sized(r.info().width as usize, r.info().height as usize)?;
    let mut buf = vec![0; r.output_buffer_size().ok_or("The PNG picture is too large.")?];
    let i = r.next_frame(&mut buf).map_err(bad)?;
    let (w, h, n) = (i.width as usize, i.height as usize, i.color_type.samples());
    let all: Vec<f32> = if i.bit_depth == png::BitDepth::Sixteen { buf[..w * h * n * 2].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]]) as f32).collect() } else { buf[..w * h * n].iter().map(|&v| v as f32).collect() };
    let full = if i.bit_depth == png::BitDepth::Sixteen { 65535.0 } else { 255.0 };
    // What can be seen through lies on white.
    let on = |v: f32, a: f32| v * a / full + full - a;
    Ok(match n {
        1 => Image::new(w, h, 1, all),
        2 => Image::new(w, h, 1, all.chunks_exact(2).map(|c| on(c[0], c[1])).collect()),
        4 => plain(w, h, all.chunks_exact(4).flat_map(|c| [on(c[0], c[3]), on(c[1], c[3]), on(c[2], c[3])]).collect()),
        _ => plain(w, h, all),
    })
}

const CUT: &str = "The picture ends too early: the file is damaged.";
fn le(b: &[u8], at: usize, n: usize) -> Result<usize, String> {
    Ok(b.get(at..at + n).ok_or(CUT)?.iter().rev().fold(0, |v, &c| v << 8 | c as usize))
}

fn bmp_in(b: &[u8]) -> Made {
    let (from, head, w, high, bits, how) = (le(b, 10, 4)?, le(b, 14, 4)?, le(b, 18, 4)?, le(b, 22, 4)? as u32 as i32, le(b, 28, 2)?, le(b, 30, 4)?);
    let h = high.unsigned_abs() as usize;
    sized(w, h)?;
    if head < 40 || !matches!(how, 0 | 3) || !matches!(bits, 1 | 4 | 8 | 24 | 32) { return Err("This kind of BMP picture cannot be read. Save it as PNG.".into()) }
    let line = (w * bits).div_ceil(32) * 4;
    let mut px = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        let row = b.get(from + line * if high > 0 { h - 1 - y } else { y }..).and_then(|r| r.get(..line)).ok_or(CUT)?;
        for x in 0..w {
            let c = if bits > 8 { &row[x * bits / 8..][..3] } else {
                let k = row[x * bits / 8] as usize >> (8 - bits - x * bits % 8) & ((1 << bits) - 1);
                b.get(14 + head + k * 4..14 + head + k * 4 + 3).ok_or(CUT)?
            };
            px.extend([c[2] as f32, c[1] as f32, c[0] as f32]);
        }
    }
    Ok(plain(w, h, px))
}

fn pnm_in(b: &[u8]) -> Made {
    let (kind, mut at) = (b[1] - b'0', 2);
    let number = |at: &mut usize| -> Result<usize, String> {
        while let Some(&c) = b.get(*at) {
            if c == b'#' { while b.get(*at).is_some_and(|&c| c != b'\n') { *at += 1 } } else if c.is_ascii_whitespace() { *at += 1 } else { break }
        }
        let start = *at;
        // In a P1 the figures may stand without a space between.
        while b.get(*at).is_some_and(|c| c.is_ascii_digit()) && *at - start < 9 { *at += 1 }
        std::str::from_utf8(&b[start..*at]).ok().and_then(|s| s.parse().ok()).ok_or(CUT.to_string())
    };
    let (w, h) = (number(&mut at)?, number(&mut at)?);
    sized(w, h)?;
    let most = if kind % 3 == 1 { 1 } else { number(&mut at)? };
    if most == 0 || most > 65535 { return Err("The picture says nothing sensible about its shades.".into()) }
    let n = if kind % 3 == 0 { 3 } else { 1 };
    let k = if most > 255 { 1.0 } else { 255.0 / most as f32 };
    let px: Vec<f32> = match kind {
        1 => b[at..].iter().filter(|c| matches!(c, b'0' | b'1')).take(w * h).map(|&c| if c == b'0' { 255.0 } else { 0.0 }).collect(),
        2 | 3 => (0..w * h * n).map(|_| number(&mut at).map(|v| v as f32 * k)).collect::<Result<_, _>>()?,
        4 => { let (d, line) = (&b[(at + 1).min(b.len())..], w.div_ceil(8)); (0..w * h).map_while(|q| d.get(q / w * line + q % w / 8).map(|c| if c >> (7 - q % w % 8) & 1 == 0 { 255.0 } else { 0.0 })).collect() }
        _ => { let d = &b[(at + 1).min(b.len())..]; if most > 255 { d.chunks_exact(2).take(w * h * n).map(|c| u16::from_be_bytes([c[0], c[1]]) as f32).collect() } else { d.iter().take(w * h * n).map(|&c| c as f32 * k).collect() } }
    };
    if px.len() < w * h * n { return Err(CUT.into()) }
    Ok(Image::new(w, h, n, px))
}

/// The first picture of a TIFF, as microscopes and cameras write them.
fn tiff_in(b: &[u8]) -> Made {
    let little = b[0] == b'I';
    let get = |at: usize, n: usize| -> Result<usize, String> {
        let c = b.get(at..at + n).ok_or(CUT)?;
        Ok(if little { c.iter().rev().fold(0, |v, &c| v << 8 | c as usize) } else { c.iter().fold(0, |v, &c| v << 8 | c as usize) })
    };
    let at = get(4, 4)?;
    let mut tags = std::collections::HashMap::new();
    for k in 0..get(at, 2)? {
        let e = at + 2 + 12 * k;
        let (tag, size, count) = (get(e, 2)?, match get(e + 2, 2)? { 3 => 2, 4 => 4, 1 | 2 | 6 | 7 => 1, _ => continue }, get(e + 4, 4)?);
        if count > b.len() { return Err(CUT.into()) }
        let from = if size * count <= 4 { e + 8 } else { get(e + 8, 4)? };
        tags.insert(tag, (0..count).map(|q| get(from + q * size, size)).collect::<Result<Vec<_>, _>>()?);
    }
    let one = |tag: usize, other: usize| tags.get(&tag).and_then(|v| v.first().copied()).unwrap_or(other);
    let (w, h, bits, pack, look, n) = (one(256, 0), one(257, 0), one(258, 1), one(259, 1), one(262, 1), one(277, 1));
    sized(w, h)?;
    let kind = one(339, 1);
    if !matches!(bits, 1 | 4 | 8 | 16 | 32) || n == 0 || n > 8 || one(284, 1) == 2 && n > 1 || !matches!(look, 0..=3) || !matches!(pack, 1 | 5 | 8 | 32946 | 32773) {
        return Err("This kind of TIFF picture cannot be read. Save it as PNG, or as TIFF without compression.".into());
    }
    let tiled = tags.contains_key(&322);
    let (tw, th) = if tiled { (one(322, w), one(323, h)) } else { (w, one(278, h).min(h)) };
    if tw == 0 || th == 0 { return Err(CUT.into()) }
    let (starts, sizes) = (tags.get(&if tiled { 324 } else { 273 }).ok_or(CUT)?, tags.get(&if tiled { 325 } else { 279 }));
    let line = (tw * n * bits).div_ceil(8);
    let mut all = vec![0f32; w * h * n];
    for (k, &from) in starts.iter().enumerate() {
        let (left, top) = if tiled { (k % w.div_ceil(tw) * tw, k / w.div_ceil(tw) * th) } else { (0, k * th) };
        if top >= h { break }
        let rows = if tiled { th } else { th.min(h - top) };
        let raw = b.get(from..).ok_or(CUT)?;
        let raw = &raw[..sizes.and_then(|s| s.get(k)).copied().unwrap_or(raw.len()).min(raw.len())];
        let want = line * rows;
        let mut d = match pack {
            1 => raw.to_vec(),
            5 => lzw(raw, want),
            32773 => packbits(raw, want),
            _ => miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(raw, want.max(1)).map_err(|_| CUT)?,
        };
        d.resize(want, 0);
        // Each number may be told as how far it is from the one before.
        if one(317, 1) == 2 {
            for r in d.chunks_exact_mut(line) {
                match bits {
                    8 => for q in n..r.len() { r[q] = r[q].wrapping_add(r[q - n]) },
                    16 => for q in n..r.len() / 2 {
                        let v = |r: &[u8], q: usize| if little { u16::from_le_bytes([r[2 * q], r[2 * q + 1]]) } else { u16::from_be_bytes([r[2 * q], r[2 * q + 1]]) };
                        let s = v(r, q).wrapping_add(v(r, q - n));
                        r[2 * q..2 * q + 2].copy_from_slice(&if little { s.to_le_bytes() } else { s.to_be_bytes() });
                    },
                    _ => {}
                }
            }
        }
        for y in 0..rows.min(h - top) {
            let r = &d[y * line..][..line];
            for q in 0..tw.min(w - left) * n {
                all[((top + y) * w + left) * n + q] = match bits {
                    8 => r[q] as f32,
                    16 => { let c = [r[2 * q], r[2 * q + 1]]; if little { u16::from_le_bytes(c) as f32 } else { u16::from_be_bytes(c) as f32 } }
                    32 => { let c: [u8; 4] = r[4 * q..4 * q + 4].try_into().unwrap(); let v = if little { u32::from_le_bytes(c) } else { u32::from_be_bytes(c) }; if kind == 3 { f32::from_bits(v) } else { v as f32 } }
                    _ => (r[q * bits / 8] >> (8 - bits - q * bits % 8) & ((1 << bits) - 1)) as f32 * if look == 3 { 1.0 } else { 255.0 / ((1 << bits) - 1) as f32 },
                };
            }
        }
    }
    if look == 3 {
        let map = tags.get(&320).ok_or(CUT)?;
        let c = map.len() / 3;
        return Ok(plain(w, h, all.chunks_exact(n).flat_map(|v| [0, 1, 2].map(|q| map.get(q * c + v[0] as usize).copied().unwrap_or(0) as f32 / 257.0)).collect()));
    }
    if look == 0 { let top = if bits <= 8 { 255.0 } else { 65535.0 }; all.iter_mut().for_each(|v| *v = top - *v) }
    Ok(if n >= 3 { plain(w, h, all.chunks_exact(n).flat_map(|c| [c[0], c[1], c[2]]).collect()) } else { Image::new(w, h, 1, all.into_iter().step_by(n).collect()) })
}
fn packbits(b: &[u8], want: usize) -> Vec<u8> {
    let (mut out, mut at) = (Vec::with_capacity(want), 0);
    while out.len() < want && at < b.len() {
        let c = b[at] as i8 as i32;
        at += 1;
        if c >= 0 { let to = (at + c as usize + 1).min(b.len()); out.extend(&b[at..to]); at = to } else if c != -128 && at < b.len() { out.extend(std::iter::repeat_n(b[at], (1 - c) as usize)); at += 1 }
    }
    out
}
fn lzw(b: &[u8], want: usize) -> Vec<u8> {
    let (mut out, mut words): (Vec<u8>, Vec<(usize, usize)>) = (Vec::with_capacity(want), vec![]);
    let (mut at, mut bits, mut before) = (0usize, 9usize, None::<(usize, usize)>);
    while out.len() < want && at + bits <= b.len() * 8 {
        let code = (0..bits).fold(0usize, |v, k| v << 1 | (b[(at + k) / 8] >> (7 - (at + k) % 8) & 1) as usize);
        at += bits;
        if code == 257 { break }
        if code == 256 { words.clear(); bits = 9; before = None; continue }
        let start = out.len();
        if code < 256 { out.push(code as u8) } else if let Some(&(from, n)) = words.get(code - 258) {
            // A word may reach into what it makes itself.
            for k in 0..n { let c = out[from + k]; out.push(c) }
        } else if let Some((from, n)) = before {
            for k in 0..n { let c = out[from + k]; out.push(c) }
            let c = out[from];
            out.push(c);
        } else { break }
        if let Some((from, n)) = before { words.push((from, n + 1)) }
        before = Some((start, out.len() - start));
        bits = match words.len() + 258 + 1 { n if n >= 2048 => 12, n if n >= 1024 => 11, n if n >= 512 => 10, _ => 9 };
    }
    out
}
