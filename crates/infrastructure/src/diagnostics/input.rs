use application::ports::Source;
use domain::diagnostics::{Input, PeripheralBattery};

use crate::files;

#[derive(Debug, Default)]
pub struct InputDevicesSource;

impl InputDevicesSource {
    fn devices() -> Vec<String> {
        files::read("/proc/bus/input/devices")
            .unwrap_or_default()
            .lines()
            .filter_map(|line| line.strip_prefix("N: Name="))
            .map(|name| name.trim_matches('"').to_owned())
            .collect()
    }

    fn batteries() -> Vec<PeripheralBattery> {
        files::entries("/sys/class/power_supply", "hidpp_battery_")
            .iter()
            .map(|battery| PeripheralBattery {
                name: files::read(battery.join("model_name")).unwrap_or_default(),
                level: files::read(battery.join("capacity_level")).unwrap_or_default(),
                capacity: files::read_number(battery.join("capacity")),
            })
            .collect()
    }
}

impl Source for InputDevicesSource {
    type Fact = Input;

    fn collect(&self) -> Input {
        Input { devices: Self::devices(), batteries: Self::batteries() }
    }
}
