//! Drawing the viewport: the toolbar, key hints and the stack of layers.

use std::f32::consts::FRAC_PI_2;
use std::fmt;

use bowshock_model::PartRef;
use iced::widget::{canvas, column, container, row, shader, stack, text, Space};
use iced::{alignment, mouse, Element, Fill, Widget};

use super::{assembly, cube, empty, internal, markers, pods, sheet, toolbar, GridStep, Message, Projection, View, CUBE_SIZE, CUBE_TOP};
use crate::build::BuildRef;
use crate::viewport::manipulate::{self, Overlay as Manipulator};
use crate::viewport::surface::Overlay as SurfaceOverlay;
use crate::viewport::toolbar::Glyph;
use bowshock_app_core::render::mesh::Cut;
use bowshock_app_core::render::scene::{self, InsideView, Nav};
use bowshock_app_core::Selection;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_4, TEXT_LABEL};
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::tip;

/// One press of the cutaway stepper turns the removed wedge by this much, radians.
const CUT_STEP: f32 = FRAC_PI_2 / 6.0;

/// The viewport's message for what the 3D scene reports of the camera being steered.
/// `hints` with a leading `+ copy` while a copy is in hand: the original stays, the copy lands where it is dropped.
fn copy_hint(ctx: BuildRef<'_>, mut hints: Vec<(&'static str, &'static str)>) -> Vec<(&'static str, &'static str)> {
    if ctx.drag.copy {
        hints.insert(0, ("", "+ copy"));
    }
    hints
}

fn from_nav(nav: Nav) -> Message {
    match nav {
        Nav::Resized(bounds) => Message::Resized(bounds),
        Nav::Fit(size) => Message::Fit(size),
        Nav::Orbit(delta) => Message::Orbit(delta),
        Nav::RollBy(delta) => Message::RollBy(delta),
        Nav::Pan(delta) => Message::Pan(delta),
        Nav::Zoom { factor, offset } => Message::Zoom { factor, offset },
    }
}

/// A grid step as the toolbar's select lists it: written in the length unit of the unit set, to the digits it needs
/// (`0.1 mm`, `1 mm`, `0.039 in`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct GridChoice(GridStep, bowshock_ui::units::UnitSystem);

impl fmt::Display for GridChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let unit = bowshock_ui::units::Quantity::Length.unit_for(self.1);
        let text = format!("{:.3}", unit.from_si(self.0 .0));
        write!(f, "{} {}", text.trim_end_matches('0').trim_end_matches('.'), unit.symbol)
    }
}

impl View {
    /// The key hints on show: what a direct edit asked for, else what the drag or selection in progress allows.
    pub fn hints(&self, ctx: BuildRef<'_>) -> Vec<(&'static str, &'static str)> {
        // A part held with no button down is put down by a click: that is all the hint says, whatever started the carry.
        if (ctx.settings.click_to_place || ctx.drag.click_held) && ctx.drag.in_hand() {
            let mut hints = vec![("", "Click to place · Esc to put back")];
            if ctx.drag.axial.as_ref().is_some_and(|d| d.surface.is_some()) || ctx.drag.radial.is_some() {
                hints.push(("X", "copies"));
            }
            return hints;
        }
        if !self.hint.is_empty() {
            return self.hint.clone();
        }
        if ctx.drag.axial.is_some() {
            // What releasing does is said once, by the tag at the cursor; the bar keeps the keys.
            copy_hint(ctx, vec![("X", "copies"), ("Esc", "cancel")])
        } else if ctx.drag.internal.is_some() {
            vec![("", "Release on a body part to put it inside · ⊘ where it does not fit"), ("Ctrl", "5 mm"), ("Esc", "cancel")]
        } else if let Some(drag) = &ctx.drag.radial {
            if drag.detached && drag.target.is_none() && ctx.drag.copy {
                vec![("", "+ copy · release to park it · move onto a tube to attach"), ("X", "copies"), ("Esc", "cancel")]
            } else if drag.detached && drag.target.is_none() {
                vec![("", "Release to park · move onto a tube to attach · back to the rocket to slide"), ("X", "copies"), ("Esc", "put back")]
            } else if drag.origin.is_some() {
                copy_hint(
                    ctx,
                    vec![
                        ("", "Slide or turn round the tube · pull away to detach"),
                        ("X", "copies"),
                        ("Alt", "free"),
                        ("Shift", "to an end"),
                        ("Esc", "cancel"),
                    ],
                )
            } else {
                vec![("", "Release on a tube"), ("X", "copies"), ("Alt", "free"), ("Shift", "to an end"), ("Esc", "cancel")]
            }
        } else if matches!(ctx.selection, Selection::Separation(_)) {
            vec![("", "Found from the motor mounts · set the timing in the inspector")]
        } else if self.inside == InsideView::Exploded {
            vec![("", "Exploded view is view-only"), ("Esc", "leave")]
        } else if self.stray && self.focus.is_none() && self.out_of_view() {
            // An edit pushed part of the rocket out of a view the user had set (so it was not refitted for them).
            vec![("", "Part of the rocket is out of view"), ("F", "fit")]
        } else {
            Vec::new()
        }
    }

