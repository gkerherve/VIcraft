//! Maps, sets and variants.
use crate::maths::Rule::{self, Do};
use crate::value::*;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// A value by which a map finds another: all values have an order among them.
#[derive(Clone, Debug)]
pub struct Key(pub Value);
impl PartialEq for Key { fn eq(&self, o: &Key) -> bool { self.cmp(o) == Ordering::Equal } }
impl Eq for Key {}
impl PartialOrd for Key { fn partial_cmp(&self, o: &Key) -> Option<Ordering> { Some(self.cmp(o)) } }
impl Ord for Key {
    fn cmp(&self, o: &Key) -> Ordering {
        // −0 is 0, and there is one NaN, after all others.
        let num = |a: f64, b: f64| match (a.is_nan(), b.is_nan()) { (false, false) => a.partial_cmp(&b).unwrap(), (a, b) => a.cmp(&b) };
        fn rank(v: &Value) -> u8 {
            match v { Value::Bool(_) => 0, Value::Int(_) | Value::Num(_) => 1, Value::Cpx(..) => 2, Value::Str(_) => 3, Value::Nums(_) | Value::Ints(_) | Value::List(_) => 4, Value::Group(_) => 5, Value::Map(_) => 6, Value::Set(_) => 7, Value::Var(_) => 8, _ => 9 }
        }
        match (&self.0, &o.0) {
            (Value::Str(a), Value::Str(b)) => a.cmp(b),
            (Value::Bool(a), Value::Bool(b)) => a.cmp(b),
            (Value::Int(a), Value::Int(b)) => a.cmp(b),
            (Value::Cpx(a, b), Value::Cpx(c, d)) => num(*a, *c).then(num(*b, *d)),
            (Value::Map(a), Value::Map(b)) => a.iter().map(|(k, v)| (k.clone(), Key(v.clone()))).cmp(b.iter().map(|(k, v)| (k.clone(), Key(v.clone())))),
            (Value::Set(a), Value::Set(b)) => a.cmp(b),
            (Value::Var(a), Value::Var(b)) => Key(a.value.clone()).cmp(&Key(b.value.clone())),
            (a, b) => rank(a).cmp(&rank(b)).then_with(|| match rank(a) {
                1 => num(a.num(), b.num()),
                4 | 5 => a.items().into_iter().map(Key).cmp(b.items().into_iter().map(Key)),
                _ => Ordering::Equal,
            }),
        }
    }
}

/// Anything, with what it is, and things of their own names hung on it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Variant {
    /// As `Type` writes it; empty: there is nothing in it.
    pub ty: String,
    pub value: Value,
    pub notes: BTreeMap<String, Value>,
}
pub fn variant(ty: &str, value: &Value) -> Value {
    if matches!(value, Value::Var(_)) { return value.clone() }
    Value::Var(Arc::new(Variant { ty: ty.into(), value: value.clone(), notes: BTreeMap::new() }))
}
/// The value as this type, where it can be that.
fn taken(v: &Variant, want: &str) -> Option<Value> {
    let (have, want) = (Type::parse(&v.ty)?, Type::parse(want)?);
    let alike = have.reshaped(Type::Dbl) == want.reshaped(Type::Dbl);
    match want.leaf() {
        _ if have == want => Some(v.value.clone()),
        Type::Var if want == Type::Var => Some(Value::Var(Arc::new(v.clone()))),
        Type::Dbl if alike && have.is_num() => Some(v.value.to_dbl()),
        Type::I32 if alike && have.is_num() => Some(v.value.to_i32()),
        Type::Cpx if alike && have.is_num() => Some(v.value.to_cpx()),
        _ => None,
    }
}

