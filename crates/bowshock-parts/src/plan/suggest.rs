//! Sourcing suggestions and multi-vendor shipping consolidation.

use std::collections::BTreeSet;

use bowshock_model::PartId;

use super::{allows, boxes_of, flat_material, flat_thickness, is_flat, Settings, Sources};
use crate::catalog::CatalogPart;
use crate::fit::{self, Context, Filter};
use crate::inventory::parse_owned_id;
use crate::require::Need;
use crate::sheet;
use crate::{Choice, Choices, Method};

/// The most vendors considered when searching vendor sets (by how many needs they could serve).
const VENDOR_CAP: usize = 40;

/// How much worse (fit score) a candidate may rank than the best and still count as an equal fit when spreading lines over
/// vendors. A fit criterion adds at least 1e4 per unit and prices stay below 1e4, so this admits 0.1 unit of misfit.
const SAME_FIT: f64 = 1000.0;

/// A need's ranked candidates (best first).
struct Pool<'c> {
    part: PartId,
    lock: Option<String>,
    cands: Vec<fit::Candidate<'c>>,
}

/// The choices for every need that has none: the best candidate of each, then the cheapest spread over one to three vendors.
/// Existing product, owned and flat-method choices and vendor locks are kept; `excluded` vendors are never suggested.
pub fn suggest(needs: &[Need], chosen: &Choices, src: &Sources, filter: &Filter, ctx: &Context) -> Choices {
    let owned = src.inventory.to_parts();
    let mut out = chosen.clone();
    let mut fixed: BTreeSet<String> = BTreeSet::new();
    let mut pools: Vec<Pool> = Vec::new();

    for need in needs {
        let existing = chosen.get(&need.part);
        let keep = existing.is_some_and(|c| c.product.is_some() || c.inventory.is_some() || (allows(&need.kind, c.method) && c.method != Method::Buy));
        if keep {
            if let Some(row) = existing.and_then(|c| c.product.as_deref()).and_then(|id| src.catalog.get(id)) {
                fixed.insert(row.vendor.clone());
            }
            continue;
        }
        let lock = existing.and_then(|c| c.lock_vendor.clone());
        let cands: Vec<fit::Candidate> = fit::candidates(need, src.catalog, &owned, filter, chosen, ctx)
            .into_iter()
            .filter(|c| !c.near)
            .filter(|c| c.part.vendor == "owned" || (!src.settings.excluded.contains(&c.part.vendor) && lock.as_ref().is_none_or(|l| *l == c.part.vendor)))
            .collect();
        if let Some(flat_choice) = suggest_flat(need, &cands, &lock, src, &owned) {
            out.insert(need.part, flat_choice);
            continue;
        }
        if !cands.is_empty() {
            pools.push(Pool { part: need.part, lock, cands });
        }
    }

    for (pool, pick) in pools.iter().zip(consolidate(&pools, &fixed, src.settings)) {
        out.insert(pool.part, choice_for(pool.cands[pick].part, pool.lock.clone()));
    }
    out
}

