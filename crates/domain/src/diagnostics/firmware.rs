use super::Assessable;
use crate::shared::{Assessment, Finding};

#[derive(Debug, Clone)]
pub struct FirmwareUpdate {
    pub device: String,
    pub current_version: String,
    pub new_version: String,
}

impl FirmwareUpdate {
    fn line(&self) -> String {
        format!("{}: {} -> {}", self.device, self.current_version, self.new_version)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Firmware {
    pub available: bool,
    pub devices: Vec<String>,
    pub updates: Vec<FirmwareUpdate>,
}

impl Assessable for Firmware {
    fn assess(&self) -> Assessment {
        if !self.available {
            return Assessment::empty();
        }
        let mut assessment =
            Assessment::of("Firmware").with_evidence("Firmware devices (fwupd)", self.devices.iter().cloned());
        if self.updates.is_empty() {
            assessment.add(Finding::ok("Firmware", "BIOS/SSD/others have no update on LVFS (local metadata)"));
        } else {
            assessment.add_evidence("Available firmware updates", self.updates.iter().map(FirmwareUpdate::line));
            assessment.add(Finding::warning(
                "Firmware",
                format!(
                    "{} device(s) with new firmware (run `governance update --apply --firmware`)",
                    self.updates.len()
                ),
            ));
        }
        assessment
    }
}
