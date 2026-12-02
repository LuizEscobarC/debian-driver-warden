use application::OperationalError;
use application::ports::UpdateInspector;
use std::path::{Path, PathBuf};

use domain::shared::NvidiaFlavor;
use domain::update::UpdateContext;
use domain::workstation::{Repository, Workstation};

use crate::diagnostics::NvidiaSource;
use crate::files;
use crate::process::Process;
use crate::workstation::{TargetUser, WorkstationSource};

const SOURCES_LIST: &str = "/etc/apt/sources.list";

#[derive(Debug)]
pub struct DebianUpdateInspector {
    process: Process,
    workstation: WorkstationSource,
}

impl DebianUpdateInspector {
    pub fn new(manifest: PathBuf) -> Self {
        Self { process: Process, workstation: WorkstationSource::new(manifest) }
    }

    fn workstation(&self) -> Option<Workstation> {
        TargetUser::resolve().map(|user| self.workstation.collect_for(&user))
    }

    fn repositories_to_add(&self, missing: &[String]) -> Vec<Repository> {
        let profile = self.workstation.profile();
        profile
            .repositories_for(missing)
            .filter(|repository| !Path::new(&repository.list_file).exists())
            .cloned()
            .collect()
    }

    pub fn lacks_non_free(sources: &str) -> bool {
        sources
            .lines()
            .any(|line| line.starts_with("deb ") && line.contains("debian") && line.ends_with(" main non-free-firmware"))
    }

    fn status(&self, flavor: NvidiaFlavor) -> String {
        self.process.text("dpkg-query", &["-W", "-f=${db:Status-Abbrev}", flavor.kernel_package()])
    }

    fn installed_flavor(&self) -> Option<NvidiaFlavor> {
        [NvidiaFlavor::Open, NvidiaFlavor::Proprietary].into_iter().find(|flavor| self.status(*flavor).starts_with("ii"))
    }

    fn broken_flavor(&self) -> Option<NvidiaFlavor> {
        [NvidiaFlavor::Open, NvidiaFlavor::Proprietary].into_iter().find(|flavor| {
            let status = self.status(*flavor);
            status.starts_with('i') && !status.starts_with("ii")
        })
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
        let workstation = self.workstation();
        let missing = workstation.as_ref().map(|w| w.missing_packages.clone()).unwrap_or_default();
        Ok(UpdateContext {
            repositories_to_add: self.repositories_to_add(&missing),
            insecure_ssh_entries: workstation.as_ref().map_or(0, |w| w.insecure_ssh_entries().count()),
            direnv_needs_hook: workstation.as_ref().is_some_and(|w| w.direnv.needs_hook()),
            missing_workstation_packages: missing,
            kernel,
            nvidia_gpu_present: NvidiaSource::default().has_gpu(),
            nvidia_driver_installed: self.process.succeeds("dpkg", &["-s", "nvidia-driver"]),
            nvidia_flavor_installed: self.installed_flavor(),
            nvidia_flavor_broken: self.broken_flavor(),
            nvidia_disabled: super::nvidia_disabled(),
            nvidia_acpi_patch_requested: super::acpi_patch_requested(),
            nvidia_acpi_patch_applied: super::acpi_patch_applied(),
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
