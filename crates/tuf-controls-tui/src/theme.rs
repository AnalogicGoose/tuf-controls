use ratatui::style::{Color, Modifier, Style};

pub const BG: Color = Color::Rgb(11, 16, 32);
pub const SURFACE: Color = Color::Rgb(30, 41, 59);
pub const RIM: Color = Color::Rgb(51, 65, 85);
pub const GOOSE_BLUE: Color = Color::Rgb(78, 176, 255);
pub const GOOSE_VIOLET: Color = Color::Rgb(169, 162, 255);
pub const GOOSE_ROSE: Color = Color::Rgb(233, 163, 196);
pub const TEXT: Color = Color::Rgb(248, 250, 252);
pub const MUTED: Color = Color::Rgb(148, 163, 184);
pub const SUCCESS: Color = Color::Rgb(74, 222, 128);

pub fn badge_style() -> Style {
    Style::default()
        .fg(GOOSE_BLUE)
        .bg(SURFACE)
        .add_modifier(Modifier::BOLD)
}

pub fn active_tile_border() -> Style {
    Style::default().fg(GOOSE_BLUE).add_modifier(Modifier::BOLD)
}

pub fn inactive_tile_border() -> Style {
    Style::default().fg(RIM)
}
