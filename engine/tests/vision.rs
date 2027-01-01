//! Pictures: files, measuring, and finding things in them.
use serde_json::{Value as J, json};
use std::sync::Arc;
use vicraft_engine::image::{self, Image};
use vicraft_engine::maths::Rule;
use vicraft_engine::value::{Type, Value};
use vicraft_engine::{api::App, vision};

fn spec(kind: &str) -> J {
    let all: J = serde_json::from_str(include_str!("../catalogue.json")).unwrap();
    all.as_array().unwrap().iter().find(|s| s["kind"] == kind).unwrap_or_else(|| panic!("{kind}")).clone()
}
/// A block by itself; what is not given has its value from the catalogue.
fn run(kind: &str, given: &[(&str, Value)]) -> Result<Vec<Value>, String> {
    let s = spec(kind);
    for (name, _) in given { assert!(s["in"].as_array().unwrap().iter().any(|p| p["name"] == *name), "{kind} has no {name}") }
    let ins: Vec<Value> = s["in"].as_array().unwrap().iter().map(|p| given.iter().find(|g| p["name"] == g.0).map_or_else(|| { assert!(!p["default"].is_null(), "{kind}: {p}"); Value::from_json(&Type::parse(p["type"].as_str().unwrap()).unwrap(), &p["default"]) }, |g| g.1.clone())).collect();
    let f = vision::ALL.iter().chain(vision::more::ALL).chain(vision::LABVIEW).find(|f| f.0 == kind).unwrap_or_else(|| panic!("{kind}"));
    let Rule::Do(f) = f.1 else { panic!() };
    let out = f(&ins.iter().collect::<Vec<_>>())?;
    assert_eq!(out.len(), s["out"].as_array().unwrap().len(), "{kind}");
    for (v, p) in out.iter().zip(s["out"].as_array().unwrap()) {
        let good = match p["type"].as_str().unwrap() { "img" => matches!(v, Value::Img(_)), "dbl" => matches!(v, Value::Num(_)), "i32" => matches!(v, Value::Int(_)), "bool" => matches!(v, Value::Bool(_)), "str" => matches!(v, Value::Str(_)), "[dbl]" => matches!(v, Value::Nums(_)), "[i32]" => matches!(v, Value::Ints(_)), t if t.starts_with('{') => matches!(v, Value::Group(_)), _ => matches!(v, Value::List(_)) };
        assert!(good, "{kind} {p}: {v:?}");
    }
    Ok(out)
}
fn do_(kind: &str, given: &[(&str, Value)]) -> Vec<Value> { run(kind, given).unwrap() }
fn n(v: f64) -> Value { Value::Num(v) }
fn i(v: i32) -> Value { Value::Int(v) }
fn t(v: bool) -> Value { Value::Bool(v) }
fn a(v: &[f64]) -> Value { Value::nums(v.to_vec()) }
fn grey(w: usize, h: usize, f: impl Fn(f64, f64) -> f64) -> Value { Value::Img(Arc::new(Image::new(w, h, 1, (0..w * h).map(|k| f((k % w) as f64, (k / w) as f64) as f32).collect()))) }
fn pic(v: &Value) -> &Image { if let Value::Img(m) = v { m } else { panic!() } }
fn near(a: f64, b: f64, by: f64) { assert!((a - b).abs() <= by, "{a} is not {b}") }

#[test]
fn letters_are_found_where_they_are() {
    // Letters at a known place, the pattern cut out of another picture.
    let ground = do_("img_new", &[("width", i(400)), ("height", i(300)), ("colour", i(0xc8c8c8))]).remove(0);
    let write = |m: &Value, s: &str, x: f64, y: f64, turn: f64| do_("img_text", &[("image", m.clone()), ("text", Value::text(s)), ("x", n(x)), ("y", n(y)), ("size", n(24.0)), ("angle", n(turn)), ("colour", i(0x202020))]).remove(0);
    let pattern = do_("img_crop", &[("image", write(&ground, "ABC", 100.0, 100.0, 0.0)), ("region", a(&[60.0, 82.0, 81.0, 37.0]))]).remove(0);
    let mut m = ground.clone();
    for (s, x, y) in [("ABC", 251.0, 187.0), ("ABC", 80.0, 60.0), ("ACB", 90.0, 240.0), ("XYZ", 300.0, 50.0)] { m = write(&m, s, x, y, 0.0) }
    m = do_("img_noise", &[("image", m), ("spread", n(12.0))]).remove(0);
    m = do_("img_adjust", &[("image", m), ("brightness", n(-30.0)), ("contrast", n(0.6))]).remove(0);
    let f = do_("img_match", &[("image", m.clone()), ("pattern", pattern.clone()), ("least score", n(800.0))]);
    assert_eq!((f[0].flag(), f[5].int()), (true, 2), "{f:?}");
    let mut at: Vec<(f64, f64)> = f[6].floats().iter().copied().zip(f[7].floats().iter().copied()).collect();
    at.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (p, q) in at.iter().zip([(80.0, 60.0), (251.0, 187.0)]) { near(p.0, q.0, 0.2); near(p.1, q.1, 0.2) }
    // Turned as well.
    for turn in [-20.0, 7.0, 33.0, 170.0] {
        let m = write(&ground, "ABC", 211.0, 133.0, turn);
        let f = do_("img_match", &[("image", m), ("pattern", pattern.clone()), ("turned by up to", n(180.0)), ("how many", i(1))]);
        assert!(f[0].flag(), "{turn}");
        near(f[1].num(), 211.0, 0.6);
        near(f[2].num(), 133.0, 0.6);
        near(f[4].num(), turn, 1.0);
    }
    // Not there at all.
    let f = do_("img_match", &[("image", write(&ground, "XYZ", 200.0, 100.0, 0.0)), ("pattern", pattern.clone())]);
    assert!(!f[0].flag() && f[1].num().is_nan());
    // Followed, it is only not found.
    assert!(!do_("img_follow", &[("image", m.clone()), ("pattern", ground.clone())])[0].flag());
    assert!(run("img_match", &[("image", m), ("pattern", ground)]).unwrap_err().contains("only one shade"));
}

