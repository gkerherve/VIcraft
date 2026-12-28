//! A plot put together block by block, as LabVIEW's plotting toolkits do: New
//! Plot, then lines, titles and limits, and at last an XY graph that shows it.
//! On its wire the plot is a text: the curves as the graph wants them, and how
//! it is to look.
use crate::maths::Rule::{self, Do};
use crate::value::Value;
use serde_json::{Value as Json, json};

fn plot(v: &Value) -> Json {
    serde_json::from_str::<Json>(v.str()).ok().filter(|p| p["xy"].is_array() && p["plot"].is_object()).unwrap_or_else(|| json!({ "xy": [], "plot": {} }))
}
fn done(p: Json) -> Result<Vec<Value>, String> { Ok(vec![Value::text(p.to_string())]) }
/// Sets one thing of its look.
fn with(x: &[&Value], name: &str, v: Json) -> Result<Vec<Value>, String> {
    let mut p = plot(x[0]);
    p["plot"][name] = v;
    done(p)
}
fn number(v: &Value) -> Json { let v = v.num(); if v.is_finite() { json!(v) } else { Json::Null } }

pub const ALL: &[(&str, Rule)] = &[
    ("plot_new", Do(|_| done(json!({ "xy": [], "plot": {} })))),
    ("plot_line", Do(|x| {
        let mut p = plot(x[0]);
        let (a, b) = (x[1].floats(), x[2].floats());
        let n = a.len().min(b.len());
        let nums = |v: &[f64]| v[..n].iter().map(|v| if v.is_finite() { json!(v) } else { Json::Null }).collect::<Vec<_>>();
        p["xy"].as_array_mut().unwrap().push(json!([nums(&a), nums(&b)]));
        let names = p["plot"]["names"].as_array().cloned().unwrap_or_default();
        p["plot"]["names"] = json!([names, vec![json!(x[3].str())]].concat());
        done(p)
    })),
    ("plot_xlabel", Do(|x| with(x, "xlabel", json!(x[1].str())))),
    ("plot_ylabel", Do(|x| with(x, "ylabel", json!(x[1].str())))),
    ("plot_title", Do(|x| with(x, "title", json!(x[1].str())))),
    ("plot_limits", Do(|x| {
        let mut p = plot(x[0]);
        // Two limits that are the same leave the axis to fit itself.
        for (names, v) in [["xmin", "xmax"], ["ymin", "ymax"]].iter().zip(x[1..].chunks(2)) {
            let same = v[0].num() == v[1].num();
            for (name, v) in names.iter().zip(v) { p["plot"][*name] = if same { Json::Null } else { number(v) } }
        }
        done(p)
    })),
    ("plot_text", Do(|x| {
        let mut p = plot(x[0]);
        let mut all = p["plot"]["texts"].as_array().cloned().unwrap_or_default();
        all.push(json!([x[1].str(), number(x[2]), number(x[3]), x[4].flag()]));
        p["plot"]["texts"] = json!(all);
        done(p)
    })),
];
