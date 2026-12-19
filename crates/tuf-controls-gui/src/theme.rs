use iced::overlay::menu;
use iced::theme::Palette;
use iced::widget::{button, checkbox, container, pick_list, slider};
use iced::{Background, Border, Color, Shadow, Theme};

use crate::settings::{GlassAppearance, GuiSettings, UiStyle};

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

#[derive(Debug, Clone, Copy)]
pub struct UiPalette {
    pub is_glass: bool,
    pub is_dark: bool,
    pub text: Color,
    pub text_secondary: Color,
    pub muted: Color,
    pub accent: Color,
    pub success: Color,
    pub warning: Color,
    pub error: Color,
    pub border: Color,
}

impl UiPalette {
    pub fn for_settings(settings: &GuiSettings) -> Self {
        match (settings.ui_style, settings.glass_appearance) {
            (UiStyle::Classic, _) => Self {
                is_glass: false,
                is_dark: true,
                text: TEXT,
                text_secondary: TEXT_SECONDARY,
                muted: MUTED,
                accent: ACCENT,
                success: SUCCESS,
                warning: WARNING,
                error: ERROR,
                border: BORDER,
            },
            (UiStyle::Glass, GlassAppearance::Dark) => Self {
                is_glass: true,
                is_dark: true,
                text: Color::from_rgb8(245, 245, 247),
                text_secondary: Color::from_rgb8(210, 212, 220),
                muted: Color::from_rgb8(156, 163, 175),
                accent: Color::from_rgb8(90, 200, 250),
                success: Color::from_rgb8(94, 214, 146),
                warning: Color::from_rgb8(255, 194, 88),
                error: Color::from_rgb8(255, 108, 114),
                border: Color::from_rgba(1.0, 1.0, 1.0, 0.22),
            },
            (UiStyle::Glass, GlassAppearance::Light) => Self {
                is_glass: true,
                is_dark: false,
                text: Color::from_rgb8(22, 22, 26),
                text_secondary: Color::from_rgb8(60, 60, 70),
                muted: Color::from_rgb8(98, 98, 110),
                accent: Color::from_rgb8(10, 132, 255),
                success: Color::from_rgb8(26, 148, 78),
                warning: Color::from_rgb8(186, 114, 12),
                error: Color::from_rgb8(204, 48, 56),
                border: Color::from_rgba(0.0, 0.0, 0.0, 0.16),
            },
        }
    }
}

pub fn app_theme(settings: &GuiSettings) -> Theme {
    let p = UiPalette::for_settings(settings);
    let (name, background) = match (settings.ui_style, settings.glass_appearance) {
        (UiStyle::Classic, _) => ("G-Helper Dark", BG),
        (UiStyle::Glass, GlassAppearance::Dark) => {
            ("Liquid Glass Dark", Color::from_rgb8(18, 22, 34))
        }
        (UiStyle::Glass, GlassAppearance::Light) => {
            ("Liquid Glass Light", Color::from_rgb8(232, 238, 248))
        }
    };
    Theme::custom(
        name.to_string(),
        Palette {
            background,
            text: p.text,
            primary: p.accent,
            success: p.success,
            warning: p.warning,
            danger: p.error,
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
            radius: 10.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(TEXT),
        ..Default::default()
    }
}

pub fn glass_modal_card(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme| {
        if dark {
            container::Style {
                background: Some(Background::Color(Color::from_rgba(0.08, 0.09, 0.12, 0.94))),
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.22),
                    width: 1.0,
                    radius: 14.0.into(),
                },
                shadow: Shadow::default(),
                text_color: Some(Color::from_rgb8(245, 245, 247)),
                ..Default::default()
            }
        } else {
            container::Style {
                background: Some(Background::Color(Color::from_rgba(0.95, 0.96, 0.99, 0.95))),
                border: Border {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.14),
                    width: 1.0,
                    radius: 14.0.into(),
                },
                shadow: Shadow::default(),
                text_color: Some(Color::from_rgb8(22, 22, 26)),
                ..Default::default()
            }
        }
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
        shadow: Shadow::default(),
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

