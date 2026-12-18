//! The apps a profile can carry: finding them on this computer and starting
//! them pointed at a proxy, so only they take the profile's route.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;

/// An app the user can add to a profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledApp {
    pub name: String,
    pub path: String,
    /// Built on Chromium or Electron, so it takes the proxy flag Netwend
    /// starts it with. Other apps may ignore it.
    pub proxy_aware: bool,
}

/// What happened when Netwend started one app.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Launched {
    pub name: String,
    pub ok: bool,
    pub outcome: Outcome,
    /// The error, for `Failed`.
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    /// Started through the route.
    Opened,
    /// Was open and has been started again through the route.
    Restarted,
    /// Already open through the route: nothing to do.
    AlreadyRouted,
    /// Open without the route; starting it again would put it on the route.
    OpenElsewhere,
    /// No longer where the profile says.
    Missing,
    Failed,
}

/// The apps in the usual folders, sorted by name. On Windows, the programs
/// in the Start menu, and the apps that install themselves for the user
/// through Squirrel, Discord among them.
pub fn installed() -> Vec<InstalledApp> {
    let mut found: Vec<InstalledApp> = if cfg!(windows) {
        let mut apps: Vec<InstalledApp> = std::env::var_os("LOCALAPPDATA")
            .map(|local| squirrel_apps(Path::new(&local)))
            .unwrap_or_default()
            .iter()
            .map(|path| describe(path))
            .collect();
        apps.extend(start_menu_apps());
        apps
    } else {
        roots()
            .iter()
            .filter_map(|root| fs::read_dir(root).ok())
            .flat_map(|entries| entries.flatten())
            .map(|entry| entry.path())
            .filter(|path| is_app_bundle(path))
            .map(|path| describe(&path))
            .collect()
    };
    // The same program can have several shortcuts: the first one stays.
    let mut seen = std::collections::HashSet::new();
    found.retain(|app| seen.insert(app.path.to_lowercase()));
    found.sort_by_key(|app| app.name.to_lowercase());
    found
}

/// Lists the Start menu's shortcuts, the user's and everyone's, with the
/// programs they open, as `[{"name":"Google Chrome","path":"C:\\...\\chrome.exe"}]`.
const START_MENU: &str = r#"[Console]::OutputEncoding = [Text.Encoding]::UTF8
$shell = New-Object -ComObject WScript.Shell
$folders = @("$env:APPDATA\Microsoft\Windows\Start Menu\Programs", "$env:ProgramData\Microsoft\Windows\Start Menu\Programs")
$found = @(Get-ChildItem -Path $folders -Recurse -Filter *.lnk -ErrorAction SilentlyContinue | ForEach-Object {
  [pscustomobject]@{ name = $_.BaseName; path = $shell.CreateShortcut($_.FullName).TargetPath }
})
ConvertTo-Json -Compress -InputObject $found"#;

/// The programs the Start menu opens.
fn start_menu_apps() -> Vec<InstalledApp> {
    let mut command = netwend_core::process::command("powershell");
    command.args(["-NoProfile", "-NonInteractive", "-Command", START_MENU]);
    let Ok(output) = command.output() else {
        return Vec::new();
    };
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    shortcut_apps(&String::from_utf8_lossy(&output.stdout), &windows)
        .into_iter()
        // A Squirrel app's folder: `squirrel_apps` finds its newest copy.
        .filter(|(_, path)| {
            path.parent()
                .is_some_and(|folder| !folder.join("Update.exe").is_file())
        })
        .filter(|(_, path)| path.is_file())
        .map(|(name, path)| InstalledApp {
            proxy_aware: proxy_aware(&path),
            path: path.display().to_string(),
            name,
        })
        .collect()
}

