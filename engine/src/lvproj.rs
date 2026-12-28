//! LabVIEW projects (.lvproj): lists of VIs and other files in XML. Reading one
//! gives a VIcraft project; writing one also writes the programs as VIs.
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

/// An element: `Item`, `Property`, `Project`, `Library`…
#[derive(Default, Debug)]
pub(crate) struct Part { pub(crate) tag: String, pub(crate) with: Vec<(String, String)>, pub(crate) text: String, pub(crate) kids: Vec<Part> }
impl Part {
    pub(crate) fn get(&self, name: &str) -> &str { self.with.iter().find(|a| a.0 == name).map_or("", |a| &a.1) }
    fn items(&self) -> impl Iterator<Item = &Part> { self.kids.iter().filter(|k| k.tag == "Item") }
    fn property(&self, name: &str) -> &str { self.kids.iter().find(|k| k.tag == "Property" && k.get("Name") == name).map_or("", |k| k.text.trim()) }
}

fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(k) = rest.find('&') {
        out.push_str(&rest[..k]);
        rest = &rest[k..];
        let end = rest.find(';').filter(|e| *e < 10);
        let c = end.and_then(|e| match &rest[1..e] {
            "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''),
            n => n.strip_prefix("#x").map(|h| u32::from_str_radix(h, 16)).or(n.strip_prefix('#').map(str::parse)).and_then(Result::ok).and_then(char::from_u32),
        });
        match (c, end) {
            (Some(c), Some(e)) => { out.push(c); rest = &rest[e + 1..]; }
            _ => { out.push('&'); rest = &rest[1..]; }
        }
    }
    out + rest
}
fn safe(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }

fn parse(text: &str) -> Option<Part> {
    parse_all(text)?.into_iter().find(|k| k.tag == "Project" || k.tag == "Library" || k.tag == "LVClass")
}
/// The elements of an XML text.
pub(crate) fn parse_all(text: &str) -> Option<Vec<Part>> {
    let mut open = vec![Part::default()];
    let mut rest = text;
    while let Some(k) = rest.find('<') {
        open.last_mut()?.text.push_str(&plain(&rest[..k]));
        rest = &rest[k..];
        if rest.starts_with("<!--") { rest = &rest[rest.find("-->")? + 3..]; continue }
        // The end of the tag; a > may stand between quotes.
        let (mut quote, mut end) = (None, None);
        for (k, c) in rest.char_indices() {
            match (quote, c) {
                (None, '"' | '\'') => quote = Some(c),
                (Some(q), c) if c == q => quote = None,
                (None, '>') => { end = Some(k); break }
                _ => {}
            }
        }
        let end = end?;
        let tag = &rest[1..end];
        rest = &rest[end + 1..];
        if tag.starts_with(['?', '!']) { continue }
        if tag.starts_with('/') {
            let done = open.pop()?;
            open.last_mut()?.kids.push(done);
            continue;
        }
        let (tag, single) = tag.strip_suffix('/').map_or((tag, false), |t| (t, true));
        let name = tag.split_whitespace().next()?;
        let mut p = Part { tag: name.into(), ..Default::default() };
        let mut q = &tag[name.len()..];
        while let Some(k) = q.find('=') {
            let (key, value) = (q[..k].trim(), q[k + 1..].trim_start());
            let mark = value.chars().next()?;
            let end = value[1..].find(mark)? + 1;
            p.with.push((key.into(), plain(&value[1..end])));
            q = &value[end + 1..];
        }
        if single { open.last_mut()?.kids.push(p) } else if open.len() < 100 { open.push(p) } else { return None }
    }
    if open.len() != 1 { return None }
    Some(open.pop()?.kids)
}
fn load(p: &Path) -> Option<Part> {
    let bytes = fs::read(p).ok()?;
    parse(String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}'))
}

/// Without `.` and `..`.
fn straight(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => { out.pop(); }
            c => out.push(c),
        }
    }
    out
}
/// Since LabVIEW 8.6 or so a URL starts at the file itself, before at its folder.
/// None for what belongs to LabVIEW: `/<vilib>/…`.
fn place(file: &Path, url: &str) -> Option<PathBuf> {
    if url.is_empty() || url.contains('<') { return None }
    if url.starts_with('/') {
        // A whole path: /C/Folder/x.vi on Windows.
        let b = url.as_bytes();
        return Some(if b.len() > 3 && b[1].is_ascii_alphabetic() && b[2] == b'/' { PathBuf::from(format!("{}:{}", b[1] as char, &url[2..])) } else { PathBuf::from(url) });
    }
    let (new, old) = (straight(&file.join(url)), straight(&file.parent()?.join(url)));
    Some(if !new.exists() && (old.exists() || !url.starts_with("../")) { old } else { new })
}

struct Found { items: Vec<Value>, folders: Vec<String>, notes: Vec<String>, builds: Vec<Value>, tasks: Vec<String> }

