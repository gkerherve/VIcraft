//! The Formula Node: its language, and the node in a program.
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use vicraft_engine::{api::App, script::Script, value::{Type, Value}};

fn names(s: &str) -> Vec<String> { s.split_whitespace().map(str::to_string).collect() }
fn run(code: &str, ins: &[(&str, Value)], outs: &str) -> Result<Vec<Value>, String> {
    let kind = |v: &Value| match v { Value::Int(_) => Type::I32, Value::Ints(_) => Type::I32.arr(), Value::Nums(_) => Type::Dbl.arr(), Value::List(_) => Type::Dbl.arr().arr(), _ => Type::Dbl };
    let types: Vec<(String, Type)> = ins.iter().map(|(n, v)| (n.to_string(), kind(v))).collect();
    let x: Vec<&Value> = ins.iter().map(|i| &i.1).collect();
    Script::read(code, &types, &names(outs))?.run(&x, &AtomicBool::new(false))
}
/// The one output y.
fn y(code: &str) -> f64 { run(code, &[("x", Value::Num(3.0)), ("k", Value::Int(7))], "y").unwrap_or_else(|e| panic!("{code}: {e}"))[0].num() }

#[test]
fn sums_as_in_labview() {
    for (code, want) in [
        ("y = 2 + 3 * 4;", 14.0), ("y = -x**2;", -9.0), ("y = 2**3**2;", 512.0), ("y = 2**-1;", 0.5), ("y = (1 + 2) * 3;", 9.0), ("y = 7 / 2;", 3.5), ("y = 7 % 4;", 3.0), ("y = -7 % 4;", -3.0),
        ("y = x*2 + x;", 9.0), ("y = 5; y = y*2 + y;", 15.0), ("y = 5; y = y + y*2;", 15.0), ("y = 4; y = (y > 0) && (y < 5);", 1.0), ("y = 4; y = y > 0 ? y + 1 : y - 1;", 5.0), ("y = 0; y = y || y;", 0.0),
        ("y = 6 ^ 3;", 5.0), ("y = 6 & 3 | 8;", 10.0), ("y = ~0;", -1.0), ("y = 1 << 4;", 16.0), ("y = -16 >> 2;", -4.0), ("y = !x;", 0.0), ("y = 0x1F;", 31.0), ("y = 1.5e2;", 150.0), ("y = .5;", 0.5),
        ("int32 a; a = 2.5; y = a;", 2.0), ("int32 a = 3.5; y = a;", 4.0), ("int32 a = 7/2; y = a;", 4.0), ("int8 a = 127; a++; y = a;", -128.0), ("uint8 a = 0; a--; y = a;", 255.0), ("uint8 a = 300.7; y = a;", 255.0),
        ("int32 a = 2147483647; a++; y = a;", -2147483648.0), ("uint32 a = 4294967295; a += 2; y = a;", 1.0), ("float32 a = 0.1; y = a;", 0.1f32 as f64),
        ("int32 a = 65536; a = a * a + 5; y = a;", 5.0), ("y = int(2.5);", 2.0), ("y = intrz(-2.7);", -2.0), ("y = mod(-7, 4);", 1.0), ("y = rem(7, 4);", -1.0), ("y = getexp(10);", 3.0), ("y = getman(10);", 1.25),
        ("y = sin(pi/2) + cos(0);", 2.0), ("y = max(x, 5) - min(x, k);", 2.0), ("y = pow(2, 10);", 1024.0), ("y = lnp1(0) + expm1(0);", 0.0), ("y = sec(0) + csc(pi/2);", 2.0),
        ("int32 i = 5; y = i++ * 10 + i;", 56.0), ("int32 i = 5; y = ++i * 10 + i;", 66.0), ("y = x; y += 2; y *= 3; y -= 1; y /= 2;", 7.0), ("y = 2; y **= 3;", 8.0), ("int32 a = 5; a <<= 2; a |= 1; a ^= 3; y = a;", 22.0), ("float64 a, b = 2; a = b = 4; y = a + b;", 8.0),
    ] { assert_eq!(y(code), want, "{code}"); }
}

