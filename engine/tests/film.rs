//! Highlight execution: each value sets out along its wire once, in order.
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use vicraft_engine::api::App;

#[test]
fn values_set_out_in_order_and_the_program_waits_for_them() {
    let node = |id: &str, kind: &str, props: Value| json!({ "id": id, "kind": kind, "x": 0, "y": 0, "parent": null, "frame": 0, "label": id, "props": props, "inputs": {} });
    let wire = |id: &str, a: [&str; 2], b: [&str; 2]| json!({ "id": id, "parent": null, "frame": 0, "from": { "node": a[0], "port": a[1] }, "to": { "node": b[0], "port": b[1] } });
    let program = json!({
        "nodes": [node("c", "num_const", json!({ "value": 4, "rep": "dbl" })), node("i", "inc", json!({})), node("o", "num_indicator", json!({ "rep": "dbl" }))],
        "wires": [wire("w1", ["c", "value"], ["i", "x"]), wire("w2", ["i", "x+1"], ["o", "value"])],
    });
    let app = App::default();
    let ports = app.call("check", json!({ "program": program })).unwrap();
    assert_eq!(ports["problems"], json!([]), "{ports}");
    app.call("run", json!({ "program": program, "watch": 2 })).unwrap();
    let (start, mut flow, mut lit) = (Instant::now(), vec![], vec![]);
    loop {
        let now = app.call("snapshot", json!({})).unwrap();
        flow.extend(now["flow"].as_array().unwrap().iter().cloned());
        lit.extend(now["lit"].as_array().unwrap().iter().cloned());
        if now["running"] == false || start.elapsed() > Duration::from_secs(10) {
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    assert_eq!(flow, [json!(["c:value", 4.0]), json!(["i:x+1", 5.0])]);
    assert!(lit.contains(&json!("i")), "{lit:?}");
    assert!(start.elapsed() > Duration::from_millis(1400));
}
