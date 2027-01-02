//! Instruments: the pretend one, a stand-in for a LAN instrument, a Modbus
//! device, sockets, and the VISA library through a stand-in for it.
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};
use vicraft_engine::api::App;
use vicraft_engine::serial::{Line, Settings};
use vicraft_engine::visa::{self, Vxi};

const GO: AtomicBool = AtomicBool::new(false);
fn line(name: &str) -> Line { Line::open(&Settings::named(name), 9600).unwrap() }

#[test]
fn the_pretend_instrument() {
    let mut l = line("SimInstrument");
    assert_eq!(l.answer("*IDN?", 100, &GO).unwrap(), "VIcraft,Simulated Instrument,0,1.0");
    l.write("VOLT 5;OUTP ON\n", &GO).unwrap();
    assert!((visa::numbers(&l.answer("MEAS:VOLT?", 100, &GO).unwrap())[0] - 5.0).abs() < 0.01);
    let y = visa::decode(&l.block("CURV?", 100, &GO).unwrap(), 2);
    assert!(y.len() == 1000 && y.iter().any(|v| *v > 4900.0));
    l.write("NONSENSE", &GO).unwrap();
    assert_eq!(l.link().unwrap().status().unwrap(), 4);
    assert!(l.answer("SYST:ERR?", 100, &GO).unwrap().starts_with("-113"));
    assert!(l.answer("SYST:ERR?", 100, &GO).unwrap().starts_with('0'));
    // Nothing was asked, so nothing comes.
    assert!(l.answer("", 30, &GO).unwrap_err().contains("Timeout"));
}

/// Answers VXI-11 calls: gives back what was written, 5 bytes at a time.
fn vxi(mut s: TcpStream) {
    // It answers in small pieces; Linux would hold each back for 40 ms.
    s.set_nodelay(true).unwrap();
    let mut kept: Vec<u8> = vec![];
    loop {
        let mut h = [0; 4];
        if s.read_exact(&mut h).is_err() { return }
        let mut b = vec![0; (u32::from_be_bytes(h) & 0x7fff_ffff) as usize];
        s.read_exact(&mut b).unwrap();
        let n = |k: usize| u32::from_be_bytes(b[4 * k..4 * k + 4].try_into().unwrap());
        assert_eq!((n(1), n(2), n(3), n(4)), (0, 2, 395183, 1));
        let a = 10; // the first argument
        let mut out: Vec<u32> = vec![n(0), 1, 0, 0, 0, 0];
        let mut tail = vec![];
        match n(5) {
            10 => { assert_eq!(&b[4 * (a + 4)..4 * (a + 4) + 5], b"inst0"); out.extend([0, 77, 0, 64]) }
            11 => { assert_eq!(n(a), 77); let c = n(a + 4) as usize; kept.extend(&b[4 * (a + 5)..4 * (a + 5) + c]); out.extend([0, c as u32]) }
            12 if kept.is_empty() => out.extend([15, 0, 0]),
            12 => { let c = kept.len().min(5).min(n(a + 1) as usize); tail = kept.drain(..c).collect(); tail.resize(c.next_multiple_of(4), 0); out.extend([0, if kept.is_empty() { 4 } else { 0 }, c as u32]) }
            13 => out.extend([0, 16]),
            14 | 15 | 23 => out.push(0),
            _ => panic!(),
        }
        let mut r: Vec<u8> = out.iter().flat_map(|v| v.to_be_bytes()).collect();
        r.extend(tail);
        // In two records, as is allowed.
        s.write_all(&8u32.to_be_bytes()).unwrap();
        s.write_all(&r[..8]).unwrap();
        s.write_all(&((r.len() as u32 - 8) | 1 << 31).to_be_bytes()).unwrap();
        s.write_all(&r[8..]).unwrap();
    }
}
#[test]
fn a_lan_instrument() {
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let to = TcpStream::connect(at.local_addr().unwrap()).unwrap();
    std::thread::spawn(move || vxi(at.accept().unwrap().0));
    let mut l = Line::linked(Box::new(Vxi::on(to, "inst0").unwrap()));
    let long = "MEAS".repeat(50);
    assert_eq!(l.answer(&long, 1000, &GO).unwrap(), long);
    // A message that is shorter than what is asked for ends the read.
    l.write("abc", &GO).unwrap();
    assert_eq!(l.read(100, 1000, false, &GO).unwrap(), "abc");
    l.write("#15hello\n", &GO).unwrap();
    assert_eq!(l.block("", 1000, &GO).unwrap(), b"hello");
    l.link().unwrap().clear().unwrap();
    l.link().unwrap().trigger().unwrap();
    assert_eq!(l.link().unwrap().status().unwrap(), 16);
}

