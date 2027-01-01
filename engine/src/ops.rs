//! What the functions of the palette do to values.
use crate::maths::{self, Rule};
use crate::{fit, signal, texts};
use crate::value::*;
use std::cell::Cell;
use std::cmp::Ordering;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fun {
    Add, Sub, Mul, Div, Quotient, Inc, Dec, Neg, Abs, Round, Floor, Ceil, Sqrt, Square, Recip, Random, ToDbl, ToI32,
    Sin, Cos, Tan, Exp, Ln, Log10, Pow, Atan2, Mean, Std,
    And, Or, Xor, Nand, Nor, Not, Any, All, BoolToNum,
    Eq, Ne, Gt, Lt, Ge, Le, Eq0, Gt0, Lt0, Select, MaxMin, InRange,
    ArraySize, ArrayDims, ArrayAbsSum, ArrayIndex, ArrayBuild, ArrayInit, ArrayAppend, ArrayConcat, ArraySubset, ArrayReplace, ArrayDelete, ArraySum, ArrayMaxMin, ArraySort, ArrayReverse,
    Bundle, Unbundle,
    StrLen, StrConcat, StrSubset, StrFind, StrSplit, StrReplace, StrUpper, StrLower, StrTrim, StrMatch, StrFormat, ArrayFind, NumToStr, StrToNum, StrsToNums, StrPickLine, StrToBytes, BytesToStr, DateTime, DateText,
    ErrorStatus, MergeErrors,
    SigSine, SigRamp, SigNoise, SigFft, SigSmooth, SigLow, SigHigh, SigDiff, SigInt, SigRms, SigFit, SigPeaks, SigHist, SigStats, PeakFit, TableColumn, TableTranspose,
    /// One of `tables()`, by its place.
    More(u16, u16),
}

/// Blocks that are kept as tables from name to function.
fn tables() -> [&'static [(&'static str, Rule)]; 11] {
    [crate::plots::ALL, maths::ALL, crate::dsp::ALL, crate::clusters::ALL, crate::files::PURE, crate::vision::ALL, crate::vision::more::ALL, crate::vision::LABVIEW, crate::extras::ALL, crate::complex::ALL, crate::maps::ALL]
}
fn listed(kind: &str) -> Option<Fun> {
    tables().iter().enumerate().find_map(|(t, l)| Some(Fun::More(t as u16, l.iter().position(|b| b.0 == kind)? as u16)))
}
/// Works one of them out. It fails with words for the user.
pub fn more(t: u16, k: u16, x: &[&Value], out: &mut [Value]) -> Result<(), String> {
    match tables()[t as usize][k as usize].1 {
        Rule::One(f) => out[0] = floats(x[0], f),
        Rule::Two(f) => out[0] = pairwise(x[0], x[1], f),
        Rule::Do(f) => {
            let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(x))).unwrap_or(Err("This block cannot deal with these values. Is an array empty or too short?".into()))?;
            out.iter_mut().zip(made).for_each(|(o, v)| *o = v);
        }
    }
    Ok(())
}
pub fn pairwise(a: &Value, b: &Value, f: fn(f64, f64) -> f64) -> Value {
    zip(a, b, &|a, b| Value::Num(f(a.num(), b.num())))
}

