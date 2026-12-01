use std::fmt::Write;

use domain::diagnostics::{Change, Comparison, Report, Status};
use domain::shared::{Assessment, Finding, Severity};

pub fn status_line(status: Status) -> String {
    match status {
        Status::UpToDate => "✅ Up to date".to_owned(),
        Status::WithWarnings { warnings } => format!("⚠️ WARNINGS: {warnings}"),
        Status::WithFailures { failures, warnings } => format!("❌ FAILURES: {failures} · warnings: {warnings}"),
    }
}

fn icon(severity: Severity) -> &'static str {
    match severity {
        Severity::Ok => "✅",
        Severity::Info => "ℹ️",
        Severity::Warning => "⚠️",
        Severity::Failure => "❌",
    }
}

fn summary_row(finding: &Finding) -> String {
    format!("| {} | {} | {} |", icon(finding.severity()), finding.subject(), finding.message())
}

fn section(assessment: &Assessment) -> String {
    let mut text = format!("\n## {}\n", assessment.section());
    for evidence in assessment.evidence() {
        let _ = write!(text, "\n### {}\n\n```\n", evidence.title());
        evidence.lines().iter().for_each(|line| {
            let _ = writeln!(text, "{line}");
        });
        text.push_str("```\n");
    }
    text
}

fn describe(change: &Change) -> String {
    let before = change.before.as_ref().map(Finding::message);
    let after = change.after.as_ref().map(Finding::message);
    match (before, after) {
        (Some(before), Some(after)) if before != after => format!("{}: {before} → {after}", change.subject),
        (Some(before), None) => format!("{}: {before} → no longer reported", change.subject),
        (_, Some(after)) => format!("{}: {after}", change.subject),
        (None, None) => change.subject.clone(),
    }
}

pub fn change_lines(comparison: &Comparison) -> Vec<String> {
    let groups = [
        ("✅ Fixed", comparison.fixed()),
        ("⚠️ Still pending", comparison.remaining()),
        ("❌ New problems", comparison.introduced()),
    ];
    let mut lines = vec![format!("Compared with the analysis of {}:", comparison.since())];
    for (title, changes) in groups {
        lines.push(format!("{title}: {}", changes.len()));
        lines.extend(changes.iter().map(|change| format!("  - {}", describe(change))));
    }
    if !comparison.has_changes() {
        lines.push("Nothing was fixed and nothing new broke since then.".to_owned());
    }
    lines
}

fn changes_section(comparison: &Comparison) -> String {
    let mut text = format!("\n# What changed since {}\n\n", comparison.since());
    let groups = [
        ("Fixed", comparison.fixed()),
        ("Still pending", comparison.remaining()),
        ("New problems", comparison.introduced()),
    ];
    for (title, changes) in groups {
        let _ = writeln!(text, "**{title}:** {}\n", changes.len());
        changes.iter().for_each(|change| {
            let _ = writeln!(text, "- {}", describe(change));
        });
        if !changes.is_empty() {
            text.push('\n');
        }
    }
    text
}

pub fn render(report: &Report, changes: Option<&Comparison>) -> String {
    let mut text = format!(
        "# Self-analysis — {}\n\n**Status:** {}\n\nLegend: ✅ ok · ℹ️ information (not a problem) · ⚠️ warning · ❌ failure\n\n| | Subject | Result |\n|---|---|---|\n",
        report.generated_at(),
        status_line(report.status())
    );
    report.findings().for_each(|finding| {
        let _ = writeln!(text, "{}", summary_row(finding));
    });
    if let Some(comparison) = changes {
        text.push_str(&changes_section(comparison));
    }
    text.push_str("\n# Details\n");
    report.assessments().iter().for_each(|assessment| text.push_str(&section(assessment)));
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_summary_and_evidence() {
        let report = Report::new(
            "2026-12-01 15:00",
            vec![
                Assessment::of("Audio")
                    .with_evidence("Sound cards", ["card 0"])
                    .with_finding(Finding::warning("Audio", "quiet")),
            ],
        );
        let text = render(&report, None);
        assert!(text.contains("**Status:** ⚠️ WARNINGS: 1"));
        assert!(text.contains("| ⚠️ | Audio | quiet |"));
        assert!(text.contains("### Sound cards\n\n```\ncard 0\n```"));
    }

    #[test]
    fn renders_what_was_fixed() {
        use domain::diagnostics::Snapshot;

        let before = Snapshot::new("2026-12-01 14:00", vec![Finding::failure("NVIDIA modeset", "modeset=1")]);
        let after = Snapshot::new("2026-12-01 15:00", vec![Finding::ok("NVIDIA modeset", "modeset disabled")]);
        let comparison = Comparison::between(&before, &after);
        let lines = change_lines(&comparison);
        assert!(lines.contains(&"  - NVIDIA modeset: modeset=1 → modeset disabled".to_owned()));
        let report = Report::new("2026-12-01 15:00", vec![]);
        assert!(render(&report, Some(&comparison)).contains("# What changed since 2026-12-01 14:00"));
    }
}
