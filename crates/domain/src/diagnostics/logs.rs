use std::collections::HashSet;

use super::Assessable;
use crate::shared::{Assessment, Finding};

const CRASH_MARKERS: [&str; 8] = [
    "Oops",
    "BUG:",
    "soft lockup",
    "hard LOCKUP",
    "rcu_sched self-detected stall",
    "rm_acpi_notify",
    "NVRM: Xid",
    "GPU has fallen off",
];
const COUNTED_CRASH_MARKERS: [&str; 4] = ["Oops", "BUG:", "soft lockup", "LOCKUP"];
const NVIDIA_MARKERS: [&str; 3] = ["nvidia", "NVRM", "rm_acpi_notify"];
const HARMLESS_MESSAGES: [&str; 2] = [
    "iwl-debug-yoyo",
    "hidpp_root_get_protocol_version: received protocol error 0x08",
];
const SHUTDOWN_TARGETS: [&str; 3] = ["Power-Off", "Reboot", "Shutdown"];
const MAX_CRASH_LINES: usize = 15;
const MAX_ERROR_LINES: usize = 20;
const MAX_FIRMWARE_LINES: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Taint(pub u64);

impl Taint {
    const PROPRIETARY: u64 = 1;
    const DIE: u64 = 128;
    const WARN: u64 = 512;
    const SOFT_LOCKUP: u64 = 16384;

    fn has(self, bit: u64) -> bool {
        self.0 & bit != 0
    }

    pub fn compromises_stability(self) -> bool {
        self.has(Self::DIE) || self.has(Self::SOFT_LOCKUP)
    }

    fn lines(self) -> Vec<String> {
        let flags = [
            (Self::DIE, "  D: kernel oops in this boot"),
            (Self::SOFT_LOCKUP, "  L: soft lockup in this boot"),
            (Self::WARN, "  W: kernel WARNING in this boot"),
            (Self::PROPRIETARY, "  P: proprietary module loaded (expected with the NVIDIA driver)"),
        ];
        std::iter::once(format!("tainted = {}", self.0))
            .chain(flags.iter().filter(|(bit, _)| self.has(*bit)).map(|(_, text)| (*text).to_owned()))
            .collect()
    }
}

fn is_harmless(line: &str) -> bool {
    HARMLESS_MESSAGES.iter().any(|m| line.contains(m)) || line.trim_end().ends_with("kernel:")
}

fn meaningful(lines: &[String]) -> impl Iterator<Item = &String> {
    lines.iter().filter(|line| !is_harmless(line))
}

fn last(lines: Vec<String>, limit: usize) -> Vec<String> {
    let start = lines.len().saturating_sub(limit);
    lines[start..].to_vec()
}

#[derive(Debug, Clone)]
struct Crashes(Vec<String>);

impl Crashes {
    fn in_lines(lines: &[String]) -> Self {
        Self(
            lines
                .iter()
                .filter(|l| CRASH_MARKERS.iter().any(|m| l.contains(m)))
                .take(MAX_CRASH_LINES)
                .cloned()
                .collect(),
        )
    }

    fn count(&self) -> usize {
        self.0
            .iter()
            .filter(|l| COUNTED_CRASH_MARKERS.iter().any(|m| l.contains(m)))
            .count()
    }

    fn in_acpi_notify(&self) -> bool {
        self.0.iter().any(|l| l.contains("rm_acpi_notify"))
    }

    fn involve_nvidia(&self) -> bool {
        self.0.iter().any(|l| NVIDIA_MARKERS.iter().any(|m| l.contains(m)))
    }
}

#[derive(Debug, Clone, Default)]
pub struct Journal {
    pub current_boot_kernel: Vec<String>,
    pub previous_boot_kernel: Option<Vec<String>>,
    pub current_boot_errors: Vec<String>,
    pub previous_boot_tail: Option<Vec<String>>,
}

impl Journal {
    fn errors(&self) -> Vec<String> {
        last(meaningful(&self.current_boot_errors).cloned().collect(), MAX_ERROR_LINES)
    }

    fn failed_firmware(&self) -> Vec<String> {
        let mut seen = HashSet::new();
        let failures = meaningful(&self.current_boot_kernel)
            .filter(|l| (l.contains("Direct firmware load") && l.contains("failed")) || l.contains("firmware: failed"))
            .filter(|l| seen.insert(l.split_once("kernel:").map_or(l.as_str(), |(_, m)| m).to_owned()))
            .cloned()
            .collect();
        last(failures, MAX_FIRMWARE_LINES)
    }

    fn previous_boot_shut_down_cleanly(&self) -> Option<bool> {
        self.previous_boot_tail.as_ref().map(|lines| {
            lines.iter().any(|l| {
                l.contains("systemd-shutdown")
                    || l.contains("Journal stopped")
                    || (l.contains("Reached target") && SHUTDOWN_TARGETS.iter().any(|t| l.contains(t)))
            })
        })
    }