/// The programs in [`START_MENU`]'s list worth offering: shortcuts to an
/// `.exe`, without uninstallers, Windows' own tools in `windows`, and
/// Squirrel's updater, which [`squirrel_apps`] finds the apps of.
fn shortcut_apps(json: &str, windows: &str) -> Vec<(String, PathBuf)> {
    let windows = format!("{}\\", windows.trim_end_matches(['\\', '/']).to_lowercase());
    #[derive(serde::Deserialize)]
    struct Shortcut {
        name: String,
        path: Option<String>,
    }
    let shortcuts: Vec<Shortcut> = serde_json::from_str(json.trim()).unwrap_or_default();
    shortcuts
        .into_iter()
        .filter_map(|shortcut| {
            let path = shortcut.path?;
            // By hand rather than with `Path`, so the tests read Windows
            // paths the same way on every system.
            let file = path.rsplit(['\\', '/']).next()?.to_lowercase();
            let name = shortcut.name.to_lowercase();
            let wanted = file.ends_with(".exe")
                && !path.to_lowercase().starts_with(&windows)
                && file != "update.exe"
                && !file.starts_with("unins")
                && !["uninstall", "kaldır"]
                    .iter()
                    .any(|word| name.contains(word));
            wanted.then(|| (shortcut.name, PathBuf::from(path)))
        })
        .collect()
}

fn roots() -> Vec<PathBuf> {
    if !cfg!(target_os = "macos") {
        return Vec::new();
    }
    let mut roots = vec![PathBuf::from("/Applications")];
    roots.extend(std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Applications")));
    roots
}

fn is_app_bundle(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "app") && path.join("Contents").is_dir()
}

/// The Squirrel apps in `local` (`%LOCALAPPDATA%` on Windows). Each keeps
/// `Update.exe` in its folder and every version it installed in
/// `app-<version>`, with the app as `<Folder>.exe`: `Discord\app-1.0.9175\Discord.exe`.
/// The newest version's is the one found.
fn squirrel_apps(local: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(local) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|folder| folder.join("Update.exe").is_file())
        .filter_map(|folder| {
            let name = folder.file_name()?.to_string_lossy().into_owned();
            let app = newest_version(&folder)?.join(format!("{name}.exe"));
            app.is_file().then_some(app)
        })
        .collect()
}

/// The `app-<version>` folder in `folder` with the highest version.
fn newest_version(folder: &Path) -> Option<PathBuf> {
    fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .filter_map(|path| {
            let name = path.file_name()?.to_string_lossy().into_owned();
            let version: Vec<u64> = name
                .strip_prefix("app-")?
                .split('.')
                .map(|part| part.parse().ok())
                .collect::<Option<_>>()?;
            Some((version, path))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, path)| path)
}

/// For an app inside a Squirrel version folder, `<Folder>\app-<version>\<Name>.exe`,
/// the same app in the newest version folder. The updater removes old
/// versions, so the path a profile saved stops existing after an update.
fn newest_squirrel_copy(app: &Path) -> Option<PathBuf> {
    let version = app.parent()?;
    if !version.file_name()?.to_string_lossy().starts_with("app-") {
        return None;
    }
    let folder = version.parent()?;
    if !folder.join("Update.exe").is_file() {
        return None;
    }
    let copy = newest_version(folder)?.join(app.file_name()?);
    copy.is_file().then_some(copy)
}

/// Name and kind of the app at `path`.
pub fn describe(path: &Path) -> InstalledApp {
    InstalledApp {
        name: path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string()),
        path: path.display().to_string(),
        proxy_aware: proxy_aware(path),
    }
}

/// Electron and Chromium apps ship a framework with one of these words in
/// its name, and all of them read `--proxy-server`. Some, such as Discord,
/// keep Electron elsewhere and ship only its updater, Squirrel, here.
fn proxy_aware(app: &Path) -> bool {
    // Squirrel installs Electron apps only.
    if app
        .parent()
        .and_then(Path::parent)
        .is_some_and(|folder| folder.join("Update.exe").is_file())
    {
        return true;
    }
    // On Windows, Chromium and Electron leave these beside the program.
    if app
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    {
        let folder = app.parent().unwrap_or(app);
        return [
            "v8_context_snapshot.bin",
            "resources.pak",
            "chrome_proxy.exe",
            "msedge_proxy.exe",
            "chrome_elf.dll",
        ]
        .iter()
        .any(|file| folder.join(file).is_file());
    }
    let Ok(frameworks) = fs::read_dir(app.join("Contents/Frameworks")) else {
        return false;
    };
    frameworks.flatten().any(|entry| {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        name.ends_with(".framework")
            && [
                "electron", "chromium", "chrome", "edge", "brave", "squirrel",
            ]
            .iter()
            .any(|word| name.contains(word))
    })
}

