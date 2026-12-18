use iced::widget::{
    button, checkbox, column, container, mouse_area, pick_list, row, slider, space, stack, svg,
    text,
};
use iced::{Alignment, Border, Color, Element, Fill, Font, Shrink, window};
use tuf_controls_core::battery::{MAX_CHARGE_LIMIT, MIN_CHARGE_LIMIT};
use tuf_controls_core::gpu::GpuMode;
use tuf_controls_core::profile::PerformanceProfile;

use crate::icon;
use crate::state::{
    GuiState, Message, RGB_MODES, RGB_SPEEDS, RGB_SWATCHES, ToastKind, UpdateModalState,
};
use crate::theme;

pub fn view(state: &GuiState, _window: window::Id) -> Element<'_, Message> {
    let mut sections = column![
        mode_section(state),
        gpu_section(state),
        keyboard_section(state),
        battery_section(state),
    ]
    .spacing(14);

    if let Some(toast) = &state.toast {
        sections = sections.push(status_notice(toast.kind, &toast.message));
    }

    sections = sections.push(space::vertical());
    sections = sections.push(footer_section(state));

    let dashboard = container(sections)
        .width(Fill)
        .height(Fill)
        .padding(16)
        .style(theme::canvas_container);

    if let Some(reason) = &state.confirm_reboot {
        stack![dashboard, reboot_modal(reason)].into()
    } else if let Some(modal) = &state.update_modal {
        stack![dashboard, update_modal(modal)].into()
    } else {
        dashboard.into()
    }
}

fn mono_icon<'a>(bytes: &'static [u8], size: f32, color: Color) -> Element<'a, Message> {
    svg(svg::Handle::from_memory(bytes))
        .width(size)
        .height(size)
        .style(move |_theme, _status| svg::Style { color: Some(color) })
        .into()
}

fn mode_tile<'a>(
    icon_bytes: &'static [u8],
    label: &'a str,
    active: bool,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    let content_color = if active {
        theme::TEXT
    } else {
        theme::TEXT_SECONDARY
    };

    let content = column![
        mono_icon(icon_bytes, 20.0, content_color),
        text(label).size(12).color(content_color),
    ]
    .spacing(6)
    .align_x(Alignment::Center);

    let mut btn = button(
        container(content)
            .width(Fill)
            .height(Fill)
            .center_x(Fill)
            .center_y(Fill),
    )
    .width(Fill)
    .height(60)
    .padding([6, 4])
    .style(theme::tile_button(active));

    if let Some(msg) = on_press {
        btn = btn.on_press(msg);
    }

    btn.into()
}

fn mode_section(state: &GuiState) -> Element<'_, Message> {
    let active = state.snapshot.profile;
    let title = match active {
        Some(p) => format!("Mode: {p}"),
        None => "Mode: Unavailable".to_string(),
    };

    let cpu_temp = state.snapshot.sensors.cpu_temp_c;
    let (temp_str, temp_color) = match cpu_temp {
        Some(t) if t >= 85.0 => (format!("{t:.0}°C"), theme::ERROR),
        Some(t) => (format!("{t:.0}°C"), theme::TEXT_SECONDARY),
        None => ("--".to_string(), theme::MUTED),
    };
    let fan_str = state
        .snapshot
        .sensors
        .cpu_fan_rpm
        .map_or_else(|| "--".to_string(), |r| format!("{r}RPM"));

    let header = row![
        mono_icon(icon::SVG_GAUGE, 15.0, theme::TEXT),
        text(title).size(13).color(theme::TEXT),
        space::horizontal(),
        text("CPU: ").size(12).color(theme::MUTED),
        text(temp_str)
            .size(12)
            .font(Font::MONOSPACE)
            .color(temp_color),
        text(" Fan: ").size(12).color(theme::MUTED),
        text(fan_str)
            .size(12)
            .font(Font::MONOSPACE)
            .color(theme::TEXT_SECONDARY),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let tiles = row![
        mode_tile(
            icon::SVG_SILENT,
            "Silent",
            active == Some(PerformanceProfile::Silent),
            Some(Message::SetProfile(PerformanceProfile::Silent)),
        ),
        mode_tile(
            icon::SVG_BALANCED,
            "Balanced",
            active == Some(PerformanceProfile::Balanced),
            Some(Message::SetProfile(PerformanceProfile::Balanced)),
        ),
        mode_tile(
            icon::SVG_TURBO,
            "Turbo",
            active == Some(PerformanceProfile::Turbo),
            Some(Message::SetProfile(PerformanceProfile::Turbo)),
        ),
    ]
    .spacing(8);

    column![header, tiles].spacing(8).into()
}

