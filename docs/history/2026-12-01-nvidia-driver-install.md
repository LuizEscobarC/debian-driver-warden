# 2026-12-01 — Proprietary NVIDIA driver + full audit

## Initial state

| Component | State |
|---|---|
| Debian 13.8, kernel 6.12.118 | up to date |
| Dell BIOS 1.37.0 (2026-09-22) | latest on LVFS |
| Microcode 0x137 (`intel-microcode` 20260925) | up to date |
| Intel UHD (i915) + Mesa 25.0.7 | up to date |
| Wi-Fi, Ethernet, audio, NVMe SSD | firmware up to date |
| **RTX 3050** | **nouveau**, no CUDA |
| Repositories | no `contrib non-free` |

## Actions

1. Added `contrib non-free` to `/etc/apt/sources.list`.
2. `apt update && apt full-upgrade`: nothing pending.
3. Installed `linux-headers-amd64 nvidia-kernel-dkms nvidia-driver firmware-misc-nonfree`
   (98 packages, driver 550.163.01). DKMS generated `/var/lib/dkms/mok.pub` and signed the modules.
4. `mokutil --import /var/lib/dkms/mok.pub` and reboot.

## Incident

On the first reboot the key was **not** enrolled: the MokManager screen went by without confirmation.
Symptom: `nvidia-smi` failed, the GPU had no driver (nouveau blacklisted) and `mokutil --test-key` answered
"not enrolled".

Fix: import the key again and run `mokutil --timeout -1`. On the second reboot the user confirmed Enroll MOK.

## Final state

`nvidia-smi`: RTX 3050 6GB, driver 550.163.01, CUDA 12.4, P8 at 7 W. Driver in use: `nvidia`.
