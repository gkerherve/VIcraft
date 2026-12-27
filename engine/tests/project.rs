//! Projects, and applications built from a program.
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use vicraft_engine::api::App;
use vicraft_engine::project::{INSIDE, build, inside};

struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Folder {
        let p = std::env::temp_dir().join(format!("vicraft-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Folder(p)
    }
}
impl Drop for Folder {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}
fn program(path: &str) -> String {
    json!({"format": "vicraft", "version": 1, "name": "t", "nodes": [{"id": "a", "kind": "str_control", "label": "File", "x": 0, "y": 0, "parent": null, "frame": 0, "inputs": {}, "props": {"value": path}, "panel": {"x": 0, "y": 0, "w": 100, "h": 50}}], "wires": [], "subs": {"k": {"name": "Part", "nodes": [], "wires": []}}}).to_string()
}

#[test]
fn a_project_and_what_is_in_it() {
    let f = Folder::new("project");
    let at = |n: &str| f.0.join(n).to_string_lossy().into_owned();
    let app = App::default();
    let ask = |op: &str, a: Value| app.call(op, a);
    let p = json!({"format": "vicraft-project", "version": 1, "name": "Lab", "items": []});
    ask("project_write", json!({"path": at("Lab.vicraftproj"), "project": p})).unwrap();
    assert_eq!(ask("project_read", json!({"path": at("Lab.vicraftproj")})).unwrap(), p);
    assert!(ask("project_write", json!({"path": at("Lab.txt"), "project": p})).is_err());
    ask("project_new", json!({"path": at("a.vicraft"), "text": program(&at("data.csv"))})).unwrap();
    assert!(ask("project_new", json!({"path": at("a.vicraft"), "text": ""})).unwrap_err().contains("already"));
    assert!(ask("project_read", json!({"path": at("a.vicraft")})).unwrap_err().contains("not a VIcraft project"));
    let v = ask("project_look", json!({"paths": [at("a.vicraft"), at("data.csv")]})).unwrap();
    assert_eq!((&v[0]["there"], &v[0]["subs"], &v[0]["files"], &v[1]["there"]), (&json!(true), &json!(["Part"]), &json!([at("data.csv")]), &json!(false)));
    fs::create_dir(f.0.join("more")).unwrap();
    for n in ["more/b.csv", "more/c.exe", ".hidden.csv"] { fs::write(f.0.join(n), "1").unwrap(); }
    assert_eq!(ask("project_folder", json!({"path": at("")})).unwrap().as_array().unwrap().len(), 2);
}

#[test]
fn an_application() {
    let f = Folder::new("build");
    // A stand-in for the installed VIcraft.
    let exe = if cfg!(target_os = "macos") {
        let c = f.0.join("VIcraft.app/Contents");
        for d in ["MacOS", "Resources"] { fs::create_dir_all(c.join(d)).unwrap(); }
        for n in ["Info.plist", "Resources/icon.icns"] { fs::write(c.join(n), "").unwrap(); }
        c.join("MacOS/vicraft")
    } else { f.0.join("vicraft") };
    fs::copy("/usr/bin/true", &exe).or_else(|_| fs::write(&exe, "x").map(|_| 0)).unwrap();
    assert!(inside(&exe).is_none());
    let to = f.0.join("out");
    let ask = |name: &str, more: Value| {
        let mut a = json!({"app": {"name": name, "version": "1.2", "theme": "night3d", "run": true}, "program": program(""), "to": to});
        for (k, v) in more.as_object().unwrap() { a[k] = v.clone(); }
        build(&exe, &a)
    };
    let made = PathBuf::from(ask("Oven & Co", json!({})).unwrap()["path"].as_str().unwrap());
    let run = if cfg!(target_os = "macos") { made.join("Contents/MacOS/Oven & Co") } else { made.join(format!("Oven & Co{}", std::env::consts::EXE_SUFFIX)) };
    let card = inside(&run).unwrap();
    assert_eq!((&card["theme"], &card["program"]["nodes"][0]["id"]), (&json!("night3d"), &json!("a")));
    if cfg!(target_os = "macos") {
        let ok = |c: &mut std::process::Command| c.output().unwrap().status.success();
        assert!(ok(std::process::Command::new("/usr/bin/codesign").args(["--verify", "--strict"]).arg(&made)) && ok(std::process::Command::new("/usr/bin/plutil").arg("-lint").arg(made.join("Contents/Info.plist"))));
        assert!(ok(&mut std::process::Command::new(&run)));
    }
    // It is replaced only when asked, and only what was built here.
    assert!(ask("Oven & Co", json!({})).unwrap()["there"].is_string());
    assert!(ask("Oven & Co", json!({"replace": true})).unwrap()["path"].is_string());
    let own = to.join(if cfg!(target_os = "macos") { "Mine.app" } else { "Mine" });
    fs::create_dir(&own).unwrap();
    fs::write(own.join("keep.txt"), "x").unwrap();
    assert!(ask("Mine", json!({"replace": true})).unwrap_err().contains("did not build it"));
    assert!(own.join("keep.txt").exists());
    for bad in ["", "../x", "a/b", ".x"] { assert!(ask(bad, json!({})).is_err(), "{bad}"); }
    assert!(ask("X", json!({"app": {"name": "X", "version": "one"}})).is_err());
    assert!(ask("X", json!({"program": "{}"})).is_err());
    assert!(!fs::read_dir(&to).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().ends_with(".new")), "nothing half made stays");
    let _ = INSIDE;
}