fn gpu_section(state: &GuiState) -> Element<'_, Message> {
    let active_mode = state.snapshot.gpu.as_ref().map(|g| g.mode);
    let pending_reboot = state
        .snapshot
        .gpu
        .as_ref()
        .is_some_and(|g| g.pending_reboot);

    let title = match &state.snapshot.gpu {
        Some(g) => format!("GPU Mode: {}", g.mode),
        None => "GPU Mode: Unavailable".to_string(),
    };

    let (gpu_str, gpu_color) = match state.snapshot.sensors.gpu_temp_c {
        Some(t) => (format!("{t:.0}°C"), theme::TEXT_SECONDARY),
        None => (state.snapshot.dgpu_power.to_string(), theme::MUTED),
    };
    let fan_str = state
        .snapshot
        .sensors
        .gpu_fan_rpm
        .map_or_else(|| "--".to_string(), |r| format!("{r}RPM"));

    let mut header = row![
        mono_icon(icon::SVG_GPU, 15.0, theme::TEXT),
        text(title).size(13).color(theme::TEXT),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if state.gpu_switching {
        header = header.push(text("· Switching...").size(12).color(theme::ACCENT));
    } else if pending_reboot {
        header = header.push(text("· Reboot Pending").size(12).color(theme::WARNING));
    }

    header = header
        .push(space::horizontal())
        .push(text("GPU: ").size(12).color(theme::MUTED))
        .push(
            text(gpu_str)
                .size(12)
                .font(Font::MONOSPACE)
                .color(gpu_color),
        )
        .push(text(" Fan: ").size(12).color(theme::MUTED))
        .push(
            text(fan_str)
                .size(12)
                .font(Font::MONOSPACE)
                .color(theme::TEXT_SECONDARY),
        );

    let tiles = row![
        mode_tile(
            icon::SVG_ECO,
            "Eco",
            active_mode == Some(GpuMode::Eco),
            (!state.gpu_switching).then_some(Message::SetGpuMode(GpuMode::Eco)),
        ),
        mode_tile(
            icon::SVG_STANDARD,
            "Standard",
            active_mode == Some(GpuMode::Standard),
            (!state.gpu_switching).then_some(Message::SetGpuMode(GpuMode::Standard)),
        ),
        mode_tile(
            icon::SVG_ULTIMATE,
            "Ultimate",
            active_mode == Some(GpuMode::Ultimate),
            (!state.gpu_switching).then_some(Message::SetGpuMode(GpuMode::Ultimate)),
        ),
    ]
    .spacing(8);

    column![header, tiles].spacing(8).into()
}