/// How the proxy is given to an app: Netwend's and the built-in WARP's speak
/// HTTP, the WARP app's SOCKS5.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scheme {
    Http,
    Socks5,
}

impl Scheme {
    pub fn url(self, address: &str) -> String {
        match self {
            Scheme::Http => format!("http://{address}"),
            Scheme::Socks5 => format!("socks5://{address}"),
        }
    }
}

/// A program and its arguments, kept apart from running it so it can be tested.
#[derive(Debug, PartialEq, Eq)]
pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

/// The variables apps and their updaters read, on top of the flag.
fn proxy_env(url: &str) -> Vec<(String, String)> {
    [
        "HTTPS_PROXY",
        "HTTP_PROXY",
        "ALL_PROXY",
        "https_proxy",
        "http_proxy",
        "all_proxy",
    ]
    .iter()
    .map(|name| ((*name).to_owned(), url.to_owned()))
    .collect()
}

/// How to start the app at `app` with its connections going to `url`.
pub fn command(app: &Path, url: &str) -> Launch {
    let flag = format!("--proxy-server={url}");
    if cfg!(target_os = "macos") {
        // `open` does not pass Netwend's environment on; `--env` does.
        let mut args = vec!["-a".to_owned(), app.display().to_string()];
        for (name, value) in proxy_env(url) {
            args.push("--env".into());
            args.push(format!("{name}={value}"));
        }
        args.extend(["--args".into(), flag]);
        Launch {
            program: "/usr/bin/open".into(),
            args,
            env: Vec::new(),
        }
    } else {
        Launch {
            program: app.to_owned(),
            args: vec![flag],
            env: proxy_env(url),
        }
    }
}

/// The command lines of the running processes of the app at `app`.
fn processes(app: &Path) -> Vec<String> {
    let ps = |columns: &str| {
        netwend_core::process::command("ps")
            .args(["-axo", columns])
            .output()
            .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
            .unwrap_or_default()
    };
    if cfg!(target_os = "macos") {
        // Matched by bundle name, not full path: Discord, for one, runs a
        // copy of itself from its own data folder.
        let name = app.file_name().unwrap_or_default().to_string_lossy();
        let inside = format!("/{name}/Contents/MacOS/");
        // By the program alone, which `comm` gives whole: where a command
        // line's program ends and its arguments begin cannot be told.
        let ids = ids_inside(&ps("pid=,comm="), &inside);
        if ids.is_empty() {
            return Vec::new();
        }
        return commands_of(&ps("pid=,command="), &ids);
    }
    let inside = app.display().to_string().to_lowercase();
    let lines = if cfg!(windows) {
        // `wmic` is gone from recent Windows; the command lines also show
        // whether an app was started with the proxy flag.
        let mut command = netwend_core::process::command("powershell");
        command.args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "[Console]::OutputEncoding = [Text.Encoding]::UTF8; Get-CimInstance Win32_Process | ForEach-Object { $_.CommandLine }",
        ]);
        command
            .output()
            .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
            .unwrap_or_default()
    } else {
        ps("command=")
    };
    lines
        .lines()
        .map(str::trim)
        // Windows quotes a program path, and does not care about case.
        .filter(|line| {
            line.trim_start_matches('"')
                .to_lowercase()
                .starts_with(&inside)
        })
        .map(str::to_owned)
        .collect()
}

/// A line of `ps -o pid=,...` as the process id and the rest.
fn id_and_rest(line: &str) -> Option<(&str, &str)> {
    let (id, rest) = line.trim_start().split_once(char::is_whitespace)?;
    Some((id, rest.trim()))
}

/// From `ps -axo pid=,comm=`: the ids of the processes whose program has
/// `inside` in its path.
fn ids_inside(programs: &str, inside: &str) -> Vec<String> {
    programs
        .lines()
        .filter_map(id_and_rest)
        .filter(|(_, program)| program.contains(inside))
        .map(|(id, _)| id.to_owned())
        .collect()
}

/// From `ps -axo pid=,command=`: the command lines of the processes `ids`.
fn commands_of(commands: &str, ids: &[String]) -> Vec<String> {
    commands
        .lines()
        .filter_map(id_and_rest)
        .filter(|(id, _)| ids.iter().any(|wanted| wanted == id))
        .map(|(_, command)| command.to_owned())
        .collect()
}

