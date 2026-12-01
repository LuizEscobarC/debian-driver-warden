use std::fmt;

use domain::audit::{AuditEntry, ToolEvent};

use crate::OperationalError;
use crate::ports::{AuditLog, Clock};

pub struct RecordAudit {
    log: Box<dyn AuditLog>,
    clock: Box<dyn Clock>,
}

impl RecordAudit {
    pub fn new(log: Box<dyn AuditLog>, clock: Box<dyn Clock>) -> Self {
        Self { log, clock }
    }

    pub fn execute(&self, user: &str, event: ToolEvent) -> Result<(), OperationalError> {
        self.log.append(&AuditEntry { timestamp: self.clock.iso_8601(), user: user.to_owned(), event })
    }
}

impl fmt::Debug for RecordAudit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RecordAudit")
    }
}
