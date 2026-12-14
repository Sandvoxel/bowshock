//! The motor chooser's modal: a dimmed backdrop and a card (about 80 % of the window, at least 900 × 600 px) with header,
//! the three regions and the footer.

use iced::widget::{column, container, mouse_area, responsive, row, stack, text, text_input, Space};
use iced::{Background, Center, Color, Element, Fill, Widget};

use super::{detail, filters, table, Message, Picker};
use crate::chrome::Message as ChromeMessage;
use bowshock_app_core::Ctx;
use bowshock_model::PartId;
use bowshock_ui::theme::{self, MONO, SANS_MEDIUM};
use bowshock_ui::tokens::{SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui;
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::button::{button as action, icon_button, Weight};
use bowshock_ui::widgets::glyph::Mark;
use bowshock_ui::widgets::segmented::{segmented_dense_tips, Dense};

/// Smallest the card gets, px (the window may be smaller: the card then fills it). Narrower, the table drops its names' room.
const MIN_W: f32 = 1100.0;
const MIN_H: f32 = 600.0;
/// The card's share of the window.
const SHARE: f32 = 0.8;
/// Gap kept between the card and the window's edge when the window is smaller than the minimum, px.
const MARGIN: f32 = 12.0;
/// Width of the filter column, px.
const FILTERS_W: f32 = 192.0;
/// Width of the detail pane: a quarter of the card, within these bounds, px.
const DETAIL_MIN: f32 = 272.0;
const DETAIL_MAX: f32 = 400.0;
/// Height of the header and the footer, px.
const BAR_H: f32 = 44.0;

#[derive(Clone)]
struct MountOption {
    id: PartId,
    label: String,
}

impl Picker {
    /// The modal over a dimmed backdrop, sized to the window. A press on the card or the backdrop reaches nothing below.
    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, ChromeMessage> {
        let card = responsive(move |window| {
            let width = (window.width * SHARE).max(MIN_W).min(window.width - 2.0 * MARGIN).max(0.0);
            let height = (window.height * SHARE).max(MIN_H).min(window.height - 2.0 * MARGIN).max(0.0);
            let detail_w = (width * 0.26).clamp(DETAIL_MIN, DETAIL_MAX);
            let card = container(mouse_area(self.card(ctx, detail_w)).on_press(Message::Swallow)).width(width).height(height).style(theme::overlay).clip(true);
            container(card).center(Fill).boxed()
        });
        let backdrop = container(Space::new().width(Fill).height(Fill))
            .style(|_| container::Style { background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.55))), ..container::Style::default() });
        let scrim = mouse_area(backdrop).on_press(Message::Swallow).interaction(iced::mouse::Interaction::Idle);
        let modal: Element<'a, Message> = stack![scrim, card].boxed();
        modal.map(ChromeMessage::Picker).boxed()
    }

    /// The card's content: header, regions, footer.
    fn card<'a>(&'a self, ctx: &'a Ctx, detail_w: f32) -> Element<'a, Message> {
        let rule = || container(Space::new()).width(Fill).height(1).style(theme::hairline);
        let wall = || container(Space::new()).width(1).height(Fill).style(theme::hairline);
        let regions = row![
            container(filters::view(self)).width(FILTERS_W).padding(SPACE_3).height(Fill),
            wall(),
            table::view(self, ctx),
            wall(),
            container(detail::view(self, ctx)).width(detail_w).height(Fill),
        ]
        .height(Fill);
        column![self.header(ctx), rule(), regions, rule(), self.footer(ctx)].width(Fill).height(Fill).boxed()
    }

    /// The header: which configuration is being edited, the exact mount, its limits and the close button.
    fn header<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let title = if self.editing.is_some() { "Edit configuration" } else { "New configuration" };
        let rocket = ctx.doc.rocket();
        let mounted = &ctx.physics.motors().motors;
        let stage_of = |mount: &bowshock_model::MotorMount| {
            ctx.physics
                .stages()
                .iter()
                .find(|s| s.mounts.contains(&mount.id))
                .map(|s| s.index)
                .or_else(|| mount.pod.and_then(|pod| rocket.stage_of(pod)))
                .unwrap_or(1)
        };
        let stages: Vec<usize> = self.mounts.iter().map(stage_of).collect();
        let options: Vec<_> = self
            .mounts
            .iter()
            .enumerate()
            .map(|(i, mount)| {
                let stage = stages[i];
                let kind = if mount.pod.is_some() { "Pod mount" } else { "Motor mount" };
                let mut label = format!("Stage {stage} · {kind} {}", i + 1);
                if let Some(name) = rocket.internal(mount.id).and_then(|p| p.name.as_deref()) {
                    label.push_str(" · ");
                    label.push_str(name);
                }
                if let Some(choice) = self.choices.get(&mount.id) {
                    label.push_str(" · ");
                    label.push_str(&bowshock_model::fitted_motor_label(&mounted[choice.motor].designation, choice.delay));
                }
                MountOption { id: mount.id, label }
            })
            .collect();
        let selected = options[self.mount_index].clone();
        let target = if options.len() == 1 {
            text(selected.label).size(TEXT_BODY).style(theme::muted).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End).boxed()
        } else {
            // A switch like Build | Simulate | Analyze: `Stage 2`, or `Stage 1 · 2` where a stage has more than one mount (a cluster or pods);
            // the full label (mount, name, motor chosen) is each segment's tip and shows beside the switch for the selected one.
            let mut segments: Vec<(usize, (PartId, String, Option<String>))> = options
                .iter()
                .enumerate()
                .map(|(i, o)| {
                    let stage = stages[i];
                    let shared = stages.iter().filter(|&&s| s == stage).count() > 1;
                    let nth = stages[..=i].iter().filter(|&&s| s == stage).count();
                    let short = if shared { format!("Stage {stage} · {nth}") } else { format!("Stage {stage}") };
                    (stage, (o.id, short, Some(o.label.clone())))
                })
                .collect();
            // Stage 1 first, as the stages count, whatever order the mounts sit in.
            segments.sort_by_key(|(stage, _)| *stage);
            let segments = segments.into_iter().map(|(_, s)| s).collect();
            let switch = segmented_dense_tips(segments, selected.id, Message::Mount, Dense { height: 26.0, pad: SPACE_3 - 2.0, size: TEXT_BODY });
            let detail = selected.label.split_once(" · ").map_or(selected.label.clone(), |(_, rest)| rest.to_string());
            row![switch, text(detail).size(TEXT_BODY).style(theme::muted).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End)]
                .spacing(SPACE_2)
                .align_y(Center)
                .boxed()
        };
        let mount = self.mount();
        let limits = format!(
            "Ø{} · up to {} long",
            ui::bare(mount.inner_diameter, Quantity::Length, ctx.units),
            ui::with_unit(mount.room(), Quantity::Length, ctx.units)
        );
        let close: Element<'a, Message> = icon_button(Mark::Close, "Close").shortcut("Esc").on_press(Message::Cancel).into();
        let content = row![
            text(title).font(SANS_MEDIUM).size(15).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End),
            target,
            Space::new().width(Fill),
            text(limits).font(MONO).size(11.5).style(theme::muted).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End),
            close,
        ]
        .spacing(SPACE_2)
        .align_y(Center);
        container(content).padding([0.0, SPACE_3]).height(BAR_H).center_y(BAR_H).boxed()
    }

    /// The footer: the loader link and key hints at the left; the name and the buttons at the right.
    fn footer<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let load: Element<'a, Message> =
            action("Load .eng / .rse…", Weight::Ghost).tooltip("Add motor files of your own to the list").on_press(Message::LoadFiles).into();
        let hint = text(self.search_blocked().unwrap_or("↑ ↓ move   Enter use   P pin   Esc close"))
            .font(MONO)
            .size(TEXT_LABEL)
            .style(theme::faint)
            .wrapping(text::Wrapping::None)
            .ellipsis(text::Ellipsis::End);
        let placeholder = if self.editing.is_some() { "Named after its motors" } else { "Name (optional)" };
        let name = text_input(placeholder, &self.name).on_input(Message::Name).size(TEXT_BODY).padding([4.0, SPACE_2]).style(theme::input).width(200);
        let blocked = self.blocked(ctx);
        let cancel: Element<'a, Message> = action("Cancel", Weight::Secondary).on_press(Message::Cancel).into();
        let mut buttons = row![name, cancel].spacing(SPACE_2).align_y(Center);
        let gated = |button: bowshock_ui::widgets::button::Button<'a, Message>, message: Message| -> Element<'a, Message> {
            match blocked {
                Some(why) => button.disabled(why).into(),
                None => button.on_press(message).into(),
            }
        };
        if self.editing.is_some() {
            let copy = action("Save as copy", Weight::Secondary).tooltip("Apply these changes to a copy and leave this configuration as it is");
            buttons = buttons.push(gated(copy, Message::SaveCopy)).push(gated(action("Apply", Weight::Primary), Message::Apply));
        } else {
            let label = if self.choices.len() > 1 { "Use motors" } else { "Use motor" };
            buttons = buttons.push(gated(action(label, Weight::Primary), Message::Add));
        }
        let content = row![load, hint, Space::new().width(Fill), buttons].spacing(SPACE_3).align_y(Center);
        container(content).padding([0.0, SPACE_3]).height(BAR_H).center_y(BAR_H).boxed()
    }
}
