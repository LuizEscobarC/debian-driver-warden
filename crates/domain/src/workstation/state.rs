use super::{DirenvSetup, Docker, GitIdentity, SshEntry};
use crate::diagnostics::Assessable;
use crate::shared::{Assessment, Finding};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserTool {
    pub name: String,
    pub location: Option<String>,
    pub hint: String,
}

#[derive(Debug, Clone)]
pub struct Workstation {
    pub installed_packages: Vec<String>,
    pub missing_packages: Vec<String>,
    pub docker: Option<Docker>,
    pub user_tools: Vec<UserTool>,
    pub direnv: DirenvSetup,
    pub ssh: Vec<SshEntry>,
    pub git: GitIdentity,
}

impl Workstation {
    pub fn insecure_ssh_entries(&self) -> impl Iterator<Item = &SshEntry> {
        self.ssh.iter().filter(|entry| entry.is_insecure())
    }

    fn assess_packages(&self, assessment: &mut Assessment) {
        assessment.add_evidence(
            "Development packages",
            self.installed_packages
                .iter()
                .cloned()
                .chain(self.missing_packages.iter().map(|p| format!("{p}: missing"))),
        );
        assessment.add(if self.missing_packages.is_empty() {
            Finding::ok("Dev packages", format!("{} package(s) installed", self.installed_packages.len()))
        } else {
            Finding::warning(
                "Dev packages",
                format!(
                    "Missing: {} (`governance update --apply` installs them)",
                    self.missing_packages.join(", ")
                ),
            )
        });
    }

    fn assess_docker(docker: &Docker, assessment: &mut Assessment) {
        if !docker.missing_packages.is_empty() {
            assessment.add(Finding::warning(
                "Docker",
                format!("Missing: {} (install from Docker's official repository)", docker.missing_packages.join(", ")),
            ));
            return;
        }
        let group = docker.group.as_deref().unwrap_or("docker");
        assessment.add(match (docker.service_active, docker.user_in_group) {
            (true, true) => Finding::ok("Docker", format!("Engine, compose and buildx installed; service active; user in `{group}`")),
            (false, _) => Finding::warning("Docker", "Docker service is not active: systemctl enable --now docker"),
            (true, false) => Finding::warning(
                "Docker",
                format!("User is not in the `{group}` group: sudo usermod -aG {group} $USER and log in again"),
            ),
        });
    }

    fn assess_user_tools(&self, assessment: &mut Assessment) {
        assessment.add_evidence(
            "User tools",
            self.user_tools
                .iter()
                .map(|t| format!("{}: {}", t.name, t.location.as_deref().unwrap_or("missing"))),
        );
        self.user_tools.iter().filter(|t| t.location.is_none()).for_each(|tool| {
            assessment.add(Finding::warning(format!("Tool {}", tool.name), format!("Not installed: {}", tool.hint)))
        });
    }

    fn assess_direnv(&self, assessment: &mut Assessment) {
        if !self.direnv.declared {
            return;
        }
        assessment.add(match (self.direnv.installed, self.direnv.hooked, self.direnv.shell.rc_file()) {
            (true, true, _) => Finding::ok("direnv", "Installed and hooked into the shell: .envrc files load"),
            (_, false, Some(rc)) => Finding::warning(
                "direnv",
                format!("Not hooked into ~/{rc}: .envrc files never load (`governance update --apply` adds the hook)"),
            ),
            (_, false, None) => Finding::warning("direnv", "Login shell is not bash/zsh: add the direnv hook manually"),
            (false, true, _) => Finding::warning("direnv", "Hooked into the shell but not installed"),
        });
    }

    fn assess_ssh(&self, assessment: &mut Assessment) {
        if self.ssh.is_empty() {
            return;
        }
        let insecure: Vec<String> = self.insecure_ssh_entries().map(SshEntry::describe).collect();
        if insecure.is_empty() {
            assessment.add(Finding::ok("SSH", format!("{} entries in ~/.ssh with safe permissions", self.ssh.len())));
            return;
        }
        assessment.add(Finding::failure(
            "SSH",
            format!(
                "{} ~/.ssh entr(ies) readable or writable by others (`governance update --apply` fixes them)",
                insecure.len()
            ),
        ));
        assessment.add_evidence("Insecure ~/.ssh permissions (current → fixed)", insecure);
    }

