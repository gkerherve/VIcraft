//! VAMAS files (.vms, ISO 14976), in which XPS, UPS and AES instruments and
//! their programs exchange spectra: one value a line, always in the same order.

pub struct Spectrum {
    pub name: String,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    /// In words, a line each: sample, technique, source, pass energy…
    pub about: String,
}

/// What a file has for a number it does not know.
const NONE: f64 = 1e37;

struct Lines<'a> {
    all: Vec<&'a str>,
    at: usize,
}
impl<'a> Lines<'a> {
    fn text(&mut self) -> Result<&'a str, String> {
        self.at += 1;
        self.all.get(self.at - 1).copied().ok_or_else(|| "The VAMAS file ends too early.".into())
    }
    fn num(&mut self) -> Result<f64, String> {
        let t = self.text()?;
        t.parse().map_err(|_| format!("Line {} of the VAMAS file should be a number, not “{}”.", self.at, t.chars().take(40).collect::<String>()))
    }
    fn count(&mut self) -> Result<usize, String> {
        let v = self.num()?;
        if (0.0..=(self.all.len() as f64)).contains(&v) { Ok(v as usize) } else { Err(format!("Line {} of the VAMAS file should be a count, not {v}.", self.at)) }
    }
    fn skip(&mut self, n: usize) -> Result<(), String> {
        self.at += n;
        if self.at <= self.all.len() { Ok(()) } else { Err("The VAMAS file ends too early.".into()) }
    }
}

