//! Practice overview: live readouts on top, one combined graph below.

use crate::app::{HISTORY_LEN, Message, State};
use crate::domain::notes;
use crate::ui::style::{self, *};
use crate::ui::widgets::overview_graph::OverviewGraph;
use iced::widget::{Canvas, Space, column, container, progress_bar, row, text};
use iced::{Element, Length};

fn stat_card<'a>(
    title: &'a str,
    value: String,
    detail: String,
    extra: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut col = column![
        text(title).size(T_LABEL).style(muted),
        text(value).size(T_HEADLINE + 8.0),
        text(detail).size(T_BODY).style(muted),
    ]
    .spacing(SP_1);
    if let Some(e) = extra {
        col = col.push(e);
    }
    container(col)
        .padding(SP_4)
        .width(Length::FillPortion(1))
        .style(style::card)
        .into()
}

fn muted(theme: &iced::Theme) -> iced::widget::text::Style {
    let c = theme.extended_palette().background.base.text;
    iced::widget::text::Style {
        color: Some(iced::Color { a: 0.65, ..c }),
    }
}

fn legend_item<'a>(color: fn(&iced::Theme) -> iced::Color, label: &'a str) -> Element<'a, Message> {
    row![
        container(Space::new())
            .width(12)
            .height(12)
            .style(style::swatch(color)),
        text(label).size(T_LABEL).style(muted),
    ]
    .spacing(SP_2)
    .align_y(iced::Alignment::Center)
    .into()
}

pub fn view(s: &State) -> Element<'_, Message> {
    let (pitch_value, pitch_detail) = match s.latest.pitch_hz {
        Some(hz) => {
            let (name, cents) = notes::describe(hz);
            let (first, second) = s.pitch_format.order(name, format!("{hz:.0} Hz"));
            (first, format!("{second} · {cents:+.0} ct"))
        }
        None => ("—".to_string(), "no voiced pitch".to_string()),
    };

    let (range_value, range_detail) = match (s.range.min_hz, s.range.max_hz) {
        (Some(lo), Some(hi)) => s.pitch_format.order(
            format!("{}–{}", notes::describe(lo).0, notes::describe(hi).0),
            format!("{lo:.0}–{hi:.0} Hz"),
        ),
        _ => ("—".to_string(), "no voiced pitch yet".to_string()),
    };

    let (res_value, res_detail) = match s.brightness() {
        Some(b) => (format!("{b:.0}"), "brightness (0–100)".to_string()),
        None => ("—".to_string(), "brightness".to_string()),
    };
    let res_detail = match s.smoothed_formants() {
        Some(f) => format!("{res_detail} · F1 {:.0} · F2 {:.0}", f[0], f[1]),
        None => res_detail,
    };

    let level = ((s.latest.level_db + 60.0) / 60.0).clamp(0.0, 1.0);
    let meter = progress_bar(0.0..=1.0, level).girth(8).style(style::meter);

    let stats = row![
        stat_card("PITCH", pitch_value, pitch_detail, None),
        stat_card("RESONANCE", res_value, res_detail, None),
        stat_card(
            "VOLUME",
            format!("{:.0} dB", s.latest.level_db.max(-60.0)),
            "relative to full scale".into(),
            Some(meter.into()),
        ),
        stat_card("SESSION RANGE", range_value, range_detail, None),
    ]
    .spacing(SP_4);

    let legend = row![
        legend_item(style::pitch_color, "Pitch"),
        legend_item(style::brightness_color, "Brightness (dashed, right axis)"),
        legend_item(style::volume_color, "Volume"),
        legend_item(style::good_color, "Pitch target"),
    ]
    .spacing(SP_6);

    let graph = Canvas::new(OverviewGraph {
        pitch: &s.pitch_history,
        brightness: &s.brightness_history,
        level_db: &s.level_history,
        target: s.targets.pitch_hz,
        capacity: HISTORY_LEN,
    })
    .width(Length::Fill)
    .height(Length::Fill);

    column![
        stats,
        container(column![legend, graph].spacing(SP_3))
            .padding(SP_4)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(style::card),
    ]
    .spacing(SP_4)
    .into()
}
