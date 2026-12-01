use std::env;

use application::ports::Source;
use domain::diagnostics::SystemIdentity;

use super::session;
use crate::files;

const KIB_PER_GIB: f64 = 1024.0 * 1024.0;

#[derive(Debug, Default)]
pub struct SystemIdentitySource;

impl SystemIdentitySource {
    fn cpu_field(cpuinfo: &str, field: &str) -> String {
        cpuinfo
            .lines()
            .find(|line| line.starts_with(field))
            .and_then(|line| line.split_once(':'))
            .map(|(_, value)| value.trim().to_owned())
            .unwrap_or_default()
    }

    fn meminfo_gib(meminfo: &str, field: &str) -> f64 {
        meminfo
            .lines()
            .find(|line| line.starts_with(field))
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|kib| kib.parse::<f64>().ok())
            .map_or(0.0, |kib| kib / KIB_PER_GIB)
    }

    fn dmi(field: &str) -> String {
        files::read(format!("/sys/class/dmi/id/{field}")).unwrap_or_default()
    }
}

impl Source for SystemIdentitySource {
    type Fact = SystemIdentity;

    fn collect(&self) -> SystemIdentity {
        let cpuinfo = files::read("/proc/cpuinfo").unwrap_or_default();
        let meminfo = files::read("/proc/meminfo").unwrap_or_default();
        SystemIdentity {
            debian: files::read("/etc/debian_version").unwrap_or_default(),
            kernel: session::kernel_release(),
            model: format!("{} {}", Self::dmi("sys_vendor"), Self::dmi("product_name")),
            bios: format!("{} ({})", Self::dmi("bios_version"), Self::dmi("bios_date")),
            cpu: Self::cpu_field(&cpuinfo, "model name"),
            microcode: Self::cpu_field(&cpuinfo, "microcode"),
            memory: format!(
                "{:.1} GiB total, {:.1} GiB available",
                Self::meminfo_gib(&meminfo, "MemTotal"),
                Self::meminfo_gib(&meminfo, "MemAvailable")
            ),
            session: session::current(),
            desktop: env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "?".to_owned()),
            tpm: files::read("/sys/class/tpm/tpm0/tpm_version_major"),
        }
    }
}
