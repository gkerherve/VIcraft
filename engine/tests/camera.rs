//! The live camera, with a pretend page that sends the pictures.
use serde_json::{Value as J, json};
use std::sync::Arc;
use std::time::{Duration, Instant};
use vicraft_engine::api::App;

const RED: &str = "/wAA/wAA"; // two red pixels
const TWO: &str = "/wAAAP8A"; // a red and a green one
fn node(id: &str, kind: &str, parent: Option<&str>, inputs: J) -> J {
    let mut n = json!({ "id": id, "kind": kind, "x": 0, "y": 0, "parent": parent, "frame": 0, "label": id, "props": {}, "inputs": inputs });
    if kind == "while" { n["w"] = json!(400); n["h"] = json!(300); n["tunnels"] = json!([]) }
    if kind.contains("indicator") { n["props"] = json!({ "rep": "i32" }) }
    n
}
fn wire(id: usize, parent: Option<&str>, a: &str, b: &str) -> J {
    let e = |s: &str| { let (n, p) = s.split_once('.').unwrap(); json!({ "node": n, "port": p }) };
    json!({ "id": format!("w{id}"), "parent": parent, "frame": 0, "from": e(a), "to": e(b) })
}
fn once(inputs: J) -> J {
    json!({ "format": "vicraft", "version": 1, "name": "t", "nodes": [node("c", "img_live", None, inputs), node("v", "img_view", None, json!({})), node("n", "num_indicator", None, json!({}))],
        "wires": [wire(1, None, "c.image", "v.value"), wire(2, None, "c.number", "n.value")] })
}
fn until(app: &App, what: impl Fn(&J) -> bool) -> J {
    let begin = Instant::now();
    loop {
        let s = app.call("snapshot", json!({})).unwrap();
        if what(&s) { return s }
        assert!(begin.elapsed().as_secs() < 5, "{s}");
        std::thread::sleep(Duration::from_millis(3));
    }
}

#[test]
fn a_picture_arrives_and_can_be_mirrored() {
    for (mirrored, want) in [(false, [255, 0, 0]), (true, [0, 255, 0])] {
        let app = App::default();
        // Sizes are asked for; what comes is taken as it is.
        app.call("run", json!({ "program": once(json!({ "name": " Front ", "width": 64, "height": 32, "mirrored": mirrored })) })).unwrap();
        let c = until(&app, |s| s["camera"].is_object())["camera"].clone();
        assert_eq!((&c["name"], &c["w"], &c["h"], &c["held"]), (&json!("Front"), &json!(64), &json!(32), &json!(false)));
        let say = |mut a: J| { a["id"] = c["id"].clone(); app.call("camera", a) };
        assert_eq!(say(json!({ "page": "a", "asking": true })).unwrap(), true);
        assert_eq!(app.call("snapshot", json!({})).unwrap()["camera"]["held"], true);
        // Another page does not get it, and half a picture is none.
        assert_eq!(say(json!({ "page": "b", "asking": true })).unwrap(), false);
        assert!(say(json!({ "page": "a", "w": 9, "h": 9, "px": TWO })).is_err());
        assert!(say(json!({ "page": "a", "w": 2, "h": 1, "px": "%%%%%%%%" })).is_err());
        say(json!({ "page": "a", "w": 2, "h": 1, "px": TWO, "names": ["Front"] })).unwrap();
        let s = until(&app, |s| s["running"] == false);
        assert_eq!((&s["failure"], &s["values"]["v"]["w"], &s["values"]["n"]), (&J::Null, &json!(2), &json!(1.0)));
        let px = s["values"]["v"]["px"].as_str().unwrap();
        assert_eq!(px, if want[0] == 255 { TWO } else { "AP8A/wAA" });
        // The program is over: the page lets go of the camera.
        assert_eq!(say(json!({ "page": "a", "w": 2, "h": 1, "px": RED })).unwrap(), false);
        assert_eq!(app.call("snapshot", json!({})).unwrap()["camera"], J::Null);
    }
}
#[test]
fn a_loop_gets_each_picture_once() {
    let app = Arc::new(App::default());
    let l = Some("l");
    let p = json!({ "format": "vicraft", "version": 1, "name": "t", "nodes": [node("l", "while", None, json!({})), node("c", "img_live", l, json!({ "width": 16, "height": 16 })), node("n", "num_indicator", l, json!({})), node("b", "bool_const", l, json!({}))], "wires": [wire(1, l, "c.number", "n.value"), wire(2, l, "b.value", "l.stop")] });
    app.call("run", json!({ "program": p })).unwrap();
    let id = until(&app, |s| s["camera"].is_object())["camera"]["id"].clone();
    let begin = Instant::now();
    for k in 0..50 { assert_eq!(app.call("camera", json!({ "page": "a", "id": id, "w": 2, "h": 1, "px": RED })).unwrap(), true, "{k}") }
    // Each is taken at once, not after the longest wait.
    assert!(begin.elapsed().as_secs_f64() < 3.0, "{:?}", begin.elapsed());
    let s = until(&app, |s| s["values"]["n"].as_f64() == Some(50.0));
    assert!(s["loops"]["l"].as_u64().unwrap() <= 51);
    // Stopped while it waits for a picture.
    let begin = Instant::now();
    app.call("abort", json!({})).unwrap();
    assert!(begin.elapsed().as_secs_f64() < 1.0);
}
#[test]
fn no_camera_is_said() {
    let app = App::default();
    app.call("run", json!({ "program": once(json!({ "timeout s": 0.2 })) })).unwrap();
    let s = until(&app, |s| s["running"] == false);
    assert!(s["failure"]["message"].as_str().unwrap().contains("within 0.2 s"), "{s}");
    // While the user is being asked, the time stands still.
    app.call("run", json!({ "program": once(json!({ "timeout s": 0.2 })) })).unwrap();
    let id = until(&app, |s| s["camera"].is_object())["camera"]["id"].clone();
    for _ in 0..4 { assert_eq!(app.call("camera", json!({ "page": "a", "id": id, "asking": true })).unwrap(), true); std::thread::sleep(Duration::from_millis(120)) }
    app.call("camera", json!({ "page": "a", "id": id, "fault": "No camera was found." })).unwrap();
    assert_eq!(until(&app, |s| s["running"] == false)["failure"]["message"], "No camera was found.");
}
