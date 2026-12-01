# 2026-12-01 — Development workstation baseline

## Origin

A separate session restored a development environment from a backup. Its general-purpose part (useful on any
Debian development machine, not tied to a specific project) was turned into the `workstation` bounded context.
Project-specific items (Playwright, qlty, volumes, crontab, harness hooks, port overrides) were left out.

## State found on this machine

| Item | State |
|---|---|
| Docker CE + compose + buildx, user in `docker`, service active | ✅ |
| tmux, rsync, just, jq, git, curl, unzip | ✅ |
| direnv, htop, zip, pipx, python3-venv, postgresql-client-18 | ❌ missing |
| direnv hook in `~/.bashrc` | ❌ missing: `.envrc` files never loaded |
| nvm + Node 24, uv, cargo in the home | ✅ |
| `~/.ssh` permissions | ✅ 12 entries, all safe |
| Git identity with `includeIf` for `~/an/` | ✅ target file exists |

## Decisions

- **PostgreSQL client 18** is not in Debian 13 (which ships 17), so the official PGDG repository is declared in
  `config/workstation.json` with the pinned fingerprint `B97B0AFCAA1A47F044F244A07FCC7D46ACCC4CF8`. It is added
  only when `postgresql-client-18` is missing, and aborted if the downloaded key does not match. The
  organization's egress policy did not allow fetching the key from this session, so the fingerprint is checked at
  install time on the user's machine.
- **Home fixes** applied by `update --apply`: `~/.ssh` permissions and the `direnv` hook (with a backup of the
  rc file). Home tools (nvm, uv, rustup) are only checked, because their installers are remote scripts.
- When running elevated, the target is the invoking user's home (`PKEXEC_UID`/`SUDO_UID`), never root's.

## Pending

The user runs `./target/release/governance update --apply` (it needs the graphical password prompt and network
access to the PGDG repository). The closing summary lists what was fixed; `direnv` takes effect in new terminals.
