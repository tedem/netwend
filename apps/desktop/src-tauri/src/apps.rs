//! The apps a profile can carry: finding them on this computer and starting
//! them pointed at a proxy, so only they take the profile's route.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use netwend_core::process;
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
    /// Was open through a route that has gone, and has been started again
    /// with none.
    RestartedDirectly,
    /// Already open through the route: nothing to do.
    AlreadyRouted,
    /// Open without the route; starting it again would put it on the route.
    OpenElsewhere,
    /// No longer where the profile says.
    Missing,
    Failed,
}

/// The apps in the usual folders and the folders right inside them, such as
/// Utilities, sorted by name. On Windows, the programs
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
            .flat_map(|root| bundles_in(root, true))
            .map(|path| describe(&path))
            .collect()
    };
    // The same program can have several shortcuts: The first one stays.
    let mut seen = std::collections::HashSet::new();
    found.retain(|app| seen.insert(app.path.to_lowercase()));
    found.sort_by_key(|app| app.name.to_lowercase());
    found
}

/// Lists the Start menu's shortcuts, the user's and everyone's, with the
/// programs they open, as `[{"name":"Google Chrome","path":"C:\\...\\chrome.exe"}]`.
///
/// `args` is what the shortcut passes to its program: Several shortcuts can
/// open one program, and the one that passes nothing is the program itself.
const START_MENU: &str = r#"[Console]::OutputEncoding = [Text.Encoding]::UTF8
$shell = New-Object -ComObject WScript.Shell
$folders = @("$env:APPDATA\Microsoft\Windows\Start Menu\Programs", "$env:ProgramData\Microsoft\Windows\Start Menu\Programs")
$found = @(Get-ChildItem -Path $folders -Recurse -Filter *.lnk -ErrorAction SilentlyContinue | ForEach-Object {
  $shortcut = $shell.CreateShortcut($_.FullName)
  [pscustomobject]@{ name = $_.BaseName; path = $shortcut.TargetPath; args = $shortcut.Arguments }
})
ConvertTo-Json -Compress -InputObject $found"#;

/// The programs the Start menu opens.
fn start_menu_apps() -> Vec<InstalledApp> {
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    shortcut_apps(&printed(&mut process::powershell(START_MENU)), &windows)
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
/// `.exe`, without uninstallers, Windows's own tools in `windows`,
/// Squirrel's updater, which [`squirrel_apps`] finds the apps of, and the
/// launchers browsers make for installed websites (`chrome_proxy.exe`), which
/// would all show up as one program under a website's name. A shortcut that
/// passes its program nothing comes before those that do, so where several
/// open one program, the list names it after the plain one.
fn shortcut_apps(json: &str, windows: &str) -> Vec<(String, PathBuf)> {
    let windows = format!("{}\\", windows.trim_end_matches(['\\', '/']).to_lowercase());
    #[derive(serde::Deserialize)]
    struct Shortcut {
        name: String,
        path: Option<String>,
        #[serde(default)]
        args: Option<String>,
    }
    let mut shortcuts: Vec<Shortcut> = serde_json::from_str(json.trim()).unwrap_or_default();
    // A stable sort: Among equals the Start menu's order stays.
    shortcuts.sort_by_key(|shortcut| {
        let args = shortcut.args.as_deref().unwrap_or_default();
        !args.trim().is_empty()
    });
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
                && !file.ends_with("_proxy.exe")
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
    // The apps that come with macOS, such as Mail and Music.
    roots.push(PathBuf::from("/System/Applications"));
    roots
}

/// The app bundles in `folder`, and with `deeper` those in the folders
/// right inside it, such as Utilities. No further down: A bundle's own
/// folders hold helpers, not apps to offer.
fn bundles_in(folder: &Path, deeper: bool) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for path in entries.flatten().map(|entry| entry.path()) {
        if is_app_bundle(&path) {
            found.push(path);
        } else if deeper && path.is_dir() && path.extension().is_none() {
            found.extend(bundles_in(&path, false));
        }
    }
    found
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

/// The `app-<version>` folders in `folder`, each with its version.
fn versions(folder: &Path) -> Vec<(Vec<u64>, PathBuf)> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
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
        .collect()
}

/// The `app-<version>` folder in `folder` with the highest version.
fn newest_version(folder: &Path) -> Option<PathBuf> {
    versions(folder)
        .into_iter()
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, path)| path)
}

/// For an app inside a Squirrel version folder, `<Folder>\app-<version>\<Name>.exe`:
/// `<Folder>`, which holds every version.
fn squirrel_root(app: &Path) -> Option<&Path> {
    let version = app.parent()?;
    if !version.file_name()?.to_string_lossy().starts_with("app-") {
        return None;
    }
    let folder = version.parent()?;
    folder.join("Update.exe").is_file().then_some(folder)
}

