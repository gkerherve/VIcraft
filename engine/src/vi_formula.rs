//! What LabVIEW has no simple function for, written out for a VI as a Formula
//! Node: "Sine Wave", "Linear Fit" and so on. A Formula Node cannot make an
//! array of a length that is only known later, so new arrays come in full of
//! zeros, from Initialize Array, and go out filled.
use crate::model::{Node, spec};
use crate::value::Type;
use serde_json::{Value, json};
use std::collections::HashMap;

struct Text {
    kind: &'static str,
    /// Name in the text, and the block's input.
    ins: &'static [(&'static str, &'static str)],
    /// Arrays to be filled, and how long.
    fresh: &'static [(&'static str, &'static str)],
    outs: &'static [(&'static str, &'static str)],
    code: &'static str,
}
macro_rules! text {
    ($kind:literal, $ins:expr, $fresh:expr, $outs:expr, $code:literal) => {
        Text { kind: $kind, ins: &$ins, fresh: &$fresh, outs: &$outs, code: $code }
    };
}
const WAVE: &str = "sizeOfDim(y, 0)";
const TEXTS: &[Text] = &[
    text!("sig_sine", [("n", "samples"), ("a", "amplitude"), ("f", "frequency Hz"), ("r", "rate Hz"), ("p", "phase °")], [("y", "n")], [("y", "signal")], "for (i = 0; i < N; i++)\n  y[i] = a*sin(2*PI*f*i/r + p*PI/180);"),
    text!("sig_ramp", [("n", "samples"), ("a", "start"), ("b", "end")], [("y", "n")], [("y", "ramp")], "y[0] = a;\nfor (i = 1; i < N; i++)\n  y[i] = a + (b - a)*i/(N - 1);"),
    text!("sig_noise", [("n", "samples"), ("a", "amplitude")], [("y", "n")], [("y", "noise")], "for (i = 0; i < N; i++)\n  y[i] = a*(2*rand() - 1);"),
    text!("sig_gnoise", [("n", "samples"), ("s", "std dev")], [("y", "n")], [("y", "noise")], "for (i = 0; i < N; i++)\n  y[i] = s*sqrt(-2*ln(1 - rand()))*cos(2*PI*rand());"),
    text!("rand_uniform", [("n", "samples"), ("a", "min"), ("b", "max")], [("y", "n")], [("y", "numbers")], "for (i = 0; i < N; i++)\n  y[i] = a + (b - a)*rand();"),
    text!("rand_normal", [("n", "samples"), ("m", "mean"), ("s", "std dev")], [("y", "n")], [("y", "numbers")], "for (i = 0; i < N; i++)\n  y[i] = m + s*sqrt(-2*ln(1 - rand()))*cos(2*PI*rand());"),
    text!("rand_exp", [("n", "samples"), ("m", "mean")], [("y", "n")], [("y", "numbers")], "for (i = 0; i < N; i++)\n  y[i] = -m*ln(1 - rand());"),
    text!("range", [("a", "from"), ("b", "to"), ("s", "step")], [("y", "max(0, floor((b - a)/s + 1e-9) + 1)")], [("y", "numbers")], "for (i = 0; i < N; i++)\n  y[i] = a + i*s;"),
    text!("sig_square", [("n", "samples"), ("a", "amplitude"), ("f", "frequency Hz"), ("r", "rate Hz"), ("p", "phase °"), ("d", "duty %")], [("y", "n")], [("y", "wave")], "float64 t;\nfor (i = 0; i < N; i++) {\n  t = f*i/r + p/360;\n  t = t - floor(t);\n  y[i] = (t < d/100) ? a : -a;\n}"),
    text!("sig_triangle", [("n", "samples"), ("a", "amplitude"), ("f", "frequency Hz"), ("r", "rate Hz"), ("p", "phase °")], [("y", "n")], [("y", "wave")], "float64 t;\nfor (i = 0; i < N; i++) {\n  t = f*i/r + p/360;\n  t = t - floor(t);\n  if (t < 0.25) y[i] = 4*a*t;\n  else if (t < 0.75) y[i] = a*(2 - 4*t);\n  else y[i] = a*(4*t - 4);\n}"),
    text!("sig_sawtooth", [("n", "samples"), ("a", "amplitude"), ("f", "frequency Hz"), ("r", "rate Hz"), ("p", "phase °")], [("y", "n")], [("y", "wave")], "float64 t;\nfor (i = 0; i < N; i++) {\n  t = f*i/r + p/360 + 0.5;\n  y[i] = a*(2*(t - floor(t)) - 1);\n}"),
    text!("sig_chirp", [("n", "samples"), ("a", "amplitude"), ("b", "from Hz"), ("c", "to Hz"), ("r", "rate Hz"), ("w", "sweep")], [("y", "n")], [("y", "chirp")], "float64 t, long, q;\nlong = N/r;\nq = (w == 1 && b > 0 && c > 0 && b != c) ? ln(c/b)/long : 0;\nfor (i = 0; i < N; i++) {\n  t = i/r;\n  if (q != 0) y[i] = a*sin(2*PI*b*(exp(q*t) - 1)/q);\n  else y[i] = a*sin(2*PI*(b*t + (c - b)*t*t/(2*long)));\n}"),
    text!("sig_damped", [("n", "samples"), ("a", "amplitude"), ("f", "frequency Hz"), ("r", "rate Hz"), ("d", "decay s")], [("y", "n")], [("y", "wave")], "for (i = 0; i < N; i++)\n  y[i] = a*exp(-i/r/d)*sin(2*PI*f*i/r);"),
    text!("sig_impulse", [("n", "samples"), ("a", "amplitude"), ("k", "at")], [("y", "n")], [("y", "impulse")], "for (i = 0; i < N; i++)\n  y[i] = (i == k) ? a : 0;"),
    text!("sig_step", [("n", "samples"), ("a", "amplitude"), ("k", "at")], [("y", "n")], [("y", "step")], "for (i = 0; i < N; i++)\n  y[i] = (i >= k) ? a : 0;"),
    text!("sig_pulse", [("n", "samples"), ("a", "amplitude"), ("k", "at"), ("w", "width")], [("y", "n")], [("y", "pulse")], "for (i = 0; i < N; i++)\n  y[i] = (i >= k && i < k + w) ? a : 0;"),
    text!("sig_gauss_pulse", [("n", "samples"), ("a", "amplitude"), ("c", "center"), ("s", "sigma")], [("y", "n")], [("y", "pulse")], "for (i = 0; i < N; i++)\n  y[i] = a*exp(-0.5*(i - c)*(i - c)/(s*s));"),
    text!("sig_tones", [("n", "samples"), ("a", "amplitudes"), ("f", "frequencies Hz"), ("r", "rate Hz")], [("y", "n")], [("y", "wave")], "int32 k, m;\nm = min(sizeOfDim(a, 0), sizeOfDim(f, 0));\nfor (i = 0; i < N; i++)\n  for (k = 0; k < m; k++)\n    y[i] = y[i] + a[k]*sin(2*PI*f[k]*i/r);"),
    text!("sig_smooth", [("x", "X"), ("w", "width"), ("y", "X")], [], [("y", "smoothed")], "int32 k, a, b, half;\nhalf = floor(w/2);\nfor (i = 0; i < N; i++) {\n  a = max(0, i - half);\n  b = min(N - 1, i + half);\n  y[i] = 0;\n  for (k = a; k <= b; k++) y[i] = y[i] + x[k];\n  y[i] = y[i]/(b - a + 1);\n}"),
    text!("sig_exp_smooth", [("y", "X"), ("a", "alpha")], [], [("y", "smoothed")], "for (i = 1; i < N; i++)\n  y[i] = y[i - 1] + a*(y[i] - y[i - 1]);"),
    text!("sig_gauss_smooth", [("x", "X"), ("s", "sigma"), ("y", "X")], [], [("y", "smoothed")], "int32 k, h;\nfloat64 w, sum, all;\nh = ceil(4*s);\nall = 0;\nfor (k = -h; k <= h; k++) all = all + exp(-0.5*k*k/(s*s));\nfor (i = 0; i < N; i++) {\n  sum = 0;\n  for (k = i - h; k <= i + h; k++) {\n    w = exp(-0.5*(k - i)*(k - i)/(s*s));\n    sum = sum + w*x[min(max(k, 0), N - 1)];\n  }\n  y[i] = sum/all;\n}"),
    text!("sig_low", [("y", "X"), ("r", "rate Hz"), ("c", "cutoff Hz")], [], [("y", "filtered")], "float64 k, g, p, q, u, v, x;\nk = tan(PI*c/r);\ng = 1/(1 + sqrt(2)*k + k*k);\np = 2*(k*k - 1)*g;\nq = (1 - sqrt(2)*k + k*k)*g;\nu = 0;\nv = 0;\nfor (i = 0; i < N; i++) {\n  x = y[i];\n  y[i] = k*k*g*x + u;\n  u = 2*k*k*g*x - p*y[i] + v;\n  v = k*k*g*x - q*y[i];\n}"),
    text!("sig_high", [("y", "X"), ("r", "rate Hz"), ("c", "cutoff Hz")], [], [("y", "filtered")], "float64 k, g, p, q, u, v, x;\nk = tan(PI*c/r);\ng = 1/(1 + sqrt(2)*k + k*k);\np = 2*(k*k - 1)*g;\nq = (1 - sqrt(2)*k + k*k)*g;\nu = 0;\nv = 0;\nfor (i = 0; i < N; i++) {\n  x = y[i];\n  y[i] = g*x + u;\n  u = -2*g*x - p*y[i] + v;\n  v = g*x - q*y[i];\n}"),
    text!("sig_diff", [("x", "X"), ("d", "dt"), ("y", "X")], [], [("y", "dX/dt")], "int32 a, b;\nfor (i = 0; i < N; i++) {\n  a = max(0, i - 1);\n  b = min(N - 1, i + 1);\n  y[i] = (b > a) ? (x[b] - x[a])/((b - a)*d) : 0;\n}"),
    text!("sig_int", [("x", "X"), ("d", "dt"), ("y", "X")], [], [("y", "∫X dt")], "y[0] = 0;\nfor (i = 1; i < N; i++)\n  y[i] = y[i - 1] + (x[i - 1] + x[i])/2*d;"),
    text!("sig_clip", [("y", "X"), ("a", "lower"), ("b", "upper")], [], [("y", "clipped"), ("m", "how many")], "int32 m;\nm = 0;\nfor (i = 0; i < N; i++) {\n  if (y[i] < a || y[i] > b) m = m + 1;\n  y[i] = min(max(y[i], a), b);\n}"),
    text!("cumsum", [("y", "X")], [], [("y", "sums")], "for (i = 1; i < N; i++)\n  y[i] = y[i] + y[i - 1];"),
    text!("diff", [("x", "Y")], [("y", "max(0, sizeOfDim(x, 0) - 1)")], [("y", "ΔY")], "for (i = 0; i < N; i++)\n  y[i] = x[i + 1] - x[i];"),
    text!("normalise", [("y", "X")], [], [("y", "scaled")], "float64 a, b;\na = y[0];\nb = y[0];\nfor (i = 1; i < N; i++) {\n  a = min(a, y[i]);\n  b = max(b, y[i]);\n}\nfor (i = 0; i < N; i++)\n  y[i] = (y[i] - a)/(b - a);"),
    text!("array_reverse", [("x", "array"), ("y", "array")], [], [("y", "reversed")], "for (i = 0; i < N; i++)\n  y[i] = x[N - 1 - i];"),
    text!("array_sort", [("y", "array")], [], [("y", "sorted")], "int32 k;\nfloat64 v;\nfor (i = 1; i < N; i++) {\n  v = y[i];\n  for (k = i - 1; k >= 0 && y[max(k, 0)] > v; k--) y[k + 1] = y[k];\n  y[k + 1] = v;\n}"),
    text!("array_product", [("x", "X")], [], [("p", "product")], "p = 1;\nfor (i = 0; i < sizeOfDim(x, 0); i++) p = p*x[i];"),
    text!("mean", [("x", "X")], [], [("m", "mean")], "int32 n;\nn = sizeOfDim(x, 0);\nm = 0;\nfor (i = 0; i < n; i++) m = m + x[i]/n;"),
    text!("std", [("x", "X")], [], [("s", "σ")], "int32 n;\nfloat64 m;\nn = sizeOfDim(x, 0);\nm = 0;\ns = 0;\nfor (i = 0; i < n; i++) m = m + x[i]/n;\nfor (i = 0; i < n; i++) s = s + (x[i] - m)*(x[i] - m);\ns = sqrt(s/(n - 1));"),
    text!("variance", [("x", "X")], [], [("s", "sample"), ("p", "population")], "int32 n;\nfloat64 m;\nn = sizeOfDim(x, 0);\nm = 0;\np = 0;\nfor (i = 0; i < n; i++) m = m + x[i]/n;\nfor (i = 0; i < n; i++) p = p + (x[i] - m)*(x[i] - m)/n;\ns = p*n/(n - 1);"),
    text!("sig_rms", [("x", "X")], [], [("s", "rms")], "int32 n;\nn = sizeOfDim(x, 0);\ns = 0;\nfor (i = 0; i < n; i++) s = s + x[i]*x[i]/n;\ns = sqrt(s);"),
    text!("median", [("y", "X")], [], [("y", ""), ("m", "median")], "int32 k;\nfloat64 v;\nfor (i = 1; i < N; i++) {\n  v = y[i];\n  for (k = i - 1; k >= 0 && y[max(k, 0)] > v; k--) y[k + 1] = y[k];\n  y[k + 1] = v;\n}\nk = N;\nm = (y[int((k - 1.5)/2)] + y[int((k - 0.5)/2)])/2;"),
    text!("sig_stats", [("y", "X")], [], [("y", ""), ("a", "mean"), ("s", "std dev"), ("m", "median")], "int32 k, n;\nfloat64 v;\nn = N;\na = 0;\ns = 0;\nfor (i = 0; i < n; i++) a = a + y[i]/n;\nfor (i = 0; i < n; i++) s = s + (y[i] - a)*(y[i] - a);\ns = (n > 1) ? sqrt(s/(n - 1)) : 0;\nfor (i = 1; i < n; i++) {\n  v = y[i];\n  for (k = i - 1; k >= 0 && y[max(k, 0)] > v; k--) y[k + 1] = y[k];\n  y[k + 1] = v;\n}\nm = (y[int((n - 1.5)/2)] + y[int((n - 0.5)/2)])/2;"),
    text!("sig_fit", [("x", "X"), ("z", "Y"), ("y", "X")], [], [("m", "slope"), ("c", "intercept"), ("y", "fit")], "int32 n;\nfloat64 p, q, s, t;\nn = min(sizeOfDim(x, 0), sizeOfDim(z, 0));\np = 0;\nq = 0;\ns = 0;\nt = 0;\nfor (i = 0; i < n; i++) {\n  p = p + x[i]/n;\n  q = q + z[i]/n;\n}\nfor (i = 0; i < n; i++) {\n  s = s + (x[i] - p)*(z[i] - q);\n  t = t + (x[i] - p)*(x[i] - p);\n}\nm = s/t;\nc = q - m*p;\nfor (i = 0; i < N; i++) y[i] = m*x[i] + c;"),
    text!("sig_hist", [("x", "X"), ("n", "bins")], [("c", "n"), ("y", "n")], [("c", "centres"), ("y", "counts")], "int32 k, m;\nfloat64 a, b, w;\nm = sizeOfDim(x, 0);\na = x[0];\nb = x[0];\nfor (i = 1; i < m; i++) {\n  a = min(a, x[i]);\n  b = max(b, x[i]);\n}\nw = (b > a) ? (b - a)/N : 1;\nfor (i = 0; i < N; i++) c[i] = a + (i + 0.5)*w;\nfor (i = 0; i < m; i++) {\n  k = min(N - 1, floor((x[i] - a)/w));\n  y[k] = y[k] + 1;\n}"),
    text!("sig_fft", [("x", "X"), ("r", "rate Hz")], [("f", "floor(sizeOfDim(x, 0)/2) + 1"), ("y", "floor(sizeOfDim(x, 0)/2) + 1")], [("f", "frequency"), ("y", "amplitude")], "int32 k, n;\nfloat64 a, b, w;\nn = sizeOfDim(x, 0);\nfor (i = 0; i < N; i++) {\n  a = 0;\n  b = 0;\n  w = 2*PI*i/n;\n  for (k = 0; k < n; k++) {\n    a = a + x[k]*cos(w*k);\n    b = b + x[k]*sin(w*k);\n  }\n  f[i] = i*r/n;\n  y[i] = ((i == 0 || 2*i == n) ? 1 : 2)*sqrt(a*a + b*b)/n;\n}"),
];
/// Worked out for each element: of x, or of x and y.
const EACH: &[(&str, &str)] = &[
    ("cos", "cos(x)"), ("tan", "tan(x)"), ("asin", "asin(x)"), ("acos", "acos(x)"), ("atan", "atan(x)"), ("sinh", "sinh(x)"), ("cosh", "cosh(x)"), ("tanh", "tanh(x)"),
    ("sec", "1/cos(x)"), ("csc", "1/sin(x)"), ("cot", "1/tan(x)"), ("asinh", "asinh(x)"), ("acosh", "acosh(x)"), ("atanh", "atanh(x)"),
    ("ln", "ln(x)"), ("log10", "log(x)"), ("log2", "log2(x)"), ("ln1p", "ln(1 + x)"), ("expm1", "exp(x) - 1"), ("exp2", "2**x"), ("exp10", "10**x"),
    ("floor", "floor(x)"), ("ceil", "ceil(x)"), ("round", "int(x)"), ("trunc", "intrz(x)"), ("frac", "x - intrz(x)"), ("sign", "sign(x)"), ("recip", "1/x"),
    ("deg2rad", "x*PI/180"), ("rad2deg", "x*180/PI"), ("logistic", "1/(1 + exp(-x))"), ("to_db", "20*log(x)"), ("from_db", "10**(x/20)"), ("wrap_angle", "x - 2*PI*floor((x + PI)/(2*PI))"), ("cbrt", "sign(x)*abs(x)**(1.0/3)"),
    ("pow", "x**y"), ("atan2", "atan2(x, y)"), ("hypot", "sqrt(x*x + y*y)"), ("logb", "ln(x)/ln(y)"), ("scale2", "x*2**int(y)"), ("mod", "x - y*floor(x/y)"),
];

