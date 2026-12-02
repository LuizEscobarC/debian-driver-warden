use super::Step;
use crate::shared::NvidiaFlavor;
use crate::workstation::Repository;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NvidiaToggle {
    Disable,
    Enable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpdateOptions {
    pub apply: bool,
    pub flash_firmware: bool,
    pub include_nvidia: bool,
    pub include_workstation: bool,
    pub nvidia_flavor: Option<NvidiaFlavor>,
    pub nvidia_toggle: Option<NvidiaToggle>,
    pub nvidia_acpi_patch: bool,
}

impl Default for UpdateOptions {
    fn default() -> Self {
        Self {
            apply: false,
            flash_firmware: false,
            include_nvidia: true,
            include_workstation: true,
            nvidia_flavor: None,
            nvidia_toggle: None,
            nvidia_acpi_patch: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateContext {
    pub kernel: String,
    pub nvidia_gpu_present: bool,
    pub nvidia_driver_installed: bool,
    pub nvidia_flavor_installed: Option<NvidiaFlavor>,
    pub nvidia_flavor_broken: Option<NvidiaFlavor>,
    pub nvidia_disabled: bool,
    pub nvidia_acpi_patch_requested: bool,
    pub nvidia_acpi_patch_applied: bool,
    pub repositories_lack_non_free: bool,
    pub secure_boot_enabled: bool,
    pub on_ac: bool,
    pub missing_workstation_packages: Vec<String>,
    pub repositories_to_add: Vec<Repository>,
    pub insecure_ssh_entries: usize,
    pub direnv_needs_hook: bool,
}

impl UpdateContext {
    pub fn target_flavor(&self, options: &UpdateOptions) -> NvidiaFlavor {
        options
            .nvidia_flavor
            .or(self.nvidia_flavor_installed)
            .or(self.nvidia_flavor_broken.map(NvidiaFlavor::other))
            .unwrap_or(NvidiaFlavor::Proprietary)
    }

    pub fn flavor_switch(&self, options: &UpdateOptions) -> Option<NvidiaFlavor> {
        let target = options.nvidia_flavor.or(self.nvidia_flavor_broken.map(NvidiaFlavor::other))?;
        (self.nvidia_flavor_installed != Some(target) || self.nvidia_flavor_broken.is_some()).then_some(target)
    }

    pub fn nvidia_toggle_step(&self, options: &UpdateOptions) -> Option<Step> {
        match (options.nvidia_toggle?, self.nvidia_disabled) {
            (NvidiaToggle::Disable, false) => Some(Step::DisableNvidia),
            (NvidiaToggle::Enable, true) => Some(Step::EnableNvidia),
            _ => None,
        }
    }

    pub fn nvidia_active_after(&self, options: &UpdateOptions) -> bool {
        match options.nvidia_toggle {
            Some(NvidiaToggle::Disable) => false,
            Some(NvidiaToggle::Enable) => true,
            None => !self.nvidia_disabled,
        }
    }

    pub fn needs_acpi_patch(&self, options: &UpdateOptions) -> bool {
        (options.nvidia_acpi_patch || self.nvidia_acpi_patch_requested)
            && !self.nvidia_acpi_patch_applied
            && self.target_flavor(options) == NvidiaFlavor::Proprietary
    }

    pub fn flavor_to_restore_on_failure(&self, target: NvidiaFlavor) -> Option<NvidiaFlavor> {
        self.nvidia_flavor_installed.filter(|installed| *installed != target)
    }

    pub fn nvidia_driver_packages(&self, flavor: NvidiaFlavor) -> Vec<String> {
        vec![
            "linux-headers-amd64".to_owned(),
            format!("linux-headers-{}", self.kernel),
            flavor.kernel_package().to_owned(),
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
        let workstation = options.include_workstation;
        if workstation && !context.repositories_to_add.is_empty() {
            steps.push(Step::AddThirdPartyRepositories);
        }
        steps.push(Step::RefreshIndexes);
        let nvidia = options.include_nvidia && context.nvidia_gpu_present && context.nvidia_active_after(options);
        let switching = nvidia && context.flavor_switch(options).is_some();
        if switching {
            steps.push(Step::SwitchNvidiaFlavor);
        }
        steps.push(Step::UpgradePackages);
        if workstation && !context.missing_workstation_packages.is_empty() {
            steps.push(Step::InstallWorkstationPackages);
        }
        if nvidia {
            steps.push(Step::InstallNvidiaDriver);
            if context.needs_acpi_patch(options) {
                steps.push(Step::PatchNvidiaAcpiNotify);
            }
            steps.push(Step::RebuildModules);
        }
        if context.nvidia_gpu_present {
            steps.extend(context.nvidia_toggle_step(options));
        }
        if context.secure_boot_enabled {
            steps.push(Step::EnrollDkmsKey);
        }
        if workstation && context.insecure_ssh_entries > 0 {
            steps.push(Step::FixSshPermissions);
        }
        if workstation && context.direnv_needs_hook {
            steps.push(Step::HookDirenv);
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
            nvidia_flavor_installed: Some(NvidiaFlavor::Proprietary),
            nvidia_flavor_broken: None,
            nvidia_disabled: false,
            nvidia_acpi_patch_requested: false,
            nvidia_acpi_patch_applied: false,
            repositories_lack_non_free: false,
            secure_boot_enabled: true,
            on_ac: false,
            missing_workstation_packages: vec![],
            repositories_to_add: vec![],
            insecure_ssh_entries: 0,
            direnv_needs_hook: false,
        }
    }

    #[test]
    fn firmware_is_never_flashed_on_battery() {
        let options = UpdateOptions { apply: true, flash_firmware: true, ..UpdateOptions::default() };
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

    fn workstation_context() -> UpdateContext {
        UpdateContext {
            missing_workstation_packages: vec!["direnv".into(), "postgresql-client-18".into()],
            repositories_to_add: vec![Repository {
                name: "pgdg".into(),
                provides: vec!["postgresql-client-18".into()],
                list_file: String::new(),
                source_line: String::new(),
                key_url: String::new(),
                keyring: String::new(),
                fingerprint: String::new(),
            }],
            insecure_ssh_entries: 1,
            direnv_needs_hook: true,
            ..context()
        }
    }

    #[test]
    fn workstation_steps_are_ordered_around_apt() {
        let plan = UpdatePlan::build(&workstation_context(), &UpdateOptions::default());
        let position = |step| plan.steps().iter().position(|s| *s == step).expect("step present");
        assert!(position(Step::AddThirdPartyRepositories) < position(Step::RefreshIndexes));
        assert!(position(Step::UpgradePackages) < position(Step::InstallWorkstationPackages));
        assert!(plan.steps().contains(&Step::FixSshPermissions));
        assert!(plan.steps().contains(&Step::HookDirenv));
    }

    #[test]
    fn switching_to_the_open_module_happens_before_installing_the_driver() {
        let options = UpdateOptions { nvidia_flavor: Some(NvidiaFlavor::Open), ..UpdateOptions::default() };
        let plan = UpdatePlan::build(&context(), &options);
        let position = |step| plan.steps().iter().position(|s| *s == step).expect("step present");
        assert!(position(Step::SwitchNvidiaFlavor) < position(Step::InstallNvidiaDriver));
        assert!(context().nvidia_driver_packages(context().target_flavor(&options)).contains(&"nvidia-open-kernel-dkms".to_owned()));
    }

    #[test]
    fn a_half_installed_flavor_is_repaired_first_even_without_options() {
        let broken = UpdateContext {
            nvidia_flavor_installed: None,
            nvidia_flavor_broken: Some(NvidiaFlavor::Open),
            ..context()
        };
        let plan = UpdatePlan::build(&broken, &UpdateOptions::default());
        let position = |step| plan.steps().iter().position(|s| *s == step).expect("step present");
        assert!(position(Step::SwitchNvidiaFlavor) < position(Step::UpgradePackages));
        assert_eq!(broken.flavor_switch(&UpdateOptions::default()), Some(NvidiaFlavor::Proprietary));
        assert_eq!(broken.target_flavor(&UpdateOptions::default()), NvidiaFlavor::Proprietary);
    }

    #[test]
    fn a_failed_switch_restores_the_flavor_that_worked() {
        assert_eq!(context().flavor_to_restore_on_failure(NvidiaFlavor::Open), Some(NvidiaFlavor::Proprietary));
        assert_eq!(context().flavor_to_restore_on_failure(NvidiaFlavor::Proprietary), None);
    }

    #[test]
    fn the_acpi_patch_runs_after_the_driver_install_when_requested() {
        let options = UpdateOptions { nvidia_acpi_patch: true, ..UpdateOptions::default() };
        let plan = UpdatePlan::build(&context(), &options);
        let position = |step| plan.steps().iter().position(|s| *s == step).expect("step present");
        assert!(position(Step::InstallNvidiaDriver) < position(Step::PatchNvidiaAcpiNotify));
        assert!(position(Step::PatchNvidiaAcpiNotify) < position(Step::RebuildModules));
    }

    #[test]
    fn a_requested_patch_is_reapplied_after_a_driver_upgrade_and_skipped_once_applied() {
        let wiped = UpdateContext { nvidia_acpi_patch_requested: true, ..context() };
        assert!(UpdatePlan::build(&wiped, &UpdateOptions::default()).steps().contains(&Step::PatchNvidiaAcpiNotify));
        let applied = UpdateContext { nvidia_acpi_patch_applied: true, ..wiped };
        assert!(!UpdatePlan::build(&applied, &UpdateOptions::default()).steps().contains(&Step::PatchNvidiaAcpiNotify));
        assert!(!UpdatePlan::build(&context(), &UpdateOptions::default()).steps().contains(&Step::PatchNvidiaAcpiNotify));
    }

    #[test]
    fn disabling_nvidia_skips_driver_steps() {
        let options = UpdateOptions { nvidia_toggle: Some(NvidiaToggle::Disable), ..UpdateOptions::default() };
        let plan = UpdatePlan::build(&context(), &options);
        assert!(plan.steps().contains(&Step::DisableNvidia));
        assert!(!plan.steps().contains(&Step::InstallNvidiaDriver));
    }

    #[test]
    fn a_disabled_gpu_stays_off_until_re_enabled() {
        let disabled = UpdateContext { nvidia_disabled: true, ..context() };
        let plain = UpdatePlan::build(&disabled, &UpdateOptions::default());
        assert!(!plain.steps().iter().any(|s| matches!(s, Step::InstallNvidiaDriver | Step::DisableNvidia)));
        let options = UpdateOptions { nvidia_toggle: Some(NvidiaToggle::Enable), ..UpdateOptions::default() };
        let enable = UpdatePlan::build(&disabled, &options);
        assert!(enable.steps().contains(&Step::EnableNvidia));
        assert!(enable.steps().contains(&Step::InstallNvidiaDriver));
    }

    #[test]
    fn no_switch_when_the_flavor_is_already_installed() {
        let options = UpdateOptions { nvidia_flavor: Some(NvidiaFlavor::Proprietary), ..UpdateOptions::default() };
        assert!(!UpdatePlan::build(&context(), &options).steps().contains(&Step::SwitchNvidiaFlavor));
        assert!(!UpdatePlan::build(&context(), &UpdateOptions::default()).steps().contains(&Step::SwitchNvidiaFlavor));
    }

    #[test]
    fn keeps_the_installed_flavor_when_none_is_requested() {
        let open = UpdateContext { nvidia_flavor_installed: Some(NvidiaFlavor::Open), ..context() };
        assert_eq!(open.target_flavor(&UpdateOptions::default()), NvidiaFlavor::Open);
    }

    #[test]
    fn workstation_can_be_skipped() {
        let options = UpdateOptions { include_workstation: false, ..UpdateOptions::default() };
        let plan = UpdatePlan::build(&workstation_context(), &options);
        assert!(!plan.steps().iter().any(|s| matches!(
            s,
            Step::AddThirdPartyRepositories | Step::InstallWorkstationPackages | Step::FixSshPermissions | Step::HookDirenv
        )));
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
