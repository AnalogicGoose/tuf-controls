pub mod autostart;
pub mod glass_engine;
pub mod glass_widget;
pub mod hotkey;
pub mod icon;
pub mod settings;
pub mod state;
pub mod theme;
pub mod tray;
pub mod view;

use std::time::Duration;

use iced::futures::SinkExt;
use iced::keyboard::{self, Key, Modifiers};
use iced::{Size, Subscription, Task, Theme, stream, window};
use ksni::TrayMethods;
use tokio::signal::unix::{SignalKind, signal};
use tuf_controls_core::battery;
use tuf_controls_core::error::HardwareError;
use tuf_controls_core::gpu::{self, GpuMode};
use tuf_controls_core::keyboard::{self as core_kbd, RgbState};
use tuf_controls_core::power;
use tuf_controls_core::profile::{self, PerformanceProfile};
use tuf_controls_core::update::{self, InstallOutcome, UpdateStatus};

use crate::state::{
    GuiState, HardwareSnapshot, Message, RGB_SWATCHES, ToastKind, TrayCommand, TrayHandle,
    UpdateModalState, clamp_battery_limit,
};
use crate::tray::TufTray;

pub use crate::state::GuiOptions;

/// Launch the cross-DE `iced` desktop GUI and optional `ksni` system tray.
pub fn run(options: GuiOptions) -> Result<(), HardwareError> {
    // Must run before Tokio or iced spawn threads so libglvnd never loads NVIDIA EGL
    // on hybrid laptops when the user enables Liquid Glass mode.
    glass_engine::pin_mesa_egl_if_hybrid();
    icon::ensure_xdg_desktop_entry();

    iced::daemon(move || boot(options), update, view::view)
        .title(title)
        .theme(theme)
        .subscription(subscription)
        .run()
        .map_err(|err| HardwareError::CommandFailed {
            command: "tuf-controls-gui".to_string(),
            message: err.to_string(),
        })
}

fn title(state: &GuiState, _window: window::Id) -> String {
    if state
        .snapshot
        .gpu
        .as_ref()
        .is_some_and(|g| g.pending_reboot)
    {
        format!("tuf-controls — {} (Reboot Pending)", state.laptop_model)
    } else {
        format!("tuf-controls — {}", state.laptop_model)
    }
}

fn theme(state: &GuiState, _window: window::Id) -> Theme {
    theme::app_theme(&state.settings)
}

