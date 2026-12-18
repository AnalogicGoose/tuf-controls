use iced::widget::{button, column, container, mouse_area, row, slider, space, stack, text};
use iced::{Alignment, Border, Color, Element, Fill, Font, Shrink, window};
use tuf_controls_core::battery::{MAX_CHARGE_LIMIT, MIN_CHARGE_LIMIT};
use tuf_controls_core::gpu::{GpuMode, MuxMode};
use tuf_controls_core::profile::PerformanceProfile;

use crate::state::{GuiState, Message, RGB_PRESETS, ToastKind};
use crate::theme;

pub fn view(state: &GuiState, _window: window::Id) -> Element<'_, Message> {
    let dashboard = container(
        column![
            header_card(state),
            profile_card(state),
            gpu_card(state),
            keyboard_card(state),
            battery_card(state),
            toast_bar(state),
            footer_bar(state),
        ]
        .spacing(10),
    )
    .width(Fill)
    .height(Fill)
    .padding(14)
    .style(theme::canvas_container);

    if let Some(reason) = &state.confirm_reboot {
        stack![dashboard, reboot_modal(reason)].into()
    } else {
        dashboard.into()
    }
}

fn header_card(state: &GuiState) -> Element<'_, Message> {
    let brand_badge = container(text("◆ ANALOGIC GOOSE").size(11).font(Font::MONOSPACE))
        .padding([4, 8])
        .style(theme::brand_pill_container);

    let title = text(format!("tuf-controls v{}", env!("CARGO_PKG_VERSION")))
        .size(14)
        .color(theme::TEXT);

    let status_label = if state.tray_active {
        "Tray Active"
    } else {
        "Standalone"
    };
    let status_badge = container(text(status_label).size(11))
        .padding([3, 8])
        .style(theme::badge_container);

    let refresh_btn = button(text("↻ Refresh").size(12))
        .padding([5, 10])
        .style(theme::secondary_button)
        .on_press(Message::RefreshNow);

    container(
        row![
            brand_badge,
            title,
            space::horizontal(),
            status_badge,
            refresh_btn,
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .width(Fill)
    .padding([10, 12])
    .style(theme::header_card_container)
    .into()
}

fn section_header<'a>(
    number: &'a str,
    title: impl Into<String>,
    right_metric: Element<'a, Message>,
) -> Element<'a, Message> {
    let num_badge = container(text(number).size(11).font(Font::MONOSPACE))
        .padding([2, 7])
        .style(theme::badge_container);

    row![
        num_badge,
        text(title.into()).size(14).color(theme::TEXT),
        space::horizontal(),
        right_metric,
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn mode_tile<'a>(
    key_hint: &'a str,
    title: &'a str,
    subtitle: &'a str,
    active: bool,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    let title_line = if active {
        format!("● {title}")
    } else {
        format!("[{key_hint}] {title}")
    };

    let content = column![
        text(title_line)
            .size(13)
            .color(if active { theme::TEXT } else { theme::MUTED }),
        text(subtitle).size(11).color(theme::MUTED),
    ]
    .spacing(3)
    .align_x(Alignment::Center);

    let mut btn = button(container(content).width(Fill).center_x(Fill))
        .width(Fill)
        .padding([9, 6])
        .style(theme::tile_button(active));

    if let Some(msg) = on_press {
        btn = btn.on_press(msg);
    }

    btn.into()
}

