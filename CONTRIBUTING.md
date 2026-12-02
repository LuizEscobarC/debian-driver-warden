# Contributing

## The unknown-case rule

This project encodes what was learned on real machines as domain rules with unit tests. When the harness meets a
case its rules do not cover — a GPU or driver branch it cannot decide, a crash signature it does not recognize, a
firmware quirk, a failing step of `update --apply`, or anything else in any part of the project — the case is
**contributed back**, never just worked around on one machine.

This applies to people and to Claude Code alike. When Claude is consulted about an unknown case (for example
through `governance driver --ask`, or while running the `/analyze` and `/update` skills), it must:

1. Diagnose the case from the collected facts and the repository (`CLAUDE.md`, `docs/`).
2. Tell the user what it recommends and why. It never changes the system without the user's confirmation.
3. Open a contribution so the next machine is covered:
   - create a branch named `unknown-case/<short-topic>`;
   - add or extend the domain rule that decides the case, with unit tests;
   - record the case in `docs/history/`, without serial numbers, hostnames or e-mails;
   - run `cargo build --release` and `cargo test --workspace` until both are clean;
   - commit in English with no attribution trailers, push the branch and open a pull request.

Never push to `main` and never rewrite history for a contribution.

`domain::driver::ContributionBrief` renders these instructions together with the facts of the case; reuse it for
new areas instead of writing a new prompt.

## Conventions

- English only: code, documentation, commit messages and report text.
- Clean Architecture slices (`domain` ← `application` ← `infrastructure` ← `presentation`); see
  [docs/architecture.md](docs/architecture.md).
- No comments in code; small functions; business rules in `domain` with tests.
- `cargo build --release` without warnings and `cargo test --workspace` green before any commit.
- Third-party repositories only with a pinned key fingerprint; no piped remote scripts.
