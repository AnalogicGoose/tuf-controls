use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::gpu::DgpuPowerState;
use crate::sysfs;

pub const HWMON_DIR: &str = "/sys/class/hwmon";

#[derive(Debug, Clone, PartialEq)]
pub struct SensorSnapshot {
    pub cpu_temp_c: Option<f32>,
    pub gpu_temp_c: Option<f32>,
    pub cpu_fan_rpm: Option<u32>,
    pub gpu_fan_rpm: Option<u32>,
}

pub fn find_hwmon_in(hwmon_dir: &Path, driver_name: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(hwmon_dir).ok()?;

    for entry in entries.flatten() {
        let path = entry.path();
        if sysfs::read_trimmed(path.join("name")).is_ok_and(|name| name == driver_name) {
            return Some(path);
        }
    }

    None
}

fn read_millidegrees_c(path: &Path) -> Option<f32> {
    let raw: i32 = sysfs::read_parsed(path).ok()?;
    Some(raw as f32 / 1000.0)
}

pub fn read_cpu_temp_in(hwmon_dir: &Path) -> Option<f32> {
    let dir =
        find_hwmon_in(hwmon_dir, "coretemp").or_else(|| find_hwmon_in(hwmon_dir, "k10temp"))?;
    read_millidegrees_c(&dir.join("temp1_input"))
}

pub fn read_fans_in(hwmon_dir: &Path) -> (Option<u32>, Option<u32>) {
    let Some(dir) = find_hwmon_in(hwmon_dir, "asus") else {
        return (None, None);
    };

    let cpu_fan = sysfs::read_parsed(dir.join("fan1_input")).ok();
    let gpu_fan = sysfs::read_parsed(dir.join("fan2_input")).ok();
    (cpu_fan, gpu_fan)
}

pub fn read_nvidia_temp_if_active(dgpu_power: &DgpuPowerState) -> Option<f32> {
    if *dgpu_power != DgpuPowerState::Active {
        return None;
    }

    let output = Command::new("nvidia-smi")
        .args([
            "--query-gpu=temperature.gpu",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    String::from_utf8(output.stdout).ok()?.trim().parse().ok()
}

pub fn read_snapshot(dgpu_power: &DgpuPowerState) -> SensorSnapshot {
    let hwmon = Path::new(HWMON_DIR);
    let (cpu_fan_rpm, gpu_fan_rpm) = read_fans_in(hwmon);

    SensorSnapshot {
        cpu_temp_c: read_cpu_temp_in(hwmon),
        gpu_temp_c: read_nvidia_temp_if_active(dgpu_power),
        cpu_fan_rpm,
        gpu_fan_rpm,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovers_asus_fans_and_coretemp_dynamically() {
        let hwmon = std::env::temp_dir().join("tuf_controls_test_hwmon");
        let _ = fs::remove_dir_all(&hwmon);

        let asus = hwmon.join("hwmon5");
        fs::create_dir_all(&asus).unwrap();
        fs::write(asus.join("name"), "asus\n").unwrap();
        fs::write(asus.join("fan1_input"), "2500\n").unwrap();
        fs::write(asus.join("fan2_input"), "2800\n").unwrap();

        let coretemp = hwmon.join("hwmon8");
        fs::create_dir_all(&coretemp).unwrap();
        fs::write(coretemp.join("name"), "coretemp\n").unwrap();
        fs::write(coretemp.join("temp1_input"), "47000\n").unwrap();

        let cpu_temp = read_cpu_temp_in(&hwmon);
        let fans = read_fans_in(&hwmon);
        let _ = fs::remove_dir_all(&hwmon);

        assert_eq!(cpu_temp, Some(47.0));
        assert_eq!(fans, (Some(2500), Some(2800)));
    }

    #[test]
    fn falls_back_to_k10temp_for_amd_cpus() {
        let hwmon = std::env::temp_dir().join("tuf_controls_test_hwmon_amd");
        let _ = fs::remove_dir_all(&hwmon);

        let k10 = hwmon.join("hwmon3");
        fs::create_dir_all(&k10).unwrap();
        fs::write(k10.join("name"), "k10temp\n").unwrap();
        fs::write(k10.join("temp1_input"), "52500\n").unwrap();

        let cpu_temp = read_cpu_temp_in(&hwmon);
        let _ = fs::remove_dir_all(&hwmon);

        assert_eq!(cpu_temp, Some(52.5));
    }

    #[test]
    fn does_not_poll_gpu_temp_when_sleeping() {
        assert_eq!(read_nvidia_temp_if_active(&DgpuPowerState::Suspended), None);
    }
}
