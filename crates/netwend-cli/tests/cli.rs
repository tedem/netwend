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

[profiles.chat]
mode = "application"

[[profiles.chat.apps]]
name = "Discord"
executable = "/Applications/Discord.app"
"#;

/// The `netwend` of this build, kept to the folder `dir`: its config and
/// its state are there, and it finds neither the WARP app nor any tunnel
/// tool of this computer, so no test can change a real setting.
fn command(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_netwend"));
    command
        .arg("--config")
        .arg(dir.join("config.toml"))
        .arg("--data-dir")
        .arg(dir.join("data"))
        .env("NETWEND_WARP", "builtin")
        .env_remove("NETWEND_USQUE")
        .env_remove("NETWEND_WIREPROXY");
    command
}

fn netwend(dir: &Path, args: &[&str]) -> Output {
    command(dir).args(args).output().expect("netwend runs")
}

/// Starts the `everything` profile and waits for its proxy: the running
/// command, and the proxy's address.
fn start_everything(dir: &Path) -> (std::process::Child, String) {
    fs::write(dir.join("config.toml"), CONFIG).unwrap();
    let running = command(dir)
        .args(["start", "--profile", "everything"])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let proxy = (0..100)
        .find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(50));
            let status = stdout(&netwend(dir, &["status", "--json"]));
            let status: serde_json::Value = serde_json::from_str(&status).ok()?;
            status["proxy"].as_str().map(str::to_owned)
        })
        .expect("the proxy starts");
    (running, proxy)
}

/// What a command that has ended printed.
fn said(running: &mut std::process::Child) -> String {
    use std::io::Read;

    let mut said = String::new();
    let mut output = running.stdout.take().unwrap();
    output.read_to_string(&mut said).unwrap();
    said
}

/// Whether Netwend's proxy still answers at `proxy`. A refused connection
/// alone doesn't tell: Once the port is free, any other program may take
/// it, so this asks for a tunnel, which only the proxy would open.
fn proxy_answers(proxy: &str) -> bool {
    use std::io::{Read, Write};

    let target = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let Ok(mut client) = std::net::TcpStream::connect(proxy) else {
        return false;
    };
    let _ = client.set_read_timeout(Some(std::time::Duration::from_secs(2)));
    let asked = write!(
        client,
        "CONNECT {} HTTP/1.1\r\n\r\n",
        target.local_addr().unwrap()
    );
    let mut reply = [0; 12];
    asked.is_ok() && client.read_exact(&mut reply).is_ok() && &reply == b"HTTP/1.1 200"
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
    let dir = tempfile::tempdir().unwrap();
    let (mut running, proxy) = start_everything(dir.path());
    assert!(proxy_answers(&proxy));

    assert!(netwend(dir.path(), &["stop"]).status.success());
    assert!(running.wait().unwrap().success());
    assert!(!proxy_answers(&proxy));
}

#[cfg(unix)]
#[test]
fn ctrl_c_stops_the_profile_it_started() {
    let dir = tempfile::tempdir().unwrap();
    let (mut running, proxy) = start_everything(dir.path());

    // What Ctrl-C sends.
    let interrupt = Command::new("kill")
        .args(["-INT", &running.id().to_string()])
        .status()
        .unwrap();
    assert!(interrupt.success());

    assert!(running.wait().unwrap().success());
    let said = said(&mut running);
    assert!(said.contains("Stopped. Connections are direct."), "{said}");
    assert!(!proxy_answers(&proxy));
    // The state file says so too, not only the port that went away.
    let state = fs::read_to_string(dir.path().join("data/state.json")).unwrap();
    assert!(state.contains("stopped"), "{state}");
}

