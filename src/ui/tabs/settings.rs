use crate::app::{Message, State};
use crate::audio;
use crate::domain::notes::{self, PitchFormat};
use crate::domain::targets::{PITCH_TARGET_MAX, PITCH_TARGET_MIN, TargetUnit, target_midi_range};
use crate::ui::style;
use crate::ui::theme::AppTheme;
use iced::widget::{button, column, pick_list, row, scrollable, slider, text};
use iced::{Element, Length};

/// Label for one target limit. In note mode, a limit that isn't exactly on a note (set in Hz
/// earlier) shows its cents offset so it isn't mistaken for the note itself.
fn limit_label(s: &State, name: &str, hz: f32) -> String {
    if s.target_unit == TargetUnit::Hz {
        return format!("{name}: {}", s.pitch_format.label(hz, 0));
    }
    let (mut note, cents) = notes::describe(hz);
    if cents.abs() >= 0.5 {
        note = format!("{note} {cents:+.0}¢");
    }
    let (first, second) = s.pitch_format.order(note, format!("{hz:.0} Hz"));
    format!("{name}: {first} ({second})")
}

fn limit_slider<'a>(
    unit: TargetUnit,
    hz: f32,
    on_change: fn(f32) -> Message,
) -> Element<'a, Message> {
    match unit {
        TargetUnit::Hz => slider(PITCH_TARGET_MIN..=PITCH_TARGET_MAX, hz, on_change)
            .on_release(Message::TargetsCommitted)
            .into(),
        // Slides in semitones; the message still carries Hz.
        TargetUnit::Note => slider(target_midi_range(), notes::hz_to_midi(hz), move |midi| {
            on_change(notes::midi_to_hz(midi))
        })
        .on_release(Message::TargetsCommitted)
        .into(),
    }
}

/// TODO: F1/F2 + brightness targets, smoothing, window size.
pub fn view(s: &State) -> Element<'_, Message> {
    let (lo, hi) = s.targets.pitch_hz;
    let options = audio::choices(&s.devices, s.input_device.as_deref());
    let selected = audio::selected_choice(&options, s.input_device.as_deref());
    let content = column![
        text("Theme").size(24),
        pick_list(AppTheme::ALL, Some(s.theme), Message::ThemeSelected).width(Length::Fill),
        text("Input device").size(24),
        row![
            pick_list(options, selected, Message::DeviceSelected).width(Length::Fill),
            button(text("Refresh"))
                .style(style::outlined_button)
                .on_press(Message::RefreshDevices),
        ]
        .spacing(8),
        text("Pitch display").size(24),
        pick_list(
            PitchFormat::ALL,
            Some(s.pitch_format),
            Message::PitchFormatSelected
        )
        .width(Length::Fill),
        text("Pitch target").size(24),
        row![
            text("Set limits by"),
            pick_list(
                TargetUnit::ALL,
                Some(s.target_unit),
                Message::TargetUnitSelected
            ),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center),
        text(limit_label(s, "Low", lo)),
        limit_slider(s.target_unit, lo, Message::TargetLowChanged),
        text(limit_label(s, "High", hi)),
        limit_slider(s.target_unit, hi, Message::TargetHighChanged),
        button(text("Reset to default"))
            .style(style::outlined_button)
            .on_press(Message::ResetTargets),
    ]
    .spacing(12)
    .max_width(480);
    scrollable(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
