//! The examples of pictures say what they should.
use serde_json::{Value as J, json};
use vicraft_engine::api::App;

fn program(name: &str) -> J { serde_json::from_str(&std::fs::read_to_string(format!("{}/../examples/image-{name}.vicraft", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap() }
/// What the panel shows once it has run for so many turns, or to its end.
fn after(name: &str, turns: u64) -> J {
    let app = App::default();
    app.call("run", json!({ "program": program(name) })).unwrap();
    for _ in 0..6000 {
        let s = app.call("snapshot", json!({})).unwrap();
        assert_eq!(s["failure"], J::Null, "{name}");
        if s["running"] != true || s["loops"].as_object().unwrap().values().any(|t| t.as_u64() >= Some(turns)) { if s["running"] == true { app.call("abort", json!({})).unwrap(); } return s["values"].clone() }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("{name} is too slow")
}
fn near(v: &J, want: f64, by: f64, what: &str) { let v = v.as_f64().unwrap_or_else(|| panic!("{what}: {v}")); assert!((v - want).abs() <= by, "{what}: {v} is not {want}") }

#[test]
fn they_all_start() {
    let mut bad = vec![];
    let mut count = 0;
    for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../examples")).unwrap().map(|f| f.unwrap().path()) {
        let name = f.file_stem().unwrap().to_str().unwrap().to_string();
        let Some(name) = name.strip_prefix("image-") else { continue };
        count += 1;
        let app = App::default();
        let c = app.call("check", json!({ "program": program(name) })).unwrap();
        if c["problems"].as_array().is_some_and(|p| !p.is_empty()) { bad.push(format!("{name}: {}", c["problems"])); continue }
        app.call("run", json!({ "program": program(name) })).unwrap();
        let begin = std::time::Instant::now();
        let mut s = J::Null;
        // Until all pictures are there.
        while begin.elapsed().as_secs() < 8 {
            s = app.call("snapshot", json!({})).unwrap();
            // What a page would send from the camera: grey, all of it.
            if s["camera"].is_object() { let c = &s["camera"]; app.call("camera", json!({ "page": "t", "id": c["id"], "w": c["w"], "h": c["h"], "px": "gICA".repeat((c["w"].as_u64().unwrap() * c["h"].as_u64().unwrap()) as usize) })).unwrap(); }
            let wide = |n: &J| s["values"][n["id"].as_str().unwrap()]["w"].as_u64() > Some(0);
            if s["failure"] != J::Null || program(name)["nodes"].as_array().unwrap().iter().filter(|n| n["kind"] == "img_view").all(wide) { break }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        if s["failure"] != J::Null { bad.push(format!("{name}: {}", s["failure"])) }
        if begin.elapsed().as_secs_f64() > 4.0 { bad.push(format!("{name}: took {:.1} s", begin.elapsed().as_secs_f64())) }
        app.call("abort", json!({})).unwrap();
    }
    assert!(count >= 38 && bad.is_empty(), "{count} {bad:#?}");
}
#[test]
fn following_tells_the_place() {
    let v = after("follow-letters", 60);
    assert_eq!(v["ok"], true);
    near(&v["err"], 0.0, 1.0, "off the true place");
    let v = after("follow-ball", 40);
    assert_eq!(v["ok"], true);
    near(&v["v"], 83f64.hypot(61.0), 12.0, "speed");
    let v = after("find-turned", 3);
    for (k, want, by) in [("o0", 160.0, 0.6), ("o1", 110.0, 0.6), ("o2", 35.0, 1.0)] { near(&v[k], want, by, k) }
    let v = after("stitch", 1);
    near(&v["x"], 163.0, 0.1, "x");
    near(&v["y"], 9.0, 0.1, "y");
}
#[test]
fn counting_and_measuring() {
    near(&after("particles", 1)["n"], 85.0, 3.0, "particles");
    assert!(after("coins", 1)["n"].as_f64().unwrap() >= 15.0);
    near(&after("caliper", 3)["w"], 121.4 , 1.5, "width");
    near(&after("atoms", 1)["d"], 12.0 * 0.021, 0.012, "rows");
    near(&after("direction", 2)["a"], 30.0, 4.0, "fibres");
    assert_eq!(after("read-text", 3)["t"], "284.8 eV");
    assert_eq!(after("barcode", 2)["o"], "SAMPLE-0042");
    let v = after("faults", 2);
    assert_eq!((v["ok"].clone(), v["n"].clone()), (json!(false), json!(1.0)));
    assert!(after("average", 80)["v2"]["w"].as_u64() > Some(0));
}
