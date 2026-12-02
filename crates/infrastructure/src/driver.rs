use std::path::PathBuf;

use application::OperationalError;
use application::ports::{Advisor, DriverInspector};
use domain::driver::DriverFacts;
use domain::shared::{NvidiaFlavor, Version};

use crate::diagnostics::session;
use crate::process::Process;
use crate::update::{acpi_patch_applied, nvidia_disabled};

const NVIDIA_VENDOR: &str = "10de:";
const ASSISTANT: &str = "claude";

#[derive(Debug, Default)]
pub struct DebianDriverInspector {
    process: Process,
}

impl DebianDriverInspector {
    fn gpu(&self) -> Option<String> {
        self.process
            .lines("lspci", &["-d", NVIDIA_VENDOR])
            .into_iter()
            .find(|line| line.contains("VGA") || line.contains("3D"))
            .map(|line| line.split_once(": ").map_or(line.clone(), |(_, name)| name.to_owned()))
    }

    fn installed(&self, package: &str) -> Option<String> {
        let status = self.process.text("dpkg-query", &["-W", "-f=${db:Status-Abbrev}${Version}", package]);
        status.strip_prefix("ii ").map(str::to_owned)
    }

    fn flavor(&self) -> Option<NvidiaFlavor> {
        [NvidiaFlavor::Proprietary, NvidiaFlavor::Open]
            .into_iter()
            .find(|flavor| self.installed(flavor.kernel_package()).is_some())
    }

    pub fn parse_detect(output: &str) -> Option<String> {
        output
            .lines()
            .map(str::trim)
            .find(|line| line.starts_with("nvidia-") && !line.contains(' '))
            .map(str::to_owned)
    }

    fn detected_package(&self) -> Option<String> {
        self.process.is_installed("nvidia-detect").then(|| Self::parse_detect(&self.process.text("nvidia-detect", &[])))?
    }

    fn candidates(&self) -> Vec<String> {
        let mut versions: Vec<String> = self
            .process
            .lines("apt-cache", &["madison", "nvidia-driver"])
            .iter()
            .filter_map(|line| line.split('|').nth(1).map(|version| version.trim().to_owned()))
            .collect();
        versions.dedup();
        versions
    }

    fn acpi_crash_seen(&self) -> bool {
        ["0", "-1"].iter().any(|boot| {
            self.process
                .text("journalctl", &["--no-pager", "-q", "-k", "-b", boot])
                .contains("rm_acpi_notify")
        })
    }
}

impl DriverInspector for DebianDriverInspector {
    fn facts(&self) -> DriverFacts {
        DriverFacts {
            gpu: self.gpu(),
            kernel: Version::parse(&session::kernel_release()),
            installed_driver: self.installed("nvidia-driver").and_then(|version| Version::parse(&version)),
            flavor: self.flavor(),
            detected_package: self.detected_package(),
            candidates: self.candidates(),
            acpi_crash_seen: self.acpi_crash_seen(),
            acpi_patch_applied: acpi_patch_applied(),
            disabled: nvidia_disabled(),
        }
    }
}

#[derive(Debug)]
pub struct ClaudeCliAdvisor {
    repository: PathBuf,
    process: Process,
}

impl ClaudeCliAdvisor {
    pub fn new(repository: PathBuf) -> Self {
        Self { repository, process: Process }
    }
}

impl Advisor for ClaudeCliAdvisor {
    fn is_available(&self) -> bool {
        self.process.is_installed(ASSISTANT)
    }

    fn ask(&self, brief: &str) -> Result<String, OperationalError> {
        match self.process.run_in(&self.repository, ASSISTANT, &["-p", brief]) {
            Some(output) if output.success => Ok(output.stdout.trim().to_owned()),
            Some(output) => Err(OperationalError::new(output.stderr.trim())),
            None => Err(OperationalError::new("could not run the claude CLI")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_package_recommended_by_nvidia_detect() {
        let output = "Detected NVIDIA GPUs:\n01:00.0 VGA [10de:25ec]\n\nIt is recommended to install the\n    nvidia-driver\npackage.\n";
        assert_eq!(DebianDriverInspector::parse_detect(output).as_deref(), Some("nvidia-driver"));
        assert_eq!(DebianDriverInspector::parse_detect("No NVIDIA GPU detected."), None);
    }
}