fn keyboard_section(state: &GuiState) -> Element<'_, Message> {
    let levels = [(0u8, "Off"), (1, "1"), (2, "2"), (3, "3")];
    let mut header = row![
        mono_icon(icon::SVG_KEYBOARD, 15.0, theme::TEXT),
        text("Laptop Keyboard").size(13).color(theme::TEXT),
        space::horizontal(),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    for (lvl, label) in levels {
        let active = state.snapshot.keyboard.is_some_and(|k| k.brightness == lvl);
        let enabled = state
            .snapshot
            .keyboard
            .is_some_and(|k| lvl <= k.max_brightness);
        let mut btn = button(text(label).size(11))
            .padding([3, 8])
            .style(theme::brightness_button(active));
        if enabled {
            btn = btn.on_press(Message::SetKbdBrightness(lvl));
        }
        header = header.push(btn);
    }

    let mut section = column![header].spacing(8);

    if let Some(kbd) = state.snapshot.keyboard
        && kbd.supports_tuf_rgb
    {
        let rgb = state.effective_rgb_or_default();
        let swatch_color = Color::from_rgb8(rgb.color.r, rgb.color.g, rgb.color.b);

        let mode_picker = pick_list(&RGB_MODES[..], Some(rgb.mode), Message::SetRgbMode)
            .width(Fill)
            .padding([6, 10])
            .text_size(12)
            .style(theme::mode_pick_list)
            .menu_style(theme::mode_pick_list_menu);

        let color_square =
            container(space().width(13).height(13)).style(move |_| container::Style {
                background: Some(iced::Background::Color(swatch_color)),
                border: Border {
                    color: theme::BORDER,
                    width: 1.0,
                    radius: 2.0.into(),
                },
                ..Default::default()
            });

        let color_btn = button(
            row![
                text("Color").size(12).color(theme::TEXT),
                space::horizontal(),
                color_square
            ]
            .align_y(Alignment::Center)
            .width(Fill),
        )
        .width(Fill)
        .height(32)
        .padding([6, 10])
        .style(theme::flat_button)
        .on_press(Message::ToggleColorPicker);

        let speed_picker = pick_list(&RGB_SPEEDS[..], Some(rgb.speed), Message::SetRgbSpeed)
            .width(Fill)
            .padding([6, 10])
            .text_size(12)
            .style(theme::mode_pick_list)
            .menu_style(theme::mode_pick_list_menu);

        section = section.push(
            row![mode_picker, color_btn, speed_picker]
                .spacing(8)
                .align_y(Alignment::Center),
        );

        if state.color_picker_open {
            let mut swatches = row![].spacing(6).align_y(Alignment::Center);
            for &(_name, col) in RGB_SWATCHES {
                let is_selected = rgb.color == col;
                let c = Color::from_rgb8(col.r, col.g, col.b);
                let chip = button(space().width(Fill).height(18))
                    .width(Fill)
                    .padding(0)
                    .style(move |_theme, _status| button::Style {
                        background: Some(iced::Background::Color(c)),
                        border: Border {
                            color: if is_selected {
                                theme::TEXT
                            } else {
                                theme::BORDER
                            },
                            width: if is_selected { 2.0 } else { 1.0 },
                            radius: 4.0.into(),
                        },
                        ..Default::default()
                    })
                    .on_press(Message::SetRgbColor(col));
                swatches = swatches.push(chip);
            }
            section = section.push(swatches);
        }
    }

    section.into()
}

fn battery_section(state: &GuiState) -> Element<'_, Message> {
    let limit_opt = state.effective_battery_limit();
    let title = match limit_opt {
        Some(pct) => format!("Battery Charge Limit: {pct}%"),
        None => "Battery Charge Limit: Unsupported".to_string(),
    };

    let status_str = match &state.snapshot.battery {
        Some(b) => format!("{}: {}%", b.status, b.capacity_percent),
        None => "Unavailable".to_string(),
    };

    let header = row![
        mono_icon(icon::SVG_BATTERY, 15.0, theme::TEXT),
        text(title).size(13).color(theme::TEXT),
        space::horizontal(),
        text(status_str)
            .size(12)
            .font(Font::MONOSPACE)
            .color(theme::TEXT_SECONDARY),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let limit_val = limit_opt.unwrap_or(80);
    let supported = state
        .snapshot
        .battery
        .as_ref()
        .is_some_and(|b| b.charge_limit_percent.is_some());

    let limit_slider = slider(
        MIN_CHARGE_LIMIT..=MAX_CHARGE_LIMIT,
        limit_val,
        Message::BatterySliderChanged,
    )
    .step(5u8)
    .on_release(Message::BatterySliderReleased)
    .style(theme::battery_slider);

    let mut full_btn = button(text("100%").size(11).font(Font::MONOSPACE))
        .padding([4, 8])
        .style(theme::flat_button);
    if supported {
        full_btn = full_btn.on_press(Message::SetBatteryLimit(100));
    }

    let slider_row = row![container(limit_slider).width(Fill), full_btn]
        .spacing(10)
        .align_y(Alignment::Center);

    let startup_checkbox = checkbox(state.run_on_startup)
        .label("Run on Startup")
        .on_toggle(Message::ToggleRunOnStartup)
        .size(16)
        .spacing(8)
        .text_size(12)
        .style(theme::ghelper_checkbox);

    column![header, slider_row, startup_checkbox]
        .spacing(8)
        .into()
}

