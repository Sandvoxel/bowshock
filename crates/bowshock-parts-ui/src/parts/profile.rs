//! The side profile: the screen's part selector, drawn like Station Lanes and the viewport sheet.
//!
//! A fixed-height strip: a station ruler along the top, the rocket in the middle (airframe silhouette, fins on both sides,
//! internal parts in their lane colours), and a foot row with the CG and CP glyphs, their dotted station lines and the margin bar.
//! Every part the screen can source is a hit target: hover outlines it and names it in a tip, a click selects it (the app-wide
//! selection, so the tree, the part head and Build follow). Parts no catalog sells (mass components, avionics, charges) are drawn
//! in outline only and ignore clicks; a click on empty canvas clears the selection. An avionics bay is one part to click: a click on
//! any of it selects the bay as a whole (every component outlined), and a click on a component while the bay is selected selects
//! that component (its coupler tube, a closure, the rods, a bolt, the switch band). While a product is previewed the candidate
//! rocket is drawn, with the selected part's design shape dashed under it and the design's CG and CP ghosted.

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

/// The upper outline of the airframe, nose tip to tail, m.
fn body_top(rocket: &Rocket) -> Vec<(f64, f64)> {
    let stations = rocket.stations();
    rocket.parts().iter().zip(&stations).flat_map(|(part, &z0)| part.kind.profile().into_iter().map(move |(z, r)| (z0 + z, r))).collect()
}

/// `top` closed round the axis.
fn mirrored(top: &[(f64, f64)]) -> Vec<(f64, f64)> {
    top.iter().copied().chain(top.iter().rev().map(|&(x, r)| (x, -r))).collect()
}

/// Each fin group's fin on the top side, m: `(id, polygon)`.
fn fins(rocket: &Rocket) -> Vec<(PartId, Vec<(f64, f64)>)> {
    rocket
        .radials()
        .iter()
        .filter(|r| r.kind.is_fin())
        .filter_map(|radial| {
            let outline = radial.kind.planform()?;
            let (z0, base) = (rocket.radial_station(radial)?, rocket.radial_base_radius(radial)?);
            Some((radial.id, outline.into_iter().map(|(z, h)| (z0 + z, base + h)).collect()))
        })
        .collect()
}

/// The drawing's extent: length (tail or fin trailing edge) and the largest height above the axis (body or fin tip), m.
fn extents(rocket: &Rocket) -> (f64, f64) {
    let radius = body_top(rocket).iter().fold(0.0f64, |m, p| m.max(p.1));
    let fins = fins(rocket);
    let tip = fins.iter().flat_map(|(_, poly)| poly).fold(radius, |m, p| m.max(p.1));
    let tail = fins.iter().flat_map(|(_, poly)| poly).fold(rocket.length(), |m, p| m.max(p.0));
    (tail, tip)
}

/// Why an internal part does not fit its tube (past its end, wider than its bore), if it does not: the Build inspector's packing
/// rule.
fn misfit(rocket: &Rocket, id: PartId, outer: f64, units: UnitSystem) -> Option<String> {
    let part = rocket.internal(id)?;
    let parent = rocket.part(part.parent)?;
    let extent = part.kind.extent();
    let len = |m: f64| units::with_unit(m, Quantity::Length, units);
    let past = part.offset + extent - parent.kind.length();
    if !part.kind.may_overhang() && past > END_SLACK {
        return Some(format!("Past the tube's end by {}", len(past)));
    }
    let slack = if matches!(part.kind, InternalKind::Coupler { .. }) { COUPLER_SLACK } else { WIDE_SLACK };
    let bore = rocket.inner_diameter_at(part.parent, part.offset + extent / 2.0)?;
    (outer - bore > slack).then(|| format!("Too wide by {}", len(outer - bore)))
}

