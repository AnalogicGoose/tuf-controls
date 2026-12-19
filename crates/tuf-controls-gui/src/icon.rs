use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use resvg::{tiny_skia, usvg};

pub const APP_ICON_SVG: &str = include_str!("../../../assets/tuf-controls.svg");

pub const ACCENT_BLUE_RGB: [u8; 3] = [69, 167, 245]; // #45A7F5
pub const WARNING_AMBER_RGB: [u8; 3] = [230, 169, 77]; // #E6A94D
pub const ERROR_RED_RGB: [u8; 3] = [229, 107, 111]; // #E56B6F

// Monochrome 24x24 Lucide-style SVG icons for the G-Helper layout.
pub const SVG_GAUGE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m12 14 4-4"/><path d="M3.34 19a10 10 0 1 1 17.32 0"/></svg>"#;

pub const SVG_GPU: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="6" width="18" height="12" rx="2"/><circle cx="9" cy="12" r="2.5"/><path d="M15 9.5h3"/><path d="M15 14.5h3"/><path d="M7 18v2"/><path d="M17 18v2"/></svg>"#;

pub const SVG_KEYBOARD: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="6" width="20" height="12" rx="2"/><path d="M6 10h.01"/><path d="M10 10h.01"/><path d="M14 10h.01"/><path d="M18 10h.01"/><path d="M8 14h8"/></svg>"#;

pub const SVG_BATTERY: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="7" width="17" height="10" rx="2"/><path d="M22 11v2"/><path d="m11 10-2 2h3l-2 2"/></svg>"#;

pub const SVG_SILENT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M11 20A7 7 0 0 1 9.8 6.1C15.5 5 17 4.48 19 2c1 2 2 4.18 2 8 0 5.5-4.78 10-10 10Z"/><path d="M2 21c0-3 1.85-5.36 5.08-6C9.5 14.52 12 13 13 12"/></svg>"#;

pub const SVG_BALANCED: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M12 12l4-4"/><path d="M8 16h8"/></svg>"#;

pub const SVG_TURBO: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4.5 16.5c-1.5 1.26-2 5-2 5s3.74-.5 5-2c.71-.84.7-2.13-.09-2.91a2.18 2.18 0 0 0-2.91-.09z"/><path d="m12 15-3-3a22 22 0 0 1 2-3.95A12.88 12.88 0 0 1 22 2c0 2.72-.78 7.5-6 11a22.35 22.35 0 0 1-4 2z"/><path d="M9 12H4s.55-3.03 2-4c1.62-1.08 5 0 5 0"/><path d="M12 15v5s3.03-.55 4-2c1.08-1.62 0-5 0-5"/></svg>"#;

pub const SVG_ECO: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M17 8C8 10 5.9 16.17 3.82 21.34l1.89.66L7 19"/><path d="M17 8c3 0 5 2 5 5 0 4-3 7-8 7-3 0-5-1-7-3"/><path d="M17 8c-2 0-5 1-7 4"/></svg>"#;

pub const SVG_STANDARD: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M12 3v3"/><path d="M12 18v3"/><path d="m4.2 7.5 2.6 1.5"/><path d="m17.2 15 2.6 1.5"/><path d="m4.2 16.5 2.6-1.5"/><path d="m17.2 9 2.6-1.5"/></svg>"#;

pub const SVG_ULTIMATE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="6" width="18" height="12" rx="3"/><path d="M8 10v4"/><path d="M6 12h4"/><circle cx="16" cy="11" r="1"/><circle cx="18" cy="13" r="1"/></svg>"#;

pub const SVG_REFRESH: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 0 0-9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/><path d="M3 12a9 9 0 0 0 9 9 9.75 9.75 0 0 0 6.74-2.74L21 16"/><path d="M16 16h5v5"/></svg>"#;

pub const SVG_UPDATE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg>"#;

pub const SVG_REBOOT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2v6"/><path d="M18.4 6.6a9 9 0 1 1-12.77.04"/></svg>"#;

pub const SVG_QUIT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4"/><polyline points="16 17 21 12 16 7"/><line x1="21" y1="12" x2="9" y2="12"/></svg>"#;

