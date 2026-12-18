use iced::overlay::menu;
use iced::theme::Palette;
use iced::widget::{button, checkbox, container, pick_list, slider};
use iced::{Background, Border, Color, Shadow, Theme};

pub const BG: Color = Color::from_rgb8(28, 28, 28); // #1C1C1C
pub const TILE: Color = Color::from_rgb8(44, 44, 44); // #2C2C2C
pub const TILE_HOVER: Color = Color::from_rgb8(54, 54, 54); // #363636
pub const TILE_PRESSED: Color = Color::from_rgb8(36, 36, 36); // #242424
pub const MENU_BG: Color = Color::from_rgb8(38, 38, 38); // #262626
pub const BORDER: Color = Color::from_rgb8(58, 58, 58); // #3A3A3A
pub const ACCENT: Color = Color::from_rgb8(69, 167, 245); // #45A7F5
pub const TEXT: Color = Color::from_rgb8(240, 240, 240); // #F0F0F0
pub const TEXT_SECONDARY: Color = Color::from_rgb8(200, 200, 200); // #C8C8C8
pub const MUTED: Color = Color::from_rgb8(138, 138, 138); // #8A8A8A
pub const WARNING: Color = Color::from_rgb8(230, 169, 77); // #E6A94D
pub const ERROR: Color = Color::from_rgb8(229, 107, 111); // #E56B6F
pub const SUCCESS: Color = Color::from_rgb8(102, 194, 138); // #66C28A
pub const SLIDER_TRACK: Color = Color::from_rgb8(74, 74, 74); // #4A4A4A
pub const BACKDROP: Color = Color::from_rgba(0.0, 0.0, 0.0, 0.65);

pub fn app_theme() -> Theme {
    Theme::custom(
        "G-Helper Dark".to_string(),
        Palette {
            background: BG,
            text: TEXT,
            primary: ACCENT,
            success: SUCCESS,
            warning: WARNING,
            danger: ERROR,
        },
    )
}

pub fn canvas_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG)),
        text_color: Some(TEXT),
        ..Default::default()
    }
}

pub fn modal_backdrop(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BACKDROP)),
        ..Default::default()
    }
}

pub fn modal_card(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgb8(36, 36, 36))),
        border: Border {
            color: Color::from_rgb8(66, 66, 66),
            width: 1.0,
            radius: 8.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.55),
            offset: iced::Vector::new(0.0, 8.0),
            blur_radius: 24.0,
        },
        text_color: Some(TEXT),
        ..Default::default()
    }
}

pub fn tile_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = match status {
            button::Status::Hovered => TILE_HOVER,
            button::Status::Pressed => TILE_PRESSED,
            _ => TILE,
        };

        let (border_color, border_width, text_color) = if active {
            (ACCENT, 2.0, TEXT)
        } else {
            let border = match status {
                button::Status::Hovered => Color::from_rgb8(82, 82, 82),
                _ => BORDER,
            };
            (border, 1.0, TEXT_SECONDARY)
        };

        button::Style {
            background: Some(Background::Color(bg)),
            text_color,
            border: Border {
                color: border_color,
                width: border_width,
                radius: 5.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn flat_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, border_color) = match status {
        button::Status::Hovered => (TILE_HOVER, Color::from_rgb8(76, 76, 76)),
        button::Status::Pressed => (TILE_PRESSED, BORDER),
        _ => (TILE, BORDER),
    };

    button::Style {
        background: Some(Background::Color(bg)),
        text_color: TEXT,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 5.0.into(),
        },
        ..Default::default()
    }
}

pub fn brightness_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = match status {
            button::Status::Hovered => TILE_HOVER,
            button::Status::Pressed => TILE_PRESSED,
            _ => TILE,
        };

        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active { TEXT } else { TEXT_SECONDARY },
            border: Border {
                color: if active { ACCENT } else { BORDER },
                width: if active { 1.5 } else { 1.0 },
                radius: 4.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn primary_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Color::from_rgb8(92, 180, 248),
        button::Status::Pressed => Color::from_rgb8(54, 148, 224),
        _ => ACCENT,
    };

    button::Style {
        background: Some(Background::Color(bg)),
        text_color: Color::from_rgb8(20, 20, 20),
        border: Border {
            color: ACCENT,
            width: 0.0,
            radius: 5.0.into(),
        },
        ..Default::default()
    }
}

pub fn mode_pick_list(_theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let (bg, border_color) = match status {
        pick_list::Status::Hovered => (TILE_HOVER, Color::from_rgb8(76, 76, 76)),
        pick_list::Status::Opened { .. } => (TILE, ACCENT),
        _ => (TILE, BORDER),
    };

    pick_list::Style {
        text_color: TEXT,
        placeholder_color: MUTED,
        handle_color: TEXT_SECONDARY,
        background: Background::Color(bg),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 5.0.into(),
        },
    }
}

pub fn mode_pick_list_menu(_theme: &Theme) -> menu::Style {
    menu::Style {
        background: Background::Color(MENU_BG),
        border: Border {
            color: Color::from_rgb8(66, 66, 66),
            width: 1.0,
            radius: 5.0.into(),
        },
        text_color: TEXT,
        selected_text_color: TEXT,
        selected_background: Background::Color(TILE_HOVER),
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
            offset: iced::Vector::new(0.0, 4.0),
            blur_radius: 12.0,
        },
    }
}

pub fn ghelper_checkbox(_theme: &Theme, status: checkbox::Status) -> checkbox::Style {
    let is_checked = match status {
        checkbox::Status::Active { is_checked }
        | checkbox::Status::Hovered { is_checked }
        | checkbox::Status::Disabled { is_checked } => is_checked,
    };

    let (bg, border_color) = if is_checked {
        (ACCENT, ACCENT)
    } else {
        let bg = match status {
            checkbox::Status::Hovered { .. } => TILE_HOVER,
            _ => TILE,
        };
        (bg, BORDER)
    };

    checkbox::Style {
        background: Background::Color(bg),
        icon_color: Color::from_rgb8(20, 20, 20),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 3.0.into(),
        },
        text_color: Some(TEXT_SECONDARY),
    }
}

pub fn battery_slider(_theme: &Theme, status: slider::Status) -> slider::Style {
    let handle_color = match status {
        slider::Status::Hovered | slider::Status::Dragged => Color::from_rgb8(96, 184, 250),
        slider::Status::Active => ACCENT,
    };

    slider::Style {
        rail: slider::Rail {
            backgrounds: (Background::Color(ACCENT), Background::Color(SLIDER_TRACK)),
            width: 4.0,
            border: Border {
                radius: 2.0.into(),
                ..Default::default()
            },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle { radius: 7.0 },
            background: Background::Color(handle_color),
            border_width: 0.0,
            border_color: Color::TRANSPARENT,
        },
    }
}
