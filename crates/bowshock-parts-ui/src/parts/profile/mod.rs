//! The side profile: the screen's part selector. Hover outlines and names a part; a click selects it; bays select whole,
//! then by component; a previewed product is drawn over the design, whose shape stays dashed.

use std::collections::BTreeMap;
use std::f32::consts::PI;
use std::rc::Rc;

use bowshock_model::{bay_fitting_id, bay_group_id, bay_group_of, BayFitting, Face, InternalKind, PartId, PieceKind, Rocket, System};
use bowshock_parts::require::{bay_of, fitting_label};
use bowshock_ui::theme::{tokens, MONO};
use bowshock_ui::tokens::{Tokens, TEXT_LABEL};
use bowshock_ui::units::{self, Quantity, UnitSystem};
use bowshock_ui::widgets::marks::{brackets, cg_glyph, cp_glyph, GLYPH_R};
use bowshock_ui::widgets::plot::ticks::nice_ticks;
use bowshock_ui::widgets::target;
use bowshock_ui::widgets::tip::Tip;
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, LineDash, Path, Stroke, Text};
use iced::{alignment, mouse, widget, Color, Element, Length, Pixels, Point, Rectangle, Renderer, Size, Theme, Widget};

use super::Message;
use geometry::{extents, items};

/// Height of the station ruler band, px.
const RULER_H: f32 = 22.0;
/// Height of the CG / CP foot row, px.
const FOOT_H: f32 = 24.0;
/// Space left and right of the drawing, px.
const MARGIN: f32 = 24.0;
/// Space above and below the drawing inside its band, px.
const BAND_PAD: f32 = 8.0;
/// The smallest a part is drawn along the axis (rings, bulkheads), px.
const MIN_BAR: f32 = 6.0;
/// The smallest hit box of a part, px.
const MIN_HIT: f32 = 8.0;
/// Slack round a hit shape, px.
const HIT_SLACK: f32 = 1.0;
/// Slack round a rod, which is a line a few px thick, px.
const ROD_GRIP: f32 = 3.0;
/// Grip of the CG / CP glyphs and their dotted lines, px.
const MARK_GRIP: f32 = 6.0;
/// Side of a part's status square, px.
const DOT: f32 = 6.0;
/// Width of a mono glyph as a fraction of its size.
const MONO_EM: f32 = 0.6;
/// Size of the ruler numbers and the foot labels, px.
const SMALL: f32 = 10.5;
/// How far a part may be wider than its bore before it is drawn as not fitting, m.
const WIDE_SLACK: f64 = 1e-6;
/// The same for a coupler, which presses into the tube (the fit rules allow it 0.1 mm over), m.
const COUPLER_SLACK: f64 = 2e-4;
/// Past-the-end slack, m.
const END_SLACK: f64 = 1e-6;

/// The status square of a part: what the screen knows about where it comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dot {
    /// A product, owned item, sheet or cutting service is chosen.
    Chosen,
    /// Nothing chosen yet.
    Open,
    /// Nothing fits, or the chosen product is gone.
    Problem,
}

/// What the profile says about a part the screen can source (its hover tip and its status square).
#[derive(Clone, Debug, PartialEq)]
pub struct PartInfo {
    pub name: String,
    /// `Recovery · parachute`.
    pub kind: String,
    /// The one-line requirement: `Ø914.4 mm · Cd 0.80`.
    pub needs: String,
    /// The status row of the tip: (`Chosen`, `Rip Stop 30 in · $15.49`), or a single line when the label is empty.
    pub status: (String, String),
    pub dot: Dot,
}

/// How a stability margin reads against the user's bands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Ok,
    Warn,
    Err,
}

/// Where the centre of gravity and the centre of pressure are (m from the nose tip) and the margin between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marks {
    pub cg: f64,
    pub cp: f64,
    /// Calibers.
    pub margin: f64,
    pub level: Level,
}