#[test]
fn labview_projects() {
    let f = Folder::new("lvproj");
    let at = |n: &str| f.0.join(n).to_string_lossy().into_owned();
    let app = App::default();
    fs::create_dir_all(f.0.join("parts/more")).unwrap();
    for n in ["a & b.vi", "parts/c.vi", "parts/more/d.vi", "notes.txt"] { fs::write(f.0.join(n), "x").unwrap() }
    fs::write(f.0.join("parts/l.lvlib"), "<?xml version='1.0'?><Library LVVersion=\"21\"><Property Name=\"x\" Type=\"Bin\">%A#!\"&gt;</Property><Item Name=\"d.vi\" Type=\"VI\" URL=\"../more/d.vi\"/><Item Name=\"v\" Type=\"Variable\"/></Library>").unwrap();
    fs::write(f.0.join("p.lvproj"), "\u{feff}<?xml version='1.0' encoding='UTF-8'?>\r\n<Project Type=\"Project\" LVVersion=\"21008000\"><!-- > --><Item Name=\"My Computer\" Type=\"My Computer\">\
        <Item Name=\"Sub\" Type=\"Folder\"><Item Name=\"In\" Type=\"Folder\"><Item Name=\"c.vi\" Type=\"VI\" URL=\"../parts/c.vi\"/></Item></Item>\
        <Item Name=\"a &amp; b.vi\" Type=\"VI\" URL=\"../a &amp; b.vi\"/><Item Name=\"l.lvlib\" Type=\"Library\" URL=\"../parts/l.lvlib\"/>\
        <Item Name=\"old.vi\" Type=\"VI\" URL=\"notes.txt\"/>\
        <Item Name=\"Dependencies\" Type=\"Dependencies\"><Item Name=\"z.vi\" Type=\"VI\" URL=\"/&lt;vilib&gt;/z.vi\"/></Item>\
        <Item Name=\"Build Specifications\" Type=\"Build\"><Item Name=\"My App\" Type=\"EXE\"><Property Name=\"Bld_version.major\" Type=\"Int\">2</Property><Property Name=\"Source[1].itemID\" Type=\"Ref\">/My Computer/Sub/In/c.vi</Property><Property Name=\"Source[1].sourceInclusion\" Type=\"Str\">TopLevel</Property><Property Name=\"SourceCount\" Type=\"Int\">2</Property></Item></Item></Item></Project>").unwrap();
    let v = app.call("project_read", json!({"path": at("p.lvproj")})).unwrap();
    let list = |v: &Value| v["items"].as_array().unwrap().iter().map(|i| (PathBuf::from(i["path"].as_str().unwrap()), i["in"].as_str().unwrap_or("").to_string())).collect::<Vec<_>>();
    let there = |n: &str| n.split('/').fold(f.0.clone(), |p, q| p.join(q));
    assert_eq!(list(&v), [(there("parts/c.vi"), "Sub / In".into()), (there("a & b.vi"), "".into()), (there("parts/more/d.vi"), "l.lvlib".into()), (there("notes.txt"), "".into())]);
    assert_eq!((&v["builds"][0]["name"], &v["builds"][0]["version"], &v["builds"][0]["program"]), (&json!("My App"), &json!("2.0.0"), &v["items"][0]["path"]));
    assert!(v["notes"].to_string().contains("shared variable"));

    // Written: the programs as VIs, and all of it read again.
    let small = json!({"format": "vicraft", "version": 1, "name": "t", "nodes": [{"id": "a", "kind": "num_control", "label": "A", "x": 0, "y": 0, "parent": null, "frame": 0, "inputs": {}, "props": {}, "panel": {"x": 0, "y": 0, "w": 100, "h": 50}}], "wires": []});
    fs::write(f.0.join("prog.vicraft"), small.to_string()).unwrap();
    fs::create_dir_all(f.0.join("out")).unwrap();
    let mut items = v["items"].as_array().unwrap().clone();
    items.push(json!({"path": at("prog.vicraft"), "in": "Mine"}));
    let ask = || app.call("project_labview", json!({"path": at("out/new.lvproj"), "items": items, "builds": 1}));
    ask().unwrap();
    let again = app.call("project_read", json!({"path": at("out/new.lvproj")})).unwrap();
    let mut want = list(&v);
    want.push((there("out/prog.vi"), "Mine".into()));
    let (mut got, mut want) = (list(&again), want);
    got.sort();
    want.sort();
    assert_eq!(got, want);
    assert!(ask().unwrap_err().contains("already"), "nothing is replaced");
    for bad in ["", "<Project>", "<a", "<Project Name=>", "<Project x='"] {
        fs::write(f.0.join("bad.lvproj"), bad).unwrap();
        assert!(app.call("project_read", json!({"path": at("bad.lvproj")})).is_err(), "{bad}");
    }
}
