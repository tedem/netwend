# Command line and config

The `netwend` command, the config file, and its profiles.

## Commands

```text
netwend status [--json]
netwend start [--profile NAME]   # runs the route until stopped
netwend stop                     # from another terminal, or Ctrl+C in the first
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
keeps running everywhere, since it serves the proxy itself. Ctrl+C, or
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

## Profiles in the config file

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

From 0.6.0 on, the first time Netwend opens, it copies Discord from the profile
it had to the chosen apps, and leaves that profile in the file. Netwend 0.5.2 and earlier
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
  ([Netwend Tunnel](connecting.md#netwend-tunnel-warp-without-the-warp-app)). WARP's proxy
  carries TCP only, so Discord messages work but voice usually needs the
  whole-computer `warp` profile.
- Apps are opened with the proxy in their environment and, for Electron and
  Chromium apps such as Discord, Slack, or Chrome, with `--proxy-server`. Other
  apps may ignore it; the app list marks them.
- An app that is already open without the route isn't started a second
  time: Netwend offers to restart it, which quits it and opens it again
  through the route.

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
