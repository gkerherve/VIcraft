//! Complex numbers, maps, sets, variants, and functions of a library.
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use vicraft_engine::api::App;
use vicraft_engine::complex;
use vicraft_engine::dll::Call;
use vicraft_engine::value::{Type, Value as V};

/// Nodes: id, kind, parent, props. Wires: "a.out>b.in", with "parent|" before one inside.
fn build(nodes: &[(&str, &str, &str, Value)], wires: &[&str]) -> Value {
    let end = |s: &str| { let (n, p) = s.split_once('.').unwrap(); json!({"node": n, "port": p}) };
    let par = |p: &str| if p.is_empty() { Value::Null } else { json!(p) };
    json!({
        "nodes": nodes.iter().map(|(id, kind, parent, v)| json!({"id": id, "kind": kind, "label": id, "props": v, "inputs": v, "parent": par(parent), "frame": 0, "tunnels": v["tunnels"].as_array().cloned().unwrap_or_default()})).collect::<Vec<_>>(),
        "wires": wires.iter().enumerate().map(|(k, w)| { let (p, w) = w.split_once('|').filter(|(p, _)| !p.contains('.')).unwrap_or(("", w)); let (a, b) = w.split_once('>').unwrap(); json!({"id": format!("w{k}"), "parent": par(p), "frame": 0, "from": end(a), "to": end(b)}) }).collect::<Vec<_>>(),
    })
}
fn run(nodes: &[(&str, &str, &str, Value)], wires: &[&str]) -> Value {
    let app = App::default();
    app.call("run", json!({ "program": build(nodes, wires), "watch": 1 })).unwrap_or_else(|e| panic!("{e}"));
    let late = Instant::now() + Duration::from_secs(10);
    loop {
        let s = app.call("snapshot", json!({})).unwrap();
        if s["running"] == false { assert_eq!(s["failure"], Value::Null); return s }
        assert!(Instant::now() < late, "{s}");
        std::thread::sleep(Duration::from_millis(1));
    }
}
fn problems(nodes: &[(&str, &str, &str, Value)], wires: &[&str]) -> String {
    let (_, r) = vicraft_engine::compile::check(&serde_json::from_value(build(nodes, wires)).unwrap());
    r.problems.iter().map(|p| p.message.clone()).collect::<Vec<_>>().join("\n")
}
fn num(v: f64) -> Value { json!({"value": v, "rep": "dbl"}) }
fn cpx(v: &str) -> Value { json!({"value": v, "rep": "cdb"}) }

