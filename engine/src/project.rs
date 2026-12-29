//! Projects: a file that lists programs, data and how to build applications.
//! And building one: a copy of this very program with yours inside, which then
//! shows only its front panel.
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The name of the file that makes a copy of VIcraft an application of its own.
pub const INSIDE: &str = "vicraft-app.json";
const PROGRAMS: [&str; 3] = ["vicraft", "klab", "vi"];
const DATA: [&str; 13] = ["csv", "txt", "tsv", "dat", "vms", "vamas", "tdms", "ini", "json", "wav", "bin", "md", "pdf"];

fn ending(p: &Path) -> String { p.extension().map_or(String::new(), |e| e.to_string_lossy().to_lowercase()) }
fn whole(v: &Value) -> Result<PathBuf, String> { crate::file::place(v.as_str().ok_or("There is no path.")?) }
fn said<T>(r: std::io::Result<T>, what: &str, p: &Path) -> Result<T, String> { r.map_err(|e| format!("Could not {what} {}: {e}", p.display())) }

pub fn call(op: &str, a: &Value) -> Result<Value, String> {
    match op {
        "project_read" => {
            let p = whole(&a["path"])?;
            if ending(&p) == "lvproj" { return crate::lvproj::read(&p) }
            if ending(&p) == "llb" { return crate::llb::read(&p) }
            let text = said(fs::read_to_string(&p), "open", &p)?;
            let v: Value = serde_json::from_str(&text).map_err(|_| format!("{} is not a VIcraft project.", p.display()))?;
            if v["format"] != "vicraft-project" { return Err(format!("{} is not a VIcraft project.", p.display())) }
            Ok(v)
        }
        "project_write" => {
            let p = whole(&a["path"])?;
            if ending(&p) != "vicraftproj" { return Err("Projects end in .vicraftproj.".into()) }
            replace(&p, &serde_json::to_string_pretty(&a["project"]).map_err(|e| e.to_string())?).map(|_| Value::Null)
        }
        // For LabVIEW: `items` with whole paths, `builds` how many there are.
        "project_labview" => crate::lvproj::write(&whole(&a["path"])?, a["items"].as_array().ok_or("There are no items.")?, a["builds"].as_u64().unwrap_or(0) as usize),
        // A new program in the project; never over another one.
        "project_new" => {
            let p = whole(&a["path"])?;
            if ending(&p) != "vicraft" { return Err("VIcraft programs end in .vicraft.".into()) }
            if p.exists() { return Err(format!("There is a file {} already.", p.display())) }
            replace(&p, a["text"].as_str().ok_or("There is no program.")?).map(|_| Value::Null)
        }
        "project_look" => Ok(a["paths"].as_array().into_iter().flatten().map(|p| look(p.as_str().unwrap_or(""))).collect()),
        "project_folder" => {
            let mut found = vec![];
            gather(&whole(&a["path"])?, 0, &mut found);
            found.sort_by_key(|p| p.to_lowercase());
            Ok(json!(found))
        }
        // Where it lies, in the Finder or its like.
        "project_reveal" => {
            let p = whole(&a["path"])?;
            if !p.exists() { return Err(format!("{} is not there.", p.display())) }
            let r = if cfg!(target_os = "macos") { Command::new("/usr/bin/open").arg("-R").arg(&p).spawn() } else if cfg!(windows) { Command::new("explorer").arg("/select,").arg(&p).spawn() } else { Command::new("xdg-open").arg(p.parent().unwrap_or(&p)).spawn() };
            said(r, "show", &p).map(|_| Value::Null)
        }
        "build_app" => build(&std::env::current_exe().map_err(|e| e.to_string())?, a),
        _ => Err(format!("Unknown request: {op}")),
    }
}

/// Beside it first, so that a failure cannot spoil the old file.
fn replace(p: &Path, text: &str) -> Result<(), String> {
    let new = p.with_extension("vicraft-new");
    said(fs::write(&new, text).and_then(|_| fs::rename(&new, p)), "save", p)
}

/// Whether a file is there, and for a program its sub-VIs and the files it names.
fn look(path: &str) -> Value {
    let p = Path::new(path);
    let there = p.is_file();
    let mut out = json!({ "path": path, "there": there, "subs": [], "files": [] });
    if !there || !["vicraft", "klab"].contains(&ending(p).as_str()) { return out }
    let Some(v) = fs::read_to_string(p).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return out };
    let subs = v["subs"].as_object();
    out["subs"] = subs.into_iter().flatten().map(|(_, s)| s["name"].clone()).collect();
    let nodes = v["nodes"].as_array().into_iter().flatten().chain(subs.into_iter().flatten().flat_map(|(_, s)| s["nodes"].as_array().into_iter().flatten()));
    let mut files: Vec<String> = nodes.filter(|n| n["kind"] == "str_control" || n["kind"] == "str_const").filter_map(|n| n["props"]["value"].as_str())
        .filter(|t| t.len() < 1000 && !t.contains('\n') && crate::file::place(t).is_ok_and(|p| DATA.contains(&ending(&p).as_str()))).map(str::to_string).collect();
    files.sort();
    files.dedup();
    out["files"] = json!(files);
    out
}

pub fn gather(dir: &Path, deep: usize, found: &mut Vec<String>) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let (p, hidden) = (e.path(), e.file_name().to_string_lossy().starts_with('.'));
        if hidden || found.len() >= 1000 { continue }
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            if deep < 6 { gather(&p, deep + 1, found) }
        } else if PROGRAMS.contains(&ending(&p).as_str()) || DATA.contains(&ending(&p).as_str()) {
            found.push(p.to_string_lossy().into_owned());
        }
    }
}