/// Whether a process from the app at `app` is running. A running app only
/// comes forward when started again, without taking the proxy.
pub fn running(app: &Path) -> bool {
    !processes(app).is_empty()
}

/// Whether the app at `app` runs with its connections going to `url`.
fn routed(app: &Path, url: &str) -> bool {
    let flag = format!("--proxy-server={url}");
    processes(app)
        .iter()
        .any(|line| line.split(' ').any(|word| word == flag))
}

/// Whether the app at `app`, or the copy of it that runs, has its
/// connections going to `url`.
pub fn on_route(app: &Path, url: &str) -> bool {
    routed(&copy_to_start(app), url)
}

/// How to start the app at `app` with no proxy.
fn direct(app: &Path) -> Launch {
    if cfg!(target_os = "macos") {
        Launch {
            program: "/usr/bin/open".into(),
            args: vec!["-a".to_owned(), app.display().to_string()],
            env: Vec::new(),
        }
    } else {
        Launch {
            program: app.to_owned(),
            args: Vec::new(),
            env: Vec::new(),
        }
    }
}

/// Quits each app that still runs pointed at its `url`, a proxy that has
/// gone, and opens it again with no proxy, so it connects again. An app that
/// no longer runs that way is left out.
pub fn restart_direct(apps: &[(String, PathBuf, String)]) -> Vec<Launched> {
    apps.iter()
        .filter_map(|(name, path, url)| {
            let start = copy_to_start(path);
            if !routed(&start, url) {
                return None;
            }
            let restarted = quit(&start).and_then(|()| spawn(&direct(&start)));
            Some(Launched {
                name: name.clone(),
                ok: restarted.is_ok(),
                outcome: if restarted.is_ok() {
                    Outcome::Restarted
                } else {
                    Outcome::Failed
                },
                message: restarted.err().unwrap_or_default(),
            })
        })
        .collect()
}

/// How long an app gets to quit before it is reported as still open.
const QUIT_WAIT: Duration = Duration::from_secs(15);

/// Asks the app at `app` to quit, as its Quit command would, and waits
/// until it has.
fn quit(app: &Path) -> Result<(), String> {
    let status = if cfg!(target_os = "macos") {
        let name = app.file_stem().unwrap_or_default().to_string_lossy();
        let script = format!("quit app \"{}\"", name.replace('"', ""));
        netwend_core::process::command("osascript")
            .args(["-e", &script])
            .status()
    } else {
        let file = app.file_name().unwrap_or_default().to_string_lossy();
        netwend_core::process::command("taskkill")
            .args(["/IM", &file])
            .status()
    };
    status.map_err(|error| error.to_string())?;
    let started = Instant::now();
    while running(app) {
        if started.elapsed() > QUIT_WAIT {
            return Err("it did not quit".into());
        }
        thread::sleep(Duration::from_millis(250));
    }
    Ok(())
}

/// The copy of the app at `app` to start. Discord, and other apps that update
/// through Squirrel, copy each new version to `app-<version>` in their own
/// data folder, and the app in Applications starts that copy again after
/// checking for updates, without the proxy it was given. Starting the newest
/// copy directly keeps the proxy. Any other app starts as it is.
pub fn copy_to_start(app: &Path) -> PathBuf {
    if cfg!(windows) {
        return newest_squirrel_copy(app).unwrap_or_else(|| app.to_owned());
    }
    let support = if cfg!(target_os = "macos") {
        directories::BaseDirs::new().map(|dirs| dirs.data_dir().to_path_buf())
    } else {
        None
    };
    support
        .and_then(|support| newest_copy(app, &support))
        .unwrap_or_else(|| app.to_owned())
}

/// How many versions past the installed one are looked for.
const NEWER_VERSIONS: u64 = 200;

