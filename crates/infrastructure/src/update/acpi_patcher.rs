use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use application::OperationalError;
use application::ports::{DriverPatcher, ProgressLog};
use domain::driver::{AcpiNotifyPatch, PatchOutcome};

use crate::files;
use crate::process::Process;

const SOURCES: &str = "/usr/src";
const SOURCE_PREFIX: &str = "nvidia-current-";
const DKMS_MODULE: &str = "nvidia-current";
const HANDLER_FILE: &str = "nvidia/nv-acpi.c";
const BACKUP_SUFFIX: &str = ".warden-orig";
const REQUEST_MARKER: &str = "/etc/debian-driver-warden/nvidia-acpi-patch";

fn source_tree() -> Option<PathBuf> {
    files::entries(SOURCES, SOURCE_PREFIX)
        .into_iter()
        .filter(|path| {
            files::name_of(path)
                .strip_prefix(SOURCE_PREFIX)
                .is_some_and(|version| version.starts_with(|c: char| c.is_ascii_digit()))
        })
        .next_back()
}

fn handler_source() -> Option<(PathBuf, String)> {
    let path = source_tree()?.join(HANDLER_FILE);
    let source = fs::read_to_string(&path).ok()?;
    Some((path, source))
}

pub fn acpi_patch_applied() -> bool {
    handler_source().is_some_and(|(_, source)| AcpiNotifyPatch::is_applied(&source))
}

pub fn acpi_patch_requested() -> bool {
    files::exists(REQUEST_MARKER)
}

#[derive(Clone)]
pub struct DkmsAcpiPatcher {
    process: Process,
    log: Rc<dyn ProgressLog>,
}

impl DkmsAcpiPatcher {
    pub fn new(log: Rc<dyn ProgressLog>) -> Self {
        Self { process: Process, log }
    }

    fn dkms(&self, action: &str, module: &str, kernel: &str) -> Result<(), OperationalError> {
        let log = Rc::clone(&self.log);
        self.process
            .stream("dkms", &[action, module, "-k", kernel], &move |line| log.note(line))
            .map_err(OperationalError::new)
    }

    fn rebuild(&self, version: &str) -> Result<(), OperationalError> {
        let kernel = files::read("/proc/sys/kernel/osrelease").unwrap_or_default();
        let module = format!("{DKMS_MODULE}/{version}");
        let _ = self.dkms("remove", &module, &kernel);
        self.dkms("install", &module, &kernel)
    }

    fn remember_request(version: &str) -> Result<(), OperationalError> {
        let error = |e: std::io::Error| OperationalError::new(format!("{REQUEST_MARKER}: {e}"));
        if let Some(directory) = Path::new(REQUEST_MARKER).parent() {
            fs::create_dir_all(directory).map_err(error)?;
        }
        fs::write(REQUEST_MARKER, format!("nv-acpi.c notify lock, driver {version}\n")).map_err(error)
    }

    fn write(path: &Path, content: &str) -> Result<(), OperationalError> {
        fs::write(path, content).map_err(|e| OperationalError::new(format!("{}: {e}", path.display())))
    }
}

impl std::fmt::Debug for DkmsAcpiPatcher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DkmsAcpiPatcher")
    }
}

impl DriverPatcher for DkmsAcpiPatcher {
    fn serialize_acpi_notify(&self) -> Result<Vec<String>, OperationalError> {
        let (path, original) =
            handler_source().ok_or_else(|| OperationalError::new("NVIDIA DKMS source not found in /usr/src"))?;
        let version = source_tree()
            .map(|tree| files::name_of(&tree).replacen(SOURCE_PREFIX, "", 1))
            .unwrap_or_default();
        let patched = match AcpiNotifyPatch::apply(&original) {
            PatchOutcome::AlreadyPatched => {
                Self::remember_request(&version)?;
                return Ok(vec!["ACPI notify lock already present".to_owned()]);
            }
            PatchOutcome::Unrecognized => {
                return Err(OperationalError::new(format!(
                    "{} does not match the known handler: unknown driver layout, run `governance driver --ask`",
                    path.display()
                )));
            }
            PatchOutcome::Patched(patched) => patched,
        };
        let backup = PathBuf::from(format!("{}{BACKUP_SUFFIX}", path.display()));
        Self::write(&backup, &original)?;
        Self::write(&path, &patched)?;
        if let Err(error) = self.rebuild(&version) {
            self.log.alert(&format!("Patched driver failed to build ({error}); restoring the original source"));
            Self::write(&path, &original)?;
            return match self.rebuild(&version) {
                Ok(()) => Err(OperationalError::new("the ACPI notify lock did not build; the original driver was restored")),
                Err(rollback) => Err(OperationalError::new(format!(
                    "the patched driver failed and the original did not rebuild ({rollback}): run `governance update --apply --nvidia-off` before rebooting"
                ))),
            };
        }
        Self::remember_request(&version)?;
        Ok(vec![
            format!("{}: ACPI notifications serialized (original kept as {})", path.display(), files::name_of(&backup)),
            format!("{DKMS_MODULE}/{version} rebuilt and signed; reboot to load it"),
        ])
    }
}
