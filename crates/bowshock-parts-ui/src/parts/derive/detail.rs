//! The detail card of the selected part, and the candidate table's columns and cells.

use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn detail(
    inputs: &Inputs,
    need: &Need,
    choices: &Choices,
    owned: &[CatalogPart],
    order: &Order,
    flats: &plan::Flats,
    fctx: &Context,
    target: Option<Target>,
    design: Option<&Numbers>,
) -> Detail {
    let ctx = inputs.ctx;
    let u = ctx.settings.units;
    let rocket = ctx.doc.rocket();
    let choice = choices.get(&need.part);
    let method = plan::method_for(&need.kind, choice);
    let own = order.own_stock.iter().find(|g| g.owners.contains(&need.part));
    let mode = match method {
        _ if plan::is_local(&need.kind) => ListMode::Local,
        Some(Method::Cut) if own.is_some() => ListMode::OwnStock,
        Some(Method::Cut) => ListMode::Sheets,
        Some(Method::Print) => ListMode::Print,
        _ => ListMode::Products,
    };
    let label_of = |part: PartId| name_of(rocket, part);
    let design_rate = ctx.physics.flight().and_then(|f| f.descent_rates.iter().find(|(name, _)| *name == need.label).map(|r| r.1));
    let chosen = choice.and_then(chosen_id);
    let source = chosen.as_deref().map(|id| {
        let name = |row: &CatalogPart| {
            let (title, variant) = title_of(row);
            let store = vendor_name(&row.vendor);
            match variant {
                Some(v) => format!("{title} \u{b7} {v} \u{b7} {store}"),
                None => format!("{title} \u{b7} {store}"),
            }
        };
        inputs
            .catalog
            .get(id)
            .or_else(|| owned.iter().find(|p| p.id == id))
            .map(name)
            .or_else(|| carried_product(rocket, id).as_ref().map(name))
            .unwrap_or_else(|| format!("Unavailable product ({id})"))
    });
    let mut detail = Detail {
        part: need.part,
        label: need.label.clone(),
        requirement: requirement(&need.kind, u),
        system: system_of(rocket, need.part),
        mode,
        method,
        manufacture: (plan::manufacture_methods(&need.kind), plan::manufacture_default(&need.kind)),
        print: choice.map_or_else(PrintOptions::default, |c| c.print),
        body: match need.kind {
            NeedKind::Nose { .. } | NeedKind::Transition { .. } => rocket.part(need.part).map(|p| BodyInfo {
                nose: matches!(need.kind, NeedKind::Nose { .. }),
                shoulders: [true, false].into_iter().any(|aft| rocket.shoulder(need.part, aft).is_some_and(|s| s.is_some())),
                wall: p.thickness,
            }),
            _ => None,
        },
        columns: Vec::new(),
        rows: Vec::new(),
        total: 0,
        near: 0,
        target,
        material: plan::flat_material(&need.kind).map_or_else(String::new, material_name),
        pieces: flats.get(&need.part).map_or(0, Vec::len),
        shares: Vec::new(),
        chosen,
        source,
        design_rate,
        packing: packing(rocket, need.part).filter(|p| p.wide > 1e-6 || p.past_end > 1e-6),
        any_sheet: false,
        premade: 0,
        thickness: String::new(),
        ask: plan::shopping(&need.kind).map_or_else(String::new, |(title, qty)| format!("{qty} \u{d7} {title}")),
        components: Vec::new(),
        materials: Vec::new(),
        unlisted: 0,
    };
    let len_unit = units::len_unit(u);

    match mode {
        ListMode::Products => {
            let found: Vec<Candidate> = fit::candidates(need, inputs.catalog, owned, inputs.filter, choices, fctx)
                .into_iter()
                .filter(|c| matches_search(c.part, inputs.search))
                .collect();
            // The materials on offer are those of what the search leaves; the ones picked that this list lacks are not applied.
            let counts = search::material_counts(found.iter().map(|c| c.part));
            let active = search::active_materials(inputs.materials, &counts);
            detail.materials =
                counts.into_iter().map(|(key, count)| MaterialOption { name: material_name(&key), on: active.contains(&key), key, count }).collect();
            detail.materials.sort_by(|a, b| a.name.cmp(&b.name));
            detail.unlisted = if active.is_empty() { 0 } else { found.iter().filter(|c| search::material_of(c.part).is_none()).count() };
            let cands: Vec<Candidate> = found.into_iter().filter(|c| search::matches_materials(c.part, &active)).collect();
            detail.total = cands.len();
            detail.near = cands.iter().filter(|c| c.near).count();
            let shown = &cands[..cands.len().min(MAX_ROWS)];
            detail.columns = columns(need, shown, u);
            let design_warnings: Vec<String> =
                ctx.physics.warnings_for(rocket, ctx.physics.balance()).into_iter().filter(|w| w.level != HealthLevel::Ok).map(|w| w.message).collect();
            for (i, c) in shown.iter().enumerate() {
                let (title, variant) = title_of(c.part);
                let mut row = CandRow {
                    id: c.part.id.clone(),
                    title,
                    variant,
                    store: vendor_name(&c.part.vendor).to_string(),
                    url: c.part.url.clone(),
                    price: (c.part.vendor != "owned").then_some(c.cost.total),
                    rate: c.rate,
                    cut: c.cost.cut.as_ref().map(|p| cut_words(p, u)),
                    warnings: c.warnings.clone(),
                    near: c.near,
                    exact: c.deltas.is_empty(),
                    ..CandRow::default()
                };
                if i < BALANCED_ROWS {
                    let applied = apply(rocket, need.part, c.part);
                    if let (Some(now), Some(b)) = (design, ctx.physics.balance_of(&applied)) {
                        row.dmass = Some(b.mass - now.mass);
                        row.dmargin = Some(b.margin_cal - now.margin);
                        for w in ctx.physics.warnings_for(&applied, Some(&b)) {
                            if w.level != HealthLevel::Ok && !design_warnings.contains(&w.message) {
                                row.warnings.push(w.message);
                            }
                        }
                    }
                }
                row.cells = cells(need, c, &row, &detail.columns, target, u);
                detail.rows.push(row);
            }
        }
        ListMode::Sheets => {
            detail.columns = vec![
                Column { title: format!("Sheet {len_unit}"), width: 112.0, num: true },
                Column { title: "Sheets".to_string(), width: 52.0, num: true },
                Column { title: "Material".to_string(), width: 112.0, num: false },
            ];
            let thickness = match &need.kind {
                NeedKind::Fins { thickness, .. } | NeedKind::Ring { thickness, .. } | NeedKind::Bulkhead { thickness, .. } => *thickness,
                _ => 0.0,
            };
            let material = plan::flat_material(&need.kind);
            let boxes = flats.get(&need.part).cloned().unwrap_or_default();
            let options = sheet::options(material, thickness, inputs.catalog, owned);
            detail.any_sheet = !options.is_empty();
            detail.thickness = format!("{} {len_unit}", len(thickness, u));
            let mut rows: Vec<(f64, CandRow)> = Vec::new();
            for row in options {
                let is_owned = row.vendor == "owned";
                let allowed = is_owned
                    || (inputs.filter.vendors.as_ref().is_none_or(|v| v.contains(&row.vendor))
                        && !(inputs.filter.in_stock_only && row.available == Some(false)));
                if !allowed || boxes.is_empty() || !matches_search(row, inputs.search) {
                    continue;
                }
                let Some((option, sheets, cost)) = sheet::best_of(&[row], &boxes) else { continue };
                let (w, h) = option.size;
                let (title, variant) = title_of(row);
                rows.push((
                    cost,
                    CandRow {
                        id: row.id.clone(),
                        title,
                        variant,
                        store: vendor_name(&row.vendor).to_string(),
                        url: row.url.clone(),
                        price: (!is_owned).then_some(cost),
                        cells: vec![
                            Cell::plain(format!("{} \u{d7} {}", len(w, u), len(h, u))),
                            Cell::plain(sheets.len().to_string()),
                            Cell::plain(row.material.as_deref().map_or_else(|| "sheet".to_string(), material_name)),
                        ],
                        exact: true,
                        ..CandRow::default()
                    },
                ));
            }
            rows.sort_by(|a, b| a.0.total_cmp(&b.0));
            detail.total = rows.len();
            detail.rows = rows.into_iter().take(MAX_ROWS).map(|r| r.1).collect();
            if let Some(l) = order.sheet_layouts.iter().find(|l| l.group.owners.contains(&need.part)) {
                detail.shares = shares_of(&l.group, need.part, &label_of);
            }
        }
        ListMode::OwnStock => {
            if let Some(g) = own {
                detail.thickness = format!("{} {len_unit}", len(g.thickness, u));
                detail.shares = shares_of(g, need.part, &label_of);
            }
        }
        ListMode::Local | ListMode::Bay | ListMode::Print => {}
    }
    detail.premade = fit::candidates(need, inputs.catalog, owned, inputs.filter, choices, fctx).iter().filter(|c| !c.near).count();
    detail
}

