//! The side view's colour bar with its end labels.

use super::common::{colour_ramp, compact_number, draw_text};
use super::map::Scalar;
use super::Msg;
use bowshock_ui::theme;
use bowshock_ui::units::Unit;
use iced::widget::canvas::{self, Frame, Geometry};
use iced::{alignment, mouse, Point, Rectangle, Renderer, Theme};

/// Width of the colour bar with its labels.
pub(super) const BAR_W: f32 = 250.0;

/// The colour bar with its end labels.
pub(super) struct Bar {
    /// The colour range in use.
    pub(super) range: (f32, f32),
    pub(super) scalar: Scalar,
    pub(super) dark: bool,
    pub(super) unit: &'static Unit,
    /// The range is the user's fit, not the picture's own.
    pub(super) fitted: bool,
}

impl Bar {
    /// The labels at the two ends of the bar.
    fn labels(&self) -> (String, String) {
        let (lo, hi) = self.range;
        match self.scalar {
            Scalar::Mach if lo == 0.0 => ("0".to_string(), format!("{hi:.2}")),
            Scalar::Mach => (format!("{lo:.2}"), format!("{hi:.2}")),
            Scalar::Cp => (format!("{lo:+.2}"), format!("{hi:+.2}")),
            Scalar::Schlieren => {
                let per = |log: f32| compact_number(10f64.powf(f64::from(log)) * self.unit.to_si);
                (per(lo), format!("{} /{}", per(hi), self.unit.symbol))
            }
        }
    }
}

impl canvas::Program<Msg> for Bar {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        use iced::advanced::text::Alignment::{Left, Right};
        let t = theme::tokens(theme);
        let mut f = Frame::new(renderer, bounds.size());
        let (lo, hi) = self.labels();
        let (x0, x1) = (54.0, bounds.width - 96.0);
        let y0 = bounds.height / 2.0 - 5.0;
        let outline = if self.fitted { t.accent } else { t.line_200 };
        colour_ramp(&mut f, self.scalar.stops(self.dark), (x0, x1), y0, 48, outline, (self.scalar == Scalar::Cp).then_some(t.ink_muted));
        draw_text(&mut f, &lo, Point::new(x0 - 5.0, bounds.height / 2.0), t.ink_muted, 10.5, Right, alignment::Vertical::Center);
        draw_text(&mut f, &hi, Point::new(x1 + 5.0, bounds.height / 2.0), t.ink_muted, 10.5, Left, alignment::Vertical::Center);
        vec![f.into_geometry()]
    }
}
