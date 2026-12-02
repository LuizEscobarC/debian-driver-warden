use std::rc::Rc;

use application::OperationalError;
use application::ports::{PackageManager, ProgressLog};

use crate::process::Process;

#[derive(Clone)]
pub struct AptPackageManager {
    process: Process,
    log: Rc<dyn ProgressLog>,
}

impl AptPackageManager {
    pub fn new(log: Rc<dyn ProgressLog>) -> Self {
        Self { process: Process, log }
    }

    fn apt(&self, args: &[&str]) -> Result<(), OperationalError> {
        let log = Rc::clone(&self.log);
        self.process
            .stream("apt-get", args, &move |line| log.note(line))
            .map_err(OperationalError::new)
    }
}

impl std::fmt::Debug for AptPackageManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AptPackageManager")
    }
}

impl PackageManager for AptPackageManager {
    fn refresh_indexes(&self) -> Result<(), OperationalError> {
        self.apt(&["update"])
    }

    fn upgrade_all(&self) -> Result<(), OperationalError> {
        self.apt(&["-y", "-o", "Dpkg::Options::=--force-confold", "full-upgrade"])
    }

    fn replace(&self, install: &[String], remove: &[String]) -> Result<(), OperationalError> {
        let removals: Vec<String> = remove.iter().map(|package| format!("{package}-")).collect();
        let mut args = vec!["-y", "install"];
        args.extend(install.iter().map(String::as_str));
        args.extend(removals.iter().map(String::as_str));
        self.apt(&args)
    }

    fn install(&self, packages: &[String]) -> Result<(), OperationalError> {
        let mut args = vec!["-y", "install"];
        args.extend(packages.iter().map(String::as_str));
        self.apt(&args)
    }
}
