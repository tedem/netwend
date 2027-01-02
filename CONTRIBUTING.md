# Contributing

The [shared contributing rules](https://github.com/tedem/.github/blob/main/CONTRIBUTING.md) hold here: signing, commit messages, writing style, types, branches, pull requests, and releases. This file adds only what Netwend needs.

## Setup

You need [Rust](https://rustup.rs) (stable, 1.92 or newer), [Node.js](https://nodejs.org) 22.22.1 or newer, and on Windows the Microsoft C++ Build Tools and WebView2, as [Tauri's prerequisites](https://v2.tauri.app/start/prerequisites/) list. Netwend Tunnel and WireGuard also need [Go](https://go.dev) and Git.

```bash
npm install
npm --prefix apps/desktop install
npm run prepare
scripts/build-usque.sh      # Netwend Tunnel's client; optional
scripts/build-arti.sh       # Tor; optional
scripts/build-wireproxy.sh  # WireGuard, macOS only; optional
```

Run the desktop app with live reload:

```bash
cd apps/desktop && npx tauri dev
```

`.npmrc` turns off the install scripts of npm, so `npm run prepare` sets up the Git hooks. They run [Solo](https://github.com/tedem/solo) with the settings in `solo.config.js`:

- **pre-commit:** looks for secrets, conflict markers, invisible characters, debug leftovers, whitespace errors, clashing file names, files over 5 MB, a lock file that doesn't fit, a made-up author's address, and a branch name of another form. It also checks the writing style of the lines a commit adds to Markdown and text files, except the licenses of the bundled clients. Then it formats the staged Rust files with rustfmt, and checks the TypeScript when a UI file is staged.
- **commit-msg:** checks the message.
- **pre-push:** stops a push that rewrites `main`, looks once more for secrets, conflict markers, and made-up authors' addresses, checks the names of new branches, looks for merges, unfinished or unsigned commits, and refused messages, checks a version tag, then runs the checks of what changed: `npm run check:ui` when the app or a crate changed, `npm run check:rust` when Rust code changed, and neither for documentation alone. What passed for a commit doesn't run again for it.

`.solo/pre-commit` and `.solo/pre-push` add the Rust tools to the `PATH` first, for Git clients that don't have them there.

`.github/workflows/ci.yml` runs the same checks on macOS and Windows. On Linux, it checks the engine and the `netwend` command only. It runs only when it's started by hand, before each [release](#releases).

- `npm run check`: runs the UI build and its tests (`check:ui`), then rustfmt, Clippy, and the Rust tests (`check:rust`), and changes no tracked file.
- `npm run fix`: formats the Rust code.

### The bundled clients

`scripts/build-usque.sh` builds [usque](https://github.com/Diniboy1123/usque) from the commit it pins into `apps/desktop/src-tauri/binaries/`, where Tauri bundles it next to the app. Without it, the desktop build puts an empty stand-in there, and the app runs without Netwend Tunnel.

- **Another usque:** To try one with the CLI, point `NETWEND_USQUE` at it.
- **A computer that has the WARP app:** To try Netwend Tunnel there, set `NETWEND_WARP=builtin` (for example, `NETWEND_WARP=builtin npx tauri dev`). Netwend then acts as if the WARP app weren't installed.
- **A newer usque:** Change `COMMIT` in the script, and check that `licenses/usque.txt` still matches its license.

`scripts/build-arti.sh` does the same for [Arti](https://gitlab.torproject.org/tpo/core/arti), the Tor Project's client, with Rust in place of Go. It takes a few minutes.

- **Another Arti:** To try one, point `NETWEND_ARTI` at it.
- **The real network:** The ignored test `tunnel::tests::tor_end_to_end` connects to Tor and asks the Tor Project whether the request came from there.
- **A newer Arti:** Change `COMMIT`, check `licenses/arti.txt`, as for usque, and read its release notes for changed settings. Keep it current: Its updates close security holes.

`scripts/build-wireproxy.sh` does the same for [wireproxy](https://github.com/windtf/wireproxy), which connects to the user's own WireGuard server. Only the macOS app carries it: `tauri.macos.conf.json` adds it to the bundle, and the release builds it for macOS only.

- **Another wireproxy:** To try one, point `NETWEND_WIREPROXY` at it.
- **A test server that can't reach the internet:** Netwend checks a new way out with one connection to `www.cloudflare.com:443`, and `NETWEND_TUNNEL_PROBE=host:port` sends it elsewhere.
- **A real tunnel:** With two wireproxy processes, one acting as the server with a `[TCPServerTunnel]` to a website, the ignored test `tunnel::tests::wireguard_end_to_end` runs a real WireGuard tunnel. Its comment lists what it needs.
- **A newer wireproxy:** Change `COMMIT`, and check `licenses/wireproxy.txt`, as for usque.

### The app icon

The icon has two sources in `apps/desktop/src-tauri/icons/`, because the two systems ask for different things:

- **`Netwend.icon`:** the macOS icon in layers, edited in Icon Composer, which comes with Xcode. macOS 26 and newer draws the shape, the light, and the shadows itself, so the layers are plain, square, and without effects.
- **`icon-windows.svg`:** the mark alone on a clear background, for Windows. Its colors keep a contrast of 3:1 on a light and a dark taskbar.

After changing either, build the files made from them, on a Mac with Xcode 26 or newer:

```bash
swift scripts/build-icons.swift
```

## Project structure

```text
.github/
  assets/            The social preview, the logo, and the screenshots
  workflows/         The checks before a release, and the release build for macOS and Windows
apps/desktop/        Desktop app
  src/               React and TypeScript UI; translations in `src/locales/`
  src-tauri/         Tauri shell: commands, tray, settings, release check
  test/              Tests of the UI and its translations
crates/
  netwend-cli/       The `netwend` command-line client
  netwend-core/      Shared engine: profiles, proxy, WARP, DNS, measurements, diagnostics
docs/                The guide that `README.md` links to: installing, connecting, measuring, the CLI, building
scripts/             Builds usque, Netwend Tunnel's client, Arti, for Tor, and wireproxy, for WireGuard;
                     builds the icon files; writes the list of updates for a release
solo.config.js       The checks of commits and pushes
```

The CLI and the desktop app read the same config and state files, in `~/Library/Application Support/Netwend` on macOS, and in `%APPDATA%\Netwend` (config) and `%LOCALAPPDATA%\Netwend` (state) on Windows.

## Code

- **Rust:** edition 2024. Clippy runs with `-D warnings`, and `unsafe` code isn't allowed.
- **Platforms:** Code that differs by system goes behind `cfg!(target_os = "macos")` or `cfg!(windows)`, and both branches are kept compiling. Before you push, check the Windows side with `cargo clippy --target x86_64-pc-windows-msvc -p netwend-core -p netwend-cli`, or on a Windows computer.
- **System changes:** Netwend changes a system setting (DNS servers, proxy settings, WARP's mode) only when someone asks, and always keeps what it needs to put it back.
- **UI text:** Every string people see goes through `t()`, with the English text as the key, and gets its Turkish in `apps/desktop/src/locales/tr/`.

## Commit messages

Solo checks them with its `strict` style. `solo.config.js` tells `type-fits-files` where this project keeps its files. To check a message before committing, name the files of the commit:

```bash
echo "fix: keep router ping on Wi-Fi" | COMMIT_FILES="crates/netwend-core/src/netinfo.rs" npx --no solo commit-msg
```

A verb or a name the rules don't know is added in `solo.config.js` (`subject-starts-with-verb` or `names-spelled-by-makers`, `add`) in the commit that first needs it.

### Choosing the type

The shared rules decide. Here, "whoever uses the project" is a person who runs the desktop app or the `netwend` command:

- **The app's code** is `crates/*/src/`, `apps/desktop/src/`, and `apps/desktop/src-tauri/src/`. A commit that changes it is never a `chore`.
- **Settings and translations** (`settings.rs` and `apps/desktop/src/locales/`) take the type of their effect: A new setting or a default changed on purpose is `feat`, and a wrong default or phrase is `fix`.
- **What is breaking:** a change people have to act on beyond installing the new version, such as a removed or renamed setting, a removed feature or CLI command, or a setting they have to choose again.
- **How the app is built** (Cargo, npm, Vite, `tauri.conf.json`) is `build`, and `.github/workflows/` is `ci`.
- **The social preview and tools that only check the code** (`.github/assets/`, `solo.config.js`, `.solo/`) are `chore`.

`Cargo.toml` and `tauri.conf.json` hold the version, so `solo.config.js` counts them as files of the release. A `feat` or `fix` that changes `tauri.conf.json` (a window setting, the content security policy) also changes another file of the app, as almost every change does.

Rust tests live next to the code (`#[cfg(test)] mod tests`). A commit that changes only such tests is `test`, as it is for files under `crates/*/tests/`. Solo sees only the files, so it also accepts `test` for a change to the app's Rust code: Look at the lines to choose the type.

## Releases

Before the release commit, push the work that goes into the release, and run the checks on all three systems:

```bash
gh workflow run ci.yml --ref main
gh run list --workflow ci.yml --limit 1   # the run's number and result
```

Go on only when they pass on the last commit of `main`.

The release commit changes only these files:

- `Cargo.toml` and `Cargo.lock`: the workspace `version`
- `apps/desktop/src-tauri/tauri.conf.json`: `version`
- `package.json` and `package-lock.json`, here and in `apps/desktop/`: `version`
- `CHANGELOG.md`: the notes of the version with its date

`npx solo release` shows the next version, the tag message, and the notes. Read the notes over before using them: A subject is written for whoever reads the code.

### Publishing

After the push, the owner makes the release by hand, so that it shows who made it: a draft on `main`, named after the tag. Its notes are the version's section of `CHANGELOG.md` without the heading.

```bash
gh release create v0.6.0 --draft --verify-tag --target main --title v0.6.0 --notes-file dist/release-notes-0.6.0.md
```

Then start `.github/workflows/release.yml` on the tag. It builds the macOS app (Apple silicon and Intel), the Windows installers, and the `netwend` command. A second job, which alone has the update key, signs the update files and attaches everything to that draft. Without the draft, it stops with an error.

```bash
gh workflow run release.yml --ref v0.6.0
```

When it's done, read its log for errors and warnings, and check the downloads. `latest.json` must name the new version: The app updates itself from that file, which `scripts/update-manifest.sh` writes. `SHA256SUMS` lists the checksum of each file.

Keep the MSI: A version installed from it updates only from the next MSI.

Then publish the draft:

```bash
gh release edit v0.6.0 --draft=false --latest
```

The log of the run isn't kept once the release is out and nothing is wrong with it. Delete the run, so that the **Actions** page holds only runs still worth reading.

```bash
gh run list --workflow release.yml --limit 1   # the run's number
gh run delete <number>
```

The desktop app compares its own version with the latest published release and updates itself from the `latest.json` of that release, so a release is offered only once it's published.

### Update key

The app installs an update only if it was signed with Netwend's key. The public half is `plugins.updater.pubkey` in `tauri.conf.json`. The private half and its password are the repository secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, used only by `release.yml`. Keep a copy of both outside GitHub: Without them, installed versions can't be updated, and everyone has to download the next one by hand.

Only `release.yml` signs, in a job that builds nothing, so `npm run tauri build` needs no key.
