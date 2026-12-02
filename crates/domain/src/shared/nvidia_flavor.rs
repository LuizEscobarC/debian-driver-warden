use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NvidiaFlavor {
    Proprietary,
    Open,
}

impl NvidiaFlavor {
    pub fn kernel_package(self) -> &'static str {
        match self {
            Self::Proprietary => "nvidia-kernel-dkms",
            Self::Open => "nvidia-open-kernel-dkms",
        }
    }

    pub fn other(self) -> Self {
        match self {
            Self::Proprietary => Self::Open,
            Self::Open => Self::Proprietary,
        }
    }

    pub fn from_kernel_package(package: &str) -> Option<Self> {
        [Self::Proprietary, Self::Open].into_iter().find(|flavor| flavor.kernel_package() == package)
    }
}

impl fmt::Display for NvidiaFlavor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Proprietary => "proprietary kernel module",
            Self::Open => "open kernel module",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_kernel_packages_both_ways() {
        for flavor in [NvidiaFlavor::Proprietary, NvidiaFlavor::Open] {
            assert_eq!(NvidiaFlavor::from_kernel_package(flavor.kernel_package()), Some(flavor));
        }
        assert_eq!(NvidiaFlavor::Open.other(), NvidiaFlavor::Proprietary);
    }
}
