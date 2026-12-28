//! More on files: tables, binary data, folders, settings, sound and TDMS.
//! These blocks have "error in" and "error out"; `PURE` works on texts alone.
use crate::file::{bytes, place, read, write};
use crate::maths::Rule::{self, Do};
use crate::maths::{i, mat, n};
use crate::value::*;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

type Done = Result<Vec<Value>, String>;
type File = fn(&[Value]) -> Done;

pub const ALL: &[(&str, File)] = &[
    ("img_read", crate::vision::open),
    ("img_write", crate::vision::save),
    ("file_lines", |x| {
        let t = read(x[0].str())?;
        let all: Vec<&str> = t.lines().collect();
        let v: Vec<Value> = all.iter().skip(x[1].int().max(0) as usize).take(some(&x[2])).map(|l| Value::text(*l)).collect();
        Ok(vec![list(v), i(all.len())])
    }),
    ("file_write_lines", |x| write(x[0].str(), &x[1].items().iter().map(|l| format!("{}\n", l.str())).collect::<String>(), x[2].flag()).map(|_| vec![])),
    ("file_read_sheet", |x| {
        let (rows, head) = sheet(&read(x[0].str())?, x[1].int(), x[2].int().max(0) as usize);
        let wide = rows.iter().map(Vec::len).max().unwrap_or(0);
        let columns = (0..wide).map(|c| rows.iter().map(|r| r.get(c).copied().unwrap_or(f64::NAN)).collect()).collect();
        Ok(vec![crate::maths::put(rows), crate::maths::put(columns), texts(head)])
    }),
    ("file_read_cells", |x| Ok(vec![list(cells(&read(x[0].str())?, x[1].int()).into_iter().skip(x[2].int().max(0) as usize).map(texts).collect())])),
    ("file_write_sheet", |x| {
        let (mut rows, mark) = (mat(&x[1]), mark(x[3].int()));
        if x[4].flag() {
            let long = rows.iter().map(Vec::len).max().unwrap_or(0);
            rows = (0..long).map(|k| rows.iter().map(|c| c.get(k).copied().unwrap_or(f64::NAN)).collect()).collect();
        }
        let mut t = String::new();
        if !x[2].str().is_empty() && !(x[6].flag() && size(x[0].str())? > 0) {
            t = x[2].str().split(',').map(|c| quoted(c.trim(), mark)).collect::<Vec<_>>().join(mark) + "\n";
        }
        write(x[0].str(), &(t + &numbers(&rows, mark, x[5].int())), x[6].flag()).map(|_| vec![])
    }),
    ("file_write_cells", |x| write(x[0].str(), &lines(&x[1], mark(x[2].int())), x[3].flag()).map(|_| vec![])),
    // Excel workbooks. The workbook's wire is its path with the chosen sheet.
    ("xlsx_open", |x| { crate::xlsx::open(x[0].str())?; Ok(vec![Value::text(crate::xlsx::join(x[0].str(), 0))]) }),
    ("xlsx_info", |x| {
        let (path, sheet) = crate::xlsx::split(x[0].str());
        let b = crate::xlsx::open(path)?;
        Ok(vec![x[0].clone(), i(b.sheets.len()), Value::text(b.sheets.get(sheet).map_or("", |s| s.0.as_str())), texts(b.sheets.iter().map(|s| s.0.clone()))])
    }),
    ("xlsx_sheet", |x| {
        let (path, _) = crate::xlsx::split(x[0].str());
        let n = crate::xlsx::open(path)?.sheets.len();
        let k = x[1].int().max(0) as usize;
        if k >= n { return Err(format!("The workbook has {n} sheets; there is no sheet {k} (the first is 0).")) }
        Ok(vec![Value::text(crate::xlsx::join(path, k))])
    }),
    ("xlsx_data", |x| {
        let (path, sheet) = crate::xlsx::split(x[0].str());
        Ok(vec![x[0].clone(), crate::xlsx::table(crate::xlsx::open(path)?.cells(sheet)?)])
    }),
    // File Handling
    ("file_info", |x| {
        let Ok(m) = fs::metadata(place(x[0].str())?) else { return Ok(vec![Value::Bool(false), Value::Bool(false), n(0.0), n(0.0), Value::Bool(false)]) };
        let changed = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0.0, |t| t.as_secs_f64() + crate::ops::SINCE_1904);
        Ok(vec![Value::Bool(true), Value::Bool(m.is_dir()), n(if m.is_dir() { 0.0 } else { m.len() as f64 }), n(changed), Value::Bool(m.permissions().readonly())])
    }),
    ("file_list", |x| {
        // LabVIEW's empty path is the computer itself: no folder to look into, and no error.
        if x[0].str().trim().is_empty() { return Ok(vec![texts(vec![]), texts(vec![])]) }
        let top = place(x[0].str())?;
        let (mut found, mut folders, mut open) = (vec![], vec![], vec![top.clone()]);
        while let Some(dir) = open.pop() {
            let inside = match fs::read_dir(&dir) {
                Ok(d) => d,
                Err(e) if dir == top => return Err(format!("Could not look into {}: {e}", dir.display())),
                Err(_) => continue, // a folder within that is closed to us
            };
            for e in inside.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                // Links are not followed: they may lead round in a circle.
                if e.file_type().is_ok_and(|t| t.is_dir()) {
                    if x[2].flag() { open.push(e.path()) }
                    folders.push(shown(&e.path()));
                } else if x[1].str().split(';').any(|p| fits(p.trim(), &name)) {
                    found.push(shown(&e.path()));
                }
            }
        }
        for v in [&mut found, &mut folders] { v.sort_by_cached_key(|s| s.to_lowercase()) }
        if x.get(3).is_some_and(|v| v.flag()) {
            let name = |s: &String| Path::new(s).strip_prefix(&top).map_or_else(|_| s.clone(), |p| p.to_string_lossy().into_owned());
            (found, folders) = (found.iter().map(name).collect(), folders.iter().map(name).collect());
        }
        Ok(vec![texts(found), texts(folders)])
    }),
    ("file_folder_new", |x| fs::create_dir_all(place(x[0].str())?).map(|_| vec![]).map_err(|e| format!("Could not make the folder {}: {e}", x[0].str()))),
    ("file_copy", |x| {
        let (from, to) = (place(x[0].str())?, onto(&x[1], &x[0], x[2].flag())?);
        if same(&from, &to) { return Err("A file cannot be copied onto itself.".into()) }
        fs::copy(&from, &to).map(|_| vec![Value::text(shown(&to))]).map_err(|e| format!("Could not copy {}: {e}", from.display()))
    }),
    ("file_move", |x| {
        let (from, to) = (place(x[0].str())?, onto(&x[1], &x[0], x[2].flag())?);
        if same(&from, &to) { return Ok(vec![Value::text(shown(&to))]) }
        fs::rename(&from, &to).or_else(|e| {
            // Onto another disk it is a copy, and then the old one goes.
            if from.is_file() && e.kind() == std::io::ErrorKind::CrossesDevices { fs::copy(&from, &to).and_then(|_| fs::remove_file(&from)) } else { Err(e) }
        }).map(|_| vec![Value::text(shown(&to))]).map_err(|e| format!("Could not move {}: {e}", from.display()))
    }),
    ("file_delete", |x| {
        let p = place(x[0].str())?;
        let folder = fs::symlink_metadata(&p).map_err(|e| format!("Could not delete {}: {e}", p.display()))?.is_dir();
        if folder && fs::read_dir(&p).is_ok_and(|mut d| d.next().is_some()) { return Err(format!("{} is a folder with files in it. Only an empty folder is deleted.", p.display())) }
        if folder { fs::remove_dir(&p) } else { fs::remove_file(&p) }.map(|_| vec![]).map_err(|e| format!("Could not delete {}: {e}", p.display()))
    }),
    ("file_next", |x| {
        let (folder, name) = (place(x[0].str())?, x[1].str().trim());
        let (stem, end) = name.rsplit_once('.').map_or((name, String::new()), |(a, b)| (a, format!(".{b}")));
        (1..1_000_000).map(|k| folder.join(format!("{stem}-{k:03}{end}"))).find(|p| !p.exists()).map(|p| vec![Value::text(shown(&p))]).ok_or("There is no free name left.".into())
    }),
    ("file_md5", |x| Ok(vec![Value::text(crate::md5::md5(&bytes(x[0].str())?).iter().map(|b| format!("{b:02x}")).collect::<String>())])),
    // Configuration Files
    ("file_config_read", |x| {
        let all = if x[0].str().starts_with("example:") || size(x[0].str())? > 0 { read(x[0].str())? } else { String::new() };
        let found = settings(&all).into_iter().find(|(s, k, _)| *s == x[1].str() && *k == x[2].str()).map(|q| q.2);
        let v = found.clone().unwrap_or(x[3].str().to_string());
        Ok(vec![Value::text(&*v), n(v.trim().parse().unwrap_or(f64::NAN)), Value::Bool(found.is_some())])
    }),
    ("file_config_write", |x| config(x, Some(x[3].str()))),
    ("file_config_remove", |x| config(x, None)),
    ("file_config_keys", |x| {
        let t = read(x[0].str())?;
        let mut sections: Vec<String> = vec![];
        for s in t.lines().filter_map(section) { if !sections.iter().any(|q| q == s) { sections.push(s.into()) } }
        let mine: Vec<_> = settings(&t).into_iter().filter(|q| q.0 == x[1].str()).collect();
        Ok(vec![texts(sections), texts(mine.iter().map(|q| q.1.clone())), texts(mine.iter().map(|q| q.2.clone()))])
    }),
    // Binary Files
    ("file_bytes", |x| {
        let (b, all) = part(x[0].str(), &x[1], some(&x[2]))?;
        Ok(vec![Value::Ints(Arc::new(b.iter().map(|&b| b as i32).collect())), n(all as f64)])
    }),
    ("file_write_bytes", |x| {
        let b = x[1].items().iter().map(|v| u8::try_from(v.int()).map_err(|_| format!("{} is not a byte: they go from 0 to 255.", v.int()))).collect::<Result<Vec<_>, _>>()?;
        store(x[0].str(), &b, x[2].flag())
    }),
    ("file_read_numbers", |x| {
        let kind = FORMATS.get(x[1].int().max(0) as usize).ok_or("There is no such format.")?;
        let (b, all) = part(x[0].str(), &x[3], some(&x[4]).saturating_mul(kind.1))?;
        Ok(vec![Value::nums(b.chunks_exact(kind.1).map(|c| number(kind.0, c, x[2].int() == 1)).collect()), n(all as f64)])
    }),
    ("file_write_numbers", |x| {
        let kind = FORMATS.get(x[2].int().max(0) as usize).ok_or("There is no such format.")?;
        store(x[0].str(), &x[1].floats().iter().flat_map(|&v| coded(kind.0, v, x[3].int() == 1)).collect::<Vec<u8>>(), x[4].flag())
    }),
    // TDMS and Sound
    ("file_wav_read", |x| {
        let (channels, rate) = wav(&bytes(x[0].str())?).map_err(|e| format!("{}: {e}", x[0].str()))?;
        let long = channels.first().map_or(0, Vec::len);
        let mut c = channels.into_iter();
        let left = c.next().unwrap_or_default();
        Ok(vec![Value::nums(left.clone()), Value::nums(c.next().unwrap_or(left)), n(rate), n(long as f64 / rate)])
    }),
    ("file_wav_write", |x| {
        let (left, right, rate) = (x[1].floats(), x[2].floats(), x[3].num().round());
        if !(1.0..=10_000_000.0).contains(&rate) { return Err("The rate must be from 1 to 10 000 000 Hz.".into()) }
        if !right.is_empty() && right.len() != left.len() { return Err(format!("Left has {} samples and right {}.", left.len(), right.len())) }
        let (two, bits) = (1 + !right.is_empty() as u16, [16u16, 24, 32][x[4].int().clamp(0, 2) as usize]);
        let mut d = Vec::with_capacity(left.len() * 6);
        for k in 0..left.len() {
            for v in std::iter::once(left[k]).chain(right.get(k).copied()) {
                let v = if v.is_nan() { 0.0 } else { v.clamp(-1.0, 1.0) };
                match bits {
                    16 => d.extend(((v * 32767.0).round() as i16).to_le_bytes()),
                    24 => d.extend(&((v * 8388607.0).round() as i32).to_le_bytes()[..3]),
                    _ => d.extend((v as f32).to_le_bytes()),
                }
            }
        }
        let long = u32::try_from(d.len()).ok().filter(|l| *l < u32::MAX - 64).ok_or("A WAV file holds at most 4 GB.")?;
        let wide = two * bits / 8;
        let mut f = b"RIFF".to_vec();
        f.extend((36 + long + long % 2).to_le_bytes());
        f.extend(b"WAVEfmt ");
        f.extend(16u32.to_le_bytes());
        for v in [if bits == 32 { 3 } else { 1 }, two] { f.extend(v.to_le_bytes()) }
        f.extend((rate as u32).to_le_bytes());
        f.extend((rate as u32 * wide as u32).to_le_bytes());
        for v in [wide, bits] { f.extend(v.to_le_bytes()) }
        f.extend(b"data");
        f.extend(long.to_le_bytes());
        f.extend(d);
        if long % 2 == 1 { f.push(0) }
        store(x[0].str(), &f, false)
    }),
    ("file_tdms_read", |x| {
        let t = crate::tdms::read(&bytes(x[0].str())?).map_err(|e| format!("{}: {e}", x[0].str()))?;
        let (words, data): (Vec<_>, Vec<_>) = t.channels.into_iter().partition(|c| c.words.is_some());
        Ok(vec![
            texts(data.iter().map(|c| c.name.clone())), list(data.iter().map(|c| Value::nums(c.data.clone())).collect()), Value::nums(data.iter().map(|c| c.rate).collect()),
            texts(words.iter().map(|c| c.name.clone())), list(words.into_iter().map(|c| texts(c.words.unwrap())).collect()), texts(t.about),
        ])
    }),
    ("file_tdms_write", |x| {
        let p = x[0].str();
        if x[5].flag() && size(p)? > 0 && part(p, &Value::Int(0), 4)?.0 != b"TDSm" { return Err(format!("{p} is there already and is no TDMS file.")) }
        store(p, &crate::tdms::segment(x[1].str(), x[2].str(), &x[3].floats(), x[4].num()), x[5].flag())
    }),
];

