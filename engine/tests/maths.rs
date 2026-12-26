//! The mathematics blocks against values known from tables.
use serde_json::{Value as Json, json};
use vicraft_engine::ops::{self, Fun};
use vicraft_engine::value::{Type, Value};

fn all() -> Vec<Json> { serde_json::from_str::<Json>(include_str!("../catalogue.json")).unwrap().as_array().unwrap().clone() }
/// Runs a block as the engine does: inputs by position, missing ones as in the catalogue.
fn tried(kind: &str, given: Json) -> Result<Vec<Json>, String> {
    let list = all();
    let s = list.iter().find(|s| s["kind"] == kind).unwrap_or_else(|| panic!("no block {kind}"));
    let ins: Vec<Value> = s["in"].as_array().unwrap().iter().enumerate().map(|(k, p)| {
        let v = given.get(k).filter(|v| !v.is_null()).unwrap_or(&p["default"]);
        let ty = match p["type"].as_str().unwrap() { "N" => if v.is_array() { "[dbl]" } else { "dbl" }, t => t };
        Value::from_json(&Type::parse(ty).unwrap(), v)
    }).collect();
    let mut out = vec![Value::Empty; s["out"].as_array().unwrap().len()];
    let Some(Fun::More(t, k)) = ops::named(kind) else { panic!("{kind} is not in the tables") };
    ops::more(t, k, &ins.iter().collect::<Vec<_>>(), &mut out)?;
    assert!(out.iter().all(|v| !matches!(v, Value::Empty)), "{kind} leaves an output empty");
    Ok(out.iter().map(Value::to_json).collect())
}
fn run(kind: &str, given: Json) -> Vec<Json> { tried(kind, given).unwrap_or_else(|e| panic!("{kind}: {e}")) }
fn near(a: &Json, b: &Json, by: f64) -> bool {
    match (a, b) {
        (Json::Array(a), Json::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| near(a, b, by)),
        (Json::Number(a), Json::Number(b)) => { let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap()); (a - b).abs() <= by * b.abs().max(1.0) }
        _ => a == b,
    }
}
#[track_caller]
fn is(kind: &str, given: Json, want: Json) { is_by(kind, given, want, 1e-10) }
#[track_caller]
fn is_by(kind: &str, given: Json, want: Json, by: f64) {
    let got = run(kind, given);
    for (k, w) in want.as_array().unwrap().iter().enumerate().filter(|w| !w.1.is_null()) {
        assert!(near(&got[k], w, by), "{kind} output {k}: {} instead of {w}", got[k]);
    }
}

