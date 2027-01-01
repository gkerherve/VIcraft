//! Clusters by name, clusters as arrays, and JSON. What a block has to know of
//! its wires' types comes as one more input, last, from `hidden`.
use crate::maths::Rule::{self, Do};
use crate::model::Node;
use crate::value::*;
use serde_json::{Map, Value as Json, json};
use std::cmp::Ordering;
use std::sync::Arc;

pub const ALL: &[(&str, Rule)] = &[
    ("bundle_name", Do(|x| {
        let mut v = x[0].items();
        for (k, at) in x[x.len() - 1].items().iter().enumerate() {
            v[at.int() as usize] = x[k + 1].clone();
        }
        Ok(vec![Value::Group(Arc::new(v))])
    })),
    ("unbundle_name", Do(|x| Ok(x[1].items().iter().map(|k| x[0].item(k.int() as usize).unwrap_or(Value::Empty)).collect()))),
    ("cluster_to_array", Do(|x| {
        let v = x[0].items();
        let like = if v.iter().any(|v| matches!(v, Value::Num(_))) { Type::Dbl } else if matches!(v.first(), Some(Value::Int(_))) { Type::I32 } else { Type::Str };
        Ok(vec![Value::array(&like, v)])
    })),
    // What the array does not have stays blank.
    ("array_to_cluster", Do(|x| Ok(vec![Value::Group(Arc::new(x[1].items().into_iter().enumerate().map(|(k, blank)| x[0].item(k).unwrap_or(blank)).collect()))]))),
    ("cluster_array", Do(|x| Ok(vec![Value::List(Arc::new(x.iter().map(|v| Value::Group(Arc::new(vec![(*v).clone()]))).collect()))]))),
    ("index_bundle", Do(|x| {
        let n = x.iter().map(|v| v.len()).min().unwrap_or(0);
        Ok(vec![Value::List(Arc::new((0..n).map(|k| Value::Group(Arc::new(x.iter().map(|v| v.item(k).unwrap()).collect()))).collect()))])
    })),
    ("sort_clusters", Do(|x| {
        let (v, k) = (x[0].items(), x[1].int().max(0) as usize);
        let key = |v: &Value| if matches!(v, Value::Group(_)) { v.item(k).unwrap_or(Value::Empty) } else { v.clone() };
        let mut order: Vec<usize> = (0..v.len()).collect();
        order.sort_by(|&a, &b| compare(&key(&v[a]), &key(&v[b])));
        if x[2].flag() {
            order.reverse();
        }
        let like = match v.first() { Some(Value::Num(_)) => Type::Dbl, Some(Value::Int(_)) => Type::I32, _ => Type::Str };
        Ok(vec![Value::array(&like, order.iter().map(|&k| v[k].clone()).collect()), Value::Ints(Arc::new(order.iter().map(|&k| k as i32).collect()))])
    })),
    ("same", Do(|x| Ok(vec![Value::Bool(x[0] == x[1])]))),
    ("json_write", Do(|x| {
        let v = to_json(&Type::parse(x[2].str()).ok_or("This type cannot be written.")?, x[0]);
        Ok(vec![Value::text(if x[1].flag() { serde_json::to_string_pretty(&v) } else { serde_json::to_string(&v) }.map_err(|e| e.to_string())?)])
    })),
    ("json_read", Do(|x| {
        let v: Json = serde_json::from_str(x[0].str()).map_err(|e| format!("This is not JSON: {e}."))?;
        Ok(vec![from_json(&Type::parse(x[2].str()).ok_or("This type cannot be read.")?, &v, x[1])])
    })),
    ("json_get", Do(|x| {
        let v: Json = serde_json::from_str(x[0].str()).map_err(|e| format!("This is not JSON: {e}."))?;
        let found = pick(&v, x[1].str());
        let text = found.map_or(String::new(), |v| v.as_str().map_or_else(|| v.to_string(), str::to_string));
        Ok(vec![Value::text(text), Value::Num(found.and_then(|v| v.as_f64()).unwrap_or(f64::NAN)), Value::Bool(found.is_some())])
    })),
];

fn compare(a: &Value, b: &Value) -> Ordering {
    match (a, b) {
        (Value::Str(a), Value::Str(b)) => a.cmp(b),
        (Value::Bool(a), Value::Bool(b)) => a.cmp(b),
        _ => a.num().total_cmp(&b.num()),
    }
}