#[cfg(unix)]
#[test]
fn being_asked_to_end_stops_the_profile_too() {
    let dir = tempfile::tempdir().unwrap();
    let (mut running, proxy) = start_everything(dir.path());

    // What the system sends at shutdown, and `kill` by default.
    let ended = Command::new("kill")
        .args(["-TERM", &running.id().to_string()])
        .status()
        .unwrap();
    assert!(ended.success());

    assert!(running.wait().unwrap().success());
    assert!(said(&mut running).contains("Stopped. Connections are direct."));
    assert!(!proxy_answers(&proxy));
    assert!(stdout(&netwend(dir.path(), &["status"])).contains("Engine:  stopped"));
}

#[cfg(unix)]
#[test]
fn a_proxy_that_was_killed_is_not_reported_as_running() {
    let dir = tempfile::tempdir().unwrap();
    let (mut running, _) = start_everything(dir.path());
    running.kill().unwrap();
    running.wait().unwrap();

    // The state file still names the profile; the proxy doesn't answer.
    let state = fs::read_to_string(dir.path().join("data/state.json")).unwrap();
    assert!(state.contains("everything"), "{state}");
    let status = netwend(dir.path(), &["status", "--json"]);
    assert_eq!(
        stdout(&status).trim(),
        r#"{"adapter":"proxy","state":"stopped"}"#
    );
}

#[test]
fn another_start_takes_over_from_a_running_profile() {
    let dir = tempfile::tempdir().unwrap();
    let (mut running, proxy) = start_everything(dir.path());

    let second = netwend(dir.path(), &["start", "--profile", "default"]);
    assert!(second.status.success(), "{second:?}");
    assert!(running.wait().unwrap().success());
    let said = said(&mut running);
    assert!(
        said.contains("Another profile started, so this proxy has closed."),
        "{said}"
    );
    assert!(!proxy_answers(&proxy));
    // The profile that took over is the one that shows.
    assert!(stdout(&netwend(dir.path(), &["status"])).contains("Mode:    direct"));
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
    assert!(String::from_utf8_lossy(&output.stderr).contains("profile `nope` doesn't exist"));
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
    let output = netwend(dir.path(), &["diagnose", "lookup", "host.invalid"]);
    assert_eq!(output.status.code(), Some(7));
    assert!(stdout(&output).contains("Cannot resolve host.invalid"));
}

#[test]
fn a_name_is_looked_up_under_the_old_command_name_too() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["lookup", "dns"] {
        let output = netwend(dir.path(), &["diagnose", name, "localhost", "--json"]);
        assert!(output.status.success(), "{name}: {output:?}");
        let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(report["host"], "localhost");
        assert!(report["error"].is_null(), "{report}");
    }
}

#[test]
fn help_lists_each_command_once() {
    let dir = tempfile::tempdir().unwrap();
    let diagnose = stdout(&netwend(dir.path(), &["diagnose", "--help"]));
    assert!(diagnose.contains("\n  lookup "), "{diagnose}");
    assert!(!diagnose.contains("\n  dns "), "{diagnose}");
    let warp = stdout(&netwend(dir.path(), &["warp", "--help"]));
    assert!(warp.contains("\n  register "), "{warp}");
    assert!(!warp.contains("\n  status "), "{warp}");
    let flush = stdout(&netwend(dir.path(), &["flush", "--help"]));
    assert!(flush.contains("--neighbors"), "{flush}");
    assert!(!flush.contains("--dns"), "{flush}");
}

#[test]
fn a_command_that_does_not_exist_exits_with_code_2() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(netwend(dir.path(), &["nonsense"]).status.code(), Some(2));
    let output = netwend(dir.path(), &["diagnose", "latency", "-n", "0"]);
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn a_config_that_cannot_be_read_exits_with_code_3() {
    let dir = tempfile::tempdir().unwrap();
    // A folder where the file should be.
    fs::create_dir(dir.path().join("config.toml")).unwrap();
    assert_eq!(netwend(dir.path(), &["start"]).status.code(), Some(3));
    assert_eq!(
        netwend(dir.path(), &["profile", "list"]).status.code(),
        Some(3)
    );
}