/// For an app inside a Squirrel version folder, the same app in the newest
/// version folder. The updater removes old versions, so the path a profile
/// saved stops existing after an update.
fn newest_squirrel_copy(app: &Path) -> Option<PathBuf> {
    let copy = newest_version(squirrel_root(app)?)?.join(app.file_name()?);
    copy.is_file().then_some(copy)
}

/// For an app inside a Squirrel version folder: the same app in another
/// version folder that runs now, with its processes. `lines` are those of
/// every running process, as [`started_from`] takes them.
fn other_version(app: &Path, lines: &str) -> Option<(PathBuf, Vec<Process>)> {
    versions(squirrel_root(app)?)
        .into_iter()
        .filter_map(|(_, version)| Some(version.join(app.file_name()?)))
        .filter(|copy| copy != app)
        .find_map(|copy| {
            let own = started_from(lines, &copy.display().to_string().to_lowercase());
            (!own.is_empty()).then_some((copy, own))
        })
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

/// What an app reaches past the proxy: this computer itself, where another
/// program of the user's may listen. The proxy's own flag leaves it out by
/// itself.
const THIS_COMPUTER: &str = "localhost,127.0.0.1,::1";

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
    .map(|name| (*name, url))
    .chain(["NO_PROXY", "no_proxy"].map(|name| (name, THIS_COMPUTER)))
    .map(|(name, value)| (name.to_owned(), value.to_owned()))
    .collect()
}

/// Keeps voice and video of Chromium and Electron apps from going around the
/// proxy, over UDP, and showing this computer's address. The flag has had both
/// names; an app leaves out the one it doesn't know.
const NO_WAY_AROUND: [&str; 2] = [
    "--webrtc-ip-handling-policy=disable_non_proxied_udp",
    "--force-webrtc-ip-handling-policy=disable_non_proxied_udp",
];

/// How to start the app at `app` with its connections going to `url`. With
/// `hidden`, the route hides this computer's address, so nothing may go
/// around it.
pub fn command(app: &Path, url: &str, hidden: bool) -> Launch {
    let mut flags = vec![format!("--proxy-server={url}")];
    if hidden {
        flags.extend(NO_WAY_AROUND.map(str::to_owned));
    }
    if cfg!(target_os = "macos") {
        // `open` doesn't pass Netwend's environment on; `--env` does.
        let mut args = vec!["-a".to_owned(), app.display().to_string()];
        for (name, value) in proxy_env(url) {
            args.push("--env".into());
            args.push(format!("{name}={value}"));
        }
        args.push("--args".into());
        args.extend(flags);
        Launch {
            program: "/usr/bin/open".into(),
            args,
            env: Vec::new(),
        }
    } else {
        Launch {
            program: app.to_owned(),
            args: flags,
            env: proxy_env(url),
        }
    }
}

/// Prints each running process on Windows: its id, then its command line.
const RUNNING: &str = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; Get-CimInstance Win32_Process | ForEach-Object { '{0} {1}' -f $_.ProcessId, $_.CommandLine }";

/// Prints the id of each process on Windows that shows a window.
const WITH_WINDOW: &str =
    "Get-Process | Where-Object { $_.MainWindowHandle -ne 0 } | ForEach-Object { $_.Id }";

/// A running process: its id, and its command line.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Process {
    id: String,
    command: String,
}

/// What `ps` prints with these columns, or nothing.
fn ps(columns: &str) -> String {
    printed(process::command("ps").args(["-axo", columns]))
}

/// What a tool that answers at once prints, or nothing when it fails.
fn printed(command: &mut Command) -> String {
    process::run(command, process::TOOL_TIMEOUT)
        .map(|output| output.stdout_text())
        .unwrap_or_default()
}

/// Where apps keep their data on macOS, and Squirrel its updated copies.
fn support_folder() -> Option<PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    directories::BaseDirs::new().map(|dirs| dirs.data_dir().to_path_buf())
}

/// The running processes of the app at `app`.
fn processes(app: &Path) -> Vec<Process> {
    if cfg!(target_os = "macos") {
        let support = support_folder();
        // An app reached through a link, as Safari is, runs from where the
        // link leads, and a Squirrel copy is started by the app in
        // Applications, wherever that is: Both go by the bundle's name.
        let by_name = app.is_symlink()
            || support
                .as_deref()
                .is_some_and(|support| is_squirrel_copy(app, support));
        return processes_where(|program| runs_from(program, app, by_name, support.as_deref()));
    }
    let inside = app.display().to_string().to_lowercase();
    let lines = if cfg!(windows) {
        // `wmic` is gone from recent Windows; the command lines also show
        // whether an app was started with the proxy flag.
        printed(&mut process::powershell(RUNNING))
    } else {
        ps("pid=,command=")
    };
    started_from(&lines, &inside)
}

