//! Serial ports. "Loopback" is a pretend one that gives back what it is sent,
//! "Simulated" a pretend Arduino that answers the plain lines of its firmware.
use crate::board::{self, SIMULATED, Simulated};
use crate::model::Node;
use crate::ops::bytes;
use crate::visa::{self, Link};
use serialport::{ClearBuffer, DataBits, FlowControl, Parity, SerialPort, StopBits};
use std::io::{ErrorKind, Read};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

pub const LOOPBACK: &str = "Loopback";

#[derive(Debug, Clone)]
pub struct Settings {
    pub port: String,
    data: DataBits,
    parity: Parity,
    stop: StopBits,
    flow: FlowControl,
}

/// VISA calls COM3 "ASRL3::INSTR".
pub fn plain(name: &str) -> String {
    let name = name.trim();
    let n = name.strip_suffix("::INSTR").unwrap_or(name);
    match n.strip_prefix("ASRL") {
        Some(k) if !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit()) => format!("COM{k}"),
        Some(k) if k.starts_with('/') => k.into(),
        _ => name.into(),
    }
}

impl Settings {
    /// As VISA opens one that nobody set up.
    pub fn named(port: &str) -> Settings {
        Settings { port: port.into(), data: DataBits::Eight, parity: Parity::None, stop: StopBits::One, flow: FlowControl::None }
    }
    pub fn of(n: &Node) -> Settings {
        Settings {
            port: n.text("port").into(),
            data: match n.num("data", 8.0) as u8 { 5 => DataBits::Five, 6 => DataBits::Six, 7 => DataBits::Seven, _ => DataBits::Eight },
            parity: match n.text("parity") { "odd" => Parity::Odd, "even" => Parity::Even, _ => Parity::None },
            stop: if n.num("stop", 1.0) == 2.0 { StopBits::Two } else { StopBits::One },
            flow: match n.text("flow") { "hardware" => FlowControl::Hardware, "software" => FlowControl::Software, _ => FlowControl::None },
        }
    }
}

/// The ports of this computer. On a Mac each shows twice; the tty one waits
/// for a modem, so it is left out.
pub fn ports() -> Vec<String> {
    let found = serialport::available_ports().unwrap_or_default();
    found.into_iter().map(|p| p.port_name).filter(|n| !n.starts_with("/dev/tty.")).collect()
}

pub struct Line {
    port: Option<Box<dyn SerialPort>>,
    got: Vec<u8>,
    /// The pretend Arduino, and what it has heard of a line.
    board: Option<(Simulated, Vec<u8>)>,
    /// An instrument that is not on a serial port, and whether a message of it ends with what was got.
    link: Option<Box<dyn Link>>,
    ended: bool,
    /// Questions in Modbus so far.
    modbus: u16,
}

fn lost(e: impl std::fmt::Display) -> String {
    format!("Lost the serial port: {e}")
}
fn text(b: impl IntoIterator<Item = u8>) -> String {
    b.into_iter().map(|b| b as char).collect()
}

impl Line {
    pub fn open(s: &Settings, baud: i32) -> Result<Line, String> {
        if s.port == LOOPBACK {
            return Ok(Line { port: None, got: vec![], board: None, link: None, ended: false, modbus: 0 });
        }
        if s.port == SIMULATED {
            return Ok(Line { port: None, got: vec![], board: Some((Simulated::new(), vec![])), link: None, ended: false, modbus: 0 });
        }
        if s.port.is_empty() {
            return Err("Choose a serial port.".into());
        }
        if visa::is_address(&s.port) {
            return Ok(Line::linked(visa::open(&s.port)?));
        }
        let baud = u32::try_from(baud).ok().filter(|b| *b > 0).ok_or(format!("{baud} is not a baud rate."))?;
        let port = serialport::new(&s.port, baud).data_bits(s.data).parity(s.parity).stop_bits(s.stop).flow_control(s.flow)
            .timeout(Duration::from_millis(20)).open().map_err(|e| format!("Could not open {}: {e}", s.port))?;
        Ok(Line { port: Some(port), got: vec![], board: None, link: None, ended: false, modbus: 0 })
    }

    pub fn linked(link: Box<dyn Link>) -> Line {
        Line { port: None, got: vec![], board: None, link: Some(link), ended: false, modbus: 0 }
    }
    pub fn link(&mut self) -> Result<&mut dyn Link, String> {
        match &mut self.link { Some(l) => Ok(&mut **l), None => Err("This is for instruments, and a serial port is connected here.".into()) }
    }

