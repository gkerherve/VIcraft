//! cargo run --release --example speed — turns per second of a bare loop.
use labcraft_engine::{compile::compile, run::Run};
use serde_json::json;
fn main() {
    let turns = 50_000_000;
    let w = |parent: Option<&str>, a: &str, p: &str, b: &str, q: &str| json!({"id": format!("{a}{p}{b}{q}"), "parent": parent, "from": {"node": a, "port": p}, "to": {"node": b, "port": q}});
    let i = Some("f");
    let p = json!({
        "nodes": [{"id":"n","kind":"num_const","props":{"value": turns, "rep":"i32"}}, {"id":"z","kind":"num_const","props":{"value": 1.0}},
            {"id":"f","kind":"for","tunnels":[{"id":"s","kind":"shift"}]},
            {"id":"m","kind":"mul","parent":"f"},{"id":"a","kind":"add","parent":"f"},{"id":"k","kind":"num_const","parent":"f","props":{"value":0.5}},{"id":"o","kind":"num_indicator"}],
        "wires": [w(None,"n","value","f","N"), w(None,"z","value","f","s:init"), w(i,"f","s:get","m","x"), w(i,"k","value","m","y"),
            w(i,"m","x×y","a","x"), w(i,"k","value","a","y"), w(i,"a","x+y","f","s:put"), w(None,"f","s:out","o","value")]});
    let c = compile(&serde_json::from_value(p).unwrap()).unwrap();
    let t = std::time::Instant::now();
    let (run, h) = Run::start(c, 0);
    h.join().unwrap();
    let s = t.elapsed().as_secs_f64();
    println!("{:.0} million turns/s, {:.1} ns a turn; result {}", turns as f64 / s / 1e6, s * 1e9 / turns as f64, run.panel.num(0));
}