pub const PURE: &[(&str, Rule)] = &[
    ("path_build", Do(|x| Ok(vec![Value::text(if x[1].str().is_empty() { x[0].str().into() } else { shown(&Path::new(x[0].str()).join(x[1].str())) })]))),
    ("path_strip", Do(|x| {
        let p = Path::new(x[0].str());
        let name = |v: Option<&std::ffi::OsStr>| Value::text(v.map_or(String::new(), |s| s.to_string_lossy().into_owned()));
        Ok(vec![Value::text(p.parent().map_or(String::new(), shown)), name(p.file_name()), name(p.file_stem()), name(p.extension())])
    })),
    ("path_ending", Do(|x| {
        let end = x[1].str().trim_start_matches('.');
        Ok(vec![Value::text(if x[0].str().is_empty() { String::new() } else { shown(&Path::new(x[0].str()).with_extension(end)) })])
    })),
    ("path_parts", Do(|x| Ok(vec![texts(Path::new(x[0].str()).components().map(|c| c.as_os_str().to_string_lossy().into_owned()))]))),
    ("path_join", Do(|x| Ok(vec![Value::text(shown(&x[0].items().iter().map(|v| v.str().to_string()).collect::<PathBuf>()))]))),
    ("path_known", Do(|x| {
        let which = x[0].int();
        if which == 1 { return Ok(vec![Value::text(shown(&std::env::temp_dir()))]) }
        let home = place("~/")?;
        Ok(vec![Value::text(shown(&match which { 2 => home.join("Desktop"), 3 => home.join("Documents"), 4 => home.join("Downloads"), 5 => home.join("Pictures"), 6 => home.join("Music"), _ => home.components().collect() }))])
    })),
    ("sheet_read", Do(|x| {
        let (rows, head) = sheet(x[0].str(), x[1].int(), 0);
        Ok(vec![crate::maths::put(rows), texts(head)])
    })),
    ("sheet_cells", Do(|x| Ok(vec![list(cells(x[0].str(), x[1].int()).into_iter().map(texts).collect())]))),
    ("sheet_write", Do(|x| Ok(vec![Value::text(numbers(&mat(x[0]), mark(x[1].int()), x[2].int()))]))),
    ("sheet_text", Do(|x| Ok(vec![Value::text(lines(x[0], mark(x[1].int())))]))),
    ("num_to_bits", Do(|x| Ok(vec![list((0..x[1].int().clamp(1, 32)).map(|k| Value::Bool(x[0].int() >> k & 1 == 1)).collect())]))),
    ("bits_to_num", Do(|x| Ok(vec![Value::Int((0..x[0].len().min(32)).filter(|&k| x[0].item(k).is_some_and(|v| v.flag())).fold(0, |n, k| n | 1 << k))]))),
];