#[test]
fn letters_are_followed_while_they_move() {
    for (which, by, turn) in [(0, 0.7, 30.0), (1, 0.6, 0.0)] {
        let see = |t: f64| do_("img_camera", &[("time s", n(t)), ("picture", i(which)), ("noise", n(6.0))]);
        let s = see(0.0);
        let half = if which == 0 { (38.0, 17.0) } else { (19.0, 19.0) };
        let (px, py) = (s[1].num().round(), s[2].num().round());
        let pattern = do_("img_crop", &[("image", s[0].clone()), ("region", a(&[px - half.0, py - half.1, 2.0 * half.0 + 1.0, 2.0 * half.1 + 1.0]))]).remove(0);
        let (off, mut x, mut y) = ((s[1].num() - px, s[2].num() - py), px, py);
        let begin = std::time::Instant::now();
        for k in 1..120 {
            let s = see(k as f64 * 0.05);
            let f = do_("img_follow", &[("image", s[0].clone()), ("pattern", pattern.clone()), ("last x", n(x)), ("last y", n(y)), ("reach", n(16.0)), ("turned by up to", n(turn))]);
            // Other balls may cover it for a moment.
            if !f[0].flag() { assert_eq!(which, 1, "lost at {k}"); continue }
            (x, y) = (f[1].num(), f[2].num());
            if which == 0 { near(x, s[1].num() - off.0, by); near(y, s[2].num() - off.1, by); near(f[4].num(), s[3].num(), 1.5) } else if f[3].num() > 980.0 { near(x, s[1].num() - off.0, by); near(y, s[2].num() - off.1, by) }
        }
        eprintln!("{} ms for each picture", begin.elapsed().as_secs_f64() * 1000.0 / 119.0);
    }
}

#[test]
fn particles_are_counted_and_measured() {
    let m = grey(200, 150, |x, y| if (x - 40.0).hypot(y - 50.0) <= 20.0 || (x - 74.0).hypot(y - 50.0) <= 18.0 || (100.0..160.0).contains(&x) && (90.0..100.0).contains(&y) || x == 180.0 && y == 20.0 { 220.0 } else { 30.0 });
    let b = do_("img_auto_threshold", &[("image", m.clone())]);
    near(b[1].num(), 125.0, 2.0);
    let p = do_("img_particles", &[("image", b[0].clone())]);
    assert_eq!(p[0].int(), 2);
    // Apart they are three.
    let s = do_("img_split", &[("image", b[0].clone())]).remove(0);
    let p = do_("img_particles", &[("image", s)]);
    assert_eq!(p[0].int(), 3, "{:?}", p[1]);
    let k = p[1].floats().iter().position(|x| *x > 120.0).unwrap();
    near(p[1].floats()[k], 129.5, 1e-9);
    near(p[2].floats()[k], 94.5, 1e-9);
    near(p[3].floats()[k], 600.0, 1e-9);
    near(p[8].floats()[k], 0.0, 1e-9);
    assert!(p[5].floats()[k] < 0.6);
    let round = p[1].floats().iter().position(|x| *x < 60.0).unwrap();
    near(p[4].floats()[round], 40.0, 1.0);
    assert!(p[5].floats()[round] > 0.85, "{:?}", p[5]);
    // Many, on uneven ground.
    let m = do_("img_sample", &[("picture", i(3))]).remove(0);
    let b = do_("img_local_threshold", &[("image", do_("img_blur", &[("image", m)]).remove(0)), ("dark things", t(true)), ("width", i(61)), ("difference", n(20.0))]).remove(0);
    near(do_("img_particles", &[("image", b)])[0].int() as f64, 85.0, 3.0);
}

