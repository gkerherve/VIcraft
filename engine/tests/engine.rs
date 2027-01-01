use vicraft_engine::api::App;
use vicraft_engine::board::{Arduino, Board};
use vicraft_engine::compile::compile;
use vicraft_engine::model::Program;
use vicraft_engine::panel::Trace;
use vicraft_engine::run::Run;
use serde_json::{Value, json};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

/// Nodes as (id, kind, "parent" or "parent#frame", props); a "tunnels" prop
/// lists them as "id kind [index|default]". Wires as "node.port>node.port",
/// after "parent|" when inside a structure.
fn program(nodes: &[(&str, &str, &str, Value)], wires: &[&str]) -> Value {
    let end = |s: &str| { let (n, p) = s.split_once('.').unwrap(); json!({"node": n, "port": p}) };
    let place = |s: &str| { let (p, f) = s.split_once('#').unwrap_or((s, "0")); (if p.is_empty() { Value::Null } else { json!(p) }, f.parse::<usize>().unwrap()) };
    json!({
        "nodes": nodes.iter().map(|(id, kind, at, props)| {
            let (parent, frame) = place(at);
            let tunnels: Vec<Value> = props["tunnels"].as_array().into_iter().flatten().map(|t| {
                let w: Vec<&str> = t.as_str().unwrap().split(' ').collect();
                json!({"id": w[0], "kind": w[1], "index": w.contains(&"index"), "join": w.contains(&"join"), "when": w.contains(&"when"), "more": if w.contains(&"more") { 2 } else { 0 }, "default": w.contains(&"default")})
            }).collect();
            json!({"id": id, "kind": kind, "props": props, "inputs": props, "parent": parent, "frame": frame, "tunnels": tunnels})
        }).collect::<Vec<_>>(),
        "wires": wires.iter().enumerate().map(|(k, w)| {
            let (at, w) = w.split_once('|').filter(|(at, _)| !at.contains('.')).unwrap_or(("", w));
            let (parent, frame) = place(at);
            let (a, b) = w.split_once('>').unwrap();
            json!({"id": format!("w{k}"), "parent": parent, "frame": frame, "from": end(a), "to": end(b)})
        }).collect::<Vec<_>>(),
    })
}
/// Runs it and gives the indicators' values.
fn values(nodes: &[(&str, &str, &str, Value)], wires: &[&str]) -> Value {
    let s = finish(program(nodes, wires));
    assert_eq!(s["failure"], Value::Null);
    s["values"].clone()
}
fn n(v: f64) -> Value { json!({ "value": v }) }
fn i(v: i32) -> Value { json!({ "value": v, "rep": "i32" }) }
fn none() -> Value { json!({}) }

