use application::OperationalError;
use application::ports::DkmsModules;

use crate::process::Process;

#[derive(Debug, Default)]
pub struct DkmsCli {
    process: Process,
}

impl DkmsModules for DkmsCli {
    fn rebuild(&self) -> Result<Vec<String>, OperationalError> {
        let output = self
            .process
            .run("dkms", &["autoinstall"])
            .ok_or_else(|| OperationalError::new("dkms not found"))?;
        if !output.success {
            return Err(OperationalError::new(output.stderr.trim()));
        }
        Ok(self.process.lines("dkms", &["status"]))
    }
}
