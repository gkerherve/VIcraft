//! A sub-VI has windows of its own; there is one engine for all of them.
use serde_json::json;
use vicraft_engine::api::App;

#[test]
fn one_window_does_not_end_what_another_started() {
    let app = App::default();
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../examples/arduino-live-chart.vicraft")).unwrap();
    let program: serde_json::Value = serde_json::from_str(&text).unwrap();
    let run = |window: &str| app.call("run", json!({ "program": program, "window": window }));
    let running = || app.call("snapshot", json!({})).unwrap()["running"] == true;
    run("").unwrap();
    assert!(running());
    assert!(run("mean").unwrap_err().contains("Another window"));
    app.call("abort", json!({ "window": "mean" })).unwrap();
    assert!(running(), "the sub-VI's window closed, and the program went on");
    run("").unwrap();
    app.call("abort", json!({ "window": "" })).unwrap();
    assert!(!running());
    run("mean").unwrap();
    app.call("abort", json!(null)).unwrap();
    assert!(!running());
}
