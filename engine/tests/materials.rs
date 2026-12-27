//! The materials examples against what is known: exact answers, laws and
//! published values. Each runs the very text that the example has.
use serde_json::Value as Json;
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use vicraft_engine::{script::Script, value::{Type, Value}};

struct Sim { script: Script, ins: Vec<String>, outs: Vec<String> }
impl Sim {
    /// `fields`: which inputs are arrays, and of how many dimensions.
    fn open(file: &str, fields: &[(&str, usize)]) -> Sim {
        let d: Json = serde_json::from_str(&std::fs::read_to_string(format!("{}/../examples/mat-{file}.vicraft", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
        let p = &d["nodes"].as_array().unwrap().iter().find(|n| n["kind"] == "formula_node").unwrap()["props"];
        let list = |k: &str| p[k].as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect::<Vec<_>>();
        let (ins, outs) = (list("ins"), list("outs"));
        let types: Vec<(String, Type)> = ins.iter().map(|n| (n.clone(), match fields.iter().find(|f| f.0 == n) { Some((_, 1)) => Type::Dbl.arr(), Some(_) => Type::Dbl.arr().arr(), None => Type::Dbl })).collect();
        Sim { script: Script::read(p["code"].as_str().unwrap(), &types, &outs).unwrap(), ins, outs }
    }
    fn run(&self, have: &HashMap<String, Value>) -> HashMap<String, Value> {
        let x: Vec<&Value> = self.ins.iter().map(|n| have.get(n).unwrap_or_else(|| panic!("{n} is not given"))).collect();
        self.outs.iter().cloned().zip(self.script.run(&x, &AtomicBool::new(false)).unwrap()).collect()
    }
    /// Turns of the loop; what has the name of an input goes back in.
    fn turns(&self, start: &[(&str, Value)], from: usize, n: usize, mut each: impl FnMut(&HashMap<String, Value>)) -> HashMap<String, Value> {
        let mut have: HashMap<String, Value> = start.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
        have.insert("again".into(), Value::Num(0.0));
        let mut last = HashMap::new();
        for k in from..from + n {
            have.insert("turn".into(), Value::Num(k as f64));
            last = self.run(&have);
            for (k, v) in &last { have.insert(k.clone(), v.clone()); }
            each(&last);
        }
        last
    }
}
fn num(v: f64) -> Value { Value::Num(v) }
fn grid(rows: usize, cols: usize, v: f64) -> Value { Value::array(&Type::Dbl.arr(), (0..rows).map(|_| Value::nums(vec![v; cols])).collect()) }
fn list(v: &Value) -> Vec<f64> { match v { Value::Nums(v) => v.to_vec(), v => panic!("{v:?}") } }
fn near(what: &str, got: f64, want: f64, by: f64) { println!("{what}: {got:.4}, known {want:.4}"); assert!((got - want).abs() <= by, "{what}: {got}, not {want} ± {by}"); }
fn sum(v: &[f64]) -> f64 { v.iter().sum() }

#[test]
fn ising_magnet() {
    let s = Sim::open("ising", &[("s", 2)]);
    for (t, want) in [(1.5, 0.98650), (2.0, 0.91132)] { // Onsager and Yang
        let (mut m, mut k) = (0.0, 0);
        s.turns(&[("s", grid(80, 80, 1.0)), ("T", num(t)), ("H", num(0.0)), ("sweeps", num(4.0))], 1, 60, |o| { k += 1; if k > 20 { m += o["m"].num() / 40.0 } });
        near(&format!("magnetisation at T = {t}"), m, want, 0.012);
    }
    let mut e = 0.0;
    let mut k = 0;
    s.turns(&[("s", grid(80, 80, 1.0)), ("T", num(4.0)), ("H", num(0.0)), ("sweeps", num(4.0))], 0, 60, |o| { k += 1; if k > 20 { e += o["e"].num() / 40.0 } });
    near("energy at T = 4", e, -0.5573, 0.02); // Onsager's integral, worked out apart
}

#[test]
fn atoms_that_wander() {
    let s = Sim::open("walk", &[("pos", 1)]);
    for drift in [0.0, 0.1] {
        let o = s.turns(&[("pos", Value::nums(vec![9.0; 20000])), ("t", num(0.0)), ("jumps", num(50.0)), ("drift", num(drift))], 0, 8, |_| ());
        let t = 400.0;
        near("mean square distance", o["ms"].num(), t * (1.0 - drift * drift) + (drift * t).powi(2), if drift > 0.0 { 40.0 } else { 16.0 });
        let (a, b) = (list(&o["count"]), list(&o["theory"]));
        near("all atoms are counted", 2.0 * sum(&a), 1.0, 0.001);
        assert!(a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 0.0035), "the shape is not the theory's");
    }
}

#[test]
fn carbon_in_steel() {
    let s = Sim::open("carbon", &[("c", 1)]);
    let o = s.turns(&[("c", Value::nums(vec![0.0; 151])), ("h", num(0.0)), ("T", num(930.0)), ("cs", num(1.0)), ("core", num(0.2))], 0, 40, |_| ());
    near("hours", o["h"].num(), 4.0, 1e-9);
    near("D at 930 °C ×1e12", o["D"].num() * 1e12, 2.3e-5 * (-148000.0 / (8.314 * 1203.15f64)).exp() * 1e12, 1e-6);
    let (a, b) = (list(&o["c"]), list(&o["theory"]));
    for (k, (a, b)) in a.iter().zip(&b).enumerate() { assert!((a - b).abs() < 0.004, "at {k}: {a} and {b}") }
    // erfc(0.4769) = ½: there the carbon is half way.
    let half = 2.0 * 0.476936 * (o["D"].num() * 4.0 * 3600.0).sqrt() * 1000.0;
    let k = a.iter().position(|v| *v < 0.6).unwrap() as f64;
    near("depth of the half", half, (k - 0.5) * 0.02, 0.02);
}

#[test]
fn grains_grow_and_particles_stop_them() {
    let s = Sim::open("grains", &[("g", 2)]);
    let run = |pins: f64, t: f64| { let mut all = vec![]; s.turns(&[("g", grid(120, 120, 0.0)), ("t", num(0.0)), ("T", num(t)), ("pins", num(pins))], 0, 250, |o| all.push((o["t"].num(), o["size"].num()))); all };
    let free = run(0.0, 0.5);
    assert!(free[0].1 < 4.0 && free[249].1 > 8.0, "{:?} {:?}", free[0], free[249]);
    // Size grows as a power of time, near ½ (0.4 to 0.5 in published Potts runs).
    let (a, b) = (free[24], free[199]);
    near("exponent of growth", (b.1 / a.1).ln() / (b.0 / a.0).ln(), 0.45, 0.12);
    let held = run(5.0, 0.5);
    assert!(held[249].1 < 0.75 * free[249].1, "{} {}", held[249].1, free[249].1);
}

#[test]
fn an_alloy_comes_apart_and_loses_nothing() {
    let s = Sim::open("spinodal", &[("c", 2)]);
    for (mean, apart) in [(0.0, true), (0.2, true)] {
        let mut kept = vec![];
        let o = s.turns(&[("c", grid(96, 96, 0.0)), ("t", num(0.0)), ("mean", num(mean)), ("k", num(1.0))], 0, 150, |o| kept.push(o["kept"].num()));
        assert!(kept.iter().all(|k| (k - kept[0]).abs() < 1e-9), "matter is lost");
        let Value::List(rows) = &o["c"] else { panic!() };
        let all: Vec<f64> = rows.iter().flat_map(list).collect();
        let (lo, hi) = all.iter().fold((9.0f64, -9.0f64), |(a, b), v| (a.min(*v), b.max(*v)));
        println!("mean {mean}: from {lo:.3} to {hi:.3}");
        assert!(apart && hi > 0.85 && hi < 1.2 && lo < -0.85 && lo > -1.2);
    }
}

#[test]
fn electrons_in_solids() {
    let s = Sim::open("electrons", &[]);
    // Share that comes back at 20 keV, straight on: measured values, about.
    // Rutherford's law is too simple for gold and gives some 0.54; the example says so.
    for (what, name, want, by) in [(0.0, "C", 0.06, 0.03), (2.0, "Si", 0.17, 0.05), (3.0, "Cu", 0.30, 0.05), (5.0, "Au", 0.48, 0.09)] {
        let o = s.turns(&[("what", num(what)), ("E0", num(20.0)), ("n", num(0.0)), ("back", num(0.0))], 0, 20, |_| ());
        near(&format!("backscattered from {name}"), o["eta"].num(), want, by);
    }
    let mut deep = 0.0f64;
    let o = s.turns(&[("what", num(2.0)), ("E0", num(20.0)), ("n", num(0.0)), ("back", num(0.0))], 0, 30, |o| deep = list(&o["z"]).iter().fold(deep, |a, v| if v.is_nan() { a } else { a.max(-*v) }));
    near("Kanaya–Okayama, Si at 20 keV", o["KO"].num(), 4.7, 0.2);
    near("deepest of some 300 electrons", deep, o["KO"].num(), 1.2);
}

#[test]
fn depth_of_xps() {
    let s = Sim::open("xps", &[]);
    for (lam, ang, d) in [(3.0, 0.0, 2.0), (3.0, 60.0, 2.0), (1.5, 30.0, 4.0)] {
        let o = s.turns(&[("lam", num(lam)), ("ang", num(ang)), ("d", num(d))], 0, 1, |_| ());
        let reach: f64 = lam * f64::to_radians(ang).cos();
        near("share from the oxide", o["share"].num(), 100.0 * (1.0 - (-d / reach).exp()), 2.8);
        near("its thickness", o["found"].num(), d, 0.35);
        let (a, b) = (list(&o["count"]), list(&o["theory"]));
        // The electrons go by chance.
        assert!(a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 0.02));
    }
}

#[test]
fn atoms_keep_their_energy() {
    let s = Sim::open("atoms", &[("s", 2)]);
    let start = |t: f64, bath: f64| [("s", grid(4, 144, 0.0)), ("T", num(t)), ("bath", num(bath))];
    let mut e = vec![];
    s.turns(&start(0.4, 0.0), 0, 300, |o| e.push(o["E"].num()));
    let (lo, hi) = e.iter().fold((99.0f64, -99.0f64), |(a, b), v| (a.min(*v), b.max(*v)));
    println!("energy from {lo:.4} to {hi:.4}");
    assert!(hi - lo < 0.02, "energy is not kept: {lo} to {hi}");
    let (mut t, mut k) = (0.0, 0);
    s.turns(&start(0.6, 1.0), 0, 300, |o| { k += 1; if k > 100 { t += o["temp"].num() / 200.0 } });
    near("temperature with the bath", t, 0.6, 0.03);
}

#[test]
fn percolation_begins_where_it_should() {
    let s = Sim::open("percolation", &[]);
    let chance = |fill: f64| s.turns(&[("fill", num(fill)), ("runs", num(0.0)), ("yes", num(0.0))], 0, 200, |_| ())["chance"].num();
    let (low, at, high) = (chance(54.0), chance(59.27), chance(64.0));
    println!("{low} {at} {high}");
    assert!(low < 5.0 && high > 95.0);
    near("chance at the threshold", at, 50.0, 14.0); // ½ for a square, by symmetry (Cardy)
}

#[test]
fn new_grains_follow_avrami() {
    let s = Sim::open("avrami", &[("g", 2), ("seed", 2)]);
    let mut worst = 0.0f64;
    let mut mean = vec![(0.0, 0.0); 70];
    for _ in 0..6 {
        let mut k = 0;
        s.turns(&[("g", grid(120, 120, 0.0)), ("seed", grid(3, 2000, 0.0)), ("t", num(0.0)), ("rate", num(2.0)), ("speed", num(0.4))], 0, 70, |o| { mean[k].0 += o["X"].num() / 6.0; mean[k].1 = o["theory"].num(); k += 1 });
    }
    for (x, t) in &mean { worst = worst.max((x - t).abs()) }
    println!("worst difference {worst:.2} %, last {:?}", mean[69]);
    assert!(worst < 6.0 && mean[69].0 > 90.0);
}

#[test]
fn films() {
    let s = Sim::open("film", &[("h", 2)]);
    let run = |hops: f64| s.turns(&[("h", grid(60, 60, 3.0)), ("flux", num(0.5)), ("hops", num(hops))], 0, 100, |_| ());
    let o = run(0.0);
    near("thickness", o["thick"].num(), 50.0, 1e-9);
    near("roughness of what cannot move", o["rough"].num(), 50f64.sqrt(), 0.35);
    assert!(run(1.0)["rough"].num() < 1.5);
}

#[test]
fn errors_of_a_measurement() {
    let s = Sim::open("errors", &[]);
    let start = [("F", 1200.0), ("dF", 12.0), ("L", 50.0), ("dL", 0.1), ("w", 10.0), ("dw", 0.05), ("th", 2.0), ("dth", 0.05), ("ext", 0.0143), ("dext", 0.0005)].map(|(k, v)| (k, num(v)));
    let o = s.turns(&start, 0, 1, |_| ());
    near("Young’s modulus", o["mean"].num(), 209.79, 1.2);
    let want = 209.79 * [0.01f64, 0.002, 0.005, 0.025, 0.0005 / 0.0143].iter().map(|v| v * v).sum::<f64>().sqrt();
    near("usual law", o["law"].num(), want, 0.01);
    near("simulated", o["sd"].num(), want, 0.25);
}
