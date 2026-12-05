//! Scrolling pitch-over-time plot. Unvoiced frames (`None`) render as gaps.

use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme, mouse};

/// Display range (Hz) on a log axis.
const LO: f32 = 60.0;
const HI: f32 = 600.0;

pub struct PitchGraph<'a> {
    pub history: &'a [Option<f32>],
    pub target: (f32, f32),
}

fn y_of(hz: f32, h: f32) -> f32 {
    let t = ((hz.clamp(LO, HI) / LO).log2() / (HI / LO).log2()).clamp(0.0, 1.0);
    h * (1.0 - t)
}

impl<M> canvas::Program<M> for PitchGraph<'_> {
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

        let (top, bottom) = (y_of(self.target.1, h), y_of(self.target.0, h));
        frame.fill_rectangle(
            Point::new(0.0, top),
            Size::new(w, bottom - top),
            Color {
                a: 0.18,
                ..pal.success.base.color
            },
        );

        let n = self.history.len();
        let line = Stroke::default()
            .with_width(2.0)
            .with_color(pal.primary.base.color);
        let mut run: Vec<Point> = Vec::new();
        let flush = |run: &mut Vec<Point>, frame: &mut Frame| {
            if run.len() > 1 {
                frame.stroke(
                    &Path::new(|b| {
                        b.move_to(run[0]);
                        run[1..].iter().for_each(|p| b.line_to(*p));
                    }),
                    line,
                );
            }
            run.clear();
        };
        for (i, hz) in self.history.iter().enumerate() {
            match hz {
                Some(hz) => run.push(Point::new(
                    super::x_of(i, n, crate::app::HISTORY_LEN, w),
                    y_of(*hz, h),
                )),
                None => flush(&mut run, &mut frame),
            }
        }
        flush(&mut run, &mut frame);
        vec![frame.into_geometry()]
    }
}
