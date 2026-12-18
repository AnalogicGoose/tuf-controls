use iced::theme::Palette;
use iced::widget::{button, container, slider};
use iced::{Background, Border, Color, Shadow, Theme};

pub const BG: Color = Color::from_rgb8(11, 16, 32); // #0B1020
pub const SURFACE: Color = Color::from_rgb8(30, 41, 59); // #1E293B
pub const SURFACE_HOVER: Color = Color::from_rgb8(38, 53, 77); // #26354D
pub const RIM: Color = Color::from_rgb8(51, 65, 85); // #334155
pub const GOOSE_BLUE: Color = Color::from_rgb8(78, 176, 255); // #4EB0FF
pub const GOOSE_BLUE_TINT: Color = Color::from_rgba(78.0 / 255.0, 176.0 / 255.0, 1.0, 0.13);
pub const GOOSE_VIOLET: Color = Color::from_rgb8(169, 162, 255); // #A9A2FF
pub const GOOSE_VIOLET_TINT: Color = Color::from_rgba(169.0 / 255.0, 162.0 / 255.0, 1.0, 0.14);
pub const GOOSE_ROSE: Color = Color::from_rgb8(233, 163, 196); // #E9A3C4
pub const GOOSE_ROSE_TINT: Color =
    Color::from_rgba(233.0 / 255.0, 163.0 / 255.0, 196.0 / 255.0, 0.14);
pub const TEXT: Color = Color::from_rgb8(248, 250, 252); // #F8FAFC
pub const MUTED: Color = Color::from_rgb8(148, 163, 184); // #94A3B8
pub const SUCCESS: Color = Color::from_rgb8(74, 222, 128); // #4ADE80
pub const BACKDROP: Color = Color::from_rgba(4.0 / 255.0, 8.0 / 255.0, 18.0 / 255.0, 0.78);

pub fn app_theme() -> Theme {
    Theme::custom(
        "AnalogicGoose".to_string(),
        Palette {
            background: BG,
            text: TEXT,
            primary: GOOSE_BLUE,
            success: SUCCESS,
            warning: GOOSE_VIOLET,
            danger: GOOSE_ROSE,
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

pub fn header_card_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(SURFACE)),
        border: Border {
            color: GOOSE_BLUE,
            width: 1.5,
            radius: 12.0.into(),
        },
        text_color: Some(TEXT),
        ..Default::default()
    }
}

pub fn card_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(SURFACE)),
        border: Border {
            color: RIM,
            width: 1.0,
            radius: 12.0.into(),
        },
        text_color: Some(TEXT),
        ..Default::default()
    }
}

pub fn badge_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(GOOSE_BLUE_TINT)),
        border: Border {
            color: GOOSE_BLUE,
            width: 1.0,
            radius: 6.0.into(),
        },
        text_color: Some(GOOSE_BLUE),
        ..Default::default()
    }
}

pub fn brand_pill_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(GOOSE_BLUE)),
        border: Border {
            color: GOOSE_BLUE,
            width: 0.0,
            radius: 6.0.into(),
        },
        text_color: Some(BG),
        ..Default::default()
    }
}

pub fn pending_badge_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(GOOSE_VIOLET_TINT)),
        border: Border {
            color: GOOSE_VIOLET,
            width: 1.0,
            radius: 6.0.into(),
        },
        text_color: Some(GOOSE_VIOLET),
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
        background: Some(Background::Color(BG)),
        border: Border {
            color: GOOSE_VIOLET,
            width: 1.5,
            radius: 14.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.55),
            offset: iced::Vector::new(0.0, 10.0),
            blur_radius: 28.0,
        },
        text_color: Some(TEXT),
        ..Default::default()
    }
}

pub fn tile_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let (bg, border_color, border_width, text_color) = if active {
            let bg = match status {
                button::Status::Hovered | button::Status::Pressed => {
                    Color::from_rgba(78.0 / 255.0, 176.0 / 255.0, 1.0, 0.20)
                }
                _ => GOOSE_BLUE_TINT,
            };
            (bg, GOOSE_BLUE, 2.0, TEXT)
        } else {
            let bg = match status {
                button::Status::Hovered | button::Status::Pressed => SURFACE_HOVER,
                _ => BG,
            };
            let border = match status {
                button::Status::Hovered => GOOSE_BLUE,
                _ => RIM,
            };
            (bg, border, 1.0, MUTED)
        };

        button::Style {
            background: Some(Background::Color(bg)),
            text_color,
            border: Border {
                color: border_color,
                width: border_width,
                radius: 10.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn segmented_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let (bg, border_color, text_color) = if active {
            (GOOSE_BLUE_TINT, GOOSE_BLUE, TEXT)
        } else {
            let bg = match status {
                button::Status::Hovered | button::Status::Pressed => SURFACE_HOVER,
                _ => BG,
            };
            (bg, RIM, MUTED)
        };

        button::Style {
            background: Some(Background::Color(bg)),
            text_color,
            border: Border {
                color: border_color,
                width: if active { 1.5 } else { 1.0 },
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn primary_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Color::from_rgb8(105, 190, 255),
        button::Status::Pressed => Color::from_rgb8(58, 155, 235),
        _ => GOOSE_BLUE,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: BG,
        border: Border {
            color: GOOSE_BLUE,
            width: 0.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn secondary_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, border_color) = match status {
        button::Status::Hovered | button::Status::Pressed => (SURFACE_HOVER, GOOSE_BLUE),
        _ => (BG, RIM),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: TEXT,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn danger_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => {
            Color::from_rgba(233.0 / 255.0, 163.0 / 255.0, 196.0 / 255.0, 0.24)
        }
        _ => GOOSE_ROSE_TINT,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: GOOSE_ROSE,
        border: Border {
            color: GOOSE_ROSE,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn battery_slider(_theme: &Theme, status: slider::Status) -> slider::Style {
    let handle_bg = match status {
        slider::Status::Hovered | slider::Status::Dragged => TEXT,
        slider::Status::Active => GOOSE_BLUE,
    };

    slider::Style {
        rail: slider::Rail {
            backgrounds: (Background::Color(GOOSE_BLUE), Background::Color(RIM)),
            width: 6.0,
            border: Border {
                radius: 3.0.into(),
                ..Default::default()
            },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle { radius: 8.0 },
            background: Background::Color(handle_bg),
            border_width: 2.0,
            border_color: TEXT,
        },
    }
}
