//! The Parts screen's message handling.

use super::*;

impl State {
    pub(super) fn handle(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        match message {
            msg @ (Message::Booted(_) | Message::CheckUpdates | Message::Fetched(..) | Message::LoadFile | Message::FilePicked(_) | Message::FileLoaded(_)) => {
                self.handle_catalog(msg, ctx)
            }
            msg @ (Message::Select(_)
            | Message::NextUnsourced
            | Message::ShowOrder(_)
            | Message::ToggleBay(_)
            | Message::HoverPart(_)
            | Message::Hover(_)
            | Message::Pick(_)) => self.handle_selection(msg, ctx),
            msg @ (Message::InStock(_) | Message::Search(_) | Message::ToggleMaterial(_) | Message::ClearMaterials | Message::ClearFilters) => {
                self.handle_filter(msg, ctx);
                Task::none()
            }
            msg @ (Message::OpenStores
            | Message::Include(..)
            | Message::IncludeAll(_)
            | Message::CloseModal
            | Message::Shipping(..)
            | Message::ServerText(_)
            | Message::CommitServer) => self.handle_stores(msg, ctx),
            msg @ (Message::SetMethod(..)
            | Message::Apply
            | Message::UseKeep
            | Message::ClearChoice
            | Message::Target(..)
            | Message::ResetTarget
            | Message::Suggest
            | Message::MarkOrdered) => {
                self.handle_sourcing(msg, ctx);
                Task::none()
            }
            msg @ (Message::ExportMenu(_)
            | Message::ExportCsv
            | Message::CsvPath(_)
            | Message::PrintFormat(_)
            | Message::CutFormat(_)
            | Message::ExportPrint
            | Message::PrintPath(..)
            | Message::PrintOption(..)
            | Message::Paper(_)
            | Message::ExportCut
            | Message::CutPath(..)) => self.handle_export(msg, ctx),
            msg @ (Message::Cutaway(_) | Message::CloseUp(_) | Message::TipCloseUp(_) | Message::PreviewNav(_) | Message::OpenUrl(_)) => {
                self.handle_preview(msg, ctx)
            }
            Message::Nothing => Task::none(),
        }
    }

    fn handle_catalog(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        match message {
            Message::Booted(boot) => {
                let boot = boot.unwrap_or_else(|| Boot { active: Active::bundled(), inventory: Ok(Inventory::default()), settings: Ok(Settings::default()) });
                match boot.settings {
                    Err(e) => {
                        ctx.notify(format!("Parts settings are unreadable: {e}"));
                        self.settings_error = Some(e);
                    }
                    Ok(s) => self.settings = s,
                }
                match boot.inventory {
                    Err(e) => {
                        ctx.notify(format!("The inventory is unreadable and is left as it is: {e}"));
                        self.inventory_error = Some(e);
                    }
                    Ok(i) => self.inventory = i,
                }
                self.server_text = self.settings.parts_server.clone().unwrap_or_default();
                if boot.active.unreadable {
                    ctx.notify("Cached parts catalog unreadable; using the built-in one");
                }
                self.set_active(boot.active);
                self.stamp += 1;
                let select = self.default_selection(ctx);
                if !self.server_checked {
                    return Task::batch([select, self.check_updates(ctx, false)]);
                }
                return select;
            }
            Message::CheckUpdates => return self.check_updates(ctx, true),
            Message::Fetched(result, manual) => {
                self.updating = false;
                match result {
                    Some(Ok(Some(catalog))) => {
                        let (date, parts) = (catalog.generated.get(..10).unwrap_or(&catalog.generated).to_string(), catalog.parts.len());
                        self.set_active(Active::cached(catalog));
                        ctx.notify(format!("Parts catalog updated ({date}, {parts} parts)"));
                    }
                    Some(Ok(None)) if manual => ctx.notify("The parts catalog is up to date"),
                    Some(Ok(None)) => {}
                    Some(Err(e)) => ctx.notify(format!("Parts catalog update failed: {e}")),
                    None => ctx.notify("Parts catalog update failed: the worker stopped"),
                }
            }
            Message::LoadFile => return dialogs::pick_file("Load parts catalog", CATALOG_FILES, |p| own(Message::FilePicked(p))),
            Message::FilePicked(Some(path)) => {
                let cache = self.paths.cache.clone();
                return worker::perform(move || catalog::load_file(&path, cache.as_deref()), |r| own(Message::FileLoaded(r)));
            }
            Message::FilePicked(None) => {}
            Message::FileLoaded(result) => match result {
                Some(Ok((active, older))) => {
                    if older {
                        ctx.notify("That catalog is older than the built-in one; using the built-in one");
                    } else {
                        ctx.notify(format!("Parts catalog loaded ({} parts)", active.catalog().parts.len()));
                    }
                    self.set_active(active);
                }
                Some(Err(e)) => ctx.notify(format!("Could not load the catalog: {e}")),
                None => ctx.notify("Could not load the catalog: the worker stopped"),
            },
            _ => unreachable!("routed by handle"),
        }
        Task::none()
    }