fn list(v: Vec<Value>) -> Value { Value::List(Arc::new(v)) }
fn texts(v: impl IntoIterator<Item = String>) -> Value { list(v.into_iter().map(Value::text).collect()) }
fn shown(p: &Path) -> String { p.to_string_lossy().into_owned() }
/// Below 0: all there are.
fn some(v: &Value) -> usize { usize::try_from(v.int()).unwrap_or(usize::MAX) }

// Tables

fn mark(k: i32) -> &'static str { match k { 1 => ";", 2 => "\t", 3 => " ", _ => "," } }

/// The cells of a text. `by`: 0 finds the delimiter by itself, 1 comma,
/// 2 semicolon, 3 tab, 4 spaces. In quotes a cell may hold anything.
fn cells(text: &str, by: i32) -> Vec<Vec<String>> {
    let by = match by {
        1 => ',', 2 => ';', 3 => '\t', 4 => ' ',
        // The first of them that the longest of the first lines has.
        _ => {
            let some: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).take(50).collect();
            ['\t', ';', ','].into_iter().find(|c| some.iter().filter(|l| l.contains(*c)).count() * 2 > some.len()).unwrap_or(' ')
        }
    };
    let (mut all, mut row, mut cell, mut inside, mut quoted) = (vec![], vec![], String::new(), false, false);
    let mut c = text.trim_start_matches('\u{feff}').chars().peekable();
    let mut end = |row: &mut Vec<String>, cell: &mut String, quoted: &mut bool, line: bool| {
        // Many spaces are one delimiter.
        if by != ' ' || *quoted || !cell.is_empty() { row.push(if *quoted { std::mem::take(cell) } else { std::mem::take(cell).trim().to_string() }) }
        *quoted = false;
        cell.clear();
        if line {
            let r = std::mem::take(row);
            if r.iter().any(|c| !c.is_empty()) { all.push(r) }
        }
    };
    while let Some(q) = c.next() {
        match q {
            '"' if inside && c.peek() == Some(&'"') => { c.next(); cell.push('"') }
            '"' if inside => inside = false,
            '"' if cell.trim().is_empty() && !quoted => { cell.clear(); (inside, quoted) = (true, true) }
            q if inside => cell.push(q),
            '\n' => end(&mut row, &mut cell, &mut quoted, true),
            '\r' => {}
            q if q == by => end(&mut row, &mut cell, &mut quoted, false),
            q => cell.push(q),
        }
    }
    end(&mut row, &mut cell, &mut quoted, true);
    all
}

