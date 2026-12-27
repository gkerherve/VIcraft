//! NI-DAQmx: on the pretend device, and through a stand-in for NI's driver.
use serde_json::json;
use std::sync::atomic::AtomicBool;
use std::time::Instant;
use vicraft_engine::daq::{Daq, Task};
use vicraft_engine::value::Value;

const NUM: fn(f64) -> Value = Value::Num;
const INT: fn(i32) -> Value = Value::Int;
fn text(s: &str) -> Value { Value::text(s.to_string()) }
fn open(d: Daq, x: &[Value]) -> Result<Task, String> { Task::open(d, x) }
fn call(t: &mut Task, d: Daq, x: &[Value]) -> Result<Vec<Value>, String> {
    t.call(d, &[&[Value::Empty][..], x].concat(), &AtomicBool::new(false))
}
fn ai(s: &str) -> Task { open(Daq::Ai, &[text(s), NUM(-10.0), NUM(10.0)]).unwrap() }
fn rows(v: &Value) -> Vec<Vec<f64>> { v.items().iter().map(|r| r.floats().into_owned()).collect() }

#[test]
fn the_pretend_device() {
    let mut t = ai("SimDev1/ai0:1");
    assert!(call(&mut t, Daq::Read, &[NUM(1.0)]).unwrap()[0].num().abs() < 2.1);
    assert_eq!(call(&mut t, Daq::ReadAll, &[NUM(1.0)]).unwrap()[0].floats().len(), 2);
    // A finite task: 200 samples at 2 kHz take a tenth of a second.
    call(&mut t, Daq::Timing, &[NUM(2000.0), INT(200), INT(0)]).unwrap();
    let from = Instant::now();
    let r = rows(&call(&mut t, Daq::ReadTable, &[INT(-1), NUM(5.0)]).unwrap()[0]);
    assert_eq!((r.len(), r[0].len(), r[1].len()), (2, 200, 200));
    assert!(from.elapsed().as_secs_f64() >= 0.099);
    // Channel 0 is a 5 Hz sine of 2 V: a quarter turn after 50 ms.
    assert!((r[0][100] - 2.0).abs() < 0.05, "{}", r[0][100]);
    assert!(call(&mut t, Daq::ReadTable, &[INT(1), NUM(5.0)]).unwrap_err().contains("read already"));
    // Continuous, in LabVIEW's own number; stopping the program ends a long wait.
    call(&mut t, Daq::Stop, &[]).unwrap();
    call(&mut t, Daq::Timing, &[NUM(1000.0), INT(100), INT(10123)]).unwrap();
    let w = call(&mut t, Daq::ReadWave, &[INT(20), NUM(5.0)]).unwrap();
    let Value::Group(g) = &w[0] else { panic!() };
    assert_eq!((g[1].num(), g[2].floats().len()), (0.001, 20));
    let halted = t.call(Daq::ReadSamples, &[Value::Empty, INT(1_000_000), NUM(-1.0)], &AtomicBool::new(true));
    assert!(halted.unwrap_err().contains("stopped"));
    assert!(call(&mut t, Daq::ReadSamples, &[INT(5000), NUM(0.01)]).unwrap_err().contains("0.01 s"));
    // An output is seen by the input of its number, a line by itself.
    let mut o = open(Daq::Ao, &[text("SimDev1/ao5"), NUM(0.0), NUM(5.0)]).unwrap();
    call(&mut o, Daq::Write, &[NUM(3.0), NUM(1.0)]).unwrap();
    assert!((call(&mut ai("SimDev1/ai5"), Daq::Read, &[NUM(1.0)]).unwrap()[0].num() - 3.0).abs() < 0.03);
    let mut d = open(Daq::Do, &[text("SimDev1/port0/line2:3")]).unwrap();
    call(&mut d, Daq::WriteBools, &[Value::array(&vicraft_engine::value::Type::Bool, vec![Value::Bool(false), Value::Bool(true)]), NUM(1.0)]).unwrap();
    let mut i = open(Daq::Di, &[text("SimDev1/port0/line2:3")]).unwrap();
    let got: Vec<bool> = call(&mut i, Daq::ReadBools, &[NUM(1.0)]).unwrap()[0].items().iter().map(Value::flag).collect();
    assert_eq!(got, [false, true]);
    let mut k = open(Daq::Tc, &[text("SimDev1/ai0"), NUM(0.0), NUM(100.0), INT(1)]).unwrap();
    assert!((18.0..27.0).contains(&call(&mut k, Daq::Read, &[NUM(1.0)]).unwrap()[0].num()));
    // What makes no sense is said.
    assert!(call(&mut o, Daq::Read, &[NUM(1.0)]).unwrap_err().contains("analog outputs"));
    assert!(open(Daq::Ai, &[text(""), NUM(0.0), NUM(1.0)]).is_err());
    assert!(open(Daq::Ai, &[text("SimDev1/ai0"), NUM(5.0), NUM(1.0)]).is_err());
    assert!(open(Daq::Ai, &[text("SimDev1/ai0, Dev1/ai0"), NUM(0.0), NUM(1.0)]).is_err());
}