    fn handle_selection(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        match message {
            Message::Select(part) => {
                let changed = self.selected(ctx) != part;
                self.select(ctx, part);
                self.clear_picks();
                if let Some(part) = part.filter(|_| changed) {
                    return tree::reveal(part);
                }
            }
            Message::NextUnsourced => {
                if let Some(part) = self.derived(ctx).and_then(|d| tree::next_unsourced(&d)) {
                    self.show_order = false;
                    self.export_open = false;
                    self.hover_part = None;
                    return self.handle(Message::Select(Some(part)), ctx);
                }
            }
            Message::ShowOrder(on) => {
                self.show_order = on;
                self.export_open = false;
                self.hover_part = None;
                if !on {
                    return self.selected(ctx).map_or_else(Task::none, tree::reveal);
                }
            }
            Message::ToggleBay(id) => {
                let Some(d) = self.derived(ctx) else { return Task::none() };
                if let Some(bay) = d.bays.iter().find(|b| b.id == id) {
                    if tree::is_open(&d, &self.open_bays, bay) {
                        // Closing a bay drops the selection that kept it open.
                        self.open_bays.remove(&id);
                        if d.selected.is_some_and(|s| s == id || bay.parts.contains(&s)) {
                            self.select(ctx, None);
                            self.clear_picks();
                        }
                    } else {
                        self.open_bays.insert(id);
                    }
                }
            }
            Message::HoverPart(part) => self.hover_part = part,
            Message::Hover(id) => {
                if self.current(ctx, self.picked.as_ref()).is_none() {
                    self.hover = id.and_then(|id| {
                        let d = self.derived(ctx)?;
                        let detail = d.detail.as_ref()?;
                        detail.rows.iter().any(|r| r.id == id).then(|| self.candidate(ctx, detail, id))
                    });
                }
            }
            Message::Pick(id) => {
                let Some(d) = self.derived(ctx) else { return Task::none() };
                let Some(detail) = d.detail.as_ref().filter(|d| d.rows.iter().any(|r| r.id == id)) else { return Task::none() };
                if self.current(ctx, self.picked.as_ref()).is_some_and(|p| p.product == id) {
                    return Task::none();
                }
                let hover = self.hover.take();
                self.picked = if self.current(ctx, hover.as_ref()).is_some_and(|p| p.product == id) { hover } else { Some(self.candidate(ctx, detail, id)) };
            }
            _ => unreachable!("routed by handle"),
        }
        Task::none()
    }

    fn handle_filter(&mut self, message: Message, ctx: &mut Ctx) {
        match message {
            Message::InStock(on) => self.in_stock = on,
            Message::Search(s) => self.search = s,
            Message::ToggleMaterial(key) => {
                if !self.materials.remove(&key) {
                    self.materials.insert(key);
                }
            }
            Message::ClearMaterials => self.materials.clear(),
            Message::ClearFilters => {
                self.in_stock = false;
                self.search.clear();
                self.materials.clear();
                if !self.settings.excluded.is_empty() {
                    self.settings.excluded.clear();
                    self.save_settings(ctx);
                }
            }
            _ => unreachable!("routed by handle"),
        }
        self.clear_picks();
    }

