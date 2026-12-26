//! TDMS, LabVIEW's file of channels in groups: a row of segments, each with
//! what it holds and then the data.
use crate::files::number;
use std::collections::HashMap;

pub struct Channel {
    pub name: String,
    pub data: Vec<f64>,
    /// Samples a second, or NaN if the file does not say.
    pub rate: f64,
    /// For a channel of texts.
    pub words: Option<Vec<String>>,
}
#[derive(Default)]
pub struct Tdms {
    pub channels: Vec<Channel>,
    /// "group/channel: name = value"
    pub about: Vec<String>,
}

/// A place in the bytes, which cannot leave them.
struct At<'b> { b: &'b [u8], at: usize, big: bool }
impl<'b> At<'b> {
    fn take(&mut self, k: usize) -> Result<&'b [u8], String> {
        let q = self.at.checked_add(k).and_then(|end| self.b.get(self.at..end)).ok_or("the file is cut off or damaged.")?;
        self.at += k;
        Ok(q)
    }
    fn small(&mut self) -> Result<u32, String> { let big = self.big; Ok(number("u32", self.take(4)?, big) as u32) }
    fn large(&mut self) -> Result<u64, String> {
        let big = self.big;
        let b: [u8; 8] = self.take(8)?.try_into().unwrap();
        Ok(if big { u64::from_be_bytes(b) } else { u64::from_le_bytes(b) })
    }
    fn text(&mut self) -> Result<String, String> { let k = self.small()? as usize; Ok(String::from_utf8_lossy(self.take(k)?).into_owned()) }
}

const TEXT: u32 = 0x20;
fn kind(t: u32) -> Option<(&'static str, usize)> {
    Some(match t { 1 => ("i8", 1), 2 => ("i16", 2), 3 => ("i32", 4), 4 => ("i64", 8), 5 | 0x21 => ("u8", 1), 6 => ("u16", 2), 7 => ("u32", 4), 8 => ("u64", 8), 9 | 0x19 => ("f32", 4), 10 | 0x1A => ("f64", 8), 0x44 => ("time", 16), _ => return None })
}
/// Moments are seconds since 1904, with 2⁻⁶⁴ s in the first half.
fn value(k: &str, c: &[u8], big: bool) -> f64 {
    if k != "time" { return number(k, c, big) }
    let (part, whole) = if big { (&c[8..], &c[..8]) } else { (&c[..8], &c[8..]) };
    number("i64", whole, big) + number("u64", part, big) / 2f64.powi(64)
}

/// "/'group'/'channel'" as "group/channel"; the file itself is "".
fn name(path: &str) -> String {
    path.trim_start_matches('/').trim_matches('\'').replace("'/'", "/").replace("''", "'")
}

#[derive(Clone, Copy)]
struct Raw { t: u32, many: usize, bytes: usize }

