use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, LineGauge, Paragraph, Wrap};

use tuf_controls_core::gpu::GpuMode;
use tuf_controls_core::profile::PerformanceProfile;
use tuf_controls_core::update::ReleaseInfo;

use crate::app::{App, RGB_PRESETS, ToastKind};
use crate::theme;

const MIN_WIDTH: u16 = 52;
const MIN_HEIGHT: u16 = 26;
const MAX_CARD_WIDTH: u16 = 78;
const CARD_HEIGHT: u16 = 28;

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();

    // Paint the entire terminal with AnalogicGoose deep midnight navy.
    frame.render_widget(Block::default().style(Style::default().bg(theme::BG)), area);

    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        let msg = Paragraph::new(format!(
            "Terminal too small ({}x{})\nResize to at least {}x{} or press [q] to quit.",
            area.width, area.height, MIN_WIDTH, MIN_HEIGHT
        ))
        .alignment(Alignment::Center)
        .style(Style::default().fg(theme::GOOSE_ROSE).bg(theme::BG));
        frame.render_widget(msg, centered_rect(area.width, 3, area));
        return;
    }

    let footer_height = if area.width < 84 { 4 } else { 3 };
    let card_height = CARD_HEIGHT + (footer_height - 3);
    let card = centered_rect(MAX_CARD_WIDTH, card_height, area);

    let [
        header_area,
        profile_area,
        gpu_area,
        kbd_area,
        battery_area,
        toast_area,
        footer_area,
    ] = Layout::vertical([
        Constraint::Length(3),             // Header
        Constraint::Length(6),             // [01] Performance Mode
        Constraint::Length(6),             // [02] GPU Mode
        Constraint::Length(4),             // [03] Keyboard
        Constraint::Length(4),             // [04] Battery Limit Slider
        Constraint::Length(2),             // Status toast
        Constraint::Length(footer_height), // Keybar footer
    ])
    .areas(card);

    draw_header(frame, header_area);
    draw_profile_section(frame, profile_area, app);
    draw_gpu_section(frame, gpu_area, app);
    draw_keyboard_section(frame, kbd_area, app);
    draw_battery_section(frame, battery_area, app);
    draw_toast(frame, toast_area, app);
    draw_footer(frame, footer_area);

    if let Some(reason) = &app.confirm_reboot {
        draw_reboot_modal(frame, area, reason);
    } else if let Some(release) = &app.confirm_update {
        draw_update_modal(frame, area, release, app.update_in_progress);
    }
}

fn draw_header(frame: &mut Frame, area: Rect) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::GOOSE_BLUE))
        .style(Style::default().bg(theme::SURFACE));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [left, right] =
        Layout::horizontal([Constraint::Percentage(65), Constraint::Percentage(35)]).areas(inner);

    let title = Paragraph::new(Line::from(vec![
        Span::styled(
            " ◆ ANALOGIC GOOSE ",
            Style::default()
                .fg(theme::BG)
                .bg(theme::GOOSE_BLUE)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("  tuf-controls v{}", env!("CARGO_PKG_VERSION")),
            Style::default()
                .fg(theme::TEXT)
                .add_modifier(Modifier::BOLD),
        ),
    ]));
    frame.render_widget(title, left);

    let tag = Paragraph::new("ASUS TUF // LINUX ")
        .alignment(Alignment::Right)
        .style(Style::default().fg(theme::MUTED));
    frame.render_widget(tag, right);
}

fn draw_section_header(
    frame: &mut Frame,
    area: Rect,
    number: &str,
    title: &str,
    right_spans: Vec<Span<'_>>,
) {
    let [left, right] =
        Layout::horizontal([Constraint::Percentage(55), Constraint::Percentage(45)]).areas(area);

    let left_line = Line::from(vec![
        Span::styled(format!(" {number} "), theme::badge_style()),
        Span::raw(" "),
        Span::styled(
            title,
            Style::default()
                .fg(theme::TEXT)
                .add_modifier(Modifier::BOLD),
        ),
    ]);
    frame.render_widget(Paragraph::new(left_line), left);

    let right_line = Line::from(right_spans);
    frame.render_widget(
        Paragraph::new(right_line).alignment(Alignment::Right),
        right,
    );
}

fn draw_tile(frame: &mut Frame, area: Rect, key: &str, title: &str, subtitle: &str, active: bool) {
    let border_style = if active {
        theme::active_tile_border()
    } else {
        theme::inactive_tile_border()
    };

    let title_style = if active {
        Style::default()
            .fg(theme::TEXT)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme::MUTED)
    };

    let dot = if active { "● " } else { "" };
    let content = vec![
        Line::from(vec![
            Span::styled(format!("[{key}] "), Style::default().fg(theme::GOOSE_BLUE)),
            Span::styled(format!("{dot}{title}"), title_style),
        ]),
        Line::from(Span::styled(subtitle, Style::default().fg(theme::MUTED))),
    ];

    let tile = Paragraph::new(content).alignment(Alignment::Center).block(
        Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(border_style)
            .style(Style::default().bg(theme::SURFACE)),
    );
    frame.render_widget(tile, area);
}

