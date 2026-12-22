# Windows-like desktop shortcuts (GNOME)

```bash
scripts/desktop-windows-like.sh
scripts/desktop-windows-like.sh --default-terminal
```

The script installs Kitty from the Debian repositories when it is missing and sets:

| Shortcut | Action |
|---|---|
| Super+D | show the desktop |
| Super+E | open the home folder |
| Alt+Tab | switch windows |
| Super+Tab | switch applications |
| Ctrl+Alt+T | open Kitty |

`--default-terminal` also makes Kitty the `x-terminal-emulator` alternative (asks for the password).

GNOME Terminal sends the same code for Enter and Shift+Enter. Kitty tells them apart, so Shift+Enter inserts a
new line in Claude Code.

The values found on the first run are saved to `~/.local/state/desktop-windows-like/restore.sh`.
To undo the default terminal: `sudo update-alternatives --auto x-terminal-emulator`.