#[test]
fn circles_and_edges_have_their_sizes() {
    let m = do_("img_sample", &[("picture", i(1))]).remove(0);
    let c = do_("img_circles", &[("image", m.clone()), ("smallest radius", n(14.0)), ("largest radius", n(32.0))]);
    let b = do_("img_auto_threshold", &[("image", do_("img_blur", &[("image", m)]).remove(0))]).remove(0);
    let p = do_("img_particles", &[("image", do_("img_split", &[("image", b)]).remove(0))]);
    assert_eq!(c[0].int(), p[0].int(), "{:?}", c[3]);
    assert!(c[0].int() >= 15);
    for r in c[3].floats().iter() { assert!([17.0, 22.0, 27.0].iter().any(|q| (q - r).abs() < 0.8), "{:?} {:?} {:?} {:?}", c[1], c[2], c[3], c[4]) }
    // A bar from 40.5 to 90.5.
    let m = do_("img_blur", &[("image", grey(150, 40, |x, _| if x > 40.0 && x <= 90.0 { 200.0 } else { 40.0 }))]).remove(0);
    let e = do_("img_line_edges", &[("image", m), ("x1", n(5.0)), ("y1", n(20.0)), ("x2", n(145.0)), ("y2", n(20.0))]);
    assert_eq!(e[0].int(), 2);
    near(e[1].floats()[0], 35.5, 0.05);
    near(e[3].num(), 50.0, 0.05);
}

#[test]
fn drift_is_measured_and_taken_back() {
    let see = |t: f64| do_("img_camera", &[("time s", n(t)), ("picture", i(3))]);
    let (a, b) = (see(0.0), see(20.0));
    let d = do_("img_drift", &[("first", a[0].clone()), ("now", b[0].clone())]);
    near(d[0].num(), b[1].num() - a[1].num(), 0.4);
    near(d[1].num(), b[2].num() - a[2].num(), 0.4);
    let back = do_("img_move", &[("image", b[0].clone()), ("dx", n(-d[0].num())), ("dy", n(-d[1].num()))]).remove(0);
    let r = a_region();
    let like = |m: &Value| do_("img_compare", &[("image", do_("img_crop", &[("image", a[0].clone()), ("region", r.clone())]).remove(0)), ("other image", do_("img_crop", &[("image", m.clone()), ("region", r.clone())]).remove(0))])[1].num();
    assert!(like(&back) > 0.93 && like(&b[0]) < 0.5, "{} {}", like(&back), like(&b[0]));
}
fn a_region() -> Value { a(&[60.0, 50.0, 180.0, 130.0]) }

#[test]
fn small_things_do_what_they_say() {
    let m = grey(8, 6, |x, y| 10.0 * y + x);
    let at = |v: &Value, x: usize, y: usize| pic(v).px[y * pic(v).w + x];
    assert_eq!(at(&do_("img_flip", &[("image", m.clone())])[0], 0, 1), 17.0);
    assert_eq!(at(&do_("img_flip", &[("image", m.clone()), ("way", i(2))])[0], 1, 3), 13.0);
    let r = do_("img_rotate", &[("image", m.clone()), ("angle", n(90.0))]).remove(0);
    // Anticlockwise: what was at the right is now on top.
    assert_eq!((pic(&r).w, pic(&r).h, at(&r, 0, 0).round()), (6, 8, 7.0));
    let back = do_("img_from_array", &[("array", do_("img_to_array", &[("image", m.clone())]).remove(0)), ("stretch", t(false))]).remove(0);
    assert_eq!(back, m);
    assert_eq!(do_("img_stats", &[("image", m.clone()), ("region", a(&[1.0, 1.0, 2.0, 2.0]))])[0], n(16.5));
    assert_eq!(do_("img_profile", &[("image", m.clone()), ("x2", n(7.0))])[0], a(&[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]));
    let c = do_("img_centroid", &[("image", grey(20, 20, |x, y| if x == 12.0 && (y == 3.0 || y == 4.0) { 100.0 } else { 0.0 }))]);
    assert_eq!((c[0].num(), c[1].num(), c[2].num()), (12.0, 3.5, 200.0));
    let h = do_("img_histogram", &[("image", m.clone())]);
    assert_eq!((h[1].floats()[17], h[1].floats().iter().sum::<f64>()), (1.0, 48.0));
    let ring = grey(30, 30, |x, y| if (4.0..9.0).contains(&(x - 15.0).hypot(y - 15.0)) { 255.0 } else { 0.0 });
    let full = do_("img_fill", &[("image", ring.clone())]).remove(0);
    assert_eq!((at(&ring, 15, 15), at(&full, 15, 15), at(&full, 0, 0)), (0.0, 255.0, 0.0));
    assert_eq!(at(&do_("img_distance", &[("image", full)])[0], 15, 15), 9.0);
    let l = do_("img_link", &[("x before", a(&[0.0, 10.0])), ("y before", a(&[0.0, 0.0])), ("x now", a(&[11.0, 1.0, 90.0])), ("y now", a(&[0.0, 0.0, 0.0]))]);
    assert_eq!(l[2], Value::Ints(Arc::new(vec![1, 0, -1])));
    // Rows of atoms 12 pixels apart: spots at 256 / 12 from the middle.
    let f = do_("img_fft", &[("image", do_("img_sample", &[("picture", i(4))]).remove(0))]).remove(0);
    let r = do_("img_radial", &[("image", f)]).remove(0);
    let top = (5..60).max_by(|a, b| r.floats()[*a].total_cmp(&r.floats()[*b])).unwrap();
    near(top as f64, 21.3, 1.0);
    for bad in [a(&[1.0]), a(&[500.0, 0.0, 5.0, 5.0])] { assert!(run("img_crop", &[("image", m.clone()), ("region", bad)]).is_err()) }
}

