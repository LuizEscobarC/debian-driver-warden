use std::collections::HashMap;

use application::ports::Source;
use domain::diagnostics::{Modeset, NvidiaDriver, NvidiaGpu, NvidiaParameters, NvidiaState, Powerd};
use domain::shared::Version;
use regex::Regex;

use super::session;
use crate::files;
use crate::process::Process;

const NVIDIA_VENDOR: &str = "10de:";
const DRIVER_PACKAGES: [&str; 2] = ["nvidia-kernel-dkms", "nvidia-open-kernel-dkms"];
const TELEMETRY_FIELDS: &str = "name,driver_version,pstate,temperature.gpu,power.draw,enforced.power.limit,power.default_limit,power.max_limit,memory.used,memory.total,clocks_event_reasons.active";

#[derive(Debug, Default)]
pub struct NvidiaSource {
    process: Process,
}

impl NvidiaSource {
    pub fn has_gpu(&self) -> bool {
        self.gpu_line().is_some()
    }

    fn gpu_line(&self) -> Option<String> {
        self.process
            .lines("lspci", &["-d", NVIDIA_VENDOR])
            .into_iter()
            .find(|line| line.contains("VGA") || line.contains("3D"))
    }

    fn driver_in_use(&self) -> Option<String> {
        self.process
            .lines("lspci", &["-k", "-d", NVIDIA_VENDOR])
            .iter()
            .find_map(|line| line.trim().strip_prefix("Kernel driver in use: ").map(str::to_owned))
    }

    fn smi(&self, query: &str) -> Option<String> {
        let output = self.process.run("nvidia-smi", &[&format!("--query-gpu={query}"), "--format=csv,noheader"])?;
        output.success.then(|| output.stdout.lines().next().unwrap_or_default().trim().to_owned())
    }

    fn module_parameters() -> HashMap<String, String> {
        files::read("/proc/driver/nvidia/params")
            .unwrap_or_default()
            .lines()
            .filter_map(|line| line.split_once(':'))
            .map(|(key, value)| (key.trim().to_owned(), value.trim().to_owned()))
            .collect()
    }

    fn modeset() -> (Modeset, bool) {
        if let Some(value) = files::read("/sys/module/nvidia_drm/parameters/modeset") {
            return (if value == "Y" { Modeset::Enabled } else { Modeset::Disabled }, true);
        }
        let configuration = Regex::new(r"^\s*options\s+nvidia[-_]drm\s.*modeset=1").expect("valid pattern");
        let in_cmdline = files::read("/proc/cmdline").is_some_and(|c| c.contains("nvidia-drm.modeset=1"));
        let in_modprobe = files::entries("/etc/modprobe.d", "")
            .iter()
            .filter_map(files::read)
            .any(|content| content.lines().any(|line| configuration.is_match(line)));
        (if in_cmdline || in_modprobe { Modeset::Enabled } else { Modeset::Disabled }, false)
    }

    fn powerd(&self) -> Powerd {
        if self.process.text("systemctl", &["is-active", "nvidia-powerd.service"]) == "active" {
            Powerd::Active
        } else if self.process.succeeds("dpkg", &["-s", "nvidia-powerd"]) {
            Powerd::InstalledInactive
        } else {
            Powerd::NotInstalled
        }
    }

    fn runtime_power_state(gpu_line: &str) -> String {
        let address = gpu_line.split_whitespace().next().unwrap_or_default();
        files::read(format!("/sys/bus/pci/devices/0000:{address}/power/runtime_status")).unwrap_or_default()
    }

    fn parameters(&self, gpu_line: &str) -> NvidiaParameters {
        let module = Self::module_parameters();
        let value = |key: &str| module.get(key).cloned().unwrap_or_else(|| "?".to_owned());
        let (modeset, modeset_read_from_module) = Self::modeset();
        NvidiaParameters {
            preserves_video_memory: module.get("PreserveVideoMemoryAllocations").map(|v| v != "0"),
            gsp_firmware: value("EnableGpuFirmware"),
            dynamic_power_management: value("DynamicPowerManagement"),
            modeset,
            modeset_read_from_module,
            suspend_service_enabled: self.process.text("systemctl", &["is-enabled", "nvidia-suspend.service"])
                == "enabled",
            powerd: self.powerd(),
            runtime_power_state: Self::runtime_power_state(gpu_line),
            default_power_limit: self.smi("power.default_limit").unwrap_or_default(),
            max_power_limit: self.smi("power.max_limit").unwrap_or_default(),
        }
    }

    fn driver(&self, gpu_line: &str) -> NvidiaDriver {
        let in_use = self.driver_in_use();
        match (in_use.as_deref(), self.smi("driver_version")) {
            (Some("nvidia"), Some(version)) => NvidiaDriver::Proprietary {
                version,
                telemetry: self.process.lines(
                    "nvidia-smi",
                    &[&format!("--query-gpu={TELEMETRY_FIELDS}"), "--format=csv"],
                ),
                parameters: Some(self.parameters(gpu_line)),
            },
            (Some("nouveau"), _) => NvidiaDriver::Nouveau,
            _ => NvidiaDriver::Unavailable { driver_in_use: in_use },
        }
    }

    fn driver_package(&self) -> Option<Version> {
        DRIVER_PACKAGES.iter().find_map(|package| {
            let version = self.process.text("dpkg-query", &["-W", "-f=${Version}", package]);
            Version::parse(&version)
        })
    }

    fn backports_kernels(&self) -> Vec<String> {
        self.process
            .lines("dpkg-query", &["-W", "-f=${Package} ${Version}\n", "linux-image-*"])
            .into_iter()
            .filter(|line| line.contains("bpo"))
            .collect()
    }
}

impl Source for NvidiaSource {
    type Fact = NvidiaGpu;

    fn collect(&self) -> NvidiaGpu {
        NvidiaGpu(self.gpu_line().map(|gpu_line| NvidiaState {
            driver: self.driver(&gpu_line),
            driver_package: self.driver_package(),
            kernel: Version::parse(&session::kernel_release()),
            backports_kernels: self.backports_kernels(),
            session: session::current(),
            disabled_on_purpose: crate::update::nvidia_disabled(),
        }))
    }
}
