use ksni::OfflineReason;
use tokio::sync::mpsc::UnboundedSender;
use tuf_controls_core::gpu::GpuMode;
use tuf_controls_core::profile::PerformanceProfile;

use crate::icon;
use crate::state::{TrayCommand, TraySummary};

const BATTERY_PRESETS: [u8; 5] = [60, 70, 80, 90, 100];

pub struct TufTray {
    pub summary: TraySummary,
    tx: UnboundedSender<TrayCommand>,
}

impl TufTray {
    pub fn new(summary: TraySummary, tx: UnboundedSender<TrayCommand>) -> Self {
        Self { summary, tx }
    }

    fn send(&self, cmd: TrayCommand) {
        let _ = self.tx.send(cmd);
    }
}

impl ksni::Tray for TufTray {
    fn id(&self) -> String {
        "tuf-controls".to_string()
    }

    fn category(&self) -> ksni::Category {
        ksni::Category::Hardware
    }

    fn title(&self) -> String {
        "tuf-controls".to_string()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let accent = accent_for_summary(&self.summary);
        vec![icon::argb_icon(32, accent), icon::argb_icon(64, accent)]
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        let (title, description) = format_tooltip(&self.summary);
        ksni::ToolTip {
            title,
            description,
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.send(TrayCommand::ToggleWindow);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;

        let selected_profile = match self.summary.profile {
            Some(PerformanceProfile::Silent) => 0,
            Some(PerformanceProfile::Balanced) => 1,
            Some(PerformanceProfile::Turbo) => 2,
            None => usize::MAX,
        };

        let selected_gpu = match self.summary.gpu_mode {
            Some(GpuMode::Eco) => 0,
            Some(GpuMode::Standard) => 1,
            Some(GpuMode::Ultimate) => 2,
            None => usize::MAX,
        };

        let selected_battery = self
            .summary
            .battery_limit
            .and_then(|limit| BATTERY_PRESETS.iter().position(|&v| v == limit))
            .unwrap_or(usize::MAX);

        vec![
            StandardItem {
                label: toggle_label(self.summary.window_open).to_string(),
                activate: Box::new(|this: &mut Self| this.send(TrayCommand::ToggleWindow)),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            SubMenu {
                label: format!(
                    "Performance Mode ({})",
                    self.summary
                        .profile
                        .map_or_else(|| "Unknown".to_string(), |p| p.to_string())
                ),
                submenu: vec![
                    RadioGroup {
                        selected: selected_profile,
                        select: Box::new(|this: &mut Self, idx| {
                            let target = match idx {
                                0 => PerformanceProfile::Silent,
                                1 => PerformanceProfile::Balanced,
                                _ => PerformanceProfile::Turbo,
                            };
                            this.send(TrayCommand::SetProfile(target));
                        }),
                        options: vec![
                            RadioItem {
                                label: "Silent".into(),
                                ..Default::default()
                            },
                            RadioItem {
                                label: "Balanced".into(),
                                ..Default::default()
                            },
                            RadioItem {
                                label: "Turbo".into(),
                                ..Default::default()
                            },
                        ],
                    }
                    .into(),
                ],
                ..Default::default()
            }
            .into(),
            SubMenu {
                label: format!(
                    "GPU Mode ({})",
                    self.summary
                        .gpu_mode
                        .map_or_else(|| "Unknown".to_string(), |g| g.to_string())
                ),
                submenu: vec![
                    RadioGroup {
                        selected: selected_gpu,
                        select: Box::new(|this: &mut Self, idx| {
                            let target = match idx {
                                0 => GpuMode::Eco,
                                1 => GpuMode::Standard,
                                _ => GpuMode::Ultimate,
                            };
                            this.send(TrayCommand::SetGpuMode(target));
                        }),
                        options: vec![
                            RadioItem {
                                label: "Eco (iGPU only)".into(),
                                ..Default::default()
                            },
                            RadioItem {
                                label: "Standard (Hybrid)".into(),
                                ..Default::default()
                            },
                            RadioItem {
                                label: "Ultimate (dGPU MUX)".into(),
                                ..Default::default()
                            },
                        ],
                    }
                    .into(),
                ],
                ..Default::default()
            }
            .into(),
            SubMenu {
                label: format!(
                    "Battery Limit ({})",
                    self.summary
                        .battery_limit
                        .map_or_else(|| "Unsupported".to_string(), |l| format!("{l}%"))
                ),
                enabled: self.summary.battery_limit.is_some(),
                submenu: vec![
                    RadioGroup {
                        selected: selected_battery,
                        select: Box::new(|this: &mut Self, idx| {
                            if let Some(&limit) = BATTERY_PRESETS.get(idx) {
                                this.send(TrayCommand::SetBatteryLimit(limit));
                            }
                        }),
                        options: BATTERY_PRESETS
                            .iter()
                            .map(|pct| RadioItem {
                                label: format!("{pct}%"),
                                ..Default::default()
                            })
                            .collect(),
                    }
                    .into(),
                ],
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Settings...".into(),
                activate: Box::new(|this: &mut Self| this.send(TrayCommand::OpenSettings)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: match &self.summary.available_update {
                    Some(v) => format!("Update Available (v{v})..."),
                    None => "Check for Updates".to_string(),
                },
                activate: Box::new(|this: &mut Self| this.send(TrayCommand::CheckForUpdates)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Reboot...".into(),
                activate: Box::new(|this: &mut Self| this.send(TrayCommand::RequestReboot)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Quit".into(),
                icon_name: "application-exit".into(),
                activate: Box::new(|this: &mut Self| this.send(TrayCommand::Quit)),
                ..Default::default()
            }
            .into(),
        ]
    }

    fn watcher_offline(&self, _reason: OfflineReason) -> bool {
        self.send(TrayCommand::WatcherOffline);
        true
    }

    fn watcher_online(&self) {
        self.send(TrayCommand::WatcherOnline);
    }
}

pub fn toggle_label(window_open: bool) -> &'static str {
    if window_open {
        "Hide Dashboard"
    } else {
        "Show Dashboard"
    }
}

pub fn accent_for_summary(summary: &TraySummary) -> [u8; 3] {
    if summary.pending_reboot {
        icon::WARNING_AMBER_RGB
    } else if summary.cpu_temp_tenths.is_some_and(|t| t >= 850) {
        icon::ERROR_RED_RGB
    } else {
        icon::ACCENT_BLUE_RGB
    }
}

pub fn format_tooltip(summary: &TraySummary) -> (String, String) {
    let profile = summary
        .profile
        .map_or_else(|| "Unavailable".to_string(), |p| p.to_string());
    let gpu = summary
        .gpu_mode
        .map_or_else(|| "Unavailable".to_string(), |g| g.to_string());
    let title = if summary.pending_reboot {
        format!("tuf-controls · {profile} · {gpu} [Reboot Pending]")
    } else {
        format!("tuf-controls · {profile} · {gpu}")
    };

    let cpu_temp = summary.cpu_temp_tenths.map_or_else(
        || "--".to_string(),
        |t| format!("{:.1}°C", f64::from(t) / 10.0),
    );
    let cpu_fan = summary
        .cpu_fan_rpm
        .map_or_else(|| "--".to_string(), |r| format!("{r} RPM"));
    let gpu_state = summary.gpu_temp_tenths.map_or_else(
        || summary.dgpu_power.to_string(),
        |t| format!("{:.1}°C", f64::from(t) / 10.0),
    );
    let bat = match (summary.battery_pct, summary.battery_limit) {
        (Some(pct), Some(lim)) => format!("{pct}% (limit {lim}%)"),
        (Some(pct), None) => format!("{pct}%"),
        _ => "--".to_string(),
    };

    let description = format!("CPU: {cpu_temp} ({cpu_fan}) · dGPU: {gpu_state} · Battery: {bat}");
    (title, description)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tuf_controls_core::gpu::DgpuPowerState;

    fn sample_summary() -> TraySummary {
        TraySummary {
            profile: Some(PerformanceProfile::Balanced),
            gpu_mode: Some(GpuMode::Standard),
            dgpu_power: DgpuPowerState::Suspended,
            cpu_temp_tenths: Some(475),
            gpu_temp_tenths: None,
            cpu_fan_rpm: Some(2500),
            battery_pct: Some(81),
            battery_limit: Some(80),
            pending_reboot: false,
            window_open: true,
            available_update: None,
        }
    }

    #[test]
    fn formats_tooltip_without_waking_sleeping_dgpu() {
        let summary = sample_summary();
        let (title, desc) = format_tooltip(&summary);
        assert_eq!(title, "tuf-controls · Balanced · Standard");
        assert!(desc.contains("CPU: 47.5°C (2500 RPM)"));
        assert!(desc.contains("dGPU: Sleeping"));
        assert!(desc.contains("Battery: 81% (limit 80%)"));
    }

    #[test]
    fn tooltip_and_accent_surface_pending_reboot_and_high_temp() {
        let mut summary = sample_summary();
        summary.pending_reboot = true;
        let (title, _) = format_tooltip(&summary);
        assert!(title.contains("[Reboot Pending]"));
        assert_eq!(accent_for_summary(&summary), icon::WARNING_AMBER_RGB);

        summary.pending_reboot = false;
        summary.cpu_temp_tenths = Some(860);
        assert_eq!(accent_for_summary(&summary), icon::ERROR_RED_RGB);
    }

    #[test]
    fn toggle_label_tracks_window_visibility() {
        assert_eq!(toggle_label(true), "Hide Dashboard");
        assert_eq!(toggle_label(false), "Show Dashboard");
    }
}
