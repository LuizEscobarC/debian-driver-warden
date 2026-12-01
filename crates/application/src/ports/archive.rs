use domain::diagnostics::Snapshot;

use crate::OperationalError;

pub trait SnapshotArchive {
    fn latest(&self) -> Option<Snapshot>;
    fn store(&self, snapshot: &Snapshot) -> Result<(), OperationalError>;
}