fn problems(p: Value) -> Vec<String> {
    compile(&serde_json::from_value::<Program>(p).unwrap()).err().unwrap_or_default().into_iter().map(|b| b.message).collect()
}
fn finish(p: Value) -> Value {
    let app = App::default();
    app.call("run", json!({ "program": p })).unwrap();
    wait(&app, |s| s["running"] == false)
}
fn wait(app: &App, ok: impl Fn(&Value) -> bool) -> Value {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        let s = app.call("snapshot", json!({})).unwrap();
        if ok(&s) { return s; }
        assert!(Instant::now() < end, "still waiting: {s}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_stop_terminal_turned_round_goes_on_while_true() {
    let v = values(&[
        ("w", "while", "", json!({"go_on": true, "tunnels": ["o out"]})), ("four", "num_const", "w", i(4)),
        ("lt", "lt", "w", none()), ("out", "num_indicator", "", none()),
    ], &["w|w.i>lt.x", "w|four.value>lt.y", "w|lt.result>w.stop", "w|w.i>w.o:a", "w.o:b>out.value"]);
    assert_eq!(v["out"], 4.0);
}

#[test]
fn for_loop_indexes_arrays_in_and_out() {
    let v = values(&[
        ("five", "num_const", "", i(5)), ("f", "for", "", json!({"tunnels": ["t out index", "last out"]})),
        ("sq", "square", "f", none()), ("arr", "array_indicator", "", none()), ("l", "num_indicator", "", none()),
        // The array sets the count of a second loop, whose N is not wired.
        ("g", "for", "", json!({"tunnels": ["a in index", "s shift"]})), ("zero", "num_const", "", n(0.0)),
        ("add", "add", "g", none()), ("sum", "num_indicator", "", none()),
    ], &["five.value>f.N", "f|f.i>sq.x", "f|sq.x²>f.t:a", "f|sq.x²>f.last:a", "f.t:b>arr.value", "f.last:b>l.value",
        "f.t:b>g.a:a", "zero.value>g.s:init", "g|g.a:b>add.x", "g|g.s:get>add.y", "g|add.x+y>g.s:put", "g.s:out>sum.value"]);
    assert_eq!(v, json!({"arr": [0, 1, 4, 9, 16], "l": 16.0, "sum": 30.0}));
}

#[test]
fn for_loop_of_no_turns_gives_defaults() {
    let v = values(&[
        ("zero", "num_const", "", i(0)), ("seven", "num_const", "", n(7.0)),
        ("f", "for", "", json!({"tunnels": ["t out index", "l out", "s shift"]})),
        ("arr", "array_indicator", "", none()), ("last", "num_indicator", "", none()), ("sh", "num_indicator", "", none()),
    ], &["zero.value>f.N", "seven.value>f.s:init", "f|f.i>f.t:a", "f|f.i>f.l:a", "f|f.s:get>f.s:put", "f.t:b>arr.value", "f.l:b>last.value", "f.s:out>sh.value"]);
    assert_eq!(v, json!({"arr": [], "last": 0.0, "sh": 7.0}));
}

#[test]
fn shift_registers_change_together() {
    // Fibonacci: each register feeds the other.
    let v = values(&[
        ("ten", "num_const", "", i(10)), ("a0", "num_const", "", i(0)), ("b0", "num_const", "", i(1)),
        ("f", "for", "", json!({"tunnels": ["a shift", "b shift"]})), ("add", "add", "f", none()), ("o", "num_indicator", "", none()),
    ], &["ten.value>f.N", "a0.value>f.a:init", "b0.value>f.b:init", "f|f.a:get>add.x", "f|f.b:get>add.y",
        "f|f.b:get>f.a:put", "f|add.x+y>f.b:put", "f.a:out>o.value"]);
    assert_eq!(v["o"], 55.0);
}

#[test]
fn a_register_nobody_initialises_remembers() {
    // The inner loop runs three times and counts on from where it was.
    let v = values(&[
        ("three", "num_const", "", i(3)), ("two", "num_const", "f", i(2)), ("f", "for", "", json!({"tunnels": ["o out"]})),
        ("g", "for", "f", json!({"tunnels": ["s shift"]})), ("inc", "inc", "g", none()), ("out", "num_indicator", "", none()),
    ], &["three.value>f.N", "f|two.value>g.N", "g|g.s:get>inc.x", "g|inc.x+1>g.s:put", "f|g.s:out>f.o:a", "f.o:b>out.value"]);
    assert_eq!(v["out"], 6.0);
}

#[test]
fn while_loop_gives_its_last_value() {
    let v = values(&[
        ("k", "num_const", "", n(3.0)), ("w", "while", "", json!({"tunnels": ["k in", "o out"]})), ("m", "mul", "w", none()),
        ("last", "num_const", "w", i(9)), ("g", "ge", "w", none()), ("out", "num_indicator", "", none()),
    ], &["k.value>w.k:a", "w|w.i>m.x", "w|w.k:b>m.y", "w|w.i>g.x", "w|last.value>g.y", "w|g.result>w.stop", "w|m.x×y>w.o:a", "w.o:b>out.value"]);
    assert_eq!(v["out"], 27.0);
}

#[test]
fn case_structures_choose_their_frame() {
    let on_number = |k: i32| values(&[
        ("s", "num_const", "", i(k)), ("c", "case", "", json!({"frames": ["0", "1, 2", "5..", "Default"], "tunnels": ["x in", "o out"]})),
        ("ten", "num_const", "", n(10.0)), ("d", "num_const", "c#1", n(2.0)), ("m", "mul", "c#1", none()),
        ("big", "num_const", "c#2", n(99.0)), ("def", "num_const", "c#3", n(-1.0)), ("out", "num_indicator", "", none()),
    ], &["s.value>c.?", "ten.value>c.x:a", "c#0|c.x:b>c.o:a", "c#1|c.x:b>m.x", "c#1|d.value>m.y", "c#1|m.x×y>c.o:a",
        "c#2|big.value>c.o:a", "c#3|def.value>c.o:a", "c.o:b>out.value"])["out"].clone();
    assert_eq!([0, 1, 2, 7, 3, -4].map(on_number).to_vec(), [10.0, 20.0, 20.0, 99.0, -1.0, -1.0]);
    let on_bool = |b: bool| values(&[
        ("s", "bool_const", "", json!({"value": b})), ("c", "case", "", json!({"frames": ["False", "True"], "tunnels": ["o out default"]})),
        ("t", "str_const", "c#1", json!({"value": "yes"})), ("out", "str_indicator", "", none()),
    ], &["s.value>c.?", "c#1|t.value>c.o:a", "c.o:b>out.value"])["out"].clone();
    assert_eq!([on_bool(true), on_bool(false)], ["yes", ""]);
}

#[test]
fn arithmetic_adapts_to_what_it_gets() {
    let v = values(&[
        ("a", "num_const", "", i(7)), ("b", "num_const", "", i(-2)), ("h", "num_const", "", n(2.5)),
        ("q", "quotient", "", none()), ("r", "num_indicator", "", none()), ("qq", "num_indicator", "", none()),
        ("div", "div", "", none()), ("d", "num_indicator", "", none()),
        ("t", "to_i32", "", none()), ("ti", "num_indicator", "", none()),
        ("ar", "array_build", "", json!({"n": 3})), ("p", "mul", "", none()), ("pa", "array_indicator", "", none()),
    ], &["a.value>q.x", "b.value>q.y", "q.remainder>r.value", "q.quotient>qq.value", "a.value>div.x", "b.value>div.y", "div.x÷y>d.value",
        "h.value>t.x", "t.i32>ti.value", "a.value>ar.element 0", "b.value>ar.element 1", "h.value>ar.element 2", "ar.array>p.x", "h.value>p.y", "p.x×y>pa.value"]);
    assert_eq!(v, json!({"r": -1.0, "qq": -4.0, "d": -3.5, "ti": 2.0, "pa": [17.5, -5.0, 6.25]}));
}

#[test]
fn types_are_reported_for_the_editor() {
    let p = program(&[("a", "num_const", "", i(1)), ("b", "num_const", "", n(1.0)), ("add", "add", "", none()), ("two", "num_const", "", i(2)),
        ("f", "for", "", json!({"tunnels": ["x in", "t out index"]})), ("w", "wait", "", none()), ("s", "sqrt", "", none())],
        &["a.value>add.x", "b.value>add.y", "two.value>f.N", "add.x+y>f.x:a", "f|f.x:b>f.t:a", "f.t:b>s.x", "b.value>w.milliseconds"]);
    let r = vicraft_engine::compile::check(&serde_json::from_value(p).unwrap()).1;
    assert_eq!(r.problems, vec![]);
    assert_eq!((r.types["add:x+y"].as_str(), r.types["f:t:b"].as_str(), r.types["s:√x"].as_str()), ("dbl", "[dbl]", "[dbl]"));
    assert_eq!(r.coerced, ["w:milliseconds"]);
}

#[test]
fn independent_loops_run_at_the_same_time() {
    // The first ends only by its own button; the second must still finish.
    let app = App::default();
    app.call("run", json!({"program": program(&[
        ("a", "while", "", none()), ("s", "bool_control", "a", json!({"action": "latch"})), ("wa", "wait", "a", none()),
        ("b", "while", "", json!({"tunnels": ["o out"]})), ("yes", "bool_const", "b", json!({"value": true})), ("after", "num_indicator", "", none()),
    ], &["a|s.value>a.stop", "b|yes.value>b.stop", "b|b.i>b.o:a", "b.o:b>after.value"])})).unwrap();
    wait(&app, |s| s["loops"]["b"] == 1 && s["loops"]["a"].as_u64() > Some(3));
    app.call("set", json!({"id": "s", "value": true})).unwrap();
    let s = wait(&app, |s| s["running"] == false);
    assert_eq!(s["values"]["s"], false, "the button springs back");
    assert_eq!(s["failure"], Value::Null);
}

#[test]
fn metronome_keeps_time() {
    let t = Instant::now();
    values(&[("k", "num_const", "", i(50)), ("f", "for", "", none()), ("m", "metronome", "f", json!({"millisecond multiple": 10}))], &["k.value>f.N"]);
    let ms = t.elapsed().as_millis();
    assert!((490..560).contains(&ms), "50 turns of 10 ms took {ms} ms");
}

#[test]
fn mistakes_are_explained() {
    let has = |nodes: &[(&str, &str, &str, Value)], wires: &[&str], s: &str| {
        let b = problems(program(nodes, wires));
        assert!(b.iter().any(|m| m.contains(s)), "{b:?}")
    };
    has(&[("w", "while", "", none())], &[], "never end");
    has(&[("w", "for", "", none())], &[], "Wire the count");
    has(&[("a", "add", "", none())], &[], "not wired");
    has(&[("a", "add", "", none()), ("b", "abs", "", none()), ("k", "num_const", "", none())], &["k.value>a.x", "b.|x|>a.y", "a.x+y>b.x"], "shift register");
    has(&[("k", "bool_const", "", none()), ("b", "abs", "", none())], &["k.value>b.x"], "carries a Boolean");
    has(&[("k", "bool_const", "", none()), ("c", "case", "", json!({"frames": ["True", "False"], "tunnels": ["o out"]})), ("n", "num_const", "c#0", none())],
        &["k.value>c.?", "c#0|n.value>c.o:a"], "“False” gives nothing");
    has(&[("k", "num_const", "", i(1)), ("c", "case", "", json!({"frames": ["0", "1"]}))], &["k.value>c.?"], "Default");
    // A wire may not pass a border without a tunnel.
    has(&[("k", "num_const", "", i(1)), ("f", "for", "", none()), ("b", "abs", "f", none())], &["k.value>f.N", "f|k.value>b.x"], "loose end");
}

#[test]
fn strings_and_serial() {
    let v = values(&[
        ("o", "serial_open", "", json!({"port": "Loopback"})), ("t", "str_const", "", json!({"value": "T=23.5 C\r\nrest"})),
        ("w", "serial_write", "", none()), ("r", "serial_read_line", "", none()), ("c", "serial_waiting", "", none()), ("x", "serial_close", "", none()),
        ("sp", "str_split", "", json!({"delimiter": "="})), ("ix", "array_index", "", json!({"index": 1})), ("num", "str_to_num", "", none()),
        ("line", "str_indicator", "", none()), ("n", "num_indicator", "", none()), ("left", "num_indicator", "", none()),
    ], &["o.port>w.port", "t.value>w.text", "w.port>r.port", "r.port>c.port", "c.port>x.port", "r.line>sp.string", "sp.parts>ix.array",
        "ix.element>num.string", "r.line>line.value", "num.number>n.value", "c.bytes>left.value"]);
    assert_eq!(v, json!({"line": "T=23.5 C", "n": 23.5, "left": 4.0}));
}

#[test]
fn errors_stop_the_program_or_follow_the_wire() {
    let s = finish(program(&[("o", "arduino_open", "", json!({"port": "Simulated"})), ("r", "arduino_analog_read", "", json!({"pin": 12}))], &["o.board>r.board"]));
    assert_eq!(s["failure"]["node"], "r");
    let v = values(&[
        ("o", "serial_open", "", json!({"port": "/dev/nothing-here"})), ("w", "serial_write", "", json!({})), ("t", "str_const", "", json!({"value": "x"})),
        ("e", "error_status", "", none()), ("bad", "bool_indicator", "", none()), ("why", "str_indicator", "", none()),
    ], &["o.port>w.port", "o.error out>w.error in", "t.value>w.text", "w.error out>e.error in", "e.error?>bad.value", "e.message>why.value"]);
    assert_eq!(v["bad"], true);
    assert!(v["why"].as_str().unwrap().contains("Could not open"));
}

#[test]
fn fast_sampling_on_the_simulated_board() {
    let t = Instant::now();
    let v = values(&[
        ("o", "arduino_open", "", json!({"port": "Simulated"})), ("s", "arduino_stream_start", "", json!({"pin": 4, "rate Hz": 2000.0})),
        ("r", "arduino_stream_read", "", json!({"samples": 200})), ("m", "mean", "", none()), ("o1", "num_indicator", "", none()), ("g", "graph", "", none()),
    ], &["o.board>s.board", "s.board>r.board", "r.volts>m.X", "m.mean>o1.value", "r.volts>g.value"]);
    assert!((v["o1"].as_f64().unwrap() - 3.3).abs() < 0.01 && t.elapsed() >= Duration::from_millis(100));
    assert_eq!(v["g"]["plots"][0]["count"], 200);
}

#[test]
fn spectrum_filters_and_fit() {
    use vicraft_engine::signal::*;
    let sine = |f: f64| (0..1000).map(|k| 3.0 * (std::f64::consts::TAU * f * k as f64 / 1000.0).sin()).collect::<Vec<_>>();
    let (f, a) = spectrum(&sine(50.0), 1000.0);
    assert_eq!((f.len(), f[50]), (501, 50.0));
    assert!((a[50] - 3.0).abs() < 1e-9 && a[49] < 1e-9);
    // At the cutoff a Butterworth filter leaves 1/√2; once it has settled.
    let top = |v: Vec<f64>| v[500..].iter().copied().fold(0.0, f64::max);
    assert!((top(butterworth(&sine(50.0), 0.05, false)) - 3.0 / 2f64.sqrt()).abs() < 0.02);
    assert!(top(butterworth(&sine(2.0), 0.05, false)) > 2.98 && top(butterworth(&sine(2.0), 0.05, true)) < 0.02);
    let x: Vec<f64> = (0..9).map(|k| k as f64).collect();
    let (m, c) = line(&x, &x.iter().map(|x| 2.0 * x - 1.0).collect::<Vec<_>>());
    assert!((m - 2.0).abs() < 1e-12 && (c + 1.0).abs() < 1e-12);
    let v = [0.0, 2.0, 0.0, 5.0, 5.0, 1.0, 3.0];
    assert_eq!(peaks(&v, 1.0, 1), [1, 3]);
    assert_eq!(peaks(&v, 1.0, 3), [3]);
    assert_eq!(peaks(&[0.0, 4.0, 1.0, 4.0, 0.0], 0.0, 3), [1]);
    assert_eq!(smooth(&[0.0, 3.0, 6.0], 3), [1.5, 3.0, 4.5]);
    assert_eq!(histogram(&[0.0, 1.0, 1.0, 4.0], 2), (vec![1.0, 3.0], vec![3.0, 1.0]));
    assert_eq!(integral(&[1.0, 1.0, 3.0], 0.5), [0.0, 0.5, 1.5]);
    assert_eq!(derivative(&[0.0, 1.0, 4.0], 1.0), [1.0, 2.0, 3.0]);
}

#[test]
fn files_are_written_and_read() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("files");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("log.csv").to_str().unwrap().to_string();
    let v = values(&[
        ("p", "str_const", "", json!({"value": path})), ("three", "num_const", "", i(3)), ("f", "for", "", json!({"tunnels": ["p in"]})),
        ("b", "array_build", "f", none()), ("sq", "square", "f", none()), ("w", "file_row", "f", json!({"header": "i,square"})),
    ], &["three.value>f.N", "p.value>f.p:a", "f|f.i>b.element 0", "f|f.i>sq.x", "f|sq.x²>b.element 1", "f|b.array>w.row", "f|f.p:b>w.path"]);
    assert_eq!(v, json!({}));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "i,square\n0,0\n1,1\n2,4\n");
    let v = values(&[("p", "str_const", "", json!({"value": path})), ("r", "file_table", "", none()), ("a", "array_indicator", "", none())],
        &["p.value>r.path", "r.rows>a.value"]);
    assert_eq!(v["a"], json!([[0.0, 0.0], [1.0, 1.0], [2.0, 4.0]]));
    let s = finish(program(&[("p", "str_const", "", json!({"value": "log.csv"})), ("r", "file_read", "", none())], &["p.value>r.path"]));
    assert!(s["failure"]["message"].as_str().unwrap().contains("whole path"));
}

