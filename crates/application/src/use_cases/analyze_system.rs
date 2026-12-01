use std::fmt;

use domain::diagnostics::{Assessable, Report};
use domain::shared::Assessment;

use crate::ports::{Clock, Source};

pub trait Inspection {
    fn inspect(&self) -> Assessment;
}

#[derive(Debug)]
pub struct SourceInspection<S>(S);

impl<S: Source> SourceInspection<S> {
    pub fn new(source: S) -> Self {
        Self(source)
    }
}

impl<S: Source> Inspection for SourceInspection<S> {
    fn inspect(&self) -> Assessment {
        self.0.collect().assess()
    }
}

pub struct AnalyzeSystem {
    inspections: Vec<Box<dyn Inspection>>,
    clock: Box<dyn Clock>,
}

impl AnalyzeSystem {
    pub fn new(inspections: Vec<Box<dyn Inspection>>, clock: Box<dyn Clock>) -> Self {
        Self { inspections, clock }
    }

    pub fn execute(&self) -> Report {
        Report::new(
            self.clock.date_time(),
            self.inspections.iter().map(|i| i.inspect()).collect(),
        )
    }
}

impl fmt::Debug for AnalyzeSystem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AnalyzeSystem").field("inspections", &self.inspections.len()).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::diagnostics::Status;
    use domain::shared::Finding;

    struct BrokenFact;

    impl Assessable for BrokenFact {
        fn assess(&self) -> Assessment {
            Assessment::of("test").with_finding(Finding::failure("x", "y"))
        }
    }

    struct BrokenSource;

    impl Source for BrokenSource {
        type Fact = BrokenFact;

        fn collect(&self) -> BrokenFact {
            BrokenFact
        }
    }

    struct FixedClock;

    impl Clock for FixedClock {
        fn date_time(&self) -> String {
            "2026-12-01 15:00".into()
        }

        fn iso_8601(&self) -> String {
            String::new()
        }

        fn stamp(&self) -> String {
            String::new()
        }
    }

    #[test]
    fn consolidates_inspections_into_a_report() {
        let use_case = AnalyzeSystem::new(vec![Box::new(SourceInspection::new(BrokenSource))], Box::new(FixedClock));
        let report = use_case.execute();
        assert_eq!(report.generated_at(), "2026-12-01 15:00");
        assert_eq!(report.status(), Status::WithFailures { failures: 1, warnings: 0 });
    }
}