pub const SVG_SETTINGS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>"#;

pub const SVG_SEARCH: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/></svg>"#;

fn render_svg_pixmap(size: u32, accent: [u8; 3]) -> Option<tiny_skia::Pixmap> {
    let svg_source = if accent == ACCENT_BLUE_RGB {
        APP_ICON_SVG.to_string()
    } else {
        let hex = format!("#{:02X}{:02X}{:02X}", accent[0], accent[1], accent[2]);
        APP_ICON_SVG.replace("#45A7F5", &hex)
    };

    let options = usvg::Options::default();
    let tree = usvg::Tree::from_str(&svg_source, &options).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(size, size)?;
    let scale_x = size as f32 / tree.size().width();
    let scale_y = size as f32 / tree.size().height();
    let transform = tiny_skia::Transform::from_scale(scale_x, scale_y);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Some(pixmap)
}

/// Render `assets/tuf-controls.svg` directly to straight RGBA8 bytes.
pub fn rgba_icon(size: u32, accent: [u8; 3]) -> Vec<u8> {
    let Some(pixmap) = render_svg_pixmap(size, accent) else {
        return vec![0; (size * size * 4) as usize];
    };

    let mut data = pixmap.take();
    // tiny-skia outputs premultiplied RGBA; convert to straight RGBA.
    for px in data.as_chunks_mut::<4>().0 {
        let a = px[3];
        if a > 0 && a < 255 {
            let alpha_f = f32::from(a) / 255.0;
            px[0] = (f32::from(px[0]) / alpha_f).round().clamp(0.0, 255.0) as u8;
            px[1] = (f32::from(px[1]) / alpha_f).round().clamp(0.0, 255.0) as u8;
            px[2] = (f32::from(px[2]) / alpha_f).round().clamp(0.0, 255.0) as u8;
        }
    }
    data
}

/// Render the tray icon in ARGB32 network byte order as required by StatusNotifierItem.
pub fn argb_icon(size: u32, accent: [u8; 3]) -> ksni::Icon {
    let mut data = rgba_icon(size, accent);
    for pixel in data.as_chunks_mut::<4>().0 {
        pixel.rotate_right(1);
    }
    ksni::Icon {
        width: size as i32,
        height: size as i32,
        data,
    }
}

/// Build the desktop window icon for `iced::window::Settings`.
pub fn window_icon() -> Option<iced::window::Icon> {
    iced::window::icon::from_rgba(rgba_icon(64, ACCENT_BLUE_RGB), 64, 64).ok()
}

fn xdg_data_home() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("XDG_DATA_HOME")
        && !dir.trim().is_empty()
    {
        return Some(PathBuf::from(dir));
    }
    std::env::var("HOME")
        .ok()
        .map(|home| PathBuf::from(home).join(".local/share"))
}

/// Install the user-local SVG/PNG icons and `.desktop` entry so Wayland/X11 DEs
/// (KDE Plasma, GNOME, Hyprland, etc.) resolve `application_id = "tuf-controls"`
/// to the exact banner logo instead of a generic Wayland placeholder.
pub fn ensure_xdg_desktop_entry() {
    let Some(data_home) = xdg_data_home() else {
        return;
    };
    let exec_cmd = std::env::current_exe()
        .ok()
        .and_then(|p| p.to_str().map(ToString::to_string))
        .unwrap_or_else(|| "tuf-controls-gui".to_string());

    if let Ok(true) = ensure_xdg_desktop_entry_in(&data_home, &exec_cmd) {
        let icon_theme_dir = data_home.join("icons/hicolor");
        let _ = Command::new("gtk-update-icon-cache")
            .args(["-f", "-t"])
            .arg(&icon_theme_dir)
            .output();
        let _ = Command::new("kbuildsycoca6").output();
    }
}

