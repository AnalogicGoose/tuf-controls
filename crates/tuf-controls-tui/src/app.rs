use std::path::Path;

use tuf_controls_core::battery::{self, BatteryInfo, MAX_CHARGE_LIMIT, MIN_CHARGE_LIMIT};
use tuf_controls_core::gpu::{self, DgpuPowerState, GpuChangeOutcome, GpuMode, GpuStatus};
use tuf_controls_core::keyboard::{self, KeyboardStatus, RgbColor, RgbMode, RgbSpeed, RgbState};
use tuf_controls_core::power;
use tuf_controls_core::profile::{self, PerformanceProfile};
use tuf_controls_core::sensors::{self, SensorSnapshot};
use tuf_controls_core::update::{InstallOutcome, ReleaseInfo, UpdateStatus};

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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub kind: ToastKind,
    pub message: String,
}

pub struct RgbPreset {
    pub name: &'static str,
    pub mode: RgbMode,
    pub color: RgbColor,
    pub speed: RgbSpeed,
}

pub const RGB_PRESETS: &[RgbPreset] = &[
    RgbPreset {
        name: "Goose Blue",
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
        mode: RgbMode::Cycle,
        color: RgbColor {
            r: 78,
            g: 176,
            b: 255,
        },
        speed: RgbSpeed::Medium,
    },
];

pub struct App {
    pub snapshot: HardwareSnapshot,
    pub toast: Option<Toast>,
    pub confirm_reboot: Option<String>,
    pub available_update: Option<ReleaseInfo>,
    pub confirm_update: Option<ReleaseInfo>,
    pub update_in_progress: bool,
    pub rgb_preset_index: usize,
    pub last_rgb: Option<RgbState>,
    pub should_quit: bool,
}

impl App {
    pub fn new() -> Self {
        Self {
            snapshot: HardwareSnapshot::poll(),
            toast: None,
            confirm_reboot: None,
            available_update: None,
            confirm_update: None,
            update_in_progress: false,
            rgb_preset_index: 0,
            last_rgb: None,
            should_quit: false,
        }
    }

    pub fn active_rgb(&self) -> Option<RgbState> {
        self.snapshot
            .keyboard
            .and_then(|k| k.active_rgb)
            .or(self.last_rgb)
    }

    pub fn refresh(&mut self) {
        self.snapshot = HardwareSnapshot::poll();
    }

    pub fn set_toast(&mut self, kind: ToastKind, message: impl Into<String>) {
        self.toast = Some(Toast {
            kind,
            message: message.into(),
        });
    }

    pub fn set_profile(&mut self, target: PerformanceProfile) {
        match profile::set_current_with_osd(target, false) {
            Ok(()) => {
                self.refresh();
                self.set_toast(ToastKind::Success, format!("Mode switched to {target}"));
            }
            Err(err) => self.set_toast(ToastKind::Error, err.to_string()),
        }
    }

    pub fn set_gpu_mode(&mut self, target: GpuMode) {
        match gpu::set_mode(target) {
            Ok(GpuChangeOutcome::AlreadyActive) => {
                self.set_toast(ToastKind::Info, format!("GPU already in {target} mode"));
            }
            Ok(GpuChangeOutcome::CancelledPending) => {
                self.refresh();
                self.set_toast(ToastKind::Info, "Pending GPU switch cancelled");
            }
            Ok(GpuChangeOutcome::Applied) => {
                self.refresh();
                self.set_toast(ToastKind::Success, format!("GPU switched to {target}"));
            }
            Ok(GpuChangeOutcome::LogoutRequired) => {
                self.refresh();
                self.set_toast(
                    ToastKind::Warning,
                    format!("GPU -> {target} accepted: log out & back in to complete"),
                );
            }
            Ok(GpuChangeOutcome::RebootRequired) => {
                self.refresh();
                self.confirm_reboot = Some(format!(
                    "GPU switch to {target} requires a reboot to take effect."
                ));
            }
            Err(err) => self.set_toast(ToastKind::Error, err.to_string()),
        }
    }

    pub fn adjust_battery_limit(&mut self, delta: i8) {
        let current = self
            .snapshot
            .battery
            .as_ref()
            .and_then(|b| b.charge_limit_percent)
            .unwrap_or(80);
        let next = clamp_battery_limit(current, delta);

        if next == current {
            self.set_toast(
                ToastKind::Info,
                format!("Battery limit already at {current}%"),
            );
            return;
        }

        match battery::set_charge_limit(next) {
            Ok(()) => {
                self.refresh();
                self.set_toast(
                    ToastKind::Success,
                    format!("Battery charge limit set to {next}%"),
                );
            }
            Err(err) => self.set_toast(ToastKind::Error, err.to_string()),
        }
    }

    pub fn adjust_kbd_brightness(&mut self, delta: i8) {
        let Some(kbd) = self.snapshot.keyboard else {
            self.set_toast(ToastKind::Error, "Keyboard backlight unavailable");
            return;
        };

        let next = (kbd.brightness as i16 + delta as i16).clamp(0, kbd.max_brightness as i16) as u8;
        if next == kbd.brightness {
            return;
        }

        match keyboard::set_brightness_with_osd(next, false) {
            Ok(()) => {
                self.refresh();
                self.set_toast(
                    ToastKind::Success,
                    format!("Keyboard brightness: {next}/{}", kbd.max_brightness),
                );
            }
            Err(err) => self.set_toast(ToastKind::Error, err.to_string()),
        }
    }

