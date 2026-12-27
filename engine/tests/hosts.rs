//! A tick connects VIcraft to an AI program: only in folders made for the test.
use serde_json::{Value, json};
use std::path::PathBuf;
use vicraft_engine::hosts::{Place, connect, list};

fn place(name: &str) -> Place {
    let home = std::env::temp_dir().join(format!("vicraft-hosts-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join("Claude")).unwrap();
    Place { data: home.clone(), exe: "/Apps/VIcraft.app/Contents/MacOS/vicraft".into(), claude: Some(home.join("no-claude")), home }
}
fn desk(p: &Place) -> PathBuf { p.data.join("Claude/claude_desktop_config.json") }
fn state(p: &Place, k: usize) -> String { list(p)[k]["state"].as_str().unwrap().to_string() }
fn read(f: &PathBuf) -> Value { serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap() }

#[test]
fn a_tick_writes_only_its_own_entry() {
    let p = place("own");
    assert_eq!(state(&p, 0), "off");
    std::fs::write(&desk(&p), r#"{"theme":"dark","mcpServers":{"other":{"command":"x"}}}"#).unwrap();
    connect(&p, "desktop", true).unwrap();
    let d = read(&desk(&p));
    assert_eq!(d["theme"], "dark");
    assert_eq!(d["mcpServers"]["other"]["command"], "x");
    assert_eq!(d["mcpServers"]["vicraft"], json!({ "command": p.exe, "args": ["--mcp"] }));
    assert_eq!(state(&p, 0), "on");
    // What was there before the first change is kept.
    assert!(std::fs::read_to_string(PathBuf::from(format!("{}.before-vicraft", desk(&p).display()))).unwrap().contains(r#""theme":"dark""#));
    connect(&p, "desktop", false).unwrap();
    assert_eq!(read(&desk(&p)), json!({ "theme": "dark", "mcpServers": { "other": { "command": "x" } } }));
    assert_eq!(state(&p, 0), "off");
    let _ = std::fs::remove_dir_all(&p.home);
}

#[test]
fn no_file_yet_and_another_copy() {
    let p = place("new");
    connect(&p, "desktop", true).unwrap();
    assert_eq!(state(&p, 0), "on");
    let other = Place { exe: "/elsewhere/vicraft".into(), data: p.data.clone(), home: p.home.clone(), claude: None };
    assert_eq!(list(&other)[0]["state"], "elsewhere");
    // Taking the tick off where nothing is changes nothing.
    let q = place("none");
    connect(&q, "desktop", false).unwrap();
    assert!(!desk(&q).exists());
    std::fs::remove_dir_all(desk(&q).parent().unwrap()).unwrap();
    assert_eq!(state(&q, 0), "absent");
    for h in [&p.home, &q.home] { let _ = std::fs::remove_dir_all(h); }
}

#[test]
fn a_file_that_cannot_be_read_is_left_alone() {
    let p = place("broken");
    for text in ["{ not json", "[1, 2]", r#"{"mcpServers": 3}"#] {
        std::fs::write(&desk(&p), text).unwrap();
        assert!(connect(&p, "desktop", true).is_err(), "{text}");
        assert_eq!(std::fs::read_to_string(&desk(&p)).unwrap(), text);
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

#[test]
fn other_ai_programs_have_their_own_files() {
    let p = place("others");
    let state_of = |key: &str| list(&p).as_array().unwrap().iter().find(|h| h["key"] == key).unwrap()["state"].as_str().unwrap().to_string();
    for key in ["codex", "gemini", "cursor", "windsurf", "vscode", "lmstudio"] { assert_eq!(state_of(key), "absent", "{key}"); }
    for d in [".codex", ".gemini", ".cursor", "Code/User"] { std::fs::create_dir_all(p.home.join(d)).unwrap(); }
    // Codex keeps a TOML file: VIcraft's part comes and goes, the rest stays.
    let codex = p.home.join(".codex/config.toml");
    std::fs::write(&codex, "model = \"x\"\n\n[mcp_servers.other]\ncommand = \"y\"\n").unwrap();
    connect(&p, "codex", true).unwrap();
    let text = std::fs::read_to_string(&codex).unwrap();
    assert!(text.starts_with("model = \"x\"\n\n[mcp_servers.other]\ncommand = \"y\"\n"), "{text}");
    assert!(text.ends_with(&format!("[mcp_servers.vicraft]\ncommand = \"{}\"\nargs = [\"--mcp\"]\n", p.exe)), "{text}");
    assert_eq!(state_of("codex"), "on");
    connect(&p, "codex", true).unwrap();
    assert_eq!(std::fs::read_to_string(&codex).unwrap(), text, "ticked twice, written once");
    connect(&p, "codex", false).unwrap();
    assert_eq!(std::fs::read_to_string(&codex).unwrap(), "model = \"x\"\n\n[mcp_servers.other]\ncommand = \"y\"\n");
    assert_eq!(state_of("codex"), "off");
    // The others keep JSON; VS Code calls them "servers".
    for key in ["gemini", "cursor", "vscode"] { connect(&p, key, true).unwrap(); assert_eq!(state_of(key), "on", "{key}"); }
    assert_eq!(read(&p.home.join("Code/User/mcp.json"))["servers"]["vicraft"]["type"], "stdio");
    assert_eq!(read(&p.home.join(".gemini/settings.json"))["mcpServers"]["vicraft"]["command"], p.exe);
    let _ = std::fs::remove_dir_all(&p.home);
}
