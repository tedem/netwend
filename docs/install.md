# Installing and removing Netwend

The first start, updates, what works on which system, and how to remove everything again. The downloads are on the [Releases](https://github.com/tedem/netwend/releases/latest) page: the `.dmg` for macOS, and the `-setup.exe` installer or the `.msi` for Windows.

## Opening it the first time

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

## Checking a download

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

## Updates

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
| Changing DNS servers | Yes | Yes |
| Encrypting DNS, when you choose it | Yes, with a profile you install | Windows 11, together with the servers |
| Menu bar or notification area icon, open at login | Yes | Yes |

The icon shows whether a route is on: On Windows, it gets a green dot. Only one
Netwend runs at a time, and opening it again brings its window forward.

macOS is where Netwend is used every day. The Windows build has been tried
far less; please [report](https://github.com/tedem/netwend/issues) what
doesn't work.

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
  Windows drops at the next login. The `netwend` command names its own entry
  `NetwendCommandRestore`.

`netwend.lock` and `starting.lock` there keep the app and the CLI from changing
the same setting at once. An undo record that can't be read is kept as
`<name>.unreadable`, and Netwend says what to check by hand.

It changes system settings only when you ask: the DNS servers, and the proxy
settings while the whole computer is connected, each recorded and put
back. The WARP app's way changes WARP's own settings and puts them back.

**Settings -> Netwend's files** lists those folders with their sizes
and, after you confirm, deletes them and the login item. It stops the running
route first, which puts back what it changed, and turns off opening at login.
It refuses while a DNS change is in place: Restore your DNS servers first. On
Windows, a connection whose adapter is out counts too. When you no longer have
the adapter, delete the folders by hand. The app itself isn't removed.

On Windows, uninstalling the `-setup.exe` version puts your proxy settings and
your DNS servers back. Windows asks for an administrator before the DNS servers
change. Before you uninstall the `.msi`, disconnect, and choose **Restore** on
the **DNS** screen.