#[test]
fn functions_have_their_known_values() {
    for (k, x, y) in [
        ("sign", -3.0, -1.0), ("trunc", -2.7, -2.0), ("cbrt", -27.0, -3.0), ("asin", 1.0, 1.570_796_326_794_896_6), ("acot", 1.0, 0.785_398_163_397_448_3), ("sinc", 0.0, 1.0), ("wrap_angle", 4.0, 4.0 - std::f64::consts::TAU), ("coth", 1.0, 1.313_035_285_499_331_3), ("asinh", 1.0, 0.881_373_587_019_543),
        ("log2", 8.0, 3.0), ("exp10", 3.0, 1000.0), ("to_db", 10.0, 20.0), ("factorial", 10.0, 3_628_800.0), ("gamma", 0.5, 1.772_453_850_905_516), ("gamma", -1.5, 2.363_271_801_207_354_8), ("gamma", 5.5, 52.342_777_784_553_52), ("ln_gamma", 100.0, 359.134_205_369_575_4), ("digamma", 1.0, -0.577_215_664_901_532_9), ("digamma", 0.5, -1.963_510_026_021_423_5),
        ("erf", 0.5, 0.520_499_877_813_046_5), ("erf", -1.0, -0.842_700_792_949_714_9), ("sin_int", 1.0, 0.946_083_070_367_183), ("cos_int", 1.0, 0.337_403_922_900_968_1), ("exp_int", 1.0, 1.895_117_816_355_936_8), ("exp_int", -2.0, -0.048_900_510_708_061_12), ("elliptic_k", 0.5, 1.854_074_677_301_371_9), ("elliptic_e", 0.5, 1.350_643_881_047_675_5),
    ] { is(k, json!([x]), json!([y])); }
    // Tiny ones keep their digits.
    let q = run("erfc", json!([5.0]))[0].as_f64().unwrap();
    assert!((q / 1.537_459_794_428_034_8e-12 - 1.0).abs() < 1e-10);
    for (k, a, b, y) in [
        ("bessel_j", 0.0, 1.0, 0.765_197_686_557_966_6), ("bessel_j", 1.0, 10.0, 0.043_472_746_168_861_44), ("bessel_y", 0.0, 1.0, 0.088_256_964_215_676_96), ("bessel_y", 1.0, 2.0, -0.107_032_431_540_937_55), ("bessel_i", 0.0, 1.0, 1.266_065_877_752_008_4), ("bessel_i", 1.0, 1.0, 0.565_159_103_992_485), ("bessel_k", 0.0, 1.0, 0.421_024_438_240_708_34), ("bessel_k", 1.0, 1.0, 0.601_907_230_197_234_6),
        ("beta", 2.0, 3.0, 1.0 / 12.0), ("gamma_inc", 2.0, 2.0, 0.593_994_150_290_161_9), ("gcd", 48.0, 36.0, 12.0), ("lcm", 4.0, 6.0, 12.0), ("binomial", 10.0, 3.0, 120.0), ("permutations", 5.0, 2.0, 20.0), ("mod", -1.0, 3.0, 2.0), ("rem", -1.0, 3.0, -1.0), ("root", -8.0, 3.0, -2.0), ("logb", 8.0, 2.0, 3.0), ("round_to", 7.3, 0.5, 7.5),
        ("chebyshev", 3.0, 0.5, -1.0), ("legendre", 2.0, 0.5, -0.125), ("hermite", 3.0, 1.0, -4.0), ("laguerre", 2.0, 1.0, -0.5),
        ("t_cdf", 2.0, 10.0, 0.963_305_982_614_629_9), ("t_inv", 0.975, 10.0, 2.228_138_851_964_938_5), ("chi2_cdf", 3.0, 2.0, 0.776_869_839_851_570_2), ("chi2_inv", 0.95, 1.0, 3.841_458_820_694_124),
    ] { is(k, json!([a, b]), json!([y])); }
    is("normal_cdf", json!([1.96]), json!([0.975_002_104_851_779_5]));
    is("normal_inv", json!([0.975]), json!([1.959_963_984_540_054]));
    is("f_cdf", json!([4.0, 2, 10]), json!([1.0 - (1.0f64 + 0.8).powf(-5.0)]));
    is("binomial_p", json!([3, 10, 0.5]), json!([0.1171875, 0.171875]));
    is("poisson_p", json!([2, 3]), json!([0.224_041_807_655_387_7, 0.423_190_081_126_843_5]));
    is("factors", json!([360]), json!([[2, 2, 2, 3, 3, 5]]));
    is("primes", json!([20]), json!([[2, 3, 5, 7, 11, 13, 17, 19]]));
    is("is_prime", json!([97]), json!([true]));
    is("is_prime", json!([91]), json!([false]));
}

#[test]
fn formulas_are_read_as_people_write_them() {
    for (f, y) in [("2+3*4^2", 50.0), ("-2^2", -4.0), ("2^-1", 0.5), ("2^3^2", 512.0), ("1.5e2 + .5", 150.5), ("2*(x+a)", 10.0), ("if(x > 1, 7, 8)", 7.0), ("x>1 && x<1.5", 0.0), ("max(x, 9) % 4", 1.0), ("cos(pi)", -1.0), ("2*e", 2.0 * std::f64::consts::E), ("7 % 3 * 2", 2.0), ("!0 + 1", 2.0), ("8/2/2", 2.0), ("10-3-2", 5.0), ("3e", f64::NAN)] {
        if y.is_nan() { assert!(tried("formula", json!([f, 2, 3])).is_err()); continue; }
        is("formula", json!([f, 2, 3]), json!([y]));
    }
    is("formula", json!(["x^2", [1, 2, 3]]), json!([[1, 4, 9]]));
    for (f, words) in [("sin(x", "“)” is missing"), ("2*q", "“q” is no variable"), ("", "ends too early"), ("1 2", "“2” is not expected"), ("max(1)", "“,” should come")] {
        let e = tried("formula", json!([f])).unwrap_err();
        assert!(e.contains(words), "{f}: {e}");
    }
    // Deep ones neither fail nor bring the engine down.
    is("formula", json!([format!("{}1{}", "1+(".repeat(60), ")".repeat(60))]), json!([61]));
    assert!(tried("formula", json!(["(".repeat(100_000)])).is_err());
    is("find_zero", json!(["cos(x)-x", 0, 1]), json!([0.739_085_133_215_160_6]));
    is("all_zeros", json!(["sin(x)", 1, 10]), json!([[std::f64::consts::PI, 2.0 * std::f64::consts::PI, 3.0 * std::f64::consts::PI]]));
    is("all_zeros", json!(["1/x", -1, 1.1]), json!([[]]));
    is_by("minimum", json!(["(x-3)^2+1", -10, 10]), json!([3, 1]), 1e-6);
    is_by("minimum_many", json!(["(1-x0)^2+100*(x1-x0^2)^2", [-1, 1]]), json!([[1, 1], 0]), 1e-5);
    is("area_formula", json!(["exp(-x^2)", 0, 1]), json!([0.746_824_132_812_427]));
    is("slope_formula", json!(["sin(x)", 0]), json!([1]));
    // A swing: y'' = -y, once round.
    let r = run("ode", json!([["y1", "-y0"], [1, 0], 0, std::f64::consts::TAU, 100]));
    assert!(near(&r[1][0][100], &json!(1), 1e-10) && near(&r[1][1][50], &json!(0), 1e-10) && r[0].as_array().unwrap().len() == 101);
}

