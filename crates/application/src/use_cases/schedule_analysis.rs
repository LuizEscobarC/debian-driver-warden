use std::fmt;

use domain::scheduling::Schedule;

use crate::OperationalError;
use crate::ports::AnalysisScheduler;

pub struct ScheduleAnalysis {
    scheduler: Box<dyn AnalysisScheduler>,
}

impl ScheduleAnalysis {
    pub fn new(scheduler: Box<dyn AnalysisScheduler>) -> Self {
        Self { scheduler }
    }

    pub fn install(&self) -> Result<Vec<String>, OperationalError> {
        self.scheduler.install(&Schedule::weekly())
    }

    pub fn remove(&self) -> Result<(), OperationalError> {
        self.scheduler.remove()
    }
}

impl fmt::Debug for ScheduleAnalysis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ScheduleAnalysis")
    }
}
