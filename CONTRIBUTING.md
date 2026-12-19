# Contributing

## Commit messages

Commits follow [Conventional Commits](https://www.conventionalcommits.org/). [Limon](https://github.com/tedem/limon) checks most of the rules below on every commit, as `limon.config.js` sets them: the form of the message, and these:

- **The type fits the files:** a `docs` commit changes only Markdown or comments, a `chore` neither the app's code nor its tests, and so on, as [Choosing the type](#choosing-the-type) says. A commit that fails this is either the wrong type or two changes to split.
- **The subject starts with a verb:** from Limon's list. A verb missing there is added in `limon.config.js` (`subject-starts-with-verb`, `add`) in the same commit.
- **Names keep their spelling,** from Limon's list and the project's own names in `limon.config.js`.
- **Code is in backticks:** file names, commands, calls, static members, variables and flags.
- **No commit hashes or "sync with", "upstream", "cherry-pick".**
- **No articles** and **American English**, as below.

Some rules stay with whoever writes the message: which of `feat`, `fix`, `refactor` and `perf` fits, whether `style` is formatting only, whether code Limon does not spot (hooks, classes, settings, values) is in backticks, whether a body says something the diff cannot, and whether the rest of the subject reads well.

It reads the staged files. To check a message before staging, name the files of the commit:

```bash
echo "fix: keep router ping on Wi-Fi" | COMMIT_FILES="crates/netwend-core/src/netinfo.rs" npx limon commit-msg
```

To check a commit already made, such as a message rewritten in history, name the commit; its own files and diffs are read:

```bash
git log -1 --format=%B 1545596 | COMMIT_REF=1545596 npx limon commit-msg
```

```text
type: subject

Optional body: why the change was made, wrapped at 72 characters.

Optional-Footer: value
```

- **Header:** at most 50 characters. Most commits are the header alone.
- **Subject:** imperative mood ("add", not "added"), lowercase, no trailing period.
- **Names keep their spelling:** products and tools are written the way their makers write them, even mid-subject (Netwend, Rust, Tauri, WARP, macOS, but npm).
- **Say what changed, not where it came from:** a change taken from upstream (another project's code) is described as this project's own change, without commit hashes or "sync with …" (`fix: keep WARP mode after restart`).
- **No articles:** leave out _a_, _an_ and _the_ ("fix: skip loopback in route trace").
- **American English:** _color_, _center_, _behavior_, _gray_, _license_, _organize_, _canceled_, never _colour_, _centre_, _behaviour_, _grey_, _licence_, _organise_ or _cancelled_ ("fix: keep tray behavior on close"). The same goes for the body.
- **Code in backticks:** anything written exactly as it is typed or read in code (``fix: read `warp-cli` path on Windows``):
  - file names, extensions, folders and paths: `tray.rs`, `.mobileconfig`, `crates/netwend-core/src/`
  - Tauri commands and events: `set_settings`, `close-requested`
  - crate and package names: `netwend-core`, `tauri-plugin-autostart`, `@tedem/limon`
  - commands and scripts: `npm run check`, `cargo clippy`, `netwend diagnose route`
  - functions, methods, types and modules: `network_info()`, `SettingsStore`, `Language::resolve`
  - variables, constants and settings: `GRAIN_STRENGTH`, `grainStrength`, `onClose`
  - flags and options: `--hidden`, `--no-verify`
  - literal values, HTTP methods and status codes: `true`, `null`, `POST`, `404`
  - CSS classes and variables: `.theme-dark`, `--grain`
  - error messages copied from a log or the terminal
- **Not in backticks:** names of products, services and companies (Netwend, Tauri, Cloudflare WARP, and npm as a tool, but `npm install` as a command), version numbers (v3) and URLs.
- **No scope:** `feat: …`, never `feat(dns): …`; the type and subject say enough for a project this size.
- **Breaking changes:** `!` after the type (`feat!: …`), a `BREAKING CHANGE:` footer, or both.

### Body and footer

Only when they add something the header and the diff cannot say; never to repeat the subject or list the changed files.

- **Body**, after a blank line, when the reason is not obvious: why this way and not another, a trade-off, a step someone has to take after pulling (run a command), or a side effect worth knowing. Plain prose, wrapped at 72 characters.
- **Footer**, after a blank line, as `Token: value` lines (`BREAKING CHANGE` keeps its space):
  - `BREAKING CHANGE: …` says what breaks and how to move on.
  - `Refs: #12`, `Closes: #12` link an issue.
  - `Co-authored-by: Name <email>` credits someone who wrote part of the change.

### Types

The [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) specification defines only `feat` and `fix`; the other types come from [`@commitlint/config-conventional`](https://github.com/conventional-changelog/commitlint/tree/master/%40commitlint/config-conventional), which Limon's rules build on, and before it from the [Angular commit guidelines](https://github.com/angular/angular/blob/main/contributing-docs/commit-message-guidelines.md). The table keeps their meaning; the notes under it say how it applies here.

| Type       | Use for                                                                                    |
| ---------- | ------------------------------------------------------------------------------------------ |
| `feat`     | New functionality, or a deliberate change to how the app behaves                           |
| `fix`      | A bug fix: the app did something wrong, or a value was wrong                               |
| `refactor` | A change to the app's code or tests that neither fixes a bug nor adds a feature            |
| `perf`     | A change to the app's code made for speed or lower resource use                            |
| `docs`     | Documentation only: `README.md`, `CONTRIBUTING.md`, comments                               |
| `test`     | Tests only: new tests, or tests corrected, while the app's code stays as it is             |
| `style`    | Formatting only (whitespace, ordering, quotes), what `cargo fmt` would change              |
| `build`    | Releases, dependencies and how the app is built (Cargo, npm, Vite, `tauri.conf.json`)      |
| `ci`       | Automation scripts (`.github/workflows/`)                                                  |
| `chore`    | Anything else that touches neither the app's code nor its tests: tooling and its config    |

### Choosing the type

The type follows what the change does, not which file it touches. Ask, in this order, and take the first answer that fits:

1. Does someone using Netwend get something new, or something different on purpose? `feat`
2. Did the app do something wrong before, and not now? `fix`
3. Is it the same behavior, only faster or lighter? `perf`
4. Is it the same behavior, in different code: renamed, moved, merged, split or removed? `refactor`
5. Is it only documentation, only tests, only formatting? `docs`, `test`, `style`
6. Is it a release, a dependency, or how the app is built? `build`, `ci`
7. Nothing above, and neither the app's code (`crates/*/src/`, `apps/desktop/src/`, `apps/desktop/src-tauri/src/`) nor its tests change? `chore`

`Cargo.toml` and `tauri.conf.json` hold the version, so `limon.config.js` counts them as release files ([Releases](#releases)): a `build` commit may change them. A `feat` or `fix` that changes `tauri.conf.json` (a window setting, the content security policy) also changes a file of the app, as almost every change does.

Rust tests live next to the code (`#[cfg(test)] mod tests`), so a commit that changes only tests inside a source file counts as a change to the app: `refactor` or the type of the change it tests, not `test`. `test` fits files under `crates/*/tests/`.

#### `refactor` or `chore`

`@commitlint/config-conventional` describes `chore` as changes "that don't modify src or test files". So a commit that changes the app's code or tests is never a `chore`, however routine it feels:

- removing code nobody runs any more (an old command, a one-off migration): `refactor`
- renaming types, functions or files without changing what the app does: `refactor`
- updating the settings of a tool that only checks the code (`limon.config.js`, `.limon/`, `.editorconfig`): `chore`
- `.gitignore`, editor settings and local scripts used only while working on the project: `chore`

Removing something people still use (a setting, a feature, a CLI command) changes behavior: that is `feat`, marked as a breaking change when someone has to act on it.

#### Settings and translations

The settings (`settings.rs`) and the translations (`apps/desktop/src/locales/`) change what people see, so they take the type of their effect:

- a new setting, or a deliberate change to a default or its wording: `feat`
- a default or a phrase that was wrong: `fix`
- a renamed setting that loses what people chose: `feat` marked as a breaking change

#### One commit, one change

- When a change does two things (a fix and a refactor), split it into two commits. If it cannot be split, the type follows the main intent, and the body names the other part.
- Each commit stands on its own: `npm run check` passes and the app runs at every commit, not only at the last one.
- `git mv` and `git rm` stage their change at once. Before committing part of the work, check `git diff --cached --stat` for renames and deletions that belong to the next commit, and move them out with `git restore --staged <path>`.

#### Pushed history stays

- The rules apply from the day they change. A commit that kept the rules of its day stays as it is when a rule is added or tightened later.
- A type or message found wrong after the push stays too; the next commit of that kind gets it right.
- Pushed history is rewritten only to take out what must not be there: a secret, personal data, or a file committed by mistake (a build, a dump). Rotate a leaked secret first, since a rewrite does not unpublish it.

### Examples

```text
feat: add Turkish translation
fix: keep tooltips inside window
feat: support encrypted DNS on Windows
perf: reuse connection in DoH test
build: release 0.2.0
build: update npm dependencies
build: update Cargo dependencies
chore: check TypeScript before commit
docs: update installation guide
refactor: move release check into `release.rs`
```

With a body or a footer:

```text
fix: trace route with ICMP on macOS

UDP probes go unanswered through WARP and many firewalls, so every
hop looked silent. ICMP needs no administrator rights on macOS.
```

```text
feat: store settings per user

BREAKING CHANGE: choose the theme and close behavior again once
after updating.
```

## Project structure

```text
crates/
  netwend-core/      Shared engine: profiles, proxy, WARP, DNS, measurements, diagnostics
  netwend-cli/       The `netwend` command-line client
apps/desktop/        Desktop app
  src/               React and TypeScript UI; translations in `src/locales/`
  src-tauri/         Tauri shell: commands, tray, settings, release check
.github/workflows/   The release build for macOS and Windows; it builds only, the checks run locally
scripts/             Builds usque, Netwend Tunnel's client, and wireproxy, for WireGuard
```

The CLI and the desktop app read the same config and state files, in `~/Library/Application Support/Netwend` on macOS, and `%APPDATA%\Netwend` (config) and `%LOCALAPPDATA%\Netwend` (state) on Windows.

## Setup

You need [Rust](https://rustup.rs) (stable, 1.92 or newer), [Node.js](https://nodejs.org) 22.22.1 or newer, and on Windows the Microsoft C++ Build Tools and WebView2, as [Tauri's prerequisites](https://v2.tauri.app/start/prerequisites/) list. Netwend Tunnel and WireGuard also need [Go](https://go.dev) and Git.

```bash
npm install
npm --prefix apps/desktop install
npm run prepare  # installs the Git hooks
scripts/build-usque.sh      # Netwend Tunnel's client; optional
scripts/build-wireproxy.sh  # WireGuard, macOS only; optional
```

`scripts/build-usque.sh` builds [usque](https://github.com/Diniboy1123/usque) from the commit it pins into `apps/desktop/src-tauri/binaries/`, where Tauri bundles it next to the app. Without it the desktop build puts an empty stand-in there, and the app runs without Netwend Tunnel. To try a different usque with the CLI, point `NETWEND_USQUE` at it. To try Netwend Tunnel on a computer that has the WARP app, set `NETWEND_WARP=builtin` (for example `NETWEND_WARP=builtin npx tauri dev`): Netwend then acts as if the WARP app were not installed. Moving to a newer usque means changing `COMMIT` in the script and checking that `licenses/usque.txt` still matches its license.

`scripts/build-wireproxy.sh` does the same for [wireproxy](https://github.com/windtf/wireproxy), which connects to the user's own WireGuard server. Only the macOS app carries it: `tauri.macos.conf.json` adds it to the bundle, and the release builds it for macOS only. To try another wireproxy, point `NETWEND_WIREPROXY` at it. Netwend checks a new way out with one connection to `www.cloudflare.com:443`; `NETWEND_TUNNEL_PROBE=host:port` sends it elsewhere, for a test server that cannot reach the internet. With two wireproxy processes, one acting as the server with a `[TCPServerTunnel]` to a web site, the ignored test `tunnel::tests::wireguard_end_to_end` runs a real WireGuard tunnel; its comment lists what it needs. Moving to a newer wireproxy means changing `COMMIT`, and checking `licenses/wireproxy.txt`, as for usque.

`.npmrc` turns off npm install scripts, so the hooks are installed by `npm run prepare`, not by `npm install`.

Run the desktop app with live reload:

```bash
cd apps/desktop && npx tauri dev
```

## Git hooks

[Limon](https://github.com/tedem/limon) runs the hooks, and `limon.config.js` sets what they check:

- **pre-commit:** looks for secrets, conflict markers, files over 5 MB and a lock file left behind. Then it formats staged Rust files with rustfmt, and checks the TypeScript when a UI file is staged.
- **commit-msg:** checks the message.
- **pre-push:** runs `npm run check`. Skip once with `git push --no-verify`.

`.limon/pre-commit` and `.limon/pre-push` add the Rust tools to the PATH first, for Git clients that do not have them there.

`npm run prepare` also writes `AGENTS.md`, `CLAUDE.md` and `GEMINI.md`, which tell AI agents to follow the rules above. None of them is in the repository.

## Code

```bash
npm run check   # rustfmt, Clippy, the Rust tests and the UI build, without changing files
npm run fix     # format the Rust code
```

- **Rust:** edition 2024. Clippy runs with `-D warnings`, and `unsafe` code is not allowed.
- **Platforms:** code that differs by system goes behind `cfg!(target_os = "macos")` or `cfg!(windows)`, and both branches are kept compiling. The checks run only on your machine, so check the Windows side with `cargo clippy --target x86_64-pc-windows-msvc -p netwend-core -p netwend-cli`, or on a Windows computer.
- **System changes:** Netwend changes a system setting (DNS servers, WARP's mode) only when someone asks, and always keeps what it needs to put it back.
- **UI text:** every string people see goes through `t()`, with the English text as the key, and gets its Turkish in `apps/desktop/src/locales/tr/`.

## Releases

Each release is a signed tag named after the version (`v0.2.0`) on the commit `build: release 0.2.0`. The tag message says what kind of changes the release holds, not what each one is: that is in `CHANGELOG.md` and the GitHub release notes.

The release commit changes only these files:

- `Cargo.toml` and `Cargo.lock`: the workspace `version`
- `apps/desktop/src-tauri/tauri.conf.json`: `version`
- `package.json` and `package-lock.json`, here and in `apps/desktop/`: `version`
- `CHANGELOG.md`: the version and the date of its heading

`limon.config.js` counts these as release files, so `build` fits them.

### Version

| Version | When                              | Example           |
| ------- | --------------------------------- | ----------------- |
| major   | A breaking change                 | `1.4.2` → `2.0.0` |
| minor   | A feature, and no breaking change | `0.1.0` → `0.2.0` |
| patch   | Only changes and fixes            | `0.1.0` → `0.1.1` |

A breaking change is one people have to act on beyond installing the new version: a removed or renamed setting, a removed feature or CLI command, or a step such as choosing a setting again.

### Tag message

The message names the kinds of change in the release, always in this order:

| Kind     | Commits            | In the message |
| -------- | ------------------ | -------------- |
| Features | `feat`             | features       |
| Changes  | `perf`, `refactor` | changes        |
| Fixes    | `fix`              | fixes          |

A breaking change is not named: the version says there is one, and `CHANGELOG.md` says what breaks. It counts as the kind of its commit (`feat!` as a feature).

`docs`, `test`, `style`, `build`, `ci` and `chore` commits do not count: they leave the app as it works.

- A capital letter first, and no trailing period.
- The first release: `Initial release`
- One kind: `Features only`, `Changes only`, `Fixes only`
- Two kinds: `Features and fixes`, `Changes and fixes`
- Three kinds: `Features, changes, and fixes`

```bash
git tag -s v0.2.0 -m "Features and fixes"
git push origin v0.2.0
```

### GitHub release

The release is made by hand, so it shows who made it: a draft named after the tag (`v0.2.0`), with nothing before or after it, on `main`, so the page counts the commits made since. Its notes are the version's section of `CHANGELOG.md` without the heading. Make it once the tag is pushed:

```bash
gh release create v0.2.0 --draft --verify-tag --target main --title v0.2.0 --notes-file dist/release-notes-0.2.0.md
```

Then start `.github/workflows/release.yml` on the tag. It builds the macOS app (Apple silicon and Intel) and the Windows installers and attaches them to that draft; without the draft it stops with an error.

```bash
gh workflow run release.yml --ref v0.2.0
```

When it is done, read its log for errors and warnings, and check the downloads. `latest.json` must name the new version and have both `darwin-aarch64` and `windows-x86_64`: the app updates itself from that file, and each job adds its own part.

The `.sig` files can go: `latest.json` holds the same signatures, and the app reads them there. Delete them, then publish the draft:

```bash
gh release delete-asset v0.2.0 Netwend_0.2.0_x64-setup.exe.sig --yes
gh release delete-asset v0.2.0 Netwend_0.2.0_x64_en-US.msi.sig --yes
gh release delete-asset v0.2.0 Netwend_universal.app.tar.gz.sig --yes
gh release edit v0.2.0 --draft=false --latest
```

The run's log is not kept once the release is out and nothing is wrong with it: delete the run, so the Actions page holds only runs still worth reading.

```bash
gh run list --workflow release.yml --limit 1   # the run's number
gh run delete <number>
```

The desktop app compares its own version with the latest published release and updates itself from that release's `latest.json`, so a release is offered only once it is published.

### Update key

The app installs an update only if it was signed with Netwend's key. The public half is `plugins.updater.pubkey` in `tauri.conf.json`; the private half and its password are the repository secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, used only by `release.yml`. Keep a copy of both outside GitHub: without them, installed versions can't be updated, and everyone has to download the next one by hand.

Only `release.yml` signs (`tauri.release.conf.json`), so `npm run tauri build` needs no key.
