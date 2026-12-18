use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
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
    pub fn from_hardware(mux: MuxMode, dgpu_disabled: bool) -> Self {
        match (mux, dgpu_disabled) {
            (MuxMode::Ultimate, _) => GpuMode::Ultimate,
            (MuxMode::Hybrid, false) => GpuMode::Standard,
            (MuxMode::Hybrid, true) => GpuMode::Eco,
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
    pub mux: MuxMode,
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
    let mux: MuxMode = sysfs::read_parsed(attrs.join("gpu_mux_mode/current_value"))?;
    let dgpu_disabled = read_flag(attrs.join("dgpu_disable/current_value"))?;
    let pending_reboot = read_flag(attrs.join("pending_reboot"))?;
    let dgpu_power = read_dgpu_power_in(Path::new(PCI_DEVICES_DIR));

    Ok(GpuStatus {
        mode: GpuMode::from_hardware(mux, dgpu_disabled),
        mux,
        dgpu_disabled,
        pending_reboot,
        dgpu_power,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_hardware_flags_to_gpu_mode() {
        assert_eq!(
            GpuMode::from_hardware(MuxMode::Hybrid, false),
            GpuMode::Standard
        );
        assert_eq!(GpuMode::from_hardware(MuxMode::Hybrid, true), GpuMode::Eco);
        assert_eq!(
            GpuMode::from_hardware(MuxMode::Ultimate, false),
            GpuMode::Ultimate
        );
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
}