    pub fn cycle_rgb_preset(&mut self) {
        let preset = &RGB_PRESETS[self.rgb_preset_index];
        self.rgb_preset_index = (self.rgb_preset_index + 1) % RGB_PRESETS.len();

        match keyboard::set_rgb(preset.mode, preset.color, preset.speed, true) {
            Ok(()) => {
                self.last_rgb = Some(RgbState {
                    mode: preset.mode,
                    color: preset.color,
                    speed: preset.speed,
                });
                self.refresh();
                self.set_toast(ToastKind::Success, format!("Keyboard RGB: {}", preset.name));
            }
            Err(err) => self.set_toast(ToastKind::Error, err.to_string()),
        }
    }

    pub fn request_reboot_modal(&mut self, reason: impl Into<String>) {
        self.confirm_reboot = Some(reason.into());
    }

    pub fn cancel_reboot(&mut self) {
        self.confirm_reboot = None;
        self.set_toast(ToastKind::Info, "Reboot postponed");
    }

    pub fn confirm_and_reboot(&mut self) {
        self.confirm_reboot = None;
        match power::reboot() {
            Ok(()) => self.should_quit = true,
            Err(err) => self.set_toast(ToastKind::Error, err.to_string()),
        }
    }

    pub fn open_update_modal(&mut self, release: ReleaseInfo) {
        self.confirm_update = Some(release);
    }

    pub fn cancel_update_modal(&mut self) {
        self.confirm_update = None;
        self.set_toast(ToastKind::Info, "Update postponed");
    }

    pub fn apply_update_check(&mut self, manual: bool, result: Result<UpdateStatus, String>) {
        match result {
            Ok(UpdateStatus::UpdateAvailable { release, .. }) => {
                let ver = release.version.clone();
                self.available_update = Some((*release).clone());
                if manual {
                    self.open_update_modal(*release);
                } else {
                    self.set_toast(
                        ToastKind::Info,
                        format!("Update v{ver} available — press [U] to update"),
                    );
                }
            }
            Ok(UpdateStatus::UpToDate { current, .. }) => {
                self.available_update = None;
                if manual {
                    self.set_toast(
                        ToastKind::Success,
                        format!("tuf-controls v{current} is up to date"),
                    );
                }
            }
            Err(err) => {
                if manual {
                    self.set_toast(ToastKind::Error, err);
                }
            }
        }
    }

    pub fn apply_update_install(&mut self, result: Result<InstallOutcome, String>) {
        self.update_in_progress = false;
        self.confirm_update = None;
        match result {
            Ok(InstallOutcome::Installed { version, .. }) => {
                self.available_update = None;
                self.set_toast(
                    ToastKind::Success,
                    format!("Updated to v{version} — restart TUI to use the new version"),
                );
            }
            Ok(InstallOutcome::ManualRequired {
                version,
                release_url,
                reason,
            }) => {
                self.set_toast(
                    ToastKind::Warning,
                    format!("Update v{version}: {reason} ({release_url})"),
                );
            }
            Err(err) => self.set_toast(ToastKind::Error, err),
        }
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

pub fn clamp_battery_limit(current: u8, delta: i8) -> u8 {
    (current as i16 + delta as i16).clamp(MIN_CHARGE_LIMIT as i16, MAX_CHARGE_LIMIT as i16) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_battery_limit_to_safe_bounds() {
        assert_eq!(clamp_battery_limit(60, -5), 60);
        assert_eq!(clamp_battery_limit(100, 5), 100);
        assert_eq!(clamp_battery_limit(80, 5), 85);
        assert_eq!(clamp_battery_limit(80, -5), 75);
    }

    #[test]
    fn reboot_modal_opens_and_cancels_cleanly() {
        let mut app = App::new();
        assert!(app.confirm_reboot.is_none());

        app.request_reboot_modal("Apply GPU MUX switch");
        assert!(app.confirm_reboot.is_some());

        app.cancel_reboot();
        assert!(app.confirm_reboot.is_none());
        assert_eq!(app.toast.as_ref().unwrap().kind, ToastKind::Info);
    }

    #[test]
    fn rgb_presets_list_is_non_empty() {
        assert!(!RGB_PRESETS.is_empty());
    }

    #[test]
    fn update_check_and_modal_flow_cleanly() {
        let mut app = App::new();
        let release = ReleaseInfo {
            tag: "v0.2.0".to_string(),
            version: "0.2.0".parse().unwrap(),
            html_url: "https://example.com".to_string(),
            notes: "Bugfixes".to_string(),
            archive_asset: None,
            rpm_asset: None,
            deb_asset: None,
            checksums_asset: None,
        };

        app.apply_update_check(
            false,
            Ok(UpdateStatus::UpdateAvailable {
                current: "0.1.0".parse().unwrap(),
                release: Box::new(release.clone()),
            }),
        );
        assert!(app.available_update.is_some());
        assert!(app.confirm_update.is_none());

        app.open_update_modal(release);
        assert!(app.confirm_update.is_some());

        app.cancel_update_modal();
        assert!(app.confirm_update.is_none());
        assert_eq!(app.toast.as_ref().unwrap().kind, ToastKind::Info);
    }
}
