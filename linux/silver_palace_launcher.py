#!/usr/bin/env python3
"""
Silver Palace Release Launcher (Linux zero-dependency fallback).
Global Release: 2026-12-14 11:00:00 UTC+8 (03:00:00 UTC / 04:00:00 MEZ)
"""

import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

RELEASE_TIMESTAMP_UTC = 1797217200  # 2026-12-14T03:00:00Z
APP_NAME = "silver-palace-release-launcher"


def state_dir() -> Path:
    xdg = os.environ.get("XDG_STATE_HOME", "").strip()
    if xdg:
        return Path(xdg) / APP_NAME
    return Path.home() / ".local" / "state" / APP_NAME


def autostart_file() -> Path:
    xdg = os.environ.get("XDG_CONFIG_HOME", "").strip()
    base = Path(xdg) if xdg else Path.home() / ".config"
    return base / "autostart" / f"{APP_NAME}.desktop"


def triggered_flag() -> Path:
    return state_dir() / "triggered.flag"


def video_path() -> Path:
    here = Path(__file__).resolve().parent
    candidates = [
        here / "Silver-Palace-Intro-Schwarz.mp4",
        here.parent / "assets" / "Silver-Palace-Intro-Schwarz.mp4",
        state_dir() / "Silver-Palace-Intro-Schwarz.mp4",
    ]
    for c in candidates:
        if c.is_file():
            return c
    return candidates[0]


def contains_silver_palace(text: str) -> bool:
    low = text.lower()
    return any(k in low for k in ("silver palace", "silverpalace", "silver-palace", "silver_palace"))