/// The rows that start with a number, and the last line of words before them.
fn sheet(text: &str, by: i32, skip: usize) -> (Vec<Vec<f64>>, Vec<String>) {
    let (mut rows, mut head) = (vec![], vec![]);
    // "1,5" is a number where commas are not between the cells.
    let number = |c: &str| c.parse::<f64>().or_else(|e| if by != 1 && c.matches(',').count() == 1 { c.replace(',', ".").parse() } else { Err(e) }).ok();
    for r in cells(text, by).into_iter().skip(skip) {
        if r.iter().find(|c| !c.is_empty()).is_some_and(|c| number(c).is_some()) {
            rows.push(r.iter().map(|c| number(c).unwrap_or(f64::NAN)).collect());
        } else if rows.is_empty() {
            head = r;
        }
    }
    (rows, head)
}
fn quoted(c: &str, mark: &str) -> String {
    if c.contains(mark) || c.contains(['"', '\n', '\r']) || c != c.trim() { format!("\"{}\"", c.replace('"', "\"\"")) } else { c.into() }
}
fn numbers(rows: &[Vec<f64>], mark: &str, digits: i32) -> String {
    let one = |v: &f64| if digits < 0 { v.to_string() } else { format!("{v:.*}", digits.min(30) as usize) };
    rows.iter().map(|r| r.iter().map(one).collect::<Vec<_>>().join(mark) + "\n").collect()
}
fn lines(rows: &Value, mark: &str) -> String {
    rows.items().iter().map(|r| r.items().iter().map(|c| quoted(c.str(), mark)).collect::<Vec<_>>().join(mark) + "\n").collect()
}

