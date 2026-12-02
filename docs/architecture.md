# Architecture

`governance` is a Cargo workspace organized as **Clean Architecture horizontal slices**. Each slice is a crate,
so the dependency rule is enforced by the compiler: a crate can only use what its `Cargo.toml` declares.

```mermaid
flowchart LR
    presentation --> infrastructure
    presentation --> application
    presentation --> domain
    infrastructure --> application
    infrastructure --> domain
    application --> domain
```

| Crate | Responsibility | Depends on |
|---|---|---|
| `domain` | Entities, value objects and business rules. Pure, no I/O. | `regex` |
| `application` | Use cases and the ports (traits) they need. | `domain` |
| `infrastructure` | Adapters that implement the ports: sysfs/procfs, `lspci`, `nvidia-smi`, `journalctl`, `apt`, `fwupdmgr`, `mokutil`, systemd. | `domain`, `application` |
| `presentation` | The `governance` CLI: argument parsing, controllers, Markdown rendering and the composition root. | all |

## Bounded contexts (domain)

| Context | Model |
|---|---|
| `shared` | `Finding`, `Severity`, `Evidence`, `Assessment`, `Session`, `Version` |
| `diagnostics` | One fact type per hardware/software area (`PciBus`, `NvidiaGpu`, `Displays`, `Logs`, ...) implementing `Assessable`, plus `Report`, `Status`, `Snapshot` and `Comparison` (fixed / still pending / new) |
| `update` | `UpdatePlan` built from `UpdateContext` and `UpdateOptions`; `Step`, `KeyEnrollment`, `UpdateOutcome` |
| `policy` | `Policy` with `Rule`s (`PatternRule`, `LegacyDriverRule`) producing a `Verdict` |
| `audit` | `ToolEvent`, `AuditEntry` |
| `scheduling` | `Schedule` (weekly calendar, delay after boot) |
| `driver` | `DriverFacts` → `DriverDecision` (install, patch ACPI notify, keep, unknown), `AcpiNotifyPatch` (pure source transform), `ContributionBrief` for unknown cases |
| `thermal` | `ThermalSample` (peak temperature, `FanReading`s, `PlatformProfile`), `ThermalVerdict`, `ThermalOutcome`; rule: ≥ 90°C with fans < 75% of max and a `performance` profile available |
| `workstation` | `WorkstationProfile` (declared packages, Docker, repositories, user tools), `Workstation` fact, `SshEntry` permission policy, `DirenvSetup`/`Shell`, `GitIdentity`, `Repository` with a pinned fingerprint |

Every rule learned on this machine lives in the domain and has unit tests: kernel vs driver compatibility,
modeset with the legacy driver, crash detection in the journal, harmless kernel messages, battery health,
firmware flashing only on AC power, and every guard rule with block/allow cases.

## Analysis flow

```mermaid
sequenceDiagram
    participant CLI as presentation (analyze)
    participant UC as AnalyzeSystem
    participant S as Source (infrastructure)
    participant F as Fact (domain)
    CLI->>UC: execute()
    loop each inspection
        UC->>S: collect()
        S-->>UC: fact (e.g. NvidiaGpu)
        UC->>F: assess()
        F-->>UC: Assessment (evidence + findings)
    end
    UC-->>CLI: Report
    CLI->>CLI: render Markdown, exit with Status code
```

`SourceInspection<S: Source>` adapts any source into an `Inspection`, so `AnalyzeSystem` depends only on
abstractions and never changes when a new area is added.

## Reporting what was fixed

| Use case | Composition |
|---|---|
| `TrackedAnalysis` | `AnalyzeSystem` + `SnapshotArchive`: compares the new report with the stored snapshot, then stores it |
| `AdviseDriver` | `DriverInspector` facts → domain rules; only an unknown decision builds a `ContributionBrief` and, on request, calls the `Advisor` (Claude CLI) |
| `TuneThermalProfile` | samples → asks through `Confirmation` only when the fans are not ramping → `PowerProfiles::activate` → samples again |
| `RemediateSystem` | `AnalyzeSystem` before → `UpdateSystem::apply` → `AnalyzeSystem` after → `Comparison` → store |

`Comparison::between` groups findings by subject: a subject that had a warning/failure before and none now is
**fixed**, one that still has a problem is **still pending**, one that had no problem before is **new**. When a
subject has several findings, the worst one counts. The archive is `reports/latest-snapshot.json`
(`JsonSnapshotArchive`); when written as root through `pkexec`/`sudo`, ownership is handed back to the invoking
user so unprivileged analyses keep updating it.

## Extending

- **New check:** create a fact type in `domain/src/diagnostics/` implementing `Assessable` (with tests),
  a `Source` in `infrastructure/src/diagnostics/` that collects it, and add one `inspection(...)` line in
  `presentation/src/composition.rs`.
- **New guard rule:** add a `PatternRule` or `LegacyDriverRule` to `domain/src/policy/rules.rs` and add the
  command to the block/allow tests in `domain/src/policy/engine.rs`.
- **New workstation package or tool:** edit `config/workstation.json`; no code change.
- **New update step:** add a `Step` variant, place it in `UpdatePlan::build`, and handle it in
  `UpdateSystem::run` through a port.

## Conventions

- No comments: intent is carried by names, small functions and types.
- Objects where state and behavior belong together (facts assess themselves); free functions for stateless
  helpers (`files`, parsing).
- `unsafe` is forbidden at the workspace level; every type implements `Debug`.
- Rust 1.85 (Debian trixie), edition 2024, resolver 3 (MSRV-aware dependency resolution).
