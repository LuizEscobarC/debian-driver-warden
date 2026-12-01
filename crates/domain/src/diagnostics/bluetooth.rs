use super::Assessable;
use crate::shared::{Assessment, Finding};

#[derive(Debug, Clone, Default)]
pub struct Bluetooth {
    pub adapter_registered: bool,
    pub usb_adapter_detected: bool,
    pub powered: bool,
    pub connected_devices: Vec<String>,
}

impl Bluetooth {
    fn connected_summary(&self) -> String {
        if self.connected_devices.is_empty() {
            ", no device connected".to_owned()
        } else {
            format!("; connected: {}", self.connected_devices.join(","))
        }
    }
}

impl Assessable for Bluetooth {
    fn assess(&self) -> Assessment {
        let finding = match (self.adapter_registered, self.powered, self.usb_adapter_detected) {
            (true, true, _) => Finding::ok("Bluetooth", format!("Powered on{}", self.connected_summary())),
            (true, false, _) => Finding::info("Bluetooth", "Adapter present, powered off"),
            (false, _, true) => Finding::failure("Bluetooth", "USB adapter present but hci0 missing (driver/firmware)"),
            (false, _, false) => return Assessment::empty(),
        };
        Assessment::of("Bluetooth").with_finding(finding)
    }
}