#[test]
fn a_profile_is_shown_and_a_missing_one_is_not_chosen() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("config.toml"), CONFIG).unwrap();
    let shown = netwend(dir.path(), &["profile", "show", "chat"]);
    assert!(shown.status.success(), "{shown:?}");
    let shown = stdout(&shown);
    assert!(shown.contains("mode = \"application\""), "{shown}");
    assert!(shown.contains("/Applications/Discord.app"), "{shown}");

    let missing = netwend(dir.path(), &["profile", "use", "nope"]);
    assert_eq!(missing.status.code(), Some(5));
    assert_eq!(
        netwend(dir.path(), &["profile", "show", "nope"])
            .status
            .code(),
        Some(5)
    );
    // The choice is as it was.
    let list = stdout(&netwend(dir.path(), &["profile", "list"]));
    assert!(list.contains("* default  (direct)"), "{list}");
}

#[test]
fn latency_as_json_counts_what_connected() {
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
            "3",
            "--json",
        ],
    );
    assert!(output.status.success(), "{output:?}");
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report["connected"], 3, "{report}");
}

#[test]
fn ports_are_told_apart_and_none_open_exits_with_code_7() {
    let dir = tempfile::tempdir().unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let open = listener.local_addr().unwrap().port();
    // A port that was free a moment ago: Nothing listens there.
    let closed = {
        let gone = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        gone.local_addr().unwrap().port()
    };

    let both = netwend(
        dir.path(),
        &[
            "diagnose",
            "ports",
            "127.0.0.1",
            &open.to_string(),
            &closed.to_string(),
        ],
    );
    assert!(both.status.success(), "{both:?}");
    let both = stdout(&both);
    assert!(both.contains(&format!("{open:>5}  open")), "{both}");
    assert!(both.contains(&format!("{closed:>5}  closed")), "{both}");

    let none = netwend(
        dir.path(),
        &["diagnose", "ports", "127.0.0.1", &closed.to_string()],
    );
    assert_eq!(none.status.code(), Some(7));
}

#[test]
fn dns_servers_that_are_not_addresses_are_refused_before_anything_changes() {
    let dir = tempfile::tempdir().unwrap();
    let output = netwend(dir.path(), &["dns", "set", "bogus"]);
    assert_eq!(output.status.code(), Some(4));
    assert!(String::from_utf8_lossy(&output.stderr).contains("`bogus` isn't an IP address"));
    // Nothing was recorded to put back, so nothing was changed.
    assert!(!dir.path().join("data").exists());

    let output = netwend(dir.path(), &["dns", "encrypted", "install", "bogus"]);
    assert_eq!(output.status.code(), Some(4));
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown provider `bogus`"));
}

#[test]
fn warp_without_a_tunnel_tool_says_so() {
    let dir = tempfile::tempdir().unwrap();
    // `warp` and `warp status` are one command.
    let plain = netwend(dir.path(), &["warp"]);
    assert!(plain.status.success(), "{plain:?}");
    let plain = stdout(&plain);
    assert!(plain.contains("WARP app installed     no"), "{plain}");
    assert!(plain.contains("Netwend Tunnel         no"), "{plain}");
    assert!(plain.contains("Running                no"), "{plain}");
    assert_eq!(stdout(&netwend(dir.path(), &["warp", "status"])), plain);

    let register = netwend(dir.path(), &["warp", "register", "--accept-terms"]);
    assert_eq!(register.status.code(), Some(8));
}

/// A stand-in for usque: `register` writes the account file it is given,
/// as the real one does after asking Cloudflare, and logs how it was called.
#[cfg(unix)]
fn fake_usque(dir: &Path) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let script = dir.join("usque");
    let log = dir.join("usque.log");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\necho \"$@\" >> '{}'\n[ \"$3\" = register ] && echo '{{}}' > \"$2\"\nexit 0\n",
            log.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    script
}

