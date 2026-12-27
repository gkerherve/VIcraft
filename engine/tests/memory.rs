//! Blocks that remember: Feedback Node and Elapsed Time. And Stop, and the bits of a number.
use serde_json::{Value as Json, json};
use std::time::{Duration, Instant};
use vicraft_engine::{api::App, vi, vi_write};

fn program(nodes: Json, wires: &[&str]) -> Json {
    let nodes: Vec<Json> = nodes.as_array().unwrap().iter().map(|n| {
        let mut v = json!({"id": n[0], "kind": n[1], "label": n[0], "x": 300, "y": 200, "parent": n.get(3).cloned().unwrap_or(Json::Null), "frame": n.get(4).cloned().unwrap_or(json!(0)), "inputs": {}, "props": n[2]});
        if let Some(q) = n[2].get("inputs") { v["inputs"] = q.clone() }
        if ["for", "while", "case"].contains(&n[1].as_str().unwrap()) { v["w"] = json!(500); v["h"] = json!(300); v["tunnels"] = n[2]["tunnels"].clone(); if v["tunnels"].is_null() { v["tunnels"] = json!([]) } }
        v
    }).collect();
    let end = |s: &str| { let (a, b) = s.split_once('.').unwrap(); json!({"node": a, "port": b}) };
    let wires: Vec<Json> = wires.iter().enumerate().map(|(k, w)| {
        // "a.port > b.port", and @loop for wires that begin at the loop they are in.
        let (w, home) = w.split_once(" @").map_or((*w, None), |(w, h)| (w, Some(h)));
        let (a, b) = w.split_once(" > ").unwrap();
        let from = nodes.iter().find(|n| n["id"] == a.split_once('.').unwrap().0).unwrap();
        let (parent, frame) = match home { Some(h) => (json!(h), json!(0)), None => (from["parent"].clone(), from["frame"].clone()) };
        json!({"id": format!("w{k}"), "parent": parent, "frame": frame, "from": end(a), "to": end(b)})
    }).collect();
    json!({"format": "vicraft", "version": 1, "name": "t", "nodes": nodes, "wires": wires})
}
fn run(p: &Json) -> Json {
    let app = App::default();
    let bad = app.call("check", json!({"program": p})).unwrap()["problems"].clone();
    assert_eq!(bad, json!([]));
    app.call("run", json!({"program": p})).unwrap();
    let from = Instant::now();
    loop {
        let s = app.call("snapshot", json!({})).unwrap();
        if s["running"] == false { assert_eq!(s["failure"], Json::Null); return s["values"].clone() }
        assert!(from.elapsed().as_secs() < 20, "it does not end");
        std::thread::sleep(Duration::from_millis(1));
    }
}
/// The same program after it has been a VI.
fn as_vi(p: &Json) -> Json {
    let (bytes, notes) = vi_write::write(p, "Test").unwrap();
    assert!(!notes.iter().any(|n| n.starts_with("Left out") || n.contains("could not")), "{notes:?}");
    let r = vi::open(&bytes, "Test", std::path::Path::new("Test.vi"), &mut |_, _| None).unwrap();
    assert_eq!(r["notes"], json!([]));
    r["program"].clone()
}
fn shown(p: &Json, label: &str) -> Json {
    let id = p["nodes"].as_array().unwrap().iter().find(|n| n["label"] == label && n["panel"].is_object() || n["id"] == label).unwrap_or_else(|| panic!("no {label}"))["id"].clone();
    run(p)[id.as_str().unwrap()].clone()
}
/// A value of each turn: what a Feedback Node gives in a loop of six.
fn delayed(delay: i32, start: Option<f64>) -> Json {
    let mut wires = vec!["n.value > f.N", "f.i > d.x @f", "d.dbl > k.new value", "k.value > f.o:a", "f.o:b > a.value"];
    if start.is_some() { wires.push("s.value > k.initial value") }
    let mut nodes = json!([["n", "num_const", {"value": 6, "rep": "i32"}], ["f", "for", {"tunnels": [{"id": "o", "kind": "out", "y": 40, "index": true}]}],
        ["d", "to_dbl", {}, "f"], ["k", "feedback", {"delay": delay}, "f"], ["a", "array_indicator", {}]]);
    if let Some(v) = start { nodes.as_array_mut().unwrap().push(json!(["s", "num_const", {"value": v, "rep": "dbl"}, "f"])) }
    let mut p = program(nodes, &wires);
    p["nodes"].as_array_mut().unwrap().iter_mut().find(|n| n["id"] == "a").unwrap()["panel"] = json!({"x": 0, "y": 0, "w": 100, "h": 100});
    p
}