fn gather(file: &Path, part: &Part, at: &str, f: &mut Found, deep: usize) {
    let put = |f: &mut Found, p: &Path, at: &str| {
        let p = p.to_string_lossy().into_owned();
        if f.items.iter().any(|i| i["path"] == p.as_str()) { return }
        let mut i = json!({ "path": p });
        if !at.is_empty() { i["in"] = json!(at) }
        f.items.push(i);
    };
    let under = |name: &str| if at.is_empty() { name.to_string() } else { format!("{at} / {name}") };
    for i in part.items() {
        let (name, kind) = (i.get("Name"), i.get("Type"));
        let url = place(file, i.get("URL"));
        match kind {
            "Dependencies" => {}
            "Build" => for b in i.items() {
                if b.get("Type") != "EXE" {
                    f.notes.push(format!("“{}” ({}) cannot be built here.", b.get("Name"), b.get("Type")));
                    continue;
                }
                let count = b.property("SourceCount").parse().unwrap_or(0).min(10_000);
                let first = (0..count).find(|k| b.property(&format!("Source[{k}].sourceInclusion")) == "TopLevel").map(|k| b.property(&format!("Source[{k}].itemID")));
                let Some(vi) = first.and_then(|r| r.rsplit('/').next()).filter(|v| !v.is_empty()) else { continue };
                let v: Vec<&str> = ["major", "minor", "patch"].iter().map(|k| b.property(&format!("Bld_version.{k}"))).map(|v| if v.is_empty() { "0" } else { v }).collect();
                f.builds.push(json!({ "name": b.get("Name"), "version": if v == ["0", "0", "0"] { "1.0.0".into() } else { v.join(".") }, "vi": vi }));
            },
            "Library" | "LVClass" => {
                let Some(p) = url else { continue };
                let name = under(name);
                f.folders.push(name.clone());
                match load(&p) {
                    Some(l) if deep < 8 => gather(&p, &l, &name, f, deep + 1),
                    _ => put(f, &p, &name),
                }
            }
            "Variable" => f.notes.push(format!("The shared variable “{name}” has no counterpart here.")),
            "NI-DAQmx Task" => f.tasks.push(name.into()),
            "Folder" | "My Computer" => {
                // A computer has no folder of its own; another machine than this one does.
                let at = if kind == "Folder" { under(name) } else { at.to_string() };
                if kind == "Folder" { f.folders.push(at.clone()) }
                if let Some(p) = url {
                    // A folder that follows the disk.
                    let mut l = vec![];
                    crate::project::gather(&p, 0, &mut l);
                    l.sort();
                    l.iter().for_each(|q| put(f, Path::new(q), &at));
                }
                if deep < 40 { gather(file, i, &at, f, deep + 1) }
            }
            _ => match url {
                Some(p) => put(f, &p, at),
                // Another computer, such as a CompactRIO, with VIs of its own.
                None if deep < 40 && i.items().next().is_some() => {
                    let at = under(name);
                    f.folders.push(at.clone());
                    gather(file, i, &at, f, deep + 1);
                }
                None => {}
            }
        }
    }
}

/// As a VIcraft project, with whole paths and `notes`.
pub fn read(path: &Path) -> Result<Value, String> {
    if !path.is_file() { return Err(format!("{} is not there.", path.display())) }
    let root = load(path).filter(|p| p.tag == "Project").ok_or_else(|| format!("{} is not a LabVIEW project, or it is damaged.", path.display()))?;
    let mut f = Found { items: vec![], folders: vec![], notes: vec![], builds: vec![], tasks: vec![] };
    gather(path, &root, "", &mut f, 0);
    if !f.tasks.is_empty() { f.notes.push(format!("DAQmx tasks stay in LabVIEW: {}.", f.tasks.join(", "))) }
    let mut seen = std::collections::HashSet::new();
    f.folders.retain(|q| seen.insert(q.clone()));
    let mut seen = std::collections::HashSet::new();
    f.notes.retain(|q| seen.insert(q.clone()));
    let builds: Vec<Value> = f.builds.iter().filter_map(|b| {
        let end = |p: &Value| Path::new(p.as_str().unwrap()).file_name().is_some_and(|n| n == b["vi"].as_str().unwrap());
        let program = f.items.iter().find(|i| end(&i["path"]))?;
        let to = path.parent()?.join("Applications");
        Some(json!({ "name": b["name"], "version": b["version"], "theme": "", "run": true, "bar": true, "quit": false, "to": to, "program": program["path"] }))
    }).collect();
    Ok(json!({ "format": "vicraft-project", "version": 1, "name": path.file_stem().unwrap_or_default().to_string_lossy(), "items": f.items, "folders": f.folders, "builds": builds, "notes": f.notes }))
}

