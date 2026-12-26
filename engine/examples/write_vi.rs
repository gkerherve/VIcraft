//! Writes programs as VIs and reads them back: `write_vi OUT FILE.labcraft…`
use serde_json::Value;
use std::path::Path;
use labcraft_engine::{compile::check, vi, vi_write};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    for f in &a[1..] {
        let p: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
        let name = Path::new(f).file_stem().unwrap().to_string_lossy().into_owned();
        let (bytes, said) = match vi_write::write(&p, &name) { Ok(v) => v, Err(e) => { println!("{name}: {e}"); continue } };
        std::fs::write(Path::new(&a[0]).join(format!("{name}.vi")), &bytes).unwrap();
        let back = vi::open(&bytes, &name, Path::new(f), &mut |_, _| None);
        let (was, is) = (p.clone(), back.map(|b| (b["program"].clone(), b["notes"].clone())));
        let count = |p: &Value| (p["nodes"].as_array().unwrap().len(), p["wires"].as_array().unwrap().len());
        match is {
            Ok((q, notes)) => {
                let r = check(&serde_json::from_value(q.clone()).unwrap()).1;
                println!("{name}: {:?} -> {:?}, {} problems {:?}\n    written: {:?}\n    read: {notes}", count(&was), count(&q), r.problems.len(), r.problems.iter().take(3).map(|p| &p.message).collect::<Vec<_>>(), said);
            }
            Err(e) => println!("{name}: CANNOT BE READ: {e}\n    written: {:?}", said),
        }
    }
}
