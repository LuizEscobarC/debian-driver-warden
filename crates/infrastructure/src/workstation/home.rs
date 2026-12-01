use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;

use application::OperationalError;
use application::ports::{Clock, HomeMaintenance};
use domain::workstation::Shell;

use super::{TargetUser, WorkstationSource};
use crate::clock::LocalClock;

const HOOK_MARKER: &str = "# direnv hook added by debian-driver-warden";

#[derive(Debug)]
pub struct HomeFixer {
    user: Option<TargetUser>,
}

impl HomeFixer {
    pub fn new(user: Option<TargetUser>) -> Self {
        Self { user }
    }

    fn user(&self) -> Result<&TargetUser, OperationalError> {
        self.user.as_ref().ok_or_else(|| OperationalError::new("could not resolve the target user"))
    }
}

impl HomeMaintenance for HomeFixer {
    fn secure_ssh(&self) -> Result<Vec<String>, OperationalError> {
        let user = self.user()?;
        WorkstationSource::ssh_entries(user)
            .into_iter()
            .filter(|entry| entry.is_insecure())
            .map(|entry| {
                fs::set_permissions(user.path(&entry.path), fs::Permissions::from_mode(entry.secure_mode()))
                    .map(|()| entry.describe())
                    .map_err(|e| OperationalError::new(format!("{}: {e}", entry.path)))
            })
            .collect()
    }

    fn hook_direnv(&self) -> Result<String, OperationalError> {
        let user = self.user()?;
        let shell = Shell::from_login_shell(&user.shell);
        let (Some(rc), Some(hook)) = (shell.rc_file(), shell.direnv_hook()) else {
            return Err(OperationalError::new(format!("unsupported login shell {}", user.shell)));
        };
        let path = user.home.join(rc);
        let current = fs::read_to_string(&path).unwrap_or_default();
        if current.contains("direnv hook") {
            return Ok(format!("~/{rc} already hooks direnv"));
        }
        let error = |e: std::io::Error| OperationalError::new(format!("~/{rc}: {e}"));
        if path.exists() {
            let backup = user.home.join(format!("{rc}.bak-{}", LocalClock.stamp()));
            fs::copy(&path, &backup).map_err(error)?;
            user.hand_over(&backup);
        }
        let mut file = fs::OpenOptions::new().create(true).append(true).open(&path).map_err(error)?;
        writeln!(file, "\n{HOOK_MARKER}\n{hook}").map_err(error)?;
        user.hand_over(&path);
        Ok(format!("added `{hook}` to ~/{rc} (backup kept next to it); open a new terminal to load it"))
    }
}