#[test]
fn statements() {
    for (code, want) in [
        ("if (x > 2) y = 1; else y = 2;", 1.0), ("if (x > 5) y = 1; else if (x > 2) y = 2; else y = 3;", 2.0), ("if (x > 5) y = 1;", 0.0),
        ("int32 i; for (i = 0; i < 10; i++) y += i;", 45.0), ("for (int32 i = 10; i > 0; i -= 3) y += i;", 22.0), ("int32 i, j; for (i = 0, j = 10; i < j; i++, j--) y++;", 5.0),
        ("for (int32 i = 0; i < 10; i++) { if (i == 3) continue; if (i == 6) break; y += i; }", 12.0), ("int32 i = 0; while (i < 10) { i++; if (i % 2) continue; y += i; }", 30.0),
        ("int32 i = 0; do { i++; if (i == 2) continue; y += i; } while (i < 4);", 8.0), ("int32 i = 9; do y = i; while (i < 4);", 9.0), ("for (;;) { y++; if (y >= 5) break; }", 5.0),
        ("int32 i, j; for (i = 0; i < 4; i++) for (j = 0; j < 4; j++) { if (j == 2) break; y += 1; }", 8.0),
        ("switch (k) { case 1: y = 10; break; case 7: y = 70; case 8: y += 1; break; default: y = -1; }", 71.0), ("switch (k) { case 1: y = 10; break; default: y = -1; }", -1.0), ("switch (k) { case 1: y = 10; }", 0.0), ("switch (-1) { case -1: y = 5; break; }", 5.0),
        ("int32 i; for (i = 0; i < 6; i++) { switch (i) { case 2: continue; case 4: break; default: y += 1; } y += 10; }", 54.0),
        ("// a line\n/* two\nlines */ y = 1; { float64 z = 4; y = z; }", 4.0), ("float64 a[4]; a[1] = 2; a[1]++; a[2] = a[1]++; y = a[1]*10 + a[2] + sizeOfDim(a, 0);", 47.0),
        ("int32 a[2][3]; a[1][2] = 5; a[1][2] += 2; y = a[1][2]*100 + sizeOfDim(a, 0)*10 + sizeOfDim(a, 1);", 723.0), ("uint8 a[2]; a[0] = 257; int32 b = 257; a[1] = b; y = a[0] + a[1];", 2.0), ("int32 a[3], i = 0; a[i++] = 4; y = a[0]*10 + i;", 41.0),
        ("float64 a[k]; y = sizeOfDim(a, 0);", 7.0), (";;y = 1;;", 1.0), ("y = rand(); y = y >= 0 && y < 1;", 1.0),
    ] { assert_eq!(y(code), want, "{code}"); }
}

#[test]
fn arrays_go_in_and_out() {
    let x = Value::nums(vec![1.0, 2.0, 4.0]);
    let got = run("int32 i; int32 n = sizeOfDim(x, 0); float64 y[n]; int32 d[2]; for (i = 0; i < n; i++) y[i] = x[i]**2; d[1] = n;", &[("x", x.clone())], "y d x").unwrap();
    assert_eq!(got, [Value::nums(vec![1.0, 4.0, 16.0]), Value::Ints(vec![0, 3].into()), x.clone()]);
    // What is written to does not change the wire it came by.
    assert_eq!(run("x[0] = 9;", &[("x", x.clone())], "x").unwrap()[0], Value::nums(vec![9.0, 2.0, 4.0]));
    assert_eq!(x, Value::nums(vec![1.0, 2.0, 4.0]));
    let m = Value::List(vec![Value::nums(vec![1.0, 2.0]), Value::nums(vec![3.0, 4.0])].into());
    let t = run("float64 t[2][2]; t[0][1] = m[1][0]; t[1][0] = m[0][1]; m[0][0] = 7;", &[("m", m)], "t m").unwrap();
    assert_eq!(t[0], Value::List(vec![Value::nums(vec![0.0, 3.0]), Value::nums(vec![2.0, 0.0])].into()));
    assert_eq!(t[1].item(0).unwrap(), Value::nums(vec![7.0, 2.0]));
    assert_eq!(run("k = k + 1;", &[("k", Value::Ints(vec![].into()))], "").unwrap_err().contains("is an array"), true);
}