/// What makes this copy of VIcraft an application of its own, if anything does.
pub fn inside(exe: &Path) -> Option<Value> {
    let beside = exe.parent()?;
    let bundled = beside.parent().map(|c| c.join("Resources").join(INSIDE));
    let text = bundled.into_iter().chain([beside.join(INSIDE)]).find_map(|p| fs::read_to_string(p).ok())?;
    serde_json::from_str(&text).ok()
}

/// A copy of the program `exe` with `a.program` in it, in the folder `a.to`.
/// `a.app`: name, version, theme, run, bar, quit. Gives where it is.
pub fn build(exe: &Path, a: &Value) -> Result<Value, String> {
    let app = &a["app"];
    let name = app["name"].as_str().unwrap_or("").trim();
    if name.is_empty() || name.len() > 100 || name.starts_with('.') || name.ends_with('.') || name.contains(|c: char| c.is_control() || "/\\:*?\"<>|".contains(c)) {
        return Err(format!("“{name}” cannot be the name of an application. Use letters, digits, spaces and dashes."));
    }
    let version = app["version"].as_str().unwrap_or("1.0.0");
    if version.is_empty() || !version.split('.').all(|p| !p.is_empty() && p.len() < 6 && p.bytes().all(|b| b.is_ascii_digit())) || version.split('.').count() > 3 {
        return Err(format!("“{version}” is no version. Write it as 1.0.0."));
    }
    let program: Value = serde_json::from_str(a["program"].as_str().unwrap_or("")).map_err(|_| "The program could not be read.")?;
    let bad = crate::compile::check(&serde_json::from_value(program.clone()).map_err(|e| format!("The program could not be read: {e}"))?).1;
    if let Some(p) = bad.problems.first() { return Err(format!("The program cannot run yet: {}", p.message)) }
    let to = whole(&a["to"])?;
    said(fs::create_dir_all(&to), "make the folder", &to)?;
    // The bundle this runs from: VIcraft.app/Contents/MacOS/vicraft.
    let bundle = exe.ancestors().nth(3).filter(|p| ending(p) == "app" && p.join("Contents/Info.plist").is_file());
    if cfg!(target_os = "macos") && bundle.is_none() { return Err("Only the installed VIcraft can build an application.".into()) }
    let end = to.join(if bundle.is_some() { format!("{name}.app") } else { name.to_string() });
    // Only what was built here before is replaced.
    let ours = |p: &Path| p.join("Contents/Resources").join(INSIDE).is_file() || p.join(INSIDE).is_file();
    if end.exists() {
        if !ours(&end) { return Err(format!("{} is there already, and VIcraft did not build it. Choose another name or folder.", end.display())) }
        if a["replace"] != true { return Ok(json!({ "there": end })) }
    }
    let new = to.join(format!(".{name}.new"));
    if new.exists() { said(fs::remove_dir_all(&new), "tidy up", &new)? }
    let mut card = app.clone();
    card["program"] = program;
    // Each application has settings of its own, so an identity of its own.
    let word: String = name.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_lowercase();
    let id = format!("app.vicraft.{word}-{}", crate::md5::md5(name.as_bytes()).iter().take(4).map(|b| format!("{b:02x}")).collect::<String>());
    card["id"] = json!(id);
    let made = fill(&new, exe, bundle, name, version, &id, &card.to_string());
    if let Err(e) = made {
        let _ = fs::remove_dir_all(&new);
        return Err(e);
    }
    if end.exists() { said(fs::remove_dir_all(&end), "replace", &end)? }
    said(fs::rename(&new, &end), "finish", &end)?;
    Ok(json!({ "path": end }))
}

fn fill(new: &Path, exe: &Path, bundle: Option<&Path>, name: &str, version: &str, id: &str, card: &str) -> Result<(), String> {
    let Some(from) = bundle else {
        said(fs::create_dir_all(new), "make", new)?;
        said(fs::copy(exe, new.join(format!("{name}{}", std::env::consts::EXE_SUFFIX))), "copy", exe)?;
        return said(fs::write(new.join(INSIDE), card), "write", new);
    };
    let inner = new.join("Contents");
    said(fs::create_dir_all(inner.join("MacOS")).and_then(|_| fs::create_dir_all(inner.join("Resources"))), "make", new)?;
    said(fs::copy(exe, inner.join("MacOS").join(name)), "copy", exe)?;
    said(fs::copy(from.join("Contents/Resources/icon.icns"), inner.join("Resources/icon.icns")), "copy the icon to", new)?;
    said(fs::write(inner.join("Resources").join(INSIDE), card), "write", new)?;
    let safe = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let plist = [("CFBundleDevelopmentRegion", "English"), ("CFBundleDisplayName", name), ("CFBundleName", name), ("CFBundleExecutable", name), ("CFBundleIconFile", "icon.icns"), ("CFBundleIdentifier", id),
        ("CFBundleInfoDictionaryVersion", "6.0"), ("CFBundlePackageType", "APPL"), ("CFBundleShortVersionString", version), ("CFBundleVersion", version), ("LSMinimumSystemVersion", "10.13"), ("NSCameraUsageDescription", "This program shows pictures of the camera.")]
        .iter().map(|(k, v)| format!("  <key>{k}</key><string>{}</string>\n", safe(v))).collect::<String>();
    said(fs::write(inner.join("Info.plist"), format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n{plist}  <key>NSHighResolutionCapable</key><true/>\n</dict></plist>\n")), "write", new)?;
    // Without a signature of its own macOS does not start it.
    let r = Command::new("/usr/bin/codesign").args(["--force", "--sign", "-"]).arg(new).output().map_err(|e| format!("Could not sign the application: {e}"))?;
    if r.status.success() { Ok(()) } else { Err(format!("Could not sign the application: {}", String::from_utf8_lossy(&r.stderr).trim())) }
}
