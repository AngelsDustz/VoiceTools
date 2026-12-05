use crate::app::{Message, State};
use crate::domain::notes;
use crate::ui::widgets::pitch_graph::PitchGraph;
use iced::widget::{Canvas, column, progress_bar, text};
use iced::{Element, Length};

pub fn view(s: &State) -> Element<'_, Message> {
    let (note, hz) = match s.latest.pitch_hz {
        Some(hz) => {
            let (name, cents) = notes::describe(hz);
            (format!("{name} ({cents:+.0}¢)"), format!("{hz:.1} Hz"))
        }
        None => ("—".to_string(), "no voiced pitch".to_string()),
    };
    // Map -60..0 dBFS onto the meter.
    let level = ((s.latest.level_db + 60.0) / 60.0).clamp(0.0, 1.0);
    column![
        text(note).size(56),
        text(hz).size(20),
        Canvas::new(PitchGraph {
            history: &s.pitch_history,
            target: s.targets.pitch_hz
        })
        .width(Length::Fill)
        .height(Length::Fill),
        text(format!("Level {:.0} dBFS (relative)", s.latest.level_db)).size(14),
        progress_bar(0.0..=1.0, level)
            .girth(8)
            .style(crate::ui::style::meter),
    ]
    .spacing(12)
    .into()
}
