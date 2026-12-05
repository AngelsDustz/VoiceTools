use crate::app::{Message, State};
use crate::ui::widgets::vowel_space::VowelSpace;
use iced::widget::{Canvas, column, progress_bar, row, text};
use iced::{Element, Length};

/// Numbers are median-smoothed and shown only while voiced; otherwise "—".
/// TODO: spectrogram + LPC envelope, target zones for F1/F2 and brightness.
pub fn view(s: &State) -> Element<'_, Message> {
    let smoothed = s.smoothed_formants();
    let cell = |label: &'static str, i: usize| {
        let v = smoothed.map_or("—".to_string(), |f| format!("{:.0} Hz", f[i]));
        column![text(label).size(16), text(v).size(40)].spacing(4)
    };
    let (brightness_label, brightness) = match s.brightness() {
        Some(b) => (format!("Brightness {b:.0} / 100"), b / 100.0),
        None => ("Brightness —".to_string(), 0.0),
    };
    column![
        row![cell("F1", 0), cell("F2", 1), cell("F3", 2)].spacing(48),
        text(brightness_label).size(18),
        progress_bar(0.0..=1.0, brightness)
            .girth(8)
            .style(crate::ui::style::meter),
        Canvas::new(VowelSpace { trail: &s.formant_trail }).width(Length::Fill).height(Length::Fill),
        text("Rough guides: LPC formants lock onto harmonics at high pitch; brightness depends on the vowel.").size(13),
    ]
    .spacing(12)
    .into()
}