#[test]
fn every_example_is_sound() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../examples");
    for f in std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "vicraft")) {
        let p = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        assert_eq!(problems(p), Vec::<String>::new(), "{}", f.display());
    }
}

/// The examples that end by themselves, run on the data that comes with VIcraft.
#[test]
fn data_examples_give_the_right_answers() {
    let run = |name: &str| {
        let f = format!("{}/../examples/{name}.vicraft", env!("CARGO_MANIFEST_DIR"));
        finish(serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap())
    };
    let s = run("data-calibration");
    assert_eq!(s["failure"], json!(null));
    // The data were made with 0.385 and 0.12.
    let near = |v: &Value, want: f64, by: f64| assert!((v.as_f64().unwrap() - want).abs() < by, "{v} is not near {want}");
    near(&s["values"]["m"], 0.385, 0.02);
    near(&s["values"]["c"], 0.12, 0.1);
    assert_eq!(s["values"]["g"]["xy"].as_array().unwrap().len(), 2);
    let s = run("data-statistics");
    near(&s["values"]["s0"], 21.0, 0.1);
    let n: f64 = s["values"]["hg"]["xy"][0][1].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).sum();
    assert_eq!(n, 1440.0);
    // What the other data were made with.
    for (name, id, want, by) in [("data-half-life", "half", 12.5, 0.3), ("data-heart-rate", "bpm", 72.0, 0.3), ("data-outliers", "n", 8.0, 0.1), ("data-chromatogram", "r2", 1.0, 0.01), ("data-correlation", "s", 2.1, 0.15), ("data-vibration", "hz", 49.0, 0.6), ("data-vibration", "rpm", 2940.0, 30.0), ("data-electricity", "kwh", 200.0, 120.0), ("data-weather", "hot", 22.0, 4.0)] {
        let s = run(name);
        assert_eq!(s["failure"], json!(null), "{name}");
        near(&s["values"][id], want, by);
    }
    let v = run("data-chromatogram")["values"]["part"].clone();
    for (k, want) in [20.0, 35.0, 30.0, 15.0].into_iter().enumerate() {
        near(&v[k], want, 1.5);
    }
    let v = run("loop-tunnels")["values"].clone();
    assert_eq!((&v["last"], &v["final"], &v["each"], &v["some"]), (&json!(25.0), &json!(25.0), &json!([0, 1, 4, 9, 16, 25]), &json!([1, 9, 25])));
    assert_eq!(v["joined"], json!([0, 0, 1, 1, 2, 4, 3, 9, 4, 16, 5, 25]));
    assert_eq!(run("data-compare")["values"]["best"], json!("Best: sample D"));
    assert!(run("data-report")["values"]["say"].as_str().unwrap().contains("Pieces: 40"));
}


#[test]
fn more_examples_give_the_right_answers() {
    let run = |name: &str| {
        let f = format!("{}/../examples/{name}.vicraft", env!("CARGO_MANIFEST_DIR"));
        let s = finish(serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap());
        assert_eq!(s["failure"], json!(null), "{name}");
        s["values"].clone()
    };
    for (name, id, want, by) in [
        ("maths-pi", "pi", 3.1416, 0.2), ("maths-primes", "count", 46.0, 0.1), ("maths-fibonacci", "phi", 1.618034, 1e-5), ("maths-solve", "x", 1.5213797, 1e-6),
        ("sim-walks", "sd", 200f64.sqrt(), 2.5), ("signal-average", "hz", 125.0, 0.1), ("signal-motion", "far", 900.0, 3.0), ("signal-motion", "top", 108.0, 0.1), ("electro-rc", "fc", 1591.5, 0.5),
        ("text-numbers", "sum", 110.5, 1e-6), ("text-numbers", "mean", 22.1, 1e-6), ("arduino-info", "v0", 6.0, 0.1), ("serial-instrument", "mean", 5.1, 0.5),
    ] {
        let v = run(name);
        assert!((v[id].as_f64().unwrap_or(f64::NAN) - want).abs() < by, "{name}: {id} is {}, not {want}", v[id]);
    }
    let v = run("text-cipher");
    assert_eq!((&v["code"], &v["back"]), (&json!("KHOOR ZRUOG, PHHW PH DW QRRQ"), &json!("HELLO WORLD, MEET ME AT NOON")));
    let v = run("text-letters");
    assert_eq!((&v["top"], &v["times"]), (&json!("T"), &json!(12.0)));
    let v = run("basics-error");
    assert_eq!(v["bad"], json!(true));
    assert!(v["why"].as_str().unwrap().len() > 10);
}

#[test]
fn dates_as_text() {
    // 86,400 s times 44,000 days after 1 January 1904, at noon: 19 June 2024 in every zone.
    let p = program(&[("s", "num_const", "", json!({"value": 44000.5 * 86400.0})), ("f", "str_const", "", json!({"value": "%Y-%m-%d"})), ("d", "date_text", "", json!({})), ("o", "str_indicator", "", json!({})),
        ("bad", "str_const", "", json!({"value": "%Q"})), ("e", "date_text", "", json!({})), ("q", "str_indicator", "", json!({})), ("n", "date_time", "", json!({})), ("m", "num_indicator", "", json!({}))],
        &["s.value>d.time stamp", "f.value>d.time format string", "d.date/time string>o.value", "bad.value>e.time format string", "e.date/time string>q.value", "n.current time>m.value"]);
    let v = finish(p)["values"].clone();
    assert_eq!((&v["o"], &v["q"]), (&json!("2024-06-19"), &json!("%Q")));
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64() + 2_082_844_800.0;
    assert!((v["m"].as_f64().unwrap() - now).abs() < 5.0);
}

#[test]
fn a_sequence_runs_its_frames_in_order() {
    let frame = |f: usize, mut v: Value| {
        v["frame"] = json!(f);
        v
    };
    // Frame 0 adds 1 to what comes in and passes it on; frame 1 doubles it.
    let mut p = program(&[
        ("a", "num_const", "", json!({"value": 4.0, "rep": "dbl"})), ("o", "num_indicator", "", none()), ("r", "num_indicator", "", none()),
        ("s", "sequence", "", json!({"frames": ["0", "1"], "tunnels": ["x in", "y out", "c shift"]})), ("inc", "inc", "s", none()), ("add", "add", "s", none()),
    ], &["a.value>s.x:a", "s.y:b>o.value", "s.c:out>r.value", "s|s.x:b>inc.x", "s|inc.x+1>s.c:put", "s|s.c:get>add.x", "s|s.c:get>add.y", "s|add.x+y>s.y:a"]);
    for n in p["nodes"].as_array_mut().unwrap() {
        if n["id"] == "add" {
            *n = frame(1, n.clone());
        }
    }
    for w in p["wires"].as_array_mut().unwrap() {
        if w["from"]["node"] == "add" || w["to"]["node"] == "add" {
            *w = frame(1, w.clone());
        }
    }
    let s = finish(p);
    assert_eq!((&s["failure"], &s["values"]["o"], &s["values"]["r"]), (&json!(null), &json!(10.0), &json!(5.0)));
}

#[test]
fn sensors_on_the_simulated_board() {
    let v = values(&[
        ("o", "arduino_open", "", json!({"port": "Simulated"})), ("s", "arduino_i2c_scan", "", none()), ("r", "arduino_i2c_read", "", none()), ("d", "arduino_distance", "", none()),
        ("a", "array_indicator", "", none()), ("t", "array_indicator", "", none()), ("cm", "num_indicator", "", none()),
    ], &["o.board>s.board", "s.board>r.board", "r.board>d.board", "s.addresses>a.value", "r.data>t.value", "d.cm (NaN: none)>cm.value"]);
    assert_eq!(v["a"], json!([72]));
    assert!((20..24).contains(&v["t"][0].as_i64().unwrap()));
    assert!((9.0..51.0).contains(&v["cm"].as_f64().unwrap()));
}

#[test]
fn example_runs_on_the_simulated_board() {
    let p: Value = serde_json::from_str(include_str!("../../examples/arduino-live-chart.vicraft")).unwrap();
    assert_eq!(problems(p.clone()), Vec::<String>::new());
    let app = App::default();
    app.call("run", json!({ "program": p, "watch": 1 })).unwrap();
    wait(&app, |s| s["charts"]["chart"][0]["count"].as_u64() > Some(20) && s["wires"]["mul:x×y"].is_number());
    app.call("set", json!({"id": "gain", "value": 0.0})).unwrap();
    wait(&app, |s| s["values"]["now"] == 0.0);
    app.call("set", json!({"id": "stop", "value": true})).unwrap();
    let s = wait(&app, |s| s["running"] == false);
    assert_eq!(s["failure"], Value::Null);
}

