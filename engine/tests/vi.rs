//! LabVIEW VIs, on small files made here in the way LabVIEW writes them.
use vicraft_engine::{compile::check, vi};
use serde_json::Value;
use std::path::Path;

/// An object of the tree: tag, attributes, contents.
enum O {
    Leaf(i32, &'static [(i8, i16)], Vec<u8>),
    Node(i32, Vec<(i8, i16)>, Vec<O>),
}
use O::*;
fn write(o: &O, out: &mut Vec<u8>) {
    let head = |out: &mut Vec<u8>, size: usize, scope: u16, tag: i32, attr: &[(i8, i16)]| {
        out.extend((((size as u16) << 13) | ((!attr.is_empty() as u16) << 12) | scope << 10 | (tag + 31) as u16).to_be_bytes());
        if !attr.is_empty() {
            out.push(attr.len() as u8);
            attr.iter().for_each(|(k, v)| { out.push(*k as u8); out.extend(v.to_be_bytes()) });
        }
    };
    match o {
        Leaf(tag, attr, d) if d.len() <= 4 => { head(out, d.len(), 1, *tag, attr); out.extend(d) }
        Leaf(tag, attr, d) if d.len() == 8 => { head(out, 5, 1, *tag, attr); out.extend(d) }
        Leaf(tag, attr, d) => { head(out, 6, 1, *tag, attr); out.push(d.len() as u8); out.extend(d) }
        Node(tag, attr, kids) => {
            head(out, 0, 0, *tag, attr);
            kids.iter().for_each(|k| write(k, out));
            head(out, 0, 2, *tag, &[]);
        }
    }
}
fn pack(d: &[u8]) -> Vec<u8> {
    [&(d.len() as u32).to_be_bytes()[..], &miniz_oxide::deflate::compress_to_vec_zlib(d, 6)].concat()
}
fn file(parts: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut data = vec![];
    let mut places = vec![];
    for (_, d) in parts {
        places.push(data.len() as u32);
        data.extend((d.len() as u32).to_be_bytes());
        data.extend(d);
        while data.len() % 4 != 0 { data.push(0) }
    }
    let info = 32 + data.len() as u32;
    let mut out = b"RSRC\r\n\0\x03LVINLBVW".to_vec();
    for v in [info, 0, 32, data.len() as u32] { out.extend(v.to_be_bytes()) }
    out.extend(&data);
    let mut map = vec![0; 44];
    map.extend(48u32.to_be_bytes());
    map.extend((parts.len() as u32 - 1).to_be_bytes());
    for (k, (name, _)) in parts.iter().enumerate() {
        map.extend(name.as_bytes());
        for v in [0, 4 + 12 * parts.len() as u32 + 20 * k as u32] { map.extend(v.to_be_bytes()) }
    }
    for at in places {
        for v in [0, 0, 0, at, 0] { map.extend(v.to_be_bytes()) }
    }
    out.extend(map);
    out
}
fn at(top: i16, left: i16, bottom: i16, right: i16) -> Vec<u8> {
    [top, left, bottom, right].iter().flat_map(|v| v.to_be_bytes()).collect()
}
const ITEM: i32 = -6;
fn number(id: i16, value: f64) -> O {
    Node(ITEM, vec![(-2, 21), (-3, id)], vec![
        Leaf(172, &[], vec![2, 0, 0x40]),
        Node(48, vec![(-2, 19), (-3, id + 1)], vec![
            Leaf(283, &[], vec![1]),
            Node(52, vec![(-2, 80), (-3, id + 2)], vec![Leaf(14, &[], at(10, 10, 20, 40))]),
            Leaf(589, &[], value.to_be_bytes().to_vec()),
        ]),
    ])
}
fn refer(id: i16) -> O {
    Leaf(ITEM, Box::leak(Box::new([(-3i8, id)])), vec![])
}
fn parm(id: i16, index: u8, input: bool, ty: u8) -> O {
    let mut dco = vec![Leaf(283, &[], vec![ty]), Leaf(266, &[], at(0, 0, 8, 8)), Leaf(191, &[], vec![index])];
    if !input { dco.push(Leaf(172, &[], vec![1])) }
    Node(ITEM, vec![(-2, 21), (-3, id)], vec![Leaf(172, &[], if input { vec![0, 0x90, 0] } else { vec![0x10, 0] }), Node(48, vec![(-2, 48), (-3, id + 1)], dco)])
}
fn prim(id: i16, number: u16, terms: Vec<O>) -> O {
    Node(ITEM, vec![(-2, 47), (-3, id)], vec![Node(268, vec![(-5, terms.len() as i16)], terms), Leaf(14, &[], at(50, 100, 82, 132)), Leaf(203, &[], number.to_be_bytes().to_vec())])
}
fn wire(id: i16, ends: &[i16]) -> O {
    Node(ITEM, vec![(-2, 23), (-3, id)], vec![Node(268, vec![(-5, ends.len() as i16)], ends.iter().map(|&q| refer(q)).collect())])
}
/// 2 and 3 go into the function, and what comes out into an Increment.
fn sample(function: u16) -> Vec<u8> {
    let panel = Node(ITEM, vec![(-2, 29), (-3, 7)], vec![Node(268, vec![(-5, 2)], vec![number(20, 2.0), number(30, 3.5)])]);
    let blocks = vec![
        prim(40, function, vec![parm(41, 0, false, 1), parm(43, 1, true, 1), parm(45, 2, true, 1)]),
        prim(50, 1057, vec![parm(51, 0, false, 1), parm(53, 1, true, 1)]),
        panel,
    ];
    let root = Node(214, vec![(-2, 27), (-3, 3)], vec![Node(164, vec![(-5, 3)], blocks), Node(233, vec![(-5, 3)], vec![wire(60, &[20, 45]), wire(61, &[43, 30]), wire(62, &[41, 53])])]);
    let mut heap = vec![];
    write(&Node(-7, vec![(-2, 126), (-3, 2)], vec![root]), &mut heap);
    // The tree tells its own length first.
    heap = [&(heap.len() as u32).to_be_bytes()[..], &heap].concat();
    // One type: a DBL.
    let types = [&1u32.to_be_bytes()[..], &[0, 4, 0, 10, 0, 1, 0, 0]].concat();
    file(&[("BDHb", pack(&heap)), ("VCTP", pack(&types)), ("DTHP", vec![0, 1, 0, 1])])
}
fn open(b: &[u8]) -> Result<Value, String> {
    vi::open(b, "Test", Path::new("Test.vi"), &mut |_, _| None)
}

#[test]
fn a_vi_becomes_a_program() {
    let v = open(&sample(1051)).unwrap();
    assert_eq!(v["notes"], serde_json::json!([]));
    let p = &v["program"];
    let sub = p["nodes"].as_array().unwrap().iter().find(|n| n["kind"] == "sub").unwrap();
    let from = |port: &str| {
        let w = p["wires"].as_array().unwrap().iter().find(|w| w["to"]["node"] == sub["id"] && w["to"]["port"] == port).unwrap();
        p["nodes"].as_array().unwrap().iter().find(|n| n["id"] == w["from"]["node"]).unwrap()["props"]["value"].as_f64().unwrap()
    };
    assert_eq!((from("x"), from("y")), (2.0, 3.5));
    assert!(check(&serde_json::from_value(p.clone()).unwrap()).1.problems.is_empty());
}

#[test]
fn what_vicraft_has_not_got_stops_the_program() {
    let v = open(&sample(9999)).unwrap();
    assert!(v["notes"][0].as_str().unwrap().contains("LabVIEW function 9999"), "{}", v["notes"]);
    let mut p = v["program"].clone();
    let says = |p: &Value| check(&serde_json::from_value(p.clone()).unwrap()).1.problems.iter().map(|q| q.message.clone()).collect::<Vec<_>>();
    assert!(says(&p).iter().any(|m| m.contains("VIcraft has no “LabVIEW function 9999”")), "{:?}", says(&p));
    // All three of its wires are still there, and filling it in makes it work.
    assert_eq!(p["wires"].as_array().unwrap().len(), 3);
    p["subs"]["lv1"]["wires"] = serde_json::json!([{ "id": "w", "from": { "node": "in1", "port": "value" }, "to": { "node": "out0", "port": "value" } }]);
    assert_eq!(says(&p), Vec::<String>::new());
}

#[test]
fn damaged_files_are_refused_without_a_crash() {
    assert!(open(b"hello").unwrap_err().contains("not a LabVIEW VI"));
    let good = sample(1050);
    for n in 0..good.len() {
        let _ = open(&good[..n]);
        for v in [0, 0x7f, 0xff] {
            let mut b = good.clone();
            b[n] = v;
            let _ = open(&b);
        }
    }
}

/// A queue is made for the DBL, gets 3.5, and gives it to an Increment.
#[test]
fn queues_come_over() {
    let panel = Node(ITEM, vec![(-2, 29), (-3, 7)], vec![Node(268, vec![(-5, 2)], vec![number(20, 2.0), number(30, 3.5)])]);
    let blocks = vec![
        prim(40, 9108, vec![parm(41, 1, true, 1), parm(43, 8, false, 2)]),
        prim(60, 9111, vec![parm(61, 0, true, 2), parm(63, 1, true, 1), parm(65, 8, false, 2)]),
        prim(70, 9113, vec![parm(71, 0, true, 2), parm(73, 9, false, 1)]),
        prim(80, 1057, vec![parm(81, 0, false, 1), parm(83, 1, true, 1)]),
        panel,
    ];
    let root = Node(214, vec![(-2, 27), (-3, 3)], vec![Node(164, vec![(-5, 5)], blocks), Node(233, vec![(-5, 5)], vec![wire(90, &[20, 41]), wire(91, &[43, 61]), wire(92, &[30, 63]), wire(93, &[65, 71]), wire(94, &[73, 83])])]);
    let mut heap = vec![];
    write(&Node(-7, vec![(-2, 126), (-3, 2)], vec![root]), &mut heap);
    heap = [&(heap.len() as u32).to_be_bytes()[..], &heap].concat();
    let types = [&2u32.to_be_bytes()[..], &[0, 4, 0, 10], &[0, 10, 0, 0x70, 0, 18, 0, 1, 0, 0], &[0, 2, 0, 0, 0, 1]].concat();
    let v = open(&file(&[("BDHb", pack(&heap)), ("VCTP", pack(&types)), ("DTHP", vec![0, 1, 0, 1])])).unwrap();
    assert_eq!(v["notes"], serde_json::json!([]));
    let p = &v["program"];
    let (_, r) = check(&serde_json::from_value(p.clone()).unwrap());
    assert!(r.problems.is_empty(), "{:?} {p}", r.problems);
    assert!(r.types.values().any(|t| t == "queue[dbl]"));
    let inc = p["nodes"].as_array().unwrap().iter().find(|n| n["kind"] == "inc").unwrap()["id"].as_str().unwrap();
    let app = vicraft_engine::api::App::default();
    app.call("run", serde_json::json!({ "program": p, "watch": 1 })).unwrap();
    for _ in 0..2000 { if app.call("snapshot", serde_json::json!({})).unwrap()["running"] == false { break } std::thread::sleep(std::time::Duration::from_millis(1)) }
    assert_eq!(app.call("snapshot", serde_json::json!({})).unwrap()["wires"][format!("{inc}:x+1")], 4.5);
}

/// 3.5 and 2 become a complex number; its size is shown. And a text into a variant and out again.
#[test]
fn complex_numbers_and_variants_come_over() {
    let panel = Node(ITEM, vec![(-2, 29), (-3, 7)], vec![Node(268, vec![(-5, 2)], vec![number(20, 2.0), number(30, 3.5)])]);
    let blocks = vec![
        prim(40, 1046, vec![parm(41, 2, true, 1), parm(42, 1, true, 1), parm(43, 0, false, 2)]),
        prim(50, 1048, vec![parm(51, 1, true, 2), parm(53, 0, false, 2)]),
        prim(60, 1044, vec![parm(61, 0, true, 2), parm(63, 1, false, 1), parm(65, 2, false, 1)]),
        prim(70, 8201, vec![parm(71, 1, true, 1), parm(73, 0, false, 3)]),
        prim(80, 8003, vec![parm(81, 8, true, 3), parm(83, 9, true, 1), parm(85, 11, false, 1)]),
        panel,
    ];
    let root = Node(214, vec![(-2, 27), (-3, 3)], vec![Node(164, vec![(-5, 6)], blocks), Node(233, vec![(-5, 6)], vec![wire(90, &[20, 41]), wire(91, &[30, 42]), wire(92, &[43, 51]), wire(93, &[53, 61]), wire(94, &[65, 71]), wire(95, &[73, 81]), wire(96, &[20, 83])])]);
    let mut heap = vec![];
    write(&Node(-7, vec![(-2, 126), (-3, 2)], vec![root]), &mut heap);
    heap = [&(heap.len() as u32).to_be_bytes()[..], &heap].concat();
    let types = [&3u32.to_be_bytes()[..], &[0, 4, 0, 10], &[0, 4, 0, 13], &[0, 4, 0, 0x53], &[0, 3, 0, 0, 0, 1, 0, 2]].concat();
    let v = open(&file(&[("BDHb", pack(&heap)), ("VCTP", pack(&types)), ("DTHP", vec![0, 1, 0, 1])])).unwrap();
    assert_eq!(v["notes"], serde_json::json!([]));
    let p = &v["program"];
    let (_, r) = check(&serde_json::from_value(p.clone()).unwrap());
    assert!(r.problems.is_empty(), "{:?} {p}", r.problems);
    let id = |kind: &str| p["nodes"].as_array().unwrap().iter().find(|n| n["kind"] == kind).unwrap()["id"].as_str().unwrap().to_string();
    let app = vicraft_engine::api::App::default();
    app.call("run", serde_json::json!({ "program": p, "watch": 1 })).unwrap();
    for _ in 0..2000 { if app.call("snapshot", serde_json::json!({})).unwrap()["running"] == false { break } std::thread::sleep(std::time::Duration::from_millis(1)) }
    let s = app.call("snapshot", serde_json::json!({})).unwrap();
    assert_eq!(s["wires"][format!("{}:y", id("cpx_split"))].as_f64().unwrap().abs(), 3.5);
    assert_eq!(s["wires"][format!("{}:data", id("variant_data"))], -3.5);
}
