//! Helpers the flow viewer's canvas overlays share: text, strokes, the readout panel, colour ramps and double clicks.

use super::map;
use bowshock_ui::theme::MONO;
use bowshock_ui::tokens::Tokens;
use iced::advanced::text::Alignment;
use iced::widget::canvas::{Frame, Path, Stroke, Text};
use iced::{alignment, Color, Pixels, Point, Size};
use std::time::{Duration, Instant};

const DOUBLE_CLICK: Duration = Duration::from_millis(350);

pub(super) fn draw_text(f: &mut Frame, content: &str, at: Point, color: Color, size: f32, ax: Alignment, ay: alignment::Vertical) {
    f.fill_text(Text { content: content.to_string(), position: at, color, size: Pixels(size), font: MONO, align_x: ax, align_y: ay, ..Text::default() });
}

pub(super) fn stroke(color: Color, width: f32) -> Stroke<'static> {
    Stroke::default().with_color(color).with_width(width)
}

/// A number in three characters or so: `0.42`, `12`, `3.4e2`.
pub(super) fn compact_number(v: f64) -> String {
    let a = v.abs();
    if a == 0.0 {
        "0".to_string()
    } else if (0.01..10.0).contains(&a) {
        format!("{v:.2}")
    } else if (10.0..1000.0).contains(&a) {
        format!("{v:.0}")
    } else {
        format!("{v:.1e}")
    }
}

/// Width of a readout panel holding `text`.
pub(super) fn panel_width(text: &str) -> f32 {
    6.6 * text.chars().count() as f32 + 12.0
}

/// A line of `text` on a translucent panel whose top left (`right`: top right) corner is `at`.
pub(super) fn readout_panel(f: &mut Frame, t: &Tokens, text: &str, at: Point, right: bool) {
    let w = panel_width(text);
    let x = if right { at.x - w } else { at.x };
    f.fill_rectangle(Point::new(x, at.y), Size::new(w, 18.0), t.bg_100.scale_alpha(0.86));
    draw_text(f, text, Point::new(x + 6.0, at.y + 9.0), t.ink, 11.0, Alignment::Left, alignment::Vertical::Center);
}

/// A colour ramp of `stops` from `x0` to `x1`, 10 px high from `y0`, in `steps` slices, with an `outline` and optionally a tick under its middle.
pub(super) fn colour_ramp(f: &mut Frame, stops: &[[u8; 3]], (x0, x1): (f32, f32), y0: f32, steps: u32, outline: Color, mid_tick: Option<Color>) {
    const H: f32 = 10.0;
    for k in 0..steps {
        let (a, b) = (x0 + (x1 - x0) * k as f32 / steps as f32, x0 + (x1 - x0) * (k + 1) as f32 / steps as f32);
        f.fill_rectangle(Point::new(a, y0), Size::new(b - a + 0.5, H), map::color(stops, (k as f32 + 0.5) / steps as f32));
    }
    f.stroke(&Path::rectangle(Point::new(x0, y0), Size::new(x1 - x0, H)), stroke(outline, 1.0));
    if let Some(color) = mid_tick {
        let mid = (x0 + x1) / 2.0;
        f.stroke(&Path::line(Point::new(mid, y0 + H), Point::new(mid, y0 + H + 3.0)), stroke(color, 1.0));
    }
}

/// Registers a left click at `p` against the one before it in `last`; true when it completes a double click.
pub(super) fn double_click(last: &mut Option<(Instant, Point)>, p: Point) -> bool {
    let now = Instant::now();
    if last.is_some_and(|(then, at)| now.duration_since(then) < DOUBLE_CLICK && at.distance(p) < 6.0) {
        *last = None;
        return true;
    }
    *last = Some((now, p));
    false
}