#[test]
fn a_feedback_node_gives_what_it_was_given_before() {
    for (delay, start, want) in [(1, None, [0., 0., 1., 2., 3., 4.]), (1, Some(9.0), [9., 0., 1., 2., 3., 4.]), (2, Some(7.0), [7., 7., 0., 1., 2., 3.]), (6, None, [0.; 6])] {
        let p = delayed(delay, start);
        assert_eq!(run(&p)["a"], json!(want));
        assert_eq!(shown(&as_vi(&p), "a"), json!(want), "after a VI");
    }
}
#[test]
fn it_holds_a_sum_with_no_shift_register() {
    // 0 + 1 + … + 9: its value goes back through an Add.
    let p = program(json!([["n", "num_const", {"value": 10, "rep": "i32"}], ["f", "for", {"tunnels": [{"id": "o", "kind": "out", "y": 40, "index": false}]}],
        ["add", "add", {}, "f"], ["k", "feedback", {"delay": 1}, "f"], ["z", "num_const", {"value": 0, "rep": "i32"}, "f"], ["a", "num_indicator", {"rep": "i32"}]]),
        &["n.value > f.N", "f.i > add.x @f", "k.value > add.y", "add.x+y > k.new value", "z.value > k.initial value", "add.x+y > f.o:a", "f.o:b > a.value"]);
    assert_eq!(run(&p)["a"], json!(45.0));
}
#[test]
fn it_keeps_its_value_in_a_case_that_does_not_run() {
    // Counts the turns in which the case is true: 0, 2, 4, 6, 8.
    let p = program(json!([["n", "num_const", {"value": 10, "rep": "i32"}],
        ["f", "for", {"tunnels": [{"id": "o", "kind": "out", "y": 40, "index": true}]}],
        ["two", "num_const", {"value": 2, "rep": "i32"}, "f"], ["q", "quotient", {}, "f"], ["e", "eq0", {}, "f"],
        ["c", "case", {"frames": ["True", "False"], "tunnels": [{"id": "v", "kind": "out", "y": 40}]}, "f"],
        ["one", "inc", {}, "c", 0], ["k", "feedback", {"delay": 1}, "c", 0], ["z", "num_const", {"value": 0, "rep": "i32"}, "c", 0], ["no", "num_const", {"value": -1, "rep": "i32"}, "c", 1], ["a", "array_indicator", {}]]),
        &["n.value > f.N", "f.i > q.x @f", "two.value > q.y", "q.remainder > e.x", "e.result > c.?", "k.value > one.x", "one.x+1 > k.new value", "z.value > k.initial value", "one.x+1 > c.v:a", "no.value > c.v:a", "c.v:b > f.o:a", "f.o:b > a.value"]);
    assert_eq!(run(&p)["a"], json!([1, -1, 2, -1, 3, -1, 4, -1, 5, -1]));
}
fn lasts(reset: bool) -> Json {
    let mut p = program(json!([["w", "while", {"tunnels": [{"id": "o", "kind": "out", "y": 40, "index": false}]}],
        ["ms", "num_const", {"value": 5, "rep": "i32"}, "w"], ["wait", "wait", {}, "w"],
        ["e", "elapsed", {"inputs": {"time target": 0.1, "reset": reset}}, "w"], ["ge", "ge", {"inputs": {"y": 40}}, "w"], ["lim", "num_const", {"value": 40, "rep": "i32"}, "w"],
        ["or", "or", {}, "w"], ["t", "num_indicator", {"rep": "dbl"}]]),
        &["ms.value > wait.milliseconds", "w.i > ge.x @w", "lim.value > ge.y", "e.time has elapsed > or.x", "ge.result > or.y", "or.result > w.stop", "e.elapsed time > w.o:a", "w.o:b > t.value"]);
    p["nodes"].as_array_mut().unwrap().last_mut().unwrap()["panel"] = json!({"x": 0, "y": 0, "w": 100, "h": 40});
    p
}
#[test]
fn elapsed_time_tells_when_its_time_is_over() {
    let p = lasts(false);
    for p in [p.clone(), as_vi(&p)] {
        let t = shown(&p, "t").as_f64().unwrap();
        assert!((0.1..0.6).contains(&t), "{t}");
    }
    // Reset at every turn it never gets there.
    let t = shown(&lasts(true), "t").as_f64().unwrap();
    assert!(t < 0.05, "{t}");
}
#[test]
fn stop_ends_everything() {
    // Neither loop would end by itself.
    let p = |go: bool| program(json!([["a", "while", {}], ["no", "bool_const", {"value": false}, "a"], ["b", "while", {}], ["no2", "bool_const", {"value": !go}, "b"], ["s", "stop_all", {"inputs": {"stop?": go}}, "b"],
        ["ms", "num_const", {"value": 1, "rep": "i32"}, "a"], ["w", "wait", {}, "a"]]), &["no.value > a.stop", "no2.value > b.stop", "ms.value > w.milliseconds"]);
    run(&p(true));
    // With False it does nothing: the first loop goes on.
    let app = App::default();
    app.call("run", json!({"program": p(false)})).unwrap();
    std::thread::sleep(Duration::from_millis(80));
    assert_eq!(app.call("snapshot", json!({})).unwrap()["running"], true);
    app.call("abort", json!({})).unwrap();
}
#[test]
fn a_number_is_made_of_bits() {
    let p = program(json!([["n", "num_const", {"value": 13, "rep": "i32"}], ["b", "num_to_bits", {"inputs": {"how many": 8}}], ["a", "array_indicator", {}], ["m", "bits_to_num", {}], ["r", "num_indicator", {"rep": "i32"}],
        ["neg", "num_const", {"value": -2, "rep": "i32"}], ["b2", "num_to_bits", {}], ["m2", "bits_to_num", {}], ["r2", "num_indicator", {"rep": "i32"}]]),
        &["n.value > b.number", "b.Boolean array > a.value", "b.Boolean array > m.Boolean array", "m.number > r.value", "neg.value > b2.number", "b2.Boolean array > m2.Boolean array", "m2.number > r2.value"]);
    let v = run(&p);
    assert_eq!((&v["a"], &v["r"], &v["r2"]), (&json!([true, false, true, true, false, false, false, false]), &json!(13.0), &json!(-2.0)));
}
#[test]
fn an_array_keeps_its_type_when_an_element_is_replaced() {
    let p = program(json!([["l", "array_const", {"type": "[i32]", "value": [1, 2, 3]}], ["i", "num_const", {"value": 1, "rep": "i32"}], ["x", "num_const", {"value": 7.6, "rep": "dbl"}], ["r", "array_replace", {}], ["a", "array_indicator", {}]]),
        &["l.value > r.array", "i.value > r.index", "x.value > r.new element", "r.array > a.value"]);
    assert_eq!(run(&p)["a"], json!([1, 8, 3]));
}
#[test]
fn the_clock_goes_on_after_a_vi() {
    let mut p = program(json!([["w", "while", {"tunnels": [{"id": "o", "kind": "out", "y": 40, "index": false}]}], ["ms", "num_const", {"value": 5, "rep": "i32"}, "w"], ["wait", "wait", {}, "w"],
        ["t", "time", {}, "w"], ["lim", "num_const", {"value": 0.1, "rep": "dbl"}, "w"], ["ge", "ge", {}, "w"], ["s", "num_indicator", {"rep": "dbl"}]]),
        &["ms.value > wait.milliseconds", "t.seconds > ge.x", "lim.value > ge.y", "ge.result > w.stop", "t.seconds > w.o:a", "w.o:b > s.value"]);
    p["nodes"].as_array_mut().unwrap().last_mut().unwrap()["panel"] = json!({"x": 0, "y": 0, "w": 100, "h": 40});
    let t = shown(&as_vi(&p), "s").as_f64().unwrap();
    assert!((0.1..0.6).contains(&t), "{t}");
}
