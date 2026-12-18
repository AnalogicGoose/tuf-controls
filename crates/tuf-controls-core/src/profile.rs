use std::fmt;
use std::str::FromStr;

use crate::error::HardwareError;
use crate::sysfs;

pub const PLATFORM_PROFILE_PATH: &str = "/sys/firmware/acpi/platform_profile";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerformanceProfile {
    Silent,
    Balanced,
    Turbo,
}

impl PerformanceProfile {
    pub fn as_sysfs_str(&self) -> &'static str {
        match self {
            Self::Silent => "quiet",
            Self::Balanced => "balanced",
            Self::Turbo => "performance",
        }
    }
}

impl FromStr for PerformanceProfile {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "quiet" | "low-power" => Ok(Self::Silent),
            "balanced" => Ok(Self::Balanced),
            "performance" => Ok(Self::Turbo),
            other => Err(format!("unknown platform profile: '{other}'")),
        }
    }
}

impl fmt::Display for PerformanceProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Silent => write!(f, "Silent"),
            Self::Balanced => write!(f, "Balanced"),
            Self::Turbo => write!(f, "Turbo"),
        }
    }
}

pub fn read_current() -> Result<PerformanceProfile, HardwareError> {
    sysfs::read_parsed(PLATFORM_PROFILE_PATH)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_kernel_profile_names() {
        assert_eq!(
            "quiet".parse::<PerformanceProfile>(),
            Ok(PerformanceProfile::Silent)
        );
        assert_eq!(
            "low-power".parse::<PerformanceProfile>(),
            Ok(PerformanceProfile::Silent)
        );
        assert_eq!(
            "balanced".parse::<PerformanceProfile>(),
            Ok(PerformanceProfile::Balanced)
        );
        assert_eq!(
            "performance".parse::<PerformanceProfile>(),
            Ok(PerformanceProfile::Turbo)
        );
    }

    #[test]
    fn rejects_unknown_profile_name() {
        assert!("overclock".parse::<PerformanceProfile>().is_err());
    }

    #[test]
    fn round_trips_sysfs_names() {
        for profile in [
            PerformanceProfile::Silent,
            PerformanceProfile::Balanced,
            PerformanceProfile::Turbo,
        ] {
            assert_eq!(profile.as_sysfs_str().parse(), Ok(profile));
        }
    }
}
