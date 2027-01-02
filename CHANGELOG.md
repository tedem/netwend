# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.10.0] - 2027-01-02

### Added

- When Netwend opens for the first time, it asks whether you want to change your DNS servers. Choose **Keep them**, and nothing changes. **Choose servers** takes you to **DNS**.
- On Windows 11, **Turn off** on **DNS** stops the encryption that Netwend turned on and keeps the servers. `netwend dns set` takes `--no-encryption` for servers without it.

### Changed

- When you choose Cloudflare, Google, Quad9, or AdGuard on **DNS**, Netwend asks whether to use them normally or over HTTPS. Until now, it turned on HTTPS without asking. On macOS, **Normal** also removes an encrypted DNS profile that you installed from Netwend.

### Fixed

- On macOS, an app that Netwend restarts, such as Discord, opens again even when macOS needs a moment to finish closing it. Until now, it could stay closed with an error.
- On Windows 11, choosing the same DNS servers again after you switch connections, such as from a cable to Wi-Fi, encrypts them there too. Until now, encryption stayed off.

## [0.9.0] - 2027-01-02

### Added

- Choosing Cloudflare, Google, Quad9, or AdGuard on **DNS** now also encrypts your DNS lookups, so your network can't read or change them. On Windows 11, this happens together with the servers, and **Restore** puts it back. When HTTPS is blocked, Windows asks without encryption. On macOS, System Settings opens, and you install a profile there.
- On Windows, **DNS** and `netwend dns` say whether the servers in use are encrypted. If you set your servers with 0.8.0 on Windows 11, choose **Turn on encryption** once.

### Fixed

- On Windows, a network adapter that isn't connected when you choose **Restore**, such as one in a dock, gets its DNS servers back later: Connect it, and choose **Restore** again. Until now, Netwend forgot them.
- On Windows, **Restore** no longer sets the DNS servers of one Wi-Fi network for all networks. When Windows doesn't go back to them by itself, Netwend says which they were.
- On Windows, uninstalling the `-setup.exe` version puts your DNS servers back. Before you uninstall the `.msi`, choose **Restore** on **DNS** yourself.
- On Windows, the proxy settings come back at the next login when a shutdown cuts off `netwend start`.
- After you cancel a password dialog, Netwend no longer asks again every few seconds. The reason stays on **Connection**, and **Put them back** asks again.
- When you cancel the password dialog of `netwend stop`, the route is still shown as on, as it is.
- A password dialog you cancel is no longer shown as an error.
- The reason why connecting or disconnecting failed stays on **Connection** until the next try.
- The window no longer freezes while Netwend stops the route before it quits.
- **Tests** shows the address that websites see through Tor or Netwend Tunnel, and not only your own.
- When nothing answers through a route, Netwend no longer blames your network, and suggests what to try.
- With Tor, the connection check waits longer, so a slow answer no longer counts as none.
- While Netwend is off, **Connection** says that your internet works as usual. "Not connected" sounded as if it didn't.
- Chosen apps can reach programs on this computer, such as a local server, while they go through Netwend.
- More error messages are in Turkish.

### Security

- On macOS, other devices on your local network can no longer send UDP traffic through your WireGuard connection. This comes with a newer version of wireproxy.

## [0.8.0] - 2027-01-02

### Added

- On Windows, **DNS** and `netwend dns` now change your DNS servers and put the old ones back, as they do on macOS. Cloudflare, Google, Quad9, and AdGuard replace both the IPv4 and the IPv6 servers. When Windows still asks a server of your network, Netwend says so.

### Fixed

- On Windows, Discord stays connected through Netwend after it updates itself. Until now, the new version started without the connection.
- On Windows, Netwend can restart Discord when it keeps running in the notification area. Until now, it said that Discord didn't quit. Other apps that stay open without a window are ended in the same way.
- The message that an app didn't quit is now in Turkish too.

## [0.7.0] - 2026-12-29

### Breaking changes

- With more than one chosen app, connecting no longer opens them. Open each one from the round button beside the two menus on **Connection**.
- Netwend 0.6.0 and earlier can't read a config with `route = "tor"`, and the app adds a profile named `tor` to the config when it opens. Remove that profile from the file before going back to an older version.
- Netwend no longer reads a config that has `mode = "rule-based"`, a mode that never worked. Before you update, remove that profile, or give it another mode.
- The settings for the window's texture are gone, so it can't be turned off, limited to the sidebar, or made stronger. The whole window has the light texture that was the default, and there is nothing to change in your settings.

### Added

- **Tor** hides your IP address from the sites you open, for the whole computer or only for chosen apps. It needs no account. Voice, video calls, and apps that ignore the system's proxy settings still connect directly and show your address.
- **Checkup** finds out in about a minute why the internet is slow. It looks at your Wi-Fi or cable, your provider, DNS, and your sites, and then says where the trouble is and what you can do about it.
- **Outages**, on **Monitor**, logs when the internet was gone, for how long, and whether the trouble was your Wi-Fi or your provider's line. The log is off until you start it, and it stays on your computer.
- The menu of the icon in the menu bar or notification area connects and disconnects, changes how and what to connect, and opens your chosen apps. On macOS, the menu bar also has a **Connection** menu.
- **Router page** opens your router's own page in your browser. You sign in there yourself, and Netwend never sees the password.
- On macOS, **DNS** opens the page where your browser deletes its cookies.
- **Connection** shows your ping live, on your own connection and through Netwend. For this, Netwend sends Cloudflare up to two small requests a second while that screen is open.
- Cmd+K, or Ctrl+K on Windows, searches everything Netwend can do.