#[cfg(unix)]
#[test]
fn registering_asks_for_the_terms_first_and_happens_once() {
    let dir = tempfile::tempdir().unwrap();
    let usque = fake_usque(dir.path());
    let run = |args: &[&str]| {
        command(dir.path())
            .env("NETWEND_USQUE", &usque)
            .args(args)
            .output()
            .unwrap()
    };
    let log = || fs::read_to_string(dir.path().join("usque.log")).unwrap_or_default();

    // Without agreeing to the terms, Cloudflare isn't asked.
    let asked = run(&["warp", "register"]);
    assert_eq!(asked.status.code(), Some(2));
    assert!(stdout(&asked).contains("--accept-terms"));
    assert_eq!(log(), "");
    let status = stdout(&run(&["warp"]));
    assert!(status.contains("Netwend Tunnel         yes"), "{status}");
    assert!(status.contains("Registered             no"), "{status}");
    assert!(
        status.contains("netwend warp register --accept-terms"),
        "{status}"
    );

    let registered = run(&["warp", "register", "--accept-terms"]);
    assert!(registered.status.success(), "{registered:?}");
    assert!(stdout(&registered).starts_with("Registered."));
    assert!(
        log().contains("register --accept-tos -n Netwend"),
        "{}",
        log()
    );
    assert!(stdout(&run(&["warp"])).contains("Registered             yes"));

    // A second time, nothing is asked again.
    let again = run(&["warp", "register", "--accept-terms"]);
    assert!(stdout(&again).contains("already registered"));
    assert_eq!(log().lines().count(), 1, "{}", log());
}

// On Unix only, as the next one.
#[cfg(unix)]
#[test]
fn a_stop_that_fails_leaves_the_route_on() {
    let dir = tempfile::tempdir().unwrap();
    let (mut running, proxy) = start_everything(dir.path());
    // A folder where a record belongs can't be removed as a file, so putting
    // the settings back fails, as after a canceled password dialog.
    let record = dir.path().join("data").join("own-tunnel.json");
    fs::create_dir(&record).unwrap();
    assert!(!netwend(dir.path(), &["stop"]).status.success());
    let status = stdout(&netwend(dir.path(), &["status"]));
    assert!(!status.contains("Engine:  stopped"), "{status}");
    assert!(proxy_answers(&proxy));

    fs::remove_dir(&record).unwrap();
    assert!(netwend(dir.path(), &["stop"]).status.success());
    assert!(running.wait().unwrap().success());
}

// On Unix only: With no record of proxy settings, nothing there asks a
// system tool for anything.
#[cfg(unix)]
#[test]
fn stop_cleans_up_a_tunnel_that_a_crash_left_behind() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    fs::create_dir_all(&data).unwrap();
    // The run record of the user's own way out, with no process in it.
    let record = data.join("own-tunnel.json");
    fs::write(&record, "{}").unwrap();

    let output = netwend(dir.path(), &["stop"]);
    assert!(output.status.success(), "{output:?}");
    let said = stdout(&output);
    assert!(said.contains("Netwend Tunnel has stopped."), "{said}");
    assert!(said.contains("Stopped. Connections are direct."), "{said}");
    assert!(!record.exists());
    // Nothing went differently than asked.
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");

    // With nothing left, a second stop says only that.
    let again = stdout(&netwend(dir.path(), &["stop"]));
    assert_eq!(again.trim(), "Stopped. Connections are direct.");
}

#[test]
fn a_start_leaves_no_mark_behind_once_its_state_is_saved() {
    let dir = tempfile::tempdir().unwrap();
    assert!(netwend(dir.path(), &["start"]).status.success());
    // The file stays; nobody holds it, so the next start doesn't wait.
    let second = netwend(dir.path(), &["start"]);
    assert!(second.status.success(), "{second:?}");
    assert!(netwend(dir.path(), &["stop"]).status.success());
}