/// A device whose register k holds 10 k, at first.
fn modbus(mut s: TcpStream) {
    let mut reg: Vec<u16> = (0..100).map(|k| 10 * k).collect();
    loop {
        let mut h = [0; 7];
        if s.read_exact(&mut h).is_err() { return }
        let mut b = vec![0; u16::from_be_bytes([h[4], h[5]]) as usize - 1];
        s.read_exact(&mut b).unwrap();
        let n = |k: usize| u16::from_be_bytes([b[k], b[k + 1]]) as usize;
        let (at, count) = (n(1), n(3));
        let a = match b[0] {
            _ if at + count > 100 => vec![b[0] | 0x80, 2],
            1 => vec![1, 1, 0b101],
            3 => { let mut a = vec![3, 2 * count as u8]; reg[at..at + count].iter().for_each(|v| a.extend(v.to_be_bytes())); a }
            16 => { for k in 0..count { reg[at + k] = n(6 + 2 * k) as u16 } b[..5].to_vec() }
            _ => panic!(),
        };
        s.write_all(&h[..4]).unwrap();
        s.write_all(&(a.len() as u16 + 1).to_be_bytes()).unwrap();
        s.write_all(&[h[6]]).unwrap();
        s.write_all(&a).unwrap();
    }
}
#[test]
fn a_modbus_device() {
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut l = line(&format!("TCPIP::127.0.0.1::{}::SOCKET", at.local_addr().unwrap().port()));
    std::thread::spawn(move || modbus(at.accept().unwrap().0));
    assert_eq!(l.modbus_read(1, 2, 3, 2, 0, false, 1000, &GO).unwrap(), [30.0, 40.0]);
    assert_eq!(l.modbus_read(1, 0, 0, 3, 0, false, 1000, &GO).unwrap(), [1.0, 0.0, 1.0]);
    for low in [false, true] {
        l.modbus_write(1, false, 10, &[1.5, -2.25], 3, low, 1000, &GO).unwrap();
        assert_eq!(l.modbus_read(1, 2, 10, 2, 3, low, 1000, &GO).unwrap(), [1.5, -2.25]);
        l.modbus_write(1, false, 20, &[-70000.0], 2, low, 1000, &GO).unwrap();
        assert_eq!(l.modbus_read(1, 2, 20, 1, 2, low, 1000, &GO).unwrap(), [-70000.0]);
    }
    l.modbus_write(1, false, 5, &[-3.0], 1, false, 1000, &GO).unwrap();
    assert_eq!(l.modbus_read(1, 2, 5, 1, 1, false, 1000, &GO).unwrap(), [-3.0]);
    assert!(l.modbus_read(1, 2, 99, 9, 0, false, 1000, &GO).unwrap_err().contains("no such address"));
    assert!(l.modbus_write(1, false, 5, &[70000.0], 0, false, 1000, &GO).unwrap_err().contains("does not fit"));
}

#[cfg(unix)]
#[test]
fn through_the_library() {
    let lib = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("fake_visa.so");
    let src = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fake_visa.c");
    assert!(std::process::Command::new("cc").args(["-shared", "-fPIC", "-o"]).arg(&lib).arg(src).status().unwrap().success());
    // Only this test looks for a library.
    unsafe { std::env::set_var("VICRAFT_VISA", &lib) };
    let mut l = line("GPIB0::7::INSTR");
    assert_eq!(l.answer("a question that is long", 500, &GO).unwrap(), "a question that is long");
    assert_eq!(l.link().unwrap().status().unwrap(), 0x50);
    l.link().unwrap().trigger().unwrap();
    l.link().unwrap().clear().unwrap();
    assert!(l.read_line("\n", 20, &GO).unwrap_err().contains("Timeout"));
    assert!(Line::open(&Settings::named("USB0::1::2::3::INSTR"), 0).err().unwrap().contains("No such resource"));
    assert_eq!(visa::find(Duration::ZERO), ["GPIB0::7::INSTR"]);
}

