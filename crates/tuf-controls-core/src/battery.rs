use std::fs;
use std::path::{Path, PathBuf};

use crate::error::HardwareError;
use crate::sysfs;

pub const POWER_SUPPLY_DIR: &str = "/sys/class/power_supply";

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
}