/// The columns between the product and the price, for the candidates `shown` of `need`.
pub(super) fn columns(need: &Need, shown: &[Candidate], u: UnitSystem) -> Vec<Column> {
    let len_unit = units::len_unit(u);
    let num = |title: String, width: f32| Column { title, width, num: true };
    match need.kind {
        NeedKind::Chute { .. } => {
            let mut cols = vec![num(format!("Size {len_unit}"), NUM_W), num(format!("Rate {}", Quantity::Velocity.unit_for(u).symbol), NUM_W)];
            if shown.iter().any(|c| c.part.dims.packed_diameter_m.is_some()) {
                cols.push(num(format!("Packed {len_unit}"), NUM_W));
            }
            cols.push(num(format!("\u{394} mass {}", Quantity::Mass.unit_for(u).symbol), NUM_W + 8.0));
            cols
        }
        NeedKind::Tube { .. } | NeedKind::InnerTube { .. } => vec![
            num(format!("OD {len_unit}"), NUM_W + 16.0),
            num(format!("Wall {len_unit}"), NUM_W + 8.0),
            num(format!("Buy {len_unit}"), WIDE_W),
            Column { title: "Material".to_string(), width: WIDE_W, num: false },
        ],
        _ => {
            let mut whats: Vec<&'static str> = Vec::new();
            for c in shown {
                for d in &c.deltas {
                    if !whats.contains(&d.what) {
                        whats.push(d.what);
                    }
                }
            }
            whats
                .into_iter()
                .map(|w| if w == "fins" { num("Fins".to_string(), 48.0) } else { num(format!("{} {len_unit}", delta_title(w)), NUM_W + 16.0) })
                .collect()
        }
    }
}

