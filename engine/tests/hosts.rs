//! A tick connects VIcraft to an AI program: only in folders made for the test.
use serde_json::{Value, json};
use std::path::PathBuf;
use vicraft_engine::hosts::{Place, connect, list};

fn place(name: &str) -> Place {
    let home = std::env::temp_dir().join(format!("vicraft-hosts-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join("Claude")).unwrap();
    Place { desktop: home.join("Claude/claude_desktop_config.json"), exe: "/Apps/VIcraft.app/Contents/MacOS/vicraft".into(), claude: Some(home.join("no-claude")), home }
}
fn state(p: &Place, k: usize) -> String { list(p)[k]["state"].as_str().unwrap().to_string() }
fn read(f: &PathBuf) -> Value { serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap() }

#[test]
fn a_tick_writes_only_its_own_entry() {
    let p = place("own");
    assert_eq!(state(&p, 0), "off");
    std::fs::write(&p.desktop, r#"{"theme":"dark","mcpServers":{"other":{"command":"x"}}}"#).unwrap();
    connect(&p, "desktop", true).unwrap();
    let d = read(&p.desktop);
    assert_eq!(d["theme"], "dark");
    assert_eq!(d["mcpServers"]["other"]["command"], "x");
    assert_eq!(d["mcpServers"]["vicraft"], json!({ "command": p.exe, "args": ["--mcp"] }));
    assert_eq!(state(&p, 0), "on");
    // What was there before the first change is kept.
    assert!(std::fs::read_to_string(p.desktop.with_extension("json.before-vicraft")).unwrap().contains(r#""theme":"dark""#));
    connect(&p, "desktop", false).unwrap();
    assert_eq!(read(&p.desktop), json!({ "theme": "dark", "mcpServers": { "other": { "command": "x" } } }));
    assert_eq!(state(&p, 0), "off");
    let _ = std::fs::remove_dir_all(&p.home);
}

#[test]
fn no_file_yet_and_another_copy() {
    let p = place("new");
    connect(&p, "desktop", true).unwrap();
    assert_eq!(state(&p, 0), "on");
    let other = Place { exe: "/elsewhere/vicraft".into(), desktop: p.desktop.clone(), home: p.home.clone(), claude: None };
    assert_eq!(list(&other)[0]["state"], "elsewhere");
    // Taking the tick off where nothing is changes nothing.
    let q = place("none");
    connect(&q, "desktop", false).unwrap();
    assert!(!q.desktop.exists());
    std::fs::remove_dir_all(q.desktop.parent().unwrap()).unwrap();
    assert_eq!(state(&q, 0), "absent");
    for h in [&p.home, &q.home] { let _ = std::fs::remove_dir_all(h); }
}

#[test]
fn a_file_that_cannot_be_read_is_left_alone() {
    let p = place("broken");
    for text in ["{ not json", "[1, 2]", r#"{"mcpServers": 3}"#] {
        std::fs::write(&p.desktop, text).unwrap();
        assert!(connect(&p, "desktop", true).is_err(), "{text}");
        assert_eq!(std::fs::read_to_string(&p.desktop).unwrap(), text);
    }
    let _ = std::fs::remove_dir_all(&p.home);
}

#[cfg(unix)]
#[test]
fn claude_code_is_asked_through_its_own_command() {
    use std::os::unix::fs::PermissionsExt;
    let mut p = place("code");
    assert_eq!(state(&p, 1), "absent");
    let claude = p.home.join("claude-command");
    std::fs::write(&claude, format!("#!/bin/sh\necho \"$@\" >> '{}'\n", p.home.join("asked").display())).unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
    p.claude = Some(claude);
    assert_eq!(state(&p, 1), "off");
    connect(&p, "code", true).unwrap();
    assert_eq!(std::fs::read_to_string(p.home.join("asked")).unwrap(), format!("mcp remove --scope user vicraft\nmcp add --scope user vicraft -- {} --mcp\n", p.exe));
    std::fs::write(p.home.join(".claude.json"), json!({ "mcpServers": { "vicraft": { "command": p.exe, "args": ["--mcp"] } } }).to_string()).unwrap();
    assert_eq!(state(&p, 1), "on");
    let _ = std::fs::remove_dir_all(&p.home);
}