pub fn has(kind: &str) -> bool {
    kind == "formula" || EACH.iter().any(|q| q.0 == kind) || TEXTS.iter().any(|q| q.kind == kind)
}

fn text<'v>(n: &'v Value, f: &str) -> &'v str {
    n[f].as_str().unwrap_or("")
}
fn finished(code: &str) -> String {
    let long = code.replace("PI", "3.141592653589793");
    // N: the length of what goes out.
    let long: String = long.split('N').collect::<Vec<_>>().join(WAVE);
    if long.contains("(i = ") { format!("int32 i;\n{long}") } else { long }
}
/// VIcraft's own formulas as LabVIEW writes them; None if it has no word for one.
fn translated(s: &str) -> Option<String> {
    const SAME: [&str; 24] = ["x", "a", "b", "c", "sin", "cos", "tan", "asin", "acos", "atan", "sinh", "cosh", "tanh", "asinh", "acosh", "atanh", "exp", "ln", "sqrt", "abs", "floor", "ceil", "min", "max"];
    let c: Vec<char> = s.chars().collect();
    let (mut out, mut k) = (String::new(), 0);
    while k < c.len() {
        if c[k].is_ascii_digit() || c[k] == '.' {
            let from = k;
            while k < c.len() && (c[k].is_ascii_digit() || c[k] == '.' || matches!(c[k], 'e' | 'E') && c.get(k + 1).is_some_and(|q| q.is_ascii_digit() || matches!(q, '+' | '-')) || matches!(c[k], '+' | '-') && matches!(c[k - 1], 'e' | 'E')) { k += 1 }
            if c.get(k).is_some_and(|q| q.is_alphabetic() || *q == '(') { return None }
            out.extend(&c[from..k]);
        } else if c[k].is_alphabetic() || c[k] == '_' {
            let from = k;
            while k < c.len() && (c[k].is_alphanumeric() || c[k] == '_') { k += 1 }
            let word: String = c[from..k].iter().collect();
            match word.as_str() {
                "pi" | "π" => out += "3.141592653589793",
                "log" | "log10" => out += "log",
                w if SAME.contains(&w) => out += w,
                _ => return None,
            }
        } else {
            match c[k] { '^' => out += "**", q @ ('+' | '-' | '*' | '/' | '(' | ')' | ',' | ' ') => out.push(q), _ => return None }
            k += 1;
        }
    }
    Some(out)
}