fn status_notice(kind: ToastKind, message: &str) -> Element<'_, Message> {
    let color = match kind {
        ToastKind::Success => theme::SUCCESS,
        ToastKind::Info => theme::TEXT_SECONDARY,
        ToastKind::Warning => theme::WARNING,
        ToastKind::Error => theme::ERROR,
    };

    text(message).size(11).color(color).into()
}

fn footer_section(state: &GuiState) -> Element<'_, Message> {
    let meta_left = text(format!("Version: {}", env!("CARGO_PKG_VERSION")))
        .size(11)
        .color(theme::MUTED);
    let meta_right = text(if state.tray_active {
        "Tray active"
    } else {
        "Standalone"
    })
    .size(11)
    .color(theme::MUTED);

    let meta_row = row![meta_left, space::horizontal(), meta_right].align_y(Alignment::Center);

    let refresh_btn = footer_button(icon::SVG_REFRESH, "Refresh", Message::RefreshNow);

    let (update_label, update_highlighted, update_msg) = match &state.available_update {
        Some(rel) => (
            format!("v{}", rel.version),
            true,
            Some(Message::OpenUpdateModal),
        ),
        None if state.checking_update => ("Checking".to_string(), false, None),
        None => (
            "Updates".to_string(),
            false,
            Some(Message::CheckForUpdates { manual: true }),
        ),
    };
    let updates_btn = footer_update_button(&update_label, update_highlighted, update_msg);

    let reboot_btn = footer_button(
        icon::SVG_REBOOT,
        "Reboot",
        Message::RequestRebootModal("Manual system reboot requested.".to_string()),
    );
    let quit_btn = footer_button(icon::SVG_QUIT, "Quit", Message::QuitRequested);

    let buttons_row = row![refresh_btn, updates_btn, reboot_btn, quit_btn].spacing(8);

    column![meta_row, buttons_row].spacing(8).into()
}