/// The profile of one rocket, with what the screen knows about its parts.
pub struct Profile<'a> {
    /// The rocket drawn: the candidate while a product is previewed, else the design.
    pub rocket: &'a Rocket,
    /// The design, while a product is previewed (its selected part is ghosted under the candidate's).
    pub design: Option<&'a Rocket>,
    /// The parts the screen can source.
    pub info: BTreeMap<PartId, PartInfo>,
    pub selected: Option<PartId>,
    /// The part hovered elsewhere (its tree row or order line).
    pub hover: Option<PartId>,
    /// The part flashing after an edit, and the flash level.
    pub flash: Option<(PartId, f32)>,
    /// Marks of the drawn rocket.
    pub marks: Option<Marks>,
    /// Marks of the design, while a product is previewed.
    pub design_marks: Option<Marks>,
    pub units: UnitSystem,
}

impl<'a> Profile<'a> {
    /// The canvas, filling its space, with a drive target per part (`click profile "Parachute"`).
    pub fn view(self) -> Element<'a, Message> {
        let shared = Rc::new(self);
        let targets = Rc::clone(&shared);
        let canvas = canvas::Canvas::new(Shared(shared)).width(Length::Fill).height(Length::Fill).boxed();
        target::over(canvas, move |size| targets.drive_targets(size))
    }
}

/// The profile behind a shared pointer, so the drive targets are worked out from what the canvas draws.
struct Shared<'a>(Rc<Profile<'a>>);

/// Rocket space (station from the nose tip, height above the axis, m) to canvas px.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Layout {
    /// px per m.
    scale: f32,
    /// x of the nose tip.
    x0: f32,
    /// y of the axis.
    axis: f32,
    /// y of the foot row's centre.
    foot: f32,
    /// The bottom of the drawing band.
    band_bottom: f32,
}

impl Layout {
    /// The layout of a drawing `length` long reaching `half` above and below the axis in `size`. `None` when there is no room
    /// or nothing to draw.
    fn new(size: Size, length: f64, half: f64) -> Option<Layout> {
        let band = size.height - RULER_H - FOOT_H;
        let (w, h) = (size.width - 2.0 * MARGIN, band - 2.0 * BAND_PAD);
        if length <= 0.0 || half <= 0.0 || w <= 0.0 || h <= 0.0 {
            return None;
        }
        let scale = (w / length as f32).min(h / (2.0 * half as f32));
        Some(Layout { scale, x0: MARGIN, axis: RULER_H + band / 2.0, foot: size.height - FOOT_H / 2.0, band_bottom: RULER_H + band })
    }

    fn at(&self, (x, y): (f64, f64)) -> Point {
        Point::new(self.x0 + x as f32 * self.scale, self.axis - y as f32 * self.scale)
    }

    fn x(&self, station: f64) -> f32 {
        self.x0 + station as f32 * self.scale
    }
}

/// How a drawn part looks.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Look {
    /// Nose, tube or transition: the silhouette.
    Airframe,
    /// A fin set (both sides).
    Fin,
    /// A tube inside the airframe (motor mount, coupler): two walls.
    Walls(System),
    /// A solid internal part (ring, bulkhead, chute, streamer).
    Block(System),
    /// A bay's rods: thin bars, given a wider grip to click.
    Rod(System),
    /// A shock cord: a dashed outline.
    Cord,
    /// Something no catalog sells: an outline.
    Inert,
}

/// One drawn part, in canvas px.
#[derive(Clone, Debug)]
struct Item {
    id: PartId,
    look: Look,
    /// What is drawn (closed polygons).
    polys: Vec<Vec<Point>>,
    /// What the brackets go round, and what the status square sits on.
    bounds: Rectangle,
    /// The hit area: the outline polygons (airframe, fins), or this rectangle (internals).
    hit: Option<Rectangle>,
    /// The station of its fore end, m.
    station: f64,
    /// Past its tube's end or wider than its bore.
    misfit: Option<String>,
    /// A parachute: draw its canopy glyph.
    canopy: bool,
    /// For a fin set: how many polygons are the top side (the rest are the mirrored copies).
    top: usize,
    /// The part's own name, for the tip of an inert part.
    name: String,
    kind: String,
}

impl Item {
    /// The area a hit compares on: the smallest wins.
    fn area(&self) -> f32 {
        let r = self.hit.unwrap_or(self.bounds);
        r.width.max(1.0) * r.height.max(1.0)
    }

    fn hits(&self, p: Point) -> bool {
        match self.hit {
            Some(r) => grow(r, HIT_SLACK).contains(p),
            None => self.polys.iter().any(|poly| {
                inside(poly, p)
                    || near_edge(
                        poly,
                        p,
                        if self.look == Look::Fin {
                            2.0
                        } else if matches!(self.look, Look::Rod(_)) {
                            ROD_GRIP
                        } else {
                            HIT_SLACK
                        },
                    )
            }),
        }
    }
}

