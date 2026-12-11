# Silver Palace Release Launcher (Windows & Linux)

Ein kleines, ressourcenschonendes Programm für **Windows** und **Linux**, das automatisch beim **ersten PC-Start nach dem offiziellen Silver Palace Release** dein Intro-Video (`Silver-Palace-Intro-Schwarz.mp4`) im **Borderless Fullscreen** abspielt und direkt danach den installierten **Silver Palace Launcher** (Standalone oder Epic Games / Heroic / Lutris) startet.

## Offizieller Release-Zeitpunkt
- **Datum & Uhrzeit:** **14. Dezember 2026 um 04:00 Uhr MEZ (CET)** (`11:00 UTC+8` / `03:00 UTC`)
- Vor diesem Zeitpunkt beendet sich das Programm beim PC-Start in <5 ms komplett unsichtbar (kein Fenster, keine CPU-Last).
- Nach dem ersten erfolgreichen Abspielen am Release-Tag trägt es sich automatisch wieder aus dem Autostart aus.

## Automatische Launcher-Erkennung
**Windows:**
1. Offizieller **Silver Palace Standalone Launcher** (über Windows-Registry, Standard-Installationspfade auf `C:`–`H:` sowie Startmenü/Desktop-Verknüpfungen)
2. **Epic Games Store Version** von Silver Palace (liest `C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests\*.item` aus und startet das Spiel direkt per `com.epicgames.launcher://apps/...?action=launch&silent=true`)
3. Fallback: **Epic Games Launcher**, falls installiert

**Linux:**
1. **Heroic Games Launcher / Legendary** (Epic Games nativ & Flatpak — startet Silver Palace direkt per `heroic://launch/legendary/...`)
2. **Lutris** (`lutris:rungame/...`)
3. `.desktop`-Verknüpfungen für Silver Palace
4. Fallback: Heroic Games Launcher oder Lutris

## Installation

### Windows
- Doppelklick auf `install-windows.bat` (oder direkt `silver-palace-launcher.exe` ausführen).
- Das Video ist direkt in die `.exe` eingebettet (~165 KB) — es wird nur eine einzige Datei benötigt!

### Linux
```bash
chmod +x install-linux.sh
./install-linux.sh
```
Falls `cargo` installiert ist, wird das native Rust-Binary gebaut; andernfalls wird automatisch die Python-3-Version eingerichtet. Für Fullscreen-Wiedergabe unter Linux wird `mpv`, `vlc` oder `ffplay` genutzt.

## Befehle (Windows & Linux)
- `--install` — Installiert das Programm und aktiviert den Autostart
- `--uninstall` — Entfernt den Autostart
- `--status` — Zeigt Countdown bis Release, Autostart-Status & erkannten Launcher
- `--detect` — Prüft nur, welcher Launcher erkannt wird
- `--test` — Spielt das Intro sofort im Fullscreen ab und startet den Launcher (ohne den Release-Trigger zu verbrauchen)
- `--reset` — Setzt den "bereits abgespielt"-Status zurück
