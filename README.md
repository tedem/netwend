# Netwend

![Netwend: See how your connection behaves on macOS and Windows](.github/assets/social-preview.png)

Netwend shows why your internet is slow, and it can send chosen apps, or the
whole computer, through Cloudflare WARP or the Tor network.

![What Netwend does, in six drawings: It finds what slows you down, shows your ping live, gives chosen apps another way through WARP or Tor, hides your IP address from sites, logs when the internet was gone, and compares DNS servers](.github/assets/features.png)

![Safe by design, in four drawings: Netwend leaves your games alone, with no game memory read, no game files changed, and no drivers; puts your proxy settings back after you disconnect; collects nothing about you, with no account and no tracking; and has all of its code on GitHub for anyone to check](.github/assets/safety.png)

## Download

**[Download the latest version](https://github.com/tedem/netwend/releases/latest)**

- **macOS 13 or later** (Apple silicon and Intel): Open the `.dmg`, and drag Netwend into Applications.
- **Windows 10 and 11** (64-bit): Run the `-setup.exe` installer.

The builds aren't signed yet, so your system warns you the first time.
[Here is how to open it](docs/install.md#opening-it-the-first-time).

## How it looks

<table>
  <tr>
    <td>
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset=".github/assets/source/screenshot-dark.png">
        <img src=".github/assets/source/screenshot-light.png" alt='The "Connection" screen: The whole computer is connected without a tunnel, and the ping of your own connection and of Netwend is beside the round power button'>
      </picture>
    </td>
    <td>
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset=".github/assets/source/monitor-dark.png">
        <img src=".github/assets/source/monitor-light.png" alt='The "Monitor" screen: a live chart of the connection time over two minutes, with the lowest time, the highest time, and the loss above it and a list of hosts below it'>
      </picture>
    </td>
  </tr>
</table>

The numbers in the pictures are examples.

## Good to know

- **Nothing changes by itself.** Netwend changes only what you ask it to,
  and every change it makes can be undone.
- **Nothing is sent to Netwend's servers.** There are none.
- **Tor hides your address, but it doesn't make you anonymous.** Voice and video
  calls still connect directly. [What it hides, and what it doesn't](docs/connecting.md#tor-hiding-your-ip-address).
- **Results depend on your network.** Nothing here is a guarantee.

> [!NOTE]
> **Can Netwend get you a VAC ban?** We don't expect it to, but only Valve could
> promise that. Valve Anti-Cheat [looks for cheats](https://help.steampowered.com/en/faqs/view/571A-97DA-70E9-FF74),
> and Netwend doesn't read a game's memory, change its files, or install a
> driver. When you play, use **Chosen apps**, and leave Steam and your games
> unticked: [Steam's terms](https://store.steampowered.com/subscriber_agreement/)
> forbid hiding where you live, for example with a proxy.

## Learn more

- [Installing, updates, and removing](docs/install.md)
- [Ways to connect](docs/connecting.md)
- [Measuring, outages, and DNS](docs/measuring.md)
- [Command line and config](docs/cli.md)
- [Building it yourself](docs/development.md)
- [Contributing](CONTRIBUTING.md)

Netwend is free software under the [MIT License](LICENSE).