    pub fn write(&mut self, s: &str, halt: &AtomicBool) -> Result<usize, String> {
        self.write_bytes(&bytes(s), halt)
    }
    pub fn write_bytes(&mut self, b: &[u8], halt: &AtomicBool) -> Result<usize, String> {
        if let Some(l) = &mut self.link {
            return l.write(b).map(|_| b.len());
        }
        if let Some((board, heard)) = &mut self.board {
            heard.extend_from_slice(b);
            while let Some(k) = heard.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = heard.drain(..=k).collect();
                self.got.extend(board::obey_line(board, text(line).trim()).bytes());
                self.got.push(b'\n');
            }
            return Ok(b.len());
        }
        let Some(p) = &mut self.port else {
            self.got.extend_from_slice(b);
            return Ok(b.len());
        };
        let end = Instant::now() + Duration::from_secs(10);
        let mut sent = 0;
        while sent < b.len() && !halt.load(Relaxed) {
            match p.write(&b[sent..]) {
                Ok(n) => sent += n,
                Err(e) if e.kind() == ErrorKind::TimedOut && Instant::now() < end => {}
                Err(e) => return Err(lost(e)),
            }
        }
        Ok(sent)
    }

    /// Takes in what has arrived; waits for it at most 20 ms, or an instrument as long as it likes up to `wait`.
    fn fill(&mut self, most: usize, wait: Duration) -> Result<(), String> {
        if let Some(l) = &mut self.link {
            let (b, end) = l.read(most, wait)?;
            self.got.extend(b);
            self.ended = end;
            return Ok(());
        }
        let Some(p) = &mut self.port else {
            std::thread::sleep(Duration::from_millis(1));
            return Ok(());
        };
        let mut some = [0; 4096];
        match p.read(&mut some) {
            Ok(n) => self.got.extend_from_slice(&some[..n]),
            Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::Interrupted | ErrorKind::WouldBlock) => {}
            Err(e) => return Err(lost(e)),
        }
        Ok(())
    }

    pub fn until(&mut self, ms: i32, halt: &AtomicBool, what: &str, most: usize, ready: impl Fn(&[u8]) -> Option<usize>) -> Result<Vec<u8>, String> {
        let end = Instant::now() + Duration::from_millis(ms.max(0) as u64);
        loop {
            if let Some(n) = ready(&self.got) {
                let n = n.min(self.got.len());
                if n == self.got.len() { self.ended = false }
                return Ok(self.got.drain(..n).collect());
            }
            // The message is shorter than what was asked for.
            if std::mem::take(&mut self.ended) {
                return Ok(std::mem::take(&mut self.got));
            }
            if Instant::now() >= end || halt.load(Relaxed) {
                return Err(format!("Timeout: {what} did not arrive within {ms} ms."));
            }
            self.fill(most.saturating_sub(self.got.len()).max(1), end.saturating_duration_since(Instant::now()))?;
        }
    }

    /// `line`: a line feed ends it before all bytes are there, as with VISA.
    pub fn read(&mut self, count: i32, ms: i32, line: bool, halt: &AtomicBool) -> Result<String, String> {
        let n = count.max(0) as usize;
        self.until(ms, halt, &format!("{n} bytes"), n, |g| {
            let end = if line { g.iter().take(n).position(|b| *b == b'\n').map(|k| k + 1) } else { None };
            end.or((g.len() >= n).then_some(n))
        }).map(text)
    }

    /// Up to and without `end` (and without a carriage return before it).
    pub fn read_line(&mut self, end: &str, ms: i32, halt: &AtomicBool) -> Result<String, String> {
        let e = bytes(end);
        if e.is_empty() {
            return Err("Say which characters end a line.".into());
        }
        let mut l = self.until(ms, halt, "a whole line", 1 << 16, |g| g.windows(e.len()).position(|w| w == e).map(|k| k + e.len()))?;
        if l.ends_with(&e) { l.truncate(l.len() - e.len()) }
        if end == "\n" && l.last() == Some(&b'\r') {
            l.pop();
        }
        Ok(text(l))
    }

    pub fn waiting(&mut self) -> Result<usize, String> {
        let more = match &self.port {
            Some(p) => p.bytes_to_read().map_err(lost)? as usize,
            None => 0,
        };
        Ok(self.got.len() + more)
    }

    pub fn flush(&mut self) -> Result<(), String> {
        self.got.clear();
        self.ended = false;
        self.port.as_ref().map_or(Ok(()), |p| p.clear(ClearBuffer::All).map_err(lost))
    }

    /// What an instrument answers, without the end of its line.
    pub fn answer(&mut self, ask: &str, ms: i32, halt: &AtomicBool) -> Result<String, String> {
        self.ask(ask, halt)?;
        let b = self.until(ms, halt, &format!("the answer to “{}”", ask.trim()), 1 << 16, |g| g.iter().position(|b| *b == b'\n').map(|k| k + 1))?;
        Ok(text(b).trim_end_matches(['\r', '\n']).into())
    }
    fn ask(&mut self, ask: &str, halt: &AtomicBool) -> Result<(), String> {
        // What an earlier answer left behind would be taken for this one.
        self.got.clear();
        self.ended = false;
        if ask.is_empty() { return Ok(()) }
        self.write(&if ask.ends_with('\n') { ask.to_string() } else { format!("{ask}\n") }, halt).map(|_| ())
    }
    /// The bytes of a block "#4200…".
    pub fn block(&mut self, ask: &str, ms: i32, halt: &AtomicBool) -> Result<Vec<u8>, String> {
        self.ask(ask, halt)?;
        let end = Instant::now() + Duration::from_millis(ms.max(0) as u64);
        loop {
            let head = visa::block(&self.got)?;
            if let Some((from, n)) = head {
                let whole = if n == usize::MAX { self.ended || self.link.is_none() && self.got.last() == Some(&b'\n') } else { self.got.len() >= from + n };
                if whole {
                    let all = std::mem::take(&mut self.got);
                    // A line feed after the block may still be on its way; the next question throws it out.
                    self.ended = false;
                    return Ok(if n == usize::MAX { let b = &all[from..]; b.strip_suffix(b"\n").unwrap_or(b).to_vec() } else { all[from..from + n].to_vec() });
                }
            }
            if self.ended { return Err(format!("The instrument’s answer ended too early: {} bytes came.", self.got.len())) }
            if Instant::now() >= end || halt.load(Relaxed) { return Err(format!("Timeout: the block of data did not arrive within {ms} ms.")) }
            let most = head.map_or(4096, |(from, n)| from.saturating_add(n).saturating_add(1).saturating_sub(self.got.len()).min(1 << 20));
            self.fill(most, end.saturating_duration_since(Instant::now()))?;
        }
    }

    /// One question and answer in Modbus: over a socket with its header, over a serial line with its check.
    fn modbus(&mut self, unit: u8, ask: &[u8], ms: i32, halt: &AtomicBool) -> Result<Vec<u8>, String> {
        self.got.clear();
        let what = "the Modbus answer";
        let body = if self.link.as_ref().is_some_and(|l| l.socket()) {
            self.modbus = self.modbus.wrapping_add(1);
            let mut b = self.modbus.to_be_bytes().to_vec();
            b.extend([0, 0]);
            b.extend((ask.len() as u16 + 1).to_be_bytes());
            b.push(unit);
            b.extend(ask);
            self.write_bytes(&b, halt)?;
            loop {
                let a = self.until(ms, halt, what, 1 << 12, |g| (g.len() >= 6).then(|| 6 + u16::from_be_bytes([g[4], g[5]]) as usize).filter(|n| g.len() >= *n))?;
                // An answer that came too late for the question before is passed over.
                if a[..2] == self.modbus.to_be_bytes() && a.len() > 8 { break a[7..].to_vec() }
            }
        } else {
            if self.link.is_some() { return Err("Modbus goes over a serial port or over TCPIP::address::502::SOCKET.".into()) }
            let mut b = vec![unit];
            b.extend(ask);
            b.extend(visa::crc(&b));
            self.write_bytes(&b, halt)?;
            let a = self.until(ms, halt, what, 1 << 12, |g| {
                let n = match g.get(1)? { f if f & 0x80 != 0 => 5, 1..=4 => 5 + *g.get(2)? as usize, _ => 8 };
                (g.len() >= n).then_some(n)
            })?;
            let (body, check) = a.split_at(a.len() - 2);
            if visa::crc(body) != check { return Err("The Modbus answer arrived damaged. Look at the speed and parity of the port, and at the wiring.".into()) }
            body[1..].to_vec()
        };
        if body[0] == ask[0] | 0x80 { return Err(visa::refused(body.get(1).copied().unwrap_or(0))) }
        if body[0] != ask[0] { return Err("The Modbus device answered something else.".into()) }
        Ok(body[1..].to_vec())
    }
    /// 0 coils, 1 inputs, 2 holding registers, 3 input registers. `kind`: 0 whole, 1 with a sign, 2 32-bit whole, 3 float; `low`: the low word comes first.
    pub fn modbus_read(&mut self, unit: i32, table: i32, address: i32, count: i32, kind: i32, low: bool, ms: i32, halt: &AtomicBool) -> Result<Vec<f64>, String> {
        let (unit, address) = (small(unit, 255, "unit")? as u8, small(address, 65535, "address")?);
        let bits = table < 2;
        let wide = if !bits && kind >= 2 { 2 } else { 1 };
        let n = small(count, if bits { 2000 } else { 125 / wide }, "number of values")? * wide as u16;
        if n == 0 { return Ok(vec![]) }
        let ask = [[1, 2, 3, 4][table.clamp(0, 3) as usize]].into_iter().chain(address.to_be_bytes()).chain(n.to_be_bytes()).collect::<Vec<u8>>();
        let a = self.modbus(unit, &ask, ms, halt)?;
        let data = &a[1.min(a.len())..];
        if data.len() < if bits { (n as usize).div_ceil(8) } else { 2 * n as usize } { return Err("The Modbus device sent fewer values than asked for.".into()) }
        if bits { return Ok((0..n as usize).map(|k| (data[k / 8] >> (k % 8) & 1) as f64).collect()) }
        let words: Vec<u16> = data.as_chunks().0.iter().take(n as usize).map(|b| u16::from_be_bytes(*b)).collect();
        Ok(words.chunks(wide as usize).map(|w| {
            let two = || { let (a, b) = if low { (w[1], w[0]) } else { (w[0], w[1]) }; (a as u32) << 16 | b as u32 };
            match kind { 0 => w[0] as f64, 1 => w[0] as i16 as f64, 2 => two() as i32 as f64, _ => f32::from_bits(two()) as f64 }
        }).collect())
    }
    /// Coils or holding registers.
    pub fn modbus_write(&mut self, unit: i32, coils: bool, address: i32, values: &[f64], kind: i32, low: bool, ms: i32, halt: &AtomicBool) -> Result<(), String> {
        let (unit, address) = (small(unit, 255, "unit")? as u8, small(address, 65535, "address")?);
        if values.is_empty() { return Ok(()) }
        let mut data = vec![];
        let n = if coils {
            data.resize(values.len().div_ceil(8), 0u8);
            values.iter().enumerate().filter(|(_, v)| **v != 0.0).for_each(|(k, _)| data[k / 8] |= 1 << (k % 8));
            values.len()
        } else {
            for v in values {
                let ok = match kind { 0 | 1 => (-32768.0..=65535.0).contains(v), 2 => (i32::MIN as f64..=i32::MAX as f64).contains(v), _ => true };
                if !ok { return Err(format!("{v} does not fit in {}.", if kind < 2 { "a Modbus register" } else { "two Modbus registers" })) }
                let two = |b: u32| { let (a, b) = ((b >> 16) as u16, b as u16); if low { [b, a] } else { [a, b] } };
                match kind { 0 | 1 => data.extend((v.round() as i32 as u16).to_be_bytes()), 2 => two(v.round() as i32 as u32).iter().for_each(|w| data.extend(w.to_be_bytes())), _ => two((*v as f32).to_bits()).iter().for_each(|w| data.extend(w.to_be_bytes())) }
            }
            data.len() / 2
        };
        if data.len() > 246 { return Err("These are too many values for one Modbus message.".into()) }
        let ask = [if coils { 15 } else { 16 }].into_iter().chain(address.to_be_bytes()).chain((n as u16).to_be_bytes()).chain([data.len() as u8]).chain(data).collect::<Vec<u8>>();
        self.modbus(unit, &ask, ms, halt).map(|_| ())
    }
}
fn small(v: i32, most: i32, what: &str) -> Result<u16, String> {
    if (0..=most).contains(&v) { Ok(v as u16) } else { Err(format!("The {what} is {v}; it goes from 0 to {most}.")) }
}
