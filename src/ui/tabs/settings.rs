use crate::app::{Message, State};
use crate::audio;
use crate::domain::targets::{PITCH_TARGET_MAX, PITCH_TARGET_MIN};
use crate::ui::style;
use crate::ui::theme::AppTheme;
use iced::Element;
use iced::widget::{button, column, pick_list, row, slider, text};

/// TODO: F1/F2 + brightness targets, smoothing, window size.
pub fn view(s: &State) -> Element<'_, Message> {
    let (lo, hi) = s.targets.pitch_hz;
    let range = PITCH_TARGET_MIN..=PITCH_TARGET_MAX;
    let options = audio::choices(&s.devices, s.input_device.as_deref());
    let selected = audio::selected_choice(&options, s.input_device.as_deref());
    column![
        text("Theme").size(24),
        pick_list(AppTheme::ALL, Some(s.theme), Message::ThemeSelected).width(iced::Length::Fill),
        text("Input device").size(24),
        row![
            pick_list(options, selected, Message::DeviceSelected).width(iced::Length::Fill),
            button(text("Refresh"))
                .style(style::outlined_button)
                .on_press(Message::RefreshDevices),
        ]
        .spacing(8),
        text("Pitch target").size(24),
        text(format!("Low: {lo:.0} Hz")),
        slider(range.clone(), lo, Message::TargetLowChanged).on_release(Message::TargetsCommitted),
        text(format!("High: {hi:.0} Hz")),
        slider(range, hi, Message::TargetHighChanged).on_release(Message::TargetsCommitted),
        button(text("Reset to default"))
            .style(style::outlined_button)
            .on_press(Message::ResetTargets),
    ]
    .spacing(12)
    .max_width(480)
    .into()
}