### Changed

- The app has a new look: a round power button on **Connection**, a bar at the top in place of the sidebar, and a new typeface.
- The top bar has buttons for connecting and disconnecting, and for the light and dark look.
- With one chosen app, Netwend asks before the first connection whether to open it, and remembers your answer. You can change it in **Settings**.
- The shortcuts of **Monitor**, **Tests**, and **DNS** are now Cmd+3, Cmd+4, and Cmd+5, or the same keys with Ctrl on Windows. Cmd+2 opens **Checkup**.
- The menu bar icon is redrawn.

### Fixed

- When the WireGuard client had ended by itself, switching between the whole computer and chosen apps no longer leaves you without a connection.

## [0.6.0] - 2026-12-27

### Breaking changes

- Netwend needs macOS 13 or later. On macOS 12 and earlier, don't accept the update that 0.5.2 offers, since the new version doesn't open there. Stay on 0.5.2, or update macOS first.
- The app no longer makes, changes, or starts profiles of your own. They stay in the config file, where you can edit them, and `netwend start --profile NAME` starts them.
- Netwend 0.5.2 and earlier can't read a config that connects the whole computer without a tunnel, or only chosen apps through Netwend Tunnel. Keep this in mind before going back to an older version.

### Added

- Connect without a tunnel: Netwend goes straight to each site and gets past blocks that read the site's name, with no server in between. Your IP address doesn't change, and voice connects directly. It works for the whole computer or only for chosen apps, on macOS and Windows.
- When a site is cut or stays silent, the proxy tries several ways to reach it, unnoticed by the app, and remembers what worked for each site until Netwend stops. A config that already names a strategy keeps it.
- `netwend diagnose strategies` tries a site directly and with each strategy, and names the one that works best on your network.
- Netwend Tunnel can carry only chosen apps even when the WARP app is installed.
- Status also asks the sites you add, up to eight, and says what may help when one doesn't answer.
- A route trace and a load test can be canceled, and test results can be copied as text.
- On macOS, the apps that come with the system, such as Mail and Music, and those in folders, such as Utilities, can be chosen.
- On Windows, a green dot on the icon in the notification area shows that a route is on.
- Each release has the `netwend` command as a download and a list of checksums.

### Changed

- The app has a new interface. **Connection**, its first screen, asks what to connect and how, and has one button. The measuring tools are together on **Tests**, and **Monitor** and **DNS** have screens of their own.
- Discord no longer has a route of its own: It's one of the chosen apps now.
- Only one Netwend runs at a time, and opening it again brings its window forward.
- The DNS comparison asks for well-known sites, so the names no longer tell which apps you use.
- `netwend diagnose dns` is now `netwend diagnose lookup`. The old name still works.
- The app icon, the menu bar icon, and the icon in the notification area are redrawn. On macOS 26 and newer, the app icon follows the dark, clear, and tinted looks.

### Fixed

- Sites whose first address doesn't answer, such as on a network that only pretends to have IPv6, open without a long wait.
- The proxy no longer runs out of open files on macOS, which a single browser could cause.
- Connections whose other end is gone are closed instead of staying open for good.
- Programs that send only a few bytes and then wait for the server can connect through the proxy.
- When a route can't be stopped, quitting says so instead of leaving the settings changed without a word. On macOS, Cmd+Q also asks about the apps that are open through the route.
- The records of the settings to put back are safe when the app and the `netwend` command change them at once. One that can't be read is kept, not dropped.
- When switching profiles fails because WARP can't be put back, the new proxy no longer keeps listening.
- On macOS, Netwend finds the network in use while a VPN is on, so it can change its DNS servers and proxy settings.
- On macOS, Netwend adds its login item only when it runs from a folder it stays in. One added while the app was open from its disk image did nothing.
- On Windows, the proxy settings come back after a restart that cut Netwend off, whatever letters your own proxy's name has.
- On Windows, the network and its DNS servers are found, and ping replies and route traces are read in every language of the system.
- A proxy setup Netwend can't replace and put back is refused with a reason before anything changes: a setup script on Windows, or a proxy with a password on macOS.
- Netwend opens even when its config can't be read.
- An error shows when registering Netwend Tunnel with WARP leaves no registration behind.
- No client process stays behind when Netwend Tunnel stops.
- Restarting a chosen app no longer closes another copy of it, and an app that hands over to an updated copy of itself stays on the route.
- Tests end when a system tool, such as `ping`, hangs.
- Names with letters outside English, such as "ü", can be looked up.
- Netwend offers only updates it can install.
- The window no longer shows for a moment when Netwend opens at login.

### Security

- The config, the WARP registration, and the logs, which can hold a proxy password or keys, are readable only by your user.
- The sign-in a program sends to the proxy no longer goes on to the site.
- On Windows, a program placed next to Netwend can no longer start in place of one of the system's own tools.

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

[Unreleased]: https://github.com/tedem/netwend/compare/v0.10.0...HEAD
[0.10.0]: https://github.com/tedem/netwend/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/tedem/netwend/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/tedem/netwend/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/tedem/netwend/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/tedem/netwend/compare/v0.5.2...v0.6.0
[0.5.2]: https://github.com/tedem/netwend/compare/v0.5.1...v0.5.2
[0.5.1]: https://github.com/tedem/netwend/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/tedem/netwend/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/tedem/netwend/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/tedem/netwend/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/tedem/netwend/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/tedem/netwend/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/tedem/netwend/releases/tag/v0.1.0
