use regex::Regex;

use super::{Block, PolicyContext, Rule};

const FIRST_SAFE_DRIVER: u32 = 580;

#[derive(Debug)]
pub struct PatternRule {
    pattern: Regex,
    exception: Option<Regex>,
    reason: &'static str,
}

impl PatternRule {
    pub fn new(pattern: &str, reason: &'static str) -> Self {
        Self { pattern: compile(pattern), exception: None, reason }
    }

    pub fn except(mut self, exception: &str) -> Self {
        self.exception = Some(compile(exception));
        self
    }
}

impl Rule for PatternRule {
    fn evaluate(&self, command: &str, _: &PolicyContext) -> Option<Block> {
        let excepted = self.exception.as_ref().is_some_and(|e| e.is_match(command));
        (self.pattern.is_match(command) && !excepted).then(|| Block::new(self.reason))
    }
}

#[derive(Debug)]
pub struct LegacyDriverRule {
    patterns: Vec<Regex>,
    reason: &'static str,
}

impl LegacyDriverRule {
    pub fn new(patterns: &[&str], reason: &'static str) -> Self {
        Self { patterns: patterns.iter().map(|p| compile(p)).collect(), reason }
    }
}

impl Rule for LegacyDriverRule {
    fn evaluate(&self, command: &str, context: &PolicyContext) -> Option<Block> {
        let driver = context.nvidia_driver_major.filter(|major| *major < FIRST_SAFE_DRIVER)?;
        self.patterns
            .iter()
            .all(|p| p.is_match(command))
            .then(|| Block::new(format!("{} (NVIDIA driver {driver} installed)", self.reason)))
    }
}

fn compile(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap_or_else(|error| panic!("invalid pattern {pattern}: {error}"))
}

pub fn defaults() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(PatternRule::new(
            r"(^|[;&|\s])(dd|mkfs(\.[a-z0-9]+)?|wipefs|fdisk|sfdisk|parted|gdisk|sgdisk|blkdiscard|shred)(\s|$)",
            "direct disk/partition operation",
        )),
        Box::new(PatternRule::new(
            r"rm\s+-[a-zA-Z]*[rR][a-zA-Z]*f?\s+(/|/\*|/(boot|etc|usr|lib|var|home)/?)(\s|$)",
            "recursive removal of a system directory",
        )),
        Box::new(PatternRule::new(
            r"mokutil\s.*(--disable-validation|--delete|--reset|--revoke-import)",
            "destructive MOK change / disabling Secure Boot validation",
        )),
        Box::new(PatternRule::new(
            r"efibootmgr\s.*(-B|--delete-bootnum|-o|--bootorder|-c|--create)",
            "UEFI boot entry change",
        )),
        Box::new(PatternRule::new(r"(chattr|rm|mv)[^|;&]*/sys/firmware/efi/efivars", "write to EFI variables")),
        Box::new(
            PatternRule::new(
                r"fwupdmgr\s+(install|update|upgrade|downgrade|reinstall|switch-branch)",
                "firmware flashing outside `governance update --apply --firmware`",
            )
            .except(r"governance\s+update"),
        ),
        Box::new(PatternRule::new(
            r"apt(-get)?\s+(-y\s+)?(purge|remove)[^;&|]*(linux-image|grub|shim|systemd|nvidia-kernel)",
            "removal of kernel/bootloader/driver",
        )),
        Box::new(LegacyDriverRule::new(
            &[r"(trixie-backports|bpo)", r"linux-(image|headers)"],
            "backports kernel: kernel 6.16+ requires NVIDIA driver 580+",
        )),
        Box::new(LegacyDriverRule::new(
            &[r"nvidia[-_]drm[. ]+.*modeset=1|nvidia[-_]drm\.modeset=1"],
            "nvidia-drm modeset=1 caused an oops in rm_acpi_notify and a full freeze (docs/history/2026-12-01-nvidia-modeset-freeze.md)",
        )),
        Box::new(PatternRule::new(r"NVIDIA-Linux-.*\.run", "NVIDIA .run installer (use the Debian packages)")),
        Box::new(PatternRule::new(
            r"(add-apt-repository|curl[^|]*\|\s*(sudo\s+)?(ba)?sh)",
            "external repository or remote script executed without review",
        )),
    ]
}
