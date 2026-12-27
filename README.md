# Netwend

![Netwend: See how your connection behaves on macOS and Windows](.github/assets/social-preview.png)

Network performance and diagnostics for macOS and Windows: measure, report,
suggest. Netwend shows how your connection behaves (latency, jitter, loss,
bufferbloat, the route, and DNS) and can send chosen apps, or the whole computer,
through Cloudflare WARP or a local proxy.

Normal traffic stays normal by default. Netwend only changes what you ask it
to, and every change it makes can be undone. Nothing is sent to Netwend's
servers: There are none. Results depend on your network, and nothing here is a
guarantee.

## Download

Get the latest version from
[Releases](https://github.com/tedem/netwend/releases/latest):

- **macOS 13 or later** (Apple silicon and Intel): the `.dmg`. Open it and drag
  Netwend into Applications.
- **Windows** (10 and 11, 64-bit): the `-setup.exe` installer, or the `.msi`.

The builds aren't signed yet, so the system warns the first time:

- **macOS:** "Apple could not verify Netwend is free of malware", or
  "Netwend can't be opened". Open **System Settings -> Privacy & Security**,
  and choose **Open Anyway** next to the message about Netwend. Or, after
  dragging it into Applications, remove the mark macOS puts on downloads in
  Terminal, then open Netwend as usual:

  ```sh
  xattr -dr com.apple.quarantine /Applications/Netwend.app
  ```

- **Windows:** SmartScreen says "Windows protected your PC". Choose **More
  info**, then **Run anyway**. Or remove the mark Windows puts on downloads
  in PowerShell, then run the installer as usual:

  ```powershell
  Get-ChildItem "$env:USERPROFILE\Downloads\Netwend_*" | Unblock-File
  ```

### Checking a download

From the first release after 0.5.2 on, each release also has the `netwend`
command for macOS and Windows, and a `SHA256SUMS` file with the checksum of
every download. With the [GitHub CLI](https://cli.github.com), you can see
that a file was built from this repository by its release workflow:

```sh
gh attestation verify <file> --repo tedem/netwend
```

### Updates

From 0.5.0 on, Netwend updates itself. It asks GitHub for a newer release when
it opens and every six hours, says so in the window, and installs it once you
agree: It downloads the new version, checks that it was signed with Netwend's
key, closes, and opens again. A route that is on is turned off first. These
updates don't bring the warning above back on macOS. The request to GitHub
carries only Netwend's version, nothing about you or your computer; turn it off
under **Settings -> About**.

A version before 0.5.0 can't do this: Download 0.5.0 or later once by hand.

## Platform support

| | macOS | Windows |
| --- | --- | --- |
| Monitor, load test, route, network facts, and ports | Yes | Yes |
| DNS comparison and encrypted DNS test | Yes | Yes |
| Clearing network caches | Yes | Yes |
| WARP and proxy for the whole computer | Yes | Yes |
| Profiles for chosen apps | Yes | Yes |
| Changing DNS servers | Yes | Not yet |
| Installing encrypted DNS | Yes, as a profile | Use **Settings -> Network & internet** |
| Menu bar or notification area icon, open at login | Yes | Yes |

The icon shows whether a route is on: On Windows, it gets a green dot. Only one
Netwend runs at a time, and opening it again brings its window forward.

macOS is where Netwend is used every day. The Windows build has been tried
far less; please [report](https://github.com/tedem/netwend/issues) what
doesn't work.

## Layout

| Path | What it is |
| --- | --- |
| `crates/netwend-core` | Shared engine: config, profiles, policy, engine lifecycle, and adapter trait |
| `crates/netwend-cli` | The `netwend` command-line client |
| `apps/desktop` | Desktop app: React and TypeScript UI in a Tauri shell (`src-tauri`) |

The CLI and the desktop app read the same config and state files, so a change
made in one shows up in the other.

## CLI

```text
netwend status [--json]
netwend start [--profile NAME]   # runs the route until stopped
netwend stop                     # from another terminal, or Ctrl-C in the first
netwend profile list | show NAME | use NAME
netwend warp [status]            # the WARP app and Netwend Tunnel
netwend warp register --accept-terms
netwend diagnose
netwend diagnose latency [HOST] [--port N] [-n COUNT] [--json]
netwend diagnose lookup [HOST] [--json]
netwend diagnose strategies HOST [-n COUNT] [--tls12] [--json]
netwend diagnose resolvers | network | public | mtu | ports | route | load
netwend dns                      # DNS servers and encrypted DNS, macOS only
netwend flush                    # clears the DNS cache
```

`netwend diagnose lookup` was `netwend diagnose dns` before, and the old name
still works. On macOS, `netwend start` with the `tunnel` profile keeps running,
so that it can follow you to another network. With `no-tunnel` it keeps running
everywhere, since it serves the proxy itself. Ctrl-C, or
`netwend stop`, ends either one and puts the proxy settings back.

`netwend diagnose strategies` tries a site directly and with each
[strategy](#config), and shows which ones it answered and how fast. It changes
no system settings, and contacts only the site you name. `--tls12` offers no
TLS 1.3, as some older apps do.

`--config FILE` and `--data-dir DIR` override the default locations.

## Config

```toml
schema_version = 1
active_profile = "default"

[proxy]
listen = "127.0.0.1:8480"     # loopback only

[profiles.default]            # direct mode: Nothing is processed

[profiles.web]
mode = "global"               # direct | global | application | rule-based
strategy = "auto"             # auto (default), or one from the table below
```

Some networks read the name of the site you open, which the first message of
a TLS connection, the ClientHello, carries unencrypted, and cut the connection.
A strategy changes how Netwend's proxy sends that message. The site
reads the same message, and Netwend never decrypts anything.

| Name | What it does |
| --- | --- |
| `auto` | Sends the ClientHello unchanged first. When the connection is cut or stays silent, tries the others in turn, unnoticed by the app, and remembers for each site what worked until Netwend stops. The default |
| `tls-record-multi` | Re-frames the ClientHello as several small TLS records |
| `tls-record-split` | Re-frames the ClientHello as two TLS records, cut inside the server name |
| `split-urgent` | Slips one extra byte, marked urgent, into the server name. The site's system leaves it out; a filter may not |
| `tls-record-disorder` | As `tls-record-split`, with the second record arriving first |
| `split-sni` | Sends the ClientHello unchanged as two TCP segments, cut inside the server name. Does nothing against filtering that reassembles TCP |
| `split-disorder` | As `split-sni`, with the second segment arriving first |

A config that already names a strategy keeps it.

To send one app through the proxy, give it the proxy address.

What was measured on one filtered network, where `discord.com` is cut when
opened directly: `tls-record-multi` and `split-urgent` opened it with TLS 1.3
and with TLS 1.2, `tls-record-split` and `tls-record-disorder` only with
TLS 1.3, and the other two not at all. With `auto`, Discord's addresses opened
on the second try, the first being cut. Other networks filter in other ways.
Voice and video use UDP, which the proxy doesn't carry.

Set `NETWEND_TRACE=1` before `netwend start` to print one line per connection
to stderr: the host, how the first bytes were sent, and byte counts. Paths and
contents are never printed.

## Cloudflare WARP profile

A profile with `route = "warp"` (the built-in `warp` profile) doesn't use the
proxy: Starting it turns Cloudflare WARP on through `warp-cli`, so all of this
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
the client for you: Do that once in the WARP app.

## Netwend Tunnel: WARP without the WARP app

When Cloudflare WARP isn't installed, a profile for chosen apps with
`route = "warp"` still works: Netwend runs Netwend Tunnel instead. Netwend
Tunnel uses Cloudflare's WARP network and servers; what Netwend adds is the
client and running it for you. The client is
[usque](https://github.com/Diniboy1123/usque) (MIT), an open source client for WARP's MASQUE protocol, bundled next to the app and started as a separate
process that serves an HTTP proxy on `127.0.0.1` for the profile's apps, which
app updaters such as Discord's can use too. It connects to Cloudflare over
HTTP/2, which gets through networks that drop QUIC. It needs no administrator
password.

- It carries chosen apps only, TCP only, like WARP's own proxy. The
  whole-computer `warp` profile still needs the WARP app.
- It needs a WARP registration of its own, which accepts
  [Cloudflare's terms](https://www.cloudflare.com/application/terms/). The
  first time such a profile starts, the app asks; nothing is sent before you
  agree. From the CLI: `netwend warp register --accept-terms`. The
  registration is an anonymous device kept in Netwend's data folder
  (`warp-account.json`).
- Stopping the profile, or quitting the app, stops the client. When the WARP
  app is installed, Netwend uses it as before.
- It talks to the same service as Cloudflare's own app but isn't made by
  Cloudflare, which can stop serving it at any time.

## Your own proxy or WireGuard server

On macOS, Netwend Tunnel can go out through your own way instead of
Cloudflare's network: **Settings -> Netwend Tunnel**. Discord, Apps, and Proxy
on the Overview then use it, and no WARP registration is needed.

- **Your own proxy**: a SOCKS5 or HTTP proxy, with a username and password if
  it asks for one. Netwend opens its own HTTP proxy on `127.0.0.1` and
  connects to yours for each connection, so apps and the proxy settings only
  ever see Netwend, and your password stays with it. Names are looked up by
  your proxy, so DNS goes through it too. The proxy is kept in the config's
  `[tunnel]` section.
- **Your own WireGuard server**: Paste the configuration file your VPN
  provider or your server gives you, as WireGuard apps take it. Netwend
  connects with [wireproxy](https://github.com/windtf/wireproxy) (ISC),
  bundled next to the app and started as a separate process that serves a
  proxy on `127.0.0.1` only. Nothing is installed: There is no new network
  interface and no administrator password, and only Netwend's own
  connections use the tunnel. The configuration holds your private key, so it
  is kept as `wireguard.conf` in Netwend's data folder, readable only by your
  user.

Both carry TCP only, like Netwend Tunnel on WARP; voice keeps connecting
directly. Netwend checks the way out with one connection before it reports
the route as on, and says what went wrong if it doesn't answer. A route that
is on keeps its way out until you connect again. Stopping the route, or
quitting the app, stops wireproxy; after a crash, opening Netwend or
`netwend stop` does.

## Profiles for chosen apps

A profile can carry only the apps you pick. In the app, **Profiles -> New
profile**: Give it a name, choose WARP or Proxy, and tick one or more apps.
The list shows the apps in Applications on macOS, and on Windows the programs
in the Start menu by their shortcut names, along with apps that install
themselves for you, such as Discord. Windows's own tools are left out.
Starting the profile opens those apps pointed at the route; everything else
connects directly. **Open apps** on the Overview opens them again. An app
that is already open without the route isn't touched: Netwend offers to
restart it so its connections take the route.

The Overview shows whether the wider internet answers, and how fast; Discord
takes its place only on the Discord route. It opens on the route chosen last,
or Off the first time, and offers five routes:

- **Off**: Netwend changes nothing.
- **Discord**: Discord's own profile. Netwend adds it when Discord is
  installed and no profile opens it yet, on WARP or Netwend Tunnel. Without
  Discord, the route isn't offered.
- **Apps**: the apps you choose there, one or more, such as Google Chrome.
  They take the same route as Discord.
- **Proxy**: the whole internet through Netwend Tunnel, with no apps to
  choose. Netwend points this computer's proxy settings at the tunnel, so
  browsers and apps that follow them go out through Cloudflare's WARP
  network, or [your own way out](#your-own-proxy-or-wireguard-server): on
  macOS the web and secure web proxies of the active network
  service, on Windows the current user's proxy settings. Voice keeps
  connecting directly. What was there is kept in `system-proxy-restore.json`
  and goes back when you disconnect, quit, or after a crash the next time
  Netwend opens. A shutdown can cut Netwend off before it's done, so the
  Proxy route adds a login item that puts the settings back at the next
  login, without a window, and does nothing when nothing is left. The
  `-setup.exe` version puts them back when it's uninstalled too; with the
  `.msi`, disconnect first. A network that uses an automatic proxy
  configuration (a PAC file or a setup script), or on macOS a proxy with a
  password, is refused with a reason: Netwend couldn't carry the first, nor
  put the second back.
  macOS may ask for an administrator password; Windows doesn't. On macOS
  each network has proxy settings of its own, so when the
  computer moves to another one, such as from Wi-Fi to a cable, Netwend
  points that one at the tunnel too within a few seconds, and puts each back
  when you disconnect. It does so only where no password is needed; the
  CLI does while `netwend start` keeps running. Netwend's own local proxy
  (the `proxy` profile) stays on **Profiles**.
- **WARP**: Cloudflare WARP for the whole computer. It needs the WARP app;
  without it, the Overview says so, and Discord and Apps still work through
  Netwend Tunnel.

Other profiles start from **Profiles**.

```toml
[profiles.discord-warp]
mode = "application"
route = "warp"

[[profiles.discord-warp.apps]]
name = "Discord"
executable = "/Applications/Discord.app"
```

On Windows, `executable` is the program, such as
`C:\Users\you\AppData\Local\Discord\app-1.0.9175\Discord.exe`. Discord
and other apps that update through Squirrel keep each version in its own
`app-<version>` folder; Netwend starts the newest one, so a profile keeps
working after an update. Discord does the same on macOS, in
`~/Library/Application Support/discord`.

- With `route = "warp"`, Netwend switches WARP to its proxy mode, which serves
  SOCKS5 on `127.0.0.1:40000`, and opens the apps through it. Stopping the
  profile puts WARP's previous mode back. Without the WARP app, Netwend
  Tunnel serves the proxy instead
  ([Netwend Tunnel](#netwend-tunnel-warp-without-the-warp-app)). WARP's proxy carries TCP only, so
  Discord messages work but voice usually needs the whole-computer `warp`
  profile.
- Apps are opened with the proxy in their environment and, for Electron and
  Chromium apps such as Discord, Slack, or Chrome, with `--proxy-server`. Other
  apps may ignore it; the app list marks them.
- An app that is already open without the route isn't started a second
  time: Netwend offers to restart it, which quits it and opens it again
  through the route.

## Measuring the network

These only measure; none of them changes a setting.

- **Monitor** times a TCP connection to port 443 of each host once a second
  and shows latency, jitter (the mean change between consecutive samples),
  and loss over the last minute. It isn't ICMP ping.
- **Route** (`netwend diagnose route <host>`) runs the system's traceroute and
  marks the hop where delay rises and stays up. It stops after six silent hops
  in a row; WARP's tunnel hides the routers inside it.
- **DNS** (`netwend diagnose resolvers`) asks this computer's resolver and
  Cloudflare, Google, Quad9, and AdGuard directly over UDP port 53 for the same
  names, and warns when this computer's resolver points a name somewhere no
  public resolver does. The names are `www.wikipedia.org`, `www.google.com`,
  `cloudflare.com`, `github.com`, and `www.microsoft.com`.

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
needed. While WARP is connected, it answers DNS itself, so a change takes
effect once WARP is off. A different DNS server only helps against filtering
done through DNS.

## Clearing network caches

**Diagnostics -> Network caches**, or `netwend flush`, clears the DNS cache
(names already looked up) and, if chosen, the local network (ARP) cache, so
they are looked up afresh. The DNS screen offers it after a DNS change.

```sh
netwend flush              # the DNS cache
netwend flush --neighbors  # the local network cache
netwend flush --all        # both
```

The caches fill again on their own, so there's nothing to undo. macOS asks
once for an administrator password; on Windows the DNS cache needs none, the
local network cache needs Netwend run as administrator.

## Removing Netwend's files

Netwend writes only to its own folders:

- **macOS:** `~/Library/Application Support/Netwend` holds the config, the state,
  Netwend Tunnel's WARP registration, your WireGuard configuration, and the undo
  records of WARP, DNS, and the proxy settings. The Proxy route adds a login
  item, `~/Library/LaunchAgents/com.netwend.desktop.restore.plist`.
- **Windows:** `%APPDATA%\Netwend\config` and `%LOCALAPPDATA%\Netwend\data`. The
  Proxy route adds an entry named `NetwendRestore` to the current user's
  `RunOnce` registry key, which Windows drops at the next login.

`netwend.lock` and `starting.lock` there keep the app and the CLI from changing
the same setting at once. An undo record that can't be read is kept as
`<name>.unreadable`, and Netwend says what to check by hand.

It changes system settings only when you ask: the DNS servers, and the proxy
settings while the Proxy route is on, each recorded and put back. The WARP
profile changes WARP's own settings and puts them back.

**Diagnostics -> Remove Netwend's files** lists those folders with their sizes
and, after you confirm, deletes them and the login item. It stops the running
profile first, and refuses while the WARP profile or a DNS change still has
settings to put back. The app itself isn't removed.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Success |
| 2 | Invalid command-line usage |
| 3 | A file couldn't be read or written |
| 4 | Invalid config |
| 5 | Unknown profile |
| 6 | Network adapter failure |
| 7 | A network test couldn't reach its target |
| 8 | The profile needs something this build can't do yet |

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

You need Rust (stable), Node.js 22.22.1 or newer, and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your
system. For Netwend Tunnel and WireGuard you also need [Go](https://go.dev)
and Git; without them the app builds and runs, with WARP profiles needing the
WARP app and no WireGuard.

```sh
npm --prefix apps/desktop install
scripts/build-usque.sh                  # Netwend Tunnel's client, for this computer
scripts/build-wireproxy.sh              # WireGuard, macOS only
cd apps/desktop && npx tauri build      # the app, in target/release/bundle
cargo build --release -p netwend-cli    # the `netwend` command line
```

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for the setup, the checks, and how
commits and releases are written.

## License

Netwend is free software under the [MIT License](LICENSE).
