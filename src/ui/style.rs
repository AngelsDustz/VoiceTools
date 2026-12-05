//! Material-3-flavoured widget styles: tonal surfaces, rounded shapes, pill buttons,
//! underlined tabs. Colours come from the active theme, so every theme gets the same look.

use iced::widget::{button, container, progress_bar};
use iced::{Background, Border, Color, Shadow, Theme, Vector};

/// 4 dp grid.
pub const SP_1: f32 = 4.0;
pub const SP_2: f32 = 8.0;
pub const SP_3: f32 = 12.0;
pub const SP_4: f32 = 16.0;
pub const SP_6: f32 = 24.0;

/// Shape scale (corner radius).
pub const R_MEDIUM: f32 = 12.0;
pub const R_LARGE: f32 = 20.0;
pub const R_FULL: f32 = 100.0;

/// Type scale (sp).
pub const T_DISPLAY: f32 = 48.0;
pub const T_HEADLINE: f32 = 28.0;
pub const T_TITLE: f32 = 18.0;
pub const T_BODY: f32 = 14.0;
pub const T_LABEL: f32 = 12.0;

fn with_alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

/// Elevated surface card. Light themes use a white surface; dark themes a lifted tonal surface.
pub fn card(theme: &Theme) -> container::Style {
    let p = theme.extended_palette();
    let surface = if p.is_dark {
        p.background.weak.color
    } else {
        Color::WHITE
    };
    container::Style {
        background: Some(Background::Color(surface)),
        text_color: Some(p.background.base.text),
        border: Border {
            radius: R_LARGE.into(),
            width: 1.0,
            color: with_alpha(p.background.base.text, 0.08),
        },
        shadow: Shadow {
            color: with_alpha(Color::BLACK, 0.12),
            offset: Vector::new(0.0, 1.0),
            blur_radius: 4.0,
        },
        ..container::Style::default()
    }
}

/// Tonal pill (status chips, legend).
pub fn chip(theme: &Theme) -> container::Style {
    let p = theme.extended_palette();
    container::Style {
        background: Some(Background::Color(p.background.strong.color)),
        text_color: Some(p.background.strong.text),
        border: Border {
            radius: R_FULL.into(),
            ..Border::default()
        },
        ..container::Style::default()
    }
}

/// Solid colour dot / swatch.
pub fn swatch(color: fn(&Theme) -> Color) -> impl Fn(&Theme) -> container::Style {
    move |theme| container::Style {
        background: Some(Background::Color(color(theme))),
        border: Border {
            radius: R_FULL.into(),
            ..Border::default()
        },
        ..container::Style::default()
    }
}

pub fn pitch_color(theme: &Theme) -> Color {
    theme.extended_palette().primary.base.color
}
pub fn brightness_color(theme: &Theme) -> Color {
    theme.extended_palette().warning.base.color
}
pub fn good_color(theme: &Theme) -> Color {
    theme.extended_palette().success.base.color
}
pub fn bad_color(theme: &Theme) -> Color {
    theme.extended_palette().danger.base.color
}
pub fn volume_color(theme: &Theme) -> Color {
    theme.extended_palette().background.base.text
}

/// Filled button: primary action.
pub fn filled_button(theme: &Theme, status: button::Status) -> button::Style {
    let p = theme.extended_palette();
    let (bg, text) = match status {
        button::Status::Hovered | button::Status::Pressed => {
            (p.primary.strong.color, p.primary.strong.text)
        }
        _ => (p.primary.base.color, p.primary.base.text),
    };
    let fade = if matches!(status, button::Status::Disabled) {
        0.4
    } else {
        1.0
    };
    button::Style {
        background: Some(Background::Color(with_alpha(bg, fade))),
        text_color: with_alpha(text, fade),
        border: Border {
            radius: R_FULL.into(),
            ..Border::default()
        },
        ..button::Style::default()
    }
}

/// Outlined button: secondary action.
pub fn outlined_button(theme: &Theme, status: button::Status) -> button::Style {
    let p = theme.extended_palette();
    let hover = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: hover.then(|| Background::Color(with_alpha(p.primary.base.color, 0.10))),
        text_color: p.primary.base.color,
        border: Border {
            radius: R_FULL.into(),
            width: 1.0,
            color: with_alpha(p.background.base.text, 0.3),
        },
        ..button::Style::default()
    }
}

/// Tab: active = primary text (the underline is drawn by the caller).
pub fn tab_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let p = theme.extended_palette();
        let hover = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: hover.then(|| Background::Color(with_alpha(p.primary.base.color, 0.08))),
            text_color: if active {
                p.primary.base.color
            } else {
                with_alpha(p.background.base.text, 0.7)
            },
            border: Border {
                radius: R_MEDIUM.into(),
                ..Border::default()
            },
            ..button::Style::default()
        }
    }
}

/// Rounded, thick progress track.
pub fn meter(theme: &Theme) -> progress_bar::Style {
    let p = theme.extended_palette();
    progress_bar::Style {
        background: Background::Color(p.background.strong.color),
        bar: Background::Color(p.primary.base.color),
        border: Border {
            radius: R_FULL.into(),
            ..Border::default()
        },
    }
}

/// Tab underline indicator.
pub fn tab_indicator(active: bool) -> impl Fn(&Theme) -> container::Style {
    move |theme| container::Style {
        background: active.then(|| Background::Color(theme.extended_palette().primary.base.color)),
        border: Border {
            radius: R_FULL.into(),
            ..Border::default()
        },
        ..container::Style::default()
    }
}