#[test]
fn matrices() {
    let a = json!([[4, 1, 2], [1, 3, 0], [2, 0, 5]]);
    let unit = json!([[1, 0, 0], [0, 1, 0], [0, 0, 1]]);
    is("det", json!([a]), json!([43]));
    let inv = run("inverse", json!([a]))[0].clone();
    is("mat_mul", json!([a, inv]), json!([unit]));
    is("pseudo_inverse", json!([a]), json!([inv]));
    is("solve", json!([a, [7, 4, 7]]), json!([[1, 1, 1]]));
    // More equations than unknowns: the best line through three points.
    is("solve", json!([[[1, 0], [1, 1], [1, 2]], [1, 3, 5]]), json!([[1, 2]]));
    let e = run("eigen", json!([a]));
    let sum: f64 = e[0].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).sum();
    assert!((sum - 12.0).abs() < 1e-12);
    // A·v = λ·v
    let v: Vec<f64> = (0..3).map(|k| e[1][k][0].as_f64().unwrap()).collect();
    is("mat_vec", json!([a, v]), json!([v.iter().map(|x| x * e[0][0].as_f64().unwrap()).collect::<Vec<_>>()]));
    is("eigen_any", json!([[[0, -1], [1, 0]]]), json!([[0, 0], [-1, 1]]));
    let q = run("qr", json!([a]));
    is("mat_mul", json!([q[0], q[1]]), json!([a]));
    let f = run("lu", json!([a]));
    let pa = run("mat_mul", json!([f[2], a]))[0].clone();
    is("mat_mul", json!([f[0], f[1]]), json!([pa]));
    let s = run("svd", json!([[[1, 2, 3], [4, 5, 6]]]));
    is("eigen", json!([[[14, 32], [32, 77]]]), json!([s[1].as_array().unwrap().iter().map(|v| v.as_f64().unwrap().powi(2)).collect::<Vec<_>>()]));
    let l = run("cholesky", json!([a]))[0].clone();
    assert!(near(&l[0][0], &json!(2), 1e-12) && l[0][1] == 0.0);
    is("mat_rank", json!([[[1, 2], [2, 4]]]), json!([1]));
    is("mat_exp", json!([[[0, 1], [-1, 0]]]), json!([[[1f64.cos(), 1f64.sin()], [-1f64.sin(), 1f64.cos()]]]));
    is("mat_power", json!([[[1, 1], [1, 0]], 10]), json!([[[89, 55], [55, 34]]]));
    is("mat_norm", json!([[[3, 0], [0, 4]]]), json!([5]));
    is("kronecker", json!([[[1, 2]], [[1], [3]]]), json!([[[1, 2], [3, 6]]]));
    is("cross", json!([[1, 0, 0], [0, 1, 0]]), json!([[0, 0, 1]]));
    assert!(tried("inverse", json!([[[1, 2], [2, 4]]])).unwrap_err().contains("singular"));
    assert!(tried("mat_mul", json!([[[1, 2]], [[1, 2]]])).unwrap_err().contains("2 columns"));
    assert!(tried("det", json!([[[1, 2, 3], [1, 2]]])).unwrap_err().contains("same length"));
}

