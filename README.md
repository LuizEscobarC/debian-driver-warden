# debian-driver-warden

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Governance for **Claude Code** to analyze and update the drivers, firmware and packages of a Debian 13
(trixie) laptop, with rules, guards and an audit trail. It covers the hard case of a hybrid NVIDIA GPU with
**Secure Boot enabled**.

Tested on a Dell G15 5530 (i7-13650HX, Intel UHD + RTX 3050 6GB Laptop). The checks are generic, but the rules
learned on this machine (driver 550, modeset, Dell ACPI events) are documented as such: adapt `CLAUDE.md` and
the domain rules to your hardware before relying on them.

The tooling is a single Rust binary, `governance`, built from a Cargo workspace organized as Clean
Architecture horizontal slices with DDD bounded contexts (see [docs/architecture.md](docs/architecture.md)).

## Quick start

```bash
sudo apt install rustc cargo          # Debian packages, Rust 1.85
cargo build --release
cargo test --workspace
./target/release/governance analyze
./target/release/governance schedule install   # optional weekly analysis
```

## Commands

| Command | What it does |
|---|---|
| `governance analyze [--output FILE \| --directory DIR] [--notify]` | Read-only self-analysis. Markdown report plus **what was fixed, what is still pending and what is new** since the previous analysis; exit code 0 up to date, 1 warnings, 2 failures |
| `governance update` | Simulation: shows the plan, upgradable packages, NVIDIA driver state and firmware |
| `governance update --apply [--firmware] [--no-nvidia] [--no-workstation] [--nvidia-open \| --nvidia-proprietary] [--nvidia-off \| --nvidia-on] [--nvidia-acpi-patch]` | Diagnoses the machine, applies the plan as root (re-executes itself through `pkexec`; firmware only on AC power), diagnoses again and prints **what was fixed on this machine** |
| `governance guard` | Claude Code PreToolUse hook: blocks dangerous Bash commands (exit 2) |
| `governance audit` | Claude Code PostToolUse hook: appends each Bash command to `.claude/logs/audit.jsonl` |
| `governance driver [--ask]` | Identifies the right NVIDIA driver from the GPU, kernel, installed and available versions and known defects. Known cases are decided by tested rules; an unknown case prints a contribution brief and, with `--ask`, consults Claude (exit code 3) |
| `governance thermal [--yes] [--set PROFILE]` | Measures temperature and fans for ~10 s; when the CPU reaches 90°C with the fans below 75% of their maximum and a `performance` platform profile exists, asks to switch (`powerprofilesctl set performance`) and measures again |
| `governance schedule install\|remove` | Weekly analysis via a systemd user timer, with a desktop notification on issues |

With Claude Code, open the repository and use the skills `/analyze` and `/update`.

## What the analysis covers

| Area | Checks |
|---|---|
| System | Debian, kernel, model, BIOS, CPU, microcode, memory, session, TPM |
| PCI / USB | every device and its driver; interfaces without a driver; autosuspend on keyboards/mice |
| NVIDIA GPU | driver in use, kernel vs driver (6.16+ needs 580+), backports kernel, modeset, suspend, GSP, Dynamic Boost |
| Displays | display plugged in but dark in X (reverse PRIME), HDMI autostart |
| Audio | ALSA cards, PipeWire default sink/source |
| Network | Wi-Fi band and signal, hard-blocked radios, Bluetooth |
| Peripherals | webcam, touchpad, Logitech keyboard/mouse battery |
| Power | battery health and cycles, AC, platform profile, temperatures, fans |
| Cooling | peak temperature and fan load sampled over a few seconds, platform profile, fans that do not ramp up |
| Storage | NVMe model/firmware/temperature, SMART availability, root usage |
| Boot | Secure Boot, MOK key enrollment, DKMS modules, kernel headers |
| Packages | non-free-firmware, pending upgrades, apt cache age, firmware packages, old kernels, LVFS firmware |
| Workstation | packages from `config/workstation.json`, Docker engine/plugins/group/service, user tools (nvm, Node, uv, cargo), direnv shell hook, `~/.ssh` permissions, git identity and `includeIf` targets |
| Logs | kernel taint (no root needed), oops/lockups/NVIDIA Xid in current and previous boot, unclean shutdown, firmware load failures, kernel errors, failed systemd units |

