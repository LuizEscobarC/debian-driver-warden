use domain::scheduling::Schedule;

use crate::OperationalError;

pub trait AnalysisScheduler {
    fn install(&self, schedule: &Schedule) -> Result<Vec<String>, OperationalError>;
    fn remove(&self) -> Result<(), OperationalError>;
}