    /// The view toolbar: projection, snap step, shell view, the side panes command, and the cutaway stepper when needed. Under it,
    /// while a part is focused, the focus tag with its way back.
    fn toolbar<'a>(&'a self, units: bowshock_ui::units::UnitSystem, sides_hidden: bool) -> Element<'a, Message> {
        let mut cells = toolbar::group(
            &[(Projection::ThreeD, Some(Glyph::Cube), "3D"), (Projection::Profile, Some(Glyph::Profile), "2D")],
            self.projection,
            Message::Projection,
        );
        cells.push(toolbar::rule());
        // The snap step: a magnet and the flat select, one cell.
        let choices: Vec<GridChoice> = GridStep::ALL.iter().map(|s| GridChoice(*s, units)).collect();
        let step = toolbar::flat_select(choices, GridChoice(GridStep(self.snap_step), units), |c| Message::Step(c.0));
        cells.push(
            row![container(toolbar::icon(Glyph::Magnet, false)).padding([0.0, SPACE_2]), container(step).width(68).id(iced::widget::Id::new("snap-step"))]
                .align_y(alignment::Vertical::Center)
                .boxed(),
        );
        cells.push(toolbar::rule());
        let shells = [InsideView::Solid, InsideView::Cutaway, InsideView::XRay, InsideView::Exploded];
        let inside = toolbar::flat_select(shells, self.inside, Message::InsideView);
        cells.push(tip::hover(container(inside).width(92).id(iced::widget::Id::new("shell-view")).boxed(), "Shell view · keys 1 to 4"));
        let side_panes: Element<'_, Message> =
            button(if sides_hidden { "Show panes" } else { "Hide panes" }, Weight::Secondary).small().on_press(Message::ToggleSidePanes).into();
        let mut controls = row![toolbar::frame(cells), side_panes].spacing(SPACE_2).align_y(alignment::Vertical::Center);
        if self.inside == InsideView::Cutaway {
            let (lo, hi) = Cut::SPAN_RANGE;
            let turned = |by: f32| Message::Cut(Cut { span: (self.cut.span + by).clamp(lo, hi), ..self.cut });
            let label = format!("Cut {:.0}°", self.cut.span.to_degrees());
            controls = controls.push(toolbar::frame(toolbar::stepper(label, (turned(-CUT_STEP), "Narrower cut"), (turned(CUT_STEP), "Wider cut"))));
        }
        let toolbar: Element<'a, Message> = controls.wrap().boxed();
        let Some(focus) = &self.focus else {
            return toolbar;
        };
        // The focus tag is plain accent mono text under the toolbar, with the way back beside it.
        let tag = text(focus.tag.clone()).font(MONO).size(TEXT_LABEL).style(theme::colored(|t| t.accent)).wrapping(text::Wrapping::None);
        let back = Element::from(button("Esc · back", Weight::Secondary).on_press(Message::ExitFocus));
        column![toolbar, row![container(tag).padding([SPACE_1, SPACE_2]), back].spacing(SPACE_2).align_y(alignment::Vertical::Center)].spacing(SPACE_2).boxed()
    }

    /// The viewport pane: sheet, model, the overlay of the interaction in progress, the markers, the ViewCube and the HUD.
    pub fn view<'a>(&'a self, ctx: BuildRef<'a>, sides_hidden: bool) -> Element<'a, Message> {
        let tokens = ctx.tokens();
        let rocket = ctx.core.doc.rocket();
        let camera = self.camera;
        let snap_step = self.snap_step;
        // While a part is dragged an assembly overlay owns the viewport; otherwise the manipulation overlay does (the exploded
        // view is view-only: the markers layer selects).
        let click = ctx.settings.click_to_place || ctx.drag.click_held;
        let (overlay, interaction): (Element<'a, Message>, mouse::Interaction) = if let Some(drag) = &ctx.drag.axial {
            (
                fill(assembly::Overlay {
                    rocket,
                    drag,
                    camera,
                    cursor: ctx.cursor,
                    snap_angle: ctx.drag.angle_snap,
                    snap_step,
                    units: ctx.settings.units,
                    instance: ctx.drag.instance.as_ref(),
                    copy: ctx.drag.copy,
                    click,
                }),
                mouse::Interaction::default(),
            )
        } else if let Some(drag) = &ctx.drag.radial {
            (
                fill(SurfaceOverlay {
                    rocket,
                    drag,
                    camera,
                    snap: ctx.drag.angle_snap,
                    snap_step,
                    cursor: ctx.cursor,
                    cg: ctx.shown().now.map(|b| b.cg),
                    units: ctx.settings.units,
                    click,
                    copy: ctx.drag.copy,
                }),
                mouse::Interaction::default(),
            )
        } else if let Some(drag) = ctx.drag.internal.as_ref().filter(|d| d.origin.is_none()) {
            (fill(internal::Overlay { rocket, drag, camera, snap_step, cursor: ctx.cursor, click }), mouse::Interaction::default())
        } else if self.inside == InsideView::Exploded {
            (Space::new().boxed(), mouse::Interaction::default())
        } else {
            let selected = ctx.selection.part();
            let also = ctx.selected_parts().into_iter().skip(1).collect();
            let instance = ctx.symmetry.instance.filter(|(id, _)| Some(*id) == selected).map_or(0, |(_, i)| i);
            (
                fill(Manipulator {
                    rocket,
                    camera,
                    selected,
                    also,
                    instance,
                    hover: self.hover,
                    cursor: ctx.cursor,
                    snap_step,
                    inside: self.inside,
                    profile: self.profile,
                    units: ctx.settings.units,
                    drive_modifiers: ctx.env.drive_modifiers,
                    pod: selected.and_then(|id| pods::PodView::of_part(rocket, id, &camera)),
                    balance: ctx.shown().now.map(|b| markers::BalanceMarks { cg: b.cg, cp: b.cp, staged: ctx.physics.stages().len() > 1 }),
                    hand: manipulate::Hand { click, lifted: ctx.drag.lifted },
                }),
                self.hover.interaction(),
            )
        };
        let reveal = ctx.selection.part().is_some_and(|id| matches!(rocket.kind_of(id), Some(PartRef::Internal(_))));
        let phase = ctx.physics.phase();
        let fade_from = dropped_from(ctx.physics.stages(), phase);
        let span = (!self.mesh.is_empty()).then_some((self.mesh.min.z, self.mesh.max.z));
        let sheet: Element<'_, Message> = fill(sheet::Sheet { camera, span, units: ctx.settings.units });
        let sheet = empty::over(sheet, ctx);
        let model: Element<'_, Nav> = shader(scene::Scene {
            camera,
            tokens: *tokens,
            mesh: self.mesh.clone(),
            instances: vec![scene::Instance::whole(glam::Mat4::IDENTITY)],
            interaction,
            orbit: !self.profile,
            inside: self.inside,
            reveal,
            explode: self.explode,
            cut: self.cut,
            fade_from,
            environment: None,
            imagery: None,
            terrain: None,
            dynamic: None,
        })
        .width(Fill)
        .height(Fill)
        .boxed();
        let model = model.map(from_nav);
        let motors = ctx
            .physics
            .stages()
            .iter()
            .flat_map(|s| {
                s.mounts.iter().filter_map(move |m| {
                    let slot = rocket.active_configuration().slot(*m)?;
                    Some((s.index, slot.fitted_label()?))
                })
            })
            .collect::<Vec<(usize, String)>>();
        let markers = |hit: bool, motors: Vec<(usize, String)>| -> Element<'a, Message> {
            fill(markers::Markers {
                rocket,
                camera,
                mesh: &self.mesh,
                balance: ctx.core.shown().now.map(|b| (b.cg, b.cp, b.margin_cal)),
                ghost: ctx.core.shown().committed.map(|b| (b.cg, b.cp)),
                stages: ctx.core.physics.stages(),
                motors,
                selection: ctx.selection,
                inside: self.inside,
                explode: self.explode,
                units: ctx.settings.units,
                interactive: !ctx.drag.active(),
                cursor: ctx.cursor,
                dragging: match ctx.selection {
                    Selection::Separation(stage) if ctx.doc.dragging() => Some(stage),
                    _ => None,
                },
                hit,
                drive_modifiers: ctx.env.drive_modifiers,
            })
        };
        // Drawn markers and the HUD panels sit under the manipulation overlay (its drag tag must cover them); a transparent layer
        // above it takes the clicks on the section handle, the separation diamonds and (exploded) the parts.
        let hints = self.hints(ctx);
        let mut layers = stack![sheet, model, markers(false, motors.clone())];
        layers = layers.push(overlay).push(markers::hints_bar(hints));
        layers = layers.push(markers(true, motors));
        if !self.profile {
            let cube = canvas(cube::ViewCube { camera }).width(CUBE_SIZE).height(CUBE_SIZE);
            let place = iced::Padding { top: CUBE_TOP, right: SPACE_4, bottom: 0.0, left: 0.0 };
            let cube: Element<'_, Message> = container(cube).align_right(Fill).padding(place).boxed();
            layers = layers.push(cube);
        }
        // Overlays float `space-4` from the viewport edges.
        stack![layers].push(container(self.toolbar(ctx.settings.units, sides_hidden)).padding(SPACE_4).boxed()).boxed()
    }
}

/// A canvas program filling the viewport.
fn fill<'a, P: canvas::Program<Message> + 'a>(program: P) -> Element<'a, Message> {
    canvas(program).width(Fill).height(Fill).boxed()
}

/// The station (from the tip, metres) aft of which the body is drawn faint: the aft end of the first stage still flying in `phase`
/// (everything behind it has dropped away). `None` while the whole stack flies.
pub(super) fn dropped_from(stages: &[bowshock_model::Stage], phase: bowshock_sim::from_model::Phase) -> Option<f32> {
    let first = phase.first_stage();
    if stages.len() < 2 || first <= 1 {
        return None;
    }
    stages.iter().find(|s| s.index == first).map(|s| s.aft_station as f32)
}
