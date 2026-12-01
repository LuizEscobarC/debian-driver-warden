#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    EnableNonFreeComponents,
    RefreshIndexes,
    UpgradePackages,
    InstallNvidiaDriver,
    RebuildModules,
    EnrollDkmsKey,
    RefreshFirmwareMetadata,
    FlashFirmware,
    ListFirmware,
    SkipFlashingOnBattery,
}

impl Step {
    pub fn description(self) -> &'static str {
        match self {
            Self::EnableNonFreeComponents => "Debian repositories (contrib, non-free, non-free-firmware)",
            Self::RefreshIndexes => "apt-get update",
            Self::UpgradePackages => "apt-get full-upgrade",
            Self::InstallNvidiaDriver => "NVIDIA driver (proprietary, via DKMS)",
            Self::RebuildModules => "Rebuild DKMS modules",
            Self::EnrollDkmsKey => "Secure Boot: enroll the DKMS key in MOK",
            Self::RefreshFirmwareMetadata => "Firmware: download LVFS metadata",
            Self::FlashFirmware => "Firmware: flash updates (BIOS, SSD...)",
            Self::ListFirmware => "Firmware: list updates (flashing not requested)",
            Self::SkipFlashingOnBattery => "Firmware: flashing SKIPPED (laptop not on AC power)",
        }
    }
}
