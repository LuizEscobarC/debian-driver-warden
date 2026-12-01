use super::Assessable;
use crate::shared::{Assessment, Finding};

const MAX_CACHE_AGE_DAYS: u64 = 7;
const TOLERATED_KERNELS: usize = 2;

#[derive(Debug, Clone, Default)]
pub struct Packages {
    pub non_free_firmware_enabled: bool,
    pub upgradable: Vec<String>,
    pub cache_age_days: u64,
    pub relevant_installed: Vec<String>,
    pub installed_kernels: usize,
}

impl Packages {
    fn assess_pending(&self) -> Finding {
        if !self.upgradable.is_empty() {
            Finding::warning("Packages", format!("{} package(s) to upgrade", self.upgradable.len()))
        } else if self.cache_age_days > MAX_CACHE_AGE_DAYS {
            Finding::warning(
                "Packages",
                format!("apt cache is {} days old: result may be outdated", self.cache_age_days),
            )
        } else {
            Finding::ok("Packages", format!("No pending upgrades (cache {} day(s) old)", self.cache_age_days))
        }
    }
}

impl Assessable for Packages {
    fn assess(&self) -> Assessment {
        let mut assessment = Assessment::of("Packages").with_finding(if self.non_free_firmware_enabled {
            Finding::ok("Repositories", "non-free-firmware enabled")
        } else {
            Finding::failure("Repositories", "non-free-firmware missing: firmware will not be updated")
        });
        let pending = if self.upgradable.is_empty() {
            vec!["(no pending packages)".to_owned()]
        } else {
            self.upgradable.clone()
        };
        assessment.add_evidence(
            "Package upgrades",
            std::iter::once(format!("apt cache: {} day(s) old", self.cache_age_days)).chain(pending),
        );
        assessment.add(self.assess_pending());
        assessment.add_evidence("Firmware and driver packages", self.relevant_installed.iter().cloned());
        if self.installed_kernels > TOLERATED_KERNELS {
            assessment.add(Finding::warning(
                "Kernels",
                format!("{} kernels installed: consider apt autoremove", self.installed_kernels),
            ));
        }
        assessment
    }
}