/// Every block with a picture, a colour one, one of a single pixel, and odd numbers.
#[test]
fn no_picture_brings_it_down() {
    std::panic::set_hook(Box::new(|_| {}));
    let pics = [do_("img_sample", &[("picture", i(5))]).remove(0), do_("img_sample", &[]).remove(0), grey(1, 1, |_, _| 7.0), grey(3, 1, |x, _| x * 9000.0), grey(1, 5, |_, y| y), grey(40, 30, |_, _| 0.0)];
    let all: J = serde_json::from_str(include_str!("../catalogue.json")).unwrap();
    let mut bad = vec![];
    for s in all.as_array().unwrap().iter().filter(|s| vision::ALL.iter().chain(vision::more::ALL).any(|f| s["kind"] == f.0)) {
        let kind = s["kind"].as_str().unwrap();
        for m in &pics {
            for odd in [None, Some(0.0), Some(-3.0), Some(f64::NAN), Some(1e9)] {
                let ins: Vec<(&str, Value)> = s["in"].as_array().unwrap().iter().filter_map(|p| Some((p["name"].as_str().unwrap(), match (p["type"].as_str().unwrap(), odd) {
                    ("img", _) => m.clone(), ("dbl", Some(v)) => n(v), ("i32", Some(v)) if v.is_finite() => n(v).to_i32(), ("[dbl]", v) if p["default"].is_null() || v.is_some() => a(&[v.unwrap_or(3.0); 4]), ("[[dbl]]", _) => Value::List(Arc::new(vec![a(&[0.0, -1.0, 0.0]), a(&[-1.0, 4.0, -1.0]), a(&[0.0, -1.0, 0.0])])), ("str", _) => Value::text("Aé"), ("dbl", None) if p["default"].is_null() => n(1.0), _ => return None,
                }))).collect();
                let begin = std::time::Instant::now();
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(kind, &ins))).is_err() { bad.push(format!("{kind} {odd:?} {}", m.to_json())) }
                if begin.elapsed().as_secs_f64() > 4.0 { bad.push(format!("{kind} {odd:?} {} took {:.1} s", m.to_json(), begin.elapsed().as_secs_f64())) }
            }
        }
    }
    let _ = std::panic::take_hook();
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn files_come_back_as_they_went() {
    let (g, c) = (do_("img_sample", &[]).remove(0), do_("img_sample", &[("picture", i(5))]).remove(0));
    let whole = |v: &Value| Image::new(pic(v).w, pic(v).h, pic(v).n, pic(v).px.iter().map(|v| (v + 0.5).floor()).collect());
    for m in [&g, &c] { for end in ["png", "bmp", "ppm"] { assert!(image::read(&image::write(pic(m), &format!("a.{end}")).unwrap()).unwrap() == whole(m), "{end}") } }
    let deep = grey(5, 3, |x, y| x * 10000.0 + y);
    for end in ["png", "pgm"] { assert!(image::read(&image::write(pic(&deep), &format!("a.{end}")).unwrap()).unwrap() == *pic(&deep)) }
    assert!(image::write(pic(&g), "a.jpg").is_err());
    // Cut short or changed anywhere it fails with words, and does not fall over.
    for end in ["png", "bmp", "ppm"] {
        let b = image::write(pic(&c), &format!("a.{end}")).unwrap();
        for k in [0, 1, 5, 20, 60, b.len() / 2] { let _ = image::read(&b[..k]); let mut q = b.clone(); q[k] ^= 0x55; let _ = image::read(&q); }
    }
}

