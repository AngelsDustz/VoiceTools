//! F1/F2 vowel-space plot in the phonetic convention: F2 decreases left-to-right, F1 downward.

use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke, Text};
use iced::{Color, Pixels, Point, Rectangle, Renderer, Theme, mouse};

const F1_RANGE: (f32, f32) = (200.0, 1000.0);
const F2_RANGE: (f32, f32) = (600.0, 3000.0);

pub struct VowelSpace<'a> {
    /// Recent (F1, F2) pairs, oldest first. The last one is drawn as the current position.
    pub trail: &'a [[f32; 3]],
}

fn pos(f1: f32, f2: f32, w: f32, h: f32) -> Point {
    let x = 1.0 - (f2.clamp(F2_RANGE.0, F2_RANGE.1) - F2_RANGE.0) / (F2_RANGE.1 - F2_RANGE.0);
    let y = (f1.clamp(F1_RANGE.0, F1_RANGE.1) - F1_RANGE.0) / (F1_RANGE.1 - F1_RANGE.0);
    Point::new(x * w, y * h)
}

impl<M> canvas::Program<M> for VowelSpace<'_> {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let pal = theme.extended_palette();
        let (w, h) = (bounds.width, bounds.height);
        let muted = Color {
            a: 0.5,
            ..pal.background.base.text
        };

        frame.stroke(
            &Path::rectangle(Point::ORIGIN, bounds.size()),
            Stroke::default().with_width(1.0).with_color(muted),
        );
        let label = |frame: &mut Frame, s: &str, p: Point| {
            frame.fill_text(Text {
                content: s.to_string(),
                position: p,
                color: muted,
                size: Pixels(12.0),
                ..Text::default()
            });
        };
        label(&mut frame, "F2 high", Point::new(4.0, h - 16.0));
        label(&mut frame, "F2 low", Point::new(w - 48.0, h - 16.0));
        label(&mut frame, "F1 low", Point::new(4.0, 4.0));
        label(&mut frame, "F1 high", Point::new(4.0, h - 32.0));

        let n = self.trail.len();
        for (i, f) in self.trail.iter().enumerate() {
            let age = (i + 1) as f32 / n as f32; // newest = 1.0
            let current = i + 1 == n;
            let color = Color {
                a: 0.15 + 0.85 * age,
                ..pal.primary.strong.color
            };
            frame.fill(
                &Path::circle(pos(f[0], f[1], w, h), if current { 8.0 } else { 3.0 }),
                color,
            );
        }
        vec![frame.into_geometry()]
    }
}