fn draw_profile_section(frame: &mut Frame, area: Rect, app: &App) {
    let [header_row, tiles_row] =
        Layout::vertical([Constraint::Length(1), Constraint::Length(4)]).areas(area);

    let active = app.snapshot.profile;
    let mode_label = match active {
        Some(p) => format!("Mode: {p}"),
        None => "Mode: Unavailable".to_string(),
    };

    let cpu_temp = app.snapshot.sensors.cpu_temp_c;
    let temp_color = match cpu_temp {
        Some(t) if t >= 80.0 => theme::GOOSE_ROSE,
        _ => theme::TEXT,
    };
    let temp_str = cpu_temp
        .map(|t| format!("{t:.1}°C"))
        .unwrap_or_else(|| "--".to_string());
    let fan_str = app
        .snapshot
        .sensors
        .cpu_fan_rpm
        .map(|r| format!("{r} RPM"))
        .unwrap_or_else(|| "--".to_string());

    draw_section_header(
        frame,
        header_row,
        "01",
        &mode_label,
        vec![
            Span::styled("CPU: ", Style::default().fg(theme::MUTED)),
            Span::styled(temp_str, Style::default().fg(temp_color)),
            Span::styled("  Fan: ", Style::default().fg(theme::MUTED)),
            Span::styled(fan_str, Style::default().fg(theme::TEXT)),
        ],
    );

    let [t1, t2, t3] = Layout::horizontal([
        Constraint::Ratio(1, 3),
        Constraint::Ratio(1, 3),
        Constraint::Ratio(1, 3),
    ])
    .spacing(1)
    .areas(tiles_row);

    draw_tile(
        frame,
        t1,
        "1",
        "Silent",
        "Quiet & cool",
        active == Some(PerformanceProfile::Silent),
    );
    draw_tile(
        frame,
        t2,
        "2",
        "Balanced",
        "Daily driver",
        active == Some(PerformanceProfile::Balanced),
    );
    draw_tile(
        frame,
        t3,
        "3",
        "Turbo",
        "Max performance",
        active == Some(PerformanceProfile::Turbo),
    );
}

fn draw_gpu_section(frame: &mut Frame, area: Rect, app: &App) {
    let [header_row, tiles_row] =
        Layout::vertical([Constraint::Length(1), Constraint::Length(4)]).areas(area);

    let active_mode = app.snapshot.gpu.as_ref().map(|g| g.mode);
    let pending_reboot = app.snapshot.gpu.as_ref().is_some_and(|g| g.pending_reboot);
    let mode_label = match &app.snapshot.gpu {
        Some(g) if pending_reboot => format!("GPU Mode: {}  [REBOOT PENDING]", g.mode),
        Some(g) => format!("GPU Mode: {}", g.mode),
        None => "GPU Mode: Unavailable".to_string(),
    };

    let gpu_str = app
        .snapshot
        .sensors
        .gpu_temp_c
        .map(|t| format!("{t:.1}°C"))
        .unwrap_or_else(|| app.snapshot.dgpu_power.to_string());
    let gpu_color = if app.snapshot.sensors.gpu_temp_c.is_some() {
        theme::TEXT
    } else {
        theme::GOOSE_VIOLET
    };
    let fan_str = app
        .snapshot
        .sensors
        .gpu_fan_rpm
        .map(|r| format!("{r} RPM"))
        .unwrap_or_else(|| "--".to_string());

    draw_section_header(
        frame,
        header_row,
        "02",
        &mode_label,
        vec![
            Span::styled("GPU: ", Style::default().fg(theme::MUTED)),
            Span::styled(gpu_str, Style::default().fg(gpu_color)),
            Span::styled("  Fan: ", Style::default().fg(theme::MUTED)),
            Span::styled(fan_str, Style::default().fg(theme::TEXT)),
        ],
    );

    let [t1, t2, t3] = Layout::horizontal([
        Constraint::Ratio(1, 3),
        Constraint::Ratio(1, 3),
        Constraint::Ratio(1, 3),
    ])
    .spacing(1)
    .areas(tiles_row);

    draw_tile(
        frame,
        t1,
        "e",
        "Eco",
        "iGPU only",
        active_mode == Some(GpuMode::Eco),
    );
    draw_tile(
        frame,
        t2,
        "s",
        "Standard",
        "Hybrid Optimus",
        active_mode == Some(GpuMode::Standard),
    );
    draw_tile(
        frame,
        t3,
        "u",
        "Ultimate",
        "dGPU MUX",
        active_mode == Some(GpuMode::Ultimate),
    );
}