/// The newest `app-<version>/<Name>.app` in the app's data folder under
/// `support`. The folder is the bundle's name in lowercase without spaces:
/// `discord` for Discord, `discordptb` for Discord PTB.
///
/// macOS does not let one app list another's data folder without asking,
/// but opening a path it names is allowed. So the copies are looked up by
/// name, from the version in the app's own `Info.plist` upward: the updater
/// only ever adds newer ones.
fn newest_copy(app: &Path, support: &Path) -> Option<PathBuf> {
    let bundle = app.file_name()?;
    let stem = app
        .file_stem()?
        .to_string_lossy()
        .to_lowercase()
        .replace(' ', "");
    let folder = support.join(stem);
    let version = installed_version(app)?;
    let (last, front) = version.split_last()?;
    let front: Vec<String> = front.iter().map(u64::to_string).collect();
    (*last..=last + NEWER_VERSIONS)
        .rev()
        .map(|patch| {
            let name = front
                .iter()
                .cloned()
                .chain([patch.to_string()])
                .collect::<Vec<_>>()
                .join(".");
            folder.join(format!("app-{name}")).join(bundle)
        })
        .find(|copy| copy.join("Contents/MacOS").is_dir())
}

/// The app's version from its `Info.plist`, such as `[0, 0, 427]`.
fn installed_version(app: &Path) -> Option<Vec<u64>> {
    let info = plist::Value::from_file(app.join("Contents/Info.plist")).ok()?;
    info.as_dictionary()?
        .get("CFBundleShortVersionString")?
        .as_string()?
        .split('.')
        .map(|part| part.parse().ok())
        .collect()
}

/// Starts each app through `url`. One already open through `url` is left as
/// it is; one open some other way is started again when `restart` is set,
/// else reported.
pub fn launch_all(apps: &[(String, PathBuf)], url: &str, restart: bool) -> Vec<Launched> {
    apps.iter()
        .map(|(name, path)| {
            // The copy that runs: an updated one may sit elsewhere.
            let start = copy_to_start(path);
            let (outcome, message) = if !start.exists() {
                (Outcome::Missing, String::new())
            } else if routed(&start, url) {
                (Outcome::AlreadyRouted, String::new())
            } else if running(&start) && !restart {
                (Outcome::OpenElsewhere, String::new())
            } else {
                let again = running(&start);
                match quit_if(again, &start).and_then(|()| spawn(&command(&start, url))) {
                    Ok(()) if again => (Outcome::Restarted, String::new()),
                    Ok(()) => (Outcome::Opened, String::new()),
                    Err(error) => (Outcome::Failed, error),
                }
            };
            Launched {
                name: name.clone(),
                ok: matches!(
                    outcome,
                    Outcome::Opened | Outcome::Restarted | Outcome::AlreadyRouted
                ),
                outcome,
                message,
            }
        })
        .collect()
}

fn quit_if(open: bool, app: &Path) -> Result<(), String> {
    if open { quit(app) } else { Ok(()) }
}

