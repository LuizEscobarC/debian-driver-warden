---
name: analyze
description: Read-only self-analysis of every device (PCI, USB, Intel/NVIDIA GPU, displays/HDMI, audio, Wi-Fi, Bluetooth, webcam, wireless keyboard/mouse, batteries, temperatures, SSD), drivers, firmware, Secure Boot/MOK, DKMS, kernel crashes and pending updates of this Debian machine. Use when the user asks to analyze, check, audit or inspect the system or drivers, after a reboot following an update, or after a freeze.
---

# /analyze — system self-analysis

1. If `target/release/governance` is missing or older than the sources, run `cargo build --release`.
2. Run `./target/release/governance analyze --directory reports` and read the generated report.
   If it says there is no kernel log access, rerun it as `sg adm -c '<same command>'` (the user is in `adm`).
3. Explain the result to the user in Brazilian Portuguese:
   - Start with the **status** (✅ / ⚠️ / ❌), then **what was fixed / still pending / new** since the
     previous analysis (printed at the end of the run and in the report's "What changed since" section).
   - For each ⚠️ or ❌, explain the likely cause and the recommended action. Check "Known problems" in
     `CLAUDE.md` before proposing a fix.
   - ℹ️ items are informational: mention them only when they relate to something the user reported
     (GSP → stutter; PreserveVideoMemoryAllocations → black screen after resume; Dynamic Boost → gaming).
   - For GPU/HDMI/suspend symptoms, read `docs/community-rtx3050-debian13.md`.
   - If everything is ✅, say so in one line. Do not repeat the whole report.
4. If the report has a `Thermal profile` warning (fans not ramping up), **ask the user** with AskUserQuestion
   whether to switch to the `performance` profile (more fan noise, cooler CPU). On yes run
   `./target/release/governance thermal --yes` and relay its before/after lines.
5. If action is needed, propose `/update`. **This skill never changes the system.**
6. For an `NVIDIA ACPI crash` or any driver question run `./target/release/governance driver` and follow its
   recommendation. Exit code 3 means an unknown case: follow the brief it prints (rule 16 in `CLAUDE.md`).
7. If you find a new problem or a false positive/negative, propose a domain change with a unit test and
   record the lesson in `CLAUDE.md`.
