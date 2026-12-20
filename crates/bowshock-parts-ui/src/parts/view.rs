//! The Parts screen's keyboard shortcuts and view.

use super::*;
use bowshock_ui::tokens::SPACE_3;
use bowshock_ui::ui;
use bowshock_ui::widgets::segmented::{segmented_dense, Dense};
use iced::widget::column;

const COMPACT_W: f32 = RAIL_W + BIN_W + RIGHT_PANEL_W + 800.0;

impl State {
    /// `Esc` closes a card, then drops the pick or selection; `↑` / `↓` step through the tree; `Enter` runs the labelled primary action.
    pub fn on_key(&self, key: &keyboard::Key, modifiers: keyboard::Modifiers, ctx: &Ctx) -> Option<Message> {
        use keyboard::key::Named;
        let keyboard::Key::Named(named) = key else { return None };
        if modifiers.command() || modifiers.alt() || modifiers.control() {
            return None;
        }
        if self.modal_open() {
            return (*named == Named::Escape).then_some(Message::CloseModal);
        }
        match named {
            Named::Escape if self.export_open => Some(Message::ExportMenu(false)),
            Named::Escape if self.current(ctx, self.picked.as_ref()).is_some() => Some(Message::Select(self.selected(ctx))),
            Named::Escape if self.selected(ctx).is_some() => Some(Message::Select(None)),
            Named::ArrowUp | Named::ArrowDown => {
                let d = self.derived(ctx)?;
                let listed = tree::visible(&d, &self.open_bays);
                let at = self.selected(ctx).and_then(|p| listed.iter().position(|l| *l == p));
                let next = match (named, at) {
                    (Named::ArrowUp, Some(i)) => i.checked_sub(1)?,
                    (Named::ArrowDown, Some(i)) => (i + 1 < listed.len()).then_some(i + 1)?,
                    (_, None) => 0,
                    _ => return None,
                };
                listed.get(next).map(|p| Message::Select(Some(*p)))
            }
            Named::Enter => {
                let d = self.derived(ctx)?;
                let detail = d.detail.as_ref()?;
                let picked = self.picked_row(ctx, detail)?;
                Some(if detail.mode == ListMode::Sheets || picked.exact { Message::UseKeep } else { Message::Apply })
            }
            _ => None,
        }
    }

    /// Whether the screen needs frame ticks: while the catalog loads or the parts server is asked (their spinners).
    pub fn animating(&self) -> bool {
        (self.started && self.loaded.is_none()) || self.updating
    }

