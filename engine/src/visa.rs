//! Instruments by their VISA address. Sockets and LAN instruments (VXI-11) are
//! spoken to from here, without a driver; USB and GPIB go through the VISA
//! library of the computer, if there is one; "SimInstrument" is a pretend one.
use std::ffi::{CString, c_char};
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub const PRETEND: &str = "SimInstrument";
/// How long an instrument may take to answer a call for a connection.
const CALL: Duration = Duration::from_secs(5);

/// A way to an instrument.
pub trait Link: Send {
    fn write(&mut self, b: &[u8]) -> Result<(), String>;
    /// What has come, and whether a message ends with it. Nothing: not yet.
    fn read(&mut self, most: usize, wait: Duration) -> Result<(Vec<u8>, bool), String>;
    fn clear(&mut self) -> Result<(), String> { Err("This connection has no Clear: only instruments have.".into()) }
    fn trigger(&mut self) -> Result<(), String> { Err("This connection has no trigger: only instruments have.".into()) }
    fn status(&mut self) -> Result<u8, String> { Err("This connection has no status byte: only instruments have.".into()) }
    /// A plain network socket, for Modbus.
    fn socket(&self) -> bool { false }
}

pub fn is_address(name: &str) -> bool {
    name.contains("::") || name == PRETEND
}

pub fn open(name: &str) -> Result<Box<dyn Link>, String> {
    if name == PRETEND { return Ok(Box::new(Pretend::default())) }
    let parts: Vec<&str> = name.split("::").collect();
    let lan = parts[0].get(..5).is_some_and(|p| p.eq_ignore_ascii_case("TCPIP"));
    let last = parts[parts.len() - 1].to_uppercase();
    match &parts[1..] {
        [host, port, _] if lan && last == "SOCKET" => {
            let port = port.parse().map_err(|_| format!("“{port}” is not a port number: TCPIP::192.168.0.5::5025::SOCKET."))?;
            Ok(Box::new(Socket(connect(host, port, CALL)?)))
        }
        [host] if lan => Ok(Box::new(Vxi::open(host, "inst0")?)),
        [host, kind] if lan && kind.eq_ignore_ascii_case("INSTR") => Ok(Box::new(Vxi::open(host, "inst0")?)),
        [host, device, _] if lan && !device.to_lowercase().starts_with("hislip") => Ok(Box::new(Vxi::open(host, device)?)),
        _ => Ok(Box::new(Ni::open(name)?)),
    }
}

// ---- A socket ----

pub fn connect(host: &str, port: u16, wait: Duration) -> Result<TcpStream, String> {
    let bad = |e: std::io::Error| format!("Could not reach {host}, port {port}: {e}.");
    let mut last = format!("There is no address for “{host}”.");
    for a in (host.trim(), port).to_socket_addrs().map_err(bad)? {
        match TcpStream::connect_timeout(&a, wait.max(Duration::from_millis(1))) {
            Ok(s) => { let _ = s.set_nodelay(true); return Ok(s) }
            Err(e) => last = bad(e),
        }
    }
    Err(last)
}
fn late(e: &std::io::Error) -> bool {
    matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted)
}
pub struct Socket(pub TcpStream);
impl Link for Socket {
    fn write(&mut self, b: &[u8]) -> Result<(), String> {
        self.0.set_write_timeout(Some(CALL)).and_then(|_| self.0.write_all(b)).map_err(|e| format!("Lost the connection: {e}."))
    }
    fn read(&mut self, _: usize, wait: Duration) -> Result<(Vec<u8>, bool), String> {
        // Short, so that the program can be stopped meanwhile.
        let _ = self.0.set_read_timeout(Some(wait.clamp(Duration::from_millis(1), Duration::from_millis(20))));
        let mut b = [0; 65536];
        match self.0.read(&mut b) {
            Ok(0) => Err("The other side closed the connection.".into()),
            Ok(n) => Ok((b[..n].to_vec(), false)),
            Err(e) if late(&e) => Ok((vec![], false)),
            Err(e) => Err(format!("Lost the connection: {e}.")),
        }
    }
    fn socket(&self) -> bool { true }
}

// ---- VXI-11: what TCPIP::…::INSTR means. Calls of ONC RPC over TCP. ----

