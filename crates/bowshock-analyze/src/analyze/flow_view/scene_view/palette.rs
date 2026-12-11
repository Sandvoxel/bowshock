//! The palette beside the 3D picture: what the sheets and walls show, the colour ranges and the view; and the station strip of the cross-flow sheet.

use super::super::common::stroke;
use super::super::scene3::{Extent, Scalar3, WallScalar};
use super::super::screen::toggle;
use super::super::Msg;
use super::{Preset, SceneMsg, SceneState};
use bowshock_ui::theme;
use bowshock_ui::tokens::{CONTROL_H, SPACE_1, SPACE_2};
use bowshock_ui::ui;
use bowshock_ui::widgets::button::{button as push, Weight};
use bowshock_ui::widgets::segmented::segmented_fill;
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, Path};
use iced::widget::Space;
use iced::{mouse, Element, Fill, Length, Point, Rectangle, Renderer, Size, Theme, Widget};

/// Width of the palette beside the picture.
const PALETTE_W: f32 = 236.0;

impl SceneState {
    /// The palette beside the picture: the mode switch (`mode`, when there is one), what the sheets are coloured by, the sheets, the
    /// walls, the colour ranges and bars, the view.
    pub fn palette<'a>(&'a self, mode: Option<Element<'a, Msg>>) -> Element<'a, Msg> {
        let Some(p) = &self.prepared else { return Space::new().boxed() };
        let f = &*p.field;
        let switch = |label: &'static str, on: bool, msg: SceneMsg, tip: &'static str| -> Element<'a, Msg> { toggle(label, on, Msg::Scene(msg), tip, true) };
        let step = |label: &'static str, msg: SceneMsg, tip: &'static str| -> Element<'a, Msg> {
            push(label, Weight::Secondary).small().on_press(Msg::Scene(msg)).tooltip(tip).into()
        };
        let plain = |label: &'static str, msg: SceneMsg, tip: &'static str| -> Element<'a, Msg> {
            push(label, Weight::Secondary).small().width(Fill).on_press(Msg::Scene(msg)).tooltip(tip).into()
        };
        let sheet_scalars: Vec<(Scalar3, &str)> =
            Scalar3::ALL.iter().copied().filter(|s| *s != Scalar3::Eddy || !f.eddy_ratio.is_empty()).map(|s| (s, s.name())).collect();
        let wall_scalars: Vec<(WallScalar, &str)> = WallScalar::ALL.iter().copied().map(|s| (s, s.name())).collect();
        let theta = f.theta_of_layer(self.meridian_layer()).to_degrees();
        let buttons = |items: Vec<Element<'a, Msg>>| iced::widget::Row::with_children(items).spacing(SPACE_1).align_y(iced::Center);
        let group = |title: &'static str, items: Vec<Element<'a, Msg>>| {
            let mut all = vec![ui::label(title)];
            all.extend(items);
            iced::widget::Column::with_children(all).spacing(SPACE_1)
        };

        let mut meridian = vec![plain("Pitch plane", SceneMsg::MeridianAt(false), "The plane through the axis on the lee side")];
        if !f.fin_theta.is_empty() {
            meridian.push(plain("Fin plane", SceneMsg::MeridianAt(true), "The plane through a fin"));
        }
        let sheets = group(
            "SHEETS",
            vec![
                segmented_fill(&sheet_scalars, self.scalar, |s| Msg::Scene(SceneMsg::Scalar(s))),
                buttons(vec![
                    switch("Meridian", self.meridian, SceneMsg::Meridian, "The whole plane through the axis"),
                    step("◀", SceneMsg::MeridianStep(-1), "Turn the plane one cell layer round the axis"),
                    iced::widget::text(format!("{theta:.0}°")).font(theme::MONO).size(12).style(theme::ink).boxed(),
                    step("▶", SceneMsg::MeridianStep(1), "Turn the plane one cell layer round the axis"),
                ])
                .boxed(),
                buttons(meridian).boxed(),
                buttons(vec![
                    switch("Cross-flow", self.cross, SceneMsg::Cross, "The cut across the rocket at a station"),
                    step("◀", SceneMsg::StationStep(-1), "One cell layer towards the nose"),
                    step("▶", SceneMsg::StationStep(1), "One cell layer towards the tail"),
                ])
                .boxed(),
                canvas::Canvas::new(Station { stations: &p.stations, window: p.window_of(self.extent).x, at: self.cross_station(), on: self.cross })
                    .width(Fill)
                    .height(CONTROL_H)
                    .boxed(),
                buttons(vec![
                    toggle(
                        "Tile sheets",
                        self.tile_sheets,
                        Msg::Scene(SceneMsg::TileSheets),
                        "The meridian layer in every copy of the solved domain, not as the plane",
                        false,
                    ),
                    segmented_fill(&Extent::ALL.map(|e| (e, e.name())), self.extent, |e| Msg::Scene(SceneMsg::Extent(e))),
                ])
                .boxed(),
            ],
        );
        let walls = group(
            "WALLS",
            vec![
                buttons(vec![
                    switch("Show", self.walls, SceneMsg::Walls, "The vehicle's surface"),
                    switch("Whole rocket", self.tile_walls, SceneMsg::TileWalls, "The surface in every copy of the solved domain, not the solved part only"),
                ])
                .boxed(),
                segmented_fill(&wall_scalars, self.wall_scalar, |s| Msg::Scene(SceneMsg::WallScalar(s))),
            ],
        );
        let range = group(
            "COLOUR RANGE",
            vec![buttons(vec![
                switch("Fit to screen", self.is_fitted(), SceneMsg::FitRange, "Colour ranges from what is on screen (robust percentiles)"),
                plain("Default", SceneMsg::ResetRange, "The colour ranges of the whole picture"),
            ])
            .boxed()],
        );
        let mut view_buttons: Vec<Element<'a, Msg>> = Preset::ALL.map(|v| plain(v.name(), SceneMsg::View(v), "Look from this direction")).into();
        view_buttons.push(plain("Fit", SceneMsg::Fit, "Frame the rocket again (F)"));
        let view = group("VIEW", vec![buttons(view_buttons).boxed()]);
        let mut all: Vec<Element<'a, Msg>> = Vec::new();
        all.extend(mode);
        all.extend([sheets.boxed(), walls.boxed(), range.boxed(), view.boxed()]);
        iced::widget::scrollable(iced::widget::Column::with_children(all).spacing(SPACE_2).padding(iced::Padding { right: SPACE_2, ..iced::Padding::ZERO }))
            .width(Length::Fixed(PALETTE_W))
            .height(Fill)
            .boxed()
    }
}

