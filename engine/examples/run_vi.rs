//! Opens one VI, sets its controls, runs it for a while and tells what its indicators show:
//! cargo run --release --example run_vi -- <file> <ms> "Slope=2" ...
use labcraft_engine::{api::App, vi};
use serde_json::{Value, json};
use std::time::Duration;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let v = vi::open_file(std::path::Path::new(&a[0])).unwrap();
    let mut p = v["program"].clone();
    println!("notes {}", v["notes"]);
    for s in &a[2..] {
        let (name, to) = s.split_once('=').unwrap();
        let to: Value = serde_json::from_str(to).unwrap_or(json!(to));
        let n = p["nodes"].as_array_mut().unwrap().iter_mut().find(|n| n["label"] == name && n["kind"].as_str().unwrap().contains("control")).expect(name);
        n["props"]["value"] = to;
    }
    let app = App::default();
    if let Err(e) = app.call("run", json!({ "program": p })) { return println!("{e}") }
    std::thread::sleep(Duration::from_millis(a[1].parse().unwrap()));
    if let Some(s) = p["nodes"].as_array().unwrap().iter().find(|n| n["props"]["style"] == "stop") {
        app.call("set", json!({ "id": s["id"], "value": true })).unwrap();
        std::thread::sleep(Duration::from_millis(1500));
    }
    let s = app.call("snapshot", json!({ "since": {} })).unwrap();
    println!("running {} failure {}", s["running"], s["failure"]);
    for n in p["nodes"].as_array().unwrap().iter().filter(|n| n["panel"].is_object()) {
        println!("{:32} {:14} {}", n["label"].as_str().unwrap(), n["kind"].as_str().unwrap(), s["values"][n["id"].as_str().unwrap()].to_string().chars().take(150).collect::<String>());
    }
}
