//! One graph for practice: pitch (solid, log axis, target band), brightness (dashed, 0-100 on the
//! right axis) and volume (soft area along the bottom), all sharing one scrolling time axis.

use super::x_of;
use crate::ui::style;
use iced::widget::canvas::{self, Frame, Geometry, LineDash, Path, Stroke, Text};
use iced::{Color, Pixels, Point, Rectangle, Renderer, Size, Theme, mouse};

const LO: f32 = 70.0;
const HI: f32 = 500.0;
const TICKS_HZ: [f32; 6] = [100.0, 150.0, 200.0, 250.0, 300.0, 400.0];
const LEVEL_FLOOR_DB: f32 = -60.0;
/// Share of the plot height the volume area may occupy.
const VOLUME_SHARE: f32 = 0.22;
const MARGIN_L: f32 = 64.0;
const MARGIN_R: f32 = 40.0;
const MARGIN_T: f32 = 8.0;
const MARGIN_B: f32 = 24.0;

pub struct OverviewGraph<'a> {
    pub pitch: &'a [Option<f32>],
    pub brightness: &'a [Option<f32>],
    pub level_db: &'a [f32],
    pub target: (f32, f32),
    /// Number of samples the plot spans.
    pub capacity: usize,
}

fn y_of_hz(hz: f32, h: f32) -> f32 {
    let t = ((hz.clamp(LO, HI) / LO).log2() / (HI / LO).log2()).clamp(0.0, 1.0);
    h * (1.0 - t)
}

impl<M> canvas::Program<M> for OverviewGraph<'_> {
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
        let (pw, ph) = (
            bounds.width - MARGIN_L - MARGIN_R,
            bounds.height - MARGIN_T - MARGIN_B,
        );
        if pw <= 1.0 || ph <= 1.0 {
            return vec![frame.into_geometry()];
        }
        let origin = Point::new(MARGIN_L, MARGIN_T);
        let at = |x: f32, y: f32| Point::new(origin.x + x, origin.y + y);

        let ink = style::volume_color(theme);
        let muted = Color { a: 0.6, ..ink };
        let grid = Color { a: 0.10, ..ink };
        let pitch_c = style::pitch_color(theme);
        let bright_c = style::brightness_color(theme);
        let text = |frame: &mut Frame, s: String, p: Point, color: Color| {
            frame.fill_text(Text {
                content: s,
                position: p,
                color,
                size: Pixels(style::T_LABEL),
                ..Text::default()
            });
        };

        // Target band (behind everything).
        let (top, bottom) = (y_of_hz(self.target.1, ph), y_of_hz(self.target.0, ph));
        frame.fill_rectangle(
            at(0.0, top),
            Size::new(pw, bottom - top),
            Color {
                a: 0.16,
                ..style::good_color(theme)
            },
        );

        // Pitch gridlines + left axis.
        for hz in TICKS_HZ {
            let y = y_of_hz(hz, ph);
            frame.stroke(
                &Path::line(at(0.0, y), at(pw, y)),
                Stroke::default().with_width(1.0).with_color(grid),
            );
            text(
                &mut frame,
                format!("{hz:.0} Hz"),
                at(-MARGIN_L + 8.0, y - 7.0),
                muted,
            );
        }
        // Right axis: brightness 0-100 shares the same height.
        for v in [0.0f32, 50.0, 100.0] {
            text(
                &mut frame,
                format!("{v:.0}"),
                at(pw + 8.0, ph * (1.0 - v / 100.0) - 7.0),
                bright_c,
            );
        }

        // Volume: soft area at the bottom.
        let n = self.level_db.len();
        if n > 1 {
            let area = Path::new(|b| {
                b.move_to(at(x_of(0, n, self.capacity, pw), ph));
                for (i, db) in self.level_db.iter().enumerate() {
                    let t = ((db - LEVEL_FLOOR_DB) / -LEVEL_FLOOR_DB).clamp(0.0, 1.0);
                    b.line_to(at(
                        x_of(i, n, self.capacity, pw),
                        ph - t * ph * VOLUME_SHARE,
                    ));
                }
                b.line_to(at(pw, ph));
                b.close();
            });
            frame.fill(&area, Color { a: 0.22, ..ink });
        }

        // A series of optional values drawn as polylines; `None` breaks the line.
        let series = |frame: &mut Frame,
                      values: &[Option<f32>],
                      to_y: &dyn Fn(f32) -> f32,
                      stroke: Stroke| {
            let len = values.len();
            let mut run: Vec<Point> = Vec::new();
            let flush = |run: &mut Vec<Point>, frame: &mut Frame| {
                if run.len() > 1 {
                    frame.stroke(
                        &Path::new(|b| {
                            b.move_to(run[0]);
                            run[1..].iter().for_each(|p| b.line_to(*p));
                        }),
                        stroke,
                    );
                }
                run.clear();
            };
            for (i, v) in values.iter().enumerate() {
                match v {
                    Some(v) => run.push(at(x_of(i, len, self.capacity, pw), to_y(*v))),
                    None => flush(&mut run, frame),
                }
            }
            flush(&mut run, frame);
        };

        const DASH: &[f32] = &[6.0, 5.0];
        series(
            &mut frame,
            self.brightness,
            &|b| ph * (1.0 - b.clamp(0.0, 100.0) / 100.0),
            Stroke {
                line_dash: LineDash {
                    segments: DASH,
                    offset: 0,
                },
                ..Stroke::default().with_width(2.0).with_color(bright_c)
            },
        );
        series(
            &mut frame,
            self.pitch,
            &|hz| y_of_hz(hz, ph),
            Stroke::default().with_width(3.0).with_color(pitch_c),
        );

        // "Now" marker on the newest voiced pitch.
        if let Some(Some(hz)) = self.pitch.last() {
            frame.fill(&Path::circle(at(pw, y_of_hz(*hz, ph)), 6.0), pitch_c);
        }

        text(&mut frame, "older".into(), at(0.0, ph + 6.0), muted);
        text(&mut frame, "now".into(), at(pw - 20.0, ph + 6.0), muted);
        vec![frame.into_geometry()]
    }
}
