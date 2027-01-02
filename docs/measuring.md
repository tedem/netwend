# Measuring and DNS

How Netwend finds what is slow, logs outages, and measures the network, and how it changes DNS.

## Finding what is slow

**Checkup** looks at each part of the way to the internet in about a minute:
from this computer to your router, on to your provider, and out to the internet.
It also times DNS, asks your sites, and measures the delay while the line is
busy. Then it says in one sentence where the trouble is, what you can do about
it, and whether the connection is good enough for video calls, games, films, and
browsing.

![Five readings and what Netwend says about each: 180 ms to your router, the trouble is your Wi-Fi; 95 ms to your provider, the trouble is your provider's line; 400 ms to look up a name, the trouble is your DNS server; 300 ms added while downloading, your line slows down when it's busy; 4 Mbit/s of download speed, your line is short on speed](../.github/assets/checkup.png)

The numbers in the picture are examples.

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

## Changing DNS servers

The **DNS** screen, or `netwend dns`, sets the DNS servers of the network
connection the default route uses (such as Wi-Fi), on macOS and Windows.
Netwend changes them only when you ask. When the app opens for the first time,
it asks whether you want to. **Choose servers** then takes you to the screen.

```sh
netwend dns                      # what is in use, and what Restore puts back
netwend dns set cloudflare       # or google, quad9, adguard, automatic, or addresses
netwend dns restore              # put back what was there before the first change
```

Before its first change Netwend writes what the connection had to
`dns-restore.json` in its data folder, so **Restore** works after a restart and
from either the app or the CLI. macOS asks for an administrator password when
needed, and Windows asks for permission. While WARP is connected, it answers
DNS itself, so a change takes effect once WARP is off. A different DNS server
only helps against filtering done through DNS.

On Windows, a connection whose adapter is out, such as one in a dock, gets its
servers back once it's there again and you choose **Restore**. Servers that
Windows kept for one Wi-Fi network only aren't set for all networks: When
Windows doesn't go back to them by itself, Netwend says which they were.

Windows keeps the servers for IPv4 and IPv6 apart. When only the IPv4 ones are
changed, it can still ask your router over IPv6, and a name filtered there stays
filtered. Cloudflare, Google, Quad9, and AdGuard therefore replace both, and the
screen says when a server of your network is still asked.

### Encryption

A network can read and change DNS lookups that aren't encrypted, whichever
server they go to. When you choose Cloudflare, Google, Quad9, or AdGuard, the
app therefore asks whether to turn on DNS over HTTPS as well:

- **Windows 11:** Netwend turns it on in the same step as the servers. On the
  command line, `netwend dns set` does too, unless you add `--no-encryption`.
  Where HTTPS is blocked, Windows goes back to asking without encryption, so
  names still resolve. Windows keeps this for each server and not for each
  connection, and **Restore** puts it back as it was.
- **Windows 10, or a policy that forbids it:** Netwend can't turn it on. The
  screen says that the servers aren't encrypted.
- **macOS:** The app opens a profile in System Settings, and you install it
  there. On the command line, that's `netwend dns encrypted install cloudflare`.
  When you choose one of the four in the app without HTTPS, Netwend removes the
  profile again. Otherwise, it stays, also after **Restore**: Turn it off under
  **Encrypted DNS**.

HTTPS that you turned on yourself in Windows Settings stays on, and Netwend
doesn't ask then. For servers without encryption on Windows, the screen offers
**Turn on encryption**, and for those that Netwend encrypted, **Turn off**.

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
