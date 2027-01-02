//! Boards. An Arduino runs firmware/VIcraft_Arduino and talks in small frames:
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
const PROTOCOL: u8 = 2;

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
    /// How long a pulse lasts, in µs; 0 if none came within 40 ms. First sends
    /// a short one on `trigger`, as ultrasonic sensors want.
    fn pulse(&mut self, trigger: Option<u8>, pin: u8, high: bool) -> Result<f64, String>;
    /// Pulses on a pin since the first time this was asked.
    fn count(&mut self, pin: u8) -> Result<u32, String>;
    /// Writes bytes to an I²C device, then reads some. None: nobody is there.
    fn i2c(&mut self, address: u8, write: &[u8], read: u8) -> Result<Option<Vec<u8>>, String>;
    /// Samples one pin at a steady rate, timed by the board. Gives the rate.
    fn stream_start(&mut self, pin: u8, hertz: f64) -> Result<f64, String>;
    fn stream_read(&mut self, count: usize, halt: &AtomicBool) -> Result<Vec<f64>, String>;
    fn stream_stop(&mut self) -> Result<(), String>;
    /// Sends one command of the firmware as it is, and gives the bytes of the
    /// answer: what the ready-made blocks are built from.
    fn command(&mut self, command: u8, data: &[u8]) -> Result<Vec<u8>, String>;
    /// Analog pins, digital pins, and volts for one step of the converter.
    fn info(&self) -> (u8, u8, f64);
    // What only a Raspberry Pi has.
    /// Sends bytes to an SPI device and takes as many back.
    fn spi(&mut self, _device: u8, _bytes: &[u8]) -> Result<Vec<u8>, String> { Err(ONLY_PI.into()) }
    /// Degrees Celsius of each 1-Wire thermometer.
    fn thermometers(&mut self) -> Result<Vec<f64>, String> { Err(ONLY_PI.into()) }
    /// The processor's temperature, how busy it is and how full the memory, in %.
    fn health(&mut self) -> Result<[f64; 3], String> { Err(ONLY_PI.into()) }
}
const ONLY_PI: &str = "This block works on a Raspberry Pi only, not on an Arduino.";

/// The plain lines that the firmware also understands, answered for a board
/// that is only pretended: what a VI in LabVIEW sends over the serial port.
pub fn obey_line(b: &mut dyn Board, line: &str) -> String {
    let mut letters = line.chars();
    let what = letters.next().unwrap_or(' ');
    let v: Vec<f64> = letters.as_str().split_whitespace().map_while(|w| w.parse().ok()).collect();
    let byte = |k: usize| v.get(k).filter(|v| (0.0..256.0).contains(*v)).map(|v| *v as u8).ok_or(String::new());
    let real = |k: usize| v.get(k).copied().ok_or(String::new());
    let ok = |_: ()| "ok".to_string();
    let list = |v: Vec<u8>| v.iter().map(u8::to_string).collect::<Vec<_>>().join(" ");
    let mut answer = || -> Result<String, String> {
        Ok(match what {
            '?' => { let (a, d, step) = b.info(); format!("VIcraft {PROTOCOL} {a} {d} {step:.8}") }
            'A' => format!("{:.5}", b.analog_read(byte(0)?)?),
            'M' => (0..byte(0)?).map(|k| b.analog_read(k).map(|v| format!("{v:.5}"))).collect::<Result<Vec<_>, _>>()?.join(" "),
            'D' => (b.digital_read(byte(0)?, v.get(1).is_some_and(|v| *v != 0.0))? as u8).to_string(),
            'W' => b.digital_write(byte(0)?, real(1)? != 0.0).map(ok)?,
            'P' => b.pwm(byte(0)?, (real(1)? / 100.0).clamp(0.0, 1.0)).map(ok)?,
            'S' => b.servo(byte(0)?, real(1)?).map(ok)?,
            'T' => b.tone(byte(0)?, real(1)?).map(ok)?,
            'U' => b.pulse(Some(byte(0)?).filter(|t| *t != 255), byte(1)?, real(2)? != 0.0)?.to_string(),
            'C' => b.count(byte(0)?)?.to_string(),
            'I' => { let mut found = vec![]; for a in 8..120 { if b.i2c(a, &[], 0)?.is_some() { found.push(a) } } list(found) }
            'R' => list(b.i2c(byte(0)?, &[byte(1)?], byte(2)?)?.ok_or(String::new())?),
            _ => return Err(String::new()),
        })
    };
    answer().unwrap_or("error".into())
}

