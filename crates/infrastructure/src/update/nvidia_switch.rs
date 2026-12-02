use std::fs;
use std::rc::Rc;

use application::OperationalError;
use application::ports::{NvidiaSwitch, ProgressLog};

use crate::files;
use crate::process::Process;

pub const MODPROBE_OFF: &str = "/etc/modprobe.d/00-debian-driver-warden-nvidia-off.conf";
const UDEV_POWER: &str = "/etc/udev/rules.d/80-debian-driver-warden-nvidia-off.rules";
const MODULES: [&str; 5] = ["nvidia", "nvidia_drm", "nvidia_modeset", "nvidia_uvm", "nvidia_peermem"];
const UDEV_RULE: &str =
    "ACTION==\"add\", SUBSYSTEM==\"pci\", ATTR{vendor}==\"0x10de\", ATTR{power/control}=\"auto\"\n";

pub fn nvidia_disabled() -> bool {
    files::exists(MODPROBE_OFF)
}

pub fn modprobe_rules() -> String {
    MODULES.iter().map(|module| format!("install {module} /bin/false\n")).collect()
}

#[derive(Clone)]
pub struct ModprobeNvidiaSwitch {
    process: Process,
    log: Rc<dyn ProgressLog>,
}

impl ModprobeNvidiaSwitch {
    pub fn new(log: Rc<dyn ProgressLog>) -> Self {
        Self { process: Process, log }
    }

    fn regenerate_initramfs(&self) -> Result<(), OperationalError> {
        let log = Rc::clone(&self.log);
        self.process
            .stream("update-initramfs", &["-u"], &move |line| log.note(line))
            .map_err(OperationalError::new)
    }

    fn write(path: &str, content: &str) -> Result<(), OperationalError> {
        fs::write(path, content).map_err(|e| OperationalError::new(format!("{path}: {e}")))
    }
}

impl std::fmt::Debug for ModprobeNvidiaSwitch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ModprobeNvidiaSwitch")
    }
}

impl NvidiaSwitch for ModprobeNvidiaSwitch {
    fn disable(&self) -> Result<Vec<String>, OperationalError> {
        Self::write(MODPROBE_OFF, &modprobe_rules())?;
        Self::write(UDEV_POWER, UDEV_RULE)?;
        self.regenerate_initramfs()?;
        Ok(vec![
            format!("{MODPROBE_OFF}: NVIDIA modules will not load"),
            format!("{UDEV_POWER}: idle NVIDIA GPU allowed to power down"),
            "reboot to run on the Intel GPU only (the HDMI port stays off)".to_owned(),
        ])
    }

    fn enable(&self) -> Result<Vec<String>, OperationalError> {
        for path in [MODPROBE_OFF, UDEV_POWER] {
            if files::exists(path) {
                fs::remove_file(path).map_err(|e| OperationalError::new(format!("{path}: {e}")))?;
            }
        }
        self.regenerate_initramfs()?;
        Ok(vec!["NVIDIA modules allowed again; reboot to load the driver".to_owned()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_every_nvidia_module() {
        let rules = modprobe_rules();
        for module in MODULES {
            assert!(rules.contains(&format!("install {module} /bin/false")));
        }
    }

    #[test]
    fn sorts_before_the_debian_nvidia_configuration() {
        let name = MODPROBE_OFF.rsplit('/').next().unwrap();
        assert!(name < "nvidia.conf" && name < "nvidia-blacklists-nouveau.conf");
    }
}
