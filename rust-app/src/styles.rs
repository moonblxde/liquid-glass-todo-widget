use iced::widget::{button, container, scrollable, slider, text_editor, text_input};
use iced::{gradient, Background, Border, Color, Radians, Theme};

pub const TEXT_PRIMARY: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.98);
pub const TEXT_SECONDARY: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.66);
pub const TEXT_MUTED: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.42);
pub const TEXT_COMPLETED: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.58);
pub const DANGER: Color = Color::from_rgb(0.88, 0.56, 0.56);
pub const UPDATE_BADGE: Color = Color::from_rgb(0.92, 0.36, 0.36);

pub fn color_with_alpha(c: Color, alpha: f32) -> Color {
    Color {
        a: c.a * alpha.clamp(0.0, 1.0),
        ..c
    }
}

pub fn glass_window_container(darkness: u8, blur_opacity: u8) -> impl Fn(&Theme) -> container::Style {
    glass_window_container_alpha(darkness, blur_opacity, 1.0)
}

pub fn glass_window_container_alpha(
    darkness: u8,
    _blur_opacity: u8,
    alpha: f32,
) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| {
        let a = alpha.clamp(0.0, 1.0);
        let dark_factor = (darkness as f32 / 100.0).clamp(0.0, 1.0);

        // Pure neutral black darkness tint (strictly black, zero blue, white or other color shift):
        let dark_alpha = dark_factor * 0.94 * a;

        let bg_color = if dark_alpha < 0.005 {
            Color::TRANSPARENT
        } else {
            Color::from_rgba(0.0, 0.0, 0.0, dark_alpha)
        };

        container::Style {
            text_color: Some(Color {
                a: TEXT_PRIMARY.a * a,
                ..TEXT_PRIMARY
            }),
            background: Some(Background::Color(bg_color)),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.14 * a),
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn task_card_animated(
    completed: bool,
    hover: f32,
    alpha: f32,
) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| {
        let h = hover.clamp(0.0, 1.0);
        let a = alpha.clamp(0.0, 1.0);
        let (top_base, bot_base, base_border, txt_col) = if completed {
            (0.035, 0.015, 0.06, TEXT_COMPLETED)
        } else {
            (0.08, 0.03, 0.10, TEXT_PRIMARY)
        };
        let bg_boost = h * 0.03;
        let grad = gradient::Linear::new(Radians(std::f32::consts::PI))
            .add_stop(0.0, Color::from_rgba(1.0, 1.0, 1.0, (top_base + bg_boost) * a))
            .add_stop(1.0, Color::from_rgba(1.0, 1.0, 1.0, (bot_base + bg_boost * 0.5) * a));

        let border_alpha = (base_border + (0.40 - base_border) * h) * a;
        container::Style {
            text_color: Some(Color {
                a: txt_col.a * a,
                ..txt_col
            }),
            background: Some(Background::Gradient(grad.into())),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, border_alpha),
                width: 1.0,
                radius: 10.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn folder_card_animated(
    hover: f32,
    drop_highlight: f32,
) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| {
        let h = hover.clamp(0.0, 1.0);
        let d = drop_highlight.clamp(0.0, 1.0);
        let bg_boost = h * 0.03 + d * 0.09;
        let bot_boost = h * 0.015 + d * 0.05;
        let grad = gradient::Linear::new(Radians(std::f32::consts::PI))
            .add_stop(0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.08 + bg_boost))
            .add_stop(1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.03 + bot_boost));

        let hover_border = 0.10 + (0.40 - 0.10) * h;
        let border_alpha = hover_border + (0.62 - hover_border) * d;
        container::Style {
            text_color: Some(TEXT_PRIMARY),
            background: Some(Background::Gradient(grad.into())),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, border_alpha),
                width: 1.0,
                radius: 10.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn drag_preview_slot(alpha: f32) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| {
        let a = alpha.clamp(0.0, 1.0);
        container::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.055 * a))),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.28 * a),
                width: 1.0,
                radius: 10.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn task_card_dragging(completed: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| {
        let (top_a, bot_a, txt_col) = if completed {
            (0.09, 0.04, TEXT_COMPLETED)
        } else {
            (0.15, 0.08, TEXT_PRIMARY)
        };
        let grad = gradient::Linear::new(Radians(std::f32::consts::PI))
            .add_stop(0.0, Color::from_rgba(1.0, 1.0, 1.0, top_a))
            .add_stop(1.0, Color::from_rgba(1.0, 1.0, 1.0, bot_a));

        container::Style {
            text_color: Some(txt_col),
            background: Some(Background::Gradient(grad.into())),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.48),
                width: 1.0,
                radius: 10.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn icon_button_alpha(alpha: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let a = alpha.clamp(0.0, 1.0);
        let bg_alpha = match status {
            button::Status::Hovered => 0.16,
            button::Status::Pressed => 0.12,
            _ => 0.07,
        };
        let border_alpha = match status {
            button::Status::Hovered | button::Status::Pressed => 0.24,
            _ => 0.09,
        };
        button::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, bg_alpha * a))),
            text_color: match status {
                button::Status::Hovered | button::Status::Pressed => Color::from_rgba(1.0, 1.0, 1.0, a),
                _ => color_with_alpha(TEXT_SECONDARY, a),
            },
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, border_alpha * a),
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn icon_button(theme: &Theme, status: button::Status) -> button::Style {
    icon_button_alpha(1.0)(theme, status)
}

