use std::fmt;
use std::path::Path;
use std::process::Command;

use crate::error::HardwareError;
use crate::sysfs;

pub const KBD_BACKLIGHT_DIR: &str = "/sys/class/leds/asus::kbd_backlight";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyboardStatus {
    pub brightness: u8,
    pub max_brightness: u8,
    pub supports_tuf_rgb: bool,
    pub active_rgb: Option<RgbState>,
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
        active_rgb: None,
    })
}

pub fn read_status() -> Result<KeyboardStatus, HardwareError> {
    let mut status = read_from_dir(Path::new(KBD_BACKLIGHT_DIR))?;
    if status.supports_tuf_rgb {
        status.active_rgb = read_rgb_via_asusd();
    }
    Ok(status)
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

    pub fn from_wmi_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Static),
            1 => Some(Self::Breathe),
            2 | 3 => Some(Self::Cycle),
            10 => Some(Self::Strobe),
            _ => None,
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

impl fmt::Display for RgbMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Static => write!(f, "Static"),
            Self::Breathe => write!(f, "Breathe"),
            Self::Cycle => write!(f, "Color Cycle"),
            Self::Strobe => write!(f, "Strobe"),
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

    pub fn as_asusd_str(self) -> &'static str {
        match self {
            Self::Slow => "Low",
            Self::Medium => "Med",
            Self::Fast => "High",
        }
    }

    pub fn from_asusd_str(input: &str) -> Option<Self> {
        match input.trim().to_ascii_lowercase().as_str() {
            "low" | "slow" => Some(Self::Slow),
            "med" | "medium" => Some(Self::Medium),
            "high" | "fast" => Some(Self::Fast),
            _ => None,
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

impl fmt::Display for RgbSpeed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Slow => write!(f, "Slow"),
            Self::Medium => write!(f, "Medium"),
            Self::Fast => write!(f, "Fast"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl fmt::Display for RgbColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbState {
    pub mode: RgbMode,
    pub color: RgbColor,
    pub speed: RgbSpeed,
}

impl fmt::Display for RgbState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.mode {
            RgbMode::Cycle => write!(f, "Color Cycle ({})", self.speed),
            _ => write!(f, "{} {}", self.mode, self.color),
        }
    }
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
    set_brightness_with_osd(level, true)
}

pub fn set_brightness_with_osd(level: u8, show_osd: bool) -> Result<(), HardwareError> {
    let dir = Path::new(KBD_BACKLIGHT_DIR);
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

    if set_brightness_via_kde(level, show_osd) || set_brightness_via_upower(level) {
        return Ok(());
    }

    set_brightness_in(dir, level)
}

fn set_brightness_via_kde(level: u8, show_osd: bool) -> bool {
    let method = if show_osd {
        "setKeyboardBrightness"
    } else {
        "setKeyboardBrightnessSilent"
    };

    Command::new("busctl")
        .args([
            "--user",
            "call",
            "org.kde.Solid.PowerManagement",
            "/org/kde/Solid/PowerManagement/Actions/KeyboardBrightnessControl",
            "org.kde.Solid.PowerManagement.Actions.KeyboardBrightnessControl",
            method,
            "i",
            &level.to_string(),
        ])
        .output()
        .is_ok_and(|out| out.status.success())
}

fn set_brightness_via_upower(level: u8) -> bool {
    Command::new("busctl")
        .args([
            "--system",
            "call",
            "org.freedesktop.UPower",
            "/org/freedesktop/UPower/KbdBacklight",
            "org.freedesktop.UPower.KbdBacklight",
            "SetBrightness",
            "i",
            &level.to_string(),
        ])
        .output()
        .is_ok_and(|out| out.status.success())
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
    if save && set_rgb_via_asusd(mode, color, speed) {
        return Ok(());
    }

    set_rgb_in(Path::new(KBD_BACKLIGHT_DIR), mode, color, speed, save)
}

fn find_asusd_aura_path() -> Option<String> {
    let output = Command::new("busctl")
        .args(["--system", "tree", "--list", "xyz.ljones.Asusd"])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("/xyz/ljones/aura/"))
        .map(ToString::to_string)
}

pub fn parse_asusd_led_mode_data(raw: &str) -> Option<RgbState> {
    let trimmed = raw.trim();
    let body = trimmed
        .strip_prefix("(uu(yyy)(yyy)ss)")
        .unwrap_or(trimmed)
        .trim();
    let tokens: Vec<&str> = body.split_whitespace().collect();
    if tokens.len() < 9 {
        return None;
    }

    let mode = RgbMode::from_wmi_code(tokens[0].parse().ok()?)?;
    let r = tokens[2].parse().ok()?;
    let g = tokens[3].parse().ok()?;
    let b = tokens[4].parse().ok()?;
    let speed_raw = tokens[8].trim_matches('"');
    let speed = RgbSpeed::from_asusd_str(speed_raw).unwrap_or(RgbSpeed::Medium);

    Some(RgbState {
        mode,
        color: RgbColor { r, g, b },
        speed,
    })
}

fn read_rgb_via_asusd() -> Option<RgbState> {
    let aura_path = find_asusd_aura_path()?;
    let output = Command::new("busctl")
        .args([
            "--system",
            "get-property",
            "xyz.ljones.Asusd",
            &aura_path,
            "xyz.ljones.Aura",
            "LedModeData",
        ])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    parse_asusd_led_mode_data(&String::from_utf8_lossy(&output.stdout))
}

fn set_rgb_via_asusd(mode: RgbMode, color: RgbColor, speed: RgbSpeed) -> bool {
    let Some(aura_path) = find_asusd_aura_path() else {
        return false;
    };

    Command::new("busctl")
        .args([
            "--system",
            "set-property",
            "xyz.ljones.Asusd",
            &aura_path,
            "xyz.ljones.Aura",
            "LedModeData",
            "(uu(yyy)(yyy)ss)",
            &mode.as_wmi_code().to_string(),
            "0",
            &color.r.to_string(),
            &color.g.to_string(),
            &color.b.to_string(),
            "0",
            "0",
            "0",
            speed.as_asusd_str(),
            "Right",
        ])
        .output()
        .is_ok_and(|out| out.status.success())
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

    #[test]
    fn parses_asusd_led_mode_data_output() {
        let cycle =
            parse_asusd_led_mode_data(r#"(uu(yyy)(yyy)ss) 2 0 0 126 166 0 0 0 "Med" "Right""#)
                .unwrap();
        assert_eq!(cycle.mode, RgbMode::Cycle);
        assert_eq!(cycle.speed, RgbSpeed::Medium);

        let static_blue =
            parse_asusd_led_mode_data(r#"(uu(yyy)(yyy)ss) 0 0 78 176 255 0 0 0 "High" "Right""#)
                .unwrap();
        assert_eq!(static_blue.mode, RgbMode::Static);
        assert_eq!(
            static_blue.color,
            RgbColor {
                r: 78,
                g: 176,
                b: 255
            }
        );
        assert_eq!(static_blue.speed, RgbSpeed::Fast);
        assert_eq!(static_blue.to_string(), "Static #4EB0FF");
    }
}