fn draw_keyboard_section(frame: &mut Frame, area: Rect, app: &App) {
    let [header_row, bar_row] =
        Layout::vertical([Constraint::Length(1), Constraint::Length(3)]).areas(area);

    let (bright_str, meter) = match app.snapshot.keyboard {
        Some(k) => {
            let filled = "■ ".repeat(k.brightness as usize);
            let empty = "□ ".repeat(k.max_brightness.saturating_sub(k.brightness) as usize);
            (
                format!(
                    "{}/{} ({})",
                    k.brightness,
                    k.max_brightness,
                    k.level_label()
                ),
                format!("{filled}{empty}"),
            )
        }
        None => ("Unavailable".to_string(), "--".to_string()),
    };

    draw_section_header(
        frame,
        header_row,
        "03",
        "Laptop Keyboard",
        vec![
            Span::styled("Brightness: ", Style::default().fg(theme::MUTED)),
            Span::styled(bright_str, Style::default().fg(theme::TEXT)),
        ],
    );

    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::RIM))
        .style(Style::default().bg(theme::SURFACE));
    let inner = block.inner(bar_row);
    frame.render_widget(block, bar_row);

    let [left, right] =
        Layout::horizontal([Constraint::Percentage(34), Constraint::Percentage(66)]).areas(inner);

    let bright_line = Line::from(vec![
        Span::styled(" [[ / ]] ", Style::default().fg(theme::GOOSE_BLUE)),
        Span::styled(meter, Style::default().fg(theme::GOOSE_BLUE)),
    ]);
    frame.render_widget(Paragraph::new(bright_line), left);

    let rgb_line = match app.snapshot.keyboard {
        Some(k) if !k.supports_tuf_rgb => Line::from(Span::styled(
            "Single-color keyboard ",
            Style::default().fg(theme::MUTED),
        )),
        Some(_) => match app.active_rgb() {
            Some(rgb) => Line::from(vec![
                Span::styled(
                    "● ",
                    Style::default().fg(Color::Rgb(rgb.color.r, rgb.color.g, rgb.color.b)),
                ),
                Span::styled(rgb.to_string(), Style::default().fg(theme::TEXT)),
                Span::styled("  [g] Next ", Style::default().fg(theme::GOOSE_VIOLET)),
            ]),
            None => {
                let next_preset = RGB_PRESETS[app.rgb_preset_index].name;
                Line::from(Span::styled(
                    format!("[g] RGB: {next_preset} "),
                    Style::default().fg(theme::GOOSE_VIOLET),
                ))
            }
        },
        None => Line::from(Span::styled(
            "Unavailable ",
            Style::default().fg(theme::MUTED),
        )),
    };
    frame.render_widget(Paragraph::new(rgb_line).alignment(Alignment::Right), right);
}

fn draw_battery_section(frame: &mut Frame, area: Rect, app: &App) {
    let [header_row, slider_row] =
        Layout::vertical([Constraint::Length(1), Constraint::Length(3)]).areas(area);

    let (limit_opt, status_str) = match &app.snapshot.battery {
        Some(b) => (
            b.charge_limit_percent,
            format!("{}: {}% ({})", b.name, b.capacity_percent, b.status),
        ),
        None => (None, "Battery unavailable".to_string()),
    };

    let header_title = match limit_opt {
        Some(pct) => format!("Battery Charge Limit: {pct}%"),
        None => "Battery Charge Limit: Unsupported".to_string(),
    };

    draw_section_header(
        frame,
        header_row,
        "04",
        &header_title,
        vec![Span::styled(status_str, Style::default().fg(theme::MUTED))],
    );

    let limit_val = limit_opt.unwrap_or(80);
    // Map 60..=100 onto 0.0..=1.0 cleanly, clamped so LineGauge can never panic.
    let ratio = ((f64::from(limit_val) - 60.0) / 40.0).clamp(0.0, 1.0);

    let gauge = LineGauge::default()
        .block(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(theme::RIM))
                .style(Style::default().bg(theme::SURFACE)),
        )
        .filled_style(
            Style::default()
                .fg(theme::GOOSE_BLUE)
                .add_modifier(Modifier::BOLD),
        )
        .unfilled_style(Style::default().fg(theme::RIM))
        .label(format!(" [←/→] 60% .. {limit_val}% .. 100% "))
        .ratio(ratio);
    frame.render_widget(gauge, slider_row);
}