// ---------------------------------------------------------------------------
// Liquid Glass translucent control stylers
// ---------------------------------------------------------------------------

pub fn glass_modal_backdrop(dark: bool) -> impl Fn(&Theme) -> container::Style {
    let color = if dark {
        Color::from_rgba(0.0, 0.0, 0.0, 0.45)
    } else {
        Color::from_rgba(0.10, 0.14, 0.22, 0.28)
    };
    move |_theme| container::Style {
        background: Some(Background::Color(color)),
        ..Default::default()
    }
}

pub fn glass_tile_button(
    active: bool,
    dark: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let accent = if dark {
            Color::from_rgb8(90, 200, 250)
        } else {
            Color::from_rgb8(10, 132, 255)
        };
        let bg = if dark {
            match (active, status) {
                (true, button::Status::Hovered) => Color::from_rgba(0.35, 0.78, 0.98, 0.22),
                (true, button::Status::Pressed) => Color::from_rgba(0.35, 0.78, 0.98, 0.16),
                (true, _) => Color::from_rgba(0.35, 0.78, 0.98, 0.14),
                (false, button::Status::Hovered) => Color::from_rgba(1.0, 1.0, 1.0, 0.16),
                (false, button::Status::Pressed) => Color::from_rgba(1.0, 1.0, 1.0, 0.08),
                (false, _) => Color::from_rgba(1.0, 1.0, 1.0, 0.07),
            }
        } else {
            match (active, status) {
                (true, button::Status::Hovered) => Color::from_rgba(0.04, 0.52, 1.0, 0.20),
                (true, button::Status::Pressed) => Color::from_rgba(0.04, 0.52, 1.0, 0.14),
                (true, _) => Color::from_rgba(0.04, 0.52, 1.0, 0.12),
                (false, button::Status::Hovered) => Color::from_rgba(0.0, 0.0, 0.0, 0.10),
                (false, button::Status::Pressed) => Color::from_rgba(0.0, 0.0, 0.0, 0.14),
                (false, _) => Color::from_rgba(1.0, 1.0, 1.0, 0.30),
            }
        };

        let (border_color, border_width, text_color) = if active {
            (
                accent,
                1.5,
                if dark {
                    Color::from_rgb8(245, 245, 247)
                } else {
                    Color::from_rgb8(18, 18, 22)
                },
            )
        } else {
            let border = if dark {
                match status {
                    button::Status::Hovered => Color::from_rgba(1.0, 1.0, 1.0, 0.30),
                    _ => Color::from_rgba(1.0, 1.0, 1.0, 0.14),
                }
            } else {
                match status {
                    button::Status::Hovered => Color::from_rgba(0.0, 0.0, 0.0, 0.24),
                    _ => Color::from_rgba(0.0, 0.0, 0.0, 0.12),
                }
            };
            let tc = if dark {
                Color::from_rgb8(216, 220, 228)
            } else {
                Color::from_rgb8(46, 48, 56)
            };
            (border, 1.0, tc)
        };

        button::Style {
            background: Some(Background::Color(bg)),
            text_color,
            border: Border {
                color: border_color,
                width: border_width,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn glass_flat_button(dark: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    glass_flat_button_rounded(dark, 7.0)
}

pub fn glass_flat_button_rounded(
    dark: bool,
    radius: f32,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let (bg, border_color, text_color) = if dark {
            let (bg, bc) = match status {
                button::Status::Hovered => (
                    Color::from_rgba(1.0, 1.0, 1.0, 0.18),
                    Color::from_rgba(1.0, 1.0, 1.0, 0.32),
                ),
                button::Status::Pressed => (
                    Color::from_rgba(1.0, 1.0, 1.0, 0.10),
                    Color::from_rgba(1.0, 1.0, 1.0, 0.20),
                ),
                _ => (
                    Color::from_rgba(1.0, 1.0, 1.0, 0.09),
                    Color::from_rgba(1.0, 1.0, 1.0, 0.18),
                ),
            };
            (bg, bc, Color::from_rgb8(245, 245, 247))
        } else {
            let (bg, bc) = match status {
                button::Status::Hovered => (
                    Color::from_rgba(0.0, 0.0, 0.0, 0.10),
                    Color::from_rgba(0.0, 0.0, 0.0, 0.24),
                ),
                button::Status::Pressed => (
                    Color::from_rgba(0.0, 0.0, 0.0, 0.14),
                    Color::from_rgba(0.0, 0.0, 0.0, 0.28),
                ),
                _ => (
                    Color::from_rgba(1.0, 1.0, 1.0, 0.36),
                    Color::from_rgba(0.0, 0.0, 0.0, 0.14),
                ),
            };
            (bg, bc, Color::from_rgb8(22, 22, 26))
        };

        button::Style {
            background: Some(Background::Color(bg)),
            text_color,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: radius.into(),
            },
            ..Default::default()
        }
    }
}

pub fn glass_brightness_button(
    active: bool,
    dark: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    glass_brightness_button_rounded(active, dark, 6.0)
}

pub fn glass_brightness_button_rounded(
    active: bool,
    dark: bool,
    radius: f32,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let accent = if dark {
            Color::from_rgb8(90, 200, 250)
        } else {
            Color::from_rgb8(10, 132, 255)
        };
        let bg = if dark {
            match (active, status) {
                (true, _) => Color::from_rgba(0.35, 0.78, 0.98, 0.20),
                (false, button::Status::Hovered) => Color::from_rgba(1.0, 1.0, 1.0, 0.18),
                (false, button::Status::Pressed) => Color::from_rgba(1.0, 1.0, 1.0, 0.10),
                (false, _) => Color::from_rgba(1.0, 1.0, 1.0, 0.08),
            }
        } else {
            match (active, status) {
                (true, _) => Color::from_rgba(0.04, 0.52, 1.0, 0.16),
                (false, button::Status::Hovered) => Color::from_rgba(0.0, 0.0, 0.0, 0.10),
                (false, button::Status::Pressed) => Color::from_rgba(0.0, 0.0, 0.0, 0.15),
                (false, _) => Color::from_rgba(1.0, 1.0, 1.0, 0.34),
            }
        };

        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if dark {
                Color::from_rgb8(245, 245, 247)
            } else {
                Color::from_rgb8(22, 22, 26)
            },
            border: Border {
                color: if active {
                    accent
                } else if dark {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.18)
                } else {
                    Color::from_rgba(0.0, 0.0, 0.0, 0.14)
                },
                width: if active { 1.5 } else { 1.0 },
                radius: radius.into(),
            },
            ..Default::default()
        }
    }
}

