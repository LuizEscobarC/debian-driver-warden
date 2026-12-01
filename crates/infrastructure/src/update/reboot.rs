use application::ports::RebootIndicator;

use crate::files;

#[derive(Debug, Default)]
pub struct RebootRequiredFile;

impl RebootIndicator for RebootRequiredFile {
    fn reboot_pending(&self) -> bool {
        files::exists("/var/run/reboot-required")
    }
}
