use application::ports::PolicyContextSource;
use domain::policy::PolicyContext;
use domain::shared::Version;

use crate::process::Process;

#[derive(Debug, Default)]
pub struct DpkgPolicyContext {
    process: Process,
}

impl PolicyContextSource for DpkgPolicyContext {
    fn context(&self) -> PolicyContext {
        let version = self.process.text("dpkg-query", &["-W", "-f=${Version}", "nvidia-kernel-dkms"]);
        PolicyContext { nvidia_driver_major: Version::parse(&version).map(|v| v.major()) }
    }
}
