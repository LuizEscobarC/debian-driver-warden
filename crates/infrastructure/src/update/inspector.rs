use application::OperationalError;
use application::ports::UpdateInspector;
use domain::update::UpdateContext;

use crate::diagnostics::NvidiaSource;
use crate::files;
use crate::process::Process;

const SOURCES_LIST: &str = "/etc/apt/sources.list";

#[derive(Debug, Default)]
pub struct DebianUpdateInspector {
    process: Process,
}

impl DebianUpdateInspector {
    pub fn lacks_non_free(sources: &str) -> bool {
        sources
            .lines()
            .any(|line| line.starts_with("deb ") && line.contains("debian") && line.ends_with(" main non-free-firmware"))
    }

    fn on_ac() -> bool {
        files::entries("/sys/class/power_supply", "A")
            .iter()
            .any(|supply| files::read(supply.join("online")).as_deref() == Some("1"))
    }
}

impl UpdateInspector for DebianUpdateInspector {
    fn context(&self) -> Result<UpdateContext, OperationalError> {
        let kernel = files::read("/proc/sys/kernel/osrelease")
            .ok_or_else(|| OperationalError::new("could not read the kernel release"))?;
        Ok(UpdateContext {
            kernel,
            nvidia_gpu_present: NvidiaSource::default().has_gpu(),
            nvidia_driver_installed: self.process.succeeds("dpkg", &["-s", "nvidia-driver"]),
            repositories_lack_non_free: Self::lacks_non_free(&files::read(SOURCES_LIST).unwrap_or_default()),
            secure_boot_enabled: self.process.text("mokutil", &["--sb-state"]).contains("enabled"),
            on_ac: Self::on_ac(),
        })
    }

    fn upgradable_packages(&self) -> Vec<String> {
        self.process
            .lines("apt-get", &["-s", "-o", "Debug::NoLocking=1", "full-upgrade"])
            .into_iter()
            .filter(|line| line.starts_with("Inst") || line.starts_with("Remv"))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_sources_without_contrib_and_non_free() {
        assert!(DebianUpdateInspector::lacks_non_free("deb http://deb.debian.org/debian/ trixie main non-free-firmware"));
        assert!(!DebianUpdateInspector::lacks_non_free(
            "deb http://deb.debian.org/debian/ trixie main contrib non-free non-free-firmware"
        ));
    }
}
