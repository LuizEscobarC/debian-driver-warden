use std::time::{Duration, SystemTime};

use application::ports::Source;
use domain::diagnostics::Packages;

use crate::files;
use crate::process::Process;

const SECONDS_PER_DAY: u64 = 86_400;
const RELEVANT_PACKAGES: [&str; 6] = [
    "firmware-*",
    "intel-microcode",
    "amd64-microcode",
    "nvidia-driver",
    "nvidia-kernel-dkms",
    "nvidia-open-kernel-dkms",
];

#[derive(Debug, Default)]
pub struct AptSource {
    process: Process,
}

impl AptSource {
    fn source_lines() -> Vec<String> {
        std::iter::once(std::path::PathBuf::from("/etc/apt/sources.list"))
            .chain(files::entries("/etc/apt/sources.list.d", ""))
            .filter_map(files::read)
            .flat_map(|content| content.lines().map(str::to_owned).collect::<Vec<_>>())
            .filter(|line| line.starts_with("deb ") || line.starts_with("Components:"))
            .collect()
    }

    fn cache_age_days() -> u64 {
        let newest = files::entries("/var/lib/apt/lists", "")
            .iter()
            .filter(|path| files::name_of(path).ends_with("InRelease"))
            .filter_map(|path| path.metadata().and_then(|m| m.modified()).ok())
            .max()
            .unwrap_or(SystemTime::UNIX_EPOCH);
        SystemTime::now().duration_since(newest).unwrap_or(Duration::ZERO).as_secs() / SECONDS_PER_DAY
    }

    fn installed(&self, patterns: &[&str]) -> Vec<String> {
        let mut args = vec!["-W", "-f=${db:Status-Abbrev} ${Package} ${Version}\n"];
        args.extend_from_slice(patterns);
        self.process
            .lines("dpkg-query", &args)
            .into_iter()
            .filter(|line| line.starts_with("ii"))
            .map(|line| line.split_whitespace().skip(1).collect::<Vec<_>>().join(" "))
            .collect()
    }
}

impl Source for AptSource {
    type Fact = Packages;

    fn collect(&self) -> Packages {
        Packages {
            non_free_firmware_enabled: Self::source_lines()
                .iter()
                .any(|line| (line.contains("debian") || line.starts_with("Components:")) && line.contains("non-free-firmware")),
            upgradable: self
                .process
                .lines("apt", &["list", "--upgradable"])
                .into_iter()
                .filter(|line| !line.starts_with("Listing") && !line.starts_with("WARNING"))
                .collect(),
            cache_age_days: Self::cache_age_days(),
            relevant_installed: self.installed(&RELEVANT_PACKAGES),
            installed_kernels: self.installed(&["linux-image-[0-9]*"]).len(),
        }
    }
}