fn grow(r: Rectangle, by: f32) -> Rectangle {
    Rectangle { x: r.x - by, y: r.y - by, width: r.width + 2.0 * by, height: r.height + 2.0 * by }
}

/// A rectangle at least `min` wide and high, about the same centre.
fn at_least(r: Rectangle, min: f32) -> Rectangle {
    let (w, h) = (r.width.max(min), r.height.max(min));
    Rectangle { x: r.center_x() - w / 2.0, y: r.center_y() - h / 2.0, width: w, height: h }
}

fn bounds_of(points: impl IntoIterator<Item = Point>) -> Rectangle {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in points {
        (x0, y0, x1, y1) = (x0.min(p.x), y0.min(p.y), x1.max(p.x), y1.max(p.y));
    }
    if x0 > x1 {
        return Rectangle::default();
    }
    Rectangle { x: x0, y: y0, width: x1 - x0, height: y1 - y0 }
}

/// Even-odd point in polygon.
fn inside(poly: &[Point], p: Point) -> bool {
    let mut odd = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + n - 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            odd = !odd;
        }
    }
    odd
}

/// Whether `p` is within `d` of an edge of `poly`.
fn near_edge(poly: &[Point], p: Point, d: f32) -> bool {
    let n = poly.len();
    (0..n).any(|i| {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let (ab, ap) = (b - a, p - a);
        let len2 = ab.x * ab.x + ab.y * ab.y;
        let t = if len2 > 0.0 { ((ap.x * ab.x + ap.y * ab.y) / len2).clamp(0.0, 1.0) } else { 0.0 };
        Point::new(a.x + ab.x * t, a.y + ab.y * t).distance(p) <= d
    })
}

fn rect_poly(r: Rectangle) -> Vec<Point> {
    vec![Point::new(r.x, r.y), Point::new(r.x + r.width, r.y), Point::new(r.x + r.width, r.y + r.height), Point::new(r.x, r.y + r.height)]
}

/// What the cursor is over.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Over {
    /// A part the screen can source.
    Part(PartId),
    /// A part no catalog sells.
    Inert(PartId),
    Cg,
    Cp,
    Margin,
}

/// The canvas's own state.
#[derive(Debug, Default)]
pub struct Interaction {
    over: Option<Over>,
    cursor: Option<Point>,
}