pub fn read(b: &[u8]) -> Result<Tdms, String> {
    if b.get(..4) != Some(b"TDSm") { return Err("this is no TDMS file.".into()) }
    let mut out = Tdms::default();
    let mut place: HashMap<String, usize> = HashMap::new();
    let mut last: HashMap<String, Raw> = HashMap::new();
    // The channels with data in the segment now, in order.
    let mut now: Vec<(String, Raw)> = vec![];
    let mut at = 0;
    while b.get(at..at + 4) == Some(b"TDSm") {
        let mut p = At { b, at: at + 4, big: false };
        let toc = p.small()?;
        p.big = toc & 64 != 0;
        p.small()?;
        let (next, raw) = (p.large()?, p.large()?);
        let body = at + 28;
        // A program that was killed while it wrote leaves this open.
        let end = body.saturating_add(usize::try_from(next).unwrap_or(usize::MAX)).min(b.len());
        if toc & 2 != 0 {
            if toc & 4 != 0 { now.clear() }
            for _ in 0..p.small()? {
                let path = p.text()?;
                match p.small()? {
                    u32::MAX => {}
                    q => {
                        let r = if q == 0 { *last.get(&path).ok_or("a channel refers to one that is not there.")? } else if q & 0xFFFF == 0x1269 || q & 0xFFFF == 0x1369 || q == 0x126A {
                            return Err("it holds raw DAQmx data, which cannot be read yet.".into());
                        } else {
                            let t = p.small()?;
                            p.small()?;
                            let many = p.large()? as usize;
                            let bytes = if t == TEXT { p.large()? as usize } else { many.checked_mul(kind(t).ok_or_else(|| format!("{} holds data of a kind that cannot be read (0x{t:X}).", name(&path)))?.1).ok_or("the file is damaged.")? };
                            Raw { t, many, bytes }
                        };
                        last.insert(path.clone(), r);
                        match now.iter_mut().find(|c| c.0 == path) { Some(c) => c.1 = r, None => now.push((path.clone(), r)) }
                        if !place.contains_key(&path) {
                            place.insert(path.clone(), out.channels.len());
                            out.channels.push(Channel { name: name(&path), data: vec![], rate: f64::NAN, words: (r.t == TEXT).then(Vec::new) });
                        }
                    }
                }
                for _ in 0..p.small()? {
                    let (key, t) = (p.text()?, p.small()?);
                    let shown = if t == TEXT { p.text()? } else {
                        let (k, wide) = kind(t).ok_or("a property is of an unknown kind.")?;
                        let big = p.big;
                        let v = value(k, p.take(wide)?, big);
                        if key == "wf_increment" && v > 0.0 && let Some(&c) = place.get(&path) { out.channels[c].rate = 1.0 / v }
                        if k == "time" { crate::ops::date_text("%Y-%m-%d %H:%M:%S", v) } else if t == 0x21 { (v != 0.0).to_string() } else { v.to_string() }
                    };
                    let whose = name(&path);
                    let start = if whose.is_empty() { format!("{key} = ") } else { format!("{whose}: {key} = ") };
                    match out.about.iter_mut().find(|l| l.starts_with(&start)) { Some(l) => *l = start + &shown, None => out.about.push(start + &shown) }
                }
            }
        }
        let chunk: usize = now.iter().fold(0usize, |s, c| s.saturating_add(c.1.bytes));
        if toc & 8 != 0 && chunk > 0 {
            let mut p = At { b: &b[..end], at: body.saturating_add(raw as usize), big: p.big };
            if toc & 32 != 0 {
                // One sample of each channel in turn.
                let wide: usize = now.iter().map(|c| kind(c.1.t).map_or(0, |k| k.1)).sum();
                while wide > 0 && p.at.saturating_add(wide) <= end {
                    for (path, r) in &now {
                        let Some((k, w)) = kind(r.t) else { return Err("texts lie between other data.".into()) };
                        out.channels[place[path]].data.push(value(k, p.take(w)?, p.big));
                    }
                }
            } else {
                while p.at < end {
                    for (path, r) in &now {
                        let c = &mut out.channels[place[path]];
                        // The last piece may be short.
                        let d = p.take(r.bytes.min(end - p.at))?;
                        if r.t == TEXT {
                            let ends: Vec<usize> = d.chunks_exact(4).take(r.many).map(|q| number("u32", q, p.big) as usize).collect();
                            let from = r.many * 4;
                            for (k, &e) in ends.iter().enumerate() {
                                let s = if k > 0 { ends[k - 1] } else { 0 };
                                c.words.get_or_insert_default().push(d.get(from + s..from + e).map_or(String::new(), |t| String::from_utf8_lossy(t).into_owned()));
                            }
                        } else if let Some((k, w)) = kind(r.t) {
                            c.data.extend(d.chunks_exact(w).map(|q| value(k, q, p.big)));
                        }
                    }
                }
            }
        }
        if end <= at { break }
        at = end;
    }
    Ok(out)
}

/// One more piece of a channel; such pieces after each other are a TDMS file.
pub fn segment(group: &str, channel: &str, data: &[f64], rate: f64) -> Vec<u8> {
    let text = |m: &mut Vec<u8>, t: &str| { m.extend((t.len() as u32).to_le_bytes()); m.extend(t.as_bytes()) };
    let q = |t: &str| format!("/'{}'", t.replace('\'', "''"));
    let mut m = 3u32.to_le_bytes().to_vec();
    for path in ["/".to_string(), q(group)] {
        text(&mut m, &path);
        m.extend(u32::MAX.to_le_bytes());
        m.extend(0u32.to_le_bytes());
    }
    text(&mut m, &(q(group) + &q(channel)));
    for v in [20u32, 10, 1] { m.extend(v.to_le_bytes()) }
    m.extend((data.len() as u64).to_le_bytes());
    if rate > 0.0 {
        m.extend(2u32.to_le_bytes());
        for (name, v) in [("wf_start_offset", 0.0), ("wf_increment", 1.0 / rate)] {
            text(&mut m, name);
            m.extend(10u32.to_le_bytes());
            m.extend(v.to_le_bytes());
        }
    } else {
        m.extend(0u32.to_le_bytes());
    }
    let mut s = b"TDSm".to_vec();
    for v in [2u32 | 4 | 8, 4713] { s.extend(v.to_le_bytes()) }
    s.extend((m.len() as u64 + data.len() as u64 * 8).to_le_bytes());
    s.extend((m.len() as u64).to_le_bytes());
    s.extend(m);
    for v in data { s.extend(v.to_le_bytes()) }
    s
}
