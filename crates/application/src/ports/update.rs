use domain::update::{KeyEnrollment, UpdateContext};
use domain::workstation::Repository;

use crate::OperationalError;

pub trait UpdateInspector {
    fn context(&self) -> Result<UpdateContext, OperationalError>;
    fn upgradable_packages(&self) -> Vec<String>;
}

pub trait DebianRepositories {
    fn enable_non_free_components(&self) -> Result<String, OperationalError>;
}

pub trait PackageManager {
    fn refresh_indexes(&self) -> Result<(), OperationalError>;
    fn upgrade_all(&self) -> Result<(), OperationalError>;
    fn install(&self, packages: &[String]) -> Result<(), OperationalError>;
    fn replace(&self, install: &[String], remove: &[String]) -> Result<(), OperationalError>;
}

pub trait DkmsModules {
    fn rebuild(&self) -> Result<Vec<String>, OperationalError>;
}

pub trait MokEnroller {
    fn enroll_dkms_key(&self) -> Result<KeyEnrollment, OperationalError>;
}

pub trait FirmwareUpdater {
    fn refresh_metadata(&self) -> Result<(), OperationalError>;
    fn flash(&self) -> Result<(), OperationalError>;
    fn pending(&self) -> Vec<String>;
}

pub trait RepositoryRegistrar {
    fn register(&self, repository: &Repository) -> Result<String, OperationalError>;
}

pub trait HomeMaintenance {
    fn secure_ssh(&self) -> Result<Vec<String>, OperationalError>;
    fn hook_direnv(&self) -> Result<String, OperationalError>;
}

pub trait DriverPatcher {
    fn serialize_acpi_notify(&self) -> Result<Vec<String>, OperationalError>;
}

pub trait NvidiaSwitch {
    fn disable(&self) -> Result<Vec<String>, OperationalError>;
    fn enable(&self) -> Result<Vec<String>, OperationalError>;
}

pub trait RebootIndicator {
    fn reboot_pending(&self) -> bool;
}

pub trait ProgressLog {
    fn step(&self, text: &str);
    fn note(&self, text: &str);
    fn alert(&self, text: &str);
}