/// How LabVIEW writes the way from the project file to another.
fn url(project: &Path, to: &Path) -> String {
    let (from, to) = (straight(project), straight(to));
    let (a, b): (Vec<_>, Vec<_>) = (from.components().collect(), to.components().collect());
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if same == 0 {
        // Another disk.
        return format!("/{}", to.to_string_lossy().replace('\\', "/").replacen(':', "", 1));
    }
    let mut out = "../".repeat(a.len() - same);
    out += &b[same..].iter().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
    out
}

/// Writes `items` (whole path, `in`) as the project `path`. VIcraft programs
/// become VIs beside it. Nothing that is there is replaced.
pub fn write(path: &Path, items: &[Value], builds: usize) -> Result<Value, String> {
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lvproj")) { return Err("LabVIEW projects end in .lvproj.".into()) }
    if path.exists() { return Err(format!("{} is there already. It was left as it is: choose another name.", path.display())) }
    let home = path.parent().ok_or("There is no such folder.")?;
    let mut notes = vec![];
    // The tree of folders: name, files, folders.
    #[derive(Default)]
    struct Folder { files: Vec<String>, folders: Vec<(String, Folder)> }
    let mut top = Folder::default();
    let mut used = std::collections::HashSet::new();
    for i in items {
        let p = PathBuf::from(i["path"].as_str().ok_or("An item has no path.")?);
        let end = p.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let mut there = p.clone();
        if end == "vicraft" || end == "klab" {
            let stem = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let program: Value = match fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string())) {
                Ok(v) => v,
                Err(e) => { notes.push(format!("{name} was left out: {e}")); continue }
            };
            // LabVIEW keeps only one VI of a name in memory, and nothing is replaced.
            let to = (1..1000).map(|k| home.join(if k == 1 { format!("{stem}.vi") } else { format!("{stem} {k}.vi") })).find(|q| !q.exists()).ok_or("There are too many VIs of one name.")?;
            match crate::vi_write::save(&program, &to, true) {
                Ok(r) => notes.extend(r["notes"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|n| format!("{stem}: {n}"))),
                Err(e) => { notes.push(format!("{name} was left out: {e}")); continue }
            }
            there = to;
        } else if !p.is_file() {
            notes.push(format!("{name} was not found, and is in the project all the same."));
        }
        let name = there.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let kind = match there.extension().unwrap_or_default().to_string_lossy().to_lowercase().as_str() { "vi" | "ctl" | "vit" => "VI", "lvlib" => "Library", "lvclass" => "LVClass", _ => "Document" };
        if !used.insert(there.clone()) { continue }
        let mut f = &mut top;
        for part in i["in"].as_str().unwrap_or("").split(" / ").filter(|s| !s.is_empty()) {
            let k = f.folders.iter().position(|q| q.0 == part).unwrap_or_else(|| { f.folders.push((part.into(), Folder::default())); f.folders.len() - 1 });
            f = &mut f.folders[k].1;
        }
        f.files.push(format!("<Item Name=\"{}\" Type=\"{kind}\" URL=\"{}\"/>", safe(&name), safe(&url(path, &there))));
    }
    if builds > 0 { notes.push("Applications to build are not in it: set them up in LabVIEW under Build Specifications.".into()) }
    fn show(f: &Folder, deep: usize, out: &mut String) {
        let tabs = "\t".repeat(deep);
        for (name, q) in &f.folders {
            *out += &format!("{tabs}<Item Name=\"{}\" Type=\"Folder\">\r\n", safe(name));
            show(q, deep + 1, out);
            *out += &format!("{tabs}</Item>\r\n");
        }
        for l in &f.files { *out += &format!("{tabs}{l}\r\n") }
    }
    let mut text = String::from("<?xml version='1.0' encoding='UTF-8'?>\r\n<Project Type=\"Project\" LVVersion=\"21008000\">\r\n\t<Item Name=\"My Computer\" Type=\"My Computer\">\r\n");
    for (name, kind, value) in [("server.app.propertiesEnabled", "Bool", "true"), ("server.control.propertiesEnabled", "Bool", "true"), ("server.tcp.enabled", "Bool", "false"), ("server.tcp.port", "Int", "0"), ("server.tcp.serviceName", "Str", "My Computer/VI Server"), ("server.tcp.serviceName.default", "Str", "My Computer/VI Server"), ("server.vi.callsEnabled", "Bool", "true"), ("server.vi.propertiesEnabled", "Bool", "true"), ("specify.custom.address", "Bool", "false")] {
        text += &format!("\t\t<Property Name=\"{name}\" Type=\"{kind}\">{value}</Property>\r\n");
    }
    show(&top, 2, &mut text);
    text += "\t\t<Item Name=\"Dependencies\" Type=\"Dependencies\"/>\r\n\t\t<Item Name=\"Build Specifications\" Type=\"Build\"/>\r\n\t</Item>\r\n</Project>\r\n";
    fs::write(path, text).map_err(|e| format!("Could not save {}: {e}", path.display()))?;
    Ok(json!({ "path": path, "notes": notes }))
}
