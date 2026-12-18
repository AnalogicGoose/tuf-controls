use std::f32::consts::FRAC_1_SQRT_2;

pub const GOOSE_BLUE_RGB: [u8; 3] = [78, 176, 255];
pub const GOOSE_VIOLET_RGB: [u8; 3] = [169, 162, 255];
pub const GOOSE_ROSE_RGB: [u8; 3] = [233, 163, 196];
const BG_RGB: [u8; 3] = [11, 16, 32];
const HIGHLIGHT_RGB: [u8; 3] = [248, 250, 252];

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

/// Render an anti-aliased AnalogicGoose badge icon in RGBA8 format.
pub fn rgba_icon(size: u32, accent: [u8; 3]) -> Vec<u8> {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    let aa = 2.0 / size.max(1) as f32;

    for y in 0..size {
        let ny = ((y as f32 + 0.5) / size as f32) * 2.0 - 1.0;
        for x in 0..size {
            let nx = ((x as f32 + 0.5) / size as f32) * 2.0 - 1.0;

            let d_box = sd_rounded_box(nx, ny, 0.86, 0.28);
            let box_alpha = smoothstep(aa, -aa, d_box);

            let rim_t = smoothstep(-0.11 - aa, -0.11 + aa, d_box) * box_alpha;
            let d_diamond = (nx.abs() + ny.abs() - 0.50) * FRAC_1_SQRT_2;
            let diamond_t = smoothstep(aa, -aa, d_diamond);
            let d_inner = (nx.abs() + ny.abs() - 0.22) * FRAC_1_SQRT_2;
            let inner_t = smoothstep(aa, -aa, d_inner);

            let mut rgb = lerp_rgb(BG_RGB, accent, rim_t * 0.90);
            rgb = lerp_rgb(rgb, accent, diamond_t);
            rgb = lerp_rgb(rgb, HIGHLIGHT_RGB, inner_t * 0.75);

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
    iced::window::icon::from_rgba(rgba_icon(64, GOOSE_BLUE_RGB), 64, 64).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgba_icon_has_expected_dimensions_and_alpha_mask() {
        let size = 32;
        let bytes = rgba_icon(size, GOOSE_BLUE_RGB);
        assert_eq!(bytes.len(), (size * size * 4) as usize);

        // Corner pixel (0, 0) is outside the rounded badge -> transparent.
        assert_eq!(bytes[3], 0);

        // Center pixel is inside the glowing inner diamond -> opaque and bright.
        let center_idx = (((size / 2) * size + (size / 2)) * 4) as usize;
        assert_eq!(bytes[center_idx + 3], 255);
        assert!(bytes[center_idx] > 150);
    }

    #[test]
    fn argb_icon_rotates_rgba_to_argb_cleanly() {
        let size = 16;
        let rgba = rgba_icon(size, GOOSE_VIOLET_RGB);
        let argb = argb_icon(size, GOOSE_VIOLET_RGB);

        assert_eq!(argb.width, 16);
        assert_eq!(argb.height, 16);
        assert_eq!(argb.data.len(), rgba.len());

        let center_idx = (((size / 2) * size + (size / 2)) * 4) as usize;
        assert_eq!(argb.data[center_idx], rgba[center_idx + 3]); // A
        assert_eq!(argb.data[center_idx + 1], rgba[center_idx]); // R
        assert_eq!(argb.data[center_idx + 2], rgba[center_idx + 1]); // G
        assert_eq!(argb.data[center_idx + 3], rgba[center_idx + 2]); // B
    }
}
