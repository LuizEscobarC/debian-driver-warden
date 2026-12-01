use application::ports::Source;
use domain::diagnostics::{Firmware, FirmwareUpdate};
use serde_json::Value;

use crate::process::Process;

#[derive(Debug, Default)]
pub struct FwupdSource {
    process: Process,
}

impl FwupdSource {
    pub fn parse_updates(json: &str) -> Vec<FirmwareUpdate> {
        let document: Value = serde_json::from_str(json).unwrap_or(Value::Null);
        document["Devices"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|device| {
                let release = device["Releases"].as_array()?.first()?;
                Some(FirmwareUpdate {
                    device: device["Name"].as_str().unwrap_or("?").to_owned(),
                    current_version: device["Version"].as_str().unwrap_or("?").to_owned(),
                    new_version: release["Version"].as_str().unwrap_or("?").to_owned(),
                })
            })
            .collect()
    }

    fn devices(&self) -> Vec<String> {
        self.process
            .lines("fwupdmgr", &["get-devices", "--no-unreported-check"])
            .into_iter()
            .filter(|line| line.contains("├─") || line.contains("└─") || line.contains("Current version"))
            .collect()
    }
}

impl Source for FwupdSource {
    type Fact = Firmware;

    fn collect(&self) -> Firmware {
        if !self.process.is_installed("fwupdmgr") {
            return Firmware::default();
        }
        Firmware {
            available: true,
            devices: self.devices(),
            updates: Self::parse_updates(&self.process.text("fwupdmgr", &["get-updates", "--json"])),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_devices_with_releases() {
        let json = r#"{"Devices":[{"Name":"System Firmware","Version":"1.37.0","Releases":[{"Version":"1.38.0"}]},{"Name":"SSD","Version":"1","Releases":[]}]}"#;
        let updates = FwupdSource::parse_updates(json);
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].new_version, "1.38.0");
    }

    #[test]
    fn tolerates_invalid_json() {
        assert!(FwupdSource::parse_updates("No updates available").is_empty());
    }
}
