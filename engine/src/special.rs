//! Special functions and the common distributions.
use std::f64::consts::{PI, SQRT_2, TAU};
const EULER: f64 = 0.577_215_664_901_532_9;

/// sin(x)/x
pub fn sinc(x: f64) -> f64 {
    if x == 0.0 { 1.0 } else { x.sin() / x }
}
/// The integral from a to b: pieces with 8 points (Gauss) each.
pub fn area(f: impl Fn(f64) -> f64, a: f64, b: f64, pieces: usize) -> f64 {
    const X: [f64; 4] = [0.183_434_642_495_649_8, 0.525_532_409_916_329, 0.796_666_477_413_626_7, 0.960_289_856_497_536_3];
    const W: [f64; 4] = [0.362_683_783_378_362, 0.313_706_645_877_887_3, 0.222_381_034_453_374_48, 0.101_228_536_290_376_26];
    let h = (b - a) / pieces as f64 / 2.0;
    (0..pieces).map(|k| {
        let m = a + (2 * k + 1) as f64 * h;
        X.iter().zip(W).map(|(x, w)| w * (f(m - x * h) + f(m + x * h))).sum::<f64>()
    }).sum::<f64>() * h
}

/// The logarithm of |Γ(x)| (Lanczos).
pub fn ln_gamma(x: f64) -> f64 {
    const C: [f64; 9] = [0.999_999_999_999_809_9, 676.520_368_121_885_1, -1259.139_216_722_402_8, 771.323_428_777_653_1, -176.615_029_162_140_6, 12.507_343_278_686_905, -0.138_571_095_265_720_12, 9.984_369_578_019_572e-6, 1.505_632_735_149_311_6e-7];
    if x < 0.5 {
        return (PI / (PI * x).sin().abs()).ln() - ln_gamma(1.0 - x);
    }
    let x = x - 1.0;
    let t = x + 7.5;
    let sum = C[0] + C[1..].iter().enumerate().map(|(k, c)| c / (x + 1.0 + k as f64)).sum::<f64>();
    0.5 * TAU.ln() + (x + 0.5) * t.ln() - t + sum.ln()
}
pub fn gamma(x: f64) -> f64 {
    if x == x.floor() {
        if x <= 0.0 {
            return f64::NAN;
        }
        if x <= 171.0 {
            return (1..x as u32).map(f64::from).product();
        }
    }
    let v = ln_gamma(x).exp();
    // Below zero the sign changes from one whole number to the next.
    if x < 0.0 && x.floor().rem_euclid(2.0) == 1.0 { -v } else { v }
}
pub fn digamma(mut x: f64) -> f64 {
    if x <= 0.0 {
        return if x == x.floor() { f64::NAN } else { digamma(1.0 - x) - PI / (PI * x).tan() };
    }
    let mut d = 0.0;
    while x < 10.0 {
        d -= 1.0 / x;
        x += 1.0;
    }
    let q = 1.0 / (x * x);
    d + x.ln() - 0.5 / x - q * (1.0 / 12.0 - q * (1.0 / 120.0 - q * (1.0 / 252.0 - q * (1.0 / 240.0 - q / 132.0))))
}
pub fn beta(a: f64, b: f64) -> f64 {
    (ln_gamma(a) + ln_gamma(b) - ln_gamma(a + b)).exp()
}
pub fn choose(n: f64, k: f64) -> f64 {
    let (n, k) = (n.round(), k.round());
    if k < 0.0 || k > n {
        return 0.0;
    }
    let k = k.min(n - k);
    if k > 1000.0 {
        return (ln_gamma(n + 1.0) - ln_gamma(k + 1.0) - ln_gamma(n - k + 1.0)).exp();
    }
    (0..k as u64).fold(1.0, |c, i| c * (n - i as f64) / (i as f64 + 1.0)).round()
}
/// Regularised incomplete gamma: P(a, x) and Q = 1 − P, each to full precision.
pub fn gamma_pq(a: f64, x: f64) -> (f64, f64) {
    if !(a > 0.0 && x >= 0.0) {
        return (f64::NAN, f64::NAN);
    }
    if x == 0.0 {
        return (0.0, 1.0);
    }
    if x.is_infinite() {
        return (1.0, 0.0);
    }
    let front = (a * x.ln() - x - ln_gamma(a)).exp();
    if x < a + 1.0 {
        let (mut term, mut sum, mut n) = (1.0 / a, 1.0 / a, a);
        for _ in 0..10_000 {
            n += 1.0;
            term *= x / n;
            sum += term;
            if term < sum * 1e-17 { break; }
        }
        (sum * front, 1.0 - sum * front)
    } else {
        let mut b = x + 1.0 - a;
        let (mut c, mut d) = (1e300, 1.0 / b);
        let mut h = d;
        for i in 1..10_000 {
            let an = -(i as f64) * (i as f64 - a);
            b += 2.0;
            d = 1.0 / nonzero(an * d + b);
            c = nonzero(b + an / c);
            h *= d * c;
            if (d * c - 1.0).abs() < 1e-16 { break; }
        }
        (1.0 - front * h, front * h)
    }
}
fn nonzero(x: f64) -> f64 {
    if x.abs() < 1e-300 { 1e-300 } else { x }
}
pub fn erf(x: f64) -> f64 {
    if x == 0.0 { 0.0 } else { gamma_pq(0.5, x * x).0 * x.signum() }
}
pub fn erfc(x: f64) -> f64 {
    let (p, q) = gamma_pq(0.5, x * x);
    if x >= 0.0 { q } else { 1.0 + p }
}
/// Regularised incomplete beta I_x(a, b).
pub fn beta_i(x: f64, a: f64, b: f64) -> f64 {
    if !(a > 0.0 && b > 0.0 && (0.0..=1.0).contains(&x)) {
        return f64::NAN;
    }
    if x == 0.0 || x == 1.0 {
        return x;
    }
    if x > (a + 1.0) / (a + b + 2.0) {
        return 1.0 - beta_i(1.0 - x, b, a);
    }
    let front = (a * x.ln() + b * (-x).ln_1p() - ln_gamma(a) - ln_gamma(b) + ln_gamma(a + b)).exp() / a;
    let (mut c, mut d) = (1.0, 1.0 / nonzero(1.0 - (a + b) * x / (a + 1.0)));
    let mut h = d;
    for m in 1..10_000 {
        let m = m as f64;
        for n in [m * (b - m) * x / ((a + 2.0 * m - 1.0) * (a + 2.0 * m)), -(a + m) * (a + b + m) * x / ((a + 2.0 * m) * (a + 2.0 * m + 1.0))] {
            d = 1.0 / nonzero(1.0 + n * d);
            c = nonzero(1.0 + n / c);
            h *= d * c;
        }
        if (d * c - 1.0).abs() < 1e-16 { break; }
    }
    front * h
}

