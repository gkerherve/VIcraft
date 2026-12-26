//! What VAMAS files hold: cargo run --example vamas -- FILE… ("-" reads the names from standard input).
fn main() {
    let mut files: Vec<String> = std::env::args().skip(1).collect();
    if files == ["-"] {
        files = std::io::stdin().lines().map_while(Result::ok).collect();
    }
    for f in &files {
        match labcraft_engine::file::read(f).and_then(|t| labcraft_engine::vamas::read(&t, true)) {
            Ok(all) if files.len() > 1 => println!("ok {} spectra, {} points", all.len(), all.iter().map(|s| s.y.len()).sum::<usize>()),
            Ok(all) => all.iter().for_each(|s| println!("{}: {} … {}, {} points, sum {}\n{}\n", s.name, s.x[0], s.x[s.x.len() - 1], s.y.len(), s.y.iter().sum::<f64>(), s.about)),
            Err(e) => println!("FAILED {f}: {e}"),
        }
    }
}