impl Profile<'_> {
    fn layout(&self, size: Size) -> Option<Layout> {
        let (mut length, mut half) = extents(self.rocket);
        if let Some(design) = self.design {
            let (l, h) = extents(design);
            (length, half) = (length.max(l), half.max(h));
        }
        Layout::new(size, length, half)
    }

    /// The part at `p`: the smallest hit area wins (a ring over its motor mount over its body tube).
    fn part_at(&self, items: &[Item], p: Point) -> Option<Over> {
        let item = items.iter().filter(|i| i.hits(p)).min_by(|a, b| a.area().total_cmp(&b.area()))?;
        Some(if self.info.contains_key(&item.id) { Over::Part(item.id) } else { Over::Inert(item.id) })
    }

    /// What a click on part `id` selects: for a part of an avionics bay, the bay as a whole, unless the bay (or one of its
    /// components) is selected already, which makes the click select that component.
    fn click_target(&self, id: PartId) -> PartId {
        let Some(bay) = bay_of(self.rocket, id) else { return id };
        let inside = self.selected.is_some_and(|s| bay_group_of(s) == Some(bay) || bay_of(self.rocket, s) == Some(bay));
        if inside {
            id
        } else {
            bay_group_id(bay)
        }
    }

    /// The drawn items `id` stands for: the part itself, or for a bay as a whole every one of its components.
    fn members<'i>(&self, items: &'i [Item], id: PartId) -> Vec<&'i Item> {
        match bay_group_of(id) {
            Some(bay) => items.iter().filter(|i| bay_of(self.rocket, i.id) == Some(bay)).collect(),
            None => items.iter().filter(|i| i.id == id).collect(),
        }
    }

    /// The CG, CP or margin bar under `p`, in the foot row or on a dotted line.
    fn mark_at(&self, layout: &Layout, p: Point) -> Option<Over> {
        let m = self.marks?;
        let (cg, cp) = (layout.x(m.cg), layout.x(m.cp));
        let in_foot = (p.y - layout.foot).abs() <= MARK_GRIP + 2.0;
        if in_foot && (p.x - cg).abs() <= GLYPH_R + 2.0 {
            return Some(Over::Cg);
        }
        if in_foot && (p.x - cp).abs() <= GLYPH_R + 2.0 {
            return Some(Over::Cp);
        }
        if in_foot && p.x > cg.min(cp) && p.x < cg.max(cp) {
            return Some(Over::Margin);
        }
        None
    }

    fn over(&self, items: &[Item], layout: &Layout, p: Point) -> Option<Over> {
        self.mark_at(layout, p).or_else(|| self.part_at(items, p))
    }

    /// The tip of what the cursor is over.
    fn tip(&self, items: &[Item], over: Over) -> Option<Tip> {
        let len = |m: f64| units::with_unit(m, Quantity::Length, self.units);
        match over {
            Over::Part(id) => {
                let info = self.info.get(&id)?;
                let item = items.iter().find(|i| i.id == id);
                let mut tip = Tip::new(info.name.clone()).line(info.kind.clone());
                if !info.needs.is_empty() {
                    tip = tip.row("Needs", info.needs.clone());
                }
                if let Some(item) = item {
                    tip = tip.row("Station", len(item.station));
                }
                tip = if info.status.0.is_empty() { tip.line(info.status.1.clone()) } else { tip.row(info.status.0.clone(), info.status.1.clone()) };
                if let Some(why) = item.and_then(|i| i.misfit.clone()) {
                    tip = tip.line(why);
                }
                Some(tip)
            }
            Over::Inert(id) => {
                let item = items.iter().find(|i| i.id == id)?;
                Some(Tip::new(item.name.clone()).line(item.kind.clone()).line("Not a catalog part"))
            }
            Over::Cg => self.marks.map(|m| Tip::new("Centre of gravity").row("Station", len(m.cg))),
            Over::Cp => self.marks.map(|m| Tip::new("Centre of pressure").row("Station", len(m.cp))),
            Over::Margin => self.marks.map(|m| {
                let band = match m.level {
                    Level::Ok => "Stable",
                    Level::Warn => "Marginal",
                    Level::Err => "Unstable",
                };
                Tip::new("Stability margin").row("Margin", format!("{:.2} cal", m.margin)).line(band)
            }),
        }
    }

    /// The parts as drive targets (`profile "Parachute"`, `profile "Centering ring" 2`): a spot on each part that a press lands
    /// on that part.
    fn drive_targets(&self, size: Size) -> Vec<(widget::Id, Rectangle)> {
        let Some(layout) = self.layout(size) else { return Vec::new() };
        let items = items(self.rocket, &layout, self.units);
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        let mut out = Vec::new();
        for item in items.iter().filter(|i| self.info.contains_key(&i.id)) {
            let name = self.info[&item.id].name.clone();
            let nth = {
                let n = seen.entry(name.clone()).or_insert(0);
                *n += 1;
                *n
            };
            let named = if nth == 1 { name } else { format!("{name}#{nth}") };
            // The rods' bounds span the gap between them: aim at one bar.
            let r = match (&item.look, item.polys.first()) {
                (Look::Rod(_), Some(bar)) => bounds_of(bar.iter().copied()),
                _ => item.hit.unwrap_or(item.bounds),
            };
            let spots = [(0.5, 0.5), (0.5, 0.25), (0.5, 0.75), (0.25, 0.5), (0.75, 0.5), (0.5, 0.1), (0.5, 0.9)];
            let found = spots
                .iter()
                .map(|&(fx, fy)| Point::new(r.x + r.width * fx, r.y + r.height * fy))
                .find(|&p| self.part_at(&items, p) == Some(Over::Part(item.id)) && self.mark_at(&layout, p).is_none());
            if let Some(p) = found {
                out.push((target::id(target::PROFILE, &named), Rectangle { x: p.x - 0.5, y: p.y - 0.5, width: 1.0, height: 1.0 }));
            }
        }
        out
    }
}

mod draw;
mod geometry;
#[cfg(test)]
mod tests;
