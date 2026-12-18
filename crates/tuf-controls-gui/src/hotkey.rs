use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::sync::mpsc::UnboundedSender;

pub const EV_KEY: u16 = 1;
pub const KEY_PRESS: i32 = 1;

// Linux input-event-codes.h key codes emitted by ASUS Armoury Crate / ROG buttons
// across `asus-nb-wmi` and `hid-asus` devices (KEY_PROG4=203 is Fn+F5 fan cycle, excluded).
pub const KEY_PROG1: u16 = 148;
pub const KEY_F15: u16 = 185;
pub const KEY_PROG3: u16 = 202;

const DEBOUNCE_WINDOW: Duration = Duration::from_millis(250);
const INPUT_EVENT_SIZE: usize = 2 * std::mem::size_of::<isize>() + 8;

/// Returns `true` when the raw Linux input event is an initial key press
/// from the ASUS Armoury Crate / ROG launcher button.
pub fn is_armoury_crate_key(ev_type: u16, code: u16, value: i32) -> bool {
    ev_type == EV_KEY && value == KEY_PRESS && matches!(code, KEY_PROG1 | KEY_PROG3 | KEY_F15)
}

/// Parse `(type, code, value)` from the trailing 8 bytes of a native Linux `input_event`.
pub fn parse_input_event(buf: &[u8]) -> Option<(u16, u16, i32)> {
    if buf.len() < 8 {
        return None;
    }
    let tail = &buf[buf.len() - 8..];
    let ev_type = u16::from_le_bytes([tail[0], tail[1]]);
    let code = u16::from_le_bytes([tail[2], tail[3]]);
    let value = i32::from_le_bytes([tail[4], tail[5], tail[6], tail[7]]);
    Some((ev_type, code, value))
}

fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

/// Dynamically discover ASUS WMI and HID hotkey event devices without hardcoding `eventN`.
pub fn find_asus_hotkey_devices_in(sys_input_dir: &Path, dev_input_dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(sys_input_dir) else {
        return Vec::new();
    };

    let mut event_names: Vec<String> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            name.starts_with("event").then_some(name)
        })
        .collect();
    event_names.sort();

    let mut found = Vec::new();
    for event_name in event_names {
        let sys_dev = sys_input_dir.join(&event_name).join("device");
        let dev_name = read_trimmed(&sys_dev.join("name")).unwrap_or_default();
        let vendor = read_trimmed(&sys_dev.join("id/vendor")).unwrap_or_default();

        let is_wmi = dev_name == "Asus WMI hotkeys";
        let is_asus_hid = vendor.eq_ignore_ascii_case("0b05")
            && !dev_name.contains("Touchpad")
            && !dev_name.contains("Mouse");

        if is_wmi || is_asus_hid {
            let dev_path = dev_input_dir.join(&event_name);
            if dev_path.exists() {
                found.push(dev_path);
            }
        }
    }

    found
}

pub fn find_asus_hotkey_devices() -> Vec<PathBuf> {
    find_asus_hotkey_devices_in(Path::new("/sys/class/input"), Path::new("/dev/input"))
}

