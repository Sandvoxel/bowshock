//! The Station Lanes canvas: draws the ruler, lanes, bars, balance marks and drag feedback, hit-tests with the cursor and turns
//! mouse input into the lanes' [`Message`]s. All geometry comes from [`geometry`](super::geometry); all data from the
//! [`Scene`]. Nothing here edits the document.
//!
//! The panel is upright (nose up, stations running down, a column per lane) but this module thinks in lane space (see
//! `geometry`): the cursor is transposed on the way in and everything is drawn through a [`Pen`] that transposes it back.
//! Text is the exception: it is placed in lane space but stays horizontal, so what is "wide" for a label is the lane's breadth
//! and what it takes along the axis is a line of text ([`LINE_H`]).

use std::time::{Duration, Instant};

use bowshock_model::{PartClass, PartId, RadialKind, Rocket, System};
use iced::advanced::text::Alignment;
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, LineDash, Path, Stroke};
use iced::{alignment, keyboard, mouse, Color, Pixels, Point, Rectangle, Renderer, Size, Theme};

use super::edit::{self, End, SNAP_PX};
use super::filter::{Filter, ALL};
use super::geometry::{self, Axis, Framing, Hit, LaneBox, Zone, Zoom, GUTTER, LABEL_W, MAX_ZOOM, RULER_H};
use super::pen::{flip, swap, Pen};
use super::pods::{self, PodLayout};
use super::scene::{describe, Bar, BarKey, Group, Scene, MASS_BIN};
use crate::build::rail::{Site, Tip};
use super::Message;
use crate::app::{ui, Selection};
use crate::theme::{self, MONO, SANS};
use crate::tokens::Tokens;
use crate::units::{Quantity, UnitSystem};

const TEXT_BAR: f32 = 11.5;
pub(super) const TEXT_SMALL: f32 = 10.5;
const MONO_EM: f32 = 0.6;
/// Movement before a press becomes a drag, px.
const DRAG_SLOP: f32 = 3.0;
/// Two presses this close in time are a double click.
const DOUBLE_CLICK: Duration = Duration::from_millis(400);
/// Tallest mass bar in the ruler, px.
const MASS_H: f32 = 16.0;
/// Length of the collapse caret's hit area at the aft end of the ruler.
const CARET_W: f32 = 24.0;
/// Room one line of label text takes along the axis.
const LINE_H: f32 = 13.0;

/// A part being carried over the lanes (from the parts bin, or an airframe part picked up in the lanes): the ghost bar.
#[derive(Clone, Debug, PartialEq)]
pub struct Carry {
    /// What it is called (`Centering ring`).
    pub name: String,
    /// The lane it belongs in: the ghost is drawn there whatever lane the cursor is over.
    pub system: System,
    /// Length along the axis, metres.
    pub extent: f64,
    /// Whether it is a motor mount: Shift sets its ends flush with the tube's before any other face.
    pub mount: bool,
    /// Station of its fore edge where it would land, if it would.
    pub landing: Option<f64>,
    /// The margin of the rocket as it would be if released here, calibers.
    pub margin: Option<f64>,
    /// The rail-button guidance for where it would land, when it is a rail button.
    pub rail: Option<Tip>,
    /// The stations to aim a rail button at (marked in every lane while it is carried); empty for any other part.
    pub aims: Vec<f64>,
}

/// What the cursor is over.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Over {
    Bar(Hit),
    Pod(PartId),
    Separation(usize),
    /// A recovery joint (an index into the scene's joints), by its line or its name.
    Joint(usize),
    CgLabel,
    CgTick(usize),
    /// A part's name in the name column.
    Name(BarKey),
    /// A legend entry.
    Legend(System),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Mode {
    #[default]
    Idle,
    /// Button down on a bar, not moved far enough to be a drag.
    Pressed { hit: Hit, at: Point, grab: f64 },
    /// Dragging a part along the length.
    Moving { id: PartId, grab: f64 },
    /// Dragging one end of a part.
    Resizing { id: PartId, end: End },
    /// Button down on a separation line, not moved far enough to be a drag.
    SepPressed { stage: usize, at: Point },
    /// Dragging a separation line along the joints it can take; `last` is the joint (the part just aft of it) it was last put at.
    Separating { stage: usize, last: Option<PartId> },
    /// Middle button: panning.
    Panning { last: f32 },
}

/// The canvas's own interaction state.
#[derive(Debug, Default)]
pub struct Interaction {
    mode: Mode,
    over: Option<Over>,
    cursor: Option<Point>,
    /// The held modifiers, once the window has reported them (until then the drive script's).
    modifiers: Option<keyboard::Modifiers>,
    last_click: Option<(Instant, Option<BarKey>)>,
    /// The last legend entry clicked and when: a second click on it soon after is a double-click (show only it).
    last_legend: Option<(Instant, System)>,
}

impl Interaction {
    /// A drag of the lanes' own is in progress.
    fn dragging(&self) -> bool {
        matches!(self.mode, Mode::Moving { .. } | Mode::Resizing { .. } | Mode::Separating { .. })
    }
}

/// What the canvas draws and reacts to. Built by the lanes' `view` from the document each frame.
pub struct Lanes<'a> {
    /// The bars and marks.
    pub scene: Scene,
    /// The document (for the drag tag's container and the hover tag).
    pub rocket: &'a Rocket,
    /// The user's zoom and pan, or the stretch the viewport shows.
    pub framing: Framing,
    /// The display unit system.
    pub units: UnitSystem,
    /// What is selected (a separation, or the primary part).
    pub selection: Selection,
    /// Every selected part (several in a multi-selection): each bar of one is bracketed.
    pub parts: Vec<PartId>,
    /// The part just dropped or edited and how strong its flash still is (0 to 1).
    pub flash: Option<(PartId, f32)>,
    /// Whether the CG and the CP are drawn (the status strip's cells toggle them); the margin needs both.
    pub show: (bool, bool),
    /// A part carried over the lanes.
    pub carry: Option<Carry>,
    /// Mass shading pinned on with `M`.
    pub pinned: bool,
    /// The systems the legend shows.
    pub filter: Filter,
    /// Only the ruler.
    pub collapsed: bool,
    /// Lane height (28 px at full size).
    pub lane_h: f32,
    /// Modifiers a drive script holds before the window reports any.
    pub drive_modifiers: keyboard::Modifiers,
}

/// What drawing one bar needs besides the bar.
struct Paint<'a> {
    t: &'a Tokens,
    axis: &'a Axis,
    rows: &'a [LaneBox],
    /// The part being dragged, if any.
    moving: Option<PartId>,
    /// The insertion ghost of a part being carried, if any: the bar labels under it are not drawn.
    ghost: Option<Rectangle>,
}

/// `c` as it is drawn for a part that has dropped away (30 %).
fn faded(c: Color, dropped: bool) -> Color {
    if dropped {
        c.scale_alpha(0.3)
    } else {
        c
    }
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

/// The colour of a system's dots and leaders: its edge colour, except Structure's, which is a pale grey in the light theme.
fn mark_color(t: &Tokens, system: System) -> Color {
    if system == System::Structure {
        t.ink_muted
    } else {
        lane_colors(t, system).1
    }
}

/// A lane's full name, for the legend.
fn lane_name(system: System) -> &'static str {
    match system {
        System::Structure => "Structure",
        System::Aero => "Aero",
        System::Propulsion => "Propulsion",
        System::Recovery => "Recovery",
        System::Avionics => "Avionics",
    }
}

pub(super) fn mono_w(chars: usize, size: f32) -> f32 {
    chars as f32 * size * MONO_EM
}

/// The width of `text` set in `font` at `size`, as the renderer lays it out.
fn text_w(text: &str, size: f32, font: iced::Font) -> f32 {
    use iced::advanced::text::{self as typeset, Paragraph as _};
    let paragraph = <Renderer as typeset::Renderer>::Paragraph::with_text(typeset::Text {
        content: text,
        bounds: Size::INFINITE,
        size: Pixels(size),
        line_height: typeset::LineHeight::default(),
        font,
        align_x: Alignment::Left,
        align_y: alignment::Vertical::Top,
        shaping: typeset::Shaping::default(),
        wrapping: typeset::Wrapping::None,
        ellipsis: typeset::Ellipsis::None,
        hint_factor: None,
    });
    paragraph.min_width()
}

#[allow(clippy::too_many_arguments)]
fn put(pen: &mut Pen, content: &str, at: Point, color: Color, size: f32, font: iced::Font, ax: Alignment, ay: alignment::Vertical) {
    pen.text(content, at, color, size, font, ax, ay);
}

/// A filled framed tag, in screen space, with its text centred vertically on `y`, its left edge at `x` (or right edge with `right`).
fn tag(frame: &mut Frame, x: f32, y: f32, text: &str, fg: Color, bg: Color, edge: Option<Color>, right: bool) -> Rectangle {
    let (w, h) = (mono_w(text.chars().count(), TEXT_SMALL) + 8.0, 15.0);
    let left = if right { x - w } else { x };
    let left = left.clamp(0.0, (frame.width() - w).max(0.0));
    let rect = Rectangle { x: left, y: y - h / 2.0, width: w, height: h };
    frame.fill_rectangle(rect.position(), rect.size(), bg);
    if let Some(edge) = edge {
        frame.stroke_rectangle(Point::new(rect.x + 0.5, rect.y + 0.5), Size::new(w - 1.0, h - 1.0), Stroke::default().with_color(edge).with_width(1.0));
    }
    let mut pen = Pen(frame);
    pen.text(text, swap(Point::new(left + 4.0, y)), fg, TEXT_SMALL, MONO, Alignment::Left, alignment::Vertical::Center);
    rect
}

fn dotted<'a>(color: Color) -> Stroke<'a> {
    Stroke { line_dash: LineDash { segments: &[1.0, 2.0], offset: 0 }, ..Stroke::default().with_color(color).with_width(1.0) }
}

fn dashed<'a>(color: Color) -> Stroke<'a> {
    Stroke { line_dash: LineDash { segments: &[3.0, 2.0], offset: 0 }, ..Stroke::default().with_color(color).with_width(1.0) }
}

/// [`vline`] broken wherever it would cross one of `gaps` (a 2 px margin each side).
fn vline_gapped(pen: &mut Pen, x: f32, y0: f32, y1: f32, stroke: Stroke, gaps: &[Rectangle]) {
    let mut cuts: Vec<(f32, f32)> = gaps.iter().filter(|g| x >= g.x && x <= g.x + g.width).map(|g| (g.y - 2.0, g.y + g.height + 2.0)).collect();
    cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut from = y0;
    for (a, b) in cuts {
        if a > from {
            vline(pen, x, from, a.min(y1), stroke);
        }
        from = from.max(b);
    }
    if from < y1 {
        vline(pen, x, from, y1, stroke);
    }
}

/// A line across the lanes (`y0` to `y1`) at lane-space `x`: a horizontal line on screen.
fn vline(pen: &mut Pen, x: f32, y0: f32, y1: f32, stroke: Stroke) {
    let x = x.floor() + 0.5;
    pen.line(Point::new(x, y0), Point::new(x, y1), stroke);
}

/// Outline of `r` inset by half a pixel, dashed or solid.
fn outline(pen: &mut Pen, r: Rectangle, stroke: Stroke) {
    pen.stroke_rectangle(Point::new(r.x + 0.5, r.y + 0.5), Size::new((r.width - 1.0).max(1.0), (r.height - 1.0).max(1.0)), stroke);
}