    fn assess_git(&self, assessment: &mut Assessment) {
        if !self.git.installed {
            return;
        }
        assessment.add_evidence(
            "Git conditional includes",
            self.git.includes.iter().map(|i| {
                format!("{} → {}{}", i.condition, i.path, if i.exists { "" } else { " (missing)" })
            }),
        );
        assessment.add(if self.git.name_set && self.git.email_set {
            Finding::ok("Git identity", format!("Global identity set; {} conditional include(s)", self.git.includes.len()))
        } else {
            Finding::warning("Git identity", "Global user.name/user.email not set: commits will be rejected or anonymous")
        });
        self.git.includes.iter().filter(|i| !i.exists).for_each(|include| {
            assessment.add(Finding::warning(
                "Git include",
                format!("{} points to {}, which does not exist", include.condition, include.path),
            ))
        });
    }
}

impl Assessable for Workstation {
    fn assess(&self) -> Assessment {
        let mut assessment = Assessment::of("Development workstation");
        self.assess_packages(&mut assessment);
        if let Some(docker) = &self.docker {
            Self::assess_docker(docker, &mut assessment);
        }
        self.assess_user_tools(&mut assessment);
        self.assess_direnv(&mut assessment);
        self.assess_ssh(&mut assessment);
        self.assess_git(&mut assessment);
        assessment
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::Severity;
    use crate::workstation::{GitInclude, Shell, SshEntryKind};

    fn workstation() -> Workstation {
        Workstation {
            installed_packages: vec!["tmux 3.5a".into()],
            missing_packages: vec![],
            docker: Some(Docker { missing_packages: vec![], group: Some("docker".into()), user_in_group: true, service_active: true }),
            user_tools: vec![UserTool { name: "uv".into(), location: Some("~/.local/bin/uv".into()), hint: String::new() }],
            direnv: DirenvSetup { declared: true, installed: true, hooked: true, shell: Shell::Bash },
            ssh: vec![SshEntry { path: "~/.ssh".into(), kind: SshEntryKind::Directory, mode: 0o700 }],
            git: GitIdentity { installed: true, name_set: true, email_set: true, includes: vec![] },
        }
    }

    fn severity_of(assessment: &Assessment, subject: &str) -> Option<Severity> {
        assessment.findings().iter().find(|f| f.subject() == subject).map(Finding::severity)
    }

    #[test]
    fn healthy_workstation_has_no_problems() {
        let assessment = workstation().assess();
        assert!(assessment.findings().iter().all(|f| f.severity() == Severity::Ok));
    }

    #[test]
    fn missing_packages_and_unhooked_direnv_are_warnings() {
        let state = Workstation {
            missing_packages: vec!["direnv".into(), "htop".into()],
            direnv: DirenvSetup { declared: true, installed: false, hooked: false, shell: Shell::Bash },
            ..workstation()
        };
        let assessment = state.assess();
        assert_eq!(severity_of(&assessment, "Dev packages"), Some(Severity::Warning));
        assert_eq!(severity_of(&assessment, "direnv"), Some(Severity::Warning));
    }

    #[test]
    fn readable_private_key_is_a_failure() {
        let state = Workstation {
            ssh: vec![SshEntry { path: "~/.ssh/id_ed25519".into(), kind: SshEntryKind::PrivateFile, mode: 0o644 }],
            ..workstation()
        };
        assert_eq!(severity_of(&state.assess(), "SSH"), Some(Severity::Failure));
    }

    #[test]
    fn missing_user_tool_and_broken_git_include_are_warnings() {
        let state = Workstation {
            user_tools: vec![UserTool { name: "nvm".into(), location: None, hint: "see nvm docs".into() }],
            git: GitIdentity {
                installed: true,
                name_set: true,
                email_set: true,
                includes: vec![GitInclude { condition: "gitdir:~/an/".into(), path: "~/.gitconfig-work".into(), exists: false }],
            },
            ..workstation()
        };
        let assessment = state.assess();
        assert_eq!(severity_of(&assessment, "Tool nvm"), Some(Severity::Warning));
        assert_eq!(severity_of(&assessment, "Git include"), Some(Severity::Warning));
    }

    #[test]
    fn docker_user_outside_group_is_a_warning() {
        let state = Workstation {
            docker: Some(Docker { missing_packages: vec![], group: Some("docker".into()), user_in_group: false, service_active: true }),
            ..workstation()
        };
        assert_eq!(severity_of(&state.assess(), "Docker"), Some(Severity::Warning));
    }
}
