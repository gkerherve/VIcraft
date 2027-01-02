//! A Raspberry Pi's own pins, through what Linux gives every program: the GPIO
//! character device, /dev/i2c-1, /dev/spidev0.x and the 1-Wire folder. Pins go
//! by their GPIO (BCM) number. A Pi has no analog inputs: Analog Read asks an
//! MCP3008 converter on the first SPI device. The pretend Pi works anywhere.
use crate::board::{Board, CM_PER_US};
use crate::ops::random;
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

pub const REAL: &str = "Raspberry Pi";
pub const SIMULATED: &str = "Simulated Pi";
/// GPIO 0 to 27 come out on the header.
const PINS: u8 = 28;
/// The converter runs on the Pi's 3.3 V.
const STEP: f64 = 3.3 / 1023.0;
const NO_SKETCH: &str = "A Raspberry Pi has no VIcraft sketch to send a command to.";
const NO_STREAM: &str = "A Raspberry Pi has no fast sampling of its own. Use Analog Read in a loop, or an Arduino.";

pub fn open(port: &str) -> Result<Box<dyn Board>, String> {
    if port == SIMULATED { return Ok(Box::new(Simulated::new())) }
    #[cfg(target_os = "linux")]
    { Ok(Box::new(linux::Pi::open()?)) }
    #[cfg(not(target_os = "linux"))]
    { Err("This computer is not a Raspberry Pi. Run the program on the Pi, or right-click the Open block and choose the simulated one.".into()) }
}

fn pin(p: u8) -> Result<u8, String> {
    if p < PINS { Ok(p) } else { Err(format!("A Raspberry Pi has no GPIO {p} on its header: they go from 0 to {}. Use the GPIO number, not the place on the header.", PINS - 1)) }
}
fn channel(c: u8) -> Result<u8, String> {
    if c < 8 { Ok(c) } else { Err(format!("The MCP3008 has no channel {c}: they go from 0 to 7.")) }
}
/// What is sent to an MCP3008 to read a channel, and what its answer says.
#[cfg(any(target_os = "linux", test))]
fn ask_mcp(c: u8) -> [u8; 3] { [1, (8 + c) << 4, 0] }
#[cfg(any(target_os = "linux", test))]
fn mcp_said(b: &[u8]) -> f64 { (((b[1] & 3) as u16) << 8 | b[2] as u16) as f64 * STEP }