#[test]
fn pause_holds_and_goes_on() {
    let p: Value = serde_json::from_str(include_str!("../../examples/arduino-live-chart.vicraft")).unwrap();
    let app = App::default();
    let count = |s: &Value| s["charts"]["chart"][0]["count"].as_u64().unwrap_or(0);
    app.call("run", json!({ "program": p })).unwrap();
    wait(&app, |s| count(s) > 5);
    app.call("pause", json!({"on": true})).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let held = wait(&app, |s| s["paused"] == true && s["running"] == true);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(count(&wait(&app, |_| true)), count(&held));
    app.call("pause", json!({"on": false})).unwrap();
    wait(&app, |s| count(s) > count(&held) + 5);
    // A paused program can be stopped too.
    app.call("pause", json!({"on": true})).unwrap();
    app.call("abort", json!({})).unwrap();
    wait(&app, |s| s["running"] == false && s["paused"] == false);
}

#[test]
fn abort_ends_a_long_wait() {
    let p = program(&[("m", "wait", "", json!({"milliseconds": 60000}))], &[]);
    let (run, t) = Run::start(compile(&serde_json::from_value(p).unwrap()).unwrap(), 0);
    let at = Instant::now();
    run.abort();
    t.join().unwrap();
    assert!(at.elapsed() < Duration::from_millis(200));
}

#[test]
fn charts_keep_every_spike() {
    let mut d = vec![0.0; 100_000];
    d[54_321] = 9.0;
    let t = Trace::new(7, &d, 500);
    assert!(t.lo.len() <= 502 && t.hi.contains(&9.0));
}

