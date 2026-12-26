//! Files, folders, settings, sound, TDMS and dialogs, in a folder of their own.
use serde_json::{Value as Json, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use vicraft_engine::api::App;
use vicraft_engine::files::{ALL, PURE};
use vicraft_engine::maths::Rule;
use vicraft_engine::value::Value;

struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Folder {
        let p = std::env::temp_dir().join(format!("vicraft-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Folder(p)
    }
    fn at(&self, name: &str) -> Value { s(self.0.join(name).to_str().unwrap()) }
    fn text(&self, name: &str) -> String { std::fs::read_to_string(self.0.join(name)).unwrap() }
    fn put(&self, name: &str, t: &str) { std::fs::write(self.0.join(name), t).unwrap() }
}
impl Drop for Folder {
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
}
fn s(t: &str) -> Value { Value::text(t) }
fn d(v: &[f64]) -> Value { Value::nums(v.to_vec()) }
fn list(v: Vec<Value>) -> Value { Value::List(Arc::new(v)) }
fn words(v: &[&str]) -> Value { list(v.iter().map(|t| s(t)).collect()) }
const N: fn(i32) -> Value = Value::Int;
const B: fn(bool) -> Value = Value::Bool;
fn run(kind: &str, x: &[Value]) -> Result<Vec<Value>, String> { ALL.iter().find(|b| b.0 == kind).unwrap().1(x) }
fn pure(kind: &str, x: &[Value]) -> Vec<Value> {
    let Rule::Do(f) = PURE.iter().find(|b| b.0 == kind).unwrap().1 else { panic!() };
    f(&x.iter().collect::<Vec<_>>()).unwrap()
}
fn names(v: &Value) -> Vec<String> { v.items().iter().map(|q| q.str().rsplit(['/', '\\']).next().unwrap().to_string()).collect() }

#[test]
fn tables() {
    let f = Folder::new("tables");
    f.put("a.csv", "# made today\r\nTime;Name;Value\r\n1,5;x;2\r\n2,5;\"y;z\";3,25\r\n");
    let v = run("file_read_sheet", &[f.at("a.csv"), N(0), N(0)]).unwrap();
    assert_eq!(v[2], words(&["Time", "Name", "Value"]));
    let rows = v[0].items();
    assert_eq!((rows.len(), rows[0].floats()[0], rows[1].floats()[2]), (2, 1.5, 3.25));
    assert!(rows[0].floats()[1].is_nan());
    assert_eq!(v[1].items()[2], d(&[2.0, 3.25]));
    let v = run("file_read_cells", &[f.at("a.csv"), N(2), N(2)]).unwrap();
    assert_eq!(v[0].items()[1], words(&["2,5", "y;z", "3,25"]));
    let table = list(vec![d(&[1.0, 2.0]), d(&[3.0, 4.5])]);
    for _ in 0..2 { run("file_write_sheet", &[f.at("b.csv"), table.clone(), s("x, y"), N(0), B(false), N(-1), B(true)]).unwrap(); }
    assert_eq!(f.text("b.csv"), "x,y\n1,2\n3,4.5\n1,2\n3,4.5\n");
    run("file_write_sheet", &[f.at("b.csv"), table, s(""), N(2), B(true), N(2), B(false)]).unwrap();
    assert_eq!(f.text("b.csv"), "1.00\t3.00\n2.00\t4.50\n");
    let cells = list(vec![words(&["a,b", "say \"hi\""]), words(&["", "two\nlines"])]);
    run("file_write_cells", &[f.at("c.csv"), cells.clone(), N(0), B(false)]).unwrap();
    assert_eq!(run("file_read_cells", &[f.at("c.csv"), N(1), N(0)]).unwrap()[0], cells);
    assert_eq!(pure("sheet_read", &[s("1 2  3\n4 5 6"), N(0)])[0], list(vec![d(&[1.0, 2.0, 3.0]), d(&[4.0, 5.0, 6.0])]));
    assert_eq!(pure("sheet_text", &[cells, N(1)])[0].str(), "a,b;\"say \"\"hi\"\"\"\n;\"two\nlines\"\n");
    run("file_write_lines", &[f.at("l.txt"), words(&["one", "two", "three"]), B(false)]).unwrap();
    assert_eq!(run("file_lines", &[f.at("l.txt"), N(1), N(1)]).unwrap(), [words(&["two"]), N(3)]);
}

#[test]
fn folders() {
    let f = Folder::new("folders");
    run("file_folder_new", &[f.at("in/side")]).unwrap();
    for (n, t) in [("b.CSV", "1"), ("a.csv", "2"), ("c.txt", "3"), ("in/side/d.csv", "4")] { f.put(n, t); }
    let v = run("file_list", &[f.at(""), s("*.csv"), B(false)]).unwrap();
    assert_eq!((names(&v[0]), names(&v[1])), (vec!["a.csv".into(), "b.CSV".into()], vec!["in".to_string()]));
    assert_eq!(names(&run("file_list", &[f.at(""), s("?.csv; c*"), B(true)]).unwrap()[0]), ["a.csv", "b.CSV", "c.txt", "d.csv"]);
    let v = run("file_info", &[f.at("a.csv")]).unwrap();
    assert_eq!((&v[0], &v[1], v[2].num()), (&B(true), &B(false), 1.0));
    assert!(v[3].num() > 3.8e9, "seconds from 1904");
    assert_eq!(run("file_info", &[f.at("no")]).unwrap()[0], B(false));
    // Nothing is replaced unasked, nor copied onto itself.
    assert!(run("file_copy", &[f.at("a.csv"), f.at("c.txt"), B(false)]).unwrap_err().contains("already"));
    assert!(run("file_copy", &[f.at("a.csv"), f.at("a.csv"), B(true)]).is_err());
    assert_eq!((f.text("c.txt"), f.text("a.csv")), ("3".into(), "2".into()));
    run("file_copy", &[f.at("a.csv"), f.at("in"), B(false)]).unwrap();
    assert_eq!(f.text("in/a.csv"), "2");
    run("file_move", &[f.at("a.csv"), f.at("c.txt"), B(true)]).unwrap();
    assert_eq!(f.text("c.txt"), "2");
    assert!(run("file_delete", &[f.at("in")]).unwrap_err().contains("empty folder"));
    run("file_delete", &[f.at("in/side/d.csv")]).unwrap();
    run("file_delete", &[f.at("in/side")]).unwrap();
    assert!(!f.0.join("in/side").exists() && !f.0.join("a.csv").exists());
    for want in ["run-001.csv", "run-002.csv"] {
        let v = run("file_next", &[f.at(""), s("run.csv")]).unwrap();
        assert_eq!(names(&list(v.clone())), [want]);
        std::fs::write(v[0].str(), "").unwrap();
    }
    assert_eq!(run("file_md5", &[f.at("run-001.csv")]).unwrap()[0].str(), "d41d8cd98f00b204e9800998ecf8427e");
    assert!(run("file_lines", &[s("no/whole/path"), N(0), N(-1)]).unwrap_err().contains("whole path"));
    let p = pure("path_build", &[f.at("in"), s("x.tar.gz")]).remove(0);
    let v = pure("path_strip", &[p.clone()]);
    assert_eq!((v[0].str(), v[1].str(), v[2].str(), v[3].str()), (f.at("in").str(), "x.tar.gz", "x.tar", "gz"));
    assert_eq!(pure("path_join", &[pure("path_parts", &[p.clone()]).remove(0)])[0], p);
    assert_eq!(pure("path_ending", &[s("/a/b.csv"), s(".txt")])[0].str(), "/a/b.txt");
}

#[test]
fn configuration() {
    let f = Folder::new("config");
    let ask = |part: &str, key: &str| { let v = run("file_config_read", &[f.at("a.ini"), s(part), s(key), s("none")]).unwrap(); (v[0].str().to_string(), v[2].flag()) };
    let write = |part: &str, key: &str, v: &str| run("file_config_write", &[f.at("a.ini"), s(part), s(key), s(v)]);
    assert_eq!(ask("x", "y"), ("none".into(), false));
    f.put("a.ini", "; mine\ntop = 1\n\n[Port]\nname = \"COM3\"\n# speed\nbaud=9600\n\n[Last]\nx = 1\n");
    assert_eq!((ask("Port", "name"), ask("", "top"), ask("Last", "baud")), (("COM3".into(), true), ("1".into(), true), ("none".into(), false)));
    write("Port", "baud", "115200").unwrap();
    write("Port", "parity", " none ").unwrap();
    write("New", "k", "a = b").unwrap();
    write("", "second", "2").unwrap();
    assert_eq!(f.text("a.ini"), "; mine\ntop = 1\nsecond = 2\n\n[Port]\nname = \"COM3\"\n# speed\nbaud = 115200\nparity = \" none \"\n\n[Last]\nx = 1\n\n[New]\nk = a = b\n");
    assert_eq!((ask("Port", "parity").0, ask("New", "k").0), (" none ".into(), "a = b".into()));
    assert!(write("New", "k", "two\nlines").is_err() && write("New", "a=b", "x").is_err());
    let v = run("file_config_keys", &[f.at("a.ini"), s("Port")]).unwrap();
    assert_eq!(v, [words(&["Port", "Last", "New"]), words(&["name", "baud", "parity"]), words(&["COM3", "115200", " none "])]);
    run("file_config_remove", &[f.at("a.ini"), s("Port"), s("baud")]).unwrap();
    run("file_config_remove", &[f.at("a.ini"), s("Last"), s("")]).unwrap();
    assert_eq!(f.text("a.ini"), "; mine\ntop = 1\nsecond = 2\n\n[Port]\nname = \"COM3\"\n# speed\nparity = \" none \"\n\n[New]\nk = a = b\n");
}

#[test]
fn binary_data() {
    let f = Folder::new("binary");
    run("file_write_numbers", &[f.at("a"), d(&[1.0, -2.0, 70000.0]), N(3), N(1), B(false)]).unwrap();
    assert_eq!(run("file_bytes", &[f.at("a"), N(0), N(-1)]).unwrap(), [Value::Ints(Arc::new(vec![0, 1, 255, 254, 127, 255])), Value::Num(6.0)]);
    assert_eq!(run("file_read_numbers", &[f.at("a"), N(3), N(1), N(2), N(1)]).unwrap()[0], d(&[-2.0]));
    assert_eq!(run("file_bytes", &[f.at("a"), N(-2), N(-1)]).unwrap()[0], Value::Ints(Arc::new(vec![127, 255])));
    for (k, v) in [(0, 200.0), (1, -100.0), (2, 65000.0), (4, 4e9), (5, -2e9), (6, -5e15), (7, 0.5), (8, 0.1)] {
        for big in [0, 1] {
            run("file_write_numbers", &[f.at("b"), d(&[v, 1.0]), N(k), N(big), B(false)]).unwrap();
            assert_eq!(run("file_read_numbers", &[f.at("b"), N(k), N(big), N(0), N(-1)]).unwrap()[0], d(&[v, 1.0]), "format {k}, {big}");
        }
    }
    run("file_write_bytes", &[f.at("a"), Value::Ints(Arc::new(vec![7])), B(true)]).unwrap();
    assert_eq!(run("file_bytes", &[f.at("a"), N(6), N(9)]).unwrap()[0], Value::Ints(Arc::new(vec![7])));
    assert!(run("file_write_bytes", &[f.at("a"), Value::Ints(Arc::new(vec![256])), B(true)]).is_err());
}

#[test]
fn sound_and_tdms() {
    let f = Folder::new("sound");
    let (left, right): (Vec<f64>, Vec<f64>) = (0..1001).map(|k| ((k as f64 * 0.1).sin(), (k as f64 * 0.03).cos())).unzip();
    for (bits, near) in [(0, 1e-4), (1, 1e-6), (2, 1e-7)] {
        run("file_wav_write", &[f.at("a.wav"), d(&left), d(&right), Value::Num(8000.0), N(bits)]).unwrap();
        let v = run("file_wav_read", &[f.at("a.wav")]).unwrap();
        assert_eq!((v[0].len(), v[2].num()), (1001, 8000.0));
        for (q, w) in [(&v[0], &left), (&v[1], &right)] { assert!(q.floats().iter().zip(w.iter()).all(|(a, b)| (a - b).abs() < near), "format {bits}") }
    }
    run("file_wav_write", &[f.at("m.wav"), d(&left), d(&[]), Value::Num(8000.0), N(1)]).unwrap();
    assert_eq!(std::fs::metadata(f.0.join("m.wav")).unwrap().len(), 44 + 3003 + 1);
    let v = run("file_wav_read", &[f.at("m.wav")]).unwrap();
    assert!(v[0] == v[1] && v[0].len() == 1001);

    let add = |c: &str, v: &[f64], rate: f64, on: bool| run("file_tdms_write", &[f.at("a.tdms"), s("It's"), s(c), d(v), Value::Num(rate), B(on)]).unwrap();
    add("Volts", &[1.0, 2.0], 1000.0, true);
    add("Temp", &[20.5], 0.0, true);
    add("Volts", &[3.0], 1000.0, true);
    let v = run("file_tdms_read", &[f.at("a.tdms")]).unwrap();
    assert_eq!((&v[0], &v[1]), (&words(&["It's/Volts", "It's/Temp"]), &list(vec![d(&[1.0, 2.0, 3.0]), d(&[20.5])])));
    assert!((v[2].floats()[0] - 1000.0).abs() < 1e-9 && v[2].floats()[1].is_nan());
    // No damage to such a file may bring the engine down.
    let whole = std::fs::read(f.0.join("a.tdms")).unwrap();
    for k in 0..whole.len() {
        let _ = vicraft_engine::tdms::read(&whole[..k]);
        let mut b = whole.clone();
        b[k] = 255;
        let _ = vicraft_engine::tdms::read(&b);
    }
    f.put("t.txt", "words");
    assert!(run("file_tdms_write", &[f.at("t.txt"), s("a"), s("b"), d(&[1.0]), Value::Num(0.0), B(true)]).is_err());
    assert_eq!(f.text("t.txt"), "words");
}

/// By hand after NI's description: two channels in turn, texts, a second
/// segment that repeats the first one's list, and big-endian numbers.
#[test]
fn tdms_as_labview_writes_it() {
    let text = |t: &str| { let mut b = (t.len() as u32).to_le_bytes().to_vec(); b.extend(t.as_bytes()); b };
    let lead = |toc: u32, m: usize, d: usize| { let mut b = b"TDSm".to_vec(); b.extend(toc.to_le_bytes()); b.extend(4713u32.to_le_bytes()); b.extend(((m + d) as u64).to_le_bytes()); b.extend((m as u64).to_le_bytes()); b };
    let channel = |name: &str, t: u32, many: u64| { let mut b = text(name); for v in [20u32, t, 1] { b.extend(v.to_le_bytes()) } b.extend(many.to_le_bytes()); b.extend(0u32.to_le_bytes()); b };
    let mut m = 3u32.to_le_bytes().to_vec();
    m.extend([channel("/'g'/'a'", 3, 2), channel("/'g'/'b'", 9, 2)].concat());
    m.extend(text("/'g'/'w'"));
    for v in [28u32, 0x20, 1] { m.extend(v.to_le_bytes()) }
    m.extend(2u64.to_le_bytes());
    m.extend(11u64.to_le_bytes());
    m.extend(1u32.to_le_bytes());
    m.extend(text("note"));
    m.extend(0x20u32.to_le_bytes());
    m.extend(text("hi"));
    let mut data = vec![];
    for v in [1i32, -2] { data.extend(v.to_le_bytes()) }
    for v in [0.5f32, 1.5] { data.extend(v.to_le_bytes()) }
    for v in [1u32, 3] { data.extend(v.to_le_bytes()) }
    data.extend(b"xyz");
    let mut b = [lead(2 | 4 | 8, m.len(), data.len()), m, data.clone()].concat();
    b.extend([lead(8, 0, data.len()), data].concat());
    // Interleaved, a list of its own.
    let m = [2u32.to_le_bytes().to_vec(), channel("/'g'/'a'", 3, 2), channel("/'g'/'b'", 9, 2)].concat();
    let turn: Vec<u8> = [(5i32, 7f32), (6, 8.0)].iter().flat_map(|(a, b)| [a.to_le_bytes(), b.to_le_bytes()].concat()).collect();
    b.extend([lead(2 | 4 | 8 | 32, m.len(), turn.len()), m, turn].concat());
    let t = vicraft_engine::tdms::read(&b).unwrap();
    assert_eq!(t.channels[0].data, [1.0, -2.0, 1.0, -2.0, 5.0, 6.0]);
    assert_eq!(t.channels[1].data, [0.5, 1.5, 0.5, 1.5, 7.0, 8.0]);
    assert_eq!(t.channels[2].words.as_ref().unwrap(), &["x", "yz", "x", "yz"]);
    assert_eq!(t.about, ["g/w: note = hi"]);
}

fn start(nodes: Json, wires: &[&str]) -> App {
    let nodes: Vec<Json> = nodes.as_array().unwrap().iter().map(|n| json!({"id": n[0], "kind": n[1], "label": n[0], "x": 0, "y": 0, "parent": null, "frame": 0, "inputs": n.get(3).cloned().unwrap_or(json!({})), "props": n[2]})).collect();
    let end = |s: &str| { let (a, b) = s.split_once('.').unwrap(); json!({"node": a, "port": b}) };
    let wires: Vec<Json> = wires.iter().enumerate().map(|(k, w)| { let (a, b) = w.split_once(" > ").unwrap(); json!({"id": format!("w{k}"), "parent": null, "frame": 0, "from": end(a), "to": end(b)}) }).collect();
    let app = App::default();
    app.call("run", json!({"program": {"format": "vicraft", "version": 1, "name": "t", "nodes": nodes, "wires": wires}})).unwrap();
    app
}
fn until(app: &App, ready: impl Fn(&Json) -> bool) -> Json {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        let s = app.call("snapshot", json!({})).unwrap();
        if ready(&s) { return s }
        assert!(Instant::now() < end, "{s}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_program_asks_and_waits() {
    let app = start(json!([["m", "str_const", {"value": "Go on?"}], ["q", "dlg_choice", {}, {"true button": "Yes"}], ["b", "bool_indicator", {}],
        ["c", "cluster_const", {"type": "{Name:str,N:i32}", "value": ["a", 1]}], ["v", "dlg_values", {}], ["i", "cluster_indicator", {}]]),
        &["m.value > q.message", "q.true? > b.value", "m.value > v.message", "c.value > v.values", "v.new values > i.value", "q.error out > v.error in"]);
    let s = until(&app, |s| !s["ask"].is_null());
    assert_eq!((&s["ask"]["message"], &s["ask"]["q"]["buttons"]), (&json!("Go on?"), &json!(["Yes", "Cancel"])));
    app.call("reply", json!({"id": s["ask"]["id"], "value": 0})).unwrap();
    let s = until(&app, |s| s["ask"]["kind"] == "dlg_values");
    assert_eq!((&s["ask"]["q"]["value"], &s["ask"]["q"]["type"]), (&json!(["a", 1]), &json!("{Name:str,N:i32}")));
    // An answer to an older question changes nothing.
    app.call("reply", json!({"id": 1, "value": ["wrong", 0]})).unwrap();
    app.call("reply", json!({"id": s["ask"]["id"], "value": ["b", 5]})).unwrap();
    let s = until(&app, |s| s["running"] == false);
    assert_eq!((&s["values"]["b"], &s["values"]["i"], &s["failure"]), (&json!(true), &json!(["b", 5]), &Json::Null));
}

#[test]
fn a_question_does_not_keep_a_program_from_stopping() {
    let app = start(json!([["m", "str_const", {"value": "?"}], ["a", "dlg_message", {}], ["b", "dlg_text", {}]]), &["m.value > a.message", "m.value > b.message"]);
    until(&app, |s| !s["ask"].is_null());
    let t = Instant::now();
    app.call("abort", json!({})).unwrap();
    let s = until(&app, |s| s["running"] == false);
    assert!(t.elapsed() < Duration::from_secs(1) && s["ask"].is_null() && s["failure"].is_null(), "{s}");
}
