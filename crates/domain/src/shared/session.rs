use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Session {
    X11,
    Wayland,
    Headless,
}

impl Session {
    pub fn detect(declared_type: Option<&str>, has_wayland: bool, has_display: bool) -> Self {
        match declared_type.map(str::to_ascii_lowercase).as_deref() {
            Some("x11") => Self::X11,
            Some("wayland") => Self::Wayland,
            _ if has_wayland => Self::Wayland,
            _ if has_display => Self::X11,
            _ => Self::Headless,
        }
    }
}

impl fmt::Display for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::X11 => "x11",
            Self::Wayland => "wayland",
            Self::Headless => "no graphical session",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declared_type_takes_precedence() {
        assert_eq!(Session::detect(Some("x11"), true, false), Session::X11);
    }

    #[test]
    fn falls_back_to_environment_variables() {
        assert_eq!(Session::detect(None, true, true), Session::Wayland);
        assert_eq!(Session::detect(None, false, true), Session::X11);
        assert_eq!(Session::detect(Some("tty"), false, false), Session::Headless);
    }
}