pub fn icon_button_active_alpha(alpha: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let bg_alpha = match status {
            button::Status::Hovered => 0.24,
            button::Status::Pressed => 0.28,
            _ => 0.16,
        };
        button::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, bg_alpha * alpha))),
            text_color: Color::from_rgba(1.0, 1.0, 1.0, alpha),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.30 * alpha),
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn icon_button_active(theme: &Theme, status: button::Status) -> button::Style {
    icon_button_active_alpha(1.0)(theme, status)
}

pub fn clear_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, border_col, text_col) = match status {
        button::Status::Hovered | button::Status::Pressed => (
            Color::from_rgba(0.88, 0.56, 0.56, 0.18),
            Color::from_rgba(0.88, 0.56, 0.56, 0.45),
            DANGER,
        ),
        _ => (
            Color::from_rgba(1.0, 1.0, 1.0, 0.06),
            Color::from_rgba(1.0, 1.0, 1.0, 0.14),
            TEXT_SECONDARY,
        ),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: text_col,
        border: Border {
            color: border_col,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn icon_button_disabled(_theme: &Theme, _status: button::Status) -> button::Style {
    button::Style {
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.03))),
        text_color: Color::from_rgba(1.0, 1.0, 1.0, 0.25),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.05),
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn progress_track(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.12))),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.10),
            width: 1.0,
            radius: 3.0.into(),
        },
        ..Default::default()
    }
}

pub fn progress_fill(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.94))),
        border: Border {
            radius: 3.0.into(),
            ..Border::default()
        },
        ..Default::default()
    }
}

pub fn glass_slider_alpha(alpha: f32) -> impl Fn(&Theme, slider::Status) -> slider::Style {
    move |_theme: &Theme, status: slider::Status| {
        let a = alpha.clamp(0.0, 1.0);
        let (handle_col, rail_col) = match status {
            slider::Status::Hovered | slider::Status::Dragged => (
                Color::from_rgba(1.0, 1.0, 1.0, a),
                Color::from_rgba(1.0, 1.0, 1.0, 0.55 * a),
            ),
            _ => (
                Color::from_rgba(1.0, 1.0, 1.0, 0.88 * a),
                Color::from_rgba(1.0, 1.0, 1.0, 0.30 * a),
            ),
        };

        slider::Style {
            rail: slider::Rail {
                backgrounds: (
                    Background::Color(rail_col),
                    Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.12 * a)),
                ),
                width: 3.0,
                border: Border {
                    radius: 2.0.into(),
                    width: 0.0,
                    color: Color::TRANSPARENT,
                },
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Circle { radius: 6.0 },
                background: Background::Color(handle_col),
                border_color: Color::from_rgba(0.0, 0.0, 0.0, 0.35 * a),
                border_width: 1.0,
            },
        }
    }
}

