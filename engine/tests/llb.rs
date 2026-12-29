//! LabVIEW libraries: a file holding many VIs.
use serde_json::json;
use std::fs;
use vicraft_engine::api::App;
use vicraft_engine::llb;

/// A library as LabVIEW lays it out: two headers, the files' bytes, the list
/// of blocks, their parts and the names.
fn library(files: &[(&[u8; 4], &str, Vec<u8>)]) -> Vec<u8> {
    let be = |v: usize| (v as u32).to_be_bytes();
    let (mut data, mut places) = (vec![], vec![]);
    for (_, _, d) in files {
        places.push(data.len());
        data.extend(be(d.len()));
        data.extend(d);
        while data.len() % 4 != 0 { data.push(0) }
    }
    let mut kinds: Vec<&[u8; 4]> = vec![];
    for (k, _, _) in files { if !kinds.contains(k) { kinds.push(k) } }
    let (mut heads, mut parts, mut names) = (vec![], vec![], vec![]);
    let first = 4 + 12 * kinds.len();
    for kind in &kinds {
        let mine: Vec<usize> = (0..files.len()).filter(|&k| files[k].0 == *kind).collect();
        heads.extend(**kind);
        heads.extend(be(mine.len() - 1));
        heads.extend(be(first + parts.len()));
        for k in mine {
            parts.extend(be(k + 1));
            parts.extend(be(names.len()));
            parts.extend(be(0));
            parts.extend(be(places[k]));
            parts.extend(be(0));
            names.push(files[k].1.len() as u8);
            names.extend(files[k].1.bytes());
        }
    }
    let mut info = vec![0; 12];
    info.extend(be(52));
    info.extend(be(first + parts.len() + names.len()));
    info.extend(be(kinds.len() - 1));
    info.extend(heads);
    info.extend(parts);
    info.extend(names);
    let head = |at: usize| {
        let mut h = b"RSRC\r\n\0\x03LVARLBVW".to_vec();
        for v in [at, 32 + info.len(), 32, data.len()] { h.extend(be(v)) }
        h
    };
    let at = 32 + data.len();
    [head(at), data.clone(), head(at), info.clone()].concat()
}
fn zlib(d: &[u8]) -> Vec<u8> {
    [(d.len() as u32).to_be_bytes().to_vec(), miniz_oxide::deflate::compress_to_vec_zlib(d, 6)].concat()
}
/// LabVIEW's older packing: marks for the bytes that are not zero, then those bytes.
fn zeros_out(d: &[u8]) -> Vec<u8> {
    let mut marks = vec![0u8; d.len().div_ceil(8)];
    for (k, &b) in d.iter().enumerate() { if b != 0 { marks[k / 8] |= 1 << (k % 8) } }
    [(d.len() as u32).to_be_bytes().to_vec(), marks, d.iter().copied().filter(|&b| b != 0).collect()].concat()
}

#[test]
fn a_library_gives_its_files_back() {
    let (a, b, c) = (b"RSRC plain \0\0 bytes".to_vec(), (0..5000u32).flat_map(|k| [(k % 7) as u8, 0, 0, (k % 3) as u8]).collect::<Vec<u8>>(), vec![0, 9, 0, 0, 0, 0, 0, 0, 1, 2, 0]);
    let l = library(&[(b"UCRF", "One.vi", a.clone()), (b"ZCRF", "Two.vi", zlib(&b)), (b"CPRF", "Old/one.ctl", zeros_out(&c)), (b"ZCRF", "Three.vi", zlib(&a))]);
    let got = llb::files(&l).unwrap();
    assert_eq!(got, vec![("One.vi".to_string(), a.clone()), ("Two.vi".into(), b), ("Old/one.ctl".into(), c), ("Three.vi".into(), a)]);
    // Not a library, and a damaged one: an answer, no crash.
    assert!(llb::files(b"hello").unwrap_err().contains("not a LabVIEW library"));
    let mut vi = l.clone();
    vi[8..12].copy_from_slice(b"LVIN");
    assert!(llb::files(&vi).unwrap_err().contains("not a library"));
    for cut in [40, l.len() / 2, l.len() - 3] { assert!(llb::files(&l[..cut]).is_err(), "{cut}") }
}

#[test]
fn a_library_opens_as_a_project_and_its_vis_run_from_there() {
    let app = App::default();
    let node = |id: &str, kind: &str, x: i32| json!({"id": id, "kind": kind, "label": id, "x": x, "y": 40, "parent": null, "frame": 0, "inputs": {}, "props": {"value": 2.5}, "panel": {"x": x, "y": 20, "w": 100, "h": 40}});
    let program = json!({"format": "vicraft", "version": 1, "name": "Pass", "nodes": [node("In", "num_control", 40), node("Out", "num_indicator", 300)], "wires": [{"id": "w", "parent": null, "frame": 0, "from": {"node": "In", "port": "value"}, "to": {"node": "Out", "port": "value"}}], "subs": {}});
    let vi: Vec<u8> = app.call("write_vi", json!({"program": program, "name": "Pass"})).unwrap()["bytes"].as_array().unwrap().iter().map(|b| b.as_u64().unwrap() as u8).collect();
    let dir = std::env::temp_dir().join(format!("vicraft-test-llb-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Tools.llb");
    fs::write(&path, library(&[(b"ZCRF", "Pass.vi", zlib(&vi)), (b"CPRF", "Pass too.vi", zeros_out(&vi)), (b"UCRF", "Knob.ctl", b"x".to_vec())])).unwrap();
    let p = app.call("project_read", json!({"path": path})).unwrap();
    assert_eq!(p["name"], "Tools");
    let items: Vec<&str> = p["items"].as_array().unwrap().iter().map(|i| i["path"].as_str().unwrap()).collect();
    assert_eq!(items.len(), 2, "{p}");
    assert!(p["notes"][0].as_str().unwrap().contains("holding 2 VIs"), "{p}");
    assert!(p["notes"][1].as_str().unwrap().contains("1 other file"), "{p}");
    assert_eq!(fs::read(&path).unwrap().len(), fs::metadata(&path).unwrap().len() as usize);
    for i in &items {
        assert_eq!(fs::read(i).unwrap(), vi);
        let opened = app.call("open_vi", json!({"path": i})).unwrap();
        let kinds: Vec<&str> = opened["program"]["nodes"].as_array().unwrap().iter().map(|n| n["kind"].as_str().unwrap()).collect();
        assert!(kinds.contains(&"num_control") && kinds.contains(&"num_indicator"), "{opened}");
        assert_eq!(opened["program"]["wires"].as_array().unwrap().len(), 1);
    }
    let folder = std::path::Path::new(items[0]).parent().unwrap().to_path_buf();
    // A second time: the same folder, with the same files and no others.
    app.call("project_read", json!({"path": path})).unwrap();
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 3);
    fs::write(&path, b"RSRC nothing").unwrap();
    assert!(app.call("project_read", json!({"path": path})).unwrap_err().contains("Tools.llb"));
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&folder);
}