/// From lines of a process id and its command line: the processes whose
/// program is, or is inside, `inside`, given in lowercase.
fn started_from(lines: &str, inside: &str) -> Vec<Process> {
    lines
        .lines()
        .filter_map(id_and_rest)
        // Windows quotes a program path, and doesn't care about case.
        .filter(|(_, command)| {
            command
                .trim_start_matches('"')
                .to_lowercase()
                .starts_with(inside)
        })
        .map(|(id, command)| Process {
            id: id.to_owned(),
            command: command.to_owned(),
        })
        .collect()
}

/// On macOS: the processes whose program `wanted` accepts. By the program
/// alone, which `comm` gives whole: where a command line's program ends and
/// its arguments begin can't be told.
fn processes_where(wanted: impl Fn(&str) -> bool) -> Vec<Process> {
    let ids = ids_where(&ps("pid=,comm="), wanted);
    if ids.is_empty() {
        return Vec::new();
    }
    commands_of(&ps("pid=,command="), &ids)
}

/// Whether the process whose program is `program` belongs to the app at
/// `app`. It does when it runs from inside that bundle. Two copies of one
/// app in different folders are different apps, so the name alone doesn't
/// count, except where the path can't: with `by_name`, for a copy macOS
/// made for one launch, and for the copy of itself that an app updated by
/// Squirrel, such as Discord, runs from its data folder in `support`.
fn runs_from(program: &str, app: &Path, by_name: bool, support: Option<&Path>) -> bool {
    if program.starts_with(&format!("{}/Contents/MacOS/", app.display())) {
        return true;
    }
    let Some(bundle) = app.file_name() else {
        return false;
    };
    if !program.contains(&format!("/{}/Contents/MacOS/", bundle.to_string_lossy())) {
        return false;
    }
    by_name
        || program.contains("/AppTranslocation/")
        || support.is_some_and(|support| squirrel_copy(program, app, support).is_some())
}

/// The folder Squirrel keeps the updated copies of the app at `app` in: the
/// bundle's name in lowercase without spaces, inside `support`.
fn squirrel_folder(app: &Path, support: &Path) -> Option<PathBuf> {
    let stem = app.file_stem()?.to_string_lossy();
    Some(support.join(stem.to_lowercase().replace(' ', "")))
}

/// Whether `app` is itself a copy Squirrel made: `<support>/<name>/app-<version>/<Name>.app`.
fn is_squirrel_copy(app: &Path, support: &Path) -> bool {
    let version = app.parent();
    version.is_some_and(|version| {
        version
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with("app-"))
            && squirrel_folder(app, support).as_deref() == version.parent()
    })
}

/// For a process whose program is `program`: the updated copy of the app
/// at `app` that it runs from, if it runs from one.
fn squirrel_copy(program: &str, app: &Path, support: &Path) -> Option<PathBuf> {
    let versions = format!("{}/app-", squirrel_folder(app, support)?.display());
    let bundle = format!("/{}", app.file_name()?.to_string_lossy());
    let rest = program.strip_prefix(&versions)?;
    let end = rest.find(&format!("{bundle}/Contents/MacOS/"))?;
    // One folder between: the version's.
    if rest[..end].contains('/') {
        return None;
    }
    Some(PathBuf::from(format!("{versions}{}{bundle}", &rest[..end])))
}

/// The updated copy of the app at `app` that runs now, if one does. The
/// copies can't be listed (see [`newest_copy`]), but a running one shows
/// where it is.
fn running_copy(app: &Path, support: &Path) -> Option<PathBuf> {
    let programs = ps("pid=,comm=");
    programs
        .lines()
        .filter_map(id_and_rest)
        .find_map(|(_, program)| squirrel_copy(program, app, support))
}

/// A line of `ps -o pid=,...` as the process id and the rest.
fn id_and_rest(line: &str) -> Option<(&str, &str)> {
    let (id, rest) = line.trim_start().split_once(char::is_whitespace)?;
    Some((id, rest.trim()))
}

/// From `ps -axo pid=,comm=`: the ids of the processes whose program
/// `wanted` accepts.
fn ids_where(programs: &str, wanted: impl Fn(&str) -> bool) -> Vec<String> {
    programs
        .lines()
        .filter_map(id_and_rest)
        .filter(|(_, program)| wanted(program))
        .map(|(id, _)| id.to_owned())
        .collect()
}

/// From `ps -axo pid=,command=`: the processes `ids`.
fn commands_of(commands: &str, ids: &[String]) -> Vec<Process> {
    commands
        .lines()
        .filter_map(id_and_rest)
        .filter(|(id, _)| ids.iter().any(|wanted| wanted == id))
        .map(|(id, command)| Process {
            id: id.to_owned(),
            command: command.to_owned(),
        })
        .collect()
}

/// Whether a process from the app at `app` is running. A running app only
/// comes forward when started again, without taking the proxy.
pub fn running(app: &Path) -> bool {
    !processes(app).is_empty()
}

/// Whether the app at `app` runs with its connections going to `url`.
fn routed(app: &Path, url: &str) -> bool {
    carry_flag(&processes(app), url)
}