#[test]
fn fits_and_interpolation() {
    let x: Vec<f64> = (0..30).map(|k| 100.0 + k as f64 * 0.3).collect();
    let of = |f: &dyn Fn(f64) -> f64| x.iter().map(|x| f(*x)).collect::<Vec<_>>();
    // Far from 0, where plain powers would lose their digits.
    is_by("fit_poly", json!([x, of(&|x| 2.0 - 3.0 * x + 0.5 * x * x), 2]), json!([[2, -3, 0.5], null, 1]), 1e-7);
    let x0: Vec<f64> = x.iter().map(|x| x - 99.0).collect();
    let y = |f: &dyn Fn(f64) -> f64| x0.iter().map(|x| f(*x)).collect::<Vec<_>>();
    is_by("fit_exp", json!([x0, y(&|x| 5.0 * (-0.4 * x).exp() + 2.0), true]), json!([5, -0.4, 2, null, null, 1]), 1e-6);
    is_by("fit_exp", json!([x0, y(&|x| -5.0 * (0.4 * x).exp())]), json!([-5, 0.4, 0]), 1e-8);
    is_by("fit_power", json!([x0, y(&|x| 3.0 * x.powf(1.7))]), json!([3, 1.7]), 1e-8);
    is("fit_log", json!([x0, y(&|x| 1.0 + 2.0 * x.ln())]), json!([1, 2]));
    is_by("fit_gauss", json!([x0, y(&|x| 7.0 * (-0.5 * ((x - 4.0) / 0.8f64).powi(2)).exp() + 1.0)]), json!([7, 4, 0.8, 1, null, null, 1]), 1e-6);
    is_by("fit_formula", json!([x0, y(&|x| 3.0 * (2.0 * x + 0.5).sin()), "a*sin(b*x+c)", [2, 1.95, 0.4]]), json!([[3, 2, 0.5]]), 1e-6);
    let mut out = y(&|x| 2.0 * x + 1.0);
    out[7] = 900.0;
    is_by("fit_robust", json!([x0, out]), json!([2, 1]), 1e-9);
    is("interpolate", json!([[2, 0, 1], [20, 0, 10], [0.5, 1.5, 3], 1, 0]), json!([[5, 15, "NaN"]]));
    is("interpolate", json!([[0, 1, 2, 3], [0, 1, 8, 27], [1, 2], 2]), json!([[1, 8]]));
    is("interpolate_poly", json!([[0, 1, 2, 3], [0, 1, 8, 27], 1.5]), json!([3.375]));
    is("threshold", json!([[0, 1, 4, 9], 2.5]), json!([1.5]));
    is("interpolate_2d", json!([[[0, 1], [2, 3]], 0.5, 0.5]), json!([1.5]));
    is("area_steps", json!([[0, 1, 4, 9, 16], 1, 1]), json!([64.0 / 3.0]));
    is("area_steps", json!([[0, 1, 4, 9], 1, 1]), json!([9]));
    is("area_xy", json!([[0, 1, 3], [0, 1, 3]]), json!([4.5]));
}

