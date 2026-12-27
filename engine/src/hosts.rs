//! Connects VIcraft to an AI program on this computer, so that a tick is
//! enough: VIcraft writes its own entry among that program's MCP servers.
//! Such a file belongs to the other program: one that cannot be read is left
//! alone, a copy is kept before the first change, the new file takes the old
//! one's place in one step, and no entry but VIcraft's is touched.
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const NAME: &str = "vicraft";

/// Where things are on this computer.
pub struct Place {
    pub home: PathBuf,
    /// Where programs keep their settings: Application Support, AppData\Roaming or .config.
    pub data: PathBuf,
    /// This program, as the AI is to start it.
    pub exe: String,
    /// Claude Code's own command, if not the one found.
    pub claude: Option<PathBuf>,
}
impl Place {
    pub fn here() -> Result<Place, String> {
        let home = PathBuf::from(std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).ok_or("The home folder is not known.")?);
        let data = if cfg!(target_os = "macos") { home.join("Library/Application Support") }
            else if cfg!(windows) { std::env::var_os("APPDATA").map_or_else(|| home.join("AppData/Roaming"), PathBuf::from) }
            else { home.join(".config") };
        let exe = std::env::current_exe().map_err(|e| e.to_string())?.to_string_lossy().into_owned();
        Ok(Place { home, data, exe, claude: None })
    }
    /// Where Claude Code may be: a program started from the Dock knows few folders.
    fn folders(&self) -> Vec<PathBuf> {
        let mut l: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
        l.extend([".local/bin", ".claude/local", ".npm-global/bin", ".bun/bin", "AppData/Roaming/npm"].map(|d| self.home.join(d)));
        l.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
        l
    }
    fn claude(&self) -> Option<PathBuf> {
        if let Some(c) = &self.claude { return c.is_file().then(|| c.clone()); }
        let names: &[&str] = if cfg!(windows) { &["claude.exe", "claude.cmd"] } else { &["claude"] };
        self.folders().into_iter().flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| p.is_file())
    }
    fn code_file(&self) -> PathBuf { self.home.join(".claude.json") }
}

/// How a program keeps its MCP servers.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// A JSON file with the servers under this name.
    Json(&'static str),
    /// Codex: a TOML file with a part `[mcp_servers.<name>]`.
    Toml,
    /// Claude Code: through its own command.
    Claude,
}
struct Host { key: &'static str, label: &'static str, kind: Kind, file: PathBuf, after: &'static str }

fn hosts(p: &Place) -> Vec<Host> {
    let again = "Quit that program and open it again: VIcraft is then among its tools.";
    let h = |key, label, kind, file, after| Host { key, label, kind, file, after };
    vec![
        h("desktop", "Claude Desktop", Kind::Json("mcpServers"), p.data.join("Claude/claude_desktop_config.json"), again),
        h("code", "Claude Code", Kind::Claude, p.code_file(), "A new session of Claude Code has VIcraft among its tools."),
        h("codex", "ChatGPT Codex (OpenAI)", Kind::Toml, p.home.join(".codex/config.toml"), "A new session of Codex has VIcraft among its tools."),
        h("gemini", "Gemini CLI (Google)", Kind::Json("mcpServers"), p.home.join(".gemini/settings.json"), "A new session of Gemini CLI has VIcraft among its tools."),
        h("cursor", "Cursor", Kind::Json("mcpServers"), p.home.join(".cursor/mcp.json"), again),
        h("windsurf", "Windsurf", Kind::Json("mcpServers"), p.home.join(".codeium/windsurf/mcp_config.json"), again),
        h("vscode", "VS Code (Copilot)", Kind::Json("servers"), p.data.join("Code/User/mcp.json"), again),
        h("lmstudio", "LM Studio", Kind::Json("mcpServers"), p.home.join(".lmstudio/mcp.json"), again),
    ]
}

fn ours(e: &Value, p: &Place) -> bool { *e.get("command").unwrap_or(&Value::Null) == p.exe && e.get("args") == Some(&json!(["--mcp"])) }
/// What a JSON file says of VIcraft: "off", "on", or "elsewhere" if it names another copy.
fn said(file: &Path, shape: &str, p: &Place) -> &'static str {
    let Some(doc) = std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return "off" };
    match doc.get(shape).and_then(|s| s.get(NAME)) { None => "off", Some(e) if ours(e, p) => "on", Some(_) => "elsewhere" }
}
/// The lines of VIcraft's part of a TOML file: from its heading to the next one.
fn toml_part(text: &str) -> Option<(usize, usize)> {
    let lines: Vec<&str> = text.lines().collect();
    let at = lines.iter().position(|l| l.trim() == format!("[mcp_servers.{NAME}]"))?;
    let end = lines[at + 1..].iter().position(|l| l.trim_start().starts_with('[')).map_or(lines.len(), |k| at + 1 + k);
    Some((at, end))
}
fn toml_text(p: &Place) -> String { format!("[mcp_servers.{NAME}]\ncommand = {}\nargs = [\"--mcp\"]\n", Value::from(p.exe.clone())) }
fn state(h: &Host, p: &Place) -> &'static str {
    match h.kind {
        Kind::Claude => if p.claude().is_some() { said(&h.file, "mcpServers", p) } else { "absent" },
        _ if !h.file.parent().is_some_and(Path::is_dir) => "absent",
        Kind::Json(shape) => said(&h.file, shape, p),
        Kind::Toml => {
            let text = std::fs::read_to_string(&h.file).unwrap_or_default();
            match toml_part(&text) {
                None => "off",
                Some((a, b)) => if text.lines().skip(a).take(b - a).any(|l| l.trim() == format!("command = {}", Value::from(p.exe.clone()))) { "on" } else { "elsewhere" },
            }
        }
    }
}

