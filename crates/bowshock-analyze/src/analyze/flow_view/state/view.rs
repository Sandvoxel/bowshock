//! The viewer's element: the controls, the GPU picture with its canvas overlay, and the wall Cp under it.

use super::super::bar::{Bar, BAR_W};
use super::super::map::Scalar;
use super::super::overlay::{Overlay, WALL_H};
use super::super::prepared::Prepared;
use super::super::screen::toggle;
use super::super::{gpu, scene_view, Mode, Msg};
use super::State;
use bowshock_app_core::Ctx;
use bowshock_ui::theme;
use bowshock_ui::tokens::{CONTROL_H, SPACE_1, SPACE_2};
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::button::{button as push, Weight};
use bowshock_ui::widgets::segmented::{segmented, segmented_fill};
use iced::widget::{canvas, column, container, row, stack, text, Space};
use iced::{Color, Element, Fill, Length, Theme, Widget};
use std::sync::Arc;

impl State {
    /// The Side view / 3D switch, for a field with cells round the axis.
    fn mode_controls<'a>(&'a self) -> Vec<Element<'a, Msg>> {
        let mut items: Vec<Element<'a, Msg>> = Vec::new();
        if self.is_3d() {
            items.push(segmented(&Mode::ALL.map(|m| (m, m.name())), self.mode(), Msg::Mode));
        }
        items
    }

    /// The viewer: a row of controls and the colour bar, the picture with the wall Cp under it. `caption` is drawn in the corner of
    /// the picture; `notice` replaces the picture with a line of text (nothing to show); `compact` leaves the wall plot out.
    pub fn viewer<'a>(&'a self, ctx: &'a Ctx, caption: String, notice: Option<String>, compact: bool) -> Element<'a, Msg> {
        let unit = Quantity::Length.unit_for(ctx.units);
        let frame = |t: &Theme| container::Style { border: theme::frame(theme::tokens(t).line_200), ..container::Style::default() };
        let mut controls = row(self.mode_controls()).spacing(SPACE_2).align_y(iced::Center);
        if self.mode() == Mode::Scene && notice.is_none() && self.scene.picture().is_some() {
            let picture: Element<'a, Msg> = scene_view::picture(&self.scene, ctx, caption, unit).unwrap_or_else(|| Space::new().boxed());
            let mode = self.is_3d().then(|| segmented_fill(&Mode::ALL.map(|m| (m, m.name())), self.mode(), Msg::Mode));
            let palette = self.scene.palette(mode);
            let body = row![palette, container(picture).width(Fill).height(Fill).style(frame)].spacing(SPACE_2).height(Fill);
            return container(body).padding([SPACE_1, 0.0]).height(Fill).boxed();
        }
        let scalars = segmented(&Scalar::ALL.map(|s| (s, s.name())), self.scalar, Msg::Scalar);
        let grid = toggle("Grid", self.grid, Msg::Grid, "Draw the cell edges", false);
        let fit: Element<'a, Msg> = push("Fit", Weight::Secondary).on_press(Msg::Fit).into();
        let fitted = self.fit.is_some_and(|(s, _)| s == self.scalar);
        let range = toggle(
            "Fit range",
            fitted,
            if fitted { Msg::ResetRange } else { Msg::FitRange },
            if fitted { "Back to the colour range of the whole picture" } else { "Colour range from what is on screen (robust percentiles)" },
            false,
        );
        controls = controls.push(scalars).push(grid).push(fit).push(range);
        let body: Element<'a, Msg> = match (&self.picture, notice) {
            (Some(picture), None) => {
                controls = controls.push(Space::new().width(Fill).boxed()).push(
                    canvas::Canvas::new(Bar { range: self.range(), scalar: self.scalar, dark: ctx.dark, unit, fitted })
                        .width(Length::Fixed(BAR_W))
                        .height(CONTROL_H)
                        .boxed(),
                );
                let wall = if compact { 0.0 } else { WALL_H };
                let tokens = ctx.tokens();
                let draw = |picture: &Arc<Prepared>, half: gpu::Half| gpu::Draw {
                    picture: picture.clone(),
                    scalar: self.scalar,
                    dark: ctx.dark,
                    grid: self.grid,
                    line: Color { a: 0.28, ..tokens.ink },
                    centre: self.camera.centre,
                    scale: self.camera.scale,
                    half,
                    range: self.range(),
                };
                // a lower half of its own is drawn by its own picture below the axis, the upper one above it; else one picture, mirrored
                let field: Element<'a, Msg> = match &self.lower {
                    Some(lower) => stack![
                        iced::widget::shader(draw(picture, gpu::Half::Upper)).width(Fill).height(Fill),
                        iced::widget::shader(draw(lower, gpu::Half::Lower)).width(Fill).height(Fill)
                    ]
                    .width(Fill)
                    .height(Fill)
                    .boxed(),
                    None => iced::widget::shader(draw(picture, gpu::Half::Both)).width(Fill).height(Fill).boxed(),
                };
                let under = column![field, Space::new().height(wall)];
                let overlay = Overlay { picture, lower: self.lower.as_deref(), camera: self.camera, wall, hover: self.hover.as_ref(), unit, caption };
                stack![under, canvas::Canvas::new(overlay).width(Fill).height(Fill)].width(Fill).height(Fill).boxed()
            }
            (_, notice) => container(text(notice.unwrap_or_else(|| "No picture yet".to_string())).size(13).style(theme::muted)).center(Fill).boxed(),
        };
        column![container(controls).padding([SPACE_1, 0.0]), container(body).width(Fill).height(Fill).style(frame)].spacing(SPACE_1).height(Fill).boxed()
    }
}
