use iced::widget::{
    button, checkbox, column, container, mouse_area, pick_list, row, scrollable, slider, space,
    stack, svg, text,
};
use iced::{Alignment, Border, Color, Element, Fill, Font, Shrink, window};
use spark_glass::GlassPreset;
use tuf_controls_core::battery::{MAX_CHARGE_LIMIT, MIN_CHARGE_LIMIT};
use tuf_controls_core::gpu::GpuMode;
use tuf_controls_core::profile::PerformanceProfile;

use crate::glass_engine::GlassRenderParams;
use crate::glass_widget::{GlassBackdrop, GlassFrame};
use crate::icon;
use crate::settings::{
    GlassAppearance, GlassBackdropStyle, GlassPresetChoice, GoosicGlassProfile, UiStyle,
};
use crate::state::{
    GuiState, Message, RGB_MODES, RGB_SPEEDS, RGB_SWATCHES, ToastKind, UpdateModalState,
};
use crate::theme::{self, UiPalette};

fn glass_params(state: &GuiState) -> GlassRenderParams {
    let rgb = state.effective_rgb_or_default().color;
    GlassRenderParams {
        backdrop: state.settings.backdrop,
        dark_mode: state.settings.glass_appearance.is_dark(),
        tint_pct: (state.settings.glass_tint.clamp(0.0, 1.0) * 100.0).round() as u8,
        optical_refraction: state.settings.optical_refraction,
        reduced_transparency: state.settings.reduced_transparency,
        rgb_accent: [rgb.r, rgb.g, rgb.b],
    }
}

fn preview_glass_params(state: &GuiState) -> GlassRenderParams {
    let mut params = glass_params(state);
    if let Some(tint) = state.pending_glass_tint {
        params.tint_pct = (tint.clamp(0.0, 1.0) * 100.0).round() as u8;
    }
    params
}

fn control_button_radius(state: &GuiState) -> f32 {
    match state.settings.control_preset {
        GlassPresetChoice::PlayerPill
        | GlassPresetChoice::SearchPill
        | GlassPresetChoice::SegmentedPill
        | GlassPresetChoice::Capsule
        | GlassPresetChoice::Circle
        | GlassPresetChoice::ClearCapsule
        | GlassPresetChoice::ClearCircle => 16.0,
        GlassPresetChoice::PlayerStacked => 10.0,
        GlassPresetChoice::Card => 7.0,
        GlassPresetChoice::Sidebar
        | GlassPresetChoice::SidebarOverlay
        | GlassPresetChoice::SidePanel => 4.0,
    }
}

fn wrap_panel<'a>(
    state: &'a GuiState,
    params: GlassRenderParams,
    preset: GlassPreset,
    accent: Color,
    inner: Element<'a, Message>,
) -> Element<'a, Message> {
    GlassFrame::new(inner, state.glass_engine.clone(), params, preset)
        .width(Fill)
        .padding([10, 12])
        .max_radius(18.0)
        .accent(accent)
        .into()
}