/// The link glyph of a symmetry group: two interlocked links, 9 px wide (on the screen), `at` its top-left (lane space).
fn link(pen: &mut Pen, at: Point, color: Color) {
    let stroke = Stroke::default().with_color(color).with_width(1.25);
    // Drawn in screen space: the glyph is not transposed.
    let at = swap(at);
    for (dx, dy) in [(0.0, 3.0), (3.5, 0.0)] {
        pen.screen().stroke_rectangle(Point::new(at.x + dx + 0.5, at.y + dy + 0.5), Size::new(5.0, 3.0), stroke);
    }
}

/// The recovery joint's mark in the ruler column: a small canopy (half disc) with its lines, and a short cord below it when the
/// pieces stay tied. `x` is the joint's station in pixels (lane space).
fn recovery_glyph(pen: &mut Pen, x: f32, color: Color, tethered: bool) {
    let c = swap(Point::new(x, RULER_H - 17.0));
    let canopy = Path::new(|b| {
        b.move_to(Point::new(c.x - 5.0, c.y));
        b.arc(canvas::path::Arc { center: c, radius: 5.0, start_angle: iced::Radians(std::f32::consts::PI), end_angle: iced::Radians(0.0) });
        b.close();
    });
    pen.screen().fill(&canopy, color);
    let stroke = Stroke::default().with_color(color).with_width(1.0);
    let cord = Path::new(|b| {
        b.move_to(Point::new(c.x - 5.0, c.y));
        b.line_to(Point::new(c.x, c.y + 6.0));
        b.line_to(Point::new(c.x + 5.0, c.y));
    });
    pen.screen().stroke(&cord, stroke);
    if tethered {
        // A short cord, as a zigzag, hung below the lines.
        let zig = Path::new(|b| {
            b.move_to(Point::new(c.x, c.y + 6.0));
            for (i, dx) in [2.0, -2.0, 2.0].iter().enumerate() {
                b.line_to(Point::new(c.x + dx, c.y + 8.0 + 2.0 * i as f32));
            }
        });
        pen.screen().stroke(&zig, stroke);
    }
}

/// A recovery joint's small mark in the name column: a canopy about `at` (lane space).
fn recovery_glyph_at(pen: &mut Pen, at: Point, color: Color) {
    let c = swap(at);
    let canopy = Path::new(|b| {
        b.move_to(Point::new(c.x - 3.5, c.y + 1.5));
        b.arc(canvas::path::Arc {
            center: Point::new(c.x, c.y + 1.5),
            radius: 3.5,
            start_angle: iced::Radians(std::f32::consts::PI),
            end_angle: iced::Radians(0.0),
        });
        b.close();
    });
    pen.screen().fill(&canopy, color);
}

/// `text` cut to `max` px with an ellipsis.
fn clipped(text: &str, max: f32, size: f32, font: iced::Font) -> String {
    if text_w(text, size, font) <= max {
        return text.to_string();
    }
    let mut out: String = text.to_string();
    while !out.is_empty() && text_w(&format!("{out}…"), size, font) > max {
        out.pop();
    }
    format!("{}…", out.trim_end())
}

/// `text` broken at spaces into lines at most `max` px wide (a word wider than that is cut with an ellipsis). The second value is
/// whether anything was cut.
fn wrap(text: &str, max: f32, size: f32, font: iced::Font) -> (Vec<String>, bool) {
    let mut lines: Vec<String> = Vec::new();
    let mut cut = false;
    for word in text.split_whitespace() {
        let word = if text_w(word, size, font) > max {
            cut = true;
            clipped(word, max, size, font)
        } else {
            word.to_string()
        };
        match lines.last_mut() {
            Some(last) if text_w(&format!("{last} {word}"), size, font) <= max => {
                last.push(' ');
                last.push_str(&word);
            }
            _ => lines.push(word),
        }
    }
    (lines, cut)
}

/// One line of a bar's label.
#[derive(Clone, Debug, PartialEq)]
enum Ink {
    /// The name; `link` puts the group glyph before it.
    Name {
        link: bool,
    },
    Letters,
    Overrides,
    Dim,
}

/// A line of text to draw in a bar: where it starts along the axis, what it says and in which style.
#[derive(Clone, Debug, PartialEq)]
struct Line {
    at: f32,
    text: String,
    ink: Ink,
}

/// Height of one line of the name column, px.
const NAME_H: f32 = 14.0;

/// What a line of the name column stands for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum NameKind {
    Bar(BarKey),
    Group(usize),
    Joint(usize),
    Cg,
    Cp,
    Margin,
}

/// One line of the name column: where its bar is along the axis (`anchor`), where the line was set after the lines were spread
/// apart (`at`), and the lane-space column its leader starts from (none for the margin).
#[derive(Clone, Copy, Debug)]
struct Name {
    kind: NameKind,
    anchor: f32,
    at: f32,
    from: Option<f32>,
}

/// The name column: its lines in station order, `col` where its text starts across the panel and `end` where it must stop.
#[derive(Clone, Debug, Default)]
struct Names {
    col: f32,
    end: f32,
    entries: Vec<Name>,
}

impl Names {
    /// The box of a line in lane space (the whole breadth of the column, so the line is easy to hit).
    fn rect(&self, n: &Name) -> Rectangle {
        Rectangle { x: n.at - NAME_H / 2.0, y: self.col - 2.0, width: NAME_H, height: (self.end - self.col + 2.0).max(1.0) }
    }

    fn hit(&self, p: Point) -> Option<&Name> {
        self.entries.iter().find(|n| self.rect(n).contains(p))
    }
}

impl Lanes<'_> {
    /// The axis in force for a canvas `width` px wide.
    pub fn axis(&self, width: f32) -> Axis {
        self.framing.axis(width, self.scene.length)
    }

    /// The pod brackets and their tags for this axis (which may add a row to a lane for a tag with nowhere else to go).
    fn pod_layout(&self, axis: &Axis, width: f32) -> PodLayout<'_> {
        if self.collapsed {
            return PodLayout { lanes: Vec::new(), pods: Vec::new() };
        }
        pods::layout(&self.scene, axis, width)
    }

    fn rows(&self, pods: &PodLayout, height: f32) -> Vec<LaneBox> {
        if self.collapsed {
            Vec::new()
        } else {
            geometry::rows(&pods.lanes, height, self.lane_h)
        }
    }

    /// Whether the mass shading is on: while something is dragged, on the CG label, or pinned.
    fn shading(&self, state: &Interaction) -> bool {
        self.pinned || self.carry.is_some() || state.dragging() || state.over == Some(Over::CgLabel)
    }

    /// The name column for this axis: a line for every part, assembly and balance mark, each set level with its bar and then spread
    /// apart so no two overlap (see [`geometry::spread`]).
    fn names(&self, axis: &Axis, rows: &[LaneBox], size: Size) -> Names {
        let end = size.height - 4.0;
        let tracks = geometry::tracks_end(rows);
        let mut names = Names { col: tracks + GUTTER, end, entries: Vec::new() };
        if self.collapsed || rows.is_empty() {
            return names;
        }
        let visible = |a: f32, b: f32| {
            let (a, b) = (a.max(LABEL_W), b.min(size.width));
            (b > a).then_some((a + b) / 2.0)
        };
        let mut raw: Vec<(NameKind, f32, Option<f32>)> = Vec::new();
        for (i, group) in self.scene.groups.iter().enumerate() {
            if !self.group_shown(group) {
                continue;
            }
            if let Some(rect) = self.group_rect(group, rows, axis) {
                if rect.x + rect.width > LABEL_W && rect.x < size.width {
                    raw.push((NameKind::Group(i), rect.x.max(LABEL_W) - 0.01, Some(rect.y + rect.height)));
                }
            }
        }
        for bar in self.scene.bars.iter().filter(|b| !b.alt && !b.shoulder && !self.muted(b)) {
            let Some(rect) = geometry::bar_rect(bar, rows, axis) else { continue };
            if let Some(anchor) = visible(rect.x, rect.x + rect.width) {
                raw.push((NameKind::Bar(bar.key), anchor, Some(rect.y + rect.height)));
            }
        }
        if let Some(m) = self.scene.marks {
            let (cg, cp) = (axis.px(m.cg), axis.px(m.cp));
            let (show_cg, show_cp) = self.show;
            if show_cg && visible(cg, cg + 1.0).is_some() {
                raw.push((NameKind::Cg, cg, Some(tracks)));
            }
            if show_cp && visible(cp, cp + 1.0).is_some() {
                raw.push((NameKind::Cp, cp, Some(tracks)));
            }
            if show_cg && show_cp {
                raw.push((NameKind::Margin, (cg + cp) / 2.0, None));
            }
        }
        if self.filter.shows(System::Recovery) {
            for (i, joint) in self.scene.joints.iter().enumerate() {
                let x = axis.px(joint.station);
                if visible(x, x + 1.0).is_some() {
                    raw.push((NameKind::Joint(i), x, Some(tracks)));
                }
            }
        }
        raw.sort_by(|a, b| a.1.total_cmp(&b.1));
        let anchors: Vec<f32> = raw.iter().map(|r| r.1).collect();
        let at = geometry::spread(&anchors, NAME_H, LABEL_W + NAME_H / 2.0 + 2.0, size.width - NAME_H / 2.0 - 2.0);
        names.entries = raw.into_iter().zip(at).map(|((kind, anchor, from), at)| Name { kind, anchor, at, from }).collect();
        names
    }

    /// Whether the legend has greyed `bar` out: its system is hidden and it is not selected (a selected part is always shown).
    fn muted(&self, bar: &Bar) -> bool {
        !self.filter.shows(bar.system) && !self.parts.contains(&bar.part())
    }

    /// Whether an assembly's heading is shown: any of its members is.
    fn group_shown(&self, group: &Group) -> bool {
        !self.filter.active()
            || self.scene.bars.iter().any(|b| !b.alt && !b.shoulder && matches!(b.key, BarKey::Part(id) if group.members.contains(&id)) && !self.muted(b))
    }

    /// The legend's entries and their boxes in screen space, wrapped to `across` px.
    fn legend_boxes(across: f32) -> Vec<(System, Rectangle)> {
        let (mut x, mut y) = (RULER_H + 6.0, 9.0);
        let mut out = Vec::new();
        for system in ALL {
            let w = 12.0 + text_w(lane_name(system), TEXT_SMALL, SANS);
            if x + w > across - 4.0 && x > RULER_H + 6.0 {
                x = RULER_H + 6.0;
                y += NAME_H;
            }
            out.push((system, Rectangle { x: x - 3.0, y: y - NAME_H / 2.0, width: w + 6.0, height: NAME_H }));
            x += w + 10.0;
        }
        out
    }

    /// The legend entry at `p` (lane space), if any.
    fn legend_at(p: Point, across: f32) -> Option<System> {
        let s = swap(p);
        Self::legend_boxes(across).into_iter().find(|(_, r)| r.contains(s)).map(|(system, _)| system)
    }

    /// The part under the cursor, or whose name is: it and its name are drawn highlighted together.
    fn hot_key(state: &Interaction) -> Option<BarKey> {
        match state.over {
            Some(Over::Bar(hit)) => Some(hit.key),
            Some(Over::Name(key)) => Some(key),
            _ => None,
        }
    }

    /// The colour of the margin readout: ok, marginal or unstable.
    fn margin_color(&self, t: &Tokens, margin: f64) -> Color {
        let bands = self.rocket.stability_bands();
        if margin >= bands.stable {
            t.ok
        } else if margin >= bands.marginal {
            t.warn
        } else {
            t.err
        }
    }

    fn separation_at(&self, axis: &Axis, p: Point, tracks_end: f32) -> Option<usize> {
        if p.x < LABEL_W || p.y > tracks_end {
            return None;
        }
        self.scene.seps.iter().find(|s| (axis.px(s.station) - p.x).abs() <= 4.0).map(|s| s.stage)
    }

    fn over(&self, axis: &Axis, rows: &[LaneBox], pods: &PodLayout, p: Point, size: Size) -> Option<Over> {
        if let Some(system) = Self::legend_at(p, size.height) {
            return Some(Over::Legend(system));
        }
        let names = self.names(axis, rows, size);
        if let Some(n) = names.hit(p) {
            match n.kind {
                NameKind::Bar(key) => return Some(Over::Name(key)),
                NameKind::Cg => return Some(Over::CgLabel),
                NameKind::Joint(i) => return Some(Over::Joint(i)),
                _ => {}
            }
        }
        if p.y >= geometry::tracks_end(rows) {
            if let Some(i) = self.scene.other_cgs.iter().position(|o| (axis.px(o.cg) - p.x).abs() <= 3.0) {
                return Some(Over::CgTick(i));
            }
        }
        if let Some(hit) = geometry::hit(&self.scene, rows, axis, p) {
            return Some(Over::Bar(hit));
        }
        if let Some(id) = pods.hit(rows, p) {
            return Some(Over::Pod(id));
        }
        if let Some(stage) = self.separation_at(axis, p, geometry::tracks_end(rows)) {
            return Some(Over::Separation(stage));
        }
        if p.x < LABEL_W || p.y > geometry::tracks_end(rows) || !self.filter.shows(System::Recovery) {
            return None;
        }
        self.scene.joints.iter().position(|j| (axis.px(j.station) - p.x).abs() <= 4.0).map(Over::Joint)
    }

    /// The cursor in lane space (transposed), if it is anywhere.
    fn local(cursor: mouse::Cursor, bounds: Rectangle) -> Option<Point> {
        cursor.position().map(|p| swap(Point::new(p.x - bounds.x, p.y - bounds.y)))
    }

    /// The station of the fore edge a bar being dragged gets: the cursor minus where on the bar it was grabbed, snapped to faces
    /// with Shift (a motor mount first to the ends of its tube).
    fn start_for(&self, key: Option<BarKey>, station: f64, grab: f64, axis: &Axis, shift: bool) -> f64 {
        let start = station - grab;
        let Some(bar) = key.and_then(|k| self.scene.bar(k)) else { return start };
        if !shift {
            return start;
        }
        let tolerance = f64::from(SNAP_PX / axis.ppm.abs().max(1e-3));
        edit::snap_span(start, bar.extent(), &edit::flush_ends(self.rocket, bar.part()), &self.scene.faces(Some(bar.key)), tolerance)
    }

    fn zoom_message(&self, bounds: Rectangle, next: Axis) -> Message {
        let fit = Axis::fit(bounds.width, self.scene.length);
        Message::SetZoom(Zoom::between(fit, next))
    }
}