    fn assess_crashes(&self, assessment: &mut Assessment) {
        let boots = [
            ("current boot", Some(&self.current_boot_kernel)),
            ("previous boot", self.previous_boot_kernel.as_ref()),
        ];
        for (label, lines) in boots {
            let crashes = Crashes::in_lines(lines.map_or(&[][..], Vec::as_slice));
            if crashes.0.is_empty() {
                continue;
            }
            let culprit = if crashes.involve_nvidia() { " involving the NVIDIA driver" } else { "" };
            assessment.add_evidence(format!("Crashes/lockups in the {label}"), crashes.0.iter().cloned());
            assessment.add(Finding::failure(
                "Kernel crashes",
                format!("{} crash(es)/lockup(s) in the {label}{culprit} (see details)", crashes.count()),
            ));
            if crashes.in_acpi_notify() {
                assessment.add(Finding::failure(
                    "NVIDIA ACPI crash",
                    format!(
                        "The NVIDIA driver crashed handling firmware ACPI notifications in the {label} (known bug: kernel 6.8+ runs them in parallel). See docs/history/2026-12-01-nvidia-acpi-freezes.md: the open module (`--nvidia-open`) does not build on Debian kernel 6.12.118"
                    ),
                ));
            }
        }
    }

    fn assess(&self, assessment: &mut Assessment) {
        self.assess_crashes(assessment);
        if self.previous_boot_shut_down_cleanly() == Some(false) {
            assessment.add(Finding::warning(
                "Last shutdown",
                "The previous boot did not shut down cleanly (freeze or forced power-off)",
            ));
        }
        let firmware = self.failed_firmware();
        if !firmware.is_empty() {
            assessment.add(Finding::failure(
                "Missing firmware",
                format!("{} firmware file(s) failed to load (see details)", firmware.len()),
            ));
            assessment.add_evidence("Firmware that failed to load", firmware);
        }
        let errors = self.errors();
        if errors.is_empty() {
            assessment.add(Finding::ok("Kernel log", "No errors in this boot"));
        } else {
            assessment.add(Finding::warning("Kernel log", format!("{} error(s) in this boot (see details)", errors.len())));
            assessment.add_evidence("Kernel errors in this boot", errors);
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Logs {
    pub taint: Taint,
    pub journal: Option<Journal>,
    pub failed_units: Vec<String>,
}

impl Assessable for Logs {
    fn assess(&self) -> Assessment {
        let mut assessment = Assessment::of("Logs").with_evidence("Kernel state (taint)", self.taint.lines());
        if self.taint.compromises_stability() {
            assessment.add(Finding::failure(
                "Stability",
                "The kernel already crashed in this boot (oops/soft lockup): freeze risk. Save your work and reboot; see log",
            ));
        }
        match &self.journal {
            Some(journal) => journal.assess(&mut assessment),
            None => assessment.add(Finding::warning(
                "Kernel log",
                "No permission to read kernel logs: run 'sudo usermod -aG adm $USER' and log in again",
            )),
        }
        assessment.add(if self.failed_units.is_empty() {
            Finding::ok("systemd", "No failed units")
        } else {
            Finding::warning("systemd", format!("Failed units: {}", self.failed_units.join(" ")))
        });
        assessment
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::Severity;

    fn lines(text: &[&str]) -> Vec<String> {
        text.iter().map(|t| (*t).to_owned()).collect()
    }

    fn finding<'a>(assessment: &'a Assessment, subject: &str) -> Option<&'a Finding> {
        assessment.findings().iter().find(|f| f.subject() == subject)
    }

    #[test]
    fn die_or_lockup_taint_compromises_stability() {
        assert!(Taint(128 | 1).compromises_stability());
        assert!(Taint(16384).compromises_stability());
        assert!(!Taint(4097).compromises_stability());
    }

    #[test]
    fn detects_nvidia_oops_in_previous_boot() {
        let logs = Logs {
            journal: Some(Journal {
                previous_boot_kernel: Some(lines(&[
                    "kernel: BUG: unable to handle page fault",
                    "kernel: Oops: Oops: 0000 [#1] PREEMPT SMP NOPTI",
                    "kernel:  rm_acpi_notify+0x123/0x280 [nvidia]",
                    "kernel: watchdog: BUG: soft lockup - CPU#13 stuck for 49s!",
                ])),
                previous_boot_tail: Some(lines(&["discord: saving"])),
                ..Journal::default()
            }),
            ..Logs::default()
        };
        let assessment = logs.assess();
        let crashes = finding(&assessment, "Kernel crashes").expect("crashes");
        assert_eq!(crashes.severity(), Severity::Failure);
        assert!(crashes.message().starts_with('3'));
        assert!(crashes.message().contains("NVIDIA"));
        assert_eq!(finding(&assessment, "Last shutdown").map(Finding::severity), Some(Severity::Warning));
        let advice = finding(&assessment, "NVIDIA ACPI crash").expect("acpi advice");
        assert!(advice.message().contains("nvidia-acpi-freezes"));
    }

    #[test]
    fn harmless_messages_are_not_errors() {
        let logs = Logs {
            journal: Some(Journal {
                current_boot_kernel: lines(&["kernel: iwlwifi: firmware: failed to load iwl-debug-yoyo.bin (-2)"]),
                current_boot_errors: lines(&[
                    "kernel: logitech-hidpp-device: hidpp_root_get_protocol_version: received protocol error 0x08",
                    "Dec 01 14:51:11 host kernel: ",
                ]),
                previous_boot_tail: Some(lines(&["systemd-shutdown[1]: Sending SIGTERM"])),
                ..Journal::default()
            }),
            ..Logs::default()
        };
        let assessment = logs.assess();
        assert!(finding(&assessment, "Missing firmware").is_none());
        assert_eq!(finding(&assessment, "Kernel log").map(Finding::severity), Some(Severity::Ok));
        assert!(finding(&assessment, "Last shutdown").is_none());
    }

    #[test]
    fn missing_journal_access_is_a_warning() {
        let assessment = Logs::default().assess();
        assert_eq!(finding(&assessment, "Kernel log").map(Finding::severity), Some(Severity::Warning));
    }
}
