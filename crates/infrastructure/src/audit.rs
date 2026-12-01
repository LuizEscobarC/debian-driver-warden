use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

use application::OperationalError;
use application::ports::AuditLog;
use domain::audit::AuditEntry;
use serde_json::json;

#[derive(Debug)]
pub struct JsonLinesAuditLog {
    path: PathBuf,
}

impl JsonLinesAuditLog {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn serialize(entry: &AuditEntry) -> String {
        json!({
            "ts": entry.timestamp,
            "user": entry.user,
            "session": entry.event.session,
            "command": entry.event.command,
            "description": entry.event.description,
            "interrupted": entry.event.interrupted,
        })
        .to_string()
    }
}

impl AuditLog for JsonLinesAuditLog {
    fn append(&self, entry: &AuditEntry) -> Result<(), OperationalError> {
        let error = |e: std::io::Error| OperationalError::new(format!("{}: {e}", self.path.display()));
        if let Some(directory) = self.path.parent() {
            fs::create_dir_all(directory).map_err(error)?;
        }
        let mut file = OpenOptions::new().create(true).append(true).open(&self.path).map_err(error)?;
        writeln!(file, "{}", Self::serialize(entry)).map_err(error)
    }
}