impl canvas::Program<Message> for Lanes<'_> {
    type State = Interaction;

    fn update(&self, state: &mut Interaction, event: &Event, screen: Rectangle, cursor: mouse::Cursor) -> Option<Action<Message>> {
        // Lane space: the panel laid on its side.
        let bounds = Rectangle { x: 0.0, y: 0.0, width: screen.height, height: screen.width };
        let axis = self.axis(bounds.width);
        let pods = self.pod_layout(&axis, bounds.width);
        let rows = self.rows(&pods, bounds.height);
        let local = Self::local(cursor, screen);
        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => {
                state.modifiers = Some(*m);
                None
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                state.cursor = None;
                (state.over.take().is_some()).then(Action::request_redraw)
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let p = local?;
                state.cursor = Some(p);
                let shift = state.modifiers.unwrap_or(self.drive_modifiers).shift();
                match state.mode {
                    Mode::Idle => {
                        let over = if p.x >= 0.0 && p.y >= 0.0 && p.x <= bounds.width && p.y <= bounds.height {
                            self.over(&axis, &rows, &pods, p, bounds.size())
                        } else {
                            None
                        };
                        if self.carry.is_some() {
                            return self.carry_at(state, &axis, &rows, p, bounds);
                        }
                        let changed = over != state.over;
                        state.over = over;
                        changed.then(Action::request_redraw)
                    }
                    Mode::Pressed { hit, at, grab } => {
                        if p.distance(at) < DRAG_SLOP {
                            return None;
                        }
                        let bar = self.scene.bar(hit.key)?;
                        let id = bar.part();
                        match hit.zone {
                            Zone::Body if bar.edit.movable => {
                                state.mode = Mode::Moving { id, grab };
                                if bar.class == Some(PartClass::Axial) && bar.pod.is_none() {
                                    return Some(Action::publish(Message::GrabAxial(id, grab)));
                                }
                                let start = self.start_for(Some(hit.key), axis.station(p.x), grab, &axis, shift);
                                Some(Action::publish(Message::MoveTo { id, start }).and_capture())
                            }
                            Zone::Aft | Zone::Fore => {
                                let end = if hit.zone == Zone::Fore { End::Fore } else { End::Aft };
                                state.mode = Mode::Resizing { id, end };
                                let station = self.edge_station(hit.key, axis.station(p.x), &axis, shift);
                                Some(Action::publish(Message::ResizeTo { id, end, station }).and_capture())
                            }
                            Zone::Body => None,
                        }
                    }
                    Mode::Moving { id, grab } => {
                        let station = axis.station(p.x);
                        if let Some(carry) = &self.carry {
                            let start = self.carry_start(station, carry, grab, &axis, shift);
                            return Some(Action::publish(Message::CarryAt(start)).and_capture());
                        }
                        let start = self.start_for(Some(BarKey::Part(id)), station, grab, &axis, shift);
                        Some(Action::publish(Message::MoveTo { id, start }).and_capture())
                    }
                    Mode::Resizing { id, end } => {
                        let station = self.edge_station(BarKey::Part(id), axis.station(p.x), &axis, shift);
                        Some(Action::publish(Message::ResizeTo { id, end, station }).and_capture())
                    }
                    Mode::SepPressed { stage, at } => {
                        if p.distance(at) < DRAG_SLOP {
                            return None;
                        }
                        state.mode = Mode::Separating { stage, last: None };
                        self.slide_separation(state, &axis, p)
                    }
                    Mode::Separating { .. } => self.slide_separation(state, &axis, p),
                    Mode::Panning { last } => {
                        state.mode = Mode::Panning { last: p.x };
                        let next = axis.panned(p.x - last);
                        Some(Action::publish(self.zoom_message(bounds, next)).and_capture())
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(button)) => {
                let p = local.filter(|p| p.x >= 0.0 && p.y >= 0.0 && p.x <= bounds.width && p.y <= bounds.height)?;
                if self.carry.is_some() {
                    // A part held with no button down (click to place) is put down by a left press over the lanes.
                    return (*button == mouse::Button::Left).then(|| Action::publish(Message::Place).and_capture());
                }
                match button {
                    mouse::Button::Left => self.press(state, &axis, &rows, &pods, p, bounds.size()),
                    mouse::Button::Right => {
                        let hit = match self.over(&axis, &rows, &pods, p, bounds.size()) {
                            Some(Over::Name(key)) => Some(key),
                            _ => geometry::hit(&self.scene, &rows, &axis, p).map(|h| h.key),
                        };
                        match (hit, geometry::lane_at(&rows, p.y)) {
                            (Some(key), _) => Some(Action::publish(Message::PartMenu(key)).and_capture()),
                            (None, Some(lane)) if p.x >= LABEL_W => Some(
                                Action::publish(Message::Menu { at: swap(p), system: lane.lane.system, station: axis.station(p.x), size: screen.size() })
                                    .and_capture(),
                            ),
                            _ => None,
                        }
                    }
                    mouse::Button::Middle => {
                        state.mode = Mode::Panning { last: p.x };
                        Some(Action::capture())
                    }
                    _ => None,
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key: keyboard::Key::Named(keyboard::key::Named::Escape), .. })
                if matches!(state.mode, Mode::SepPressed { .. } | Mode::Separating { .. }) =>
            {
                let live = matches!(state.mode, Mode::Separating { .. });
                state.mode = Mode::Idle;
                live.then(|| Action::publish(Message::SeparationEnd(false)).and_capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(button)) => match (button, state.mode) {
                (mouse::Button::Left, Mode::Separating { .. }) => {
                    state.mode = Mode::Idle;
                    Some(Action::publish(Message::SeparationEnd(true)).and_capture())
                }
                (mouse::Button::Left, Mode::SepPressed { .. }) => {
                    state.mode = Mode::Idle;
                    Some(Action::capture())
                }
                (mouse::Button::Left, Mode::Moving { id, .. }) => {
                    state.mode = Mode::Idle;
                    // A free fin released on a group's bar asks to rejoin it; anywhere else the move just ends.
                    let group = local.and_then(|p| self.rejoin_target(&axis, &rows, p, id));
                    let message = group.map_or(Message::EditEnd, |group| Message::DropOnGroup { part: id, group });
                    Some(Action::publish(message).and_capture())
                }
                (mouse::Button::Left, Mode::Resizing { .. }) => {
                    state.mode = Mode::Idle;
                    Some(Action::publish(Message::EditEnd).and_capture())
                }
                (mouse::Button::Left, Mode::Pressed { hit, .. }) => {
                    state.mode = Mode::Idle;
                    matches!(hit.key, BarKey::Motor { config, .. } if self.rocket.active_config_id() == config)
                        .then(|| Action::publish(Message::OpenConfigMenu).and_capture())
                }
                (mouse::Button::Left, Mode::Idle) if self.carry.is_some() => {
                    // A part from the bin released over the lanes lands (or, with no landing, goes back).
                    local
                        .filter(|p| p.x >= 0.0 && p.y >= 0.0 && p.x <= bounds.width && p.y <= bounds.height)
                        .map(|_| Action::publish(Message::EditEnd).and_capture())
                }
                (mouse::Button::Middle, Mode::Panning { .. }) => {
                    state.mode = Mode::Idle;
                    Some(Action::capture())
                }
                _ => None,
            },
            Event::Mouse(mouse::Event::WheelScrolled { .. } | mouse::Event::PinchGesture { .. }) => {
                let p = local.filter(|p| p.x >= 0.0 && p.y >= 0.0 && p.x <= bounds.width && p.y <= bounds.height)?;
                // The wheel steps by notch (or by pixels of trackpad scroll); a pinch zooms by the gesture's own amount.
                let k = match event {
                    Event::Mouse(mouse::Event::PinchGesture { delta, .. }) => crate::widgets::pinch::factor(*delta),
                    Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                        let y = match delta {
                            mouse::ScrollDelta::Lines { y, .. } => *y,
                            mouse::ScrollDelta::Pixels { y, .. } => *y / 40.0,
                        };
                        if y == 0.0 {
                            return None;
                        }
                        1.15f32.powf(y)
                    }
                    _ => return None,
                };
                let fit = Axis::fit(bounds.width, self.scene.length);
                // Zoom the axis in force about the cursor; the lanes do not zoom out past the whole rocket.
                let min = fit.ppm.abs();
                let next = axis.zoomed(k, p.x, min, fit.ppm.abs() * MAX_ZOOM);
                Some(Action::publish(self.zoom_message(bounds, next)).and_capture())
            }
            _ => None,
        }
    }

    fn draw(&self, state: &Interaction, renderer: &Renderer, theme: &Theme, bounds: Rectangle, cursor: mouse::Cursor) -> Vec<Geometry> {
        let t = theme::tokens(theme);
        let screen = bounds.size();
        // Lane space: the panel laid on its side.
        let size = Size::new(screen.height, screen.width);
        // Text is drawn over all the shapes of its geometry layer, so what must cover text (short bars over a long bar's
        // label, the lane-name header over bars that scrolled under it) is a layer of its own.
        let (mut base_frame, mut thin_frame, mut over_frame, mut column_frame) =
            (Frame::new(renderer, screen), Frame::new(renderer, screen), Frame::new(renderer, screen), Frame::new(renderer, screen));
        let (mut base, mut thin, mut over, mut column) = (Pen(&mut base_frame), Pen(&mut thin_frame), Pen(&mut over_frame), Pen(&mut column_frame));
        let axis = self.axis(size.width);
        let pods = self.pod_layout(&axis, size.width);
        let rows = self.rows(&pods, size.height);
        let unit = *Quantity::Length.unit_for(self.units);
        let busy = self.shading(state);

        // Background: the panel, the ruler strip and the footer strip.
        base.fill_rectangle(Point::ORIGIN, size, t.bg_200);
        base.fill_rectangle(Point::ORIGIN, Size::new(size.width, RULER_H), t.bg_100);

        self.draw_ruler(&mut base, t, &axis, &unit, size, busy);
        if !self.collapsed {
            self.draw_lanes(&mut base, &mut thin, &mut over, t, &axis, &rows, &pods, state, size);
        }

        // The collapse caret at the aft end of the ruler: pointing out while the lanes are open, in when only the ruler shows.
        let (cx, cy) = (size.width - CARET_W / 2.0, RULER_H / 2.0);
        let tip = if self.collapsed { -2.0 } else { 2.0 };
        // The kit's panel has no caret at rest: it appears while the cursor is over the lanes (or the lanes are collapsed).
        if self.collapsed || cursor.is_over(bounds) {
            column.fill_polygon(&[Point::new(cx - 4.0, cy - tip), Point::new(cx + 4.0, cy - tip), Point::new(cx, cy + tip)], t.ink_faint);
        }

        // The lane-name header sits over everything that scrolled under it.
        column.fill_rectangle(Point::ORIGIN, Size::new(LABEL_W, size.height), t.bg_100);
        column.fill_rectangle(Point::new(LABEL_W - 1.0, 0.0), Size::new(1.0, size.height), t.line_100);
        column.fill_rectangle(Point::new(0.0, RULER_H - 1.0), Size::new(size.width, 1.0), t.line_100);
        let heading = if busy { "MASS".to_string() } else { unit.symbol.to_uppercase() };
        put(&mut column, &heading, Point::new(LABEL_W / 2.0, RULER_H / 2.0), t.ink_faint, 10.0, MONO, Alignment::Center, alignment::Vertical::Center);
        self.draw_legend(&mut column, t, size.height, state);
        vec![base_frame.into_geometry(), thin_frame.into_geometry(), over_frame.into_geometry(), column_frame.into_geometry()]
    }

    fn mouse_interaction(&self, state: &Interaction, _bounds: Rectangle, _cursor: mouse::Cursor) -> mouse::Interaction {
        match (state.mode, state.over) {
            (Mode::Moving { .. } | Mode::Separating { .. }, _) => mouse::Interaction::Grabbing,
            (Mode::Resizing { .. }, _) => mouse::Interaction::ResizingHorizontally,
            (Mode::Panning { .. }, _) => mouse::Interaction::Grabbing,
            _ if self.carry.is_some() => mouse::Interaction::Grabbing,
            (_, Some(Over::Bar(Hit { zone: Zone::Fore | Zone::Aft, .. }))) => mouse::Interaction::ResizingHorizontally,
            (_, Some(Over::Bar(_))) => mouse::Interaction::Grab,
            (_, Some(Over::Separation(_))) => mouse::Interaction::Grab,
            (_, Some(Over::CgLabel | Over::Joint(_) | Over::Pod(_) | Over::Name(_) | Over::Legend(_))) => mouse::Interaction::Pointer,
            _ => mouse::Interaction::default(),
        }
    }
}