#[test]
fn complex_numbers_are_read_and_written() {
    for (s, a, b) in [("3+4i", 3.0, 4.0), ("-2.5 - i", -2.5, -1.0), ("4j", 0.0, 4.0), ("i", 0.0, 1.0), ("-i", 0.0, -1.0), ("1e-3", 1e-3, 0.0), ("1e-3-2E+2i", 1e-3, -200.0), ("2", 2.0, 0.0)] {
        assert_eq!(complex::read(s), Some(V::Cpx(a, b)), "{s}");
        assert_eq!(complex::read(&complex::text(a, b)), Some(V::Cpx(a, b)));
    }
    for s in ["", "x", "3+", "3+4", "infinity", "e5i", "1+2+3i", "3 4i"] { assert_eq!(complex::read(s), None, "{s}") }
    assert_eq!(complex::text(3.0, -4.0), "3 - 4i");
}
#[test]
fn sums_of_complex_numbers() {
    let c = ("c", "num_const", "", cpx("3 + 4i"));
    let two = ("d", "num_const", "", num(2.0));
    for (kind, out, want) in [("mul", "x×y", "6 + 8i"), ("add", "x+y", "5 + 4i"), ("sub", "x−y", "1 + 4i"), ("div", "x÷y", "1.5 + 2i"), ("pow", "x^y", "-7 + 24i")] {
        let s = run(&[c.clone(), two.clone(), ("f", kind, "", json!({}))], &["c.value>f.x", "d.value>f.y"]);
        assert_eq!(s["wires"][format!("f:{out}")], want, "{kind}");
    }
    let s = run(&[c.clone(), ("m", "num_const", "", num(-4.0)), ("z", "to_cpx", "", json!({})), ("r", "sqrt", "", json!({})), ("a", "abs", "", json!({})), ("p", "cpx_split", "", json!({})), ("v", "num_indicator", "", json!({"rep": "dbl"})), ("w", "num_indicator", "", json!({"rep": "cdb"})), ("e", "eq", "", json!({}))],
        &["m.value>z.x", "z.cdb>r.x", "c.value>a.x", "a.|x|>v.value", "c.value>p.z", "r.√x>w.value", "c.value>e.x", "c.value>e.y"]);
    assert_eq!((&s["values"]["v"], &s["values"]["w"], &s["wires"]["p:y"], &s["wires"]["e:result"]), (&json!(5.0), &json!("0 + 2i"), &json!(4.0), &json!(true)));
    // There and back again; and a whole array at once, with a real one.
    let list = ("l", "array_const", "", json!({"type": "[dbl]", "value": [1.0, 2.0, 0.0, -1.0]}));
    let s = run(&[list, c.clone(), ("f", "cpx_fft", "", json!({})), ("b", "cpx_ifft", "", json!({})), ("m", "mul", "", json!({})), ("s", "cpx_split", "", json!({})), ("o", "array_indicator", "", json!({}))], &["l.value>f.X", "f.FFT>b.X", "b.inverse FFT>m.x", "c.value>m.y", "m.x×y>s.z", "s.y>o.value"]);
    assert_eq!(s["values"]["o"], json!([4.0, 8.0, 0.0, -4.0]));
    // No order, and no function that knows only real ones.
    assert!(problems(&[c.clone(), two.clone(), ("g", "gt", "", json!({}))], &["c.value>g.x", "d.value>g.y"]).contains("no order"));
    assert!(problems(&[c, ("g", "floor", "", json!({}))], &["c.value>g.x"]).contains("real number"));
}