/// The strip that sets the station of the cross-flow sheet: the axis of the grid from the window's start to its end; a click or a drag
/// along it puts the sheet at the nearest station.
pub(super) struct Station<'a> {
    pub(super) stations: &'a [f32],
    pub(super) window: (f32, f32),
    pub(super) at: usize,
    pub(super) on: bool,
}

impl Station<'_> {
    pub(super) fn x_of(&self, bounds: Size, x: f32) -> f32 {
        let (lo, hi) = self.window;
        6.0 + ((x - lo) / (hi - lo)).clamp(0.0, 1.0) * (bounds.width - 12.0)
    }

    pub(super) fn nearest(&self, bounds: Size, px: f32) -> usize {
        let (lo, hi) = self.window;
        let x = lo + ((px - 6.0) / (bounds.width - 12.0)).clamp(0.0, 1.0) * (hi - lo);
        (0..self.stations.len()).min_by(|&a, &b| (self.stations[a] - x).abs().total_cmp(&(self.stations[b] - x).abs())).unwrap_or(0)
    }
}

/// Whether the mouse is dragging the strip.
#[derive(Default)]
pub(super) struct Dragging(bool);

impl canvas::Program<Msg> for Station<'_> {
    type State = Dragging;

    fn update(&self, st: &mut Dragging, event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<Msg>> {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let p = cursor.position_in(bounds)?;
                st.0 = true;
                Some(Action::publish(Msg::Scene(SceneMsg::Station(self.nearest(bounds.size(), p.x)))).and_capture())
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if st.0 => {
                let p = cursor.position_in(bounds).or_else(|| cursor.position().map(|c| Point::new(c.x - bounds.x, c.y - bounds.y)))?;
                Some(Action::publish(Msg::Scene(SceneMsg::Station(self.nearest(bounds.size(), p.x)))).and_capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => std::mem::take(&mut st.0).then(Action::capture),
            _ => None,
        }
    }

    fn mouse_interaction(&self, _: &Dragging, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if cursor.is_over(bounds) {
            mouse::Interaction::ResizingHorizontally
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(&self, _: &Dragging, renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let t = theme::tokens(theme);
        let mut f = Frame::new(renderer, bounds.size());
        let mid = bounds.height / 2.0;
        f.stroke(&Path::line(Point::new(6.0, mid), Point::new(bounds.width - 6.0, mid)), stroke(t.line_200, 1.0));
        // the grid's stations as small ticks (every few of them when they are dense)
        let every = (self.stations.len() / 40).max(1);
        for &x in self.stations.iter().step_by(every) {
            let px = self.x_of(bounds.size(), x);
            if px > 6.0 && px < bounds.width - 6.0 {
                f.stroke(&Path::line(Point::new(px, mid - 2.0), Point::new(px, mid + 2.0)), stroke(t.line_200, 1.0));
            }
        }
        // the nose tip
        let tip = self.x_of(bounds.size(), 0.0);
        f.stroke(&Path::line(Point::new(tip, mid - 6.0), Point::new(tip, mid + 6.0)), stroke(t.ink_muted, 1.0));
        let x = self.x_of(bounds.size(), self.stations.get(self.at).copied().unwrap_or(0.0));
        let color = if self.on { t.accent } else { t.ink_muted };
        f.stroke(&Path::line(Point::new(x, 3.0), Point::new(x, bounds.height - 3.0)), stroke(color, 2.0));
        vec![f.into_geometry()]
    }
}