#[test]
fn statistics_and_the_rest() {
    let v = json!([2, 4, 4, 4, 5, 5, 7, 9]);
    is("variance", json!([v]), json!([32.0 / 7.0, 4]));
    is("median", json!([v]), json!([4.5]));
    is("mode", json!([v]), json!([4, 3]));
    is("quartiles", json!([[1, 2, 3, 4, 5]]), json!([2, 3, 4, 2]));
    is("skewness", json!([v]), json!([0.65625]));
    is("mean_geo", json!([[1, 10, 100]]), json!([10]));
    is("rank_values", json!([[10, 30, 20, 20]]), json!([[1, 4, 2.5, 2.5]]));
    is("correlation", json!([[1, 2, 3, 4], [1, 3, 2, 5]]), json!([5.5 / 43.75f64.sqrt(), 1.0 - 5.5 / 43.75f64.sqrt(), 0.8]));
    // Known from R: t.test(sleep) and friends.
    let (a, b) = (json!([0.7, -1.6, -0.2, -1.2, -0.1, 3.4, 3.7, 0.8, 0.0, 2.0]), json!([1.9, 0.8, 1.1, 0.1, -0.1, 4.4, 5.5, 1.6, 4.6, 3.4]));
    is_by("t_test_two", json!([a, b]), json!([-1.8608, 0.07939, 17.776]), 1e-4);
    is_by("t_test_two", json!([a, b, 2]), json!([-4.0621, 0.002833, 9]), 1e-4);
    is_by("f_test", json!([a, b]), json!([0.79834, 0.7427]), 1e-4);
    is_by("anova", json!([[a, b]]), json!([3.4626, 0.07919, 1, 18]), 1e-4);
    is_by("chi2_test", json!([[10, 20, 30], [20, 20, 20]]), json!([10, 0.006737947, 2]), 1e-8);
    is_by("confidence", json!([a]), json!([-0.5297804, 0.75, 2.0297804]), 1e-6);
    is("poly_roots", json!([[-6, 11, -6, 1]]), json!([[1, 2, 3], [0, 0, 0]]));
    is("quadratic", json!([1, 2, 5]), json!([[-1, -1], [-2, 2]]));
    is("poly_div", json!([[-6, 11, -6, 1], [-1, 1]]), json!([[6, -5, 1], [0]]));
    is("poly_from_roots", json!([[1, 2]]), json!([[2, -3, 1]]));
    is("polygon", json!([[0, 4, 4, 0], [0, 0, 3, 3]]), json!([12, 14, 2, 1.5]));
    is("inside_polygon", json!([[0, 4, 4, 0], [0, 0, 3, 3], 1, 1]), json!([true]));
    is("rotate_2d", json!([[1], [0], 90]), json!([[0], [1]]));
    is("rotate_3d", json!([[1, 0, 0], 0, 0, 90]), json!([[0, 1, 0]]));
    is("to_polar", json!([1, 1]), json!([2f64.sqrt(), 0.785_398_163_397_448_3]));
    is("range", json!([0, 1, 0.1]), json!([[0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0]]));
    is("logspace", json!([1, 100, 3]), json!([[1, 10, 100]]));
    // Many at once: as JSON only the first 200 would come.
    let many = |kind: &str, x: &[f64]| {
        let x: Vec<Value> = x.iter().map(|v| Value::Num(*v)).collect();
        let (Some(Fun::More(t, k)), mut out) = (ops::named(kind), vec![Value::Empty]) else { panic!() };
        ops::more(t, k, &x.iter().collect::<Vec<_>>(), &mut out).unwrap();
        let v = out[0].floats().into_owned();
        let m = v.iter().sum::<f64>() / v.len() as f64;
        (m, v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / v.len() as f64)
    };
    for (kind, x, mean, var) in [("rand_normal", vec![2e5, 5.0, 2.0], 5.0, 4.0), ("rand_uniform", vec![2e5, 0.0, 6.0], 3.0, 3.0), ("rand_exp", vec![2e5, 2.0], 2.0, 4.0), ("rand_poisson", vec![2e5, 3.0], 3.0, 3.0), ("rand_poisson", vec![2e5, 900.0], 900.0, 900.0)] {
        let (m, v) = many(kind, &x);
        assert!((m - mean).abs() < 0.03 * f64::sqrt(var) && (v / var - 1.0).abs() < 0.05, "{kind}: mean {m}, variance {v}");
    }
}

/// Nothing of what may come in — nothing at all, one, not a number — brings
/// the engine down, and no output stays empty.
#[test]
fn odd_values_do_no_harm() {
    for s in all().iter().filter(|s| matches!(s["kind"].as_str().and_then(ops::named), Some(Fun::More(..)))) {
        let kind = s["kind"].as_str().unwrap();
        // Blocks for any type are tried with programs, in tests/clusters.rs.
        if s["in"].as_array().unwrap().iter().any(|p| { let t = p["type"].as_str().unwrap(); t != "N" && Type::parse(t).is_none() }) { continue }
        for odd in 0..4 {
            let given: Vec<Json> = s["in"].as_array().unwrap().iter().map(|p| match (p["type"].as_str().unwrap(), odd) {
                ("[dbl]", 0) => json!([]), ("[dbl]", 1) => json!([1]), ("[dbl]", 2) => json!([null, 1, null, 1]), ("[dbl]", _) => json!([1, 1, 1, 1]),
                ("[[dbl]]", 0) => json!([]), ("[[dbl]]", 1) => json!([[]]), ("[[dbl]]", 2) => json!([[null, 1], [1, 1]]), ("[[dbl]]", _) => json!([[1, 1], [1]]),
                ("[str]", _) => json!(["y0"]), ("str", 0) => json!(""), ("str", _) => json!("x"),
                ("i32", 0) => json!(0), ("i32", 1) => json!(-1), ("i32", _) => p["default"].clone(),
                ("N" | "dbl", 0) => json!(0), ("N" | "dbl", 1) => json!(-1), ("N" | "dbl", 2) => json!(null), _ => p["default"].clone(),
            }).collect();
            let from = std::time::Instant::now();
            let _ = tried(kind, json!(given));
            assert!(from.elapsed().as_secs() < 5, "{kind} takes very long with {given:?}");
        }
    }
}

