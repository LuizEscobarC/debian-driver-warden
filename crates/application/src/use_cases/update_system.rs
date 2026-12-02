use std::fmt;
use std::rc::Rc;

use domain::shared::NvidiaFlavor;
use domain::update::{Step, UpdateContext, UpdateOptions, UpdateOutcome, UpdatePlan};

use crate::OperationalError;
use crate::ports::{
    DebianRepositories, DkmsModules, DriverPatcher, FirmwareUpdater, HomeMaintenance, MokEnroller, NvidiaSwitch,
    PackageManager, ProgressLog, RebootIndicator, RepositoryRegistrar, UpdateInspector,
};

pub struct UpdatePorts {
    pub inspector: Box<dyn UpdateInspector>,
    pub repositories: Box<dyn DebianRepositories>,
    pub third_party: Box<dyn RepositoryRegistrar>,
    pub home: Box<dyn HomeMaintenance>,
    pub gpu: Box<dyn NvidiaSwitch>,
    pub patcher: Box<dyn DriverPatcher>,
    pub packages: Box<dyn PackageManager>,
    pub modules: Box<dyn DkmsModules>,
    pub mok: Box<dyn MokEnroller>,
    pub firmware: Box<dyn FirmwareUpdater>,
    pub reboot: Box<dyn RebootIndicator>,
    pub log: Rc<dyn ProgressLog>,
}

impl fmt::Debug for UpdatePorts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("UpdatePorts")
    }
}

#[derive(Debug, Clone)]
pub struct Simulation {
    pub plan: UpdatePlan,
    pub upgradable: Vec<String>,
    pub context: UpdateContext,
    pub pending_firmware: Vec<String>,
}

pub struct UpdateSystem {
    ports: UpdatePorts,
}

impl UpdateSystem {
    pub fn new(ports: UpdatePorts) -> Self {
        Self { ports }
    }

    pub fn simulate(&self, options: &UpdateOptions) -> Result<Simulation, OperationalError> {
        let context = self.ports.inspector.context()?;
        Ok(Simulation {
            plan: UpdatePlan::build(&context, options),
            upgradable: self.ports.inspector.upgradable_packages(),
            pending_firmware: self.ports.firmware.pending(),
            context,
        })
    }

    pub fn apply(&self, options: &UpdateOptions) -> Result<UpdateOutcome, OperationalError> {
        let context = self.ports.inspector.context()?;
        let mut outcome = UpdateOutcome::default();
        let mut unavailable = Vec::new();
        for step in UpdatePlan::build(&context, options).steps() {
            self.ports.log.step(step.description());
            self.run(*step, &context, options, &mut outcome, &mut unavailable)?;
        }
        if self.ports.reboot.reboot_pending() {
            outcome.require_reboot();
        }
        Ok(outcome)
    }

    fn add_repositories(&self, context: &UpdateContext, unavailable: &mut Vec<String>) {
        for repository in &context.repositories_to_add {
            match self.ports.third_party.register(repository) {
                Ok(message) => self.ports.log.note(&message),
                Err(error) => {
                    self.ports.log.alert(&format!("{} skipped: {error}", repository.name));
                    unavailable.extend(repository.provides.iter().cloned());
                }
            }
        }
    }

    fn install_workstation_packages(&self, context: &UpdateContext, unavailable: &[String]) -> Result<(), OperationalError> {
        let installable: Vec<String> = context
            .missing_workstation_packages
            .iter()
            .filter(|package| !unavailable.contains(package))
            .cloned()
            .collect();
        unavailable
            .iter()
            .filter(|package| context.missing_workstation_packages.contains(package))
            .for_each(|package| self.ports.log.alert(&format!("{package} not installed: its repository was skipped")));
        if installable.is_empty() {
            return Ok(());
        }
        self.ports.packages.install(&installable)
    }

    fn swap(&self, install: NvidiaFlavor, remove: NvidiaFlavor) -> Result<(), OperationalError> {
        self.ports
            .packages
            .replace(&[install.kernel_package().to_owned()], &[remove.kernel_package().to_owned()])
    }

