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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RgbMode {
    Static,
    Breathe,
    Cycle,
    Strobe,
}

impl RgbMode {
    pub fn as_wmi_code(self) -> u8 {
        match self {
            Self::Static => 0,
            Self::Breathe => 1,
            Self::Cycle => 2,
            Self::Strobe => 10,
        }
    }

    pub fn from_user_input(input: &str) -> Result<Self, HardwareError> {
        match input.trim().to_ascii_lowercase().as_str() {
            "static" => Ok(Self::Static),
            "breathe" | "breathing" => Ok(Self::Breathe),
            "cycle" | "color-cycle" | "rainbow" => Ok(Self::Cycle),
            "strobe" => Ok(Self::Strobe),
            other => Err(HardwareError::InvalidInput(format!(
                "unknown RGB mode '{other}' (expected: static, breathe, cycle, or strobe)"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RgbSpeed {
    Slow,
    Medium,
    Fast,
}

impl RgbSpeed {
    pub fn as_wmi_code(self) -> u8 {
        match self {
            Self::Slow => 0,
            Self::Medium => 1,
            Self::Fast => 2,
        }
    }

    pub fn from_user_input(input: &str) -> Result<Self, HardwareError> {
        match input.trim().to_ascii_lowercase().as_str() {
            "slow" => Ok(Self::Slow),
            "medium" | "med" => Ok(Self::Medium),
            "fast" => Ok(Self::Fast),
            other => Err(HardwareError::InvalidInput(format!(
                "unknown RGB speed '{other}' (expected: slow, medium, or fast)"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub fn from_hex(input: &str) -> Result<Self, HardwareError> {
        let trimmed = input.trim();
        let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);

        if hex.len() != 6 || !hex.is_ascii() {
            return Err(HardwareError::InvalidInput(format!(
                "expected 6-digit hex color like '#ff00aa', got '{input}'"
            )));
        }

        let parse_byte = |slice: &str| {
            u8::from_str_radix(slice, 16)
                .map_err(|_| HardwareError::InvalidInput(format!("invalid hex color '{input}'")))
        };

        Ok(Self {
            r: parse_byte(&hex[0..2])?,
            g: parse_byte(&hex[2..4])?,
            b: parse_byte(&hex[4..6])?,
        })
    }
}

pub fn set_brightness_in(dir: &Path, level: u8) -> Result<(), HardwareError> {
    let brightness_path = dir.join("brightness");
    if !brightness_path.exists() {
        return Err(HardwareError::NotFound(brightness_path));
    }

    let max_brightness: u8 = sysfs::read_parsed(dir.join("max_brightness"))?;
    if level > max_brightness {
        return Err(HardwareError::InvalidInput(format!(
            "keyboard brightness must be between 0 and {max_brightness}, got {level}"
        )));
    }

    sysfs::write_value(&brightness_path, &level.to_string())
}

pub fn set_brightness(level: u8) -> Result<(), HardwareError> {
    set_brightness_in(Path::new(KBD_BACKLIGHT_DIR), level)
}

pub fn set_rgb_in(
    dir: &Path,
    mode: RgbMode,
    color: RgbColor,
    speed: RgbSpeed,
    save: bool,
) -> Result<(), HardwareError> {
    let rgb_path = dir.join("kbd_rgb_mode");
    if !rgb_path.exists() {
        return Err(HardwareError::NotFound(rgb_path));
    }

    let cmd = u8::from(save);
    let payload = format!(
        "{cmd} {} {} {} {} {}",
        mode.as_wmi_code(),
        color.r,
        color.g,
        color.b,
        speed.as_wmi_code()
    );

    sysfs::write_value(&rgb_path, &payload)
}

pub fn set_rgb(
    mode: RgbMode,
    color: RgbColor,
    speed: RgbSpeed,
    save: bool,
) -> Result<(), HardwareError> {
    set_rgb_in(Path::new(KBD_BACKLIGHT_DIR), mode, color, speed, save)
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

    #[test]
    fn parses_hex_colors_safely() {
        assert_eq!(
            RgbColor::from_hex("#ff5500").unwrap(),
            RgbColor {
                r: 255,
                g: 85,
                b: 0
            }
        );
        assert_eq!(
            RgbColor::from_hex("00aaff").unwrap(),
            RgbColor {
                r: 0,
                g: 170,
                b: 255
            }
        );
        assert!(matches!(
            RgbColor::from_hex("zzzzzz"),
            Err(HardwareError::InvalidInput(_))
        ));
        assert!(matches!(
            RgbColor::from_hex("✓✓"),
            Err(HardwareError::InvalidInput(_))
        ));
    }

    #[test]
    fn sets_brightness_and_enforces_max_brightness() {
        let dir = std::env::temp_dir().join("tuf_controls_test_kbd_bright_write");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("brightness"), "1\n").unwrap();
        fs::write(dir.join("max_brightness"), "3\n").unwrap();

        set_brightness_in(&dir, 2).unwrap();
        let written: u8 = sysfs::read_parsed(dir.join("brightness")).unwrap();
        let too_high = set_brightness_in(&dir, 4);
        let _ = fs::remove_dir_all(&dir);

        assert_eq!(written, 2);
        assert!(matches!(too_high, Err(HardwareError::InvalidInput(_))));
    }

    #[test]
    fn writes_tuf_rgb_wmi_payload() {
        let dir = std::env::temp_dir().join("tuf_controls_test_kbd_rgb_write");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("kbd_rgb_mode"), "").unwrap();

        let color = RgbColor {
            r: 255,
            g: 0,
            b: 128,
        };
        set_rgb_in(&dir, RgbMode::Strobe, color, RgbSpeed::Fast, true).unwrap();
        let written = sysfs::read_trimmed(dir.join("kbd_rgb_mode")).unwrap();
        let _ = fs::remove_dir_all(&dir);

        assert_eq!(written, "1 10 255 0 128 2");
    }

    #[test]
    fn rejects_rgb_on_single_color_keyboard() {
        let dir = std::env::temp_dir().join("tuf_controls_test_kbd_no_rgb_write");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let color = RgbColor {
            r: 255,
            g: 255,
            b: 255,
        };
        let result = set_rgb_in(&dir, RgbMode::Static, color, RgbSpeed::Medium, true);
        let _ = fs::remove_dir_all(&dir);

        assert!(matches!(result, Err(HardwareError::NotFound(_))));
    }
}
