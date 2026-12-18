use std::fmt;
use std::path::Path;

use iced::window;
use tuf_controls_core::battery::{self, BatteryInfo, MAX_CHARGE_LIMIT, MIN_CHARGE_LIMIT};
use tuf_controls_core::gpu::{self, DgpuPowerState, GpuChangeOutcome, GpuMode, GpuStatus};
use tuf_controls_core::keyboard::{self, KeyboardStatus, RgbColor, RgbMode, RgbSpeed, RgbState};
use tuf_controls_core::profile::{self, PerformanceProfile};
use tuf_controls_core::sensors::{self, SensorSnapshot};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbPreset {
    pub name: &'static str,
    pub short_label: &'static str,
    pub mode: RgbMode,
    pub color: RgbColor,
    pub speed: RgbSpeed,
}

pub const RGB_PRESETS: &[RgbPreset] = &[
    RgbPreset {
        name: "Goose Blue",
        short_label: "Blue",
        mode: RgbMode::Static,
        color: RgbColor {
            r: 78,
            g: 176,
            b: 255,
        },
        speed: RgbSpeed::Medium,
    },
    RgbPreset {
        name: "Goose Violet",
        short_label: "Violet",
        mode: RgbMode::Static,
        color: RgbColor {
            r: 169,
            g: 162,
            b: 255,
        },
        speed: RgbSpeed::Medium,
    },
    RgbPreset {
        name: "Goose Breathe",
        short_label: "Breathe",
        mode: RgbMode::Breathe,
        color: RgbColor {
            r: 78,
            g: 176,
            b: 255,
        },
        speed: RgbSpeed::Slow,
    },
    RgbPreset {
        name: "Color Cycle",
        short_label: "Cycle",
        mode: RgbMode::Cycle,
        color: RgbColor {
            r: 78,
            g: 176,
            b: 255,
        },
        speed: RgbSpeed::Medium,
    },
];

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
}

#[derive(Debug, Clone)]
pub enum TrayCommand {
    ToggleWindow,
    ShowWindow,
    HideWindow,
    SetProfile(PerformanceProfile),
    SetGpuMode(GpuMode),
    SetBatteryLimit(u8),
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
    HideToTray,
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

    ApplyRgbPreset(usize),
    CycleRgbPreset,
    RgbPresetApplied(Result<(&'static str, RgbState), String>),

    RequestRebootModal(String),
    CancelReboot,
    ConfirmReboot,
    RebootResult(Result<(), String>),

    KeyPressed(iced::keyboard::Event),
}

pub struct GuiState {
    pub options: GuiOptions,
    pub snapshot: HardwareSnapshot,
    pub window_id: Option<window::Id>,
    pub tray_handle: Option<TrayHandle>,
    pub tray_active: bool,
    pub last_tray_summary: Option<TraySummary>,
    pub toast: Option<Toast>,
    pub confirm_reboot: Option<String>,
    pub pending_battery_limit: Option<u8>,
    pub gpu_switching: bool,
    pub rgb_preset_index: usize,
    pub last_rgb: Option<RgbState>,
    pub quitting: bool,
}

impl GuiState {
    pub fn new(options: GuiOptions) -> Self {
        Self {
            options,
            snapshot: HardwareSnapshot::empty(),
            window_id: None,
            tray_handle: None,
            tray_active: false,
            last_tray_summary: None,
            toast: None,
            confirm_reboot: None,
            pending_battery_limit: None,
            gpu_switching: false,
            rgb_preset_index: 0,
            last_rgb: None,
            quitting: false,
        }
    }

    pub fn active_rgb(&self) -> Option<RgbState> {
        self.snapshot
            .keyboard
            .and_then(|k| k.active_rgb)
            .or(self.last_rgb)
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
                self.set_toast(ToastKind::Success, format!("GPU switched to {target}"));
                true
            }
            Ok(GpuChangeOutcome::LogoutRequired) => {
                self.set_toast(
                    ToastKind::Warning,
                    format!("GPU -> {target} accepted: log out & back in to complete"),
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
        assert_eq!(state.toast.as_ref().unwrap().kind, ToastKind::Success);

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
    fn rgb_presets_list_is_non_empty() {
        assert!(!RGB_PRESETS.is_empty());
    }
}