pub fn glass_pick_list(dark: bool) -> impl Fn(&Theme, pick_list::Status) -> pick_list::Style {
    move |_theme, status| {
        let accent = if dark {
            Color::from_rgb8(90, 200, 250)
        } else {
            Color::from_rgb8(10, 132, 255)
        };
        let (bg, border_color) = if dark {
            let bc = match status {
                pick_list::Status::Opened { .. } => accent,
                pick_list::Status::Hovered => Color::from_rgba(1.0, 1.0, 1.0, 0.32),
                _ => Color::from_rgba(1.0, 1.0, 1.0, 0.18),
            };
            let bg = match status {
                pick_list::Status::Hovered => Color::from_rgba(1.0, 1.0, 1.0, 0.16),
                _ => Color::from_rgba(1.0, 1.0, 1.0, 0.09),
            };
            (bg, bc)
        } else {
            let bc = match status {
                pick_list::Status::Opened { .. } => accent,
                pick_list::Status::Hovered => Color::from_rgba(0.0, 0.0, 0.0, 0.24),
                _ => Color::from_rgba(0.0, 0.0, 0.0, 0.14),
            };
            let bg = match status {
                pick_list::Status::Hovered => Color::from_rgba(0.0, 0.0, 0.0, 0.08),
                _ => Color::from_rgba(1.0, 1.0, 1.0, 0.42),
            };
            (bg, bc)
        };

        pick_list::Style {
            text_color: if dark {
                Color::from_rgb8(245, 245, 247)
            } else {
                Color::from_rgb8(22, 22, 26)
            },
            placeholder_color: if dark {
                Color::from_rgb8(156, 163, 175)
            } else {
                Color::from_rgb8(98, 98, 110)
            },
            handle_color: if dark {
                Color::from_rgb8(210, 212, 220)
            } else {
                Color::from_rgb8(60, 60, 70)
            },
            background: Background::Color(bg),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 7.0.into(),
            },
        }
    }
}

