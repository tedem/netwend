# Netwend

![Netwend: See how your connection behaves on macOS and Windows](.github/assets/social-preview.png)

Network performance and diagnostics for macOS and Windows: measure, report,
suggest. Netwend shows how your connection behaves (latency, jitter, loss,
bufferbloat, the route, and DNS) and can send chosen apps, or the whole computer,
through Cloudflare WARP, the Tor network, or a local proxy.

Normal traffic stays normal by default. Netwend only changes what you ask it
to, and every change it makes can be undone. Nothing is sent to Netwend's
servers: There are none. Results depend on your network, and nothing here is a
guarantee.

![Five readings and what Netwend says about each: 180 ms to your router, the trouble is your Wi-Fi; 95 ms to your provider, the trouble is your provider's line; 400 ms to look up a name, the trouble is your DNS server; 300 ms added while downloading, your line slows down when it's busy; 4 Mbit/s of download speed, your line is short on speed](.github/assets/checkup.png)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/assets/source/screenshot-dark.png">
  <img src=".github/assets/source/screenshot-light.png" alt='The "Connection" screen: The whole computer is connected without a tunnel, and the ping of your own connection and of Netwend is beside the round power button'>
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/assets/source/monitor-dark.png">
  <img src=".github/assets/source/monitor-light.png" alt='The "Monitor" screen: a live chart of the connection time over two minutes, with the lowest time, the highest time, and the loss above it and a list of hosts below it'>
</picture>

The numbers in the pictures are examples.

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
every download. To see that a file arrived whole, put `SHA256SUMS` next to it:

- **macOS:** Run this in Terminal, in the folder with both files. It says "OK"
  after the name of the file.

  ```sh
  shasum -a 256 --ignore-missing -c SHA256SUMS
  ```

- **Windows:** Run this in PowerShell, and compare the result with the line of
  the file in `SHA256SUMS`. Capital letters make no difference.

  ```powershell
  Get-FileHash "$env:USERPROFILE\Downloads\Netwend_*"
  ```

### Updates

From 0.5.0 on, Netwend updates itself. It asks GitHub for a newer release when
it opens and every six hours, says so in the window, and installs it once you
agree: It downloads the new version, checks that it was signed with Netwend's
key, closes, and opens again. A route that is on is turned off first. These
updates don't bring the warning above back on macOS. The request to GitHub
carries nothing about you or your computer; turn it off under
**Settings -> About**, and Netwend asks only when you check there yourself.

A version before 0.5.0 can't do this: Download 0.5.0 or later once by hand.

## Platform support

| | macOS | Windows |
| --- | --- | --- |
| Checkup, monitor, load test, route, network facts, and ports | Yes | Yes |
| DNS comparison and encrypted DNS test | Yes | Yes |
| Clearing network caches | Yes | Yes |
| Opening the page where a browser deletes its cookies | Yes | Not yet |
| Connecting the whole computer: no tunnel, Netwend Tunnel, Tor, or WARP | Yes | Yes |
| Connecting only chosen apps | Yes | Yes |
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
so that it can follow you to another network. With `no-tunnel` or `tor` it
keeps running everywhere, since it serves the proxy itself. Ctrl-C, or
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
mode = "global"               # direct | global | application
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
Netwend exits without stopping the profile, so `netwend stop` (or **Disconnect**
in the app) can still undo it later. Netwend never accepts WARP's terms or registers
the client for you: Do that once in the WARP app.

## Netwend Tunnel: WARP without the WARP app