#[test]
fn mistakes_are_named() {
    for (code, want) in [
        ("y = 1\nx = 2;", "Line 1: a semicolon"), ("y = zz + 1;", "“zz” is not known"), ("y = x^2;", "x**2"), ("y = foo(1);", "no function “foo”"), ("\n\ny = (1 + 2;", "Line 3"), ("if x > 1 y = 2;", "“(”"), ("{ y = 1;", "brace"), ("break;", "loop"),
        ("float64 x;", "there already"), ("float64 a[3]; y = a;", "is an array"), ("y = x[0];", "single number"), ("float64 a[2][2]; y = a[1];", "two dimensions"), ("y = 1 +;", "a value should come before “;”"), ("/* no end", "no end"), ("y = 3 $ 4;", "“$”"), ("y = 1.2.3;", "no number"), ("y = ", "the end"), ("float64 if;", "cannot be the name"), ("5 = y;", ";"), ("y = x & 1;", "&&"),
    ] { let e = run(code, &[("x", Value::Num(3.0))], "y").expect_err(code); assert!(e.contains(want), "{code}: {e}"); }
    for (code, want) in [("float64 a[3]; y = a[3];", "a[3] is not there: “a” has 3 elements"), ("float64 a[3];\na[-1] = 2;", "Line 2"), ("float64 a[-2];", "cannot have"), ("float64 a[1e6][1e6];", "cannot have")] { let e = run(code, &[], "y").expect_err(code); assert!(e.contains(want), "{code}: {e}"); }
    assert!(Script::read("", &[("2x".into(), Type::Dbl)], &[]).unwrap_err().contains("2x"));
    assert!(Script::read("", &[("x".into(), Type::Dbl), ("x".into(), Type::Dbl)], &[]).unwrap_err().contains("two of the name"));
    // However wild the text, it ends in words, not in a crash.
    let bits = ["y", "x", "=", "(", ")", "[", "]", "{", "}", ";", "+", "**", "for", "if", "else", "switch", "case", "1", ":", "?", "int32", "a", ",", "do", "while", "++", "-", "break", "&&", "<"];
    let mut r = 12345u64;
    for _ in 0..60_000 {
        let text: Vec<&str> = (0..14).map(|_| { r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); bits[(r >> 33) as usize % bits.len()] }).collect();
        let _ = Script::read(&text.join(" "), &[("x".into(), Type::Dbl)], &names("y"));
    }
    assert!(run(&format!("y = {}1;", "(".repeat(100_000)), &[], "y").unwrap_err().contains("nested too deeply"));
}

#[test]
fn an_endless_loop_can_be_stopped() {
    let s = Script::read("while (1) y++;", &[], &names("y")).unwrap();
    let halt = AtomicBool::new(false);
    std::thread::scope(|t| {
        let h = t.spawn(|| s.run(&[], &halt));
        std::thread::sleep(std::time::Duration::from_millis(20));
        halt.store(true, Relaxed);
        assert!(h.join().unwrap().is_err());
    });
}