pub fn glass_pick_list_menu(dark: bool) -> impl Fn(&Theme) -> menu::Style {
    move |_theme| {
        if dark {
            menu::Style {
                background: Background::Color(Color::from_rgba(0.11, 0.12, 0.16, 0.96)),
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.20),
                    width: 1.0,
                    radius: 8.0.into(),
                },
                text_color: Color::from_rgb8(245, 245, 247),
                selected_text_color: Color::from_rgb8(245, 245, 247),
                selected_background: Background::Color(Color::from_rgba(0.35, 0.78, 0.98, 0.28)),
                shadow: Shadow::default(),
            }
        } else {
            menu::Style {
                background: Background::Color(Color::from_rgba(0.96, 0.97, 0.99, 0.96)),
                border: Border {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.15),
                    width: 1.0,
                    radius: 8.0.into(),
                },
                text_color: Color::from_rgb8(22, 22, 26),
                selected_text_color: Color::from_rgb8(22, 22, 26),
                selected_background: Background::Color(Color::from_rgba(0.04, 0.52, 1.0, 0.18)),
                shadow: Shadow::default(),
            }
        }
    }
}

pub fn glass_checkbox(dark: bool) -> impl Fn(&Theme, checkbox::Status) -> checkbox::Style {
    move |_theme, status| {
        let is_checked = match status {
            checkbox::Status::Active { is_checked }
            | checkbox::Status::Hovered { is_checked }
            | checkbox::Status::Disabled { is_checked } => is_checked,
        };
        let accent = if dark {
            Color::from_rgb8(90, 200, 250)
        } else {
            Color::from_rgb8(10, 132, 255)
        };
        let (bg, border_color) = if is_checked {
            (accent, accent)
        } else if dark {
            (
                Color::from_rgba(1.0, 1.0, 1.0, 0.10),
                Color::from_rgba(1.0, 1.0, 1.0, 0.28),
            )
        } else {
            (
                Color::from_rgba(1.0, 1.0, 1.0, 0.45),
                Color::from_rgba(0.0, 0.0, 0.0, 0.24),
            )
        };

        checkbox::Style {
            background: Background::Color(bg),
            icon_color: if dark {
                Color::from_rgb8(16, 18, 24)
            } else {
                Color::WHITE
            },
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 4.0.into(),
            },
            text_color: Some(if dark {
                Color::from_rgb8(216, 220, 228)
            } else {
                Color::from_rgb8(46, 48, 56)
            }),
        }
    }
}

pub fn glass_slider(dark: bool) -> impl Fn(&Theme, slider::Status) -> slider::Style {
    move |_theme, status| {
        let accent = if dark {
            Color::from_rgb8(90, 200, 250)
        } else {
            Color::from_rgb8(10, 132, 255)
        };
        let track = if dark {
            Color::from_rgba(1.0, 1.0, 1.0, 0.22)
        } else {
            Color::from_rgba(0.0, 0.0, 0.0, 0.18)
        };
        let handle = match status {
            slider::Status::Hovered | slider::Status::Dragged => {
                if dark {
                    Color::WHITE
                } else {
                    Color::from_rgb8(248, 250, 255)
                }
            }
            slider::Status::Active => accent,
        };

        slider::Style {
            rail: slider::Rail {
                backgrounds: (Background::Color(accent), Background::Color(track)),
                width: 4.0,
                border: Border {
                    radius: 2.0.into(),
                    ..Default::default()
                },
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Circle { radius: 7.0 },
                background: Background::Color(handle),
                border_width: 1.0,
                border_color: if dark {
                    Color::from_rgba(0.0, 0.0, 0.0, 0.25)
                } else {
                    Color::from_rgba(0.0, 0.0, 0.0, 0.18)
                },
            },
        }
    }
}
