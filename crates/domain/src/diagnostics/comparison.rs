use std::collections::BTreeMap;

use super::Report;
use crate::shared::{Finding, Severity};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    generated_at: String,
    findings: Vec<Finding>,
}

impl Snapshot {
    pub fn new(generated_at: impl Into<String>, findings: Vec<Finding>) -> Self {
        Self { generated_at: generated_at.into(), findings }
    }

    pub fn generated_at(&self) -> &str {
        &self.generated_at
    }

    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }

    fn by_subject(&self, keep: impl Fn(&Finding) -> bool) -> BTreeMap<&str, &Finding> {
        let mut map = BTreeMap::new();
        for finding in self.findings.iter().filter(|f| keep(f)) {
            map.entry(finding.subject())
                .and_modify(|current: &mut &Finding| {
                    if rank(finding.severity()) > rank(current.severity()) {
                        *current = finding;
                    }
                })
                .or_insert(finding);
        }
        map
    }

    fn problems(&self) -> BTreeMap<&str, &Finding> {
        self.by_subject(is_problem)
    }

    fn healthy(&self) -> BTreeMap<&str, &Finding> {
        self.by_subject(|f| !is_problem(f))
    }
}

impl Report {
    pub fn snapshot(&self) -> Snapshot {
        Snapshot::new(self.generated_at(), self.findings().cloned().collect())
    }
}

fn is_problem(finding: &Finding) -> bool {
    matches!(finding.severity(), Severity::Warning | Severity::Failure)
}

fn rank(severity: Severity) -> u8 {
    match severity {
        Severity::Ok => 0,
        Severity::Info => 1,
        Severity::Warning => 2,
        Severity::Failure => 3,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub subject: String,
    pub before: Option<Finding>,
    pub after: Option<Finding>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comparison {
    since: String,
    fixed: Vec<Change>,
    remaining: Vec<Change>,
    introduced: Vec<Change>,
}

impl Comparison {
    pub fn between(before: &Snapshot, after: &Snapshot) -> Self {
        let (problems_before, problems_after) = (before.problems(), after.problems());
        let healthy_after = after.healthy();
        let change = |subject: &str, was: Option<&&Finding>, now: Option<&&Finding>| Change {
            subject: subject.to_owned(),
            before: was.map(|f| (*f).clone()),
            after: now.map(|f| (*f).clone()),
        };
        Self {
            since: before.generated_at().to_owned(),
            fixed: problems_before
                .iter()
                .filter(|(subject, _)| !problems_after.contains_key(*subject))
                .map(|(subject, was)| change(subject, Some(was), healthy_after.get(subject)))
                .collect(),
            remaining: problems_before
                .iter()
                .filter_map(|(subject, was)| problems_after.get(subject).map(|now| change(subject, Some(was), Some(now))))
                .collect(),
            introduced: problems_after
                .iter()
                .filter(|(subject, _)| !problems_before.contains_key(*subject))
                .map(|(subject, now)| change(subject, None, Some(now)))
                .collect(),
        }
    }

    pub fn since(&self) -> &str {
        &self.since
    }

    pub fn fixed(&self) -> &[Change] {
        &self.fixed
    }

    pub fn remaining(&self) -> &[Change] {
        &self.remaining
    }

    pub fn introduced(&self) -> &[Change] {
        &self.introduced
    }

    pub fn has_changes(&self) -> bool {
        !self.fixed.is_empty() || !self.introduced.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(findings: Vec<Finding>) -> Snapshot {
        Snapshot::new("before", findings)
    }

    #[test]
    fn classifies_fixed_remaining_and_new_problems() {
        let before = snapshot(vec![
            Finding::failure("NVIDIA modeset", "modeset=1 with driver 550"),
            Finding::warning("Kernel log", "no permission"),
            Finding::ok("Disk", "/ at 40% usage"),
        ]);
        let after = snapshot(vec![
            Finding::ok("NVIDIA modeset", "modeset disabled"),
            Finding::warning("Kernel log", "no permission"),
            Finding::warning("Temperature", "91°C"),
        ]);
        let comparison = Comparison::between(&before, &after);
        assert_eq!(comparison.fixed().len(), 1);
        assert_eq!(comparison.fixed()[0].subject, "NVIDIA modeset");
        assert_eq!(comparison.fixed()[0].after.as_ref().map(Finding::message), Some("modeset disabled"));
        assert_eq!(comparison.remaining()[0].subject, "Kernel log");
        assert_eq!(comparison.introduced()[0].subject, "Temperature");
        assert!(comparison.has_changes());
    }

    #[test]
    fn a_problem_that_disappears_from_the_report_counts_as_fixed() {
        let before = snapshot(vec![Finding::failure("Kernel crashes", "3 crashes in the previous boot")]);
        let comparison = Comparison::between(&before, &snapshot(vec![]));
        assert_eq!(comparison.fixed().len(), 1);
        assert_eq!(comparison.fixed()[0].after, None);
    }

    #[test]
    fn subject_with_mixed_findings_uses_the_worst_one() {
        let before = snapshot(vec![Finding::ok("USB input", "a"), Finding::warning("USB input", "autosuspend")]);
        let after = snapshot(vec![Finding::ok("USB input", "a")]);
        assert_eq!(Comparison::between(&before, &after).fixed().len(), 1);
    }

    #[test]
    fn identical_snapshots_have_no_changes() {
        let state = snapshot(vec![Finding::warning("Kernel log", "no permission")]);
        assert!(!Comparison::between(&state, &state).has_changes());
    }
}