fn run(nodes: &[(&str, &str, Value)], wires: &[&str]) -> Value {
    let end = |s: &str| { let (n, p) = s.split_once('.').unwrap(); json!({"node": n, "port": p}) };
    let p = json!({
        "nodes": nodes.iter().map(|(id, kind, v)| json!({"id": id, "kind": kind, "props": v, "inputs": v, "parent": null, "frame": 0, "tunnels": []})).collect::<Vec<_>>(),
        "wires": wires.iter().enumerate().map(|(k, w)| { let (a, b) = w.split_once('>').unwrap(); json!({"id": format!("w{k}"), "parent": null, "frame": 0, "from": end(a), "to": end(b)}) }).collect::<Vec<_>>(),
    });
    let app = App::default();
    app.call("run", json!({ "program": p })).unwrap();
    let late = Instant::now() + Duration::from_secs(10);
    loop {
        let s = app.call("snapshot", json!({})).unwrap();
        if s["running"] == false { return s }
        assert!(Instant::now() < late);
        std::thread::sleep(Duration::from_millis(2));
    }
}
#[test]
fn blocks_for_instruments() {
    // The address goes straight into Query, as a VISA resource name does in LabVIEW.
    let s = run(&[
        ("a", "str_const", json!({"value": "SimInstrument"})), ("q", "visa_query", json!({"command": "*IDN?"})), ("t", "str_indicator", json!({})),
        ("c", "visa_command", json!({"command": "VOLT 3", "check": true})), ("o", "visa_command", json!({"command": "OUTP ON"})),
        ("m", "visa_query_numbers", json!({"command": "READ?;VOLT?"})), ("l", "array_indicator", json!({"type": "[dbl]"})), ("z", "serial_close", json!({})),
    ], &["a.value>q.port", "q.answer>t.value", "q.port>c.port", "c.port>o.port", "o.port>m.port", "m.numbers>l.value", "m.port>z.port"]);
    assert_eq!(s["failure"], Value::Null);
    assert_eq!(s["values"]["t"], "VIcraft,Simulated Instrument,0,1.0");
    assert!((s["values"]["l"][0].as_f64().unwrap() - 3.0).abs() < 0.01);
    // What the instrument complains about stops the program, as no wire takes it.
    let s = run(&[("a", "str_const", json!({"value": "SimInstrument"})), ("c", "visa_command", json!({"command": "VOLT 99", "check": true}))], &["a.value>c.port"]);
    assert!(s["failure"]["message"].as_str().unwrap().contains("out of range"), "{s}");
}
#[test]
fn blocks_for_the_network() {
    // A datagram to itself.
    let s = run(&[
        ("u", "udp_open", json!({"local port": 47811})), ("w", "udp_write", json!({"text": "hello", "remote port": 47811})), ("r", "udp_read", json!({})),
        ("t", "str_indicator", json!({})), ("f", "num_indicator", json!({})), ("x", "serial_close", json!({})),
    ], &["u.port>w.port", "w.port>r.port", "r.text>t.value", "r.from port>f.value", "r.port>x.port"]);
    assert_eq!((&s["failure"], &s["values"]["t"], s["values"]["f"].as_f64()), (&Value::Null, &json!("hello"), Some(47811.0)));
    // Connect to a listener, here in the test, that answers a line.
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = at.local_addr().unwrap().port();
    std::thread::spawn(move || { let mut c = at.accept().unwrap().0; let mut b = [0; 3]; c.read_exact(&mut b).unwrap(); c.write_all(b"got ").unwrap(); c.write_all(&b).unwrap(); c.write_all(b"\r\n").unwrap(); std::thread::sleep(Duration::from_millis(200)) });
    let s = run(&[("o", "tcp_open", json!({"remote port": port})), ("w", "serial_write", json!({"text": "abc"})), ("r", "serial_read_line", json!({})), ("t", "str_indicator", json!({})), ("x", "serial_close", json!({}))],
        &["o.port>w.port", "w.port>r.port", "r.line>t.value", "r.port>x.port"]);
    assert_eq!((&s["failure"], &s["values"]["t"]), (&Value::Null, &json!("got abc")));
    // And listen, for somebody who comes a little later.
    std::thread::spawn(|| { let late = Instant::now() + Duration::from_secs(5); while Instant::now() < late { if let Ok(mut c) = TcpStream::connect("127.0.0.1:47812") { c.write_all(b"knock\n").unwrap(); std::thread::sleep(Duration::from_millis(200)); return } std::thread::sleep(Duration::from_millis(10)) } });
    let s = run(&[("o", "tcp_listen", json!({"local port": 47812, "timeout ms": 5000})), ("r", "serial_read_line", json!({})), ("t", "str_indicator", json!({})), ("x", "serial_close", json!({}))],
        &["o.port>r.port", "r.line>t.value", "r.port>x.port"]);
    assert_eq!((&s["failure"], &s["values"]["t"]), (&Value::Null, &json!("knock")));
}
