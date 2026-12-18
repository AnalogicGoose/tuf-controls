use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::str::FromStr;

use crate::error::HardwareError;
use crate::sysfs;

pub const ASUS_ARMOURY_ATTRS: &str = "/sys/class/firmware-attributes/asus-armoury/attributes";
pub const PCI_DEVICES_DIR: &str = "/sys/bus/pci/devices";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MuxMode {
    Ultimate,
    Hybrid,
}

impl MuxMode {
    pub fn as_sysfs_str(self) -> &'static str {
        match self {
            Self::Ultimate => "0",
            Self::Hybrid => "1",
        }
    }

    pub fn from_user_input(input: &str) -> Result<Self, HardwareError> {
        match input.trim().to_ascii_lowercase().as_str() {
            "hybrid" | "optimus" | "standard" | "1" => Ok(Self::Hybrid),
            "dgpu" | "discrete" | "ultimate" | "0" => Ok(Self::Ultimate),
            other => Err(HardwareError::InvalidInput(format!(
                "unknown MUX mode '{other}' (expected: hybrid or dgpu)"
            ))),
        }
    }
}

impl FromStr for MuxMode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "0" => Ok(MuxMode::Ultimate),
            "1" => Ok(MuxMode::Hybrid),
            other => Err(format!("unknown gpu_mux_mode value: '{other}'")),
        }
    }
}

impl fmt::Display for MuxMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MuxMode::Ultimate => write!(f, "dGPU (Ultimate)"),
            MuxMode::Hybrid => write!(f, "Hybrid"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuMode {
    Eco,
    Standard,
    Ultimate,
}

impl GpuMode {
    pub fn from_hardware(mux: Option<MuxMode>, dgpu_disabled: bool) -> Self {
        match (mux, dgpu_disabled) {
            (Some(MuxMode::Ultimate), _) => Self::Ultimate,
            (_, true) => Self::Eco,
            (_, false) => Self::Standard,
        }
    }

    pub fn as_supergfx_str(self) -> &'static str {
        match self {
            Self::Eco => "Integrated",
            Self::Standard => "Hybrid",
            Self::Ultimate => "AsusMuxDgpu",
        }
    }

    pub fn from_user_input(input: &str) -> Result<Self, HardwareError> {
        match input.trim().to_ascii_lowercase().as_str() {
            "eco" | "integrated" | "igpu" => Ok(Self::Eco),
            "standard" | "hybrid" | "optimus" => Ok(Self::Standard),
            "ultimate" | "dgpu" | "discrete" => Ok(Self::Ultimate),
            other => Err(HardwareError::InvalidInput(format!(
                "unknown GPU mode '{other}' (expected: eco, standard, or ultimate)"
            ))),
        }
    }
}