pub fn named(kind: &str) -> Option<Fun> {
    use Fun::*;
    Some(match kind {
        "add" => Add, "sub" => Sub, "mul" => Mul, "div" => Div, "quotient" => Quotient, "inc" => Inc, "dec" => Dec, "neg" => Neg,
        "abs" => Abs, "round" => Round, "floor" => Floor, "ceil" => Ceil, "sqrt" => Sqrt, "square" => Square, "recip" => Recip,
        "random" => Random, "to_dbl" => ToDbl, "to_i32" => ToI32, "sin" => Sin, "cos" => Cos, "tan" => Tan, "exp" => Exp,
        "ln" => Ln, "log10" => Log10, "pow" => Pow, "atan2" => Atan2, "mean" => Mean, "std" => Std,
        "and" => And, "or" => Or, "xor" => Xor, "nand" => Nand, "nor" => Nor, "not" => Not, "any" => Any, "all" => All, "bool_to_num" => BoolToNum,
        "eq" => Eq, "ne" => Ne, "gt" => Gt, "lt" => Lt, "ge" => Ge, "le" => Le, "eq0" => Eq0, "gt0" => Gt0, "lt0" => Lt0,
        "select" => Select, "maxmin" => MaxMin, "in_range" => InRange,
        "array_size" => ArraySize, "array_dims" => ArrayDims, "array_abs_sum" => ArrayAbsSum, "array_index" => ArrayIndex, "array_build" => ArrayBuild, "array_init" => ArrayInit,
        "array_append" => ArrayAppend, "array_concat" => ArrayConcat, "array_subset" => ArraySubset, "array_replace" => ArrayReplace, "array_delete" => ArrayDelete,
        "array_sum" => ArraySum, "array_maxmin" => ArrayMaxMin, "array_sort" => ArraySort, "array_reverse" => ArrayReverse,
        "bundle" => Bundle, "unbundle" => Unbundle,
        "str_len" => StrLen, "str_concat" => StrConcat, "str_subset" => StrSubset, "str_find" => StrFind, "str_split" => StrSplit,
        "str_replace" => StrReplace, "str_upper" => StrUpper, "str_pick_line" => StrPickLine, "str_lower" => StrLower, "str_trim" => StrTrim, "str_match" => StrMatch, "str_format" => StrFormat, "array_find" => ArrayFind,
        "date_time" => DateTime, "date_text" => DateText, "num_to_str" => NumToStr, "str_to_num" => StrToNum, "strs_to_nums" | "str_table_to_nums" => StrsToNums, "str_to_bytes" => StrToBytes, "bytes_to_str" => BytesToStr,
        "error_status" => ErrorStatus, "merge_errors" => MergeErrors,
        "sig_sine" => SigSine, "sig_ramp" => SigRamp, "sig_noise" => SigNoise, "sig_fft" => SigFft, "sig_smooth" => SigSmooth,
        "sig_low" => SigLow, "sig_high" => SigHigh, "sig_diff" => SigDiff, "sig_int" => SigInt, "sig_rms" => SigRms,
        "sig_fit" => SigFit, "sig_peaks" => SigPeaks, "sig_hist" => SigHist, "sig_stats" => SigStats, "peak_fit" => PeakFit, "table_column" => TableColumn, "table_transpose" => TableTranspose,
        _ => return listed(kind),
    })
}

/// Element by element; a single value goes with every element, and the
/// shorter of two arrays sets the length.
pub(crate) fn zip(a: &Value, b: &Value, f: &impl Fn(&Value, &Value) -> Value) -> Value {
    // Clusters of numbers go element by element, and take a single number for each.
    match (a, b) {
        (Value::Group(x), Value::Group(y)) => return Value::Group(Arc::new(x.iter().zip(y.iter()).map(|(x, y)| zip(x, y, f)).collect())),
        (Value::Group(x), _) if !b.is_array() => return Value::Group(Arc::new(x.iter().map(|x| zip(x, b, f)).collect())),
        (_, Value::Group(y)) if !a.is_array() => return Value::Group(Arc::new(y.iter().map(|y| zip(a, y, f)).collect())),
        _ => {}
    }
    let n = match (a.is_array(), b.is_array()) {
        (false, false) => return f(a, b),
        (true, true) => a.len().min(b.len()),
        (true, false) => a.len(),
        (false, true) => b.len(),
    };
    let at = |v: &Value, k| if v.is_array() { v.item(k).unwrap() } else { v.clone() };
    gather((0..n).map(|k| zip(&at(a, k), &at(b, k), f)).collect(), if a.is_array() { a } else { b })
}
pub(crate) fn map(a: &Value, f: &impl Fn(&Value) -> Value) -> Value {
    if let Value::Group(x) = a { return Value::Group(Arc::new(x.iter().map(|v| map(v, f)).collect())) }
    if a.is_array() { gather(a.items().iter().map(|v| map(v, f)).collect(), a) } else { f(a) }
}
/// Packs results by what they are; `like` tells for an empty array.
fn gather(v: Vec<Value>, like: &Value) -> Value {
    match v.first() {
        Some(Value::Num(_)) => Value::array(&Type::Dbl, v),
        Some(Value::Int(_)) => Value::array(&Type::I32, v),
        Some(_) => Value::List(Arc::new(v)),
        None => like.clone(),
    }
}