// Files and folders

fn size(path: &str) -> Result<u64, String> { Ok(fs::metadata(place(path)?).map_or(0, |m| m.len())) }
fn same(a: &Path, b: &Path) -> bool { matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b) }
/// Where a file goes: into a folder that is there, or to that very name.
fn onto(to: &Value, from: &Value, over: bool) -> Result<PathBuf, String> {
    let mut p = place(to.str())?;
    if p.is_dir() { p = p.join(place(from.str())?.file_name().ok_or("This is no file.")?) }
    if p.exists() && !over && !same(&p, &place(from.str())?) { return Err(format!("{} is there already. Set “replace” to true to replace it.", p.display())) }
    Ok(p)
}
/// * stands for anything, ? for one character. Capitals do not matter.
fn fits(pattern: &str, name: &str) -> bool {
    let (p, s): (Vec<char>, Vec<char>) = (pattern.to_lowercase().chars().collect(), name.to_lowercase().chars().collect());
    let (mut a, mut b, mut star) = (0, 0, None);
    while b < s.len() {
        if a < p.len() && p[a] == '*' { star = Some((a, b)); a += 1 }
        else if a < p.len() && (p[a] == '?' || p[a] == s[b]) { a += 1; b += 1 }
        else if let Some((k, from)) = star { a = k + 1; b = from + 1; star = Some((k, from + 1)) }
        else { return false }
    }
    p[a..].iter().all(|c| *c == '*')
}
fn store(path: &str, b: &[u8], append: bool) -> Done {
    fs::OpenOptions::new().create(true).write(true).append(append).truncate(!append).open(place(path)?)
        .and_then(|mut f| f.write_all(b)).map(|_| vec![]).map_err(|e| format!("Could not write {path}: {e}"))
}
/// So many bytes from a place on, and how many the file has. Below 0 the place counts from the end.
fn part(path: &str, from: &Value, many: usize) -> Result<(Vec<u8>, u64), String> {
    let bad = |e: std::io::Error| format!("Could not read {path}: {e}");
    let mut f = fs::File::open(place(path)?).map_err(bad)?;
    let all = f.metadata().map_err(bad)?.len();
    let from = from.int() as i64;
    f.seek(SeekFrom::Start(if from < 0 { all.saturating_sub(from.unsigned_abs()) } else { from as u64 })).map_err(bad)?;
    let mut b = vec![];
    f.take(many as u64).read_to_end(&mut b).map_err(bad)?;
    Ok((b, all))
}