pub fn view(state: &GuiState, _window: window::Id) -> Element<'_, Message> {
    let p = UiPalette::for_settings(&state.settings);

    let dashboard: Element<'_, Message> = if p.is_glass {
        let params = glass_params(state);
        let panel_preset = state.settings.panel_preset.to_spark_preset();

        let mut sections = column![
            wrap_panel(
                state,
                params,
                panel_preset,
                p.accent,
                mode_section(state, p)
            ),
            wrap_panel(state, params, panel_preset, p.accent, gpu_section(state, p)),
            wrap_panel(
                state,
                params,
                panel_preset,
                p.accent,
                keyboard_section(state, p),
            ),
            wrap_panel(
                state,
                params,
                panel_preset,
                p.accent,
                battery_section(state, p),
            ),
        ]
        .spacing(8);

        if let Some(toast) = &state.toast {
            sections = sections.push(wrap_panel(
                state,
                params,
                panel_preset,
                p.accent,
                status_notice(toast.kind, &toast.message, p),
            ));
        }

        sections = sections.push(space::vertical().height(2));
        sections = sections.push(
            GlassFrame::new(
                footer_section(state, p),
                state.glass_engine.clone(),
                params,
                panel_preset,
            )
            .width(Fill)
            .padding([10, 12])
            .max_radius(16.0)
            .accent(p.accent),
        );

        let backdrop = GlassBackdrop::new(
            state.glass_engine.clone(),
            params.backdrop,
            params.dark_mode,
            params.rgb_accent,
        );

        let content = scrollable(container(sections).width(Fill).padding(10))
            .width(Fill)
            .height(Fill);

        stack![backdrop, content].into()
    } else {
        let mut sections = column![
            mode_section(state, p),
            gpu_section(state, p),
            keyboard_section(state, p),
            battery_section(state, p),
        ]
        .spacing(14);

        if let Some(toast) = &state.toast {
            sections = sections.push(status_notice(toast.kind, &toast.message, p));
        }

        sections = sections.push(space::vertical());
        sections = sections.push(footer_section(state, p));

        container(sections)
            .width(Fill)
            .height(Fill)
            .padding(16)
            .style(theme::canvas_container)
            .into()
    };

    if let Some(reason) = &state.confirm_reboot {
        stack![dashboard, reboot_modal(state, reason, p)].into()
    } else if let Some(modal) = &state.update_modal {
        stack![dashboard, update_modal(state, modal, p)].into()
    } else if state.settings_open {
        stack![dashboard, settings_modal(state, p)].into()
    } else {
        dashboard
    }
}

fn mono_icon<'a>(bytes: &'static [u8], size: f32, color: Color) -> Element<'a, Message> {
    svg(svg::Handle::from_memory(bytes))
        .width(size)
        .height(size)
        .style(move |_theme, _status| svg::Style { color: Some(color) })
        .into()
}

fn styled_tile_button<'a>(
    active: bool,
    p: UiPalette,
    content: Element<'a, Message>,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    let mut btn = button(content).width(Fill).height(60).padding([6, 4]);
    if p.is_glass {
        btn = btn.style(theme::glass_tile_button(active, p.is_dark));
    } else {
        btn = btn.style(theme::tile_button(active));
    }
    if let Some(msg) = on_press {
        btn = btn.on_press(msg);
    }
    btn.into()
}

fn styled_flat_button<'a>(
    p: UiPalette,
    content: impl Into<Element<'a, Message>>,
    padding: [u16; 2],
) -> button::Button<'a, Message> {
    let btn = button(content).padding(padding);
    if p.is_glass {
        btn.style(theme::glass_flat_button(p.is_dark))
    } else {
        btn.style(theme::flat_button)
    }
}

fn styled_highlight_button<'a>(
    active: bool,
    p: UiPalette,
    content: impl Into<Element<'a, Message>>,
    padding: [u16; 2],
) -> button::Button<'a, Message> {
    let btn = button(content).padding(padding);
    if p.is_glass {
        btn.style(theme::glass_brightness_button(active, p.is_dark))
    } else {
        btn.style(theme::brightness_button(active))
    }
}

fn mode_tile<'a>(
    icon_bytes: &'static [u8],
    label: &'a str,
    active: bool,
    on_press: Option<Message>,
    p: UiPalette,
) -> Element<'a, Message> {
    let content_color = if active { p.text } else { p.text_secondary };

    let content = column![
        mono_icon(icon_bytes, 20.0, content_color),
        text(label).size(12).color(content_color),
    ]
    .spacing(6)
    .align_x(Alignment::Center);

    styled_tile_button(
        active,
        p,
        container(content)
            .width(Fill)
            .height(Fill)
            .center_x(Fill)
            .center_y(Fill)
            .into(),
        on_press,
    )
}

