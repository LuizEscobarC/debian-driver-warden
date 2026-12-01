use application::ports::Source;
use domain::diagnostics::{Journal, Logs, Taint};

use crate::files;
use crate::process::Process;

#[derive(Debug, Default)]
pub struct JournalSource {
    process: Process,
}

impl JournalSource {
    fn journal(&self, args: &[&str]) -> Vec<String> {
        let mut full = vec!["--no-pager", "-q"];
        full.extend_from_slice(args);
        self.process.lines("journalctl", &full)
    }

    fn has_access(&self) -> bool {
        !self.journal(&["-k", "-b", "-n", "1"]).is_empty()
    }

    fn has_previous_boot(&self) -> bool {
        self.journal(&["--list-boots"]).iter().any(|line| line.trim_start().starts_with("-1 "))
    }

    fn read_journal(&self) -> Journal {
        let previous = self.has_previous_boot();
        Journal {
            current_boot_kernel: self.journal(&["-b", "0", "-k"]),
            previous_boot_kernel: previous.then(|| self.journal(&["-b", "-1", "-k"])),
            current_boot_errors: self.journal(&["-b", "0", "-k", "-p", "err"]),
            previous_boot_tail: previous.then(|| self.journal(&["-b", "-1", "-n", "30"])),
        }
    }

    fn failed_units(&self) -> Vec<String> {
        [vec!["--failed"], vec!["--user", "--failed"]]
            .iter()
            .flat_map(|scope| {
                let mut args = scope.clone();
                args.extend(["--no-legend", "--plain"]);
                self.process.lines("systemctl", &args)
            })
            .filter_map(|line| line.split_whitespace().next().map(str::to_owned))
            .collect()
    }
}

impl Source for JournalSource {
    type Fact = Logs;

    fn collect(&self) -> Logs {
        Logs {
            taint: Taint(files::read_number("/proc/sys/kernel/tainted").unwrap_or(0)),
            journal: self.has_access().then(|| self.read_journal()),
            failed_units: self.failed_units(),
        }
    }
}
