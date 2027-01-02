//! Runs every example for a moment. In a file of its own, so that the tests
//! that measure time do not share the processor with it.
use vicraft_engine::api::App;
use serde_json::{Value, json};
use std::time::Duration;

/// Those that end by themselves, and those that go on until they are stopped.
#[test]
fn every_example_runs_without_an_error() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../examples");
    let all: Vec<_> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "vicraft"))
        // These write in the home folder.
        .filter(|f| !["data-log", "basics-file", "pi-diary"].contains(&f.file_stem().unwrap().to_str().unwrap())).collect();
    let bad = &std::sync::atomic::AtomicUsize::new(0);
    for some in all.chunks(8) {
        std::thread::scope(|t| for f in some {
            t.spawn(move || {
                let app = App::default();
                app.call("run", json!({ "program": serde_json::from_str::<Value>(&std::fs::read_to_string(f).unwrap()).unwrap() })).unwrap();
                std::thread::sleep(Duration::from_millis(400));
                let s = app.call("snapshot", json!({})).unwrap();
                if s["failure"] != json!(null) { eprintln!("BAD {}: {}", f.display(), s["failure"]["message"]); bad.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }
                if s["running"] == true { app.call("abort", json!({})).unwrap(); }
            });
        });
    }
    assert_eq!(bad.load(std::sync::atomic::Ordering::Relaxed), 0);
}