Known-harmless kernel messages (`iwl-debug-yoyo.bin`, Logitech HID++ `0x08`) are filtered out.

## What was fixed on this machine

Every analysis stores a snapshot of its findings in `reports/latest-snapshot.json` and compares itself with
the previous one, so the user always sees the effect of a change:

```
Compared with the analysis of 2026-12-01 14:40:
✅ Fixed: 5
  - Kernel crashes: 9 crash(es)/lockup(s) in the previous boot involving the NVIDIA driver → no longer reported
  - NVIDIA modeset: nvidia-drm modeset=1 with driver 550.163.01 froze this laptop → modeset disabled, x11 session
  - ...
⚠️ Still pending: 0
❌ New problems: 0
```

`update --apply` diagnoses before and after applying and prints the same summary under
**What was fixed on this machine**. Fixes that need a reboot (a new driver, an enrolled MOK key) show up as fixed
in the first `governance analyze` after rebooting. The same section is added to the Markdown report.

## NVIDIA driver crashes on ACPI notifications

Since kernel 6.8 the kernel dispatches ACPI notifications in parallel, and the proprietary NVIDIA module's
`rm_acpi_notify` is not reentrant: on laptops whose firmware sends GPU power notifications (observed on the Dell
G15 5530 with driver 550), it corrupts memory and the desktop freezes while the mouse cursor still moves.
`governance analyze` recognizes the crash and recommends the open kernel module, same driver version, from Debian:

```bash
./target/release/governance update --apply --nvidia-open        # switch, then reboot
./target/release/governance update --apply --nvidia-proprietary # switch back
```

The switch installs `nvidia-open-kernel-dkms` and removes `nvidia-kernel-dkms` in one apt transaction; the
DKMS module is signed with the already enrolled MOK key, so no new enrollment is needed. On Debian kernel 6.12.118
the open module 550.163.01 does **not** build; a failed switch is rolled back automatically.

### The fix: serialize the notifications

```bash
./target/release/governance driver                               # explains the decision for this machine
./target/release/governance update --apply --nvidia-acpi-patch   # then reboot
```

The patch adds a mutex around `rm_acpi_notify` in the DKMS source (`nvidia/nv-acpi.c`), rebuilds and signs the
module with the enrolled MOK key. The original file is kept as `nv-acpi.c.warden-orig`; if the build fails the
original is restored and rebuilt. The request is remembered in `/etc/debian-driver-warden/nvidia-acpi-patch`, so a
driver upgrade that overwrites the source gets the patch again on the next `update --apply`. It is a community
workaround, not an NVIDIA fix.

Newer packages do not help yet: `trixie-backports` 550.163.01-4 only fixes builds for kernels 6.16/6.17.

Alternatively, the NVIDIA GPU can be turned off (Intel only; on the G15 the HDMI port goes dark
because it is wired to the NVIDIA GPU):

```bash
./target/release/governance update --apply --nvidia-off   # then reboot
./target/release/governance update --apply --nvidia-on    # undo, then reboot
```

`--nvidia-off` writes `/etc/modprobe.d/00-debian-driver-warden-nvidia-off.conf` (it must sort before Debian's
`nvidia.conf`, because modprobe runs the first `install` rule it finds), lets the idle GPU power down through a
udev rule and regenerates the initramfs. Packages stay installed.

## Cooling: fans that do not ramp up

On some laptops (observed on the Dell G15 5530) the embedded controller keeps the fans at about half speed in the
`balanced` platform profile even when the CPU reaches its thermal limit. Measured on that machine:

| Profile | CPU fan | GPU fan | CPU temperature |
|---|---|---|---|
| `balanced` | ~1,500–1,900 RPM (≈ 50%) | ~1,750–2,150 RPM | 72–100°C with spikes |
| `performance` | ~2,400 RPM and rising with load | ~2,700 RPM | 68–72°C at the same load |

`governance analyze` samples temperature and fans for a few seconds and warns when the CPU peaks at 90°C or more
while every fan stays below 75% of its maximum. `governance thermal` asks before switching to `performance`
(`--yes` answers for you, `--set balanced` reverts). The choice persists across reboots through
power-profiles-daemon; expect more fan noise and a little more battery drain.

## Development workstation

`config/workstation.json` declares what a general-purpose Debian development machine should have. Edit it to
match yours: nothing in it is specific to one project.