/// The region drawn on a display reaches the program, and the picture the panel.
#[test]
fn a_region_drawn_on_the_display_is_read() {
    let node = |id: &str, kind: &str, parent: J, props: J, inputs: J| json!({ "id": id, "kind": kind, "x": 0, "y": 0, "parent": parent, "frame": 0, "label": id, "props": props, "inputs": inputs, "panel": { "x": 0, "y": 0, "w": 10, "h": 10 } });
    let wire = |id: &str, a: (&str, &str), b: (&str, &str)| json!({ "id": id, "parent": "loop", "frame": 0, "from": { "node": a.0, "port": a.1 }, "to": { "node": b.0, "port": b.1 } });
    let p = json!({ "name": "t", "nodes": [
        json!({ "id": "loop", "kind": "while", "x": 0, "y": 0, "w": 400, "h": 300, "parent": null, "frame": 0, "label": "", "props": {}, "inputs": {}, "tunnels": [] }),
        node("pic", "img_sample", json!("loop"), json!({}), json!({})), node("view", "img_view", json!("loop"), json!({ "region": [1, 2, 3, 4] }), json!({})),
        node("roi", "prop_get", json!("loop"), json!({ "of": "view", "prop": "region" }), json!({})), node("list", "array_indicator", json!("loop"), json!({}), json!({})),
        node("w", "wait", json!("loop"), json!({}), json!({ "ms": 2 })), node("stop", "bool_control", json!("loop"), json!({ "action": "switch", "value": false }), json!({})),
    ], "wires": [wire("a", ("pic", "image"), ("view", "value")), wire("b", ("roi", "value"), ("list", "value")), wire("c", ("stop", "value"), ("loop", "stop"))] });
    let app = App::default();
    app.call("run", json!({ "program": p })).unwrap();
    let wait = |f: &dyn Fn(&J) -> bool| { for _ in 0..400 { let s = app.call("snapshot", json!({})).unwrap(); if f(&s) { return s } std::thread::sleep(std::time::Duration::from_millis(5)) } panic!("{}", app.call("snapshot", json!({ "charts": false })).unwrap()) };
    let s = wait(&|s| s["values"]["list"] == json!([1.0, 2.0, 3.0, 4.0]) && s["values"]["view"]["w"] == 400);
    assert_eq!(s["values"]["view"]["px"].as_str().unwrap().len(), 400 * 300 * 4 / 3);
    app.call("set", json!({ "id": "view\u{1f}region", "value": [5, 6, 7, 8] })).unwrap();
    wait(&|s| s["values"]["list"] == json!([5.0, 6.0, 7.0, 8.0]));
    let s = app.call("snapshot", json!({ "charts": false })).unwrap();
    assert!(s["values"]["view"].is_null() && s["running"] == true);
    app.call("abort", json!({})).unwrap();
}

fn plain(w: i32, h: i32) -> Value { do_("img_new", &[("width", i(w)), ("height", i(h)), ("colour", i(0xe6e6e6))]).remove(0) }
fn write(m: &Value, s: &str, x: f64, y: f64, size: f64, turn: f64) -> Value { do_("img_text", &[("image", m.clone()), ("text", Value::text(s)), ("x", n(x)), ("y", n(y)), ("size", n(size)), ("angle", n(turn)), ("colour", i(0x181818))]).remove(0) }

#[test]
fn text_and_barcodes_are_read() {
    let m = write(&write(&plain(420, 160), "TiO2 sample 47", 200.0, 40.0, 24.0, 0.0), "285.4 eV", 120.0, 105.0, 31.0, 0.0);
    let m = do_("img_noise", &[("image", m), ("spread", n(8.0))]).remove(0);
    let r = do_("img_read_text", &[("image", m.clone())]);
    assert_eq!(r[0].str(), "TiO2 sample 47\n285.4 eV", "{:?}", r[5]);
    // Any lettering that it was shown.
    let e = write(&plain(300, 60), "TiO2sampl", 140.0, 30.0, 26.0, 0.0);
    let r = do_("img_read_learnt", &[("image", write(&plain(420, 60), "Ti plaTes", 200.0, 30.0, 26.0, 0.0)), ("example", e.clone()), ("example text", Value::text("TiO2sampl"))]);
    assert_eq!(&r[0].str()[..5], "Ti pl", "{}", r[0].str());
    assert!(run("img_read_learnt", &[("image", m), ("example", e), ("example text", Value::text("abc"))]).unwrap_err().contains("9 letters"));
    for t in ["XPS-0042", "Au 4f7/2", "~x"] {
        let b = do_("img_barcode", &[("text", Value::text(t))]).remove(0);
        for turn in [0.0, 8.0, 90.0, 180.0, 37.0] {
            let q = do_("img_rotate", &[("image", b.clone()), ("angle", n(turn)), ("ground", n(255.0))]).remove(0);
            let r = do_("img_read_barcode", &[("image", do_("img_noise", &[("image", q)]).remove(0))]);
            assert_eq!((r[0].flag(), r[1].str(), r[2].str()), (true, t, "Code 128"), "{turn}");
        }
    }
    // EAN-13, drawn from its rules: 4006381333931.
    let (l, d) = (["0001101", "0011001", "0010011", "0111101", "0100011", "0110001", "0101111", "0111011", "0110111", "0001011"], "006381333931");
    let mut bits = "0".repeat(12) + "101";
    for (k, c) in d.chars().enumerate() {
        if k == 6 { bits += "01010" }
        let code = l[c.to_digit(10).unwrap() as usize];
        let not: String = code.chars().map(|c| if c == '1' { '0' } else { '1' }).collect();
        bits += &if k >= 6 { not } else if [false, true, false, false, true, true][k] { not.chars().rev().collect() } else { code.to_string() };
    }
    bits += "101000000000000";
    let b: Vec<u8> = bits.bytes().collect();
    let r = do_("img_read_barcode", &[("image", grey(b.len() * 2, 40, |x, _| if b[x as usize / 2] == b'1' { 20.0 } else { 230.0 }))]);
    assert_eq!((r[1].str(), r[2].str()), ("4006381333931", "EAN-13"));
    assert!(!do_("img_read_barcode", &[("image", do_("img_sample", &[("picture", i(3))]).remove(0))])[0].flag());
}

