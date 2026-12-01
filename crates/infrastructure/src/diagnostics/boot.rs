use application::ports::Source;
use domain::diagnostics::{Boot, DkmsKey, SecureBoot};

use super::session;
use crate::files;
use crate::process::Process;

const DKMS_PUBLIC_KEY: &str = "/var/lib/dkms/mok.pub";

#[derive(Debug, Default)]
pub struct MokDkmsSource {
    process: Process,
}

impl MokDkmsSource {
    fn dkms_key(&self) -> DkmsKey {
        if !files::exists(DKMS_PUBLIC_KEY) {
            return DkmsKey::Missing;
        }
        let output = self.process.run("mokutil", &["--test-key", DKMS_PUBLIC_KEY]);
        if output.is_some_and(|o| o.stdout.contains("already enrolled")) {
            DkmsKey::Enrolled
        } else {
            DkmsKey::NotEnrolled
        }
    }

    fn secure_boot(&self) -> Option<SecureBoot> {
        if !self.process.is_installed("mokutil") {
            return None;
        }
        let description = self.process.lines("mokutil", &["--sb-state"]).into_iter().next().unwrap_or_default();
        Some(SecureBoot {
            enabled: description.contains("enabled"),
            description,
            dkms_key: self.dkms_key(),
            enrollment_pending: !files::entries("/sys/firmware/efi/efivars", "MokNew-").is_empty(),
        })
    }
}

impl Source for MokDkmsSource {
    type Fact = Boot;

    fn collect(&self) -> Boot {
        let kernel = session::kernel_release();
        Boot {
            secure_boot: self.secure_boot(),
            dkms_modules: self.process.is_installed("dkms").then(|| self.process.lines("dkms", &["status"])),
            headers_installed: self.process.succeeds("dpkg", &["-s", &format!("linux-headers-{kernel}")]),
            kernel,
        }
    }
}
