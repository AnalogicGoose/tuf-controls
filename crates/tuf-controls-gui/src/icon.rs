use std::f32::consts::PI;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const APP_ICON_SVG: &str = include_str!("../../../assets/tuf-controls.svg");

pub const ACCENT_BLUE_RGB: [u8; 3] = [69, 167, 245]; // #45A7F5
pub const WARNING_AMBER_RGB: [u8; 3] = [230, 169, 77]; // #E6A94D
pub const ERROR_RED_RGB: [u8; 3] = [229, 107, 111]; // #E56B6F
const BG_RGB: [u8; 3] = [30, 30, 30]; // #1E1E1E
const BORDER_RGB: [u8; 3] = [58, 58, 58]; // #3A3A3A
const TRACK_RGB: [u8; 3] = [53, 53, 53]; // #353535
const HIGHLIGHT_RGB: [u8; 3] = [240, 240, 240]; // #F0F0F0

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

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t).round() as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t).round() as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t).round() as u8,
    ]
}

fn sd_rounded_box(x: f32, y: f32, half_extent: f32, radius: f32) -> f32 {
    let qx = x.abs() - (half_extent - radius);
    let qy = y.abs() - (half_extent - radius);
    let out_dist = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let in_dist = qx.max(qy).min(0.0);
    out_dist + in_dist - radius
}

fn sd_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let h = ((pax * bax + pay * bay) / (bax * bax + bay * bay)).clamp(0.0, 1.0);
    ((pax - bax * h).powi(2) + (pay - bay * h).powi(2)).sqrt()
}

/// Render an anti-aliased dark charcoal gauge badge icon in RGBA8 format
/// matching `assets/tuf-controls.svg`.
pub fn rgba_icon(size: u32, accent: [u8; 3]) -> Vec<u8> {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    let aa = 2.2 / size.max(1) as f32;

    for y in 0..size {
        let ny = ((y as f32 + 0.5) / size as f32) * 2.0 - 1.0;
        for x in 0..size {
            let nx = ((x as f32 + 0.5) / size as f32) * 2.0 - 1.0;

            let d_box = sd_rounded_box(nx, ny, 0.875, 0.32);
            let box_alpha = smoothstep(aa, -aa, d_box);
            let border_t = smoothstep(-0.07 - aa, -0.07 + aa, d_box) * box_alpha;

            // Gauge ring centered slightly below middle (0.0, 0.06) matching SVG (64, 68)
            let gx = nx;
            let gy = ny - 0.06;
            let r = (gx * gx + gy * gy).sqrt();
            let d_ring = (r - 0.52).abs() - 0.085;
            let angle = gy.atan2(gx); // -PI..PI; bottom gap is between 0.25*PI and 0.75*PI
            let in_arc = !(angle > 0.24 * PI && angle < 0.76 * PI);
            let ring_t = if in_arc {
                smoothstep(aa, -aa, d_ring)
            } else {
                0.0
            };

            // Active blue portion covers left-to-upper-right (from 0.76*PI around top to -0.18*PI)
            let in_active_arc = angle <= -0.18 * PI || angle >= 0.76 * PI;

            // Needle from (0.0, 0.06) to (0.37, -0.31)
            let d_needle = sd_segment(nx, ny, 0.0, 0.06, 0.37, -0.31) - 0.055;
            let needle_t = smoothstep(aa, -aa, d_needle);

            // Center pivot circle
            let d_pivot = (gx * gx + gy * gy).sqrt() - 0.12;
            let pivot_t = smoothstep(aa, -aa, d_pivot);

            let mut rgb = lerp_rgb(BG_RGB, BORDER_RGB, border_t);
            let arc_color = if in_active_arc { accent } else { TRACK_RGB };
            rgb = lerp_rgb(rgb, arc_color, ring_t);
            rgb = lerp_rgb(rgb, HIGHLIGHT_RGB, needle_t.max(pivot_t));

            let alpha = (box_alpha * 255.0).round() as u8;
            data.extend_from_slice(&[rgb[0], rgb[1], rgb[2], alpha]);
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

/// Install the user-local SVG icon and `.desktop` entry so Wayland/X11 DEs
/// (KDE Plasma, GNOME, Hyprland, etc.) resolve `application_id = "tuf-controls"`
/// to the real app icon instead of a generic Wayland placeholder.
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
    let icon_path = xdg_data_home.join("icons/hicolor/scalable/apps/tuf-controls.svg");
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

    if let Some(parent) = icon_path.parent() {
        fs::create_dir_all(parent)?;
    }
    if fs::read_to_string(&icon_path).ok().as_deref() != Some(APP_ICON_SVG) {
        fs::write(&icon_path, APP_ICON_SVG)?;
        changed = true;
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

        // Center pixel is inside the white gauge pivot -> opaque and bright.
        let center_idx = (((size / 2) * size + (size / 2)) * 4) as usize;
        assert_eq!(bytes[center_idx + 3], 255);
        assert!(bytes[center_idx] > 180);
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
        assert!(svg.contains("<svg"));

        let desktop = fs::read_to_string(dir.join("applications/tuf-controls.desktop")).unwrap();
        assert!(desktop.contains("Icon=tuf-controls"));
        assert!(desktop.contains("Exec=/usr/bin/tuf-controls-gui"));

        let _ = fs::remove_dir_all(&dir);
    }
}
