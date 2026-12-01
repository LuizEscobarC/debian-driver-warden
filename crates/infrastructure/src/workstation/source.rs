use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use application::ports::Source;
use domain::workstation::{
    DirenvSetup, Docker, GitIdentity, GitInclude, Shell, SshEntry, SshEntryKind, UserTool, Workstation, WorkstationProfile,
};

use super::{TargetUser, load_profile};
use crate::files;
use crate::process::Process;

const PERMISSION_BITS: u32 = 0o777;
const DIRENV: &str = "direnv";
const GIT_CONFIG_FILES: [&str; 2] = ["~/.gitconfig", "~/.config/git/config"];

#[derive(Debug)]
pub struct WorkstationSource {
    manifest: PathBuf,
    process: Process,
}

impl WorkstationSource {
    pub fn new(manifest: PathBuf) -> Self {
        Self { manifest, process: Process }
    }

    pub fn profile(&self) -> WorkstationProfile {
        load_profile(&self.manifest)
    }

    fn installed(&self, packages: &[String]) -> Vec<(String, String)> {
        if packages.is_empty() {
            return Vec::new();
        }
        let mut args = vec!["-W", "-f=${db:Status-Abbrev} ${Package} ${Version}\n"];
        args.extend(packages.iter().map(String::as_str));
        self.process
            .lines("dpkg-query", &args)
            .iter()
            .filter(|line| line.starts_with("ii"))
            .filter_map(|line| {
                let mut fields = line.split_whitespace().skip(1);
                Some((fields.next()?.to_owned(), fields.next().unwrap_or_default().to_owned()))
            })
            .collect()
    }

    fn missing(&self, packages: &[String]) -> Vec<String> {
        let installed = self.installed(packages);
        packages
            .iter()
            .filter(|package| !installed.iter().any(|(name, _)| name == *package))
            .cloned()
            .collect()
    }

    fn docker(&self, profile: &WorkstationProfile, user: &TargetUser) -> Option<Docker> {
        if profile.docker_packages.is_empty() {
            return None;
        }
        let groups = self.process.text("id", &["-nG", &user.name]);
        Some(Docker {
            missing_packages: self.missing(&profile.docker_packages),
            user_in_group: profile
                .docker_group
                .as_ref()
                .is_some_and(|group| groups.split_whitespace().any(|g| g == group)),
            group: profile.docker_group.clone(),
            service_active: self.process.text("systemctl", &["is-active", "docker"]) == "active",
        })
    }

    fn locate(&self, user: &TargetUser, paths: &[String], command: Option<&str>) -> Option<String> {
        paths
            .iter()
            .map(|path| user.path(path))
            .find(|path| path.exists())
            .map(|path| {
                let versions: Vec<String> = if path.is_dir() {
                    files::entries(&path, "").iter().map(|p| files::name_of(p)).collect()
                } else {
                    Vec::new()
                };
                let shown = user.display(&path);
                if versions.is_empty() { shown } else { format!("{shown} ({})", versions.join(", ")) }
            })
            .or_else(|| {
                command
                    .filter(|_| !user.elevated)
                    .filter(|c| self.process.is_installed(c))
                    .map(|c| format!("{c} in PATH"))
            })
    }

    fn user_tools(&self, profile: &WorkstationProfile, user: &TargetUser) -> Vec<UserTool> {
        profile
            .user_tools
            .iter()
            .map(|spec| UserTool {
                name: spec.name.clone(),
                location: self.locate(user, &spec.paths, spec.command.as_deref()),
                hint: spec.hint.clone(),
            })
            .collect()
    }

    fn direnv(&self, profile: &WorkstationProfile, user: &TargetUser) -> DirenvSetup {
        let shell = Shell::from_login_shell(&user.shell);
        let hooked = shell
            .rc_file()
            .and_then(|rc| fs::read_to_string(user.home.join(rc)).ok())
            .is_some_and(|content| content.contains("direnv hook"));
        DirenvSetup {
            declared: profile.packages.iter().any(|p| p == DIRENV),
            installed: !self.installed(&[DIRENV.to_owned()]).is_empty(),
            hooked,
            shell,
        }
    }

    pub fn ssh_entries(user: &TargetUser) -> Vec<SshEntry> {
        let directory = user.path("~/.ssh");
        let Ok(metadata) = fs::symlink_metadata(&directory) else {
            return Vec::new();
        };
        let entry = |path: &PathBuf, is_directory: bool, mode: u32| SshEntry {
            path: user.display(path),
            kind: SshEntryKind::classify(&files::name_of(path), is_directory),
            mode: mode & PERMISSION_BITS,
        };
        std::iter::once(entry(&directory, true, metadata.permissions().mode()))
            .chain(files::entries(&directory, "").iter().filter_map(|path| {
                let metadata = fs::symlink_metadata(path).ok()?;
                metadata.is_file().then(|| entry(path, false, metadata.permissions().mode()))
            }))
            .collect()
    }

    fn git(&self, user: &TargetUser) -> GitIdentity {
        if !self.process.is_installed("git") {
            return GitIdentity::default();
        }
        let configs: Vec<String> = GIT_CONFIG_FILES
            .iter()
            .map(|file| user.path(file))
            .filter(|path| path.is_file())
            .map(|path| path.display().to_string())
            .collect();
        let query = |args: &[&str]| -> Vec<String> {
            configs
                .iter()
                .flat_map(|file| {
                    let mut full = vec!["config", "--file", file.as_str()];
                    full.extend_from_slice(args);
                    self.process.lines("git", &full)
                })
                .collect()
        };
        GitIdentity {
            installed: true,
            name_set: !query(&["--get", "user.name"]).is_empty(),
            email_set: !query(&["--get", "user.email"]).is_empty(),
            includes: query(&["--get-regexp", r"^includeif\..*\.path$"])
                .iter()
                .filter_map(|line| {
                    let (key, path) = line.split_once(' ')?;
                    let condition = key.strip_prefix("includeif.")?.strip_suffix(".path")?;
                    let target = user.path(path.trim());
                    Some(GitInclude {
                        condition: condition.to_owned(),
                        path: user.display(&target),
                        exists: target.is_file(),
                    })
                })
                .collect(),
        }
    }

    pub fn collect_for(&self, user: &TargetUser) -> Workstation {
        let profile = self.profile();
        let installed = self.installed(&profile.packages);
        Workstation {
            installed_packages: installed.iter().map(|(name, version)| format!("{name} {version}")).collect(),
            missing_packages: self.missing(&profile.packages),
            docker: self.docker(&profile, user),
            user_tools: self.user_tools(&profile, user),
            direnv: self.direnv(&profile, user),
            ssh: Self::ssh_entries(user),
            git: self.git(user),
        }
    }
}

impl Source for WorkstationSource {
    type Fact = Workstation;

    fn collect(&self) -> Workstation {
        match TargetUser::resolve() {
            Some(user) => self.collect_for(&user),
            None => Workstation {
                installed_packages: Vec::new(),
                missing_packages: self.missing(&self.profile().packages),
                docker: None,
                user_tools: Vec::new(),
                direnv: DirenvSetup { declared: false, installed: false, hooked: false, shell: Shell::Other },
                ssh: Vec::new(),
                git: GitIdentity::default(),
            },
        }
    }
}
