//! Programs written as LabVIEW VIs: read back, they must do the same.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};
use labcraft_engine::{api::App, vi, vi_write};

fn example(name: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(format!("../examples/{name}.labcraft")).unwrap()).unwrap()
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
    app.call("run", json!({ "program": p })).unwrap();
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

/// Starting values do not go into a VI, so they are set again.
fn set_again(p: &mut Value, from: &Value) {
    for n in p["nodes"].as_array_mut().unwrap() {
        let of = from["nodes"].as_array().unwrap().iter().find(|q| q["label"] == n["label"] && q["kind"] == n["kind"] && q["kind"].as_str().unwrap().ends_with("_control"));
        if let Some(q) = of { n["props"]["value"] = q["props"]["value"].clone() }
    }
}

#[test]
fn programs_do_the_same_after_a_vi() {
    let mut ran = 0;
    for name in ["maths-fibonacci", "maths-pi", "maths-solve", "electro-led", "case-thermostat", "basics-logic", "sim-lorenz"] {
        let mut was = example(name);
        // As numbers, graphs can be compared too.
        was["nodes"].as_array_mut().unwrap().iter_mut().filter(|n| n["kind"] == "graph").for_each(|n| n["kind"] = json!("array_indicator"));
        let (mut is, notes) = back(&was);
        assert!(!notes.iter().any(|n| n.starts_with("Left out")), "{name}: {notes:?}");
        set_again(&mut is, &was);
        let endless = was["nodes"].as_array().unwrap().iter().any(|n| n["props"]["style"] == "stop");
        if endless { continue }
        ran += 1;
        let chance = was["nodes"].as_array().unwrap().iter().any(|n| n["kind"] == "random");
        let (a, b) = (shows(&was), shows(&is));
        assert!(!a.is_empty(), "{name} shows nothing");
        println!("{name}: {} values compared", a.len());
        for (label, v) in &a {
            assert!(b.contains_key(label), "{name}: {label} is missing");
            assert!(chance || v == &b[label], "{name}: {label} was {v} and is {}", b[label]);
        }
    }
    println!("{ran} ran to their end");
    assert!(ran >= 4, "only {ran} ran to their end");
}

#[test]
fn what_cannot_be_written_is_said() {
    let (p, notes) = back(&example("arduino-tune"));
    assert!(notes[0].starts_with("Left out") && notes[0].contains("Tone"), "{notes:?}");
    assert!(notes.iter().any(|n| n.contains("One beat (ms) = 350")), "{notes:?}");
    assert!(!p["nodes"].as_array().unwrap().is_empty());
}

#[test]
fn a_vi_from_elsewhere_is_never_replaced() {
    let at = std::env::temp_dir().join(format!("labcraft-write-{}.vi", std::process::id()));
    std::fs::write(&at, b"from LabVIEW").unwrap();
    let p = example("maths-pi");
    assert!(vi_write::save(&p, &at, false).unwrap_err().contains("not written by LabCraft"));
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
    let at = std::env::temp_dir().join(format!("labcraft-pipe-{}.txt", std::process::id()));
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