#[test]
fn signals_are_made_and_measured() {
    let near1 = |a: &Json, b: f64, by: f64| assert!((a.as_f64().unwrap() - b).abs() <= by, "{a} instead of {b}");
    // The strongest tone, between two lines of the FFT.
    let v: Vec<f64> = (0..1000).map(|k| 2.5 * (std::f64::consts::TAU * 50.37 * k as f64 / 1000.0 + 0.5).sin() + 1.0).collect();
    is_by("sig_tone", json!([v, 1000]), json!([50.37, 2.5, 0.5f64.to_degrees(), 1]), 1e-9);
    let v: Vec<f64> = (0..4000).map(|k| { let t = std::f64::consts::TAU * 100.0 * k as f64 / 4000.0; t.sin() + 0.03 * (2.0 * t).sin() + 0.04 * (3.0 * t).sin() }).collect();
    let d = run("sig_distortion", json!([v, 4000]));
    near1(&d[0], 100.0, 1e-3); near1(&d[1], 5.0, 1e-3);
    assert!(d[2].as_f64().unwrap() > 90.0); near1(&d[3], 26.02, 0.01);
    let s = run("sig_square", json!([200, 2, 10, 1000, 0, 25]))[0].clone();
    assert!(s[0] == 2.0 && s[24] == 2.0 && s[25] == -2.0 && s[99] == -2.0 && s[100] == 2.0);
    let up: Vec<f64> = (0..400).map(|k| match k % 100 { t @ 0..=9 => t as f64 / 10.0, 10..=39 => 1.0, t @ 40..=49 => 1.0 - (t - 40) as f64 / 10.0, _ => 0.0 }).collect();
    is_by("sig_transitions", json!([up, 1000]), json!([0, 1, 0.1, 10, 40, 0.04, 0.008, 0.008]), 1e-9);
    is("sig_crossings", json!([[-1, 1, -1, 1], 0]), json!([[0.5, 2.5], 2]));
    is("sig_trigger", json!([[0, 0, 1, 2], 0.5]), json!([[1, 2], true, 1.5]));
    is("sig_limits", json!([[1, 5, 2], [0], [4]]), json!([false, [1]]));
    is("sig_triangle", json!([4, 1, 1, 4]), json!([[0, 1, 0, -1]]));
    // Between samples it goes by the shape of the top, so not to the last digit.
    is_by("sig_find_delay", json!([[0, 1, 3, 1, 0, 0, 0, 0], [0, 0, 0, 0, 1, 3, 1, 0], 10]), json!([0.3]), 0.02);
}

#[test]
fn signals_are_changed_and_come_back() {
    is("sig_convolve", json!([[1, 2, 3], [0, 1, 0.5]]), json!([[0, 1, 2.5, 4, 1.5]]));
    // Long ones go through the FFT; the same must come out.
    let (a, b): (Vec<f64>, Vec<f64>) = ((0..90).map(|k| ((k * k) % 17) as f64).collect(), (0..60).map(|k| ((k * 7) % 11) as f64).collect());
    let c = run("sig_convolve", json!([a, b]))[0].clone();
    let want: f64 = (0..60).map(|j| a[70 - j] * b[j]).sum();
    assert!(near(&c[70], &json!(want), 1e-10));
    is_by("sig_deconvolve", json!([c, b]), json!([a]), 1e-6);
    let x = json!([1, 4, -2, 0.5, 3, 7, -1, 2, 2, 0, 5, 1, 1, 9, 3, 4]);
    let f = run("sig_fft_complex", json!([x]));
    is("sig_ifft", json!([f[0], f[1]]), json!([x]));
    is("sig_dct", json!([[1, 2, 3]]), json!([[6.0 / 3f64.sqrt(), -2f64.sqrt(), 0]]));
    is("sig_idct", json!([run("sig_dct", json!([x]))[0]]), json!([x]));
    for k in 0..3 { is("sig_wavelet_back", json!([run("sig_wavelet", json!([x, k, 2]))[0], k]), json!([x])); }
    is("sig_walsh", json!([[1, 1, -1, -1]]), json!([[0, 0, 1, 0]]));
    is("sig_unwrap", json!([[170, -170, -150, 170], 1]), json!([[170, 190, 210, 170]]));
    is("sig_shift", json!([[1, 2, 3], 1]), json!([[0, 1, 2]]));
    is("sig_shift", json!([[1, 2, 3], -1, true]), json!([[2, 3, 1]]));
    is("sig_detrend", json!([[1, 3, 5]]), json!([[0, 0, 0], 2, 1]));
    let slow: Vec<f64> = (0..200).map(|k| (std::f64::consts::TAU * 3.0 * k as f64 / 200.0).sin()).collect();
    let r = run("sig_resample", json!([slow, 200, 100]))[0].clone();
    assert!((20..80).all(|k| (r[k].as_f64().unwrap() - slow[2 * k]).abs() < 1e-3));
    let h = run("sig_hilbert", json!([slow, 200]));
    assert!(near(&h[0][100], &json!(1), 1e-9) && near(&h[2][100], &json!(3), 1e-9));
}

