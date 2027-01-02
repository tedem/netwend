# Connecting

What the **Connection** screen does, and what each way of connecting carries, hides, and changes.

## The first screen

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
  [strategy](cli.md#config). It doesn't get past blocked IP addresses, and it hides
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
[checkup](measuring.md#finding-what-is-slow).

The icon in the menu bar or notification area does this without the window:
Its menu connects and disconnects, changes how and what to connect, and opens
your chosen apps. While connected, another answer there counts right away.
On macOS, the **Connection** menu at the left of the menu bar has the same
while Netwend is in front.

## The whole computer

On macOS, Netwend sets the web and secure web proxies of the active network
service, and on Windows the current user's proxy settings. What was there is
kept in `system-proxy-restore.json` and goes back when you disconnect, quit, or
after a crash the next time Netwend opens. A shutdown can cut Netwend off
before it's done, so connecting this way adds a login item that puts the
settings back at the next login, without a window, and that does nothing when
nothing is left. On Windows, `netwend start` adds one too. The `-setup.exe`
version puts them back when it's uninstalled too; with the `.msi`, disconnect
first.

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

## Chosen apps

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