/// Bessel functions of whole order, from their integrals. For the first two
/// the integrand is periodic, so equal steps give full precision.
pub fn bessel_j(n: f64, x: f64) -> f64 {
    let (n, m) = (n.round(), (x.abs() + n.abs()) as usize * 2 + 60);
    if m > 1_000_000 { return f64::NAN; }
    (0..m).map(|k| { let a = TAU * k as f64 / m as f64; (n * a - x * a.sin()).cos() }).sum::<f64>() / m as f64
}
pub fn bessel_i(n: f64, x: f64) -> f64 {
    let (n, m) = (n.round(), (x.abs() + n.abs()) as usize * 2 + 60);
    if m > 1_000_000 { return f64::NAN; }
    (0..m).map(|k| { let a = TAU * k as f64 / m as f64; (x * a.cos()).exp() * (n * a).cos() }).sum::<f64>() / m as f64
}
pub fn bessel_y(n: f64, x: f64) -> f64 {
    let n = n.round();
    if n < 0.0 { return bessel_y(-n, x) * if n % 2.0 == 0.0 { 1.0 } else { -1.0 }; }
    if x <= 0.0 { return if x == 0.0 { f64::NEG_INFINITY } else { f64::NAN }; }
    if x + n > 1e5 { return f64::NAN; }
    let wave = area(|a| (x * a.sin() - n * a).sin(), 0.0, PI, 12 + (x + n) as usize);
    let twin = if n % 2.0 == 0.0 { 1.0 } else { -1.0 };
    let end = ((750.0 + 40.0 * n) / x).asinh();
    let tail = area(|t| (n * t - x * t.sinh()).exp() + twin * (-n * t - x * t.sinh()).exp(), 0.0, end, 120);
    (wave - tail) / PI
}
pub fn bessel_k(n: f64, x: f64) -> f64 {
    if x <= 0.0 { return if x == 0.0 { f64::INFINITY } else { f64::NAN }; }
    let n = n.round().abs();
    let end = ((750.0 + 40.0 * n) / x + 1.0).acosh();
    area(|t| 0.5 * ((n * t - x * t.cosh()).exp() + (-n * t - x * t.cosh()).exp()), 0.0, end, 120)
}
/// Sine integral.
pub fn si(x: f64) -> f64 {
    if x.abs() > 1e6 { return x.signum() * PI / 2.0; }
    area(sinc, 0.0, x, 4 + x.abs() as usize)
}
/// Cosine integral.
pub fn ci(x: f64) -> f64 {
    if x <= 0.0 { return f64::NAN; }
    if x > 1e6 { return 0.0; }
    EULER + x.ln() + area(|t| if t == 0.0 { 0.0 } else { -2.0 * (t / 2.0).sin().powi(2) / t }, 0.0, x, 4 + x as usize)
}
/// Exponential integral Ei.
pub fn ei(x: f64) -> f64 {
    if x == 0.0 { return f64::NEG_INFINITY; }
    if x > 700.0 { return f64::INFINITY; }
    if x < -1.0 {
        // E1 as an integral that loses no digits.
        return -area(|t| { let u = t / (1.0 - t); (x * (1.0 + u)).exp() / (1.0 + u) / ((1.0 - t) * (1.0 - t)) }, 0.0, 1.0, 200);
    }
    EULER + x.abs().ln() + area(|t| if t == 0.0 { 1.0 } else { t.exp_m1() / t }, 0.0, x, 8 + x.abs() as usize)
}
/// Complete elliptic integrals of the first and second kind; `m` is k².
pub fn elliptic(m: f64) -> (f64, f64) {
    if m == 1.0 { return (f64::INFINITY, 1.0); }
    if m.is_nan() || m > 1.0 { return (f64::NAN, f64::NAN); }
    let (mut a, mut g, mut c2, mut two) = (1.0f64, (1.0 - m).sqrt(), m / 2.0, 0.5);
    for _ in 0..40 {
        let c = (a - g) / 2.0;
        (a, g) = ((a + g) / 2.0, (a * g).sqrt());
        two *= 2.0;
        c2 += two * c * c;
        if c.abs() < 1e-16 { break; }
    }
    let k = PI / (2.0 * a);
    (k, k * (1.0 - c2))
}
/// Polynomials by their three-term rules.
pub fn chebyshev(n: f64, x: f64) -> f64 { rule(n, x, x, |_, x, a, b| 2.0 * x * a - b) }
pub fn legendre(n: f64, x: f64) -> f64 { rule(n, x, x, |k, x, a, b| ((2.0 * k + 1.0) * x * a - k * b) / (k + 1.0)) }
pub fn hermite(n: f64, x: f64) -> f64 { rule(n, x, 2.0 * x, |k, x, a, b| 2.0 * x * a - 2.0 * k * b) }
pub fn laguerre(n: f64, x: f64) -> f64 { rule(n, x, 1.0 - x, |k, x, a, b| ((2.0 * k + 1.0 - x) * a - k * b) / (k + 1.0)) }
fn rule(n: f64, x: f64, first: f64, next: fn(f64, f64, f64, f64) -> f64) -> f64 {
    let n = n.round();
    if !(0.0..=100_000.0).contains(&n) { return f64::NAN; }
    let (mut b, mut a) = (1.0, first);
    if n == 0.0 { return 1.0; }
    for k in 1..n as usize {
        (b, a) = (a, next(k as f64, x, a, b));
    }
    a
}