#[test]
fn filters_have_the_shape_they_are_named_for() {
    // The gain at a frequency, with half the rate at point 500.
    let gain = |band: i32, design: i32, lo: f64, hi: f64, order: i32, at: &[f64]| -> Vec<f64> {
        at.iter().map(|f| { let f = f.max(1e-9); let points = 1001.0; let _ = points; let s = vicraft_engine::filters::design(&vicraft_engine::filters::Ask { band, design, order: order as usize, low: lo / 1000.0, high: hi / 1000.0, ripple: 1.0, stop: 50.0 }).unwrap(); 20.0 * vicraft_engine::filters::answer(&s, f / 1000.0).norm().log10() }).collect()
    };
    let about = |v: f64, want: f64, by: f64, what: &str| assert!((v - want).abs() < by, "{what}: {v} dB instead of {want}");
    for order in 1..=9 {
        for design in [0, 3] {
            let g = gain(0, design, 100.0, 0.0, order, &[0.0, 100.0, 400.0]);
            about(g[0], 0.0, 1e-6, "low-pass at 0"); about(g[1], -3.0103, 1e-3, "low-pass at its edge");
            let g = gain(1, design, 100.0, 0.0, order, &[500.0, 100.0]);
            about(g[0], 0.0, 1e-6, "high-pass at the top"); about(g[1], -3.0103, 1e-3, "high-pass at its edge");
            let g = gain(2, design, 100.0, 200.0, order, &[100.0, 200.0]);
            about(g[0], -3.0103, 1e-3, "band-pass, low edge"); about(g[1], -3.0103, 1e-3, "band-pass, high edge");
            let g = gain(3, design, 100.0, 200.0, order, &[0.0, 100.0, 200.0]);
            about(g[0], 0.0, 1e-6, "band-stop at 0"); about(g[1], -3.0103, 1e-3, "band-stop, low edge"); about(g[2], -3.0103, 1e-3, "band-stop, high edge");
        }
        // Chebyshev and elliptic: 1 dB at the edge and never more before it; 50 dB beyond.
        let inside: Vec<f64> = (0..=200).map(|k| k as f64 / 2.0).collect();
        for design in [1, 4] {
            about(gain(0, design, 100.0, 0.0, order, &[100.0])[0], -1.0, 1e-3, "ripple at the edge");
            assert!(gain(0, design, 100.0, 0.0, order, &inside).iter().all(|g| *g < 1e-6 && *g > -1.0 - 1e-6), "{design} of order {order} leaves its band");
        }
        if order > 1 {
            let out: Vec<f64> = (100..500).map(f64::from).collect();
            let g = gain(0, 2, 100.0, 0.0, order, &out);
            about(g[0], -50.0, 1e-3, "inverse Chebyshev at its edge");
            assert!(g.iter().all(|g| *g < -50.0 + 1e-3));
        }
    }
    // The elliptic one of order 5 is beyond 50 dB soon after its edge; Butterworth is not.
    let far: Vec<f64> = (150..500).map(f64::from).collect();
    assert!(gain(0, 4, 100.0, 0.0, 5, &far).iter().all(|g| *g < -49.9) && gain(0, 0, 100.0, 0.0, 5, &[150.0])[0] > -25.0);
    // On a real signal: 5 Hz stays, 200 Hz goes, and nothing is delayed.
    let tone = |f: f64| (0..200).map(|k| (std::f64::consts::TAU * f * k as f64 / 1000.0).sin()).collect::<Vec<_>>();
    let mix: Vec<f64> = tone(10.0).iter().zip(tone(200.0)).map(|(a, b)| a + b).collect();
    for (kind, given) in [("sig_iir", json!([mix, 0, 0, 1000, 50, 100, 4, 0.5, 60, true])), ("sig_fir", json!([mix, 0, 1000, 50])), ("sig_band", json!([mix, 1000, 0, 50]))] {
        let y = run(kind, given)[0].clone();
        assert!((60..140).all(|k| (y[k].as_f64().unwrap() - tone(10.0)[k]).abs() < 0.02), "{kind} does not give the slow tone back");
    }
    is("sig_iir_apply", json!([[1, 0, 0, 0], [1], [1, -0.5]]), json!([[1, 0.5, 0.25, 0.125]]));
    is("sig_median", json!([[1, 1, 9, 1, 1], 3]), json!([[1, 1, 1, 1, 1]]));
    let cubic: Vec<f64> = (0..20).map(|k| (k as f64).powi(3)).collect();
    is_by("sig_savgol", json!([cubic, 7, 3]), json!([cubic]), 1e-9);
    is_by("sig_savgol", json!([cubic, 7, 3, 1]), json!([(0..20).map(|k| 3.0 * (k as f64).powi(2)).collect::<Vec<_>>()]), 1e-9);
    is("sig_hampel", json!([[1, 1.1, 0.9, 50, 1, 1.1, 0.9], 7, 3]), json!([[1, 1.1, 0.9, 1, 1, 1.1, 0.9], 1]));
    let hill: Vec<f64> = (0..200).map(|k| 5.0 + 0.02 * k as f64 + 10.0 * (-0.5 * ((k as f64 - 100.0) / 4.0f64).powi(2)).exp()).collect();
    let flat = run("sig_baseline", json!([hill, 5, 0.001]))[0].clone();
    assert!(near(&flat[100], &json!(10), 0.02) && flat[20].as_f64().unwrap().abs() < 0.1);
}

