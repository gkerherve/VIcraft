//! LabCraft for an AI: the Model Context Protocol.
//!
//! The AI's program starts `labcraft --mcp`, which speaks MCP on its standard input
//! and output (`relay`) and passes each tool call to the LabCraft that is open, over
//! a connection only this computer has (`serve`). There the diagram's page does
//! it (`Door`, `src/mcp.ts`), with the same changes a person makes, so that all of
//! it can be seen and undone.
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::{Duration, Instant};

use crate::api::App;

const GUIDE: &str = include_str!("../../docs/MCP_GUIDE.md");
const TOOLS: &str = include_str!("mcp_tools.json");
const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];
/// A demonstration takes its time.
const PATIENCE: Duration = Duration::from_secs(900);
const LONGEST: u64 = 8 << 20;

/// What is asked waits here for the page.
#[derive(Default)]
pub struct Door {
    now: Mutex<Waiting>,
    bell: Condvar,
}
#[derive(Default)]
struct Waiting {
    asks: VecDeque<Value>,
    answers: HashMap<u64, mpsc::Sender<Result<Value, String>>>,
    last: u64,
    /// The page that listens, and when it last did.
    page: String,
    heard: Option<Instant>,
}

impl Door {
    /// For the page: the next thing asked, or null after a while.
    pub fn next(&self, page: &str, wait: Duration) -> Value {
        let end = Instant::now() + wait;
        let mut w = self.now.lock().unwrap();
        if w.page != page {
            // What the page before had taken on will never be answered.
            let waiting: Vec<u64> = w.asks.iter().filter_map(|a| a["id"].as_u64()).collect();
            let lost: Vec<u64> = w.answers.keys().copied().filter(|id| !waiting.contains(id)).collect();
            for id in lost {
                let _ = w.answers.remove(&id).unwrap().send(Err("LabCraft’s window was loaded anew. Look with get_program at what is there.".into()));
            }
        }
        w.page = page.to_string();
        self.bell.notify_all();
        loop {
            // A page loaded anew takes over from the one before.
            if w.page != page {
                return Value::Null;
            }
            w.heard = Some(Instant::now());
            if let Some(a) = w.asks.pop_front() {
                return a;
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Value::Null;
            }
            w = self.bell.wait_timeout(w, left).unwrap().0;
        }
    }
    pub fn answer(&self, id: u64, a: Result<Value, String>) {
        if let Some(to) = self.now.lock().unwrap().answers.remove(&id) {
            let _ = to.send(a);
        }
    }
    pub fn ask(&self, tool: &str, args: &Value) -> Result<Value, String> {
        let (to, from) = mpsc::channel();
        let id = {
            let mut w = self.now.lock().unwrap();
            w.last += 1;
            let id = w.last;
            w.answers.insert(id, to);
            w.asks.push_back(json!({ "id": id, "tool": tool, "args": args }));
            self.bell.notify_all();
            id
        };
        let start = Instant::now();
        loop {
            match from.recv_timeout(Duration::from_millis(500)) {
                Ok(a) => return a,
                Err(_) => {
                    let mut w = self.now.lock().unwrap();
                    let deaf = w.heard.is_none_or(|t| t.elapsed() > Duration::from_secs(25)) && start.elapsed() > Duration::from_secs(20);
                    if deaf || start.elapsed() > PATIENCE {
                        w.answers.remove(&id);
                        w.asks.retain(|a| a["id"] != id);
                        return Err("LabCraft’s window does not answer.".into());
                    }
                }
            }
        }
    }
}

/// Where the open LabCraft tells how to reach it. Only this user can read it.
fn place() -> Option<PathBuf> {
    if let Some(f) = std::env::var_os("LABCRAFT_MCP") {
        return Some(f.into());
    }
    let var = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let dir = if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Application Support/LabCraft")
    } else if cfg!(windows) {
        var("APPDATA")?.join("LabCraft")
    } else {
        var("XDG_CONFIG_HOME").or(var("HOME").map(|h| h.join(".config")))?.join("labcraft")
    };
    Some(dir.join("mcp.json"))
}

