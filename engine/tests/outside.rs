//! Python Node and System Exec, with the real programs of this computer.
use serde_json::{Value as Json, json};
use std::time::{Duration, Instant};
use vicraft_engine::{api::App, outside};

fn node(id: &str, kind: &str, props: Json, inputs: Json) -> Json { json!({"id": id, "kind": kind, "label": id, "parent": null, "frame": 0, "inputs": inputs, "props": props}) }
fn wire(a: &str, b: &str) -> Json {
    let end = |s: &str| { let (n, p) = s.split_once('.').unwrap(); json!({"node": n, "port": p}) };
    json!({"id": format!("{a}{b}"), "parent": null, "frame": 0, "from": end(a), "to": end(b)})
}
fn run(nodes: Vec<Json>, wires: Vec<Json>, stop_after: Option<u64>) -> Result<Json, String> {
    let app = App::default();
    let p = json!({"nodes": nodes, "wires": wires});
    app.call("run", json!({"program": p}))?;
    let from = Instant::now();
    if let Some(ms) = stop_after { std::thread::sleep(Duration::from_millis(ms)); app.call("abort", json!({}))?; }
    loop {
        let s = app.call("snapshot", json!({}))?;
        if s["running"] == false { return if s["failure"].is_null() { Ok(s["values"].clone()) } else { Err(s["failure"]["message"].as_str().unwrap().into()) } }
        assert!(from.elapsed().as_secs() < 60, "it does not end");
        std::thread::sleep(Duration::from_millis(2));
    }
}
fn there() -> bool {
    let yes = !outside::pythons().is_empty();
    if !yes { println!("There is no Python here: nothing was tested.") }
    yes
}
/// One Python node with x (a constant) in, and y out to an indicator.
fn py(code: &str, x: Json, t: &str, y: &str) -> Result<Json, String> {
    let kind = match y { "str" => "str_indicator", "bool" => "bool_indicator", "dbl" | "i32" => "num_indicator", _ => "array_indicator" };
    let from = match t { "dbl" | "i32" => node("x", "num_const", json!({"rep": t, "value": x}), json!({})), "str" => node("x", "str_const", json!({"value": x}), json!({})), _ => node("x", "array_const", json!({"type": t, "value": x}), json!({})) };
    let v = run(vec![from, node("p", "python_node", json!({"code": code, "ins": ["x"], "outs": ["y"], "types": [y]}), json!({})), node("y", kind, json!({"rep": if y == "i32" { "i32" } else { "dbl" }}), json!({})), node("s", "str_indicator", json!({}), json!({}))],
        vec![wire("x.value", "p.in 0"), wire("p.out 0", "y.value"), wire("p.printed", "s.value")], None)?;
    Ok(json!([v["y"], v["s"]]))
}

#[test]
fn values_go_to_python_and_back() {
    if !there() { return }
    assert_eq!(py("print('hé', x)\ny = x * 2", json!(1.5), "dbl", "dbl").unwrap(), json!([3.0, "hé 1.5\n"]));
    assert_eq!(py("y = [v * v for v in x]", json!([1, 2, 3]), "[dbl]", "[dbl]").unwrap()[0], json!([1.0, 4.0, 9.0]));
    assert_eq!(py("y = x[::-1]", json!([1, -2]), "[i32]", "[i32]").unwrap()[0], json!([-2, 1]));
    assert_eq!(py("y = x.upper() + '→'", json!("abc"), "str", "str").unwrap()[0], json!("ABC→"));
    assert_eq!(py("y = [x, 'b']", json!("a"), "str", "[str]").unwrap()[0], json!(["a", "b"]));
    assert_eq!(py("y = [[1, 2], [3, x]]", json!(4), "dbl", "[[dbl]]").unwrap()[0], json!([[1.0, 2.0], [3.0, 4.0]]));
    assert_eq!(py("y = x > 1", json!(4), "dbl", "bool").unwrap()[0], json!(true));
    assert_eq!(py("y = float('nan')", json!(4), "dbl", "dbl").unwrap()[0], json!("NaN"));
    assert_eq!(py("y = 2.5", json!(4), "dbl", "i32").unwrap()[0], json!(2.0));
    assert_eq!(py("y = sum(x)", json!((0..200_000).collect::<Vec<i32>>()), "[dbl]", "dbl").unwrap()[0], json!(19999900000.0));
}