pub fn normal_pdf(z: f64) -> f64 { (-z * z / 2.0).exp() / TAU.sqrt() }
pub fn normal_cdf(z: f64) -> f64 { erfc(-z / SQRT_2) / 2.0 }
pub fn t_cdf(t: f64, n: f64) -> f64 {
    let tail = beta_i(n / (n + t * t), n / 2.0, 0.5) / 2.0;
    if t > 0.0 { 1.0 - tail } else { tail }
}
pub fn chi2_cdf(x: f64, n: f64) -> f64 { if x <= 0.0 { 0.0 } else { gamma_pq(n / 2.0, x / 2.0).0 } }
/// The part above x: small ones keep their digits.
pub fn chi2_tail(x: f64, n: f64) -> f64 { if x <= 0.0 { 1.0 } else { gamma_pq(n / 2.0, x / 2.0).1 } }
pub fn f_cdf(x: f64, n: f64, d: f64) -> f64 { if x <= 0.0 { 0.0 } else { beta_i(n * x / (n * x + d), n / 2.0, d / 2.0) } }
pub fn f_tail(x: f64, n: f64, d: f64) -> f64 { if x <= 0.0 { 1.0 } else { beta_i(d / (n * x + d), d / 2.0, n / 2.0) } }
/// Where a rising distribution reaches p.
pub fn inverse(p: f64, positive: bool, cdf: impl Fn(f64) -> f64) -> f64 {
    if !(0.0..=1.0).contains(&p) { return f64::NAN; }
    if p == 0.0 { return if positive { 0.0 } else { f64::NEG_INFINITY }; }
    if p == 1.0 { return f64::INFINITY; }
    let (mut lo, mut hi) = (if positive { 0.0 } else { -1.0 }, 1.0);
    while !positive && cdf(lo) > p && lo > -1e300 { lo *= 2.0; }
    while cdf(hi) < p && hi < 1e300 { hi *= 2.0; }
    for _ in 0..200 {
        let m = (lo + hi) / 2.0;
        if m == lo || m == hi { break; }
        if cdf(m) < p { lo = m } else { hi = m }
    }
    (lo + hi) / 2.0
}