    fn handle_stores(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        match message {
            Message::OpenStores => {
                self.export_open = false;
                self.modal = Some(Modal::Stores);
            }
            Message::Include(vendor, on) => {
                if on {
                    self.settings.excluded.remove(&vendor);
                } else {
                    self.settings.excluded.insert(vendor);
                }
                self.save_settings(ctx);
                self.clear_picks();
            }
            Message::IncludeAll(on) => {
                self.settings.excluded =
                    if on { BTreeSet::new() } else { self.loaded.as_ref().map(|l| l.vendors.iter().cloned().collect()).unwrap_or_default() };
                self.save_settings(ctx);
                self.clear_picks();
            }
            Message::CloseModal => self.modal = None,
            Message::Shipping(vendor, text) => {
                let trimmed = text.trim();
                if trimmed.is_empty() {
                    self.settings.shipping.remove(&vendor);
                } else if let Some(v) = trimmed.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0) {
                    self.settings.shipping.insert(vendor.clone(), v);
                }
                self.ship_text.insert(vendor, text);
                self.save_settings(ctx);
            }
            Message::ServerText(text) => self.server_text = text,
            Message::CommitServer => {
                let url = self.server_text.trim().to_string();
                self.settings.parts_server = (!url.is_empty()).then_some(url);
                self.save_settings(ctx);
                if !self.server_checked {
                    return self.check_updates(ctx, false);
                }
            }
            _ => unreachable!("routed by handle"),
        }
        Task::none()
    }

    fn handle_sourcing(&mut self, message: Message, ctx: &mut Ctx) {
        match message {
            Message::SetMethod(part, pick) => {
                let method = pick.method();
                ctx.doc.edit("Set how a part is sourced", |r| {
                    let mut choice = r.sourcing().get(&part).cloned().unwrap_or_default();
                    if choice.method != method {
                        choice.product = None;
                        choice.inventory = None;
                    }
                    choice.method = method;
                    r.set_sourcing(part, Some(choice));
                });
                self.select(ctx, Some(part));
                self.clear_picks();
            }
            Message::Apply => self.apply_candidate(ctx, true),
            Message::UseKeep => self.apply_candidate(ctx, false),
            Message::ClearChoice => {
                if let Some(part) = self.derived(ctx).and_then(|d| d.selected) {
                    ctx.doc.edit("Clear the sourcing choice", |r| {
                        r.set_sourcing(part, None);
                    });
                }
            }
            Message::Target(end, value) => {
                if let Some((part, band)) = self.derived(ctx).and_then(|d| Some((d.selected?, d.detail.as_ref()?.target?.band))) {
                    let mut band = self.targets.get(&part).copied().unwrap_or(band);
                    match end {
                        Band::Low => {
                            band.0 = value.max(0.0);
                            band.1 = band.1.max(band.0);
                        }
                        Band::High => {
                            band.1 = value.max(0.0);
                            band.0 = band.0.min(band.1);
                        }
                    }
                    self.targets.insert(part, band);
                    self.clear_picks();
                }
            }
            Message::ResetTarget => {
                if let Some(part) = self.derived(ctx).and_then(|d| d.selected) {
                    self.targets.remove(&part);
                    self.clear_picks();
                }
            }
            Message::Suggest => self.suggest_sources(ctx),
            Message::MarkOrdered => self.mark_ordered(ctx),
            _ => unreachable!("routed by handle"),
        }
    }

    fn apply_candidate(&mut self, ctx: &mut Ctx, modify_geometry: bool) {
        let Some(d) = self.derived(ctx) else { return };
        let Some(detail) = d.detail.as_ref().filter(|x| !modify_geometry || x.mode == ListMode::Products) else { return };
        let Some(product) = self.picked_row(ctx, detail).filter(|r| modify_geometry || !r.near).and_then(|r| self.product(&r.id)) else { return };
        let part = detail.part;
        let method = if !modify_geometry && detail.mode == ListMode::Sheets { Method::Cut } else { Method::Buy };
        let lock = ctx.doc.rocket().sourcing().get(&part).and_then(|c| c.lock_vendor.clone());
        let choice = choice_for(&product, method, lock);
        ctx.doc.edit(&format!("Use {}", product.title), |r| {
            if modify_geometry {
                *r = apply(r, part, &product);
            }
            r.set_sourcing(part, Some(choice));
        });
        ctx.flash_part(part);
        self.clear_picks();
    }

    fn suggest_sources(&mut self, ctx: &mut Ctx) {
        let (Some(d), Some(loaded)) = (self.derived(ctx), &self.loaded) else { return };
        let src = Sources { catalog: loaded.active.catalog(), inventory: &self.inventory, settings: &self.settings, flats: &d.flats };
        // The flat parts' shown method (manufactured, cut, until the user says otherwise) is kept, not replaced by a premade part.
        let before = effective_choices(ctx.doc.rocket(), &d.needs);
        let chosen = plan::suggest(&d.needs, &before, &src, &self.filter(), &d.fctx);
        let mut changed = chosen.into_iter().filter(|(id, c)| before.get(id) != Some(c)).peekable();
        if changed.peek().is_some() {
            ctx.doc.edit("Suggest sources", |r| {
                for (id, choice) in changed {
                    r.set_sourcing(id, Some(choice));
                }
            });
        }
        self.clear_picks();
        let after = self.derived(ctx).expect("the catalog is still loaded");
        let missing = &after.order.missing;
        let new = d.order.missing.iter().filter(|part| missing.binary_search(part).is_err()).count();
        let left = missing.len();
        let parts = |n| if n == 1 { "part" } else { "parts" };
        ctx.notify(match (new, left) {
            (0, 0) => "All parts already have a source".to_string(),
            (0, _) => format!("No new sources found \u{b7} {left} {} still unsourced", parts(left)),
            (_, 0) => format!("Sourced {new} {} \u{b7} all parts have a source", parts(new)),
            _ => format!("Sourced {new} {} \u{b7} {left} {} still unsourced", parts(new), parts(left)),
        });
    }

    fn handle_export(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        match message {
            Message::ExportMenu(open) => self.export_open = open,
            Message::ExportCsv => {
                self.export_open = false;
                return dialogs::save_file(ctx.env.export_file.clone(), "Export the order", "parts-order.csv".to_string(), ("CSV", &["csv"]), |p| {
                    own(Message::CsvPath(p))
                });
            }
            Message::CsvPath(Some(path)) => {
                if let Some(d) = self.derived(ctx) {
                    match export::write_csv(&d.order, &path) {
                        Ok(n) => ctx.notify(format!("Wrote {n} lines to {}", path.display())),
                        Err(e) => ctx.notify(format!("Could not export the order: {e}")),
                    }
                }
            }
            Message::CsvPath(None) => {}
            Message::PrintFormat(format) => self.print_format = format,
            Message::CutFormat(format) => self.cut_format = format,
            Message::ExportPrint => {
                let Some(detail) = self.derived(ctx).and_then(|d| d.detail.clone()) else { return Task::none() };
                let (part, format) = (detail.part, self.print_format);
                let (title, filter): (&'static str, (&'static str, &'static [&'static str])) = match format {
                    export::PrintFormat::Stl => ("Export the part as STL", ("STL", &["stl"])),
                    export::PrintFormat::ThreeMf => ("Export the part as 3MF", ("3MF", &["3mf"])),
                };
                return dialogs::save_file(ctx.env.export_file.clone(), title, export_name(&detail.label, format.extension()), filter, move |p| {
                    own(Message::PrintPath(part, format, p))
                });
            }
            Message::PrintPath(part, format, Some(path)) => {
                let name = derive::name_of(ctx.doc.rocket(), part);
                let options = ctx.doc.rocket().sourcing().get(&part).map(|c| c.print).unwrap_or_default();
                match export::write_print(ctx.doc.rocket(), part, &name, &options, format, &path) {
                    Ok(files) => ctx.notify(match files.as_slice() {
                        [one] => format!("Wrote {}", one.display()),
                        many => format!("Wrote {} files next to {}", many.len(), path.display()),
                    }),
                    Err(e) => ctx.notify(format!("Could not export the part: {e}")),
                }
            }
            Message::PrintOption(part, edit) => self.print_option(ctx, part, edit),
            Message::Paper(paper) => self.paper = paper,
            Message::ExportCut => {
                let Some(detail) = self.derived(ctx).and_then(|d| d.detail.clone()) else { return Task::none() };
                let (part, format) = (detail.part, self.cut_format);
                let (title, filter): (&'static str, (&'static str, &'static [&'static str])) = match format {
                    export::CutFormat::Dxf => ("Export the outline as DXF", ("DXF", &["dxf"])),
                    export::CutFormat::Svg => ("Export the outline as SVG", ("SVG", &["svg"])),
                    export::CutFormat::Pdf => ("Export the outline as PDF", ("PDF", &["pdf"])),
                };
                return dialogs::save_file(ctx.env.export_file.clone(), title, export_name(&detail.label, format.extension()), filter, move |p| {
                    own(Message::CutPath(part, format, p))
                });
            }
            Message::CutPath(part, format, Some(path)) => match export::write_cut(ctx.doc.rocket(), part, format, self.paper, &path) {
                Ok(()) => ctx.notify(format!("Wrote {}", path.display())),
                Err(e) => ctx.notify(format!("Could not export the outline: {e}")),
            },
            Message::PrintPath(_, _, None) | Message::CutPath(_, _, None) => {}
            _ => unreachable!("routed by handle"),
        }
        Task::none()
    }

    fn handle_preview(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        match message {
            Message::Cutaway(on) => self.cutaway = on,
            Message::CloseUp(on) => {
                self.close_up = on;
                self.tip_close_up &= !on;
            }
            Message::TipCloseUp(on) => {
                self.tip_close_up = on;
                self.close_up &= !on;
            }
            Message::PreviewNav(nav) => self.steer(nav),
            Message::OpenUrl(url) => {
                if ctx.env.animate {
                    return worker::perform(move || bowshock_app_core::open::open(&url), |_| own(Message::Nothing));
                }
            }
            _ => unreachable!("routed by handle"),
        }
        Task::none()
    }

    /// Saves the physical receipt first. Undo may restore the sourcing choices, but not unreceive stock.
    fn mark_ordered(&mut self, ctx: &mut Ctx) {
        if let Some(why) = &self.inventory_error {
            ctx.notify(format!("The inventory is unreadable, not changing it: {why}"));
            return;
        }
        let (Some(d), Some(loaded)) = (self.derived(ctx), &self.loaded) else { return };
        if !d.order.lines.iter().any(|line| line.product.is_some()) {
            ctx.notify("Nothing to mark as ordered");
            return;
        }

        let saved_id = &ctx.doc.rocket().info.id;
        let new_id = saved_id.is_empty().then(|| ctx.doc.legacy_id().unwrap_or_else(bowshock_model::AssemblyId::random));
        let document = new_id.as_ref().map_or(saved_id.as_str(), bowshock_model::AssemblyId::as_str);
        let mut inventory = self.inventory.clone();
        let (lines, assigned) = d.order.receive(loaded.active.catalog(), &mut inventory, document);
        if let Some(path) = &self.paths.inventory {
            if let Err(e) = inventory.save(path) {
                ctx.notify(format!("Could not save the inventory: {e}"));
                return;
            }
        }
        self.inventory = inventory;
        if let Some(id) = new_id {
            ctx.doc.assign_id_if_missing(id);
        }
        ctx.doc.edit("Mark parts ordered", |r| {
            for (part, item) in assigned {
                let Some(mut choice) = r.sourcing().get(&part).cloned().filter(|c| c.product.is_some()) else { continue };
                // Retain the planned source for any future unmet quantity. The received SKU can be a different variant.
                choice.inventory = Some(item);
                r.set_sourcing(part, Some(choice));
            }
        });
        ctx.notify(format!("Received {lines} order lines into inventory. Undo does not remove received stock."));
    }
}
