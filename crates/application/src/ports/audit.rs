use domain::audit::AuditEntry;

use crate::OperationalError;

pub trait AuditLog {
    fn append(&self, entry: &AuditEntry) -> Result<(), OperationalError>;
}