#[test]
fn lines_corners_and_spots_are_where_they_are() {
    let m = do_("img_blur", &[("image", grey(200, 160, |x, y| if (50.0..=149.0).contains(&x) && (40.0..=109.0).contains(&y) { 220.0 } else { 40.0 })), ("sigma", n(0.8))]).remove(0);
    let l = do_("img_lines", &[("image", m.clone())]);
    assert_eq!(l[0].int(), 4, "{l:?}");
    for k in 0..4 {
        let (dx, dy, a) = (l[3].floats()[k] - l[1].floats()[k], l[4].floats()[k] - l[2].floats()[k], l[5].floats()[k]);
        if a.abs() < 45.0 { near(a, 0.0, 0.6); near(dx.abs(), 100.0, 5.0) } else { near(a.abs(), 90.0, 0.6); near(dy.abs(), 70.0, 5.0) }
    }
    let c = do_("img_corners", &[("image", m.clone())]);
    assert_eq!(c[0].int(), 4);
    for k in 0..4 { let (x, y) = (c[1].floats()[k], c[2].floats()[k]); assert!((x - 50.0).abs().min((x - 149.0).abs()) < 2.0 && (y - 40.0).abs().min((y - 109.0).abs()) < 2.0, "{x} {y}") }
    // Turned lines, and the main direction of them.
    let g = grey(200, 200, |x, y| 128.0 + 100.0 * ((x * 30f64.to_radians().sin() + y * 30f64.to_radians().cos()) * 0.5).sin());
    let d = do_("img_direction", &[("image", g)]);
    near(d[0].num(), 30.0, 0.5);
    assert!(d[1].num() > 0.95);
    let at = [(30.3, 40.0), (44.0, 40.6), (100.0, 70.2), (150.7, 20.4)];
    let m = grey(200, 100, |x, y| 40.0 + x * 0.5 + at.iter().map(|p| 90.0 * (-((x - p.0).powi(2) + (y - p.1).powi(2)) / 12.0).exp()).sum::<f64>());
    let s = do_("img_spots", &[("image", m), ("diameter", n(8.0))]);
    assert_eq!(s[0].int(), 4);
    for p in at { assert!((0..4).any(|k| (s[1].floats()[k] - p.0).hypot(s[2].floats()[k] - p.1) < 0.2), "{p:?} {s:?}") }
    let c = do_("img_find_colour", &[("image", do_("img_draw", &[("image", do_("img_new", &[("colour", i(0x2040c0))]).remove(0)), ("shape", i(3)), ("x1", n(100.0)), ("y1", n(50.0)), ("x2", n(119.0)), ("y2", n(59.0)), ("colour", i(0xd03030))]).remove(0))]);
    assert_eq!((c[1].num(), c[2].num()), (109.5, 54.5));
    near(c[3].num(), 100.0 * 200.0 / 76800.0, 1e-9);
}

