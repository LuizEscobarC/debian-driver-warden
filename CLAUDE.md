# Driver and firmware governance — Debian 13 (trixie)

This repository governs how Claude Code analyzes and updates the drivers, firmware and packages of this
machine. Reply to the user in Brazilian Portuguese. Everything committed to this repository — code,
documentation, commit messages, report text — is written in **English**. Commits carry no AI attribution
trailers.

## Target machine

- Dell G15 5530 · Intel i7-13650HX · Intel UHD (i915) + NVIDIA RTX 3050 6GB Laptop (hybrid, reverse PRIME)
- Intel Wi-Fi (iwlwifi) · Realtek Ethernet (r8169) · Intel SOF audio · Logitech Unifying receiver
- **Secure Boot is ENABLED**: every DKMS module must be signed with `/var/lib/dkms/mok.pub`, enrolled in MOK.
- Session: **GNOME on Xorg (X11)**. Wayland is not supported with the current driver (see rule 10).

## Build first

The hooks, skills and the weekly timer call the release binary. After cloning or changing code:

```bash
cargo build --release && cargo test --workspace
```

If `target/release/governance` is missing, the hooks fail open (Claude Code reports a hook error and runs the
command), so rebuild before doing anything risky.

## Mandatory workflow

| User request | Do |
|---|---|
| analyze, check, audit, "what is wrong" | skill `/analyze` (read only) |
| update drivers/system/firmware | skill `/update` (simulate → confirm → apply → reboot → `/analyze`) |
| install/check dev tools (docker, direnv, postgres client...) | `/analyze`, then `/update`; edit `config/workstation.json` for new tools |
| laptop hot, fans quiet or "not spinning" | `/analyze`; if `Thermal profile` warns, ask the user, then `governance thermal --yes` |
| machine froze / crashed | `/analyze` with journal access; an `NVIDIA ACPI crash` finding: `governance driver`, then `governance update --apply --nvidia-acpi-patch` (do **not** use `--nvidia-open` on kernel 6.12.118: it does not build) |
| keyboard backlight off / not red | `/analyze`; if `Keyboard backlight` warns, ask the user, then `governance keyboard` |
| which driver / wrong driver / driver for another machine | `governance driver`; on an unknown case follow rule 16 |

Every `analyze` and `update --apply` ends by telling the user **what was fixed, what is still pending and what
is new** on the machine (comparison with `reports/latest-snapshot.json`). Always relay that summary to the user.

## Rules

1. **Simulate before applying.** `governance update` without flags is always the first step.
2. **Root only through `governance update --apply`**, which re-executes itself with `pkexec` (graphical
   password prompt). Claude Code's `!` prefix has **no TTY**, so `! sudo -v` does not work.
3. **Firmware (BIOS/SSD/EC)** only with explicit, separate authorization and only on AC power
   (`--apply --firmware`). Never flash with `fwupdmgr` directly.
4. **Never** disable Secure Boot or shim validation to "fix" a driver. Sign and enroll the key instead.
5. **Never** read, copy or commit private keys (`/var/lib/dkms/mok.key`).
6. Only claim success after verifying (`/analyze` status ✅ or a working `nvidia-smi`).
7. Reports and history **without serial numbers, e-mails or hostnames**. `reports/` is not committed.
8. Drivers only from official Debian repositories: no NVIDIA `.run` installers, PPAs or piped remote scripts.
9. **Do not install a `trixie-backports` kernel** while the NVIDIA driver is older than 580: kernel 6.16+
   cannot build driver 550. `governance guard` blocks it.
10. **Do not enable `nvidia-drm modeset=1`** (neither in `/etc/modprobe.d/` nor in GRUB) with a driver older
    than 580. On this laptop it crashed the driver on ACPI events and **froze the system** (2026-12-01).
    Consequence: stay on X11, because Wayland requires modeset. `governance guard` blocks it.
11. Module tweaks (`PreserveVideoMemoryAllocations`, `EnableGpuFirmware`, `nvidia-powerd`) **only when there
    is a symptom**. ℹ️ items in the report are not problems. See `docs/community-rtx3050-debian13.md`.
12. Third-party repositories (e.g. Pritunl) only with a pinned key fingerprint
    (see `docs/history/2026-12-01-pritunl-client.md`).
13. History rewrites and force pushes to `main` are blocked by the organization hook: the user runs them
    (with `--force-with-lease` pinned to the expected remote commit).
14. **Never overwrite `.claude/settings.json`**: it is shared with the ai-first harness. Change it only through
    `config/settings-migration.jq` (incremental, idempotent), and only the user applies it (organization hook).
15. Home tools (nvm, uv, rustup) are only **checked**: their installers are remote scripts, which rule 8 and the
    guard forbid. The report prints the install hint; the user installs them.
