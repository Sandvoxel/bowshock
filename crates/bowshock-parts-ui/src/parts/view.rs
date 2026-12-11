//! The Parts screen's keyboard shortcuts and view.

use super::*;

impl State {
    /// The shortcut `key` maps to on this screen, if any: `Esc` closes a card, else drops the picked product, else the
    /// selection; `↑` / `↓` step through the parts; `Enter` takes the picked product's primary action.
    pub fn on_key(&self, key: &keyboard::Key, modifiers: keyboard::Modifiers, ctx: &Ctx) -> Option<Message> {
        use keyboard::key::Named;
        let keyboard::Key::Named(named) = key else { return None };
        if modifiers.command() || modifiers.alt() || modifiers.control() {
            return None;
        }
        match named {
            Named::Escape if self.modal.is_some() => Some(Message::CloseModal),
            Named::Escape if self.export_open => Some(Message::ExportMenu(false)),
            // Re-selecting the same part drops the picked product.
            Named::Escape if self.picked.is_some() => Some(Message::Select(self.selected(ctx))),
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
            Named::Enter => self.picked.clone().map(Message::Commit),
            _ => None,
        }
    }

    /// Whether the screen needs frame ticks: while the catalog loads or the parts server is asked (their spinners).
    pub fn animating(&self) -> bool {
        (self.started && self.loaded.is_none()) || self.updating
    }

    /// The screen.
    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let Some(d) = self.derived(ctx) else {
            // The frame from the first frame: the side panels at their widths, the centre waiting for the catalog.
            let wait = row![spinner(14.0), text("Loading parts catalog\u{2026}").size(TEXT_BODY).style(theme::muted)].spacing(SPACE_2).align_y(iced::Center);
            let left = container(Space::new()).width(RAIL_W + BIN_W).height(Fill).style(theme::panel).boxed();
            let right = container(Space::new()).width(RIGHT_PANEL_W).height(Fill).style(theme::panel).boxed();
            return row![left, container(wait).center(Fill).style(theme::ground), right].height(Fill).boxed();
        };
        let left = container(tree::view(&d, self.hover_part, &self.open_bays)).width(RAIL_W + BIN_W).height(Fill).style(theme::panel).boxed();
        let right = container(order::view(self, &d)).width(RIGHT_PANEL_W).height(Fill).style(theme::panel).boxed();

        let top: Element<'a, Message> = match self.manufactured_preview(ctx, &d).as_deref() {
            Some(preview::Preview::Solid(solid)) => {
                container(preview::solid_view(solid, self.preview_camera(solid), self.cutaway, (self.close_up, self.tip_close_up), ctx.tokens()))
                    .width(Fill)
                    .height(PREVIEW_H)
                    .style(theme::ground)
                    .boxed()
            }
            Some(preview::Preview::Outline(outline)) => {
                container(preview::outline_view(outline.clone(), ctx.tokens())).width(Fill).height(PREVIEW_H).style(theme::ground).boxed()
            }
            Some(preview::Preview::Failed(why)) => container(text(format!("Nothing to show: {why}")).size(TEXT_BODY).style(theme::muted))
                .center(Fill)
                .width(Fill)
                .height(PREVIEW_H)
                .style(theme::ground)
                .boxed(),
            None => container(self.profile(ctx, &d)).width(Fill).height(LANES_H).style(theme::ground).boxed(),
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
        let screen: Element<'a, Message> = row![left, centre, right].height(Fill).boxed();
        let close = || el(push("Close", Weight::Secondary).on_press(Message::CloseModal));
        match &self.modal {
            Some(Modal::Stores) => {
                let body = settings::stores_modal(self, ctx);
                let buttons = row![Space::new().width(Fill).boxed(), close()].boxed();
                stack![screen, modal("Stores and catalog", body, buttons, 520.0, Message::Nothing, Message::CloseModal)].boxed()
            }
            None => screen,
        }
    }

    /// The profile: the previewed candidate over the design while a product is hovered or picked, else the design.
    fn profile<'a>(&'a self, ctx: &'a Ctx, d: &Derived) -> Element<'a, Message> {
        let design = ctx.doc.rocket();
        let shown = self.shown(ctx);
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
            units: ctx.units,
        }
        .view()
    }
}