fn arith(a: &Value, b: &Value, f: fn(f64, f64) -> f64, g: fn(i32, i32) -> i32) -> Value {
    if let (Value::Nums(x), Value::Nums(y)) = (a, b) {
        return Value::nums(x.iter().zip(y.iter()).map(|(x, y)| f(*x, *y)).collect());
    }
    if let (Value::Nums(x), Value::Num(y)) = (a, b) {
        return Value::nums(x.iter().map(|x| f(*x, *y)).collect());
    }
    zip(a, b, &|a, b| match (a, b) {
        (Value::Int(a), Value::Int(b)) => Value::Int(g(*a, *b)),
        _ => Value::Num(f(a.num(), b.num())),
    })
}
fn floats(a: &Value, f: fn(f64) -> f64) -> Value {
    if let Value::Nums(x) = a {
        return Value::nums(x.iter().map(|x| f(*x)).collect());
    }
    map(a, &|a| Value::Num(f(a.num())))
}
fn either(a: &Value, f: fn(f64) -> f64, g: fn(i32) -> i32) -> Value {
    map(a, &|a| if let Value::Int(a) = a { Value::Int(g(*a)) } else { Value::Num(f(a.num())) })
}
fn logic(a: &Value, b: &Value, f: fn(bool, bool) -> bool) -> Value {
    zip(a, b, &|a, b| Value::Bool(f(a.flag(), b.flag())))
}
fn order(a: &Value, b: &Value) -> Option<Ordering> {
    match (a, b) {
        (Value::Str(a), Value::Str(b)) => Some(a.cmp(b)),
        (Value::Bool(a), Value::Bool(b)) => Some(a.cmp(b)),
        _ => a.num().partial_cmp(&b.num()),
    }
}
fn compare(a: &Value, b: &Value, f: fn(Option<Ordering>) -> bool) -> Value {
    zip(a, b, &|a, b| Value::Bool(f(order(a, b))))
}
fn index(v: &Value) -> usize {
    v.int().max(0) as usize
}
/// Changes an array in place when nothing else holds it.
fn edit(a: Value, f: impl FnOnce(&mut Vec<Value>), nums: impl FnOnce(&mut Vec<f64>)) -> Value {
    match a {
        Value::Nums(mut v) => {
            nums(Arc::make_mut(&mut v));
            Value::Nums(v)
        }
        Value::Ints(v) => {
            let mut l = v.iter().map(|v| Value::Int(*v)).collect();
            f(&mut l);
            Value::array(&Type::I32, l)
        }
        Value::List(mut v) => {
            f(Arc::make_mut(&mut v));
            Value::List(v)
        }
        v => v,
    }
}

