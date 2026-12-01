use std::env;
use std::os::unix::process::CommandExt;
use std::process::Command;

use crate::files;
use crate::process::Process;

#[derive(Debug, Default)]
pub struct Privileges;

impl Privileges {
    pub fn is_root(&self) -> bool {
        files::read("/proc/self/status")
            .and_then(|status| {
                status
                    .lines()
                    .find(|line| line.starts_with("Uid:"))
                    .and_then(|line| line.split_whitespace().nth(2).map(|uid| uid == "0"))
            })
            .unwrap_or(false)
    }

    pub fn reexecute_as_root(&self, args: &[String]) -> std::io::Error {
        let executable = match env::current_exe() {
            Ok(path) => path,
            Err(error) => return error,
        };
        let graphical = env::var_os("DISPLAY").is_some() || env::var_os("WAYLAND_DISPLAY").is_some();
        let elevator = if graphical && Process.is_installed("pkexec") { "pkexec" } else { "sudo" };
        Command::new(elevator).arg(executable).args(args).exec()
    }
}