/// Whether one of `processes` was started with its connections going to
/// `url`.
fn carry_flag(processes: &[Process], url: &str) -> bool {
    let flag = format!("--proxy-server={url}");
    let mut commands = processes.iter().map(|process| &process.command);
    commands.any(|command| command.split(' ').any(|word| word == flag))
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

/// Opens the app at `app`, on `page` when given. One that is open comes
/// forward as it is.
pub fn open(app: &Path, page: Option<&str>) -> Result<(), String> {
    spawn(&direct_to(app, page))
}

/// How to start the app at `app` with no proxy, on `page` when given.
fn direct_to(app: &Path, page: Option<&str>) -> Launch {
    let mut launch = direct(app);
    launch.args.extend(page.map(str::to_owned));
    launch
}

/// Quits the app at `path` if it still runs pointed at `url`, a proxy that
/// has gone, and opens it again: through the proxy at `now`, or with none.
/// An app that no longer runs that way is left alone.
pub fn restart(
    name: &str,
    path: &Path,
    url: &str,
    now: Option<&str>,
    hidden: bool,
) -> Option<Launched> {
    let start = copy_to_start(path);
    if !routed(&start, url) {
        return None;
    }
    if let Some(now) = now {
        return Some(launch(name, path, now, true, hidden));
    }
    let restarted = quit(&start).and_then(|()| spawn(&direct(&start)));
    Some(Launched {
        name: name.to_owned(),
        ok: restarted.is_ok(),
        outcome: if restarted.is_ok() {
            Outcome::RestartedDirectly
        } else {
            Outcome::Failed
        },
        message: restarted.err().unwrap_or_default(),
    })
}

/// What is reported when an app stays open.
const NOT_QUIT: &str = "it didn't quit";

/// How long an app gets to quit before it is reported as still open.
const QUIT_WAIT: Duration = Duration::from_secs(15);

/// How long an app on Windows gets before Netwend looks whether it may be
/// ended without asking.
const ASKED_WAIT: Duration = Duration::from_secs(5);

/// Asks the app at `app` to quit, as its Quit command would, and waits
/// until it has. On Windows, asking closes the window, and some apps, such
/// as Discord, go on running without one: Those are then ended.
fn quit(app: &Path) -> Result<(), String> {
    let status = if cfg!(target_os = "macos") {
        let name = app.file_stem().unwrap_or_default().to_string_lossy();
        let script = format!("quit app \"{}\"", name.replace('"', ""));
        process::command("osascript").args(["-e", &script]).status()
    } else {
        // By process, not by the program's file name: Another program of
        // the same name, such as a second copy of a browser, stays open.
        let ids: Vec<String> = processes(app)
            .into_iter()
            .map(|process| process.id)
            .collect();
        if ids.is_empty() {
            return Ok(());
        }
        if cfg!(windows) {
            // Without `/F` this asks, as closing the window does.
            let asked = ids.iter().flat_map(|id| ["/PID", id.as_str()]);
            process::command(process::system_tool("taskkill.exe"))
                .args(asked)
                .status()
        } else {
            process::command("kill").arg("-TERM").args(&ids).status()
        }
    };
    status.map_err(|error| error.to_string())?;
    let started = Instant::now();
    while running(app) {
        if cfg!(windows) && started.elapsed() > ASKED_WAIT && may_be_ended(app, shows_window(app)) {
            return end(app);
        }
        if started.elapsed() > QUIT_WAIT {
            return Err(NOT_QUIT.into());
        }
        thread::sleep(Duration::from_millis(250));
    }
    Ok(())
}

/// Whether the app at `app` on Windows still shows a window.
fn shows_window(app: &Path) -> bool {
    let listed = printed(&mut process::powershell(WITH_WINDOW));
    any_listed(&listed, &processes(app))
}

/// Whether one of `processes` is among the ids `listed`, one on each line.
/// An empty list is one that couldn't be read, since something always shows
/// a window: It counts as a yes, so that no app is ended by mistake.
fn any_listed(listed: &str, processes: &[Process]) -> bool {
    let ids: Vec<&str> = listed.split_whitespace().collect();
    ids.is_empty()
        || processes
            .iter()
            .any(|process| ids.contains(&process.id.as_str()))
}

/// Whether the app at `app`, asked to quit and still running, may be ended
/// without asking. An app that shows a window may be waiting for an answer
/// about unsaved work, so it's left alone. Discord has no such work.
fn may_be_ended(app: &Path, shows_window: bool) -> bool {
    let discord = app
        .file_stem()
        .is_some_and(|name| name.to_string_lossy().to_lowercase().starts_with("discord"));
    discord || !shows_window
}

/// How long an ended app gets to be gone.
const END_WAIT: Duration = Duration::from_secs(5);

/// Ends the app at `app` on Windows without asking it, and waits until it
/// has gone.
fn end(app: &Path) -> Result<(), String> {
    let ids: Vec<String> = processes(app)
        .into_iter()
        .flat_map(|process| ["/PID".to_owned(), process.id])
        .collect();
    if !ids.is_empty() {
        process::command(process::system_tool("taskkill.exe"))
            .arg("/F")
            .args(ids)
            .status()
            .map_err(|error| error.to_string())?;
    }
    let started = Instant::now();
    while running(app) {
        if started.elapsed() > END_WAIT {
            return Err(NOT_QUIT.into());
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
    let Some(support) = support_folder() else {
        return app.to_owned();
    };
    newest_copy(app, &support)
        // Further ahead than is looked for, or of a version numbered some
        // other way: The copy that runs shows where it is.
        .or_else(|| {
            if updates_itself(app) {
                running_copy(app, &support)
            } else {
                None
            }
        })
        .unwrap_or_else(|| app.to_owned())
}

/// Whether the macOS app at `app` updates through Squirrel, and so may run
/// from a copy in its data folder.
fn updates_itself(app: &Path) -> bool {
    app.join("Contents/Frameworks/Squirrel.framework").is_dir()
}

/// How long, and how often, a started app is watched for handing over to an
/// updated copy of itself.
const HANDOVER_WAIT: Duration = Duration::from_secs(60);
const HANDOVER_EVERY: Duration = Duration::from_secs(1);

/// The same on Windows. The app downloads its update first, which takes a
/// while on a slow route. Listing the processes takes PowerShell, so it's
/// done less often.
const WINDOWS_HANDOVER_WAIT: Duration = Duration::from_secs(10 * 60);
const WINDOWS_HANDOVER_EVERY: Duration = Duration::from_secs(5);

/// Watches the app at `app`, just started through `url`, for a while. An app
/// that updates through Squirrel checks for updates and then starts the
/// newest copy of itself, without the proxy it was given. This is where that
/// copy shows: It is then started again through `url`, as long as the route
/// still runs. Returns at once; the watching happens out of the way.
fn follow_handover(app: PathBuf, url: String, hidden: bool) {
    let (wait, every) = if cfg!(windows) {
        (WINDOWS_HANDOVER_WAIT, WINDOWS_HANDOVER_EVERY)
    } else {
        (HANDOVER_WAIT, HANDOVER_EVERY)
    };
    thread::spawn(move || {
        let started = Instant::now();
        while started.elapsed() < wait {
            thread::sleep(every);
            // After the first minute, only an update that has been installed
            // since is worth listing the processes for.
            if cfg!(windows)
                && started.elapsed() > HANDOVER_WAIT
                && newest_squirrel_copy(&app).is_none_or(|newest| newest == app)
            {
                continue;
            }
            let Some((copy, own)) = handed_over(&app) else {
                continue;
            };
            if !carry_flag(&own, &url) && listens(&url) {
                let _ = quit(&copy).and_then(|()| spawn(&command(&copy, &url, hidden)));
            }
            return;
        }
    });
}

/// The copy that the app at `app` has handed over to, with its processes,
/// once it runs.
fn handed_over(app: &Path) -> Option<(PathBuf, Vec<Process>)> {
    if cfg!(windows) {
        return other_version(app, &printed(&mut process::powershell(RUNNING)));
    }
    let copy = running_copy(app, &support_folder()?)?;
    // The copy's own processes only: The app it was started from may still
    // be there, with the proxy.
    let inside = format!("{}/Contents/MacOS/", copy.display());
    let own = processes_where(|program| program.starts_with(&inside));
    Some((copy, own))
}

/// Whether the proxy at `url` still takes connections.
fn listens(url: &str) -> bool {
    let address = url.rsplit("://").next().unwrap_or(url);
    address.parse().is_ok_and(|address| {
        std::net::TcpStream::connect_timeout(&address, Duration::from_millis(300)).is_ok()
    })
}

/// How many versions past the installed one are looked for.
const NEWER_VERSIONS: u64 = 200;

/// The newest `app-<version>/<Name>.app` in the app's data folder under
/// `support`. The folder is the bundle's name in lowercase without spaces:
/// `discord` for Discord, `discordptb` for Discord PTB.
///
/// macOS doesn't let one app list another's data folder without asking,
/// but opening a path it names is allowed. So the copies are looked up by
/// name, from the version in the app's own `Info.plist` upward: The updater
/// only ever adds newer ones.
fn newest_copy(app: &Path, support: &Path) -> Option<PathBuf> {
    let bundle = app.file_name()?;
    let folder = squirrel_folder(app, support)?;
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

/// Starts the app at `path` through `url`. One already open through `url` is
/// left as it is; one open some other way is started again when `restart` is
/// set, else reported.
pub fn launch(name: &str, path: &Path, url: &str, restart: bool, hidden: bool) -> Launched {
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
        // On Windows, the newest copy may update itself too. Another version
        // that runs already was opened by hand, and isn't Netwend's to quit.
        let may_hand_over = if cfg!(windows) {
            squirrel_root(&start).is_some() && handed_over(&start).is_none()
        } else {
            // Started from where it is installed, for want of a known copy.
            start == path && updates_itself(path)
        };
        let opened = quit_if(again, &start).and_then(|()| spawn(&command(&start, url, hidden)));
        if opened.is_ok() && may_hand_over {
            follow_handover(start, url.to_owned(), hidden);
        }
        match opened {
            Ok(()) if again => (Outcome::Restarted, String::new()),
            Ok(()) => (Outcome::Opened, String::new()),
            Err(error) => (Outcome::Failed, error),
        }
    };
    Launched {
        name: name.to_owned(),
        ok: matches!(
            outcome,
            Outcome::Opened | Outcome::Restarted | Outcome::AlreadyRouted
        ),
        outcome,
        message,
    }
}

fn quit_if(open: bool, app: &Path) -> Result<(), String> {
    if open { quit(app) } else { Ok(()) }
}

/// What `open` says when macOS still lists an app that has just ended, and so
/// tries to bring it forward instead of starting it ("no such process").
const STILL_LISTED: &str = "error -600";

/// What is reported when macOS doesn't take such an app off its list.
const NOT_CLOSED: &str = "macOS hasn't finished closing it. Try again in a moment";

/// How long macOS gets for that. Most often, it takes a fraction of a second.
const CLOSING_WAIT: Duration = Duration::from_secs(5);

/// Starts `launch`, on macOS again while the app is still being closed there.
fn spawn(launch: &Launch) -> Result<(), String> {
    spawn_within(launch, CLOSING_WAIT)
}

fn spawn_within(launch: &Launch, wait: Duration) -> Result<(), String> {
    let started = Instant::now();
    loop {
        match spawn_once(launch) {
            Err(said) if cfg!(target_os = "macos") && said.contains(STILL_LISTED) => {
                if started.elapsed() >= wait {
                    return Err(NOT_CLOSED.into());
                }
                thread::sleep(Duration::from_millis(250));
            }
            ended => return ended,
        }
    }
}

/// Starts `launch`. On macOS that is `open`, which ends as soon as it has
/// handed the app to the system: Its answer is waited for, so an app that
/// couldn't be opened is reported, and no finished process is left behind.
/// Elsewhere the program is the app itself, which keeps running.
fn spawn_once(launch: &Launch) -> Result<(), String> {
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
        "macOS couldn't open it".into()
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
            false,
        );
        let all = format!("{} {:?}", launch.args.join(" "), launch.env);
        assert!(all.contains("--proxy-server=socks5://127.0.0.1:40000"));
        assert!(all.contains("ALL_PROXY"));
        assert!(all.contains("localhost,127.0.0.1,::1"));
        if cfg!(target_os = "macos") {
            assert_eq!(launch.args[..2], ["-a", "/Applications/Discord.app"]);
            assert_eq!(
                launch.args.last().unwrap(),
                "--proxy-server=socks5://127.0.0.1:40000"
            );
        }
    }

    #[test]
    fn only_a_route_that_hides_the_address_stops_voice_outside_it() {
        let app = Path::new("/Applications/Discord.app");
        let url = "http://127.0.0.1:9";
        let holds = |launch: &Launch| launch.args.iter().any(|arg| arg.contains("webrtc"));
        assert!(holds(&command(app, url, true)));
        assert!(!holds(&command(app, url, false)));
    }

    #[test]
    fn an_app_starts_again_with_no_proxy() {
        let launch = direct(Path::new("/Applications/Discord.app"));
        assert!(launch.env.is_empty());
        assert!(!launch.args.iter().any(|arg| arg.contains("proxy")));
        if cfg!(target_os = "macos") {
            assert_eq!(launch.args, ["-a", "/Applications/Discord.app"]);
        }
        // An app that doesn't run through the proxy isn't touched.
        let gone = Path::new("/nonexistent/Nowhere.app");
        assert!(restart("Nowhere", gone, "http://127.0.0.1:9", None, false).is_none());
    }

    #[test]
    fn a_page_is_the_last_thing_an_app_is_started_with() {
        let app = Path::new("/Applications/Google Chrome.app");
        let page = "chrome://settings/clearBrowserData";
        assert_eq!(direct_to(app, Some(page)).args.last().unwrap(), page);
        assert_eq!(direct_to(app, None).args, direct(app).args);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_app_macos_cannot_open_is_an_error() {
        let error = spawn(&direct(Path::new("/nonexistent/Nowhere.app"))).unwrap_err();
        assert!(!error.is_empty());
    }

    /// Acts as `open` for an app that macOS still lists the first `times`.
    #[cfg(target_os = "macos")]
    fn still_listed(dir: &Path, times: u32) -> Launch {
        let tries = dir.join("tries");
        let script = format!(
            "echo >> '{0}'; [ $(wc -l < '{0}') -gt {times} ] && exit 0; \
             echo '_LSOpenURLsWithCompletionHandler() failed with error -600.' >&2; exit 1",
            tries.display()
        );
        Launch {
            program: "/bin/sh".into(),
            args: vec!["-c".into(), script],
            env: Vec::new(),
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_app_that_has_just_quit_is_opened_once_macos_lets_go_of_it() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(spawn(&still_listed(dir.path(), 2)), Ok(()));

        // One that macOS never lets go of is reported in plain words.
        let dir = tempfile::tempdir().unwrap();
        let stuck = spawn_within(&still_listed(dir.path(), 9), Duration::ZERO);
        assert_eq!(stuck, Err(NOT_CLOSED.into()));
    }

    // The paths of macOS, which Windows would join with `\`.
    #[cfg(unix)]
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
        let app = Path::new("/Applications/Foo - Bar.app");
        let ids = ids_where(programs, |program| runs_from(program, app, false, None));
        assert_eq!(ids, ["501"]);
        let found = commands_of(commands, &ids);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "501");
        assert!(carry_flag(&found, "http://127.0.0.1:9"));
        assert!(!carry_flag(&found, "http://127.0.0.1:90"));
        // A copy that runs from the app's own data folder.
        let support = Path::new("/Users/me/Library/Application Support");
        let discord = Path::new("/Applications/Discord.app");
        assert_eq!(
            ids_where(programs, |program| runs_from(
                program,
                discord,
                false,
                Some(support)
            )),
            ["1504"]
        );
        let nowhere = Path::new("/Applications/Nowhere.app");
        assert!(ids_where(programs, |program| runs_from(program, nowhere, true, None)).is_empty());
    }

    #[test]
    fn two_copies_of_one_app_are_told_apart_when_they_run() {
        let system = "/Applications/Browser.app/Contents/MacOS/Browser";
        let own = "/Users/me/Applications/Browser.app/Contents/MacOS/Browser";
        let first = Path::new("/Applications/Browser.app");
        let second = Path::new("/Users/me/Applications/Browser.app");
        assert!(runs_from(system, first, false, None));
        assert!(!runs_from(system, second, false, None));
        assert!(runs_from(own, second, false, None));
        // "/Applications/Browser.app" is also the end of the second's path.
        assert!(!runs_from(own, first, false, None));

        // An app behind a link runs from somewhere else, as Safari does.
        let linked = "/System/Cryptexes/App/System/Applications/Safari.app/Contents/MacOS/Safari";
        let safari = Path::new("/Applications/Safari.app");
        assert!(!runs_from(linked, safari, false, None));
        assert!(runs_from(linked, safari, true, None));
        // So does one macOS copied for a single launch.
        let copied =
            "/private/var/folders/x/T/AppTranslocation/9A/d/Browser.app/Contents/MacOS/Browser";
        assert!(runs_from(copied, first, false, None));
    }

    // The paths of macOS, which Windows would join with `\`.
    #[cfg(unix)]
    #[test]
    fn a_running_updated_copy_shows_where_it_is() {
        let support = Path::new("/Users/me/Library/Application Support");
        let app = Path::new("/Applications/Discord PTB.app");
        let program = "/Users/me/Library/Application Support/discordptb/app-1.2.3/Discord PTB.app/Contents/MacOS/Discord PTB";
        let copy = support.join("discordptb/app-1.2.3/Discord PTB.app");
        assert_eq!(squirrel_copy(program, app, support), Some(copy.clone()));
        assert!(is_squirrel_copy(&copy, support));
        assert!(!is_squirrel_copy(app, support));
        // Its helpers run from inside the copy, and aren't the copy.
        let helper = "/Users/me/Library/Application Support/discordptb/app-1.2.3/Discord PTB.app/Contents/Frameworks/Discord PTB Helper.app/Contents/MacOS/Discord PTB Helper";
        assert_eq!(squirrel_copy(helper, app, support), None);
        // Another app's copy, and the app itself.
        let other = "/Users/me/Library/Application Support/discord/app-1.2.3/Discord.app/Contents/MacOS/Discord";
        assert_eq!(squirrel_copy(other, app, support), None);
        let installed = "/Applications/Discord PTB.app/Contents/MacOS/Discord PTB";
        assert_eq!(squirrel_copy(installed, app, support), None);
        // The copy is told from the app that started it by the path alone.
        assert!(runs_from(installed, &copy, true, Some(support)));
        assert!(!installed.starts_with(&format!("{}/Contents/MacOS/", copy.display())));
    }

    #[test]
    fn processes_elsewhere_are_found_by_their_program_with_their_ids() {
        // Windows: an id, then the command line, quoted or not.
        let lines = "\
4 \r
812 \"C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe\" --proxy-server=http://127.0.0.1:9\r
900 C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe --type=renderer\r
977 \"C:\\Program Files\\Google\\Chrome Beta\\Application\\chrome.exe\"\r
";
        let found = started_from(
            lines,
            &r"C:\Program Files\Google\Chrome\Application\chrome.exe".to_lowercase(),
        );
        let ids: Vec<_> = found.iter().map(|process| process.id.as_str()).collect();
        // Not the beta, which has the same file name.
        assert_eq!(ids, ["812", "900"]);
        assert!(carry_flag(&found, "http://127.0.0.1:9"));
    }

    #[test]
    fn a_proxy_that_is_gone_does_not_listen() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        assert!(listens(&format!("http://{address}")));
        assert!(listens(&format!("socks5://{address}")));
        assert!(!listens("http://not an address"));
    }

    #[test]
    fn apps_are_found_one_folder_down_and_no_further() {
        let dir = tempfile::tempdir().unwrap();
        for app in [
            "Top.app",
            "Utilities/Tool.app",
            "Utilities/More/Deep.app",
            "Top.app/Contents/Helpers/Helper.app",
        ] {
            fs::create_dir_all(dir.path().join(app).join("Contents")).unwrap();
        }
        let mut found: Vec<_> = bundles_in(dir.path(), true)
            .into_iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        found.sort();
        assert_eq!(found, ["Tool.app", "Top.app"]);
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
        // A folder without the updater isn't an app Squirrel installed.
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

        // Several shortcuts to one program: The plain one names it. A
        // browser's launcher for installed websites isn't offered at all.
        let json = r#"[
            {"name":"Work profile","path":"C:\\Apps\\browser.exe","args":"--profile=Work"},
            {"name":"Browser","path":"C:\\Apps\\browser.exe","args":""},
            {"name":"Some website","path":"C:\\Program Files\\Google\\Chrome\\Application\\chrome_proxy.exe","args":"--app-id=abc"}
        ]"#;
        let names: Vec<_> = shortcut_apps(json, r"C:\Windows")
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(names, ["Browser", "Work profile"]);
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
    fn a_squirrel_app_that_updated_itself_is_found_without_the_proxy() {
        let local = tempfile::tempdir().unwrap();
        squirrel(local.path(), "Discord", &["1.0.9175", "1.0.9176"]);
        // Joined part by part, for the separator of the system, as in the
        // path of a running program.
        let copy = |version: &str| {
            let folder = local.path().join("Discord");
            folder.join(format!("app-{version}")).join("Discord.exe")
        };
        let (started, updated) = (copy("1.0.9175"), copy("1.0.9176"));
        let url = "http://127.0.0.1:9";
        let line =
            |id: u32, app: &Path, flags: &str| format!("{id} \"{}\"{flags}\r\n", app.display());

        // Before the update, only the copy Netwend started runs.
        let before = line(10, &started, &format!(" --proxy-server={url}"));
        assert_eq!(other_version(&started, &before), None);

        // The new version runs, started by the old one without the proxy.
        let after = before.clone() + &line(20, &updated, "") + "30 C:\\Windows\\explorer.exe\r\n";
        let (found, own) = other_version(&started, &after).unwrap();
        assert_eq!(found, updated);
        let ids: Vec<_> = own.iter().map(|process| process.id.as_str()).collect();
        assert_eq!(ids, ["20"]);
        assert!(!carry_flag(&own, url));

        // Started again by Netwend, it has the proxy.
        let again = line(40, &updated, &format!(" --proxy-server={url}"));
        let (_, own) = other_version(&started, &again).unwrap();
        assert!(carry_flag(&own, url));

        // An app that Squirrel didn't install has no other versions.
        let tool = local.path().join("Tools/tool.exe");
        assert_eq!(other_version(&tool, &after), None);
    }

    #[test]
    fn an_app_that_stays_without_a_window_may_be_ended() {
        let discord = Path::new("/Apps/Discord/app-1.0.9275/Discord.exe");
        let browser = Path::new("/Apps/Chrome/chrome.exe");
        // Discord keeps running in the tray, and has nothing unsaved.
        assert!(may_be_ended(discord, false));
        assert!(may_be_ended(discord, true));
        // Any other app may be asking about unsaved work in its window.
        assert!(may_be_ended(browser, false));
        assert!(!may_be_ended(browser, true));
    }

    #[test]
    fn a_window_is_looked_for_by_the_ids_of_the_app() {
        let app = |ids: &[&str]| -> Vec<Process> {
            let process = |id: &&str| Process {
                id: (*id).to_owned(),
                command: String::new(),
            };
            ids.iter().map(process).collect()
        };
        assert!(any_listed("412\r\n16220\r\n", &app(&["9", "16220"])));
        assert!(!any_listed("412\r\n162200\r\n", &app(&["9", "16220"])));
        // A list that couldn't be read doesn't say that there is no window.
        assert!(any_listed("", &app(&["16220"])));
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
        let gone = Path::new("/nonexistent/Gone.app");
        let url = "http://127.0.0.1:1";
        let launched = launch("Gone", gone, url, true, false);
        assert!(!launched.ok);
        assert_eq!(launched.outcome, Outcome::Missing);
    }
}
