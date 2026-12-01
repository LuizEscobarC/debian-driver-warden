use std::fmt;

use domain::diagnostics::{Comparison, Report};

use super::AnalyzeSystem;
use crate::OperationalError;
use crate::ports::SnapshotArchive;

#[derive(Debug, Clone)]
pub struct Diagnosis {
    pub report: Report,
    pub changes: Option<Comparison>,
}

pub struct TrackedAnalysis {
    analysis: AnalyzeSystem,
    archive: Box<dyn SnapshotArchive>,
}

impl TrackedAnalysis {
    pub fn new(analysis: AnalyzeSystem, archive: Box<dyn SnapshotArchive>) -> Self {
        Self { analysis, archive }
    }

    pub fn execute(&self) -> Result<Diagnosis, OperationalError> {
        let report = self.analysis.execute();
        let current = report.snapshot();
        let changes = self.archive.latest().map(|previous| Comparison::between(&previous, &current));
        self.archive.store(&current)?;
        Ok(Diagnosis { report, changes })
    }
}

impl fmt::Debug for TrackedAnalysis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TrackedAnalysis").field("analysis", &self.analysis).finish()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use domain::diagnostics::{Assessable, Snapshot};
    use domain::shared::{Assessment, Finding};

    use super::*;
    use crate::ports::{Clock, Source};
    use crate::use_cases::SourceInspection;

    struct HealthyFact;

    impl Assessable for HealthyFact {
        fn assess(&self) -> Assessment {
            Assessment::of("GPU").with_finding(Finding::ok("NVIDIA modeset", "modeset disabled"))
        }
    }

    struct HealthySource;

    impl Source for HealthySource {
        type Fact = HealthyFact;

        fn collect(&self) -> HealthyFact {
            HealthyFact
        }
    }

    struct FixedClock;

    impl Clock for FixedClock {
        fn date_time(&self) -> String {
            "after".into()
        }

        fn iso_8601(&self) -> String {
            String::new()
        }

        fn stamp(&self) -> String {
            String::new()
        }
    }

    #[derive(Default)]
    struct MemoryArchive(RefCell<Option<Snapshot>>);

    impl SnapshotArchive for MemoryArchive {
        fn latest(&self) -> Option<Snapshot> {
            self.0.borrow().clone()
        }

        fn store(&self, snapshot: &Snapshot) -> Result<(), OperationalError> {
            *self.0.borrow_mut() = Some(snapshot.clone());
            Ok(())
        }
    }

    fn analysis() -> AnalyzeSystem {
        AnalyzeSystem::new(vec![Box::new(SourceInspection::new(HealthySource))], Box::new(FixedClock))
    }

    #[test]
    fn first_run_has_nothing_to_compare() {
        let diagnosis = TrackedAnalysis::new(analysis(), Box::new(MemoryArchive::default())).execute().unwrap();
        assert!(diagnosis.changes.is_none());
    }

    #[test]
    fn reports_what_was_fixed_since_the_previous_run() {
        let archive = MemoryArchive::default();
        archive
            .store(&Snapshot::new("before", vec![Finding::failure("NVIDIA modeset", "modeset=1 with driver 550")]))
            .unwrap();
        let diagnosis = TrackedAnalysis::new(analysis(), Box::new(archive)).execute().unwrap();
        let changes = diagnosis.changes.expect("comparison");
        assert_eq!(changes.since(), "before");
        assert_eq!(changes.fixed()[0].subject, "NVIDIA modeset");
    }
}