/// For the front panel.
pub fn shown(v: &Value) -> String {
    const MOST: usize = 200;
    let one = |v: &Value| match v {
        Value::Str(s) => s.to_string(),
        Value::Map(_) | Value::Set(_) | Value::Var(_) => shown(v).replace('\n', "; "),
        v => match v.to_json() { serde_json::Value::String(s) => s, j => j.to_string() },
    };
    let cut = |n: usize, mut l: Vec<String>| { if n > MOST { l.push(format!("… {} more", n - MOST)) } l.join("\n") };
    match v {
        Value::Map(m) if m.is_empty() => "an empty map".into(),
        Value::Set(s) if s.is_empty() => "an empty set".into(),
        Value::Map(m) => cut(m.len(), m.iter().take(MOST).map(|(k, v)| format!("{} → {}", one(&k.0), one(v))).collect()),
        Value::Set(s) => cut(s.len(), s.iter().take(MOST).map(|k| one(&k.0)).collect()),
        Value::Var(v) if v.ty.is_empty() => "an empty variant".into(),
        Value::Var(v) => std::iter::once(format!("{} ({})", one(&v.value), Type::parse(&v.ty).map_or("?".into(), |t| t.plain()))).chain(v.notes.iter().map(|(k, v)| format!("“{k}”: {}", one(v)))).collect::<Vec<_>>().join("\n"),
        v => one(v),
    }
}

type Pairs = BTreeMap<Key, Value>;
type Keys = BTreeSet<Key>;
fn map(v: &Value) -> Pairs { if let Value::Map(m) = v { (**m).clone() } else { Pairs::new() } }
fn set(v: &Value) -> Keys { if let Value::Set(s) = v { (**s).clone() } else { Keys::new() } }
fn pairs(m: Pairs) -> Value { Value::Map(Arc::new(m)) }
fn keys(s: Keys) -> Value { Value::Set(Arc::new(s)) }
fn yes(v: bool) -> Value { Value::Bool(v) }
fn size(n: usize) -> Value { Value::Int(n as i32) }
fn array(v: Vec<Value>) -> Value {
    match v.first() { Some(Value::Num(_)) => Value::array(&Type::Dbl, v), Some(Value::Int(_)) => Value::array(&Type::I32, v), Some(_) => Value::List(Arc::new(v)), None => Value::Empty }
}
fn var(v: &Value) -> Variant { if let Value::Var(v) = v { (**v).clone() } else { Variant::default() } }

