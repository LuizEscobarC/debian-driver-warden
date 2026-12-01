use super::Assessable;
use crate::shared::{Assessment, Finding};

const CLASSES_WITHOUT_OWN_DRIVER: [&str; 4] = ["Host bridge", "RAM memory", "ISA bridge", "SPI (flash)"];

#[derive(Debug, Clone)]
pub struct PciDevice {
    pub description: String,
    pub driver: Option<String>,
}

impl PciDevice {
    fn needs_no_driver(&self) -> bool {
        CLASSES_WITHOUT_OWN_DRIVER.iter().any(|class| self.description.contains(class))
    }

    fn lacks_required_driver(&self) -> bool {
        self.driver.is_none() && !self.needs_no_driver()
    }

    fn short_name(&self) -> String {
        let without_address = self
            .description
            .split_once(' ')
            .map_or(self.description.as_str(), |(_, rest)| rest);
        without_address.chars().take(60).collect()
    }

    fn line(&self) -> String {
        format!("{} => {}", self.description, self.driver.as_deref().unwrap_or("(no driver)"))
    }
}

#[derive(Debug, Clone, Default)]
pub struct PciBus {
    pub devices: Vec<PciDevice>,
}

impl Assessable for PciBus {
    fn assess(&self) -> Assessment {
        if self.devices.is_empty() {
            return Assessment::empty();
        }
        let missing: Vec<String> = self
            .devices
            .iter()
            .filter(|d| d.lacks_required_driver())
            .map(PciDevice::short_name)
            .collect();
        let finding = if missing.is_empty() {
            Finding::ok(
                "PCI",
                format!("{} devices; every device that needs a driver has one", self.devices.len()),
            )
        } else {
            Finding::failure("PCI", format!("Missing driver: {}", missing.join(";")))
        };
        Assessment::of("PCI devices")
            .with_evidence("All PCI devices and driver in use", self.devices.iter().map(PciDevice::line))
            .with_finding(finding)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::Severity;

    fn device(description: &str, driver: Option<&str>) -> PciDevice {
        PciDevice { description: description.into(), driver: driver.map(Into::into) }
    }

    #[test]
    fn host_bridge_without_driver_is_normal() {
        let bus = PciBus { devices: vec![device("00:00.0 Host bridge: Intel", None)] };
        assert_eq!(bus.assess().findings()[0].severity(), Severity::Ok);
    }

    #[test]
    fn network_card_without_driver_is_a_failure() {
        let bus = PciBus { devices: vec![device("03:00.0 Ethernet controller: Realtek", None)] };
        let assessment = bus.assess();
        let finding = &assessment.findings()[0];
        assert_eq!(finding.severity(), Severity::Failure);
        assert!(finding.message().contains("Ethernet controller"));
    }
}