#[test]
fn scans_shapes_and_comparisons() {
    let px = |v: &Value| pic(v).px.clone();
    let spread = |v: &Value| { let p = px(v); p.iter().fold(f32::MIN, |a, b| a.max(*b)) - p.iter().fold(f32::MAX, |a, b| a.min(*b)) };
    let tilt = grey(90, 70, |x, y| 60.0 + 0.7 * x - 0.4 * y);
    assert!(spread(&do_("img_level", &[("image", tilt.clone())])[0]) < 0.01);
    assert!(spread(&do_("img_level", &[("image", grey(90, 70, |x, y| 30.0 + 0.01 * x * x + 0.02 * x * y)), ("how", i(1))])[0]) < 0.05);
    assert!(spread(&do_("img_level", &[("image", grey(90, 70, |x, y| 100.0 + (y * 7.0) % 31.0 + 0.2 * x)), ("how", i(3))])[0]) < 0.01);
    // From a slant to a rectangle, and the shades of its corners.
    let m = grey(200, 200, |x, y| x + y * 0.2);
    let s = do_("img_straighten", &[("image", m.clone()), ("corners x", a(&[40.0, 160.0, 180.0, 20.0])), ("corners y", a(&[50.0, 60.0, 150.0, 140.0])), ("width", i(100)), ("height", i(80))]).remove(0);
    near(pic(&s).px[0] as f64, 50.0, 0.01);
    near(*pic(&s).px.last().unwrap() as f64, 210.0, 0.01);
    let u = do_("img_unwrap", &[("image", m), ("x", n(100.0)), ("y", n(100.0)), ("outer radius", n(50.0))]).remove(0);
    near(pic(&u).px[0] as f64, 170.0, 0.01);
    near(pic(&u).px[pic(&u).w / 4] as f64, 110.0, 1.0);
    let part = |x: f64| do_("img_crop", &[("image", do_("img_sample", &[]).remove(0)), ("region", a(&[x, 0.0, 250.0, 300.0]))]).remove(0);
    let all = do_("img_stitch", &[("image", part(0.0)), ("other image", part(150.0)), ("dx", n(150.0))]).remove(0);
    assert!(do_("img_compare", &[("image", all), ("other image", do_("img_sample", &[]).remove(0))])[0].num() < 1e-3);
    // Moved by 5 and −3 everywhere.
    let g = do_("img_sample", &[("picture", i(3))]).remove(0);
    let f = do_("img_flow", &[("first", g.clone()), ("now", do_("img_move", &[("image", g.clone()), ("dx", n(5.0)), ("dy", n(-3.0))]).remove(0))]);
    let mid = |v: &Value| { let mut v: Vec<f64> = v.floats().iter().copied().filter(|v| v.is_finite()).collect(); v.sort_by(f64::total_cmp); v[v.len() / 2] };
    near(mid(&f[2]), 5.0, 0.05);
    near(mid(&f[3]), -3.0, 0.05);
    let bad = do_("img_draw", &[("image", g.clone()), ("shape", i(4)), ("x1", n(200.0)), ("y1", n(100.0)), ("x2", n(212.0)), ("y2", n(112.0)), ("colour", i(0))]).remove(0);
    let q = do_("img_faults", &[("image", bad), ("good one", g.clone())]);
    assert_eq!((q[0].flag(), q[1].int()), (false, 1));
    near(q[2].floats()[0], 206.0, 1.0);
    assert!(do_("img_faults", &[("image", g.clone()), ("good one", g.clone())])[0].flag());
    // A bar thins to a line; its outline goes all the way round.
    let bar = grey(60, 30, |x, y| if (10.0..=49.0).contains(&x) && (10.0..=16.0).contains(&y) { 255.0 } else { 0.0 });
    let k = do_("img_skeleton", &[("image", bar.clone())]);
    assert!((30..=42).contains(&k[1].int()), "{}", k[1].int());
    near(do_("img_outline", &[("image", bar)])[2].num(), 2.0 * (39.0 + 6.0), 1e-9);
    // Blurred and taken back it is nearer to what it was.
    let g = do_("img_blur", &[("image", g)]).remove(0);
    let blurred = do_("img_blur", &[("image", g.clone()), ("sigma", n(2.0))]).remove(0);
    let far = |v: &Value| do_("img_compare", &[("image", v.clone()), ("other image", g.clone())])[0].num();
    assert!(far(&do_("img_deblur", &[("image", blurred.clone())])[0]) < 0.8 * far(&blurred));
    let c = do_("img_colocalize", &[("red", g.clone()), ("green", g)]);
    near(c[0].num(), 1.0, 1e-9);
    assert_eq!((c[1].num(), c[3].num()), (1.0, 1.0));
    let hat = grey(60, 60, |x, y| 50.0 + x + if (x - 30.0).hypot(y - 30.0) < 3.0 { 60.0 } else { 0.0 });
    let h = do_("img_grey_morph", &[("image", hat)]).remove(0);
    near(pic(&h).px[30 * 60 + 30] as f64, 60.0, 6.0);
    near(pic(&h).px[5 * 60 + 30] as f64, 0.0, 6.0);
}
/// Files that other programs have written: PIL and the Mac itself.
#[test]
fn pictures_of_other_programs() {
    use vicraft_engine::image::read;
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/pictures/");
    let get = |f: &str| read(&std::fs::read(format!("{dir}{f}")).unwrap());
    let (colour, grey) = (get("true.png").unwrap(), get("true-grey.png").unwrap());
    let (mut bad, mut n) = (vec![], 0);
    for f in std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()) {
        let want = if f.contains("grey") { &grey } else { &colour };
        n += 1;
        match get(&f) {
            Err(e) => bad.push(format!("{f}: {e}")),
            Ok(m) if (m.w, m.h, m.n) != (want.w, want.h, want.n) => bad.push(format!("{f}: {} × {} × {}", m.w, m.h, m.n)),
            Ok(m) => {
                let k = if f.contains("16") && m.range().1 > 256.0 { 257.0 } else { 1.0 };
                let off = m.px.iter().zip(want.px.iter()).map(|(a, b)| (a / k - b).abs()).sum::<f32>() / m.px.len() as f32;
                if off > if f.ends_with("jpg") { 2.5 } else if f.starts_with("palette") { 5.0 } else { 0.01 } { bad.push(format!("{f}: off by {off}")) }
            }
        }
    }
    assert!(n > 15 && bad.is_empty(), "{n} {bad:#?}");
}

