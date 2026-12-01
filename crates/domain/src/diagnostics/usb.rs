use super::Assessable;
use crate::shared::{Assessment, Finding};

#[derive(Debug, Clone)]
pub struct UsbInterface {
    pub description: String,
    pub driver: Option<String>,
}

#[derive(Debug, Clone)]
pub struct UsbInputPeripheral {
    pub product: String,
    pub autosuspend: bool,
}

#[derive(Debug, Clone, Default)]
pub struct UsbBus {
    pub devices: Vec<String>,
    pub interfaces: Vec<UsbInterface>,
    pub input_peripherals: Vec<UsbInputPeripheral>,
}

impl Assessable for UsbBus {
    fn assess(&self) -> Assessment {
        if self.devices.is_empty() {
            return Assessment::empty();
        }
        let mut assessment = Assessment::of("USB devices")
            .with_evidence("USB devices", self.devices.iter().cloned())
            .with_evidence("USB interfaces and drivers", self.interfaces.iter().map(|i| i.description.clone()));
        let without_driver = self.interfaces.iter().filter(|i| i.driver.is_none()).count();
        assessment.add(if without_driver > 0 {
            Finding::warning("USB", format!("{without_driver} USB interface(s) without a driver"))
        } else {
            Finding::ok("USB", format!("{} devices, every interface has a driver", self.devices.len()))
        });
        self.input_peripherals
            .iter()
            .filter(|p| p.autosuspend)
            .for_each(|p| {
                assessment.add(Finding::warning(
                    "USB input",
                    format!("{} has autosuspend enabled (power/control=auto): may cause input lag", p.product),
                ))
            });
        assessment
    }
}
