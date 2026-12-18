use std::fs;
use std::io;
use std::path::{Path, PathBuf};

fn xdg_config_home() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("XDG_CONFIG_HOME")
        && !dir.trim().is_empty()
    {
        return Some(PathBuf::from(dir));
    }
    std::env::var("HOME")
        .ok()
        .map(|home| PathBuf::from(home).join(".config"))
}

fn autostart_path_in(config_home: &Path) -> PathBuf {
    config_home.join("autostart/tuf-controls.desktop")
}

pub fn is_enabled() -> bool {
    xdg_config_home().is_some_and(|dir| is_enabled_in(&dir))
}

pub fn is_enabled_in(config_home: &Path) -> bool {
    autostart_path_in(config_home).exists()
}

pub fn set_enabled(enabled: bool) -> io::Result<()> {
    let Some(config_home) = xdg_config_home() else {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "could not determine XDG_CONFIG_HOME or HOME",
        ));
    };
    let exec_cmd = std::env::current_exe()
        .ok()
        .and_then(|p| p.to_str().map(ToString::to_string))
        .unwrap_or_else(|| "tuf-controls-gui".to_string());

    set_enabled_in(&config_home, enabled, &exec_cmd)
}

pub fn set_enabled_in(config_home: &Path, enabled: bool, exec_cmd: &str) -> io::Result<()> {
    let path = autostart_path_in(config_home);
    if enabled {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=tuf-controls\n\
             Comment=Minimalistic Linux hardware control for ASUS laptops\n\
             Exec={exec_cmd} --minimized\n\
             Icon=tuf-controls\n\
             Terminal=false\n\
             X-GNOME-Autostart-enabled=true\n"
        );
        fs::write(&path, content)?;
    } else if path.exists() {
        fs::remove_file(&path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggles_autostart_desktop_file_in_temp_dir() {
        let dir = std::env::temp_dir().join("tuf_controls_test_autostart");
        let _ = fs::remove_dir_all(&dir);

        assert!(!is_enabled_in(&dir));

        set_enabled_in(&dir, true, "/usr/bin/tuf-controls-gui").unwrap();
        assert!(is_enabled_in(&dir));

        let content = fs::read_to_string(autostart_path_in(&dir)).unwrap();
        assert!(content.contains("Exec=/usr/bin/tuf-controls-gui --minimized"));
        assert!(content.contains("Icon=tuf-controls"));

        set_enabled_in(&dir, false, "/usr/bin/tuf-controls-gui").unwrap();
        assert!(!is_enabled_in(&dir));

        let _ = fs::remove_dir_all(&dir);
    }
}