fn mode_section(state: &GuiState, p: UiPalette) -> Element<'_, Message> {
    let active = state.snapshot.profile;
    let title = match active {
        Some(prof) => format!("Mode: {prof}"),
        None => "Mode: Unavailable".to_string(),
    };

    let cpu_temp = state.snapshot.sensors.cpu_temp_c;
    let (temp_str, temp_color) = match cpu_temp {
        Some(t) if t >= 85.0 => (format!("{t:.0}°C"), p.error),
        Some(t) => (format!("{t:.0}°C"), p.text_secondary),
        None => ("--".to_string(), p.muted),
    };
    let fan_str = state
        .snapshot
        .sensors
        .cpu_fan_rpm
        .map_or_else(|| "--".to_string(), |r| format!("{r}RPM"));

    let header = row![
        mono_icon(icon::SVG_GAUGE, 15.0, p.text),
        text(title).size(13).color(p.text),
        space::horizontal(),
        text("CPU: ").size(12).color(p.muted),
        text(temp_str)
            .size(12)
            .font(Font::MONOSPACE)
            .color(temp_color),
        text(" Fan: ").size(12).color(p.muted),
        text(fan_str)
            .size(12)
            .font(Font::MONOSPACE)
            .color(p.text_secondary),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let tiles = row![
        mode_tile(
            icon::SVG_SILENT,
            "Silent",
            active == Some(PerformanceProfile::Silent),
            Some(Message::SetProfile(PerformanceProfile::Silent)),
            p,
        ),
        mode_tile(
            icon::SVG_BALANCED,
            "Balanced",
            active == Some(PerformanceProfile::Balanced),
            Some(Message::SetProfile(PerformanceProfile::Balanced)),
            p,
        ),
        mode_tile(
            icon::SVG_TURBO,
            "Turbo",
            active == Some(PerformanceProfile::Turbo),
            Some(Message::SetProfile(PerformanceProfile::Turbo)),
            p,
        ),
    ]
    .spacing(8);

    column![header, tiles].spacing(8).into()
}

fn gpu_section(state: &GuiState, p: UiPalette) -> Element<'_, Message> {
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
        Some(t) => (format!("{t:.0}°C"), p.text_secondary),
        None => (state.snapshot.dgpu_power.to_string(), p.muted),
    };
    let fan_str = state
        .snapshot
        .sensors
        .gpu_fan_rpm
        .map_or_else(|| "--".to_string(), |r| format!("{r}RPM"));

    let mut header = row![
        mono_icon(icon::SVG_GPU, 15.0, p.text),
        text(title).size(13).color(p.text),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if state.gpu_switching {
        header = header.push(text("· Switching...").size(12).color(p.accent));
    } else if pending_reboot {
        header = header.push(text("· Reboot Pending").size(12).color(p.warning));
    }

    header = header
        .push(space::horizontal())
        .push(text("GPU: ").size(12).color(p.muted))
        .push(
            text(gpu_str)
                .size(12)
                .font(Font::MONOSPACE)
                .color(gpu_color),
        )
        .push(text(" Fan: ").size(12).color(p.muted))
        .push(
            text(fan_str)
                .size(12)
                .font(Font::MONOSPACE)
                .color(p.text_secondary),
        );

    let tiles = row![
        mode_tile(
            icon::SVG_ECO,
            "Eco",
            active_mode == Some(GpuMode::Eco),
            (!state.gpu_switching).then_some(Message::SetGpuMode(GpuMode::Eco)),
            p,
        ),
        mode_tile(
            icon::SVG_STANDARD,
            "Standard",
            active_mode == Some(GpuMode::Standard),
            (!state.gpu_switching).then_some(Message::SetGpuMode(GpuMode::Standard)),
            p,
        ),
        mode_tile(
            icon::SVG_ULTIMATE,
            "Ultimate",
            active_mode == Some(GpuMode::Ultimate),
            (!state.gpu_switching).then_some(Message::SetGpuMode(GpuMode::Ultimate)),
            p,
        ),
    ]
    .spacing(8);

    column![header, tiles].spacing(8).into()
}