impl Lanes<'_> {
    /// A separation line being dragged with the cursor at `p`: the nearest eligible joint, published when it changes.
    fn slide_separation(&self, state: &mut Interaction, axis: &Axis, p: Point) -> Option<Action<Message>> {
        let Mode::Separating { stage, last } = state.mode else { return None };
        let nearest =
            self.rocket.separation_joints(stage).into_iter().min_by(|a, b| (axis.px(a.station) - p.x).abs().total_cmp(&(axis.px(b.station) - p.x).abs()))?;
        let aft = nearest.between.1;
        if last == Some(aft) {
            return Some(Action::capture());
        }
        state.mode = Mode::Separating { stage, last: Some(aft) };
        Some(Action::publish(Message::SeparationTo(stage, Some(aft))).and_capture())
    }

    /// The station an end being dragged lands on: the cursor, snapped to faces with Shift.
    fn edge_station(&self, key: BarKey, station: f64, axis: &Axis, shift: bool) -> f64 {
        if !shift {
            return station;
        }
        let tolerance = f64::from(SNAP_PX / axis.ppm.abs().max(1e-3));
        let flush = self.scene.bar(key).map(|b| edit::flush_ends(self.rocket, b.part())).unwrap_or_default();
        edit::snap_edge(station, &flush, &self.scene.faces(Some(key)), tolerance)
    }

    /// A carried part over the lanes: where it would land with the cursor here.
    fn carry_at(&self, state: &mut Interaction, axis: &Axis, rows: &[LaneBox], p: Point, bounds: Rectangle) -> Option<Action<Message>> {
        let inside = p.x >= LABEL_W && p.x <= bounds.width && geometry::lane_at(rows, p.y).is_some();
        let carry = self.carry.as_ref()?;
        let start = self.carry_start(axis.station(p.x), carry, carry.extent / 2.0, axis, state.modifiers.unwrap_or(self.drive_modifiers).shift());
        inside.then(|| Action::publish(Message::CarryAt(start)))
    }

    /// Where a carried part's fore edge is with the cursor at `station` having grabbed it `grab` from its fore edge; Shift
    /// snaps either of its faces to a face of the rocket.
    fn carry_start(&self, station: f64, carry: &Carry, grab: f64, axis: &Axis, shift: bool) -> f64 {
        let start = station - grab;
        if !shift {
            return start;
        }
        let tolerance = f64::from(SNAP_PX / axis.ppm.abs().max(1e-3));
        let flush = if carry.mount { edit::flush_ends_at(self.rocket, carry.extent, start) } else { Vec::new() };
        edit::snap_span(start, carry.extent, &flush, &self.scene.faces(None), tolerance)
    }

    /// A left press: selects what is under the cursor and starts a possible drag.
    #[allow(clippy::too_many_arguments)]
    fn press(&self, state: &mut Interaction, axis: &Axis, rows: &[LaneBox], pods: &PodLayout, p: Point, size: Size) -> Option<Action<Message>> {
        let (bounds_width, tracks) = (size.width, geometry::tracks_end(rows));
        let now = Instant::now();
        let double = |key: Option<BarKey>| state.last_click.is_some_and(|(at, k)| k == key && now.duration_since(at) <= DOUBLE_CLICK);
        if let Some(system) = Self::legend_at(p, size.height) {
            state.last_click = None;
            // A double-click shows only that system: the first click toggled it, the second solos it (Shift-click solos at once).
            let double = state.last_legend.is_some_and(|(at, s)| s == system && now.duration_since(at) <= DOUBLE_CLICK);
            state.last_legend = if double { None } else { Some((now, system)) };
            let solo = double || state.modifiers.unwrap_or(self.drive_modifiers).shift();
            return Some(Action::publish(Message::Legend(system, solo)).and_capture());
        }
        if p.y < RULER_H && p.x >= bounds_width - CARET_W {
            return Some(Action::publish(Message::ToggleCollapsed).and_capture());
        }
        // The separation line is also taken in the ruler, where no bar is in the way.
        if p.y < RULER_H {
            if let Some(stage) = self.separation_at(axis, p, tracks) {
                state.last_click = None;
                state.mode = Mode::SepPressed { stage, at: p };
                return Some(Action::publish(Message::SelectSeparation(stage)).and_capture());
            }
        }
        if p.y < RULER_H {
            let was = double(None);
            state.last_click = Some((now, None));
            return was.then(|| Action::publish(Message::ResetView).and_capture());
        }
        if p.x < LABEL_W {
            return None;
        }
        // A pod's `Pod ×N` tag or its bracket selects the pod set.
        if let Some(id) = pods.hit(rows, p) {
            state.last_click = None;
            return Some(Action::publish(Message::Select(Some(BarKey::Part(id)))).and_capture());
        }
        match self.over(axis, rows, pods, p, size) {
            Some(Over::Name(key)) => {
                let held = state.modifiers.unwrap_or(self.drive_modifiers);
                if held.shift() || held.command() || held.control() {
                    state.last_click = None;
                    return Some(Action::publish(Message::Toggle(key)).and_capture());
                }
                let was = double(Some(key));
                state.last_click = Some((now, Some(key)));
                let message = if was { Message::Focus(key.part()) } else { Message::Select(Some(key)) };
                Some(Action::publish(message).and_capture())
            }
            Some(Over::Bar(hit)) => {
                // Shift-click or Cmd/Ctrl-click adds the part to the selection (or removes it): no drag starts.
                let held = state.modifiers.unwrap_or(self.drive_modifiers);
                if held.shift() || held.command() || held.control() {
                    state.last_click = None;
                    return Some(Action::publish(Message::Toggle(hit.key)).and_capture());
                }
                let was = double(Some(hit.key));
                state.last_click = Some((now, Some(hit.key)));
                let bar = self.scene.bar(hit.key)?;
                let grab = axis.station(p.x) - bar.start;
                state.mode = Mode::Pressed { hit, at: p, grab };
                let message = if was { Message::Focus(bar.part()) } else { Message::Select(Some(hit.key)) };
                Some(Action::publish(message).and_capture())
            }
            Some(Over::Joint(i)) => {
                state.last_click = None;
                let part = self.scene.joints.get(i)?.select;
                Some(Action::publish(Message::Select(Some(BarKey::Part(part)))).and_capture())
            }
            Some(Over::Separation(stage)) => {
                state.last_click = None;
                state.mode = Mode::SepPressed { stage, at: p };
                Some(Action::publish(Message::SelectSeparation(stage)).and_capture())
            }
            _ => {
                state.last_click = None;
                Some(Action::publish(Message::Select(None)).and_capture())
            }
        }
    }

    /// The ruler down the left edge: a mass profile while shading is on, ticks (longer at the numbered ones) with their numbers
    /// hung below them. Stage names are not on it (they cannot be set across a ruler this narrow): hover a separation to read them.
    fn draw_ruler(&self, f: &mut Pen, t: &Tokens, axis: &Axis, unit: &crate::units::Unit, size: Size, busy: bool) {
        // Mass shading: a faint bar chart per 50 mm behind the ticks.
        if busy && !self.scene.mass.is_empty() {
            let max = self.scene.mass.iter().copied().fold(0.0f32, f32::max).max(1e-6);
            for (i, &m) in self.scene.mass.iter().enumerate() {
                let (a, b) = (axis.px(i as f64 * MASS_BIN), axis.px((i + 1) as f64 * MASS_BIN));
                let (left, right) = (a.min(b), a.max(b));
                let h = (m / max * MASS_H).max(if m > 0.0 { 1.0 } else { 0.0 });
                f.fill_rectangle(Point::new(left + 1.0, RULER_H - 1.0 - h), Size::new((right - left - 1.0).max(1.0), h), t.ink_muted.scale_alpha(0.28));
            }
        }
        for tick in geometry::ticks(axis, LABEL_W, size.width, unit) {
            let x = tick.x.floor();
            f.fill_rectangle(Point::new(x, RULER_H - 1.0 - tick.height), Size::new(1.0, tick.height), t.ink_faint);
            if let Some(label) = &tick.label {
                if x + 2.0 + LINE_H < size.width - CARET_W {
                    put(f, label, Point::new(x + 2.0, RULER_H - 4.0), t.ink_muted, TEXT_SMALL, MONO, Alignment::Right, alignment::Vertical::Top);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_lanes<'a>(
        &self,
        base: &mut Pen<'a>,
        thin: &mut Pen<'a>,
        over: &mut Pen<'a>,
        t: &Tokens,
        axis: &Axis,
        rows: &[LaneBox],
        pods: &PodLayout,
        state: &Interaction,
        size: Size,
    ) {
        let foot = geometry::tracks_end(rows);
        let f = &mut *base;
        let names = self.names(axis, rows, size);

        // The tracks: a faint wash of each system's colour with a hairline under it.
        for lane in rows {
            let (_, edge) = lane_colors(t, lane.lane.system);
            let wash = if self.filter.shows(lane.lane.system) { edge.scale_alpha(0.07) } else { t.ink_faint.scale_alpha(0.06) };
            f.fill_rectangle(Point::new(LABEL_W, lane.y), Size::new(size.width - LABEL_W, lane.h), wash);
            f.fill_rectangle(Point::new(LABEL_W, lane.y + lane.h - 1.0), Size::new(size.width - LABEL_W, 1.0), t.line_100);
        }

        // Faint dotted rules between sub-rows.
        for lane in rows {
            for sub in 1..lane.lane.subs {
                let y = lane.y + (geometry::BAR_GAP + geometry::SUB_PITCH * sub as f32) * lane.k - 1.0;
                f.line(Point::new(LABEL_W, y.floor() + 0.5), Point::new(size.width, y.floor() + 0.5), dotted(t.line_200));
            }
        }
        // Where bar labels sit: the separation, CG and CP lines are broken there so they never cross text.
        let labels = self.label_boxes(axis, rows);

        // Separation lines run through every lane (and the ruler); one can be selected but not dragged.
        for sep in &self.scene.seps {
            let selected = self.selection == Selection::Separation(sep.stage);
            let color = if selected { t.accent } else { t.line_200 };
            vline_gapped(f, axis.px(sep.station), 0.0, foot, dashed(color), &labels);
        }

        // Recovery joints: a dashed line in the recovery colour across the tracks, with a canopy over it in the ruler (and a cord
        // when the pieces stay tied).
        if self.filter.shows(System::Recovery) {
            for (i, joint) in self.scene.joints.iter().enumerate() {
                let lit = state.over == Some(Over::Joint(i)) || self.parts.contains(&joint.select) || self.parts.contains(&joint.aft);
                let x = axis.px(joint.station);
                let color = if lit { t.sys_recovery } else { t.sys_recovery.scale_alpha(0.75) };
                vline_gapped(f, x.floor() + 0.5, RULER_H, foot, dashed(color), &labels);
                recovery_glyph(f, x.floor() + 0.5, color, joint.tethered);
            }
        }

        // Harness lines, then bars: other configurations' motors, regular bars, then short ones on top.
        for h in &self.scene.harness {
            if let Some(lane) = rows.iter().find(|l| l.lane.system == System::Recovery) {
                let (y, bar_h) = lane.row(h.sub);
                let (a, b) = (axis.px(h.from), axis.px(h.to));
                let y = (y + bar_h / 2.0).floor() + 0.5;
                f.line(Point::new(a, y), Point::new(b, y), dotted(t.sys_recovery));
            }
        }
        self.draw_leaders(f, t, &names, state);
        self.draw_groups(f, t, rows, axis, state, false);
        self.draw_pod_lines(f, t, rows, pods);
        let ghost = self.carry.as_ref().and_then(|c| self.ghost_rect(c, axis, rows, state));
        let paint = Paint { t, axis, rows, ghost, moving: if let Mode::Moving { id, .. } | Mode::Resizing { id, .. } = state.mode { Some(id) } else { None } };
        for i in geometry::paint_order(&self.scene) {
            let bar = &self.scene.bars[i];
            if let Some(rect) = geometry::bar_rect(bar, rows, axis) {
                let target: &mut Pen<'a> = if bar.thin { &mut *thin } else { &mut *f };
                self.draw_bar(target, &paint, bar, rect);
            }
        }

        // Drag feedback.
        let f = over;
        self.draw_pod_labels(f, t, rows, pods);
        self.draw_groups(f, t, rows, axis, state, true);
        // The hovered part (by its bar or its name) is outlined, as its name and leader are lit.
        if let Some(rect) = Self::hot_key(state).and_then(|k| self.scene.bar(k)).filter(|b| !self.muted(b)).and_then(|b| geometry::bar_rect(b, rows, axis)) {
            let grown = Rectangle { x: rect.x - 1.0, y: rect.y - 1.0, width: rect.width + 2.0, height: rect.height + 2.0 };
            outline(f, grown, Stroke::default().with_color(t.ink).with_width(1.5));
        }
        self.draw_names(f, t, &names, state);
        let moving = match state.mode {
            Mode::Moving { id, .. } | Mode::Resizing { id, .. } => self.scene.part_bar(id),
            _ => None,
        };
        if let Some(bar) = moving {
            if matches!(state.mode, Mode::Moving { .. }) && bar.class == Some(PartClass::Internal) {
                if let Some((a, b)) = bar.container {
                    for wall in [a, b] {
                        vline(f, axis.px(wall), RULER_H, foot, dashed(t.ink_muted));
                    }
                }
            }
            if let Some(rect) = geometry::bar_rect(bar, rows, axis) {
                let x = rect.x;
                vline(f, x, RULER_H, rect.y, Stroke::default().with_color(t.accent).with_width(1.0));
                if let Some((_, aims)) = self.rail_tip(bar) {
                    self.draw_rail_aims(f, t, axis, foot, &aims);
                }
                self.draw_move_tag(f, t, bar, x, rect.y);
            }
        }
        if let Some(carry) = &self.carry {
            self.draw_rail_aims(f, t, axis, foot, &carry.aims);
            self.draw_ghost(f, t, carry, axis, rows, state);
        }

        // CG and CP run through every lane as dotted lines; their stations are labelled in the footer.
        if let Some(marks) = self.scene.marks {
            let (cg_x, cp_x) = (axis.px(marks.cg), axis.px(marks.cp));
            let (show_cg, show_cp) = self.show;
            let both = show_cg && show_cp;
            let line_end = foot;
            // Where they were, faint, while a change is previewed.
            if let Some((was_cg, was_cp)) = self.scene.was {
                for (station, on, color) in [(was_cg, show_cg, t.cg), (was_cp, show_cp, t.cp)] {
                    if on {
                        vline(f, axis.px(station), RULER_H, line_end, dotted(color.scale_alpha(0.3)));
                    }
                }
            }
            if show_cg {
                vline_gapped(f, cg_x, RULER_H, line_end, dotted(t.cg), &labels);
            }
            if show_cp {
                vline_gapped(f, cp_x, RULER_H, line_end, dotted(t.cp), &labels);
            }
            let color = self.margin_color(t, marks.margin);
            let (left, right) = (cg_x.min(cp_x), cg_x.max(cp_x));
            if both {
                f.fill_rectangle(Point::new(left, foot - 3.0), Size::new((right - left).max(1.0), 3.0), color);
            }
        }
        for other in &self.scene.other_cgs {
            vline(f, axis.px(other.cg), foot - 9.0, foot, Stroke::default().with_color(t.cg.scale_alpha(0.6)).with_width(1.0));
        }

        // Dragging a separation: every joint it can move to, and the live station.
        if let Mode::Separating { stage, .. } = state.mode {
            for joint in self.rocket.separation_joints(stage) {
                let x = axis.px(joint.station);
                vline(f, x, RULER_H, foot, dotted(t.accent.scale_alpha(0.6)));
                f.polygon_filled(
                    &[Point::new(x, RULER_H - 11.0), Point::new(x + 4.5, RULER_H - 6.5), Point::new(x, RULER_H - 2.0), Point::new(x - 4.5, RULER_H - 6.5)],
                    t.bg_100,
                    Stroke::default().with_color(t.accent).with_width(1.0),
                );
            }
            if let Some(sep) = self.scene.seps.iter().find(|s| s.stage == stage) {
                let words = format!("SEPARATION · {}", ui::bare(sep.station, Quantity::Length, self.units));
                tag(f.screen(), RULER_H + 6.0, axis.px(sep.station) + 12.0, &words, t.ink, t.bg_300, Some(t.accent), false);
            }
        }

        // Hover: short parts are named (with their station) because their label cannot fit.
        if let (Some(over), Some(p), false) = (state.over, state.cursor, state.dragging() || self.carry.is_some()) {
            let text = match over {
                Over::Bar(hit) => self.scene.bar(hit.key).map(|b| describe(b, self.rocket, self.units)),
                Over::Pod(id) => pods.pods.iter().find(|(s, _)| s.id == id).map(|(s, _)| s.label.to_string()),
                Over::CgTick(i) => self.scene.other_cgs.get(i).map(|o| format!("{} · CG {}", o.name, ui::bare(o.cg, Quantity::Length, self.units))),
                Over::Separation(stage) => self
                    .scene
                    .seps
                    .iter()
                    .find(|s| s.stage == stage)
                    .map(|s| format!("{} | {} · {}", s.upper, s.lower, ui::bare(s.station, Quantity::Length, self.units))),
                Over::Joint(i) => self.scene.joints.get(i).map(|j| j.tip.clone()),
                Over::CgLabel | Over::Name(_) | Over::Legend(_) => None,
            };
            if let Some(text) = text {
                // The tag never covers a bar (so never a bar's label) nor the header: over a bar it tries just above that bar, then
                // just below it, and each of them first right of the cursor, then left of it; the first free spot wins, else the
                // one over the least. (On the screen: `p` is transposed back here.)
                let at = swap(p);
                let w = mono_w(text.chars().count(), TEXT_SMALL) + 8.0;
                let own = match over {
                    Over::Bar(hit) => Some(hit.key),
                    _ => None,
                };
                let across = size.height;
                let right = (at.x + 10.0).clamp(RULER_H, (across - w).max(RULER_H));
                let left = (at.x - 10.0 - w).clamp(RULER_H, (across - w).max(RULER_H));
                let hit_area = |x: f32, y: f32| -> f32 {
                    let tag = Rectangle { x, y: y - 7.5, width: w, height: 15.0 };
                    self.scene
                        .bars
                        .iter()
                        .filter(|b| Some(b.key) != own)
                        .filter_map(|b| geometry::bar_rect(b, rows, axis))
                        .filter_map(|r| flip(r).intersection(&tag))
                        .map(|i| i.width * i.height)
                        .sum()
                };
                let ys = match own.and_then(|key| self.scene.bar(key)).and_then(|b| geometry::bar_rect(b, rows, axis)) {
                    Some(r) => [r.x - 9.5, r.x + r.width + 9.5],
                    None => [at.y - 14.0, at.y + 14.0],
                };
                let (x, y) = ys
                    .into_iter()
                    .flat_map(|y| [(right, y.max(LABEL_W + 8.0)), (left, y.max(LABEL_W + 8.0))])
                    .min_by(|a, b| hit_area(a.0, a.1).total_cmp(&hit_area(b.0, b.1)))
                    .unwrap_or((right, at.y - 14.0));
                tag(f.screen(), x, y, &text, t.ink, t.bg_300, Some(t.line_200), false);
            }
        }

        // A free part carried onto a group's bar: the bar it would rejoin is outlined and named.
        if let (Mode::Moving { id, .. }, Some(p)) = (state.mode, state.cursor) {
            let target = self.rejoin_target(axis, rows, p, id).and_then(|g| self.scene.bars.iter().find(|b| b.key == BarKey::Part(g)));
            if let Some((bar, rect)) = target.and_then(|b| geometry::bar_rect(b, rows, axis).map(|r| (b, r))) {
                outline(
                    f,
                    Rectangle { x: rect.x - 2.0, y: rect.y - 2.0, width: rect.width + 4.0, height: rect.height + 4.0 },
                    Stroke::default().with_color(t.accent).with_width(2.0),
                );
                let at = swap(p);
                tag(
                    f.screen(),
                    at.x + 10.0,
                    (at.y - 14.0).max(LABEL_W + 8.0),
                    &format!("Release to rejoin {}", bar.name),
                    t.ink,
                    t.bg_300,
                    Some(t.accent),
                    false,
                );
            }
        }
    }

    fn draw_bar(&self, f: &mut Pen, paint: &Paint, bar: &Bar, rect: Rectangle) {
        let Paint { t, axis, rows, moving, .. } = *paint;
        if self.muted(bar) {
            // Greyed out by the legend: a low-alpha neutral block, no system colour and no text.
            f.fill_rectangle(rect.position(), rect.size(), t.ink_faint.scale_alpha(0.14));
            outline(f, rect, Stroke::default().with_color(t.ink_faint.scale_alpha(0.4)).with_width(1.0));
            return;
        }
        let dim = |c: Color| faded(c, bar.dropped);
        let (fill, edge) = lane_colors(t, bar.system);
        let selected = self.parts.contains(&bar.part()) && !bar.alt;
        let dragging = moving == Some(bar.part()) && !bar.alt;
        let edge_color = dim(if selected {
            t.accent
        } else if bar.alt {
            edge.scale_alpha(0.55)
        } else {
            edge
        });
        if dragging {
            // A part being moved: the dashed accent outline over a faint accent wash (the kit's drag style).
            f.fill_rectangle(rect.position(), rect.size(), t.bg_200);
            f.fill_rectangle(rect.position(), rect.size(), t.accent_soft);
            outline(f, rect, dashed(t.accent));
        } else if bar.alt || bar.dashed {
            // Another configuration's motor, or a shock cord: a dashed outline with no fill.
            outline(f, rect, dashed(edge_color));
        } else {
            f.fill_rectangle(rect.position(), rect.size(), dim(fill));
            outline(f, rect, Stroke::default().with_color(edge_color).with_width(1.0));
        }
        if selected {
            // Corner brackets, never a fill.
            let (x0, x1, y0, y1) = (rect.x - 4.0, rect.x + rect.width + 4.0, rect.y - 4.0, rect.y + rect.height + 4.0);
            let s = Stroke::default().with_color(t.accent).with_width(2.0);
            for (x, dx) in [(x0 + 1.0, 6.0), (x1 - 1.0, -6.0)] {
                f.stroke_lines(&[Point::new(x + dx, y0 + 1.0), Point::new(x, y0 + 1.0), Point::new(x, y1 - 1.0), Point::new(x + dx, y1 - 1.0)], s);
            }
        }
        if let Some((_, level)) = self.flash.filter(|&(id, _)| bar.part() == id && !bar.alt) {
            // A part just dropped or edited: its bar flashes once, an accent wash and outline fading with the viewport's.
            f.fill_rectangle(rect.position(), rect.size(), t.accent_soft.scale_alpha(level));
            outline(f, rect, Stroke::default().with_color(t.accent.scale_alpha(level)).with_width(2.0));
        }
        if bar.warn {
            f.fill_rectangle(Point::new(rect.x + rect.width + 3.0, rect.y + rect.height / 2.0 - 3.0), Size::new(6.0, 6.0), dim(t.warn));
        }

        // Labels: horizontal lines of text inside the bar, as many as the bar's length has room for; none for a block too short
        // for one (hovering names it).
        let (lines, _) = self.label_lines(bar, rect, axis);
        if lines.is_empty() {
            return;
        }
        // Under the insertion ghost a bar's label would overprint the ghost's own: the ghost hides it.
        if let Some(g) = paint.ghost {
            if lines.iter().any(|l| g.intersects(&Rectangle { x: l.at, y: rect.y, width: LINE_H, height: rect.height })) {
                return;
            }
        }
        let (ink, faint) = (dim(t.ink), dim(t.ink_faint));
        let _ = rows;
        f.with_clip(rect, |f| {
            for line in &lines {
                let mid = line.at + LINE_H / 2.0;
                let x = rect.y + 4.0;
                match line.ink {
                    Ink::Name { link: glyph } => {
                        let mut tx = x;
                        if glyph {
                            link(f, Point::new(mid - 3.0, x), if selected { dim(t.accent) } else { ink });
                            tx += 13.0;
                        }
                        put(f, &line.text, Point::new(mid, tx), ink, TEXT_BAR, SANS, Alignment::Left, alignment::Vertical::Center);
                    }
                    Ink::Letters => put(f, &line.text, Point::new(mid, x), dim(t.ink_muted), TEXT_SMALL, MONO, Alignment::Left, alignment::Vertical::Center),
                    Ink::Overrides => put(f, &line.text, Point::new(mid, x), dim(t.warn), TEXT_SMALL, MONO, Alignment::Left, alignment::Vertical::Center),
                    Ink::Dim => put(f, &line.text, Point::new(mid, x), faint, TEXT_SMALL, MONO, Alignment::Left, alignment::Vertical::Center),
                }
            }
        });
    }

    /// The lines of text inside `bar` (drawn in `rect`), each with where it starts along the axis, and whether the whole name
    /// is there. The name is broken at spaces to the bar's breadth; a group that lost a copy is `Fins ×2 (A, C)`, the letters
    /// following the name as a line of their own, then the per-copy overrides (`B: cant`), then the dimensions, as many as the
    /// length has room for. A bar that short blocks (rings, couplers) cut into segments names each segment that has room.
    fn label_lines(&self, bar: &Bar, rect: Rectangle, axis: &Axis) -> (Vec<Line>, bool) {
        let room = rect.height - 8.0;
        if bar.alt || bar.dashed || room < 12.0 {
            return (Vec::new(), false);
        }
        let (base_name, letters) = match bar.name.rfind(" (") {
            Some(i) if bar.count > 1 && bar.name.ends_with(')') => (&bar.name[..i], &bar.name[i + 1..]),
            _ => (bar.name.as_str(), ""),
        };
        let glyph = bar.count > 1 && room >= 44.0;
        let name_room = room - if glyph { 13.0 } else { 0.0 };
        let (names, cut) = wrap(base_name, name_room, TEXT_BAR, SANS);
        let extras: Vec<(Ink, String)> = [(Ink::Letters, letters), (Ink::Overrides, bar.overrides.as_str()), (Ink::Dim, bar.dim.as_str())]
            .into_iter()
            .filter(|(_, text)| !text.is_empty())
            .map(|(ink, text)| (ink, clipped(text, room, TEXT_SMALL, MONO)))
            .collect();
        let right = rect.x + rect.width;
        let mut cuts: Vec<(f32, f32)> = if bar.thin {
            Vec::new()
        } else {
            self.scene
                .bars
                .iter()
                .filter(|o| o.thin && !o.alt && o.system == bar.system && o.sub == bar.sub)
                .map(|o| axis.span(o.start, o.end))
                .filter(|&(a, b)| b > rect.x && a < right)
                .collect()
        };
        cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut cursor = rect.x.max(LABEL_W);
        let mut segments: Vec<(f32, f32)> = Vec::new();
        for (a, b) in cuts {
            if a > cursor {
                segments.push((cursor, a));
            }
            cursor = cursor.max(b);
        }
        if right > cursor {
            segments.push((cursor, right));
        }
        let mut out = Vec::new();
        let mut whole = false;
        for (i, (a, b)) in segments.into_iter().enumerate() {
            let n = ((b - a - 2.0) / LINE_H).floor().max(0.0) as usize;
            if n == 0 {
                continue;
            }
            let fits = !cut && names.len() <= n;
            let mut lines: Vec<(Ink, String)> = if fits {
                names.iter().enumerate().map(|(k, l)| (Ink::Name { link: glyph && k == 0 }, l.clone())).collect()
            } else {
                vec![(Ink::Name { link: glyph }, clipped(base_name, name_room, TEXT_BAR, SANS))]
            };
            if i == 0 {
                whole = fits;
                lines.extend(extras.iter().cloned());
            }
            for (k, (ink, text)) in lines.into_iter().take(n).enumerate() {
                out.push(Line { at: a + 2.0 + k as f32 * LINE_H, text, ink });
            }
        }
        (out, whole)
    }

    /// The boxes the names (and dimensions) of the lane bars occupy, one per line of text: what the separation, CG and CP lines
    /// are broken around.
    fn label_boxes(&self, axis: &Axis, rows: &[LaneBox]) -> Vec<Rectangle> {
        let mut boxes = Vec::new();
        for bar in self.scene.bars.iter().filter(|b| !b.thin && !b.alt && !b.dashed && !self.muted(b)) {
            let Some(rect) = geometry::bar_rect(bar, rows, axis) else { continue };
            for line in self.label_lines(bar, rect, axis).0 {
                let w = match line.ink {
                    Ink::Name { link } => text_w(&line.text, TEXT_BAR, SANS) + if link { 13.0 } else { 0.0 },
                    _ => mono_w(line.text.chars().count(), TEXT_SMALL),
                };
                boxes.push(Rectangle { x: line.at, y: rect.y + 3.0, width: LINE_H, height: (w + 4.0).min(rect.height - 3.0) });
            }
        }
        boxes
    }

    /// The pixel box of a group: its members' bars across the lanes they stand in, a little outside them.
    fn group_rect(&self, group: &Group, rows: &[LaneBox], axis: &Axis) -> Option<Rectangle> {
        let rects: Vec<Rectangle> = self
            .scene
            .bars
            .iter()
            .filter(|b| !b.alt && !b.shoulder && matches!(b.key, BarKey::Part(id) if group.members.contains(&id)))
            .filter_map(|b| geometry::bar_rect(b, rows, axis))
            .collect();
        let first = *rects.first()?;
        let (x0, y0, x1, y1) = rects.iter().fold((first.x, first.y, first.x + first.width, first.y + first.height), |a, r| {
            (a.0.min(r.x), a.1.min(r.y), a.2.max(r.x + r.width), a.3.max(r.y + r.height))
        });
        let x0 = (x0 - 3.0).max(LABEL_W);
        Some(Rectangle { x: x0, y: y0 - 3.0, width: (x1 + 3.0 - x0).max(1.0), height: y1 - y0 + 6.0 })
    }

    /// Whether the cursor is on a member of `group`.
    fn group_hovered(&self, group: &Group, state: &Interaction) -> bool {
        matches!(state.over, Some(Over::Bar(hit)) if group.members.contains(&hit.key.part()))
    }

    /// The assembly instances: a soft rounded band behind the members' bars (the `label` pass draws its name tag on top, centred on
    /// the band's top edge). The band is accent at a low alpha, stronger while the instance is selected or hovered.
    fn draw_groups(&self, f: &mut Pen, t: &Tokens, rows: &[LaneBox], axis: &Axis, state: &Interaction, label: bool) {
        for group in &self.scene.groups {
            let Some(rect) = self.group_rect(group, rows, axis) else { continue };
            let selected = group.members.iter().any(|m| self.parts.contains(m));
            let hot = selected || self.group_hovered(group, state);
            let dropped = self.scene.dropped_from.is_some_and(|from| group.start >= from - 1e-6);
            if !label {
                let band = Rectangle { x: rect.x + 0.5, y: rect.y + 0.5, width: (rect.width - 1.0).max(1.0), height: rect.height - 1.0 };
                let edge = if selected {
                    t.accent
                } else if hot {
                    t.accent.scale_alpha(0.6)
                } else {
                    t.accent.scale_alpha(0.3)
                };
                f.rounded(
                    band,
                    4.0,
                    faded(t.accent.scale_alpha(if hot { 0.12 } else { 0.06 }), dropped),
                    Stroke::default().with_color(faded(edge, dropped)).with_width(1.0),
                );
            } else {
                // The tag is set across the band from its left edge; a band narrower than its text goes without (hovering names it).
                let text = group.label();
                let w = mono_w(text.chars().count(), TEXT_SMALL) + 10.0;
                if w > rect.height - 8.0 {
                    continue;
                }
                let tag = Rectangle { x: rect.x - 6.0, y: rect.y + 6.0, width: 12.0, height: w };
                let ink = if hot { t.accent } else { t.ink_muted };
                f.fill_rectangle(tag.position(), tag.size(), t.bg_200);
                put(f, &text, Point::new(rect.x, tag.y + 5.0), faded(ink, dropped), TEXT_SMALL, MONO, Alignment::Left, alignment::Vertical::Center);
            }
        }
    }

    /// The bracket that ties a pod's parts in one lane together: a thin line beside their bars (on the lane's left) with a tick
    /// at each end, `accent` while the pod is selected.
    fn draw_pod_lines(&self, f: &mut Pen, t: &Tokens, rows: &[LaneBox], pods: &PodLayout) {
        for (s, _) in &pods.pods {
            let Some(lane) = rows.iter().find(|l| l.lane.system == s.system) else { continue };
            let row_y = lane.row(s.row).0;
            let color = faded(if self.parts.contains(&s.id) { t.accent } else { t.ink_muted }, s.dropped);
            let y = (row_y - 2.0).floor() + 0.5;
            let stroke = Stroke::default().with_color(color).with_width(1.0);
            f.line(Point::new(s.x0.max(LABEL_W), y), Point::new(s.x1, y), stroke);
            for x in [s.x0, s.x1] {
                if x >= LABEL_W {
                    vline(f, x - 0.5, y, row_y + 2.0, stroke);
                }
            }
        }
    }

    /// The chip of each pod bracket (the link glyph; hovering it says `Pod ×2`), where [`pods::layout`] put it: beside the
    /// bracket's ends, or along it, or in another row of the lane; never left out.
    fn draw_pod_labels(&self, f: &mut Pen, t: &Tokens, rows: &[LaneBox], pods: &PodLayout) {
        for (s, tag) in &pods.pods {
            let Some(lane) = rows.iter().find(|l| l.lane.system == s.system) else { continue };
            let (row_y, row_h) = lane.row(tag.row);
            let mid = row_y + row_h / 2.0;
            let ink = faded(if self.parts.contains(&s.id) { t.accent } else { t.ink_muted }, s.dropped);
            let rect = Rectangle { x: tag.x, y: mid - pods::TAG_H / 2.0, width: tag.w, height: pods::TAG_H };
            f.fill_rectangle(rect.position(), rect.size(), t.bg_200);
            outline(f, rect, Stroke::default().with_color(faded(t.line_200, s.dropped)).with_width(1.0));
            link(f, Point::new(tag.x + tag.w / 2.0 - 3.0, mid - 4.5), ink);
        }
    }

    /// The legend: a swatch and the full name of each system, wrapped to the panel's breadth, in the strip above the nose.
    fn draw_legend(&self, f: &mut Pen, t: &Tokens, across: f32, state: &Interaction) {
        for (system, r) in Self::legend_boxes(across) {
            let on = self.filter.shows(system);
            let hover = state.over == Some(Over::Legend(system));
            if hover {
                f.screen().fill_rectangle(r.position(), r.size(), t.bg_300);
            }
            let (fill, edge) = lane_colors(t, system);
            let (x, y) = (r.x + 3.0, r.y + NAME_H / 2.0);
            let swatch = Rectangle { x, y: y - 4.0, width: 8.0, height: 8.0 };
            if on {
                f.screen().fill_rectangle(swatch.position(), swatch.size(), fill);
                f.screen().stroke_rectangle(Point::new(x + 0.5, y - 3.5), Size::new(7.0, 7.0), Stroke::default().with_color(edge).with_width(1.0));
            } else {
                let grey = t.ink_faint.scale_alpha(0.7);
                f.screen().stroke_rectangle(Point::new(x + 0.5, y - 3.5), Size::new(7.0, 7.0), Stroke::default().with_color(grey).with_width(1.0));
            }
            let ink = match (on, hover) {
                (false, _) => t.ink_faint.scale_alpha(0.7),
                (true, true) => t.ink,
                (true, false) => t.ink_muted,
            };
            put(f, lane_name(system), Point::new(y, x + 12.0), ink, TEXT_SMALL, SANS, Alignment::Left, alignment::Vertical::Center);
        }
    }

    /// The thin lines from each bar (at the right of its track) to its name: level across the tracks, then slanting in the gutter to
    /// where the name was set. Drawn under the bars, in the bar's system colour.
    fn draw_leaders(&self, f: &mut Pen, t: &Tokens, names: &Names, state: &Interaction) {
        let hot = Self::hot_key(state);
        let gut = names.col - GUTTER;
        for n in &names.entries {
            let Some(from) = n.from else { continue };
            let (color, strong) = match n.kind {
                NameKind::Bar(key) => {
                    let Some(bar) = self.scene.bar(key) else { continue };
                    let on = hot == Some(key) || (self.parts.contains(&bar.part()) && !bar.alt);
                    (faded(mark_color(t, bar.system), bar.dropped), on)
                }
                NameKind::Group(_) => (t.accent, false),
                NameKind::Joint(i) => (t.sys_recovery, state.over == Some(Over::Joint(i))),
                NameKind::Cg => (t.cg, true),
                NameKind::Cp => (t.cp, true),
                NameKind::Margin => continue,
            };
            let color = if strong { color } else { color.scale_alpha(0.5) };
            let stroke = Stroke::default().with_color(color).with_width(1.0);
            let end = Point::new(n.at.floor() + 0.5, names.col + 1.0);
            let a = n.anchor.floor() + 0.5;
            if (a - end.x).abs() < 1.0 {
                f.line(Point::new(a, from), Point::new(a, end.y), stroke);
            } else {
                f.stroke_lines(&[Point::new(a, from), Point::new(a, gut), end], stroke);
            }
        }
    }

    /// The name column: a dot in the system colour and the part's full name (with its key dimension where there is room), an
    /// assembly's name, and the CG, CP and margin readouts. The hovered line is lit, the selected one in the accent.
    fn draw_names(&self, f: &mut Pen, t: &Tokens, names: &Names, state: &Interaction) {
        let hot = Self::hot_key(state);
        let avail = (names.end - names.col - 11.0).max(10.0);
        let at = |n: &Name| Point::new(n.at, names.col + 11.0);
        for n in &names.entries {
            let dot = |f: &mut Pen, color: Color| {
                f.screen().fill(&Path::circle(swap(Point::new(n.at, names.col + 4.0)), 2.5), color);
            };
            match n.kind {
                NameKind::Bar(key) => {
                    let Some(bar) = self.scene.bar(key) else { continue };
                    let selected = self.parts.contains(&bar.part());
                    if hot == Some(key) {
                        let r = names.rect(n);
                        f.fill_rectangle(Point::new(r.x, r.y), r.size(), t.bg_300);
                    }
                    dot(f, faded(mark_color(t, bar.system), bar.dropped));
                    let ink = faded(if selected { t.accent } else { t.ink }, bar.dropped);
                    let text = clipped(&bar.name, avail, TEXT_BAR, SANS);
                    put(f, &text, at(n), ink, TEXT_BAR, SANS, Alignment::Left, alignment::Vertical::Center);
                    let used = text_w(&text, TEXT_BAR, SANS);
                    if text == bar.name && !bar.dim.is_empty() && used + 8.0 + text_w(&bar.dim, TEXT_SMALL, MONO) <= avail {
                        put(
                            f,
                            &bar.dim,
                            Point::new(n.at, names.col + 11.0 + used + 8.0),
                            faded(t.ink_faint, bar.dropped),
                            TEXT_SMALL,
                            MONO,
                            Alignment::Left,
                            alignment::Vertical::Center,
                        );
                    }
                }
                NameKind::Group(i) => {
                    let Some(group) = self.scene.groups.get(i) else { continue };
                    let selected = group.members.iter().any(|m| self.parts.contains(m));
                    let ink = if selected || group.members.iter().any(|m| hot.is_some_and(|k| k.part() == *m)) { t.accent } else { t.ink_muted };
                    link(f, Point::new(n.at - 3.0, names.col), ink);
                    let text = clipped(&group.label(), avail - 2.0, TEXT_BAR, SANS);
                    put(f, &text, Point::new(n.at, names.col + 13.0), ink, TEXT_BAR, SANS, Alignment::Left, alignment::Vertical::Center);
                }
                NameKind::Joint(i) => {
                    let Some(joint) = self.scene.joints.get(i) else { continue };
                    let lit = state.over == Some(Over::Joint(i));
                    if lit {
                        let r = names.rect(n);
                        f.fill_rectangle(Point::new(r.x, r.y), r.size(), t.bg_300);
                    }
                    let ink = if lit || self.parts.contains(&joint.select) { t.ink } else { t.ink_muted };
                    recovery_glyph_at(f, Point::new(n.at, names.col + 4.0), t.sys_recovery);
                    let room = avail - 2.0;
                    // The longest wording that fits whole: `Separates · apogee (Drogue)`, `apogee · Drogue`, `apogee`.
                    let full = [&joint.label, &joint.short].into_iter().find(|w| text_w(w, TEXT_BAR, SANS) <= room).unwrap_or(&joint.tiny);
                    let text = clipped(full, room, TEXT_BAR, SANS);
                    put(f, &text, Point::new(n.at, names.col + 13.0), ink, TEXT_BAR, SANS, Alignment::Left, alignment::Vertical::Center);
                }
                NameKind::Cg | NameKind::Cp | NameKind::Margin => {
                    let Some(m) = self.scene.marks else { continue };
                    let (color, text) = match n.kind {
                        NameKind::Cg => (t.cg, format!("CG {}", ui::bare(m.cg, Quantity::Length, self.units))),
                        NameKind::Cp => (t.cp, format!("CP {}", ui::bare(m.cp, Quantity::Length, self.units))),
                        _ => (self.margin_color(t, m.margin), format!("{:.2} cal", m.margin)),
                    };
                    if n.kind != NameKind::Margin {
                        f.screen().fill_rectangle(swap(Point::new(n.at - 1.5, names.col + 2.0)), Size::new(3.0, 5.0), color);
                    }
                    put(f, &text, at(n), color, TEXT_SMALL, MONO, Alignment::Left, alignment::Vertical::Center);
                }
            }
        }
    }

    /// The radial group a free part `part` dragged to `p` would rejoin: the bar of another radial part of the same family under
    /// the cursor (the dragged bar itself follows the cursor, so it is skipped).
    fn rejoin_target(&self, axis: &Axis, rows: &[LaneBox], p: Point, part: PartId) -> Option<PartId> {
        self.scene.bars.iter().filter(|b| !b.alt).find_map(|b| {
            let BarKey::Part(group) = b.key else { return None };
            let candidate = group != part && b.class == Some(PartClass::Radial) && self.rocket.can_rejoin(part, group);
            (candidate && geometry::bar_rect(b, rows, axis)?.contains(p)).then_some(group)
        })
    }

    /// The accent tags of a part being moved, hung above its fore end: where it is from the tip, and from the nearest face of
    /// what it sits in.
    fn draw_move_tag(&self, f: &mut Pen, t: &Tokens, bar: &Bar, x: f32, across: f32) {
        let text = self.move_tag_text(bar);
        let tip = self.rail_tip(bar);
        let mut lines: Vec<TagLine> = tip.iter().flat_map(|(tip, _)| tip_lines(t, tip)).collect();
        lines.extend(text.split(" · ").map(|s| (s, t.accent_ink, t.accent, None)));
        hang_tags(f, across, x, &lines);
    }

    /// The rail-button guidance for `bar` when it is a rail button of the core: the tip for where it is now and the stations to
    /// aim at, which the lanes mark while it moves.
    fn rail_tip(&self, bar: &Bar) -> Option<(Tip, Vec<f64>)> {
        let id = bar.part();
        if bar.pod.is_some() || !matches!(self.rocket.radial(id)?.kind, RadialKind::RailButton { .. }) {
            return None;
        }
        let site = Site::of(self.rocket, self.scene.marks.map(|m| m.cg), Some(id))?;
        Some((Tip::new(&site, (bar.start + bar.end) / 2.0, self.units), site.aims()))
    }

    /// Faint dotted lines through every lane at the stations to aim for, while a rail button is placed or moved.
    fn draw_rail_aims(&self, f: &mut Pen, t: &Tokens, axis: &Axis, foot: f32, aims: &[f64]) {
        for &aim in aims {
            vline(f, axis.px(aim), RULER_H, foot, dotted(t.ok.scale_alpha(0.55)));
        }
    }

    fn move_tag_text(&self, bar: &Bar) -> String {
        let len = |m: f64| ui::bare(m, Quantity::Length, self.units);
        let mut text = format!("{} from tip", len(bar.start));
        if let Some((fore, aft)) = bar.container {
            let (to_fore, to_aft) = (bar.start - fore, aft - bar.end);
            if bar.fin {
                text = format!("{text} · {} from aft", len(to_aft));
            } else if to_fore <= to_aft {
                text = format!("{text} · {} from {} front", len(to_fore), bar.container_word);
            } else {
                text = format!("{text} · {} from {} aft", len(to_aft), bar.container_word);
            }
        }
        text
    }

    /// Where the carried part's ghost is drawn: in its own lane's first sub-row, at the landing station (or under the cursor),
    /// at least two lines of text long (a ring is 6 mm).
    fn ghost_rect(&self, carry: &Carry, axis: &Axis, rows: &[LaneBox], state: &Interaction) -> Option<Rectangle> {
        let lane = rows.iter().find(|l| l.lane.system == carry.system)?;
        let start = match (carry.landing, state.cursor) {
            (Some(s), _) => s,
            (None, Some(p)) => axis.station(p.x) - carry.extent / 2.0,
            (None, None) => return None,
        };
        let (y, h) = lane.row(0);
        let (x0, x1) = axis.span(start, start + carry.extent);
        let x1 = x1.max(x0 + 2.0 * LINE_H + 2.0);
        Some(Rectangle { x: x0, y, width: x1 - x0, height: h })
    }

    /// The dashed accent ghost of a carried part in its own lane, with its station tag above it.
    fn draw_ghost(&self, f: &mut Pen, t: &Tokens, carry: &Carry, axis: &Axis, rows: &[LaneBox], state: &Interaction) {
        let Some(rect) = self.ghost_rect(carry, axis, rows, state) else { return };
        f.fill_rectangle(rect.position(), rect.size(), t.bg_200);
        f.fill_rectangle(rect.position(), rect.size(), t.accent_soft);
        outline(f, rect, dashed(t.accent));
        // A ghost that starts before the plot (a negative station) keeps its name and its tag clear of the lane-name header.
        let x = rect.x.max(LABEL_W);
        let (names, _) = wrap(&format!("+ {}", carry.name), (rect.height - 8.0).max(1.0), TEXT_BAR, SANS);
        f.with_clip(rect, |f| {
            for (k, line) in names.iter().enumerate() {
                let mid = x + 2.0 + k as f32 * LINE_H + LINE_H / 2.0;
                put(f, line, Point::new(mid, rect.y + 4.0), t.ink, TEXT_BAR, SANS, Alignment::Left, alignment::Vertical::Center);
            }
        });
        let busy = carry.landing.is_some();
        let text = self.ghost_tag_text(carry, axis, rect);
        let station = (text.as_str(), if busy { t.accent_ink } else { t.ink_faint }, if busy { t.accent } else { t.bg_300 }, None);
        let mut lines: Vec<TagLine> = carry.rail.iter().flat_map(|tip| tip_lines(t, tip)).collect();
        lines.push(station);
        hang_tags(f, rect.y, x, &lines);
    }

    /// The ghost's station tag: its station and, where the landing is known, the margin it would give.
    fn ghost_tag_text(&self, carry: &Carry, axis: &Axis, rect: Rectangle) -> String {
        let start = carry.landing.unwrap_or_else(|| axis.station(rect.x));
        let station = ui::bare(start, Quantity::Length, self.units);
        match carry.margin {
            Some(margin) => format!("{station} · {margin:.2} cal"),
            None => station,
        }
    }
}

/// One line of a stack of tags: its text, ink, fill and optional edge.
type TagLine<'a> = (&'a str, Color, Color, Option<Color>);

/// The three short lines of the rail-button guidance (where it is, what to do, the aim), edged in `ok` for a good placement and
/// `warn` otherwise: short enough for the narrow lanes pane.
fn tip_lines<'a>(t: &Tokens, tip: &'a Tip) -> [TagLine<'a>; 3] {
    let edge = Some(if tip.good { t.ok } else { t.warn });
    [(&tip.place, t.ink, t.bg_200, edge), (&tip.say, if tip.good { t.ok } else { t.warn }, t.bg_200, edge), (&tip.detail, t.ink_muted, t.bg_200, edge)]
}

