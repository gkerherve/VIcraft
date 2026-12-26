use std::fmt;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub enum Type {
    Dbl,
    I32,
    Bool,
    Str,
    Err,
    Serial,
    Board,
    Arr(Box<Type>),
    Cluster(Vec<Type>),
}

impl Type {
    pub fn arr(self) -> Type {
        Type::Arr(Box::new(self))
    }
    pub fn item(&self) -> Option<&Type> {
        if let Type::Arr(t) = self { Some(t) } else { None }
    }
    /// What is in the array, however many dimensions it has.
    pub fn leaf(&self) -> &Type {
        self.item().map_or(self, |t| t.leaf())
    }
    pub fn is_num(&self) -> bool {
        matches!(self.leaf(), Type::Dbl | Type::I32)
    }
    /// The same shape around another element.
    pub fn reshaped(&self, leaf: Type) -> Type {
        self.item().map_or(leaf.clone(), |t| t.reshaped(leaf).arr())
    }
    pub fn parse(s: &str) -> Option<Type> {
        Some(match s {
            "dbl" => Type::Dbl,
            "i32" => Type::I32,
            "bool" => Type::Bool,
            "str" => Type::Str,
            "err" => Type::Err,
            "serial" => Type::Serial,
            "board" => Type::Board,
            _ if s.starts_with('{') => {
                let (s, mut deep, mut from, mut parts) = (s.strip_prefix('{')?.strip_suffix('}')?, 0, 0, vec![]);
                for (k, c) in s.char_indices().chain([(s.len(), ',')]) {
                    match c {
                        '{' | '[' => deep += 1,
                        '}' | ']' => deep -= 1,
                        ',' if deep == 0 => {
                            parts.push(Type::parse(&s[from..k])?);
                            from = k + 1;
                        }
                        _ => {}
                    }
                }
                Type::Cluster(parts)
            }
            _ => Type::parse(s.strip_prefix('[')?.strip_suffix(']')?)?.arr(),
        })
    }
    pub fn blank(&self) -> Value {
        match self {
            Type::Dbl => Value::Num(0.0),
            Type::I32 => Value::Int(0),
            Type::Bool => Value::Bool(false),
            Type::Str => Value::text(""),
            Type::Err => Value::Err(None),
            Type::Serial | Type::Board => Value::Empty,
            Type::Arr(t) => Value::array(t, vec![]),
            Type::Cluster(t) => Value::Group(Arc::new(t.iter().map(|t| t.blank()).collect())),
        }
    }
    pub fn plain(&self) -> String {
        match self {
            Type::Dbl => "a number (DBL)".into(),
            Type::I32 => "an integer (I32)".into(),
            Type::Bool => "a Boolean".into(),
            Type::Str => "a string".into(),
            Type::Err => "an error".into(),
            Type::Serial => "a serial port".into(),
            Type::Board => "an Arduino".into(),
            Type::Arr(t) if t.item().is_some() => "a 2D array".into(),
            Type::Arr(t) => format!("an array of {}s", t.plain().split_once(' ').map_or("item", |s| s.1.split(" (").next().unwrap())),
            Type::Cluster(_) => "a cluster".into(),
        }
    }
}

/// The short names the editor picks a wire's colour by.
impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Type::Dbl => f.write_str("dbl"),
            Type::I32 => f.write_str("i32"),
            Type::Bool => f.write_str("bool"),
            Type::Str => f.write_str("str"),
            Type::Err => f.write_str("err"),
            Type::Serial => f.write_str("serial"),
            Type::Board => f.write_str("board"),
            Type::Arr(t) => write!(f, "[{t}]"),
            Type::Cluster(t) => {
                f.write_str("{")?;
                for (k, t) in t.iter().enumerate() {
                    write!(f, "{}{t}", if k > 0 { "," } else { "" })?;
                }
                f.write_str("}")
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    pub node: u32,
    pub message: String,
}

/// What a wire carries. Arrays are shared, not copied, until one is changed.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Num(f64),
    Int(i32),
    Bool(bool),
    /// Bytes are kept as the characters U+0000 to U+00FF.
    Str(Arc<String>),
    Err(Option<Arc<Fault>>),
    Dev(u32),
    Nums(Arc<Vec<f64>>),
    Ints(Arc<Vec<i32>>),
    List(Arc<Vec<Value>>),
    Group(Arc<Vec<Value>>),
    Empty,
}