struct Rpc { to: TcpStream, number: u32 }
/// Puts together what a call carries.
#[derive(Default)]
struct Args(Vec<u8>);
impl Args {
    fn n(mut self, v: u32) -> Args { self.0.extend(v.to_be_bytes()); self }
    fn bytes(self, b: &[u8]) -> Args {
        let mut s = self.n(b.len() as u32);
        s.0.extend(b);
        s.0.resize(s.0.len().next_multiple_of(4), 0);
        s
    }
}
/// Reads what came back.
struct Got(Vec<u8>, usize);
impl Got {
    fn n(&mut self) -> Result<u32, String> {
        let v = self.0.get(self.1..self.1 + 4).ok_or("The instrument’s answer is cut off.")?;
        self.1 += 4;
        Ok(u32::from_be_bytes(v.try_into().unwrap()))
    }
    fn bytes(&mut self) -> Result<Vec<u8>, String> {
        let n = self.n()? as usize;
        let v = self.0.get(self.1..self.1.saturating_add(n)).ok_or("The instrument’s answer is cut off.")?.to_vec();
        self.1 += n.next_multiple_of(4);
        Ok(v)
    }
}
fn call_bytes(number: u32, program: u32, version: u32, what: u32, a: Args) -> Vec<u8> {
    let mut b = Args::default().n(number).n(0).n(2).n(program).n(version).n(what).n(0).n(0).n(0).n(0).0;
    b.extend(a.0);
    b
}
fn answer(b: Vec<u8>, number: u32) -> Result<Got, String> {
    let mut g = Got(b, 0);
    let ok = g.n()? == number && g.n()? == 1 && g.n()? == 0;
    if ok { g.n()?; g.bytes()?; }
    if !ok || g.n()? != 0 { return Err("The instrument refused the call.".into()) }
    Ok(g)
}
impl Rpc {
    fn call(&mut self, program: u32, version: u32, what: u32, a: Args, wait: Duration) -> Result<Got, String> {
        let lost = |e: std::io::Error| if late(&e) { "The instrument does not answer.".to_string() } else { format!("Lost the instrument: {e}.") };
        self.number += 1;
        let b = call_bytes(self.number, program, version, what, a);
        let mut all = (b.len() as u32 | 1 << 31).to_be_bytes().to_vec();
        all.extend(b);
        self.to.set_write_timeout(Some(CALL)).and_then(|_| self.to.write_all(&all)).map_err(lost)?;
        self.to.set_read_timeout(Some(wait + CALL)).map_err(lost)?;
        let mut whole = vec![];
        loop {
            let mut h = [0; 4];
            self.to.read_exact(&mut h).map_err(lost)?;
            let h = u32::from_be_bytes(h);
            let n = (h & 0x7fff_ffff) as u64;
            if n + whole.len() as u64 > 1 << 28 { return Err("The instrument’s answer makes no sense.".into()) }
            if (&mut self.to).take(n).read_to_end(&mut whole).map_err(lost)? as u64 != n { return Err("The instrument’s answer is cut off.".into()) }
            if h >> 31 == 1 { break }
        }
        answer(whole, self.number)
    }
}
const MAPPER: u32 = 100_000;
const CORE: u32 = 395_183;
pub struct Vxi { rpc: Rpc, link: u32, most: usize }
fn vxi_error(code: u32) -> String {
    match code {
        3 => "The instrument is not there, or has no such part.".into(),
        4 => "The connection to the instrument is no longer good.".into(),
        8 => "The instrument does not know this.".into(),
        9 => "The instrument has no room for another connection.".into(),
        11 => "Another program has locked the instrument.".into(),
        15 => "Timeout: the instrument did not answer in time.".into(),
        17 => "The instrument had an error while it sent or received.".into(),
        23 => "The instrument ended what it did.".into(),
        c => format!("The instrument gave VXI-11 error {c}."),
    }
}
impl Vxi {
    fn open(host: &str, device: &str) -> Result<Vxi, String> {
        let mapper = connect(host, 111, CALL).map_err(|e| format!("{e} If it is an instrument with a plain socket, its address is TCPIP::{host}::5025::SOCKET, often with this port."))?;
        let port = Rpc { to: mapper, number: 0 }.call(MAPPER, 2, 3, Args::default().n(CORE).n(1).n(6).n(0), CALL)?.n()?;
        let port = u16::try_from(port).ok().filter(|p| *p > 0).ok_or(format!("{host} is there, but is no VXI-11 instrument."))?;
        Vxi::on(connect(host, port, CALL)?, device)
    }
    /// Over a connection that is there already.
    pub fn on(to: TcpStream, device: &str) -> Result<Vxi, String> {
        let mut rpc = Rpc { to, number: 100 };
        let mut g = rpc.call(CORE, 1, 10, Args::default().n(std::process::id()).n(0).n(0).bytes(device.as_bytes()), CALL)?;
        let code = g.n()?;
        if code != 0 { return Err(vxi_error(code)) }
        let link = g.n()?;
        g.n()?;
        let most = (g.n()? as usize).clamp(64, 1 << 20);
        Ok(Vxi { rpc, link, most })
    }
    fn plain(&mut self, what: u32) -> Result<Got, String> {
        let ms = CALL.as_millis() as u32;
        let mut g = self.rpc.call(CORE, 1, what, Args::default().n(self.link).n(0).n(ms).n(ms), CALL)?;
        match g.n()? { 0 => Ok(g), c => Err(vxi_error(c)) }
    }
}
impl Link for Vxi {
    fn write(&mut self, b: &[u8]) -> Result<(), String> {
        let (mut at, ms) = (0, CALL.as_millis() as u32);
        while at < b.len() {
            let n = (b.len() - at).min(self.most);
            let last = at + n == b.len();
            let mut g = self.rpc.call(CORE, 1, 11, Args::default().n(self.link).n(ms).n(ms).n(if last { 8 } else { 0 }).bytes(&b[at..at + n]), CALL)?;
            match g.n()? { 0 => {} c => return Err(vxi_error(c)) }
            let took = g.n()? as usize;
            if took == 0 { return Err("The instrument takes nothing more.".into()) }
            at += took.min(n);
        }
        Ok(())
    }
    fn read(&mut self, most: usize, wait: Duration) -> Result<(Vec<u8>, bool), String> {
        // In parts of a second, so that the program can be stopped meanwhile.
        let wait = wait.min(Duration::from_secs(1));
        let mut g = self.rpc.call(CORE, 1, 12, Args::default().n(self.link).n(most.clamp(1, 1 << 20) as u32).n(wait.as_millis() as u32).n(0).n(0).n(0), wait)?;
        let (code, reason, b) = (g.n()?, g.n()?, g.bytes()?);
        match code { 0 => Ok((b, reason & 4 != 0)), 15 => Ok((b, false)), c => Err(vxi_error(c)) }
    }
    fn clear(&mut self) -> Result<(), String> { self.plain(15).map(|_| ()) }
    fn trigger(&mut self) -> Result<(), String> { self.plain(14).map(|_| ()) }
    fn status(&mut self) -> Result<u8, String> { self.plain(13)?.n().map(|v| v as u8) }
}
impl Drop for Vxi {
    fn drop(&mut self) {
        let a = Args::default().n(self.link);
        let _ = self.rpc.call(CORE, 1, 23, a, Duration::ZERO);
    }
}

