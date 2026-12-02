#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    EnableNonFreeComponents,
    AddThirdPartyRepositories,
    RefreshIndexes,
    UpgradePackages,
    InstallWorkstationPackages,
    DisableNvidia,
    EnableNvidia,
    SwitchNvidiaFlavor,
    InstallNvidiaDriver,
    PatchNvidiaAcpiNotify,
    RebuildModules,
    EnrollDkmsKey,
    FixSshPermissions,
    HookDirenv,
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
            Self::AddThirdPartyRepositories => "Third-party repositories (key fingerprint verified)",
            Self::UpgradePackages => "apt-get full-upgrade",
            Self::InstallWorkstationPackages => "Development workstation packages",
            Self::DisableNvidia => "NVIDIA: disable the GPU driver (Intel only; HDMI off)",
            Self::EnableNvidia => "NVIDIA: re-enable the GPU driver",
            Self::SwitchNvidiaFlavor => "NVIDIA: switch kernel module flavor (same driver version)",
            Self::InstallNvidiaDriver => "NVIDIA driver (via DKMS)",
            Self::PatchNvidiaAcpiNotify => "NVIDIA: serialize ACPI notifications (lock in nv-acpi.c) and rebuild",
            Self::RebuildModules => "Rebuild DKMS modules",
            Self::EnrollDkmsKey => "Secure Boot: enroll the DKMS key in MOK",
            Self::FixSshPermissions => "Fix ~/.ssh permissions",
            Self::HookDirenv => "Hook direnv into the login shell",
            Self::RefreshFirmwareMetadata => "Firmware: download LVFS metadata",
            Self::FlashFirmware => "Firmware: flash updates (BIOS, SSD...)",
            Self::ListFirmware => "Firmware: list updates (flashing not requested)",
            Self::SkipFlashingOnBattery => "Firmware: flashing SKIPPED (laptop not on AC power)",
        }
    }
}