/// Starts `launch`. On macOS that is `open`, which ends as soon as it has
/// handed the app to the system: its answer is waited for, so an app that
/// could not be opened is reported, and no finished process is left behind.
/// Elsewhere the program is the app itself, which keeps running.
fn spawn(launch: &Launch) -> Result<(), String> {
    let mut command = Command::new(&launch.program);
    command
        .args(&launch.args)
        .envs(launch.env.iter().map(|(name, value)| (name, value)));
    if !cfg!(target_os = "macos") {
        return command.spawn().map(drop).map_err(|error| error.to_string());
    }
    let output = command
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    Err(if said.is_empty() {
        "macOS could not open it".into()
    } else {
        said
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_gets_the_proxy_as_flag_and_environment() {
        let launch = command(
            Path::new("/Applications/Discord.app"),
            "socks5://127.0.0.1:40000",
        );
        let all = format!("{} {:?}", launch.args.join(" "), launch.env);
        assert!(all.contains("--proxy-server=socks5://127.0.0.1:40000"));
        assert!(all.contains("ALL_PROXY"));
        if cfg!(target_os = "macos") {
            assert_eq!(launch.args[..2], ["-a", "/Applications/Discord.app"]);
            assert_eq!(
                launch.args.last().unwrap(),
                "--proxy-server=socks5://127.0.0.1:40000"
            );
        }
    }

    #[test]
    fn an_app_starts_again_with_no_proxy() {
        let launch = direct(Path::new("/Applications/Discord.app"));
        assert!(launch.env.is_empty());
        assert!(!launch.args.iter().any(|arg| arg.contains("proxy")));
        if cfg!(target_os = "macos") {
            assert_eq!(launch.args, ["-a", "/Applications/Discord.app"]);
        }
        // An app that does not run through the proxy is not touched.
        let gone = (
            "Nowhere".to_owned(),
            PathBuf::from("/nonexistent/Nowhere.app"),
            "http://127.0.0.1:9".to_owned(),
        );
        assert!(restart_direct(&[gone]).is_empty());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_app_macos_cannot_open_is_an_error() {
        let error = spawn(&direct(Path::new("/nonexistent/Nowhere.app"))).unwrap_err();
        assert!(!error.is_empty());
    }

    #[test]
    fn processes_are_matched_by_program_not_by_arguments() {
        let programs = "\
  501 /Applications/Foo - Bar.app/Contents/MacOS/Foo - Bar
  502 /Applications/Foo - Bar.app/Contents/Frameworks/Foo Helper.app/Contents/MacOS/Foo Helper
  503 /Applications/Viewer.app/Contents/MacOS/Viewer
 1504 /Users/me/Library/Application Support/discord/app-0.0.9/Discord.app/Contents/MacOS/Discord
";
        let commands = "\
  501 /Applications/Foo - Bar.app/Contents/MacOS/Foo - Bar --proxy-server=http://127.0.0.1:9
  502 /Applications/Foo - Bar.app/Contents/Frameworks/Foo Helper.app/Contents/MacOS/Foo Helper --type=gpu
  503 /Applications/Viewer.app/Contents/MacOS/Viewer /Applications/Foo - Bar.app/Contents/MacOS/notes.txt
 1504 /Users/me/Library/Application Support/discord/app-0.0.9/Discord.app/Contents/MacOS/Discord
";
        // A name with " -" in it; not its helper, nor an app that only
        // names it in an argument.
        let ids = ids_inside(programs, "/Foo - Bar.app/Contents/MacOS/");
        assert_eq!(ids, ["501"]);
        assert_eq!(
            commands_of(commands, &ids),
            [
                "/Applications/Foo - Bar.app/Contents/MacOS/Foo - Bar --proxy-server=http://127.0.0.1:9"
            ]
        );
        // A copy that runs from the app's own data folder.
        assert_eq!(
            ids_inside(programs, "/Discord.app/Contents/MacOS/"),
            ["1504"]
        );
        assert!(ids_inside(programs, "/Nowhere.app/Contents/MacOS/").is_empty());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_running_app_is_found_and_a_missing_one_is_not() {
        // The login window runs whenever someone is logged in.
        assert!(running(Path::new(
            "/System/Library/CoreServices/loginwindow.app"
        )));
        assert!(!running(Path::new("/Applications/Nowhere At All.app")));
    }

    /// An app bundle at `path` whose `Info.plist` says `version`.
    fn bundle(path: &Path, version: &str) {
        fs::create_dir_all(path.join("Contents/MacOS")).unwrap();
        fs::write(
            path.join("Contents/Info.plist"),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>CFBundleShortVersionString</key><string>{version}</string></dict></plist>"#
            ),
        )
        .unwrap();
    }

    #[test]
    fn the_newest_updated_copy_is_started() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("Discord PTB.app");
        bundle(&app, "0.0.9");
        let folder = dir.path().join("discordptb");
        for version in ["app-0.0.8", "app-0.0.9", "app-0.0.12"] {
            fs::create_dir_all(folder.join(version).join("Discord PTB.app/Contents/MacOS"))
                .unwrap();
        }
        // Half-written by an update: no executable yet.
        fs::create_dir_all(folder.join("app-0.0.13/Discord PTB.app")).unwrap();
        assert_eq!(
            newest_copy(&app, dir.path()),
            Some(folder.join("app-0.0.12/Discord PTB.app"))
        );
    }

    #[test]
    fn an_app_without_updated_copies_starts_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let notes = dir.path().join("Notes.app");
        bundle(&notes, "4.11");
        fs::create_dir_all(dir.path().join("notes")).unwrap();
        assert_eq!(newest_copy(&notes, dir.path()), None);
        // No Info.plist to read a version from.
        assert_eq!(
            newest_copy(Path::new("/nonexistent/Slack.app"), dir.path()),
            None
        );
    }

    /// A Squirrel app folder in `local`, with `versions` installed.
    fn squirrel(local: &Path, name: &str, versions: &[&str]) {
        let folder = local.join(name);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("Update.exe"), "").unwrap();
        for version in versions {
            let dir = folder.join(format!("app-{version}"));
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join(format!("{name}.exe")), "").unwrap();
        }
    }

    #[test]
    fn squirrel_apps_are_found_at_their_newest_version() {
        let local = tempfile::tempdir().unwrap();
        squirrel(
            local.path(),
            "Discord",
            &["1.0.9174", "1.0.10000", "1.0.9175"],
        );
        // A folder without the updater is not an app Squirrel installed.
        fs::create_dir_all(local.path().join("Temp/app-1.0.0")).unwrap();
        let found = squirrel_apps(local.path());
        assert_eq!(
            found,
            [local.path().join("Discord/app-1.0.10000/Discord.exe")]
        );
        assert_eq!(describe(&found[0]).name, "Discord");
        assert!(describe(&found[0]).proxy_aware);
    }

    #[test]
    fn start_menu_shortcuts_offer_programs_only() {
        let json = r#"[
            {"name":"Google Chrome","path":"C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"},
            {"name":"Discord","path":"C:\\Users\\a\\AppData\\Local\\Discord\\Update.exe"},
            {"name":"Uninstall Steam","path":"C:\\Program Files\\Steam\\uninstall.exe"},
            {"name":"Notepad++ Kaldır","path":"C:\\Program Files\\Notepad++\\notepad++.exe"},
            {"name":"Read me","path":"C:\\Program Files\\Tool\\readme.txt"},
            {"name":"Task Manager","path":"C:\\Windows\\system32\\taskmgr.exe"},
            {"name":"Settings","path":null}
        ]"#;
        let found = shortcut_apps(json, r"C:\Windows");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, "Google Chrome");
        assert!(found[0].1.to_string_lossy().ends_with("chrome.exe"));
        assert!(shortcut_apps("not json", r"C:\Windows").is_empty());
    }

    #[test]
    fn an_electron_program_on_windows_takes_the_proxy_flag() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("Slack.exe");
        fs::write(&app, "").unwrap();
        assert!(!proxy_aware(&app));
        fs::write(dir.path().join("v8_context_snapshot.bin"), "").unwrap();
        assert!(proxy_aware(&app));
    }

    #[test]
    fn a_squirrel_app_saved_before_an_update_starts_its_newest_copy() {
        let local = tempfile::tempdir().unwrap();
        squirrel(local.path(), "Discord", &["1.0.9175"]);
        let saved = local.path().join("Discord/app-1.0.9174/Discord.exe");
        assert_eq!(
            newest_squirrel_copy(&saved),
            Some(local.path().join("Discord/app-1.0.9175/Discord.exe"))
        );
        let elsewhere = local.path().join("Tools/tool.exe");
        assert_eq!(newest_squirrel_copy(&elsewhere), None);
    }

    #[test]
    fn schemes() {
        assert_eq!(Scheme::Http.url("127.0.0.1:8480"), "http://127.0.0.1:8480");
        assert_eq!(
            Scheme::Socks5.url("127.0.0.1:40000"),
            "socks5://127.0.0.1:40000"
        );
    }

    #[test]
    fn tells_electron_apps_apart() {
        let dir = tempfile::tempdir().unwrap();
        let electron = dir.path().join("Chat.app");
        fs::create_dir_all(electron.join("Contents/Frameworks/Electron Framework.framework"))
            .unwrap();
        let discord = dir.path().join("Discord.app");
        fs::create_dir_all(discord.join("Contents/Frameworks/Squirrel.framework")).unwrap();
        assert!(describe(&discord).proxy_aware);
        let native = dir.path().join("Notes.app");
        fs::create_dir_all(native.join("Contents/MacOS")).unwrap();

        assert!(describe(&electron).proxy_aware);
        assert_eq!(describe(&electron).name, "Chat");
        assert!(!describe(&native).proxy_aware);
        assert!(is_app_bundle(&native));
        assert!(!is_app_bundle(dir.path()));
    }

    #[test]
    fn a_missing_app_is_reported_not_started() {
        let launched = launch_all(
            &[("Gone".into(), PathBuf::from("/nonexistent/Gone.app"))],
            "http://127.0.0.1:1",
            true,
        );
        assert!(!launched[0].ok);
        assert_eq!(launched[0].outcome, Outcome::Missing);
    }
}