/// Spawn background evdev reader threads for every readable ASUS hotkey device.
/// Returns the number of devices successfully opened.
pub fn spawn_listener(tx: UnboundedSender<()>) -> usize {
    let last_trigger: Arc<Mutex<Option<Instant>>> = Arc::new(Mutex::new(None));
    let mut opened = 0;

    for dev_path in find_asus_hotkey_devices() {
        let Ok(mut file) = File::open(&dev_path) else {
            continue;
        };
        let tx = tx.clone();
        let last_trigger = Arc::clone(&last_trigger);
        opened += 1;

        std::thread::Builder::new()
            .name("tuf-hotkey".to_string())
            .spawn(move || {
                let mut buf = [0u8; INPUT_EVENT_SIZE];
                while file.read_exact(&mut buf).is_ok() {
                    let Some((ev_type, code, value)) = parse_input_event(&buf) else {
                        continue;
                    };
                    if !is_armoury_crate_key(ev_type, code, value) {
                        continue;
                    }

                    let should_send = match last_trigger.lock() {
                        Ok(mut guard) => {
                            let now = Instant::now();
                            let ready = guard
                                .is_none_or(|prev| now.duration_since(prev) >= DEBOUNCE_WINDOW);
                            if ready {
                                *guard = Some(now);
                            }
                            ready
                        }
                        Err(_) => false,
                    };

                    if should_send && tx.send(()).is_err() {
                        break;
                    }
                }
            })
            .ok();
    }

    opened
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_armoury_crate_key_press_only() {
        assert!(is_armoury_crate_key(EV_KEY, KEY_PROG3, KEY_PRESS));
        assert!(is_armoury_crate_key(EV_KEY, KEY_PROG1, KEY_PRESS));
        assert!(is_armoury_crate_key(EV_KEY, KEY_F15, KEY_PRESS));

        // Reject releases, repeats, non-EV_KEY events, and Fn+F5 (KEY_PROG4=203).
        assert!(!is_armoury_crate_key(EV_KEY, KEY_PROG3, 0));
        assert!(!is_armoury_crate_key(EV_KEY, KEY_PROG3, 2));
        assert!(!is_armoury_crate_key(0, KEY_PROG3, KEY_PRESS));
        assert!(!is_armoury_crate_key(EV_KEY, 203, KEY_PRESS));
    }

    #[test]
    fn parses_64bit_linux_input_event_record() {
        let mut buf = [0u8; 24];
        buf[16..18].copy_from_slice(&EV_KEY.to_le_bytes());
        buf[18..20].copy_from_slice(&KEY_PROG3.to_le_bytes());
        buf[20..24].copy_from_slice(&KEY_PRESS.to_le_bytes());

        assert_eq!(
            parse_input_event(&buf),
            Some((EV_KEY, KEY_PROG3, KEY_PRESS))
        );
        assert_eq!(parse_input_event(&[0u8; 4]), None);
    }

    #[test]
    fn discovers_asus_wmi_and_hid_hotkey_devices_dynamically() {
        let root = std::env::temp_dir().join("tuf_controls_test_hotkeys");
        let _ = fs::remove_dir_all(&root);
        let sys = root.join("sys");
        let dev = root.join("dev");
        fs::create_dir_all(&dev).unwrap();

        // Matching WMI hotkey device
        let wmi = sys.join("event14/device");
        fs::create_dir_all(&wmi).unwrap();
        fs::write(wmi.join("name"), "Asus WMI hotkeys\n").unwrap();
        fs::write(dev.join("event14"), "").unwrap();

        // Matching ASUS HID keyboard device
        let hid = sys.join("event8/device");
        fs::create_dir_all(hid.join("id")).unwrap();
        fs::write(hid.join("name"), "ITE5570:00 0B05:19B6\n").unwrap();
        fs::write(hid.join("id/vendor"), "0b05\n").unwrap();
        fs::write(dev.join("event8"), "").unwrap();

        // Non-matching ASUS touchpad (should be skipped)
        let pad = sys.join("event10/device");
        fs::create_dir_all(pad.join("id")).unwrap();
        fs::write(pad.join("name"), "ASUE1204:00 Touchpad\n").unwrap();
        fs::write(pad.join("id/vendor"), "0b05\n").unwrap();
        fs::write(dev.join("event10"), "").unwrap();

        // Non-matching generic keyboard
        let other = sys.join("event3/device");
        fs::create_dir_all(other.join("id")).unwrap();
        fs::write(other.join("name"), "AT Translated Set 2 keyboard\n").unwrap();
        fs::write(other.join("id/vendor"), "0001\n").unwrap();
        fs::write(dev.join("event3"), "").unwrap();

        let devices = find_asus_hotkey_devices_in(&sys, &dev);
        let _ = fs::remove_dir_all(&root);

        assert_eq!(devices, vec![dev.join("event14"), dev.join("event8")]);
    }
}
