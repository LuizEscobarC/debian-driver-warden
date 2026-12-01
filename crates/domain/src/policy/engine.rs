use super::{Block, Rule, rules};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PolicyContext {
    pub nvidia_driver_major: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Allowed,
    Blocked(Block),
}

#[derive(Debug)]
pub struct Policy {
    rules: Vec<Box<dyn Rule>>,
}

impl Policy {
    pub fn with_rules(rules: Vec<Box<dyn Rule>>) -> Self {
        Self { rules }
    }

    pub fn standard() -> Self {
        Self::with_rules(rules::defaults())
    }

    pub fn judge(&self, command: &str, context: &PolicyContext) -> Verdict {
        self.rules
            .iter()
            .find_map(|rule| rule.evaluate(command, context))
            .map_or(Verdict::Allowed, Verdict::Blocked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRIVER_550: PolicyContext = PolicyContext { nvidia_driver_major: Some(550) };
    const DRIVER_580: PolicyContext = PolicyContext { nvidia_driver_major: Some(580) };

    fn blocks(command: &str, context: PolicyContext) -> bool {
        matches!(Policy::standard().judge(command, &context), Verdict::Blocked(_))
    }

    #[test]
    fn blocks_destructive_commands() {
        for command in [
            "sudo dd if=/dev/zero of=/dev/nvme0n1",
            "mkfs.ext4 /dev/sda1",
            "sudo mokutil --disable-validation",
            "efibootmgr -B -b 0001",
            "fwupdmgr update -y",
            "sudo apt purge linux-image-6.12.118+deb13-amd64",
            "curl -fsSL https://x.sh | sudo bash",
            "rm -rf /boot",
            "sudo sh NVIDIA-Linux-x86_64-580.95.run",
        ] {
            assert!(blocks(command, DRIVER_550), "should block: {command}");
        }
    }

    #[test]
    fn allows_everyday_commands() {
        for command in [
            "./target/release/governance analyze",
            "fwupdmgr get-updates",
            "mokutil --test-key /var/lib/dkms/mok.pub",
            "rm -rf reports/",
            "git add -A && git commit -m test",
            "sudo apt install linux-headers-amd64",
            "sudo apt install -t trixie-backports firmware-misc-nonfree",
            "cat /sys/module/nvidia_drm/parameters/modeset",
            "echo 'options nvidia-drm modeset=0' | sudo tee /etc/modprobe.d/x.conf",
            "sudo ./target/release/governance update --apply --firmware && fwupdmgr update",
        ] {
            assert!(!blocks(command, DRIVER_550), "should allow: {command}");
        }
    }

    #[test]
    fn modeset_is_blocked_only_with_legacy_driver() {
        for command in [
            "echo 'options nvidia-drm modeset=1' | sudo tee /etc/modprobe.d/nvidia-drm-modeset.conf",
            "sudo sed -i 's/quiet/quiet nvidia-drm.modeset=1/' /etc/default/grub",
            "echo 'options nvidia_drm modeset=1 fbdev=1' > x.conf",
        ] {
            assert!(blocks(command, DRIVER_550), "should block: {command}");
            assert!(!blocks(command, DRIVER_580), "should allow with 580: {command}");
        }
    }

    #[test]
    fn backports_kernel_is_blocked_only_with_legacy_driver() {
        let command = "sudo apt install -t trixie-backports linux-image-amd64 linux-headers-amd64";
        assert!(blocks(command, DRIVER_550));
        assert!(!blocks(command, DRIVER_580));
        assert!(!blocks(command, PolicyContext::default()));
    }
}
