use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const CONFIG: &str = r#"
schema_version = 1
active_profile = "default"

[proxy]
listen = "127.0.0.1:0"

[profiles.default]

[profiles.everything]
mode = "global"

[profiles.rules]
mode = "rule-based"

[profiles.chat]
mode = "application"

[[profiles.chat.apps]]
name = "Discord"
executable = "/Applications/Discord.app"
"#;

fn netwend(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_netwend"))
        .arg("--config")
        .arg(dir.join("config.toml"))
        .arg("--data-dir")
        .arg(dir.join("data"))
        .args(args)
        .output()
        .expect("netwend runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn fresh_install_is_stopped_and_valid() {
    let dir = tempfile::tempdir().unwrap();

    let status = netwend(dir.path(), &["status", "--json"]);
    assert!(status.status.success());
    assert_eq!(
        stdout(&status).trim(),
        r#"{"adapter":"proxy","state":"stopped"}"#
    );

    let diagnose = netwend(dir.path(), &["diagnose"]);
    assert!(diagnose.status.success());
    assert!(stdout(&diagnose).contains("using defaults"));
}

#[test]
fn direct_profile_starts_and_returns() {
    let dir = tempfile::tempdir().unwrap();
    let start = netwend(dir.path(), &["start"]);
    assert!(start.status.success(), "{start:?}");
    assert!(stdout(&start).contains("Started profile `default` in direct mode."));

    let status = stdout(&netwend(dir.path(), &["status"]));
    assert!(status.contains("Mode:    direct"), "{status}");
    assert!(netwend(dir.path(), &["stop"]).status.success());
    assert!(stdout(&netwend(dir.path(), &["status"])).contains("Engine:  stopped"));
}

#[test]
fn global_profile_runs_a_proxy_until_stopped() {
    use std::io::{Read, Write};

    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("config.toml"), CONFIG).unwrap();
    let mut running = Command::new(env!("CARGO_BIN_EXE_netwend"))
        .arg("--config")
        .arg(dir.path().join("config.toml"))
        .arg("--data-dir")
        .arg(dir.path().join("data"))
        .args(["start", "--profile", "everything"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();

    // Wait for the proxy to come up and report its address.
    let proxy = (0..100)
        .find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(50));
            let status = stdout(&netwend(dir.path(), &["status", "--json"]));
            let status: serde_json::Value = serde_json::from_str(&status).ok()?;
            status["proxy"].as_str().map(str::to_owned)
        })
        .expect("the proxy starts");

    let target = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let mut client = std::net::TcpStream::connect(&proxy).unwrap();
    write!(
        client,
        "CONNECT {} HTTP/1.1\r\n\r\n",
        target.local_addr().unwrap()
    )
    .unwrap();
    let mut reply = [0; 12];
    client.read_exact(&mut reply).unwrap();
    assert_eq!(&reply, b"HTTP/1.1 200");

    assert!(netwend(dir.path(), &["stop"]).status.success());
    assert!(running.wait().unwrap().success());
    assert!(std::net::TcpStream::connect(&proxy).is_err());
}

#[cfg(unix)]
#[test]
fn ctrl_c_stops_the_profile_it_started() {
    use std::io::Read;

    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("config.toml"), CONFIG).unwrap();
    let mut running = Command::new(env!("CARGO_BIN_EXE_netwend"))
        .arg("--config")
        .arg(dir.path().join("config.toml"))
        .arg("--data-dir")
        .arg(dir.path().join("data"))
        .args(["start", "--profile", "everything"])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let proxy = (0..100)
        .find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(50));
            let status = stdout(&netwend(dir.path(), &["status", "--json"]));
            let status: serde_json::Value = serde_json::from_str(&status).ok()?;
            status["proxy"].as_str().map(str::to_owned)
        })
        .expect("the proxy starts");

    // What Ctrl-C sends.
    let interrupt = Command::new("kill")
        .args(["-INT", &running.id().to_string()])
        .status()
        .unwrap();
    assert!(interrupt.success());

    assert!(running.wait().unwrap().success());
    let mut said = String::new();
    running
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut said)
        .unwrap();
    assert!(said.contains("Stopped. Connections are direct."), "{said}");
    assert!(std::net::TcpStream::connect(&proxy).is_err());
    // The state file says so too, not only the port that went away.
    let state = fs::read_to_string(dir.path().join("data/state.json")).unwrap();
    assert!(state.contains("stopped"), "{state}");
}

#[test]
fn rule_based_mode_is_refused_with_code_8() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("config.toml"), CONFIG).unwrap();
    let output = netwend(dir.path(), &["start", "--profile", "rules"]);
    assert_eq!(output.status.code(), Some(8));
    assert!(stdout(&netwend(dir.path(), &["status"])).contains("Engine:  stopped"));
}

#[test]
fn profile_use_persists_the_choice() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("config.toml"), CONFIG).unwrap();

    assert!(
        netwend(dir.path(), &["profile", "use", "chat"])
            .status
            .success()
    );
    let list = stdout(&netwend(dir.path(), &["profile", "list"]));
    assert!(list.contains("* chat  (application)"), "{list}");
    assert!(list.contains("  default  (direct)"), "{list}");
}

#[test]
fn unknown_profile_exits_with_code_5() {
    let dir = tempfile::tempdir().unwrap();
    let output = netwend(dir.path(), &["start", "--profile", "nope"]);
    assert_eq!(output.status.code(), Some(5));
    assert!(String::from_utf8_lossy(&output.stderr).contains("profile `nope` does not exist"));
}

#[test]
fn invalid_config_exits_with_code_4() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("config.toml"), "schema_version = 99\n").unwrap();
    assert_eq!(netwend(dir.path(), &["start"]).status.code(), Some(4));
    assert_eq!(netwend(dir.path(), &["diagnose"]).status.code(), Some(4));
}

#[test]
fn latency_test_reports_a_local_listener() {
    let dir = tempfile::tempdir().unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port().to_string();

    let output = netwend(
        dir.path(),
        &[
            "diagnose",
            "latency",
            "127.0.0.1",
            "--port",
            &port,
            "-n",
            "2",
        ],
    );
    assert!(output.status.success(), "{output:?}");
    assert!(stdout(&output).contains("2 sent, 2 connected, 0 failed"));
}

#[test]
fn unreachable_target_exits_with_code_7() {
    let dir = tempfile::tempdir().unwrap();
    let output = netwend(dir.path(), &["diagnose", "dns", "host.invalid"]);
    assert_eq!(output.status.code(), Some(7));
    assert!(stdout(&output).contains("Cannot resolve host.invalid"));
}
