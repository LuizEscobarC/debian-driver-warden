use std::fmt;

use domain::diagnostics::{Comparison, Report};
use domain::update::{UpdateOptions, UpdateOutcome};

use super::{AnalyzeSystem, UpdateSystem};
use crate::OperationalError;
use crate::ports::SnapshotArchive;

#[derive(Debug, Clone)]
pub struct Remediation {
    pub outcome: UpdateOutcome,
    pub report: Report,
    pub changes: Comparison,
}

pub struct RemediateSystem {
    analysis: AnalyzeSystem,
    update: UpdateSystem,
    archive: Box<dyn SnapshotArchive>,
}

impl RemediateSystem {
    pub fn new(analysis: AnalyzeSystem, update: UpdateSystem, archive: Box<dyn SnapshotArchive>) -> Self {
        Self { analysis, update, archive }
    }

    pub fn execute(&self, options: &UpdateOptions) -> Result<Remediation, OperationalError> {
        let before = self.analysis.execute().snapshot();
        let outcome = self.update.apply(options)?;
        let report = self.analysis.execute();
        let after = report.snapshot();
        self.archive.store(&after)?;
        Ok(Remediation { outcome, changes: Comparison::between(&before, &after), report })
    }
}

impl fmt::Debug for RemediateSystem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RemediateSystem")
    }
}