/// Every part of `rocket` as drawn in `layout`, in drawing order: airframe, fins, then internals.
fn items(rocket: &Rocket, layout: &Layout, units: UnitSystem) -> Vec<Item> {
    let mut out = Vec::new();
    let stations = rocket.stations();
    for (i, part) in rocket.parts().iter().enumerate() {
        let z0 = stations[i];
        let top: Vec<(f64, f64)> = part.kind.profile().into_iter().map(|(z, r)| (z0 + z, r)).collect();
        let poly: Vec<Point> = mirrored(&top).into_iter().map(|p| layout.at(p)).collect();
        out.push(Item {
            id: part.id,
            look: Look::Airframe,
            bounds: bounds_of(poly.iter().copied()),
            polys: vec![poly],
            hit: None,
            station: z0,
            misfit: None,
            canopy: false,
            top: 1,
            name: part.display_name(),
            kind: format!("Airframe \u{b7} {}", part.kind.name().to_lowercase()),
        });
    }
    for (id, poly) in fins(rocket) {
        let top: Vec<Point> = poly.iter().map(|&p| layout.at(p)).collect();
        let bottom: Vec<Point> = poly.iter().map(|&(x, y)| layout.at((x, -y))).collect();
        let radial = rocket.radials().iter().find(|r| r.id == id);
        out.push(Item {
            id,
            look: Look::Fin,
            bounds: bounds_of(top.iter().copied()),
            polys: vec![top, bottom],
            hit: None,
            station: poly.iter().fold(f64::MAX, |m, p| m.min(p.0)),
            misfit: None,
            canopy: false,
            top: 1,
            name: radial.map_or_else(String::new, |r| r.display_name()),
            kind: format!("Fins \u{b7} {}", radial.map_or("fin set", |r| r.kind.name()).to_lowercase()),
        });
    }
    for part in rocket.internals() {
        let Some(resolved) = rocket.resolved(part.id) else { continue };
        let Some(index) = rocket.index_of(part.parent) else { continue };
        let z0 = stations[index] + part.offset;
        let (r, hole) = (resolved.outer_diameter / 2.0, (resolved.inner_diameter / 2.0).clamp(0.0, resolved.outer_diameter / 2.0));
        let (x0, x1) = (layout.x(z0), layout.x(z0 + resolved.length));
        let system = part.kind.system();
        let look = match part.kind {
            InternalKind::InnerTube { .. } | InternalKind::Coupler { .. } => Look::Walls(system),
            InternalKind::Bulkhead(_) | InternalKind::Parachute { .. } | InternalKind::Streamer { .. } => Look::Block(system),
            InternalKind::ShockCord { .. } => Look::Cord,
            _ => Look::Inert,
        };
        // Rings and bulkheads are thin: at least MIN_BAR along the axis, about their middle.
        let (x0, x1) = if (x1 - x0) < MIN_BAR && matches!(look, Look::Block(_)) {
            let mid = (x0 + x1) / 2.0;
            (mid - MIN_BAR / 2.0, mid + MIN_BAR / 2.0)
        } else {
            (x0, x1)
        };
        let (top, bottom) = (layout.axis - r as f32 * layout.scale, layout.axis + r as f32 * layout.scale);
        let outer = Rectangle { x: x0, y: top, width: (x1 - x0).max(1.0), height: (bottom - top).max(1.0) };
        let mut polys = match look {
            Look::Walls(_) | Look::Block(_) if hole > 0.0 => {
                // Two walls, each at least 2 px thick.
                let wall = (((r - hole) as f32) * layout.scale).max(2.0);
                vec![rect_poly(Rectangle { height: wall, ..outer }), rect_poly(Rectangle { y: outer.y + outer.height - wall, height: wall, ..outer })]
            }
            _ => vec![rect_poly(outer)],
        };
        // A cup is one piece: its sides stand aft of the disc, from the bore in to the mount's outer diameter.
        if let Some(cup) = rocket.bulkhead_cup(part.id) {
            let sides = Rectangle { x: x1, width: (layout.x(z0 + resolved.length + cup.depth) - x1).max(1.0), ..outer };
            let wall = (((r - cup.mount_diameter / 2.0).max(0.0) as f32) * layout.scale).max(2.0);
            polys.push(rect_poly(Rectangle { height: wall, ..sides }));
            polys.push(rect_poly(Rectangle { y: sides.y + sides.height - wall, height: wall, ..sides }));
        }
        let outer = bounds_of(polys.iter().flatten().copied());
        out.push(Item {
            id: part.id,
            look,
            polys,
            bounds: outer,
            hit: Some(at_least(outer, MIN_HIT)),
            station: z0,
            misfit: misfit(rocket, part.id, resolved.outer_diameter, units),
            canopy: matches!(part.kind, InternalKind::Parachute { .. }),
            top: 1,
            name: rocket.internal_label(part.id).unwrap_or_default(),
            kind: format!("{} \u{b7} {}", system.name(), rocket.internal_kind_label(part.id).unwrap_or_else(|| part.kind.name()).to_lowercase()),
        });
        // A bay's closures (or a bulkhead's cap): a bar each over the part, at its end and thickness, selectable as the discs they are
        // sourced as.
        for (id, disc) in bowshock_parts::require::closure_discs(rocket, part.id) {
            let (b0, b1) = (layout.x(z0 + disc.fore), layout.x(z0 + disc.aft));
            let (b0, b1) = if (b1 - b0) < MIN_BAR { ((b0 + b1) / 2.0 - MIN_BAR / 2.0, (b0 + b1) / 2.0 + MIN_BAR / 2.0) } else { (b0, b1) };
            let half = disc.diameter as f32 / 2.0 * layout.scale;
            let bar = Rectangle { x: b0, y: layout.axis - half, width: b1 - b0, height: (2.0 * half).max(1.0) };
            out.push(Item {
                id,
                look: Look::Block(system),
                polys: vec![rect_poly(bar)],
                bounds: bar,
                hit: Some(at_least(bar, MIN_HIT)),
                station: z0 + disc.fore,
                misfit: None,
                canopy: false,
                top: 1,
                name: bowshock_parts::require::closure_label(rocket, id),
                kind: format!("{} \u{b7} bulkhead", system.name()),
            });
        }
        // The rods of a bay (one item for all of them, each a thin bar at its height in this view) and each end's or face's bolt, outside
        // its disc.
        let pieces = if part.kind.bay().is_some() { rocket.bay_pieces(part.id) } else { rocket.bulkhead_pieces(part.id) };
        let rods: Vec<Vec<Point>> = pieces
            .iter()
            .filter(|p| p.kind == PieceKind::Rod)
            .map(|rod| {
                let thick = (rod.diameter as f32 * layout.scale).max(2.0);
                let y = layout.axis - (rod.axis_offset * rod.angle.cos()) as f32 * layout.scale;
                let (b0, b1) = (layout.x(z0 + rod.fore), layout.x(z0 + rod.aft));
                rect_poly(Rectangle { x: b0, y: y - thick / 2.0, width: (b1 - b0).max(1.0), height: thick })
            })
            .collect();
        if let Some(rod) = pieces.iter().find(|p| p.kind == PieceKind::Rod) {
            let id = bay_fitting_id(part.id, BayFitting::Rods);
            out.push(Item {
                id,
                look: Look::Rod(system),
                bounds: bounds_of(rods.iter().flatten().copied()),
                polys: rods,
                hit: None,
                station: z0 + rod.fore,
                misfit: None,
                canopy: false,
                top: 1,
                name: fitting_label(rocket, id),
                kind: format!("{} \u{b7} threaded rod", system.name()),
            });
        }
        for side in Face::ALL {
            let id = bay_fitting_id(part.id, BayFitting::Hardware(side));
            let Some(bolt) = pieces.iter().find(|p| p.side == Some(side) && matches!(p.kind, PieceKind::UBolt | PieceKind::Eyebolt)) else { continue };
            let half = bolt.diameter as f32 / 2.0 * layout.scale;
            // Off the axis on a ring, in the middle of its width.
            let centre = layout.axis - bolt.axis_offset as f32 * layout.scale;
            let (b0, b1) = (layout.x(z0 + bolt.fore), layout.x(z0 + bolt.aft));
            let bar = Rectangle { x: b0, y: centre - half, width: (b1 - b0).max(1.0), height: (2.0 * half).max(1.0) };
            out.push(Item {
                id,
                look: Look::Block(system),
                polys: vec![rect_poly(bar)],
                bounds: bar,
                hit: Some(at_least(bar, MIN_HIT)),
                station: z0 + bolt.fore,
                misfit: None,
                canopy: false,
                top: 1,
                name: fitting_label(rocket, id),
                kind: format!("{} \u{b7} {}", system.name(), if bolt.kind == PieceKind::Eyebolt { "eyebolt" } else { "u-bolt" }),
            });
        }
    }
    out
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

fn text(frame: &mut Frame, content: impl Into<String>, at: Point, color: Color, size: f32, ax: alignment::Horizontal, ay: alignment::Vertical) {
    frame.fill_text(Text { content: content.into(), position: at, color, size: Pixels(size), font: MONO, align_x: ax.into(), align_y: ay, ..Text::default() });
}

fn mono_w(s: &str, size: f32) -> f32 {
    s.chars().count() as f32 * size * MONO_EM
}

fn lane_colors(t: &Tokens, system: System) -> (Color, Color) {
    match system {
        System::Structure => (t.lane_structure, t.part_body),
        System::Aero => (t.lane_aero, t.sys_aero),
        System::Propulsion => (t.lane_propulsion, t.sys_propulsion),
        System::Recovery => (t.lane_recovery, t.sys_recovery),
        System::Avionics => (t.lane_avionics, t.sys_avionics),
    }
}

fn level_color(t: &Tokens, level: Level) -> Color {
    match level {
        Level::Ok => t.ok,
        Level::Warn => t.warn,
        Level::Err => t.err,
    }
}

fn solid<'a>(color: Color, width: f32) -> Stroke<'a> {
    Stroke::default().with_color(color).with_width(width)
}

fn dashed<'a>(color: Color, width: f32, segments: &'a [f32]) -> Stroke<'a> {
    Stroke { line_dash: LineDash { segments, offset: 0 }, ..solid(color, width) }
}

