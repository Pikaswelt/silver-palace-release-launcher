#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

echo "=== Silver Palace Release Launcher (Linux Installer) ==="

if ! command -v mpv >/dev/null 2>&1 && ! command -v vlc >/dev/null 2>&1 && ! command -v ffplay >/dev/null 2>&1; then
    echo "Tip: For smooth fullscreen playback, install 'mpv' (e.g. sudo apt install mpv / sudo pacman -S mpv)."
fi

if command -v cargo >/dev/null 2>&1; then
    echo "Rust/Cargo found — building native Linux binary..."
    (cd "$SCRIPT_DIR" && cargo build --release)
    "$SCRIPT_DIR/target/release/silver-palace-launcher" --install
else
    echo "Cargo not found — installing Python 3 version..."
    python3 "$SCRIPT_DIR/linux/silver_palace_launcher.py" --install
fi

echo ""
echo "Done! To test immediately:"
if [ -x "$HOME/.local/bin/silver-palace-launcher" ]; then
    echo "  $HOME/.local/bin/silver-palace-launcher --test"
else
    echo "  python3 $HOME/.local/share/silver-palace-release-launcher/silver_palace_launcher.py --test"
fi