/// The inputs `x`, the outputs in `out`; `blank` holds each output type's
/// default value.
pub fn apply(f: Fun, x: &[&Value], blank: &[Value], out: &mut [Value]) {
    use Fun::*;
    if x.iter().take(2).any(|v| crate::complex::has(v)) && let Some(v) = crate::complex::apply(f, x) {
        out[0] = v;
        return;
    }
    out[0] = match f {
        Add => arith(x[0], x[1], |a, b| a + b, i32::wrapping_add),
        Sub => arith(x[0], x[1], |a, b| a - b, i32::wrapping_sub),
        Mul => arith(x[0], x[1], |a, b| a * b, i32::wrapping_mul),
        Div => zip(x[0], x[1], &|a, b| Value::Num(a.num() / b.num())),
        Quotient => {
            out[1] = arith(x[0], x[1], |a, b| (a / b).floor(), |a, b| if b == 0 { 0 } else { floor_div(a, b) });
            arith(x[0], x[1], |a, b| a - b * (a / b).floor(), |a, b| if b == 0 { a } else { a.wrapping_sub(b.wrapping_mul(floor_div(a, b))) })
        }
        Inc => either(x[0], |a| a + 1.0, |a| a.wrapping_add(1)),
        Dec => either(x[0], |a| a - 1.0, |a| a.wrapping_sub(1)),
        Neg => either(x[0], |a| -a, i32::wrapping_neg),
        Abs => either(x[0], f64::abs, i32::wrapping_abs),
        Round => either(x[0], f64::round_ties_even, |a| a),
        Floor => either(x[0], f64::floor, |a| a),
        Ceil => either(x[0], f64::ceil, |a| a),
        Square => either(x[0], |a| a * a, |a| a.wrapping_mul(a)),
        Sqrt => floats(x[0], f64::sqrt),
        Recip => floats(x[0], |a| 1.0 / a),
        Sin => floats(x[0], f64::sin),
        Cos => floats(x[0], f64::cos),
        Tan => floats(x[0], f64::tan),
        Exp => floats(x[0], f64::exp),
        Ln => floats(x[0], f64::ln),
        Log10 => floats(x[0], f64::log10),
        Pow => zip(x[0], x[1], &|a, b| Value::Num(a.num().powf(b.num()))),
        Atan2 => zip(x[0], x[1], &|a, b| Value::Num(a.num().atan2(b.num()))),
        Random => Value::Num(random()),
        ToDbl => x[0].to_dbl(),
        ToI32 => x[0].to_i32(),
        Mean => Value::Num(mean(&x[0].floats())),
        Std => {
            let v = x[0].floats();
            let m = mean(&v);
            Value::Num((v.iter().map(|a| (a - m) * (a - m)).sum::<f64>() / (v.len() as f64 - 1.0)).sqrt())
        }
        And => logic(x[0], x[1], |a, b| a & b),
        Or => logic(x[0], x[1], |a, b| a | b),
        Xor => logic(x[0], x[1], |a, b| a ^ b),
        Nand => logic(x[0], x[1], |a, b| !(a & b)),
        Nor => logic(x[0], x[1], |a, b| !(a | b)),
        Not => map(x[0], &|a| Value::Bool(!a.flag())),
        Any => Value::Bool(x[0].items().iter().any(|v| v.flag())),
        All => Value::Bool(x[0].items().iter().all(|v| v.flag())),
        BoolToNum => Value::Int(x[0].flag() as i32),
        Eq => compare(x[0], x[1], |o| o == Some(Ordering::Equal)),
        Ne => compare(x[0], x[1], |o| o != Some(Ordering::Equal)),
        Gt => compare(x[0], x[1], |o| o == Some(Ordering::Greater)),
        Lt => compare(x[0], x[1], |o| o == Some(Ordering::Less)),
        Ge => compare(x[0], x[1], |o| matches!(o, Some(Ordering::Greater | Ordering::Equal))),
        Le => compare(x[0], x[1], |o| matches!(o, Some(Ordering::Less | Ordering::Equal))),
        Eq0 => map(x[0], &|a| Value::Bool(a.num() == 0.0)),
        Gt0 => map(x[0], &|a| Value::Bool(a.num() > 0.0)),
        Lt0 => map(x[0], &|a| Value::Bool(a.num() < 0.0)),
        Select => x[if x[1].flag() { 0 } else { 2 }].clone(),
        MaxMin => {
            out[1] = arith(x[0], x[1], f64::min, |a, b| a.min(b));
            arith(x[0], x[1], f64::max, |a, b| a.max(b))
        }
        InRange => {
            let (hi, v, lo) = (x[0].num(), x[1].num(), x[2].num());
            out[1] = Value::Bool(v >= lo && v < hi);
            Value::Num(v.min(hi).max(lo))
        }
        ArraySize => Value::Int(x[0].len() as i32),
        ArrayDims => {
            let (mut sizes, mut v) = (vec![], (*x[0]).clone());
            while v.is_array() {
                sizes.push(v.len() as i32);
                match v.item(0) { Some(f) => v = f, None => break }
            }
            Value::Ints(std::sync::Arc::new(sizes))
        }
        ArrayIndex => usize::try_from(x[1].int()).ok().and_then(|k| x[0].item(k)).unwrap_or_else(|| blank[0].clone()),
        ArrayBuild => pack(x.iter().map(|v| (*v).clone()).collect(), &blank[0]),
        ArrayInit => pack(vec![x[0].clone(); index(x[1])], &blank[0]),
        ArrayAppend => {
            let e = x[1];
            edit(x[0].clone(), |v| v.push(e.clone()), |v| v.push(e.num()))
        }
        ArrayConcat => {
            let b = x[1];
            edit(x[0].clone(), |v| v.extend(b.items()), |v| v.extend_from_slice(&b.floats()))
        }
        ArraySubset => {
            let a = index(x[1]).min(x[0].len());
            let b = a.saturating_add(index(x[2])).min(x[0].len());
            match x[0] {
                Value::Nums(v) => Value::nums(v[a..b].to_vec()),
                v => pack((a..b).map(|k| v.item(k).unwrap()).collect(), &blank[0]),
            }
        }
        ArrayReplace => match usize::try_from(x[1].int()) {
            Ok(k) if k < x[0].len() => {
                let e = x[2];
                edit(x[0].clone(), |v| v[k] = e.clone(), |v| v[k] = e.num())
            }
            _ => x[0].clone(),
        },
        ArrayDelete => {
            let n = x[0].len();
            let a = usize::try_from(x[1].int()).map_or(n, |k| k.min(n));
            let b = a + (x[2].int().max(0) as usize).min(n - a);
            let of = |w: Vec<usize>, blank: &Value| match x[0] {
                Value::Nums(v) => Value::nums(w.into_iter().map(|k| v[k]).collect()),
                v => pack(w.into_iter().map(|k| v.item(k).unwrap()).collect(), blank),
            };
            out[1] = of((a..b).collect(), &blank[1]);
            of((0..a).chain(b..n).collect(), &blank[0])
        }
        ArraySum => Value::Num(x[0].floats().iter().sum()),
        ArrayAbsSum => Value::Num(x[0].floats().iter().map(|v| v.abs()).sum()),
        ArrayMaxMin => {
            let v = x[0].floats();
            let best = |better: fn(f64, f64) -> bool| (0..v.len()).reduce(|a, b| if better(v[b], v[a]) { b } else { a });
            let (hi, lo) = (best(|a, b| a > b), best(|a, b| a < b));
            out[1] = Value::Int(hi.unwrap_or(0) as i32);
            out[2] = Value::Num(lo.map_or(0.0, |k| v[k]));
            out[3] = Value::Int(lo.unwrap_or(0) as i32);
            Value::Num(hi.map_or(0.0, |k| v[k]))
        }
        ArraySort => {
            let mut v = x[0].floats().into_owned();
            v.sort_by(f64::total_cmp);
            Value::nums(v)
        }
        ArrayReverse => edit(x[0].clone(), |v| v.reverse(), |v| v.reverse()),
        Bundle => Value::Group(Arc::new(x.iter().map(|v| (*v).clone()).collect())),
        Unbundle => {
            for (k, o) in out.iter_mut().enumerate() {
                *o = x[0].item(k).unwrap_or(Value::Empty);
            }
            return;
        }
        StrLen => Value::Int(x[0].str().chars().count() as i32),
        StrConcat => Value::text(x.iter().map(|v| v.str()).collect::<String>()),
        StrSubset => Value::text(x[0].str().chars().skip(index(x[1])).take(index(x[2])).collect::<String>()),
        StrFind => Value::Int(x[0].str().find(x[1].str()).map_or(-1, |k| x[0].str()[..k].chars().count() as i32)),
        StrSplit => Value::List(Arc::new(if x[1].str().is_empty() {
            vec![x[0].clone()]
        } else {
            x[0].str().split(x[1].str()).map(Value::text).collect()
        })),
        StrReplace => if x[1].str().is_empty() { x[0].clone() } else { Value::text(x[0].str().replace(x[1].str(), x[2].str())) },
        StrUpper => Value::text(x[0].str().to_uppercase()),
        StrPickLine => Value::text(format!("{}{}", x[0].str(), x[1].str().lines().nth(index(x[2])).unwrap_or(""))),
        StrLower => Value::text(x[0].str().to_lowercase()),
        StrTrim => Value::text(x[0].str().trim()),
        StrFormat => Value::text(texts::format(x[0].str(), &x[1..])),
        StrMatch => {
            let c: Vec<char> = x[0].str().chars().collect();
            let part = |c: &[char]| Value::text(c.iter().collect::<String>());
            let found = texts::find(&c, x[1].str(), index(x[2]), matches!(x[3], Value::Bool(true)));
            let (a, b) = found.unwrap_or((c.len(), c.len()));
            out[1] = part(&c[a..b]);
            out[2] = part(&c[b..]);
            out[3] = Value::Int(found.map_or(-1, |q| q.1 as i32));
            part(&c[..a])
        }
        ArrayFind => {
            let from = index(x[2]);
            Value::Int(match x[0] {
                Value::Nums(v) => v.iter().skip(from).position(|v| *v == x[1].num()),
                v => (from..v.len()).position(|k| v.item(k).is_some_and(|q| texts::equal(&q, x[1]))),
            }.map_or(-1, |k| (k + from) as i32))
        }
        NumToStr => Value::text(format!("{:.*}", x[1].int().clamp(0, 40) as usize, x[0].num())),
        StrToNum => Value::Num(leading_number(x[0].str()).unwrap_or(x[1].num())),
        StrsToNums => {
            fn turn(v: &Value, or: f64) -> Value {
                let items = v.items();
                if items.first().is_some_and(Value::is_array) { Value::List(Arc::new(items.iter().map(|r| turn(r, or)).collect())) } else { Value::nums(items.iter().map(|t| leading_number(t.str()).unwrap_or(or)).collect()) }
            }
            turn(x[0], x[1].num())
        }
        DateTime => Value::Num(chrono::Utc::now().timestamp_micros() as f64 / 1e6 + SINCE_1904),
        DateText => Value::text(date_text(x[0].str(), x[1].num())),
        StrToBytes => Value::Ints(Arc::new(bytes(x[0].str()).iter().map(|b| *b as i32).collect())),
        BytesToStr => Value::text(x[0].items().iter().map(|v| v.int() as u8 as char).collect::<String>()),
        ErrorStatus => {
            let e = if let Value::Err(Some(e)) = x[0] { Some(e) } else { None };
            out[1] = Value::text(e.map_or("", |e| &e.message));
            Value::Bool(e.is_some())
        }
        SigSine => {
            let (a, w, p) = (x[1].num(), std::f64::consts::TAU * x[2].num() / x[3].num(), x[4].num().to_radians());
            Value::nums((0..count(x[0])).map(|k| a * (w * k as f64 + p).sin()).collect())
        }
        SigRamp => {
            let (n, a, b) = (count(x[0]), x[1].num(), x[2].num());
            Value::nums((0..n).map(|k| if n < 2 { a } else { a + (b - a) * k as f64 / (n - 1) as f64 }).collect())
        }
        SigNoise => Value::nums((0..count(x[0])).map(|_| x[1].num() * (2.0 * random() - 1.0)).collect()),
        SigFft => {
            let (f, a) = signal::spectrum(&x[0].floats(), x[1].num());
            out[1] = Value::nums(a);
            Value::nums(f)
        }
        SigSmooth => Value::nums(signal::smooth(&x[0].floats(), index(x[1]))),
        SigLow => Value::nums(signal::butterworth(&x[0].floats(), x[2].num() / x[1].num(), false)),
        SigHigh => Value::nums(signal::butterworth(&x[0].floats(), x[2].num() / x[1].num(), true)),
        SigDiff => Value::nums(signal::derivative(&x[0].floats(), x[1].num())),
        SigInt => Value::nums(signal::integral(&x[0].floats(), x[1].num())),
        SigRms => {
            let v = x[0].floats();
            Value::Num((v.iter().map(|a| a * a).sum::<f64>() / v.len() as f64).sqrt())
        }
        SigFit => {
            let (px, py) = (x[0].floats(), x[1].floats());
            let (m, c) = signal::line(&px, &py);
            out[1] = Value::Num(c);
            out[2] = Value::nums(px.iter().map(|x| m * x + c).collect());
            Value::Num(m)
        }
        SigPeaks => {
            let v = x[0].floats();
            let at = signal::peaks(&v, x[1].num(), index(x[2]));
            out[1] = Value::nums(at.iter().map(|&k| v[k]).collect());
            Value::Ints(Arc::new(at.iter().map(|&k| k as i32).collect()))
        }
        SigStats => {
            let (m, sd, mid) = signal::stats(&x[0].floats());
            out[1] = Value::Num(sd);
            out[2] = Value::Num(mid);
            Value::Num(m)
        }
        PeakFit => {
            let (px, py) = (x[0].floats(), x[1].floats());
            let f = fit::peaks(&px, &py, fit::Ask { count: index(x[2]), shape: x[3].int(), background: x[4].int() });
            let each = |g: fn(&fit::Peak) -> f64| Value::nums(f.peaks.iter().map(g).collect());
            let n = f.fit.len();
            let pair = |y: Vec<f64>| Value::Group(Arc::new(vec![Value::nums(px[..n].to_vec()), Value::nums(y)]));
            let above = |p: &Vec<f64>| p.iter().zip(&f.background).map(|(a, b)| a + b).collect();
            out[1] = each(|p| p.off);
            out[2] = each(|p| p.height);
            out[3] = each(|p| p.width);
            out[4] = each(|p| p.area);
            // For an XY graph: the data, the fit, the background, each peak.
            out[5] = Value::List(Arc::new([py[..n].to_vec(), f.fit.clone(), f.background.clone()].into_iter().chain(f.parts.iter().map(above)).map(pair).collect()));
            out[6] = Value::nums(f.fit.clone());
            out[7] = Value::Num(f.r2);
            each(|p| p.at)
        }
        // A row that is too short gives NaN, so the rows stay in step.
        TableColumn => {
            let c = usize::try_from(x[1].int()).ok();
            Value::nums(x[0].items().iter().map(|r| c.and_then(|c| r.floats().get(c).copied()).unwrap_or(f64::NAN)).collect())
        }
        TableTranspose => {
            let rows: Vec<Vec<f64>> = x[0].items().iter().map(|r| r.floats().into_owned()).collect();
            let wide = rows.iter().map(Vec::len).max().unwrap_or(0);
            Value::List(Arc::new((0..wide).map(|c| Value::nums(rows.iter().map(|r| r.get(c).copied().unwrap_or(f64::NAN)).collect())).collect()))
        }
        SigHist => {
            let (c, n) = signal::histogram(&x[0].floats(), index(x[1]).clamp(1, 100_000));
            out[1] = Value::nums(n);
            Value::nums(c)
        }
        // Those can fail, so `more` works them out.
        More(..) => return,
        MergeErrors => x.iter().find(|v| matches!(v, Value::Err(Some(_)))).map_or(Value::Err(None), |v| (*v).clone()),
    };
}