fn keyboard_section(state: &GuiState, p: UiPalette) -> Element<'_, Message> {
    let levels = [(0u8, "Off"), (1, "1"), (2, "2"), (3, "3")];
    let mut header = row![
        mono_icon(icon::SVG_KEYBOARD, 15.0, p.text),
        text("Laptop Keyboard").size(13).color(p.text),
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
        let mut btn = styled_highlight_button(active, p, text(label).size(11), [3, 8]);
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

        let mut mode_picker = pick_list(&RGB_MODES[..], Some(rgb.mode), Message::SetRgbMode)
            .width(Fill)
            .padding([6, 10])
            .text_size(12);
        mode_picker = if p.is_glass {
            mode_picker
                .style(theme::glass_pick_list(p.is_dark))
                .menu_style(theme::glass_pick_list_menu(p.is_dark))
        } else {
            mode_picker
                .style(theme::mode_pick_list)
                .menu_style(theme::mode_pick_list_menu)
        };

        let border_col = p.border;
        let color_square =
            container(space().width(13).height(13)).style(move |_| container::Style {
                background: Some(iced::Background::Color(swatch_color)),
                border: Border {
                    color: border_col,
                    width: 1.0,
                    radius: 2.0.into(),
                },
                ..Default::default()
            });

        let color_btn = styled_flat_button(
            p,
            row![
                text("Color").size(12).color(p.text),
                space::horizontal(),
                color_square
            ]
            .align_y(Alignment::Center)
            .width(Fill),
            [6, 10],
        )
        .width(Fill)
        .height(32)
        .on_press(Message::ToggleColorPicker);

        let mut speed_picker = pick_list(&RGB_SPEEDS[..], Some(rgb.speed), Message::SetRgbSpeed)
            .width(Fill)
            .padding([6, 10])
            .text_size(12);
        speed_picker = if p.is_glass {
            speed_picker
                .style(theme::glass_pick_list(p.is_dark))
                .menu_style(theme::glass_pick_list_menu(p.is_dark))
        } else {
            speed_picker
                .style(theme::mode_pick_list)
                .menu_style(theme::mode_pick_list_menu)
        };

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
                let sel_border = p.text;
                let idle_border = p.border;
                let chip = button(space().width(Fill).height(18))
                    .width(Fill)
                    .padding(0)
                    .style(move |_theme, _status| button::Style {
                        background: Some(iced::Background::Color(c)),
                        border: Border {
                            color: if is_selected { sel_border } else { idle_border },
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

fn battery_section(state: &GuiState, p: UiPalette) -> Element<'_, Message> {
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
        mono_icon(icon::SVG_BATTERY, 15.0, p.text),
        text(title).size(13).color(p.text),
        space::horizontal(),
        text(status_str)
            .size(12)
            .font(Font::MONOSPACE)
            .color(p.text_secondary),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let limit_val = limit_opt.unwrap_or(80);
    let supported = state
        .snapshot
        .battery
        .as_ref()
        .is_some_and(|b| b.charge_limit_percent.is_some());

    let mut limit_slider = slider(
        MIN_CHARGE_LIMIT..=MAX_CHARGE_LIMIT,
        limit_val,
        Message::BatterySliderChanged,
    )
    .step(5u8)
    .on_release(Message::BatterySliderReleased);
    limit_slider = if p.is_glass {
        limit_slider.style(theme::glass_slider(p.is_dark))
    } else {
        limit_slider.style(theme::battery_slider)
    };

    let mut full_btn = styled_flat_button(p, text("100%").size(11).font(Font::MONOSPACE), [4, 8]);
    if supported {
        full_btn = full_btn.on_press(Message::SetBatteryLimit(100));
    }

    let slider_row = row![container(limit_slider).width(Fill), full_btn]
        .spacing(10)
        .align_y(Alignment::Center);

    let mut startup_checkbox = checkbox(state.run_on_startup)
        .label("Run on Startup")
        .on_toggle(Message::ToggleRunOnStartup)
        .size(16)
        .spacing(8)
        .text_size(12);
    startup_checkbox = if p.is_glass {
        startup_checkbox.style(theme::glass_checkbox(p.is_dark))
    } else {
        startup_checkbox.style(theme::ghelper_checkbox)
    };

    column![header, slider_row, startup_checkbox]
        .spacing(8)
        .into()
}

fn status_notice(kind: ToastKind, message: &str, p: UiPalette) -> Element<'_, Message> {
    let color = match kind {
        ToastKind::Success => p.success,
        ToastKind::Info => p.text_secondary,
        ToastKind::Warning => p.warning,
        ToastKind::Error => p.error,
    };

    text(message).size(11).color(color).into()
}

fn footer_section(state: &GuiState, p: UiPalette) -> Element<'_, Message> {
    let btn_radius = control_button_radius(state);
    let mut meta_left = row![
        text(format!("Version: {}", env!("CARGO_PKG_VERSION")))
            .size(11)
            .color(p.muted),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    if let Some(rel) = &state.available_update {
        meta_left = meta_left.push(
            text(format!("· v{} available", rel.version))
                .size(11)
                .color(p.accent),
        );
    }

    let meta_right = text(if state.tray_active {
        "Tray active"
    } else {
        "Standalone"
    })
    .size(11)
    .color(p.muted);

    let meta_row = row![meta_left, space::horizontal(), meta_right].align_y(Alignment::Center);

    let refresh_btn = footer_button(
        icon::SVG_REFRESH,
        "Refresh",
        Message::RefreshNow,
        p,
        btn_radius,
    );

    let settings_highlighted = state.available_update.is_some();
    let settings_btn = footer_highlight_button(
        icon::SVG_SETTINGS,
        "Settings",
        settings_highlighted,
        Some(Message::OpenSettings),
        p,
        btn_radius,
    );

    let quit_btn = footer_button(
        icon::SVG_QUIT,
        "Quit",
        Message::QuitRequested,
        p,
        btn_radius,
    );

    let buttons_row = row![refresh_btn, settings_btn, quit_btn].spacing(8);

    column![meta_row, buttons_row].spacing(8).into()
}

fn footer_button<'a>(
    icon_bytes: &'static [u8],
    label: &'a str,
    on_press: Message,
    p: UiPalette,
    radius: f32,
) -> Element<'a, Message> {
    let mut btn = button(
        container(
            row![
                mono_icon(icon_bytes, 14.0, p.text_secondary),
                text(label).size(12).color(p.text),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .center_x(Fill),
    )
    .width(Fill)
    .height(32)
    .padding([6, 10])
    .on_press(on_press);

    btn = if p.is_glass {
        btn.style(theme::glass_flat_button_rounded(p.is_dark, radius))
    } else {
        btn.style(theme::flat_button)
    };
    btn.into()
}

fn footer_highlight_button<'a>(
    icon_bytes: &'static [u8],
    label: &str,
    highlighted: bool,
    on_press: Option<Message>,
    p: UiPalette,
    radius: f32,
) -> Element<'a, Message> {
    let icon_color = if highlighted {
        p.accent
    } else {
        p.text_secondary
    };
    let mut btn = button(
        container(
            row![
                mono_icon(icon_bytes, 14.0, icon_color),
                text(label.to_string()).size(12).color(p.text),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .center_x(Fill),
    )
    .width(Fill)
    .height(32)
    .padding([6, 10]);

    btn = if p.is_glass {
        btn.style(theme::glass_brightness_button_rounded(
            highlighted,
            p.is_dark,
            radius,
        ))
    } else {
        btn.style(theme::brightness_button(highlighted))
    };

    if let Some(msg) = on_press {
        btn = btn.on_press(msg);
    }

    btn.into()
}

fn wrap_modal<'a>(
    _state: &GuiState,
    p: UiPalette,
    body: Element<'a, Message>,
    width: f32,
    dismiss_msg: Option<Message>,
) -> Element<'a, Message> {
    // Use fast shadow-free frosted containers for modals (instant open/close, zero
    // iced_tiny_skia unclipped Quad::shadow artifacts).
    let mut card = container(body).width(width).height(Shrink).padding(16);
    card = if p.is_glass {
        card.style(theme::glass_modal_card(p.is_dark))
    } else {
        card.style(theme::modal_card)
    };

    let mut backdrop = container(card)
        .width(Fill)
        .height(Fill)
        .center_x(Fill)
        .center_y(Fill);

    backdrop = if p.is_glass {
        backdrop.style(theme::glass_modal_backdrop(p.is_dark))
    } else {
        backdrop.style(theme::modal_backdrop)
    };

    if let Some(msg) = dismiss_msg {
        mouse_area(backdrop).on_press(msg).into()
    } else {
        backdrop.into()
    }
}