/// The cells of one candidate, in the order of `columns`.
pub(super) fn cells(need: &Need, c: &Candidate, row: &CandRow, columns: &[Column], target: Option<Target>, u: UnitSystem) -> Vec<Cell> {
    let lenc = |v: Option<f64>| Cell::plain(v.map_or_else(|| "\u{2014}".to_string(), |v| len(v, u)));
    match &need.kind {
        NeedKind::Chute { diameter, .. } => {
            let mut out = vec![{
                let mut cell = lenc(c.part.dims.chute_diameter_m);
                cell.note = c.part.dims.chute_diameter_m.and_then(|d| signed_len(d - diameter, u));
                cell
            }];
            let speed = Quantity::Velocity.unit_for(u);
            out.push(match c.rate {
                Some((r, estimated)) => Cell {
                    text: format!("{}{:.*}", if estimated { "~" } else { "" }, speed.decimals.min(1), speed.from_si(r)),
                    note: None,
                    warn: target.is_some_and(|t| r < t.band.0 - 1e-9 || r > t.band.1 + 1e-9),
                },
                None => Cell::plain("\u{2014}"),
            });
            if columns.len() == 4 {
                out.push(lenc(c.part.dims.packed_diameter_m));
            }
            out.push(Cell::plain(row.dmass.map_or_else(|| "\u{2014}".to_string(), |d| signed_mass(d, u))));
            out
        }
        NeedKind::Tube { od, wall, .. } | NeedKind::InnerTube { od, wall, .. } => {
            let p = c.part;
            let mut odc = lenc(p.dims.od_m);
            odc.note = p.dims.od_m.and_then(|o| signed_len(o - od, u));
            odc.warn = c.near;
            let w = dim_of(p, "wall");
            let mut wc = lenc(w);
            wc.note = w.and_then(|w| signed_len(w - wall, u));
            vec![
                odc,
                wc,
                Cell::plain(row.cut.clone().unwrap_or_else(|| "\u{2014}".to_string())),
                Cell::plain(p.material.as_deref().map_or_else(|| "\u{2014}".to_string(), material_name)),
            ]
        }
        _ => columns
            .iter()
            .map(|col| {
                let what = ["od", "id", "wall", "length", "thickness", "diameter", "packed", "width", "fins"]
                    .into_iter()
                    .find(|w| col.title == "Fins" && *w == "fins" || col.title.starts_with(&format!("{} ", delta_title(w))))
                    .unwrap_or("length");
                let value = dim_of(c.part, what);
                let delta = c.deltas.iter().find(|d| d.what == what);
                if what == "fins" {
                    return Cell::plain(value.map_or_else(|| "\u{2014}".to_string(), |v| format!("{v:.0}")));
                }
                let mut cell = lenc(value);
                cell.note = delta.and_then(|d| signed_len(d.product - d.design, u));
                cell.warn = c.near && matches!(what, "od" | "id");
                cell
            })
            .collect(),
    }
}
