//! The Parts screen's message handling.

use super::*;

impl State {
    pub(super) fn handle(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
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
                self.default_selection(ctx);
                if !self.server_checked {
                    return self.check_updates(ctx, false);
                }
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
            Message::Select(part) => {
                self.select(ctx, part);
                self.clear_picks();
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
            Message::InStock(on) => {
                self.in_stock = on;
                self.clear_picks();
            }
            Message::Search(s) => {
                self.search = s;
                self.clear_picks();
            }
            Message::ToggleMaterial(key) => {
                if !self.materials.remove(&key) {
                    self.materials.insert(key);
                }
                self.clear_picks();
            }
            Message::ClearMaterials => {
                self.materials.clear();
                self.clear_picks();
            }
            Message::ClearFilters => {
                self.in_stock = false;
                self.search.clear();
                self.materials.clear();
                if !self.settings.excluded.is_empty() {
                    self.settings.excluded.clear();
                    self.save_settings(ctx);
                }
                self.clear_picks();
            }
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
            Message::Hover(id) => {
                let part = self.selected(ctx);
                self.hover_preview = match (&id, part, self.derived(ctx)) {
                    (Some(id), Some(part), Some(d)) if d.detail.as_ref().is_some_and(|x| x.mode == ListMode::Products) => self.preview(ctx, part, id),
                    _ => None,
                };
                self.hover = id;
            }
            Message::Pick(id) => {
                let part = self.selected(ctx);
                self.picked_preview = match (part, self.derived(ctx)) {
                    (Some(part), Some(d)) if d.detail.as_ref().is_some_and(|x| x.mode == ListMode::Products) => self.preview(ctx, part, &id),
                    _ => None,
                };
                self.picked = Some(id);
            }
            Message::Commit(id) => {
                let _ = self.handle(Message::Pick(id.clone()), ctx);
                let row = self.derived(ctx).and_then(|d| d.detail.as_ref().and_then(|x| x.rows.iter().find(|r| r.id == id).map(|r| (x.mode, r.exact))));
                return match row {
                    Some((ListMode::Sheets, _)) | Some((_, true)) => self.handle(Message::UseKeep, ctx),
                    Some(_) => self.handle(Message::Apply, ctx),
                    None => Task::none(),
                };
            }
            Message::Apply => {
                let (Some(d), Some(id)) = (self.derived(ctx), self.picked.clone()) else { return Task::none() };
                let (Some(detail), Some(product)) = (d.detail.as_ref().filter(|x| x.mode == ListMode::Products), self.product(&id)) else {
                    return Task::none();
                };
                let part = detail.part;
                let lock = ctx.doc.rocket().sourcing().get(&part).and_then(|c| c.lock_vendor.clone());
                let choice = choice_for(&product, Method::Buy, lock);
                ctx.doc.edit(&format!("Use {}", product.title), |r| {
                    let next = apply(r, part, &product);
                    *r = next;
                    r.set_sourcing(part, Some(choice));
                });
                ctx.flash_part(part);
                self.clear_picks();
            }
            Message::UseKeep => {
                let (Some(d), Some(id)) = (self.derived(ctx), self.picked.clone()) else { return Task::none() };
                let (Some(detail), Some(product)) = (d.detail.as_ref(), self.product(&id)) else { return Task::none() };
                let part = detail.part;
                let method = if detail.mode == ListMode::Sheets { Method::Cut } else { Method::Buy };
                let lock = ctx.doc.rocket().sourcing().get(&part).and_then(|c| c.lock_vendor.clone());
                let choice = choice_for(&product, method, lock);
                ctx.doc.edit(&format!("Use {}", product.title), |r| {
                    r.set_sourcing(part, Some(choice));
                });
                ctx.flash_part(part);
                self.clear_picks();
            }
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
                }
            }
            Message::ResetTarget => {
                if let Some(part) = self.derived(ctx).and_then(|d| d.selected) {
                    self.targets.remove(&part);
                }
            }
            Message::Suggest => {
                let (Some(d), Some(loaded)) = (self.derived(ctx), &self.loaded) else { return Task::none() };
                let src = Sources { catalog: loaded.active.catalog(), inventory: &self.inventory, settings: &self.settings, flats: &d.flats };
                // The flat parts' shown method (manufactured, cut, until the user says otherwise) is kept, not replaced by a premade part.
                let before = effective_choices(ctx.doc.rocket(), &d.needs);
                let chosen = plan::suggest(&d.needs, &before, &src, &self.filter(), &d.fctx);
                let changed: Vec<(PartId, bowshock_parts::Choice)> =
                    chosen.iter().filter(|(id, c)| ctx.doc.rocket().sourcing().get(id) != Some(*c)).map(|(id, c)| (*id, c.clone())).collect();
                if !changed.is_empty() {
                    ctx.doc.edit("Suggest cheapest parts", |r| {
                        for (id, choice) in &changed {
                            r.set_sourcing(*id, Some(choice.clone()));
                        }
                    });
                }
                self.clear_picks();
                let n = changed.len();
                ctx.notify(if n == 0 {
                    "Every part already has a source".to_string()
                } else {
                    format!("Chose products for {n} {}", if n == 1 { "part" } else { "parts" })
                });
            }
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
            Message::MarkOrdered => self.mark_ordered(ctx),
            Message::OpenUrl(url) => {
                if ctx.env.animate {
                    return worker::perform(move || bowshock_app_core::open::open(&url), |_| own(Message::Nothing));
                }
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
            Message::Nothing => {}
        }
        Task::none()
    }

    /// Moves the order's purchased lines into the inventory and points the choices at the owned items.
    fn mark_ordered(&mut self, ctx: &mut Ctx) {
        if let Some(why) = &self.inventory_error {
            ctx.notify(format!("The inventory is unreadable, not changing it: {why}"));
            return;
        }
        let (Some(d), Some(loaded)) = (self.derived(ctx), &self.loaded) else { return };
        let document = ctx.doc.path().map_or_else(|| ctx.doc.title(), |p| p.display().to_string());
        let backup = self.inventory.clone();
        let mut moved: Vec<(String, u64, Vec<PartId>)> = Vec::new();
        for line in &d.order.lines {
            let Some(product) = line.product.as_deref().and_then(|id| loaded.active.catalog().get(id)) else { continue };
            let pieces = line.qty * product.pack_qty.max(1);
            let item = self.inventory.receive(product, pieces, &document, &line.for_parts);
            moved.push((product.id.clone(), item, line.for_parts.clone()));
        }
        if moved.is_empty() {
            ctx.notify("Nothing to mark as ordered");
            return;
        }
        if let Some(path) = &self.paths.inventory {
            if let Err(e) = self.inventory.save(path) {
                self.inventory = backup;
                ctx.notify(format!("Could not save the inventory: {e}"));
                return;
            }
        }
        ctx.doc.edit("Mark parts ordered", |r| {
            for (product, item, parts) in &moved {
                for part in parts {
                    let Some(mut choice) = r.sourcing().get(part).cloned().filter(|c| c.product.as_deref() == Some(product.as_str())) else { continue };
                    choice.product = None;
                    choice.inventory = Some(*item);
                    r.set_sourcing(*part, Some(choice));
                }
            }
        });
        ctx.notify(format!("Marked {} lines as ordered; they are in your inventory", moved.len()));
    }
}
