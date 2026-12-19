use std::fmt;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use iced::window;
use tuf_controls_core::battery::{self, BatteryInfo, MAX_CHARGE_LIMIT, MIN_CHARGE_LIMIT};
use tuf_controls_core::gpu::{self, DgpuPowerState, GpuChangeOutcome, GpuMode, GpuStatus};
use tuf_controls_core::keyboard::{self, KeyboardStatus, RgbColor, RgbMode, RgbSpeed, RgbState};
use tuf_controls_core::profile::{self, PerformanceProfile};
use tuf_controls_core::sensors::{self, SensorSnapshot};
use tuf_controls_core::update::{InstallOutcome, ReleaseInfo, SemVer, UpdateStatus};

use crate::glass_engine::GlassEngine;
use crate::settings::{
    GlassAppearance, GlassBackdropStyle, GlassPresetChoice, GoosicGlassProfile, GuiSettings,
    UiStyle,
};

pub const DMI_PRODUCT_NAME_PATH: &str = "/sys/devices/virtual/dmi/id/product_name";

pub const RGB_MODES: [RgbMode; 4] = [
    RgbMode::Static,
    RgbMode::Breathe,
    RgbMode::Cycle,
    RgbMode::Strobe,
];

pub const RGB_SPEEDS: [RgbSpeed; 3] = [RgbSpeed::Slow, RgbSpeed::Medium, RgbSpeed::Fast];