#[cfg(unix)]
#[test]
fn driver_talks_to_the_real_firmware() {
    use std::os::{fd::OwnedFd, unix::net::UnixStream};
    use std::process::Command;
    let exe = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("fake_arduino");
    let src = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fake_arduino.cpp");
    assert!(Command::new("c++").args(["-std=c++17", "-Wall", "-I", concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mock"), "-o"]).arg(&exe).arg(src).status().unwrap().success());
    let (mut ours, theirs) = UnixStream::pair().unwrap();
    let mut child = Command::new(&exe).stdin(OwnedFd::from(theirs.try_clone().unwrap())).stdout(OwnedFd::from(theirs)).spawn().unwrap();
    ours.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
    // Noise first, with the start of a frame in it, as a restarting board gives.
    std::io::Write::write_all(&mut ours, b"xxK\x01\x01").unwrap();
    let mut a = Arduino::connect(ours, &AtomicBool::new(false)).ok().expect("no hello");
    assert!((a.analog_read(3).unwrap() - 300.0 * 5.0 / 1023.0).abs() < 1e-9);
    a.digital_write(13, true).unwrap();
    assert!(a.digital_read(13, false).unwrap());
    a.pwm(9, 0.1).unwrap();
    assert!(!a.digital_read(9, true).unwrap());
    assert!(a.analog_read(6).unwrap_err().contains("no analog pin 6"));
    a.servo(9, 90.0).unwrap_err(); // this pretend board has no servo library
    a.tone(8, 440.0).unwrap();
    // Samples come numbered and timed by the board, and commands still work.
    assert_eq!(a.stream_start(5, 2000.0).unwrap(), 2000.0);
    let t = Instant::now();
    let halt = AtomicBool::new(false);
    let x = a.stream_read(640, &halt).unwrap();
    a.digital_write(13, false).unwrap();
    let y = a.stream_read(320, &halt).unwrap();
    assert!((440..700).contains(&t.elapsed().as_millis()), "960 samples took {:?}", t.elapsed());
    let count = |v: &f64| (v * 1023.0 / 5.0).round() as i64;
    assert!(x.iter().chain(&y).map(count).collect::<Vec<_>>().windows(2).all(|w| w[1] == w[0] + 1), "a sample is missing");
    a.stream_stop().unwrap();
    // I²C: a device at 72 whose register n holds 3n.
    assert_eq!(a.i2c(72, &[4], 3).unwrap(), Some(vec![12, 15, 18]));
    assert_eq!(a.i2c(72, &[4, 200, 201], 0).unwrap(), Some(vec![]));
    assert_eq!(a.i2c(72, &[4], 3).unwrap(), Some(vec![200, 201, 18]));
    assert_eq!(a.i2c(73, &[], 0).unwrap(), None);
    assert_eq!(a.pulse(Some(7), 8, true).unwrap(), 1166.0);
    assert_eq!(a.pulse(None, 9, true).unwrap(), 0.0);
    assert_eq!((a.count(3).unwrap(), a.count(3).unwrap()), (3, 3));
    assert!(a.count(5).unwrap_err().contains("pin 5"));
    // Commands as they are: what the insides of the blocks send.
    assert_eq!(a.command(2, &[3]).unwrap(), [44, 1]);
    assert_eq!(a.command(11, &[7, 8, 1]).unwrap(), 1166u32.to_le_bytes());
    assert!(a.command(9, &[]).unwrap_err().contains("Fast Sampling") && a.command(2, &[99]).unwrap_err().contains("refused"));
    assert_eq!(a.info().0, 6);
    assert!((a.analog_read(3).unwrap() - 300.0 * 5.0 / 1023.0).abs() < 1e-9);
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(a.analog_read(0).is_err());

    // Plain lines, which VIs for LabVIEW send: the firmware and the pretend board answer in one form.
    use std::io::{Read, Write};
    let lines = "A 3\nM 6\nD 9 0\nW 13 1\nD 13 0\nP 9 60\nT 8 440\nU 7 8 1\nU 255 9 1\nC 3\nI\nR 72 4 3\nR 73 4 3\nA 99\nfoo\n W\n";
    let mut child = Command::new(&exe).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(format!("noise\n?\n{lines}").as_bytes()).unwrap();
    let mut said = String::new();
    child.stdout.take().unwrap().read_to_string(&mut said).unwrap();
    child.wait().unwrap();
    let hello = "VIcraft 2 6 20 0.00488759";
    assert_eq!(said.lines().collect::<Vec<_>>(), [hello, hello, "1.46628", "0.00000 0.48876 0.97752 1.46628 1.95503 0.00000", "0", "ok", "1", "ok", "ok", "1166", "0", "3", "72", "12 15 18", "error", "error", "error"]);
}

#[test]
fn a_pretend_board_answers_plain_lines() {
    use vicraft_engine::board::{Simulated, obey_line};
    let mut b = Simulated::new();
    let mut say = |s: &str| obey_line(&mut b, s);
    assert_eq!(say("?"), "VIcraft 2 6 20 0.00488759");
    assert_eq!((say("A 4"), say("A 9"), say("foo"), say("W 13")), ("3.29912".into(), "error".into(), "error".into(), "error".into()));
    assert_eq!((say("W 13 1"), say("D 13 0"), say("D 12")), ("ok".into(), "1".into(), "0".into()));
    say("P 9 60");
    assert!((say("A 5").parse::<f64>().unwrap() - 3.0).abs() < 0.01);
    assert_eq!(say("M 6").split(' ').count(), 6);
    assert_eq!((say("I"), say("R 72 9 2"), say("R 73 0 2")), ("72".into(), "0 0".into(), "error".into()));
    assert!((10.0..51.0).contains(&(say("U 7 8 1").parse::<f64>().unwrap() * 0.01715)));
}

/// A program with sub-VIs; each as (id, name, nodes, wires).
fn with_subs(mut main: Value, subs: &[(&str, &str, Value)]) -> Value {
    main["subs"] = subs.iter().map(|(id, name, p)| (id.to_string(), json!({"name": name, "nodes": p["nodes"], "wires": p["wires"]}))).collect::<serde_json::Map<_, _>>().into();
    main
}

#[test]
fn sub_vis() {
    // (a + b) · 2, with b left unwired (10); used twice, once in another.
    let twice = program(&[("a", "num_control", "", n(1.0)), ("b", "num_control", "", n(10.0)), ("two", "num_const", "", n(2.0)), ("add", "add", "", none()), ("mul", "mul", "", none()), ("r", "num_indicator", "", none()), ("spare", "chart", "", none())],
        &["a.value>add.x", "b.value>add.y", "add.x+y>mul.x", "two.value>mul.y", "mul.x×y>r.value", "add.x+y>spare.value"]);
    let outer = program(&[("q", "num_control", "", n(0.0)), ("s", "subvi", "", json!({"sub": "twice"})), ("inc", "inc", "", none()), ("o", "num_indicator", "", none())], &["q.value>s.a", "s.r>inc.x", "inc.x+1>o.value"]);
    let main = |wires: &[&str]| with_subs(program(&[("x", "num_const", "", i(5)), ("s", "subvi", "", json!({"sub": "twice"})), ("t", "subvi", "", json!({"sub": "outer"})), ("v", "num_indicator", "", none()), ("w", "num_indicator", "", none())], wires),
        &[("twice", "Twice", twice.clone()), ("outer", "Outer", outer.clone())]);
    let p = main(&["x.value>s.a", "s.r>v.value", "s.r>t.q", "t.o>w.value"]);
    let app = App::default();
    let r = app.call("check", json!({ "program": p })).unwrap();
    assert_eq!(r["problems"], json!([]));
    assert_eq!(r["types"]["s:r"], "dbl");
    assert!(r["types"].as_object().unwrap().keys().all(|k| !k.contains('/')));
    let s = finish(p);
    assert_eq!(s["values"], json!({"v": 30.0, "w": 81.0}));
    assert_eq!(problems(main(&["s.r>v.value", "x.value>t.gone"])), ["This wire has a loose end."]);

    // Controls used inside a loop and a case, and indicators in them.
    let deep = program(&[
        ("k", "num_control", "", i(3)), ("f", "for", "", none()), ("g", "num_control", "f", n(0.0)), ("c", "case", "f", json!({"frames": ["0", "Default"]})),
        ("m", "mul", "c#1", none()), ("h", "num_control", "c#1", n(1.0)), ("o", "num_indicator", "c#1", none()), ("last", "num_indicator", "f", none()),
    ], &["k.value>f.N", "f|f.i>c.?", "c#1|h.value>m.x", "c#1|h.value>m.y", "c#1|m.x×y>o.value", "f|g.value>last.value"]);
    let p = with_subs(program(&[("x", "num_const", "", n(7.0)), ("s", "subvi", "", json!({"sub": "deep"})), ("a", "num_indicator", "", none()), ("b", "num_indicator", "", none())],
        &["x.value>s.g", "x.value>s.h", "s.o>a.value", "s.last>b.value"]), &[("deep", "Deep", deep)]);
    assert_eq!(problems(p.clone()), Vec::<String>::new());
    assert_eq!(finish(p)["values"], json!({"a": 49.0, "b": 7.0}));

    // Arrays and the like come in through a terminal; not wired, it is an empty one, as in LabVIEW.
    let sum = program(&[("in", "wire_in", "", json!({"type": "[dbl]"})), ("s", "array_sum", "", none()), ("r", "num_indicator", "", none())], &["in.value>s.array", "s.sum>r.value"]);
    let p = |wires: &[&str]| with_subs(program(&[("x", "num_const", "", n(4.0)), ("b", "array_build", "", none()), ("t", "str_const", "", json!({"value": "a"})), ("s", "subvi", "", json!({"sub": "sum"})), ("v", "num_indicator", "", none())], wires), &[("sum", "Sum", sum.clone())]);
    let build = ["x.value>b.element 0", "x.value>b.element 1"];
    assert_eq!(finish(p(&[&build[..], &["b.array>s.in", "s.r>v.value"]].concat()))["values"]["v"], 8.0);
    assert_eq!(finish(p(&[&build[..], &["s.r>v.value"]].concat()))["values"]["v"], 0.0);
    let wrong = problems(p(&[&build[..], &["t.value>s.in", "s.r>v.value"]].concat()));
    assert!(wrong[0].starts_with("In “Sum”: "), "{wrong:?}");

    // One that contains itself, and a failure inside.
    let own = program(&[("s", "subvi", "", json!({"sub": "own"}))], &[]);
    assert!(problems(with_subs(own.clone(), &[("own", "Own", own)]))[0].contains("contains itself"));
    let file = program(&[("p", "str_const", "", json!({"value": "log.csv"})), ("r", "file_read", "", none())], &["p.value>r.path"]);
    let s = finish(with_subs(program(&[("s", "subvi", "", json!({"sub": "f"}))], &[]), &[("f", "Reader", file)]));
    assert_eq!(s["failure"]["node"], "s");
    assert!(s["failure"]["message"].as_str().unwrap().starts_with("In “Reader”: "));
}

#[test]
fn sub_vi_inputs_have_values_and_take_clusters() {
    let v = finish(serde_json::from_str(include_str!("../../examples/sub-vis.vicraft")).unwrap())["values"].clone();
    for (k, want) in [("o0", 20.0), ("o1", 24.0), ("o2", 32.0), ("m", 76.0 / 3.0)] {
        assert!((v[k].as_f64().unwrap() - want).abs() < 1e-9, "{k}: {v}");
    }
    // A value typed in at the block goes before the control's own.
    let one = program(&[("a", "num_control", "", n(1.0)), ("r", "num_indicator", "", none())], &["a.value>r.value"]);
    let p = with_subs(program(&[("s", "subvi", "", json!({"sub": "one", "a": 9.0})), ("v", "num_indicator", "", none())], &["s.r>v.value"]), &[("one", "One", one)]);
    assert_eq!(finish(p)["values"]["v"], 9.0);
    let part = program(&[("c", "wire_in", "", json!({"type": "{dbl,[{str,i32}]}"})), ("u", "unbundle", "", none()), ("r", "num_indicator", "", none())], &["c.value>u.cluster", "u.element 0>r.value"]);
    assert_eq!(problems(part), Vec::<String>::new());
}

#[test]
fn array_controls_and_constants() {
    let p = program(&[("a", "array_control", "", json!({"type": "[dbl]", "value": [1, 2.5]})), ("c", "array_const", "", json!({"type": "[i32]", "value": [1, 2, 3]})), ("t", "array_control", "", json!({"type": "[str]", "value": ["x", "y"]})),
        ("s", "array_sum", "", none()), ("k", "array_sum", "", none()), ("o", "num_indicator", "", none()), ("q", "num_indicator", "", none()), ("u", "array_indicator", "", none())],
        &["a.value>s.array", "c.value>k.array", "s.sum>o.value", "k.sum>q.value", "t.value>u.value"]);
    let v = finish(p)["values"].clone();
    assert_eq!((&v["o"], &v["q"], &v["u"]), (&json!(3.5), &json!(6.0), &json!(["x", "y"])));

    // Changed while it runs, and as an unwired input of a sub-VI.
    let app = App::default();
    let p = program(&[("w", "while", "", none()), ("a", "array_control", "w", json!({"type": "[dbl]", "value": []})), ("s", "array_sum", "w", none()), ("o", "num_indicator", "w", none()), ("x", "bool_control", "w", json!({"action": "latch"})), ("m", "wait", "w", json!({"milliseconds": 1}))],
        &["w|a.value>s.array", "w|s.sum>o.value", "w|x.value>w.stop"]);
    app.call("run", json!({ "program": p })).unwrap();
    app.call("set", json!({"id": "a", "value": vec![2.0; 1000]})).unwrap();
    wait(&app, |s| s["values"]["o"] == 2000.0);
    app.call("set", json!({"id": "x", "value": true})).unwrap();
    wait(&app, |s| s["running"] == false);
    let part = program(&[("a", "array_control", "", json!({"type": "[dbl]", "value": [4, 5]})), ("s", "array_sum", "", none()), ("r", "num_indicator", "", none())], &["a.value>s.array", "s.sum>r.value"]);
    let p = with_subs(program(&[("s", "subvi", "", json!({"sub": "p"})), ("v", "num_indicator", "", none())], &["s.r>v.value"]), &[("p", "P", part)]);
    assert_eq!(finish(p)["values"]["v"], 9.0);
}

#[test]
fn breakpoints_and_single_steps() {
    // A loop: i -> +1 -> squared -> shown. It pauses before the square.
    let mut p = program(&[("k", "num_const", "", i(3)), ("f", "for", "", none()), ("a", "inc", "f", none()), ("b", "square", "f", none()), ("o", "num_indicator", "f", none())],
        &["k.value>f.N", "f|f.i>a.x", "f|a.x+1>b.x", "f|b.x²>o.value"]);
    p["nodes"][3]["stop"] = json!(true);
    let app = App::default();
    let go = |op: &str| { app.call(op, json!({"on": false})).unwrap(); };
    app.call("run", json!({ "program": p, "watch": 1 })).unwrap();
    let s = wait(&app, |s| s["at"] == "b");
    assert_eq!((&s["paused"], &s["wires"]["a:x+1"], &s["values"]["o"]), (&json!(true), &json!(1), &json!(0.0)));
    go("step");
    let s = wait(&app, |s| s["at"] == "o");
    assert_eq!((&s["wires"]["b:x²"], &s["values"]["o"]), (&json!(1), &json!(0.0)));
    go("step");
    assert_eq!(wait(&app, |s| s["at"] == "a")["values"]["o"], 1.0);
    // On to the next time round, then without the breakpoint to the end.
    go("pause");
    wait(&app, |s| s["at"] == "b" && s["wires"]["a:x+1"] == 2);
    app.call("break", json!({"id": "b", "on": false})).unwrap();
    go("pause");
    let s = wait(&app, |s| s["running"] == false);
    assert_eq!((&s["values"]["o"], &s["at"]), (&json!(9.0), &Value::Null));

    // One inside a sub-VI shows on its block; a paused program can be stopped.
    let mut part = program(&[("x", "num_const", "", n(2.0)), ("q", "square", "", none()), ("r", "num_indicator", "", none())], &["x.value>q.x", "q.x²>r.value"]);
    part["nodes"][1]["stop"] = json!(true);
    let p = with_subs(program(&[("s", "subvi", "", json!({"sub": "p"})), ("v", "num_indicator", "", none())], &["s.r>v.value"]), &[("p", "P", part)]);
    app.call("run", json!({ "program": p })).unwrap();
    wait(&app, |s| s["at"] == "s");
    go("abort");
    wait(&app, |s| s["running"] == false && s["paused"] == false);
}

#[test]
fn steps_into_over_and_out_and_conditions() {
    let part = program(&[("x", "num_const", "", n(2.0)), ("q", "square", "", none()), ("r", "num_indicator", "", none())], &["x.value>q.x", "q.x²>r.value"]);
    let build = || {
        let mut p = with_subs(program(&[("k", "num_const", "", i(3)), ("f", "for", "", none()), ("a", "inc", "f", none()), ("o", "num_indicator", "f", none()), ("s", "subvi", "", json!({"sub": "p"})), ("t", "sqrt", "", none()), ("v", "num_indicator", "", none())],
            &["k.value>f.N", "f|f.i>a.x", "f|a.x+1>o.value", "s.r>t.x", "t.√x>v.value"]), &[("p", "P", part.clone())]);
        p["nodes"][4]["stop"] = json!(true);
        p
    };
    let app = App::default();
    let step = |how: &str| { app.call("step", json!({"how": how})).unwrap(); };
    let deep = |id: &'static str| wait(&app, |s| s["deep"] == id);
    // Into the sub-VI, then out of it: to what comes after, with all of it done.
    app.call("run", json!({ "program": build() })).unwrap();
    deep("s");
    step("into");
    deep("s/q");
    step("out");
    let s = wait(&app, |s| s["paused"] == true && s["deep"] != "s/q" && s["deep"] != "s");
    assert!(!s["deep"].as_str().unwrap().starts_with("s/"), "{s}");
    app.call("abort", json!({})).unwrap();
    wait(&app, |s| s["running"] == false);
    // Over it.
    app.call("run", json!({ "program": build() })).unwrap();
    deep("s");
    step("over");
    let s = wait(&app, |s| s["paused"] == true && s["deep"] != "s");
    assert!(!s["deep"].as_str().unwrap().starts_with("s/"), "{s}");
    // Out of the program: on to its end.
    while app.call("snapshot", json!({})).unwrap()["running"] == true { step("out"); std::thread::sleep(std::time::Duration::from_millis(5)) }
    assert_eq!(app.call("snapshot", json!({})).unwrap()["values"]["v"], 2.0);

    // A loop that pauses once i + 1 is above 2, and says which wire did it.
    let mut p = build();
    p["nodes"][4]["stop"] = json!(false);
    app.call("run", json!({ "program": p, "watch": 1, "conditions": {"a:x+1": {"op": "gt", "value": 2}} })).unwrap();
    let s = wait(&app, |s| s["paused"] == true);
    assert_eq!((&s["because"], &s["wires"]["a:x+1"], &s["at"]), (&json!("a:x+1"), &json!(3), &json!("o")));
    app.call("conditions", json!({"all": {}})).unwrap();
    app.call("pause", json!({"on": false})).unwrap();
    assert_eq!(wait(&app, |s| s["running"] == false)["values"]["o"], 3.0);
}

/// A loop round an event structure: Gain, OK and the timeout, which counts.
fn eventful(timeout: i32) -> Value {
    let mut p = program(&[
        ("gain", "num_control", "", json!({"value": 1.0, "rep": "dbl"})), ("z", "num_const", "", i(0)),
        ("l", "while", "", json!({"tunnels": ["c shift"]})),
        ("e", "event", "l", json!({"frames": ["timeout", "change:gain", "change:ok"], "timeout": timeout, "tunnels": ["c in", "n out", "stop out default"]})),
        ("a", "inc", "e", none()),
        ("new", "num_indicator", "e#1", none()), ("old", "num_indicator", "e#1", none()), ("w", "wait", "e#1", json!({"milliseconds": 40})), ("b", "inc", "e#1", none()),
        ("ok", "bool_control", "e#2", json!({"action": "latch"})), ("n", "num_indicator", "l", none()),
    ], &["z.value>l.c:init", "l|l.c:get>e.c:a", "l|e.n:b>l.c:put", "l|e.n:b>n.value", "l|e.stop:b>l.stop",
        "e|e.c:b>a.x", "e|a.x+1>e.n:a", "e#1|e.new:1>new.value", "e#1|e.old:1>old.value", "e#1|e.c:b>b.x", "e#1|b.x+1>e.n:a",
        "e#2|ok.value>e.stop:a", "e#2|e.c:b>e.n:a"]);
    p["nodes"][3]["inputs"] = json!({"timeout": timeout});
    p
}

#[test]
fn event_structures_wait_for_the_user() {
    let app = App::default();
    let set = |id: &str, v: Value| { app.call("set", json!({"id": id, "value": v})).unwrap(); };
    app.call("run", json!({ "program": eventful(-1), "watch": 1 })).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(wait(&app, |_| true)["values"]["n"], 0.0); // nothing happens by itself
    // Changes that come while it is busy wait their turn; none is lost.
    for v in [2.0, 3.0, 3.0, 4.0] { set("gain", json!(v)); }
    let s = wait(&app, |s| s["values"]["n"] == 3.0);
    assert_eq!((&s["values"]["new"], &s["values"]["old"]), (&json!(4.0), &json!(3.0)));
    // Pressing the button ends the loop, and the button springs back.
    set("ok", json!(true));
    let s = wait(&app, |s| s["running"] == false);
    assert_eq!((&s["values"]["n"], &s["values"]["ok"], &s["failure"]), (&json!(3.0), &json!(false), &Value::Null));
    // While it waits it takes next to no work, and can be stopped at once.
    app.call("run", json!({ "program": eventful(-1) })).unwrap();
    assert!(app.call("snapshot", none()).unwrap()["time"].as_f64().unwrap() < 5.0);
    let at = Instant::now();
    app.call("abort", none()).unwrap();
    assert!(at.elapsed() < Duration::from_millis(200));
    // The timeout.
    app.call("run", json!({ "program": eventful(5) })).unwrap();
    wait(&app, |s| s["values"]["n"].as_f64().unwrap() > 5.0);
    app.call("abort", none()).unwrap();
}

/// Mouse, keys and user events: what each tells, and in order.
#[test]
fn event_structures_hear_the_mouse_and_keys() {
    let app = App::default();
    let p = program(&[
        ("lamp", "bool_indicator", "", none()), ("z", "num_const", "", i(0)),
        ("l", "while", "", json!({"tunnels": ["c shift"]})),
        ("e", "event", "l", json!({"frames": ["mouse_down:*,mouse_up:lamp", "key_down:*", "user:go", "mouse_move:*"], "tunnels": ["c in", "n out default", "stop out default"]})),
        ("x", "num_indicator", "e", none()), ("who", "str_indicator", "e", none()),
        ("key", "str_indicator", "e#1", none()), ("send", "event_send", "e#1", none()), ("t", "bool_const", "e#1", json!({"value": false})),
        ("got", "str_indicator", "e#2", none()), ("yes", "bool_const", "e#2", json!({"value": true})),
        ("mx", "num_indicator", "e#3", none()), ("w", "wait", "e#3", none()), ("inc", "inc", "e#3", none()), ("n", "num_indicator", "l", none()),
    ], &["z.value>l.c:init", "l|l.c:get>e.c:a", "l|e.n:b>l.c:put", "l|e.n:b>n.value", "l|e.stop:b>l.stop", "e|e.x:0>x.value", "e|e.source:0>who.value", "e|e.c:b>e.n:a",
        "e#1|e.key:1>key.value", "e#1|e.key:1>send.text", "e#1|e.c:b>e.n:a", "e#2|e.text:2>got.value", "e#2|yes.value>e.stop:a", "e#2|e.c:b>e.n:a",
        "e#3|e.x:3>mx.value", "e#3|e.c:b>inc.x", "e#3|inc.x+1>e.n:a"]);
    let mut p = p;
    for n in p["nodes"].as_array_mut().unwrap() {
        if n["id"] == "send" { n["inputs"] = json!({"name": "go"}); }
        if n["id"] == "w" { n["inputs"] = json!({"milliseconds": 60}); }
    }
    app.call("run", json!({ "program": p })).unwrap();
    let list = |l: Value| { app.call("events", json!({ "list": l })).unwrap(); };
    list(json!([{"event": "mouse_down", "on": "*", "data": {"x": 12, "source": "a"}}]));
    let s = wait(&app, |s| s["values"]["x"] == 12.0);
    assert_eq!(s["values"]["who"], "a");
    // While the structure is busy, a moving mouse leaves only its last place.
    list(json!((0..50).map(|k| json!({"event": "mouse_move", "on": "*", "data": {"x": k}})).collect::<Vec<_>>()));
    let s = wait(&app, |s| s["values"]["mx"] == 49.0);
    assert!(s["values"]["n"].as_f64().unwrap() <= 3.0, "{s}");
    // Nobody waits for this one. The key then sends an event of the program's own.
    list(json!([{"event": "mouse_up", "on": "*", "data": {"x": 1}}, {"event": "key_down", "on": "*", "data": {"key": "q"}}]));
    let s = wait(&app, |s| s["running"] == false);
    assert_eq!((&s["values"]["key"], &s["values"]["got"], &s["values"]["x"], &s["failure"]), (&json!("q"), &json!("q"), &json!(12.0), &Value::Null));
}

#[test]
fn event_structures_say_what_is_wrong() {
    let with = |frames: Value| { let mut p = eventful(-1); p["nodes"][3]["props"]["frames"] = frames; problems(p).join(" ") };
    assert_eq!(with(json!(["timeout", "change:gain", "change:ok"])), "");
    assert!(with(json!(["timeout", "change:gain", ""])).contains("Frame 2 waits for nothing yet"));
    assert!(with(json!(["timeout", "change:gain", "change:gone"])).contains("frame 2 waits for is gone"));
    assert!(with(json!(["timeout", "change:gain", "change:ok,change:gain"])).contains("Two frames wait for"));
    assert!(with(json!(["timeout", "change:gain,change:ok", "timeout"])).contains("different types"));
    assert!(with(json!(["timeout", "change:gain", "mouse_down:gone"])).contains("frame 2 waits for is gone"));
    assert!(with(json!(["timeout", "change:gain", "resize:gain"])).contains("is gone"));
    assert!(with(json!(["timeout", "change:gain", "wink:gain"])).contains("There is no event “wink”"));
    let mut p = eventful(5);
    p["nodes"][3]["props"]["frames"] = json!(["change:x", "change:gain", "change:ok"]);
    assert!(problems(p).join(" ").contains("no frame for it"));
}

#[test]
fn graphs_get_what_they_draw() {
    use vicraft_engine::panel::{curves, grid, groups};
    use vicraft_engine::value::Value;
    let list = |v: Vec<Value>| Value::List(v.into());
    // Error bars, with fewer errors than points.
    let c = curves(&Value::Group(vec![Value::nums(vec![1.0, 2.0]), Value::nums(vec![3.0, 4.0]), Value::nums(vec![0.5])].into()), 100);
    assert_eq!(c["xy"][0], json!([[1.0, 2.0], [3.0, 4.0], [0.5, null]]));
    // A big map comes in blocks; a short row leaves a gap.
    let g = grid(&list(vec![Value::nums(vec![1.0, 2.0, 3.0]), Value::nums(vec![4.0])]));
    assert_eq!((&g["z"][0], &g["z"][1]), (&json!([1.0, 2.0, 3.0]), &json!([4.0, null, null])));
    let g = grid(&list((0..10).map(|k| Value::nums(vec![k as f64; 480])).collect()));
    assert_eq!((g["z"][0].as_array().unwrap().len(), g["nx"].as_u64(), g["hi"].as_f64()), (240, Some(480), Some(9.0)));
    // Quartiles, whiskers and what lies outside.
    let g = groups(&Value::nums(vec![1.0, 2.0, 3.0, 4.0, 5.0, 100.0]), 10);
    let one = &g["groups"][0];
    assert_eq!((&one["q"], &one["reach"], &one["out"]), (&json!([1.0, 2.25, 3.5, 4.75, 100.0]), &json!([1.0, 5.0]), &json!([100.0])));
    assert_eq!(one["bins"], json!([5, 0, 0, 0, 0, 0, 0, 0, 0, 1]));
    // Nothing at all must not fall over.
    assert_eq!(groups(&Value::nums(vec![]), 5)["groups"][0]["n"], 0);
    assert_eq!(grid(&list(vec![]))["z"], json!([]));
}

#[test]
fn peaks_are_found_and_fitted() {
    use vicraft_engine::fit::{Ask, peaks};
    let near = |a: f64, b: f64, by: f64| assert!((a - b).abs() < by, "{a} is not {b}");
    // Noise that is the same each time.
    let mut seed = 7u32;
    let mut noise = move || { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); seed as f64 / u32::MAX as f64 - 0.5 };
    let gauss = |x: f64, h: f64, c: f64, w: f64| h * (-4.0 * 2f64.ln() * ((x - c) / w).powi(2)).exp();
    let lorentz = |x: f64, h: f64, c: f64, w: f64| h / (1.0 + 4.0 * ((x - c) / w).powi(2));
    // Counted downwards, as binding energies often are.
    let x: Vec<f64> = (0..600).map(|k| 300.0 - k as f64 * 0.05).collect();
    let y: Vec<f64> = x.iter().map(|&x| 50.0 + 0.4 * (x - 280.0) + gauss(x, 100.0, 285.0, 1.4) + gauss(x, 40.0, 288.6, 1.8) + 4.0 * noise()).collect();
    let f = peaks(&x, &y, Ask { count: 0, shape: 0, background: 2 });
    assert_eq!(f.peaks.len(), 2, "{:?}", f.peaks);
    near(f.peaks[0].at, 285.0, 0.02);
    near(f.peaks[0].width, 1.4, 0.05);
    near(f.peaks[1].at, 288.6, 0.05);
    near(f.peaks[1].area, 40.0 * 1.8 * 1.0645, 4.0);
    assert!(f.r2 > 0.99 && f.peaks[0].off > 0.0 && f.peaks[0].off < 0.01);
    near(f.background[100], 50.0 + 0.4 * 15.0, 1.0);
    // A shoulder that makes no top of its own, when told that there are two.
    let y: Vec<f64> = x.iter().map(|&x| gauss(x, 100.0, 285.0, 1.6) + gauss(x, 45.0, 286.3, 1.6) + noise()).collect();
    let f = peaks(&x, &y, Ask { count: 2, shape: 0, background: 0 });
    near(f.peaks[0].at, 285.0, 0.03);
    near(f.peaks[1].at, 286.3, 0.05);
    near(f.peaks[1].height, 45.0, 2.0);
    // Other shapes, and a step behind the peak.
    let y: Vec<f64> = x.iter().map(|&x| lorentz(x, 30.0, 290.0, 2.0)).collect();
    let f = peaks(&x, &y, Ask { count: 1, shape: 1, background: 0 });
    near(f.peaks[0].area, 30.0 * 2.0 * std::f64::consts::FRAC_PI_2, 0.01);
    let f = peaks(&x, &y, Ask { count: 1, shape: 2, background: 0 });
    near(f.peaks[0].width, 2.0, 0.01);
    let step = |x: f64| 20.0 / (1.0 + (-(x - 285.0) * 4.0f64).exp());
    let y: Vec<f64> = x.iter().map(|&x| 10.0 + step(x) + gauss(x, 200.0, 285.0, 1.2)).collect();
    let f = peaks(&x, &y, Ask { count: 0, shape: 0, background: 3 });
    assert_eq!(f.peaks.len(), 1);
    near(f.peaks[0].at, 285.0, 0.02);
    near(f.peaks[0].height, 200.0, 5.0);
    // Only noise has no peaks, and odd data must not fall over.
    let y: Vec<f64> = x.iter().map(|_| noise()).collect();
    assert_eq!(peaks(&x, &y, Ask { count: 0, shape: 0, background: 1 }).peaks.len(), 0);
    for (x, y) in [(vec![], vec![]), (vec![1.0; 9], vec![2.0; 9]), (vec![f64::NAN, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0], vec![0.0; 7]), ((0..9).map(f64::from).collect(), vec![3.0; 9])] {
        for shape in 0..3 {
            for background in 0..4 {
                for count in [0, 3] {
                    assert_eq!(peaks(&x, &y, Ask { count, shape, background }).fit.len(), x.len());
                }
            }
        }
    }
}

/// Each Arduino block and the sub-VI made of what is inside it do the same.
#[test]
fn the_insides_of_the_arduino_blocks_do_what_the_blocks_do() {
    let insides: Value = serde_json::from_str(include_str!("../../src/insides.json")).unwrap();
    let catalogue: Value = serde_json::from_str(include_str!("../catalogue.json")).unwrap();
    // On pins whose value does not change with time, or not by much.
    let set = |kind: &str| match kind {
        "arduino_analog_read" => (json!({"pin": 4}), 0.0),
        "arduino_digital_read" => (json!({"pin": 13}), 0.0),
        "arduino_digital_write" => (json!({"level": true}), 0.0),
        "arduino_pwm" => (json!({"duty %": 40.0}), 0.0),
        "arduino_servo" => (json!({"angle °": 77.7}), 0.0),
        "arduino_tone" => (json!({"Hz (0: off)": 440.0}), 0.0),
        "arduino_count" => (json!({}), 3.0),
        _ => (json!({}), 2.0),
    };
    assert_eq!(insides.as_object().unwrap().len(), 9);
    for (kind, part) in insides.as_object().unwrap() {
        let s = catalogue.as_array().unwrap().iter().find(|s| s["kind"] == *kind).unwrap();
        let (given, near) = set(kind);
        let label = |id: &Value| part["nodes"].as_array().unwrap().iter().find(|n| n["id"] == *id).unwrap()["label"].clone();
        let port = |name: &str, dir: &str| part["nodes"].as_array().unwrap().iter()
            .find(|n| n["label"] == name && (n["kind"].as_str().unwrap().ends_with("_control") || n["kind"] == "wire_in") == (dir == "in")).unwrap_or_else(|| panic!("{kind}: no {name}"))["id"].as_str().unwrap().to_string();
        // Every terminal is there, once, and unwired ones have the block's own value.
        for p in s["in"].as_array().unwrap() {
            let id = port(p["name"].as_str().unwrap(), "in");
            assert_eq!(label(&json!(id)), p["name"]);
            if !p["default"].is_null() {
                let n = part["nodes"].as_array().unwrap().iter().find(|n| n["id"] == json!(id)).unwrap();
                assert_eq!(n["props"]["value"], p["default"], "{kind} {}", p["name"]);
            }
        }
        let inner: serde_json::Map<String, Value> = given.as_object().unwrap().iter().map(|(k, v)| (port(k, "in"), v.clone())).collect();
        let middle = s["out"].as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap()).find(|n| *n != "board" && *n != "error out");
        // The block, or its inside; then pins 5, 13 and 9 tell what it did.
        let run = |own: bool| {
            let mut nodes = vec![("o", "arduino_open", "", json!({"port": "Simulated"})), if own { ("b", "subvi", "", { let mut p = inner.clone(); p.insert("sub".into(), json!("s")); Value::Object(p) }) } else { ("b", kind.as_str(), "", given.clone()) },
                ("a5", "arduino_analog_read", "", json!({"pin": 5})), ("d", "arduino_digital_read", "", json!({"pin": 13})), ("v5", "num_indicator", "", none()), ("v13", "bool_indicator", "", none())];
            let port = |name: &str, dir: &str| if own { port(name, dir) } else { name.to_string() };
            let mut wires = vec![format!("o.board>b.{}", port("board", "in")), format!("b.{}>a5.board", port("board", "out")), "a5.board>d.board".into(), "a5.volts>v5.value".into(), "d.level>v13.value".into()];
            for (name, v) in given.as_object().unwrap().iter().filter(|(k, _)| *k != "pin") {
                nodes.push(("k", if v.is_boolean() { "bool_const" } else { "num_const" }, "", json!({"value": v})));
                wires.push(format!("k.value>b.{}", port(name, "in")));
            }
            if let Some(m) = middle {
                nodes.push(("out", if m == "level" { "bool_indicator" } else { "num_indicator" }, "", none()));
                wires.push(format!("b.{}>out.value", port(m, "out")));
            }
            let mut p = program(&nodes, &wires.iter().map(String::as_str).collect::<Vec<_>>());
            p["subs"] = json!({"s": part});
            let s = finish(p);
            assert_eq!(s["failure"], Value::Null, "{kind}");
            s["values"].clone()
        };
        let (a, b) = (run(false), run(true));
        assert_eq!((&a["v5"], &a["v13"]), (&b["v5"], &b["v13"]), "{kind}");
        match (a["out"].as_f64(), b["out"].as_f64()) {
            (Some(x), Some(y)) => assert!((x - y).abs() <= near + 1e-9 || kind == "arduino_pulse" && x == y, "{kind}: {x} and {y}"),
            _ => assert_eq!(a["out"], b["out"], "{kind}"),
        }
    }
}

#[test]
fn tunnels_that_join_choose_and_look_further_back() {
    let nodes = |tunnels: Value| [
        ("n", "num_const", "", i(6)), ("f", "for", "", json!({ "tunnels": tunnels })), ("three", "num_const", "f", i(3)), ("lt", "lt", "f", none()),
        ("two", "array_build", "f", json!({"n": 2})), ("zero", "num_const", "", n(0.0)), ("d", "to_dbl", "f", none()),
        ("a", "array_indicator", "", none()), ("b", "array_indicator", "", none()), ("c", "num_indicator", "", none()), ("e", "array_indicator", "", none()), ("g", "array_indicator", "", none()),
    ];
    let v = values(&nodes(json!(["a out join", "b out index when", "c out when", "e out join when", "s shift more", "g out index"])), &[
        "n.value>f.N", "zero.value>f.s:init", "zero.value>f.s:init2", "zero.value>f.s:init3", "f.a:b>a.value", "f.b:b>b.value", "f.c:b>c.value", "f.e:b>e.value", "f.g:b>g.value",
        "f|f.i>lt.x", "f|three.value>lt.y", "f|f.i>two.element 0", "f|three.value>two.element 1", "f|two.array>f.a:a", "f|f.i>f.b:a", "f|lt.result>f.b:when", "f|f.i>f.c:a", "f|lt.result>f.c:when",
        "f|two.array>f.e:a", "f|lt.result>f.e:when", "f|f.i>d.x", "f|d.dbl>f.s:put", "f|f.s:get3>f.g:a",
    ]);
    assert_eq!(v["a"], json!([0, 3, 1, 3, 2, 3, 3, 3, 4, 3, 5, 3]));
    assert_eq!((&v["b"], &v["e"]), (&json!([0, 1, 2]), &json!([0, 3, 1, 3, 2, 3])));
    assert_eq!(v["c"].as_f64(), Some(2.0));
    // What was put in three turns ago.
    assert_eq!(v["g"], json!([0.0, 0.0, 0.0, 0.0, 1.0, 2.0]));
    let bad = problems(program(&nodes(json!(["a out join", "b out when"])), &["n.value>f.N", "f.a:b>a.value", "f.b:b>c.value", "f|f.i>lt.x", "f|three.value>lt.y", "f|f.i>f.a:a", "f|f.i>f.b:a"]));
    assert!(bad.iter().any(|m| m.contains("puts arrays together")) && bad.iter().any(|m| m.contains("conditional tunnel")), "{bad:?}");
}

#[test]
fn an_ai_gets_answers() {
    use vicraft_engine::mcp::reply;
    use std::sync::Arc;
    let app = Arc::new(App::default());
    let page = app.clone();
    // The page: does what is asked, or says why not.
    std::thread::spawn(move || loop {
        let q = page.call("mcp_next", json!({ "page": "a" })).unwrap();
        if q.is_null() { continue; }
        let a = if q["tool"] == "look" { json!({ "id": q["id"], "ok": { "png": "AAAA" } }) } else if q["tool"] == "undo" { json!({ "id": q["id"], "error": "no" }) } else { json!({ "id": q["id"], "ok": q["args"] }) };
        page.call("mcp_answer", a).unwrap();
    });
    let pass = |t: &str, a: &Value| app.door.ask(t, a);
    let ask = |m: &str, p: Value| reply(&json!({ "jsonrpc": "2.0", "id": 7, "method": m, "params": p }), &pass).unwrap();
    let hello = ask("initialize", json!({ "protocolVersion": "2025-03-26" }));
    assert_eq!((&hello["id"], &hello["result"]["protocolVersion"]), (&json!(7), &json!("2025-03-26")));
    assert!(hello["result"]["instructions"].as_str().unwrap().contains("edit_program"));
    let tools = ask("tools/list", json!({}));
    for t in tools["result"]["tools"].as_array().unwrap() {
        assert!(t["name"].is_string() && t["description"].as_str().unwrap().len() > 20 && t["inputSchema"]["type"] == "object", "{t}");
    }
    let call = |name: &str, a: Value| ask("tools/call", json!({ "name": name, "arguments": a }))["result"].clone();
    assert!(call("guide", json!({ "topic": "shift" }))["content"][0]["text"].as_str().unwrap().starts_with("## Loops"));
    assert_eq!(call("look", json!({}))["content"][0], json!({ "type": "image", "data": "AAAA", "mimeType": "image/png" }));
    assert_eq!(call("undo", json!({}))["isError"], true);
    assert!(call("set_control", json!({ "id": "k", "value": 3 }))["content"][0]["text"].as_str().unwrap().contains("\"k\""));
    assert_eq!(ask("tools/call", json!({ "name": "end_show" }))["error"]["code"], -32602);
    // A page that goes away leaves nobody waiting.
    let lone = Arc::new(App::default());
    let other = lone.clone();
    let t = std::thread::spawn(move || other.door.ask("look", &json!({})));
    assert_eq!(lone.call("mcp_next", json!({ "page": "a" })).unwrap()["tool"], "look");
    let next = lone.clone();
    std::thread::spawn(move || next.call("mcp_next", json!({ "page": "b" })));
    assert!(t.join().unwrap().unwrap_err().contains("anew"));
    assert_eq!(ask("what", json!({}))["error"]["code"], -32601);
    assert!(reply(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }), &pass).is_none());
}

