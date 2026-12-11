use super::*;

/// One sample of a track: time since ignition (s), metres east and north of the pad, altitude (m).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackPoint {
    /// Time since ignition, s.
    pub t: f64,
    /// Metres east of the pad.
    pub east: f64,
    /// Metres north of the pad.
    pub north: f64,
    /// Altitude above the pad, m.
    pub alt: f64,
}

impl TrackPoint {
    /// Distance from the pad over the ground, m.
    pub fn range(&self) -> f64 {
        self.east.hypot(self.north)
    }
}

/// A 95 % dispersion ellipse: centre, semi-axes and the major axis' angle (radians, counter-clockwise from east), metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ellipse {
    /// Centre, (east, north) m.
    pub centre: (f64, f64),
    /// Semi-major axis, m.
    pub semi_major: f64,
    /// Semi-minor axis, m.
    pub semi_minor: f64,
    /// Angle of the major axis, radians counter-clockwise from east.
    pub angle: f64,
}

impl Ellipse {
    /// The point at parameter `a` (radians) around the ellipse.
    pub fn at(&self, a: f64) -> (f64, f64) {
        let (x, y) = (self.semi_major * a.cos(), self.semi_minor * a.sin());
        let (s, c) = self.angle.sin_cos();
        (self.centre.0 + x * c - y * s, self.centre.1 + x * s + y * c)
    }
}

/// The ellipse that contains 95 % of normally distributed `points` (east, north): centred on their mean, axes from the
/// eigen-decomposition of the sample covariance scaled by the χ² (2 dof) 95 % quantile. `None` for fewer than 3 points.
pub fn confidence_ellipse(points: &[(f64, f64)]) -> Option<Ellipse> {
    if points.len() < 3 {
        return None;
    }
    let n = points.len() as f64;
    let (mx, my) = points.iter().fold((0.0, 0.0), |(x, y), p| (x + p.0, y + p.1));
    let (mx, my) = (mx / n, my / n);
    let (mut a, mut b, mut c) = (0.0, 0.0, 0.0);
    for p in points {
        let (dx, dy) = (p.0 - mx, p.1 - my);
        a += dx * dx;
        b += dx * dy;
        c += dy * dy;
    }
    let (a, b, c) = (a / (n - 1.0), b / (n - 1.0), c / (n - 1.0));
    let mid = (a + c) / 2.0;
    let rad = (((a - c) / 2.0).powi(2) + b * b).sqrt();
    let (l1, l2) = (mid + rad, (mid - rad).max(0.0));
    Some(Ellipse { centre: (mx, my), semi_major: (CHI2_95_2DOF * l1).sqrt(), semi_minor: (CHI2_95_2DOF * l2).sqrt(), angle: 0.5 * (2.0 * b).atan2(a - c) })
}

/// Compass bearing in degrees (0 = north, clockwise) of the offset (`east`, `north`).
pub fn bearing_deg(east: f64, north: f64) -> f64 {
    east.atan2(north).to_degrees().rem_euclid(360.0)
}

/// `337 m · 067°`: distance (in `dist`, at its decimals) and bearing from the pad.
pub fn landing_label(east: f64, north: f64, dist: &Unit) -> String {
    format!("{:.*} {} · {:03.0}°", dist.decimals, dist.from_si(east.hypot(north)), dist.symbol, bearing_deg(east, north).rem_euclid(360.0).round() % 360.0)
}

/// The smallest 1-2-5 × 10ⁿ spacing (m) that keeps rings at least `min_px` apart at `px_per_m`.
pub fn ring_spacing(px_per_m: f32, min_px: f32) -> f64 {
    if !(px_per_m.is_finite() && px_per_m > 0.0) {
        return 100.0;
    }
    let want = f64::from(min_px / px_per_m);
    let mag = 10f64.powf(want.log10().floor());
    [1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * mag).find(|s| *s >= want).unwrap_or(10.0 * mag)
}

/// What makes a track a dropped stage's flight (a booster after its separation) and not a whole flight's: it is drawn dashed, its
/// landing is a hollow square and its landing label starts with `name`.
#[derive(Debug, Clone, PartialEq)]
pub struct Dropped {
    /// The stage's name (`Booster`).
    pub name: String,
    /// The index, in [`GroundTrack::tracks`], of the whole flight's track it was dropped from: a click on its landing selects that
    /// flight.
    pub of: usize,
}

/// One flight's path.
#[derive(Debug, Clone)]
pub struct Track {
    /// Colour role: `Ink` for a lone flight (its apogee ring then draws in `accent`), `Series(1..4)` when compared.
    pub color: SeriesColor,
    /// Samples in time order; the last is the landing.
    pub points: Vec<TrackPoint>,
    /// Index of the apogee sample.
    pub apogee: Option<usize>,
    /// Dispersion runs' landings (east, north), drawn as dots at 45 % opacity.
    pub scatter: Vec<(f64, f64)>,
    /// Dashed 95 % ellipse around the scatter.
    pub ellipse: Option<Ellipse>,
    /// `Some` for the track of a dropped stage (see [`Dropped`]).
    pub dropped: Option<Dropped>,
}

impl Track {
    /// A track with no dispersion.
    pub fn new(color: SeriesColor, points: Vec<TrackPoint>) -> Self {
        let apogee = points.iter().enumerate().max_by(|a, b| a.1.alt.total_cmp(&b.1.alt)).map(|(i, _)| i);
        Track { color, points, apogee, scatter: Vec::new(), ellipse: None, dropped: None }
    }