fn poly_path(poly: &[Point]) -> Path {
    Path::new(|b| {
        if let Some((first, rest)) = poly.split_first() {
            b.move_to(*first);
            rest.iter().for_each(|p| b.line_to(*p));
            b.close();
        }
    })
}

/// `poly` pushed out by `by` px from its centre (a cheap outset for the hover outline).
fn outset(poly: &[Point], by: f32) -> Vec<Point> {
    let c = bounds_of(poly.iter().copied());
    let (cx, cy) = (c.center_x(), c.center_y());
    poly.iter()
        .map(|p| {
            let (dx, dy) = (p.x - cx, p.y - cy);
            Point::new(p.x + by * dx.signum() * f32::from(dx.abs() > 0.01), p.y + by * dy.signum() * f32::from(dy.abs() > 0.01))
        })
        .collect()
}

impl Profile<'_> {
    fn draw_ruler(&self, frame: &mut Frame, t: &Tokens, layout: &Layout, length: f64, width: f32) {
        let unit = Quantity::Length.unit_for(self.units);
        let hi = unit.from_si(length);
        let ticks = nice_ticks(0.0, hi, ((width - 2.0 * MARGIN) / 72.0).max(2.0) as usize);
        let step = if ticks.len() >= 2 { ticks[1] - ticks[0] } else { hi };
        let to_x = |v: f64| layout.x(v / unit.from_si(1.0));
        let minor = solid(t.ink_faint, 1.0);
        for (i, &v) in ticks.iter().enumerate() {
            let x = to_x(v).floor() + 0.5;
            frame.stroke(&Path::line(Point::new(x, RULER_H - 8.0), Point::new(x, RULER_H)), minor);
            frame.stroke(&Path::line(Point::new(x, RULER_H), Point::new(x, layout.band_bottom)), solid(t.grid_major, 1.0));
            let decimals = if step < 1.0 { 1 } else { 0 };
            // The nose tip's tick carries the unit instead of a 0.
            let label = if v == 0.0 { unit.symbol.to_uppercase() } else { format!("{v:.decimals$}") };
            if i > 0 || v == 0.0 {
                text(frame, label, Point::new(x + 3.0, RULER_H - 9.0), t.ink_muted, SMALL, alignment::Horizontal::Left, alignment::Vertical::Center);
            }
            for k in 1..3 {
                let m = v + step * f64::from(k) / 3.0;
                if m <= hi {
                    let x = to_x(m).floor() + 0.5;
                    frame.stroke(&Path::line(Point::new(x, RULER_H - 3.0), Point::new(x, RULER_H)), minor);
                }
            }
        }
        // The centreline, a little past both ends.
        let (a, b) = (layout.at((-0.05 * length, 0.0)), layout.at((1.05 * length, 0.0)));
        frame.stroke(&Path::line(a, b), dashed(t.grid_major, 1.0, &[8.0, 4.0, 2.0, 4.0]));
    }

    fn draw_registration(&self, frame: &mut Frame, t: &Tokens, size: Size) {
        let (inset, leg) = (8.0, 20.0);
        let (x0, y0, x1, y1) = (inset, inset, size.width - inset, size.height - inset);
        let corners = Path::new(|p| {
            for (x, y, sx, sy) in [(x0, y0, 1.0, 1.0), (x1, y0, -1.0, 1.0), (x1, y1, -1.0, -1.0), (x0, y1, 1.0, -1.0)] {
                p.move_to(Point::new(x + sx * leg, y));
                p.line_to(Point::new(x, y));
                p.line_to(Point::new(x, y + sy * leg));
            }
        });
        frame.stroke(&corners, solid(t.line_200, 1.0));
    }

    fn draw_item(&self, frame: &mut Frame, t: &Tokens, item: &Item) {
        match item.look {
            Look::Airframe => {
                for poly in &item.polys {
                    let path = poly_path(poly);
                    frame.fill(&path, t.cut_interior);
                    frame.stroke(&path, solid(t.part_body, 1.5));
                }
            }
            Look::Fin => {
                for poly in &item.polys {
                    let path = poly_path(poly);
                    frame.fill(&path, t.lane_aero);
                    frame.stroke(&path, solid(t.sys_aero, 1.0));
                }
            }
            Look::Walls(system) | Look::Block(system) | Look::Rod(system) => {
                let (fill, edge) = lane_colors(t, system);
                for poly in &item.polys {
                    let path = poly_path(poly);
                    frame.fill(&path, fill);
                    frame.stroke(&path, if item.misfit.is_some() { solid(t.err, 1.5) } else { solid(edge, 1.0) });
                }
                if item.canopy && item.bounds.width >= 16.0 && item.bounds.height >= 10.0 {
                    let c = Point::new(item.bounds.center_x(), item.bounds.center_y() + 2.0);
                    let canopy = Path::new(|b| {
                        b.move_to(Point::new(c.x - 5.0, c.y));
                        b.arc(canvas::path::Arc { center: c, radius: 5.0, start_angle: iced::Radians(PI), end_angle: iced::Radians(2.0 * PI) });
                        b.close();
                    });
                    frame.stroke(&canopy, solid(edge, 1.0));
                    frame.stroke(&Path::line(Point::new(c.x - 5.0, c.y), Point::new(c.x, c.y + 5.0)), solid(edge, 1.0));
                    frame.stroke(&Path::line(Point::new(c.x + 5.0, c.y), Point::new(c.x, c.y + 5.0)), solid(edge, 1.0));
                }
            }
            Look::Cord => {
                for poly in &item.polys {
                    frame.stroke(&poly_path(poly), dashed(if item.misfit.is_some() { t.err } else { t.sys_recovery }, 1.0, &[3.0, 2.0]));
                }
            }
            Look::Inert => {
                for poly in &item.polys {
                    frame.stroke(&poly_path(poly), solid(t.line_200, 1.0));
                }
            }
        }
    }

    /// The status square at the top-right corner of a sourceable part.
    fn draw_dot(&self, frame: &mut Frame, t: &Tokens, item: &Item, dot: Dot) {
        let b = item.bounds;
        let at = Point::new(b.x + b.width - DOT, b.y - DOT - 2.0);
        match dot {
            Dot::Chosen => frame.fill_rectangle(at, Size::new(DOT, DOT), t.ok),
            Dot::Problem => frame.fill_rectangle(at, Size::new(DOT, DOT), t.warn),
            Dot::Open => frame.stroke_rectangle(Point::new(at.x + 0.5, at.y + 0.5), Size::new(DOT - 1.0, DOT - 1.0), solid(t.line_200, 1.0)),
        }
    }

    /// The selection: an accent outline, corner brackets and the name tag (the kit's selection, never a wash). A bay as a whole is
    /// every one of its components, with one pair of brackets and one tag round them all.
    fn draw_selected(&self, frame: &mut Frame, t: &Tokens, items: &[&Item], id: PartId, size: Size) {
        for poly in items.iter().flat_map(|i| &i.polys) {
            frame.stroke(&poly_path(poly), solid(t.accent, 1.5));
        }
        let fin = items.first().filter(|i| i.look == Look::Fin && items.len() == 1);
        let bounds = match fin {
            Some(item) => bounds_of(item.polys[..item.top].iter().flatten().copied()),
            None => bounds_of(
                items.iter().flat_map(|i| [Point::new(i.bounds.x, i.bounds.y), Point::new(i.bounds.x + i.bounds.width, i.bounds.y + i.bounds.height)]),
            ),
        };
        brackets(frame, bounds, t.accent, false);
        if let Some(item) = fin {
            let copies = bounds_of(item.polys[item.top..].iter().flatten().copied());
            brackets(frame, copies, t.accent, true);
        }
        let name = self.info.get(&id).map_or_else(|| items.first().map_or_else(String::new, |i| i.name.clone()), |i| i.name.clone()).to_uppercase();
        let (w, h) = (mono_w(&name, TEXT_LABEL) + 8.0, 15.0);
        let above = bounds.y - 4.0 - h - 2.0;
        let y = if above < RULER_H { bounds.y + bounds.height + 6.0 } else { above };
        let x = (bounds.x - 4.0).clamp(2.0, (size.width - w - 2.0).max(2.0));
        frame.fill_rectangle(Point::new(x, y), Size::new(w, h), t.bg_000);
        text(frame, name, Point::new(x + 4.0, y + h / 2.0), t.accent, TEXT_LABEL, alignment::Horizontal::Left, alignment::Vertical::Center);
    }

    fn draw_marks(&self, frame: &mut Frame, t: &Tokens, layout: &Layout) {
        let label = |frame: &mut Frame, s: String, x: f32, right: bool, color: Color| {
            let (x, ax) = if right { (x + GLYPH_R + 4.0, alignment::Horizontal::Left) } else { (x - GLYPH_R - 4.0, alignment::Horizontal::Right) };
            text(frame, s, Point::new(x, layout.foot), color, SMALL, ax, alignment::Vertical::Center);
        };
        let unit = Quantity::Length.unit_for(self.units);
        let num = |m: f64| format!("{:.1}", unit.from_si(m));
        let lines = |frame: &mut Frame, m: &Marks, alpha: f32| {
            for (x, color) in [(layout.x(m.cg), t.cg), (layout.x(m.cp), t.cp)] {
                let x = x.floor() + 0.5;
                frame.stroke(&Path::line(Point::new(x, RULER_H), Point::new(x, layout.foot - GLYPH_R)), dashed(color.scale_alpha(alpha), 1.0, &[1.0, 2.0]));
            }
        };
        if let Some(ghost) = self.design_marks.filter(|_| self.design.is_some()) {
            lines(frame, &ghost, 0.3);
            cg_glyph(frame, Point::new(layout.x(ghost.cg), layout.foot), t.cg.scale_alpha(0.3), t.bg_000.scale_alpha(0.3));
            cp_glyph(frame, Point::new(layout.x(ghost.cp), layout.foot), t.cp.scale_alpha(0.3), t.bg_000.scale_alpha(0.3));
        }
        let Some(m) = self.marks else { return };
        lines(frame, &m, 1.0);
        let (cg, cp) = (layout.x(m.cg), layout.x(m.cp));
        // The margin bar between the glyphs, in the colour of the user's bands.
        let (lo, hi) = (cg.min(cp) + GLYPH_R + 2.0, cg.max(cp) - GLYPH_R - 2.0);
        if hi > lo {
            frame.fill_rectangle(Point::new(lo, layout.foot - 1.5), Size::new(hi - lo, 3.0), level_color(t, m.level));
            let ghost = self.design_marks.filter(|_| self.design.is_some());
            let cal = match ghost {
                Some(g) => format!("{:.2} cal ({:+.2})", m.margin, m.margin - g.margin),
                None => format!("{:.2} cal", m.margin),
            };
            if hi - lo >= mono_w(&cal, SMALL) + 8.0 {
                text(
                    frame,
                    cal,
                    Point::new((lo + hi) / 2.0, layout.foot - 4.0),
                    t.ink_muted,
                    SMALL,
                    alignment::Horizontal::Center,
                    alignment::Vertical::Bottom,
                );
            }
        }
        cg_glyph(frame, Point::new(cg, layout.foot), t.cg, t.bg_000);
        cp_glyph(frame, Point::new(cp, layout.foot), t.cp, t.bg_000);
        let delta = |now: f64, was: Option<f64>| match was {
            Some(w) if (now - w).abs() * unit.from_si(1.0) >= 0.05 => format!(" ({:+.1})", unit.from_si(now - w)),
            _ => String::new(),
        };
        let ghost = self.design_marks.filter(|_| self.design.is_some());
        let (cg_text, cp_text) =
            (format!("CG {}{}", num(m.cg), delta(m.cg, ghost.map(|g| g.cg))), format!("CP {}{}", num(m.cp), delta(m.cp, ghost.map(|g| g.cp))));
        // The fore mark's label to its left, the aft mark's to its right: neither crosses the bar.
        label(frame, cg_text, cg, cg > cp, t.cg);
        label(frame, cp_text, cp, cp >= cg, t.cp);
    }
}

