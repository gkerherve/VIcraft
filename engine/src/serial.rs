//! Serial ports. "Loopback" is a pretend one that gives back what it is sent,
//! "Simulated" a pretend Arduino that answers the plain lines of its firmware.
use crate::board::{self, SIMULATED, Simulated};
use crate::model::Node;
use crate::ops::bytes;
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
            return Ok(Line { port: None, got: vec![], board: None });
        }
        if s.port == SIMULATED {
            return Ok(Line { port: None, got: vec![], board: Some((Simulated::new(), vec![])) });
        }
        if s.port.is_empty() {
            return Err("Choose a serial port.".into());
        }
        if s.port.contains("::") {
            return Err(format!("“{}” is not a serial port. VIcraft reaches instruments by their serial port only (COM3 or /dev/cu…).", s.port));
        }
        let baud = u32::try_from(baud).ok().filter(|b| *b > 0).ok_or(format!("{baud} is not a baud rate."))?;
        let port = serialport::new(&s.port, baud).data_bits(s.data).parity(s.parity).stop_bits(s.stop).flow_control(s.flow)
            .timeout(Duration::from_millis(20)).open().map_err(|e| format!("Could not open {}: {e}", s.port))?;
        Ok(Line { port: Some(port), got: vec![], board: None })
    }

    pub fn write(&mut self, s: &str, halt: &AtomicBool) -> Result<usize, String> {
        let b = bytes(s);
        if let Some((board, heard)) = &mut self.board {
            heard.extend_from_slice(&b);
            while let Some(k) = heard.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = heard.drain(..=k).collect();
                self.got.extend(board::obey_line(board, text(line).trim()).bytes());
                self.got.push(b'\n');
            }
            return Ok(b.len());
        }
        let Some(p) = &mut self.port else {
            self.got.extend_from_slice(&b);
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

    /// Takes in what has arrived; waits for it at most 20 ms.
    fn fill(&mut self) -> Result<(), String> {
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

    fn until(&mut self, ms: i32, halt: &AtomicBool, what: &str, ready: impl Fn(&[u8]) -> Option<usize>) -> Result<Vec<u8>, String> {
        let end = Instant::now() + Duration::from_millis(ms.max(0) as u64);
        loop {
            if let Some(n) = ready(&self.got) {
                return Ok(self.got.drain(..n).collect());
            }
            if Instant::now() >= end || halt.load(Relaxed) {
                return Err(format!("Timeout: {what} did not arrive within {ms} ms."));
            }
            self.fill()?;
        }
    }

    /// `line`: a line feed ends it before all bytes are there, as with VISA.
    pub fn read(&mut self, count: i32, ms: i32, line: bool, halt: &AtomicBool) -> Result<String, String> {
        let n = count.max(0) as usize;
        self.until(ms, halt, &format!("{n} bytes"), |g| {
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
        let mut l = self.until(ms, halt, "a whole line", |g| g.windows(e.len()).position(|w| w == e).map(|k| k + e.len()))?;
        l.truncate(l.len() - e.len());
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
        self.port.as_ref().map_or(Ok(()), |p| p.clear(ClearBuffer::All).map_err(lost))
    }
}