/// "sensor.values[2]" or "sensor.values.2".
fn pick<'v>(v: &'v Json, path: &str) -> Option<&'v Json> {
    path.split(['.', '[', ']']).filter(|p| !p.is_empty()).try_fold(v, |v, p| match v {
        Json::Array(a) => a.get(p.trim().parse::<usize>().ok()?),
        v => v.get(p),
    })
}

/// All of it, with the names of clusters.
pub fn to_json(t: &Type, v: &Value) -> Json {
    match (t, v) {
        (Type::Cluster(p), v) => Json::Object(p.iter().enumerate().map(|(k, t)| (p.name(k), v.item(k).map_or(Json::Null, |v| to_json(t, &v)))).collect::<Map<_, _>>()),
        (Type::Arr(t), v) => Json::Array(v.items().iter().map(|v| to_json(t, v)).collect()),
        (Type::Err, Value::Err(e)) => e.as_ref().map_or(Json::Null, |e| json!(e.message)),
        (_, Value::Num(v)) => json!(v), // null, if it is not a number
        (_, Value::Int(v)) => json!(v),
        (_, Value::Bool(v)) => json!(v),
        (_, Value::Str(v)) => json!(v.as_str()),
        _ => Json::Null,
    }
}

/// What is missing, or of another kind, stays as in `like`.
pub fn from_json(t: &Type, v: &Json, like: &Value) -> Value {
    match (t, v) {
        (Type::Cluster(p), v) => Value::Group(Arc::new(p.iter().enumerate().map(|(k, t)| {
            let old = like.item(k).unwrap_or_else(|| t.blank());
            v.get(p.name(k)).or_else(|| v.get(k)).map_or(old.clone(), |v| from_json(t, v, &old))
        }).collect())),
        (Type::Arr(t), Json::Array(a)) => Value::array(t, a.iter().map(|v| from_json(t, v, &t.blank())).collect()),
        (Type::Dbl, Json::Null) => Value::Num(f64::NAN),
        (Type::Dbl | Type::I32, Json::Number(_)) | (Type::Bool, Json::Bool(_)) | (Type::Str, Json::String(_)) => Value::from_json(t, v),
        (Type::Str, v @ (Json::Number(_) | Json::Bool(_))) => Value::text(v.to_string()),
        _ => like.clone(),
    }
}

/// The names of the elements a by-name block takes.
pub fn chosen(n: &Node) -> Vec<String> {
    n.props.get("names").and_then(|v| v.as_array()).into_iter().flatten().take(64).map(|v| v.as_str().unwrap_or("").to_string()).collect()
}

/// The last input of some blocks, which nobody wires. `at` tells the type at an input.
pub fn hidden<'t>(n: &Node, at: impl Fn(&str) -> Option<&'t Type>) -> Result<Option<Value>, String> {
    Ok(Some(match n.kind.as_str() {
        "bundle_name" | "unbundle_name" => {
            let Some(Type::Cluster(p)) = at("cluster") else { return Ok(Some(Value::Ints(Arc::new(vec![])))) };
            let places = chosen(n).iter().map(|name| {
                p.find(name).map(|k| k as i32).ok_or_else(|| if name.is_empty() { "Right-click this block and choose an element of the cluster.".to_string() } else { format!("The cluster has no element “{name}”. It has: {}.", p.shown().join(", ")) })
            }).collect::<Result<Vec<_>, _>>()?;
            Value::Ints(Arc::new(places))
        }
        "array_to_cluster" => at("array").and_then(|t| t.item()).map_or(Value::Empty, |t| Value::Group(Arc::new(vec![t.blank(); n.num("n", 2.0).clamp(1.0, 256.0) as usize]))),
        "variant_make" | "variant_note" => Value::text(at("value").map_or(String::new(), |t| t.to_string())),
        "variant_data" => Value::text(at("type").map_or(String::new(), |t| t.to_string())),
        "variant_note_get" => Value::text(at("default value").map_or(String::new(), |t| t.to_string())),
        "json_write" => Value::text(at("value").map_or(String::new(), |t| t.to_string())),
        "dlg_values" => Value::text(at("values").map_or(String::new(), |t| t.to_string())),
        "json_read" => Value::text(at("type and defaults").map_or(String::new(), |t| t.to_string())),
        _ => return Ok(None),
    }))
}
