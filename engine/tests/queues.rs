//! Queues, notifiers, and the blocks of `extras`.
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use vicraft_engine::api::App;
use vicraft_engine::extras;
use vicraft_engine::ops;
use vicraft_engine::value::Value as V;

/// Nodes: id, kind, parent, props, inputs. Wires: "a.out>b.in", with "parent|" before one inside.
fn build(nodes: &[(&str, &str, &str, Value)], wires: &[&str]) -> Value {
    let end = |s: &str| { let (n, p) = s.split_once('.').unwrap(); json!({"node": n, "port": p}) };
    let par = |p: &str| if p.is_empty() { Value::Null } else { json!(p) };
    json!({
        "nodes": nodes.iter().map(|(id, kind, parent, v)| json!({"id": id, "kind": kind, "props": v, "inputs": v, "parent": par(parent), "frame": 0, "tunnels": v["tunnels"].as_array().cloned().unwrap_or_default()})).collect::<Vec<_>>(),
        "wires": wires.iter().enumerate().map(|(k, w)| { let (p, w) = w.split_once('|').unwrap_or(("", w)); let (a, b) = w.split_once('>').unwrap(); json!({"id": format!("w{k}"), "parent": par(p), "frame": 0, "from": end(a), "to": end(b)}) }).collect::<Vec<_>>(),
    })
}
fn run(p: Value) -> Value {
    let app = App::default();
    app.call("run", json!({ "program": p })).unwrap();
    let late = Instant::now() + Duration::from_secs(10);
    loop {
        let s = app.call("snapshot", json!({})).unwrap();
        if s["running"] == false { return s }
        assert!(Instant::now() < late, "{s}");
        std::thread::sleep(Duration::from_millis(1));
    }
}
fn tunnel(id: &str, kind: &str, index: bool) -> Value { json!({"id": id, "kind": kind, "y": 40, "index": index}) }

