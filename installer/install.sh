#!/bin/sh
# Installs Spoke for the current user. Run with --uninstall to remove it.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
data=${XDG_DATA_HOME:-$HOME/.local/share}
bin=$HOME/.local/bin
icons=$data/icons/hicolor/scalable/apps

stop_running() {
    if [ -x "$bin/spoke" ] && [ -n "${WAYLAND_DISPLAY:-}" ]; then
        "$bin/spoke" quit
    fi
}

if [ "${1:-}" = "--uninstall" ]; then
    stop_running
    rm -f "$bin/spoke" "$data/applications/spoke.desktop" "$icons/spoke.svg"
    echo "Spoke is removed. Your settings are still in ${XDG_CONFIG_HOME:-$HOME/.config}/spoke."
    exit 0
fi

stop_running
mkdir -p "$bin" "$data/applications" "$icons"
install -m 755 "$here/spoke" "$bin/spoke"
install -m 644 "$here/spoke.desktop" "$data/applications/spoke.desktop"
install -m 644 "$here/spoke.svg" "$icons/spoke.svg"
echo "Installed $bin/spoke"

case ":$PATH:" in
    *":$bin:"*) ;;
    *) echo "Add $bin to your PATH, or use the full path in your shortcut." ;;
esac
for program in wl-copy grim slurp wpctl curl; do
    command -v "$program" >/dev/null || echo "Optional program not found: $program"
done
echo "Next, set a shortcut: https://github.com/danny19862025/spoke#set-a-shortcut"