pub fn glass_input_box(alpha: f32) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| {
        container::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.07 * alpha))),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.20 * alpha),
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn transparent_text_editor_alpha(alpha: f32) -> impl Fn(&Theme, text_editor::Status) -> text_editor::Style {
    move |_theme: &Theme, _status: text_editor::Status| {
        text_editor::Style {
            background: Background::Color(Color::TRANSPARENT),
            border: Border::default(),
            placeholder: Color::from_rgba(1.0, 1.0, 1.0, 0.42 * alpha),
            value: Color::from_rgba(1.0, 1.0, 1.0, 0.98 * alpha),
            selection: Color::from_rgba(1.0, 1.0, 1.0, 0.22 * alpha),
        }
    }
}


pub fn check_button_alpha(
    completed: bool,
    alpha: f32,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let a = alpha.clamp(0.0, 1.0);
        let is_hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        if completed {
            let bg = if is_hovered {
                Color::from_rgba(1.0, 1.0, 1.0, a)
            } else {
                Color::from_rgba(0.95, 0.96, 0.98, a)
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: Color::from_rgba(0.137, 0.149, 0.173, a),
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, a),
                    width: 1.0,
                    radius: 7.0.into(),
                },
                ..Default::default()
            }
        } else {
            let bg = if is_hovered {
                Color::from_rgba(1.0, 1.0, 1.0, 0.14 * a)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.06 * a)
            };
            let border_col = if is_hovered {
                Color::from_rgba(1.0, 1.0, 1.0, 0.55 * a)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.28 * a)
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: Color {
                    a: TEXT_PRIMARY.a * a,
                    ..TEXT_PRIMARY
                },
                border: Border {
                    color: border_col,
                    width: 1.0,
                    radius: 7.0.into(),
                },
                ..Default::default()
            }
        }
    }
}

pub fn menu_item_button_alpha(alpha: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let a = alpha.clamp(0.0, 1.0);
        let bg = match status {
            button::Status::Hovered => Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.14 * a))),
            button::Status::Pressed => Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.10 * a))),
            _ => None,
        };
        button::Style {
            background: bg,
            text_color: match status {
                button::Status::Hovered | button::Status::Pressed => Color::from_rgba(1.0, 1.0, 1.0, a),
                _ => color_with_alpha(TEXT_PRIMARY, a),
            },
            border: Border {
                radius: 6.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn menu_item_danger_alpha(alpha: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let a = alpha.clamp(0.0, 1.0);
        let (bg, text_col) = match status {
            button::Status::Hovered | button::Status::Pressed => (
                Some(Background::Color(Color::from_rgba(0.88, 0.56, 0.56, 0.18 * a))),
                color_with_alpha(DANGER, a),
            ),
            _ => (None, color_with_alpha(TEXT_PRIMARY, a)),
        };
        button::Style {
            background: bg,
            text_color: text_col,
            border: Border {
                radius: 6.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn menu_item_selected_alpha(alpha: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let a = alpha.clamp(0.0, 1.0);
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => Color::from_rgba(1.0, 1.0, 1.0, 0.14 * a),
            _ => Color::from_rgba(1.0, 1.0, 1.0, 0.09 * a),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: Color::from_rgba(1.0, 1.0, 1.0, a),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.42 * a),
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn glass_tooltip_colors(darkness: u8, alpha: f32) -> (Color, Color) {
    let a = alpha.clamp(0.0, 1.0);
    let bg_base = ((darkness as f32 / 100.0) * 0.94).max(0.76);
    let bg_color = Color::from_rgba(0.05, 0.05, 0.06, bg_base * a);
    let border_color = Color::from_rgba(1.0, 1.0, 1.0, 0.18 * a);
    (bg_color, border_color)
}

pub fn glass_text_input_alpha(alpha: f32) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_theme: &Theme, _status: text_input::Status| {
        let a = alpha.clamp(0.0, 1.0);
        text_input::Style {
            background: Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.08 * a)),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.24 * a),
                width: 1.0,
                radius: 6.0.into(),
            },
            icon: color_with_alpha(TEXT_SECONDARY, a),
            placeholder: color_with_alpha(TEXT_MUTED, a),
            value: color_with_alpha(TEXT_PRIMARY, a),
            selection: Color::from_rgba(1.0, 1.0, 1.0, 0.22 * a),
        }
    }
}

