//! Boards. An Arduino runs firmware/kLab_Arduino and talks in small frames:
//!   'K', number, command, length, data…, CRC-8 of all between 'K' and it.
//! The answer repeats the number, and the command with its top bit set. While
//! sampling, the board also sends frames of its own: command 0xC0, holding the
//! number of the first sample (16 bits) and the samples (16 bits each).
use crate::ops::random;
use std::collections::VecDeque;
use std::io::{ErrorKind, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

pub const SIMULATED: &str = "Simulated";
// Exact on a 16 MHz board, and quick enough for 10 000 samples a second.
const BAUD: u32 = 500_000;
const PROTOCOL: u8 = 1;

pub trait Board: Send {
    /// Volts at an analog pin.
    fn analog_read(&mut self, pin: u8) -> Result<f64, String>;
    fn digital_read(&mut self, pin: u8, pull_up: bool) -> Result<bool, String>;
    fn digital_write(&mut self, pin: u8, level: bool) -> Result<(), String>;
    /// `duty` from 0 to 1.
    fn pwm(&mut self, pin: u8, duty: f64) -> Result<(), String>;
    /// Degrees, 0 to 180.
    fn servo(&mut self, pin: u8, angle: f64) -> Result<(), String>;
    /// 0 Hz is silence.
    fn tone(&mut self, pin: u8, hertz: f64) -> Result<(), String>;
    /// Samples one pin at a steady rate, timed by the board. Gives the rate.
    fn stream_start(&mut self, pin: u8, hertz: f64) -> Result<f64, String>;
    fn stream_read(&mut self, count: usize, halt: &AtomicBool) -> Result<Vec<f64>, String>;
    fn stream_stop(&mut self) -> Result<(), String>;
}

pub fn open(port: &str, halt: &AtomicBool) -> Result<Box<dyn Board>, String> {
    if port == SIMULATED {
        return Ok(Box::new(Simulated::new()));
    }
    if port.is_empty() {
        return Err("Choose the port the Arduino is on.".into());
    }
    let mut link = serialport::new(port, BAUD)
        .timeout(Duration::from_millis(20))
        .open()
        .map_err(|e| format!("Could not open {port}: {e}"))?;
    let _ = link.write_data_terminal_ready(true);
    Ok(Box::new(Arduino::connect(link, halt)?))
}

pub struct Arduino<L: Read + Write> {
    link: L,
    number: u8,
    got: Vec<u8>,
    analog_pins: u8,
    digital_pins: u8,
    volts_per_count: f64,
    /// Sampling: the period in µs, the number of the next sample, and those
    /// that came and were not read yet.
    stream: Option<(u32, u16)>,
    samples: VecDeque<u16>,
}

pub fn crc8(data: &[u8]) -> u8 {
    data.iter().fold(0, |mut c, b| {
        c ^= b;
        for _ in 0..8 {
            c = if c & 0x80 != 0 { (c << 1) ^ 0x07 } else { c << 1 };
        }
        c
    })
}

impl<L: Read + Write> Arduino<L> {
    /// Opening the port restarts most boards, so keep saying hello until the
    /// firmware is up. `link` must have a short read timeout.
    pub fn connect(link: L, halt: &AtomicBool) -> Result<Self, String> {
        let mut a = Arduino { link, number: 0, got: vec![], analog_pins: 0, digital_pins: 0, volts_per_count: 0.0, stream: None, samples: VecDeque::new() };
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end && !halt.load(Relaxed) {
            let Ok(h) = a.ask(1, &[], Duration::from_millis(250)) else { continue };
            if h.len() != 8 || &h[..2] != b"kL" {
                continue;
            }
            if h[2] != PROTOCOL {
                return Err("The board has another version of the kLab firmware. Upload the one that came with this kLab.".into());
            }
            a.analog_pins = h[3];
            a.digital_pins = h[4];
            let counts = ((1u32 << h[5].min(24)) - 1) as f64;
            a.volts_per_count = u16::from_le_bytes([h[6], h[7]]) as f64 / 1000.0 / counts;
            return Ok(a);
        }
        Err("The board does not answer. Upload firmware/kLab_Arduino to it with the Arduino IDE, and close the IDE's Serial Monitor.".into())
    }

    fn ask(&mut self, command: u8, data: &[u8], patience: Duration) -> Result<Vec<u8>, String> {
        self.number = self.number.wrapping_add(1);
        let mut f = vec![b'K', self.number, command, data.len() as u8];
        f.extend_from_slice(data);
        f.push(crc8(&f[1..]));
        let lost = |e: std::io::Error| format!("Lost the connection to the board: {e}");
        self.link.write_all(&f).map_err(lost)?;
        self.link.flush().map_err(lost)?;
        let end = Instant::now() + patience;
        loop {
            while let Some((number, c, data)) = self.frame() {
                if c == 0xC0 {
                    self.take_samples(&data)?;
                } else if number == self.number {
                    return if c == command | 0x80 {
                        Ok(data)
                    } else {
                        Err("The board refused: it has no such pin, or the pin cannot do this.".into())
                    };
                } // else a late answer to an earlier question
            }
            if Instant::now() > end {
                return Err("The board stopped answering.".into());
            }
            self.fill()?;
        }
    }

    fn fill(&mut self) -> Result<(), String> {
        let mut some = [0; 1024];
        match self.link.read(&mut some) {
            Ok(0) => return Err("Lost the connection to the board.".into()),
            Ok(n) => self.got.extend_from_slice(&some[..n]),
            Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted) => {}
            Err(e) => return Err(format!("Lost the connection to the board: {e}")),
        }
        Ok(())
    }

    fn take_samples(&mut self, data: &[u8]) -> Result<(), String> {
        let words: Vec<u16> = data.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        let (Some((_, next)), Some((&first, samples))) = (&mut self.stream, words.split_first()) else { return Ok(()) };
        if first != *next {
            self.stream = None;
            return Err("Samples were lost: the board cannot keep this rate. Choose a lower one.".into());
        }
        *next = next.wrapping_add(samples.len() as u16);
        self.samples.extend(samples);
        // Nobody reads them: do not fill the memory.
        if self.samples.len() > 2_000_000 {
            self.stream = None;
            return Err("The samples are not read quickly enough: read more at a time.".into());
        }
        Ok(())
    }

    /// Takes the next whole frame out of what has arrived, skipping noise.
    fn frame(&mut self) -> Option<(u8, u8, Vec<u8>)> {
        loop {
            let start = self.got.iter().position(|&b| b == b'K').unwrap_or(self.got.len());
            self.got.drain(..start);
            let n = *self.got.get(3)? as usize;
            if n <= 80 {
                let crc = *self.got.get(4 + n)?;
                if crc == crc8(&self.got[1..4 + n]) {
                    let f: Vec<u8> = self.got.drain(..5 + n).collect();
                    return Some((f[1], f[2], f[4..4 + n].to_vec()));
                }
            }
            self.got.remove(0);
        }
    }

    fn pin(&self, pin: u8, count: u8, what: &str) -> Result<(), String> {
        if pin < count { Ok(()) } else { Err(format!("This board has no {what} pin {pin}: they go from 0 to {}.", count.saturating_sub(1))) }
    }
    fn number_from(&mut self, command: u8, data: &[u8]) -> Result<u16, String> {
        match self.ask(command, data, Duration::from_millis(500))?[..] {
            [lo, hi] => Ok(u16::from_le_bytes([lo, hi])),
            _ => Err("The board sent an answer kLab does not understand.".into()),
        }
    }
}

