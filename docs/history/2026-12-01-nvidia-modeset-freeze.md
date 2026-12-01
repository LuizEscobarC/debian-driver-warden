# 2026-12-01 — Freeze: NVIDIA driver oops on ACPI events (modeset=1)

## Symptom

The laptop froze completely (frozen screen, no response) and had to be powered off with the button.

## Diagnosis

The user was not in the `adm` group, so the kernel log was read with `pkexec journalctl -b -1 -k`.

Sequence in the boot that froze:

| Time | Event |
|---|---|
| 13:22 | 3 `WARNING`s in `nv_drm_revoke_modeset_permission [nvidia_drm]` when Xorg starts (repeated at every login) |
| 14:33:18 | `BUG: unable to handle page fault` → **oops** in `rm_acpi_notify [nvidia]`, workqueue `kacpi_notify` |
| 14:36:58 | `watchdog: BUG: soft lockup - CPU#13 stuck for 23s` |
| 14:37 → 14:38 | growing lockups (49 s, 75 s, 101 s, 127 s) until the full freeze |

Direct cause: driver 550.163.01 crashes while handling ACPI notifications from the Dell firmware, most likely GPU
power-limit changes. Kernel memory gets corrupted and the cores lock up one after another.

## Correlation

| Boot | `modeset=1` | ACPI oops | nvidia-drm WARNING | soft lockup |
|---|---|---|---|---|
| 12:52, 12:55 | no | 0 | 0 | 0 |
| *13:11:42: `/etc/modprobe.d/nvidia-drm-modeset.conf` created* | | | | |
| 13:12 | yes | 4 | 29 | 0 |
| 13:23 (froze) | yes | 5 | 62 | 5 |
| 14:39 | yes | 2 (30 s after boot) | 29 | 0 |
| *file removed + `update-initramfs -u`* | | | | |
| 14:50, 14:51 | no | 0 | 0 | 0 |

`modeset=1` had been suggested by another session for HDMI; the same session later concluded it was not needed,
because HDMI works through `xrandr --setprovideroutputsource` (reverse PRIME).

## Fix

```bash
sudo mv /etc/modprobe.d/nvidia-drm-modeset.conf /root/nvidia-drm-modeset.conf.bak
sudo update-initramfs -u
sudo reboot
```

## Prevention

- `CLAUDE.md` rule 10: never enable `nvidia-drm modeset=1` with a driver older than 580; stay on X11.
- `governance guard` blocks writing `nvidia-drm modeset=1` (modprobe or GRUB) with a driver older than 580.
- `governance analyze`:
  - ❌ when modeset is configured with a driver older than 580;
  - ❌ when `/proc/sys/kernel/tainted` shows an oops (D) or soft lockup (L), which needs no root;
  - ❌ for oops/lockup/`rm_acpi_notify`/Xid in the journal of the current or previous boot;
  - ⚠️ when the previous boot did not shut down cleanly.
- The user was added to the `adm` group to read logs without root.

## Pending

Confirm stability after a few hours of use, moving the laptop and plugging/unplugging the charger. If the oops
returns without modeset, the next options are `nvidia-powerd` (takes over power events) and driver 580+, which
requires a different kernel.