/// Sampling keeps count of what comes, so it has blocks of its own.
fn allowed(command: u8, length: usize) -> Result<(), String> {
    match command {
        8 | 9 => Err("Commands 8 and 9 sample quickly: use Start Fast Sampling and Stop Fast Sampling.".into()),
        1..=12 if length <= MOST_DATA => Ok(()),
        1..=12 => Err(format!("At most {MOST_DATA} bytes go with a command.")),
        _ => Err(format!("The VIcraft firmware has no command {command}.")),
    }
}
/// As much as the firmware takes in one frame.
const MOST_DATA: usize = 16;

pub fn open(port: &str, halt: &AtomicBool) -> Result<Box<dyn Board>, String> {
    if port == SIMULATED {
        return Ok(Box::new(Simulated::new()));
    }
    if port == crate::pi::REAL || port == crate::pi::SIMULATED {
        return crate::pi::open(port);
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
                return Err("The board has another version of the VIcraft firmware. Upload the new sketch (menu Operate, Get the Arduino Sketch).".into());
            }
            a.analog_pins = h[3];
            a.digital_pins = h[4];
            let counts = ((1u32 << h[5].min(24)) - 1) as f64;
            a.volts_per_count = u16::from_le_bytes([h[6], h[7]]) as f64 / 1000.0 / counts;
            return Ok(a);
        }
        Err("The board does not answer. Upload the VIcraft sketch to it once with the Arduino IDE (menu Operate, Get the Arduino Sketch), and close the IDE's Serial Monitor.".into())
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
    fn long_from(&mut self, command: u8, data: &[u8]) -> Result<u32, String> {
        match self.ask(command, data, Duration::from_millis(500))?[..] {
            [a, b, c, d] => Ok(u32::from_le_bytes([a, b, c, d])),
            _ => Err("The board sent an answer VIcraft does not understand.".into()),
        }
    }
    fn number_from(&mut self, command: u8, data: &[u8]) -> Result<u16, String> {
        match self.ask(command, data, Duration::from_millis(500))?[..] {
            [lo, hi] => Ok(u16::from_le_bytes([lo, hi])),
            _ => Err("The board sent an answer VIcraft does not understand.".into()),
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
    fn pulse(&mut self, trigger: Option<u8>, pin: u8, high: bool) -> Result<f64, String> {
        for p in trigger.into_iter().chain([pin]) {
            self.pin(p, self.digital_pins, "digital")?;
        }
        if self.stream.is_some() {
            return Err("Pulses cannot be timed during fast sampling.".into());
        }
        Ok(self.long_from(11, &[trigger.unwrap_or(255), pin, high as u8])? as f64)
    }
    fn count(&mut self, pin: u8) -> Result<u32, String> {
        self.pin(pin, self.digital_pins, "digital")?;
        self.long_from(12, &[pin]).map_err(|e| if e.contains("refused") { format!("The board cannot count pulses on pin {pin}. On an Uno only pins 2 and 3 can; two pins at most.") } else { e })
    }
    fn i2c(&mut self, address: u8, write: &[u8], read: u8) -> Result<Option<Vec<u8>>, String> {
        let mut d = vec![address, read];
        d.extend_from_slice(write);
        let got = self.ask(10, &d, Duration::from_millis(500))?;
        Ok(got.split_first().filter(|(there, _)| **there == 1).map(|(_, data)| data.to_vec()))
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
    fn command(&mut self, command: u8, data: &[u8]) -> Result<Vec<u8>, String> {
        allowed(command, data.len())?;
        if command == 11 && self.stream.is_some() {
            return Err("Pulses cannot be timed during fast sampling.".into());
        }
        self.ask(command, data, Duration::from_millis(500))
    }
    fn info(&self) -> (u8, u8, f64) {
        (self.analog_pins, self.digital_pins, self.volts_per_count)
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

/// Sound goes there and back at 343 m/s.
pub const CM_PER_US: f64 = 0.01715;

const NO_STREAM: &str = "Start fast sampling first.";

/// Whole microseconds, as the board counts them.
fn period(hertz: f64) -> Result<u32, String> {
    if (0.1..=10_000.0).contains(&hertz) { Ok((1e6 / hertz).round() as u32) } else { Err("The sampling rate goes from 0.1 to 10 000 Hz.".into()) }
}

/// A board to try programs without one. A0 sine, A1 triangle, A2 square,
/// A3 noise, A4 steady 3.3 V, A5 follows the PWM of pin 9. Digital pins read
/// back what was written; pin 2 changes every second, and counts 25 pulses a
/// second. An ultrasonic sensor sees something move between 10 and 50 cm. An
/// I²C temperature sensor (TMP102) is at address 72.
pub struct Simulated {
    start: Instant,
    level: [bool; 20],
    duty: f64,
    memory: [u8; 32],
    register: u8,
    /// Sampling: pin, rate, when it began, samples given.
    stream: Option<(u8, f64, f64, u64)>,
}

impl Simulated {
    pub fn new() -> Self {
        Simulated { start: Instant::now(), level: [false; 20], duty: 0.0, memory: [0; 32], register: 0, stream: None }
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
    fn pulse(&mut self, trigger: Option<u8>, pin: u8, _high: bool) -> Result<f64, String> {
        Self::pin(pin, 20)?;
        let cm = 30.0 + 20.0 * (self.start.elapsed().as_secs_f64() * 0.8).sin() + 0.3 * (random() - 0.5);
        Ok(if trigger.is_some() { (cm / CM_PER_US).round() } else { 1500.0 })
    }
    fn count(&mut self, pin: u8) -> Result<u32, String> {
        Self::pin(pin, 20)?;
        Ok((self.start.elapsed().as_secs_f64() * 25.0) as u32)
    }
    fn i2c(&mut self, address: u8, write: &[u8], read: u8) -> Result<Option<Vec<u8>>, String> {
        if address != 72 {
            return Ok(None);
        }
        if let Some((&r, data)) = write.split_first() {
            self.register = r;
            for (k, &v) in data.iter().enumerate() {
                self.memory[(r as usize + k) % 32] = v;
            }
        }
        let t = 22.0 + 1.5 * (self.start.elapsed().as_secs_f64() * 0.3).sin();
        self.memory[..2].copy_from_slice(&(((t * 16.0).round() as i16) << 4).to_be_bytes());
        Ok(Some((0..read as usize).map(|k| self.memory[(self.register as usize + k) % 32]).collect()))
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
    fn command(&mut self, command: u8, data: &[u8]) -> Result<Vec<u8>, String> {
        allowed(command, data.len())?;
        let step = 5.0 / 1023.0;
        let word = |v: f64| (v as u16).to_le_bytes().to_vec();
        Ok(match (command, data) {
            (1, _) => vec![b'k', b'L', PROTOCOL, 6, 20, 10, 0x88, 0x13],
            (2, &[pin]) => word((self.analog_read(pin)? / step).round()),
            (3, &[pin, pull_up]) => word(self.digital_read(pin, pull_up != 0)? as u8 as f64),
            (4, &[pin, level]) => self.digital_write(pin, level != 0).map(|_| vec![])?,
            (5, &[pin, duty]) => self.pwm(pin, duty as f64 / 255.0).map(|_| vec![])?,
            (6, &[pin, angle]) => self.servo(pin, angle as f64).map(|_| vec![])?,
            (7, &[pin, lo, hi]) => self.tone(pin, u16::from_le_bytes([lo, hi]) as f64).map(|_| vec![])?,
            (10, [address, read, write @ ..]) => match self.i2c(*address, write, *read)? {
                Some(got) => [vec![1], got].concat(),
                None => vec![0],
            },
            (11, &[trigger, pin, high]) => (self.pulse((trigger != 255).then_some(trigger), pin, high != 0)? as u32).to_le_bytes().to_vec(),
            (12, &[pin]) => self.count(pin)?.to_le_bytes().to_vec(),
            _ => return Err(format!("Command {command} wants another number of bytes than {}.", data.len())),
        })
    }
    fn info(&self) -> (u8, u8, f64) {
        (6, 20, 5.0 / 1023.0)
    }
    fn stream_stop(&mut self) -> Result<(), String> {
        self.stream = None;
        Ok(())
    }
}