pub const RGB_SWATCHES: &[(&str, RgbColor)] = &[
    (
        "White",
        RgbColor {
            r: 255,
            g: 255,
            b: 255,
        },
    ),
    (
        "Red",
        RgbColor {
            r: 255,
            g: 42,
            b: 42,
        },
    ),
    (
        "Orange",
        RgbColor {
            r: 255,
            g: 122,
            b: 0,
        },
    ),
    (
        "Yellow",
        RgbColor {
            r: 255,
            g: 204,
            b: 0,
        },
    ),
    (
        "Green",
        RgbColor {
            r: 34,
            g: 197,
            b: 94,
        },
    ),
    (
        "Cyan",
        RgbColor {
            r: 0,
            g: 212,
            b: 255,
        },
    ),
    (
        "Blue",
        RgbColor {
            r: 69,
            g: 167,
            b: 245,
        },
    ),
    (
        "Purple",
        RgbColor {
            r: 155,
            g: 107,
            b: 255,
        },
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuiOptions {
    pub start_minimized: bool,
    pub enable_tray: bool,
}

impl Default for GuiOptions {
    fn default() -> Self {
        Self {
            start_minimized: false,
            enable_tray: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HardwareSnapshot {
    pub profile: Option<PerformanceProfile>,
    pub battery: Option<BatteryInfo>,
    pub gpu: Option<GpuStatus>,
    pub dgpu_power: DgpuPowerState,
    pub sensors: SensorSnapshot,
    pub keyboard: Option<KeyboardStatus>,
}

impl HardwareSnapshot {
    pub fn poll() -> Self {
        let gpu_status = gpu::read_status().ok();
        let dgpu_power = gpu_status
            .as_ref()
            .map(|g| g.dgpu_power.clone())
            .unwrap_or_else(|| gpu::read_dgpu_power_in(Path::new(gpu::PCI_DEVICES_DIR)));
        let sensors = sensors::read_snapshot(&dgpu_power);

        Self {
            profile: profile::read_current().ok(),
            battery: battery::read_info().ok(),
            gpu: gpu_status,
            dgpu_power,
            sensors,
            keyboard: keyboard::read_status().ok(),
        }
    }

    pub fn empty() -> Self {
        Self {
            profile: None,
            battery: None,
            gpu: None,
            dgpu_power: DgpuPowerState::PoweredOff,
            sensors: SensorSnapshot {
                cpu_temp_c: None,
                gpu_temp_c: None,
                cpu_fan_rpm: None,
                gpu_fan_rpm: None,
            },
            keyboard: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toast {
    pub kind: ToastKind,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraySummary {
    pub profile: Option<PerformanceProfile>,
    pub gpu_mode: Option<GpuMode>,
    pub dgpu_power: DgpuPowerState,
    pub cpu_temp_tenths: Option<i32>,
    pub gpu_temp_tenths: Option<i32>,
    pub cpu_fan_rpm: Option<u32>,
    pub battery_pct: Option<u8>,
    pub battery_limit: Option<u8>,
    pub pending_reboot: bool,
    pub window_open: bool,
    pub available_update: Option<SemVer>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateModalState {
    Available(ReleaseInfo),
    Installing(ReleaseInfo),
    Installed(SemVer),
    Manual {
        version: SemVer,
        url: String,
        reason: String,
    },
}

#[derive(Debug, Clone)]
pub enum TrayCommand {
    ToggleWindow,
    ShowWindow,
    HideWindow,
    SetProfile(PerformanceProfile),
    SetGpuMode(GpuMode),
    SetBatteryLimit(u8),
    OpenSettings,
    CheckForUpdates,
    RequestReboot,
    Quit,
    WatcherOffline,
    WatcherOnline,
}

#[derive(Clone)]
pub struct TrayHandle(pub ksni::Handle<crate::tray::TufTray>);

impl fmt::Debug for TrayHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TrayHandle").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    WindowOpened(window::Id),
    WindowCloseRequested(window::Id),
    WindowClosed(window::Id),
    SignalReceived,
    QuitRequested,
    ShutdownComplete,

    TrayInitialized(Result<TrayHandle, String>),
    Tray(TrayCommand),
    TrayUpdated,

    Tick,
    RefreshNow,
    SnapshotPolled(HardwareSnapshot),

    SetProfile(PerformanceProfile),
    ProfileSet(Result<PerformanceProfile, String>),

    SetGpuMode(GpuMode),
    GpuModeSet {
        target: GpuMode,
        result: Result<GpuChangeOutcome, String>,
    },

    BatterySliderChanged(u8),
    BatterySliderReleased,
    AdjustBatteryLimit(i8),
    SetBatteryLimit(u8),
    BatteryLimitSet(Result<u8, String>),

    SetKbdBrightness(u8),
    AdjustKbdBrightness(i8),
    KbdBrightnessSet(Result<(u8, u8), String>),

    SetRgbMode(RgbMode),
    SetRgbColor(RgbColor),
    SetRgbSpeed(RgbSpeed),
    ToggleColorPicker,
    CycleRgbColor,
    RgbUpdated(Result<RgbState, String>),

    RequestRebootModal(String),
    CancelReboot,
    ConfirmReboot,
    RebootResult(Result<(), String>),

    CheckForUpdates {
        manual: bool,
    },
    UpdateCheckFinished {
        manual: bool,
        result: Result<UpdateStatus, String>,
    },
    OpenUpdateModal,
    CloseUpdateModal,
    StartInstallUpdate,
    UpdateInstallFinished(Result<InstallOutcome, String>),
    RestartApp,

    ToggleRunOnStartup(bool),
    HotkeyToggleWindow,

    OpenSettings,
    CloseSettings,
    SetUiStyle(UiStyle),
    SetGlassAppearance(GlassAppearance),
    ApplyGoosicProfile(GoosicGlassProfile),
    SetPanelPreset(GlassPresetChoice),
    SetControlPreset(GlassPresetChoice),
    SetGlassTint(f32),
    GlassTintChanged(f32),
    GlassTintReleased,
    SetBackdropStyle(GlassBackdropStyle),
    ToggleOpticalRefraction(bool),
    ToggleReducedTransparency(bool),
    OpenUpdatesFromSettings,
    RequestRebootFromSettings,
    ResetGuiSettings,

    KeyPressed(iced::keyboard::Event),
}

pub struct GuiState {
    pub options: GuiOptions,
    pub laptop_model: String,
    pub snapshot: HardwareSnapshot,
    pub window_id: Option<window::Id>,
    pub tray_handle: Option<TrayHandle>,
    pub tray_active: bool,
    pub last_tray_summary: Option<TraySummary>,
    pub toast: Option<Toast>,
    pub confirm_reboot: Option<String>,
    pub available_update: Option<ReleaseInfo>,
    pub update_modal: Option<UpdateModalState>,
    pub checking_update: bool,
    pub run_on_startup: bool,
    pub pending_battery_limit: Option<u8>,
    pub gpu_switching: bool,
    pub color_picker_open: bool,
    pub swatch_index: usize,
    pub last_rgb: Option<RgbState>,
    pub settings: GuiSettings,
    pub settings_open: bool,
    pub pending_glass_tint: Option<f32>,
    pub glass_engine: Arc<GlassEngine>,
    pub quitting: bool,
}

impl GuiState {
    pub fn new(options: GuiOptions) -> Self {
        Self {
            options,
            laptop_model: read_laptop_model_from(Path::new(DMI_PRODUCT_NAME_PATH)),
            snapshot: HardwareSnapshot::empty(),
            window_id: None,
            tray_handle: None,
            tray_active: false,
            last_tray_summary: None,
            toast: None,
            confirm_reboot: None,
            available_update: None,
            update_modal: None,
            checking_update: false,
            run_on_startup: crate::autostart::is_enabled(),
            pending_battery_limit: None,
            gpu_switching: false,
            color_picker_open: false,
            swatch_index: 0,
            last_rgb: None,
            settings: GuiSettings::load(),
            settings_open: false,
            pending_glass_tint: None,
            glass_engine: Arc::new(GlassEngine::new()),
            quitting: false,
        }
    }

    pub fn active_rgb(&self) -> Option<RgbState> {
        self.snapshot
            .keyboard
            .and_then(|k| k.active_rgb)
            .or(self.last_rgb)
    }

    pub fn effective_rgb_or_default(&self) -> RgbState {
        self.active_rgb().unwrap_or(RgbState {
            mode: RgbMode::Static,
            color: RGB_SWATCHES[0].1,
            speed: RgbSpeed::Medium,
        })
    }

    pub fn effective_battery_limit(&self) -> Option<u8> {
        self.pending_battery_limit
            .or_else(|| self.snapshot.battery.as_ref()?.charge_limit_percent)
    }

    pub fn tray_summary(&self) -> TraySummary {
        TraySummary {
            profile: self.snapshot.profile,
            gpu_mode: self.snapshot.gpu.as_ref().map(|g| g.mode),
            dgpu_power: self.snapshot.dgpu_power.clone(),
            cpu_temp_tenths: self
                .snapshot
                .sensors
                .cpu_temp_c
                .map(|t| (t * 10.0).round() as i32),
            gpu_temp_tenths: self
                .snapshot
                .sensors
                .gpu_temp_c
                .map(|t| (t * 10.0).round() as i32),
            cpu_fan_rpm: self.snapshot.sensors.cpu_fan_rpm,
            battery_pct: self.snapshot.battery.as_ref().map(|b| b.capacity_percent),
            battery_limit: self
                .snapshot
                .battery
                .as_ref()
                .and_then(|b| b.charge_limit_percent),
            pending_reboot: self.snapshot.gpu.as_ref().is_some_and(|g| g.pending_reboot),
            window_open: self.window_id.is_some(),
            available_update: self.available_update.as_ref().map(|r| r.version.clone()),
        }
    }

    pub fn set_toast(&mut self, kind: ToastKind, message: impl Into<String>) {
        self.toast = Some(Toast {
            kind,
            message: message.into(),
        });
    }

    pub fn open_reboot_modal(&mut self, reason: impl Into<String>) {
        self.confirm_reboot = Some(reason.into());
    }

    pub fn cancel_reboot_modal(&mut self) {
        self.confirm_reboot = None;
        self.set_toast(ToastKind::Info, "Reboot postponed");
    }

    pub fn apply_gpu_outcome(
        &mut self,
        target: GpuMode,
        result: Result<GpuChangeOutcome, String>,
    ) -> bool {
        self.gpu_switching = false;
        match result {
            Ok(GpuChangeOutcome::AlreadyActive) => {
                self.set_toast(ToastKind::Info, format!("GPU already in {target} mode"));
                false
            }
            Ok(GpuChangeOutcome::CancelledPending) => {
                self.set_toast(ToastKind::Info, "Pending GPU switch cancelled");
                true
            }
            Ok(GpuChangeOutcome::Applied) => {
                self.toast = None;
                true
            }
            Ok(GpuChangeOutcome::LogoutRequired) => {
                self.set_toast(
                    ToastKind::Warning,
                    format!("GPU -> {target}: log out and back in to complete"),
                );
                true
            }
            Ok(GpuChangeOutcome::RebootRequired) => {
                self.open_reboot_modal(format!(
                    "GPU switch to {target} requires a reboot to take effect."
                ));
                true
            }
            Err(err) => {
                self.set_toast(ToastKind::Error, err);
                false
            }
        }
    }
}

pub fn read_laptop_model_from(path: &Path) -> String {
    let Ok(raw) = fs::read_to_string(path) else {
        return "ASUS Laptop".to_string();
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "ASUS Laptop".to_string();
    }
    trimmed
        .split('_')
        .next()
        .unwrap_or(trimmed)
        .trim()
        .to_string()
}

pub fn clamp_battery_limit(current: u8, delta: i8) -> u8 {
    (i16::from(current) + i16::from(delta))
        .clamp(i16::from(MIN_CHARGE_LIMIT), i16::from(MAX_CHARGE_LIMIT)) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_battery_limit_to_core_bounds() {
        assert_eq!(clamp_battery_limit(60, -5), 60);
        assert_eq!(clamp_battery_limit(100, 5), 100);
        assert_eq!(clamp_battery_limit(80, -5), 75);
        assert_eq!(clamp_battery_limit(80, 5), 85);
    }

    #[test]
    fn reboot_modal_opens_and_cancels_cleanly() {
        let mut state = GuiState::new(GuiOptions::default());
        assert!(state.confirm_reboot.is_none());

        state.open_reboot_modal("Apply MUX switch");
        assert!(state.confirm_reboot.is_some());

        state.cancel_reboot_modal();
        assert!(state.confirm_reboot.is_none());
        assert_eq!(state.toast.as_ref().unwrap().kind, ToastKind::Info);
    }

    #[test]
    fn applies_all_gpu_outcomes_accurately() {
        let mut state = GuiState::new(GuiOptions::default());

        state.gpu_switching = true;
        assert!(!state.apply_gpu_outcome(GpuMode::Standard, Ok(GpuChangeOutcome::AlreadyActive)));
        assert!(!state.gpu_switching);
        assert_eq!(state.toast.as_ref().unwrap().kind, ToastKind::Info);

        assert!(state.apply_gpu_outcome(GpuMode::Standard, Ok(GpuChangeOutcome::CancelledPending)));
        assert_eq!(state.toast.as_ref().unwrap().kind, ToastKind::Info);

        assert!(state.apply_gpu_outcome(GpuMode::Eco, Ok(GpuChangeOutcome::Applied)));
        assert!(state.toast.is_none());

        assert!(state.apply_gpu_outcome(GpuMode::Standard, Ok(GpuChangeOutcome::LogoutRequired)));
        assert_eq!(state.toast.as_ref().unwrap().kind, ToastKind::Warning);

        assert!(state.apply_gpu_outcome(GpuMode::Ultimate, Ok(GpuChangeOutcome::RebootRequired)));
        assert!(state.confirm_reboot.is_some());

        state.confirm_reboot = None;
        assert!(!state.apply_gpu_outcome(GpuMode::Eco, Err("blocked by core".to_string())));
        assert_eq!(state.toast.as_ref().unwrap().kind, ToastKind::Error);
    }

    #[test]
    fn tray_summary_tracks_visible_changes() {
        let mut state = GuiState::new(GuiOptions::default());
        let a = state.tray_summary();
        let b = state.tray_summary();
        assert_eq!(a, b);

        state.snapshot.profile = Some(PerformanceProfile::Turbo);
        let c = state.tray_summary();
        assert_ne!(a, c);
    }

    #[test]
    fn reads_and_cleans_dmi_laptop_model() {
        let path = std::env::temp_dir().join("tuf_controls_test_dmi_model");
        fs::write(&path, "ASUS TUF Gaming F15 FX507ZI4_FX507ZI\n").unwrap();
        assert_eq!(
            read_laptop_model_from(&path),
            "ASUS TUF Gaming F15 FX507ZI4"
        );
        let _ = fs::remove_file(&path);
        assert_eq!(read_laptop_model_from(&path), "ASUS Laptop");
    }

    #[test]
    fn rgb_swatches_are_non_empty() {
        assert!(!RGB_SWATCHES.is_empty());
    }
}
