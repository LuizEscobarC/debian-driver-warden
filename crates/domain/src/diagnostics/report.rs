use crate::shared::{Assessment, Finding};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    UpToDate,
    WithWarnings { warnings: usize },
    WithFailures { failures: usize, warnings: usize },
}

impl Status {
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::UpToDate => 0,
            Self::WithWarnings { .. } => 1,
            Self::WithFailures { .. } => 2,
        }
    }

    pub fn is_up_to_date(&self) -> bool {
        matches!(self, Self::UpToDate)
    }
}

#[derive(Debug, Clone)]
pub struct Report {
    generated_at: String,
    assessments: Vec<Assessment>,
}

impl Report {
    pub fn new(generated_at: impl Into<String>, assessments: Vec<Assessment>) -> Self {
        Self {
            generated_at: generated_at.into(),
            assessments: assessments.into_iter().filter(|a| !a.is_empty()).collect(),
        }
    }

    pub fn generated_at(&self) -> &str {
        &self.generated_at
    }

    pub fn assessments(&self) -> &[Assessment] {
        &self.assessments
    }

    pub fn findings(&self) -> impl Iterator<Item = &Finding> {
        self.assessments.iter().flat_map(Assessment::findings)
    }

    pub fn status(&self) -> Status {
        let failures = self.findings().filter(|f| f.severity().is_failure()).count();
        let warnings = self.findings().filter(|f| f.severity().is_warning()).count();
        match (failures, warnings) {
            (0, 0) => Status::UpToDate,
            (0, warnings) => Status::WithWarnings { warnings },
            (failures, warnings) => Status::WithFailures { failures, warnings },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report_with(findings: Vec<Finding>) -> Report {
        let assessment = findings.into_iter().fold(Assessment::of("test"), Assessment::with_finding);
        Report::new("now", vec![assessment])
    }

    #[test]
    fn info_is_not_a_problem() {
        let report = report_with(vec![Finding::ok("a", "b"), Finding::info("c", "d")]);
        assert_eq!(report.status(), Status::UpToDate);
        assert_eq!(report.status().exit_code(), 0);
    }

    #[test]
    fn failure_prevails_over_warning() {
        let report = report_with(vec![Finding::warning("a", "b"), Finding::failure("c", "d")]);
        assert_eq!(report.status(), Status::WithFailures { failures: 1, warnings: 1 });
        assert_eq!(report.status().exit_code(), 2);
    }

    #[test]
    fn drops_empty_assessments() {
        assert!(Report::new("now", vec![Assessment::empty()]).assessments().is_empty());
    }
}
