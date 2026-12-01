use std::fmt::Write;

use domain::diagnostics::{Report, Status};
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

pub fn render(report: &Report) -> String {
    let mut text = format!(
        "# Self-analysis — {}\n\n**Status:** {}\n\nLegend: ✅ ok · ℹ️ information (not a problem) · ⚠️ warning · ❌ failure\n\n| | Subject | Result |\n|---|---|---|\n",
        report.generated_at(),
        status_line(report.status())
    );
    report.findings().for_each(|finding| {
        let _ = writeln!(text, "{}", summary_row(finding));
    });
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
        let text = render(&report);
        assert!(text.contains("**Status:** ⚠️ WARNINGS: 1"));
        assert!(text.contains("| ⚠️ | Audio | quiet |"));
        assert!(text.contains("### Sound cards\n\n```\ncard 0\n```"));
    }
}