fn tunnel(id: &str, kind: &str, index: bool) -> Value { json!({"id": id, "kind": kind, "y": 40, "index": index}) }
#[test]
fn maps_and_sets() {
    let s = run(&[
        ("k", "array_const", "", json!({"type": "[str]", "value": ["b", "a", "c", "b"]})), ("v", "array_const", "", json!({"type": "[dbl]", "value": [1.0, 2.0, 3.0, 4.0]})), ("m", "map_build", "", json!({})),
        ("g", "map_get", "", json!({"key": "b"})), ("no", "map_get", "", json!({"key": "x"})), ("b", "str_const", "", json!({"value": "b"})), ("x", "str_const", "", json!({"value": "x"})), ("nine", "num_const", "", json!({"value": 9, "rep": "i32"})),
        ("p", "map_put", "", json!({})), ("d", "map_drop", "", json!({})), ("a", "map_arrays", "", json!({})), ("i", "any_indicator", "", json!({})), ("e", "map_ends", "", json!({})),
        ("s", "set_build", "", json!({})), ("t", "set_build", "", json!({})), ("q", "array_const", "", json!({"type": "[str]", "value": ["c", "z"]})), ("u", "set_union", "", json!({})), ("both", "set_both", "", json!({})), ("w", "set_without", "", json!({})), ("h", "set_has", "", json!({})), ("sa", "set_array", "", json!({})),
    ], &["k.value>m.keys", "v.value>m.values", "m.map>g.map", "b.value>g.key", "m.map>no.map", "x.value>no.key", "m.map>p.map", "x.value>p.key", "nine.value>p.value", "p.map>d.map", "b.value>d.key", "d.map>a.map", "d.map>i.value", "d.map>e.map",
        "k.value>s.elements", "q.value>t.elements", "s.set>u.set", "t.set>u.other set", "s.set>both.set", "t.set>both.other set", "s.set>w.set", "t.set>w.other set", "s.set>h.set", "b.value>h.element", "u.union>sa.set"]);
    let w = &s["wires"];
    assert_eq!((&w["g:value"], &w["g:found?"], &w["no:value"], &w["no:found?"]), (&json!(4.0), &json!(true), &json!(0.0), &json!(false)));
    assert_eq!((&w["p:replaced?"], &w["d:value"], &w["a:keys"], &w["a:values"], &w["e:maximum"]), (&json!(false), &json!(4.0), &json!(["a", "c", "x"]), &json!([2.0, 3.0, 9.0]), &json!("x")));
    assert_eq!(s["values"]["i"], "a → 2.0\nc → 3.0\nx → 9.0");
    assert_eq!((&w["both:intersection"], &w["w:difference"], &w["h:found?"], &w["sa:elements"]), (&json!("c"), &json!("a\nb"), &json!(true), &json!(["a", "b", "c", "z"])));
    // A map of another kind is refused.
    assert!(problems(&[("z", "num_const", "", num(0.0)), ("t", "str_const", "", json!({"value": ""})), ("m", "map_new", "", json!({})), ("p", "map_put", "", json!({}))], &["z.value>m.key type", "z.value>m.value type", "m.map>p.map", "t.value>p.key", "z.value>p.value"]).contains("takes a number"));
    assert!(problems(&[("z", "num_const", "", num(0.0)), ("t", "str_const", "", json!({"value": ""})), ("m", "set_new", "", json!({})), ("n", "set_new", "", json!({})), ("p", "set_union", "", json!({}))], &["z.value>m.element type", "t.value>n.element type", "m.set>p.set", "n.set>p.other set"]).contains("same kind"));
}
/// A map that grows turn by turn is changed in place: as a copy each time this would take minutes.
#[test]
fn a_map_grows_in_a_loop() {
    let p = build(&[
        ("n", "num_const", "", json!({"value": 100000, "rep": "i32"})), ("z", "num_const", "", num(0.0)), ("m", "map_new", "", json!({})),
        ("l", "for", "", json!({"tunnels": [tunnel("r", "shift", false)]})), ("p", "map_put", "l", json!({})), ("c", "map_size", "", json!({})), ("o", "num_indicator", "", json!({"rep": "i32"})), ("first", "map_size", "", json!({})), ("f", "num_indicator", "", json!({"rep": "i32"})),
    ], &["n.value>m.key type", "z.value>m.value type", "m.map>l.r:init", "m.map>first.map", "first.size>f.value", "n.value>l.N", "l|l.r:get>p.map", "l|l.i>p.key", "l|l.i>p.value", "l|p.map>l.r:put", "l.r:out>c.map", "c.size>o.value"]);
    let app = App::default();
    let from = Instant::now();
    app.call("run", json!({ "program": p })).unwrap();
    loop {
        let s = app.call("snapshot", json!({})).unwrap();
        if s["running"] == false { assert_eq!((&s["failure"], &s["values"]["o"], &s["values"]["f"]), (&Value::Null, &json!(100000.0), &json!(0.0))); break }
        assert!(from.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(2));
    }
}
#[test]
fn variants() {
    let s = run(&[
        ("n", "num_const", "", json!({"value": 7, "rep": "i32"})), ("t", "str_const", "", json!({"value": "volts"})), ("u", "str_const", "", json!({"value": "unit"})), ("d", "num_const", "", num(-1.0)),
        ("v", "variant_make", "", json!({})), ("a", "variant_note", "", json!({})), ("i", "any_indicator", "", json!({})), ("x", "variant_data", "", json!({})), ("y", "variant_data", "", json!({})), ("g", "variant_note_get", "", json!({})), ("k", "variant_type", "", json!({})), ("l", "variant_notes", "", json!({})),
        ("c", "variant_make", "", json!({})), ("b", "array_build", "", json!({"n": 2})), ("o", "array_indicator", "", json!({})),
    ], &["n.value>v.value", "v.variant>a.variant", "u.value>a.name", "t.value>a.value", "a.variant>i.value", "a.variant>x.variant", "d.value>x.type", "a.variant>y.variant", "t.value>y.type", "a.variant>g.variant", "u.value>g.name", "u.value>g.default value", "a.variant>k.variant", "a.variant>l.variant",
        "t.value>c.value", "v.variant>b.element 0", "c.variant>b.element 1", "b.array>o.value"]);
    let w = &s["wires"];
    assert_eq!((&w["x:data"], &w["x:converted?"], &w["y:data"], &w["y:converted?"]), (&json!(7.0), &json!(true), &json!("volts"), &json!(false)));
    assert_eq!((&w["g:value"], &w["k:type string"], &w["l:names"]), (&json!("volts"), &json!("i32"), &json!(["unit"])));
    assert_eq!(s["values"]["i"], "7 (an integer (I32))\n“unit”: volts (a string)");
    assert_eq!(s["values"]["o"].as_array().unwrap().len(), 2);
}