impl<L: Read + Write + Send> Board for Arduino<L> {
    fn analog_read(&mut self, pin: u8) -> Result<f64, String> {
        self.pin(pin, self.analog_pins, "analog")?;
        Ok(self.number_from(2, &[pin])? as f64 * self.volts_per_count)
    }
    fn digital_read(&mut self, pin: u8, pull_up: bool) -> Result<bool, String> {
        self.pin(pin, self.digital_pins, "digital")?;
        Ok(self.number_from(3, &[pin, pull_up as u8])? != 0)
    }
    fn digital_write(&mut self, pin: u8, level: bool) -> Result<(), String> {
        self.pin(pin, self.digital_pins, "digital")?;
        self.ask(4, &[pin, level as u8], Duration::from_millis(500)).map(|_| ())
    }
    fn pwm(&mut self, pin: u8, duty: f64) -> Result<(), String> {
        self.pin(pin, self.digital_pins, "digital")?;
        self.ask(5, &[pin, (duty * 255.0).round() as u8], Duration::from_millis(500)).map(|_| ())
    }
    fn servo(&mut self, pin: u8, angle: f64) -> Result<(), String> {
        self.pin(pin, self.digital_pins, "digital")?;
        self.ask(6, &[pin, angle.round().clamp(0.0, 180.0) as u8], Duration::from_millis(500)).map(|_| ())
    }
    fn tone(&mut self, pin: u8, hertz: f64) -> Result<(), String> {
        self.pin(pin, self.digital_pins, "digital")?;
        let [lo, hi] = (hertz.round().clamp(0.0, 65535.0) as u16).to_le_bytes();
        self.ask(7, &[pin, lo, hi], Duration::from_millis(500)).map(|_| ())
    }
    fn stream_start(&mut self, pin: u8, hertz: f64) -> Result<f64, String> {
        self.pin(pin, self.analog_pins, "analog")?;
        let period = period(hertz)?;
        self.stream_stop()?;
        // The first samples may come before the answer.
        self.stream = Some((period, 0));
        self.samples.clear();
        let mut d = vec![pin];
        d.extend(period.to_le_bytes());
        self.ask(8, &d, Duration::from_millis(500))?;
        Ok(1e6 / period as f64)
    }
    fn stream_read(&mut self, count: usize, halt: &AtomicBool) -> Result<Vec<f64>, String> {
        let mut quiet = Instant::now();
        while self.samples.len() < count {
            let Some((period, _)) = self.stream else { return Err(NO_STREAM.into()) };
            let before = self.samples.len();
            self.fill()?;
            while let Some((_, c, data)) = self.frame() {
                if c == 0xC0 {
                    self.take_samples(&data)?;
                }
            }
            if self.samples.len() > before {
                quiet = Instant::now();
            }
            if halt.load(Relaxed) || quiet.elapsed() > Duration::from_micros(period as u64 * 40) + Duration::from_secs(1) {
                return Err("The board stopped sending samples.".into());
            }
        }
        Ok(self.samples.drain(..count).map(|v| v as f64 * self.volts_per_count).collect())
    }
    fn stream_stop(&mut self) -> Result<(), String> {
        self.stream = None;
        self.ask(9, &[], Duration::from_millis(500)).map(|_| ())
    }
}

