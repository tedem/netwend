# Development

How the project is laid out, and how to build it. [`CONTRIBUTING.md`](../CONTRIBUTING.md) has the setup, the checks, and the rules.

## Layout

| Path | What it is |
| --- | --- |
| `crates/netwend-core` | Shared engine: config, profiles, policy, engine lifecycle, and adapter trait |
| `crates/netwend-cli` | The `netwend` command-line client |
| `apps/desktop` | Desktop app: React and TypeScript UI in a Tauri shell (`src-tauri`) |

The CLI and the desktop app read the same config and state files, so a change
made in one shows up in the other.

## Working on it

The desktop crate embeds the built UI, so build the UI once before running
Cargo on the whole workspace:

```bash
cd apps/desktop && npm install && npm run build
```

```bash
npm --prefix apps/desktop test    # the UI's tests
cargo test --workspace
```

Run the desktop app with live reload:

```bash
cd apps/desktop && npm run tauri dev
```

`npm run dev` alone serves the UI in a browser against an in-memory stand-in
for the engine, which is handy for working on layout.

## Building from source

You need Rust (stable), Node.js 22.22.1 or newer, and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your
system. For Netwend Tunnel and WireGuard you also need [Go](https://go.dev)
and Git, and for Tor only Git; without them the app builds and runs, with WARP
profiles needing the WARP app, no WireGuard, and no Tor.

```sh
npm --prefix apps/desktop install
scripts/build-usque.sh                  # Netwend Tunnel's client, for this computer
scripts/build-arti.sh                   # Tor
scripts/build-wireproxy.sh              # WireGuard, macOS only
cd apps/desktop && npx tauri build      # the app, in target/release/bundle
cargo build --release -p netwend-cli    # the `netwend` command line
```