fn profile_card(state: &GuiState) -> Element<'_, Message> {
    let active = state.snapshot.profile;
    let mode_label = match active {
        Some(p) => format!("Mode: {p}"),
        None => "Mode: Unavailable".to_string(),
    };

    let cpu_temp = state.snapshot.sensors.cpu_temp_c;
    let (temp_str, temp_color) = match cpu_temp {
        Some(t) if t >= 80.0 => (format!("⚠ {t:.1}°C"), theme::GOOSE_ROSE),
        Some(t) => (format!("{t:.1}°C"), theme::TEXT),
        None => ("--".to_string(), theme::MUTED),
    };
    let fan_str = state
        .snapshot
        .sensors
        .cpu_fan_rpm
        .map_or_else(|| "--".to_string(), |r| format!("{r:>4} RPM"));

    let metrics = row![
        text("CPU ").size(12).color(theme::MUTED),
        text(temp_str)
            .size(12)
            .font(Font::MONOSPACE)
            .color(temp_color),
        text(" · ").size(12).color(theme::MUTED),
        text(fan_str)
            .size(12)
            .font(Font::MONOSPACE)
            .color(theme::TEXT),
    ]
    .align_y(Alignment::Center);

    let tiles = row![
        mode_tile(
            "1",
            "Silent",
            "Quiet & cool",
            active == Some(PerformanceProfile::Silent),
            Some(Message::SetProfile(PerformanceProfile::Silent)),
        ),
        mode_tile(
            "2",
            "Balanced",
            "Daily driver",
            active == Some(PerformanceProfile::Balanced),
            Some(Message::SetProfile(PerformanceProfile::Balanced)),
        ),
        mode_tile(
            "3",
            "Turbo",
            "Max perf",
            active == Some(PerformanceProfile::Turbo),
            Some(Message::SetProfile(PerformanceProfile::Turbo)),
        ),
    ]
    .spacing(8);

    container(column![section_header("01", mode_label, metrics.into()), tiles].spacing(8))
        .width(Fill)
        .padding(12)
        .style(theme::card_container)
        .into()
}

fn gpu_card(state: &GuiState) -> Element<'_, Message> {
    let active_mode = state.snapshot.gpu.as_ref().map(|g| g.mode);
    let pending_reboot = state
        .snapshot
        .gpu
        .as_ref()
        .is_some_and(|g| g.pending_reboot);
    let mux_ultimate = state
        .snapshot
        .gpu
        .as_ref()
        .is_some_and(|g| g.mux == Some(MuxMode::Ultimate));

    let mode_label = match &state.snapshot.gpu {
        Some(g) => format!("GPU Mode: {}", g.mode),
        None => "GPU Mode: Unavailable".to_string(),
    };

    let (gpu_str, gpu_color) = match state.snapshot.sensors.gpu_temp_c {
        Some(t) => (format!("{t:.1}°C"), theme::TEXT),
        None => (state.snapshot.dgpu_power.to_string(), theme::GOOSE_VIOLET),
    };
    let fan_str = state
        .snapshot
        .sensors
        .gpu_fan_rpm
        .map_or_else(|| "--".to_string(), |r| format!("{r:>4} RPM"));

    let mut right_row = row![].spacing(6).align_y(Alignment::Center);
    if state.gpu_switching {
        right_row = right_row.push(
            container(text("Switching...").size(11))
                .padding([2, 6])
                .style(theme::pending_badge_container),
        );
    } else if pending_reboot {
        right_row = right_row.push(
            container(text("REBOOT PENDING").size(10).font(Font::MONOSPACE))
                .padding([2, 6])
                .style(theme::pending_badge_container),
        );
    }
    right_row = right_row
        .push(text("GPU ").size(12).color(theme::MUTED))
        .push(
            text(gpu_str)
                .size(12)
                .font(Font::MONOSPACE)
                .color(gpu_color),
        )
        .push(text(" · ").size(12).color(theme::MUTED))
        .push(
            text(fan_str)
                .size(12)
                .font(Font::MONOSPACE)
                .color(theme::TEXT),
        );

    let eco_sub = if mux_ultimate {
        "MUX locked"
    } else {
        "iGPU only"
    };

    let tiles = row![
        mode_tile(
            "E",
            "Eco",
            eco_sub,
            active_mode == Some(GpuMode::Eco),
            (!state.gpu_switching).then_some(Message::SetGpuMode(GpuMode::Eco)),
        ),
        mode_tile(
            "S",
            "Standard",
            "Hybrid Optimus",
            active_mode == Some(GpuMode::Standard),
            (!state.gpu_switching).then_some(Message::SetGpuMode(GpuMode::Standard)),
        ),
        mode_tile(
            "U",
            "Ultimate",
            "dGPU MUX",
            active_mode == Some(GpuMode::Ultimate),
            (!state.gpu_switching).then_some(Message::SetGpuMode(GpuMode::Ultimate)),
        ),
    ]
    .spacing(8);

    container(column![section_header("02", mode_label, right_row.into()), tiles].spacing(8))
        .width(Fill)
        .padding(12)
        .style(theme::card_container)
        .into()
}

