use std::path::Path;

use application::ports::Source;
use domain::diagnostics::{UsbBus, UsbInputPeripheral, UsbInterface};

use crate::files;
use crate::process::Process;

const HID_CLASS: &str = "03";

#[derive(Debug, Default)]
pub struct LsusbSource {
    process: Process,
}

impl LsusbSource {
    fn devices(&self) -> Vec<String> {
        self.process
            .lines("lsusb", &[])
            .into_iter()
            .filter(|line| !line.contains("root hub"))
            .map(|line| line.split_once("ID ").map_or(line.clone(), |(_, rest)| rest.to_owned()))
            .collect()
    }

    fn interfaces(&self) -> Vec<UsbInterface> {
        self.process
            .lines("lsusb", &["-t"])
            .into_iter()
            .filter(|line| !line.contains("Class=Hub"))
            .map(|line| {
                let driver = line
                    .split("Driver=")
                    .nth(1)
                    .map(|rest| rest.split(',').next().unwrap_or_default().trim().to_owned())
                    .filter(|driver| !driver.is_empty() && driver != "[none]");
                UsbInterface { description: line.trim().to_owned(), driver }
            })
            .collect()
    }

    fn is_hid(device: &Path) -> bool {
        files::entries(device.parent().unwrap_or(device), &format!("{}:", files::name_of(device)))
            .iter()
            .any(|interface| files::read(interface.join("bInterfaceClass")).as_deref() == Some(HID_CLASS))
    }

    fn input_peripherals() -> Vec<UsbInputPeripheral> {
        files::entries("/sys/bus/usb/devices", "")
            .into_iter()
            .filter(|path| {
                let name = files::name_of(path);
                name.contains('-') && !name.contains(':')
            })
            .filter(|path| Self::is_hid(path))
            .filter_map(|path| {
                Some(UsbInputPeripheral {
                    product: files::read(path.join("product"))?,
                    autosuspend: files::read(path.join("power/control")).as_deref() == Some("auto"),
                })
            })
            .collect()
    }
}

impl Source for LsusbSource {
    type Fact = UsbBus;

    fn collect(&self) -> UsbBus {
        UsbBus { devices: self.devices(), interfaces: self.interfaces(), input_peripherals: Self::input_peripherals() }
    }
}