#[test]
fn spectra_have_the_right_size() {
    let v: Vec<f64> = (0..1024).map(|k| 3.0 * (std::f64::consts::TAU * 128.0 * k as f64 / 1024.0).cos()).collect();
    let a = run("sig_amp_phase", json!([v, 1024, 5]));
    assert!(near(&a[0][128], &json!(128), 1e-12) && near(&a[1][128], &json!(3), 1e-9) && a[2][128].as_f64().unwrap().abs() < 1e-6);
    is("sig_goertzel", json!([v, 1024, 128]), json!([3, 0]));
    is_by("sig_zoom", json!([v, 1024, 127, 129, 3]), json!([null, [1.5, 3, 1.5]]), 1e-9);
    // The area under the density is the mean square.
    let ask = |kind: &str, x: Vec<Value>, outs: usize| { let Some(Fun::More(t, k)) = ops::named(kind) else { panic!() }; let mut out = vec![Value::Empty; outs]; ops::more(t, k, &x.iter().collect::<Vec<_>>(), &mut out).unwrap(); out };
    let noise = ask("sig_gnoise", vec![Value::Int(100_000), Value::Num(2.0)], 1).remove(0);
    let p = ask("sig_power", vec![noise.clone(), Value::Num(1000.0), Value::Int(1000), Value::Int(1)], 3);
    let sum: f64 = p[1].floats().iter().sum();
    assert!((sum - 4.0).abs() < 0.15, "{sum}");
    let pink = ask("sig_pink", vec![Value::Int(100_000), Value::Num(1.0), Value::Num(1.0)], 1).remove(0);
    let p = ask("sig_power", vec![pink, Value::Num(1000.0), Value::Int(1000), Value::Int(1)], 3)[1].floats().into_owned();
    let mean = |a: usize, b: usize| p[a..b].iter().sum::<f64>() / (b - a) as f64;
    assert!((mean(10, 20) / mean(100, 200) - 10.0).abs() < 2.0);
    // A system that halves and turns round.
    let y = Value::nums(noise.floats().iter().map(|v| -0.5 * v).collect());
    let h = ask("sig_transfer", vec![noise, y, Value::Num(1000.0), Value::Int(256), Value::Int(1)], 4);
    assert!((h[1].floats()[50] + 6.0206).abs() < 1e-3 && (h[2].floats()[50].abs() - 180.0).abs() < 1e-6 && (h[3].floats()[50] - 1.0).abs() < 1e-9);
    let s = run("sig_spectrogram", json!([v, 1024, 128, 50, 1, false]));
    assert!(near(&s[0][16][3], &json!(3), 1e-9) && s[0].as_array().unwrap().len() == 65);
    let o = ask("sig_octaves", vec![Value::nums((0..44100).map(|k| (std::f64::consts::TAU * 1000.0 * k as f64 / 44100.0).sin()).collect()), Value::Num(44100.0), Value::Int(1)], 2);
    let k = o[0].floats().iter().position(|f| *f == 1000.0).unwrap();
    assert!((o[1].floats()[k] + 3.01).abs() < 0.02);
}