Netwend Tunnel needs no other app. It carries the whole computer's browsers and
apps, or only the ones you choose, and steps in for a chosen-apps profile with
`route = "warp"` when Cloudflare WARP isn't installed. It uses Cloudflare's
WARP network and servers; what Netwend adds is the client and running it for
you. The client is [usque](https://github.com/Diniboy1123/usque) (MIT), an open
source client for WARP's MASQUE protocol, bundled next to the app and started
as a separate process that serves an HTTP proxy on `127.0.0.1`, which app
updaters such as Discord's can use too. It connects to Cloudflare over HTTP/2,
which gets through networks that drop QUIC. It needs no administrator password.

- It carries TCP only, like WARP's own proxy. The whole-computer `warp`
  profile still needs the WARP app.
- It needs a WARP registration of its own, which accepts
  [Cloudflare's terms](https://www.cloudflare.com/application/terms/). The
  first time you connect through it, the app asks; nothing is sent before you
  agree. From the CLI: `netwend warp register --accept-terms`. The
  registration is an anonymous device kept in Netwend's data folder
  (`warp-account.json`).
- Stopping the profile, or quitting the app, stops the client. It works with
  the WARP app installed too.
- It talks to the same service as Cloudflare's own app but isn't made by
  Cloudflare, which can stop serving it at any time.

## Your own proxy or WireGuard server

On macOS, Netwend Tunnel can go out through your own way instead of
Cloudflare's network: **Settings -> Netwend Tunnel**. Connecting through
Netwend Tunnel then uses it, and no WARP registration is needed.

- **Your own proxy**: a SOCKS5 or HTTP proxy, with a username and password if
  it asks for one. Netwend opens its own HTTP proxy on `127.0.0.1` and
  connects to yours for each connection, so apps and the proxy settings only
  ever see Netwend, and your password stays with it. Names are looked up by
  your proxy, so DNS goes through it too. The proxy is kept in the config's
  `[tunnel]` section. The sign-in itself goes to your proxy unencrypted, as
  SOCKS5 and HTTP proxies take it, so on a network you don't trust, use one
  that is on this computer or reached through a VPN.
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

## Tor: hiding your IP address

**Tor** sends your connections through three servers of the
[Tor network](https://www.torproject.org/). Sites see the address of the last
one instead of yours, your provider sees that you use Tor but not which sites
you open, and no single server knows both ends. Names are looked up by Tor,
so DNS goes through it too. The client is
[Arti](https://gitlab.torproject.org/tpo/core/arti) (MIT or Apache 2.0), the
Tor Project's own, bundled next to the app and started as a separate process
that serves a proxy on `127.0.0.1` only. It needs no account and no
administrator password. Netwend isn't made or endorsed by the Tor Project.

It hides your address, but it doesn't make you anonymous by itself:

- **What still connects directly:** voice, video calls, and everything else
  over UDP, and apps that ignore the system's proxy settings. They show your
  own address. For the whole computer, that includes calls in a browser
  (WebRTC). Chromium and Electron apps that Netwend opens as chosen apps are
  told not to go around Tor, so calls in them may not work.
- **What sites still know:** who you are where you sign in, and your
  browser's cookies and fingerprint. When being recognized would put you at
  risk, use [Tor Browser](https://www.torproject.org/download/) instead.
- **What the last server sees:** the content of connections without HTTPS.
- **Netwend's own requests:** looking for updates, and what you start on
  **Checkup**, **Monitor**, **DNS**, and **Tests**, go directly. Only the
  checkup's requests to your sites take Tor. The ping of your own connection
  rests while Tor is on.

It's slower than the other ways, and some sites refuse connections from Tor
or ask you to prove that you're human. The first connection downloads a list
of Tor's servers and can take a minute. A network that blocks Tor stops it:
Netwend then says so, and doesn't connect another way. If Tor stops while it's
on, connections that go through it fail instead of going directly, until you
disconnect. What the client remembers, such as the servers it enters by, is
in the `tor` folder of Netwend's data folder.

```toml
[profiles.tor]
mode = "global"               # or "application", with apps
route = "tor"
```

## Connecting

The app's first screen, **Connection**, asks two things and has one round
power button, which connects and disconnects. It opens on what you chose last.
In each menu, "On now" marks what is connected; choose something else and
select **Switch to this** to change over.

**What to connect**

- **Whole computer**: Netwend points this computer's proxy settings at itself,
  so browsers and apps that follow them go through it. With the WARP app, all
  traffic does.
- **Chosen apps**: only the apps you tick, one or more. Everything else
  connects directly.

**How to connect**

- **No tunnel**, the default: straight to each site, with no server in between.
  Netwend's own proxy gets past filters that read the site's name with a
  [strategy](#config). It doesn't get past blocked IP addresses, and it hides
  neither your IP address nor the site from your provider.
- **Netwend Tunnel**: out through Cloudflare's WARP network, or
  [your own way out](#your-own-proxy-or-wireguard-server).
- **Tor**: through the [Tor network](#tor-hiding-your-ip-address), so sites
  don't see your IP address.
- **WARP app**: through Cloudflare's own app, offered only when it is
  installed. For the whole computer it carries voice too.

The first three carry TCP only, so voice connects directly.

At the bottom, add the sites you care about, up to eight, to see whether each
one answers, and how fast. Netwend asks them, and the wider internet, about
every 30 seconds while the window is open or something is connected. When a site
doesn't answer while the internet does, Netwend says what may help, but it
never switches by itself.

The lines at the button are your ping, measured with one small request to
Cloudflare a second each while that screen is open: at the left your own
connection, at the right the way Netwend connects. A line rises when answers
take longer and turns yellow, then red. While WARP carries the whole computer,
nothing goes directly, so the left one rests. It rests with Tor too, so that
nothing shows your address beside it.

**Why is my internet slow?** under the two menus starts a
[checkup](#finding-what-is-slow).

The icon in the menu bar or notification area does this without the window:
Its menu connects and disconnects, changes how and what to connect, and opens
your chosen apps. While connected, another answer there counts right away.
On macOS, the **Connection** menu at the left of the menu bar has the same
while Netwend is in front.

### The whole computer

On macOS, Netwend sets the web and secure web proxies of the active network
service, and on Windows the current user's proxy settings. What was there is
kept in `system-proxy-restore.json` and goes back when you disconnect, quit, or
after a crash the next time Netwend opens. A shutdown can cut Netwend off
before it's done, so connecting this way adds a login item that puts the
settings back at the next login, without a window, and that does nothing when
nothing is left. The `-setup.exe` version puts them back when it's uninstalled
too; with the `.msi`, disconnect first.

A network that uses an automatic proxy configuration (a PAC file or a setup
script), or on macOS a proxy with a password, is refused with a reason: Netwend
couldn't carry the first, nor put the second back.

macOS may ask for an administrator password; Windows doesn't. On macOS each
network has proxy settings of its own, so when the computer moves to another
one, such as from Wi-Fi to a cable, Netwend points that one at itself too
within a few seconds, and puts each back when you disconnect. It does so only
where no password is needed; the CLI does while `netwend start` keeps running.

On Windows, apps from the Microsoft Store may not reach a proxy on this
computer, so they can lose their connection while the whole computer is
connected with **No tunnel**, **Netwend Tunnel**, or **Tor**. Desktop apps and
browsers aren't affected.

### Chosen apps

**Choose apps** lists the apps in Applications on macOS, the ones in its
folders and macOS's own included, and on Windows the programs in the Start menu
by their shortcut names, along with apps that install themselves for you, such
as Discord. Windows's own tools and apps from the Microsoft Store are left out.

When you have chosen one app, Netwend asks before the first connection whether
to open it once connected, and remembers the answer; **Settings** changes it.
With more, connecting opens none of them: The round button beside the two menus
shows them, and you open the ones you want there. An app goes through Netwend
only when Netwend opens it, not from the Dock or the Start menu. One that is
already open some other way isn't opened twice: Netwend offers to restart it.

### Profiles in the config file

Behind each choice is a profile of the config file, which the CLI starts by
name: `no-tunnel`, `tunnel`, `tor`, and `warp` for the whole computer, and
`apps` for the chosen apps. You can add profiles of your own there and start
them with `netwend start --profile NAME`; the app shows one that is running and
can disconnect it. Netwend's own local proxy, for apps you point at it by hand,
is the `proxy` profile.

```toml
[profiles.apps]
mode = "application"
route = "direct"              # direct (no tunnel) | tunnel | tor | warp

[[profiles.apps.apps]]
name = "Discord"
executable = "/Applications/Discord.app"
```

The first time this version opens, it copies Discord from the profile it had to
the chosen apps, and leaves that profile in the file. Netwend 0.5.2 and earlier
can't read `route = "no-tunnel"`, or `route = "tunnel"` with chosen apps, so
take those out of the file before going back to one of them. The same goes for
`route = "tor"` and Netwend 0.6.0 and earlier.

On Windows, `executable` is the program, such as
`C:\Users\you\AppData\Local\Discord\app-1.0.9175\Discord.exe`. Discord
and other apps that update through Squirrel keep each version in its own
`app-<version>` folder; Netwend starts the newest one, so a profile keeps
working after an update. Discord does the same on macOS, in
`~/Library/Application Support/discord`.

- With `route = "direct"`, the apps go through Netwend's own proxy, and with
  `route = "tunnel"` through Netwend Tunnel. With `route = "tor"`, they go
  through the Tor network.
- With `route = "warp"`, Netwend switches WARP to its proxy mode, which serves
  SOCKS5 on `127.0.0.1:40000`, and opens the apps through it. Stopping the
  profile puts WARP's previous mode back. Without the WARP app, Netwend
  Tunnel serves the proxy instead
  ([Netwend Tunnel](#netwend-tunnel-warp-without-the-warp-app)). WARP's proxy
  carries TCP only, so Discord messages work but voice usually needs the
  whole-computer `warp` profile.
- Apps are opened with the proxy in their environment and, for Electron and
  Chromium apps such as Discord, Slack, or Chrome, with `--proxy-server`. Other
  apps may ignore it; the app list marks them.
- An app that is already open without the route isn't started a second
  time: Netwend offers to restart it, which quits it and opens it again
  through the route.

## Finding what is slow

**Checkup** looks at each part of the way to the internet in about a minute:
from this computer to your router, on to your provider, and out to the internet.
It also times DNS, asks your sites, and measures the delay while the line is
busy. Then it says in one sentence where the trouble is, what you can do about
it, and whether the connection is good enough for video calls, games, films, and
browsing.

- **Everything goes directly**, except the requests to your sites, which take
  the way Netwend connects.
- **Not every router answers.** When your provider's don't, its part is counted
  with what comes after it. When your own doesn't either, the checkup says that
  it can't tell the two apart.
- **A VPN or WARP** hides the way to your provider, so the checkup leaves that
  part out.
- **The last step uses data:** It fills the line for about 20 seconds. You can
  cancel at any time.

On macOS, allow Netwend under **System Settings -> Privacy & Security -> Local
Network**, or it can't ask your router directly.

## Opening your router's page

**Router page** opens the page where your router is set up in your browser.
It's on **Checkup**, in **Settings**, and in the icon's menu. Netwend reads the
router's address from this computer's network settings. You sign in there
yourself, and Netwend never sees the password. While the whole computer is
connected through Netwend Tunnel or Tor, your browser can't reach the router,
so disconnect first.

## Logging outages

**Monitor -> Outages** shows when the internet was gone in the last seven days,
for how long, and whether the trouble was your Wi-Fi or your provider's line.
**Copy the log** copies the last 30 days as text, such as for your provider.

The log is off until you start it there or in **Settings**. While it's on,
Netwend opens a small connection to `1.1.1.1` every 15 seconds, or to `8.8.8.8`
when the first doesn't answer, with its window closed too. The log is a file in
Netwend's data folder and goes nowhere else. Entries older than 30 days are
removed.

Netwend records only what it sees. These times are left out:

- **Off:** Netwend isn't running, or the computer sleeps.
- **No network:** The computer isn't connected to one.
- **Not online yet:** The internet hasn't answered on this network since
  Netwend was opened, as before you sign in at a hotel.
- **Tor:** A direct request would show your address.

The cause comes from the router: When it answers during an outage, the trouble
lies after it. When Netwend can't tell, it says so.

## Measuring the network

These only measure; none of them changes a setting. In the app, the monitor and
the DNS comparison are on **Monitor** and **DNS**, and the rest is on **Tests**.

- **Monitor** times a TCP connection to port 443 of each host once a second
  and shows latency, jitter (the mean change between consecutive samples),
  and loss over the last minute. It isn't ICMP ping. It starts with
  well-known sites, and you can change the list. **Outages** there is the
  [outage log](#logging-outages).
- **Route** (`netwend diagnose route <host>`) runs the system's traceroute and
  marks the hop where delay rises and stays up. It stops after six silent hops
  in a row; WARP's tunnel hides the routers inside it.
- **Load test** (`netwend diagnose load`) measures the delay while the line is
  idle, and then while it's busy. In the app, it and the route trace can be
  canceled.
- **DNS** (`netwend diagnose resolvers`) asks this computer's resolver and
  Cloudflare, Google, Quad9, and AdGuard directly over UDP port 53 for the same
  names, and warns when this computer's resolver points a name somewhere no
  public resolver does. The names are `www.wikipedia.org`, `www.google.com`,
  `cloudflare.com`, `github.com`, and `www.microsoft.com`.

The results of the monitor, the route, the DNS comparison, and the load test
can be copied as text with **Copy report**.

## Changing DNS servers (macOS)

The DNS screen, or `netwend dns`, sets the DNS servers of the network service
the default route uses (such as Wi-Fi). Netwend changes them only when you ask.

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

**DNS -> Network caches**, or `netwend flush`, clears the DNS cache
(names already looked up) and, if chosen, the local network (ARP) cache, so
they are looked up afresh. The screen offers it after a DNS change too.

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

- **macOS:** `~/Library/Application Support/Netwend` holds the config, the
  state, Netwend Tunnel's WARP registration, your WireGuard configuration, what
  the Tor client remembers, the outage log, and the undo records of WARP, DNS, and the proxy
  settings. The files that hold them are readable only by your user. Connecting
  the whole computer, other than with the WARP app, adds a login item,
  `~/Library/LaunchAgents/com.netwend.desktop.restore.plist`.
- **Windows:** `%APPDATA%\Netwend\config` and `%LOCALAPPDATA%\Netwend\data`.
  Connecting the whole computer, other than with the WARP app, adds an entry
  named `NetwendRestore` to the current user's `RunOnce` registry key, which
  Windows drops at the next login.

`netwend.lock` and `starting.lock` there keep the app and the CLI from changing
the same setting at once. An undo record that can't be read is kept as
`<name>.unreadable`, and Netwend says what to check by hand.

It changes system settings only when you ask: the DNS servers, and the proxy
settings while the whole computer is connected, each recorded and put
back. The WARP app's way changes WARP's own settings and puts them back.

**Settings -> Netwend's files** lists those folders with their sizes
and, after you confirm, deletes them and the login item. It stops the running
route first, which puts back what it changed, and turns off opening at login.
It refuses while a DNS change is in place: Restore your DNS servers first. The
app itself isn't removed.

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

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for the setup, the checks, and how
commits and releases are written.

## License

Netwend is free software under the [MIT License](LICENSE).
