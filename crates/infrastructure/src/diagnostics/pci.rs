use application::ports::Source;
use domain::diagnostics::{PciBus, PciDevice};

use crate::process::Process;

#[derive(Debug, Default)]
pub struct LspciSource {
    process: Process,
}

impl LspciSource {
    pub fn parse(listing: &str) -> Vec<PciDevice> {
        let mut devices: Vec<PciDevice> = Vec::new();
        for line in listing.lines() {
            if !line.starts_with(char::is_whitespace) && !line.is_empty() {
                devices.push(PciDevice { description: line.to_owned(), driver: None });
            } else if let Some(driver) = line.trim().strip_prefix("Kernel driver in use: ") {
                if let Some(device) = devices.last_mut() {
                    device.driver = Some(driver.to_owned());
                }
            }
        }
        devices
    }
}

impl Source for LspciSource {
    type Fact = PciBus;

    fn collect(&self) -> PciBus {
        PciBus { devices: Self::parse(&self.process.text("lspci", &["-k"])) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_devices_and_drivers() {
        let listing = "00:00.0 Host bridge: Intel\n01:00.0 VGA compatible controller: NVIDIA\n\tSubsystem: Dell\n\tKernel driver in use: nvidia\n\tKernel modules: nvidia\n";
        let devices = LspciSource::parse(listing);
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[0].driver, None);
        assert_eq!(devices[1].driver.as_deref(), Some("nvidia"));
    }
}