/// How many samples to make: a slip must not fill the memory.
fn count(v: &Value) -> usize {
    index(v).min(50_000_000)
}
/// `like` is an empty array of the right type.
fn pack(items: Vec<Value>, like: &Value) -> Value {
    match like {
        Value::Nums(_) => Value::array(&Type::Dbl, items),
        Value::Ints(_) => Value::array(&Type::I32, items),
        _ => Value::List(Arc::new(items)),
    }
}
fn floor_div(a: i32, b: i32) -> i32 {
    let q = a.wrapping_div(b);
    if a.wrapping_rem(b) != 0 && (a < 0) != (b < 0) { q - 1 } else { q }
}
fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

/// The number a text starts with: "23.5 C" gives 23.5.
pub fn leading_number(s: &str) -> Option<f64> {
    let s = s.trim_start();
    let b = s.as_bytes();
    let digits = |mut k: usize| {
        while b.get(k).is_some_and(|c| c.is_ascii_digit()) {
            k += 1;
        }
        k
    };
    let sign = |k: usize| k + matches!(b.get(k), Some(b'+' | b'-')) as usize;
    let mut end = digits(sign(0));
    if b.get(end) == Some(&b'.') {
        end = digits(end + 1);
    }
    if matches!(b.get(end), Some(b'e' | b'E')) {
        let from = sign(end + 1);
        if digits(from) > from {
            end = digits(from);
        }
    }
    s[..end].parse().ok()
}