#[test]
fn mistakes_in_python_are_told() {
    if !there() { return }
    let bad = |code: &str, y: &str| py(code, json!(1), "dbl", y).unwrap_err();
    assert!(bad("a = 1\ny = zz", "dbl").contains("Line 2: NameError"));
    assert!(bad("y = (1", "dbl").contains("Line 1: SyntaxError"));
    assert!(bad("z = 1", "dbl").contains("gives “y” no value"));
    assert!(bad("y = 'text'", "dbl").contains("should be a number, not str"));
    assert!(bad("y = 5", "[dbl]").contains("should be a list, not int"));
    assert!(bad("y = ['a']", "[dbl]").contains("list of numbers"));
    assert!(bad("exit()", "dbl").contains("exit()") || bad("import sys; sys.exit()", "dbl").contains("exit()"));
    assert!(bad("import os; os._exit(3)", "dbl").contains("ended by itself"));
}

#[test]
fn it_remembers_and_can_be_stopped() {
    if !there() { return }
    // In a loop of five turns the text counts its own turns.
    let mut p = vec![node("n", "num_const", json!({"rep": "i32", "value": 5}), json!({})), node("l", "for", json!({}), json!({})), node("p", "python_node", json!({"code": "try: k += 1\nexcept NameError: k = 1", "ins": [], "outs": ["k"], "types": ["i32"]}), json!({})), node("y", "num_indicator", json!({"rep": "i32"}), json!({}))];
    p[2]["parent"] = json!("l");
    p[3]["parent"] = json!("l");
    let mut w = wire("p.out 0", "y.value");
    w["parent"] = json!("l");
    assert_eq!(run(p, vec![wire("n.value", "l.N"), w], None).unwrap()["y"], json!(5.0));
    let from = Instant::now();
    run(vec![node("p", "python_node", json!({"code": "while True: pass", "ins": [], "outs": [], "types": []}), json!({}))], vec![], Some(1500)).unwrap();
    assert!(from.elapsed().as_secs() < 8);
}

fn exec(command: &str, more: Json, stop: Option<u64>) -> Result<Json, String> {
    let mut inputs = json!({"command": command});
    inputs.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    let v = run(vec![node("e", "sys_exec", json!({}), inputs), node("o", "str_indicator", json!({}), json!({})), node("b", "str_indicator", json!({}), json!({})), node("c", "num_indicator", json!({"rep": "i32"}), json!({}))],
        vec![wire("e.output", "o.value"), wire("e.error output", "b.value"), wire("e.return code", "c.value")], stop)?;
    Ok(json!([v["o"], v["b"], v["c"]]))
}

#[test]
fn commands() {
    assert_eq!(exec("echo hello", json!({}), None).unwrap(), json!(["hello\n", "", 0.0]));
    assert_eq!(exec("exit 3", json!({}), None).unwrap()[2], json!(3.0));
    assert!(exec("", json!({}), None).unwrap_err().contains("no command"));
    // On Windows a whole path begins with a drive.
    let nowhere = if cfg!(windows) { "C:\\no\\such\\folder" } else { "/no/such/folder" };
    let e = exec("echo a", json!({"folder": nowhere}), None).unwrap_err();
    assert!(e.contains("no folder"), "{e}");
    // Windows' own sort takes four bytes for two letters of UTF-16, so another command there.
    let pick = if cfg!(windows) { "findstr b" } else { "grep b" };
    assert_eq!(exec(pick, json!({"standard input": "a\nbb\nc\n"}), None).unwrap()[0], json!("bb\n"));
    let from = Instant::now();
    let long = if cfg!(windows) { "ping -n 30 127.0.0.1" } else { "sleep 30; echo x" };
    exec(long, json!({}), Some(300)).unwrap();
    assert_eq!(exec(long, json!({"wait": false}), None).unwrap(), json!(["", "", 0.0]));
    assert!(from.elapsed().as_secs() < 10);
    if cfg!(unix) {
        assert_eq!(exec("echo oops >&2; echo \"a b\"", json!({}), None).unwrap(), json!(["a b\n", "oops\n", 0.0]));
        assert_eq!(exec("(sleep 20 &) ; echo done", json!({}), None).unwrap()[0], json!("done\n"), "what still holds the output is not waited for");
        assert!(from.elapsed().as_secs() < 12);
    } else {
        assert_eq!(exec("echo \"a b\"", json!({}), None).unwrap()[0], json!("\"a b\"\n"));
    }
}