/// The parts of a block that a file may give only once, by their number in
/// the standard: a later block that leaves one out has it as the first block.
struct Block<'a> {
    first: Vec<Vec<&'a str>>,
    left_out: [bool; 41],
}
impl<'a> Block<'a> {
    fn part(&mut self, l: &mut Lines<'a>, k: usize, lines: usize, start: bool) -> Result<Vec<&'a str>, String> {
        if !start && self.left_out[k] {
            return Ok(self.first[k].clone());
        }
        let v = (0..lines).map(|_| l.text()).collect::<Result<Vec<_>, _>>()?;
        if start {
            self.first[k] = v.clone();
        }
        Ok(v)
    }
    /// A count, then so many times some lines.
    fn list(&mut self, l: &mut Lines<'a>, k: usize, each: usize, start: bool) -> Result<Vec<&'a str>, String> {
        if !start && self.left_out[k] {
            return Ok(self.first[k].clone());
        }
        let n = l.count()? * each;
        self.part(l, k, n, true)
    }
}

/// With `binding`, kinetic energies become binding energies: hν − E.
pub fn read(text: &str, binding: bool) -> Result<Vec<Spectrum>, String> {
    let mut l = Lines { all: text.lines().map(str::trim).collect(), at: 0 };
    if !l.text()?.trim_start_matches('\u{feff}').to_uppercase().starts_with("VAMAS") {
        return Err("This is not a VAMAS file: its first line does not say so.".into());
    }
    l.skip(4)?;
    let comments = l.count()?;
    l.skip(comments)?;
    let mode = l.text()?.to_uppercase();
    let scan = l.text()?.to_uppercase();
    let is = |of: &[&str]| of.contains(&mode.as_str());
    if is(&["MAP", "MAPDP", "NORM", "SDP"]) {
        l.skip(1)?;
    }
    if is(&["MAP", "MAPDP"]) {
        l.skip(3)?;
    }
    let variables = l.count()?;
    l.skip(2 * variables)?;
    // A positive count lists what the blocks have, a negative one what they leave out.
    let listed = l.num()?;
    let mut b = Block { first: vec![vec![]; 41], left_out: [listed > 0.0; 41] };
    for _ in 0..listed.abs() as usize {
        let k = l.count()?;
        if let Some(q) = b.left_out.get_mut(k) {
            *q = listed < 0.0;
        }
    }
    let by_hand = l.count()?;
    l.skip(by_hand)?;
    let (more_head, more_block) = (l.count()?, l.count()?);
    l.skip(more_head)?;
    let blocks = l.count()?;
    let mut out = vec![];
    for k in 0..blocks {
        let s = k == 0;
        let (name, sample) = (l.text()?, l.text()?);
        let mut date = vec![];
        for q in 1..=7 {
            date.extend(b.part(&mut l, q, 1, s)?);
        }
        b.list(&mut l, 8, 1, s)?;
        let technique = b.part(&mut l, 9, 1, s)?[0];
        if is(&["MAP", "MAPDP"]) {
            b.part(&mut l, 10, 2, s)?;
        }
        b.part(&mut l, 11, variables, s)?;
        let source = b.part(&mut l, 12, 1, s)?[0];
        let t = technique.to_uppercase();
        if is(&["MAPDP", "MAPSVDP", "SDP", "SDPSV"]) || ["FABMS", "ISS", "SIMS", "SNMS"].iter().any(|q| t.starts_with(q)) {
            b.part(&mut l, 13, 3, s)?;
        }
        let photon = b.part(&mut l, 14, 1, s)?[0].parse().unwrap_or(NONE);
        b.part(&mut l, 15, 1, s)?;
        b.part(&mut l, 16, 2, s)?;
        if is(&["MAP", "MAPDP", "MAPSV", "MAPSVDP", "SEM"]) {
            b.part(&mut l, 17, 2, s)?;
        }
        if is(&["MAPSV", "MAPSVDP", "SEM"]) {
            b.part(&mut l, 18, 6, s)?;
        }
        b.part(&mut l, 19, 1, s)?;
        b.part(&mut l, 20, 1, s)?;
        let analyser = b.part(&mut l, 21, 1, s)?[0];
        let pass = b.part(&mut l, 22, 1, s)?[0];
        if t == "AES DIFF" {
            b.part(&mut l, 23, 1, s)?;
        }
        for (q, n) in [(24, 1), (25, 1), (26, 1), (27, 2), (28, 2)] {
            b.part(&mut l, q, n, s)?;
        }
        let species = b.part(&mut l, 29, 1, s)?[0];
        b.part(&mut l, 30, 2, s)?;
        let regular = scan == "REGULAR";
        let axis = if regular { b.part(&mut l, 31, 4, s)? } else { vec![] };
        let columns = b.list(&mut l, 32, 2, s)?;
        b.part(&mut l, 33, 1, s)?;
        let dwell = b.part(&mut l, 34, 1, s)?[0];
        let scans = b.part(&mut l, 35, 1, s)?[0];
        b.part(&mut l, 36, 1, s)?;
        if ["AES DIFF", "AES DIR", "EDX", "ELS", "UPS", "XPS", "XRF"].contains(&t.as_str()) && is(&["MAPDP", "MAPSVDP", "SDP", "SDPSV"]) {
            b.part(&mut l, 37, 7, s)?;
        }
        b.part(&mut l, 38, 2, s)?;
        b.part(&mut l, 39, 1, s)?;
        b.list(&mut l, 40, 3, s)?;
        l.skip(more_block)?;
        let values = l.count()?;
        let each = columns.len() / 2;
        if each == 0 || values % each != 0 {
            return Err(format!("“{name}” in the VAMAS file has {values} values for {each} columns."));
        }
        l.skip(2 * each)?;
        let mut data = vec![Vec::with_capacity(values / each); each];
        for q in 0..values {
            data[q % each].push(l.num()?);
        }
        let (label, unit, mut x, y) = if regular {
            let (from, step): (f64, f64) = (axis[2].parse().unwrap_or(0.0), axis[3].parse().unwrap_or(1.0));
            (axis[0], axis[1], (0..values / each).map(|q| from + step * q as f64).collect(), data.swap_remove(0))
        } else if each > 1 {
            (columns[0], columns[1], data[0].clone(), data.swap_remove(1))
        } else {
            ("Point", "", (0..values).map(|q| q as f64).collect::<Vec<f64>>(), data.swap_remove(0))
        };
        let turned = binding && label.to_lowercase().contains("kinetic") && photon > 0.0 && photon < NONE;
        // Without the last digits that sums of steps leave: 284.8, not 284.79999999999995.
        x.iter_mut().for_each(|v| *v = ((if turned { photon - *v } else { *v }) * 1e9).round() / 1e9);
        let known = |v: &str| v.parse::<f64>().is_ok_and(|q| q < NONE);
        let mut about = vec![];
        let mut say = |word: &str, v: String| if !v.trim().is_empty() { about.push(format!("{word}: {}", v.trim())) };
        say("Sample", sample.into());
        say("Line", species.into());
        say("Technique", technique.into());
        say("Source", if known(&photon.to_string()) { format!("{source} {photon} eV") } else { source.into() });
        say("Energy", if turned { format!("binding energy ({unit})") } else { format!("{} ({unit})", label.to_lowercase()) });
        if known(pass) {
            say("Pass energy", format!("{pass} ({analyser})"));
        }
        if known(dwell) && known(scans) {
            say("Time a point", format!("{dwell} s, {scans} scans"));
        }
        say("Points", y.len().to_string());
        if date[..6].iter().all(|v| v.parse::<f64>().is_ok_and(|q| (0.0..9999.0).contains(&q))) && date[0] != "0" {
            let d: Vec<i64> = date.iter().map(|v| v.parse::<f64>().unwrap_or(0.0) as i64).collect();
            say("Measured", format!("{}-{:02}-{:02} {:02}:{:02}", d[0], d[1], d[2], d[3], d[4]));
        }
        out.push(Spectrum { name: if name.is_empty() { species.into() } else { name.into() }, x, y, about: about.join("\n") });
    }
    Ok(out)
}
