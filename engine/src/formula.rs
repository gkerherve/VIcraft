//! Formulas written as text, "a*sin(2*pi*x) + b^2": read once, then worked
//! out for many values.
use crate::special;

#[derive(Clone, Debug)]
enum Code {
    Num(f64),
    Var(usize),
    One(fn(f64) -> f64),
    Two(fn(f64, f64) -> f64),
    /// if(condition, then, else)
    If,
}
#[derive(Clone, Debug)]
pub struct Formula(Vec<Code>);

struct Reader<'a> {
    s: &'a [char],
    at: usize,
    names: &'a [&'a str],
    out: Vec<Code>,
    deep: usize,
}

const TRUE: fn(bool) -> f64 = |b| if b { 1.0 } else { 0.0 };
pub(crate) fn one(name: &str) -> Option<fn(f64) -> f64> {
    Some(match name {
        "sin" => f64::sin, "cos" => f64::cos, "tan" => f64::tan, "asin" => f64::asin, "acos" => f64::acos, "atan" => f64::atan,
        "sinh" => f64::sinh, "cosh" => f64::cosh, "tanh" => f64::tanh, "asinh" => f64::asinh, "acosh" => f64::acosh, "atanh" => f64::atanh,
        "exp" => f64::exp, "ln" => f64::ln, "log" | "log10" => f64::log10, "log2" => f64::log2, "sqrt" => f64::sqrt, "cbrt" => f64::cbrt,
        "abs" => f64::abs, "floor" => f64::floor, "ceil" => f64::ceil, "round" => f64::round_ties_even, "int" | "trunc" => f64::trunc,
        "sign" => |x| if x == 0.0 { 0.0 } else { x.signum() }, "sinc" => special::sinc, "gamma" => special::gamma, "erf" => special::erf, "erfc" => special::erfc,
        "step" => |x| TRUE(x >= 0.0), "rad" => f64::to_radians, "deg" => f64::to_degrees,
        _ => return None,
    })
}
pub(crate) fn two(name: &str) -> Option<fn(f64, f64) -> f64> {
    Some(match name {
        "atan2" => f64::atan2, "min" => f64::min, "max" => f64::max, "mod" => |a, b| a - b * (a / b).floor(), "pow" => f64::powf, "hypot" => f64::hypot, "logb" => |x, b| x.ln() / b.ln(),
        _ => return None,
    })
}

