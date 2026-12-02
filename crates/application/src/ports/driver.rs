use domain::driver::DriverFacts;

use crate::OperationalError;

pub trait DriverInspector {
    fn facts(&self) -> DriverFacts;
}

pub trait Advisor {
    fn is_available(&self) -> bool;
    fn ask(&self, brief: &str) -> Result<String, OperationalError>;
}