#[test]
fn decorations_do_nothing() {
    let v = json!({ "id": "d", "kind": "decor", "x": 0, "y": 0, "parent": "#panel", "frame": 0, "label": "Box", "props": { "style": "raised" } });
    let c = json!({ "id": "c", "kind": "num_const", "x": 0, "y": 0, "props": { "value": 4, "rep": "dbl" } });
    let i = json!({ "id": "i", "kind": "num_indicator", "x": 0, "y": 0, "props": { "rep": "dbl" } });
    let s = finish(json!({ "name": "t", "nodes": [v, c, i], "wires": [{ "id": "w", "from": { "node": "c", "port": "value" }, "to": { "node": "i", "port": "value" } }] }));
    assert_eq!(s["values"]["i"], 4.0);
}

/// A sub-VI whose shift register has nothing wired to its start keeps the value from
/// one call to the next, wherever it is called from: a driver that remembers.
#[test]
fn a_sub_vi_remembers_between_calls() {
    let node = |id: &str, kind: &str, parent: Value, frame: usize, props: Value| json!({"id": id, "kind": kind, "label": id, "parent": parent, "frame": frame, "props": props, "inputs": {}});
    let wire = |k: usize, from: (&str, &str), to: (&str, &str), parent: Value, frame: usize| json!({"id": format!("w{k}"), "parent": parent, "frame": frame, "from": {"node": from.0, "port": from.1}, "to": {"node": to.0, "port": to.1}});
    let none = Value::Null;
    let mut hold = node("L", "while", none.clone(), 0, json!({}));
    hold["tunnels"] = json!([{"id": "s", "kind": "shift", "index": false, "more": 0}, {"id": "a", "kind": "in", "index": false}]);
    let counter = json!({"name": "Counter driver", "nodes": [
        node("add", "num_control", none.clone(), 0, json!({"rep": "dbl", "value": 1})), hold,
        node("plus", "add", json!("L"), 0, json!({})), node("once", "bool_const", json!("L"), 0, json!({"value": true})),
        node("total", "num_indicator", none.clone(), 0, json!({"rep": "dbl"})),
    ], "wires": [
        wire(0, ("add", "value"), ("L", "a:a"), none.clone(), 0), wire(1, ("L", "s:get"), ("plus", "x"), json!("L"), 0), wire(2, ("L", "a:b"), ("plus", "y"), json!("L"), 0),
        wire(3, ("plus", "x+y"), ("L", "s:put"), json!("L"), 0), wire(4, ("once", "value"), ("L", "stop"), json!("L"), 0), wire(5, ("L", "s:out"), ("total", "value"), none.clone(), 0),
    ]});
    let s = json!("S");
    let main = json!({"subs": {"c": counter}, "nodes": [
        node("S", "sequence", none.clone(), 0, json!({"frames": ["0", "1", "2"]})),
        node("c1", "subvi", s.clone(), 0, json!({"sub": "c"})), node("c2", "subvi", s.clone(), 1, json!({"sub": "c"})), node("c3", "subvi", s.clone(), 2, json!({"sub": "c"})),
        node("five", "num_const", s.clone(), 1, json!({"value": 5, "rep": "dbl"})),
        node("o1", "num_indicator", s.clone(), 0, json!({"rep": "dbl"})), node("o2", "num_indicator", s.clone(), 1, json!({"rep": "dbl"})), node("o3", "num_indicator", s.clone(), 2, json!({"rep": "dbl"})),
    ], "wires": [
        wire(0, ("c1", "total"), ("o1", "value"), s.clone(), 0), wire(1, ("five", "value"), ("c2", "add"), s.clone(), 1),
        wire(2, ("c2", "total"), ("o2", "value"), s.clone(), 1), wire(3, ("c3", "total"), ("o3", "value"), s.clone(), 2),
    ]});
    let v = finish(main.clone());
    assert_eq!((v["values"]["o1"].as_f64(), v["values"]["o2"].as_f64(), v["values"]["o3"].as_f64()), (Some(1.0), Some(6.0), Some(7.0)));
    // A new run starts afresh.
    assert_eq!(finish(main)["values"]["o3"], 7.0);
}

#[test]
fn arithmetic_on_clusters_of_numbers() {
    // As in LabVIEW: a cluster plus a cluster goes element by element, and a number is taken from each.
    let v = values(&[
        ("a", "cluster_const", "", json!({"type": "{x:dbl,y:dbl}", "value": [1, 2]})), ("b", "cluster_const", "", json!({"type": "{x:dbl,y:dbl}", "value": [10, 20]})),
        ("one", "num_const", "", n(1.0)), ("add", "add", "", none()), ("sub", "sub", "", none()), ("u", "unbundle", "", json!({"n": 2})),
        ("ox", "num_indicator", "", none()), ("oy", "num_indicator", "", none()),
    ], &["a.value>add.x", "b.value>add.y", "add.x+y>sub.x", "one.value>sub.y", "sub.x−y>u.cluster", "u.element 0>ox.value", "u.element 1>oy.value"]);
    assert_eq!((v["ox"].as_f64(), v["oy"].as_f64()), (Some(10.0), Some(21.0)));
}