/// The producer puts 100 numbers in and releases the queue; the consumer stops by the error that gives.
#[test]
fn producer_and_consumer() {
    for name in ["", "data"] {
        let s = run(build(&[
            ("z", "num_const", "", json!({"value": 0.0, "rep": "dbl"})), ("n", "num_const", "", json!({"value": 100, "rep": "i32"})), ("q", "queue_obtain", "", json!({"name": name, "max queue size": 5})),
            ("p", "for", "", json!({"tunnels": [tunnel("a", "in", false), tunnel("b", "out", false)]})), ("put", "queue_put", "p", json!({})),
            ("e", "queue_release", "", json!({})), ("w", "queue_status", "", json!({})),
            ("c", "while", "", json!({"tunnels": [tunnel("a", "in", false), tunnel("b", "out", true)]})), ("get", "queue_get", "c", json!({})), ("x", "error_status", "c", json!({})),
            ("l", "array_indicator", "", json!({"type": "[dbl]"})),
        ], &["z.value>q.element data type", "n.value>p.N", "q.queue>p.a:a", "p|p.a:b>put.queue", "p|p.i>put.element", "p|put.queue>p.b:a", "p.b:b>w.queue",
            "q.queue>c.a:a", "c|c.a:b>get.queue", "c|get.element>c.b:a", "c|get.error out>x.error in", "c|x.error?>c.stop", "c.b:b>l.value", "w.queue>e.queue"]));
        assert_eq!(s["failure"], Value::Null);
        // What was still in it goes with it; all before came in order.
        let got: Vec<f64> = s["values"]["l"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        assert!(got.len() > 90 && got[..got.len() - 1].iter().enumerate().all(|(k, v)| *v == k as f64), "{got:?}");
    }
}
#[test]
fn queues_one_by_one() {
    let s = run(build(&[
        ("t", "str_const", "", json!({"value": "x"})), ("q", "queue_obtain", "", json!({"max queue size": 2})), ("a", "queue_put", "", json!({"element": "one"})), ("b", "queue_put_front", "", json!({})), ("c", "queue_put", "", json!({"timeout ms": 5})),
        ("d", "queue_put_lossy", "", json!({})), ("full", "bool_indicator", "", json!({})), ("lost", "str_indicator", "", json!({})), ("f", "queue_flush", "", json!({})), ("rest", "array_indicator", "", json!({"type": "[str]"})),
        ("g", "queue_get", "", json!({"timeout ms": 5})), ("late", "bool_indicator", "", json!({})), ("none", "str_indicator", "", json!({})),
        ("two", "str_const", "", json!({"value": "two"})), ("three", "str_const", "", json!({"value": "three"})),
    ], &["t.value>q.element data type", "q.queue>a.queue", "t.value>a.element", "a.queue>b.queue", "two.value>b.element", "b.queue>c.queue", "t.value>c.element", "c.timed out?>full.value", "c.queue>d.queue", "three.value>d.element", "d.overflow element>lost.value",
        "d.queue>f.queue", "f.remaining elements>rest.value", "f.queue>g.queue", "g.timed out?>late.value", "g.element>none.value"]));
    let v = &s["values"];
    assert_eq!((&s["failure"], &v["full"], &v["lost"], &v["rest"], &v["late"], &v["none"]), (&Value::Null, &json!(true), &json!("two"), &json!(["x", "three"]), &json!(true), &json!("")));
}
#[test]
fn a_notifier_tells_all() {
    // Two wait; one is told 7 after a while.
    let s = run(build(&[
        ("z", "num_const", "", json!({"value": 7.0, "rep": "dbl"})), ("q", "notify_obtain", "", json!({})), ("a", "notify_wait", "", json!({"timeout ms": 5000})), ("b", "notify_wait", "", json!({"timeout ms": 5000})),
        ("s", "notify_send", "", json!({})), ("x", "num_indicator", "", json!({"rep": "dbl"})), ("y", "num_indicator", "", json!({"rep": "dbl"})),
    ], &["z.value>q.element data type", "q.notifier>a.notifier", "q.notifier>b.notifier", "q.notifier>s.notifier", "z.value>s.notification", "a.notification>x.value", "b.notification>y.value"]));
    assert_eq!((&s["failure"], &s["values"]["x"], &s["values"]["y"]), (&Value::Null, &json!(7.0), &json!(7.0)));
}

fn t(s: &str) -> V { V::text(s) }
fn n(v: f64) -> V { V::Num(v) }
fn i(v: i32) -> V { V::Int(v) }
fn nums(v: &[f64]) -> V { V::nums(v.to_vec()) }
fn go(kind: &str, x: &[V]) -> Vec<V> {
    let Some(ops::Fun::More(a, b)) = ops::named(kind) else { panic!("{kind}") };
    let mut out = vec![V::Empty; 8];
    ops::more(a, b, &x.iter().collect::<Vec<_>>(), &mut out).unwrap_or_else(|e| panic!("{kind}: {e}"));
    while out.last() == Some(&V::Empty) { out.pop(); }
    out
}
#[test]
fn what_they_give() {
    let yes = V::Bool(true);
    for (kind, x, want) in [
        ("shift_bits", vec![i(3), i(4)], vec![i(48)]), ("shift_bits", vec![i(48), i(-4)], vec![i(3)]), ("rotate_bits", vec![i(i32::MIN), i(1)], vec![i(1)]), ("bit_and", vec![n(12.0), i(10)], vec![i(8)]), ("bit_xor", vec![i(12), i(10)], vec![i(6)]), ("bit_not", vec![i(0)], vec![i(-1)]),
        ("split_number", vec![i(0x0003_0004)], vec![i(3), i(4)]), ("join_numbers", vec![i(3), i(4)], vec![i(0x0003_0004)]), ("mantissa", vec![n(12.0)], vec![n(1.5), n(3.0)]),
        ("array_rotate", vec![nums(&[1., 2., 3.]), i(1)], vec![nums(&[3., 1., 2.])]), ("array_split", vec![nums(&[1., 2., 3.]), i(1)], vec![nums(&[1.]), nums(&[2., 3.])]), ("array_insert", vec![nums(&[1., 3.]), n(2.0), i(1)], vec![nums(&[1., 2., 3.])]),
        ("array_insert", vec![nums(&[1.]), n(2.0), i(-1)], vec![nums(&[1., 2.])]), ("array_interleave", vec![nums(&[1., 3.]), nums(&[2., 4.])], vec![nums(&[1., 2., 3., 4.])]), ("array_deal", vec![nums(&[1., 2., 3., 4., 5.])], vec![nums(&[1., 3.]), nums(&[2., 4.])]),
        ("array_unique", vec![nums(&[1., 2., 1.])], vec![nums(&[1., 2.])]),
        ("num_to_hex", vec![n(255.0), i(4)], vec![t("00FF")]), ("num_to_hex", vec![n(-1.0), i(1)], vec![t("FFFFFFFF")]), ("hex_to_num", vec![t(" 0xFFg"), i(0), n(0.0)], vec![n(255.0), i(5)]), ("oct_to_num", vec![t("17"), i(0), n(0.0)], vec![n(15.0), i(2)]), ("hex_to_num", vec![t("zz"), i(0), n(-1.0)], vec![n(-1.0), i(0)]),
        ("num_to_eng", vec![n(123456.0), i(3)], vec![t("123.456E+3")]), ("num_to_eng", vec![n(0.00012), i(1)], vec![t("120.0E-6")]), ("num_to_eng", vec![n(999.9999), i(1)], vec![t("1.0E+3")]),
        ("str_reverse", vec![t("abc")], vec![t("cba")]), ("str_rotate", vec![t("abc")], vec![t("bca")]), ("str_pick", vec![t("is "), t("on"), t("off"), yes.clone()], vec![t("is on")]), ("str_overwrite", vec![t("abcdef"), t("XY"), i(1), i(-1)], vec![t("aXYdef"), t("bc")]),
        ("str_checksum", vec![t("123456789"), i(0)], vec![n(0x4B37 as f64)]), ("str_checksum", vec![t("123456789"), i(1)], vec![n(0x29B1 as f64)]), ("str_checksum", vec![t("123456789"), i(2)], vec![n(0xCBF43926u32 as f64)]),
        ("base64_write", vec![t("Hello")], vec![t("SGVsbG8=")]), ("base64_read", vec![t("SGVsbG8=")], vec![t("Hello")]), ("url_escape", vec![t("a b&é")], vec![t("a%20b%26%C3%A9")]),
        ("near", vec![n(0.1 + 0.2), n(0.3), n(0.0)], vec![yes.clone()]), ("is_hex", vec![t("F")], vec![yes.clone()]), ("is_nan", vec![n(f64::NAN)], vec![yes.clone()]),
        ("date_read", vec![t("1904-01-02"), t("%Y-%m-%d"), yes.clone()], vec![n(86400.0)]), ("date_make", vec![i(1904), i(1), i(1), i(1), i(0), n(1.5), yes.clone()], vec![n(3601.5)]),
    ] { assert_eq!(go(kind, &x), want, "{kind}"); }
    let d = go("date_parts", &[n(86400.0 + 3661.5), yes]);
    assert_eq!(d, [i(1904), i(1), i(2), i(1), i(1), n(1.5), i(7), i(2)]);
    let s = go("str_scan", &[t("T=21.5 C, ok 12"), t("T=%f C, %s %d"), i(0)]);
    assert_eq!((&s[2], &s[3], &s[4], &s[5]), (&nums(&[21.5, 12.0]), &V::List(std::sync::Arc::new(vec![t("ok")])), &t(""), &i(15)));
    assert_eq!(go("str_scan", &[t("x=1e3;rest"), t("x=%f;"), i(0)])[4], t("rest"));
}
#[test]
fn a_pid_brings_a_heater_to_its_temperature() {
    let at = |k: &str| extras::KEEPS.iter().position(|q| *q == k).unwrap() as u32;
    let (mut m, mut temperature, mut now) = (Default::default(), 20.0f64, 0.0);
    let mut most = 0.0f64;
    for _ in 0..6000 {
        let x = [n(60.0), n(temperature), n(5.0), n(0.5), n(0.0), n(0.0), n(100.0), n(0.1), V::Bool(false)];
        let out = extras::point(at("pid"), &x.iter().collect::<Vec<_>>(), &mut m, now)[0].num();
        assert!((0.0..=100.0).contains(&out));
        temperature += 0.1 * (out / 100.0 * 2.0 - (temperature - 20.0) / 50.0);
        most = most.max(temperature);
        now += 0.1;
    }
    assert!((temperature - 60.0).abs() < 0.05 && most < 64.0, "{temperature} {most}");
    let mut m = Default::default();
    let first: Vec<bool> = (0..3).map(|_| extras::point(at("first_call"), &[], &mut m, 0.0)[0].flag()).collect();
    assert_eq!(first, [true, false, false]);
}
#[test]
fn the_web() {
    use std::io::{Read, Write};
    let at = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/a", at.local_addr().unwrap());
    std::thread::spawn(move || for c in at.incoming().take(2) {
        let mut c = c.unwrap();
        let mut b = vec![0; 4096];
        let mut n = 0;
        while !String::from_utf8_lossy(&b[..n]).contains("\r\n\r\n") || b.starts_with(b"POST") && !b[..n].ends_with(b"{}") { n += c.read(&mut b[n..]).unwrap() }
        let said = if b.starts_with(b"POST") { assert!(String::from_utf8_lossy(&b).contains("X-Key: 5")); "HTTP/1.1 201 Created\r\nContent-Length: 4\r\n\r\nmade" } else { "HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\ntwo\nln" };
        c.write_all(said.as_bytes()).unwrap();
    });
    let halt = Default::default();
    assert_eq!(extras::http(false, &[t(&url), t(""), i(3000)], &halt).unwrap(), [t("two\nln"), i(200)]);
    assert_eq!(extras::http(true, &[t(&url), t("{}"), t("application/json"), t("X-Key: 5"), i(3000)], &halt).unwrap(), [t("made"), i(201)]);
    assert!(extras::http(false, &[t("file:///etc/hosts"), t(""), i(3000)], &halt).is_err());
}