pub fn ensure_xdg_desktop_entry_in(xdg_data_home: &Path, exec_cmd: &str) -> std::io::Result<bool> {
    let svg_path = xdg_data_home.join("icons/hicolor/scalable/apps/tuf-controls.svg");
    let png_path = xdg_data_home.join("icons/hicolor/128x128/apps/tuf-controls.png");
    let desktop_path = xdg_data_home.join("applications/tuf-controls.desktop");

    let desktop_content = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=tuf-controls\n\
         Comment=Minimalistic Linux hardware control for ASUS laptops\n\
         Exec={exec_cmd}\n\
         Icon=tuf-controls\n\
         StartupWMClass=tuf-controls\n\
         Terminal=false\n\
         Categories=System;Settings;HardwareSettings;\n"
    );

    let mut changed = false;

    if let Some(parent) = svg_path.parent() {
        fs::create_dir_all(parent)?;
    }
    if fs::read_to_string(&svg_path).ok().as_deref() != Some(APP_ICON_SVG) {
        fs::write(&svg_path, APP_ICON_SVG)?;
        changed = true;
    }

    if let Some(pixmap) = render_svg_pixmap(128, ACCENT_BLUE_RGB)
        && let Ok(png_bytes) = pixmap.encode_png()
    {
        if let Some(parent) = png_path.parent() {
            fs::create_dir_all(parent)?;
        }
        if fs::read(&png_path).ok().as_deref() != Some(png_bytes.as_slice()) {
            fs::write(&png_path, png_bytes)?;
            changed = true;
        }
    }

    if let Some(parent) = desktop_path.parent() {
        fs::create_dir_all(parent)?;
    }
    if fs::read_to_string(&desktop_path).ok().as_deref() != Some(desktop_content.as_str()) {
        fs::write(&desktop_path, desktop_content)?;
        changed = true;
    }

    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgba_icon_has_expected_dimensions_and_alpha_mask() {
        let size = 32;
        let bytes = rgba_icon(size, ACCENT_BLUE_RGB);
        assert_eq!(bytes.len(), (size * size * 4) as usize);

        // Corner pixel (0, 0) is outside the rounded badge -> transparent.
        assert_eq!(bytes[3], 0);

        // Center pixel is inside the dark charcoal badge + white pivot -> opaque.
        let center_idx = (((size / 2) * size + (size / 2)) * 4) as usize;
        assert_eq!(bytes[center_idx + 3], 255);
    }

    #[test]
    fn argb_icon_rotates_rgba_to_argb_cleanly() {
        let size = 16;
        let rgba = rgba_icon(size, WARNING_AMBER_RGB);
        let argb = argb_icon(size, WARNING_AMBER_RGB);

        assert_eq!(argb.width, 16);
        assert_eq!(argb.height, 16);
        assert_eq!(argb.data.len(), rgba.len());

        let center_idx = (((size / 2) * size + (size / 2)) * 4) as usize;
        assert_eq!(argb.data[center_idx], rgba[center_idx + 3]);
        assert_eq!(argb.data[center_idx + 1], rgba[center_idx]);
        assert_eq!(argb.data[center_idx + 2], rgba[center_idx + 1]);
        assert_eq!(argb.data[center_idx + 3], rgba[center_idx + 2]);
    }

    #[test]
    fn installs_xdg_icon_and_desktop_file_in_temp_dir() {
        let dir = std::env::temp_dir().join("tuf_controls_test_xdg_install");
        let _ = fs::remove_dir_all(&dir);

        let first = ensure_xdg_desktop_entry_in(&dir, "/usr/bin/tuf-controls-gui").unwrap();
        assert!(first);

        let second = ensure_xdg_desktop_entry_in(&dir, "/usr/bin/tuf-controls-gui").unwrap();
        assert!(!second);

        let svg =
            fs::read_to_string(dir.join("icons/hicolor/scalable/apps/tuf-controls.svg")).unwrap();
        assert!(svg.contains("#1C1C1C"));

        let png = fs::read(dir.join("icons/hicolor/128x128/apps/tuf-controls.png")).unwrap();
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));

        let desktop = fs::read_to_string(dir.join("applications/tuf-controls.desktop")).unwrap();
        assert!(desktop.contains("Icon=tuf-controls"));
        assert!(desktop.contains("Exec=/usr/bin/tuf-controls-gui"));

        let _ = fs::remove_dir_all(&dir);
    }
}
