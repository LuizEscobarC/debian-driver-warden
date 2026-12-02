# 2026-12-01 (evening) — Repeated freezes: NVIDIA ACPI notify crash, root cause

## Symptom

From 18:51 on the laptop froze again and again (keyboard, windows and clicks frozen, mouse cursor still moving)
and had to be powered off: 7 unclean boots in about two hours, some of them 4–10 seconds after power-on.

## Evidence

Every frozen boot has the same kernel trace, with `nvidia-drm modeset` **disabled** and in both the `balanced`
and `performance` platform profiles:

```
BUG: kernel NULL pointer dereference / unable to handle page fault
 vfree / _nv047303rm / _nv045319rm / _nv047280rm / _nv014163rm / _nv045458rm
 rm_acpi_notify [nvidia]
 acpi_ev_notify_dispatch
 acpi_os_execute_deferred      (workqueue kacpi_notify)
```

| Boot | Duration | Oops in `rm_acpi_notify` | Clean shutdown |
|---|---|---|---|
| 14:51 → 18:55 | 4 h (oops at 18:51) | yes | no |
| 19:04, 19:13 | ~2.5 min each | yes (10 s after boot) | no |
| 20:52, 21:03 | 0.5–5 min | yes (4 s after boot) | no |

## Root cause

Since kernel 6.8 ACPI notify handlers run in parallel. The proprietary module's `rm_acpi_notify` is not reentrant,
so two firmware notifications arriving together (the Dell firmware sends GPU power-limit notifications) corrupt the
driver's memory. The cursor keeps moving because it is a hardware sprite; the compositor and input handling stop.

The morning's conclusion — `nvidia-drm modeset=1` caused the freeze — was a coincidence of timing. Modeset made the
crash more frequent at most; removing it did not fix it.

Community reports with the same trace and the same laptop model:
[NVIDIA forum (580.178.04, parallel ACPI handlers)](https://forums.developer.nvidia.com/t/580-178-04-oops-in-rm-acpi-notify-on-kernel-6-8-acpi-notify-handlers-now-run-in-parallel-crash-on-every-boot-on-battery/385856),
[Fedora, Dell G15 5530](https://discussion.fedoraproject.org/t/after-installing-nvidia-drivers-fedora-randomly-freezes-and/142833),
[Arch, open module fixed it](https://bbs.archlinux.org/viewtopic.php?id=293400),
[NVIDIA forum, 550 freezes](https://forums.developer.nvidia.com/t/series-550-freezes-laptop/284772/20).

## Fix

Still open. The community-recommended route (the open kernel module) does not build on this kernel, see below.
After another freeze at 21:29 (same trace, 17 minutes into the boot) the user chose to **turn the NVIDIA GPU off**
for now rather than patch the driver: `governance update --apply --nvidia-off` (Intel only, HDMI off, reversible
with `--nvidia-on`). The community mutex patch in `nv-acpi.c` remains the candidate fix.

### Attempt 1: open kernel module — failed to build

`governance update --apply --nvidia-open` removed `nvidia-kernel-dkms` and installed `nvidia-open-kernel-dkms`,
whose DKMS build failed against Debian kernel 6.12.118:

```
nvidia/nv-pci.c:237:9: error: too few arguments to function ‘pci_resize_resource’
```

The Debian point release changed `pci_resize_resource()` and the open module 550.163.01 has not caught up (the
proprietary module of the same version builds fine). The machine was left with no installable NVIDIA module and a
half-configured package that made `apt-get full-upgrade` fail. Do not reboot in that state.

The tool was fixed (`bb9b97e`): a half-installed flavor is detected and repaired before `full-upgrade` even without
options, and a failed switch reinstalls the previous flavor. `governance update --apply` then restored
`nvidia-kernel-dkms`, built and signed it for 6.12.118.

Alternatives considered: a community mutex patch in `nv-acpi.c` (unofficial, must be redone on every driver
update) and waiting for a fixed proprietary driver.

### Attempt 2: turning the GPU off — applied late

`--nvidia-off` was implemented and handed to the user, but it did not run; the machine froze again at 22:10. It was
then applied at 22:27 without an immediate reboot, and the still-loaded driver froze the machine at 22:35. The boot
of 22:36 was the first one without the NVIDIA module, and it stayed clean. Lesson (rule 17): a change that needs a
reboot is not in effect until the reboot.

### Attempt 3: newer packages — nothing to install

`trixie-backports` carries 550.163.01-4~bpo13+1. Its changelog since -2 only backports build fixes for Linux 6.16
and 6.17; there is no ACPI change and no fix for the open module's `pci_resize_resource` build error.

### Fix applied: lock around `rm_acpi_notify`

```c
static DEFINE_MUTEX(warden_acpi_notify_lock);
...
    mutex_lock(&warden_acpi_notify_lock);
    rm_acpi_notify(pNvAcpiObject->sp, NV_STATE_PTR(nvl), event_type);
    mutex_unlock(&warden_acpi_notify_lock);
```

The handler runs on the `kacpi_notify` workqueue (process context) and shares one `sp` stack between calls, which is
why two parallel notifications corrupt memory. The patched source was first built in a scratch copy (all five
modules, exit 0), then installed through DKMS with a rollback script, signed with the enrolled MOK key, and the
NVIDIA modules were re-enabled. Verified before reboot: the installed `nvidia-current.ko.xz` contains the lock
symbol and is signed by the DKMS key.

Pending: confirm after the reboot that the driver loads (`nvidia-smi`) and that no oops appears under normal use.

## Governance changes

- `governance driver` decides the driver by rules and, for unknown cases, builds a contribution brief (rule 16).
- `update --apply --nvidia-acpi-patch` applies the lock with rollback and reapplies it after driver upgrades.
- `--nvidia-off` / `--nvidia-on` as the fallback.

- `NvidiaFlavor` in the domain; `--nvidia-open` / `--nvidia-proprietary` switch flavors in one apt transaction.
- `governance analyze` adds an `NVIDIA ACPI crash` failure with the fix when a crash goes through `rm_acpi_notify`.
- `CLAUDE.md` corrected: modeset is no longer described as the root cause.
