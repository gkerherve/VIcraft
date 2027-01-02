//! One door for the interface: the window and the browser bridge both come
//! through `App::call`.
use crate::compile::{check, compile};
use crate::model::Program;
use crate::run::Run;
use crate::{board, panel, serial};
use crate::value::Value as Datum;
use std::sync::atomic::Ordering::Relaxed;
use serde_json::{Map, Value, json};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct App {
    current: Mutex<Option<(Arc<Run>, Option<JoinHandle<()>>)>>,
    /// The window that started it: "" for the program's own, else a sub-VI's.
    window: Mutex<String>,
    /// What an AI asks for.
    pub door: crate::mcp::Door,
}

impl App {
    pub fn call(&self, op: &str, args: Value) -> Result<Value, String> {
        match op {
            "ports" => Ok(json!({
                "serial": with(serial::LOOPBACK).into_iter().chain([crate::visa::PRETEND.to_string()]).collect::<Vec<_>>(),
                "board": with(board::SIMULATED),
                "pi": [crate::pi::SIMULATED, crate::pi::REAL],
                "python": crate::outside::pythons(),
            })),
            "open_vi" => match (args["path"].as_str(), args["bytes"].as_array()) {
                (Some(p), _) => crate::vi::open_file(std::path::Path::new(p)),
                (None, Some(b)) => {
                    let bytes: Vec<u8> = b.iter().map(|q| q.as_u64().unwrap_or(0) as u8).collect();
                    let name = args["name"].as_str().unwrap_or("VI");
                    crate::vi::open(&bytes, name, std::path::Path::new(name), &mut |_, _| None).map_err(|e| format!("{name}: {e}"))
                }
                _ => Err("no file".into()),
            },
            // With `path` it is saved there, else its bytes are given.
            "write_vi" => match args["path"].as_str() {
                Some(p) => crate::vi_write::save(&args["program"], std::path::Path::new(p), args["fresh"] == true),
                None => crate::vi_write::write(&args["program"], args["name"].as_str().unwrap_or("VI")).map(|(bytes, notes)| json!({ "bytes": bytes, "notes": notes })),
            },
            "check" => {
                Ok(json!(check(&program(&args)?).1))
            }
            "run" => {
                let c = compile(&program(&args)?).map_err(|b| b[0].message.clone())?;
                let from = args["window"].as_str().unwrap_or("");
                let busy = self.current.lock().unwrap().as_ref().is_some_and(|c| c.0.running());
                if busy && *self.window.lock().unwrap() != from {
                    return Err("Another window is running its program. Stop that one first.".into());
                }
                self.end();
                *self.window.lock().unwrap() = from.into();
                let mut now = self.current.lock().unwrap();
                let (run, t) = Run::start_with(c, args["watch"].as_u64().unwrap_or(0) as u8, &args["conditions"]);
                *now = Some((run, Some(t)));
                Ok(Value::Null)
            }
            // With `window`: only what that one started.
            "abort" => {
                if args["window"].as_str().is_none_or(|w| *self.window.lock().unwrap() == w) {
                    self.end();
                }
                Ok(Value::Null)
            }
            "pause" => {
                if let Some((run, _)) = self.current.lock().unwrap().as_ref() {
                    run.pause(args["on"] == true);
                }
                Ok(Value::Null)
            }
            "step" => {
                if let Some((run, _)) = self.current.lock().unwrap().as_ref() {
                    run.step_on(args["how"].as_str().unwrap_or("into"));
                }
                Ok(Value::Null)
            }
            "conditions" => {
                // Its wires are those of the window that started the program.
                if args["window"].as_str().is_some_and(|w| *self.window.lock().unwrap() != w) { return Ok(Value::Null) }
                if let Some((run, _)) = self.current.lock().unwrap().as_ref() {
                    run.set_conditions(&args["all"]);
                }
                Ok(Value::Null)
            }
            "break" => {
                if let Some((run, _)) = self.current.lock().unwrap().as_ref() {
                    run.set_stop(args["id"].as_str().unwrap_or(""), args["on"] == true);
                }
                Ok(Value::Null)
            }
            "watch" => {
                if let Some((run, _)) = self.current.lock().unwrap().as_ref() {
                    run.watch.store(args["level"].as_u64().unwrap_or(0) as u8, Relaxed);
                }
                Ok(Value::Null)
            }
            "set" => {
                let now = self.current.lock().unwrap();
                let Some((run, _)) = now.as_ref() else { return Ok(Value::Null) };
                run.set(args["id"].as_str().unwrap_or(""), &args["value"]);
                Ok(Value::Null)
            }
            // What the mouse and the keys did on the front panel, in order.
            "events" => {
                let now = self.current.lock().unwrap();
                if let Some((run, _)) = now.as_ref() {
                    for e in args["list"].as_array().into_iter().flatten() {
                        run.event(e["event"].as_str().unwrap_or(""), e["on"].as_str().unwrap_or(""), &e["data"]);
                    }
                }
                Ok(Value::Null)
            }
            // The answer to what a dialog of the program asked.
            "reply" => {
                if let Some((run, _)) = self.current.lock().unwrap().as_ref() {
                    run.reply(args["id"].as_u64().unwrap_or(0), args["value"].clone());
                }
                Ok(Value::Null)
            }
            // From the page that has the camera.
            "camera" => {
                let run = self.current.lock().unwrap().as_ref().map(|c| c.0.clone());
                Ok(json!(match run { Some(r) => r.camera.told(&args, || !r.running())?, None => false }))
            }
            "snapshot" => {
                let run = self.current.lock().unwrap().as_ref().map(|c| c.0.clone());
                Ok(run.map_or(Value::Null, |r| snapshot(&r, &args)))
            }
            // The points of a formula along its first name, for the equation builder.
            "curve" => {
                let names: Vec<&str> = args["names"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                let mut at: Vec<f64> = names.iter().enumerate().map(|(k, _)| args["values"][k].as_f64().unwrap_or(1.0)).collect();
                let f = crate::formula::Formula::read(args["formula"].as_str().unwrap_or(""), &names)?;
                let (from, to) = (args["from"].as_f64().unwrap_or(-10.0), args["to"].as_f64().unwrap_or(10.0));
                let y: Vec<f64> = (0..=600).map(|k| {
                    if let Some(x) = at.first_mut() { *x = from + (to - from) * k as f64 / 600.0 }
                    f.at(&at)
                }).collect();
                Ok(json!({ "y": y }))
            }
            "mcp_next" => Ok(self.door.next(args["page"].as_str().unwrap_or(""), Duration::from_secs(10))),
            "mcp_command" => {
                let me = std::env::current_exe().map_err(|e| e.to_string())?.to_string_lossy().into_owned();
                Ok(Value::from(if me.contains(' ') { format!("\"{me}\" --mcp") } else { format!("{me} --mcp") }))
            }
            "mcp_hosts" => Ok(crate::hosts::list(&crate::hosts::Place::here()?)),
            "mcp_connect" => crate::hosts::connect(&crate::hosts::Place::here()?, args["key"].as_str().unwrap_or(""), args["on"].as_bool().unwrap_or(false)),
            "mcp_answer" => {
                self.door.answer(args["id"].as_u64().unwrap_or(0), args["error"].as_str().map_or_else(|| Ok(args["ok"].clone()), |e| Err(e.to_string())));
                Ok(Value::Null)
            }
            op if op.starts_with("project_") || op == "build_app" => crate::project::call(op, &args),
            _ => Err(format!("Unknown request: {op}")),
        }
    }
}

/// The pretend port, then the real ones.
fn with(pretend: &str) -> Vec<String> {
    std::iter::once(pretend.to_string()).chain(serial::ports()).collect()
}

fn program(args: &Value) -> Result<Program, String> {
    serde_json::from_value(args["program"].clone()).map_err(|e| format!("This is not a VIcraft program: {e}"))
}

impl App {
    /// Stops the program and waits until its port is free for the next run,
    /// but not for ever: a file on a disk that does not answer can keep a
    /// block for minutes. Others may ask for the program's state meanwhile.
    fn end(&self) {
        let Some((run, Some(t))) = self.current.lock().unwrap().as_mut().map(|(r, t)| (r.clone(), t.take())) else { return };
        run.abort();
        let late = Instant::now() + Duration::from_secs(3);
        while !t.is_finished() {
            if Instant::now() > late {
                return run.leave();
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let _ = t.join();
    }
}

fn snapshot(r: &Run, args: &Value) -> Value {
    // Read first: a program that ends while we look is reported next time,
    // with its last values.
    let running = r.running();
    let s = &r.program.panel;
    let mut values = Map::new();
    for (k, n) in s.nums.iter().enumerate() {
        values.insert(n.0.clone(), Datum::Num(r.panel.num(k as u32)).to_json());
    }
    for (k, n) in s.flags.iter().enumerate() {
        values.insert(n.0.clone(), json!(r.panel.flag(k as u32)));
    }
    let width = |id: &str| args["widths"][id].as_u64().unwrap_or(400) as usize;
    let mut looks: Map<String, Value> = Map::new();
    for (k, n) in s.vals.iter().enumerate() {
        if matches!(n.2, panel::Draw::Unseen) { continue }
        let v = r.panel.val(k as u32);
        if matches!(n.2, panel::Draw::Look) {
            let (of, name) = n.0.split_once(crate::looks::MARK).unwrap_or((&n.0, ""));
            let v = match s.vals.iter().position(|g| g.0 == of) { Some(g) if name == crate::looks::CURSORS => crate::value::Value::nums(crate::looks::settled(&r.panel, k as u32, g as u32).0), _ => v };
            looks.entry(of).or_insert_with(|| json!({}))[name] = v.to_json();
            continue;
        }
        values.insert(n.0.clone(), match n.2 {
            panel::Draw::Plain | panel::Draw::Look | panel::Draw::Unseen => v.to_json(),
            panel::Draw::Curves => panel::curves(&v, width(&n.0)),
            panel::Draw::Grid => panel::grid(&v),
            // The diagram's window shows none.
            panel::Draw::Picture if args["charts"] == false => continue,
            panel::Draw::Picture => panel::picture(&v, args["widths"][&n.0].as_u64().unwrap_or(800) as usize, args["have"][&n.0].as_u64().unwrap_or(0)),
            // Here the panel says how many bins.
            panel::Draw::Groups => panel::groups(&v, args["widths"][&n.0].as_u64().unwrap_or(20) as usize),
        });
    }
    // The diagram's window draws no charts, and only it shows the wires.
    let drawn = if args["charts"] == false { &[][..] } else { &s.charts[..] };
    let charts: Map<String, Value> = drawn.iter().enumerate()
        .map(|(k, c)| (c.0.clone(), json!(r.panel.traces(k as u32, width(&c.0)))))
        .collect();
    let loops: Map<String, Value> =
        s.loops.iter().enumerate().map(|(k, id)| (id.clone(), json!(r.panel.turns(k as u32)))).collect();
    let going: Vec<&String> = s.loops.iter().enumerate().filter(|(k, _)| running && r.panel.at_work(*k as u32)).map(|(_, id)| id).collect();
    let (time, cpu) = r.work();
    let mut all = json!({ "running": running, "time": time, "cpu": cpu, "paused": r.paused(), "at": r.at(), "deep": r.deep(), "because": r.because(), "failure": r.failure(), "values": values, "charts": charts, "loops": loops, "going": going });
    if !looks.is_empty() {
        all["looks"] = looks.into();
    }
    if running && let Some(c) = r.camera.wanted() {
        all["camera"] = c;
    }
    if let Some(q) = r.question() {
        all["ask"] = q;
    }
    if r.watch.load(Relaxed) > 0 && args["watch"] != false {
        let (seen, lit) = r.watched();
        all["wires"] = seen.iter().map(|(k, v)| (k.clone(), v.to_json())).collect::<Map<_, _>>().into();
        all["lit"] = json!(lit);
        all["flow"] = r.flowed().iter().map(|(k, v)| json!([k, v.to_json()])).collect::<Vec<_>>().into();
    }
    all
}