    fn switch_flavor(&self, target: NvidiaFlavor, context: &UpdateContext) -> Result<(), OperationalError> {
        let Err(error) = self.swap(target, target.other()) else {
            return Ok(());
        };
        let Some(previous) = context.flavor_to_restore_on_failure(target) else {
            return Err(error);
        };
        self.ports.log.alert(&format!("The NVIDIA {target} failed to install ({error}); restoring the {previous}"));
        match self.swap(previous, target) {
            Ok(()) => Err(OperationalError::new(format!(
                "the NVIDIA {target} could not be installed; the {previous} was restored, the machine is safe to reboot"
            ))),
            Err(rollback) => Err(OperationalError::new(format!(
                "the NVIDIA {target} failed ({error}) and restoring the {previous} also failed ({rollback}): do NOT reboot, run `governance update --apply --nvidia-proprietary`"
            ))),
        }
    }

    fn run(
        &self,
        step: Step,
        context: &UpdateContext,
        options: &UpdateOptions,
        outcome: &mut UpdateOutcome,
        unavailable: &mut Vec<String>,
    ) -> Result<(), OperationalError> {
        let log = &self.ports.log;
        match step {
            Step::EnableNonFreeComponents => log.note(&self.ports.repositories.enable_non_free_components()?),
            Step::AddThirdPartyRepositories => self.add_repositories(context, unavailable),
            Step::InstallWorkstationPackages => self.install_workstation_packages(context, unavailable)?,
            Step::FixSshPermissions => match self.ports.home.secure_ssh() {
                Ok(fixed) => fixed.iter().for_each(|line| log.note(line)),
                Err(error) => log.alert(&format!("Could not fix ~/.ssh permissions: {error}")),
            },
            Step::HookDirenv => match self.ports.home.hook_direnv() {
                Ok(message) => log.note(&message),
                Err(error) => log.alert(&format!("Could not hook direnv: {error}")),
            },
            Step::RefreshIndexes => self.ports.packages.refresh_indexes()?,
            Step::UpgradePackages => self.ports.packages.upgrade_all()?,
            Step::PatchNvidiaAcpiNotify => {
                self.ports.patcher.serialize_acpi_notify()?.iter().for_each(|line| log.note(line));
                outcome.require_reboot();
            }
            Step::DisableNvidia => {
                self.ports.gpu.disable()?.iter().for_each(|line| log.note(line));
                outcome.require_reboot();
            }
            Step::EnableNvidia => {
                self.ports.gpu.enable()?.iter().for_each(|line| log.note(line));
                outcome.require_reboot();
            }
            Step::SwitchNvidiaFlavor => {
                if let Some(target) = context.flavor_switch(options) {
                    self.switch_flavor(target, context)?;
                    log.note(&format!("now using the NVIDIA {target}; reboot to load it"));
                    outcome.require_reboot();
                }
            }
            Step::InstallNvidiaDriver => {
                self.ports.packages.install(&context.nvidia_driver_packages(context.target_flavor(options)))?
            }
            Step::RebuildModules => match self.ports.modules.rebuild() {
                Ok(modules) => modules.iter().for_each(|m| log.note(m)),
                Err(error) => log.alert(&format!("DKMS returned an error: {error}")),
            },
            Step::EnrollDkmsKey => {
                let enrollment = self.ports.mok.enroll_dkms_key()?;
                log.note(enrollment.describe());
                outcome.record_enrollment(enrollment);
            }
            Step::RefreshFirmwareMetadata => {
                if let Err(error) = self.ports.firmware.refresh_metadata() {
                    log.alert(&format!("Could not download LVFS metadata: {error}"));
                }
            }
            Step::FlashFirmware => match self.ports.firmware.flash() {
                Ok(()) => outcome.require_reboot(),
                Err(error) => log.alert(&format!("fwupd did not flash firmware: {error}")),
            },
            Step::ListFirmware => {
                self.ports.firmware.pending().iter().for_each(|line| log.note(line));
                log.note("firmware flashing not requested (use --firmware)");
            }
            Step::SkipFlashingOnBattery => {
                log.alert("Laptop is not on AC power: firmware flashing SKIPPED for safety");
            }
        }
        Ok(())
    }
}

impl fmt::Debug for UpdateSystem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("UpdateSystem")
    }
}
