//! Files. Texts read here keep characters as they are (UTF-8).
use crate::value::Value;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

/// A whole path is wanted: a program has no folder of its own to start from.
pub fn place(path: &str) -> Result<PathBuf, String> {
    let p = match path.trim().strip_prefix("~/") {
        Some(rest) => PathBuf::from(std::env::var_os("HOME").or(std::env::var_os("USERPROFILE")).ok_or("There is no home folder.")?).join(rest),
        None => PathBuf::from(path.trim()),
    };
    if p.is_absolute() { Ok(p) } else { Err(format!("“{path}” is not a whole path. Start it at / (or C:\\), or at ~/ for your home folder.")) }
}

pub fn write(path: &str, text: &str, append: bool) -> Result<(), String> {
    OpenOptions::new().create(true).write(true).append(append).truncate(!append).open(place(path)?)
        .and_then(|mut f| f.write_all(text.as_bytes())).map_err(|e| format!("Could not write {path}: {e}"))
}

/// Data that comes with VIcraft, for the examples: `example:spectrum.csv`.
const SAMPLES: [(&str, &str); 14] = [
    ("spectrum.csv", include_str!("../../examples/data/spectrum.csv")),
    ("calibration.csv", include_str!("../../examples/data/calibration.csv")),
    ("chromatogram.csv", include_str!("../../examples/data/chromatogram.csv")),
    ("decay.csv", include_str!("../../examples/data/decay.csv")),
    ("ecg.csv", include_str!("../../examples/data/ecg.csv")),
    ("pairs.csv", include_str!("../../examples/data/pairs.csv")),
    ("power.csv", include_str!("../../examples/data/power.csv")),
    ("samples.csv", include_str!("../../examples/data/samples.csv")),
    ("sensor.csv", include_str!("../../examples/data/sensor.csv")),
    ("thermal.csv", include_str!("../../examples/data/thermal.csv")),
    ("vibration.csv", include_str!("../../examples/data/vibration.csv")),
    ("weather.csv", include_str!("../../examples/data/weather.csv")),
    ("xps.vms", include_str!("../../examples/data/xps.vms")),
    ("temperature.csv", include_str!("../../examples/data/temperature.csv")),
];

/// All of a file, also of one that comes with VIcraft.
pub fn bytes(path: &str) -> Result<Vec<u8>, String> {
    if path.trim().starts_with("example:") {
        return read(path).map(String::into_bytes);
    }
    fs::read(place(path)?).map_err(|e| format!("Could not read {path}: {e}"))
}

pub fn read(path: &str) -> Result<String, String> {
    if let Some(name) = path.trim().strip_prefix("example:") {
        return SAMPLES.iter().find(|s| s.0 == name).map(|s| s.1.to_string()).ok_or_else(|| format!("VIcraft has no example data called “{name}”."));
    }
    let b = fs::read(place(path)?).map_err(|e| format!("Could not read {path}: {e}"))?;
    // Older programs write a character a byte (Latin-1).
    Ok(String::from_utf8(b).unwrap_or_else(|e| e.as_bytes().iter().map(|&c| c as char).collect()))
}

/// The header goes first into a new or empty file.
pub fn row(path: &str, row: &[f64], header: &str) -> Result<(), String> {
    let mut t = String::new();
    if !header.is_empty() && fs::metadata(place(path)?).map_or(0, |m| m.len()) == 0 {
        t.push_str(header);
        t.push('\n');
    }
    t.push_str(&row.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(","));
    t.push('\n');
    write(path, &t, true)
}

/// Lines that start with a number; commas, semicolons, tabs or spaces.
pub fn table(path: &str) -> Result<Value, String> {
    let rows = read(path)?.lines()
        .map(|l| l.split([',', ';', '\t', ' ']).map(str::trim).filter(|c| !c.is_empty()).map_while(|c| c.parse().ok()).collect::<Vec<f64>>())
        .filter(|r| !r.is_empty()).map(Value::nums).collect();
    Ok(Value::List(std::sync::Arc::new(rows)))
}

/// The spectra of a VAMAS file, their names, and what is said of each.
pub fn vamas(path: &str, binding: bool) -> Result<Vec<Value>, String> {
    let all = crate::vamas::read(&read(path)?, binding).map_err(|e| format!("{path}: {e}"))?;
    let list = |v: Vec<Value>| Value::List(std::sync::Arc::new(v));
    let (names, about) = (all.iter().map(|s| Value::text(s.name.clone())).collect(), all.iter().map(|s| Value::text(s.about.clone())).collect());
    Ok(vec![list(all.into_iter().map(|s| Value::Group(std::sync::Arc::new(vec![Value::nums(s.x), Value::nums(s.y)]))).collect()), list(names), list(about)])
}