fn draw_toast(frame: &mut Frame, area: Rect, app: &App) {
    let (prefix, text, color) = match &app.toast {
        Some(t) => match t.kind {
            ToastKind::Success => ("✓ ", t.message.as_str(), theme::SUCCESS),
            ToastKind::Info => ("ℹ ", t.message.as_str(), theme::GOOSE_BLUE),
            ToastKind::Warning => ("⚠ ", t.message.as_str(), theme::GOOSE_VIOLET),
            ToastKind::Error => ("✗ ", t.message.as_str(), theme::GOOSE_ROSE),
        },
        None => (
            "◆ ",
            "Ready — press a hotkey to adjust hardware (1s live telemetry)",
            theme::MUTED,
        ),
    };

    let line = Paragraph::new(Line::from(vec![
        Span::styled(
            prefix,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
        Span::styled(text, Style::default().fg(color)),
    ]));
    frame.render_widget(line, area);
}

fn draw_footer(frame: &mut Frame, area: Rect) {
    let keys = Line::from(vec![
        key_span("1-3"),
        label_span(" Mode "),
        key_span("e/s/u"),
        label_span(" GPU "),
        key_span("←/→"),
        label_span(" Limit "),
        key_span("[/]"),
        label_span(" Kbd "),
        key_span("g"),
        label_span(" RGB "),
        key_span("U"),
        label_span(" Update "),
        key_span("R"),
        label_span(" Reboot "),
        key_span("q"),
        label_span(" Quit"),
    ]);

    let footer = Paragraph::new(keys)
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true })
        .block(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(theme::RIM))
                .style(Style::default().bg(theme::SURFACE)),
        );
    frame.render_widget(footer, area);
}

fn draw_reboot_modal(frame: &mut Frame, area: Rect, reason: &str) {
    let popup = centered_rect(54, 7, area);
    frame.render_widget(Clear, popup);

    let lines = vec![
        Line::from(Span::styled(reason, Style::default().fg(theme::TEXT))),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                " [Y / Enter] Reboot Now ",
                Style::default()
                    .fg(theme::BG)
                    .bg(theme::GOOSE_BLUE)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("    "),
            Span::styled(
                " [N / Esc] Later ",
                Style::default().fg(theme::MUTED).bg(theme::SURFACE),
            ),
        ]),
    ];

    let modal = Paragraph::new(lines)
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true })
        .block(
            Block::bordered()
                .title(" Reboot Required ")
                .title_alignment(Alignment::Center)
                .border_type(BorderType::Rounded)
                .border_style(
                    Style::default()
                        .fg(theme::GOOSE_VIOLET)
                        .add_modifier(Modifier::BOLD),
                )
                .style(Style::default().bg(theme::BG)),
        );
    frame.render_widget(modal, popup);
}

fn draw_update_modal(frame: &mut Frame, area: Rect, release: &ReleaseInfo, in_progress: bool) {
    let popup = centered_rect(58, 8, area);
    frame.render_widget(Clear, popup);

    let action_line = if in_progress {
        Line::from(Span::styled(
            " Downloading & verifying SHA-256... ",
            Style::default()
                .fg(theme::GOOSE_BLUE)
                .add_modifier(Modifier::BOLD),
        ))
    } else {
        Line::from(vec![
            Span::styled(
                " [Y / Enter] Update Now ",
                Style::default()
                    .fg(theme::BG)
                    .bg(theme::GOOSE_BLUE)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("    "),
            Span::styled(
                " [N / Esc] Later ",
                Style::default().fg(theme::MUTED).bg(theme::SURFACE),
            ),
        ])
    };

    let lines = vec![
        Line::from(Span::styled(
            format!(
                "Update available: v{} -> v{}",
                tuf_controls_core::update::CURRENT_VERSION,
                release.version
            ),
            Style::default().fg(theme::TEXT),
        )),
        Line::from(Span::styled(
            release.html_url.as_str(),
            Style::default().fg(theme::MUTED),
        )),
        Line::from(""),
        action_line,
    ];

    let modal = Paragraph::new(lines)
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true })
        .block(
            Block::bordered()
                .title(" Update Available ")
                .title_alignment(Alignment::Center)
                .border_type(BorderType::Rounded)
                .border_style(
                    Style::default()
                        .fg(theme::GOOSE_BLUE)
                        .add_modifier(Modifier::BOLD),
                )
                .style(Style::default().bg(theme::BG)),
        );
    frame.render_widget(modal, popup);
}

fn key_span(key: &str) -> Span<'_> {
    Span::styled(
        format!("[{key}]"),
        Style::default()
            .fg(theme::GOOSE_BLUE)
            .add_modifier(Modifier::BOLD),
    )
}

fn label_span(text: &str) -> Span<'_> {
    Span::styled(text, Style::default().fg(theme::MUTED))
}

fn centered_rect(max_w: u16, max_h: u16, area: Rect) -> Rect {
    let w = area.width.min(max_w);
    let h = area.height.min(max_h);
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    Rect::new(x, y, w, h)
}