    /// Adds dispersion landings and their 95 % ellipse.
    pub fn with_scatter(mut self, scatter: Vec<(f64, f64)>) -> Self {
        self.ellipse = confidence_ellipse(&scatter);
        self.scatter = scatter;
        self
    }

    /// The track of the stage `name` dropped from the flight whose track is `of`: `points` from its separation to its landing, no
    /// apogee ring.
    pub fn dropped(color: SeriesColor, points: Vec<TrackPoint>, name: impl Into<String>, of: usize) -> Self {
        Track { color, points, apogee: None, scatter: Vec::new(), ellipse: None, dropped: Some(Dropped { name: name.into(), of }) }
    }

    /// The landing sample.
    pub fn landing(&self) -> Option<&TrackPoint> {
        self.points.last()
    }

    /// The interpolated sample at time `t`; `None` before the first or after the last.
    pub fn at_time(&self, t: f64) -> Option<TrackPoint> {
        let p = &self.points;
        let (first, last) = (p.first()?, p.last()?);
        if !t.is_finite() || t < first.t || t > last.t {
            return None;
        }
        let i = p.partition_point(|q| q.t <= t);
        if i >= p.len() {
            return Some(*last);
        }
        Some(lerp(&p[i - 1], &p[i], t))
    }
}

pub(super) fn lerp(a: &TrackPoint, b: &TrackPoint, t: f64) -> TrackPoint {
    let k = if b.t > a.t { ((t - a.t) / (b.t - a.t)).clamp(0.0, 1.0) } else { 1.0 };
    TrackPoint { t: a.t + (b.t - a.t) * k, east: a.east + (b.east - a.east) * k, north: a.north + (b.north - a.north) * k, alt: a.alt + (b.alt - a.alt) * k }
}

/// The wind: its speed and the compass direction it blows *from*.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wind {
    /// Speed, m/s.
    pub speed: f64,
    /// Direction it blows from, degrees clockwise from north.
    pub from_deg: f64,
}

impl Wind {
    /// Unit vector (east, north) the wind blows toward.
    pub fn toward(&self) -> (f64, f64) {
        let a = (self.from_deg + 180.0).to_radians();
        (a.sin(), a.cos())
    }
}

/// Everything a [`GroundTrackView`] draws.
#[derive(Debug, Clone, Default)]
pub struct GroundTrack {
    /// One track per flight.
    pub tracks: Vec<Track>,
    /// Wind readout and arrow, top left.
    pub wind: Option<Wind>,
    /// Field radius from the pad, m (dashed `warn` circle).
    pub field_radius: Option<f64>,
    /// The display unit set: distances (rings, labels, tooltip) are in its altitude unit, the wind speed in its speed unit.
    pub units: UnitSystem,
}

impl GroundTrack {
    /// The unit distances are written in.
    pub(super) fn dist(&self) -> Unit {
        *Quantity::Altitude.unit_for(self.units)
    }

    /// The unit the wind speed is written in.
    pub(super) fn speed(&self) -> Unit {
        *Quantity::Velocity.unit_for(self.units)
    }

    /// `FIELD 300 m`, the key of the field circle.
    pub(super) fn field_label(&self) -> Option<String> {
        let dist = self.dist();
        self.field_radius.map(|r| format!("FIELD {} {}", fmt_m(dist.from_si(r)), dist.symbol))
    }

    /// The ground bounds (min east, min north, max east, max north) of the pad and everything drawn, m.
    pub fn extent(&self) -> (f64, f64, f64, f64) {
        let mut b = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        let mut take = |e: f64, n: f64| {
            b = (b.0.min(e), b.1.min(n), b.2.max(e), b.3.max(n));
        };
        for t in &self.tracks {
            for p in &t.points {
                take(p.east, p.north);
            }
            for s in &t.scatter {
                take(s.0, s.1);
            }
            if let Some(e) = &t.ellipse {
                for k in 0..32 {
                    let p = e.at(k as f64 / 32.0 * std::f64::consts::TAU);
                    take(p.0, p.1);
                }
            }
        }
        // The field ring is part of what the view shows: fitted to it, it never runs off the card.
        if let Some(r) = self.field_radius {
            take(-r, -r);
            take(r, r);
        }
        if b.2 - b.0 < 1.0 && b.3 - b.1 < 1.0 {
            let r = self.field_radius.unwrap_or(150.0);
            b = (-r, -r, r, r);
        }
        b
    }

    /// The nearest track within `reach` px of `at`, as (track index, interpolated sample).
    pub(super) fn nearest(&self, xf: &Xf, at: Point, reach: f32) -> Option<(usize, TrackPoint)> {
        let mut best: Option<(f32, usize, TrackPoint)> = None;
        for (ti, track) in self.tracks.iter().enumerate() {
            for w in track.points.windows(2) {
                let (a, b) = (xf.to_screen(w[0].east, w[0].north), xf.to_screen(w[1].east, w[1].north));
                let ab = b - a;
                let len2 = ab.x * ab.x + ab.y * ab.y;
                let k = if len2 > 0.0 { (((at.x - a.x) * ab.x + (at.y - a.y) * ab.y) / len2).clamp(0.0, 1.0) } else { 0.0 };
                let d = at.distance(Point::new(a.x + ab.x * k, a.y + ab.y * k));
                if d <= reach && best.as_ref().is_none_or(|(bd, ..)| d < *bd) {
                    let t = w[0].t + (w[1].t - w[0].t) * f64::from(k);
                    best = Some((d, ti, lerp(&w[0], &w[1], t)));
                }
            }
        }
        best.map(|(_, i, p)| (i, p))
    }
}