/// Puts Formula Nodes in place of these blocks. `write` says which kinds LabVIEW's own function is known for.
pub fn rewrite(nodes: &mut Vec<Value>, wires: &mut Vec<Value>, given: &HashMap<String, Type>, written: &dyn Fn(&str) -> bool) {
    let mut more = vec![];
    let mut fresh = 0;
    // The types are known for the program as it was.
    let was = wires.clone();
    for n in nodes.iter_mut() {
        let kind = text(n, "kind").to_string();
        if !has(&kind) || written(&kind) { continue }
        let id = text(n, "id").to_string();
        let Some(node) = serde_json::from_value::<Node>(n.clone()).ok() else { continue };
        let Some(s) = spec(&kind) else { continue };
        let (inputs, outputs) = (s.inputs(&node), s.outputs(&node));
        let feeds = |p: &str, wires: &[Value]| wires.iter().find(|w| w["to"]["node"] == id.as_str() && w["to"]["port"] == p).map(|w| w["from"].clone());
        let type_of = |p: &str, _: &[Value]| feeds(p, &was).and_then(|f| given.get(&format!("{}:{}", text(&f, "node"), text(&f, "port"))).cloned());
        // Names in the text and the block's ports.
        let (ins, outs, sizes, code): (Vec<(String, String)>, Vec<(String, String)>, Vec<(String, String)>, String);
        let own = |q: &[(&str, &str)]| q.iter().map(|q| (q.0.to_string(), q.1.to_string())).collect::<Vec<_>>();
        if let Some(q) = TEXTS.iter().find(|q| q.kind == kind) {
            // Whole numbers would be cut, texts not understood.
            if q.ins.iter().any(|(v, p)| match type_of(p, wires) { Some(Type::Arr(t)) => *t != Type::Dbl && !(*t == Type::I32 && q.outs.iter().all(|o| o.0 != *v)), Some(t) => !matches!(t, Type::Dbl | Type::I32), None => false }) { continue }
            (ins, outs, sizes, code) = (own(q.ins), own(q.outs), own(q.fresh), finished(q.code));
        } else {
            let (expression, names) = if kind == "formula" {
                if feeds("formula", wires).is_some() { continue }
                let typed = n["inputs"]["formula"].as_str().map(str::to_string).or(inputs[0].default.as_ref().and_then(|v| v.as_str().map(str::to_string)));
                let Some(f) = typed.and_then(|f| translated(&f)) else { continue };
                (f, vec!["x", "a", "b", "c"])
            } else {
                (EACH.iter().find(|q| q.0 == kind).unwrap().1.to_string(), vec!["x", "y"])
            };
            let ports: Vec<String> = inputs.iter().filter(|p| p.name != "formula").map(|p| p.name.clone()).collect();
            let types: Vec<Option<Type>> = ports.iter().map(|p| type_of(p, wires)).collect();
            let many: Vec<usize> = (0..ports.len()).filter(|&k| matches!(&types[k], Some(Type::Arr(t)) if **t == Type::Dbl)).collect();
            if types.iter().enumerate().any(|(k, t)| !matches!(t, None | Some(Type::Dbl | Type::I32)) && !many.contains(&k)) { continue }
            let out = outputs[0].name.clone();
            if many.is_empty() {
                (ins, outs, sizes, code) = (names.iter().map(|q| q.to_string()).zip(ports).collect(), vec![("z".into(), out)], vec![], finished(&format!("z = {expression};")));
            } else {
                let v = |k: usize| if many.contains(&k) { format!("{}s", names[k]) } else { names[k].to_string() };
                let first = v(many[0]);
                let take: String = many.iter().map(|&k| format!("  {} = {}s[i];\n", names[k], names[k])).collect();
                let long = many.iter().map(|&k| format!("sizeOfDim({}s, 0)", names[k])).reduce(|a, b| format!("min({a}, {b})")).unwrap();
                let vars = many.iter().map(|&k| names[k]).collect::<Vec<_>>().join(", ");
                (ins, outs, sizes) = (ports.into_iter().enumerate().map(|(k, p)| (v(k), p)).collect(), vec![(first.clone(), out)], vec![]);
                code = finished(&format!("float64 {vars};\nfor (i = 0; i < {long}; i++) {{\n{take}  {first}[i] = {expression};\n}}"));
            }
        }
        // From here on it is changed.
        let home = json!({ "parent": n["parent"], "frame": n["frame"] });
        let (x, y) = (n["x"].as_f64().unwrap_or(0.0), n["y"].as_f64().unwrap_or(0.0));
        let mut wire = |from: Value, node: &str, port: String| {
            fresh += 1;
            json!({ "id": format!("vi_f{fresh}"), "parent": home["parent"], "frame": home["frame"], "from": from, "to": { "node": node, "port": port } })
        };
        // Leads what this input gets to another block's input.
        let mut lead = |port: &str, to: &str, new: String, set: &mut Value, wires: &mut Vec<Value>| match feeds(port, wires) {
            Some(f) => wires.push(wire(f, to, new)),
            None => set[new] = n["inputs"].get(port).cloned().filter(|v| !v.is_null()).or(inputs.iter().find(|p| p.name == port).and_then(|p| p.default.clone())).unwrap_or(json!(0)),
        };
        let mut set = json!({});
        for (k, (_, port)) in ins.iter().enumerate() {
            lead(port, &id, format!("in {k}"), &mut set, wires);
        }
        let mut names: Vec<String> = ins.iter().map(|q| q.0.clone()).collect();
        let mut links = vec![];
        for (j, (v, size)) in sizes.iter().enumerate() {
            let zeros = format!("{id}_new{j}");
            let mut own = json!({ "element": 0.0 });
            match ins.iter().find(|q| q.0 == *size) {
                Some(q) => lead(&q.1, &zeros, "size".into(), &mut own, wires),
                None => {
                    // The length has to be worked out first.
                    let long = format!("{id}_long{j}");
                    let used: Vec<&(String, String)> = ins.iter().filter(|q| size.split(|c: char| !c.is_alphanumeric()).any(|w| w == q.0)).collect();
                    let mut its = json!({});
                    for (k, q) in used.iter().enumerate() { lead(&q.1, &long, format!("in {k}"), &mut its, wires) }
                    more.push(json!({ "id": long, "kind": "formula_node", "label": "", "parent": home["parent"], "frame": home["frame"], "x": x - 330.0, "y": y + 90.0 * j as f64, "w": 180.0, "h": 60.0, "props": { "code": format!("int32 n;\nn = {size};"), "ins": used.iter().map(|q| q.0.clone()).collect::<Vec<_>>(), "outs": ["n"] }, "inputs": its }));
                    links.push((json!({ "node": long, "port": "out 0" }), zeros.clone(), "size".to_string()));
                }
            }
            more.push(json!({ "id": zeros, "kind": "array_init", "label": "", "parent": home["parent"], "frame": home["frame"], "x": x - 90.0, "y": y + 90.0 * j as f64, "props": {}, "inputs": own }));
            links.push((json!({ "node": zeros, "port": "array" }), id.clone(), format!("in {}", names.len())));
            names.push(v.clone());
        }
        for (from, to, port) in links { wires.push(wire(from, &to, port)) }
        let old: Vec<String> = inputs.iter().map(|p| p.name.clone()).collect();
        wires.retain(|w| !(w["to"]["node"] == id.as_str() && old.iter().any(|p| w["to"]["port"] == p.as_str())));
        for w in wires.iter_mut().filter(|w| w["from"]["node"] == id.as_str()) {
            if let Some(k) = outs.iter().position(|o| w["from"]["port"] == o.1.as_str()) { w["from"]["port"] = json!(format!("out {k}")) }
        }
        let lines = code.lines().count() as f64;
        n["kind"] = json!("formula_node");
        n["was"] = json!(kind);
        n["props"] = json!({ "code": code, "ins": names, "outs": outs.iter().map(|q| q.0.clone()).collect::<Vec<_>>() });
        n["inputs"] = set;
        n["w"] = json!((code.lines().map(str::len).max().unwrap_or(0) as f64 * 9.0 + 90.0).max(160.0));
        n["h"] = json!((lines * 24.0 + 24.0).max(names.len().max(outs.len()) as f64 * 32.0 + 16.0));
    }
    nodes.extend(more);
}
