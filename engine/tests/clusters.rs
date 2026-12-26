//! Clusters by name, clusters and arrays, JSON.
use serde_json::{Value as Json, json};
use vicraft_engine::api::App;
use vicraft_engine::value::Type;

/// Runs a program of nodes [id, kind, props] and wires "a.port > b.port"; gives the indicators' values.
fn run(nodes: Json, wires: &[&str]) -> Result<Json, String> {
    let nodes: Vec<Json> = nodes.as_array().unwrap().iter().map(|n| json!({"id": n[0], "kind": n[1], "label": n[0], "x": 0, "y": 0, "parent": null, "frame": 0, "inputs": {}, "props": n.get(2).cloned().unwrap_or(json!({}))})).collect();
    let end = |s: &str| { let (a, b) = s.split_once('.').unwrap(); json!({"node": a, "port": b}) };
    let wires: Vec<Json> = wires.iter().enumerate().map(|(k, w)| { let (a, b) = w.split_once(" > ").unwrap(); json!({"id": format!("w{k}"), "parent": null, "frame": 0, "from": end(a), "to": end(b)}) }).collect();
    let program = json!({"format": "vicraft", "version": 1, "name": "t", "nodes": nodes, "wires": wires});
    let app = App::default();
    let bad = app.call("check", json!({"program": program}))?["problems"].clone();
    if bad != json!([]) { return Err(bad.to_string()); }
    app.call("run", json!({"program": program}))?;
    loop {
        let s = app.call("snapshot", json!({}))?;
        if s["running"] == false { return if s["failure"].is_null() { Ok(s["values"].clone()) } else { Err(s["failure"]["message"].to_string()) }; }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}
const TYPE: &str = "{Name:str,Speed:dbl,On:bool}";

#[test]
fn elements_go_by_name() {
    let given = json!(["c", "cluster_control", {"type": TYPE, "value": ["a", 2.5, true]}]);
    let v = run(json!([given, ["u", "unbundle_name", {"names": ["On", "Name"]}], ["on", "bool_indicator"], ["name", "str_indicator"],
        ["n", "num_const", {"value": 7, "rep": "i32"}], ["b", "bundle_name", {"names": ["Speed"]}], ["all", "cluster_indicator"]]),
        &["c.value > u.cluster", "u.element 0 > on.value", "u.element 1 > name.value", "c.value > b.cluster", "n.value > b.element 0", "b.new cluster > all.value"]).unwrap();
    assert_eq!((&v["on"], &v["name"], &v["all"]), (&json!(true), &json!("a"), &json!(["a", 7.0, true])));
    let wrong = run(json!([given, ["u", "unbundle_name", {"names": ["Weight"]}]]), &["c.value > u.cluster"]).unwrap_err();
    assert!(wrong.contains("no element “Weight”") && wrong.contains("“Speed”"), "{wrong}");
    let wrong = run(json!([given, ["b", "bundle_name", {"names": ["Name"]}], ["n", "num_const", {"value": 1, "rep": "dbl"}]]), &["c.value > b.cluster", "n.value > b.element 0"]).unwrap_err();
    assert!(wrong.contains("a string"), "{wrong}");
}

#[test]
fn a_bundle_is_named_after_its_wires() {
    let v = run(json!([["Speed", "num_control", {"value": 3, "rep": "dbl"}], ["On", "bool_control", {"value": true}], ["b", "bundle", {"n": 2}], ["j", "json_write"], ["s", "str_indicator"]]),
        &["Speed.value > b.element 0", "On.value > b.element 1", "b.cluster > j.value", "j.JSON > s.value"]).unwrap();
    assert_eq!(serde_json::from_str::<Json>(v["s"].as_str().unwrap()).unwrap(), json!({"Speed": 3.0, "On": true}));
}

#[test]
fn arrays_and_clusters() {
    let list = |v: Json, t: &str| json!({"type": t, "value": v});
    let v = run(json!([["x", "array_const", list(json!([3, 1, 2]), "[dbl]")], ["y", "array_const", list(json!(["c", "a", "b", "d"]), "[str]")], ["i", "index_bundle", {"n": 2}], ["all", "array_indicator"], ["s", "sort_clusters"], ["sorted", "array_indicator"], ["order", "array_indicator"]]),
        &["x.value > i.array 0", "y.value > i.array 1", "i.array of clusters > all.value", "i.array of clusters > s.array", "s.sorted > sorted.value", "s.order > order.value"]).unwrap();
    assert_eq!(v["all"], json!([[3.0, "c"], [1.0, "a"], [2.0, "b"]]));
    assert_eq!((&v["sorted"], &v["order"]), (&json!([[1.0, "a"], [2.0, "b"], [3.0, "c"]]), &json!([1, 2, 0])));
    let v = run(json!([["x", "array_const", list(json!([3, 1]), "[dbl]")], ["c", "array_to_cluster", {"n": 3}], ["i", "cluster_indicator"], ["a", "cluster_to_array"], ["back", "array_indicator"], ["same", "same"], ["is", "bool_indicator"], ["one", "cluster_array", {"n": 2}], ["ones", "array_indicator"]]),
        &["x.value > c.array", "c.cluster > i.value", "c.cluster > a.cluster", "a.array > back.value", "x.value > same.x", "a.array > same.y", "same.same? > is.value", "x.value > one.component 0", "a.array > one.component 1", "one.array of clusters > ones.value"]).unwrap();
    assert_eq!((&v["i"], &v["back"], &v["is"], &v["ones"]), (&json!([3.0, 1.0, 0.0]), &json!([3.0, 1.0, 0.0]), &json!(false), &json!([[[3.0, 1.0]], [[3.0, 1.0, 0.0]]])));
    let wrong = run(json!([["c", "cluster_const", {"type": TYPE, "value": []}], ["a", "cluster_to_array"], ["i", "array_indicator"]]), &["c.value > a.cluster", "a.array > i.value"]).unwrap_err();
    assert!(wrong.contains("all of one type"), "{wrong}");
}

#[test]
fn json_is_read_and_written() {
    let read = |text: &str| run(json!([["t", "str_const", {"value": text}], ["like", "cluster_const", {"type": "{Name:str,Speed:dbl,List:[i32]}", "value": ["none", 5, [9]]}], ["r", "json_read"], ["c", "cluster_indicator"]]),
        &["t.value > r.JSON", "like.value > r.type and defaults", "r.value > c.value"]);
    assert_eq!(read(r#"{"List":[1,2],"Name":"x"}"#).unwrap()["c"], json!(["x", 5.0, [1, 2]]));
    assert!(read("{oops").unwrap_err().contains("not JSON"));
    let v = run(json!([["t", "str_const", {"value": r#"{"a":{"b":[1,{"c":"hi"},2.5]}}"#}], ["p", "str_const", {"value": "a.b[1].c"}], ["g", "json_get"], ["s", "str_indicator"], ["q", "str_const", {"value": "a.b.2"}], ["h", "json_get"], ["n", "num_indicator"]]),
        &["t.value > g.JSON", "p.value > g.path", "g.text > s.value", "t.value > h.JSON", "q.value > h.path", "h.number > n.value"]).unwrap();
    assert_eq!((&v["s"], &v["n"]), (&json!("hi"), &json!(2.5)));
}

#[test]
fn names_may_hold_anything() {
    let t = Type::parse("{Length %5Bm%5D:dbl,{x:i32,str}}").unwrap();
    let Type::Cluster(p) = &t else { panic!() };
    assert_eq!((p.name(0).as_str(), p.name(1).as_str()), ("Length [m]", "element 1"));
    assert_eq!(t.to_string(), "{Length %5Bm%5D:dbl,{x:i32,str}}");
    assert_eq!(t, Type::parse("{dbl,{i32,str}}").unwrap());
}