/// Random sums, worked out here and by a C compiler.
#[cfg(unix)]
#[test]
fn agrees_with_c() {
    let mut r = 99u64;
    let mut rnd = |n: usize| { r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (r >> 33) as usize % n };
    fn sum(rnd: &mut impl FnMut(usize) -> usize, deep: usize) -> String {
        if deep == 0 || rnd(5) == 0 { return ["a", "b", "c", "2.5", "3", "1", "0.25"][rnd(7)].into() }
        let (x, z) = (sum(rnd, deep - 1), sum(rnd, deep - 1));
        match rnd(16) {
            0..=2 => format!("{x} + {z}"), 3..=4 => format!("{x} - ({z})"), 5..=6 => format!("({x}) * ({z})"), 7 => format!("({x}) / (1.5 + fabs({z}))"), 8 => format!("-({x})"), 9 => format!("({x} < {z})"),
            10 => format!("(({x}) > 0 && ({z}) > 1)"), 11 => format!("(({x}) > 2 ? {z} : {x})"), 12 => format!("sin({x})"), 13 => format!("(({x}) == ({z}) || ({x}) >= 1)"), 14 => format!("(!({x}))"), _ => format!("{x} - {z} * 2.0"),
        }
    }
    let codes: Vec<String> = (0..300).map(|_| format!("a = {}; b = b + {}; if ({}) c = a - b; else c = c * 0.5 + a;", sum(&mut rnd, 4), sum(&mut rnd, 3), sum(&mut rnd, 2))).collect();
    let dir = std::env::temp_dir().join(format!("vicraft-c-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let body: String = codes.iter().map(|c| format!("{{ double a = 1.25, b = -0.5, c = 3; {c} printf(\"%.17g %.17g %.17g\\n\", a, b, c); }}\n")).collect();
    std::fs::write(dir.join("a.c"), format!("#include <math.h>\n#include <stdio.h>\nint main() {{\n{body}}}\n")).unwrap();
    assert!(std::process::Command::new("cc").args(["-w", "-O0", "-ffp-contract=off", "-o"]).arg(dir.join("a")).arg(dir.join("a.c")).arg("-lm").status().unwrap().success());
    let out = String::from_utf8(std::process::Command::new(dir.join("a")).output().unwrap().stdout).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    for (c, line) in codes.iter().zip(out.lines()) {
        let want: Vec<f64> = line.split(' ').map(|v| v.parse().unwrap()).collect();
        let got = run(&c.replace("fabs", "abs"), &[("a", Value::Num(1.25)), ("b", Value::Num(-0.5)), ("c", Value::Num(3.0))], "a b c").unwrap();
        for (g, w) in got.iter().zip(want) { assert!(g.num() == w || (g.num() - w).abs() <= 1e-12 * w.abs().max(1.0) || g.num().is_nan() && w.is_nan(), "{c}\n{got:?} {line}"); }
    }
}

#[test]
fn as_a_node() {
    let node = |id: &str, kind: &str, props: serde_json::Value| json!({"id": id, "kind": kind, "label": id, "parent": null, "frame": 0, "inputs": {}, "props": props});
    let wire = |id: &str, a: [&str; 2], b: [&str; 2]| json!({"id": id, "parent": null, "frame": 0, "from": {"node": a[0], "port": a[1]}, "to": {"node": b[0], "port": b[1]}});
    let p = |code: &str| json!({"nodes": [node("x", "array_const", json!({"type": "[dbl]", "value": [1, 2, 3]})), node("f", "formula_node", json!({"code": code, "ins": ["x"], "outs": ["y", "n"]})), node("a", "array_indicator", json!({})), node("n", "num_indicator", json!({"rep": "i32"}))],
        "wires": [wire("1", ["x", "value"], ["f", "in 0"]), wire("2", ["f", "out 0"], ["a", "value"]), wire("3", ["f", "out 1"], ["n", "value"])]});
    let app = App::default();
    let good = p("float64 y[3]; int32 n = 3; int32 i; for (i = 0; i < n; i++) y[i] = 2*x[i];");
    let c = app.call("check", json!({"program": good})).unwrap();
    assert_eq!((&c["problems"], &c["types"]["f:out 0"], &c["types"]["f:out 1"]), (&json!([]), &json!("[dbl]"), &json!("i32")));
    app.call("run", json!({"program": good})).unwrap();
    let end = |app: &App| loop { let s = app.call("snapshot", json!({})).unwrap(); if s["running"] == false { return s } };
    assert_eq!((&end(&app)["values"]["a"], &end(&app)["values"]["n"]), (&json!([2.0, 4.0, 6.0]), &json!(3.0)));
    let bad = app.call("check", json!({"program": p("float64 y[3];\nint32 n = zz;")})).unwrap();
    assert_eq!(bad["problems"][0]["node"], "f");
    assert!(bad["problems"][0]["message"].as_str().unwrap().starts_with("Line 2: “zz”"), "{bad}");
    app.call("run", json!({"program": p("float64 y[3]; int32 n; y[5] = 1;")})).unwrap();
    assert!(end(&app)["failure"]["message"].as_str().unwrap().contains("y[5] is not there"));
}

#[test]
#[ignore = "a measurement: cargo test --release --test script -- --ignored --nocapture"]
fn speed() {
    let t = std::time::Instant::now();
    let got = run("int32 i; for (i = 1; i <= 100000000; i++) y += 1.0 / (i * 1.0 * i);", &[], "y").unwrap();
    println!("100 million turns: {:?}, {:?}", t.elapsed(), got);
}