// Settings: [section], key = value; a line that starts with ; or # is a remark.

fn section(l: &str) -> Option<&str> { l.trim().strip_prefix('[')?.strip_suffix(']').map(str::trim) }
fn setting(l: &str) -> Option<(&str, &str)> {
    if l.trim_start().starts_with([';', '#', '[']) { return None }
    let (k, v) = l.split_once('=')?;
    let v = v.trim();
    Some((k.trim(), v.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(v)))
}
fn settings(t: &str) -> Vec<(String, String, String)> {
    let mut now = "";
    t.lines().filter_map(|l| {
        if let Some(s) = section(l) { now = s; return None }
        setting(l).map(|(k, v)| (now.into(), k.into(), v.into()))
    }).collect()
}
/// Writes one setting, or takes it out; without a key, the whole section.
/// All other lines, remarks too, stay as they are.
fn config(x: &[Value], new: Option<&str>) -> Done {
    let (path, part, key) = (x[0].str(), x[1].str().trim(), x[2].str().trim());
    if new.is_some() && (key.is_empty() || key.contains(['=', '\n']) || key.starts_with(['[', ';', '#'])) { return Err(format!("“{key}” cannot be the name of a setting.")) }
    if part.contains(['\n', ']']) { return Err(format!("“{part}” cannot be the name of a section.")) }
    if new.is_some_and(|v| v.contains(['\n', '\r'])) { return Err("A setting is one line: it cannot hold a line break.".into()) }
    let line = new.map(|v| if v != v.trim() || (v.len() > 1 && v.starts_with('"') && v.ends_with('"')) { format!("{key} = \"{v}\"") } else { format!("{key} = {v}") });
    let old = if size(path)? > 0 { read(path)? } else { String::new() };
    // `to`: where a new key goes, after the last line of its section.
    let (mut out, mut now, mut to, mut done): (Vec<String>, String, Option<usize>, bool) = (vec![], String::new(), part.is_empty().then_some(0), false);
    for l in old.lines() {
        let head = section(l);
        if let Some(s) = head { now = s.into() }
        let here = now == part;
        if here && new.is_none() && key.is_empty() { continue }
        if here && setting(l).is_some_and(|q| q.0 == key) {
            if let (Some(line), false) = (&line, done) { out.push(line.clone()); to = Some(out.len()) }
            done = true;
            continue;
        }
        out.push(l.into());
        if here && !l.trim().is_empty() { to = Some(out.len()) }
    }
    if let (Some(line), false) = (line, done) {
        match to {
            Some(k) => out.insert(k, line),
            None => {
                if out.last().is_some_and(|l| !l.trim().is_empty()) { out.push(String::new()) }
                out.extend([format!("[{part}]"), line]);
            }
        }
    }
    write(path, &out.iter().map(|l| format!("{l}\n")).collect::<String>(), false).map(|_| vec![])
}