fn footer_button<'a>(
    icon_bytes: &'static [u8],
    label: &'a str,
    on_press: Message,
) -> Element<'a, Message> {
    button(
        row![
            mono_icon(icon_bytes, 14.0, theme::TEXT_SECONDARY),
            text(label).size(12).color(theme::TEXT),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .width(Fill)
    .height(32)
    .padding([6, 8])
    .style(theme::flat_button)
    .on_press(on_press)
    .into()
}

fn footer_update_button<'a>(
    label: &str,
    highlighted: bool,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    let icon_color = if highlighted {
        theme::ACCENT
    } else {
        theme::TEXT_SECONDARY
    };
    let mut btn = button(
        row![
            mono_icon(icon::SVG_UPDATE, 14.0, icon_color),
            text(label.to_string()).size(12).color(theme::TEXT),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .width(Fill)
    .height(32)
    .padding([6, 8])
    .style(theme::brightness_button(highlighted));

    if let Some(msg) = on_press {
        btn = btn.on_press(msg);
    }

    btn.into()
}

fn reboot_modal(reason: &str) -> Element<'_, Message> {
    let card = container(
        column![
            text("Reboot Required").size(15).color(theme::TEXT),
            text(reason).size(12).color(theme::TEXT_SECONDARY),
            text("Tip: if display backlight stops responding after a MUX switch, power off, unplug charger, and hold power button 40s.")
                .size(11)
                .color(theme::MUTED),
            row![
                space::horizontal(),
                button(text("Later").size(12))
                    .padding([6, 14])
                    .style(theme::flat_button)
                    .on_press(Message::CancelReboot),
                button(text("Reboot Now").size(12))
                    .padding([6, 14])
                    .style(theme::primary_button)
                    .on_press(Message::ConfirmReboot),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(10),
    )
    .width(340)
    .height(Shrink)
    .padding(16)
    .style(theme::modal_card);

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

fn update_modal(modal: &UpdateModalState) -> Element<'_, Message> {
    let body: Element<'_, Message> = match modal {
        UpdateModalState::Available(release) => {
            let mut col = column![
                text(format!(
                    "Update Available: v{} → v{}",
                    tuf_controls_core::update::CURRENT_VERSION,
                    release.version
                ))
                .size(15)
                .color(theme::TEXT),
            ]
            .spacing(10);

            if !release.notes.is_empty() {
                let preview: String = release.notes.chars().take(240).collect();
                col = col.push(text(preview).size(12).color(theme::TEXT_SECONDARY));
            }

            col = col.push(
                row![
                    space::horizontal(),
                    button(text("Later").size(12))
                        .padding([6, 14])
                        .style(theme::flat_button)
                        .on_press(Message::CloseUpdateModal),
                    button(text("Update Now").size(12))
                        .padding([6, 14])
                        .style(theme::primary_button)
                        .on_press(Message::StartInstallUpdate),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
            col.into()
        }
        UpdateModalState::Installing(release) => column![
            text(format!("Updating to v{}...", release.version))
                .size(15)
                .color(theme::TEXT),
            text("Downloading release archive and verifying SHA-256 checksum...")
                .size(12)
                .color(theme::TEXT_SECONDARY),
        ]
        .spacing(10)
        .into(),
        UpdateModalState::Installed(version) => column![
            text(format!("Updated to v{version}"))
                .size(15)
                .color(theme::SUCCESS),
            text("Restart tuf-controls to run the new version.")
                .size(12)
                .color(theme::TEXT_SECONDARY),
            row![
                space::horizontal(),
                button(text("Later").size(12))
                    .padding([6, 14])
                    .style(theme::flat_button)
                    .on_press(Message::CloseUpdateModal),
                button(text("Restart Now").size(12))
                    .padding([6, 14])
                    .style(theme::primary_button)
                    .on_press(Message::RestartApp),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(10)
        .into(),
        UpdateModalState::Manual {
            version,
            url,
            reason,
        } => column![
            text(format!("Update v{version} Available"))
                .size(15)
                .color(theme::TEXT),
            text(reason.clone()).size(12).color(theme::TEXT_SECONDARY),
            text(url.clone()).size(11).color(theme::ACCENT),
            row![
                space::horizontal(),
                button(text("Close").size(12))
                    .padding([6, 14])
                    .style(theme::flat_button)
                    .on_press(Message::CloseUpdateModal),
            ],
        ]
        .spacing(10)
        .into(),
    };

    let card = container(body)
        .width(340)
        .height(Shrink)
        .padding(16)
        .style(theme::modal_card);

    let dismiss_msg = match modal {
        UpdateModalState::Installing(_) => None,
        _ => Some(Message::CloseUpdateModal),
    };

    let backdrop = container(card)
        .width(Fill)
        .height(Fill)
        .center_x(Fill)
        .center_y(Fill)
        .style(theme::modal_backdrop);

    if let Some(msg) = dismiss_msg {
        mouse_area(backdrop).on_press(msg).into()
    } else {
        backdrop.into()
    }
}
