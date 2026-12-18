use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::HardwareError;
use crate::sysfs;

pub const POWER_SUPPLY_DIR: &str = "/sys/class/power_supply";

pub const MIN_CHARGE_LIMIT: u8 = 60;
pub const MAX_CHARGE_LIMIT: u8 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatteryInfo {
    pub name: String,
    pub capacity_percent: u8,
    pub status: String,
    pub charge_limit_percent: Option<u8>,
}

pub fn find_battery_in(base: &Path) -> Result<PathBuf, HardwareError> {
    let entries =
        fs::read_dir(base).map_err(|err| HardwareError::from_io(base.to_path_buf(), err))?;

    let mut candidates: Vec<PathBuf> = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        let is_battery = sysfs::read_trimmed(path.join("type")).is_ok_and(|kind| kind == "Battery");
        if !is_battery {
            continue;
        }

        let is_peripheral =
            sysfs::read_trimmed(path.join("scope")).is_ok_and(|scope| scope == "Device");
        if is_peripheral {
            continue;
        }

        candidates.push(path);
    }

    candidates.sort_by_key(|path| {
        let has_charge_limit = path.join("charge_control_end_threshold").exists();
        (!has_charge_limit, path.clone())
    });

    candidates
        .into_iter()
        .next()
        .ok_or_else(|| HardwareError::NotFound(base.join("BAT*")))
}

pub fn find_battery_path() -> Result<PathBuf, HardwareError> {
    find_battery_in(Path::new(POWER_SUPPLY_DIR))
}

pub fn read_from_dir(dir: &Path) -> Result<BatteryInfo, HardwareError> {
    let name = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "unknown".to_string());

    let capacity_percent = sysfs::read_parsed(dir.join("capacity"))?;
    let status = sysfs::read_trimmed(dir.join("status"))?;
    let charge_limit_percent = sysfs::read_parsed(dir.join("charge_control_end_threshold")).ok();

    Ok(BatteryInfo {
        name,
        capacity_percent,
        status,
        charge_limit_percent,
    })
}

pub fn read_info() -> Result<BatteryInfo, HardwareError> {
    let path = find_battery_path()?;
    read_from_dir(&path)
}

pub fn set_charge_limit_in(dir: &Path, limit_percent: u8) -> Result<(), HardwareError> {
    if !(MIN_CHARGE_LIMIT..=MAX_CHARGE_LIMIT).contains(&limit_percent) {
        return Err(HardwareError::InvalidInput(format!(
            "battery charge limit must be between {MIN_CHARGE_LIMIT}% and {MAX_CHARGE_LIMIT}%, got {limit_percent}%"
        )));
    }

    let threshold_path = dir.join("charge_control_end_threshold");
    if !threshold_path.exists() {
        return Err(HardwareError::NotFound(threshold_path));
    }

    sysfs::write_value(&threshold_path, &limit_percent.to_string())
}

pub fn set_charge_limit(limit_percent: u8) -> Result<(), HardwareError> {
    let path = find_battery_path()?;
    set_charge_limit_in(&path, limit_percent)?;
    notify_desktop_daemons(&path, limit_percent);
    Ok(())
}

fn notify_desktop_daemons(bat_path: &Path, limit_percent: u8) {
    // 1. Best-effort sync with KDE PowerDevil (silently ignored on non-KDE DEs).
    let _ = Command::new("busctl")
        .args([
            "--user",
            "call",
            "org.kde.Solid.PowerManagement",
            "/org/kde/Solid/PowerManagement",
            "org.kde.Solid.PowerManagement",
            "reparseConfiguration",
        ])
        .output();

    // 2. Best-effort refresh on UPower if supported.
    if let Some(bat_name) = bat_path.file_name().and_then(|n| n.to_str()) {
        let obj_path = format!("/org/freedesktop/UPower/devices/battery_{bat_name}");
        let _ = Command::new("busctl")
            .args([
                "--system",
                "call",
                "org.freedesktop.UPower",
                &obj_path,
                "org.freedesktop.UPower.Device",
                "Refresh",
            ])
            .output();
    }

    // 3. Best-effort persist via asusd (`asusctl`) if installed.
    let _ = Command::new("asusctl")
        .args(["battery", "limit", &limit_percent.to_string()])
        .output();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_battery_info_with_charge_limit() {
        let dir = std::env::temp_dir().join("tuf_controls_test_bat0");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("capacity"), "81\n").unwrap();
        fs::write(dir.join("status"), "Not charging\n").unwrap();
        fs::write(dir.join("charge_control_end_threshold"), "80\n").unwrap();

        let result = read_from_dir(&dir);
        let _ = fs::remove_dir_all(&dir);

        let info = result.unwrap();
        assert_eq!(info.capacity_percent, 81);
        assert_eq!(info.status, "Not charging");
        assert_eq!(info.charge_limit_percent, Some(80));
    }

    #[test]
    fn missing_charge_limit_becomes_none() {
        let dir = std::env::temp_dir().join("tuf_controls_test_bat_nolimit");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("capacity"), "55\n").unwrap();
        fs::write(dir.join("status"), "Discharging\n").unwrap();

        let result = read_from_dir(&dir);
        let _ = fs::remove_dir_all(&dir);

        let info = result.unwrap();
        assert_eq!(info.capacity_percent, 55);
        assert_eq!(info.charge_limit_percent, None);
    }

    #[test]
    fn skips_peripheral_mouse_battery_and_picks_system_battery() {
        let base = std::env::temp_dir().join("tuf_controls_test_power_supply");
        let _ = fs::remove_dir_all(&base);

        // Fake wireless mouse battery (notice its name sorts before BAT0!)
        let mouse = base.join("a_hidpp_mouse");
        fs::create_dir_all(&mouse).unwrap();
        fs::write(mouse.join("type"), "Battery\n").unwrap();
        fs::write(mouse.join("scope"), "Device\n").unwrap();

        // Fake laptop battery (no `scope` file, just like your real BAT0)
        let laptop = base.join("BAT0");
        fs::create_dir_all(&laptop).unwrap();
        fs::write(laptop.join("type"), "Battery\n").unwrap();

        let found = find_battery_in(&base);
        let _ = fs::remove_dir_all(&base);

        assert_eq!(found.unwrap().file_name().unwrap(), "BAT0");
    }

    #[test]
    fn rejects_out_of_range_charge_limit() {
        let dir = std::env::temp_dir().join("tuf_controls_test_bat_range");
        assert!(matches!(
            set_charge_limit_in(&dir, 50),
            Err(HardwareError::InvalidInput(_))
        ));
        assert!(matches!(
            set_charge_limit_in(&dir, 105),
            Err(HardwareError::InvalidInput(_))
        ));
    }

    #[test]
    fn writes_valid_charge_limit() {
        let dir = std::env::temp_dir().join("tuf_controls_test_bat_write");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("charge_control_end_threshold"), "100\n").unwrap();

        set_charge_limit_in(&dir, 80).unwrap();
        let written: u8 = sysfs::read_parsed(dir.join("charge_control_end_threshold")).unwrap();
        let _ = fs::remove_dir_all(&dir);

        assert_eq!(written, 80);
    }

    #[test]
    fn missing_threshold_file_returns_not_found() {
        let dir = std::env::temp_dir().join("tuf_controls_test_bat_no_threshold");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let result = set_charge_limit_in(&dir, 80);
        let _ = fs::remove_dir_all(&dir);

        assert!(matches!(result, Err(HardwareError::NotFound(_))));
    }
}
