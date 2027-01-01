<p><img src="docs/images/icon.png" alt="" width="72" /></p>

# Wick

**Keeps your computer awake.** On demand, for a set time, while an app or command is running, or while Claude Code or Codex works, and lets it sleep when they wait for you. A quiet menu bar app for macOS, and a tray app for Windows and Linux.

[![CI](https://github.com/Abulkosim/wick/actions/workflows/ci.yml/badge.svg)](https://github.com/Abulkosim/wick/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Abulkosim/wick)](https://github.com/Abulkosim/wick/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Abulkosim/wick/total)](https://github.com/Abulkosim/wick/releases)
[![Platforms](https://img.shields.io/badge/platform-macOS%2012%2B%20%C2%B7%20Windows%2010%2F11%20%C2%B7%20Linux-747a87)](docs/install.md)
[![MIT license](https://img.shields.io/badge/license-MIT-747a87)](LICENSE)

[Download](https://github.com/Abulkosim/wick/releases/latest) · [Install](#install) · [What it does](#what-it-does) · [Privacy](#privacy) · [Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md)

<p>
  <a href="docs/images/demo.mp4"><img src="docs/images/demo.gif" alt="Wick in the menu bar: one click starts 15 minutes and the candle burns down; Claude Code starts working and keeps the Mac awake after the 15 minutes end; when it finishes, a notification says the Mac can sleep again" width="720" /></a>
</p>

The 15 minutes are sped up. [Watch it as MP4](docs/images/demo.mp4).

<p>
  <img src="docs/images/popover-light.png" alt="Wick awake while the network is busy, with network and CPU triggers and 3h 12m awake today" width="300" />
  <img src="docs/images/others-dark.png" alt="Wick in dark mode listing caffeinate, Google Chrome and zoom.us as also keeping the Mac awake" width="300" />
  <img src="docs/images/linux-xfce.png" alt="Wick on Linux: the popover under the candle in an Xfce panel, awake for two hours" width="240" />
</p>

- **One click.** Pick 15 minutes, an hour, two hours, a time to stop, a custom length up to 7 days, or until stopped. The menu bar candle burns down as the time runs out.
- **While something runs.** "Stay awake while **Xcode** is running", or **claude**, **codex**, **ffmpeg**, **xcodebuild**, or while the network or CPU is busy. Also on power, on a schedule, or with an external display (Mac and Linux).
- **While agents work.** Connect Claude Code or Codex in Settings → Agents. Wick keeps the computer awake while one works and lets it sleep when it finishes or waits for you.
- **Says what else is awake.** "caffeinate · Started by claude", "Google Chrome · Playing audio". No more `pmset -g assertions`.

## Install

Open the [latest release](https://github.com/Abulkosim/wick/releases/latest). Under **Assets**, match the end of the filename to your platform.

| Platform | File ending |
| --- | --- |
| macOS 12+ · Apple Silicon and Intel | `_universal.dmg` |
| Windows 10/11 x64 | `_x64-setup.exe` or `_x64_en-US.msi` |
| Linux x86_64 · Ubuntu 22.04, Debian 12, Fedora 36 and newer | `_amd64.AppImage`, `_amd64.deb` or `.x86_64.rpm` |
| Linux arm64 · same distributions | `_aarch64.AppImage`, `_arm64.deb` or `.aarch64.rpm` |

**Homebrew** (macOS):

```sh
brew install --cask abulkosim/tap/wick
```

**Scoop** (Windows):

```powershell
scoop bucket add wick https://github.com/Abulkosim/wick
scoop install wick/wick
```

Builds are not signed with an Apple Developer ID or a Windows publisher certificate, so the first launch shows a warning.

**macOS.** Drag Wick to Applications and open it. When **“Wick” Not Opened** appears, click **Done**, then **System Settings → Privacy & Security → Open Anyway**. Wick lives in the menu bar, with no Dock icon.

**Windows.** Run the `-setup.exe`. On **Windows protected your PC**, click **More info → Run anyway**. If Smart App Control blocks Wick, there is no **Run anyway** option.

**Linux.** `chmod +x` the AppImage and run it, or `sudo apt install ./Wick_*.deb` / `sudo dnf install ./Wick-*.rpm`. The candle sits in the panel's tray; on GNOME without the [AppIndicator extension](https://extensions.gnome.org/extension/615/appindicator-support/), Wick opens as a window.

Step by step, updates and uninstall: [docs/install.md](docs/install.md).

Wick checks daily for updates, verifies the signature and installs only when you choose. Settings → Updates shows the installed version. If you installed with Scoop, use `scoop update wick` instead.

## What it does

| | |
| --- | --- |
| **Sessions** | Until stopped, 15 min, 1 hour, 2 hours, until a time (rolls to tomorrow), or a custom length up to 7 days. Until and Custom open in place, with Cancel. **Add 15 min** extends a timed session. The status and Start or Stop stay at the top while the list scrolls, with a line for the time left. Time left stays right across sleep and in-app updates. |
| **Menu** | Right-click the candle for 15 minutes, 1 hour, 2 hours, until stopped, or Stop. |
| **Keys** | In the popover: 1, 2, 3 for the presets, 0 until stopped, S to start or stop, + to add 15 minutes. Arrow keys move between the durations. Esc cancels Until or Custom and goes back from Settings. ⌘, opens Settings and ⌘Q quits (Ctrl on Windows and Linux). Tooltips show the keys. |
| **Display** | Keeps only the system awake by default. **Keep display on** also asks the system to keep the screen awake. |
| **Triggers** | Stay awake while a command runs, while the network or CPU is busy (until it's quiet for 2 minutes), on power, or on a weekly schedule. Also while an app runs (Mac) or an external display is connected (Mac and Linux). With no manual session, Stop pauses active triggers until they end. |
| **Also awake** | Lists other apps keeping your Mac or Linux computer awake and why. On Mac, this includes audio playback and `caffeinate` started by a tool. |
| **Battery** | On battery power, stops below a level you choose (20% by default), and optionally in Low Power Mode. |
| **Screen lock** | Optionally pauses while the screen is locked and resumes on unlock (Mac and Linux). The candle has no flame while paused. |
| **Lid** | Warns "Closing the lid will sleep your Mac" when that is true, and stays quiet in clamshell mode. |
| **Shortcut** | Record a global shortcut in Settings to start or stop from any app. If a shortcut can't be used or the system refuses it, Settings says so under the field. On Wayland, bind `wick toggle` in your desktop settings. |
| **History** | "Awake today 3h 12m" with a bar per day for the last week. Kept on this computer for 30 days; turn it off or clear it in Settings → History. |
| **Notifications** | "Session ended. Your Mac can sleep again." Turn on **When a trigger or agent ends** for messages like "Xcode quit. Your Mac can sleep again." |
| **Automation** | `wick start`, `wick start 45`, `wick start 16:30`, `wick stop`, `wick toggle`, and `wick status` (JSON). Links: `wick://start?minutes=45`, `wick://start?until=16:30`, `wick://stop`, `wick://toggle`. |

<p>
  <img src="docs/images/settings-light.png" alt="Wick settings: start duration, shortcut, launch at login and Connect buttons for Claude Code and Codex" width="300" />
</p>

## Why Wick

|  | Wick | [Amphetamine](https://apps.apple.com/app/amphetamine/id937984704) | [KeepingYouAwake](https://github.com/newmarcel/KeepingYouAwake) | `caffeinate` |
| --- | :-: | :-: | :-: | :-: |
| macOS | ✓ | ✓ | ✓ | ✓ |
| Windows | ✓ | – | – | – |
| Linux | ✓ | – | – | – |
| One-click start and timed sessions | ✓ | ✓ | ✓ | – |
| Until a set time | ✓ | ✓ | – | – |
| While an app runs | ✓ | ✓ | – | – |
| On power or with an external display | ✓ | ✓ | display only | – |
| While a command-line tool runs (`claude`, `ffmpeg`) | ✓ | Process Discovery | – | `-w pid` or wrap a command |
| While coding agents work, not while they wait for you | ✓ | – | – | – |
| Shows what else keeps the Mac awake | ✓ | – | – | – |
| Battery guard | ✓ | ✓ | ✓ | – |
| Global shortcut | ✓ | ✓ | – | – |
| Closed lid without an external display | – | ✓ (optional admin script) | – | – |
| Open source, free | ✓ | – | ✓ | ✓ |

Wick has no closed-lid mode on purpose. Keeping a closed Mac awake without an external display needs root and a persistent `pmset` change, and a forgotten session overheats a Mac in a bag. Wick tells you when closing the lid will sleep the Mac instead.

## Shortcuts, Raycast and scripts

Homebrew, the `.deb`, the `.rpm`, the Windows installers and Scoop put `wick` on your `PATH`. For an AppImage, use its path in place of `wick`. If you used the Mac DMG, run `alias wick=/Applications/Wick.app/Contents/MacOS/wick` first.

```sh
wick start 45          # 45 minutes
wick start 16:30       # until 16:30
wick toggle
wick status            # {"running":true,"awake":true,"session":{"mode":"for",…},"endsAt":…,"awakeTodayMinutes":192}
wick run -- make test  # awake while the command runs, exits with its code
wick hold render --pid 4242  # awake while process 4242 runs, or until released
wick release render
```

Open Wick before using `wick run` or `wick hold`. Both need **Settings → Agents → Keep awake while agents work** turned on. Wick can take up to a minute to notice the first hold. Holds expire after 24 hours, or 6 hours without a process ID.

In Shortcuts, use **Open URLs** with `wick://start?minutes=60`, `wick://start?until=18:00`, `wick://stop` or `wick://toggle`. Alfred can open the same links.

**Raycast:** the [Wick extension](raycast/) (Keep Awake, Toggle Keep Awake, Keep Awake for, Stop Keeping Awake) shows the current state and today's time awake, and starts a session for up to 7 days or until a time.

## How it works

Wick holds a standard power assertion, `PreventUserIdleSystemSleep`, or `PreventUserIdleDisplaySleep` with **Keep display on**. You can see it in `pmset -g assertions` as `Wick: awake until 16:30`. macOS ties the assertion to Wick's process, so quitting or a crash releases it. Wick never changes power settings.

On Windows it's a power request (`powercfg /requests`). On Linux, Wick asks the desktop and systemd-logind to inhibit sleep. Check the logind lock with `systemd-inhibit --list`.

## Privacy

No account, no telemetry, no analytics. Wick contacts GitHub Releases only to check for updates and download the ones you choose. Settings and history stay on your computer (by default, `~/Library/Application Support/com.abulkosim.wick/` on macOS, `%APPDATA%\com.abulkosim.wick` on Windows, `~/.local/share/com.abulkosim.wick/` on Linux). Details: [PRIVACY.md](PRIVACY.md). Vulnerabilities: [SECURITY.md](SECURITY.md).

## Develop

Run from source, preview every state in a browser, and run the tests: [CONTRIBUTING.md](CONTRIBUTING.md). Wick shares its design system with [Margin](https://github.com/Abulkosim/margin): [docs/design.md](docs/design.md).

## License

[MIT](LICENSE)
