use std::path::Path;

use crate::error::HardwareError;
use crate::sysfs;

pub const KBD_BACKLIGHT_DIR: &str = "/sys/class/leds/asus::kbd_backlight";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyboardStatus {
    pub brightness: u8,
    pub max_brightness: u8,
    pub supports_tuf_rgb: bool,
}

impl KeyboardStatus {
    pub fn level_label(self) -> &'static str {
        match self.brightness {
            0 => "Off",
            1 => "Low",
            2 => "Medium",
            _ => "High",
        }
    }
}

pub fn read_from_dir(dir: &Path) -> Result<KeyboardStatus, HardwareError> {
    let brightness = sysfs::read_parsed(dir.join("brightness"))?;
    let max_brightness = sysfs::read_parsed(dir.join("max_brightness"))?;
    let supports_tuf_rgb = dir.join("kbd_rgb_mode").exists();

    Ok(KeyboardStatus {
        brightness,
        max_brightness,
        supports_tuf_rgb,
    })
}

pub fn read_status() -> Result<KeyboardStatus, HardwareError> {
    read_from_dir(Path::new(KBD_BACKLIGHT_DIR))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn reads_tuf_rgb_keyboard_status() {
        let dir = std::env::temp_dir().join("tuf_controls_test_kbd_rgb");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("brightness"), "2\n").unwrap();
        fs::write(dir.join("max_brightness"), "3\n").unwrap();
        fs::write(dir.join("kbd_rgb_mode"), "").unwrap();

        let status = read_from_dir(&dir);
        let _ = fs::remove_dir_all(&dir);

        let kbd = status.unwrap();
        assert_eq!(kbd.brightness, 2);
        assert_eq!(kbd.max_brightness, 3);
        assert_eq!(kbd.level_label(), "Medium");
        assert!(kbd.supports_tuf_rgb);
    }

    #[test]
    fn detects_single_color_keyboard() {
        let dir = std::env::temp_dir().join("tuf_controls_test_kbd_plain");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("brightness"), "0\n").unwrap();
        fs::write(dir.join("max_brightness"), "3\n").unwrap();

        let status = read_from_dir(&dir);
        let _ = fs::remove_dir_all(&dir);

        let kbd = status.unwrap();
        assert_eq!(kbd.level_label(), "Off");
        assert!(!kbd.supports_tuf_rgb);
    }
}
