//! Excel workbooks (.xlsx): a zip of XML files. Only read. A "workbook" on a
//! wire is the file's path, with the number of the chosen sheet after it.
use crate::lvproj::{Part, parse_all};
use crate::value::Value;

const MARK: char = '\u{1e}';
/// The path and the sheet of a workbook's wire; a plain path means the first sheet.
pub fn split(w: &str) -> (&str, usize) {
    w.split_once(MARK).map_or((w, 0), |(p, k)| (p, k.parse().unwrap_or(0)))
}
pub fn join(path: &str, sheet: usize) -> String {
    format!("{path}{MARK}{sheet}")
}

fn le(b: &[u8], at: usize, n: usize) -> Option<usize> {
    Some(b.get(at..at + n)?.iter().rev().fold(0usize, |v, &c| (v << 8) | c as usize))
}
/// One file of a zip.
fn entry(z: &[u8], name: &str) -> Option<Vec<u8>> {
    let end = (0..=z.len().checked_sub(22)?).rev().find(|&k| z[k..k + 4] == [0x50, 0x4b, 5, 6])?;
    let (count, mut at) = (le(z, end + 10, 2)?, le(z, end + 16, 4)?);
    for _ in 0..count {
        if z.get(at..at + 4)? != [0x50, 0x4b, 1, 2] { return None }
        let (method, packed, n, extra, note, local) = (le(z, at + 10, 2)?, le(z, at + 20, 4)?, le(z, at + 28, 2)?, le(z, at + 30, 2)?, le(z, at + 32, 2)?, le(z, at + 42, 4)?);
        let found = String::from_utf8_lossy(z.get(at + 46..at + 46 + n)?).replace('\\', "/");
        if found.trim_start_matches('/').eq_ignore_ascii_case(name.trim_start_matches('/')) {
            let from = local + 30 + le(z, local + 26, 2)? + le(z, local + 28, 2)?;
            let data = z.get(from..from + packed)?;
            return match method { 0 => Some(data.to_vec()), 8 => miniz_oxide::inflate::decompress_to_vec(data).ok(), _ => None };
        }
        at += 46 + n + extra + note;
    }
    None
}
fn xml(z: &[u8], name: &str) -> Option<Vec<Part>> {
    let b = entry(z, name)?;
    parse_all(String::from_utf8_lossy(&b).trim_start_matches('\u{feff}'))
}
/// A tag without its namespace.
fn tag(p: &Part) -> &str { p.tag.rsplit(':').next().unwrap_or("") }
fn find<'a>(all: &'a [Part], name: &str) -> Option<&'a Part> { all.iter().find(|p| tag(p) == name) }
fn kids<'a>(p: &'a Part, name: &'a str) -> impl Iterator<Item = &'a Part> { p.kids.iter().filter(move |k| tag(k) == name) }
/// The text of a string: its runs together, without how it is read aloud.
fn said(p: &Part) -> String {
    let mut s = String::new();
    for k in &p.kids {
        match tag(k) { "t" => s.push_str(&k.text), "r" => s.push_str(&said(k)), _ => {} }
    }
    s
}

pub struct Book { z: Vec<u8>, pub sheets: Vec<(String, String)>, words: Vec<String> }

pub fn open(path: &str) -> Result<Book, String> {
    let z = crate::file::bytes(path)?;
    let bad = || format!("{path} is not an Excel workbook (.xlsx). An older .xls file has to be saved as .xlsx first.");
    let book = xml(&z, "xl/workbook.xml").ok_or_else(bad)?;
    let links = xml(&z, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let links: Vec<(&str, &str)> = find(&links, "Relationships").map(|r| kids(r, "Relationship").map(|k| (k.get("Id"), k.get("Target"))).collect()).unwrap_or_default();
    let list = find(&book, "workbook").and_then(|w| kids(w, "sheets").next()).ok_or_else(bad)?;
    let sheets = kids(list, "sheet").enumerate().map(|(k, s)| {
        let id = s.with.iter().find(|a| a.0.rsplit(':').next() == Some("id")).map_or("", |a| a.1.as_str());
        let to = links.iter().find(|l| l.0 == id).map_or_else(|| format!("worksheets/sheet{}.xml", k + 1), |l| l.1.to_string());
        (s.get("name").to_string(), if let Some(whole) = to.strip_prefix('/') { whole.to_string() } else { format!("xl/{to}") })
    }).collect();
    let words = xml(&z, "xl/sharedStrings.xml").and_then(|x| find(&x, "sst").map(|s| kids(s, "si").map(said).collect())).unwrap_or_default();
    Ok(Book { z, sheets, words })
}
/// Column and row of "BC12", from nought.
fn spot(r: &str) -> Option<(usize, usize)> {
    let letters = r.bytes().take_while(u8::is_ascii_alphabetic).count();
    let col = r[..letters].bytes().fold(0usize, |v, c| v * 26 + (c.to_ascii_uppercase() - b'A') as usize + 1);
    Some((col.checked_sub(1)?, r[letters..].parse::<usize>().ok()?.checked_sub(1)?))
}
impl Book {
    /// Every cell of a sheet as text, from A1 to the last one used.
    pub fn cells(&self, sheet: usize) -> Result<Vec<Vec<String>>, String> {
        let (name, file) = self.sheets.get(sheet).ok_or_else(|| format!("The workbook has {} sheets; there is no sheet {sheet} (the first is 0).", self.sheets.len()))?;
        let x = xml(&self.z, file).ok_or_else(|| format!("The sheet “{name}” could not be read."))?;
        let mut rows: Vec<Vec<String>> = vec![];
        let data = find(&x, "worksheet").and_then(|w| kids(w, "sheetData").next());
        for (j, row) in data.iter().flat_map(|d| kids(d, "row")).enumerate() {
            let at = row.get("r").parse::<usize>().ok().and_then(|r| r.checked_sub(1)).unwrap_or(j).min(1_048_575);
            for (k, c) in kids(row, "c").enumerate() {
                let (col, at) = spot(c.get("r")).unwrap_or((k, at));
                let v = kids(c, "v").next().map_or("", |v| v.text.as_str());
                let text = match c.get("t") {
                    "s" => v.trim().parse::<usize>().ok().and_then(|k| self.words.get(k)).cloned().unwrap_or_default(),
                    "inlineStr" => kids(c, "is").next().map(said).unwrap_or_default(),
                    "b" => if v.trim() == "1" { "TRUE".into() } else { "FALSE".into() },
                    _ => v.to_string(),
                };
                if text.is_empty() || col > 16_383 { continue }
                if rows.len() <= at { rows.resize(at + 1, vec![]) }
                if rows[at].len() <= col { rows[at].resize(col + 1, String::new()) }
                rows[at][col] = text;
            }
        }
        let wide = rows.iter().map(Vec::len).max().unwrap_or(0);
        rows.iter_mut().for_each(|r| r.resize(wide, String::new()));
        Ok(rows)
    }
}
pub fn table(rows: Vec<Vec<String>>) -> Value {
    Value::List(std::sync::Arc::new(rows.into_iter().map(|r| Value::List(std::sync::Arc::new(r.into_iter().map(Value::text).collect()))).collect()))
}
