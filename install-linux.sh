#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

echo "=== Silver Palace Release Launcher (Linux Installer) ==="

if ! command -v mpv >/dev/null 2>&1 && ! command -v vlc >/dev/null 2>&1 && ! command -v ffplay >/dev/null 2>&1; then
    echo "Hinweis: Für flüssige Fullscreen-Wiedergabe wird 'mpv' empfohlen (z.B. sudo apt install mpv / sudo pacman -S mpv)."
fi

if command -v cargo >/dev/null 2>&1; then
    echo "Rust/Cargo gefunden — kompiliere natives Linux-Binary..."
    (cd "$SCRIPT_DIR" && cargo build --release)
    "$SCRIPT_DIR/target/release/silver-palace-launcher" --install
else
    echo "Cargo nicht gefunden — installiere Python-3-Version..."
    python3 "$SCRIPT_DIR/linux/silver_palace_launcher.py" --install
fi

echo ""
echo "Fertig! Zum sofortigen Testen:"
if [ -x "$HOME/.local/bin/silver-palace-launcher" ]; then
    echo "  $HOME/.local/bin/silver-palace-launcher --test"
else
    echo "  python3 $HOME/.local/share/silver-palace-release-launcher/silver_palace_launcher.py --test"
fi