// ---- The VISA library of the computer ----

/// Its functions are looked up by name: VIcraft needs it neither to be built nor to run.
struct Driver { lib: libloading::Library, manager: u32 }
fn driver() -> Result<&'static Driver, String> {
    static ONE: OnceLock<Result<Driver, String>> = OnceLock::new();
    ONE.get_or_init(|| {
        let own = std::env::var("VICRAFT_VISA").ok();
        let names = ["visa64.dll", "visa32.dll", "/Library/Frameworks/VISA.framework/VISA", "/Library/Frameworks/RsVisa.framework/RsVisa", "libvisa.so", "libvisa.so.0", "librsvisa.so"];
        // SAFETY: loading a VISA library only runs its own start.
        let lib = own.as_deref().into_iter().chain(names).find_map(|n| unsafe { libloading::Library::new(n) }.ok())
            .ok_or("USB and GPIB instruments, and HiSLIP, need the VISA library, and this computer has none. NI-VISA is free, from ni.com; so is the one of Rohde & Schwarz. Instruments on the network (TCPIP::address::INSTR or TCPIP::address::port::SOCKET) and serial ports work without it.")?;
        let mut manager = 0;
        // SAFETY: as the VISA standard gives it.
        let code = unsafe { lib.get::<unsafe extern "C" fn(*mut u32) -> i32>(b"viOpenDefaultRM").map_err(|_| "This is not a VISA library.".to_string())?(&mut manager) };
        if code < 0 { return Err(format!("The VISA library does not start: error {code:#010x}.")) }
        Ok(Driver { lib, manager })
    }).as_ref().map_err(Clone::clone)
}
macro_rules! vi {
    ($d:expr, $of:expr, $name:literal, ($($t:ty),*), ($($v:expr),*)) => {{
        type F = unsafe extern "C" fn($($t),*) -> i32;
        // SAFETY: the types are those of the VISA standard.
        let f = unsafe { $d.lib.get::<F>($name.as_bytes()) };
        match f {
            Err(_) => Err((0, format!("This VISA library has no {}.", $name))),
            Ok(f) => { let code = unsafe { f($($v),*) }; if code < 0 { Err((code, $d.said($of, code))) } else { Ok(code) } }
        }
    }};
}
impl Driver {
    fn said(&self, of: u32, code: i32) -> String {
        let mut b = [0u8; 512];
        // SAFETY: the standard asks for room for 256 letters.
        if let Ok(f) = unsafe { self.lib.get::<unsafe extern "C" fn(u32, i32, *mut c_char) -> i32>(b"viStatusDesc") } { unsafe { f(of, code, b.as_mut_ptr() as *mut c_char); } }
        let t = letters(&b);
        format!("VISA error {code:#010x}{}{t}", if t.is_empty() { "" } else { ": " })
    }
}
fn letters(b: &[u8]) -> String {
    String::from_utf8_lossy(&b[..b.iter().position(|b| *b == 0).unwrap_or(0)]).trim().to_string()
}
struct Ni { driver: &'static Driver, it: u32 }
const TIMEOUT: i32 = 0xBFFF_0015_u32 as i32;
impl Ni {
    fn open(name: &str) -> Result<Ni, String> {
        let driver = driver()?;
        let text = CString::new(name).map_err(|_| "This is not a VISA address.")?;
        let mut it = 0;
        vi!(driver, driver.manager, "viOpen", (u32, *const c_char, u32, u32, *mut u32), (driver.manager, text.as_ptr(), 0, CALL.as_millis() as u32, &mut it)).map_err(|e: (i32, String)| format!("Could not open {name}. {}", e.1))?;
        Ok(Ni { driver, it })
    }
    fn wait(&self, t: Duration) -> Result<(), String> {
        vi!(self.driver, self.it, "viSetAttribute", (u32, u32, usize), (self.it, 0x3FFF_001A, t.as_millis().clamp(1, 1 << 30) as usize)).map(|_| ()).map_err(|e: (i32, String)| e.1)
    }
}
impl Link for Ni {
    fn write(&mut self, b: &[u8]) -> Result<(), String> {
        self.wait(CALL)?;
        let mut n = 0;
        vi!(self.driver, self.it, "viWrite", (u32, *const u8, u32, *mut u32), (self.it, b.as_ptr(), b.len() as u32, &mut n)).map(|_| ()).map_err(|e: (i32, String)| e.1)
    }
    fn read(&mut self, most: usize, wait: Duration) -> Result<(Vec<u8>, bool), String> {
        // All the time at once: a USB instrument may lose what it says when a read is given up.
        self.wait(wait)?;
        let mut b = vec![0u8; most.clamp(1, 1 << 20)];
        let mut n = 0;
        let r = vi!(self.driver, self.it, "viRead", (u32, *mut u8, u32, *mut u32), (self.it, b.as_mut_ptr(), b.len() as u32, &mut n));
        b.truncate(n as usize);
        match r {
            // More of this message is to come.
            Ok(0x3FFF_0006) => Ok((b, false)),
            Ok(_) => Ok((b, true)),
            Err((TIMEOUT, _)) => Ok((b, false)),
            Err((_, e)) => Err(e),
        }
    }
    fn clear(&mut self) -> Result<(), String> { vi!(self.driver, self.it, "viClear", (u32), (self.it)).map(|_| ()).map_err(|e: (i32, String)| e.1) }
    fn trigger(&mut self) -> Result<(), String> { vi!(self.driver, self.it, "viAssertTrigger", (u32, u16), (self.it, 0)).map(|_| ()).map_err(|e: (i32, String)| e.1) }
    fn status(&mut self) -> Result<u8, String> {
        let mut v = 0u16;
        vi!(self.driver, self.it, "viReadSTB", (u32, *mut u16), (self.it, &mut v)).map_err(|e: (i32, String)| e.1)?;
        Ok(v as u8)
    }
}
impl Drop for Ni {
    fn drop(&mut self) {
        // SAFETY: as the standard gives it; it is not used afterwards.
        if let Ok(f) = unsafe { self.driver.lib.get::<unsafe extern "C" fn(u32) -> i32>(b"viClose") } { unsafe { f(self.it); } }
    }
}

/// What the VISA library knows, and who answers on the network to a call for VXI-11.
pub fn find(wait: Duration) -> Vec<String> {
    let mut all = listed().unwrap_or_default();
    for a in lan(wait).unwrap_or_default() {
        let name = format!("TCPIP::{a}::INSTR");
        if !all.iter().any(|q| q.contains(&format!("::{a}::"))) { all.push(name) }
    }
    all
}
fn listed() -> Result<Vec<String>, String> {
    let d = driver()?;
    let (mut list, mut n, mut b) = (0u32, 0u32, [0u8; 512]);
    let text = CString::new("?*INSTR").unwrap();
    if vi!(d, d.manager, "viFindRsrc", (u32, *const c_char, *mut u32, *mut u32, *mut c_char), (d.manager, text.as_ptr(), &mut list, &mut n, b.as_mut_ptr() as *mut c_char)).is_err() { return Ok(vec![]) }
    let mut all = vec![letters(&b)];
    for _ in 1..n.min(1000) {
        if vi!(d, d.manager, "viFindNext", (u32, *mut c_char), (list, b.as_mut_ptr() as *mut c_char)).is_err() { break }
        all.push(letters(&b));
    }
    let _ = vi!(d, d.manager, "viClose", (u32), (list));
    // Serial ports go by their own names here.
    all.retain(|a| !a.starts_with("ASRL"));
    Ok(all)
}
fn lan(wait: Duration) -> std::io::Result<Vec<String>> {
    let s = UdpSocket::bind("0.0.0.0:0")?;
    s.set_broadcast(true)?;
    s.set_read_timeout(Some(Duration::from_millis(50)))?;
    s.send_to(&call_bytes(7, MAPPER, 2, 3, Args::default().n(CORE).n(1).n(6).n(0)), "255.255.255.255:111")?;
    let (end, mut all, mut b) = (Instant::now() + wait, vec![], [0; 512]);
    while Instant::now() < end {
        let Ok((n, from)) = s.recv_from(&mut b) else { continue };
        if answer(b[..n].to_vec(), 7).and_then(|mut g| g.n()).is_ok_and(|p| p > 0) { all.push(from.ip().to_string()) }
    }
    all.sort();
    all.dedup();
    Ok(all)
}

// ---- The pretend instrument: a supply, a meter and a scope in one ----

pub struct Pretend { heard: Vec<u8>, says: Vec<u8>, volts: f64, hertz: f64, on: bool, errors: Vec<String>, since: Instant }
impl Default for Pretend {
    fn default() -> Pretend { Pretend { heard: vec![], says: vec![], volts: 0.0, hertz: 50.0, on: false, errors: vec![], since: Instant::now() } }
}
impl Pretend {
    fn obey(&mut self, line: &str) {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let word = word.trim_start_matches(':').to_uppercase();
        let noise = |by: f64| by * (crate::ops::random() - 0.5);
        let out = if self.on { self.volts } else { 0.0 };
        let set = |to: &mut f64, lo: f64, hi: f64, errors: &mut Vec<String>| match rest.trim().parse::<f64>() {
            Ok(v) if (lo..=hi).contains(&v) => *to = v,
            Ok(_) => errors.push("-222,\"Data out of range\"".into()),
            Err(_) => errors.push("-104,\"Data type error\"".into()),
        };
        let t = self.since.elapsed().as_secs_f64();
        let say = match word.as_str() {
            "*IDN?" => "VIcraft,Simulated Instrument,0,1.0".into(),
            "*OPC?" => "1".into(),
            "*STB?" => (if self.errors.is_empty() { 0 } else { 4 }).to_string(),
            "*RST" => { *self = Pretend { says: std::mem::take(&mut self.says), heard: std::mem::take(&mut self.heard), ..Default::default() }; return }
            "*CLS" => return self.errors.clear(),
            "*TRG" | "*WAI" | "*OPC" => return,
            "SYST:ERR?" | "SYSTEM:ERROR?" => if self.errors.is_empty() { "0,\"No error\"".into() } else { self.errors.remove(0) },
            "VOLT" | "SOUR:VOLT" => return set(&mut self.volts, 0.0, 30.0, &mut self.errors),
            "VOLT?" | "SOUR:VOLT?" => format!("{:.4}", self.volts),
            "FREQ" => return set(&mut self.hertz, 0.1, 1000.0, &mut self.errors),
            "FREQ?" => format!("{:.4}", self.hertz),
            "OUTP" => { self.on = matches!(rest.trim().to_uppercase().as_str(), "ON" | "1"); return }
            "OUTP?" => (self.on as u8).to_string(),
            "READ?" | "FETC?" | "MEAS?" | "MEAS:VOLT?" | "MEAS:VOLT:DC?" => format!("{:+.6E}", out + 0.002 * (0.5 * t).sin() + noise(0.002)),
            // Over 1 kΩ.
            "MEAS:CURR?" | "MEAS:CURR:DC?" => format!("{:+.6E}", out / 1000.0 + noise(2e-6)),
            // 1000 samples at 100 kHz, 16 bits, 1 mV a step.
            "CURV?" | "WAV:DATA?" => {
                let y: Vec<u8> = (0..1000).flat_map(|k| ((1000.0 * (out.max(1.0) * (std::f64::consts::TAU * self.hertz * k as f64 / 1e5).sin() + noise(0.05))) as i16).to_be_bytes()).collect();
                self.says.extend(format!("#4{}", y.len()).bytes());
                self.says.extend(y);
                return self.says.push(b'\n');
            }
            _ => return self.errors.push("-113,\"Undefined header\"".into()),
        };
        self.says.extend(say.bytes());
        self.says.push(b'\n');
    }
}
impl Link for Pretend {
    fn write(&mut self, b: &[u8]) -> Result<(), String> {
        self.heard.extend(b);
        // What is written is a message, with or without a line feed.
        let all = String::from_utf8_lossy(&std::mem::take(&mut self.heard)).into_owned();
        all.split(['\n', ';']).map(str::trim).filter(|l| !l.is_empty()).for_each(|l| self.obey(l));
        Ok(())
    }
    fn read(&mut self, most: usize, wait: Duration) -> Result<(Vec<u8>, bool), String> {
        if self.says.is_empty() { std::thread::sleep(wait.min(Duration::from_millis(5))); return Ok((vec![], false)) }
        let n = most.clamp(1, self.says.len());
        let b: Vec<u8> = self.says.drain(..n).collect();
        Ok((b, self.says.is_empty()))
    }
    fn clear(&mut self) -> Result<(), String> { self.says.clear(); Ok(()) }
    fn trigger(&mut self) -> Result<(), String> { Ok(()) }
    fn status(&mut self) -> Result<u8, String> { Ok(if self.errors.is_empty() { 0 } else { 4 } | if self.says.is_empty() { 0 } else { 16 }) }
}

// ---- What instruments say ----

/// The numbers in an answer: "+1.2E0,3.4;5".
pub fn numbers(s: &str) -> Vec<f64> {
    s.split(|c: char| matches!(c, ',' | ';') || c.is_whitespace()).filter(|t| !t.is_empty())
        .map(|t| t.parse().unwrap_or_else(|_| {
            // With a unit or a name around it.
            let t = t.trim_start_matches(|c: char| !(c.is_ascii_digit() || matches!(c, '+' | '-' | '.')));
            (1..=t.len()).rev().filter(|k| t.is_char_boundary(*k)).find_map(|k| t[..k].parse().ok()).unwrap_or(f64::NAN)
        }))
        // Instruments say 9.9E37 for a value that is too large, and 9.91E37 for none.
        .map(|v: f64| if v.abs() >= 9.9e37 && v.abs() < 1e38 { if v.abs() >= 9.91e37 { f64::NAN } else { f64::INFINITY.copysign(v) } } else { v })
        .collect()
}
/// How long the header of a block "#3100…" is, and how many bytes follow it; None: not all of it is here.
pub fn block(b: &[u8]) -> Result<Option<(usize, usize)>, String> {
    let Some(from) = b.iter().position(|c| *c == b'#') else { return if b.len() > 64 { Err("The answer is not a block of data: it has no #.".into()) } else { Ok(None) } };
    let Some(d) = b.get(from + 1) else { return Ok(None) };
    let d = (*d as char).to_digit(10).ok_or("The answer is not a block of data.")? as usize;
    // "#0": up to the end of the message.
    if d == 0 { return Ok(Some((from + 2, usize::MAX))) }
    let Some(n) = b.get(from + 2..from + 2 + d) else { return Ok(None) };
    let n = std::str::from_utf8(n).ok().and_then(|n| n.parse().ok()).ok_or("The answer is not a block of data.")?;
    Ok(Some((from + 2 + d, n)))
}
pub const KINDS: usize = 10;
/// Bytes as numbers; `kind` is the place in the block's menu.
pub fn decode(b: &[u8], kind: i32) -> Vec<f64> {
    macro_rules! of { ($t:ty, $f:ident) => { b.chunks_exact(size_of::<$t>()).map(|c| <$t>::$f(c.try_into().unwrap()) as f64).collect() } }
    match kind {
        0 => b.iter().map(|v| *v as f64).collect(),
        1 => of!(i8, from_be_bytes),
        2 => of!(i16, from_be_bytes), 3 => of!(i16, from_le_bytes),
        4 => of!(i32, from_be_bytes), 5 => of!(i32, from_le_bytes),
        6 => of!(f32, from_be_bytes), 7 => of!(f32, from_le_bytes),
        8 => of!(f64, from_be_bytes), _ => of!(f64, from_le_bytes),
    }
}

// ---- Modbus ----

/// The check at the end of what goes over a serial line.
pub fn crc(b: &[u8]) -> [u8; 2] {
    let mut c = 0xffff_u16;
    for v in b {
        c ^= *v as u16;
        for _ in 0..8 { c = if c & 1 == 1 { c >> 1 ^ 0xa001 } else { c >> 1 } }
    }
    c.to_le_bytes()
}
pub fn refused(code: u8) -> String {
    format!("The Modbus device refuses: {}.", match code {
        1 => "it does not know this function", 2 => "it has no such address", 3 => "it does not take this value or this many", 4 => "it failed while doing it",
        5 | 6 => "it is busy", 10 | 11 => "the gateway does not reach it", _ => return format!("The Modbus device gave error {code}."),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_they_say() {
        assert_eq!(numbers("+1.25E+00,-3; 7"), [1.25, -3.0, 7.0]);
        assert_eq!(numbers("VOLT 4.5V")[1], 4.5);
        assert!(numbers("9.91E37")[0].is_nan() && numbers("-9.9E+37")[0] == f64::NEG_INFINITY);
        assert_eq!(block(b"#3100abc"), Ok(Some((5, 100))));
        assert_eq!(block(b"#31"), Ok(None));
        assert_eq!(block(b"CURV #0"), Ok(Some((7, usize::MAX))));
        assert!(block(b"#x").is_err());
        assert_eq!(decode(&[0xff, 0xfe, 1, 0], 2), [-2.0, 256.0]);
        assert_eq!(decode(&1.5f32.to_le_bytes(), 7), [1.5]);
        // From the Modbus guide: read one register at 0 of unit 1.
        assert_eq!(crc(&[1, 3, 0, 0, 0, 1]), [0x84, 0x0a]);
    }
}
