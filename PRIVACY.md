# Privacy

Wick has no account, no telemetry, no analytics, and no crash reporting.

## Network requests

Wick contacts GitHub Releases only for updates. Scoop installs skip these requests.

| Host | When | Sends |
| --- | --- | --- |
| `github.com` (and GitHub's release download host it redirects to) | Two minutes after launch, then at most once a day, or when you click **Check for updates**. Turn the daily check off in **Settings → Updates**. | A standard HTTPS request for `latest.json`, and the update archive only when you choose to install. Nothing about you, your apps, or your settings. |

## What Wick reads

All on your computer, never sent anywhere:

- **Power assertions** from macOS (`IOPMCopyAssertionsByProcess`), the same list `pmset -g assertions` shows, to list what else keeps the Mac awake.
- **Running processes**: names, executable paths and parent process. Wick scans processes for app and command triggers and the app picker. It also checks which processes hold power assertions or agent sessions.
- **Agents**: opening Settings checks `~/.claude/settings.json`, `~/.codex/config.toml` and, when needed, `~/.codex/hooks.json` for Wick's hooks. Wick uses `CLAUDE_CONFIG_DIR` and `CODEX_HOME` if set in its environment. Connected agents pass hook events to Wick locally.
- **Displays and screen lock**: whether an external display is connected for a display trigger, and whether the screen is locked when pause on lock is on.
- **Power source**: on battery or power, charge level, Low Power Mode.
- **Lid state**: whether closing the lid would sleep the Mac, from `IOPMrootDomain`.
- **Activity**, only while a network or CPU trigger is on: total bytes sent and received per network adapter, and total CPU time, every 5 seconds. Only the totals; never what is sent, where, or by which app.

## What Wick writes

- `~/Library/Application Support/com.abulkosim.wick/settings.json` (`%APPDATA%\com.abulkosim.wick\` on Windows): your settings, triggers (app names and paths, command names) and the time of the last update check. On macOS and Linux, only your user can read it (0600). A damaged file is kept as `settings.json.bak-<time>` before any reset.
- `~/Library/Application Support/com.abulkosim.wick/history.json`: time awake per day in milliseconds for the last 30 days. On by default. Turn it off or clear it in Settings → History. A damaged file is set aside as `history.json.bak-<time>`.
- `~/Library/Application Support/com.abulkosim.wick/status.json`: the current session, for `wick status`. Rewritten on every change.
- `agents/` beside `status.json`: hooks, `wick hold` and `wick run` write a file per session. It can contain the session ID, label, working directory, process ID and start time, working or waiting state and timestamps. Wick removes [expired holds](docs/agents.md#holds) when it reads them.
- **Settings → Agents → Connect** adds hooks to the agent files above and marks Wick's Codex hooks trusted in `config.toml`. Wick backs up existing files once with the suffix `.wick-backup`. **Disconnect** removes Wick's hooks and leaves the backups.
- `~/Library/LaunchAgents/Wick.plist`, only if you turn on **Launch at login**.
- A sleep assertion named `Wick: …` while it keeps the Mac awake. macOS releases it when Wick quits or crashes.

On Windows, a power request named after the session while Wick keeps the PC awake; Windows clears it when Wick exits.

On Linux, settings, history and status live in `~/.local/share/com.abulkosim.wick/` or `$XDG_DATA_HOME/com.abulkosim.wick/` if set. Holds always live in `~/.local/share/com.abulkosim.wick/agents/`. Launch at login writes `~/.config/autostart/Wick.desktop`. While awake, Wick holds desktop and systemd-logind inhibitors named `Wick: …`; they end when Wick exits. Wick reads power and lid state from `/sys`, `/proc` and logind, process names from `/proc`, and other inhibitors from logind, GNOME or KDE, all locally.

Wick needs no special permissions to keep the computer awake and never changes power settings. On Linux the `.deb` and `.rpm` install updates through `pkexec`, which asks for your password.