fn suggest_flat(need: &Need, cands: &[fit::Candidate<'_>], lock: &Option<String>, src: &Sources<'_>, owned: &[CatalogPart]) -> Option<Choice> {
    if !is_flat(&need.kind) {
        return None;
    }
    if let Some(c) = cands.iter().find(|c| c.part.vendor == "owned") {
        return Some(choice_for(c.part, lock.clone()));
    }
    let boxes = boxes_of(need, src.flats);
    let thickness = flat_thickness(&need.kind).unwrap_or(0.0);
    let material = flat_material(&need.kind);
    // Own stock (wood): always cut from sheet; nothing to look up.
    if !sheet::priced(material) {
        return Some(Choice { method: Method::Cut, lock_vendor: lock.clone(), ..Choice::default() });
    }
    let rows: Vec<&CatalogPart> = sheet::options(material, thickness, src.catalog, owned)
        .into_iter()
        .filter(|r| r.vendor == "owned" || (!src.settings.excluded.contains(&r.vendor) && lock.as_ref().is_none_or(|l| *l == r.vendor)))
        .collect();
    if !boxes.is_empty() && sheet::best_of(&rows, &boxes).is_some() {
        return Some(Choice { method: Method::Cut, lock_vendor: lock.clone(), ..Choice::default() });
    }
    None
}

fn choice_for(part: &CatalogPart, lock_vendor: Option<String>) -> Choice {
    match parse_owned_id(&part.id) {
        Some(n) => Choice { method: Method::Buy, inventory: Some(n), lock_vendor, ..Choice::default() },
        None => Choice { method: Method::Buy, product: Some(part.id.clone()), lock_vendor, ..Choice::default() },
    }
}

/// The candidate each pool takes: the best-ranked one, unless taking each need's cheapest candidate among one to three vendors
/// (plus the `fixed` vendors, whose shipping is already due) costs less overall including shipping.
fn consolidate(pools: &[Pool], fixed: &BTreeSet<String>, settings: &Settings) -> Vec<usize> {
    let baseline: Vec<usize> = vec![0; pools.len()];
    let mut vendors: Vec<&str> = Vec::new();
    for pool in pools {
        for c in &pool.cands {
            if !vendors.contains(&c.part.vendor.as_str()) {
                vendors.push(c.part.vendor.as_str());
            }
        }
    }
    let index = |v: &str| vendors.iter().position(|x| *x == v).unwrap_or(0);
    // Per pool and vendor: the cheapest candidate that fits as well as the best one does (a chute in the target band stays in it).
    let mut best: Vec<Vec<Option<(f64, usize)>>> = Vec::with_capacity(pools.len());
    for pool in pools {
        let mut per = vec![None; vendors.len()];
        let eligible = eligible(pool);
        for (i, c) in pool.cands.iter().enumerate().filter(|(i, _)| eligible[*i]) {
            let slot = &mut per[index(&c.part.vendor)];
            if slot.is_none_or(|(cost, _)| c.cost.total < cost - 1e-9) {
                *slot = Some((c.cost.total, i));
            }
        }
        best.push(per);
    }
    let free: Vec<usize> = vendors.iter().enumerate().filter(|(_, v)| **v == "owned" || fixed.contains(**v)).map(|(i, _)| i).collect();
    let mut selectable: Vec<usize> = (0..vendors.len()).filter(|i| !free.contains(i)).collect();
    selectable.sort_by_key(|&v| (std::cmp::Reverse(best.iter().filter(|b| b[v].is_some()).count()), vendors[v]));
    selectable.truncate(VENDOR_CAP);
    let shipping: Vec<f64> = vendors.iter().map(|v| settings.shipping_for(v)).collect();

    let baseline_total = {
        let used: BTreeSet<usize> = pools.iter().map(|p| index(&p.cands[0].part.vendor)).filter(|v| !free.contains(v)).collect();
        pools.iter().map(|p| p.cands[0].cost.total).sum::<f64>() + used.iter().map(|&v| shipping[v]).sum::<f64>()
    };

    let mut winner: Option<(f64, usize, Vec<usize>)> = None;
    let mut try_set = |set: &[usize]| {
        let mut picks = Vec::with_capacity(pools.len());
        let mut used: BTreeSet<usize> = BTreeSet::new();
        let mut total = 0.0;
        for per in &best {
            let pick = free.iter().chain(set).filter_map(|&v| per[v].map(|(cost, i)| (cost, v, i))).min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((cost, v, i)) = pick else { return };
            total += cost;
            if !free.contains(&v) {
                used.insert(v);
            }
            picks.push(i);
        }
        total += used.iter().map(|&v| shipping[v]).sum::<f64>();
        if winner.as_ref().is_none_or(|w| (total, used.len()) < (w.0 - 1e-9, w.1)) {
            winner = Some((total, used.len(), picks));
        }
    };
    try_set(&[]);
    for (a, &va) in selectable.iter().enumerate() {
        try_set(&[va]);
        for (b, &vb) in selectable.iter().enumerate().skip(a + 1) {
            try_set(&[va, vb]);
            for &vc in selectable.iter().skip(b + 1) {
                try_set(&[va, vb, vc]);
            }
        }
    }
    match winner {
        Some((total, _, picks)) if total < baseline_total - 0.005 => picks,
        _ => baseline,
    }
}

/// Which candidates of a pool count as equally good fits as the best product (owned ones always do).
fn eligible(pool: &Pool) -> Vec<bool> {
    let owned = |c: &fit::Candidate| c.part.vendor == "owned";
    let best = pool.cands.iter().filter(|c| !owned(c)).map(|c| c.score).fold(f64::INFINITY, f64::min);
    pool.cands.iter().map(|c| owned(c) || c.score - best <= SAME_FIT).collect()
}
