//! The Cd(Mach) strip the Flow field view picks its Mach number from.

use super::common::{draw_text, stroke};
use super::Msg;
use bowshock_ui::theme;
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, Path};
use iced::{alignment, mouse, Point, Rectangle, Renderer, Size, Theme};

/// The Cd(Mach) of the table as a strip to choose the Mach number from: a point is filled when it has a field and ringed when it is the
/// chosen one.
pub(super) struct Picker {
    /// `(mach, cd, has a field)`.
    pub(super) points: Vec<(f64, f64, bool)>,
    pub(super) selected: Option<f64>,
}

const PICK_PAD: f32 = 22.0;

impl Picker {
    /// Where Mach `m` and `cd` are in a strip of `bounds`.
    fn at(&self, bounds: Size, m: f64, cd: f64) -> Point {
        let (lo, hi) = self.points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), p| (l.min(p.0), h.max(p.0)));
        let top = self.points.iter().map(|p| p.1).fold(0.0f64, f64::max).max(0.05) * 1.15;
        let fx = if hi > lo { (m - lo) / (hi - lo) } else { 0.5 };
        Point::new(PICK_PAD + fx as f32 * (bounds.width - 2.0 * PICK_PAD), 8.0 + (1.0 - (cd / top) as f32) * (bounds.height - 26.0))
    }
}

impl canvas::Program<Msg> for Picker {
    type State = ();

    fn update(&self, _: &mut (), event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<Msg>> {
        let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event else { return None };
        let p = cursor.position_in(bounds)?;
        let nearest = self.points.iter().min_by(|a, b| {
            let (da, db) = ((self.at(bounds.size(), a.0, a.1).x - p.x).abs(), (self.at(bounds.size(), b.0, b.1).x - p.x).abs());
            da.total_cmp(&db)
        })?;
        Some(Action::publish(Msg::Pick(nearest.0)).and_capture())
    }

    fn mouse_interaction(&self, _: &(), bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(&self, _: &(), renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        use iced::advanced::text::Alignment::{Center, Left};
        let t = theme::tokens(theme);
        let size = bounds.size();
        let mut f = Frame::new(renderer, size);
        let base = size.height - 18.0;
        f.stroke(&Path::line(Point::new(PICK_PAD, base + 0.5), Point::new(size.width - PICK_PAD, base + 0.5)), stroke(t.line_200, 1.0));
        if self.points.len() > 1 {
            let path = Path::new(|b| {
                b.move_to(self.at(size, self.points[0].0, self.points[0].1));
                self.points[1..].iter().for_each(|p| b.line_to(self.at(size, p.0, p.1)));
            });
            f.stroke(&path, stroke(t.ink_muted, 1.4));
        }
        let mut last_label: Option<f32> = None;
        for (m, cd, has) in &self.points {
            let at = self.at(size, *m, *cd);
            if *has {
                f.fill(&Path::circle(at, 3.8), t.ink);
            } else {
                f.fill(&Path::circle(at, 3.6), t.bg_000);
                f.stroke(&Path::circle(at, 3.6), stroke(t.ink_muted, 1.3));
            }
            // a label only where there is room for it
            if last_label.is_none_or(|x| at.x - x >= 34.0) {
                draw_text(&mut f, &format!("{m:.2}"), Point::new(at.x, base + 4.0), t.ink_faint, 10.0, Center, alignment::Vertical::Top);
                last_label = Some(at.x);
            }
        }
        if let Some((m, cd, _)) = self.points.iter().find(|p| self.selected.is_some_and(|s| (s - p.0).abs() < 1e-9)) {
            let at = self.at(size, *m, *cd);
            f.stroke(&Path::circle(at, 7.0), stroke(t.accent, 1.8));
            f.fill(&Path::circle(at, 2.2), t.accent);
        }
        draw_text(&mut f, "Cd", Point::new(2.0, 2.0), t.ink_faint, 10.0, Left, alignment::Vertical::Top);
        vec![f.into_geometry()]
    }
}