/// A text as the bytes to send: characters up to U+00FF are one byte each.
pub fn bytes(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for c in s.chars() {
        match u8::try_from(c as u32) {
            Ok(b) => out.push(b),
            Err(_) => out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
        }
    }
    out
}

/// xorshift64*, one per thread: quick, and good enough for test signals.
pub fn random() -> f64 {
    thread_local!(static SEED: Cell<u64> = Cell::new({
        use std::hash::{BuildHasher, RandomState};
        RandomState::new().hash_one(0u8) | 1
    }));
    SEED.with(|c| {
        let mut x = c.get();
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        c.set(x);
        (x.wrapping_mul(0x2545F4914F6CDD1D) >> 11) as f64 / (1u64 << 53) as f64
    })
}

/// Seconds from 1904, where LabVIEW's time begins, to 1970, where the computer's does.
pub const SINCE_1904: f64 = 2_082_844_800.0;
/// A date and time as text, on this computer's clock; the present one for 0.
pub fn date_text(how: &str, at: f64) -> String {
    use chrono::{Local, TimeZone};
    use std::fmt::Write;
    let t = if at == 0.0 { Some(Local::now()) } else { Local.timestamp_micros(((at - SINCE_1904) * 1e6) as i64).single() };
    let mut out = String::new();
    // A format that says nothing sensible comes back as it is.
    match t {
        Some(t) if write!(out, "{}", t.format(how)).is_ok() => out,
        _ => how.to_string(),
    }
}