fn keyboard_card(state: &GuiState) -> Element<'_, Message> {
    let bright_str = match state.snapshot.keyboard {
        Some(k) => format!(
            "{}/{} ({})",
            k.brightness,
            k.max_brightness,
            k.level_label()
        ),
        None => "Unavailable".to_string(),
    };

    let right_metric = text(bright_str)
        .size(12)
        .font(Font::MONOSPACE)
        .color(theme::TEXT);

    let levels = [(0u8, "Off"), (1, "Low"), (2, "Med"), (3, "High")];
    let mut bright_row = row![text("Brightness").size(12).color(theme::MUTED)].spacing(6);
    for (lvl, label) in levels {
        let active = state.snapshot.keyboard.is_some_and(|k| k.brightness == lvl);
        let enabled = state
            .snapshot
            .keyboard
            .is_some_and(|k| lvl <= k.max_brightness);
        let mut btn = button(text(label).size(12))
            .padding([5, 10])
            .style(theme::segmented_button(active));
        if enabled {
            btn = btn.on_press(Message::SetKbdBrightness(lvl));
        }
        bright_row = bright_row.push(btn);
    }

    let mut body = column![bright_row.align_y(Alignment::Center)].spacing(8);

    if let Some(kbd) = state.snapshot.keyboard {
        if kbd.supports_tuf_rgb {
            let active_rgb = state.active_rgb();
            let swatch_color = active_rgb.map_or(theme::GOOSE_BLUE, |rgb| {
                Color::from_rgb8(rgb.color.r, rgb.color.g, rgb.color.b)
            });

            let swatch = container(space().width(12).height(12)).style(move |_| container::Style {
                background: Some(iced::Background::Color(swatch_color)),
                border: Border {
                    color: theme::TEXT,
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..Default::default()
            });

            let rgb_text = active_rgb.map_or_else(|| "TUF RGB".to_string(), |r| r.to_string());

            let mut preset_row = row![
                swatch,
                text(rgb_text).size(12).color(theme::TEXT),
                space::horizontal(),
            ]
            .spacing(6)
            .align_y(Alignment::Center);

            for (idx, preset) in RGB_PRESETS.iter().enumerate() {
                let is_active = active_rgb.is_some_and(|cur| {
                    cur.mode == preset.mode
                        && cur.color == preset.color
                        && cur.speed == preset.speed
                });
                preset_row = preset_row.push(
                    button(text(preset.short_label).size(11))
                        .padding([4, 8])
                        .style(theme::segmented_button(is_active))
                        .on_press(Message::ApplyRgbPreset(idx)),
                );
            }

            body = body.push(preset_row);
        } else {
            body = body.push(
                text("Single-color keyboard backlight")
                    .size(12)
                    .color(theme::MUTED),
            );
        }
    }

    container(
        column![
            section_header("03", "Laptop Keyboard", right_metric.into()),
            body
        ]
        .spacing(8),
    )
    .width(Fill)
    .padding(12)
    .style(theme::card_container)
    .into()
}

