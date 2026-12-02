use super::Assessable;
use crate::shared::{Assessment, Finding, Session, Version};

const FIRST_DRIVER_SAFE_WITH_MODESET: u32 = 580;
const KERNEL_REQUIRING_NEWER_DRIVER: Version = Version::new(6, 16);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modeset {
    Enabled,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Powerd {
    Active,
    InstalledInactive,
    NotInstalled,
}

#[derive(Debug, Clone)]
pub struct NvidiaParameters {
    pub preserves_video_memory: Option<bool>,
    pub gsp_firmware: String,
    pub dynamic_power_management: String,
    pub modeset: Modeset,
    pub modeset_read_from_module: bool,
    pub suspend_service_enabled: bool,
    pub powerd: Powerd,
    pub runtime_power_state: String,
    pub default_power_limit: String,
    pub max_power_limit: String,
}

impl NvidiaParameters {
    fn lines(&self) -> Vec<String> {
        let origin = if self.modeset_read_from_module { "module" } else { "configuration" };
        vec![
            format!(
                "PreserveVideoMemoryAllocations: {}",
                self.preserves_video_memory.map_or("?", |v| if v { "1" } else { "0" })
            ),
            format!("Suspend service:                {}", if self.suspend_service_enabled { "enabled" } else { "disabled" }),
            format!("EnableGpuFirmware (GSP):        {}", self.gsp_firmware),
            format!("DynamicPowerManagement:         {} (3 = power off idle GPU)", self.dynamic_power_management),
            format!("nvidia-drm modeset:             {:?} (read from {origin})", self.modeset),
            format!("nvidia-powerd (Dynamic Boost):  {:?}", self.powerd),
            format!("Runtime power state:            {}", self.runtime_power_state),
        ]
    }
}

#[derive(Debug, Clone)]
pub enum NvidiaDriver {
    Proprietary {
        version: String,
        telemetry: Vec<String>,
        parameters: Option<NvidiaParameters>,
    },
    Nouveau,
    Unavailable {
        driver_in_use: Option<String>,
    },
}

#[derive(Debug, Clone)]
pub struct NvidiaState {
    pub driver: NvidiaDriver,
    pub driver_package: Option<Version>,
    pub kernel: Option<Version>,
    pub backports_kernels: Vec<String>,
    pub session: Session,
    pub disabled_on_purpose: bool,
}

impl NvidiaState {
    fn assess_driver(&self, assessment: &mut Assessment) {
        match &self.driver {
            NvidiaDriver::Proprietary { version, telemetry, .. } => {
                assessment.add_evidence("NVIDIA GPU", telemetry.iter().cloned());
                assessment.add(Finding::ok("NVIDIA GPU", format!("Proprietary driver {version} active")));
            }
            NvidiaDriver::Nouveau => assessment.add(Finding::warning(
                "NVIDIA GPU",
                "Using nouveau (no CUDA). Run `governance update` to install the proprietary driver",
            )),
            NvidiaDriver::Unavailable { driver_in_use } => assessment.add(Finding::failure(
                "NVIDIA GPU",
                format!(
                    "nvidia driver not loaded (current driver: {}). Check Secure Boot/MOK and DKMS",
                    driver_in_use.as_deref().unwrap_or("none")
                ),
            )),
        }
    }

    fn assess_compatibility(&self, assessment: &mut Assessment) {
        let Some(package) = self.driver_package else {
            return;
        };
        if let Some(kernel) = self.kernel {
            assessment.add(
                if package.major() < FIRST_DRIVER_SAFE_WITH_MODESET && kernel >= KERNEL_REQUIRING_NEWER_DRIVER {
                    Finding::failure(
                        "Kernel vs driver",
                        format!(
                            "Kernel {kernel} with driver {}: kernel {KERNEL_REQUIRING_NEWER_DRIVER}+ requires driver {FIRST_DRIVER_SAFE_WITH_MODESET}+ (DKMS will not build)",
                            package.major()
                        ),
                    )
                } else {
                    Finding::ok(
                        "Kernel vs driver",
                        format!("Kernel {kernel} is compatible with NVIDIA driver {}", package.major()),
                    )
                },
            );
        }
        if let Some(first) = self.backports_kernels.first() {
            assessment.add(Finding::warning(
                "Backports kernel",
                format!("Backports kernel installed: {first}. Incompatible with driver {}", package.major()),
            ));
        }
    }

    fn assess_parameters(&self, version: &str, parameters: &NvidiaParameters, assessment: &mut Assessment) {
        assessment.add_evidence("NVIDIA driver parameters", parameters.lines());
        if parameters.suspend_service_enabled && parameters.preserves_video_memory == Some(false) {
            assessment.add(Finding::info(
                "NVIDIA suspend",
                "Suspend services enabled but PreserveVideoMemoryAllocations=0. If the screen stays black after resume, set it to 1",
            ));
        }
        assessment.add(self.assess_modeset(version, parameters.modeset));
        assessment.add(Finding::info(
            "NVIDIA GSP",
            format!(
                "GSP firmware: {}. If the desktop stutters, try NVreg_EnableGpuFirmware=0",
                parameters.gsp_firmware
            ),
        ));
        assessment.add_optional(match parameters.powerd {
            Powerd::Active => None,
            Powerd::InstalledInactive => Some(Finding::warning(
                "NVIDIA Dynamic Boost",
                "nvidia-powerd installed but inactive: systemctl enable --now nvidia-powerd",
            )),
            Powerd::NotInstalled => Some(Finding::info(
                "NVIDIA Dynamic Boost",
                format!(
                    "nvidia-powerd not installed: GPU limited to {} (max {}). Optional for gaming",
                    parameters.default_power_limit, parameters.max_power_limit
                ),
            )),
        });
    }

    fn assess_modeset(&self, version: &str, modeset: Modeset) -> Finding {
        let legacy_driver = Version::parse(version).is_some_and(|v| v.major() < FIRST_DRIVER_SAFE_WITH_MODESET);
        match (modeset, self.session) {
            (Modeset::Enabled, _) if legacy_driver => Finding::failure(
                "NVIDIA modeset",
                format!(
                    "nvidia-drm modeset=1 with driver {version} froze this laptop. Remove it from /etc/modprobe.d/ and GRUB"
                ),
            ),
            (Modeset::Disabled, Session::Wayland) if legacy_driver => Finding::failure(
                "NVIDIA modeset",
                "Wayland requires modeset=1, which freezes this laptop with the legacy driver: use an X11 session (GNOME on Xorg)",
            ),
            (Modeset::Disabled, Session::Wayland) => {
                Finding::failure("NVIDIA modeset", "Wayland session requires nvidia-drm modeset=1")
            }
            (Modeset::Enabled, session) => Finding::ok("NVIDIA modeset", format!("modeset enabled, {session} session")),
            (Modeset::Disabled, session) => Finding::ok(
                "NVIDIA modeset",
                format!("modeset disabled, {session} session (stable setup for driver {version})"),
            ),
        }
    }
}

impl Assessable for NvidiaState {
    fn assess(&self) -> Assessment {
        let mut assessment = Assessment::of("NVIDIA GPU");
        if self.disabled_on_purpose {
            return assessment.with_finding(Finding::info(
                "NVIDIA GPU",
                "Driver disabled on purpose (Intel only, HDMI off). Re-enable: `governance update --apply --nvidia-on`",
            ));
        }
        self.assess_driver(&mut assessment);
        self.assess_compatibility(&mut assessment);
        if let NvidiaDriver::Proprietary { version, parameters: Some(parameters), .. } = &self.driver {
            self.assess_parameters(version, parameters, &mut assessment);
        }
        assessment
    }
}

#[derive(Debug, Clone)]
pub struct NvidiaGpu(pub Option<NvidiaState>);

impl Assessable for NvidiaGpu {
    fn assess(&self) -> Assessment {
        self.0.as_ref().map_or_else(Assessment::empty, Assessable::assess)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::Severity;

    fn parameters(modeset: Modeset) -> NvidiaParameters {
        NvidiaParameters {
            preserves_video_memory: Some(false),
            gsp_firmware: "18".into(),
            dynamic_power_management: "3".into(),
            modeset,
            modeset_read_from_module: false,
            suspend_service_enabled: true,
            powerd: Powerd::NotInstalled,
            runtime_power_state: "active".into(),
            default_power_limit: "80.00 W".into(),
            max_power_limit: "95.00 W".into(),
        }
    }

    fn state(modeset: Modeset, session: Session, kernel: Version) -> NvidiaState {
        NvidiaState {
            driver: NvidiaDriver::Proprietary {
                version: "550.163.01".into(),
                telemetry: vec![],
                parameters: Some(parameters(modeset)),
            },
            driver_package: Version::parse("550.163.01-2"),
            kernel: Some(kernel),
            backports_kernels: vec![],
            session,
            disabled_on_purpose: false,
        }
    }

    fn severity_of(assessment: &Assessment, subject: &str) -> Severity {
        assessment
            .findings()
            .iter()
            .find(|f| f.subject() == subject)
            .map(Finding::severity)
            .expect("finding present")
    }

    #[test]
    fn modeset_with_driver_550_is_a_failure() {
        let assessment = state(Modeset::Enabled, Session::X11, Version::new(6, 12)).assess();
        assert_eq!(severity_of(&assessment, "NVIDIA modeset"), Severity::Failure);
    }

    #[test]
    fn x11_without_modeset_is_stable() {
        let assessment = state(Modeset::Disabled, Session::X11, Version::new(6, 12)).assess();
        assert_eq!(severity_of(&assessment, "NVIDIA modeset"), Severity::Ok);
    }

    #[test]
    fn wayland_with_driver_550_is_a_failure() {
        let assessment = state(Modeset::Disabled, Session::Wayland, Version::new(6, 12)).assess();
        assert_eq!(severity_of(&assessment, "NVIDIA modeset"), Severity::Failure);
    }

    #[test]
    fn kernel_616_with_driver_550_is_a_failure() {
        let assessment = state(Modeset::Disabled, Session::X11, Version::new(6, 16)).assess();
        assert_eq!(severity_of(&assessment, "Kernel vs driver"), Severity::Failure);
    }

    #[test]
    fn kernel_612_with_driver_550_is_compatible() {
        let assessment = state(Modeset::Disabled, Session::X11, Version::new(6, 12)).assess();
        assert_eq!(severity_of(&assessment, "Kernel vs driver"), Severity::Ok);
    }

    #[test]
    fn a_gpu_disabled_on_purpose_is_informational() {
        let mut disabled = state(Modeset::Disabled, Session::X11, Version::new(6, 12));
        disabled.disabled_on_purpose = true;
        disabled.driver = NvidiaDriver::Unavailable { driver_in_use: None };
        let assessment = disabled.assess();
        assert_eq!(assessment.findings().len(), 1);
        assert_eq!(assessment.findings()[0].severity(), Severity::Info);
    }

    #[test]
    fn no_gpu_produces_no_section() {
        assert!(NvidiaGpu(None).assess().is_empty());
    }
}
