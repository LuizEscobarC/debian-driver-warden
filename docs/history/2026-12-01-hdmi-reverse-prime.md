# 2026-12-01 — External HDMI display not detected and wireless keyboard lag

Diagnosed in a separate Claude Code session and folded into the governance afterwards.

## HDMI

- **Symptom:** an external LG monitor on HDMI was not recognized.
- **Cause:** the G15 HDMI port is wired to the NVIDIA GPU, while X renders on the Intel GPU (modesetting).
  The NVIDIA outputs were not attached to X, so only `eDP-1` and `DP-1` existed.
- **Fix:** `xrandr --setprovideroutputsource NVIDIA-G0 modesetting && xrandr --auto`. The monitor came up as
  `HDMI-1-0` at 1920x1080, 100 Hz.
- **Persistence:** `~/.config/autostart/nvidia-hdmi.desktop`, versioned as `config/nvidia-hdmi.desktop`.
- **Side effect:** that session also suggested `nvidia-drm modeset=1`, later concluded it was unnecessary, but
  the file had already been created. It caused the freeze described in
  `2026-12-01-nvidia-modeset-freeze.md`. Reverse PRIME on X11 does **not** need modeset.
- **Detection:** `/analyze` fails when a display is plugged in (DRM connector connected) but not active in X,
  and warns when the NVIDIA provider exists without the autostart entry.

## Keyboard lag (Logitech Nano receiver, 046d:c534)

- Drivers correct (`logitech-djreceiver`, `hid_logitech_hidpp`), receiver on USB 2.0 with `power/control=on`,
  Wi-Fi on 5 GHz, keyboard battery level "Normal".
- Remaining suspects: Bluetooth on the same 2.4 GHz band and receiver placement (use a USB extension close to
  the keyboard). If the lag is visual stutter rather than typing delay, see GSP in
  `docs/community-rtx3050-debian13.md`.
- **Detection:** `/analyze` reports HID++ peripheral battery levels, autosuspend on USB input devices and
  Wi-Fi on 2.4 GHz.
