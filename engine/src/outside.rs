//! Other programs: the Python Node and System Exec. A Python stays open while
//! the program runs, so what its text keeps is there the next time. What is
//! stopped here takes the other program with it.
use crate::value::{Type, Value};
use serde_json::{Value as Json, json};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

const STOPPED: &str = "The program was stopped.";

/// Without a window of its own, and so that all it starts can be ended with it.
fn alone(c: &mut Command) {
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(c, 0);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(c, 0x0800_0000);
}
fn kill(c: &mut Child) {
    #[cfg(unix)]
    // SAFETY: only sends a signal, to the group `alone` made for this child, which has not been waited for.
    unsafe { if matches!(c.try_wait(), Ok(None)) { libc::killpg(c.id() as i32, libc::SIGKILL); } }
    #[cfg(windows)]
    { let mut k = Command::new("taskkill"); alone(&mut k); let _ = k.args(["/T", "/F", "/PID", &c.id().to_string()]).output(); }
    let _ = c.kill();
    let _ = c.wait();
}

/// What a Python Node says and has.
#[derive(Debug, Clone)]
pub struct Text {
    pub code: String,
    pub ins: Vec<String>,
    pub outs: Vec<(String, Type)>,
    /// The Python to use, if not the first one found; and where its own modules are.
    pub python: String,
    pub folder: String,
}

/// The Pythons on this computer, the one the user's terminal takes first.
pub fn pythons() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").or(std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default();
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    // A program started from the desktop gets a short PATH.
    if cfg!(windows) {
        let own = std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Programs/Python")).unwrap_or_default();
        let mut found: Vec<PathBuf> = std::fs::read_dir(own).into_iter().flatten().flatten().map(|e| e.path()).collect();
        found.sort();
        dirs.extend(found.into_iter().rev());
        dirs.extend(["miniconda3", "anaconda3", "miniforge3"].map(|d| home.join(d)));
    } else {
        dirs.extend(["/opt/homebrew/bin", "/usr/local/bin", "/Library/Frameworks/Python.framework/Versions/Current/bin"].map(PathBuf::from));
        dirs.extend(["miniconda3/bin", "anaconda3/bin", "miniforge3/bin", ".pyenv/shims"].map(|d| home.join(d)));
        dirs.push("/usr/bin".into());
    }
    // Without Apple's tools, /usr/bin/python3 only asks to install them; the Store's stands for none, too.
    let tools = Path::new("/Library/Developer/CommandLineTools/usr/bin/python3").exists() || Path::new("/Applications/Xcode.app").exists();
    let names: &[&str] = if cfg!(windows) { &["python.exe", "python3.exe"] } else { &["python3"] };
    let mut out: Vec<PathBuf> = vec![];
    for d in dirs {
        if cfg!(target_os = "macos") && d == Path::new("/usr/bin") && !tools || d.to_string_lossy().contains("WindowsApps") { continue }
        for n in names {
            let p = d.join(n);
            if p.is_file() && !out.contains(&p) { out.push(p) }
        }
    }
    out
}

pub struct Python {
    child: Child,
    to: Option<ChildStdin>,
    from: mpsc::Receiver<(Json, Vec<u8>)>,
}
impl Drop for Python {
    fn drop(&mut self) { kill(&mut self.child) }
}

fn frame(r: &mut impl Read) -> Option<(Json, Vec<u8>)> {
    let mut n = [0; 8];
    r.read_exact(&mut n).ok()?;
    let size = |k: usize| u32::from_le_bytes(n[k..k + 4].try_into().unwrap()) as u64;
    let (mut head, mut blob) = (vec![], vec![]);
    r.take(size(0)).read_to_end(&mut head).ok()?;
    r.take(size(4)).read_to_end(&mut blob).ok()?;
    if blob.len() as u64 != size(4) { return None }
    Some((serde_json::from_slice(&head).ok()?, blob))
}