/// A Pi to try programs without one. GPIO 27 is a button pressed every other
/// second, 22 a motion sensor, 25 a fan's 25 pulses a second; the others read
/// back what was written. MCP3008: 0 a knob, 1 light, 2 soil that dries and is
/// watered by GPIO 5, 3 noise, 4 steady 1.65 V, 5 follows the PWM of GPIO 18.
/// I²C: a thermometer (TMP102) at 72, light (BH1750) at 35, tilt (MPU-6050) at 104.
pub struct Simulated {
    start: Instant,
    level: [bool; PINS as usize],
    duty: f64,
    /// How wet the soil is, 0 to 1, and when that was so.
    soil: (f64, f64),
    register: HashMap<u8, u8>,
    memory: HashMap<(u8, u8), u8>,
}
impl Simulated {
    fn new() -> Self {
        Simulated { start: Instant::now(), level: [false; PINS as usize], duty: 0.0, soil: (0.6, 0.0), register: HashMap::new(), memory: HashMap::new() }
    }
    fn t(&self) -> f64 { self.start.elapsed().as_secs_f64() }
    fn volts(&mut self, c: u8) -> f64 {
        let t = self.t();
        // Dries in half a minute, is wet again after a few seconds of water.
        let (was, at) = self.soil;
        let soil = (was + (t - at) * if self.level[5] { 0.15 } else { -0.03 }).clamp(0.0, 1.0);
        self.soil = (soil, t);
        let v = match c {
            0 => 1.65 + 1.5 * (0.7 * t).sin(),
            1 => 1.8 + 1.2 * (0.25 * t).sin() + 0.05 * (random() - 0.5),
            2 => 0.4 + 2.4 * soil + 0.02 * (random() - 0.5),
            3 => 3.3 * random(),
            4 => 1.65,
            5 => 3.3 * self.duty,
            _ => 0.0,
        };
        (v / STEP).round().clamp(0.0, 1023.0) * STEP
    }
    fn sense(&self, address: u8, register: u8) -> Option<Vec<u8>> {
        let t = self.t();
        let word = |v: f64| (v.round() as i16).to_be_bytes();
        match (address, register) {
            (72, 0) => Some((((22.0 + 1.5 * (0.3 * t).sin()) * 16.0).round() as i16 * 16).to_be_bytes().to_vec()),
            // Lux × 1.2, in whichever mode it is asked.
            (35, _) => Some(word((420.0 + 300.0 * (0.25 * t).sin()) * 1.2).to_vec()),
            (104, 0x3b) => {
                let (roll, pitch) = (0.5 * (0.8 * t).sin(), 0.3 * (0.5 * t).sin());
                Some([pitch.sin() * -1.0, roll.sin() * pitch.cos(), roll.cos() * pitch.cos()].iter().flat_map(|g| word(g * 16384.0)).collect())
            }
            (104, 0x75) => Some(vec![104]),
            _ => None,
        }
    }
}
impl Board for Simulated {
    fn analog_read(&mut self, c: u8) -> Result<f64, String> { Ok(self.volts(channel(c)?)) }
    fn digital_read(&mut self, p: u8, _pull_up: bool) -> Result<bool, String> {
        let t = self.t();
        Ok(match pin(p)? {
            // A button to ground, with the pull-up: pressed is low.
            27 => t % 2.0 < 1.0,
            22 => t % 7.0 > 4.5,
            p => self.level[p as usize],
        })
    }
    fn digital_write(&mut self, p: u8, level: bool) -> Result<(), String> {
        let k = pin(p)? as usize;
        self.volts(2);
        self.level[k] = level;
        if p == 18 { self.duty = level as u8 as f64 }
        Ok(())
    }
    fn pwm(&mut self, p: u8, duty: f64) -> Result<(), String> {
        if pin(p)? == 18 { self.duty = duty }
        Ok(())
    }
    fn servo(&mut self, p: u8, _angle: f64) -> Result<(), String> { pin(p).map(|_| ()) }
    fn tone(&mut self, p: u8, _hertz: f64) -> Result<(), String> { pin(p).map(|_| ()) }
    fn pulse(&mut self, trigger: Option<u8>, p: u8, _high: bool) -> Result<f64, String> {
        pin(p)?;
        if let Some(t) = trigger { pin(t)?; }
        let cm = 30.0 + 20.0 * (self.t() * 0.8).sin() + 0.3 * (random() - 0.5);
        Ok(if trigger.is_some() { (cm / CM_PER_US).round() } else { 1500.0 })
    }
    fn count(&mut self, p: u8) -> Result<u32, String> { pin(p)?; Ok((self.t() * 25.0) as u32) }
    fn i2c(&mut self, address: u8, write: &[u8], read: u8) -> Result<Option<Vec<u8>>, String> {
        if ![35, 72, 104].contains(&address) { return Ok(None) }
        if let Some((&r, data)) = write.split_first() {
            self.register.insert(address, r);
            for (k, v) in data.iter().enumerate() { self.memory.insert((address, r.wrapping_add(k as u8)), *v); }
        }
        let r = self.register.get(&address).copied().unwrap_or(0);
        let now = self.sense(address, r).unwrap_or_default();
        Ok(Some((0..read).map(|k| now.get(k as usize).copied().or(self.memory.get(&(address, r.wrapping_add(k))).copied()).unwrap_or(0)).collect()))
    }
    fn stream_start(&mut self, _: u8, _: f64) -> Result<f64, String> { Err(NO_STREAM.into()) }
    fn stream_read(&mut self, _: usize, _: &AtomicBool) -> Result<Vec<f64>, String> { Err(NO_STREAM.into()) }
    fn stream_stop(&mut self) -> Result<(), String> { Err(NO_STREAM.into()) }
    fn command(&mut self, _: u8, _: &[u8]) -> Result<Vec<u8>, String> { Err(NO_SKETCH.into()) }
    fn info(&self) -> (u8, u8, f64) { (8, PINS, STEP) }
    fn spi(&mut self, _device: u8, bytes: &[u8]) -> Result<Vec<u8>, String> {
        // An MCP3008 on either; anything else it is sent gets noughts.
        Ok(match *bytes {
            [1, c, _] if c & 0x80 != 0 => { let v = (self.volts((c >> 4) & 7) / STEP).round() as u16; vec![0, (v >> 8) as u8, v as u8] }
            _ => vec![0; bytes.len()],
        })
    }
    fn thermometers(&mut self) -> Result<Vec<f64>, String> {
        let t = self.t();
        Ok([21.0 + 2.0 * (0.2 * t).sin(), 4.0 + 0.5 * (0.5 * t).sin()].map(|v| (v * 16.0).round() / 16.0).to_vec())
    }
    fn health(&mut self) -> Result<[f64; 3], String> {
        let t = self.t();
        Ok([55.0 + 10.0 * (0.4 * t).sin(), 35.0 + 25.0 * (0.4 * t + 0.6).sin(), 41.0])
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::fs::{File, OpenOptions};
    use std::io::{Error, ErrorKind, Read};
    use std::os::fd::{AsRawFd, FromRawFd};
    use std::os::unix::fs::OpenOptionsExt;
    use std::sync::{Arc, Condvar, Mutex};
    use std::time::Duration;

    // ---- What linux/gpio.h, linux/i2c-dev.h and linux/spi/spidev.h lay down ----
    #[repr(C)]
    struct ChipInfo { name: [u8; 32], label: [u8; 32], lines: u32 }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Attribute { id: u32, padding: u32, value: u64, mask: u64 }
    #[repr(C)]
    struct Request {
        offsets: [u32; 64], consumer: [u8; 32],
        flags: u64, attributes: u32, pad: [u32; 5], attribute: [Attribute; 10],
        lines: u32, buffer: u32, pad2: [u32; 5], fd: i32,
    }
    #[repr(C)]
    struct Levels { bits: u64, mask: u64 }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Edge { at: u64, id: u32, offset: u32, number: u32, of_line: u32, pad: [u32; 6] }
    #[repr(C)]
    struct Message { address: u16, flags: u16, length: u16, bytes: *mut u8 }
    #[repr(C)]
    struct Messages { all: *mut Message, count: u32 }
    #[repr(C)]
    #[derive(Default)]
    struct Transfer { send: u64, take: u64, length: u32, speed: u32, delay: u16, bits: u8, change: u8, send_wires: u8, take_wires: u8, word_delay: u8, pad: u8 }
    const _: () = assert!(size_of::<ChipInfo>() == 68 && size_of::<Request>() == 592 && size_of::<Levels>() == 16 && size_of::<Edge>() == 48 && size_of::<Transfer>() == 32);

    const fn code(way: u32, kind: u8, number: u8, size: usize) -> u32 { way << 30 | (size as u32) << 16 | (kind as u32) << 8 | number as u32 }
    const CHIP_INFO: u32 = code(2, 0xb4, 1, 68);
    const GET_LINE: u32 = code(3, 0xb4, 7, 592);
    const GET_LEVELS: u32 = code(3, 0xb4, 0xe, 16);
    const SET_LEVELS: u32 = code(3, 0xb4, 0xf, 16);
    const I2C_RDWR: u32 = 0x0707;
    const SPI_MESSAGE: u32 = code(1, b'k', 0, 32);
    const INPUT: u64 = 1 << 2;
    const OUTPUT: u64 = 1 << 3;
    const RISING: u64 = 1 << 4;
    const FALLING: u64 = 1 << 5;
    const PULL_UP: u64 = 1 << 8;
    const NO_PULL: u64 = 1 << 10;

    fn ask<T>(f: &File, request: u32, what: &mut T) -> Result<i32, Error> {
        // SAFETY: each request above goes with the struct the kernel fills or reads.
        let n = unsafe { libc::ioctl(f.as_raw_fd(), request as _, what as *mut T) };
        if n < 0 { Err(Error::last_os_error()) } else { Ok(n) }
    }
    fn plain(path: &str, e: Error, off: &str) -> String {
        match e.kind() {
            ErrorKind::PermissionDenied => format!("You may not use {path}. Add yourself to the groups gpio, i2c and spi (sudo usermod -aG gpio,i2c,spi $USER), then log out and in."),
            ErrorKind::NotFound => off.to_string(),
            _ => format!("{path}: {e}."),
        }
    }

    /// Whoever holds it has the pin; letting go gives it back.
    struct Line(File);
    impl Line {
        fn take(chip: &File, pin: u8, flags: u64, high: bool) -> Result<Line, String> {
            let mut r = Request { offsets: [0; 64], consumer: [0; 32], flags, attributes: 0, pad: [0; 5], attribute: [Attribute::default(); 10], lines: 1, buffer: 1024, pad2: [0; 5], fd: -1 };
            r.offsets[0] = pin as u32;
            r.consumer[..7].copy_from_slice(b"VIcraft");
            if flags & OUTPUT != 0 {
                // Begins at its level, without a blink.
                r.attributes = 1;
                r.attribute[0] = Attribute { id: 2, padding: 0, value: high as u64, mask: 1 };
            }
            ask(chip, GET_LINE, &mut r).map_err(|e| if e.raw_os_error() == Some(libc::EBUSY) { format!("GPIO {pin} is used by another program, or by I²C, SPI or 1-Wire.") } else { format!("GPIO {pin}: {e}.") })?;
            // SAFETY: the kernel has just made this descriptor for us.
            Ok(Line(unsafe { File::from_raw_fd(r.fd) }))
        }
        fn level(&self) -> Result<bool, String> {
            let mut v = Levels { bits: 0, mask: 1 };
            ask(&self.0, GET_LEVELS, &mut v).map_err(|e| format!("Could not read the pin: {e}."))?;
            Ok(v.bits & 1 != 0)
        }
        fn set(&self, high: bool) -> Result<(), String> {
            ask(&self.0, SET_LEVELS, &mut Levels { bits: high as u64, mask: 1 }).map(|_| ()).map_err(|e| format!("Could not set the pin: {e}."))
        }
        /// The edges that come within a time.
        fn edges(&mut self, wait: Duration) -> Result<Vec<Edge>, String> {
            let mut p = libc::pollfd { fd: self.0.as_raw_fd(), events: libc::POLLIN, revents: 0 };
            // SAFETY: one descriptor that we hold.
            if unsafe { libc::poll(&mut p, 1, wait.as_millis() as i32) } <= 0 { return Ok(vec![]) }
            let mut b = [0u8; 48 * 64];
            let n = self.0.read(&mut b).map_err(|e| format!("Could not read the pin’s edges: {e}."))?;
            // SAFETY: an Edge is plain numbers, and the bytes are whole ones.
            Ok(b[..n].chunks_exact(48).map(|c| unsafe { std::ptr::read_unaligned(c.as_ptr() as *const Edge) }).collect())
        }
    }

    /// A pin that goes on and off by itself. Seconds: of a turn, and of its high part.
    struct Beat { wish: Arc<(Mutex<(f64, f64, bool)>, Condvar)>, thread: Option<std::thread::JoinHandle<()>> }
    impl Beat {
        fn start(line: Line, turn: f64, high: f64) -> Beat {
            let wish = Arc::new((Mutex::new((turn, high, false)), Condvar::new()));
            let w = wish.clone();
            let thread = std::thread::spawn(move || {
                let mut next = Instant::now();
                loop {
                    let held = w.0.lock().unwrap_or_else(|e| e.into_inner());
                    let (turn, high, end) = *held;
                    if end { break }
                    if high <= 0.0 || high >= turn {
                        let _ = line.set(high > 0.0);
                        // Until something else is wanted.
                        drop(w.1.wait_while(held, |q| *q == (turn, high, false)));
                        next = Instant::now();
                        continue;
                    }
                    drop(held);
                    let _ = line.set(true);
                    until(next + Duration::from_secs_f64(high));
                    let _ = line.set(false);
                    next += Duration::from_secs_f64(turn);
                    until(next);
                    // Held up for long: do not hurry to catch up.
                    if next.elapsed() > Duration::from_millis(50) { next = Instant::now() }
                }
                let _ = line.set(false);
            });
            Beat { wish, thread: Some(thread) }
        }
        fn change(&self, turn: f64, high: f64) { *self.wish.0.lock().unwrap_or_else(|e| e.into_inner()) = (turn, high, false); self.wish.1.notify_all(); }
    }
    impl Drop for Beat {
        fn drop(&mut self) {
            self.wish.0.lock().unwrap_or_else(|e| e.into_inner()).2 = true;
            self.wish.1.notify_all();
            if let Some(t) = self.thread.take() { let _ = t.join(); }
        }
    }
    /// Sleeps most of it and watches the clock for the last bit.
    fn until(t: Instant) {
        if let Some(d) = t.checked_duration_since(Instant::now()).and_then(|d| d.checked_sub(Duration::from_micros(80))) { std::thread::sleep(d) }
        while Instant::now() < t { std::hint::spin_loop() }
    }

    enum Use { In(Line, bool), Out(Line), Beat(Beat), Count(Line, u32) }
    pub struct Pi { chip: File, pins: HashMap<u8, Use>, i2c: Option<File>, spi: HashMap<u8, File> }
    impl Pi {
        pub fn open() -> Result<Pi, String> {
            // Another chip, for tests.
            if let Ok(p) = std::env::var("VICRAFT_GPIOCHIP") { return File::open(&p).map(Self::with).map_err(|e| format!("{p}: {e}.")) }
            let mut barred = None;
            for k in 0..16 {
                let path = format!("/dev/gpiochip{k}");
                let f = match File::open(&path) { Ok(f) => f, Err(e) => { if e.kind() == ErrorKind::PermissionDenied { barred = Some(plain(&path, e, "")) } continue } };
                let mut i = ChipInfo { name: [0; 32], label: [0; 32], lines: 0 };
                // Pi 0 to 3, Pi 4, Pi 5.
                if ask(&f, CHIP_INFO, &mut i).is_ok() && [&b"pinctrl-bcm2835"[..], b"pinctrl-bcm2711", b"pinctrl-rp1"].iter().any(|n| i.label.starts_with(n)) { return Ok(Self::with(f)) }
            }
            Err(barred.unwrap_or("This computer is not a Raspberry Pi, or its pins cannot be reached. Right-click the Open block to choose the simulated one.".into()))
        }
        fn with(chip: File) -> Pi { Pi { chip, pins: HashMap::new(), i2c: None, spi: HashMap::new() } }
        fn take(&mut self, p: u8, flags: u64, high: bool) -> Result<Line, String> {
            // What it did before ends first.
            self.pins.remove(&p);
            Line::take(&self.chip, p, flags, high)
        }
        fn beat(&mut self, p: u8, turn: f64, high: f64) -> Result<(), String> {
            if let Some(Use::Beat(b)) = self.pins.get(&p) { b.change(turn, high); return Ok(()) }
            let line = self.take(pin(p)?, OUTPUT, false)?;
            self.pins.insert(p, Use::Beat(Beat::start(line, turn, high)));
            Ok(())
        }
    }
    impl Board for Pi {
        fn analog_read(&mut self, c: u8) -> Result<f64, String> { Ok(mcp_said(&self.spi(0, &ask_mcp(channel(c)?))?)) }
        fn digital_read(&mut self, p: u8, pull_up: bool) -> Result<bool, String> {
            match self.pins.get(&pin(p)?) {
                Some(Use::Out(l)) => return l.level(),
                Some(Use::In(l, up)) if *up == pull_up => return l.level(),
                _ => {}
            }
            let line = self.take(p, INPUT | if pull_up { PULL_UP } else { NO_PULL }, false)?;
            // The pull-up needs a moment.
            std::thread::sleep(Duration::from_micros(50));
            let v = line.level();
            self.pins.insert(p, Use::In(line, pull_up));
            v
        }
        fn digital_write(&mut self, p: u8, level: bool) -> Result<(), String> {
            if let Some(Use::Out(l)) = self.pins.get(&pin(p)?) { return l.set(level) }
            let line = self.take(p, OUTPUT, level)?;
            self.pins.insert(p, Use::Out(line));
            Ok(())
        }
        fn pwm(&mut self, p: u8, duty: f64) -> Result<(), String> { self.beat(p, 0.005, 0.005 * duty) }
        fn servo(&mut self, p: u8, angle: f64) -> Result<(), String> { self.beat(p, 0.02, (544.0 + 1856.0 * angle.clamp(0.0, 180.0) / 180.0) * 1e-6) }
        fn tone(&mut self, p: u8, hertz: f64) -> Result<(), String> {
            if hertz <= 0.0 { return self.beat(p, 1.0, 0.0) }
            if hertz > 5000.0 { return Err("A tone on a Raspberry Pi goes up to 5000 Hz.".into()) }
            self.beat(p, 1.0 / hertz, 0.5 / hertz)
        }
        fn pulse(&mut self, trigger: Option<u8>, p: u8, high: bool) -> Result<f64, String> {
            if trigger == Some(p) { return Err("The trigger and the echo need a pin each.".into()) }
            let mut echo = self.take(pin(p)?, INPUT | RISING | FALLING, false)?;
            if let Some(t) = trigger {
                self.digital_write(t, false)?;
                until(Instant::now() + Duration::from_micros(4));
                self.digital_write(t, true)?;
                until(Instant::now() + Duration::from_micros(10));
                self.digital_write(t, false)?;
            }
            let (end, mut began) = (Instant::now() + Duration::from_millis(40), None);
            while let Some(left) = end.checked_duration_since(Instant::now()).filter(|d| d.as_millis() > 0) {
                for e in echo.edges(left)? {
                    // 1 is a rising edge, 2 a falling one; the kernel has stamped them.
                    match began { _ if (e.id == 1) == high => began = Some(e.at), Some(b) => return Ok((e.at - b) as f64 / 1000.0), None => {} }
                }
            }
            Ok(0.0)
        }
        fn count(&mut self, p: u8) -> Result<u32, String> {
            if !matches!(self.pins.get(&pin(p)?), Some(Use::Count(..))) {
                let line = self.take(p, INPUT | RISING | PULL_UP, false)?;
                self.pins.insert(p, Use::Count(line, 0));
            }
            let Some(Use::Count(line, n)) = self.pins.get_mut(&p) else { return Ok(0) };
            loop {
                let all = line.edges(Duration::ZERO)?;
                // Numbered by the kernel, so none is missed when many wait here.
                // Only those microseconds apart can run together before that.
                if let Some(e) = all.last() { *n = e.of_line }
                if all.len() < 64 { return Ok(*n) }
            }
        }
        fn i2c(&mut self, address: u8, write: &[u8], read: u8) -> Result<Option<Vec<u8>>, String> {
            const PATH: &str = "/dev/i2c-1";
            if self.i2c.is_none() {
                self.i2c = Some(OpenOptions::new().read(true).write(true).open(PATH).map_err(|e| plain(PATH, e, "I²C is switched off. Turn it on with sudo raspi-config, under Interface Options, then try again."))?);
            }
            // Looking who is there reads one byte: not every Pi can send nothing.
            let (mut out, mut got) = (write.to_vec(), vec![0u8; if write.is_empty() { read.max(1) } else { read } as usize]);
            let mut all = vec![];
            if !out.is_empty() { all.push(Message { address: address as u16, flags: 0, length: out.len() as u16, bytes: out.as_mut_ptr() }) }
            if !got.is_empty() { all.push(Message { address: address as u16, flags: 1, length: got.len() as u16, bytes: got.as_mut_ptr() }) }
            let mut m = Messages { all: all.as_mut_ptr(), count: all.len() as u32 };
            match ask(self.i2c.as_ref().unwrap(), I2C_RDWR, &mut m) {
                Ok(_) => { got.truncate(read as usize); Ok(Some(got)) }
                Err(e) if matches!(e.raw_os_error(), Some(libc::ENXIO | libc::EREMOTEIO | libc::EIO)) => Ok(None),
                Err(e) => Err(format!("I²C, address {address}: {e}.")),
            }
        }
        fn stream_start(&mut self, _: u8, _: f64) -> Result<f64, String> { Err(NO_STREAM.into()) }
        fn stream_read(&mut self, _: usize, _: &AtomicBool) -> Result<Vec<f64>, String> { Err(NO_STREAM.into()) }
        fn stream_stop(&mut self) -> Result<(), String> { Err(NO_STREAM.into()) }
        fn command(&mut self, _: u8, _: &[u8]) -> Result<Vec<u8>, String> { Err(NO_SKETCH.into()) }
        fn info(&self) -> (u8, u8, f64) { (8, PINS, STEP) }
        fn spi(&mut self, device: u8, bytes: &[u8]) -> Result<Vec<u8>, String> {
            let path = format!("/dev/spidev0.{device}");
            let f = match self.spi.entry(device) {
                std::collections::hash_map::Entry::Occupied(f) => f.into_mut(),
                std::collections::hash_map::Entry::Vacant(v) => v.insert(OpenOptions::new().read(true).write(true).custom_flags(libc::O_CLOEXEC).open(&path).map_err(|e| plain(&path, e, "SPI is switched off, or there is no such device. Turn it on with sudo raspi-config, under Interface Options, then try again."))?),
            };
            let mut got = vec![0u8; bytes.len()];
            if bytes.is_empty() { return Ok(got) }
            let mut t = Transfer { send: bytes.as_ptr() as u64, take: got.as_mut_ptr() as u64, length: bytes.len() as u32, speed: 1_000_000, bits: 8, ..Default::default() };
            ask(f, SPI_MESSAGE, &mut t).map_err(|e| format!("{path}: {e}."))?;
            Ok(got)
        }
        fn thermometers(&mut self) -> Result<Vec<f64>, String> {
            let none = "No 1-Wire thermometer was found. Turn 1-Wire on with sudo raspi-config, restart the Pi, and check the wiring (data on GPIO 4, with a 4.7 kΩ resistor to 3.3 V).";
            let mut all: Vec<_> = std::fs::read_dir("/sys/bus/w1/devices").map_err(|_| none)?.flatten().map(|d| d.path())
                .filter(|p| p.file_name().is_some_and(|n| ["28-", "10-", "22-", "3b-", "42-"].iter().any(|f| n.to_string_lossy().starts_with(f)))).collect();
            all.sort();
            if all.is_empty() { return Err(none.into()) }
            // One that does not answer is NaN; the others keep their places.
            Ok(all.iter().map(|p| std::fs::read_to_string(p.join("temperature")).ok().and_then(|t| t.trim().parse::<f64>().ok()).map_or(f64::NAN, |v| v / 1000.0)).collect())
        }
        fn health(&mut self) -> Result<[f64; 3], String> {
            let text = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
            let heat = text("/sys/class/thermal/thermal_zone0/temp").trim().parse::<f64>().map_or(f64::NAN, |v| v / 1000.0);
            let cores = std::thread::available_parallelism().map_or(1.0, |n| n.get() as f64);
            let load = text("/proc/loadavg").split_whitespace().next().and_then(|v| v.parse::<f64>().ok()).map_or(f64::NAN, |v| v / cores * 100.0);
            let memory = text("/proc/meminfo");
            let of = |name: &str| memory.lines().find_map(|l| l.strip_prefix(name)).and_then(|l| l.split_whitespace().next()).and_then(|v| v.parse::<f64>().ok()).unwrap_or(f64::NAN);
            Ok([heat, load, (1.0 - of("MemAvailable:") / of("MemTotal:")) * 100.0])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_converter_and_what_it_says() {
        assert_eq!((ask_mcp(0), ask_mcp(5)), ([1, 0x80, 0], [1, 0xd0, 0]));
        assert!((mcp_said(&[0xff, 0xff, 0xff]) - 3.3).abs() < 1e-9);
        let mut b = Simulated::new();
        b.pwm(18, 0.5).unwrap();
        // By hand over SPI, and as Analog Read does it.
        assert_eq!(mcp_said(&b.spi(0, &ask_mcp(5)).unwrap()), b.analog_read(5).unwrap());
        assert!((b.analog_read(5).unwrap() - 1.65).abs() < 0.01);
        assert!(b.analog_read(8).is_err() && b.digital_read(28, false).is_err() && b.i2c(50, &[0], 1).unwrap().is_none());
    }
    /// Real pins of a pretend chip of the kernel (gpio-sim): VICRAFT_GPIOCHIP
    /// is its device and VICRAFT_GPIOSIM the folder of its lines.
    #[cfg(target_os = "linux")]
    #[test]
    fn pins_of_the_kernel() {
        let Ok(dir) = std::env::var("VICRAFT_GPIOSIM") else { return };
        let see = |p: u8| std::fs::read_to_string(format!("{dir}/sim_gpio{p}/value")).unwrap().trim() == "1";
        let pull = |p: u8, up: bool| std::fs::write(format!("{dir}/sim_gpio{p}/pull"), if up { "pull-up" } else { "pull-down" }).unwrap();
        let ms = |n| std::thread::sleep(std::time::Duration::from_millis(n));
        let mut b = open(REAL).unwrap();
        b.digital_write(17, true).unwrap();
        assert!(see(17) && b.digital_read(17, false).unwrap());
        b.digital_write(17, false).unwrap();
        assert!(!see(17));
        pull(6, true);
        assert!(b.digital_read(6, false).unwrap());
        pull(6, false);
        assert!(!b.digital_read(6, false).unwrap());
        // A quarter of the time high, within what a busy computer allows.
        b.pwm(18, 0.25).unwrap();
        let n = (0..2000).filter(|_| { std::thread::sleep(std::time::Duration::from_micros(300)); see(18) }).count();
        assert!((300..=700).contains(&n), "{n} of 2000");
        b.pwm(18, 1.0).unwrap(); ms(20); assert!(see(18));
        b.pwm(18, 0.0).unwrap(); ms(20); assert!(!see(18));
        pull(25, false);
        assert_eq!(b.count(25).unwrap(), 0);
        // Counting switched the pull-up on, which raised the pretend line.
        pull(25, false);
        // About 2000 a second, and more of them than the kernel keeps for us (16).
        let us = |n| std::thread::sleep(std::time::Duration::from_micros(n));
        for _ in 0..100 { pull(25, true); us(200); pull(25, false); us(200) }
        ms(20);
        assert_eq!(b.count(25).unwrap(), 100);
        // As fast as it goes: some run together, but never more than there were.
        let t = std::time::Instant::now();
        for _ in 0..100 { pull(25, true); pull(25, false) }
        let rate = 100.0 / t.elapsed().as_secs_f64();
        ms(20);
        let n = b.count(25).unwrap() - 100;
        println!("at {rate:.0} pulses a second: {n} of 100 counted");
        assert!((1..=100).contains(&n));
        // A pulse of 5 ms on a line, by the kernel's clock.
        pull(24, false);
        let d = dir.clone();
        let t = std::thread::spawn(move || { ms(10); std::fs::write(format!("{d}/sim_gpio24/pull"), "pull-up").unwrap(); ms(5); std::fs::write(format!("{d}/sim_gpio24/pull"), "pull-down").unwrap() });
        let us = b.pulse(Some(23), 24, true).unwrap();
        t.join().unwrap();
        assert!((4500.0..12000.0).contains(&us), "{us}");
        assert_eq!(b.pulse(None, 24, true).unwrap(), 0.0);
        // Held by us: nobody else gets it, until we let go.
        assert!(open(REAL).unwrap().digital_read(17, false).unwrap_err().contains("another program"));
        drop(b);
        open(REAL).unwrap().digital_read(17, false).unwrap();
        assert!(open(REAL).unwrap().health().unwrap()[2] > 0.0);
    }
}