impl Reader<'_> {
    fn skip(&mut self) {
        while self.s.get(self.at).is_some_and(|c| c.is_whitespace()) {
            self.at += 1;
        }
    }
    fn take(&mut self, word: &str) -> bool {
        self.skip();
        let w: Vec<char> = word.chars().collect();
        let yes = self.s[self.at.min(self.s.len())..].starts_with(&w);
        if yes {
            self.at += w.len();
        }
        yes
    }
    fn need(&mut self, word: &str) -> Result<(), String> {
        if self.take(word) { Ok(()) } else { Err(match self.s.get(self.at) {
            Some(c) => format!("“{word}” should come before “{c}”"),
            None => format!("“{word}” is missing at the end"),
        }) }
    }
    fn chain(&mut self, level: usize) -> Result<(), String> {
        type Op = (&'static str, fn(f64, f64) -> f64);
        const LEVELS: [&[Op]; 5] = [
            &[("||", |a, b| TRUE(a != 0.0 || b != 0.0))],
            &[("&&", |a, b| TRUE(a != 0.0 && b != 0.0))],
            &[("==", |a, b| TRUE(a == b)), ("!=", |a, b| TRUE(a != b)), ("<=", |a, b| TRUE(a <= b)), (">=", |a, b| TRUE(a >= b)), ("<", |a, b| TRUE(a < b)), (">", |a, b| TRUE(a > b))],
            &[("+", |a, b| a + b), ("-", |a, b| a - b), ("−", |a, b| a - b)],
            &[("*", |a, b| a * b), ("×", |a, b| a * b), ("·", |a, b| a * b), ("/", |a, b| a / b), ("÷", |a, b| a / b), ("%", |a, b| a - b * (a / b).floor())],
        ];
        let Some(ops) = LEVELS.get(level) else { return self.sign() };
        self.chain(level + 1)?;
        'more: loop {
            for (word, f) in ops.iter() {
                if self.take(word) {
                    self.chain(level + 1)?;
                    self.out.push(Code::Two(*f));
                    continue 'more;
                }
            }
            return Ok(());
        }
    }
    fn sign(&mut self) -> Result<(), String> {
        self.deep += 1;
        if self.deep > 200 {
            return Err("it is nested too deeply".into());
        }
        if self.take("-") || self.take("−") {
            self.sign()?;
            self.out.push(Code::One(|x| -x));
        } else if self.take("!") {
            self.sign()?;
            self.out.push(Code::One(|x| TRUE(x == 0.0)));
        } else {
            self.take("+");
            self.atom()?;
            // The power binds tighter than the sign before it: -x^2 is -(x²).
            if self.take("^") || self.take("**") {
                self.sign()?;
                self.out.push(Code::Two(f64::powf));
            }
        }
        self.deep -= 1;
        Ok(())
    }
    fn atom(&mut self) -> Result<(), String> {
        self.skip();
        if self.take("(") {
            self.chain(0)?;
            return self.need(")");
        }
        let from = self.at;
        let c = *self.s.get(from).ok_or("it ends too early")?;
        if c.is_ascii_digit() || c == '.' {
            let digit = |k: usize| self.s.get(k).is_some_and(|c| c.is_ascii_digit());
            let mut end = from;
            while digit(end) { end += 1; }
            if self.s.get(end) == Some(&'.') { end += 1; }
            while digit(end) { end += 1; }
            // The "e" of "2exp(x)" is not part of the number.
            if matches!(self.s.get(end), Some('e' | 'E')) {
                let sign = matches!(self.s.get(end + 1), Some('+' | '-')) as usize;
                if digit(end + 1 + sign) {
                    end += 1 + sign;
                    while digit(end) { end += 1; }
                }
            }
            let v = self.s[from..end].iter().collect::<String>().parse().map_err(|_| "a number cannot be read")?;
            self.at = end;
            self.out.push(Code::Num(v));
            return Ok(());
        }
        while self.s.get(self.at).is_some_and(|c| c.is_alphanumeric() || *c == '_') {
            self.at += 1;
        }
        let name: String = self.s[from..self.at].iter().collect();
        if name.is_empty() {
            return Err(format!("“{c}” is not understood"));
        }
        if let Some(k) = self.names.iter().position(|n| *n == name) {
            self.out.push(Code::Var(k));
            return Ok(());
        }
        if name == "if" {
            self.need("(")?;
            for k in 0..3 {
                self.chain(0)?;
                self.need(if k < 2 { "," } else { ")" })?;
            }
            self.out.push(Code::If);
        } else if let Some(f) = one(&name) {
            self.need("(")?;
            self.chain(0)?;
            self.need(")")?;
            self.out.push(Code::One(f));
        } else if let Some(f) = two(&name) {
            self.need("(")?;
            self.chain(0)?;
            self.need(",")?;
            self.chain(0)?;
            self.need(")")?;
            self.out.push(Code::Two(f));
        } else {
            self.out.push(Code::Num(match name.as_str() {
                "pi" | "π" => std::f64::consts::PI,
                "e" => std::f64::consts::E,
                _ => return Err(format!("“{name}” is no variable and no function. The variables are {}", self.names.join(", "))),
            }));
        }
        Ok(())
    }
}

impl Formula {
    pub fn read(text: &str, names: &[&str]) -> Result<Formula, String> {
        let s: Vec<char> = text.chars().collect();
        let mut r = Reader { s: &s, at: 0, names, out: vec![], deep: 0 };
        let bad = |e: String| format!("The formula “{text}” cannot be read: {e}.");
        r.chain(0).map_err(bad)?;
        r.skip();
        if let Some(c) = s.get(r.at) {
            return Err(bad(format!("“{c}” is not expected there")));
        }
        Ok(Formula(r.out))
    }
    pub fn at(&self, vars: &[f64]) -> f64 {
        let mut few = [0.0; 32];
        let mut n = 0;
        for c in &self.0 {
            // Long ones need more room than the small stack.
            if n + 1 >= few.len() {
                return self.slow(vars);
            }
            match c {
                Code::Num(v) => { few[n] = *v; n += 1 }
                Code::Var(k) => { few[n] = vars.get(*k).copied().unwrap_or(0.0); n += 1 }
                Code::One(f) => few[n - 1] = f(few[n - 1]),
                Code::Two(f) => { few[n - 2] = f(few[n - 2], few[n - 1]); n -= 1 }
                Code::If => { few[n - 3] = if few[n - 3] != 0.0 { few[n - 2] } else { few[n - 1] }; n -= 2 }
            }
        }
        few[0]
    }
    fn slow(&self, vars: &[f64]) -> f64 {
        let mut s: Vec<f64> = vec![];
        for c in &self.0 {
            let v = match c {
                Code::Num(v) => *v,
                Code::Var(k) => vars.get(*k).copied().unwrap_or(0.0),
                Code::One(f) => f(s.pop().unwrap()),
                Code::Two(f) => { let b = s.pop().unwrap(); f(s.pop().unwrap(), b) }
                Code::If => { let (b, a, c) = (s.pop().unwrap(), s.pop().unwrap(), s.pop().unwrap()); if c != 0.0 { a } else { b } }
            };
            s.push(v);
        }
        s[0]
    }
}
