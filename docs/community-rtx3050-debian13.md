# RTX 3050 Laptop + Debian 13: community issues and fixes

Research done on 2026-12-01 (NVIDIA forums, Debian wiki, ArchWiki, Dell community, GitHub). Almost everything
is user reports, not official documentation: test before applying.

State of this machine on that date: Debian 13.8, kernel 6.12.118, `nvidia-driver` 550.163.01 (proprietary),
GNOME on X11, Secure Boot enabled.

## 1. A backports kernel breaks driver 550 — CRITICAL

Kernel 6.16+ requires driver 580+, because the 550 DKMS module no longer builds. Installing the
`trixie-backports` kernel while keeping the default driver leaves the GPU without a driver.

- **Rule:** stay on the trixie 6.12 kernel while using driver 550. `governance guard` blocks it.
- Source: [NVIDIA forum: kernel 6.17 on Debian Trixie](https://forums.developer.nvidia.com/t/nvidia-driver-compatibility-with-linux-kernel-6-17-debian-trixie/354354)

## 2. HDMI wired to the NVIDIA GPU (reverse PRIME)

On the Dell G15 the HDMI port is driven by the NVIDIA GPU. With the main screen on the Intel GPU
(modesetting), the NVIDIA outputs must be attached to X at every login:

```
xrandr --setprovideroutputsource NVIDIA-G0 modesetting && xrandr --auto
```

- Versioned in `config/nvidia-hdmi.desktop`. Install with `cp config/nvidia-hdmi.desktop ~/.config/autostart/`.
- If the external display turns **off** with this command (reported by some users), the alternative is
  `sudo nvidia-xconfig --prime`: the NVIDIA GPU renders everything, at a higher battery cost.
- Wayland needs `nvidia-drm modeset=1`. **On this machine, with driver 550, modeset=1 caused freezes**
  (oops in `rm_acpi_notify`), so it was removed and the session stays on X11.
  See `docs/history/2026-12-01-nvidia-modeset-freeze.md`.
- Sources: [NVIDIA README (RandR 1.4)](https://download.nvidia.com/XFree86/Linux-x86_64/595.84/README/randr14.html),
  [Debian Wiki: NVIDIA Optimus](https://wiki.debian.org/NVIDIA%20Optimus),
  [reverse PRIME](https://forums.developer.nvidia.com/t/the-all-new-outputsink-feature-aka-reverse-prime/129828)

## 3. Black screen after resume (550.163.01 + Debian 13 + X11)

There is a report with exactly this driver. On this machine the `nvidia-suspend/resume/hibernate` services are
enabled but `PreserveVideoMemoryAllocations=0`.

- **If it happens:** create `/etc/modprobe.d/nvidia-pm.conf` with
  `options nvidia NVreg_PreserveVideoMemoryAllocations=1`, run `update-initramfs -u` and reboot.
- The community is split: for some users `=0` is what fixes it. Only change it when there is a symptom.
- Source: [Monitor doesn't wake after suspend, 550.163.01 Debian 13](https://forums.developer.nvidia.com/t/monitor-doesnt-wake-after-suspend-driver-550-163-01-on-debian-13-with-x11/346248)

## 4. Desktop stutter with the GSP firmware

RTX 30xx users report desktop stutter with GSP enabled.

- **If it happens:** `options nvidia NVreg_EnableGpuFirmware=0`. It only works with the **proprietary**
  module; the open module always uses GSP.
- Sources: [open-gpu-kernel-modules #777](https://github.com/NVIDIA/open-gpu-kernel-modules/issues/777),
  [KDE lag on 555](https://forums.developer.nvidia.com/t/major-kde-plasma-desktop-frameskip-lag-issues-on-driver-555/293606/1),
  [nvidia-tweaks](https://github.com/ventureoo/nvidia-tweaks)

## 5. Dell G15 5530: GPU power drops to 30 W

The Intel ISS motion sensor (`intel_ish_ipc`) makes the firmware drop the GPU from 95 W to 30 W when the laptop
is moved. Games fall to about 30 FPS and `nvidia-smi -pl` does not help.

- Source: [GitHub issue](https://github.com/CyberMXSP/DELL-G15---Throttled-Profile-Manager-Linux-/issues/1)
- Related: `nvidia-powerd` (Dynamic Boost, up to 95 W) is in the repository but not installed. The freeze on
  2026-12-01 happened while the driver was handling ACPI notifications that are likely these power-limit
  changes; `nvidia-powerd` is the next thing to try if it ever happens again without modeset.

## 6. Other notes

- **Fans, keyboard lighting and performance modes:** `alienware-wmi` / `dell-smm` in the kernel; the `awcc`
  tool ([ArchWiki G15 5530](https://wiki.archlinux.org/title/Dell_G15_5530)).
- **Open kernel module** (`nvidia-open-kernel-dkms`): recommended for RTX 30xx, but no practical gain here and it
  cannot disable GSP ([Debian Wiki](https://wiki.debian.org/NvidiaGraphicsDrivers)).
- **Security:** driver CVE fixes ship through `trixie-security`
  ([guide](https://www.progressiverobot.com/2026/04/01/debian-13-nvidia-open-gpu-kernel-modules-vulnerability-patch-remediation/)).
- **Wireless keyboard/mouse lag (Logitech receiver):** first the battery, then 2.4 GHz interference (2.4 GHz
  Wi-Fi, Bluetooth, USB 3 ports), then USB autosuspend. `/analyze` checks all three.
- [NVIDIA forum: Debian 13 laptop driver not loading](https://forums.developer.nvidia.com/t/cant-get-nvidia-driver-to-work-on-deabian-13-rt-laptop/353618),
  [Dell community: G15 5530 Ubuntu 24.04 HDMI](https://www.dell.com/community/en/conversations/linux-general/dell-g15-5530-ubuntu-2404-lts-issues/66b0867658ef9a642bc2a6ca),
  [NVIDIA suspend fix gist](https://gist.github.com/bmcbm/375f14eaa17f88756b4bdbbebbcfd029)
