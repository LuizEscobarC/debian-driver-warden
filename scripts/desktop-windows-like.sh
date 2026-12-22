#!/usr/bin/env bash
set -euo pipefail

media=org.gnome.settings-daemon.plugins.media-keys
wm=org.gnome.desktop.wm.keybindings
slot=/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/kitty/
backup="${XDG_STATE_HOME:-$HOME/.local/state}/desktop-windows-like/restore.sh"

save() {
  printf 'gsettings set %s %s %q\n' "$1" "$2" "$(gsettings get "$1" "$2")"
}

command -v kitty >/dev/null || pkexec apt-get install -y kitty

if [ ! -e "$backup" ]; then
  mkdir -p "$(dirname "$backup")"
  {
    save "$wm" show-desktop
    save "$wm" switch-windows
    save "$wm" switch-applications
    save "$media" home
    save "$media" custom-keybindings
  } >"$backup"
fi

gsettings set "$wm" show-desktop "['<Super>d']"
gsettings set "$wm" switch-windows "['<Alt>Tab']"
gsettings set "$wm" switch-applications "['<Super>Tab']"
gsettings set "$media" home "['<Super>e']"

gsettings set "$media.custom-keybinding:$slot" name 'Kitty'
gsettings set "$media.custom-keybinding:$slot" command 'kitty'
gsettings set "$media.custom-keybinding:$slot" binding '<Control><Alt>t'

current=$(gsettings get "$media" custom-keybindings)
case "$current" in
  *"'$slot'"*) ;;
  "@as []" | "[]") gsettings set "$media" custom-keybindings "['$slot']" ;;
  *) gsettings set "$media" custom-keybindings "${current%]}, '$slot']" ;;
esac

if [ "${1:-}" = "--default-terminal" ]; then
  pkexec update-alternatives --set x-terminal-emulator /usr/bin/kitty
fi

echo "Done. Restore the previous shortcuts with: bash $backup"