fn encode(v: &Value, blob: &mut Vec<u8>) -> Json {
    match v {
        Value::Num(v) if v.is_finite() => json!(v),
        Value::Num(v) => json!({ "num": if v.is_nan() { "nan" } else if *v > 0.0 { "inf" } else { "-inf" } }),
        Value::Int(v) => json!(v),
        Value::Bool(v) => json!(v),
        Value::Str(v) => json!(v.as_str()),
        Value::Nums(v) => { let at = blob.len(); v.iter().for_each(|v| blob.extend(v.to_le_bytes())); json!({ "of": "dbl", "at": at, "n": v.len() }) }
        Value::Ints(v) => { let at = blob.len(); v.iter().for_each(|v| blob.extend(v.to_le_bytes())); json!({ "of": "i32", "at": at, "n": v.len() }) }
        Value::List(v) => json!(v.iter().map(|v| encode(v, blob)).collect::<Vec<_>>()),
        Value::Group(v) => json!({ "group": v.iter().map(|v| encode(v, blob)).collect::<Vec<_>>() }),
        _ => Json::Null,
    }
}
fn decode(v: &Json, t: &Type, blob: &[u8]) -> Value {
    let part = |size: usize| {
        let (at, n) = (v["at"].as_u64().unwrap_or(0) as usize, v["n"].as_u64().unwrap_or(0) as usize);
        blob.get(at..at + n * size).unwrap_or(&[])
    };
    match t {
        Type::Dbl => Value::Num(v.as_str().and_then(|s| s.parse().ok()).or(v.as_f64()).unwrap_or(f64::NAN)),
        Type::Arr(i) => match **i {
            Type::Dbl => Value::nums(part(8).as_chunks().0.iter().map(|b| f64::from_le_bytes(*b)).collect()),
            Type::I32 => Value::Ints(Arc::new(part(4).as_chunks().0.iter().map(|b| i32::from_le_bytes(*b)).collect())),
            ref i => Value::array(i, v.as_array().into_iter().flatten().map(|v| decode(v, i, blob)).collect()),
        },
        t => Value::from_json(t, v),
    }
}

impl Python {
    pub fn start(which: &str, halt: &AtomicBool) -> Result<Python, String> {
        let all = if which.trim().is_empty() { pythons() } else { vec![crate::file::place(which)?] };
        if all.is_empty() { return Err("There is no Python on this computer, or it is in an unusual place. Install it from python.org, or right-click the Python Node ▸ Python to use.".into()) }
        let mut last = String::new();
        for p in all {
            let mut c = Command::new(&p);
            alone(&mut c);
            let mut child = match c.args(["-u", "-c", include_str!("python.py")]).env("PYTHONIOENCODING", "utf-8").env("PYTHONUTF8", "1").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
                Ok(c) => c,
                Err(e) => { last = format!("{} could not be started: {e}.", p.display()); continue }
            };
            let (mut out, to) = (child.stdout.take().unwrap(), child.stdin.take());
            let (tell, from) = mpsc::channel();
            std::thread::spawn(move || while let Some(f) = frame(&mut out) { if tell.send(f).is_err() { break } });
            let mut me = Python { child, to, from };
            match me.wait(halt, Some(20)) {
                Ok((h, _)) if h["hello"].is_string() => return Ok(me),
                Err(e) if e == STOPPED => return Err(e),
                _ => last = format!("{} does not work as a Python 3.", p.display()),
            }
        }
        Err(last)
    }
    fn wait(&mut self, halt: &AtomicBool, seconds: Option<u64>) -> Result<(Json, Vec<u8>), String> {
        let from = std::time::Instant::now();
        loop {
            match self.from.recv_timeout(Duration::from_millis(20)) {
                Ok(f) => return Ok(f),
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err("Python ended by itself.".into()),
                Err(_) if halt.load(Relaxed) => return Err(STOPPED.into()),
                Err(_) if seconds.is_some_and(|s| from.elapsed().as_secs() >= s) => return Err("Python does not answer.".into()),
                Err(_) => {}
            }
        }
    }
    /// Gives the outputs, then what was printed.
    pub fn run(&mut self, t: &Text, x: &[Value], halt: &AtomicBool) -> Result<Vec<Value>, String> {
        let mut blob = vec![];
        let ins: Vec<Json> = t.ins.iter().zip(x).map(|(n, v)| json!([n, encode(v, &mut blob)])).collect();
        let folder = if t.folder.trim().is_empty() { String::new() } else { crate::file::place(&t.folder)?.to_string_lossy().into_owned() };
        let head = json!({ "code": t.code, "ins": ins, "outs": t.outs.iter().map(|(n, t)| json!([n, t.to_string()])).collect::<Vec<_>>(), "folder": folder }).to_string();
        let mut all = Vec::with_capacity(8 + head.len() + blob.len());
        all.extend((head.len() as u32).to_le_bytes());
        all.extend((blob.len() as u32).to_le_bytes());
        all.extend(head.as_bytes());
        all.extend(blob);
        let to = self.to.as_mut().unwrap();
        to.write_all(&all).and_then(|_| to.flush()).map_err(|_| "Python ended by itself.")?;
        let (h, blob) = self.wait(halt, None)?;
        if let Some(e) = h["error"].as_str() {
            return Err(h["line"].as_u64().map_or(e.to_string(), |l| format!("Line {l}: {e}")));
        }
        let mut out: Vec<Value> = t.outs.iter().enumerate().map(|(k, (_, t))| decode(&h["outs"][k], t, &blob)).collect();
        out.push(Value::text(h["printed"].as_str().unwrap_or("")));
        Ok(out)
    }
}

