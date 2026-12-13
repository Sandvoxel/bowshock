//! Curves plotted against something other than time: cut where x turns back, and the small helpers the plot group shares.

use bowshock_sim::{Event, EventKind, Sample};

use crate::simulate::channels::Channel;
use bowshock_ui::units::Unit;
use bowshock_ui::widgets::plot::{LineStyle, Panel};

/// One stretch of a curve plotted against something other than time, where x only grows or only shrinks: `points` ascending in
/// x (a shrinking stretch is reversed), the flight phase it is flown in, and whether that is after apogee.
#[derive(Debug, Clone, PartialEq)]
pub struct Stretch {
    /// `(x, y)`, ascending in x.
    pub points: Vec<(f64, f64)>,
    /// The phase, unique within the curve: `boost`, `coast`, `ascent` (a piece spanning burnout), `descent`, numbered `coast 2`,
    /// `descent 3`... when the curve turns back more than once in one phase.
    pub phase: String,
    /// Flown after apogee (drawn dashed).
    pub descent: bool,
}

/// Cuts the curve `(t, x, y)` where x turns back, so each piece is a function of x; neighbouring pieces share the turning sample. A piece
/// is named by its phase from the `burnout` and `apogee` times (s): descent, boost, coast, else ascent.
pub fn monotone_runs(curve: &[(f64, f64, f64)], burnout: f64, apogee: f64) -> Vec<Stretch> {
    let mut runs: Vec<Stretch> = Vec::new();
    let mut start = 0;
    let mut dir = 0.0f64;
    let close = |from: usize, to: usize, dir: f64, runs: &mut Vec<Stretch>| {
        let mut points: Vec<(f64, f64)> = curve[from..=to].iter().map(|&(_, x, y)| (x, y)).collect();
        if dir < 0.0 {
            points.reverse();
        }
        let (t0, t1) = (curve[from].0, curve[to].0);
        // Judged at its middle, so the piece that turns at the apogee sample is not split on which side the event fell.
        let descent = (t0 + t1) / 2.0 > apogee;
        // A piece flown almost wholly (90 %) before or after burnout is boost or coast: peak Mach lags burnout by a few samples.
        let span = (t1 - t0).max(f64::MIN_POSITIVE);
        // Burnout 0 means no burnout event: the ascent is not split.
        let base = if descent {
            "descent"
        } else if burnout <= 0.0 {
            "ascent"
        } else if burnout - t0 >= 0.9 * span {
            "boost"
        } else if t1 - burnout >= 0.9 * span {
            "coast"
        } else {
            "ascent"
        };
        let n = runs.iter().filter(|r| r.phase == base || r.phase.strip_prefix(base).is_some_and(|s| s.starts_with(' '))).count();
        let phase = if n == 0 { base.to_string() } else { format!("{base} {}", n + 1) };
        runs.push(Stretch { points, phase, descent });
    };
    for i in 1..curve.len() {
        let dx = curve[i].1 - curve[i - 1].1;
        if dx == 0.0 || !dx.is_finite() {
            continue;
        }
        if dir != 0.0 && dx.signum() != dir {
            close(start, i - 1, dir, &mut runs);
            start = i - 1;
        }
        dir = dx.signum();
    }
    if !curve.is_empty() {
        close(start, curve.len() - 1, dir, &mut runs);
    }
    runs
}

/// `samples`' value of `x` (display unit) at time `t`, interpolated; time itself for [`PlotX::Time`].
pub(super) fn x_at(samples: &[Sample], x: Option<(&Channel, &Unit)>, t: f64) -> f64 {
    let Some((c, unit)) = x else { return t };
    let i = samples.partition_point(|s| s.t <= t);
    let value = |s: &Sample| unit.from_si(c.si(s));
    match (i.checked_sub(1).and_then(|j| samples.get(j)), samples.get(i)) {
        (Some(a), Some(b)) if b.t > a.t => value(a) + (value(b) - value(a)) * (t - a.t) / (b.t - a.t),
        (Some(a), _) => value(a),
        (None, Some(b)) => value(b),
        (None, None) => 0.0,
    }
}

/// Invert a curve only when exactly one instant matches, including at a turning sample shared by two segments.
pub(super) fn time_at(samples: &[Sample], source: &Channel, unit: &Unit, x: f64) -> Option<f64> {
    let (first, rest) = samples.split_first()?;
    let value = |s: &Sample| unit.from_si(source.si(s));
    let mut a = first;
    let mut xa = value(a);
    let mut time = (x == xa).then_some(a.t);
    for b in rest {
        let xb = value(b);
        let hit = if x == xb {
            Some(b.t)
        } else if xa.is_finite() && xb.is_finite() && xa.min(xb) < x && x < xa.max(xb) && b.t > a.t {
            Some(a.t + (x - xa) / (xb - xa) * (b.t - a.t))
        } else {
            None
        };
        if let Some(t) = hit {
            if time.is_some_and(|previous| previous != t) {
                return None;
            }
            time = Some(t);
        }
        (a, xa) = (b, xb);
    }
    time
}

/// How many times the sampled curve `xs` passes `v` (a sample on `v` counts with the stretch that leaves it).
pub(super) fn crossings(xs: &[f64], v: f64) -> usize {
    xs.windows(2).filter(|w| w[0].min(w[1]) <= v && v < w[0].max(w[1])).count()
}

/// The header key of a plot drawn in phase pieces: the solid line is the powered/coasting ascent (named as the curve's pieces
/// are: `boost`, `coast`, `ascent`), the dashed one the `descent`. `None` when no piece is flown after apogee.
pub(super) fn phase_key(panel: &Panel) -> Option<Vec<(LineStyle, String)>> {
    if !panel.series.iter().any(|s| s.style == LineStyle::Dashed && s.name.contains("· descent")) {
        return None;
    }
    let mut ascent: Vec<&str> = Vec::new();
    for word in ["boost", "coast", "ascent"] {
        let tag = format!("· {word}");
        if panel.series.iter().any(|s| s.name.contains(&tag)) {
            ascent.push(word);
        }
    }
    Some(vec![(LineStyle::Solid, ascent.join("/")), (LineStyle::Dashed, "descent".into())])
}

/// The `(t, x, y)` curve of `samples` for plotting source `c` (in `unit`) against the x source `xc` (in `xu`).
pub(super) fn plot_curve(samples: &[Sample], (xc, xu): (&Channel, &Unit), c: &Channel, unit: &Unit) -> Vec<(f64, f64, f64)> {
    samples.iter().map(|s| (s.t, xu.from_si(xc.si(s)), unit.from_si(c.si(s)))).collect()
}

/// The time of the apogee event, infinite when the flight has none.
pub(super) fn apogee_time(events: &[Event]) -> f64 {
    events.iter().find(|ev| ev.kind == EventKind::Apogee).map_or(f64::INFINITY, |ev| ev.t)
}

/// The time of the last burnout, 0 when there is none.
pub(super) fn burnout_time(events: &[Event]) -> f64 {
    events.iter().filter(|ev| ev.kind == EventKind::Burnout).map(|ev| ev.t).fold(0.0, f64::max)
}

/// The x extent of a piece of a curve.
pub(super) fn span(points: &[(f64, f64)]) -> f64 {
    points.last().map_or(0.0, |l| (l.0 - points[0].0).abs())
}

/// `style`, or dashed where it would be solid: the look of a descent piece or a dropped stage.
pub(super) fn dashed_if_solid(style: LineStyle) -> LineStyle {
    if style == LineStyle::Solid {
        LineStyle::Dashed
    } else {
        style
    }
}
