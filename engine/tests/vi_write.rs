//! Programs written as LabVIEW VIs: read back, they must do the same.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};
use vicraft_engine::{api::App, vi, vi_write};

fn example(name: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(format!("../examples/{name}.vicraft")).unwrap()).unwrap()
}
fn back(p: &Value) -> (Value, Vec<String>) {
    let (bytes, notes) = vi_write::write(p, "Test").unwrap();
    let r = vi::open(&bytes, "Test", Path::new("Test.vi"), &mut |_, _| None).unwrap();
    assert_eq!(r["notes"], json!([]));
    (r["program"].clone(), notes)
}
/// A VI's texts have no Greek letters and only one kind of minus.
fn plain(s: &str) -> String {
    s.replace('π', "pi").chars().filter(char::is_ascii_alphanumeric).collect()
}
/// Runs it to its end: what each indicator shows, by its label.
fn shows(p: &Value) -> BTreeMap<String, Value> {
    let app = App::default();
    if let Err(e) = app.call("run", json!({ "program": p })) { panic!("{e}\n{}", app.call("check", json!({ "program": p })).unwrap()["problems"]) }
    let late = Instant::now() + Duration::from_secs(20);
    let s = loop {
        let s = app.call("snapshot", json!({})).unwrap();
        if s["running"] == false { break s }
        assert!(Instant::now() < late, "still running");
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(s["failure"], Value::Null);
    p["nodes"].as_array().unwrap().iter().filter(|n| n["kind"].as_str().unwrap().ends_with("_indicator"))
        .map(|n| (plain(n["label"].as_str().unwrap()), s["values"][n["id"].as_str().unwrap()].clone())).collect()
}

#[test]
fn programs_do_the_same_after_a_vi() {
    let (mut ran, mut whole, mut bad) = (0, 0, vec![]);
    let mut names: Vec<String> = std::fs::read_dir("../examples").unwrap().filter_map(|f| Some(f.unwrap().file_name().to_str()?.strip_suffix(".vicraft")?.to_string())).collect();
    names.sort();
    for name in &names {
        let mut was = example(name);
        // As numbers, graphs can be compared too.
        let mut flat = |n: &mut Value| if matches!(n["kind"].as_str().unwrap(), "graph" | "stat_graph" | "intensity_graph") { n["kind"] = json!("array_indicator") };
        was["nodes"].as_array_mut().unwrap().iter_mut().for_each(&mut flat);
        let (bytes, notes) = vi_write::write(&was, "Test").unwrap();
        let known = ["maths-fibonacci", "maths-pi", "maths-solve", "electro-led", "electro-rc", "electro-rectifier", "case-thermostat", "basics-logic", "sim-lorenz", "data-half-life", "data-table", "loop-tunnels", "mat-avrami", "mat-carbon"].contains(&name.as_str());
        if notes.iter().any(|n| n.starts_with("Left out") || n.contains("could not")) {
            assert!(!known, "{name}: {notes:?}");
            continue;
        }
        whole += 1;
        let r = vi::open(&bytes, "Test", Path::new("Test.vi"), &mut |_, _| None).unwrap();
        assert_eq!(r["notes"], json!([]), "{name}");
        let is = r["program"].clone();
        let kinds: Vec<&str> = was["nodes"].as_array().unwrap().iter().map(|n| n["kind"].as_str().unwrap()).collect();
        // What runs until it is stopped, asks, writes files or goes by the clock is not run here.
        let endless = was["nodes"].as_array().unwrap().iter().any(|n| n["props"]["style"] == "stop" || n["kind"] == "while") || kinds.iter().any(|k| k.starts_with("dlg_") || k.starts_with("file_write") || k.contains("time") || *k == "wait" || *k == "tick");
        let few = ["maths-fibonacci", "maths-solve"].contains(&name.as_str());
        if endless && !few { continue }
        ran += 1;
        let chance = kinds.iter().any(|k| *k == "random" || k.starts_with("rand_") || k.ends_with("noise"));
        let (a, b) = (shows(&was), shows(&is));
        for (label, v) in &a {
            // The board says its volts with eight decimals.
            if let ("arduino-info", Some(v), Some(w)) = (name.as_str(), v.as_f64(), b.get(label).and_then(Value::as_f64)) { assert!((v - w).abs() < 1e-4); continue }
            // XY graphs come back as arrays with other names.
            if let Some(w) = b.get(label) && !chance && !near(v, w) { bad.push(format!("{name}: {label} was {} and is {}", short(v), short(w))) }
        }
        if !a.keys().any(|k| b.contains_key(k)) && !a.is_empty() { bad.push(format!("{name} has nothing to compare")) }
    }
    println!("{whole} of {} written whole, {ran} run", names.len());
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert!(whole >= 60 && ran >= 25, "{whole} whole, {ran} ran");
}
fn short(v: &Value) -> String {
    v.to_string().chars().take(200).collect()
}

#[test]
fn event_structures_go_to_a_vi_and_back() {
    let was = example("event-structure");
    let (is, notes) = back(&was);
    assert!(!notes.iter().any(|n| n.starts_with("Left out") || n.contains("could not") || n.contains("Event Structure")), "{notes:?}");
    // What each frame waits for, with the controls' names instead of their numbers.
    let frames = |p: &Value| -> Vec<String> {
        let nodes = p["nodes"].as_array().unwrap();
        let e = nodes.iter().find(|n| n["kind"] == "event").unwrap();
        e["props"]["frames"].as_array().unwrap().iter().map(|f| f.as_str().unwrap().split(',').map(|w| match w.trim().split_once(':') {
            Some((what, id)) => format!("{what}:{}", plain(nodes.iter().find(|n| n["id"] == id).unwrap()["label"].as_str().unwrap())),
            None => w.trim().to_string(),
        }).collect::<Vec<_>>().join(",")).collect()
    };
    assert_eq!(frames(&was), frames(&is));
    assert_eq!(App::default().call("check", json!({ "program": is })).unwrap()["problems"], json!([]));
    // The value a frame is told goes with it.
    let told = |p: &Value| p["wires"].as_array().unwrap().iter().filter(|w| w["from"]["port"] == "time" || w["from"]["port"].as_str().unwrap().starts_with("new:")).count();
    assert_eq!(told(&was), told(&is));
}

#[test]
fn what_cannot_be_written_is_said() {
    let (p, notes) = back(&example("arduino-spectrum"));
    assert!(notes.iter().any(|n| n.starts_with("Left out") && n.contains("Start Fast Sampling")), "{notes:?}");
    assert!(p["nodes"].as_array().unwrap().iter().any(|n| n["kind"] == "graph"));
}

#[test]
fn a_vi_from_elsewhere_is_never_replaced() {
    let at = std::env::temp_dir().join(format!("vicraft-write-{}.vi", std::process::id()));
    std::fs::write(&at, b"from LabVIEW").unwrap();
    let p = example("maths-pi");
    assert!(vi_write::save(&p, &at, false).unwrap_err().contains("not written by VIcraft"));
    assert_eq!(std::fs::read(&at).unwrap(), b"from LabVIEW");
    std::fs::remove_file(&at).unwrap();
    vi_write::save(&p, &at, true).unwrap();
    assert!(vi_write::save(&p, &at, true).is_err());
    vi_write::save(&p, &at, false).unwrap();
    std::fs::remove_file(&at).unwrap();
}

/// A pipe that nobody writes to keeps whoever opens it, like a disk that does not answer.
#[cfg(unix)]
#[test]
fn stop_does_not_wait_for_a_file_that_does_not_answer() {
    let at = std::env::temp_dir().join(format!("vicraft-pipe-{}.txt", std::process::id()));
    assert!(std::process::Command::new("mkfifo").arg(&at).status().unwrap().success());
    let p = json!({ "nodes": [
        { "id": "p", "kind": "str_const", "props": { "value": at } },
        { "id": "r", "kind": "file_read", "props": {} },
        { "id": "s", "kind": "str_indicator", "props": {} },
    ], "wires": [
        { "id": "a", "from": { "node": "p", "port": "value" }, "to": { "node": "r", "port": "path" } },
        { "id": "b", "from": { "node": "r", "port": "text" }, "to": { "node": "s", "port": "value" } },
    ] });
    let app = App::default();
    app.call("run", json!({ "program": p })).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(app.call("snapshot", json!({})).unwrap()["running"], true);
    let start = Instant::now();
    std::thread::scope(|s| {
        s.spawn(|| app.call("abort", json!({})).unwrap());
        std::thread::sleep(Duration::from_millis(200));
        app.call("snapshot", json!({})).unwrap();
        assert!(start.elapsed() < Duration::from_secs(1), "nobody else gets an answer meanwhile");
    });
    assert!(start.elapsed() < Duration::from_secs(5));
    let s = app.call("snapshot", json!({})).unwrap();
    assert_eq!(s["running"], false);
    assert!(s["failure"]["message"].as_str().unwrap().contains("does not answer"));
    std::fs::write(&at, "x").unwrap(); // lets the reader go
    std::fs::remove_file(&at).unwrap();
}

/// Every block that is written as a Formula Node does in the VI what it does here.
#[test]
fn blocks_written_as_formulas() {
    let blocks: Vec<Value> = serde_json::from_str(include_str!("../catalogue.json")).unwrap();
    let source = include_str!("../src/vi_formula.rs");
    let kinds: Vec<&str> = source.split("text!(\"").skip(1).chain(source.split("const EACH").nth(1).unwrap().split("];").next().unwrap().split("(\"").skip(1)).filter_map(|q| q.split('"').next()).collect();
    assert!(kinds.len() > 75, "{}", kinds.len());
    let data = json!([0.4, 0.9, 0.1, 0.7, 0.3, 0.8, 0.2, 0.6, 0.95, 0.5, 0.05]);
    let mut bad = vec![];
    for kind in kinds {
        let q = blocks.iter().find(|q| q["kind"] == kind).unwrap_or_else(|| panic!("no block {kind}"));
        let each = q["in"][0]["type"] == "N";
        for many in if each { vec![false, true] } else { vec![false] } {
            let (mut nodes, mut wires) = (vec![json!({ "id": "b", "kind": kind, "x": 700, "y": 100, "props": {}, "inputs": {} })], vec![]);
            for (k, p) in q["in"].as_array().unwrap().iter().enumerate() {
                let id = format!("i{k}");
                let array = p["type"].as_str().unwrap().starts_with('[') || many && k == 0;
                if !array && p.get("default").is_some_and(|d| !d.is_null()) { continue }
                let (kind, props) = if array { ("array_const", json!({ "type": "[dbl]", "value": data })) } else { ("num_const", json!({ "value": if kind == "acosh" { 1.5 } else { 0.7 }, "rep": "dbl" })) };
                nodes.push(json!({ "id": id, "kind": kind, "x": 40, "y": 60 * k, "props": props, "inputs": {} }));
                wires.push(json!({ "id": format!("w{id}"), "from": { "node": id, "port": "value" }, "to": { "node": "b", "port": p["name"] } }));
            }
            for (k, p) in q["out"].as_array().unwrap().iter().enumerate() {
                let id = format!("o{k}");
                let array = p["type"].as_str().unwrap().starts_with('[') || many;
                nodes.push(json!({ "id": id, "kind": if array { "array_indicator" } else { "num_indicator" }, "label": format!("Out {k}"), "x": 1500, "y": 60 * k, "props": {}, "inputs": {}, "panel": { "x": 20 + 200 * k, "y": 20 } }));
                wires.push(json!({ "id": format!("w{id}"), "from": { "node": "b", "port": p["name"] }, "to": { "node": id, "port": "value" } }));
            }
            let was = json!({ "nodes": nodes, "wires": wires });
            let (is, notes) = back(&was);
            if notes.iter().any(|n| n.starts_with("Left out") || n.contains("could not")) { bad.push(format!("{kind}: {notes:?}")); continue }
            let (a, b) = (shows(&was), shows(&is));
            let chance = kind.starts_with("rand_") || kind.ends_with("noise");
            let same = |a: &Value, b: &Value| if chance { a.as_array().unwrap().len() == b.as_array().unwrap().len() && b[3] != b[4] } else { near(a, b) };
            if a.len() != b.len() || !a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w))) { bad.push(format!("{kind} {many}: {a:?}\n   {b:?}")) }
        }
    }
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.iter().map(|b| b.chars().take(400).collect::<String>()).collect::<Vec<_>>().join("\n"));
}
fn near(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| near(a, b)),
        (Value::Number(a), Value::Number(b)) => { let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap()); (a - b).abs() <= 1e-9 * (1.0 + a.abs()) }
        _ => a == b,
    }
}