/// The board goes on sampling after we have gone unless told.
impl<L: Read + Write> Drop for Arduino<L> {
    fn drop(&mut self) {
        if self.stream.is_some() {
            let _ = self.ask(9, &[], Duration::from_millis(100));
        }
    }
}

const NO_STREAM: &str = "Start fast sampling first.";

/// Whole microseconds, as the board counts them.
fn period(hertz: f64) -> Result<u32, String> {
    if (0.1..=10_000.0).contains(&hertz) { Ok((1e6 / hertz).round() as u32) } else { Err("The sampling rate goes from 0.1 to 10 000 Hz.".into()) }
}

/// A board to try programs without one. A0 sine, A1 triangle, A2 square,
/// A3 noise, A4 steady 3.3 V, A5 follows the PWM of pin 9. Digital pins read
/// back what was written; pin 2 changes every second.
struct Simulated {
    start: Instant,
    level: [bool; 20],
    duty: f64,
    /// Sampling: pin, rate, when it began, samples given.
    stream: Option<(u8, f64, f64, u64)>,
}

impl Simulated {
    fn new() -> Self {
        Simulated { start: Instant::now(), level: [false; 20], duty: 0.0, stream: None }
    }
    fn pin(pin: u8, count: u8) -> Result<usize, String> {
        if pin < count { Ok(pin as usize) } else { Err(format!("The simulated board has no pin {pin} here: they go from 0 to {}.", count - 1)) }
    }
    fn volts(&self, pin: u8, t: f64) -> Result<f64, String> {
        let v = match Self::pin(pin, 6)? {
            0 => 2.5 + 2.0 * (std::f64::consts::PI * t).sin() + 0.06 * (random() - 0.5),
            1 => 5.0 * (1.0 - (t % 2.0 - 1.0).abs()),
            2 => if t % 2.0 < 1.0 { 0.0 } else { 5.0 },
            3 => 5.0 * random(),
            4 => 3.3,
            _ => 5.0 * self.duty,
        };
        Ok((v / 5.0 * 1023.0).round().clamp(0.0, 1023.0) * 5.0 / 1023.0)
    }
}

impl Board for Simulated {
    fn analog_read(&mut self, pin: u8) -> Result<f64, String> {
        self.volts(pin, self.start.elapsed().as_secs_f64())
    }
    fn digital_read(&mut self, pin: u8, _pull_up: bool) -> Result<bool, String> {
        let k = Self::pin(pin, 20)?;
        Ok(if k == 2 { self.start.elapsed().as_secs() % 2 == 1 } else { self.level[k] })
    }
    fn digital_write(&mut self, pin: u8, level: bool) -> Result<(), String> {
        self.level[Self::pin(pin, 20)?] = level;
        Ok(())
    }
    fn pwm(&mut self, pin: u8, duty: f64) -> Result<(), String> {
        if Self::pin(pin, 20)? == 9 {
            self.duty = duty;
        }
        Ok(())
    }
    fn servo(&mut self, pin: u8, _angle: f64) -> Result<(), String> {
        Self::pin(pin, 20).map(|_| ())
    }
    fn tone(&mut self, pin: u8, _hertz: f64) -> Result<(), String> {
        Self::pin(pin, 20).map(|_| ())
    }
    fn stream_start(&mut self, pin: u8, hertz: f64) -> Result<f64, String> {
        Self::pin(pin, 6)?;
        let rate = 1e6 / period(hertz)? as f64;
        self.stream = Some((pin, rate, self.start.elapsed().as_secs_f64(), 0));
        Ok(rate)
    }
    fn stream_read(&mut self, count: usize, halt: &AtomicBool) -> Result<Vec<f64>, String> {
        let (pin, rate, began, given) = self.stream.ok_or(NO_STREAM)?;
        let at = |k: u64| began + k as f64 / rate;
        let last = given + count as u64;
        while self.start.elapsed().as_secs_f64() < at(last) {
            if halt.load(Relaxed) {
                return Err("Stopped.".into());
            }
            let left = at(last) - self.start.elapsed().as_secs_f64();
            std::thread::sleep(Duration::from_secs_f64(left.clamp(0.0, 0.02)));
        }
        self.stream = Some((pin, rate, began, last));
        (given..last).map(|k| self.volts(pin, at(k))).collect()
    }
    fn stream_stop(&mut self) -> Result<(), String> {
        self.stream = None;
        Ok(())
    }
}