/// command, standard input, folder, wait → output, error output, return code.
pub fn exec(x: &[Value], halt: &AtomicBool) -> Result<Vec<Value>, String> {
    let line = x[0].str().trim();
    if line.is_empty() { return Err("There is no command to run.".into()) }
    let mut c;
    #[cfg(windows)]
    { c = Command::new("cmd"); std::os::windows::process::CommandExt::raw_arg(c.arg("/S").arg("/C"), format!("\"{line}\"")); }
    #[cfg(not(windows))]
    { c = Command::new("/bin/sh"); c.arg("-c").arg(line); }
    alone(&mut c);
    if !x[2].str().trim().is_empty() {
        let p = crate::file::place(x[2].str())?;
        if !p.is_dir() { return Err(format!("There is no folder {}.", p.display())) }
        c.current_dir(p);
    }
    let bad = |e: std::io::Error| format!("The command could not be started: {e}.");
    if !x[3].flag() {
        // It goes on by itself, also when this program ends.
        c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let mut child = c.spawn().map_err(bad)?;
        std::thread::spawn(move || child.wait());
        return Ok(vec![Value::text(""), Value::text(""), Value::Int(0)]);
    }
    let mut child = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(bad)?;
    let (mut to, text) = (child.stdin.take().unwrap(), x[1].str().to_string());
    std::thread::spawn(move || to.write_all(text.as_bytes()));
    // Kept as it comes, so that nothing is lost if something goes on holding it open.
    let read = |mut r: Box<dyn Read + Send>| {
        let all = Arc::new(Mutex::new(Vec::new()));
        let to = all.clone();
        let t = std::thread::spawn(move || {
            let mut b = [0; 8192];
            while let Ok(n @ 1..) = r.read(&mut b) { to.lock().unwrap().extend(&b[..n]) }
        });
        (all, t)
    };
    let said = [read(Box::new(child.stdout.take().unwrap())), read(Box::new(child.stderr.take().unwrap()))];
    let (mut code, mut since) = (None, None);
    loop {
        if halt.load(Relaxed) { kill(&mut child); return Err(STOPPED.into()) }
        if code.is_none() { code = child.try_wait().map_err(bad)?; }
        if let Some(s) = code {
            // What it left running may hold its output open: that is not waited for long.
            let since = since.get_or_insert_with(std::time::Instant::now);
            if said.iter().all(|s| s.1.is_finished()) || since.elapsed().as_millis() > 300 {
                let text = |k: usize| Value::text(String::from_utf8_lossy(&said[k].0.lock().unwrap()).replace("\r\n", "\n"));
                return Ok(vec![text(0), text(1), Value::Int(s.code().unwrap_or(-1))]);
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}