impl Value {
    pub fn text(s: impl Into<String>) -> Value {
        Value::Str(Arc::new(s.into()))
    }
    pub fn nums(v: Vec<f64>) -> Value {
        Value::Nums(Arc::new(v))
    }
    /// An array of `t`s.
    pub fn array(t: &Type, items: Vec<Value>) -> Value {
        match t {
            Type::Dbl => Value::nums(items.iter().map(|v| v.num()).collect()),
            Type::I32 => Value::Ints(Arc::new(items.iter().map(|v| v.int()).collect())),
            _ => Value::List(Arc::new(items)),
        }
    }
    #[inline]
    pub fn num(&self) -> f64 {
        match self {
            Value::Num(v) => *v,
            Value::Int(v) => *v as f64,
            _ => f64::NAN,
        }
    }
    /// Halves go to the even neighbour, as in LabVIEW.
    #[inline]
    pub fn int(&self) -> i32 {
        match self {
            Value::Int(v) => *v,
            Value::Num(v) => v.round_ties_even() as i32,
            _ => 0,
        }
    }
    #[inline]
    pub fn flag(&self) -> bool {
        matches!(self, Value::Bool(true))
    }
    pub fn str(&self) -> &str {
        if let Value::Str(s) = self { s } else { "" }
    }
    pub fn len(&self) -> usize {
        match self {
            Value::Nums(v) => v.len(),
            Value::Ints(v) => v.len(),
            Value::List(v) | Value::Group(v) => v.len(),
            _ => 0,
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn is_array(&self) -> bool {
        matches!(self, Value::Nums(_) | Value::Ints(_) | Value::List(_))
    }
    pub fn item(&self, k: usize) -> Option<Value> {
        match self {
            Value::Nums(v) => v.get(k).map(|v| Value::Num(*v)),
            Value::Ints(v) => v.get(k).map(|v| Value::Int(*v)),
            Value::List(v) | Value::Group(v) => v.get(k).cloned(),
            _ => None,
        }
    }
    pub fn items(&self) -> Vec<Value> {
        (0..self.len()).filter_map(|k| self.item(k)).collect()
    }
    /// The numbers of a 1D array.
    pub fn floats(&self) -> std::borrow::Cow<'_, [f64]> {
        match self {
            Value::Nums(v) => v.as_slice().into(),
            _ => (0..self.len()).map(|k| self.item(k).unwrap().num()).collect::<Vec<_>>().into(),
        }
    }
    pub fn to_dbl(&self) -> Value {
        match self {
            Value::Int(v) => Value::Num(*v as f64),
            Value::Ints(v) => Value::nums(v.iter().map(|v| *v as f64).collect()),
            Value::List(v) => Value::List(Arc::new(v.iter().map(|v| v.to_dbl()).collect())),
            v => v.clone(),
        }
    }
    pub fn to_i32(&self) -> Value {
        match self {
            Value::Num(_) => Value::Int(self.int()),
            Value::Nums(v) => Value::Ints(Arc::new(v.iter().map(|v| Value::Num(*v).int()).collect())),
            Value::List(v) => Value::List(Arc::new(v.iter().map(|v| v.to_i32()).collect())),
            v => v.clone(),
        }
    }
    pub fn from_json(t: &Type, v: &serde_json::Value) -> Value {
        match t {
            Type::Dbl => Value::Num(v.as_f64().unwrap_or(0.0)),
            Type::I32 => Value::Num(v.as_f64().unwrap_or(0.0)).to_i32(),
            Type::Bool => Value::Bool(v.as_bool().unwrap_or(false)),
            Type::Str => Value::text(v.as_str().unwrap_or("")),
            Type::Arr(t) => Value::array(t, v.as_array().into_iter().flatten().map(|v| Value::from_json(t, v)).collect()),
            t => t.blank(),
        }
    }
    /// For showing: long arrays are cut.
    pub fn to_json(&self) -> serde_json::Value {
        use serde_json::json;
        match self {
            Value::Num(v) if v.is_finite() => json!(v),
            Value::Num(v) => json!(if v.is_nan() { "NaN" } else if *v > 0.0 { "Inf" } else { "-Inf" }),
            Value::Int(v) => json!(v),
            Value::Bool(v) => json!(v),
            Value::Str(v) => json!(v.as_str()),
            Value::Err(None) => json!("no error"),
            Value::Err(Some(e)) => json!(e.message),
            Value::Dev(k) => json!(format!("connection {}", k + 1)),
            Value::Empty => json!("not a connection"),
            v => json!((0..v.len().min(200)).map(|k| v.item(k).unwrap().to_json()).collect::<Vec<_>>()),
        }
    }
}