fn many(nodes: &[(&str, &str, Value, Value)], wires: &[(&str, &str, &str, &str)]) -> Value {
    json!({ "name": "Test",
        "nodes": nodes.iter().enumerate().map(|(k, (id, kind, props, inputs))| json!({ "id": id, "kind": kind, "label": id, "parent": null, "frame": 0, "x": 90 * k, "y": 100 + 40 * (k % 5), "props": props, "inputs": inputs, "panel": if *id == id.to_lowercase() { Value::Null } else { json!({ "x": 10, "y": 60 * k }) } })).collect::<Vec<_>>(),
        "wires": wires.iter().enumerate().map(|(k, (a, p, b, q))| json!({ "id": format!("w{k}"), "parent": null, "frame": 0, "from": { "node": a, "port": p }, "to": { "node": b, "port": q } })).collect::<Vec<_>>() })
}

#[test]
fn graphs_stay_graphs() {
    let table = json!({ "type": "[[dbl]]", "value": [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]] });
    let row = json!({ "type": "[dbl]", "value": [1.0, 2.0, 2.5, 4.0] });
    let none = json!({});
    let p = many(&[("t", "array_const", table, none.clone()), ("r", "array_const", row, none.clone()), ("n", "num_const", json!({ "value": 3.0 }), none.clone()), ("b", "bundle", json!({ "n": 2 }), none.clone()),
        ("Wave", "graph", json!({ "xlabel": "Time (s)", "ylabel": "Volts" }), none.clone()), ("Map", "intensity_graph", none.clone(), none.clone()), ("Pairs", "xy_graph", none.clone(), none.clone()), ("Roll", "chart", none.clone(), none.clone()),
        ("Hist", "stat_graph", json!({ "view": "histogram", "bins": 3 }), none.clone()), ("Bars", "stat_graph", json!({ "view": "columns" }), none.clone()), ("Box", "stat_graph", json!({ "view": "box" }), none.clone())],
        &[("r", "value", "Wave", "value"), ("t", "value", "Map", "value"), ("r", "value", "b", "element 0"), ("r", "value", "b", "element 1"), ("b", "cluster", "Pairs", "value"), ("n", "value", "Roll", "value"),
            ("r", "value", "Hist", "value"), ("r", "value", "Bars", "value"), ("t", "value", "Box", "value")]);
    let (is, notes) = back(&p);
    assert!(notes.iter().any(|n| n.contains("“Box”")) && !notes.iter().any(|n| n.contains("Left out") || n.contains("could not")), "{notes:?}");
    let nodes = is["nodes"].as_array().unwrap();
    let find = |l: &str| nodes.iter().find(|n| n["label"] == l).unwrap_or_else(|| panic!("no {l}"));
    let kinds = ["Wave", "Map", "Pairs", "Roll", "Hist", "Bars", "Box"].map(|l| find(l)["kind"].as_str().unwrap());
    assert_eq!(kinds, ["graph", "intensity_graph", "xy_graph", "chart", "xy_graph", "graph", "graph"]);
    assert_eq!((&find("Wave")["props"]["xlabel"], &find("Wave")["props"]["ylabel"]), (&json!("Time (s)"), &json!("Volts")));
    // Turned for LabVIEW, and turned back.
    assert!(!nodes.iter().any(|n| n["kind"] == "table_transpose"));
    let app = App::default();
    assert_eq!(app.call("check", json!({ "program": is })).unwrap()["problems"], json!([]));
    app.call("run", json!({ "program": is })).unwrap();
    let late = Instant::now() + Duration::from_secs(10);
    let s = loop { let s = app.call("snapshot", json!({})).unwrap(); if s["running"] == false { break s } assert!(Instant::now() < late); std::thread::sleep(Duration::from_millis(5)) };
    assert_eq!(s["failure"], Value::Null);
    let map = &s["values"][find("Map")["id"].as_str().unwrap()];
    assert_eq!((&map["nx"], &map["ny"], &map["z"]), (&json!(3), &json!(2), &json!([[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]])));
}