/// Each block alone, fed with constants of the right types, does not bring the
/// engine down. What needs a board, a port, a file or a cluster is tested elsewhere.
#[test]
fn every_block_runs_by_itself() {
    let mut bad: Vec<String> = vec![];
    let list: Value = serde_json::from_str(include_str!("../catalogue.json")).unwrap();
    let list = list.as_array().or(list["nodes"].as_array()).unwrap();
    let mut tried = 0;
    for s in list {
        let kind = s["kind"].as_str().unwrap();
        let table = s["in"].as_array().unwrap().iter().any(|p| p["type"] == "[[dbl]]");
        let feed = |t: &str| Some(match t {
            "N" | "dbl" | "E" | "T" | "rep" => ("num_const", json!({"value": 2.5, "rep": "dbl"})),
            "i32" => ("num_const", json!({"value": 2, "rep": "i32"})),
            "L" | "bool" => ("bool_const", json!({"value": true})),
            "str" => ("str_const", json!({"value": "a,b"})),
            "[[dbl]]" => ("array_const", json!({"type": "[[dbl]]", "value": [[4, 1, 2], [1, 3, 0], [2, 0, 5]]})),
            "[dbl]" if table || ["cross", "rotate_3d"].contains(&kind) => ("array_const", json!({"type": "[dbl]", "value": [3.0, 1.0, 2.0]})),
            "[dbl]" if kind.starts_with("sig_") => ("array_const", json!({"type": "[dbl]", "value": (0..200).map(|k| (k as f64 * 0.31).sin() + (k % 7) as f64 + 1.5).collect::<Vec<_>>()})),
            "[dbl]" | "[T]" => ("array_const", json!({"type": "[dbl]", "value": [3.0, 1.0, 2.0, 5.0, 4.0]})),
            "[i32]" => ("array_const", json!({"type": "[i32]", "value": [65, 66]})),
            "[bool]" => ("array_const", json!({"type": "[bool]", "value": [true, false]})),
            "[str]" => ("array_const", json!({"type": "[str]", "value": ["a", "b"]})),
            "cdb" => ("num_const", json!({"value": "3 - 4i", "rep": "cdb"})),
            "[cdb]" => ("array_const", json!({"type": "[dbl]", "value": [1.0, 2.0, 0.0, 4.0]})),
            "K" => ("num_const", json!({"value": 2.0, "rep": "dbl"})),
            "[K]" => ("array_const", json!({"type": "[dbl]", "value": [3.0, 1.0, 2.0, 5.0, 4.0]})),
            "any" if kind.starts_with("variant_") => ("str_const", json!({"value": "x"})),
            "map[K,T]" => ("map_build", json!({})),
            "set[K]" => ("set_build", json!({})),
            "variant" => ("variant_make", json!({})),
            _ => return None,
        });
        let ins = s["in"].as_array().unwrap();
        if s["out"].as_array().unwrap().is_empty() || kind.starts_with("file_") || ["dlg_", "local_", "prop_", "sys_", "python_"].iter().any(|k| kind.starts_with(k)) /* they wait for an answer, or need more than this */ || kind == "str_format" /* its values are added one by one: see texts.rs */ || kind == "sig_wavelet_back" /* takes only what Wavelet Transform gives */ || ["array_build", "bundle", "index_bundle", "cluster_array", "str_concat", "wire_in", "subvi"].contains(&kind) || ins.iter().any(|p| feed(p["type"].as_str().unwrap()).is_none()) { continue; }
        let node = |id: String, kind: &str, props: Value| json!({"id": id, "kind": kind, "x": 0, "y": 0, "parent": null, "frame": 0, "label": "", "props": props, "inputs": {}});
        let mut nodes = vec![node("it".into(), kind, if s["props"].is_null() { json!({}) } else { s["props"].clone() })];
        let mut wires = Vec::new();
        for (k, p) in ins.iter().enumerate() {
            // Left open, an input has its own value; a formula knows its names.
            if (p["type"] == "str" || kind.starts_with("sig_")) && !p["default"].is_null() { continue; }
            let (from, props) = match p["name"].as_str().unwrap() {
                "Base64" => ("str_const", json!({"value": "SGVsbG8="})),
                "input string" if kind == "str_scan" => ("str_const", json!({"value": "21.5 C"})),
                "date/time string" => ("str_const", json!({"value": "2026-05-04 10:20:30"})),
                "JSON" => ("str_const", json!({"value": "[3, 4]"})),
                "formulas" => ("array_const", json!({"type": "[str]", "value": ["y1", "-y0"]})),
                "start values" | "start" if p["type"] == "[dbl]" => ("array_const", json!({"type": "[dbl]", "value": [1, 0]})),
                "first guess" => ("array_const", json!({"type": "[dbl]", "value": [1, 1, 1]})),
                "end" if kind == "find_zero" => ("num_const", json!({"value": 0, "rep": "dbl"})),
                _ => feed(p["type"].as_str().unwrap()).unwrap(),
            };
            nodes.push(node(format!("c{k}"), from, props));
            // A map, a set or a variant is made first.
            let made: &[&str] = match from { "map_build" => &["keys", "values"], "set_build" => &["elements"], "variant_make" => &["value"], _ => &[] };
            for (j, q) in made.iter().enumerate() {
                nodes.push(node(format!("c{k}m{j}"), "array_const", json!({"type": "[dbl]", "value": [3.0, 1.0, 2.0, 5.0, 4.0]})));
                wires.push(json!({"id": format!("w{k}m{j}"), "parent": null, "frame": 0, "from": {"node": format!("c{k}m{j}"), "port": "value"}, "to": {"node": format!("c{k}"), "port": q}}));
            }
            let port = match from { "map_build" => "map", "set_build" => "set", "variant_make" => "variant", _ => "value" };
            wires.push(json!({"id": format!("w{k}"), "parent": null, "frame": 0, "from": {"node": format!("c{k}"), "port": port}, "to": {"node": "it", "port": p["name"]}}));
        }
        let app = App::default();
        app.call("run", json!({"program": {"format": "vicraft", "version": 1, "name": kind, "nodes": nodes, "wires": wires}})).unwrap_or_else(|e| panic!("{kind}: {e}"));
        let s = loop {
            let s = app.call("snapshot", json!({})).unwrap();
            if s["running"] == false { break s; }
            std::thread::sleep(Duration::from_millis(1));
        };
        if !s["failure"].is_null() { bad.push(format!("{kind}: {}", s["failure"]["message"])); }
        tried += 1;
    }
    assert!(bad.is_empty(), "{bad:#?}");
    assert!(tried > 350, "only {tried} blocks tried");
}
