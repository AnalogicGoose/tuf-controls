use std::fmt;
use std::path::Path;
use std::process::Command;
use std::str::FromStr;

use crate::error::HardwareError;
use crate::sysfs;

pub const PLATFORM_PROFILE_PATH: &str = "/sys/firmware/acpi/platform_profile";
pub const PLATFORM_PROFILE_CHOICES_PATH: &str = "/sys/firmware/acpi/platform_profile_choices";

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

    pub fn as_ppd_str(&self) -> &'static str {
        match self {
            Self::Silent => "power-saver",
            Self::Balanced => "balanced",
            Self::Turbo => "performance",
        }
    }

    pub fn from_user_input(input: &str) -> Result<Self, HardwareError> {
        match input.trim().to_ascii_lowercase().as_str() {
            "silent" | "quiet" | "low-power" => Ok(Self::Silent),
            "balanced" => Ok(Self::Balanced),
            "turbo" | "performance" => Ok(Self::Turbo),
            other => Err(HardwareError::InvalidInput(format!(
                "unknown profile '{other}' (expected: silent, balanced, or turbo)"
            ))),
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

fn resolve_sysfs_name(
    profile: PerformanceProfile,
    choices_raw: &str,
) -> Result<&'static str, HardwareError> {
    let choices: Vec<&str> = choices_raw.split_whitespace().collect();

    let candidates: &[&str] = match profile {
        PerformanceProfile::Silent => &["quiet", "low-power"],
        PerformanceProfile::Balanced => &["balanced"],
        PerformanceProfile::Turbo => &["performance"],
    };

    for &name in candidates {
        if choices.contains(&name) {
            return Ok(name);
        }
    }

    Err(HardwareError::InvalidInput(format!(
        "profile '{profile}' is not supported by this laptop (choices: {})",
        choices.join(", ")
    )))
}

pub fn set_profile_at(
    profile_path: &Path,
    choices_path: &Path,
    profile: PerformanceProfile,
) -> Result<(), HardwareError> {
    if !profile_path.exists() {
        return Err(HardwareError::NotFound(profile_path.to_path_buf()));
    }

    let target = match sysfs::read_trimmed(choices_path) {
        Ok(choices_raw) => resolve_sysfs_name(profile, &choices_raw)?,
        Err(HardwareError::NotFound(_)) => profile.as_sysfs_str(),
        Err(err) => return Err(err),
    };

    sysfs::write_value(profile_path, target)
}

pub fn set_current(profile: PerformanceProfile) -> Result<(), HardwareError> {
    set_current_with_osd(profile, true)
}

pub fn set_current_with_osd(
    profile: PerformanceProfile,
    show_osd: bool,
) -> Result<(), HardwareError> {
    if !set_via_power_profiles_daemon(profile) {
        set_profile_at(
            Path::new(PLATFORM_PROFILE_PATH),
            Path::new(PLATFORM_PROFILE_CHOICES_PATH),
            profile,
        )?;
    }

    if show_osd {
        notify_kde_profile_osd(profile);
    }

    Ok(())
}

fn notify_kde_profile_osd(profile: PerformanceProfile) {
    let _ = Command::new("busctl")
        .args([
            "--user",
            "call",
            "org.kde.plasmashell",
            "/org/kde/osdService",
            "org.kde.osdService",
            "powerProfileChanged",
            "s",
            profile.as_ppd_str(),
        ])
        .output();
}

fn set_via_power_profiles_daemon(profile: PerformanceProfile) -> bool {
    Command::new("busctl")
        .args([
            "--system",
            "set-property",
            "org.freedesktop.UPower.PowerProfiles",
            "/org/freedesktop/UPower/PowerProfiles",
            "org.freedesktop.UPower.PowerProfiles",
            "ActiveProfile",
            "s",
            profile.as_ppd_str(),
        ])
        .output()
        .is_ok_and(|out| out.status.success())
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

    #[test]
    fn picks_low_power_when_quiet_is_not_in_choices() {
        let dir = std::env::temp_dir().join("tuf_controls_test_profile_low_power");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let profile_path = dir.join("platform_profile");
        let choices_path = dir.join("platform_profile_choices");
        std::fs::write(&profile_path, "balanced\n").unwrap();
        std::fs::write(&choices_path, "low-power balanced performance\n").unwrap();

        set_profile_at(&profile_path, &choices_path, PerformanceProfile::Silent).unwrap();
        let written = sysfs::read_trimmed(&profile_path).unwrap();
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(written, "low-power");
    }

    #[test]
    fn parses_friendly_user_input_case_insensitively() {
        assert_eq!(
            PerformanceProfile::from_user_input("  TuRbO ").unwrap(),
            PerformanceProfile::Turbo
        );
        assert_eq!(
            PerformanceProfile::from_user_input("Silent").unwrap(),
            PerformanceProfile::Silent
        );
        assert!(PerformanceProfile::from_user_input("ultra").is_err());
    }

    #[test]
    fn maps_to_power_profiles_daemon_names() {
        assert_eq!(PerformanceProfile::Silent.as_ppd_str(), "power-saver");
        assert_eq!(PerformanceProfile::Balanced.as_ppd_str(), "balanced");
        assert_eq!(PerformanceProfile::Turbo.as_ppd_str(), "performance");
    }
}
