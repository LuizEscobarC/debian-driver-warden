use std::path::Path;

use application::ports::Source;
use domain::diagnostics::{Fan, InternalBattery, Power, Sensor};

use crate::files;

const MILLIDEGREES_PER_DEGREE: i32 = 1000;

#[derive(Debug, Default)]
pub struct SysfsPowerSource;

impl SysfsPowerSource {
    fn capacity(battery: &Path, energy: &str, charge: &str) -> Option<u64> {
        files::read_number(battery.join(energy)).or_else(|| files::read_number(battery.join(charge)))
    }

    fn batteries() -> Vec<InternalBattery> {
        files::entries("/sys/class/power_supply", "BAT")
            .iter()
            .map(|battery| InternalBattery {
                name: files::name_of(battery),
                status: files::read(battery.join("status")).unwrap_or_default(),
                charge: files::read_number(battery.join("capacity")),
                full_capacity: Self::capacity(battery, "energy_full", "charge_full"),
                design_capacity: Self::capacity(battery, "energy_full_design", "charge_full_design"),
                cycles: files::read_number(battery.join("cycle_count")),
            })
            .collect()
    }

    fn on_ac() -> bool {
        files::entries("/sys/class/power_supply", "A")
            .iter()
            .any(|supply| files::read(supply.join("online")).as_deref() == Some("1"))
    }

    fn inputs(hwmon: &Path, prefix: &str) -> Vec<std::path::PathBuf> {
        files::entries(hwmon, prefix)
            .into_iter()
            .filter(|path| files::name_of(path).ends_with("_input"))
            .collect()
    }

    fn sensors() -> Vec<Sensor> {
        files::entries("/sys/class/hwmon", "hwmon")
            .iter()
            .flat_map(|hwmon| {
                let source = files::read(hwmon.join("name")).unwrap_or_default();
                Self::inputs(hwmon, "temp").into_iter().filter_map(move |input| {
                    let name = files::name_of(&input);
                    let label_path = input.with_file_name(name.replace("_input", "_label"));
                    Some(Sensor {
                        source: source.clone(),
                        label: files::read(label_path).unwrap_or_else(|| name.replace("_input", "")),
                        celsius: files::read_number::<i32>(&input)? / MILLIDEGREES_PER_DEGREE,
                    })
                })
            })
            .collect()
    }

    fn fans() -> Vec<Fan> {
        files::entries("/sys/class/hwmon", "hwmon")
            .iter()
            .flat_map(|hwmon| {
                let source = files::read(hwmon.join("name")).unwrap_or_default();
                Self::inputs(hwmon, "fan").into_iter().filter_map(move |input| {
                    Some(Fan {
                        source: source.clone(),
                        name: files::name_of(&input).replace("_input", ""),
                        rpm: files::read_number(&input)?,
                    })
                })
            })
            .collect()
    }
}

impl Source for SysfsPowerSource {
    type Fact = Power;

    fn collect(&self) -> Power {
        Power {
            batteries: Self::batteries(),
            on_ac: Self::on_ac(),
            platform_profile: files::read("/sys/firmware/acpi/platform_profile").unwrap_or_default(),
            cpu_governor: files::read("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor").unwrap_or_default(),
            sensors: Self::sensors(),
            fans: Self::fans(),
        }
    }
}