fn secret() -> String {
    use std::hash::{BuildHasher, RandomState};
    (0..4u8).map(|k| format!("{:016x}", RandomState::new().hash_one(k))).collect()
}

/// Listens for `relay`, on this computer alone and only to who knows the secret.
pub fn serve(app: Arc<App>) -> std::io::Result<()> {
    let at = TcpListener::bind("127.0.0.1:0")?;
    let key = secret();
    let file = place().ok_or_else(|| std::io::Error::other("no home folder"))?;
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d)?;
    }
    let _ = std::fs::remove_file(&file);
    let mut how = std::fs::OpenOptions::new();
    how.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut how, 0o600);
    how.open(&file)?.write_all(json!({ "port": at.local_addr()?.port(), "key": key }).to_string().as_bytes())?;
    std::thread::spawn(move || {
        for c in at.incoming().flatten() {
            let (app, key) = (app.clone(), key.clone());
            std::thread::spawn(move || talk(&app, &key, c));
        }
    });
    Ok(())
}
fn talk(app: &App, key: &str, c: TcpStream) -> Option<()> {
    c.set_read_timeout(Some(Duration::from_secs(10))).ok()?;
    let mut line = String::new();
    BufReader::new(c.try_clone().ok()?.take(LONGEST)).read_line(&mut line).ok()?;
    let q: Value = serde_json::from_str(&line).ok()?;
    // All of it is looked at, so that the time taken tells nothing.
    let said = q["key"].as_str()?.as_bytes();
    if said.len() != key.len() || said.iter().zip(key.as_bytes()).fold(0, |d, (a, b)| d | (a ^ b)) != 0 {
        return None;
    }
    let a = match app.door.ask(q["tool"].as_str()?, &q["args"]) {
        Ok(v) => json!({ "ok": v }),
        Err(e) => json!({ "error": e }),
    };
    writeln!(&c, "{a}").ok()
}

/// One call to the open LabCraft.
fn pass(tool: &str, args: &Value) -> Result<Value, String> {
    let c = reach()?;
    let key = &c.1;
    let bad = |_| "LabCraft was closed.".to_string();
    writeln!(&c.0, "{}", json!({ "key": key, "tool": tool, "args": args })).map_err(bad)?;
    let mut line = String::new();
    BufReader::new(&c.0).read_line(&mut line).map_err(bad)?;
    let a: Value = serde_json::from_str(&line).map_err(|_| "LabCraft was closed.".to_string())?;
    a["error"].as_str().map_or_else(|| Ok(a["ok"].clone()), |e| Err(e.to_string()))
}
fn knock() -> Option<(TcpStream, String)> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(place()?).ok()?).ok()?;
    Some((TcpStream::connect(("127.0.0.1", v["port"].as_u64()? as u16)).ok()?, v["key"].as_str()?.to_string()))
}
/// Opens LabCraft if it is not.
fn reach() -> Result<(TcpStream, String), String> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap();
    if let Some(c) = knock() {
        return Ok(c);
    }
    if std::env::var_os("LABCRAFT_MCP").is_none() {
        let me = std::env::current_exe().map_err(|e| e.to_string())?;
        let bundle = me.ancestors().find(|p| p.extension().is_some_and(|e| e == "app"));
        let null = std::process::Stdio::null;
        let mut c = match bundle {
            Some(b) => { let mut c = std::process::Command::new("open"); c.arg(b); c }
            None => std::process::Command::new(me),
        };
        c.stdin(null()).stdout(null()).stderr(null()).spawn().map_err(|e| format!("Could not open LabCraft: {e}"))?;
        for _ in 0..80 {
            std::thread::sleep(Duration::from_millis(250));
            if let Some(c) = knock() {
                return Ok(c);
            }
        }
    }
    Err("LabCraft could not be reached. If an older LabCraft is open, ask the user to quit it and open it again.".into())
}

