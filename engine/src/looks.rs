//! Property Nodes: what a program can change of the look of its own front
//! panel while it runs. The front end draws it; here it is only kept.
use crate::model::Node;
use crate::panel::Draw;
use crate::compile::Graph;
use crate::value::{Type, Value};
use std::sync::OnceLock;

/// Name, type and title of each, also read by the front end.
pub fn all() -> &'static [(String, Type)] {
    static ALL: OnceLock<Vec<(String, Type)>> = OnceLock::new();
    ALL.get_or_init(|| {
        let v: Vec<[String; 3]> = serde_json::from_str(include_str!("../looks.json")).unwrap();
        v.into_iter().map(|[name, ty, _]| (name, Type::parse(&ty).unwrap())).collect()
    })
}
pub fn type_of(n: &Node) -> Option<Type> {
    let p = n.text("prop");
    all().iter().find(|q| q.0 == p).map(|q| q.1.clone())
}
/// Between the one it belongs to and its name.
pub const MARK: char = '\u{1f}';
pub fn key(n: &Node) -> String {
    format!("{}{MARK}{}", n.text("of"), n.text("prop"))
}
/// What is only read is not sent to the panel.
pub fn draw(g: &Graph, n: &Node) -> Draw {
    if g.nodes.iter().any(|q| q.kind == "prop_set" && key(q) == key(n)) { Draw::Look } else { Draw::Unseen }
}

/// What it is before the program changes it.
pub fn start(of: &Node, prop: &str) -> Value {
    let words = |s: &str| Value::array(&Type::Str, s.split(',').map(|t| Value::text(t.trim().to_string())).filter(|t| !t.str().is_empty()).collect());
    match prop {
        "visible" => Value::Bool(true),
        "region" => Value::from_json(&Type::Dbl.arr(), of.props.get("region").unwrap_or(&serde_json::Value::Null)),
        "blink" => Value::Bool(false),
        "disabled" => Value::Int(0),
        "colour" => Value::Int(i32::from_str_radix(of.text("tone").trim_start_matches('#'), 16).unwrap_or(0)),
        "label" => Value::text(of.label.clone()),
        "texts" => { let t = of.text("text"); Value::array(&Type::Str, vec![Value::text(t.to_string()), Value::text(t.to_string())]) }
        "items" | "names" => words(of.text(prop)),
        "min" | "xmin" => Value::Num(of.num(prop, 0.0)),
        "max" | "xmax" => Value::Num(of.num(prop, 10.0)),
        _ => Value::text(of.text(prop).to_string()),
    }
}
