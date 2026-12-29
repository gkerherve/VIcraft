//! LabVIEW libraries (.llb): many VIs in one file. It is the same container as
//! a VI, of the kind `LVAR`, where each file inside is one named part of the
//! block `UCRF` (as it is), `ZCRF` (zlib) or `CPRF` (zeros left out), as the
//! pylabview project found. A library is only read: its files are unpacked to
//! a folder of their own, where a VI finds its sub-VIs beside it.
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const MOST: usize = 256 << 20;

fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_be_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}
fn text(b: &[u8]) -> String {
    std::str::from_utf8(b).map_or_else(|_| b.iter().map(|&c| c as char).collect(), str::to_string)
}

/// One byte of marks for each eight bytes, then the bytes that are not zero.
fn zeros_back(d: &[u8], size: usize) -> Option<Vec<u8>> {
    if size > MOST { return None }
    let (mut out, mut at) = (Vec::with_capacity(size), size.div_ceil(8));
    for k in 0..size {
        if d.get(k / 8)? >> (k % 8) & 1 == 1 {
            out.push(*d.get(at)?);
            at += 1;
        } else {
            out.push(0);
        }
    }
    Some(out)
}

/// The files inside, by name, in the order of the library.
pub fn files(b: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let bad = || "it is not a LabVIEW library, or it is damaged.".to_string();
    if !b.starts_with(b"RSRC") { return Err(bad()) }
    if b.get(8..12) != Some(b"LVAR") { return Err("it is a LabVIEW file, but not a library (.llb).".into()) }
    let found = (|| {
        let (info, data) = (u32_at(b, 16)?, u32_at(b, 24)?);
        let base = info.checked_add(u32_at(b, info.checked_add(44)?)?)?;
        // (kind, name's place, data's place); the names stand after the last of these.
        let (mut parts, mut names) = (vec![], 0);
        for k in 0..u32_at(b, base)?.checked_add(1)?.min(4096) {
            let q = base + 4 + 12 * k;
            let (kind, count, from) = (b.get(q..q + 4)?, u32_at(b, q + 4)?, u32_at(b, q + 8)?);
            for j in 0..count.checked_add(1)?.min(65536) {
                let q = base.checked_add(from)? + 20 * j;
                names = names.max(q + 20);
                if matches!(kind, b"UCRF" | b"ZCRF" | b"CPRF") {
                    parts.push((kind, u32_at(b, q + 4)?, data.checked_add(u32_at(b, q + 12)?)?));
                }
            }
        }
        parts.sort_by_key(|p| p.2);
        let mut out = vec![];
        for (kind, name, at) in parts {
            let raw = b.get(at + 4..(at + 4).checked_add(u32_at(b, at)?)?)?;
            let whole = match kind {
                b"UCRF" => raw.to_vec(),
                b"ZCRF" => miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(raw.get(4..)?, MOST).ok()?,
                _ => zeros_back(raw.get(4..)?, u32_at(raw, 0)?)?,
            };
            // A part without a name is no file of the library.
            if name == 0xffff_ffff { continue }
            let q = names.checked_add(name)?;
            let name = text(b.get(q + 1..q + 1 + *b.get(q)? as usize)?);
            out.push((name, whole));
        }
        Some(out)
    })();
    found.ok_or_else(bad)
}

/// A name that may stand in any folder, and only there.
fn plain(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { '-' } else { c }).collect();
    let s = s.trim().trim_matches('.').to_string();
    if s.is_empty() { "file".into() } else { s }
}

/// Where a library's files are unpacked: a folder of its own, the same each time.
fn folder(path: &Path) -> PathBuf {
    let mark = path.to_string_lossy().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, c| (h ^ c as u64).wrapping_mul(0x100_0000_01b3));
    std::env::temp_dir().join("VIcraft libraries").join(format!("{} {:08x}", plain(&path.file_stem().unwrap_or_default().to_string_lossy()), mark as u32))
}

/// Unpacks the library and gives the paths of its files.
pub fn unpack(path: &Path) -> Result<(PathBuf, Vec<PathBuf>), String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let bytes = std::fs::read(path).map_err(|e| format!("Could not open {}: {e}", path.display()))?;
    let inside = files(&bytes).map_err(|e| format!("{name}: {e}"))?;
    let to = folder(path);
    let said = |e: std::io::Error| format!("Could not unpack {name} to {}: {e}", to.display());
    // What an older library of this name left there must not be taken for its files.
    if to.is_dir() { std::fs::remove_dir_all(&to).map_err(said)? }
    std::fs::create_dir_all(&to).map_err(said)?;
    let mut out: Vec<PathBuf> = vec![];
    for (name, data) in inside {
        let mut p = to.join(plain(&name));
        let mut k = 2;
        while out.iter().any(|q| q.to_string_lossy().eq_ignore_ascii_case(&p.to_string_lossy())) {
            p = to.join(format!("{k} {}", plain(&name)));
            k += 1;
        }
        std::fs::write(&p, data).map_err(said)?;
        out.push(p);
    }
    Ok((to, out))
}

/// As a VIcraft project of its VIs, with whole paths and `notes`.
pub fn read(path: &Path) -> Result<Value, String> {
    if !path.is_file() { return Err(format!("{} is not there.", path.display())) }
    let (to, all) = unpack(path)?;
    let is = |p: &Path, end: &str| p.extension().is_some_and(|e| e.eq_ignore_ascii_case(end));
    let items: Vec<Value> = all.iter().filter(|p| is(p, "vi")).map(|p| json!({ "path": p })).collect();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if items.is_empty() { return Err(format!("{name}: there is no VI in this library.")) }
    let mut notes = vec![format!("{name} is a LabVIEW library holding {} VI{}, unpacked to {}. The library stays as it was.", items.len(), if items.len() == 1 { "" } else { "s" }, to.display())];
    let others = all.len() - items.len();
    if others > 0 { notes.push(format!("{others} other file{} of the library (controls and such) {} beside them.", if others == 1 { "" } else { "s" }, if others == 1 { "is" } else { "are" })) }
    Ok(json!({ "format": "vicraft-project", "version": 1, "name": path.file_stem().unwrap_or_default().to_string_lossy(), "items": items, "folders": [], "builds": [], "notes": notes }))
}
