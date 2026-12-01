use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    major: u32,
    minor: u32,
}

impl Version {
    pub const fn new(major: u32, minor: u32) -> Self {
        Self { major, minor }
    }

    pub fn parse(text: &str) -> Option<Self> {
        let without_epoch = text.rsplit_once(':').map_or(text, |(_, rest)| rest);
        let mut parts = without_epoch
            .split(|c: char| !c.is_ascii_digit())
            .filter(|part| !part.is_empty());
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        Some(Self { major, minor })
    }

    pub fn major(&self) -> u32 {
        self.major
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_kernel_release() {
        assert_eq!(Version::parse("6.12.118+deb13-amd64"), Some(Version::new(6, 12)));
    }

    #[test]
    fn parses_package_version_with_epoch() {
        assert_eq!(Version::parse("1:550.163.01-2"), Some(Version::new(550, 163)));
    }

    #[test]
    fn orders_versions() {
        assert!(Version::new(6, 16) > Version::new(6, 12));
        assert!(Version::new(7, 0) > Version::new(6, 16));
    }

    #[test]
    fn rejects_text_without_digits() {
        assert_eq!(Version::parse("abc"), None);
    }
}