fn dashboard_window_settings() -> window::Settings {
    window::Settings {
        size: Size::new(416.0, 576.0),
        min_size: Some(Size::new(380.0, 480.0)),
        resizable: true,
        exit_on_close_request: false,
        icon: icon::window_icon(),
        position: window::Position::Centered,
        platform_specific: window::settings::PlatformSpecific {
            application_id: "tuf-controls".to_string(),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn open_dashboard(state: &mut GuiState) -> Task<Message> {
    if let Some(id) = state.window_id {
        return window::gain_focus(id);
    }
    let (id, task) = window::open(dashboard_window_settings());
    state.window_id = Some(id);
    Task::batch([task.map(Message::WindowOpened), poll_snapshot_task()])
}

fn close_dashboard(state: &mut GuiState) -> Task<Message> {
    if let Some(id) = state.window_id.take() {
        window::close(id)
    } else {
        Task::none()
    }
}

fn poll_snapshot_task() -> Task<Message> {
    Task::perform(
        async {
            tokio::task::spawn_blocking(HardwareSnapshot::poll)
                .await
                .unwrap_or_else(|_| HardwareSnapshot::empty())
        },
        Message::SnapshotPolled,
    )
}

fn sync_tray_task(state: &mut GuiState) -> Task<Message> {
    let Some(handle) = state.tray_handle.clone() else {
        return Task::none();
    };
    let summary = state.tray_summary();
    if state.last_tray_summary.as_ref() == Some(&summary) {
        return Task::none();
    }
    state.last_tray_summary = Some(summary.clone());

    Task::perform(
        async move {
            let _ = handle
                .0
                .update(move |tray| {
                    tray.summary = summary;
                })
                .await;
        },
        |_| Message::TrayUpdated,
    )
}

fn shutdown_and_exit(state: &mut GuiState) -> Task<Message> {
    if state.quitting {
        return Task::none();
    }
    state.quitting = true;

    if let Some(handle) = state.tray_handle.take() {
        Task::perform(
            async move {
                handle.0.shutdown().await;
            },
            |_| Message::ShutdownComplete,
        )
    } else {
        iced::exit()
    }
}

fn check_updates_task(manual: bool) -> Task<Message> {
    Task::perform(
        async move {
            tokio::task::spawn_blocking(update::check_for_update)
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()))
        },
        move |result| Message::UpdateCheckFinished { manual, result },
    )
}

fn boot(options: GuiOptions) -> (GuiState, Task<Message>) {
    let mut state = GuiState::new(options);
    state.checking_update = true;
    let mut tasks = vec![poll_snapshot_task(), check_updates_task(false)];

    if !options.enable_tray || !options.start_minimized {
        tasks.push(open_dashboard(&mut state));
    }

    (state, Task::batch(tasks))
}

fn update(state: &mut GuiState, message: Message) -> Task<Message> {
    match message {
        Message::WindowOpened(id) => {
            state.window_id = Some(id);
            sync_tray_task(state)
        }
        Message::WindowCloseRequested(id) => {
            if state.tray_active {
                state.window_id = None;
                Task::batch([window::close(id), sync_tray_task(state)])
            } else {
                shutdown_and_exit(state)
            }
        }
        Message::WindowClosed(id) => {
            if state.window_id == Some(id) {
                state.window_id = None;
            }
            sync_tray_task(state)
        }
        Message::SignalReceived | Message::QuitRequested => shutdown_and_exit(state),
        Message::ShutdownComplete => iced::exit(),

        Message::TrayInitialized(Ok(handle)) => {
            state.tray_handle = Some(handle);
            state.tray_active = true;
            sync_tray_task(state)
        }
        Message::TrayInitialized(Err(err)) => {
            state.tray_handle = None;
            state.tray_active = false;
            if state.window_id.is_none() {
                state.set_toast(
                    ToastKind::Info,
                    format!("No system tray host detected ({err}); running standalone window"),
                );
                open_dashboard(state)
            } else {
                Task::none()
            }
        }
        Message::Tray(cmd) => handle_tray_command(state, cmd),
        Message::TrayUpdated => Task::none(),

        Message::Tick | Message::RefreshNow => {
            if matches!(message, Message::RefreshNow) {
                state.set_toast(ToastKind::Info, "Refreshed hardware telemetry");
            }
            poll_snapshot_task()
        }
        Message::SnapshotPolled(snapshot) => {
            state.snapshot = snapshot;
            sync_tray_task(state)
        }

        Message::SetProfile(target) => Task::perform(
            async move {
                tokio::task::spawn_blocking(move || profile::set_current_with_osd(target, false))
                    .await
                    .map_err(|e| e.to_string())?
                    .map(|()| target)
                    .map_err(|e| e.to_string())
            },
            Message::ProfileSet,
        ),
        Message::ProfileSet(Ok(_target)) => {
            state.toast = None;
            poll_snapshot_task()
        }
        Message::ProfileSet(Err(err)) => {
            state.set_toast(ToastKind::Error, err);
            Task::none()
        }

        Message::SetGpuMode(target) => {
            if state.gpu_switching {
                return Task::none();
            }
            state.gpu_switching = true;
            state.set_toast(
                ToastKind::Info,
                format!("Switching GPU mode to {target}..."),
            );

            Task::perform(
                async move {
                    let result = tokio::task::spawn_blocking(move || gpu::set_mode(target))
                        .await
                        .map_err(|e| e.to_string())
                        .and_then(|r| r.map_err(|e| e.to_string()));
                    (target, result)
                },
                |(target, result)| Message::GpuModeSet { target, result },
            )
        }
        Message::GpuModeSet { target, result } => {
            let should_poll = state.apply_gpu_outcome(target, result);
            if should_poll {
                poll_snapshot_task()
            } else {
                Task::none()
            }
        }

        Message::BatterySliderChanged(val) => {
            state.pending_battery_limit = Some(val);
            Task::none()
        }
        Message::BatterySliderReleased => {
            let Some(target) = state.pending_battery_limit.take() else {
                return Task::none();
            };
            apply_battery_limit_task(state, target)
        }
        Message::AdjustBatteryLimit(delta) => {
            let current = state.effective_battery_limit().unwrap_or(80);
            let next = clamp_battery_limit(current, delta);
            if next == current {
                state.set_toast(
                    ToastKind::Info,
                    format!("Battery limit already at {current}%"),
                );
                return Task::none();
            }
            apply_battery_limit_task(state, next)
        }
        Message::SetBatteryLimit(target) => apply_battery_limit_task(state, target),
        Message::BatteryLimitSet(Ok(_limit)) => {
            state.pending_battery_limit = None;
            state.toast = None;
            poll_snapshot_task()
        }
        Message::BatteryLimitSet(Err(err)) => {
            state.pending_battery_limit = None;
            state.set_toast(ToastKind::Error, err);
            Task::none()
        }

        Message::SetKbdBrightness(level) => apply_kbd_brightness_task(state, level),
        Message::AdjustKbdBrightness(delta) => {
            let Some(kbd) = state.snapshot.keyboard else {
                state.set_toast(ToastKind::Error, "Keyboard backlight unavailable");
                return Task::none();
            };
            let next = (i16::from(kbd.brightness) + i16::from(delta))
                .clamp(0, i16::from(kbd.max_brightness)) as u8;
            if next == kbd.brightness {
                return Task::none();
            }
            apply_kbd_brightness_task(state, next)
        }
        Message::KbdBrightnessSet(Ok(_)) => {
            state.toast = None;
            poll_snapshot_task()
        }
        Message::KbdBrightnessSet(Err(err)) => {
            state.set_toast(ToastKind::Error, err);
            Task::none()
        }

        Message::ToggleColorPicker => {
            state.color_picker_open = !state.color_picker_open;
            Task::none()
        }
        Message::SetRgbMode(mode) => {
            let mut next = state.effective_rgb_or_default();
            next.mode = mode;
            apply_rgb_task(next)
        }
        Message::SetRgbColor(color) => {
            state.color_picker_open = false;
            let mut next = state.effective_rgb_or_default();
            next.color = color;
            apply_rgb_task(next)
        }
        Message::SetRgbSpeed(speed) => {
            let mut next = state.effective_rgb_or_default();
            next.speed = speed;
            apply_rgb_task(next)
        }
        Message::CycleRgbColor => {
            let idx = state.swatch_index;
            state.swatch_index = (idx + 1) % RGB_SWATCHES.len();
            let mut next = state.effective_rgb_or_default();
            next.color = RGB_SWATCHES[idx].1;
            apply_rgb_task(next)
        }
        Message::RgbUpdated(Ok(rgb_state)) => {
            state.last_rgb = Some(rgb_state);
            state.toast = None;
            poll_snapshot_task()
        }
        Message::RgbUpdated(Err(err)) => {
            state.set_toast(ToastKind::Error, err);
            Task::none()
        }

        Message::RequestRebootModal(reason) => {
            state.open_reboot_modal(reason);
            Task::none()
        }
        Message::CancelReboot => {
            state.cancel_reboot_modal();
            Task::none()
        }
        Message::ConfirmReboot => {
            state.confirm_reboot = None;
            Task::perform(
                async {
                    tokio::task::spawn_blocking(power::reboot)
                        .await
                        .map_err(|e| e.to_string())?
                        .map_err(|e| e.to_string())
                },
                Message::RebootResult,
            )
        }
        Message::RebootResult(Ok(())) => shutdown_and_exit(state),
        Message::RebootResult(Err(err)) => {
            state.set_toast(ToastKind::Error, err);
            Task::none()
        }

        Message::CheckForUpdates { manual } => {
            if state.checking_update {
                return Task::none();
            }
            state.checking_update = true;
            if manual {
                state.set_toast(ToastKind::Info, "Checking GitHub for updates...");
            }
            check_updates_task(manual)
        }
        Message::UpdateCheckFinished { manual, result } => {
            state.checking_update = false;
            match result {
                Ok(UpdateStatus::UpdateAvailable { release, .. }) => {
                    let ver = release.version.clone();
                    state.available_update = Some((*release).clone());
                    if manual {
                        state.update_modal = Some(UpdateModalState::Available(*release));
                        state.toast = None;
                    } else {
                        state.set_toast(ToastKind::Info, format!("Update v{ver} available"));
                    }
                    sync_tray_task(state)
                }
                Ok(UpdateStatus::UpToDate { current, .. }) => {
                    state.available_update = None;
                    if manual {
                        state.set_toast(
                            ToastKind::Success,
                            format!("tuf-controls v{current} is up to date"),
                        );
                    }
                    sync_tray_task(state)
                }
                Err(err) => {
                    if manual {
                        state.set_toast(ToastKind::Error, err);
                    }
                    Task::none()
                }
            }
        }
        Message::OpenUpdateModal => {
            if let Some(release) = state.available_update.clone() {
                state.update_modal = Some(UpdateModalState::Available(release));
            }
            Task::none()
        }
        Message::CloseUpdateModal => {
            if !matches!(state.update_modal, Some(UpdateModalState::Installing(_))) {
                state.update_modal = None;
            }
            Task::none()
        }
        Message::StartInstallUpdate => {
            let Some(release) = state.available_update.clone() else {
                return Task::none();
            };
            state.update_modal = Some(UpdateModalState::Installing(release.clone()));
            Task::perform(
                async move {
                    tokio::task::spawn_blocking(move || update::install_release(&release))
                        .await
                        .map_err(|e| e.to_string())
                        .and_then(|r| r.map_err(|e| e.to_string()))
                },
                Message::UpdateInstallFinished,
            )
        }
        Message::UpdateInstallFinished(result) => match result {
            Ok(InstallOutcome::Installed { version, .. }) => {
                state.available_update = None;
                state.update_modal = Some(UpdateModalState::Installed(version));
                sync_tray_task(state)
            }
            Ok(InstallOutcome::ManualRequired {
                version,
                release_url,
                reason,
            }) => {
                state.update_modal = Some(UpdateModalState::Manual {
                    version,
                    url: release_url,
                    reason,
                });
                Task::none()
            }
            Err(err) => {
                state.update_modal = None;
                state.set_toast(ToastKind::Error, err);
                Task::none()
            }
        },
        Message::RestartApp => {
            if let Err(err) = update::restart_current_app() {
                state.update_modal = None;
                state.set_toast(ToastKind::Error, err.to_string());
                return Task::none();
            }
            shutdown_and_exit(state)
        }

        Message::ToggleRunOnStartup(enabled) => match autostart::set_enabled(enabled) {
            Ok(()) => {
                state.run_on_startup = enabled;
                state.toast = None;
                Task::none()
            }
            Err(err) => {
                state.set_toast(ToastKind::Error, format!("Autostart error: {err}"));
                Task::none()
            }
        },
        Message::HotkeyToggleWindow => {
            if let Some(id) = state.window_id {
                if state.tray_active {
                    let close_task = close_dashboard(state);
                    Task::batch([close_task, sync_tray_task(state)])
                } else {
                    window::gain_focus(id)
                }
            } else {
                let open_task = open_dashboard(state);
                Task::batch([open_task, sync_tray_task(state)])
            }
        }

        Message::OpenSettings => {
            state.settings_open = true;
            Task::none()
        }
        Message::CloseSettings => {
            if let Some(tint) = state.pending_glass_tint.take() {
                state.settings.glass_tint = tint.clamp(0.0, 1.0);
                state.settings.glass_profile = None;
                save_settings(state);
            }
            state.settings_open = false;
            Task::none()
        }
        Message::SetUiStyle(style) => {
            state.settings.ui_style = style;
            save_settings(state);
            Task::none()
        }
        Message::SetGlassAppearance(appearance) => {
            state.settings.glass_appearance = appearance;
            save_settings(state);
            Task::none()
        }
        Message::ApplyGoosicProfile(profile) => {
            state.pending_glass_tint = None;
            state.settings.apply_goosic_profile(profile);
            save_settings(state);
            Task::none()
        }
        Message::SetPanelPreset(preset) => {
            state.settings.panel_preset = preset;
            state.settings.glass_profile = None;
            save_settings(state);
            Task::none()
        }
        Message::SetControlPreset(preset) => {
            state.settings.control_preset = preset;
            state.settings.glass_profile = None;
            save_settings(state);
            Task::none()
        }
        Message::SetGlassTint(tint) => {
            state.pending_glass_tint = None;
            state.settings.glass_tint = tint.clamp(0.0, 1.0);
            state.settings.glass_profile = None;
            save_settings(state);
            Task::none()
        }
        Message::GlassTintChanged(tint) => {
            state.pending_glass_tint = Some(tint.clamp(0.0, 1.0));
            Task::none()
        }
        Message::GlassTintReleased => {
            if let Some(tint) = state.pending_glass_tint.take() {
                state.settings.glass_tint = tint;
                state.settings.glass_profile = None;
                save_settings(state);
            }
            Task::none()
        }
        Message::SetBackdropStyle(backdrop) => {
            state.settings.backdrop = backdrop;
            save_settings(state);
            Task::none()
        }
        Message::ToggleOpticalRefraction(enabled) => {
            state.settings.optical_refraction = enabled;
            save_settings(state);
            Task::none()
        }
        Message::ToggleReducedTransparency(enabled) => {
            state.settings.reduced_transparency = enabled;
            save_settings(state);
            Task::none()
        }
        Message::OpenUpdatesFromSettings => {
            state.settings_open = false;
            if state.available_update.is_some() {
                update(state, Message::OpenUpdateModal)
            } else {
                update(state, Message::CheckForUpdates { manual: true })
            }
        }
        Message::RequestRebootFromSettings => {
            state.settings_open = false;
            update(
                state,
                Message::RequestRebootModal("Manual system reboot requested.".to_string()),
            )
        }
        Message::ResetGuiSettings => {
            state.pending_glass_tint = None;
            state.settings = settings::GuiSettings::default();
            save_settings(state);
            Task::none()
        }

        Message::KeyPressed(event) => handle_key_event(state, event),
    }
}

fn save_settings(state: &mut GuiState) {
    if let Err(err) = state.settings.save() {
        state.set_toast(ToastKind::Error, format!("Settings save error: {err}"));
    }
}

fn handle_tray_command(state: &mut GuiState, cmd: TrayCommand) -> Task<Message> {
    match cmd {
        TrayCommand::ToggleWindow => {
            if state.window_id.is_some() {
                let close_task = close_dashboard(state);
                Task::batch([close_task, sync_tray_task(state)])
            } else {
                let open_task = open_dashboard(state);
                Task::batch([open_task, sync_tray_task(state)])
            }
        }
        TrayCommand::ShowWindow => {
            let open_task = open_dashboard(state);
            Task::batch([open_task, sync_tray_task(state)])
        }
        TrayCommand::HideWindow => {
            let close_task = close_dashboard(state);
            Task::batch([close_task, sync_tray_task(state)])
        }
        TrayCommand::SetProfile(target) => update(state, Message::SetProfile(target)),
        TrayCommand::SetGpuMode(target) => update(state, Message::SetGpuMode(target)),
        TrayCommand::SetBatteryLimit(limit) => update(state, Message::SetBatteryLimit(limit)),
        TrayCommand::OpenSettings => {
            state.settings_open = true;
            let open_task = open_dashboard(state);
            Task::batch([open_task, sync_tray_task(state)])
        }
        TrayCommand::CheckForUpdates => {
            let open_task = open_dashboard(state);
            let update_task = if state.available_update.is_some() {
                update(state, Message::OpenUpdateModal)
            } else {
                update(state, Message::CheckForUpdates { manual: true })
            };
            Task::batch([open_task, update_task, sync_tray_task(state)])
        }
        TrayCommand::RequestReboot => {
            state.open_reboot_modal("Reboot requested from system tray.");
            let open_task = open_dashboard(state);
            Task::batch([open_task, sync_tray_task(state)])
        }
        TrayCommand::Quit => shutdown_and_exit(state),
        TrayCommand::WatcherOffline => {
            state.tray_active = false;
            if state.window_id.is_none() {
                state.set_toast(
                    ToastKind::Info,
                    "System tray went offline; opened standalone window",
                );
                open_dashboard(state)
            } else {
                Task::none()
            }
        }
        TrayCommand::WatcherOnline => {
            state.tray_active = true;
            sync_tray_task(state)
        }
    }
}

fn apply_battery_limit_task(_state: &mut GuiState, target: u8) -> Task<Message> {
    Task::perform(
        async move {
            tokio::task::spawn_blocking(move || battery::set_charge_limit(target))
                .await
                .map_err(|e| e.to_string())?
                .map(|()| target)
                .map_err(|e| e.to_string())
        },
        Message::BatteryLimitSet,
    )
}

fn apply_kbd_brightness_task(state: &mut GuiState, level: u8) -> Task<Message> {
    let max = state.snapshot.keyboard.map_or(3, |k| k.max_brightness);
    Task::perform(
        async move {
            tokio::task::spawn_blocking(move || core_kbd::set_brightness_with_osd(level, false))
                .await
                .map_err(|e| e.to_string())?
                .map(|()| (level, max))
                .map_err(|e| e.to_string())
        },
        Message::KbdBrightnessSet,
    )
}

fn apply_rgb_task(next: RgbState) -> Task<Message> {
    Task::perform(
        async move {
            tokio::task::spawn_blocking(move || {
                core_kbd::set_rgb(next.mode, next.color, next.speed, true)
            })
            .await
            .map_err(|e| e.to_string())?
            .map(|()| next)
            .map_err(|e| e.to_string())
        },
        Message::RgbUpdated,
    )
}

fn handle_key_event(state: &mut GuiState, event: keyboard::Event) -> Task<Message> {
    let keyboard::Event::KeyPressed { key, modifiers, .. } = event else {
        return Task::none();
    };

    if modifiers.contains(Modifiers::CTRL)
        && let Key::Character(c) = &key
        && (c.eq_ignore_ascii_case("c") || c.eq_ignore_ascii_case("q"))
    {
        return shutdown_and_exit(state);
    }

    // Exclusive modal focus: ignore background hardware hotkeys while modal is open.
    if state.confirm_reboot.is_some() {
        match key {
            Key::Named(keyboard::key::Named::Enter) => {
                return update(state, Message::ConfirmReboot);
            }
            Key::Named(keyboard::key::Named::Escape) => {
                return update(state, Message::CancelReboot);
            }
            Key::Character(c) if c.eq_ignore_ascii_case("y") => {
                return update(state, Message::ConfirmReboot);
            }
            Key::Character(c) if c.eq_ignore_ascii_case("n") => {
                return update(state, Message::CancelReboot);
            }
            _ => return Task::none(),
        }
    }

    if let Some(modal) = &state.update_modal {
        match modal {
            UpdateModalState::Installing(_) => return Task::none(),
            UpdateModalState::Available(_) => match key {
                Key::Named(keyboard::key::Named::Enter) => {
                    return update(state, Message::StartInstallUpdate);
                }
                Key::Named(keyboard::key::Named::Escape) => {
                    return update(state, Message::CloseUpdateModal);
                }
                _ => return Task::none(),
            },
            UpdateModalState::Installed(_) => match key {
                Key::Named(keyboard::key::Named::Enter) => {
                    return update(state, Message::RestartApp);
                }
                Key::Named(keyboard::key::Named::Escape) => {
                    return update(state, Message::CloseUpdateModal);
                }
                _ => return Task::none(),
            },
            UpdateModalState::Manual { .. } => {
                if matches!(key, Key::Named(keyboard::key::Named::Escape)) {
                    return update(state, Message::CloseUpdateModal);
                }
                return Task::none();
            }
        }
    }

    if state.settings_open {
        if matches!(key, Key::Named(keyboard::key::Named::Escape)) {
            return update(state, Message::CloseSettings);
        }
        return Task::none();
    }

    if modifiers.contains(Modifiers::CTRL)
        && let Key::Character(c) = &key
        && c == ","
    {
        return update(state, Message::OpenSettings);
    }

    match key {
        Key::Named(keyboard::key::Named::Escape) => {
            if state.tray_active {
                let close_task = close_dashboard(state);
                Task::batch([close_task, sync_tray_task(state)])
            } else {
                shutdown_and_exit(state)
            }
        }
        Key::Named(keyboard::key::Named::ArrowLeft) => {
            update(state, Message::AdjustBatteryLimit(-5))
        }
        Key::Named(keyboard::key::Named::ArrowRight) => {
            update(state, Message::AdjustBatteryLimit(5))
        }
        Key::Character(c) => match c.as_str() {
            "q" => {
                if state.tray_active {
                    let close_task = close_dashboard(state);
                    Task::batch([close_task, sync_tray_task(state)])
                } else {
                    shutdown_and_exit(state)
                }
            }
            "r" => update(state, Message::RefreshNow),
            "R" => update(
                state,
                Message::RequestRebootModal("Manual reboot requested.".to_string()),
            ),
            "1" => update(state, Message::SetProfile(PerformanceProfile::Silent)),
            "2" => update(state, Message::SetProfile(PerformanceProfile::Balanced)),
            "3" => update(state, Message::SetProfile(PerformanceProfile::Turbo)),
            "e" => update(state, Message::SetGpuMode(GpuMode::Eco)),
            "s" => update(state, Message::SetGpuMode(GpuMode::Standard)),
            "u" => update(state, Message::SetGpuMode(GpuMode::Ultimate)),
            "-" => update(state, Message::AdjustBatteryLimit(-5)),
            "+" | "=" => update(state, Message::AdjustBatteryLimit(5)),
            "[" => update(state, Message::AdjustKbdBrightness(-1)),
            "]" => update(state, Message::AdjustKbdBrightness(1)),
            "g" => update(state, Message::CycleRgbColor),
            "," => update(state, Message::OpenSettings),
            _ => Task::none(),
        },
        _ => Task::none(),
    }
}

fn subscription(state: &GuiState) -> Subscription<Message> {
    let poll_interval = if state.window_id.is_some() {
        Duration::from_secs(1)
    } else {
        Duration::from_secs(5)
    };

    let mut subs = vec![
        iced::time::every(poll_interval).map(|_| Message::Tick),
        window::close_requests().map(Message::WindowCloseRequested),
        window::close_events().map(Message::WindowClosed),
        signal_subscription(),
        hotkey_subscription(),
    ];

    if state.window_id.is_some() {
        subs.push(keyboard::listen().map(Message::KeyPressed));
    }

    if state.options.enable_tray {
        subs.push(tray_subscription());
    }

    Subscription::batch(subs)
}

fn tray_subscription() -> Subscription<Message> {
    Subscription::run(tray_stream)
}

fn tray_stream() -> impl iced::futures::Stream<Item = Message> {
    stream::channel(32, async move |mut output| {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let tray = TufTray::new(GuiState::new(GuiOptions::default()).tray_summary(), tx);

        match tray.spawn().await {
            Ok(handle) => {
                let _ = output
                    .send(Message::TrayInitialized(Ok(TrayHandle(handle))))
                    .await;
                while let Some(cmd) = rx.recv().await {
                    if output.send(Message::Tray(cmd)).await.is_err() {
                        break;
                    }
                }
            }
            Err(err) => {
                let _ = output
                    .send(Message::TrayInitialized(Err(err.to_string())))
                    .await;
                std::future::pending::<()>().await;
            }
        }
    })
}

fn signal_subscription() -> Subscription<Message> {
    Subscription::run(signal_stream)
}

fn hotkey_subscription() -> Subscription<Message> {
    Subscription::run(hotkey_stream)
}

fn hotkey_stream() -> impl iced::futures::Stream<Item = Message> {
    stream::channel(8, async move |mut output| {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let opened = hotkey::spawn_listener(tx);
        if opened == 0 {
            std::future::pending::<()>().await;
            return;
        }
        while rx.recv().await.is_some() {
            if output.send(Message::HotkeyToggleWindow).await.is_err() {
                break;
            }
        }
    })
}

fn signal_stream() -> impl iced::futures::Stream<Item = Message> {
    stream::channel(4, async move |mut output| {
        let mut sigint = signal(SignalKind::interrupt()).ok();
        let mut sigterm = signal(SignalKind::terminate()).ok();

        tokio::select! {
            _ = async {
                if let Some(s) = sigint.as_mut() {
                    s.recv().await;
                } else {
                    std::future::pending::<()>().await;
                }
            } => {}
            _ = async {
                if let Some(s) = sigterm.as_mut() {
                    s.recv().await;
                } else {
                    std::future::pending::<()>().await;
                }
            } => {}
        }

        let _ = output.send(Message::SignalReceived).await;
    })
}
