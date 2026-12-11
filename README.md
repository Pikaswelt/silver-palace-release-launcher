# Silver Palace Release Launcher (Windows & Linux)

A lightweight, cross-platform utility for **Windows** and **Linux** that automatically plays the Silver Palace intro video (`Silver-Palace-Intro-Schwarz.mp4`) in **borderless fullscreen** on your **first PC boot after the official Silver Palace global release**, and immediately launches your installed **Silver Palace Launcher** (Standalone or Epic Games / Heroic / Lutris).

## Official Global Release Time
- **Date & Time:** **December 14, 2026 at 11:00 UTC+8** (`03:00 UTC` / `04:00 CET` / `Dec 13 19:00 PST` / `22:00 EST`)
- Before release time, the app exits silently in the background on boot (zero window flash, zero background resource usage).
- After playing once on the first boot post-release, it automatically removes itself from autostart.

## Automatic Launcher Detection

**Windows:**
1. Official **Silver Palace Standalone Launcher** (detected via Windows Registry, common install paths across drives `C:`–`H:`, and Start Menu/Desktop shortcuts)
2. **Epic Games Store version** of Silver Palace (reads `C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests\*.item` and launches directly via `com.epicgames.launcher://apps/...?action=launch&silent=true`)
3. Fallback: **Epic Games Launcher** if installed

**Linux:**
1. **Heroic Games Launcher / Legendary** (native & Flatpak — launches Silver Palace directly via `heroic://launch/legendary/...`)
2. **Lutris** (`lutris:rungame/...`)
3. `.desktop` shortcuts matching Silver Palace
4. Fallback: Heroic Games Launcher or Lutris

## Installation

### Windows
- Download `silver-palace-launcher.exe` from [Releases](https://github.com/Pikaswelt/silver-palace-release-launcher/releases/latest) or double-click `install-windows.bat`.
- The intro video is embedded directly inside the single ~165 KB `.exe` — no extra files or runtime installs required.

### Linux
```bash
chmod +x install-linux.sh
./install-linux.sh
```
If `cargo` is installed, it compiles the native Rust binary; otherwise it automatically installs the zero-dependency Python 3 version and registers XDG autostart. For fullscreen playback on Linux, `mpv`, `vlc`, or `ffplay` is used.

## CLI Options (Windows & Linux)
- `--install` — Installs the launcher and enables autostart
- `--uninstall` — Removes autostart
- `--status` — Displays countdown to release, autostart status, and detected launcher
- `--detect` — Checks which Silver Palace / Epic Games launcher is installed
- `--test` — Plays the fullscreen intro immediately and launches the detected launcher (without consuming the release trigger)
- `--reset` — Resets the "already played" state