    /// The screen.
    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        iced::widget::responsive(move |size| self.panes(ctx, size.width < COMPACT_W, size.height < 660.0)).width(Fill).height(Fill).boxed()
    }

    fn panes<'a>(&'a self, ctx: &'a Ctx, compact: bool, short: bool) -> Element<'a, Message> {
        let Some(d) = self.derived(ctx) else {
            let wait = row![spinner(14.0), text("Loading parts catalog\u{2026}").size(TEXT_BODY).style(theme::muted)].spacing(SPACE_2).align_y(iced::Center);
            return container(wait).center(Fill).style(theme::ground).boxed();
        };
        let left = if compact && self.show_order { order::view(self, &d) } else { tree::view(&d, self.hover_part, &self.open_bays) };
        let left = container(left).width(if compact { RIGHT_PANEL_W } else { RAIL_W + BIN_W }).height(Fill).style(theme::panel);
        let preview_h = if short { 218.0 } else { PREVIEW_H };

        let top: Element<'a, Message> = match self.manufactured_preview(ctx, &d).as_deref() {
            Some(preview::Preview::Solid(solid)) => {
                container(preview::solid_view(solid, self.preview_camera(solid), self.cutaway, (self.close_up, self.tip_close_up), ctx.tokens()))
                    .width(Fill)
                    .height(preview_h)
                    .style(theme::ground)
                    .boxed()
            }
            Some(preview::Preview::Outline(outline)) => {
                container(preview::outline_view(outline.clone(), ctx.tokens())).width(Fill).height(preview_h).style(theme::ground).boxed()
            }
            Some(preview::Preview::Failed(why)) => container(text(format!("Nothing to show: {why}")).size(TEXT_BODY).style(theme::muted))
                .center(Fill)
                .width(Fill)
                .height(preview_h)
                .style(theme::ground)
                .boxed(),
            None => container(self.profile(ctx, &d)).width(Fill).height(if short { 164.0 } else { LANES_H }).style(theme::ground).boxed(),
        };
        let mut centre: Vec<Element<'a, Message>> = vec![top, rule()];
        if let Some(detail) = &d.detail {
            centre.push(head::view(self, ctx, detail));
            centre.push(rule());
        }
        centre.push(container(list::pane(self, ctx, &d)).width(Fill).height(Fill).boxed());
        if let Some(bar) = list::actions(self, ctx, &d) {
            centre.push(bar);
        }
        let centre = column(centre).height(Fill).width(Fill).boxed();
        let panes = row![left, centre].height(Fill);
        let panes = if compact { panes } else { panes.push(container(order::view(self, &d)).width(RIGHT_PANEL_W).height(Fill).style(theme::panel).boxed()) };
        column![self.queue(&d, compact), rule(), panes].height(Fill).boxed()
    }

    fn queue<'a>(&'a self, d: &Derived, compact: bool) -> Element<'a, Message> {
        let total = d.rows.len();
        let open = d.order.missing.len();
        let progress = format!("{} of {total} sourced", d.sourced());
        let mut cells: Vec<Element<'a, Message>> = Vec::new();
        if compact {
            let views = [(false, "Tree"), (true, "Order")];
            cells.push(segmented_dense(&views, self.show_order, Message::ShowOrder, Dense { height: 26.0, pad: 10.0, size: 12.0 }, false));
        }
        cells.push(ui::label("SOURCING"));
        cells.push(text(progress).size(TEXT_BODY).style(theme::muted).boxed());
        let next = push("Next unsourced", Weight::Secondary).small().tooltip("Move to the next unsourced part in tree order");
        cells.push(if tree::next_unsourced(d).is_some() {
            next.on_press(Message::NextUnsourced).into()
        } else {
            next.disabled(if open == 0 { "No unsourced parts" } else { "This is the last unsourced part" }).into()
        });
        let suggest =
            push("Suggest sources", Weight::Ghost).small().tooltip("Choose fitting products without changing your design or replacing existing choices");
        cells.push(if open > 0 { suggest.on_press(Message::Suggest).into() } else { suggest.disabled("No unsourced parts").into() });
        cells.push(Space::new().width(Fill).boxed());
        cells.push(list::stores_button(self));
        container(row(cells).spacing(SPACE_3).align_y(iced::Center)).padding([SPACE_2, SPACE_3]).width(Fill).style(theme::panel).boxed()
    }

    /// Whether the screen has a modal that blocks app-wide commands.
    pub fn modal_open(&self) -> bool {
        self.modal.is_some()
    }

    /// The open card, layered over the full app by the shell.
    pub fn overlay<'a>(&'a self, ctx: &'a Ctx) -> Option<Element<'a, Message>> {
        match self.modal.as_ref()? {
            Modal::Stores => {
                let body = settings::stores_modal(self, ctx);
                let close = el(push("Close", Weight::Secondary).on_press(Message::CloseModal));
                let buttons = row![Space::new().width(Fill).boxed(), close].boxed();
                Some(modal("Stores and catalog", body, buttons, 520.0, Message::Nothing, Message::CloseModal))
            }
        }
    }

    /// The profile: the previewed candidate over the design while a product is hovered or picked, else the design.
    fn profile<'a>(&'a self, ctx: &'a Ctx, d: &Derived) -> Element<'a, Message> {
        let design = ctx.doc.rocket();
        let shown = self.shown(ctx).and_then(|p| p.preview.as_ref());
        let rocket = shown.map_or(design, |p| &p.rocket);
        profile::Profile {
            rocket,
            design: shown.map(|_| design),
            info: d.info.clone(),
            selected: self.selected(ctx),
            hover: self.hover_part,
            flash: ctx.flash_levels().map(|(id, level, _)| (id, level)),
            marks: match shown {
                Some(p) => p.numbers.map(|n| n.marks(rocket)),
                None => d.design.map(|n| n.marks(design)),
            },
            design_marks: d.design.map(|n| n.marks(design)),
            units: ctx.settings.units,
        }
        .view()
    }
}