impl fmt::Display for GpuMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GpuMode::Eco => write!(f, "Eco"),
            GpuMode::Standard => write!(f, "Standard"),
            GpuMode::Ultimate => write!(f, "Ultimate"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DgpuPowerState {
    Active,
    Suspended,
    PoweredOff,
    Other(String),
}

impl fmt::Display for DgpuPowerState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DgpuPowerState::Active => write!(f, "Active"),
            DgpuPowerState::Suspended => write!(f, "Sleeping"),
            DgpuPowerState::PoweredOff => write!(f, "Powered Off"),
            DgpuPowerState::Other(state) => write!(f, "{state}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GpuStatus {
    pub mode: GpuMode,
    pub mux: Option<MuxMode>,
    pub dgpu_disabled: bool,
    pub pending_reboot: bool,
    pub dgpu_power: DgpuPowerState,
}

pub fn find_nvidia_pci_in(pci_dir: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(pci_dir).ok()?;

    for entry in entries.flatten() {
        let path = entry.path();
        let is_display =
            sysfs::read_trimmed(path.join("class")).is_ok_and(|class| class.starts_with("0x03"));
        let is_nvidia = sysfs::read_trimmed(path.join("vendor"))
            .is_ok_and(|vendor| vendor.eq_ignore_ascii_case("0x10de"));

        if is_display && is_nvidia {
            return Some(path);
        }
    }

    None
}

pub fn read_dgpu_power_in(pci_dir: &Path) -> DgpuPowerState {
    let Some(pci_path) = find_nvidia_pci_in(pci_dir) else {
        return DgpuPowerState::PoweredOff;
    };

    match sysfs::read_trimmed(pci_path.join("power/runtime_status")) {
        Ok(status) => match status.as_str() {
            "active" => DgpuPowerState::Active,
            "suspended" => DgpuPowerState::Suspended,
            other => DgpuPowerState::Other(other.to_string()),
        },
        Err(_) => DgpuPowerState::Other("unknown".to_string()),
    }
}

fn read_flag(path: impl AsRef<Path>) -> Result<bool, HardwareError> {
    let path = path.as_ref();
    let val: u8 = sysfs::read_parsed(path)?;
    match val {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(HardwareError::Parse {
            path: path.to_path_buf(),
            value: val.to_string(),
        }),
    }
}

pub fn read_status() -> Result<GpuStatus, HardwareError> {
    let attrs = Path::new(ASUS_ARMOURY_ATTRS);
    let mux = match sysfs::read_parsed(attrs.join("gpu_mux_mode/current_value")) {
        Ok(m) => Some(m),
        Err(HardwareError::NotFound(_)) => None,
        Err(err) => return Err(err),
    };
    let dgpu_disabled = match read_flag(attrs.join("dgpu_disable/current_value")) {
        Ok(v) => v,
        Err(HardwareError::NotFound(_)) => false,
        Err(err) => return Err(err),
    };
    let pending_reboot = read_flag(attrs.join("pending_reboot")).unwrap_or(false);
    let dgpu_power = read_dgpu_power_in(Path::new(PCI_DEVICES_DIR));

    Ok(GpuStatus {
        mode: GpuMode::from_hardware(mux, dgpu_disabled),
        mux,
        dgpu_disabled,
        pending_reboot,
        dgpu_power,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuChangeOutcome {
    AlreadyActive,
    CancelledPending,
    Applied,
    LogoutRequired,
    RebootRequired,
}

pub fn validate_mode_transition(current: &GpuStatus, target: GpuMode) -> Result<(), HardwareError> {
    if target == GpuMode::Eco && current.mux == Some(MuxMode::Ultimate) {
        return Err(HardwareError::UnsafeOperation(
            "cannot enable Eco mode while GPU MUX is set to Ultimate (dGPU direct); switch to Standard (Hybrid) and reboot first".to_string(),
        ));
    }

    if target == GpuMode::Ultimate && current.mux.is_none() {
        return Err(HardwareError::UnsafeOperation(
            "this laptop does not expose a hardware GPU MUX switch for Ultimate mode".to_string(),
        ));
    }

    if target == GpuMode::Ultimate && current.dgpu_disabled {
        return Err(HardwareError::UnsafeOperation(
            "cannot switch directly from Eco to Ultimate; switch to Standard (Hybrid) first"
                .to_string(),
        ));
    }

    Ok(())
}

pub fn set_mux_in(
    attrs_dir: &Path,
    target: MuxMode,
    verify_pending_reboot: bool,
) -> Result<GpuChangeOutcome, HardwareError> {
    let mux_path = attrs_dir.join("gpu_mux_mode/current_value");
    if !mux_path.exists() {
        return Err(HardwareError::NotFound(mux_path));
    }

    let active: MuxMode = sysfs::read_parsed(&mux_path)?;
    let dgpu_disabled = read_flag(attrs_dir.join("dgpu_disable/current_value")).unwrap_or(false);
    if target == MuxMode::Ultimate && dgpu_disabled {
        return Err(HardwareError::UnsafeOperation(
            "cannot switch MUX to Ultimate while dGPU is disabled (Eco mode); switch to Standard first".to_string(),
        ));
    }

    let pending_path = attrs_dir.join("pending_reboot");
    let pending_before = read_flag(&pending_path).unwrap_or(false);

    if active == target && !pending_before {
        return Ok(GpuChangeOutcome::AlreadyActive);
    }

    sysfs::write_value(&mux_path, target.as_sysfs_str())?;

    if active == target {
        return Ok(GpuChangeOutcome::CancelledPending);
    }

    if verify_pending_reboot {
        let pending_after = read_flag(&pending_path).unwrap_or(false);
        if !pending_after {
            return Err(HardwareError::CommandFailed {
                command: "asus-armoury gpu_mux_mode".to_string(),
                message: "write did not set pending_reboot=1; firmware may have rejected it"
                    .to_string(),
            });
        }
    }

    Ok(GpuChangeOutcome::RebootRequired)
}

pub fn set_mux(target: MuxMode) -> Result<GpuChangeOutcome, HardwareError> {
    set_mux_in(Path::new(ASUS_ARMOURY_ATTRS), target, true)
}

fn run_supergfxctl(args: &[&str]) -> Result<String, HardwareError> {
    let output = Command::new("supergfxctl")
        .args(args)
        .output()
        .map_err(|err| HardwareError::CommandFailed {
            command: format!("supergfxctl {}", args.join(" ")),
            message: format!("{err} (is supergfxd / supergfxctl installed?)"),
        })?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if output.status.success() {
        Ok(stdout)
    } else {
        let message = if !stderr.is_empty() {
            stderr
        } else if !stdout.is_empty() {
            stdout
        } else {
            format!("exited with status {}", output.status)
        };
        Err(HardwareError::CommandFailed {
            command: format!("supergfxctl {}", args.join(" ")),
            message,
        })
    }
}

fn parse_supergfx_outcome(text: &str) -> GpuChangeOutcome {
    let lower = text.to_ascii_lowercase();
    if lower.contains("reboot") {
        GpuChangeOutcome::RebootRequired
    } else if lower.contains("logout") || lower.contains("log out") {
        GpuChangeOutcome::LogoutRequired
    } else {
        GpuChangeOutcome::Applied
    }
}

pub fn set_mode(target: GpuMode) -> Result<GpuChangeOutcome, HardwareError> {
    let current = read_status()?;
    validate_mode_transition(&current, target)?;

    if current.mode == target && !current.pending_reboot {
        return Ok(GpuChangeOutcome::AlreadyActive);
    }

    let switch_out = run_supergfxctl(&["-m", target.as_supergfx_str()])?;
    let pending_out = run_supergfxctl(&["-p"]).unwrap_or_default();

    let combined = format!("{switch_out} {pending_out}");
    Ok(parse_supergfx_outcome(&combined))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_hardware_flags_to_gpu_mode() {
        assert_eq!(
            GpuMode::from_hardware(Some(MuxMode::Hybrid), false),
            GpuMode::Standard
        );
        assert_eq!(
            GpuMode::from_hardware(Some(MuxMode::Hybrid), true),
            GpuMode::Eco
        );
        assert_eq!(
            GpuMode::from_hardware(Some(MuxMode::Ultimate), false),
            GpuMode::Ultimate
        );
        assert_eq!(GpuMode::from_hardware(None, false), GpuMode::Standard);
    }

    #[test]
    fn detects_sleeping_nvidia_dgpu() {
        let pci = std::env::temp_dir().join("tuf_controls_test_pci_sleeping");
        let _ = fs::remove_dir_all(&pci);

        let igpu = pci.join("0000:00:02.0");
        fs::create_dir_all(igpu.join("power")).unwrap();
        fs::write(igpu.join("class"), "0x030000\n").unwrap();
        fs::write(igpu.join("vendor"), "0x8086\n").unwrap();
        fs::write(igpu.join("power/runtime_status"), "active\n").unwrap();

        let dgpu = pci.join("0000:01:00.0");
        fs::create_dir_all(dgpu.join("power")).unwrap();
        fs::write(dgpu.join("class"), "0x030000\n").unwrap();
        fs::write(dgpu.join("vendor"), "0x10de\n").unwrap();
        fs::write(dgpu.join("power/runtime_status"), "suspended\n").unwrap();

        let state = read_dgpu_power_in(&pci);
        let _ = fs::remove_dir_all(&pci);

        assert_eq!(state, DgpuPowerState::Suspended);
    }

    #[test]
    fn missing_dgpu_reports_powered_off() {
        let pci = std::env::temp_dir().join("tuf_controls_test_pci_eco");
        let _ = fs::remove_dir_all(&pci);

        let igpu = pci.join("0000:00:02.0");
        fs::create_dir_all(&igpu).unwrap();
        fs::write(igpu.join("class"), "0x030000\n").unwrap();
        fs::write(igpu.join("vendor"), "0x8086\n").unwrap();

        let state = read_dgpu_power_in(&pci);
        let _ = fs::remove_dir_all(&pci);

        assert_eq!(state, DgpuPowerState::PoweredOff);
    }

    #[test]
    fn blocks_unsafe_gpu_transitions() {
        let ultimate = GpuStatus {
            mode: GpuMode::Ultimate,
            mux: Some(MuxMode::Ultimate),
            dgpu_disabled: false,
            pending_reboot: false,
            dgpu_power: DgpuPowerState::Active,
        };
        assert!(matches!(
            validate_mode_transition(&ultimate, GpuMode::Eco),
            Err(HardwareError::UnsafeOperation(_))
        ));

        let eco = GpuStatus {
            mode: GpuMode::Eco,
            mux: Some(MuxMode::Hybrid),
            dgpu_disabled: true,
            pending_reboot: false,
            dgpu_power: DgpuPowerState::PoweredOff,
        };
        assert!(matches!(
            validate_mode_transition(&eco, GpuMode::Ultimate),
            Err(HardwareError::UnsafeOperation(_))
        ));
    }

    #[test]
    fn mux_handles_already_active_and_cancel_pending() {
        let attrs = std::env::temp_dir().join("tuf_controls_test_mux");
        let _ = fs::remove_dir_all(&attrs);
        fs::create_dir_all(attrs.join("gpu_mux_mode")).unwrap();
        fs::create_dir_all(attrs.join("dgpu_disable")).unwrap();

        fs::write(attrs.join("gpu_mux_mode/current_value"), "1\n").unwrap();
        fs::write(attrs.join("dgpu_disable/current_value"), "0\n").unwrap();
        fs::write(attrs.join("pending_reboot"), "0\n").unwrap();

        assert_eq!(
            set_mux_in(&attrs, MuxMode::Hybrid, false).unwrap(),
            GpuChangeOutcome::AlreadyActive
        );

        fs::write(attrs.join("pending_reboot"), "1\n").unwrap();
        assert_eq!(
            set_mux_in(&attrs, MuxMode::Hybrid, false).unwrap(),
            GpuChangeOutcome::CancelledPending
        );

        let _ = fs::remove_dir_all(&attrs);
    }

    #[test]
    fn parses_supergfxctl_pending_actions() {
        assert_eq!(
            parse_supergfx_outcome("Logout required to complete mode change"),
            GpuChangeOutcome::LogoutRequired
        );
        assert_eq!(
            parse_supergfx_outcome("Reboot required to complete mode change"),
            GpuChangeOutcome::RebootRequired
        );
        assert_eq!(
            parse_supergfx_outcome("No action required"),
            GpuChangeOutcome::Applied
        );
    }
}
