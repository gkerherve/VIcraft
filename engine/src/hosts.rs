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
    /// Claude Desktop's file of settings.
    pub desktop: PathBuf,
    /// This program, as the AI is to start it.
    pub exe: String,
    /// Claude Code's own command, if not the one found.
    pub claude: Option<PathBuf>,
}
impl Place {
    pub fn here() -> Result<Place, String> {
        let home = PathBuf::from(std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).ok_or("The home folder is not known.")?);
        let desktop = if cfg!(target_os = "macos") { home.join("Library/Application Support/Claude") }
            else if cfg!(windows) { std::env::var_os("APPDATA").map_or_else(|| home.join("AppData/Roaming"), PathBuf::from).join("Claude") }
            else { home.join(".config/Claude") }.join("claude_desktop_config.json");
        let exe = std::env::current_exe().map_err(|e| e.to_string())?.to_string_lossy().into_owned();
        Ok(Place { home, desktop, exe, claude: None })
    }
    fn entry(&self) -> Value { json!({ "command": self.exe, "args": ["--mcp"] }) }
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

/// What a file says of VIcraft: "off", "on", or "elsewhere" if it names another copy.
fn said(file: &Path, p: &Place) -> &'static str {
    let Some(doc) = std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return "off" };
    match doc.get("mcpServers").and_then(|s| s.get(NAME)) {
        None => "off",
        Some(e) if *e.get("command").unwrap_or(&Value::Null) == p.exe && e.get("args") == Some(&json!(["--mcp"])) => "on",
        Some(_) => "elsewhere",
    }
}

/// The AI programs VIcraft can connect itself to: `state` is "absent" (not on
/// this computer), "off", "on" or "elsewhere".
pub fn list(p: &Place) -> Value {
    let desktop = if p.desktop.parent().is_some_and(Path::is_dir) { said(&p.desktop, p) } else { "absent" };
    let code = if p.claude().is_some() { said(&p.code_file(), p) } else { "absent" };
    json!([
        { "key": "desktop", "label": "Claude Desktop", "state": desktop, "after": "Quit Claude and open it again: VIcraft is then among its tools." },
        { "key": "code", "label": "Claude Code", "state": code, "after": "A new session of Claude Code has VIcraft among its tools." },
    ])
}

fn write_whole(file: &Path, text: &str) -> Result<(), String> {
    let bad = |e: std::io::Error| format!("Could not write {}: {e}", file.display());
    let beside = file.with_extension("json.vicraft-new");
    std::fs::write(&beside, text).map_err(bad)?;
    std::fs::rename(&beside, file).map_err(|e| { let _ = std::fs::remove_file(&beside); bad(e) })
}

fn desktop(p: &Place, on: bool) -> Result<(), String> {
    let file = &p.desktop;
    let mut doc: Map<String, Value> = match std::fs::read_to_string(file) {
        Err(_) if !file.exists() => Map::new(),
        Err(e) => return Err(format!("Could not read {}: {e}", file.display())),
        Ok(t) if t.trim().is_empty() => Map::new(),
        Ok(t) => serde_json::from_str(&t).map_err(|_| format!("{} is not as expected, so it was left as it is.", file.display()))?,
    };
    if on {
        let servers = doc.entry("mcpServers").or_insert_with(|| json!({}));
        servers.as_object_mut().ok_or_else(|| format!("{} is not as expected, so it was left as it is.", file.display()))?.insert(NAME.into(), p.entry());
    } else {
        match doc.get_mut("mcpServers").and_then(Value::as_object_mut) { Some(s) if s.contains_key(NAME) => { s.remove(NAME); } _ => return Ok(()) }
    }
    // As it was before VIcraft first changed it.
    let copy = file.with_extension("json.before-vicraft");
    if file.exists() && !copy.exists() { std::fs::copy(file, &copy).map_err(|e| format!("Could not keep a copy of {}: {e}", file.display()))?; }
    write_whole(file, &(serde_json::to_string_pretty(&Value::Object(doc)).map_err(|e| e.to_string())? + "\n"))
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
    if !on { return if gone.0 || said(&p.code_file(), p) == "off" { Ok(()) } else { Err(format!("Claude Code said: {}", gone.1)) }; }
    let (ok, text) = run(&["mcp", "add", "--scope", "user", NAME, "--", &p.exe, "--mcp"])?;
    if ok { Ok(()) } else { Err(format!("Claude Code said: {text}")) }
}

/// Connects (`on`) or disconnects one of them; gives the list as it then is.
pub fn connect(p: &Place, key: &str, on: bool) -> Result<Value, String> {
    match key { "desktop" => desktop(p, on)?, "code" => code(p, on)?, _ => return Err(format!("Not known: {key}")) }
    Ok(list(p))
}
