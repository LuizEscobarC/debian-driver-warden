use super::Step;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpdateOptions {
    pub apply: bool,
    pub flash_firmware: bool,
    pub include_nvidia: bool,
}

impl Default for UpdateOptions {
    fn default() -> Self {
        Self { apply: false, flash_firmware: false, include_nvidia: true }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateContext {
    pub kernel: String,
    pub nvidia_gpu_present: bool,
    pub nvidia_driver_installed: bool,
    pub repositories_lack_non_free: bool,
    pub secure_boot_enabled: bool,
    pub on_ac: bool,
}

impl UpdateContext {
    pub fn nvidia_driver_packages(&self) -> Vec<String> {
        vec![
            "linux-headers-amd64".to_owned(),
            format!("linux-headers-{}", self.kernel),
            "nvidia-kernel-dkms".to_owned(),
            "nvidia-driver".to_owned(),
            "firmware-misc-nonfree".to_owned(),
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdatePlan {
    steps: Vec<Step>,
}

impl UpdatePlan {
    pub fn build(context: &UpdateContext, options: &UpdateOptions) -> Self {
        let mut steps = Vec::new();
        if context.repositories_lack_non_free {
            steps.push(Step::EnableNonFreeComponents);
        }
        steps.extend([Step::RefreshIndexes, Step::UpgradePackages]);
        if options.include_nvidia && context.nvidia_gpu_present {
            steps.extend([Step::InstallNvidiaDriver, Step::RebuildModules]);
        }
        if context.secure_boot_enabled {
            steps.push(Step::EnrollDkmsKey);
        }
        steps.push(Step::RefreshFirmwareMetadata);
        steps.push(match (options.flash_firmware, context.on_ac) {
            (true, true) => Step::FlashFirmware,
            (true, false) => Step::SkipFlashingOnBattery,
            (false, _) => Step::ListFirmware,
        });
        Self { steps }
    }

    pub fn steps(&self) -> &[Step] {
        &self.steps
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyEnrollment {
    NoKey,
    AlreadyEnrolled,
    Scheduled { one_time_password: String },
}

impl KeyEnrollment {
    pub fn describe(&self) -> &'static str {
        match self {
            Self::NoKey => "no DKMS key to enroll",
            Self::AlreadyEnrolled => "DKMS key already enrolled",
            Self::Scheduled { .. } => "DKMS key queued for enrollment at next boot",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateOutcome {
    reboot_required: bool,
    mok_password: Option<String>,
}

impl UpdateOutcome {
    pub fn require_reboot(&mut self) {
        self.reboot_required = true;
    }

    pub fn record_enrollment(&mut self, enrollment: KeyEnrollment) {
        if let KeyEnrollment::Scheduled { one_time_password } = enrollment {
            self.reboot_required = true;
            self.mok_password = Some(one_time_password);
        }
    }

    pub fn reboot_required(&self) -> bool {
        self.reboot_required
    }

    pub fn mok_password(&self) -> Option<&str> {
        self.mok_password.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> UpdateContext {
        UpdateContext {
            kernel: "6.12.118+deb13-amd64".into(),
            nvidia_gpu_present: true,
            nvidia_driver_installed: true,
            repositories_lack_non_free: false,
            secure_boot_enabled: true,
            on_ac: false,
        }
    }

    #[test]
    fn firmware_is_never_flashed_on_battery() {
        let options = UpdateOptions { apply: true, flash_firmware: true, include_nvidia: true };
        let plan = UpdatePlan::build(&context(), &options);
        assert!(plan.steps().contains(&Step::SkipFlashingOnBattery));
        assert!(!plan.steps().contains(&Step::FlashFirmware));
    }

    #[test]
    fn without_nvidia_the_driver_is_not_installed() {
        let options = UpdateOptions { include_nvidia: false, ..UpdateOptions::default() };
        assert!(!UpdatePlan::build(&context(), &options).steps().contains(&Step::InstallNvidiaDriver));
    }

    #[test]
    fn enables_components_before_refreshing_indexes() {
        let context = UpdateContext { repositories_lack_non_free: true, ..context() };
        let plan = UpdatePlan::build(&context, &UpdateOptions::default());
        assert_eq!(&plan.steps()[..2], &[Step::EnableNonFreeComponents, Step::RefreshIndexes]);
    }

    #[test]
    fn scheduled_enrollment_requires_reboot_and_keeps_password() {
        let mut outcome = UpdateOutcome::default();
        outcome.record_enrollment(KeyEnrollment::Scheduled { one_time_password: "12345678".into() });
        assert!(outcome.reboot_required());
        assert_eq!(outcome.mok_password(), Some("12345678"));
    }

    #[test]
    fn enrollment_description_never_reveals_the_password() {
        let enrollment = KeyEnrollment::Scheduled { one_time_password: "12345678".into() };
        assert!(!enrollment.describe().contains("12345678"));
    }
}
