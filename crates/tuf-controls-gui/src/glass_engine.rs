use std::collections::{HashMap, VecDeque};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::fs;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;

use iced::widget::image::Handle;
use libloading::Library;
use spark_glass::glam::vec2;
use spark_glass::glow::{self, HasContext};
use spark_glass::{
    CLEAR_TINT_FACTOR, GlGlassRenderer, GlassInteraction, GlassPreset, GlassQuality, GlassScene,
    toward_tinted,
};

use crate::settings::{GlassBackdropStyle, GlassPresetChoice};

pub const DRM_DIR: &str = "/sys/class/drm";
pub const EGL_VENDOR_DIRS: &[&str] = &["/usr/share/glvnd/egl_vendor.d", "/etc/glvnd/egl_vendor.d"];

/// Padding around each surface when sampling the backdrop so SparkGlass's IOR 1.5
/// bezel refraction bends real neighboring backdrop content instead of a clamped edge.
pub const LIQUID_MARGIN: u32 = 16;

/// Outer pad baked into each cached surface image to hold the soft drop shadow and
/// SparkGlass's half-pixel outline (clipped cleanly by `iced_tiny_skia` without using
/// its unclipped, slow per-frame `Quad::shadow` path).
pub const SHADOW_PAD_PX: u32 = 8;

/// Extra outer margin kept around the rounded shape so SparkGlass's half-pixel outline shows.
pub const LIQUID_RIM_PX: u32 = 1;

const MAX_SURFACE_CACHE_ENTRIES: usize = 128;
const MAX_BACKDROP_CACHE_ENTRIES: usize = 8;

/// Pin libglvnd to the Mesa EGL ICD on hybrid Intel/AMD + NVIDIA systems BEFORE any threads
/// spawn or any library loads `libEGL.so.1`, so initializing SparkGlass never wakes a
/// sleeping NVIDIA dGPU.
pub fn pin_mesa_egl_if_hybrid() {
    if std::env::var_os("__EGL_VENDOR_LIBRARY_FILENAMES").is_some() {
        return;
    }
    if !detect_hybrid_nvidia_in(Path::new(DRM_DIR)) {
        return;
    }
    let dirs: Vec<&Path> = EGL_VENDOR_DIRS.iter().map(Path::new).collect();
    if let Some(mesa_json) = find_mesa_egl_vendor_json_in(&dirs) {
        // SAFETY: Called at the very start of `tuf_controls_gui::run()` before Tokio or
        // iced spawn any background threads.
        unsafe {
            std::env::set_var("__EGL_VENDOR_LIBRARY_FILENAMES", mesa_json);
        }
    }
}

/// Returns true when both an NVIDIA GPU (`0x10de`) and at least one non-NVIDIA GPU
/// (e.g. Intel `0x8086` or AMD `0x1002`) are present under `drm_dir/renderD*/device/vendor`.
pub fn detect_hybrid_nvidia_in(drm_dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(drm_dir) else {
        return false;
    };
    let mut has_nvidia = false;
    let mut has_other = false;

    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if !name_str.starts_with("renderD") {
            continue;
        }
        let vendor_path = entry.path().join("device/vendor");
        let Ok(raw) = fs::read_to_string(vendor_path) else {
            continue;
        };
        let vendor = raw.trim().to_ascii_lowercase();
        if vendor == "0x10de" {
            has_nvidia = true;
        } else if !vendor.is_empty() {
            has_other = true;
        }
    }

    has_nvidia && has_other
}

/// Returns true when `render_node_path` (e.g. `/dev/dri/renderD128`) maps to a DRM device
/// under `drm_dir` whose PCI vendor ID is non-empty and not NVIDIA (`0x10de`).
pub fn is_non_nvidia_render_node(render_node_path: &str, drm_dir: &Path) -> bool {
    let Some(name) = Path::new(render_node_path)
        .file_name()
        .and_then(|n| n.to_str())
    else {
        return false;
    };
    let vendor_path = drm_dir.join(name).join("device/vendor");
    let Ok(raw) = fs::read_to_string(vendor_path) else {
        return false;
    };
    let vendor = raw.trim().to_ascii_lowercase();
    !vendor.is_empty() && vendor != "0x10de"
}

/// Finds the Mesa EGL vendor JSON file across `dirs` (e.g. `/usr/share/glvnd/egl_vendor.d/50_mesa.json`).
pub fn find_mesa_egl_vendor_json_in(dirs: &[&Path]) -> Option<PathBuf> {
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|ext| ext == "json"))
            .collect();
        paths.sort();

        for path in paths {
            let file_matches = path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.to_ascii_lowercase().contains("mesa"));
            let content_matches = fs::read_to_string(&path)
                .ok()
                .is_some_and(|c| c.to_ascii_lowercase().contains("mesa"));
            if file_matches || content_matches {
                return Some(path);
            }
        }
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GlassBackendStatus {
    Idle,
    SparkGlassGpu(String),
    CpuFallback(String),
}

