use super::Assessable;
use crate::shared::{Assessment, Finding};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DkmsKey {
    Missing,
    Enrolled,
    NotEnrolled,
}

impl DkmsKey {
    fn description(self) -> &'static str {
        match self {
            Self::Missing => "/var/lib/dkms/mok.pub does not exist",
            Self::Enrolled => "enrolled in MOK",
            Self::NotEnrolled => "NOT enrolled in MOK",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SecureBoot {
    pub description: String,
    pub enabled: bool,
    pub dkms_key: DkmsKey,
    pub enrollment_pending: bool,
}

impl SecureBoot {
    fn lines(&self) -> Vec<String> {
        let mut lines = vec![self.description.clone(), format!("DKMS key: {}", self.dkms_key.description())];
        if self.enrollment_pending {
            lines.push("MOK enrollment PENDING (confirm on the blue screen at next boot)".to_owned());
        }
        lines
    }

    fn assess(&self) -> Finding {
        if !self.enabled || self.dkms_key == DkmsKey::Missing {
            return Finding::ok("Secure Boot", self.description.clone());
        }
        match (self.dkms_key, self.enrollment_pending) {
            (DkmsKey::Enrolled, _) => Finding::ok("Secure Boot", "Enabled, DKMS key enrolled"),
            (_, true) => Finding::warning("Secure Boot", "DKMS key pending: reboot and choose Enroll MOK"),
            _ => Finding::failure("Secure Boot", "DKMS key NOT enrolled: DKMS modules will not load"),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Boot {
    pub secure_boot: Option<SecureBoot>,
    pub dkms_modules: Option<Vec<String>>,
    pub kernel: String,
    pub headers_installed: bool,
}

impl Boot {
    fn assess_dkms(&self, modules: &[String], assessment: &mut Assessment) {
        if modules.is_empty() {
            assessment.add_evidence("DKMS", ["(no DKMS modules)"]);
            return;
        }
        assessment.add_evidence("DKMS", modules.iter().cloned());
        let built_for_running_kernel = modules
            .iter()
            .any(|line| line.contains(&self.kernel) && line.contains("installed"));
        assessment.add(if built_for_running_kernel {
            Finding::ok("DKMS", format!("Modules installed for {}", self.kernel))
        } else {
            Finding::failure("DKMS", format!("No module installed for the running kernel ({})", self.kernel))
        });
        if !self.headers_installed {
            assessment.add(Finding::failure(
                "Headers",
                format!("linux-headers-{} missing: DKMS cannot build", self.kernel),
            ));
        }
    }
}

impl Assessable for Boot {
    fn assess(&self) -> Assessment {
        let mut assessment = Assessment::of("Secure Boot and modules");
        if let Some(secure_boot) = &self.secure_boot {
            assessment.add_evidence("Secure Boot / MOK", secure_boot.lines());
            assessment.add(secure_boot.assess());
        }
        if let Some(modules) = &self.dkms_modules {
            self.assess_dkms(modules, &mut assessment);
        }
        assessment
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::Severity;

    fn secure_boot(key: DkmsKey, pending: bool) -> SecureBoot {
        SecureBoot { description: "SecureBoot enabled".into(), enabled: true, dkms_key: key, enrollment_pending: pending }
    }

    #[test]
    fn unenrolled_key_is_a_failure() {
        assert_eq!(secure_boot(DkmsKey::NotEnrolled, false).assess().severity(), Severity::Failure);
    }

    #[test]
    fn pending_key_is_a_warning() {
        assert_eq!(secure_boot(DkmsKey::NotEnrolled, true).assess().severity(), Severity::Warning);
    }

    #[test]
    fn enrolled_key_is_ok() {
        assert_eq!(secure_boot(DkmsKey::Enrolled, false).assess().severity(), Severity::Ok);
    }
}