impl canvas::Program<Message> for Shared<'_> {
    type State = Interaction;

    fn update(&self, state: &mut Interaction, event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<Message>> {
        let p = &*self.0;
        let layout = p.layout(bounds.size())?;
        match event {
            Event::Mouse(mouse::Event::CursorLeft) => {
                state.cursor = None;
                let was = state.over.take();
                was.map(|_| Action::publish(Message::HoverPart(None)))
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let Some(at) = cursor.position_in(bounds) else {
                    state.cursor = None;
                    let was = state.over.take();
                    return was.map(|_| Action::publish(Message::HoverPart(None)));
                };
                state.cursor = Some(at);
                let items = items(p.rocket, &layout, p.units);
                let over = p.over(&items, &layout, at);
                let part = |o: Option<Over>| match o {
                    Some(Over::Part(id)) => Some(p.click_target(id)),
                    _ => None,
                };
                let changed = part(over) != part(state.over);
                // A tip follows the cursor: a cursor on something redraws at every step.
                let redraw = over != state.over || over.is_some();
                state.over = over;
                if changed {
                    Some(Action::publish(Message::HoverPart(part(over))))
                } else {
                    redraw.then(Action::request_redraw)
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let at = cursor.position_in(bounds)?;
                let items = items(p.rocket, &layout, p.units);
                match p.over(&items, &layout, at) {
                    Some(Over::Part(id)) => Some(Action::publish(Message::Select(Some(p.click_target(id)))).and_capture()),
                    // Inert parts and the marks only explain themselves: a near miss must not drop the selection.
                    Some(_) => Some(Action::capture()),
                    None => Some(Action::publish(Message::Select(None)).and_capture()),
                }
            }
            _ => None,
        }
    }

    fn draw(&self, state: &Interaction, renderer: &Renderer, theme: &Theme, bounds: Rectangle, _cursor: mouse::Cursor) -> Vec<Geometry> {
        let p = &*self.0;
        let t = tokens(theme);
        let size = bounds.size();
        let mut frame = Frame::new(renderer, size);
        p.draw_registration(&mut frame, t, size);
        let Some(layout) = p.layout(size) else { return vec![frame.into_geometry()] };
        let length = extents(p.rocket).0.max(p.design.map_or(0.0, |d| extents(d).0));
        p.draw_ruler(&mut frame, t, &layout, length, size.width);

        let items = items(p.rocket, &layout, p.units);
        for item in &items {
            p.draw_item(&mut frame, t, item);
        }
        for item in &items {
            if let Some(info) = p.info.get(&item.id) {
                p.draw_dot(&mut frame, t, item, info.dot);
            }
        }

        // While previewing, the selected part's design shape, dashed, where it differs from the candidate's.
        if let (Some(design), Some(id)) = (p.design, p.selected) {
            let was = items_of(design, &layout, p.units, id);
            let now = items.iter().find(|i| i.id == id);
            if let Some(was) = was.filter(|w| now.is_none_or(|n| differs(&n.bounds, &w.bounds))) {
                for poly in &was.polys {
                    frame.stroke(&poly_path(poly), dashed(t.ink_muted, 1.0, &[3.0, 2.0]));
                }
            }
        }

        // Hover: the canvas's own part, or the part hovered in the tree or the order.
        let hovered = match state.over {
            Some(Over::Part(id)) => Some(p.click_target(id)),
            Some(Over::Inert(id)) => Some(id),
            _ => p.hover,
        };
        if let Some(id) = hovered.filter(|h| Some(*h) != p.selected) {
            for poly in p.members(&items, id).into_iter().flat_map(|i| &i.polys) {
                frame.stroke(&poly_path(&outset(poly, 1.0)), solid(t.ink, 1.5));
            }
        }
        if let Some(id) = p.selected {
            let selected = p.members(&items, id);
            if !selected.is_empty() {
                p.draw_selected(&mut frame, t, &selected, id, size);
            }
        }
        if let Some((id, level)) = p.flash {
            if let Some(item) = items.iter().find(|i| i.id == id) {
                for poly in &item.polys {
                    let path = poly_path(poly);
                    frame.fill(&path, t.accent_soft.scale_alpha(level));
                    frame.stroke(&path, solid(t.accent.scale_alpha(level), 2.0));
                }
            }
        }
        p.draw_marks(&mut frame, t, &layout);

        // The tip, last, following the cursor (none for the selected part: its tag names it).
        if let (Some(over), Some(cursor)) = (state.over, state.cursor) {
            let skip = matches!(over, Over::Part(id) if Some(id) == p.selected);
            if let Some(tip) = p.tip(&items, over).filter(|_| !skip) {
                tip.draw(&mut frame, t, Point::new(cursor.x + 12.0, cursor.y + 14.0), Rectangle::with_size(size));
            }
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(&self, state: &Interaction, _bounds: Rectangle, _cursor: mouse::Cursor) -> mouse::Interaction {
        match state.over {
            Some(Over::Part(_)) => mouse::Interaction::Pointer,
            _ => mouse::Interaction::default(),
        }
    }
}

/// Part `id` of `rocket` as drawn in `layout`.
fn items_of(rocket: &Rocket, layout: &Layout, units: UnitSystem, id: PartId) -> Option<Item> {
    items(rocket, layout, units).into_iter().find(|i| i.id == id)
}

/// Whether two drawn boxes differ by more than half a pixel.
fn differs(a: &Rectangle, b: &Rectangle) -> bool {
    (a.x - b.x).abs() > 0.5 || (a.y - b.y).abs() > 0.5 || (a.width - b.width).abs() > 0.5 || (a.height - b.height).abs() > 0.5
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_model::{Bulkhead, NoseShape, PartKind};

    struct Built {
        rocket: Rocket,
        tube: PartId,
        mount: PartId,
        ring: PartId,
        mass: PartId,
    }

    /// Nose, a 1 m tube with a 0.4 m motor mount and a ring on it near the aft end, and a mass component up front.
    fn built() -> Built {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1, tip_radius: 0.0 }).unwrap();
        let tube = r.insert(1, PartKind::BodyTube { length: 1.0, diameter: 0.1 }).unwrap();
        let mount = r
            .attach_internal(tube, 0.6, InternalKind::InnerTube { outer_diameter: 0.04, thickness: 0.0015, length: 0.4, motor_mount: true, overhang: 0.0 })
            .unwrap();
        let ring = r.attach_internal(tube, 0.7, InternalKind::Bulkhead(Bulkhead::new(0.006))).unwrap();
        let mass = r
            .attach_internal(tube, 0.1, InternalKind::MassComponent { mass: 0.1, length: 0.05, diameter: Some(0.03), role: bowshock_model::MassRole::Generic })
            .unwrap_or(tube);
        Built { rocket: r, tube, mount, ring, mass }
    }

    fn info(name: &str) -> PartInfo {
        PartInfo { name: name.into(), kind: String::new(), needs: String::new(), status: (String::new(), String::new()), dot: Dot::Open }
    }

    fn profile(b: &Built) -> Profile<'_> {
        let mut map = BTreeMap::new();
        for (id, name) in [(b.tube, "Body tube"), (b.mount, "Motor mount"), (b.ring, "Centering ring")] {
            map.insert(id, info(name));
        }
        Profile {
            rocket: &b.rocket,
            design: None,
            info: map,
            selected: None,
            hover: None,
            flash: None,
            marks: None,
            design_marks: None,
            units: UnitSystem::default(),
        }
    }

    const SIZE: Size = Size { width: 900.0, height: 206.0 };

    fn centre_of(items: &[Item], id: PartId) -> Point {
        let r = items.iter().find(|i| i.id == id).unwrap().bounds;
        Point::new(r.center_x(), r.center_y())
    }

    #[test]
    fn the_smallest_part_under_the_cursor_wins() {
        let b = built();
        let p = profile(&b);
        let layout = p.layout(SIZE).unwrap();
        let items = items(&b.rocket, &layout, p.units);
        // The ring sits on the motor mount inside the tube: its centre hits the ring.
        assert_eq!(p.part_at(&items, centre_of(&items, b.ring)), Some(Over::Part(b.ring)));
        // A point on the mount clear of the ring hits the mount.
        let mount = items.iter().find(|i| i.id == b.mount).unwrap().bounds;
        assert_eq!(p.part_at(&items, Point::new(mount.x + mount.width - 3.0, mount.center_y())), Some(Over::Part(b.mount)));
        // Bare tube, between the axis and the wall, ahead of everything inside it.
        let tube_x = layout.x(0.3 + 0.35);
        assert_eq!(p.part_at(&items, Point::new(tube_x, layout.axis - 0.03 * layout.scale)), Some(Over::Part(b.tube)));
    }

    #[test]
    fn a_part_no_catalog_sells_is_inert_and_empty_space_is_nothing() {
        let b = built();
        let p = profile(&b);
        let layout = p.layout(SIZE).unwrap();
        let items = items(&b.rocket, &layout, p.units);
        if b.mass != b.tube {
            assert_eq!(p.part_at(&items, centre_of(&items, b.mass)), Some(Over::Inert(b.mass)));
        }
        assert_eq!(p.part_at(&items, Point::new(2.0, 2.0)), None);
        // Above the airframe, past the nose.
        assert_eq!(p.part_at(&items, Point::new(layout.x(0.05), RULER_H + 2.0)), None);
    }

    #[test]
    fn a_thin_ring_is_still_a_target() {
        let b = built();
        let p = profile(&b);
        let layout = p.layout(SIZE).unwrap();
        let items = items(&b.rocket, &layout, p.units);
        let ring = items.iter().find(|i| i.id == b.ring).unwrap();
        assert!(ring.bounds.width >= MIN_BAR - 1e-3);
        assert!(ring.hit.unwrap().width >= MIN_HIT - 1e-3);
        let targets = p.drive_targets(SIZE);
        assert!(targets.iter().any(|(id, _)| *id == target::id(target::PROFILE, "Centering ring")));
        assert!(targets.iter().any(|(id, _)| *id == target::id(target::PROFILE, "Body tube")));
    }

    #[test]
    fn a_bays_closures_are_targets_of_their_own() {
        let mut b = built();
        let coupler = b.rocket.attach_internal(b.tube, 0.2, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.1, bay: None }).unwrap();
        let plain_items = items(&b.rocket, &Layout::new(SIZE, 1.3, 0.05).unwrap(), UnitSystem::default()).len();
        let bore = b.rocket.resolved(coupler).unwrap().inner_diameter;
        assert!(b.rocket.set_bay(coupler, bowshock_model::Bay::default_for(bore)));
        let layout = Layout::new(SIZE, 1.3, 0.05).unwrap();
        let all = items(&b.rocket, &layout, UnitSystem::default());
        assert_eq!(all.len(), plain_items + 4 + 3, "a plug and a cap at each end, the rods and a bolt at each end");
        let ids: Vec<PartId> = bowshock_parts::require::closure_discs(&b.rocket, coupler).iter().map(|d| d.0).collect();
        let (plug, cap) = (all.iter().find(|i| i.id == ids[0]).unwrap(), all.iter().find(|i| i.id == ids[1]).unwrap());
        assert!(cap.bounds.height > plug.bounds.height, "the cap is the outer diameter, the plug the bore");
        assert!(plug.name.ends_with("Fore plug") && plug.kind.ends_with("bulkhead"), "{} / {}", plug.name, plug.kind);
        // Told of the closure, the profile lets it be picked.
        let mut p = profile(&b);
        p.info.insert(ids[0], info("Fore plug"));
        let all = items(&b.rocket, &p.layout(SIZE).unwrap(), p.units);
        assert_eq!(p.part_at(&all, centre_of(&all, ids[0])), Some(Over::Part(ids[0])));
    }

    #[test]
    fn a_bays_rods_and_bolts_are_targets_and_a_click_selects_the_bay_then_its_component() {
        let mut b = built();
        let coupler = b.rocket.attach_internal(b.tube, 0.2, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.1, bay: None }).unwrap();
        let bore = b.rocket.resolved(coupler).unwrap().inner_diameter;
        assert!(b.rocket.set_bay(coupler, bowshock_model::Bay::default_for(bore)));
        let rods = bay_fitting_id(coupler, BayFitting::Rods);
        let (fore, aft) = (bay_fitting_id(coupler, BayFitting::Hardware(Face::Fore)), bay_fitting_id(coupler, BayFitting::Hardware(Face::Aft)));
        let discs: Vec<PartId> = bowshock_parts::require::closure_discs(&b.rocket, coupler).iter().map(|d| d.0).collect();
        let mut p = profile(&b);
        for id in [coupler, rods, fore, aft].into_iter().chain(discs.iter().copied()) {
            p.info.insert(id, info(&bowshock_parts::require::fitting_label(&b.rocket, id)));
        }
        let group = bay_group_id(coupler);
        let all = items(&b.rocket, &p.layout(SIZE).unwrap(), p.units);

        // The rods are one item of thin bars (one per rod) along the coupler; a bolt is a block outside each end.
        let rod = all.iter().find(|i| i.id == rods).expect("the rods are drawn");
        assert_eq!((rod.polys.len(), matches!(rod.look, Look::Rod(_))), (2, true), "two 1/4-20 rods");
        assert!(rod.name.ends_with("Threaded rod") && rod.kind.ends_with("threaded rod"), "{} / {}", rod.name, rod.kind);
        let coupler_box = all.iter().find(|i| i.id == coupler).unwrap().bounds;
        assert!(
            rod.bounds.x < coupler_box.x && rod.bounds.x + rod.bounds.width > coupler_box.x + coupler_box.width,
            "the rods run past both ends of the coupler"
        );
        let (hf, ha) = (all.iter().find(|i| i.id == fore).expect("a bolt"), all.iter().find(|i| i.id == aft).expect("a bolt"));
        assert!(hf.bounds.x + hf.bounds.width <= coupler_box.x + 1e-3 && ha.bounds.x >= coupler_box.x + coupler_box.width - 1e-3, "outside the ends");
        assert!(hf.kind.ends_with("u-bolt"), "{}", hf.kind);
        // Each can be picked: a rod by its own bar, a bolt by its block.
        let bar = bounds_of(rod.polys[0].iter().copied());
        assert_eq!(p.part_at(&all, Point::new(bar.center_x(), bar.center_y())), Some(Over::Part(rods)));
        assert_eq!(p.part_at(&all, centre_of(&all, fore)), Some(Over::Part(fore)));
        assert!(p.drive_targets(SIZE).iter().any(|(id, _)| *id == target::id(target::PROFILE, &bowshock_parts::require::fitting_label(&b.rocket, rods))));

        // The bay as a whole is all of it; a component alone is itself.
        assert_eq!(p.members(&all, group).len(), 1 + discs.len() + 3, "the coupler, its closures, the rods and the two bolts");
        assert_eq!(p.members(&all, rods).len(), 1);
        assert!(p.members(&all, b.tube).len() == 1 && p.members(&all, 12345).is_empty());

        // A click on any part of the bay selects the bay; once the bay (or a component of it) is selected, it selects the component.
        for id in [coupler, rods, fore, discs[0]] {
            assert_eq!(p.click_target(id), group);
        }
        assert_eq!(p.click_target(b.ring), b.ring, "other parts are themselves");
        for selected in [group, rods, coupler, discs[1]] {
            p.selected = Some(selected);
            assert_eq!((p.click_target(coupler), p.click_target(rods), p.click_target(discs[0])), (coupler, rods, discs[0]));
        }
        p.selected = Some(b.ring);
        assert_eq!(p.click_target(fore), group);
    }

    #[test]
    fn the_layout_fits_the_strip_and_keeps_the_aspect() {
        let l = Layout::new(SIZE, 1.5, 0.05).unwrap();
        let (a, b) = (l.at((0.0, 0.05)), l.at((1.5, -0.05)));
        assert!(a.x >= MARGIN - 1e-3 && b.x <= SIZE.width - MARGIN + 1e-3);
        assert!(a.y >= RULER_H - 1e-3 && b.y <= SIZE.height - FOOT_H + 1e-3);
        assert!(((b.x - a.x) / 1.5 - (b.y - a.y) / 0.1).abs() < 1e-2);
        assert!(Layout::new(SIZE, 0.0, 0.05).is_none());
    }
}
