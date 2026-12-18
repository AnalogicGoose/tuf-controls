pub mod icon;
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
use tuf_controls_core::keyboard as core_kbd;
use tuf_controls_core::power;
use tuf_controls_core::profile::{self, PerformanceProfile};

use crate::state::{
    GuiState, HardwareSnapshot, Message, RGB_PRESETS, ToastKind, TrayCommand, TrayHandle,
    clamp_battery_limit,
};
use crate::tray::TufTray;

pub use crate::state::GuiOptions;

/// Launch the cross-DE `iced` desktop GUI and optional `ksni` system tray.
pub fn run(options: GuiOptions) -> Result<(), HardwareError> {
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
        "tuf-controls · Reboot Pending".to_string()
    } else {
        "tuf-controls".to_string()
    }
}

fn theme(_state: &GuiState, _window: window::Id) -> Theme {
    theme::app_theme()
}

fn dashboard_window_settings() -> window::Settings {
    window::Settings {
        size: Size::new(470.0, 660.0),
        min_size: Some(Size::new(430.0, 600.0)),
        resizable: true,
        exit_on_close_request: false,
        icon: icon::window_icon(),
        position: window::Position::Centered,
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

fn boot(options: GuiOptions) -> (GuiState, Task<Message>) {
    let mut state = GuiState::new(options);
    let mut tasks = vec![poll_snapshot_task()];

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
        Message::HideToTray => {
            if state.tray_active {
                let close_task = close_dashboard(state);
                Task::batch([close_task, sync_tray_task(state)])
            } else {
                Task::none()
            }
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
        Message::ProfileSet(Ok(target)) => {
            state.set_toast(ToastKind::Success, format!("Mode switched to {target}"));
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
        Message::BatteryLimitSet(Ok(limit)) => {
            state.pending_battery_limit = None;
            state.set_toast(
                ToastKind::Success,
                format!("Battery charge limit set to {limit}%"),
            );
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
        Message::KbdBrightnessSet(Ok((level, max))) => {
            state.set_toast(
                ToastKind::Success,
                format!("Keyboard brightness: {level}/{max}"),
            );
            poll_snapshot_task()
        }
        Message::KbdBrightnessSet(Err(err)) => {
            state.set_toast(ToastKind::Error, err);
            Task::none()
        }

        Message::ApplyRgbPreset(idx) => apply_rgb_preset_task(state, idx),
        Message::CycleRgbPreset => {
            let idx = state.rgb_preset_index;
            state.rgb_preset_index = (idx + 1) % RGB_PRESETS.len();
            apply_rgb_preset_task(state, idx)
        }
        Message::RgbPresetApplied(Ok((name, rgb_state))) => {
            state.last_rgb = Some(rgb_state);
            state.set_toast(ToastKind::Success, format!("Keyboard RGB: {name}"));
            poll_snapshot_task()
        }
        Message::RgbPresetApplied(Err(err)) => {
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

        Message::KeyPressed(event) => handle_key_event(state, event),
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

fn apply_rgb_preset_task(state: &mut GuiState, idx: usize) -> Task<Message> {
    let Some(preset) = RGB_PRESETS.get(idx).copied() else {
        return Task::none();
    };
    state.rgb_preset_index = (idx + 1) % RGB_PRESETS.len();

    Task::perform(
        async move {
            tokio::task::spawn_blocking(move || {
                core_kbd::set_rgb(preset.mode, preset.color, preset.speed, true)
            })
            .await
            .map_err(|e| e.to_string())?
            .map(|()| {
                (
                    preset.name,
                    core_kbd::RgbState {
                        mode: preset.mode,
                        color: preset.color,
                        speed: preset.speed,
                    },
                )
            })
            .map_err(|e| e.to_string())
        },
        Message::RgbPresetApplied,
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

    match key {
        Key::Named(keyboard::key::Named::Escape) => {
            if state.tray_active {
                update(state, Message::HideToTray)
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
                    update(state, Message::HideToTray)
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
            "g" => update(state, Message::CycleRgbPreset),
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
