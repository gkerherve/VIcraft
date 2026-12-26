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

#[derive(Default)]
pub struct App {
    current: Mutex<Option<(Arc<Run>, Option<JoinHandle<()>>)>>,
}

impl App {
    pub fn call(&self, op: &str, args: Value) -> Result<Value, String> {
        match op {
            "ports" => Ok(json!({
                "serial": with(serial::LOOPBACK),
                "board": with(board::SIMULATED),
            })),
            "check" => {
                Ok(json!(check(&program(&args)?).1))
            }
            "run" => {
                let c = compile(&program(&args)?).map_err(|b| b[0].message.clone())?;
                let mut now = self.current.lock().unwrap();
                end(&mut now);
                let (run, t) = Run::start(c, args["watch"].as_u64().unwrap_or(0) as u8);
                *now = Some((run, Some(t)));
                Ok(Value::Null)
            }
            "abort" => {
                end(&mut self.current.lock().unwrap());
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
                    run.step_on();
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
                let id = args["id"].as_str().unwrap_or("");
                let s = &run.program.panel;
                if let (Some(k), Some(v)) = (s.nums.iter().position(|n| n.0 == id), args["value"].as_f64()) {
                    run.panel.set_num(k as u32, v);
                } else if let (Some(k), Some(v)) = (s.flags.iter().position(|n| n.0 == id), args["value"].as_bool()) {
                    run.panel.set_flag(k as u32, v);
                } else if let (Some(k), Some(v)) = (s.vals.iter().position(|n| n.0 == id), args["value"].as_str()) {
                    run.panel.set_val(k as u32, Datum::text(v));
                } else if let (Some(k), Some(t)) = (s.vals.iter().position(|n| n.0 == id), s.lists.iter().find(|l| l.0 == id)) {
                    run.panel.set_val(k as u32, Datum::from_json(&t.1, &args["value"]));
                }
                Ok(Value::Null)
            }
            "snapshot" => {
                let run = self.current.lock().unwrap().as_ref().map(|c| c.0.clone());
                Ok(run.map_or(Value::Null, |r| snapshot(&r, &args)))
            }
            _ => Err(format!("Unknown request: {op}")),
        }
    }
}

/// The pretend port, then the real ones.
fn with(pretend: &str) -> Vec<String> {
    std::iter::once(pretend.to_string()).chain(serial::ports()).collect()
}

fn program(args: &Value) -> Result<Program, String> {
    serde_json::from_value(args["program"].clone()).map_err(|e| format!("This is not a kLab program: {e}"))
}

fn end(now: &mut Option<(Arc<Run>, Option<JoinHandle<()>>)>) {
    if let Some((run, t)) = now {
        run.abort();
        if let Some(t) = t.take() {
            let _ = t.join(); // so that its port is free for the next run
        }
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
    for (k, n) in s.vals.iter().enumerate() {
        let v = r.panel.val(k as u32);
        values.insert(n.0.clone(), if n.2 { panel::curves(&v, width(&n.0)) } else { v.to_json() });
    }
    // The diagram's window draws no charts, and only it shows the wires.
    let drawn = if args["charts"] == false { &[][..] } else { &s.charts[..] };
    let charts: Map<String, Value> = drawn.iter().enumerate()
        .map(|(k, c)| (c.0.clone(), json!(r.panel.traces(k as u32, width(&c.0)))))
        .collect();
    let loops: Map<String, Value> =
        s.loops.iter().enumerate().map(|(k, id)| (id.clone(), json!(r.panel.turns(k as u32)))).collect();
    let mut all = json!({ "running": running, "paused": r.paused(), "at": r.at(), "failure": r.failure(), "values": values, "charts": charts, "loops": loops });
    if r.watch.load(Relaxed) > 0 && args["watch"] != false {
        let (seen, lit) = r.watched();
        all["wires"] = seen.iter().map(|(k, v)| (k.clone(), v.to_json())).collect::<Map<_, _>>().into();
        all["lit"] = json!(lit);
    }
    all
}