#[test]
fn arduino_blocks_become_visa() {
    let none = json!({});
    let v = |v: Value| json!({ "value": v });
    let chain = [("open", "arduino_open", json!({ "port": "Simulated" }), none.clone()), ("dw", "arduino_digital_write", none.clone(), json!({ "pin": 13 })), ("dr", "arduino_digital_read", none.clone(), json!({ "pin": 13 })),
        ("pwm", "arduino_pwm", none.clone(), none.clone()), ("ar", "arduino_analog_read", none.clone(), json!({ "pin": 5 })), ("all", "arduino_analog_many", none.clone(), json!({ "pins": 6 })), ("servo", "arduino_servo", none.clone(), none.clone()),
        ("tone", "arduino_tone", none.clone(), none.clone()), ("pulse", "arduino_pulse", none.clone(), none.clone()), ("far", "arduino_distance", none.clone(), none.clone()), ("count", "arduino_count", none.clone(), none.clone()),
        ("scan", "arduino_i2c_scan", none.clone(), none.clone()), ("regs", "arduino_i2c_read", none.clone(), json!({ "register": 9 })), ("info", "arduino_info", none.clone(), none.clone()), ("close", "arduino_close", none.clone(), none.clone())];
    let shown = [("Level", "bool_indicator", "dr", "level"), ("Volts", "num_indicator", "ar", "volts"), ("All", "array_indicator", "all", "volts"), ("Pulse", "num_indicator", "pulse", "µs (0: none)"), ("Far", "num_indicator", "far", "cm (NaN: none)"),
        ("Count", "num_indicator", "count", "count"), ("Found", "array_indicator", "scan", "addresses"), ("Regs", "array_indicator", "regs", "data"), ("Pins", "num_indicator", "info", "digital pins"), ("Step", "num_indicator", "info", "volts per step")];
    let mut nodes = chain.to_vec();
    nodes.extend([("pin", "num_const", json!({ "value": 9, "rep": "i32" }), none.clone()), ("duty", "num_const", v(json!(60.0)), none.clone()), ("on", "bool_const", v(json!(true)), none.clone())]);
    nodes.extend(shown.iter().map(|s| (s.0, s.1, none.clone(), none.clone())));
    let mut wires = vec![("on", "value", "dw", "level"), ("duty", "value", "servo", "angle °"), ("duty", "value", "tone", "Hz (0: off)"), ("pin", "value", "pwm", "pin"), ("duty", "value", "pwm", "duty %")];
    for w in chain.windows(2) { wires.extend([(w[0].0, "board", w[1].0, "board"), (w[0].0, "error out", w[1].0, "error in")]) }
    wires.extend(shown.iter().map(|s| (s.2, s.3, s.0, "value")));
    let was = many(&nodes, &wires);
    let (is, notes) = back(&was);
    assert!(notes.len() == 1 && notes[0].contains("sketch"), "{notes:?}");
    assert!(!is["nodes"].as_array().unwrap().iter().any(|n| n["kind"].as_str().unwrap().starts_with("arduino")));
    let port = is["nodes"].as_array().unwrap().iter().find(|n| n["kind"] == "str_control").unwrap();
    assert_eq!(port["props"]["value"], "Simulated");
    let (a, b) = (shows(&was), shows(&is));
    let same = |x: &Value, y: &Value| near(x, y) || matches!((x.as_f64(), y.as_f64()), (Some(x), Some(y)) if (x - y).abs() < 1e-5);
    for l in ["level", "volts", "pulse", "found", "regs", "pins", "step"] { let l = &l[..]; let k = a.keys().find(|k| k.to_lowercase() == l).unwrap(); assert!(same(&a[k], &b[k]), "{l}: {} and {}", a[k], b[k]) }
    assert_eq!(b["All"].as_array().map(Vec::len).or(b["All"]["n"].as_u64().map(|n| n as usize)), a["All"].as_array().map(Vec::len).or(a["All"]["n"].as_u64().map(|n| n as usize)));
    assert!((10.0..51.0).contains(&b["Far"].as_f64().unwrap()) && b["Count"].as_f64().unwrap() < 100.0);
}
