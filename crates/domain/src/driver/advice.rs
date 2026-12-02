use crate::shared::{NvidiaFlavor, Version};

const STANDARD_PACKAGE: &str = "nvidia-driver";
const KERNEL_WITH_PARALLEL_ACPI_NOTIFY: Version = Version::new(6, 8);
const LAST_DRIVER_KNOWN_AFFECTED: u32 = 580;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DriverFacts {
    pub gpu: Option<String>,
    pub kernel: Option<Version>,
    pub installed_driver: Option<Version>,
    pub flavor: Option<NvidiaFlavor>,
    pub detected_package: Option<String>,
    pub candidates: Vec<String>,
    pub acpi_crash_seen: bool,
    pub acpi_patch_applied: bool,
    pub disabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DriverDecision {
    NoGpu,
    Install { package: String },
    PatchAcpiNotify { reason: String },
    Keep { reason: String },
    Unknown { reason: String },
}

impl DriverFacts {
    fn exposed_to_parallel_acpi_notify(&self, driver: Version) -> bool {
        self.flavor == Some(NvidiaFlavor::Proprietary)
            && self.kernel.is_some_and(|kernel| kernel >= KERNEL_WITH_PARALLEL_ACPI_NOTIFY)
            && driver.major() <= LAST_DRIVER_KNOWN_AFFECTED
    }

    fn decide_installation(&self) -> DriverDecision {
        match self.detected_package.as_deref() {
            Some(STANDARD_PACKAGE) => DriverDecision::Install { package: STANDARD_PACKAGE.to_owned() },
            Some(other) => DriverDecision::Unknown {
                reason: format!("nvidia-detect recommends {other}, a driver branch the rules do not cover"),
            },
            None => DriverDecision::Unknown {
                reason: "no driver installed and nvidia-detect is not available to identify the right branch".to_owned(),
            },
        }
    }

    fn decide_for(&self, driver: Version) -> DriverDecision {
        if self.acpi_patch_applied {
            return DriverDecision::Keep {
                reason: format!("driver {driver} with the ACPI notify lock applied"),
            };
        }
        if self.exposed_to_parallel_acpi_notify(driver) {
            let evidence = if self.acpi_crash_seen { "crashes in rm_acpi_notify were logged" } else { "no crash logged yet" };
            return DriverDecision::PatchAcpiNotify {
                reason: format!(
                    "proprietary driver {driver} on kernel 6.8+ handles parallel ACPI notifications without a lock ({evidence})"
                ),
            };
        }
        if self.acpi_crash_seen {
            return DriverDecision::Unknown {
                reason: format!("driver {driver} crashed in rm_acpi_notify outside the combinations the rules know"),
            };
        }
        DriverDecision::Keep { reason: format!("driver {driver} has no known problem on this kernel") }
    }

    pub fn decide(&self) -> DriverDecision {
        if self.gpu.is_none() {
            return DriverDecision::NoGpu;
        }
        self.installed_driver.map_or_else(|| self.decide_installation(), |driver| self.decide_for(driver))
    }

    pub fn lines(&self) -> Vec<String> {
        let text = |value: Option<String>| value.unwrap_or_else(|| "none".to_owned());
        vec![
            format!("GPU: {}", text(self.gpu.clone())),
            format!("Kernel: {}", text(self.kernel.map(|k| k.to_string()))),
            format!("Installed driver: {}", text(self.installed_driver.map(|d| d.to_string()))),
            format!("Kernel module: {}", text(self.flavor.map(|f| f.to_string()))),
            format!("nvidia-detect: {}", text(self.detected_package.clone())),
            format!("Available in apt: {}", if self.candidates.is_empty() { "none".to_owned() } else { self.candidates.join(", ") }),
            format!("ACPI notify crash logged: {}", self.acpi_crash_seen),
            format!("ACPI notify lock applied: {}", self.acpi_patch_applied),
            format!("Driver disabled on purpose: {}", self.disabled),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g15() -> DriverFacts {
        DriverFacts {
            gpu: Some("GeForce RTX 3050 6GB Laptop GPU".into()),
            kernel: Some(Version::new(6, 12)),
            installed_driver: Some(Version::new(550, 163)),
            flavor: Some(NvidiaFlavor::Proprietary),
            acpi_crash_seen: true,
            ..DriverFacts::default()
        }
    }

    #[test]
    fn proprietary_550_on_kernel_612_needs_the_acpi_lock() {
        assert!(matches!(g15().decide(), DriverDecision::PatchAcpiNotify { .. }));
        let quiet = DriverFacts { acpi_crash_seen: false, ..g15() };
        assert!(matches!(quiet.decide(), DriverDecision::PatchAcpiNotify { .. }));
    }

    #[test]
    fn a_patched_driver_is_kept() {
        let patched = DriverFacts { acpi_patch_applied: true, ..g15() };
        assert!(matches!(patched.decide(), DriverDecision::Keep { .. }));
    }

    #[test]
    fn old_kernels_are_not_affected() {
        let old = DriverFacts { kernel: Some(Version::new(6, 1)), acpi_crash_seen: false, ..g15() };
        assert!(matches!(old.decide(), DriverDecision::Keep { .. }));
    }

    #[test]
    fn a_crash_on_an_unknown_combination_needs_inference() {
        let newer = DriverFacts { installed_driver: Some(Version::new(595, 10)), ..g15() };
        assert!(matches!(newer.decide(), DriverDecision::Unknown { .. }));
    }

    #[test]
    fn missing_driver_follows_nvidia_detect() {
        let none = DriverFacts { installed_driver: None, flavor: None, ..g15() };
        assert!(matches!(none.decide(), DriverDecision::Unknown { .. }));
        let standard = DriverFacts { detected_package: Some("nvidia-driver".into()), ..none.clone() };
        assert_eq!(standard.decide(), DriverDecision::Install { package: "nvidia-driver".into() });
        let legacy = DriverFacts { detected_package: Some("nvidia-tesla-470-driver".into()), ..none };
        assert!(matches!(legacy.decide(), DriverDecision::Unknown { .. }));
    }

    #[test]
    fn no_gpu_needs_nothing() {
        assert_eq!(DriverFacts::default().decide(), DriverDecision::NoGpu);
    }
}