def flatpak_installed(app_id: str) -> bool:
    if not shutil.which("flatpak"):
        return False
    res = subprocess.run(["flatpak", "info", app_id], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return res.returncode == 0


def detect_launcher():
    home = Path.home()

    # 1. Heroic Games Launcher / Legendary (Epic Games on Linux)
    legendary_files = [
        (home / ".config/heroic/legendaryConfig/legendary/installed.json", False),
        (home / ".var/app/com.heroicgameslauncher.hgl/config/heroic/legendaryConfig/legendary/installed.json", True),
        (home / ".config/legendary/installed.json", False),
    ]
    for path, is_flatpak in legendary_files:
        if path.is_file():
            try:
                data = json.loads(path.read_text(encoding="utf-8"))
                for key, entry in data.items():
                    title = str(entry.get("title", "")) if isinstance(entry, dict) else ""
                    app_name = str(entry.get("app_name", key)) if isinstance(entry, dict) else str(key)
                    if contains_silver_palace(title) or contains_silver_palace(app_name):
                        uri = f"heroic://launch/legendary/{app_name}"
                        if is_flatpak and flatpak_installed("com.heroicgameslauncher.hgl"):
                            return ("Heroic Games Launcher (Epic — Silver Palace)", ["flatpak", "run", "com.heroicgameslauncher.hgl", uri])
                        return ("Heroic Games Launcher (Epic — Silver Palace)", ["xdg-open", uri])
            except Exception:
                pass

    # 2. Lutris
    lutris_dir = home / ".config/lutris/games"
    if lutris_dir.is_dir():
        for f in lutris_dir.iterdir():
            if contains_silver_palace(f.name):
                parts = f.stem.split("-")
                slug = "-".join(p for p in parts if not p.isdigit()) or "silver-palace"
                target = f"lutris:rungame/{slug}"
                if shutil.which("lutris"):
                    return ("Lutris — Silver Palace", ["lutris", target])
                return ("Lutris — Silver Palace", ["xdg-open", target])

    # 3. Desktop entries (.desktop)
    for d in (home / ".local/share/applications", home / "Desktop", Path("/usr/share/applications")):
        if not d.is_dir():
            continue
        for f in d.glob("*.desktop"):
            try:
                content = f.read_text(encoding="utf-8", errors="ignore")
            except Exception:
                continue
            if APP_NAME in content:
                continue
            if contains_silver_palace(content):
                for line in content.splitlines():
                    if line.startswith("Exec="):
                        cmd = line[5:]
                        for token in ("%U", "%u", "%F", "%f"):
                            cmd = cmd.replace(token, "")
                        cmd = cmd.strip()
                        if cmd:
                            return (f"Desktop Launcher ({f})", ["sh", "-c", cmd])

    # 4. Fallback: Heroic or Lutris
    if shutil.which("heroic"):
        return ("Heroic Games Launcher (Epic Games)", ["heroic"])
    if flatpak_installed("com.heroicgameslauncher.hgl"):
        return ("Heroic Games Launcher Flatpak (Epic Games)", ["flatpak", "run", "com.heroicgameslauncher.hgl"])
    if shutil.which("lutris"):
        return ("Lutris", ["lutris"])

    return None


def play_fullscreen(video: Path):
    if not video.is_file():
        print(f"[Video] Nicht gefunden: {video}", file=sys.stderr)
        return
    v = str(video)
    players = [
        ("mpv", ["mpv", "--fs", "--ontop", "--no-osc", "--no-osd-bar", "--really-quiet", "--keep-open=no", v]),
        ("vlc", ["vlc", "--fullscreen", "--play-and-exit", "--no-video-title-show", "--no-osd", "--quiet", v]),
        ("ffplay", ["ffplay", "-fs", "-autoexit", "-loglevel", "quiet", v]),
        ("gst-play-1.0", ["gst-play-1.0", "--fullscreen", v]),
        ("celluloid", ["celluloid", "--mpv-fs", v]),
        ("totem", ["totem", "--fullscreen", "--quit", v]),
    ]
    for binary, cmd in players:
        if shutil.which(binary):
            res = subprocess.run(cmd)
            if res.returncode == 0:
                return
    if shutil.which("xdg-open"):
        subprocess.Popen(["xdg-open", v])
        time.sleep(4)


def run_sequence(is_test: bool):
    if not is_test:
        state_dir().mkdir(parents=True, exist_ok=True)
        triggered_flag().write_text(json.dumps({"triggered": True, "triggered_at_unix": int(time.time())}) + "\n")
        if autostart_file().exists():
            autostart_file().unlink(missing_ok=True)

    play_fullscreen(video_path())

    found = detect_launcher()
    if found:
        label, cmd = found
        print(f"Starte Launcher: {label}")
        subprocess.Popen(cmd, start_new_session=True)
    else:
        print("Kein Silver Palace Launcher / Heroic / Lutris gefunden.", file=sys.stderr)


def cmd_install():
    target_dir = Path.home() / ".local" / "share" / APP_NAME
    target_dir.mkdir(parents=True, exist_ok=True)
    script_dst = target_dir / "silver_palace_launcher.py"
    if Path(__file__).resolve() != script_dst.resolve():
        shutil.copy2(__file__, script_dst)
    script_dst.chmod(0o755)

    vid_src = video_path()
    if vid_src.is_file():
        vid_dst = target_dir / "Silver-Palace-Intro-Schwarz.mp4"
        if vid_src.resolve() != vid_dst.resolve():
            shutil.copy2(vid_src, vid_dst)

    af = autostart_file()
    af.parent.mkdir(parents=True, exist_ok=True)
    af.write_text(
        "[Desktop Entry]\n"
        "Type=Application\n"
        "Name=Silver Palace Release Launcher\n"
        "Comment=Plays the Silver Palace intro on release day and launches the game\n"
        f'Exec=python3 "{script_dst}" --autostart\n'
        "Terminal=false\n"
        "X-GNOME-Autostart-enabled=true\n",
        encoding="utf-8",
    )
    print(f"Autostart eingerichtet: {af}")
    cmd_status()


def cmd_status():
    now = int(time.time())
    if now < RELEASE_TIMESTAMP_UTC:
        diff = RELEASE_TIMESTAMP_UTC - now
        d, rem = divmod(diff, 86400)
        h, rem = divmod(rem, 3600)
        m = rem // 60
        countdown = f"Noch {d} Tage, {h} Std., {m} Min. bis Release"
    else:
        countdown = "Release-Zeitpunkt erreicht!"
    found = detect_launcher()
    launcher_str = found[0] if found else "Noch nicht gefunden"
    print(
        "Silver Palace Global Release:\n"
        "• 14. Dezember 2026 um 04:00 Uhr MEZ (11:00 UTC+8 / 03:00 UTC)\n"
        f"• Status: {countdown}\n"
        f"• Autostart aktiv: {'Ja' if autostart_file().exists() else 'Nein'}\n"
        f"• Bereits abgespielt: {'Ja' if triggered_flag().exists() else 'Nein'}\n"
        f"• Erkannter Launcher: {launcher_str}"
    )


def main():
    mode = sys.argv[1] if len(sys.argv) > 1 else ""
    if mode == "--autostart":
        if triggered_flag().exists() or int(time.time()) < RELEASE_TIMESTAMP_UTC:
            return
        time.sleep(2)
        run_sequence(False)
    elif mode in ("--test", "--now"):
        run_sequence(True)
    elif mode == "--install":
        cmd_install()
    elif mode == "--uninstall":
        autostart_file().unlink(missing_ok=True)
        triggered_flag().unlink(missing_ok=True)
        print("Autostart entfernt.")
    elif mode == "--detect":
        found = detect_launcher()
        print(f"Erkannter Launcher: {found[0]}" if found else "Kein Launcher gefunden.")
    elif mode == "--reset":
        triggered_flag().unlink(missing_ok=True)
        print("Trigger-Status zurückgesetzt.")
    else:
        cmd_status()


if __name__ == "__main__":
    main()
