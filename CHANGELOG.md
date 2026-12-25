# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.5.2] - 2026-12-25

### Fixed

- On macOS, the internet works after a restart that came while the Proxy route was on. A shutdown cut Netwend off while it put the proxy settings back, so they pointed at a tunnel that was gone until Netwend was opened. Netwend now puts them back as soon as it opens, and the Proxy route adds a login item that does so at the next login, without a window.
- The English texts of the app and the `netwend` command now follow one writing style, with a comma before the last item of a list, common contractions, and American spelling. The Turkish texts use the same characters.

## [0.5.1] - 2026-12-19

### Fixed

- On macOS, turning off the Proxy route no longer leaves the tunnel's address in the network's proxy settings when there was none before. The proxy was already off, so connections were not affected.

## [0.5.0] - 2026-12-18

### Added

- Netwend updates itself: it says when a newer release is out and, once you agree, downloads it, checks that it was signed with Netwend's key, and opens again as the new version. It asks GitHub when it opens and every six hours, which Settings, About can turn off. Earlier versions need this release downloaded by hand once.
- On macOS, Netwend Tunnel can go out through your own SOCKS5 or HTTP proxy, or your own WireGuard server, instead of Cloudflare's network: Settings, Netwend Tunnel. Discord, Apps and Proxy on the Overview then use it, with no WARP registration. A proxy's password stays with Netwend, which offers apps a proxy of its own on 127.0.0.1. WireGuard needs no installation: Netwend connects with the bundled wireproxy, and keeps the configuration readable only by your user.
- When a route stops or changes, Netwend says which apps it opened through that route can no longer connect, and offers to restart them without it.
- Quitting Netwend asks first whether to restart the apps that are open through its route, since they can't connect once it is gone.
- On macOS, Netwend says so when the Proxy route could not be turned on for a network the computer has moved to.

### Fixed

- Switching between routes stops the one that ran before and puts WARP back as it was, and a route that does not start leaves the running one as it is. This also holds between your own proxy and WireGuard.
- Stopping no longer loses the record of your proxy settings when a change was refused or only half took, and finishes after the WARP app has been uninstalled.
- On macOS, the Proxy route follows the computer to another network, such as from Wi-Fi to a cable, and its settings come back on each network it changed. A network that takes its proxy from a configuration file (PAC) is refused with a reason, instead of looking connected while carrying nothing.
- On macOS, a DNS change goes to the network in use, and Restore and "Remove Netwend's files" no longer get stuck on a network adapter that is gone or a record that cannot be read.
- `netwend start` stops the profile and puts the settings back on Ctrl-C.
- Connections where the server speaks first, such as SSH and SMTP, and plain `ws://` WebSockets go through the proxy; a connection one side has closed no longer stays open for good.
- On macOS, an app that could not be opened is reported instead of shown as opened, an app with " -" in its name is seen as running, and two apps with the same name can share a profile.
- Netwend Tunnel is stopped when its start cannot be recorded, and is not taken as started when another program answers on its port.
- The proxy keeps accepting connections after the system ran out of room for them.

## [0.4.0] - 2026-12-18

### Changed

- The Overview is about the whole connection: its status, response time and path follow the wider internet, and Discord only while the Discord route is chosen or on. The wider internet comes first among the checks, and the window opens on the route last chosen there, or Off the first time.
- The window texture starts at 20% strength instead of 50%, so it is lighter at first. Settings saved by an earlier version keep their strength.

## [0.3.0] - 2026-12-17

### Changed

- Discord is offered and checked only when it is installed or has a profile: without it, the Overview has no Discord route, and the status, path and checks follow the wider internet instead of reporting that Discord doesn't answer.

### Fixed

- On Windows, Discord is found, so the Discord route and the app picker work, and Netwend starts its newest version after it updates.
- A check answered by a server with another site's certificate says so plainly, instead of showing the raw certificate error.
- Times in the connection check show one decimal place.
- On Windows, the screens say "this computer" instead of "this Mac".
- On Windows, choosing apps for a profile lists the programs in the Start menu, by their shortcut names, so profiles for chosen apps can be made there.
- On Windows, Netwend recognizes apps that are already open when the user name or the app's folder has letters such as "ü" or "ı", and offers to restart them through the route instead of reporting them as opened.
- On Windows, the tools Netwend runs for its tests and settings, such as `ping`, `tracert` and PowerShell, no longer open console windows.
- Proxy on the Overview works on Windows: it points the current user's proxy settings at Netwend Tunnel and puts them back when you disconnect, instead of failing with "only supported on macOS".

## [0.2.0] - 2026-12-17

### Added

- Netwend Tunnel: without the Cloudflare WARP app, a profile for chosen apps goes through Cloudflare's WARP network with a client bundled in Netwend, once you agree to Cloudflare's terms and register it. `netwend warp` shows its state and `netwend warp register` registers it.
- Proxy on the Overview sends the whole internet through Netwend Tunnel by pointing the macOS proxy settings at it, and puts them back when you disconnect. Profiles can use it with `route = "tunnel"`.
- Opening a profile's apps offers to restart an app that is already open without the route, so it takes the route.

### Changed

- The Overview offers five routes: Off, Discord, Apps, Proxy and WARP. Discord gets a profile of its own on macOS; Apps opens the apps you choose there, such as Google Chrome. Without the WARP app, WARP says what it needs instead of being grayed out.
- Profiles comes second in the sidebar, after the Overview; the shortcuts follow the new order.
- Profiles and routes say that voice connects directly instead of saying it is not carried.

### Fixed

- The grain texture shows in the light theme too; it barely showed on light surfaces.

## [0.1.1] - 2026-12-17

### Fixed

- Discord in a profile for chosen apps goes through the profile's route again: it no longer restarts itself without it after checking for updates.
- A WARP profile that something else turned off no longer shows as on with no way to connect, and **Connect again** appears when WARP drops.

## [0.1.0] - 2026-12-17

### Added

- Desktop app for macOS and Windows, with a menu bar or notification area icon that shows whether a connection is up.
- Profiles that send chosen apps, or the whole computer, through Cloudflare WARP or a local proxy, and put every setting back when turned off.
- Monitor: latency, jitter, packet loss and the 95th percentile to several hosts at once, and a latency-under-load (bufferbloat) test with a grade.
- Network: interface, router ping, DHCP, DNS, MTU, tunnels, the public address and location, the largest packet that passes, and open ports on any host.
- Route: the routers on the way to a host, and where delay starts.
- DNS: compare resolvers, switch this Mac's DNS servers and put them back, and turn on encrypted DNS (DNS over HTTPS) with a macOS profile.
- Diagnostics: connection checks, timing tests, and clearing the DNS and local network caches after a warning that says what each does.
- Settings: light, dark or system theme; the window texture and its strength; what the close button does; opening at login; English and Turkish, following the system's language.
- About: the maker, and whether a newer release is out on GitHub.
- The `netwend` command line: status, profiles, DNS and encrypted DNS, and network diagnostics.

[Unreleased]: https://github.com/tedem/netwend/compare/v0.5.2...HEAD
[0.5.2]: https://github.com/tedem/netwend/compare/v0.5.1...v0.5.2
[0.5.1]: https://github.com/tedem/netwend/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/tedem/netwend/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/tedem/netwend/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/tedem/netwend/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/tedem/netwend/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/tedem/netwend/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/tedem/netwend/releases/tag/v0.1.0