impl GlassBackendStatus {
    pub fn label(&self) -> String {
        match self {
            Self::Idle => "Standby (initializes in Liquid Glass mode)".to_string(),
            Self::SparkGlassGpu(renderer) => format!("SparkGlass GPU · {renderer}"),
            Self::CpuFallback(reason) => format!("Frosted CPU Fallback · {reason}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GlassRenderParams {
    pub backdrop: GlassBackdropStyle,
    pub dark_mode: bool,
    pub tint_pct: u8,
    pub optical_refraction: bool,
    pub reduced_transparency: bool,
    pub rgb_accent: [u8; 3],
}

impl GlassRenderParams {
    pub fn tint_f32(self) -> f32 {
        (f32::from(self.tint_pct) / 100.0).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct BackdropCacheKey {
    style: GlassBackdropStyle,
    dark_mode: bool,
    rgb_accent: [u8; 3],
    width: u32,
    height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct SurfaceCacheKey {
    params: GlassRenderParams,
    preset: u8,
    interaction: u8,
    win_w: u32,
    win_h: u32,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    max_radius_tenths: u16,
}

struct GlassCache {
    backdrops: HashMap<BackdropCacheKey, (Handle, Arc<Vec<u8>>)>,
    backdrop_order: VecDeque<BackdropCacheKey>,
    surfaces: HashMap<SurfaceCacheKey, Handle>,
    surface_order: VecDeque<SurfaceCacheKey>,
}

impl GlassCache {
    fn new() -> Self {
        Self {
            backdrops: HashMap::new(),
            backdrop_order: VecDeque::new(),
            surfaces: HashMap::new(),
            surface_order: VecDeque::new(),
        }
    }

    fn get_backdrop(&self, key: &BackdropCacheKey) -> Option<(Handle, Arc<Vec<u8>>)> {
        self.backdrops.get(key).cloned()
    }

    fn insert_backdrop(&mut self, key: BackdropCacheKey, value: (Handle, Arc<Vec<u8>>)) {
        if self.backdrops.contains_key(&key) {
            return;
        }
        if self.backdrop_order.len() >= MAX_BACKDROP_CACHE_ENTRIES
            && let Some(old) = self.backdrop_order.pop_front()
        {
            self.backdrops.remove(&old);
        }
        self.backdrop_order.push_back(key);
        self.backdrops.insert(key, value);
    }

    fn get_surface(&self, key: &SurfaceCacheKey) -> Option<Handle> {
        self.surfaces.get(key).cloned()
    }

    fn insert_surface(&mut self, key: SurfaceCacheKey, handle: Handle) {
        if self.surfaces.contains_key(&key) {
            return;
        }
        if self.surface_order.len() >= MAX_SURFACE_CACHE_ENTRIES
            && let Some(old) = self.surface_order.pop_front()
        {
            self.surfaces.remove(&old);
        }
        self.surface_order.push_back(key);
        self.surfaces.insert(key, handle);
    }
}

struct GlRenderRequest {
    backdrop_rgba: Vec<u8>,
    slice_w: u32,
    slice_h: u32,
    surface_w: u32,
    surface_h: u32,
    preset: GlassPreset,
    max_radius: Option<f32>,
    dark_mode: bool,
    tint: f32,
    interaction: GlassInteraction,
    reduced_transparency: bool,
    reply: mpsc::SyncSender<Result<Vec<u8>, String>>,
}

struct GlWorker {
    tx: Option<mpsc::Sender<GlRenderRequest>>,
    join: Option<thread::JoinHandle<()>>,
}

impl Drop for GlWorker {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

enum WorkerState {
    Untried,
    Ready(GlWorker),
    Failed,
}

pub struct GlassEngine {
    cache: Mutex<GlassCache>,
    worker: Mutex<WorkerState>,
    status: Mutex<GlassBackendStatus>,
}

impl Default for GlassEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl GlassEngine {
    pub fn new() -> Self {
        Self {
            cache: Mutex::new(GlassCache::new()),
            worker: Mutex::new(WorkerState::Untried),
            status: Mutex::new(GlassBackendStatus::Idle),
        }
    }

    pub fn backend_status(&self) -> GlassBackendStatus {
        self.status
            .lock()
            .map(|s| s.clone())
            .unwrap_or(GlassBackendStatus::Idle)
    }

    pub fn backend_status_label(&self) -> String {
        self.backend_status().label()
    }

    pub fn get_or_render_backdrop(
        &self,
        style: GlassBackdropStyle,
        dark_mode: bool,
        rgb_accent: [u8; 3],
        width: u32,
        height: u32,
    ) -> Handle {
        self.get_or_render_backdrop_pixels(style, dark_mode, rgb_accent, width, height)
            .0
    }

    fn get_or_render_backdrop_pixels(
        &self,
        style: GlassBackdropStyle,
        dark_mode: bool,
        rgb_accent: [u8; 3],
        width: u32,
        height: u32,
    ) -> (Handle, Arc<Vec<u8>>) {
        let w = width.max(1);
        let h = height.max(1);
        let key = BackdropCacheKey {
            style,
            dark_mode,
            rgb_accent,
            width: w,
            height: h,
        };

        if let Ok(cache) = self.cache.lock()
            && let Some(entry) = cache.get_backdrop(&key)
        {
            return entry;
        }

        let pixels = render_backdrop_region(style, dark_mode, rgb_accent, w, h, 0, 0, w, h);
        let handle = Handle::from_rgba(w, h, pixels.clone());
        let cached = (handle, Arc::new(pixels));

        if let Ok(mut cache) = self.cache.lock() {
            cache.insert_backdrop(key, cached.clone());
        }
        cached
    }

    #[allow(clippy::too_many_arguments)]
    pub fn get_or_render_surface(
        &self,
        params: GlassRenderParams,
        preset: GlassPreset,
        max_radius: Option<f32>,
        interaction: GlassInteraction,
        win_w: u32,
        win_h: u32,
        rect_x: i32,
        rect_y: i32,
        rect_w: u32,
        rect_h: u32,
    ) -> (Handle, u32) {
        let win_w = win_w.max(1);
        let win_h = win_h.max(1);
        let rect_w = rect_w.max(2);
        let rect_h = rect_h.max(2);
        let preset_id = GlassPresetChoice::from_spark_preset(preset) as u8;
        let interaction_id = interaction_index(interaction);
        let max_radius_tenths = max_radius.map_or(u16::MAX, |r| (r.max(0.0) * 10.0).round() as u16);

        let key = SurfaceCacheKey {
            params,
            preset: preset_id,
            interaction: interaction_id,
            win_w,
            win_h,
            x: rect_x,
            y: rect_y,
            w: rect_w,
            h: rect_h,
            max_radius_tenths,
        };

        if let Ok(cache) = self.cache.lock()
            && let Some(handle) = cache.get_surface(&key)
        {
            return (handle, SHADOW_PAD_PX);
        }

        let out_w = rect_w + SHADOW_PAD_PX * 2;
        let out_h = rect_h + SHADOW_PAD_PX * 2;
        let slice_w = rect_w + LIQUID_MARGIN * 2;
        let slice_h = rect_h + LIQUID_MARGIN * 2;
        let origin_x = rect_x - LIQUID_MARGIN as i32;
        let origin_y = rect_y - LIQUID_MARGIN as i32;

        // Slice directly from the cached full-window backdrop RGBA buffer (<0.05ms) instead
        // of recomputing sin/cos/exp/sqrt per pixel for every card.
        let (_, full_backdrop) = self.get_or_render_backdrop_pixels(
            params.backdrop,
            params.dark_mode,
            params.rgb_accent,
            win_w,
            win_h,
        );
        let backdrop_rgba = slice_from_cached_backdrop(
            &full_backdrop,
            win_w,
            win_h,
            origin_x,
            origin_y,
            slice_w,
            slice_h,
        );

        let rendered = if params.optical_refraction && !params.reduced_transparency {
            self.render_via_gl(
                &backdrop_rgba,
                slice_w,
                slice_h,
                rect_w,
                rect_h,
                preset,
                max_radius,
                params.dark_mode,
                params.tint_f32(),
                interaction,
                params.reduced_transparency,
            )
            .unwrap_or_else(|| {
                render_surface_cpu(
                    &backdrop_rgba,
                    slice_w,
                    slice_h,
                    rect_w,
                    rect_h,
                    preset,
                    max_radius,
                    params.dark_mode,
                    params.tint_f32(),
                    params.reduced_transparency,
                )
            })
        } else {
            if !params.optical_refraction
                && let Ok(mut status) = self.status.lock()
                && matches!(*status, GlassBackendStatus::Idle)
            {
                *status = GlassBackendStatus::CpuFallback("Refraction disabled".to_string());
            }
            render_surface_cpu(
                &backdrop_rgba,
                slice_w,
                slice_h,
                rect_w,
                rect_h,
                preset,
                max_radius,
                params.dark_mode,
                params.tint_f32(),
                params.reduced_transparency,
            )
        };

        let handle = Handle::from_rgba(out_w, out_h, rendered);
        if let Ok(mut cache) = self.cache.lock() {
            cache.insert_surface(key, handle.clone());
        }
        (handle, SHADOW_PAD_PX)
    }

    #[allow(clippy::too_many_arguments)]
    fn render_via_gl(
        &self,
        backdrop_rgba: &[u8],
        slice_w: u32,
        slice_h: u32,
        surface_w: u32,
        surface_h: u32,
        preset: GlassPreset,
        max_radius: Option<f32>,
        dark_mode: bool,
        tint: f32,
        interaction: GlassInteraction,
        reduced_transparency: bool,
    ) -> Option<Vec<u8>> {
        let tx = {
            let mut state = self.worker.lock().ok()?;
            match &*state {
                WorkerState::Ready(w) => w.tx.clone()?,
                WorkerState::Failed => return None,
                WorkerState::Untried => match spawn_gl_worker() {
                    Ok((worker, renderer_name)) => {
                        let tx = worker.tx.clone()?;
                        *state = WorkerState::Ready(worker);
                        if let Ok(mut status) = self.status.lock() {
                            *status = GlassBackendStatus::SparkGlassGpu(renderer_name);
                        }
                        tx
                    }
                    Err(reason) => {
                        *state = WorkerState::Failed;
                        if let Ok(mut status) = self.status.lock() {
                            *status = GlassBackendStatus::CpuFallback(reason);
                        }
                        return None;
                    }
                },
            }
        };

        let (reply_tx, reply_rx) = mpsc::sync_channel(1);
        let req = GlRenderRequest {
            backdrop_rgba: backdrop_rgba.to_vec(),
            slice_w,
            slice_h,
            surface_w,
            surface_h,
            preset,
            max_radius,
            dark_mode,
            tint,
            interaction,
            reduced_transparency,
            reply: reply_tx,
        };
        if tx.send(req).is_err() {
            return None;
        }
        match reply_rx.recv().ok()? {
            Ok(pixels) => Some(pixels),
            Err(err) => {
                if let Ok(mut status) = self.status.lock() {
                    *status = GlassBackendStatus::CpuFallback(err);
                }
                None
            }
        }
    }
}

pub fn effective_corner_radius(preset: GlassPreset, height: f32, max_radius: Option<f32>) -> f32 {
    let base = preset.corner_radius(height, 1.0);
    match max_radius {
        Some(cap) => base.min(cap.max(0.0)),
        None => base,
    }
}

pub fn slice_from_cached_backdrop(
    full_rgba: &[u8],
    win_w: u32,
    win_h: u32,
    origin_x: i32,
    origin_y: i32,
    slice_w: u32,
    slice_h: u32,
) -> Vec<u8> {
    let mut out = vec![0u8; (slice_w * slice_h * 4) as usize];
    let max_x = win_w.saturating_sub(1) as i32;
    let max_y = win_h.saturating_sub(1) as i32;

    for sy in 0..slice_h {
        let wy = (origin_y + sy as i32).clamp(0, max_y) as usize;
        let src_row = wy * win_w as usize * 4;
        let dst_row = sy as usize * slice_w as usize * 4;

        // Fast path when the whole row lies inside the window.
        if origin_x >= 0 && origin_x + slice_w as i32 <= win_w as i32 {
            let sx = origin_x as usize * 4;
            let len = slice_w as usize * 4;
            out[dst_row..dst_row + len]
                .copy_from_slice(&full_rgba[src_row + sx..src_row + sx + len]);
        } else {
            for sx in 0..slice_w {
                let wx = (origin_x + sx as i32).clamp(0, max_x) as usize;
                let s_idx = src_row + wx * 4;
                let d_idx = dst_row + sx as usize * 4;
                out[d_idx..d_idx + 4].copy_from_slice(&full_rgba[s_idx..s_idx + 4]);
            }
        }
    }

    out
}

fn interaction_index(interaction: GlassInteraction) -> u8 {
    match interaction {
        GlassInteraction::Idle => 0,
        GlassInteraction::Hovered => 1,
        GlassInteraction::Selected => 2,
        GlassInteraction::Pressed => 3,
        GlassInteraction::Dragged => 4,
    }
}

// ---------------------------------------------------------------------------
// Procedural backdrop renderer (inspired by GoosicReborn's appearance scene)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn render_backdrop_region(
    style: GlassBackdropStyle,
    dark_mode: bool,
    rgb_accent: [u8; 3],
    win_w: u32,
    win_h: u32,
    origin_x: i32,
    origin_y: i32,
    slice_w: u32,
    slice_h: u32,
) -> Vec<u8> {
    let mut out = vec![0u8; (slice_w * slice_h * 4) as usize];
    let wf = win_w.max(1) as f32;
    let hf = win_h.max(1) as f32;
    let accent = [
        f32::from(rgb_accent[0]) / 255.0,
        f32::from(rgb_accent[1]) / 255.0,
        f32::from(rgb_accent[2]) / 255.0,
    ];

    for sy in 0..slice_h {
        let wy = (origin_y + sy as i32).clamp(0, win_h.saturating_sub(1) as i32) as f32;
        let v = wy / hf;
        for sx in 0..slice_w {
            let wx = (origin_x + sx as i32).clamp(0, win_w.saturating_sub(1) as i32) as f32;
            let u = wx / wf;

            let [r, g, b] = match style {
                GlassBackdropStyle::AuroraHills => sample_aurora_hills(u, v, dark_mode),
                GlassBackdropStyle::MidnightMesh => sample_midnight_mesh(u, v, dark_mode),
                GlassBackdropStyle::KeyboardRgbAura => sample_rgb_aura(u, v, dark_mode, accent),
                GlassBackdropStyle::SlateMinimal => sample_slate_minimal(u, v, dark_mode),
            };

            let idx = ((sy * slice_w + sx) * 4) as usize;
            out[idx] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
            out[idx + 1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
            out[idx + 2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
            out[idx + 3] = 255;
        }
    }

    out
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        lerp(a[0], b[0], t),
        lerp(a[1], b[1], t),
        lerp(a[2], b[2], t),
    ]
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn sample_aurora_hills(u: f32, v: f32, dark_mode: bool) -> [f32; 3] {
    let (sky_top, sky_horizon, sun_color, aurora_a, aurora_b, hill_far, hill_near) = if dark_mode {
        (
            [0.06, 0.11, 0.24],
            [0.14, 0.29, 0.46],
            [0.98, 0.84, 0.56],
            [0.16, 0.72, 0.68],
            [0.36, 0.48, 0.92],
            [0.08, 0.18, 0.22],
            [0.05, 0.10, 0.15],
        )
    } else {
        (
            [0.34, 0.58, 0.88],
            [0.82, 0.91, 0.98],
            [1.00, 0.96, 0.82],
            [0.42, 0.84, 0.78],
            [0.58, 0.68, 0.96],
            [0.32, 0.52, 0.34],
            [0.19, 0.38, 0.24],
        )
    };

    let mut col = lerp3(sky_top, sky_horizon, (v / 0.64).clamp(0.0, 1.0));

    // Soft aurora ribbon sweeping diagonally across the sky for vivid refraction.
    let ribbon_y = 0.24 + 0.11 * (u * std::f32::consts::PI * 1.6 + 0.4).sin();
    let ribbon = (-(v - ribbon_y).powi(2) / 0.018).exp();
    let ribbon_col = lerp3(aurora_a, aurora_b, u);
    let ribbon_strength = if dark_mode { 0.48 } else { 0.22 };
    col = lerp3(col, ribbon_col, ribbon * ribbon_strength);

    // Warm glowing orb/sun near the upper right.
    let dx = (u - 0.80) * 0.85;
    let dy = v - 0.18;
    let dist = (dx * dx + dy * dy).sqrt();
    let halo = (-dist * dist / 0.025).exp() * if dark_mode { 0.36 } else { 0.42 };
    let disc = (1.0 - smoothstep(0.048, 0.064, dist)) * if dark_mode { 0.65 } else { 0.90 };
    col = lerp3(col, sun_color, (halo + disc).clamp(0.0, 1.0));

    // Soft drifting cloud bands.
    for (cx, cy, rx, ry, alpha) in [
        (0.22, 0.30, 0.16, 0.045, if dark_mode { 0.12 } else { 0.48 }),
        (0.56, 0.24, 0.19, 0.050, if dark_mode { 0.10 } else { 0.42 }),
    ] {
        let qx = (u - cx) / rx;
        let qy = (v - cy) / ry;
        let cloud = (1.0 - smoothstep(0.45, 1.0, (qx * qx + qy * qy).sqrt())) * alpha;
        col = lerp3(col, [0.95, 0.97, 1.0], cloud);
    }

    // Two smooth layered hill ranges.
    let far_y = 0.57
        + 0.06 * (u * std::f32::consts::PI * 2.1 + 0.5).sin()
        + 0.025 * (u * std::f32::consts::PI * 4.2).cos();
    let far_mask = smoothstep(far_y - 0.008, far_y + 0.008, v);
    col = lerp3(col, hill_far, far_mask);

    let near_y = 0.70
        + 0.065 * (u * std::f32::consts::PI * 1.8 - 0.7).sin()
        + 0.02 * (u * std::f32::consts::PI * 3.7 + 1.2).cos();
    let near_mask = smoothstep(near_y - 0.008, near_y + 0.008, v);
    let near_grad = lerp3(
        hill_near,
        [0.03, 0.06, 0.10],
        ((v - 0.70) / 0.30).clamp(0.0, 1.0),
    );
    col = lerp3(
        col,
        if dark_mode { near_grad } else { hill_near },
        near_mask,
    );

    // Subtle cool diagonal sweep along the bottom for glass edge sparkle.
    let glow_y = 0.88 - 0.10 * u;
    let bottom_glow = (-(v - glow_y).powi(2) / 0.020).exp() * if dark_mode { 0.18 } else { 0.14 };
    col = lerp3(col, [0.35, 0.72, 0.96], bottom_glow);

    col
}

fn sample_midnight_mesh(u: f32, v: f32, dark_mode: bool) -> [f32; 3] {
    let base = if dark_mode {
        lerp3([0.05, 0.06, 0.11], [0.09, 0.11, 0.19], v)
    } else {
        lerp3([0.85, 0.89, 0.96], [0.76, 0.83, 0.93], v)
    };

    let orbs: [([f32; 2], f32, [f32; 3], f32); 3] = if dark_mode {
        [
            ([0.18, 0.22], 0.14, [0.16, 0.44, 0.86], 0.58),
            ([0.82, 0.38], 0.18, [0.42, 0.24, 0.78], 0.50),
            ([0.45, 0.84], 0.16, [0.08, 0.60, 0.72], 0.46),
        ]
    } else {
        [
            ([0.18, 0.22], 0.16, [0.42, 0.70, 0.98], 0.50),
            ([0.82, 0.38], 0.18, [0.68, 0.56, 0.96], 0.42),
            ([0.45, 0.84], 0.18, [0.38, 0.82, 0.88], 0.44),
        ]
    };

    let mut col = base;
    for ([ox, oy], sigma2, c, weight) in orbs {
        let d2 = (u - ox).powi(2) + (v - oy).powi(2);
        let w = (-d2 / sigma2).exp() * weight;
        col = lerp3(col, c, w);
    }
    col
}

fn sample_rgb_aura(u: f32, v: f32, dark_mode: bool, accent: [f32; 3]) -> [f32; 3] {
    let base = if dark_mode {
        lerp3([0.05, 0.06, 0.09], [0.08, 0.09, 0.13], v)
    } else {
        lerp3([0.90, 0.91, 0.95], [0.82, 0.84, 0.90], v)
    };
    let complement = [
        (accent[2] * 0.85 + 0.15).min(1.0),
        (accent[0] * 0.5 + accent[1] * 0.5).min(1.0),
        (accent[1] * 0.8 + 0.2).min(1.0),
    ];

    let d1 = (u - 0.28).powi(2) + (v - 0.26).powi(2);
    let d2 = (u - 0.76).powi(2) + (v - 0.68).powi(2);
    let w1 = (-d1 / 0.18).exp() * if dark_mode { 0.58 } else { 0.34 };
    let w2 = (-d2 / 0.20).exp() * if dark_mode { 0.42 } else { 0.26 };

    let col = lerp3(base, accent, w1);
    lerp3(col, complement, w2)
}

fn sample_slate_minimal(u: f32, v: f32, dark_mode: bool) -> [f32; 3] {
    if dark_mode {
        let diag = (u * 0.45 + v * 0.55).clamp(0.0, 1.0);
        let mut col = lerp3([0.09, 0.10, 0.12], [0.16, 0.18, 0.22], diag);
        let sheen = (-(u - 0.78).powi(2) / 0.22 - (v - 0.18).powi(2) / 0.18).exp() * 0.16;
        col = lerp3(col, [0.42, 0.56, 0.74], sheen);
        col
    } else {
        let diag = (u * 0.45 + v * 0.55).clamp(0.0, 1.0);
        let mut col = lerp3([0.92, 0.93, 0.95], [0.81, 0.84, 0.88], diag);
        let sheen = (-(u - 0.78).powi(2) / 0.22 - (v - 0.18).powi(2) / 0.18).exp() * 0.22;
        col = lerp3(col, [0.58, 0.74, 0.94], sheen);
        col
    }
}

// ---------------------------------------------------------------------------
// Rounded-rect alpha mask (shared by GL and CPU paths for clean edges)
// ---------------------------------------------------------------------------

fn rounded_rect_sdf(px: f32, py: f32, half_w: f32, half_h: f32, radius: f32) -> f32 {
    let r = radius.min(half_w).min(half_h).max(0.0);
    let qx = px.abs() - half_w + r;
    let qy = py.abs() - half_h + r;
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    outside + inside - r
}

#[allow(clippy::too_many_arguments)]
fn apply_rounded_mask_and_shadow(
    rgba: &mut [u8],
    out_w: u32,
    out_h: u32,
    shape_w: u32,
    shape_h: u32,
    radius: f32,
    shadow_strength: f32,
    dark_mode: bool,
) {
    let cx = out_w as f32 * 0.5;
    let cy = out_h as f32 * 0.5;
    let half_w = shape_w as f32 * 0.5;
    let half_h = shape_h as f32 * 0.5;
    let rim_half_w = half_w + LIQUID_RIM_PX as f32;
    let rim_half_h = half_h + LIQUID_RIM_PX as f32;
    let rim_r = if radius > 0.0 {
        radius + LIQUID_RIM_PX as f32
    } else {
        0.0
    };
    let peak_shadow = if dark_mode { 0.30 } else { 0.16 } * shadow_strength.clamp(0.0, 1.0);
    let shadow_spread = SHADOW_PAD_PX as f32;
    let shadow_dy = 3.0;

    let inner_w = (half_w - rim_r - 1.5).max(0.0);
    let inner_h = (half_h - rim_r - 1.5).max(0.0);
    let safe_w = (half_w - 1.5).max(0.0);
    let safe_h = (half_h - 1.5).max(0.0);

    for y in 0..out_h {
        let py = y as f32 + 0.5 - cy;
        let ay = py.abs();
        for x in 0..out_w {
            let px = x as f32 + 0.5 - cx;
            let ax = px.abs();
            let idx = ((y * out_w + x) * 4) as usize;

            // Fast interior skip: avoid SDF sqrt() for ~90% of pixels.
            if (ax <= inner_w && ay <= safe_h) || (ay <= inner_h && ax <= safe_w) {
                rgba[idx + 3] = 255;
                continue;
            }

            let rim_sd = rounded_rect_sdf(px, py, rim_half_w, rim_half_h, rim_r);
            let coverage = (0.5 - rim_sd).clamp(0.0, 1.0);

            let shadow_a = if peak_shadow > 0.0 && coverage < 1.0 {
                let s_sd = rounded_rect_sdf(px, py - shadow_dy, half_w, half_h, radius).max(0.0);
                let t = (1.0 - s_sd / shadow_spread).clamp(0.0, 1.0);
                peak_shadow * t * t * t
            } else {
                0.0
            };

            if coverage >= 1.0 {
                rgba[idx + 3] = 255;
            } else if coverage <= 0.0 {
                rgba[idx] = 0;
                rgba[idx + 1] = 0;
                rgba[idx + 2] = 0;
                rgba[idx + 3] = (shadow_a * 255.0).round().clamp(0.0, 255.0) as u8;
            } else {
                // Straight-alpha composite of shape over baked black drop shadow.
                let out_a = coverage + shadow_a * (1.0 - coverage);
                if out_a > 0.001 {
                    let scale = coverage / out_a;
                    rgba[idx] = (f32::from(rgba[idx]) * scale).round().clamp(0.0, 255.0) as u8;
                    rgba[idx + 1] =
                        (f32::from(rgba[idx + 1]) * scale).round().clamp(0.0, 255.0) as u8;
                    rgba[idx + 2] =
                        (f32::from(rgba[idx + 2]) * scale).round().clamp(0.0, 255.0) as u8;
                }
                rgba[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// CPU frosted glass fallback (mirrors GoosicReborn's GSK frosted fallback)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn render_surface_cpu(
    backdrop_rgba: &[u8],
    slice_w: u32,
    slice_h: u32,
    rect_w: u32,
    rect_h: u32,
    preset: GlassPreset,
    max_radius: Option<f32>,
    dark_mode: bool,
    tint: f32,
    reduced_transparency: bool,
) -> Vec<u8> {
    let out_w = rect_w + SHADOW_PAD_PX * 2;
    let out_h = rect_h + SHADOW_PAD_PX * 2;
    let mut blurred = if reduced_transparency {
        backdrop_rgba.to_vec()
    } else {
        let radius = (toward_tinted(tint, 0.5, 1.0) * 10.0).round() as usize;
        separable_box_blur(backdrop_rgba, slice_w as usize, slice_h as usize, radius)
    };

    let dark_tint = preset.uses_dark_tint(dark_mode);
    let tint_factor = toward_tinted(tint, CLEAR_TINT_FACTOR, 1.0);
    let base_veil_alpha = if matches!(preset, GlassPreset::ClearCapsule | GlassPreset::ClearCircle)
    {
        0.10
    } else if dark_tint {
        0.54
    } else {
        0.62
    };
    let veil_alpha = (base_veil_alpha * tint_factor).clamp(0.0, 0.92);
    let veil_rgb = if dark_tint {
        [0.11, 0.11, 0.13]
    } else {
        [0.98, 0.98, 0.99]
    };

    let offset = (LIQUID_MARGIN - SHADOW_PAD_PX) as usize;
    let mut out = vec![0u8; (out_w * out_h * 4) as usize];
    let radius = effective_corner_radius(preset, rect_h as f32, max_radius);
    let half_w = rect_w as f32 * 0.5;
    let half_h = rect_h as f32 * 0.5;
    let cx = out_w as f32 * 0.5;
    let cy = out_h as f32 * 0.5;

    for y in 0..out_h {
        let sy = offset + y as usize;
        let py = y as f32 + 0.5 - cy;
        let local_y = y.saturating_sub(SHADOW_PAD_PX);
        let top_sheen = (1.0 - (local_y as f32 / (rect_h.min(48) as f32)).clamp(0.0, 1.0))
            * if dark_tint { 0.09 } else { 0.30 };

        for x in 0..out_w {
            let sx = offset + x as usize;
            let src_idx = (sy * slice_w as usize + sx) * 4;
            let mut r = f32::from(blurred[src_idx]) / 255.0;
            let mut g = f32::from(blurred[src_idx + 1]) / 255.0;
            let mut b = f32::from(blurred[src_idx + 2]) / 255.0;

            if reduced_transparency {
                r = veil_rgb[0];
                g = veil_rgb[1];
                b = veil_rgb[2];
            } else {
                r = lerp(r, veil_rgb[0], veil_alpha);
                g = lerp(g, veil_rgb[1], veil_alpha);
                b = lerp(b, veil_rgb[2], veil_alpha);
            }

            // Soft top specular sheen.
            r = (r + top_sheen).min(1.0);
            g = (g + top_sheen).min(1.0);
            b = (b + top_sheen).min(1.0);

            // Subtle 1px rim highlight.
            let px = x as f32 + 0.5 - cx;
            let sd = rounded_rect_sdf(px, py, half_w, half_h, radius);
            if (-1.2..=0.8).contains(&sd) {
                let rim_alpha = if dark_tint { 0.20 } else { 0.28 };
                let rim_rgb = if dark_tint { 1.0 } else { 0.92 };
                r = lerp(r, rim_rgb, rim_alpha);
                g = lerp(g, rim_rgb, rim_alpha);
                b = lerp(b, rim_rgb, rim_alpha);
            }

            let dst_idx = ((y * out_w + x) * 4) as usize;
            out[dst_idx] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
            out[dst_idx + 1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
            out[dst_idx + 2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
            out[dst_idx + 3] = 255;
        }
    }

    // Drop mutable borrow warning if unused.
    blurred.clear();

    apply_rounded_mask_and_shadow(
        &mut out,
        out_w,
        out_h,
        rect_w,
        rect_h,
        radius,
        preset.shadow_strength(),
        dark_mode,
    );
    out
}

fn separable_box_blur(src: &[u8], w: usize, h: usize, radius: usize) -> Vec<u8> {
    if radius == 0 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let mut temp = vec![0u8; src.len()];
    let mut dst = vec![0u8; src.len()];
    let r = radius.min(w.saturating_sub(1)).min(h.saturating_sub(1));
    let div = (r * 2 + 1) as u32;

    // Horizontal O(W*H) sliding-window pass.
    for y in 0..h {
        let row = y * w * 4;
        let mut sum = [0u32; 3];
        for k in -(r as isize)..=(r as isize) {
            let sx = k.clamp(0, w as isize - 1) as usize;
            let idx = row + sx * 4;
            sum[0] += u32::from(src[idx]);
            sum[1] += u32::from(src[idx + 1]);
            sum[2] += u32::from(src[idx + 2]);
        }
        for x in 0..w {
            let out_idx = row + x * 4;
            temp[out_idx] = (sum[0] / div) as u8;
            temp[out_idx + 1] = (sum[1] / div) as u8;
            temp[out_idx + 2] = (sum[2] / div) as u8;
            temp[out_idx + 3] = 255;

            let rem_x = (x as isize - r as isize).clamp(0, w as isize - 1) as usize;
            let add_x = (x as isize + r as isize + 1).clamp(0, w as isize - 1) as usize;
            let rem_idx = row + rem_x * 4;
            let add_idx = row + add_x * 4;
            sum[0] = sum[0] + u32::from(src[add_idx]) - u32::from(src[rem_idx]);
            sum[1] = sum[1] + u32::from(src[add_idx + 1]) - u32::from(src[rem_idx + 1]);
            sum[2] = sum[2] + u32::from(src[add_idx + 2]) - u32::from(src[rem_idx + 2]);
        }
    }

    // Vertical O(W*H) sliding-window pass.
    for x in 0..w {
        let mut sum = [0u32; 3];
        for k in -(r as isize)..=(r as isize) {
            let sy = k.clamp(0, h as isize - 1) as usize;
            let idx = (sy * w + x) * 4;
            sum[0] += u32::from(temp[idx]);
            sum[1] += u32::from(temp[idx + 1]);
            sum[2] += u32::from(temp[idx + 2]);
        }
        for y in 0..h {
            let out_idx = (y * w + x) * 4;
            dst[out_idx] = (sum[0] / div) as u8;
            dst[out_idx + 1] = (sum[1] / div) as u8;
            dst[out_idx + 2] = (sum[2] / div) as u8;
            dst[out_idx + 3] = 255;

            let rem_y = (y as isize - r as isize).clamp(0, h as isize - 1) as usize;
            let add_y = (y as isize + r as isize + 1).clamp(0, h as isize - 1) as usize;
            let rem_idx = (rem_y * w + x) * 4;
            let add_idx = (add_y * w + x) * 4;
            sum[0] = sum[0] + u32::from(temp[add_idx]) - u32::from(temp[rem_idx]);
            sum[1] = sum[1] + u32::from(temp[add_idx + 1]) - u32::from(temp[rem_idx + 1]);
            sum[2] = sum[2] + u32::from(temp[add_idx + 2]) - u32::from(temp[rem_idx + 2]);
        }
    }

    dst
}

// ---------------------------------------------------------------------------
// Minimal offscreen EGL + SparkGlass GL worker thread
// ---------------------------------------------------------------------------

type EglDisplay = *mut c_void;
type EglConfig = *mut c_void;
type EglContext = *mut c_void;
type EglSurface = *mut c_void;
type EglEnum = u32;
type EglBoolean = u32;
type EglInt = c_int;

const EGL_NO_DISPLAY: EglDisplay = ptr::null_mut();
const EGL_NO_CONTEXT: EglContext = ptr::null_mut();
const EGL_NO_SURFACE: EglSurface = ptr::null_mut();
const EGL_DEFAULT_DISPLAY: *mut c_void = ptr::null_mut();

const EGL_PLATFORM_DEVICE_EXT: EglEnum = 0x313F;
const EGL_PLATFORM_SURFACELESS_MESA: EglEnum = 0x31DD;
const EGL_DRM_RENDER_NODE_FILE_EXT: EglInt = 0x3377;
const EGL_OPENGL_ES_API: EglEnum = 0x30A0;
const EGL_OPENGL_API: EglEnum = 0x30A2;
const EGL_OPENGL_ES3_BIT: EglInt = 0x0040;
const EGL_OPENGL_BIT: EglInt = 0x0008;
const EGL_RENDERABLE_TYPE: EglInt = 0x3040;
const EGL_SURFACE_TYPE: EglInt = 0x3033;
const EGL_PBUFFER_BIT: EglInt = 0x0001;
const EGL_CONTEXT_MAJOR_VERSION: EglInt = 0x3098;
const EGL_CONTEXT_MINOR_VERSION: EglInt = 0x30FB;
const EGL_CONTEXT_OPENGL_PROFILE_MASK: EglInt = 0x30FD;
const EGL_CONTEXT_OPENGL_CORE_PROFILE_BIT: EglInt = 0x0001;
const EGL_NONE: EglInt = 0x3038;
const EGL_TRUE: EglBoolean = 1;

struct EglSession {
    _lib: Library,
    display: EglDisplay,
    context: EglContext,
    egl_destroy_context: unsafe extern "C" fn(EglDisplay, EglContext) -> EglBoolean,
    egl_terminate: unsafe extern "C" fn(EglDisplay) -> EglBoolean,
    egl_make_current:
        unsafe extern "C" fn(EglDisplay, EglSurface, EglSurface, EglContext) -> EglBoolean,
    gl: glow::Context,
    renderer: Option<GlGlassRenderer>,
    backdrop_tex: glow::NativeTexture,
    backdrop_size: (i32, i32),
    readback_fbo: glow::NativeFramebuffer,
    renderer_name: String,
}

impl EglSession {
    fn init() -> Result<Self, String> {
        unsafe {
            let lib =
                Library::new("libEGL.so.1").map_err(|e| format!("failed to load libEGL: {e}"))?;

            let egl_get_platform_display: Option<
                unsafe extern "C" fn(EglEnum, *mut c_void, *const isize) -> EglDisplay,
            > = lib.get(b"eglGetPlatformDisplay\0").ok().map(|s| *s);
            let egl_get_display: unsafe extern "C" fn(*mut c_void) -> EglDisplay = *lib
                .get(b"eglGetDisplay\0")
                .map_err(|e| format!("missing eglGetDisplay: {e}"))?;
            let egl_initialize: unsafe extern "C" fn(
                EglDisplay,
                *mut EglInt,
                *mut EglInt,
            ) -> EglBoolean = *lib
                .get(b"eglInitialize\0")
                .map_err(|e| format!("missing eglInitialize: {e}"))?;
            let egl_bind_api: unsafe extern "C" fn(EglEnum) -> EglBoolean = *lib
                .get(b"eglBindAPI\0")
                .map_err(|e| format!("missing eglBindAPI: {e}"))?;
            let egl_choose_config: unsafe extern "C" fn(
                EglDisplay,
                *const EglInt,
                *mut EglConfig,
                EglInt,
                *mut EglInt,
            ) -> EglBoolean = *lib
                .get(b"eglChooseConfig\0")
                .map_err(|e| format!("missing eglChooseConfig: {e}"))?;
            let egl_create_context: unsafe extern "C" fn(
                EglDisplay,
                EglConfig,
                EglContext,
                *const EglInt,
            ) -> EglContext = *lib
                .get(b"eglCreateContext\0")
                .map_err(|e| format!("missing eglCreateContext: {e}"))?;
            let egl_make_current: unsafe extern "C" fn(
                EglDisplay,
                EglSurface,
                EglSurface,
                EglContext,
            ) -> EglBoolean = *lib
                .get(b"eglMakeCurrent\0")
                .map_err(|e| format!("missing eglMakeCurrent: {e}"))?;
            let egl_destroy_context: unsafe extern "C" fn(EglDisplay, EglContext) -> EglBoolean =
                *lib.get(b"eglDestroyContext\0")
                    .map_err(|e| format!("missing eglDestroyContext: {e}"))?;
            let egl_terminate: unsafe extern "C" fn(EglDisplay) -> EglBoolean = *lib
                .get(b"eglTerminate\0")
                .map_err(|e| format!("missing eglTerminate: {e}"))?;
            let egl_get_proc_address: unsafe extern "C" fn(*const c_char) -> *const c_void = *lib
                .get(b"eglGetProcAddress\0")
                .map_err(|e| format!("missing eglGetProcAddress: {e}"))?;

            // Prefer explicitly targeting a non-NVIDIA DRM render node (Intel/AMD iGPU) via
            // EGL_PLATFORM_DEVICE_EXT so Mesa never probes NVIDIA's render node or logs warnings.
            let mut display = EGL_NO_DISPLAY;
            if let Some(get_plat) = egl_get_platform_display {
                let qdev_ptr = egl_get_proc_address(c"eglQueryDevicesEXT".as_ptr());
                let qstr_ptr = egl_get_proc_address(c"eglQueryDeviceStringEXT".as_ptr());
                if !qdev_ptr.is_null() && !qstr_ptr.is_null() {
                    let egl_query_devices: unsafe extern "C" fn(
                        EglInt,
                        *mut *mut c_void,
                        *mut EglInt,
                    ) -> EglBoolean = std::mem::transmute(qdev_ptr);
                    let egl_query_device_str: unsafe extern "C" fn(
                        *mut c_void,
                        EglInt,
                    )
                        -> *const c_char = std::mem::transmute(qstr_ptr);

                    let mut devices = [ptr::null_mut(); 16];
                    let mut num_devices: EglInt = 0;
                    if egl_query_devices(
                        devices.len() as EglInt,
                        devices.as_mut_ptr(),
                        &mut num_devices,
                    ) == EGL_TRUE
                    {
                        for &dev in devices.iter().take(num_devices.max(0) as usize) {
                            let node_ptr = egl_query_device_str(dev, EGL_DRM_RENDER_NODE_FILE_EXT);
                            if node_ptr.is_null() {
                                continue;
                            }
                            let Ok(node_path) = CStr::from_ptr(node_ptr).to_str() else {
                                continue;
                            };
                            if is_non_nvidia_render_node(node_path, Path::new(DRM_DIR)) {
                                let candidate = get_plat(EGL_PLATFORM_DEVICE_EXT, dev, ptr::null());
                                if candidate != EGL_NO_DISPLAY {
                                    display = candidate;
                                    break;
                                }
                            }
                        }
                    }
                }
            }

            if display == EGL_NO_DISPLAY
                && let Some(get_plat) = egl_get_platform_display
            {
                display = get_plat(EGL_PLATFORM_SURFACELESS_MESA, ptr::null_mut(), ptr::null());
            }
            if display == EGL_NO_DISPLAY {
                display = egl_get_display(EGL_DEFAULT_DISPLAY);
            }
            if display == EGL_NO_DISPLAY {
                return Err("EGL display unavailable".to_string());
            }

            let (mut major, mut minor) = (0, 0);
            if egl_initialize(display, &mut major, &mut minor) != EGL_TRUE {
                return Err("eglInitialize failed".to_string());
            }

            // Try GLES 3.0 surfaceless first, then fall back to Desktop GL 3.2 Core.
            let context = create_egl_context(
                display,
                egl_bind_api,
                egl_choose_config,
                egl_create_context,
                EGL_OPENGL_ES_API,
                &[
                    EGL_RENDERABLE_TYPE,
                    EGL_OPENGL_ES3_BIT,
                    EGL_SURFACE_TYPE,
                    EGL_PBUFFER_BIT,
                    EGL_NONE,
                ],
                &[
                    EGL_CONTEXT_MAJOR_VERSION,
                    3,
                    EGL_CONTEXT_MINOR_VERSION,
                    0,
                    EGL_NONE,
                ],
            )
            .or_else(|| {
                create_egl_context(
                    display,
                    egl_bind_api,
                    egl_choose_config,
                    egl_create_context,
                    EGL_OPENGL_API,
                    &[
                        EGL_RENDERABLE_TYPE,
                        EGL_OPENGL_BIT,
                        EGL_SURFACE_TYPE,
                        EGL_PBUFFER_BIT,
                        EGL_NONE,
                    ],
                    &[
                        EGL_CONTEXT_MAJOR_VERSION,
                        3,
                        EGL_CONTEXT_MINOR_VERSION,
                        2,
                        EGL_CONTEXT_OPENGL_PROFILE_MASK,
                        EGL_CONTEXT_OPENGL_CORE_PROFILE_BIT,
                        EGL_NONE,
                    ],
                )
            });

            let Some(context) = context else {
                egl_terminate(display);
                return Err("no usable GLES3 or GL3.2 EGL context".to_string());
            };

            if egl_make_current(display, EGL_NO_SURFACE, EGL_NO_SURFACE, context) != EGL_TRUE {
                egl_destroy_context(display, context);
                egl_terminate(display);
                return Err("eglMakeCurrent (surfaceless) failed".to_string());
            }

            let gl = glow::Context::from_loader_function(|name| {
                let Ok(c_name) = CString::new(name) else {
                    return ptr::null();
                };
                egl_get_proc_address(c_name.as_ptr())
            });

            let renderer_ptr = gl.get_parameter_string(glow::RENDERER);
            let renderer_name = if renderer_ptr.trim().is_empty() {
                "Unknown GL".to_string()
            } else {
                renderer_ptr
            };

            // Refuse to run on an accidental NVIDIA EGL context on hybrid machines.
            if detect_hybrid_nvidia_in(Path::new(DRM_DIR))
                && renderer_name.to_ascii_lowercase().contains("nvidia")
            {
                egl_make_current(display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
                egl_destroy_context(display, context);
                egl_terminate(display);
                return Err("blocked NVIDIA EGL context on hybrid laptop".to_string());
            }

            let renderer = match GlGlassRenderer::try_new(&gl, 64.0, 64.0) {
                Ok(r) => r,
                Err(err) => {
                    egl_make_current(display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
                    egl_destroy_context(display, context);
                    egl_terminate(display);
                    return Err(format!("SparkGlass shader error: {err}"));
                }
            };

            let backdrop_tex = gl
                .create_texture()
                .map_err(|e| format!("create backdrop texture: {e}"))?;
            let readback_fbo = gl
                .create_framebuffer()
                .map_err(|e| format!("create readback fbo: {e}"))?;

            Ok(Self {
                _lib: lib,
                display,
                context,
                egl_destroy_context,
                egl_terminate,
                egl_make_current,
                gl,
                renderer: Some(renderer),
                backdrop_tex,
                backdrop_size: (0, 0),
                readback_fbo,
                renderer_name,
            })
        }
    }

    fn render(&mut self, req: &GlRenderRequest) -> Result<Vec<u8>, String> {
        let slice_w = req.slice_w as i32;
        let slice_h = req.slice_h as i32;
        let out_w = (req.surface_w + SHADOW_PAD_PX * 2) as i32;
        let out_h = (req.surface_h + SHADOW_PAD_PX * 2) as i32;
        let bottom_up = flip_rgba_vertical(&req.backdrop_rgba, req.slice_w, req.slice_h);

        let mut out_bottom_up = vec![0u8; (out_w * out_h * 4) as usize];

        unsafe {
            let gl = &self.gl;
            gl.bind_texture(glow::TEXTURE_2D, Some(self.backdrop_tex));
            if self.backdrop_size == (slice_w, slice_h) {
                gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    0,
                    0,
                    slice_w,
                    slice_h,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(&bottom_up),
                );
            } else {
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    slice_w,
                    slice_h,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    Some(&bottom_up),
                );
                for (param, val) in [
                    (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                    (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                    (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                    (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
                ] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, param, val as i32);
                }
                self.backdrop_size = (slice_w, slice_h);
            }
            gl.bind_texture(glow::TEXTURE_2D, None);

            let (sw, sh) = (slice_w as f32, slice_h as f32);
            let renderer = self
                .renderer
                .as_mut()
                .ok_or_else(|| "SparkGlass renderer already destroyed".to_string())?;
            renderer.resize_if_needed(gl, sw, sh);
            renderer.draw_backdrop(gl, self.backdrop_tex, vec2(sw, sh));

            let effective_radius =
                effective_corner_radius(req.preset, req.surface_h as f32, req.max_radius);
            let mut surface = req.preset.build_surface(
                1,
                vec2(sw * 0.5, sh * 0.5),
                vec2(req.surface_w as f32, req.surface_h as f32),
                req.dark_mode,
                req.tint,
                1.0,
            );
            surface.geometry = spark_glass::GlassGeometry::RoundedRect {
                center: vec2(sw * 0.5, sh * 0.5),
                size: vec2(req.surface_w as f32, req.surface_h as f32),
                radius: effective_radius,
                smoothing: req.preset.corner_smoothing(),
            };
            // Shadow is pre-baked into the cached RGBA image cleanly without clipping bugs.
            surface.lighting.shadow_strength = 0.0;
            surface.interaction = req.interaction;

            let mut scene = GlassScene::new(vec![surface]);
            scene.quality = GlassQuality::High;
            scene.reduced_transparency = req.reduced_transparency;
            renderer.render(gl, &scene);

            let output_tex = renderer.output_texture();
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.readback_fbo));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(output_tex),
                0,
            );

            let x = (LIQUID_MARGIN - SHADOW_PAD_PX) as i32;
            let y = (LIQUID_MARGIN - SHADOW_PAD_PX) as i32;
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            gl.read_pixels(
                x,
                y,
                out_w,
                out_h,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(&mut out_bottom_up),
            );
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }

        let mut top_down = flip_rgba_vertical(&out_bottom_up, out_w as u32, out_h as u32);
        let radius = effective_corner_radius(req.preset, req.surface_h as f32, req.max_radius);
        apply_rounded_mask_and_shadow(
            &mut top_down,
            out_w as u32,
            out_h as u32,
            req.surface_w,
            req.surface_h,
            radius,
            req.preset.shadow_strength(),
            req.dark_mode,
        );
        Ok(top_down)
    }
}

impl Drop for EglSession {
    fn drop(&mut self) {
        unsafe {
            if let Some(renderer) = self.renderer.take() {
                renderer.destroy(&self.gl);
            }
            self.gl.delete_texture(self.backdrop_tex);
            self.gl.delete_framebuffer(self.readback_fbo);
            let _ = (self.egl_make_current)(
                self.display,
                EGL_NO_SURFACE,
                EGL_NO_SURFACE,
                EGL_NO_CONTEXT,
            );
            let _ = (self.egl_destroy_context)(self.display, self.context);
            let _ = (self.egl_terminate)(self.display);
        }
    }
}

unsafe fn create_egl_context(
    display: EglDisplay,
    egl_bind_api: unsafe extern "C" fn(EglEnum) -> EglBoolean,
    egl_choose_config: unsafe extern "C" fn(
        EglDisplay,
        *const EglInt,
        *mut EglConfig,
        EglInt,
        *mut EglInt,
    ) -> EglBoolean,
    egl_create_context: unsafe extern "C" fn(
        EglDisplay,
        EglConfig,
        EglContext,
        *const EglInt,
    ) -> EglContext,
    api: EglEnum,
    config_attribs: &[EglInt],
    context_attribs: &[EglInt],
) -> Option<EglContext> {
    unsafe {
        if egl_bind_api(api) != EGL_TRUE {
            return None;
        }
        let mut config: EglConfig = ptr::null_mut();
        let mut num_configs: EglInt = 0;
        if egl_choose_config(
            display,
            config_attribs.as_ptr(),
            &mut config,
            1,
            &mut num_configs,
        ) != EGL_TRUE
            || num_configs < 1
        {
            return None;
        }
        let ctx = egl_create_context(display, config, EGL_NO_CONTEXT, context_attribs.as_ptr());
        if ctx == EGL_NO_CONTEXT {
            None
        } else {
            Some(ctx)
        }
    }
}

fn spawn_gl_worker() -> Result<(GlWorker, String), String> {
    let (init_tx, init_rx) = mpsc::sync_channel::<Result<String, String>>(1);
    let (req_tx, req_rx) = mpsc::channel::<GlRenderRequest>();

    let handle = thread::Builder::new()
        .name("tuf-sparkglass-egl".to_string())
        .spawn(move || {
            let mut session = match EglSession::init() {
                Ok(s) => {
                    let _ = init_tx.send(Ok(s.renderer_name.clone()));
                    s
                }
                Err(err) => {
                    let _ = init_tx.send(Err(err));
                    return;
                }
            };

            while let Ok(req) = req_rx.recv() {
                let result = session.render(&req);
                let _ = req.reply.send(result);
            }
        })
        .map_err(|e| format!("failed to spawn SparkGlass worker thread: {e}"))?;

    let renderer_name = init_rx
        .recv()
        .map_err(|_| "SparkGlass worker exited during init".to_string())??;

    Ok((
        GlWorker {
            tx: Some(req_tx),
            join: Some(handle),
        },
        renderer_name,
    ))
}

fn flip_rgba_vertical(src: &[u8], width: u32, height: u32) -> Vec<u8> {
    let row = (width * 4) as usize;
    let h = height as usize;
    let mut out = vec![0u8; row * h];
    for y in 0..h {
        let src_start = y * row;
        let dst_start = (h - 1 - y) * row;
        out[dst_start..dst_start + row].copy_from_slice(&src[src_start..src_start + row]);
    }
    out
}

#[allow(dead_code)]
fn _cstr_unused(_: &CStr) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_hybrid_nvidia_and_ignores_single_gpu() {
        let root = std::env::temp_dir().join("tuf_controls_test_drm_hybrid");
        let _ = fs::remove_dir_all(&root);
        let r0 = root.join("renderD128/device");
        let r1 = root.join("renderD129/device");
        fs::create_dir_all(&r0).unwrap();
        fs::create_dir_all(&r1).unwrap();

        fs::write(r0.join("vendor"), "0x8086\n").unwrap();
        assert!(!detect_hybrid_nvidia_in(&root));

        fs::write(r1.join("vendor"), "0x10de\n").unwrap();
        assert!(detect_hybrid_nvidia_in(&root));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn finds_mesa_egl_vendor_json_ignoring_nvidia() {
        let root = std::env::temp_dir().join("tuf_controls_test_egl_vendor");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();

        let nvidia = root.join("10_nvidia.json");
        let mesa = root.join("50_mesa.json");
        fs::write(&nvidia, r#"{"ICD":{"library_path":"libEGL_nvidia.so.0"}}"#).unwrap();
        fs::write(&mesa, r#"{"ICD":{"library_path":"libEGL_mesa.so.0"}}"#).unwrap();

        let found = find_mesa_egl_vendor_json_in(&[root.as_path()]);
        let _ = fs::remove_dir_all(&root);

        assert_eq!(found, Some(mesa));
    }

    #[test]
    fn flip_rgba_vertical_reverses_rows_cleanly() {
        let src = vec![1, 1, 1, 255, 2, 2, 2, 255, 3, 3, 3, 255, 4, 4, 4, 255];
        let flipped = flip_rgba_vertical(&src, 2, 2);
        assert_eq!(
            flipped,
            vec![3, 3, 3, 255, 4, 4, 4, 255, 1, 1, 1, 255, 2, 2, 2, 255]
        );
    }

    #[test]
    fn procedural_backdrops_produce_opaque_expected_dimensions() {
        for style in GlassBackdropStyle::ALL {
            for dark in [true, false] {
                let px = render_backdrop_region(style, dark, [69, 167, 245], 64, 48, 0, 0, 16, 12);
                assert_eq!(px.len(), 16 * 12 * 4);
                assert!(px.as_chunks::<4>().0.iter().all(|c| c[3] == 255));
            }
        }
    }

    #[test]
    fn cpu_frosted_fallback_masks_corners_for_rounded_presets() {
        let w = 80;
        let h = 40;
        let slice_w = w + LIQUID_MARGIN * 2;
        let slice_h = h + LIQUID_MARGIN * 2;
        let backdrop = render_backdrop_region(
            GlassBackdropStyle::AuroraHills,
            true,
            [69, 167, 245],
            200,
            200,
            10,
            10,
            slice_w,
            slice_h,
        );
        let rgba = render_surface_cpu(
            &backdrop,
            slice_w,
            slice_h,
            w,
            h,
            GlassPreset::Capsule,
            None,
            true,
            0.8,
            false,
        );
        let out_w = w + SHADOW_PAD_PX * 2;
        let out_h = h + SHADOW_PAD_PX * 2;
        assert_eq!(rgba.len(), (out_w * out_h * 4) as usize);
        // Far outer corner pixel -> transparent.
        assert_eq!(rgba[3], 0);
        // Center pixel -> opaque.
        let mid = (((out_h / 2) * out_w + (out_w / 2)) * 4) as usize;
        assert_eq!(rgba[mid + 3], 255);
    }

    #[test]
    fn non_nvidia_render_node_check_filters_dgpu() {
        let root = std::env::temp_dir().join("tuf_controls_test_render_node_filter");
        let _ = fs::remove_dir_all(&root);
        let r0 = root.join("renderD128/device");
        let r1 = root.join("renderD129/device");
        fs::create_dir_all(&r0).unwrap();
        fs::create_dir_all(&r1).unwrap();
        fs::write(r0.join("vendor"), "0x8086\n").unwrap();
        fs::write(r1.join("vendor"), "0x10de\n").unwrap();

        assert!(is_non_nvidia_render_node("/dev/dri/renderD128", &root));
        assert!(!is_non_nvidia_render_node("/dev/dri/renderD129", &root));
        assert!(!is_non_nvidia_render_node("/dev/dri/renderD999", &root));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn clamps_card_radius_without_affecting_single_row_pills() {
        assert_eq!(
            effective_corner_radius(GlassPreset::Capsule, 120.0, Some(18.0)),
            18.0
        );
        assert_eq!(
            effective_corner_radius(GlassPreset::Capsule, 36.0, None),
            18.0
        );
        assert_eq!(
            effective_corner_radius(GlassPreset::Card, 120.0, Some(18.0)),
            14.0
        );
    }

    #[test]
    fn slices_cached_backdrop_with_edge_clamping() {
        // 2x2 image: [R, G; B, W]
        let full = vec![
            255, 0, 0, 255, 0, 255, 0, 255, //
            0, 0, 255, 255, 255, 255, 255, 255,
        ];
        let slice = slice_from_cached_backdrop(&full, 2, 2, -1, 0, 2, 1);
        assert_eq!(slice, vec![255, 0, 0, 255, 255, 0, 0, 255]);
    }

    #[test]
    fn glass_engine_caches_handles_by_key() {
        let engine = std::sync::Arc::new(GlassEngine::new());
        let params = GlassRenderParams {
            backdrop: GlassBackdropStyle::SlateMinimal,
            dark_mode: true,
            tint_pct: 80,
            optical_refraction: false,
            reduced_transparency: false,
            rgb_accent: [69, 167, 245],
        };
        let (h1, pad1) = engine.get_or_render_surface(
            params,
            GlassPreset::Card,
            Some(18.0),
            GlassInteraction::Idle,
            400,
            480,
            12,
            12,
            120,
            64,
        );
        let (h2, pad2) = engine.get_or_render_surface(
            params,
            GlassPreset::Card,
            Some(18.0),
            GlassInteraction::Idle,
            400,
            480,
            12,
            12,
            120,
            64,
        );
        assert_eq!(pad1, SHADOW_PAD_PX);
        assert_eq!(pad2, SHADOW_PAD_PX);
        assert_eq!(h1.id(), h2.id());
    }
}
