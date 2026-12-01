use application::ports::Source;
use domain::diagnostics::Bluetooth;

use crate::files;
use crate::process::Process;

#[derive(Debug, Default)]
pub struct BluezSource {
    process: Process,
}

impl Source for BluezSource {
    type Fact = Bluetooth;

    fn collect(&self) -> Bluetooth {
        let adapter_registered = files::exists("/sys/class/bluetooth/hci0");
        Bluetooth {
            adapter_registered,
            usb_adapter_detected: self.process.text("lsusb", &[]).to_lowercase().contains("bluetooth"),
            powered: adapter_registered && self.process.text("bluetoothctl", &["show"]).contains("Powered: yes"),
            connected_devices: self
                .process
                .lines("bluetoothctl", &["devices", "Connected"])
                .iter()
                .filter_map(|line| line.splitn(3, ' ').nth(2).map(str::to_owned))
                .collect(),
        }
    }
}