/// Tags stacked above `along` (the pixel row of a bar's fore end), left edge at `across`: a live readout beside what is being
/// dragged. Kept below the lane-name header.
fn hang_tags(f: &mut Pen, across: f32, along: f32, lines: &[TagLine]) {
    let n = lines.len();
    for (i, (text, fg, bg, edge)) in lines.iter().enumerate() {
        let y = (along - 11.0 - 16.0 * (n - 1 - i) as f32).max(LABEL_W + 9.0 + 16.0 * i as f32);
        tag(f.screen(), across, y, text, *fg, *bg, *edge, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::lanes::scene::Inputs;
    use bowshock_motors::MotorDb;
    use bowshock_sim::from_model::Phase;

    fn lanes(rocket: &Rocket, filter: Filter) -> Lanes<'_> {
        let db = MotorDb::bundled();
        let stages = rocket.stages();
        let scene = Scene::build(&Inputs { rocket, stages: &stages, phase: Phase::Full, motors: &db, units: UnitSystem::MM_G_S, compare: false });
        Lanes {
            scene,
            rocket,
            framing: Framing::default(),
            units: UnitSystem::MM_G_S,
            selection: Selection::None,
            parts: Vec::new(),
            flash: None,
            show: (true, true),
            carry: None,
            pinned: false,
            filter,
            collapsed: false,
            lane_h: geometry::TRACK_H,
            drive_modifiers: keyboard::Modifiers::empty(),
        }
    }

    fn labelled(l: &Lanes, size: Size) -> Vec<(BarKey, f32)> {
        let axis = l.axis(size.width);
        let pods = l.pod_layout(&axis, size.width);
        let rows = l.rows(&pods, size.height);
        l.names(&axis, &rows, size).entries.iter().filter_map(|n| if let NameKind::Bar(k) = n.kind { Some((k, n.at)) } else { None }).collect()
    }

    fn example() -> Rocket {
        Rocket::from_bytes(include_bytes!("../../../assets/examples/hpr_l1_cert.bowshock")).expect("the example loads")
    }

    #[test]
    fn hidden_systems_lose_their_labels_and_the_rest_close_up() {
        let rocket = example();
        let size = Size::new(700.0, 250.0);
        let all = labelled(&lanes(&rocket, Filter::default()), size);
        let mut filter = Filter::default();
        filter.toggle(System::Recovery);
        let some = lanes(&rocket, filter);
        let shown = labelled(&some, size);
        assert!(shown.len() < all.len());
        for (key, _) in &shown {
            assert_ne!(some.scene.bar(*key).unwrap().system, System::Recovery);
        }
        for (key, _) in &all {
            let hidden = some.scene.bar(*key).unwrap().system == System::Recovery;
            assert_eq!(shown.iter().any(|(k, _)| k == key), !hidden);
        }
    }

    #[test]
    fn a_selected_part_of_a_hidden_system_keeps_its_label() {
        let rocket = example();
        let size = Size::new(700.0, 250.0);
        let mut filter = Filter::default();
        filter.solo(System::Propulsion);
        let mut l = lanes(&rocket, filter);
        let chute = l.scene.bars.iter().find(|b| b.system == System::Recovery && !b.alt && !b.shoulder).unwrap().part();
        assert!(!labelled(&l, size).iter().any(|(k, _)| k.part() == chute));
        l.parts = vec![chute];
        assert!(labelled(&l, size).iter().any(|(k, _)| k.part() == chute));
    }

    #[test]
    fn legend_entries_have_hit_boxes() {
        let boxes = Lanes::legend_boxes(200.0);
        assert_eq!(boxes.len(), 5);
        let (system, r) = boxes[1];
        assert_eq!(Lanes::legend_at(swap(Point::new(r.x + 4.0, r.y + 4.0)), 200.0), Some(system));
    }

    #[test]
    fn a_double_click_on_a_legend_entry_shows_only_that_system() {
        let rocket = example();
        let size = Size::new(700.0, 250.0);
        let mut filter = Filter::default();
        let l = lanes(&rocket, filter);
        let (axis, pods) = (l.axis(size.width), l.pod_layout(&l.axis(size.width), size.width));
        let rows = l.rows(&pods, size.height);
        let (system, r) = Lanes::legend_boxes(size.height)[3];
        let at = swap(Point::new(r.x + 4.0, r.y + 4.0));
        let mut state = Interaction::default();
        let click = |state: &mut Interaction| match l.press(state, &axis, &rows, &pods, at, size).and_then(|a| a.into_inner().0) {
            Some(Message::Legend(s, solo)) => (s, solo),
            other => panic!("expected a legend click, got {other:?}"),
        };
        // The first click hides it, the second (soon after) solos it: only that system shows.
        let first = click(&mut state);
        assert_eq!(first, (system, false));
        filter.toggle(system);
        let second = click(&mut state);
        assert_eq!(second, (system, true));
        filter.solo(system);
        assert!(ALL.iter().all(|&s| filter.shows(s) == (s == system)));
        // A third click starts over: a single click again.
        assert_eq!(click(&mut state), (system, false));
    }
}