#[test]
fn the_blocks_of_ni_vision() {
    let items = |v: &Value| v.items();
    // A dark half to the left of a line that leans: x = 60 + y / 10.
    let m = grey(200, 100, |x, y| if x < 60.0 + y / 10.0 { 20.0 } else { 220.0 });
    let ints = |v: &[i32]| Value::Ints(Arc::new(v.to_vec()));
    // The region drawn on a display, as LabVIEW's ROI, and back.
    let roi = do_("imaq_roi", &[("region", a(&[20.0, 10.0, 120.0, 80.0]))]).remove(0);
    assert_eq!(items(&roi)[0].floats().to_vec(), [20.0, 10.0, 140.0, 90.0]);
    assert_eq!(do_("imaq_roi_region", &[("roi", roi.clone())])[0].floats().to_vec(), [20.0, 10.0, 120.0, 80.0]);
    // Its edge, with both ends on the line.
    let edges = do_("imaq_find_edge", &[("image", m.clone()), ("roi", roi)]).remove(0);
    let e = items(&items(&edges)[0]);
    let (p, q) = (items(&e[0]), items(&e[1]));
    near(p[1].num(), 10.0, 0.01); near(p[0].num(), 61.0, 1.0);
    near(q[1].num(), 89.0, 0.01); near(q[0].num(), 68.9, 1.0);
    assert!(e[6].num() > 800.0, "score {}", e[6].num());
    // Nothing to find on bare ground.
    assert!(items(&do_("imaq_find_edge", &[("image", grey(50, 50, |_, _| 90.0)), ("roi", Value::Empty)])[0]).is_empty());
    // A piece cut out by left, top, right and bottom; no rectangle, the whole.
    let piece = do_("imaq_extract", &[("image", m.clone()), ("rectangle", ints(&[10, 20, 70, 50]))]).remove(0);
    assert_eq!((pic(&piece).w, pic(&piece).h), (60, 30));
    assert_eq!(pic(&do_("imaq_extract", &[("image", m.clone())])[0]).w, 200);
    // Two lines cross at right angles.
    let line = |x1: f64, y1: f64, x2: f64, y2: f64| Value::Group(Arc::new(vec![Value::Group(Arc::new(vec![n(x1), n(y1)])), Value::Group(Arc::new(vec![n(x2), n(y2)]))]));
    let at = do_("imaq_intersect", &[("line 1", line(0.0, 5.0, 10.0, 5.0)), ("line 2", line(3.0, 0.0, 3.0, 9.0))]);
    assert_eq!((items(&at[0])[0].num(), items(&at[0])[1].num(), at[1].num()), (3.0, 5.0, 90.0));
    // A pattern found where it was cut out.
    let dots = grey(160, 120, |x, y| 128.0 + 100.0 * ((x * 0.37).sin() * (y * 0.23).cos() * ((x + 2.0 * y) * 0.05).sin()));
    let cut = do_("imaq_extract", &[("image", dots.clone()), ("rectangle", ints(&[50, 40, 90, 70]))]).remove(0);
    let found = do_("imaq_match", &[("image", dots), ("template", cut)]);
    assert_eq!(found[1], i(1));
    let first = items(&items(&found[0])[0]);
    near(items(&first[0])[0].num(), 70.0, 1.0); near(items(&first[0])[1].num(), 55.0, 1.0);
    assert_eq!(items(&first[4]).len(), 4);
    assert_eq!(do_("rgb_to_color", &[("R", i(255)), ("G", i(128)), ("B", i(1))])[0], i(0xff8001));
}

/// Against the plain way, on values that repeat and on values that do not.
#[test]
fn the_median_is_the_middle_one() {
    for (w, h) in [(17usize, 11usize), (1, 9), (9, 1), (100, 90)] {
        for flat in [false, true] {
            let m = grey(w, h, |x, y| { let v = (x * 7919.0 + y * 104729.0) % 9973.0; if flat { v % 5.0 } else { v } });
            for size in [1, 3, 5, 9, 31] {
                let got = do_("img_median", &[("image", m.clone()), ("width", i(size))]).remove(0);
                let (p, r) = (pic(&m), size as usize / 2);
                for y in 0..h { for x in 0..w {
                    let mut all: Vec<f32> = (y.saturating_sub(r)..=(y + r).min(h - 1)).flat_map(|b| (x.saturating_sub(r)..=(x + r).min(w - 1)).map(move |a| (a, b))).map(|(a, b)| p.px[b * w + a]).collect();
                    all.sort_by(f32::total_cmp);
                    assert_eq!(pic(&got).px[y * w + x], all[all.len() / 2], "{w} {h} {size} {x} {y}");
                } }
            }
        }
    }
}
