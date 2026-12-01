---
name: update
description: Governed update of packages, drivers (including the NVIDIA driver via DKMS with Secure Boot) and firmware of this Debian machine. Use when the user asks to update drivers, the system, the graphics card, BIOS or firmware.
---

# /update — governed update

Follow the steps **in order**. Never skip the simulation.

1. **Before:** run `/analyze` to record the initial state.
2. **Simulate:** run `./target/release/governance update` (no flags). Summarize the plan, the packages
   that would be upgraded, the NVIDIA driver state, the workstation packages/repositories to add and the
   available firmware. Use `--no-workstation` if the user only wants drivers and system packages.
3. **Confirm:** ask whether to apply. If firmware (BIOS/SSD) is available, ask **separately** whether to
   flash it and remind the user the laptop must be on AC power.
4. **Apply:** run `./target/release/governance update --apply` (add `--firmware` only if authorized).
   A graphical password prompt (pkexec) opens: tell the user first. Use a long timeout (600000 ms).
   The full log is written to `/var/log/debian-driver-warden/` (root only, may contain the MOK password).
5. **After:**
   - Relay the **What was fixed on this machine** section (fixed / still pending / new) to the user.
   - If the output shows the MOK box, relay the password and instructions **exactly**
     (Enroll MOK → Continue → Yes → password → Reboot; never "Continue boot").
   - If a reboot is required, ask the user to reboot and to tell you when the machine is back.
6. **Verify:** after the reboot run `/analyze`; its comparison shows what the reboot fixed (driver, MOK key).
   Only claim success when the status is ✅.
7. Record what was done in `docs/history/YYYY-MM-DD-<topic>.md`, without serial numbers.
