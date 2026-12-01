use std::rc::Rc;

use application::OperationalError;
use application::ports::{FirmwareUpdater, ProgressLog};

use crate::process::Process;

#[derive(Clone)]
pub struct FwupdUpdater {
    process: Process,
    log: Rc<dyn ProgressLog>,
}

impl FwupdUpdater {
    pub fn new(log: Rc<dyn ProgressLog>) -> Self {
        Self { process: Process, log }
    }

    fn fwupdmgr(&self, args: &[&str]) -> Result<(), OperationalError> {
        let log = Rc::clone(&self.log);
        self.process
            .stream("fwupdmgr", args, &move |line| log.note(line))
            .map_err(OperationalError::new)
    }
}

impl std::fmt::Debug for FwupdUpdater {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FwupdUpdater")
    }
}

impl FirmwareUpdater for FwupdUpdater {
    fn refresh_metadata(&self) -> Result<(), OperationalError> {
        self.fwupdmgr(&["refresh", "--force"])
    }

    fn flash(&self) -> Result<(), OperationalError> {
        self.fwupdmgr(&["update", "-y", "--no-reboot-check"])
    }

    fn pending(&self) -> Vec<String> {
        self.process.lines("fwupdmgr", &["get-updates"])
    }
}
