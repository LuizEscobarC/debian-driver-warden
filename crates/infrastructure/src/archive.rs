use std::env;
use std::fs;
use std::os::unix::fs::chown;
use std::path::{Path, PathBuf};

use application::OperationalError;
use application::ports::SnapshotArchive;
use domain::diagnostics::Snapshot;
use domain::shared::{Finding, Severity};
use serde_json::{Value, json};

const INVOKING_USER_VARIABLES: [&str; 2] = ["PKEXEC_UID", "SUDO_UID"];

#[derive(Debug)]
pub struct JsonSnapshotArchive {
    path: PathBuf,
}

impl JsonSnapshotArchive {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    fn severity_name(severity: Severity) -> &'static str {
        match severity {
            Severity::Ok => "ok",
            Severity::Info => "info",
            Severity::Warning => "warning",
            Severity::Failure => "failure",
        }
    }

    fn severity_from(name: &str) -> Option<Severity> {
        match name {
            "ok" => Some(Severity::Ok),
            "info" => Some(Severity::Info),
            "warning" => Some(Severity::Warning),
            "failure" => Some(Severity::Failure),
            _ => None,
        }
    }

    pub fn serialize(snapshot: &Snapshot) -> String {
        let findings: Vec<Value> = snapshot
            .findings()
            .iter()
            .map(|f| json!({"severity": Self::severity_name(f.severity()), "subject": f.subject(), "message": f.message()}))
            .collect();
        json!({"generated_at": snapshot.generated_at(), "findings": findings}).to_string()
    }

    pub fn deserialize(text: &str) -> Option<Snapshot> {
        let document: Value = serde_json::from_str(text).ok()?;
        let findings = document["findings"]
            .as_array()?
            .iter()
            .filter_map(|f| {
                Some(Finding::new(
                    Self::severity_from(f["severity"].as_str()?)?,
                    f["subject"].as_str()?,
                    f["message"].as_str()?,
                ))
            })
            .collect();
        Some(Snapshot::new(document["generated_at"].as_str()?, findings))
    }

    fn invoking_user() -> Option<u32> {
        INVOKING_USER_VARIABLES.iter().find_map(|name| env::var(name).ok()?.parse().ok())
    }

    fn hand_back_to_invoking_user(path: &Path) {
        if let Some(uid) = Self::invoking_user() {
            if let Some(directory) = path.parent() {
                let _ = chown(directory, Some(uid), Some(uid));
            }
            let _ = chown(path, Some(uid), Some(uid));
        }
    }
}

impl SnapshotArchive for JsonSnapshotArchive {
    fn latest(&self) -> Option<Snapshot> {
        Self::deserialize(&fs::read_to_string(&self.path).ok()?)
    }

    fn store(&self, snapshot: &Snapshot) -> Result<(), OperationalError> {
        let error = |e: std::io::Error| OperationalError::new(format!("{}: {e}", self.path.display()));
        if let Some(directory) = self.path.parent() {
            fs::create_dir_all(directory).map_err(error)?;
        }
        fs::write(&self.path, Self::serialize(snapshot)).map_err(error)?;
        Self::hand_back_to_invoking_user(&self.path);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_a_snapshot() {
        let snapshot = Snapshot::new(
            "2026-12-01 15:00",
            vec![Finding::failure("NVIDIA modeset", "modeset=1 \"quoted\""), Finding::info("GSP", "18")],
        );
        let restored = JsonSnapshotArchive::deserialize(&JsonSnapshotArchive::serialize(&snapshot));
        assert_eq!(restored, Some(snapshot));
    }

    #[test]
    fn ignores_a_corrupted_archive() {
        assert_eq!(JsonSnapshotArchive::deserialize("{not json"), None);
    }
}