16. **Unknown-case rule (whole project):** when any part of the harness meets a case its rules do not cover,
    diagnose it, recommend to the user, and **open a contribution** (branch `unknown-case/<topic>`, domain rule
    with tests, `docs/history/` entry, pull request). Never fix it only on this machine. See `CONTRIBUTING.md`.
17. A change that needs a reboot is **not in effect** until the user reboots: say so first, and do not start other
    work on a machine that is still crashing.

`governance guard` (PreToolUse) blocks dangerous commands and `governance audit` (PostToolUse) appends every
Bash command to `.claude/logs/audit.jsonl`. Both are wired in `.claude/settings.json`.

## Code conventions

- Clean Architecture with horizontal slices: `domain` ← `application` ← `infrastructure` ← `presentation`.
  Cargo enforces the dependency rule; never add an inner → outer dependency. See `docs/architecture.md`.
- DDD bounded contexts in `domain`: `diagnostics`, `update`, `policy`, `audit`, `scheduling`, `workstation`, `thermal`, `driver`, `keyboard`.
- Business rules live in the domain and are unit tested there. Infrastructure only collects facts.
- No comments in code: names carry the intent. Small functions, SOLID, OO where it fits, functional otherwise.
- New check = new fact type implementing `Assessable` + new `Source` adapter + one line in
  `crates/presentation/src/composition.rs`. Nothing else changes (open/closed).
- New guard rule = one entry in `crates/domain/src/policy/rules.rs` plus allow/block cases in its tests.

## Known problems (lessons learned)

Community-reported problems for this GPU on Debian 13, with sources, are in
`docs/community-rtx3050-debian13.md`. Read it before diagnosing video, HDMI, suspend or GPU performance.

- **Laptop freezes (frozen screen, cursor still moves, only the power button works):** look for an `Oops` in
  `rm_acpi_notify [nvidia]`. Root cause: the proprietary module's ACPI notify handler is not reentrant and
  kernel 6.8+ runs notifications in parallel. It happens with and without `modeset=1` (7 freezes on 2026-12-01
  evening with modeset off; the morning's modeset diagnosis was only an aggravating factor). The open module
  (`--nvidia-open`) does **not** build on Debian kernel 6.12.118 and left the machine without a driver once; the
  tool now rolls back failed switches. Fix applied on 2026-12-01: a mutex around `rm_acpi_notify`
  (`--nvidia-acpi-patch`). Fallback: `--nvidia-off` (Intel only, HDMI off). See
  `docs/history/2026-12-01-nvidia-acpi-freezes.md`.
  `/analyze` detects crashes through `/proc/sys/kernel/tainted` (no root) and the journal (`adm` group).
- **modprobe.d precedence:** when two files define `install <module>`, modprobe runs the one from the file that sorts
  first. A plain `blacklist` does not stop Debian's `install nvidia modprobe -i nvidia-current` rule.
- **Reading logs as root:** `pkexec` works (graphical prompt). For the boot that froze use
  `journalctl -b -1 -k`. The user is in the `adm` group since 2026-12-01 (effective after a new login;
  until then run `sg adm -c '...'`).
- **Group checks with `grep adm`** also match `lpadmin`. Use `id -nG | tr ' ' '\n' | grep -x adm`.
- **No kernel log access looks like "no errors".** `/analyze` reports a warning instead.
- **HDMI not detected:** the G15 HDMI port is wired to the NVIDIA GPU. On X11 run
  `xrandr --setprovideroutputsource NVIDIA-G0 modesetting && xrandr --auto`. To persist, copy
  `config/nvidia-hdmi.desktop` to `~/.config/autostart/`. This does **not** require `modeset=1`.
- **NVIDIA driver does not load after install and `mokutil --test-key` says "not enrolled":** the MokManager
  blue screen timed out (~10 s) or "Continue boot" was chosen; the pending request is consumed anyway.
  Re-import the key and run `mokutil --timeout -1` so the screen waits. `governance update --apply` does this.
- `mokutil --test-key` exits non-zero even when the key is enrolled: inspect the output, not the exit code.
- `mokutil --list-new` shows nothing without root. A pending enrollment exists if
  `/sys/firmware/efi/efivars/MokNew-*` exists.
- After switching from nouveau, nouveau is blacklisted: if the nvidia module fails, the GPU has **no driver**
  (the screen keeps working through the Intel GPU).
- **Fans "not working" on the G15:** they spin, but in the `balanced` profile the embedded controller holds them
  near 50% even at 100°C. `performance` lets them ramp (66% → 92% measured). `dell_smm` exposes no manual
  `pwm*_enable`, so the platform profile is the only control. Do not judge fans from a single reading: spikes last
  seconds, which is why the thermal source samples for several seconds.
- **Organization-managed hooks** also run on every Bash call. They block literal raw-disk commands, piped
  remote scripts, force pushes to `main` and multi-line or file-based commit messages. Build risky test
  strings from pieces, write documentation with the file tools, and commit with several single-line `-m`.
