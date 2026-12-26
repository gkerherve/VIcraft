//! Opens every VI in a folder and tells how much came over:
//! cargo run --release --example vis -- <folder> [part of a name: writes that program out]
use labcraft_engine::{compile::check, vi};
use std::collections::HashMap;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    fn walk(d: &std::path::Path, all: &mut Vec<std::path::PathBuf>) {
        for p in std::fs::read_dir(d).unwrap().flatten().map(|e| e.path()) {
            if p.is_dir() { walk(&p, all) } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("vi")) { all.push(p) }
        }
    }
    let mut all = vec![];
    walk(std::path::Path::new(&a[0]), &mut all);
    all.sort();
    let (mut opened, mut ready, mut full) = (0, 0, 0);
    let (mut why, mut gone, mut bad): (HashMap<String, usize>, HashMap<String, usize>, HashMap<String, usize>) = Default::default();
    for p in &all {
        let one = a.get(1).is_some_and(|n| p.to_string_lossy().contains(n.as_str()));
        match std::panic::catch_unwind(|| vi::open_file(p)) {
            Err(_) => println!("PANIC {}", p.display()),
            Ok(Err(e)) => *why.entry(e.split(": ").last().unwrap().into()).or_default() += 1,
            Ok(Ok(v)) => {
                opened += 1;
                let v2 = v["program"].clone();
                let notes: Vec<String> = v["notes"].as_array().unwrap().iter().map(|n| n.as_str().unwrap().to_string()).collect();
                let program = serde_json::from_value(v2).expect("a program");
                let report = serde_json::to_value(check(&program).1).unwrap();
                let problems = report["problems"].as_array().unwrap().clone();
                full += notes.is_empty() as usize;
                ready += problems.is_empty() as usize;
                for n in &notes { *gone.entry(n.rsplit_once(": ").map_or(n.as_str(), |q| q.1).chars().take(90).collect()).or_default() += 1; }
                if notes.is_empty() || one { for q in &problems { *bad.entry(format!("{} [{}]", q["message"].as_str().unwrap(), p.file_name().unwrap().to_string_lossy())).or_default() += 1; } }
                if one {
                    println!("{}\n{}\n{}", p.display(), notes.join("\n"), report["problems"]);
                    std::fs::write("target/one.labcraft", serde_json::to_string_pretty(&v["program"]).unwrap()).unwrap();
                }
            }
        }
    }
    println!("{} files, {opened} opened, {full} with nothing missing, {ready} can run", all.len());
    for (t, m) in [("not opened", why), ("notes", gone), ("problems where nothing is missing", bad)] {
        let mut m: Vec<_> = m.into_iter().collect();
        m.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        println!("== {t}");
        for (k, n) in m.iter().take(45) { println!("{n:4} {k}"); }
    }
}