fn reboot_modal<'a>(state: &'a GuiState, reason: &str, p: UiPalette) -> Element<'a, Message> {
    let body = column![
        text("Reboot Required").size(15).color(p.text),
        text(reason.to_string()).size(12).color(p.text_secondary),
        text("Tip: if display backlight stops responding after a MUX switch, power off, unplug charger, and hold power button 40s.")
            .size(11)
            .color(p.muted),
        row![
            space::horizontal(),
            styled_flat_button(p, text("Later").size(12), [6, 14])
                .on_press(Message::CancelReboot),
            button(text("Reboot Now").size(12))
                .padding([6, 14])
                .style(theme::primary_button)
                .on_press(Message::ConfirmReboot),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(10)
    .into();

    wrap_modal(state, p, body, 340.0, Some(Message::CancelReboot))
}

fn update_modal<'a>(
    state: &'a GuiState,
    modal: &UpdateModalState,
    p: UiPalette,
) -> Element<'a, Message> {
    let (body, dismiss_msg): (Element<'_, Message>, Option<Message>) = match modal {
        UpdateModalState::Available(release) => {
            let mut col = column![
                text(format!(
                    "Update Available: v{} → v{}",
                    tuf_controls_core::update::CURRENT_VERSION,
                    release.version
                ))
                .size(15)
                .color(p.text),
            ]
            .spacing(10);

            if !release.notes.is_empty() {
                let preview: String = release.notes.chars().take(240).collect();
                col = col.push(text(preview).size(12).color(p.text_secondary));
            }

            col = col.push(
                row![
                    space::horizontal(),
                    styled_flat_button(p, text("Later").size(12), [6, 14])
                        .on_press(Message::CloseUpdateModal),
                    button(text("Update Now").size(12))
                        .padding([6, 14])
                        .style(theme::primary_button)
                        .on_press(Message::StartInstallUpdate),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
            (col.into(), Some(Message::CloseUpdateModal))
        }
        UpdateModalState::Installing(release) => (
            column![
                text(format!("Updating to v{}...", release.version))
                    .size(15)
                    .color(p.text),
                text("Downloading release archive and verifying SHA-256 checksum...")
                    .size(12)
                    .color(p.text_secondary),
            ]
            .spacing(10)
            .into(),
            None,
        ),
        UpdateModalState::Installed(version) => (
            column![
                text(format!("Updated to v{version}"))
                    .size(15)
                    .color(p.success),
                text("Restart tuf-controls to run the new version.")
                    .size(12)
                    .color(p.text_secondary),
                row![
                    space::horizontal(),
                    styled_flat_button(p, text("Later").size(12), [6, 14])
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
            Some(Message::CloseUpdateModal),
        ),
        UpdateModalState::Manual {
            version,
            url,
            reason,
        } => (
            column![
                text(format!("Update v{version} Available"))
                    .size(15)
                    .color(p.text),
                text(reason.clone()).size(12).color(p.text_secondary),
                text(url.clone()).size(11).color(p.accent),
                row![
                    space::horizontal(),
                    styled_flat_button(p, text("Close").size(12), [6, 14])
                        .on_press(Message::CloseUpdateModal),
                ],
            ]
            .spacing(10)
            .into(),
            Some(Message::CloseUpdateModal),
        ),
    };

    wrap_modal(state, p, body, 340.0, dismiss_msg)
}

fn live_glass_preview(state: &GuiState, p: UiPalette) -> Element<'_, Message> {
    let params = preview_glass_params(state);
    let preview_w = 328.0;
    let preview_h = 80.0;

    let backdrop = GlassBackdrop::new(
        state.glass_engine.clone(),
        params.backdrop,
        params.dark_mode,
        params.rgb_accent,
    )
    .width(Fill)
    .height(preview_h);

    let capsule = GlassFrame::new(
        row![
            mono_icon(icon::SVG_SILENT, 14.0, p.text),
            mono_icon(icon::SVG_BALANCED, 14.0, p.text),
            mono_icon(icon::SVG_TURBO, 14.0, p.text),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        state.glass_engine.clone(),
        params,
        GlassPreset::Capsule,
    )
    .padding([8, 12])
    .sample_size(preview_w, preview_h);

    let circle = GlassFrame::new(
        mono_icon(icon::SVG_SEARCH, 14.0, p.text),
        state.glass_engine.clone(),
        params,
        GlassPreset::Circle,
    )
    .padding(9)
    .sample_size(preview_w, preview_h);

    let panel_label = state.settings.panel_preset.to_string();
    let sample_card = GlassFrame::new(
        text(panel_label).size(12).color(p.text),
        state.glass_engine.clone(),
        params,
        state.settings.panel_preset.to_spark_preset(),
    )
    .width(Fill)
    .padding([8, 12])
    .max_radius(14.0)
    .sample_size(preview_w, preview_h);

    let overlay_row = container(
        row![capsule, circle, sample_card]
            .spacing(8)
            .align_y(Alignment::Center),
    )
    .width(Fill)
    .height(preview_h)
    .padding(12)
    .center_y(preview_h);

    let preview_box = stack![backdrop, overlay_row];

    container(preview_box)
        .width(Fill)
        .height(preview_h)
        .clip(true)
        .style(move |_| container::Style {
            border: Border {
                color: p.border,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn settings_modal<'a>(state: &'a GuiState, p: UiPalette) -> Element<'a, Message> {
    let header = row![
        mono_icon(icon::SVG_SETTINGS, 16.0, p.text),
        text("Settings").size(15).color(p.text),
        space::horizontal(),
        styled_flat_button(p, text("✕").size(11).color(p.text_secondary), [3, 7])
            .on_press(Message::CloseSettings),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let style_row = row![
        styled_highlight_button(
            state.settings.ui_style == UiStyle::Classic,
            p,
            container(text("Classic").size(12).color(p.text)).center_x(Fill),
            [6, 10],
        )
        .width(Fill)
        .on_press(Message::SetUiStyle(UiStyle::Classic)),
        styled_highlight_button(
            state.settings.ui_style == UiStyle::Glass,
            p,
            container(text("Liquid Glass").size(12).color(p.text)).center_x(Fill),
            [6, 10],
        )
        .width(Fill)
        .on_press(Message::SetUiStyle(UiStyle::Glass)),
    ]
    .spacing(8);

    let mut content = column![
        header,
        text("Interface Style").size(11).color(p.muted),
        style_row,
    ]
    .spacing(8);

    if state.settings.is_glass() {
        content = content.push(live_glass_preview(state, p));

        // Appearance toggle.
        let appearance_row = row![
            text("Appearance").size(12).color(p.text_secondary),
            space::horizontal(),
            styled_highlight_button(
                state.settings.glass_appearance == GlassAppearance::Dark,
                p,
                text("Dark").size(11).color(p.text),
                [4, 12],
            )
            .on_press(Message::SetGlassAppearance(GlassAppearance::Dark)),
            styled_highlight_button(
                state.settings.glass_appearance == GlassAppearance::Light,
                p,
                text("Light").size(11).color(p.text),
                [4, 12],
            )
            .on_press(Message::SetGlassAppearance(GlassAppearance::Light)),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        content = content.push(appearance_row);

        // One-click GoosicReborn profiles.
        let mut profiles_row = row![].spacing(6);
        for profile in GoosicGlassProfile::ALL {
            let active = state.settings.glass_profile == Some(profile);
            profiles_row = profiles_row.push(
                styled_highlight_button(
                    active,
                    p,
                    container(text(profile.short_label()).size(11).color(p.text)).center_x(Fill),
                    [4, 6],
                )
                .width(Fill)
                .on_press(Message::ApplyGoosicProfile(profile)),
            );
        }
        content = content
            .push(text("GoosicReborn Presets").size(11).color(p.muted))
            .push(profiles_row);

        // Panel & Controls pick lists (all 12 SparkGlass presets).
        let mut panel_picker = pick_list(
            &GlassPresetChoice::ALL[..],
            Some(state.settings.panel_preset),
            Message::SetPanelPreset,
        )
        .width(Fill)
        .padding([5, 8])
        .text_size(11);
        let mut control_picker = pick_list(
            &GlassPresetChoice::ALL[..],
            Some(state.settings.control_preset),
            Message::SetControlPreset,
        )
        .width(Fill)
        .padding([5, 8])
        .text_size(11);
        let mut backdrop_picker = pick_list(
            &GlassBackdropStyle::ALL[..],
            Some(state.settings.backdrop),
            Message::SetBackdropStyle,
        )
        .width(Fill)
        .padding([5, 8])
        .text_size(11);

        if p.is_glass {
            panel_picker = panel_picker
                .style(theme::glass_pick_list(p.is_dark))
                .menu_style(theme::glass_pick_list_menu(p.is_dark));
            control_picker = control_picker
                .style(theme::glass_pick_list(p.is_dark))
                .menu_style(theme::glass_pick_list_menu(p.is_dark));
            backdrop_picker = backdrop_picker
                .style(theme::glass_pick_list(p.is_dark))
                .menu_style(theme::glass_pick_list_menu(p.is_dark));
        }

        let presets_grid = row![
            column![text("Panel").size(10).color(p.muted), panel_picker].spacing(3),
            column![
                text("Bar / Controls").size(10).color(p.muted),
                control_picker
            ]
            .spacing(3),
        ]
        .spacing(8);
        content = content.push(presets_grid);

        // Clear <-> Tinted slider (drag updates only live preview; commits on release).
        let effective_tint = state
            .pending_glass_tint
            .unwrap_or(state.settings.glass_tint)
            .clamp(0.0, 1.0);
        let tint_pct = (effective_tint * 100.0).round() as u8;
        let tint_slider = slider(0u8..=100u8, tint_pct, |v| {
            Message::GlassTintChanged(f32::from(v) / 100.0)
        })
        .step(5u8)
        .on_release(Message::GlassTintReleased)
        .style(theme::glass_slider(p.is_dark));
        let tint_row = row![
            text("Clear").size(10).color(p.muted),
            container(tint_slider).width(Fill),
            text("Tinted").size(10).color(p.muted),
            text(format!("{tint_pct}%"))
                .size(10)
                .font(Font::MONOSPACE)
                .color(p.text_secondary),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        content = content.push(tint_row);

        content = content.push(
            row![
                text("Backdrop").size(12).color(p.text_secondary),
                container(backdrop_picker).width(Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );

        let refraction_cb = checkbox(state.settings.optical_refraction)
            .label("Optical Refraction (SparkGlass GPU)")
            .on_toggle(Message::ToggleOpticalRefraction)
            .size(15)
            .spacing(7)
            .text_size(11)
            .style(theme::glass_checkbox(p.is_dark));
        let reduced_cb = checkbox(state.settings.reduced_transparency)
            .label("Reduced Transparency")
            .on_toggle(Message::ToggleReducedTransparency)
            .size(15)
            .spacing(7)
            .text_size(11)
            .style(theme::glass_checkbox(p.is_dark));

        content = content.push(refraction_cb).push(reduced_cb).push(
            text(state.glass_engine.backend_status_label())
                .size(10)
                .font(Font::MONOSPACE)
                .color(p.muted),
        );
    } else {
        content = content.push(
            text("Classic mode uses the flat G-Helper dark charcoal layout with pure CPU rendering and zero GPU/EGL initialization.")
                .size(11)
                .color(p.text_secondary),
        );
    }

    let (update_label, update_highlighted, update_msg) = match &state.available_update {
        Some(rel) => (
            format!("Update v{}", rel.version),
            true,
            Some(Message::OpenUpdatesFromSettings),
        ),
        None if state.checking_update => ("Checking...".to_string(), false, None),
        None => (
            "Check Updates".to_string(),
            false,
            Some(Message::OpenUpdatesFromSettings),
        ),
    };
    let updates_btn = footer_highlight_button(
        icon::SVG_UPDATE,
        &update_label,
        update_highlighted,
        update_msg,
        p,
        if p.is_glass { 7.0 } else { 5.0 },
    );
    let reboot_btn = footer_button(
        icon::SVG_REBOOT,
        "Reboot",
        Message::RequestRebootFromSettings,
        p,
        if p.is_glass { 7.0 } else { 5.0 },
    );

    content = content
        .push(text("System").size(11).color(p.muted))
        .push(row![updates_btn, reboot_btn].spacing(8));

    let footer = row![
        styled_flat_button(p, text("Reset Defaults").size(11), [5, 10])
            .on_press(Message::ResetGuiSettings),
        space::horizontal(),
        button(text("Done").size(12))
            .padding([5, 16])
            .style(theme::primary_button)
            .on_press(Message::CloseSettings),
    ]
    .align_y(Alignment::Center);

    content = content.push(footer);

    let scroll = scrollable(content).height(Shrink);
    wrap_modal(state, p, scroll.into(), 360.0, Some(Message::CloseSettings))
}