| Key | Meaning |
|---|---|
| `packages` | apt packages that must be installed (`update --apply` installs the missing ones) |
| `docker` | Docker packages and the group the user must belong to (checked, not installed) |
| `repositories` | third-party apt repositories, each with the packages it provides and a **pinned key fingerprint**; added only when one of its packages is missing, aborted when the downloaded key does not match |
| `user_tools` | tools installed in the user's home (nvm, Node, uv, cargo): checked by path or command, with an install hint. They are never installed automatically, because their installers are remote scripts |

Besides installing packages, `update --apply` fixes `~/.ssh` permissions (700 on the directory, 600 on private
files, no group/other write on public ones) and appends the `direnv` hook to `~/.bashrc` or `~/.zshrc` (with a
timestamped backup) so `.envrc` files load. When elevated through `pkexec`/`sudo`, these checks and fixes target
the invoking user's home, not root's, and files written there are handed back to that user.

## What `update --apply` does

1. Adds `contrib non-free` to the Debian repositories (with a timestamped backup of `sources.list`) and the
   third-party repositories needed by missing workstation packages (key fingerprint verified).
2. `apt-get update` and `apt-get full-upgrade`, then installs the missing workstation packages.
3. With an NVIDIA GPU: installs `nvidia-driver`, `nvidia-kernel-dkms`, kernel headers and firmware, then rebuilds DKMS.
4. Fixes insecure `~/.ssh` permissions and hooks `direnv` into the login shell.
5. With Secure Boot and an unenrolled DKMS key: queues the key in MOK with a random one-time password and
   disables the MokManager timeout so the blue screen waits for the user.
6. Refreshes LVFS metadata; with `--firmware` and AC power, flashes firmware.
7. Diagnoses the machine again and prints what was fixed, what is still pending and what is new.
8. Reports whether a reboot is needed and prints the MOK instructions.

The log goes to `/var/log/debian-driver-warden/` (mode 0600, it may contain the one-time MOK password).

## Guard rules

`governance guard` blocks: raw disk/partition tools, recursive removal of system directories, destructive MOK
changes, UEFI boot entry changes, EFI variable writes, firmware flashing outside `governance update`, removal
of kernel/bootloader/driver packages, backports kernels with a driver older than 580, `nvidia-drm modeset=1`
with a driver older than 580, NVIDIA `.run` installers, and external repositories or piped remote scripts.

## Secure Boot + NVIDIA: the manual step

After `update --apply` the machine shows the blue **Perform MOK management** screen at reboot:
**Enroll MOK → Continue → Yes → password → Reboot**. Never choose "Continue boot".

## Claude Code settings are merged, never overwritten

`.claude/settings.json` is shared with other tooling (for example the ai-first harness hooks and MCP
permissions). The committed file already wires `governance guard` and `governance audit`. When a checkout still
has the settings from the bash era, merge instead of copying:

```bash
jq -f config/settings-migration.jq .claude/settings.json > .claude/settings.json.new \
  && mv .claude/settings.json.new .claude/settings.json
```

`config/settings-migration.jq` changes only what belongs to this project: it removes permissions for the retired
bash scripts, adds the `governance` permissions without duplicates and points the legacy `guarda.sh` /
`auditoria.sh` hook entries to `governance guard` / `governance audit`. Every other key, hook and permission is
kept, and running it twice changes nothing.

## Documentation

- [CLAUDE.md](CLAUDE.md) — rules, workflow, code conventions and lessons learned
- [docs/architecture.md](docs/architecture.md) — layers, bounded contexts, how to extend
- [docs/community-rtx3050-debian13.md](docs/community-rtx3050-debian13.md) — community issues and fixes, with sources
- [docs/history/](docs/history/) — every intervention on this machine

## Contributing

Issues and pull requests are welcome; see [CONTRIBUTING.md](CONTRIBUTING.md), in particular the **unknown-case
rule**: a case the rules do not cover is contributed back as a rule with tests. Keep the conventions in [CLAUDE.md](CLAUDE.md): English only, no code
comments, business rules in `domain` with unit tests, `cargo build --release` without warnings and
`cargo test --workspace` green.

## License

[MIT](LICENSE). The tool runs privileged operations (package upgrades, MOK enrollment, firmware flashing) only
after a simulation and an explicit `--apply`; use it at your own risk.