// Binary data

const FORMATS: [(&str, usize); 9] = [("u8", 1), ("i8", 1), ("u16", 2), ("i16", 2), ("u32", 4), ("i32", 4), ("i64", 8), ("f32", 4), ("f64", 8)];
pub fn number(kind: &str, c: &[u8], big: bool) -> f64 {
    let mut b = [0u8; 8];
    for (k, v) in b.iter_mut().zip(c) { *k = *v }
    if big { b[..c.len()].reverse() }
    let u = u64::from_le_bytes(b);
    match kind {
        "i8" => u as i8 as f64, "i16" => u as i16 as f64, "i32" => u as i32 as f64, "i64" => u as i64 as f64,
        "f32" => f32::from_bits(u as u32) as f64, "f64" => f64::from_bits(u),
        _ => u as f64,
    }
}
/// What does not fit becomes the nearest that does.
fn coded(kind: &str, v: f64, big: bool) -> Vec<u8> {
    let r = v.round();
    let mut b = match kind {
        "u8" => vec![r as u8], "i8" => (r as i8).to_le_bytes().to_vec(), "u16" => (r as u16).to_le_bytes().to_vec(), "i16" => (r as i16).to_le_bytes().to_vec(),
        "u32" => (r as u32).to_le_bytes().to_vec(), "i32" => (r as i32).to_le_bytes().to_vec(), "i64" => (r as i64).to_le_bytes().to_vec(),
        "f32" => (v as f32).to_le_bytes().to_vec(), _ => v.to_le_bytes().to_vec(),
    };
    if big { b.reverse() }
    b
}
/// The channels of a WAV file, from −1 to 1, and its rate.
fn wav(b: &[u8]) -> Result<(Vec<Vec<f64>>, f64), String> {
    if b.get(..4) != Some(b"RIFF") || b.get(8..12) != Some(b"WAVE") { return Err("this is no WAV file.".into()) }
    let small = |at: usize, k: usize| b.get(at..at + k).map(|c| number("u32", c, false) as usize).ok_or("the file is cut off.");
    let (mut at, mut form) = (12, None);
    while at + 8 <= b.len() {
        let (name, long, from) = (&b[at..at + 4], small(at + 4, 4)?, at + 8);
        if name == b"fmt " {
            let code = small(from, 2)?;
            form = Some((if code == 0xFFFE { small(from + 24, 2)? } else { code }, small(from + 2, 2)?, small(from + 4, 4)?, small(from + 14, 2)?));
        } else if name == b"data" {
            let (code, two, rate, bits) = form.ok_or("it does not say what is in it.")?;
            let (kind, full) = match (code, bits) {
                (1, 8) => ("u8", 128.0), (1, 16) => ("i16", 32768.0), (1, 24) => ("i24", 8388608.0), (1, 32) => ("i32", 2147483648.0),
                (3, 32) => ("f32", 1.0), (3, 64) => ("f64", 1.0),
                _ => return Err("it is packed in a way that cannot be read (only PCM and float).".into()),
            };
            if two == 0 || rate == 0 { return Err("it has no channels or no rate.".into()) }
            let d = &b[from..b.len().min(from.saturating_add(long))];
            let mut all = vec![Vec::with_capacity(d.len() / (bits / 8) / two); two];
            for (k, c) in d.chunks_exact(bits / 8).enumerate() {
                all[k % two].push(match kind {
                    "u8" => (c[0] as f64 - 128.0) / full,
                    "i24" => (i32::from_le_bytes([0, c[0], c[1], c[2]]) >> 8) as f64 / full,
                    _ => number(kind, c, false) / full,
                });
            }
            return Ok((all, rate as f64));
        }
        at = from.saturating_add(long).saturating_add(long % 2);
    }
    Err("there is no sound in it.".into())
}

pub fn place_of(kind: &str) -> Option<u16> {
    static OF: std::sync::LazyLock<HashMap<&str, u16>> = std::sync::LazyLock::new(|| ALL.iter().enumerate().map(|(k, b)| (b.0, k as u16)).collect());
    OF.get(kind).copied()
}