/// A chapter of the guide, or its beginning and the list of chapters.
pub fn guide(topic: &str) -> String {
    let parts: Vec<&str> = GUIDE.split("\n## ").collect();
    let name = |p: &str| p.lines().next().unwrap_or("").to_string();
    let want = topic.trim().to_lowercase();
    if want == "all" {
        return GUIDE.to_string();
    }
    if !want.is_empty() && let Some(p) = parts[1..].iter().find(|p| name(p).to_lowercase().contains(&want)) {
        return format!("## {p}");
    }
    let list: Vec<String> = parts[1..].iter().map(|p| format!("- {}", name(p))).collect();
    format!("{}\n\nChapters (ask for one by its name, or \"all\"):\n{}", parts[0].trim_end(), list.join("\n"))
}

/// The answer to one message, if it wants one.
pub fn reply(q: &Value, pass: &dyn Fn(&str, &Value) -> Result<Value, String>) -> Option<Value> {
    let id = q.get("id")?.clone();
    let p = &q["params"];
    let good = |v: Value| Some(json!({ "jsonrpc": "2.0", "id": id, "result": v }));
    let bad = |code: i32, m: &str| Some(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": m } }));
    let tools: Value = serde_json::from_str(TOOLS).expect("mcp_tools.json");
    match q["method"].as_str().unwrap_or("") {
        "initialize" => {
            let asked = p["protocolVersion"].as_str().unwrap_or("");
            good(json!({
                "protocolVersion": VERSIONS.iter().find(|v| **v == asked).unwrap_or(&VERSIONS[0]),
                "capabilities": { "tools": {}, "resources": {} },
                "serverInfo": { "name": "labcraft", "title": "LabCraft", "version": env!("CARGO_PKG_VERSION") },
                "instructions": guide(""),
            }))
        }
        "ping" => good(json!({})),
        "tools/list" => good(json!({ "tools": tools })),
        "resources/list" => good(json!({ "resources": [{ "uri": "labcraft://guide", "name": "How to use LabCraft", "mimeType": "text/markdown" }] })),
        "resources/templates/list" => good(json!({ "resourceTemplates": [] })),
        "resources/read" if p["uri"] == "labcraft://guide" => good(json!({ "contents": [{ "uri": "labcraft://guide", "mimeType": "text/markdown", "text": GUIDE }] })),
        "tools/call" => {
            let name = p["name"].as_str().unwrap_or("");
            if !tools.as_array().unwrap().iter().any(|t| t["name"] == name) {
                return bad(-32602, &format!("No tool of the name {name}."));
            }
            let args = if p["arguments"].is_object() { p["arguments"].clone() } else { json!({}) };
            let a = if name == "guide" { Ok(json!(guide(args["topic"].as_str().unwrap_or("")))) } else { pass(name, &args) };
            good(match a {
                Ok(v) if v["png"].is_string() => json!({ "content": [{ "type": "image", "data": v["png"], "mimeType": "image/png" }] }),
                Ok(Value::String(s)) => json!({ "content": [{ "type": "text", "text": s }] }),
                Ok(v) => json!({ "content": [{ "type": "text", "text": serde_json::to_string_pretty(&v).unwrap_or_default() }] }),
                Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
            })
        }
        _ => bad(-32601, "LabCraft does not know this request."),
    }
}

/// `labcraft --mcp`: one message a line, both ways, until the AI's program ends.
pub fn relay() {
    let say = |v: &Value| {
        let mut o = std::io::stdout().lock();
        let _ = writeln!(o, "{v}").and_then(|_| o.flush());
    };
    std::thread::scope(|t| {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            if line.trim().is_empty() {
                continue;
            }
            let Ok(q) = serde_json::from_str::<Value>(&line) else {
                say(&json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "This is not JSON." } }));
                continue;
            };
            // The user stopped the AI: a demonstration that goes on ends too.
            if q["method"] == "notifications/cancelled" {
                t.spawn(|| pass("end_show", &json!({})));
                continue;
            }
            // Each by itself, so that a program can be stopped during something long.
            t.spawn(move || if let Some(a) = reply(&q, &pass) { say(&a) });
        }
        // Its answers have nowhere to go any more.
        std::process::exit(0);
    });
}
