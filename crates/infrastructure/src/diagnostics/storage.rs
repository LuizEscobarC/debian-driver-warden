use std::path::Path;

use application::ports::Source;
use domain::diagnostics::{Ssd, Storage};

use crate::files;
use crate::process::Process;

const MILLIDEGREES_PER_DEGREE: i32 = 1000;

#[derive(Debug, Default)]
pub struct StorageSource {
    process: Process,
}

impl StorageSource {
    fn nvme_temperature(controller: &Path) -> Option<i32> {
        [controller.to_path_buf(), controller.join("device/hwmon")]
            .iter()
            .flat_map(|directory| files::entries(directory, "hwmon"))
            .find_map(|hwmon| files::read_number::<i32>(hwmon.join("temp1_input")))
            .map(|millidegrees| millidegrees / MILLIDEGREES_PER_DEGREE)
    }

    fn ssds() -> Vec<Ssd> {
        files::entries("/sys/class/nvme", "nvme")
            .iter()
            .map(|controller| Ssd {
                model: files::read(controller.join("model")).unwrap_or_default(),
                firmware: files::read(controller.join("firmware_rev")).unwrap_or_default(),
                temperature: Self::nvme_temperature(controller),
            })
            .collect()
    }

    fn root_usage(&self) -> Option<u8> {
        self.process
            .lines("df", &["--output=pcent", "/"])
            .last()
            .and_then(|line| line.trim().trim_end_matches('%').parse().ok())
    }
}

impl Source for StorageSource {
    type Fact = Storage;

    fn collect(&self) -> Storage {
        Storage {
            disks: self
                .process
                .lines("lsblk", &["-d", "-o", "NAME,TRAN,MODEL,SIZE,ROTA"])
                .into_iter()
                .filter(|line| !line.starts_with("loop") && !line.starts_with("zram"))
                .collect(),
            ssds: Self::ssds(),
            smart_available: self.process.is_installed("smartctl"),
            root_usage: self.root_usage(),
        }
    }
}