fn battery_card(state: &GuiState) -> Element<'_, Message> {
    let limit_opt = state.effective_battery_limit();
    let header_title = match limit_opt {
        Some(pct) => format!("Battery Charge Limit: {pct}%"),
        None => "Battery Charge Limit: Unsupported".to_string(),
    };

    let status_str = match &state.snapshot.battery {
        Some(b) => format!("{}: {}% ({})", b.name, b.capacity_percent, b.status),
        None => "Battery unavailable".to_string(),
    };

    let right_metric = text(status_str)
        .size(12)
        .font(Font::MONOSPACE)
        .color(theme::MUTED);

    let limit_val = limit_opt.unwrap_or(80);
    let supported = state
        .snapshot
        .battery
        .as_ref()
        .is_some_and(|b| b.charge_limit_percent.is_some());

    let mut minus_btn = button(text("-5%").size(12))
        .padding([5, 9])
        .style(theme::secondary_button);
    let mut plus_btn = button(text("+5%").size(12))
        .padding([5, 9])
        .style(theme::secondary_button);
    if supported {
        minus_btn = minus_btn.on_press(Message::AdjustBatteryLimit(-5));
        plus_btn = plus_btn.on_press(Message::AdjustBatteryLimit(5));
    }

    let limit_slider = slider(
        MIN_CHARGE_LIMIT..=MAX_CHARGE_LIMIT,
        limit_val,
        Message::BatterySliderChanged,
    )
    .step(5u8)
    .on_release(Message::BatterySliderReleased)
    .style(theme::battery_slider);

    let controls_row = row![
        minus_btn,
        container(limit_slider).width(Fill),
        plus_btn,
        text(format!("{limit_val:>3}%"))
            .size(13)
            .font(Font::MONOSPACE)
            .color(theme::GOOSE_BLUE),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    container(
        column![
            section_header("04", header_title, right_metric.into()),
            controls_row,
        ]
        .spacing(8),
    )
    .width(Fill)
    .padding(12)
    .style(theme::card_container)
    .into()
}

fn toast_bar(state: &GuiState) -> Element<'_, Message> {
    let (prefix, message, color) = match &state.toast {
        Some(t) => match t.kind {
            ToastKind::Success => ("✓", t.message.as_str(), theme::SUCCESS),
            ToastKind::Info => ("ℹ", t.message.as_str(), theme::GOOSE_BLUE),
            ToastKind::Warning => ("⚠", t.message.as_str(), theme::GOOSE_VIOLET),
            ToastKind::Error => ("✗", t.message.as_str(), theme::GOOSE_ROSE),
        },
        None => ("◆", "Ready — live telemetry every 1s", theme::MUTED),
    };

    container(
        row![
            text(prefix).size(13).color(color),
            text(message).size(12).color(color),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .width(Fill)
    .padding([6, 10])
    .style(theme::card_container)
    .into()
}

fn footer_bar(state: &GuiState) -> Element<'_, Message> {
    let reboot_btn = button(text("Reboot...").size(12))
        .padding([6, 12])
        .style(theme::secondary_button)
        .on_press(Message::RequestRebootModal(
            "Manual system reboot requested.".to_string(),
        ));

    let mut actions = row![reboot_btn, space::horizontal()].spacing(8);

    if state.tray_active {
        actions = actions.push(
            button(text("Hide to Tray").size(12))
                .padding([6, 12])
                .style(theme::secondary_button)
                .on_press(Message::HideToTray),
        );
    }

    actions = actions.push(
        button(text("Quit").size(12))
            .padding([6, 12])
            .style(theme::danger_button)
            .on_press(Message::QuitRequested),
    );

    actions.width(Fill).align_y(Alignment::Center).into()
}

fn reboot_modal(reason: &str) -> Element<'_, Message> {
    let card = container(
        column![
            text("⚠ Reboot Required")
                .size(16)
                .color(theme::GOOSE_VIOLET),
            text(reason).size(13).color(theme::TEXT),
            text("Tip: if display backlight stops responding after a MUX switch, power off, unplug charger, and hold power button 40s.")
                .size(11)
                .color(theme::MUTED),
            row![
                space::horizontal(),
                button(text("[Esc] Later").size(12))
                    .padding([7, 14])
                    .style(theme::secondary_button)
                    .on_press(Message::CancelReboot),
                button(text("[Enter] Reboot Now").size(12))
                    .padding([7, 14])
                    .style(theme::primary_button)
                    .on_press(Message::ConfirmReboot),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(12),
    )
    .width(380)
    .height(Shrink)
    .padding(18)
    .style(theme::modal_card);

    // Absorb background clicks so the modal captures focus exclusively.
    mouse_area(
        container(card)
            .width(Fill)
            .height(Fill)
            .center_x(Fill)
            .center_y(Fill)
            .style(theme::modal_backdrop),
    )
    .on_press(Message::CancelReboot)
    .into()
}