pub fn glass_text_input(theme: &Theme, status: text_input::Status) -> text_input::Style {
    glass_text_input_alpha(1.0)(theme, status)
}

pub fn menu_separator_alpha(alpha: f32) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| {
        let a = alpha.clamp(0.0, 1.0);
        container::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.12 * a))),
            ..Default::default()
        }
    }
}

pub fn glass_scrollable(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let mut base = scrollable::default(theme, status);
    base.container = container::Style::default();
    base.vertical_rail = scrollable::Rail {
        background: None,
        border: Border::default(),
        scroller: scrollable::Scroller {
            background: Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.18)),
            border: Border {
                radius: 2.0.into(),
                ..Border::default()
            },
        },
    };
    base
}

pub fn project_selector_chip(active: bool, alpha: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let a = alpha.clamp(0.0, 1.0);
        let is_hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg_alpha = if active {
            if is_hovered { 0.18 } else { 0.14 }
        } else if is_hovered {
            0.13
        } else {
            0.06
        };
        let border_alpha = if active {
            0.28
        } else if is_hovered {
            0.24
        } else {
            0.14
        };
        button::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, bg_alpha * a))),
            text_color: Color::from_rgba(1.0, 1.0, 1.0, 0.96 * a),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, border_alpha * a),
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn new_project_accent_button_alpha(alpha: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let a = alpha.clamp(0.0, 1.0);
        let (bg_a, border_a) = match status {
            button::Status::Hovered | button::Status::Pressed => (0.18, 0.42),
            _ => (0.10, 0.28),
        };
        button::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, bg_a * a))),
            text_color: Color::from_rgba(1.0, 1.0, 1.0, a),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, border_a * a),
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn update_dot_badge(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(UPDATE_BADGE)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 3.0.into(),
        },
        ..Default::default()
    }
}

pub fn update_primary_pill_alpha(alpha: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let a = alpha.clamp(0.0, 1.0);
        let bg_a = match status {
            button::Status::Hovered => 1.0,
            button::Status::Pressed => 0.84,
            _ => 0.94,
        };
        button::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, bg_a * a))),
            text_color: Color::from_rgba(0.07, 0.07, 0.08, a),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 11.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn update_secondary_pill_alpha(alpha: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let a = alpha.clamp(0.0, 1.0);
        let (bg_a, border_a) = match status {
            button::Status::Hovered => (0.14, 0.34),
            button::Status::Pressed => (0.10, 0.24),
            _ => (0.07, 0.20),
        };
        button::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, bg_a * a))),
            text_color: color_with_alpha(TEXT_PRIMARY, a),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, border_a * a),
                width: 1.0,
                radius: 11.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn info_badge_circle_alpha(hovered: bool, alpha: f32) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| {
        let a = alpha.clamp(0.0, 1.0);
        let (bg_a, border_a) = if hovered { (0.16, 0.44) } else { (0.06, 0.24) };
        container::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, bg_a * a))),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, border_a * a),
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn hotkey_field_button_alpha(
    recording: bool,
    alpha: f32,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let a = alpha.clamp(0.0, 1.0);
        let (bg_a, border_a) = if recording {
            (0.18, 0.56)
        } else {
            match status {
                button::Status::Hovered => (0.14, 0.34),
                button::Status::Pressed => (0.18, 0.40),
                _ => (0.07, 0.18),
            }
        };
        button::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, bg_a * a))),
            text_color: color_with_alpha(TEXT_PRIMARY, a),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, border_a * a),
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        }
    }
}