/// The stand-in has the signatures of NI's own header, and refuses anything
/// that does not arrive as it should.
#[cfg(unix)]
#[test]
fn through_the_driver() {
    let lib = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("fake_nidaqmx.so");
    let src = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fake_nidaqmx.c");
    assert!(std::process::Command::new("cc").args(["-shared", "-fPIC", "-o"]).arg(&lib).arg(src).status().unwrap().success());
    // Only this test looks for a driver.
    unsafe { std::env::set_var("VICRAFT_NIDAQMX", &lib) };
    {
        let mut t = ai("Dev1/ai0:2");
        assert_eq!(call(&mut t, Daq::ReadAll, &[NUM(1.0)]).unwrap()[0].floats().to_vec(), [0.0, 100.0, 200.0]);
        call(&mut t, Daq::Timing, &[NUM(500.0), INT(4), INT(0)]).unwrap();
        call(&mut t, Daq::Trigger, &[text("/Dev1/PFI0"), INT(1)]).unwrap();
        call(&mut t, Daq::Start, &[]).unwrap();
        assert_eq!(rows(&call(&mut t, Daq::ReadTable, &[INT(-1), NUM(1.0)]).unwrap()[0]), [[0.0, 1.0, 2.0, 3.0], [100.0, 101.0, 102.0, 103.0], [200.0, 201.0, 202.0, 203.0]]);
        assert_eq!(call(&mut t, Daq::Rate, &[]).unwrap()[0].num(), 500.0);
        call(&mut t, Daq::Wait, &[NUM(1.0)]).unwrap();
        call(&mut t, Daq::Stop, &[]).unwrap();
        call(&mut t, Daq::Timing, &[NUM(500.0), INT(4), INT(1)]).unwrap();
        assert_eq!(call(&mut t, Daq::ReadSamples, &[INT(-1), NUM(1.0)]).unwrap()[0].floats().len(), 50);
        // Type K, by its place in the menu and by NI's number.
        for k in [1, 10073] {
            let mut t = open(Daq::Tc, &[text("Dev1/ai0"), NUM(0.0), NUM(100.0), INT(k)]).unwrap();
            assert_eq!(call(&mut t, Daq::Read, &[NUM(1.0)]).unwrap()[0].num(), 10073.0);
        }
        let mut o = open(Daq::Ao, &[text("Dev1/ao0"), NUM(0.0), NUM(5.0)]).unwrap();
        call(&mut o, Daq::Write, &[NUM(3.0), NUM(1.0)]).unwrap();
        assert!(call(&mut o, Daq::Write, &[NUM(9.0), NUM(1.0)]).unwrap_err().contains("larger than the maximum"));
        call(&mut o, Daq::WriteSamples, &[Value::nums(vec![1.0, 2.0]), NUM(1.0)]).unwrap();
        let mut d = open(Daq::Do, &[text("Dev1/port0/line0:1")]).unwrap();
        call(&mut d, Daq::WriteBool, &[Value::Bool(true), NUM(1.0)]).unwrap();
        assert!(call(&mut d, Daq::ReadBools, &[NUM(1.0)]).unwrap()[0].items().iter().all(Value::flag));
        let mut c = open(Daq::Ci, &[text("Dev1/ctr0"), INT(1)]).unwrap();
        assert_eq!(call(&mut c, Daq::ReadCount, &[NUM(1.0)]).unwrap()[0], INT(42));
        assert!(open(Daq::Ai, &[text("Dev9/ai0"), NUM(0.0), NUM(1.0)]).err().unwrap().contains("Device identifier"));
    }
    // Every task was cleared, the refused one too.
    unsafe {
        let l = libloading::Library::new(&lib).unwrap();
        assert_eq!(l.get::<unsafe extern "C" fn() -> i32>(b"fake_open").unwrap()(), 0);
    }
}

/// Block after block along the task wire, and a graph of waveforms.
#[test]
fn as_a_program() {
    let node = |id: &str, kind: &str, inputs: serde_json::Value| json!({"id": id, "kind": kind, "label": id, "x": 0, "y": 0, "parent": null, "frame": 0, "inputs": inputs, "props": {}});
    let wires = ["o.task > t.task", "t.task > s.task", "s.task > r.task", "r.task > c.task", "r.waveforms > g.value", "o.error out > t.error in"];
    let end = |s: &str| { let (a, b) = s.split_once('.').unwrap(); json!({"node": a, "port": b}) };
    let p = json!({"format": "vicraft", "version": 1, "name": "t", "nodes": [node("o", "daq_ai", json!({"channels": "SimDev1/ai0:1"})), node("t", "daq_timing", json!({"rate Hz": 1000, "samples per channel": 50})), node("s", "daq_start", json!({})), node("r", "daq_read_waves", json!({})), node("c", "daq_clear", json!({})), node("g", "graph", json!({}))],
        "wires": wires.iter().enumerate().map(|(k, w)| { let (a, b) = w.split_once(" > ").unwrap(); json!({"id": format!("w{k}"), "parent": null, "frame": 0, "from": end(a), "to": end(b)}) }).collect::<Vec<_>>()});
    let app = vicraft_engine::api::App::default();
    assert_eq!(app.call("check", json!({"program": p})).unwrap()["problems"], json!([]));
    app.call("run", json!({"program": p})).unwrap();
    let s = loop {
        let s = app.call("snapshot", json!({"widths": {"g": 300}})).unwrap();
        if s["running"] == false { break s }
        std::thread::sleep(std::time::Duration::from_millis(2));
    };
    assert!(s["failure"].is_null(), "{s}");
    let g = &s["values"]["g"];
    assert_eq!((g["plots"].as_array().unwrap().len(), g["x0"].as_f64(), g["dx"].as_f64()), (2, Some(0.0), Some(0.001)), "{g}");
}
