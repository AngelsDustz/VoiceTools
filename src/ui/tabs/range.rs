use crate::app::{Message, State};
use iced::{
    Element,
    widget::{column, text},
};

pub fn view(s: &State) -> Element<'_, Message> {
    let fmt = |v: Option<f32>| v.map_or("—".to_string(), |hz| s.pitch_format.label(hz, 1));
    column![
        text(format!("Lowest: {}", fmt(s.range.min_hz))).size(28),
        text(format!("Highest: {}", fmt(s.range.max_hz))).size(28),
    ]
    .spacing(12)
    .into()
}
