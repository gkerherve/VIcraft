//! Local variables: controls and indicators read and written with no wire.
use serde_json::{Value as Json, json};
use vicraft_engine::api::App;

/// Nodes [id, kind, props, parent], wires "a.port > b.port" in the diagram of the first one's parent.
fn program(nodes: Json, wires: &[&str]) -> Json {
    let nodes: Vec<Json> = nodes.as_array().unwrap().iter().map(|n| json!({"id": n[0], "kind": n[1], "label": n[0], "x": 0, "y": 0, "parent": n.get(3).cloned().unwrap_or(Json::Null), "frame": 0, "inputs": {}, "props": n.get(2).cloned().unwrap_or(json!({}))})).collect();
    let end = |s: &str| { let (a, b) = s.split_once('.').unwrap(); json!({"node": a, "port": b}) };
    let wires: Vec<Json> = wires.iter().enumerate().map(|(k, w)| {
        let (a, b) = w.split_once(" > ").unwrap();
        let parent = nodes.iter().find(|n| n["id"] == a.split_once('.').unwrap().0).unwrap()["parent"].clone();
        json!({"id": format!("w{k}"), "parent": parent, "frame": 0, "from": end(a), "to": end(b)})
    }).collect();
    json!({"format": "vicraft", "version": 1, "name": "t", "nodes": nodes, "wires": wires})
}
fn run(p: &Json, while_running: impl Fn(&App)) -> Result<Json, String> {
    let app = App::default();
    let bad = app.call("check", json!({"program": p}))?["problems"].clone();
    if bad != json!([]) { return Err(bad.to_string()); }
    app.call("run", json!({"program": p}))?;
    while_running(&app);
    let from = std::time::Instant::now();
    loop {
        let s = app.call("snapshot", json!({}))?;
        if s["running"] == false { return if s["failure"].is_null() { Ok(s["values"].clone()) } else { Err(s["failure"]["message"].to_string()) }; }
        assert!(from.elapsed().as_secs() < 20, "it does not end");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}
fn of(id: &str) -> Json { json!({"of": id}) }

#[test]
fn they_read_and_write() {
    // Whole numbers stay whole; a control takes a value; an indicator with no wire gets one.
    let p = program(json!([["n", "num_control", {"value": 7, "rep": "i32"}], ["r", "local_read", of("n")], ["a", "num_indicator", {"rep": "i32"}],
        ["c", "num_const", {"value": 2.5, "rep": "dbl"}], ["w", "local_write", of("x")], ["x", "num_control", {"value": 0, "rep": "dbl"}],
        ["l", "array_const", {"type": "[dbl]", "value": [1, 2]}], ["wl", "local_write", of("list")], ["list", "array_indicator"],
        ["t", "str_control", {"value": "hello"}], ["rt", "local_read", of("t")], ["wt", "local_write", of("s")], ["s", "str_indicator"]]),
        &["r.value > a.value", "c.value > w.value", "l.value > wl.value", "rt.value > wt.value"]);
    let v = run(&p, |_| ()).unwrap();
    assert_eq!((&v["a"], &v["x"], &v["list"], &v["s"]), (&json!(7.0), &json!(2.5), &json!([1.0, 2.0]), &json!("hello")));
}

#[test]
fn one_button_ends_two_loops() {
    let p = program(json!([["one", "while"], ["two", "while"], ["stop", "bool_control", {"value": false, "action": "switch"}, "one"], ["again", "local_read", of("stop"), "two"],
        ["m1", "wait", {}, "one"], ["m2", "wait", {}, "two"]]), &["stop.value > one.stop", "again.value > two.stop"]);
    run(&p, |app| {
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert_eq!(app.call("snapshot", json!({})).unwrap()["running"], true);
        app.call("set", json!({"id": "stop", "value": true})).unwrap();
    }).unwrap();
}

#[test]
fn mistakes_are_named() {
    let bad = |nodes: Json, wires: &[&str]| run(&program(nodes, wires), |_| ()).unwrap_err();
    assert!(bad(json!([["r", "local_read", of("")], ["a", "num_indicator"]]), &["r.value > a.value"]).contains("choose which"));
    assert!(bad(json!([["r", "local_read", of("gone")], ["a", "num_indicator"]]), &["r.value > a.value"]).contains("not on the front panel any more"));
    assert!(bad(json!([["b", "bool_control", {"action": "latch", "value": false}], ["r", "local_read", of("b")], ["a", "bool_indicator"]]), &["r.value > a.value"]).contains("springs back"));
    assert!(bad(json!([["s", "str_control", {"value": ""}], ["n", "num_const", {"value": 1}], ["w", "local_write", of("s")]]), &["n.value > w.value"]).contains("string"));
    assert!(bad(json!([["g", "graph"], ["r", "local_read", of("g")]]), &[]).contains("written"));
}

#[test]
fn property_nodes() {
    let prop = |of: &str, prop: &str| json!({"of": of, "prop": prop});
    let p = program(json!([["n", "num_control", {"value": 7, "rep": "dbl", "min": 0, "max": 50}], ["f", "bool_const", {"value": false}], ["v", "prop_set", prop("n", "visible")],
        ["i", "num_const", {"value": 80, "rep": "i32"}], ["m", "prop_set", prop("n", "max")], ["g", "prop_get", prop("n", "min")], ["a", "num_indicator", {"rep": "dbl"}],
        ["l", "prop_get", prop("n", "label")], ["s", "str_indicator"]]), &["f.value > v.value", "i.value > m.value", "g.value > a.value", "l.value > s.value"]);
    let app = App::default();
    assert_eq!(app.call("check", json!({"program": p})).unwrap()["problems"], json!([]));
    app.call("run", json!({"program": p})).unwrap();
    let s = loop {
        let s = app.call("snapshot", json!({})).unwrap();
        if s["running"] == false { break s }
        std::thread::sleep(std::time::Duration::from_millis(1));
    };
    // What is only read is not sent, and nothing of it is a value of the panel.
    assert_eq!(s["looks"], json!({"n": {"visible": false, "max": 80.0}}));
    assert_eq!((&s["values"]["a"], &s["values"]["s"], s["values"].as_object().unwrap().len()), (&json!(0.0), &json!("n"), 3));
    let bad = |p: Json| run(&program(json!([["b", "bool_const", {"value": true}], ["n", "num_control", {"value": 7, "rep": "dbl"}], ["v", "prop_set", p]]), &["b.value > v.value"]), |_| ()).unwrap_err();
    assert!(bad(prop("gone", "visible")).contains("belongs to"));
    assert!(bad(prop("n", "nonsense")).contains("choose a property"));
    assert!(bad(prop("n", "label")).contains("string"));
}

/// Local variables in a sub-VI: its own memory, set anew by each call.
#[test]
fn they_work_in_a_sub_vi() {
    let node = |v: Json| { let p = program(json!([v]), &[]); p["nodes"][0].clone() };
    let mut inner = program(json!([["x", "num_control", {"value": 3, "rep": "dbl"}], ["r", "local_read", of("x")], ["i", "inc"], ["w", "local_write", of("x")], ["n", "num_const", {"value": 3, "rep": "i32"}],
        ["f", "for", {}], ["y", "num_indicator", {"rep": "dbl"}], ["gone", "num_indicator", {"rep": "dbl"}], ["wy", "local_write", of("gone")]]), &["n.value > f.N", "x.value > wy.value"]);
    for n in inner["nodes"].as_array_mut().unwrap() {
        if ["r", "i", "w"].contains(&n["id"].as_str().unwrap()) { n["parent"] = json!("f") }
        if n["id"] == "f" { n["w"] = json!(200); n["h"] = json!(100); n["tunnels"] = json!([{"id": "o", "kind": "out", "y": 20, "index": false}]) }
    }
    for (k, (p, a, ap, b, bp)) in [(Some("f"), "r", "value", "i", "x"), (Some("f"), "i", "x+1", "w", "value"), (Some("f"), "i", "x+1", "f", "o:a"), (None, "f", "o:b", "y", "value")].into_iter().enumerate() {
        inner["wires"].as_array_mut().unwrap().push(json!({"id": format!("z{k}"), "parent": p, "frame": 0, "from": {"node": a, "port": ap}, "to": {"node": b, "port": bp}}));
    }
    let mut sub = node(json!(["s", "subvi", {}]));
    sub["props"] = json!({ "sub": "k" });
    let mut p = program(json!([["c", "num_const", {"value": 10, "rep": "dbl"}], ["a", "num_indicator", {"rep": "dbl"}], ["b", "num_indicator", {"rep": "dbl"}], ["g", "num_indicator", {"rep": "dbl"}]]), &[]);
    let mut other = sub.clone();
    other["id"] = json!("s2");
    p["nodes"].as_array_mut().unwrap().extend([sub, other]);
    for (k, (a, ap, b, bp)) in [("c", "value", "s", "x"), ("s", "y", "a", "value"), ("s2", "y", "b", "value"), ("s", "gone", "g", "value")].into_iter().enumerate() {
        p["wires"].as_array_mut().unwrap().push(json!({"id": format!("w{k}"), "parent": null, "frame": 0, "from": {"node": a, "port": ap}, "to": {"node": b, "port": bp}}));
    }
    p["subs"] = json!({"k": {"name": "count", "nodes": inner["nodes"], "wires": inner["wires"]}});
    let v = run(&p, |_| ()).unwrap();
    // Three times one more; with no wire it starts at its own 3.
    assert_eq!((&v["a"], &v["b"], &v["g"]), (&json!(13.0), &json!(6.0), &json!(10.0)));
}

/// Cursors of a graph: each sits on a point; Property Nodes read and move them, and so does the mouse.
#[test]
fn cursors() {
    let prop = |prop: &str, k: i32| json!({"of": "g", "prop": prop, "cursor": k});
    let p = program(json!([["x", "array_const", {"type": "[dbl]", "value": [10, 20, 30, 40, 50]}], ["y", "array_const", {"type": "[dbl]", "value": [1, 4, 9, 16, 25]}], ["b", "bundle", {"n": 2}],
        ["g", "xy_graph", {"cursors": 2}], ["i", "num_const", {"value": 3, "rep": "i32"}], ["s", "prop_set", prop("cursor_index", 1)],
        ["rx", "prop_get", prop("cursor_x", 1)], ["ax", "num_indicator", {"rep": "dbl"}], ["ri", "prop_get", prop("cursor_index", 1)], ["ai", "num_indicator", {"rep": "i32"}]]),
        &["x.value > b.element 0", "y.value > b.element 1", "b.cluster > g.value", "i.value > s.value", "rx.value > ax.value", "ri.value > ai.value"]);
    let app = App::default();
    assert_eq!(app.call("check", json!({"program": p})).unwrap()["problems"], json!([]));
    app.call("run", json!({"program": p})).unwrap();
    let done = || loop {
        let s = app.call("snapshot", json!({})).unwrap();
        if s["running"] == false { break s }
        std::thread::sleep(std::time::Duration::from_millis(1));
    };
    // The first stands a third of the way along, the second where the program put it.
    assert_eq!(done()["looks"]["g"]["cursors"], json!([0.0, 20.0, 4.0, 1.0, 40.0, 16.0, 3.0]));
    // Dragged to 33, it goes to the nearest point and is the active one.
    app.call("set", json!({"id": "g\u{1f}cursors", "value": [1, 33.0]})).unwrap();
    assert_eq!(done()["looks"]["g"]["cursors"], json!([1.0, 20.0, 4.0, 1.0, 30.0, 9.0, 2.0]));
    let bad = run(&program(json!([["n", "num_control", {"value": 7, "rep": "dbl"}], ["r", "prop_get", prop("cursor_x", 0)], ["a", "num_indicator", {"rep": "dbl"}]]).as_array().map(|v| { let mut v = v.clone(); v[1][2]["of"] = json!("n"); json!(v) }).unwrap(), &["r.value > a.value"]), |_| ()).unwrap_err();
    assert!(bad.contains("has cursors"));
}