/// The AI programs VIcraft can connect itself to: `state` is "absent" (not on
/// this computer), "off", "on" or "elsewhere".
pub fn list(p: &Place) -> Value {
    Value::Array(hosts(p).iter().map(|h| json!({ "key": h.key, "label": h.label, "state": state(h, p), "after": h.after })).collect())
}

fn write_whole(file: &Path, text: &str) -> Result<(), String> {
    let bad = |e: std::io::Error| format!("Could not write {}: {e}", file.display());
    let beside = PathBuf::from(format!("{}.vicraft-new", file.display()));
    std::fs::write(&beside, text).map_err(bad)?;
    std::fs::rename(&beside, file).map_err(|e| { let _ = std::fs::remove_file(&beside); bad(e) })
}
/// As it was before VIcraft first changed it.
fn keep_copy(file: &Path) -> Result<(), String> {
    let copy = PathBuf::from(format!("{}.before-vicraft", file.display()));
    if file.exists() && !copy.exists() { std::fs::copy(file, &copy).map_err(|e| format!("Could not keep a copy of {}: {e}", file.display()))?; }
    Ok(())
}
fn read(file: &Path) -> Result<String, String> {
    match std::fs::read_to_string(file) { Ok(t) => Ok(t), Err(_) if !file.exists() => Ok(String::new()), Err(e) => Err(format!("Could not read {}: {e}", file.display())) }
}

fn in_json(p: &Place, file: &Path, shape: &str, on: bool) -> Result<(), String> {
    let odd = || format!("{} is not as expected, so it was left as it is.", file.display());
    let text = read(file)?;
    let mut doc: Map<String, Value> = if text.trim().is_empty() { Map::new() } else { serde_json::from_str(&text).map_err(|_| odd())? };
    if on {
        let mut entry = json!({ "command": p.exe, "args": ["--mcp"] });
        if shape == "servers" { entry["type"] = "stdio".into(); }
        doc.entry(shape).or_insert_with(|| json!({})).as_object_mut().ok_or_else(odd)?.insert(NAME.into(), entry);
    } else {
        match doc.get_mut(shape).and_then(Value::as_object_mut) { Some(s) if s.contains_key(NAME) => { s.remove(NAME); } _ => return Ok(()) }
    }
    keep_copy(file)?;
    write_whole(file, &(serde_json::to_string_pretty(&Value::Object(doc)).map_err(|e| e.to_string())? + "\n"))
}

fn in_toml(p: &Place, file: &Path, on: bool) -> Result<(), String> {
    let text = read(file)?;
    let mut lines: Vec<&str> = text.lines().collect();
    let had = toml_part(&text);
    if let Some((a, b)) = had { lines.drain(a..b); }
    if !on && had.is_none() { return Ok(()); }
    let mut out = lines.join("\n");
    while out.ends_with("\n\n") { out.pop(); }
    if !out.is_empty() && !out.ends_with('\n') { out.push('\n'); }
    if on { if !out.is_empty() { out.push('\n'); } out.push_str(&toml_text(p)); }
    keep_copy(file)?;
    write_whole(file, &out)
}

/// Claude Code keeps much else in its file and writes it all the time: its own command changes it.
fn code(p: &Place, on: bool) -> Result<(), String> {
    let claude = p.claude().ok_or("Claude Code was not found on this computer.")?;
    let run = |args: &[&str]| -> Result<(bool, String), String> {
        let mut c = Command::new(&claude);
        let path = std::env::join_paths(p.folders()).map_err(|e| e.to_string())?;
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
        let o = c.args(args).env("PATH", path).stdin(std::process::Stdio::null()).output().map_err(|e| format!("Claude Code could not be started: {e}"))?;
        Ok((o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)).trim().to_string()))
    };
    // It refuses a name that is there already: the old entry goes first.
    let gone = run(&["mcp", "remove", "--scope", "user", NAME])?;
    if !on { return if gone.0 || said(&p.code_file(), "mcpServers", p) == "off" { Ok(()) } else { Err(format!("Claude Code said: {}", gone.1)) }; }
    let (ok, text) = run(&["mcp", "add", "--scope", "user", NAME, "--", &p.exe, "--mcp"])?;
    if ok { Ok(()) } else { Err(format!("Claude Code said: {text}")) }
}

/// Connects (`on`) or disconnects one of them; gives the list as it then is.
pub fn connect(p: &Place, key: &str, on: bool) -> Result<Value, String> {
    let all = hosts(p);
    let h = all.iter().find(|h| h.key == key).ok_or_else(|| format!("Not known: {key}"))?;
    match h.kind { Kind::Json(shape) => in_json(p, &h.file, shape, on)?, Kind::Toml => in_toml(p, &h.file, on)?, Kind::Claude => code(p, on)? }
    Ok(list(p))
}
