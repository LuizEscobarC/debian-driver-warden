# 2026-12-01 — Rewrite in Rust and switch to English

## Why

The bash scripts grew into a ~500-line analysis script with business rules mixed with I/O, hard to test and
easy to break (a `pipefail` bug produced a false Secure Boot failure; missing journal access looked like
"no errors"). The user asked for a Rust rewrite with Clean Architecture, horizontal slices, DDD, SOLID and no
comments, and for the whole project to be in English.

## What changed

| Before (bash) | After (Rust) |
|---|---|
| `scripts/analise.sh` | `governance analyze` |
| `scripts/atualizar.sh` | `governance update [--apply] [--firmware] [--no-nvidia]` |
| `.claude/hooks/guarda.sh` | `governance guard` |
| `.claude/hooks/auditoria.sh` | `governance audit` (log renamed to `.claude/logs/audit.jsonl`) |
| `scripts/instalar-timer.sh` + `systemd/` | `governance schedule install\|remove` (units generated in code) |
| `/analisar`, `/atualizar` | `/analyze`, `/update` |
| `relatorios/` | `reports/` |
| `/var/log/governanca-debian/` | `/var/log/governance-debian/` |

Behavior is the same, verified on this machine: the report matches the bash version, the guard blocks the same
commands, and crash detection was checked against the boots that froze. The policy, the crash detection and the
update plan are now unit tested (62 tests).

## What was fixed, reported to the user

At the user's request, every run now tells the user what changed on the machine. Validated against a baseline
reconstructed from this day's diagnostics (before the fixes):

```
Compared with the analysis of 2026-12-01 14:40 (reconstructed: state before today's fixes):
✅ Fixed: 5
  - Kernel crashes: 9 crash(es)/lockup(s) in the previous boot involving the NVIDIA driver → no longer reported
  - Kernel log: No permission to read kernel logs → No errors in this boot
  - Last shutdown: The previous boot did not shut down cleanly (freeze or forced power-off) → no longer reported
  - NVIDIA modeset: nvidia-drm modeset=1 with driver 550.163.01 froze this laptop → modeset disabled, x11 session
  - Stability: The kernel already crashed in this boot (oops/soft lockup) → no longer reported
```

The weekly bash timer (`governanca-analise`) was replaced by `governance-analysis.timer`
(`governance schedule install`), which runs `analyze --notify` and notifies when something is wrong or was fixed.

## Also on this date

- All `Co-Authored-By` trailers were removed from the history; commits carry no AI attribution.
- The organization-managed hooks forbid editing `.claude/settings.json` and force-pushing `main` from Claude
  Code, so the user ran both final steps:
  - **History:** the three original commit messages were translated to English and every AI attribution trailer
    was removed. The rewritten work was first published as the `rust-rewrite` branch (a plain push), then the user
    replaced `main` with `git push --force-with-lease=main:d19d168 origin main` (`d19d168` → `5921ea1`).
  - **Settings:** overwriting `.claude/settings.json` would break the ai-first harness that shares it, so the
    change ships as `config/settings-migration.jq`, an incremental and idempotent merge that only touches this
    project's permissions and hook entries. The user applied it; the hooks now call `governance guard` and
    `governance audit` directly.
  - While both steps were pending, two ignored one-line shims at `.claude/hooks/guarda.sh` and `auditoria.sh`
    forwarded the legacy hook entries to the binary. They were deleted once the merged settings were in place.

## Final state

| Item | State |
|---|---|
| GitHub `main` | rewritten history, English only, no attribution trailers |
| `.claude/settings.json` | merged: `governance guard` (PreToolUse) and `governance audit` (PostToolUse) |
| Weekly analysis | `governance-analysis.timer`, next run on Monday at 10:00 |
| Tests | 62 passing, release build without warnings |
| Repository name | `governanca-debian` renamed to `debian-driver-warden` (English, specific); log directory now `/var/log/debian-driver-warden/` |
| Visibility | open source under the MIT license; the full history was checked for serial numbers, hostnames and e-mails before publishing |
