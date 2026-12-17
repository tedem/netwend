# Netwend

![Netwend: see how your connection behaves, with latency, bufferbloat, route and DNS tests and WARP profiles for macOS and Windows](.github/assets/banner.jpg)

Network performance and diagnostics for macOS and Windows: measure, report,
suggest. Netwend shows how your connection behaves (latency, jitter, loss,
bufferbloat, the route, DNS) and can send chosen apps, or the whole computer,
through Cloudflare WARP or a local proxy.

Normal traffic stays normal by default. Netwend only changes what you ask it
to, and every change it makes can be undone. Nothing is sent to Netwend's
servers: there are none. Results depend on your network, and nothing here is a
guarantee.

## Download

Get the latest version from
[Releases](https://github.com/tedem/netwend/releases/latest):

- **macOS** (Apple silicon and Intel): the `.dmg`. Open it and drag Netwend
  into Applications.
- **Windows** (10 and 11, 64-bit): the `-setup.exe` installer, or the `.msi`.

The builds are not signed yet, so the system warns the first time:

- **macOS:** "Netwend can't be opened" or "cannot be verified". Open
  **System Settings → Privacy & Security**, and choose **Open Anyway** next to
  the message about Netwend.
- **Windows:** SmartScreen says "Windows protected your PC". Choose **More
  info**, then **Run anyway**.

Netwend checks GitHub for a newer release when you open **Settings**, and says
so under **About**.

## Platform support

| | macOS | Windows |
| --- | --- | --- |
| Monitor, load test, route, network facts, ports | Yes | Yes |
| DNS comparison and encrypted DNS test | Yes | Yes |
| Clearing network caches | Yes | Yes |
| WARP and proxy for the whole computer | Yes | Yes |
| Profiles for chosen apps | Yes | Not yet: the app list is macOS only |
| Changing DNS servers | Yes | Not yet |
| Installing encrypted DNS | Yes, as a profile | Use **Settings → Network & internet** |
| Menu bar or notification area icon, open at login | Yes | Yes |

macOS is where Netwend is used every day. The Windows build has been tried
far less; please [report](https://github.com/tedem/netwend/issues) what does
not work.

## Layout

| Path | What it is |
| --- | --- |
| `crates/netwend-core` | Shared engine: config, profiles, policy, engine lifecycle, adapter trait |
| `crates/netwend-cli` | The `netwend` command-line client |
| `apps/desktop` | Desktop app: React + TypeScript UI in a Tauri shell (`src-tauri`) |

The CLI and the desktop app read the same config and state files, so a change
made in one shows up in the other.

## CLI

```text
netwend status [--json]
netwend start [--profile NAME]   # runs the proxy until stopped
netwend stop                     # from another terminal, or Ctrl-C in the first
netwend profile list | show NAME | use NAME
netwend diagnose
netwend diagnose latency [HOST] [--port N] [-n COUNT] [--json]
netwend diagnose dns [HOST] [--json]
```

`--config FILE` and `--data-dir DIR` override the default locations.

## Config

```toml
schema_version = 1
active_profile = "default"

[proxy]
listen = "127.0.0.1:8480"     # loopback only

[profiles.default]            # direct mode: nothing is processed

[profiles.web]
mode = "global"               # direct | global | application | rule-based
strategy = "tls-record-split" # tls-record-split (default) | split-sni
```

Strategies:

| Name | What it does |
| --- | --- |
| `tls-record-split` | Re-frames the ClientHello as two TLS records, cut inside the server name. The default |
| `split-sni` | Sends the ClientHello unchanged as two TCP segments, cut inside the server name. Does nothing against filtering that reassembles TCP |

To send one app through the proxy, give it the proxy address.

What was measured on one filtered network with the `proxy` profile and
`tls-record-split`: browsers and Discord's web app opened; the Discord desktop
app did not, because its updater connects without offering TLS 1.3 and got no
reply through the proxy. For the desktop app, start the WARP profile, then
open Discord as usual. Voice and
video use UDP, which the proxy does not carry.

Set `NETWEND_TRACE=1` before `netwend start` to print one line per connection
to stderr: the host, how the first bytes were sent, and byte counts. Paths and
contents are never printed.

## Cloudflare WARP profile

A profile with `route = "warp"` (the built-in `warp` profile) does not use the
proxy: starting it turns Cloudflare WARP on through `warp-cli`, so all of this
computer's traffic goes through Cloudflare, UDP included, and Discord voice
works too. Stopping it turns WARP back off.

```toml
[profiles.warp]
mode = "global"
route = "warp"
```

WARP's mode and connection are lasting settings of your WARP client, so before
switching to `warp+doh` Netwend writes what it found to `warp-restore.json`,
and stopping the profile puts that back: your previous mode, and connected or
not as it was. A tunnel mode you chose yourself is left alone. WARP stays on if
Netwend exits without stopping the profile, so `netwend stop` (or Stop in the
app) can still undo it later. Netwend never accepts WARP's terms or registers
the client for you: do that once in the WARP app.

## Profiles for chosen apps

A profile can carry only the apps you pick. In the app, **Profiles → New
profile**: give it a name, choose WARP or Proxy and tick one or more apps.
Starting the profile opens those apps pointed at the route; everything else
connects directly. **Open apps** on the Overview opens them again.

```toml
[profiles.discord-warp]
mode = "application"
route = "warp"

[[profiles.discord-warp.app_rules]]
name = "Discord"
executable = "/Applications/Discord.app"
```

- With `route = "warp"`, Netwend switches WARP to its proxy mode, which serves
  SOCKS5 on `127.0.0.1:40000`, and opens the apps through it. Stopping the
  profile puts WARP's previous mode back. WARP's proxy carries TCP only, so
  Discord messages work but voice usually needs the whole-computer `warp`
  profile.
- Apps are opened with the proxy in their environment and, for Electron and
  Chromium apps such as Discord, Slack or Chrome, with `--proxy-server`. Other
  apps may ignore it; the app list marks them.
- An app that is already open only comes forward, without the proxy: quit it
  first.

## Measuring the network

These only measure; none of them changes a setting.

- **Monitor** times a TCP connection to port 443 of each host once a second
  and shows latency, jitter (the mean change between consecutive samples) and
  loss over the last minute. It is not ICMP ping.
- **Route** (`netwend diagnose route <host>`) runs the system's traceroute and
  marks the hop where delay rises and stays up. It stops after six silent hops
  in a row; WARP's tunnel hides the routers inside it.
- **DNS** (`netwend diagnose resolvers`) asks this computer's resolver and
  Cloudflare, Google, Quad9 and AdGuard directly over UDP port 53 for the same
  names, and warns when this computer's resolver points a name somewhere no
  public resolver does.

## Changing DNS servers (macOS)

The DNS screen, or `netwend dns`, sets the DNS servers of the network service
the default route uses (such as Wi-Fi). This is the one system setting Netwend
changes, and only when you ask.

```sh
netwend dns                      # what is in use, and what Restore puts back
netwend dns set cloudflare       # or google, quad9, adguard, automatic, or addresses
netwend dns restore              # put back what was there before the first change
```

Before its first change Netwend writes what the service had to
`dns-restore.json` in its data folder, so Restore works after a restart and
from either the app or the CLI. macOS asks for an administrator password when
needed. While WARP is connected it answers DNS itself, so a change takes
effect once WARP is off. A different DNS server only helps against filtering
done through DNS.

## Clearing network caches

**Diagnostics → Network caches**, or `netwend flush`, clears the DNS cache
(names already looked up) and, if chosen, the local network (ARP) cache, so
they are looked up afresh. The DNS screen offers it after a DNS change.

```sh
netwend flush              # the DNS cache
netwend flush --all        # the DNS and the local network caches
```

The caches fill again on their own, so there is nothing to undo. macOS asks
once for an administrator password; on Windows the DNS cache needs none, the
local network cache needs Netwend run as administrator.

## Removing Netwend's files

Netwend writes only to its own folders: on macOS
`~/Library/Application Support/Netwend` (config, state, WARP's and DNS's undo records)
and, from earlier versions that opened Discord in a browser window,
`~/Library/Caches/Netwend`. It does not change system network or proxy
settings unless you change DNS servers, which it records and puts back; the
WARP profile changes WARP's own settings and puts them back.

**Diagnostics → Remove Netwend's files** lists those folders with their sizes
and deletes them after you confirm. It stops the running profile first, and
refuses while the WARP profile or a DNS change still has settings to put back. The app itself
is not removed.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Success |
| 2 | Invalid command-line usage |
| 3 | A file could not be read or written |
| 4 | Invalid config |
| 5 | Unknown profile |
| 6 | Network adapter failure |
| 7 | A network test could not reach its target |
| 8 | The profile needs something this build cannot do yet |

## Development

The desktop crate embeds the built UI, so build the UI once before running
Cargo on the whole workspace:

```bash
cd apps/desktop && npm install && npm run build
```

```bash
cargo test --workspace
```

Run the desktop app with live reload:

```bash
cd apps/desktop && npm run tauri dev
```

`npm run dev` alone serves the UI in a browser against an in-memory stand-in
for the engine, which is handy for working on layout.

## Building from source

You need Rust (stable), Node.js 22 or newer, and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your
system.

```sh
npm --prefix apps/desktop install
cd apps/desktop && npx tauri build      # the app, in target/release/bundle
cargo build --release -p netwend-cli    # the `netwend` command line
```

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for the setup, the checks and how
commits and releases are written.

## License

Netwend is free software under the [MIT License](LICENSE).