pub const ALL: &[(&str, Rule)] = &[
    ("map_new", Do(|_| Ok(vec![pairs(Pairs::new())]))),
    ("map_build", Do(|x| Ok(vec![pairs(x[0].items().into_iter().map(Key).zip(x[1].items()).collect())]))),
    ("map_get", Do(|x| { let found = if let Value::Map(m) = x[0] { m.get(&Key(x[1].clone())).cloned() } else { None }; Ok(vec![found.clone().unwrap_or_else(|| x[2].clone()), yes(found.is_some())]) })),
    ("map_size", Do(|x| Ok(vec![size(if let Value::Map(m) = x[0] { m.len() } else { 0 })]))),
    ("map_arrays", Do(|x| { let m = map(x[0]); let (k, v): (Vec<_>, Vec<_>) = m.into_iter().map(|(k, v)| (k.0, v)).unzip(); Ok(vec![array(k), array(v)]) })),
    ("map_ends", Do(|x| { let m = map(x[0]); let at = |p: Option<(&Key, &Value)>| p.map_or(Value::Empty, |p| p.0.0.clone()); Ok(vec![at(m.first_key_value()), at(m.last_key_value()), yes(m.is_empty())]) })),
    ("map_join", Do(|x| { let mut m = map(x[0]); m.extend(map(x[1])); Ok(vec![pairs(m)]) })),
    ("set_new", Do(|_| Ok(vec![keys(Keys::new())]))),
    ("set_build", Do(|x| Ok(vec![keys(x[0].items().into_iter().map(Key).collect())]))),
    ("set_has", Do(|x| Ok(vec![yes(matches!(x[0], Value::Set(s) if s.contains(&Key(x[1].clone()))))]))),
    ("set_size", Do(|x| Ok(vec![size(if let Value::Set(s) = x[0] { s.len() } else { 0 })]))),
    ("set_array", Do(|x| Ok(vec![array(set(x[0]).into_iter().map(|k| k.0).collect())]))),
    ("set_ends", Do(|x| { let s = set(x[0]); let at = |p: Option<&Key>| p.map_or(Value::Empty, |p| p.0.clone()); Ok(vec![at(s.first()), at(s.last()), yes(s.is_empty())]) })),
    ("set_union", Do(|x| Ok(vec![keys(&set(x[0]) | &set(x[1]))]))),
    ("set_both", Do(|x| Ok(vec![keys(&set(x[0]) & &set(x[1]))]))),
    ("set_without", Do(|x| Ok(vec![keys(&set(x[0]) - &set(x[1]))]))),
    ("set_either", Do(|x| Ok(vec![keys(&set(x[0]) ^ &set(x[1]))]))),
    ("set_within", Do(|x| Ok(vec![yes(set(x[0]).is_subset(&set(x[1])))]))),
    // The last input is what the other one is: see `clusters::hidden`.
    ("variant_make", Do(|x| Ok(vec![variant(x[1].str(), x[0])]))),
    ("variant_data", Do(|x| { let v = taken(&var(x[0]), x[2].str()); Ok(vec![v.clone().unwrap_or_else(|| x[1].clone()), yes(v.is_some())]) })),
    ("variant_type", Do(|x| { let v = var(x[0]); Ok(vec![Value::text(Type::parse(&v.ty).map_or("nothing".into(), |t| t.plain())), Value::text(v.ty), yes(v.value == Value::Empty)]) })),
    ("variant_note", Do(|x| { let mut v = var(x[0]); let old = v.notes.insert(x[1].str().into(), variant(x[3].str(), x[2])); Ok(vec![Value::Var(Arc::new(v)), yes(old.is_some())]) })),
    ("variant_note_get", Do(|x| { let got = var(x[0]).notes.get(x[1].str()).and_then(|v| taken(&var(v), x[3].str())); Ok(vec![got.clone().unwrap_or_else(|| x[2].clone()), yes(got.is_some())]) })),
    ("variant_note_drop", Do(|x| { let mut v = var(x[0]); let had = if x[1].str().is_empty() { !std::mem::take(&mut v.notes).is_empty() } else { v.notes.remove(x[1].str()).is_some() }; Ok(vec![Value::Var(Arc::new(v)), yes(had)]) })),
    ("variant_notes", Do(|x| { let v = var(x[0]); let (k, n): (Vec<_>, Vec<_>) = v.notes.into_iter().map(|(k, v)| (Value::text(k), v)).unzip(); Ok(vec![Value::array(&Type::Str, k), Value::array(&Type::Var, n)]) })),
];

/// Those that change what they are given: in place where nothing else holds it,
/// so that a map that grows in a loop is not copied each time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act { MapPut, MapDrop, SetPut, SetDrop }
impl Act {
    pub fn of(kind: &str) -> Option<Act> {
        Some(match kind { "map_put" => Act::MapPut, "map_drop" => Act::MapDrop, "set_put" => Act::SetPut, "set_drop" => Act::SetDrop, _ => return None })
    }
    pub fn act(self, whole: Value, x: &[Value]) -> Vec<Value> {
        let key = Key(x[0].clone());
        match (self, whole) {
            (Act::MapPut, Value::Map(mut m)) => { let old = Arc::make_mut(&mut m).insert(key, x[1].clone()); vec![Value::Map(m), yes(old.is_some())] }
            (Act::MapDrop, Value::Map(mut m)) => { let old = if m.contains_key(&key) { Arc::make_mut(&mut m).remove(&key) } else { None }; let was = old.is_some(); vec![Value::Map(m), old.unwrap_or(Value::Empty), yes(was)] }
            (Act::SetPut, Value::Set(mut s)) => { let new = !s.contains(&key) && Arc::make_mut(&mut s).insert(key); vec![Value::Set(s), yes(!new)] }
            (Act::SetDrop, Value::Set(mut s)) => { let was = s.contains(&key) && Arc::make_mut(&mut s).remove(&key); vec![Value::Set(s), yes(was)] }
            (_, v) => vec![v],
        }
    }
}
