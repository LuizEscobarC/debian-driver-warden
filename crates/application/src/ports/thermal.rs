use crate::OperationalError;

pub trait PowerProfiles {
    fn activate(&self, profile: &str) -> Result<(), OperationalError>;
}

pub trait Confirmation {
    fn confirm(&self, question: &str) -> bool;
}
