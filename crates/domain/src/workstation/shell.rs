#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    Bash,
    Zsh,
    Other,
}

impl Shell {
    pub fn from_login_shell(path: &str) -> Self {
        match path.rsplit('/').next() {
            Some("bash") => Self::Bash,
            Some("zsh") => Self::Zsh,
            _ => Self::Other,
        }
    }

    pub fn rc_file(self) -> Option<&'static str> {
        match self {
            Self::Bash => Some(".bashrc"),
            Self::Zsh => Some(".zshrc"),
            Self::Other => None,
        }
    }

    pub fn direnv_hook(self) -> Option<&'static str> {
        match self {
            Self::Bash => Some("eval \"$(direnv hook bash)\""),
            Self::Zsh => Some("eval \"$(direnv hook zsh)\""),
            Self::Other => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirenvSetup {
    pub declared: bool,
    pub installed: bool,
    pub hooked: bool,
    pub shell: Shell,
}

impl DirenvSetup {
    pub fn needs_hook(&self) -> bool {
        self.declared && !self.hooked && self.shell.direnv_hook().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_shell_and_hook_line() {
        assert_eq!(Shell::from_login_shell("/bin/bash").direnv_hook(), Some("eval \"$(direnv hook bash)\""));
        assert_eq!(Shell::from_login_shell("/usr/bin/zsh").rc_file(), Some(".zshrc"));
        assert_eq!(Shell::from_login_shell("/usr/bin/fish").direnv_hook(), None);
    }

    #[test]
    fn declared_and_unhooked_direnv_needs_a_hook() {
        let setup = DirenvSetup { declared: true, installed: false, hooked: false, shell: Shell::Bash };
        assert!(setup.needs_hook());
        assert!(!DirenvSetup { hooked: true, ..setup }.needs_hook());
        assert!(!DirenvSetup { shell: Shell::Other, ..setup }.needs_hook());
    }
}
