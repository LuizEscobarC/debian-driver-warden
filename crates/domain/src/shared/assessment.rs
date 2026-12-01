use super::{Evidence, Finding};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Assessment {
    section: String,
    evidence: Vec<Evidence>,
    findings: Vec<Finding>,
}

impl Assessment {
    pub fn of(section: impl Into<String>) -> Self {
        Self {
            section: section.into(),
            ..Self::default()
        }
    }

    pub fn empty() -> Self {
        Self::default()
    }

    pub fn with_evidence<L, S>(mut self, title: impl Into<String>, lines: L) -> Self
    where
        L: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.add_evidence(title, lines);
        self
    }

    pub fn with_finding(mut self, finding: Finding) -> Self {
        self.add(finding);
        self
    }

    pub fn add_evidence<L, S>(&mut self, title: impl Into<String>, lines: L)
    where
        L: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.evidence.push(Evidence::new(title, lines));
    }

    pub fn add(&mut self, finding: Finding) {
        self.findings.push(finding);
    }

    pub fn add_optional(&mut self, finding: Option<Finding>) {
        self.findings.extend(finding);
    }

    pub fn section(&self) -> &str {
        &self.section
    }

    pub fn evidence(&self) -> &[Evidence] {
        &self.evidence
    }

    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }

    pub fn is_empty(&self) -> bool {
        self.evidence.is_empty() && self.findings.is_empty()
    }
}