#[test]
fn functions_as_c_writes_them() {
    let io = |code: &str| { let (a, b) = Call::ports(code); let l = |v: Vec<vicraft_engine::model::Port>| v.iter().map(|p| format!("{}:{}", p.name, p.ty)).collect::<Vec<_>>().join(" "); (l(a), l(b)) };
    assert_eq!(io("double hypot(double x, double y);"), ("library:str x:dbl y:dbl error in:err".into(), "result:dbl error out:err".into()));
    assert_eq!(io("extern \"C\" void f(void)").1, "error out:err");
    assert_eq!(io("/* Reads. */ __declspec(dllexport) int32_t __stdcall Read(HANDLE h, const char *cmd, char answer[256], double *value, const double x[], float y[], unsigned long long n); // ok"),
        ("library:str h:dbl cmd:str value:dbl x:[dbl] y:[dbl] n:dbl error in:err".into(), "result:i32 answer:str value:dbl y:[dbl] error out:err".into()));
    for bad in ["", "int", "int f(", "int f(...)", "int f(struct q *p)", "int f(int a, int a)", "int f(int (*g)(int))", "foo f(int a)", "int f(double **x[])", "int f(int error)"] { assert_eq!(Call::read(bad).is_err(), bad != "int f(int error)", "{bad}") }
}
/// The editor reads the same list: see dll.test.ts.
#[test]
fn the_editor_reads_them_alike() {
    let list: Vec<String> = serde_json::from_str(include_str!("prototypes.json")).unwrap();
    let want: Vec<Value> = list.iter().map(|q| { let (a, b) = Call::ports(q); let l = |v: Vec<vicraft_engine::model::Port>| v.iter().map(|p| format!("{}:{}", p.name, p.ty)).collect::<Vec<_>>(); json!([q, l(a), l(b)]) }).collect();
    let have: Value = serde_json::from_str(include_str!("signatures.json")).unwrap();
    assert_eq!(json!(want), have, "{}", serde_json::to_string_pretty(&want).unwrap());
}
fn c(x: f64) -> V { V::Num(x) }
#[test]
fn the_c_library_of_this_computer() {
    let call = |code: &str, x: &[V]| { let mut all = vec![V::text("")]; all.extend_from_slice(x); Call::read(code).unwrap().run(&all) };
    assert_eq!(call("double hypot(double x, double y);", &[c(3.0), c(4.0)]).unwrap(), [c(5.0)]);
    assert_eq!(call("double ldexp(double x, int e);", &[c(0.75), c(4.0)]).unwrap(), [c(12.0)]);
    assert!(call("int no_such_function(int a);", &[c(1.0)]).unwrap_err().contains("no function"));
    // A whole path on every system: "/nowhere" is not one on Windows.
    let nowhere = std::env::temp_dir().join("vicraft-nowhere").join("at-all.so");
    assert!(Call::read("int f(int a);").unwrap().run(&[V::text(nowhere.to_string_lossy()), c(1.0)]).unwrap_err().contains("no library"));
    let s = run(&[("x", "num_const", "", num(5.0)), ("y", "num_const", "", num(12.0)), ("f", "dll_node", "", json!({"code": "double hypot(double x, double y);"})), ("o", "num_indicator", "", json!({"rep": "dbl"}))], &["x.value>f.x", "y.value>f.y", "f.result>o.value"]);
    assert_eq!(s["values"]["o"], 13.0);
    assert!(problems(&[("f", "dll_node", "", json!({"code": "what is this"}))], &[]).contains("not one function of C"));
}
#[cfg(unix)]
#[test]
fn every_way_in_and_out() {
    let lib = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("fake_lib.so");
    let src = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fake_lib.c");
    assert!(std::process::Command::new("cc").args(["-shared", "-fPIC", "-O1", "-o"]).arg(&lib).arg(src).status().unwrap().success());
    let call = |code: &str, x: &[V]| { let mut all = vec![V::text(lib.to_str().unwrap())]; all.extend_from_slice(x); Call::read(code).unwrap().run(&all).unwrap() };
    let i = V::Int;
    let ints = |v: &[i32]| V::array(&Type::I32, v.iter().map(|v| V::Int(*v)).collect());
    assert_eq!(call("double mixed(int a, double b, int64_t c, float d, uint8_t e, double f)", &[i(-1), c(2.0), c(3.0), c(0.5), i(200), c(1.0)]), [c(-1.0 + 20.0 + 300.0 + 500.0 + 2_000_000.0 + 100_000.0)]);
    assert_eq!(call("float halved(float x)", &[c(5.0)]), [c(2.5)]);
    assert_eq!(call("int8_t minus(int8_t x)", &[i(5)]), [i(-5)]);
    assert_eq!(call("uint32_t large()", &[]), [c(4e9)]);
    assert_eq!(call("int64_t far64(int64_t x)", &[c(-5e12)]), [c(-5e12 - 1.0)]);
    assert_eq!(call("bool flip(bool x)", &[V::Bool(true)]), [V::Bool(false)]);
    let mine = V::nums(vec![1.0, 2.0]);
    assert_eq!(call("void scale(double x[], int n, double by)", &[mine.clone(), i(2), c(3.0)]), [V::nums(vec![3.0, 6.0])]);
    assert_eq!(mine, V::nums(vec![1.0, 2.0]));
    assert_eq!(call("int total(const int16_t x[], int n, double *mean)", &[ints(&[1, 2, -9]), i(3), c(0.0)]), [i(-6), c(-2.0)]);
    assert_eq!(call("void ramp(float y[5])", &[]), [V::nums(vec![0.0, 0.5, 1.0, 1.5, 2.0])]);
    assert_eq!(call("const char *version(void)", &[]), [V::text("fake 1.0")]);
    assert_eq!(call("int greet(const char *name, char out[64])", &[V::text("Ada")]), [i(9), V::text("Hello Ada")]);
    assert_eq!(call("void louder(char *s)", &[V::text("hey")]), [V::text("hey!")]);
    let h = call("void *open_it(void)", &[]);
    assert_eq!(call("int read_it(void *h)", &h), [i(7)]);
    let h = call("void make_it(void **h)", &[c(0.0)]);
    assert_eq!(call("int read_it(void *h)", &h), [i(9)]);
    let x: Vec<V> = (1..=22).map(|k| if k <= 12 && k != 12 { i(-k) } else { c(k as f64 + if k > 12 { 0.5 } else { 0.0 }) }).collect();
    let want: f64 = (1..=22).map(|k| k as f64 * if k <= 11 { -(k as f64) } else if k == 12 { 12.0 } else { k as f64 + 0.5 }).sum();
    assert_eq!(call("double many(int a, int b, int c, int d, int e, int f, int g, int h, int8_t i, int16_t j, int k, int64_t l, double m, double n, double o, double p, double q, double r, double s, double t, float u, double v)", &x), [c(want)]);
    assert_eq!(call("double few(double a, int b, float c, int64_t d, double e, int f, float g)", &[c(1.0), i(1), c(1.0), c(1.0), c(1.0), i(1), c(1.0)]), [c(28.0)]);
}
