//! Which catalog products meet a [`Need`], ranked.

use std::collections::{BTreeMap, BTreeSet};

use bowshock_model::{NoseShape, PartId};

use crate::apply::nose_shape_from;
use crate::catalog::Category;
use crate::catalog::{Catalog, CatalogPart};
use crate::cutting::{self, CutPlan};
use crate::descent;
use crate::require::{Need, NeedKind};
use crate::Choices;

/// Diameter tolerance of tube and nose matches, m.
pub const TOL: f64 = 0.0005;
/// How far a near miss may be off in diameter, as a fraction of the diameter (a 3 in tube: about 4 mm).
pub const NEAR: f64 = 0.05;
/// Score offset that sorts every near miss after every exact match.
const NEAR_LAST: f64 = 1e13;

/// One product that meets a need.
#[derive(Clone, Debug)]
pub struct Candidate<'c> {
    /// The product (an owned item is a synthetic row with vendor `owned`, see [`crate::inventory`]).
    pub part: &'c CatalogPart,
    pub cost: Cost,
    /// Design value vs product value of every dimension that differs.
    pub deltas: Vec<Delta>,
    /// Descent rate under this canopy, m/s, and whether its Cd is estimated (chutes and streamers only).
    pub rate: Option<(f64, bool)>,
    /// Lower is better.
    pub score: f64,
    pub warnings: Vec<String>,
    /// Close but not within the fit rule's tolerance (a diameter off by up to [`NEAR`]): usable only by moving the design to it.
    pub near: bool,
}

/// What a candidate costs for this need.
#[derive(Clone, Debug, PartialEq)]
pub struct Cost {
    /// US dollars (0 for owned items).
    pub total: f64,
    /// The cut plan of a tube need.
    pub cut: Option<CutPlan>,
}

/// One dimension where design and product differ.
#[derive(Clone, Debug, PartialEq)]
pub struct Delta {
    pub what: &'static str,
    pub design: f64,
    pub product: f64,
}

/// Which rows are considered at all.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter {
    /// Only these vendors (`None`: all).
    pub vendors: Option<BTreeSet<String>>,
    pub in_stock_only: bool,
}

/// What ranking needs that only the app can compute (physics): per chute/streamer need, the descended mass and the target band.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Context {
    pub descent: BTreeMap<PartId, crate::descent::Descent>,
}

/// Offset that sorts every owned item before any catalog row.
const OWNED_FIRST: f64 = -1e12;
/// Largest price counted in a score, so a price never outweighs the ranking criterion before it.
const PRICE_CAP: f64 = 9999.0;
/// Diameter tolerance of rings, bulkheads and chute bays, m.
const TOL_FLAT: f64 = 0.001;

fn is_owned(p: &CatalogPart) -> bool {
    p.vendor == "owned"
}

fn price(p: &CatalogPart) -> f64 {
    p.price_usd.unwrap_or(0.0).min(PRICE_CAP)
}

fn delta(out: &mut Vec<Delta>, what: &'static str, design: f64, product: Option<f64>) {
    if let Some(product) = product.filter(|p| (p - design).abs() > 1e-6) {
        out.push(Delta { what, design, product });
    }
}

/// The wall of a tube row: `wall_m`, else half of od − id.
fn wall_of(p: &CatalogPart) -> Option<f64> {
    p.dims.wall_m.or_else(|| Some((p.dims.od_m? - p.dims.id_m?) / 2.0))
}

/// The inner diameter of a tube row: `id_m`, else od − 2·wall.
fn bore_of(p: &CatalogPart) -> Option<f64> {
    p.dims.id_m.or_else(|| Some(p.dims.od_m? - 2.0 * p.dims.wall_m?))
}

fn within(value: Option<f64>, target: f64, tol: f64) -> bool {
    value.is_some_and(|v| (v - target).abs() <= tol)
}

/// A candidate with no cost plan or rate.
fn plain(part: &CatalogPart, base: f64, deltas: Vec<Delta>) -> Candidate<'_> {
    let owned = is_owned(part);
    Candidate {
        part,
        cost: Cost { total: if owned { 0.0 } else { part.price_usd.unwrap_or(0.0) }, cut: None },
        deltas,
        rate: None,
        score: base + if owned { OWNED_FIRST } else { 0.0 },
        warnings: Vec::new(),
        near: false,
    }
}

/// Whether `shape` is the family a catalog `nose_shape` name stands for.
fn shape_matches(shape: NoseShape, name: Option<&str>) -> bool {
    let Some(want) = name.and_then(nose_shape_from) else {
        return false;
    };
    std::mem::discriminant(&want) == std::mem::discriminant(&shape)
}

/// The tube products that meet a tube-like need (outer diameter within `tol`), one candidate per product family.
fn tubes<'c>(od: f64, wall: f64, length: f64, motor_mm: Option<u32>, tol: f64, rows: &[&'c CatalogPart]) -> Vec<Candidate<'c>> {
    let mut families: BTreeMap<String, Vec<&'c CatalogPart>> = BTreeMap::new();
    for p in rows.iter().copied() {
        let fits = match p.dims.od_m {
            Some(o) => (o - od).abs() <= tol,
            None => p.category == Category::MotorTube && motor_mm.is_some() && p.dims.motor_mm == motor_mm,
        };
        if fits {
            // Each owned item is its own family: it is cut from alone.
            let key = if is_owned(p) { p.id.clone() } else { p.product_key().to_string() };
            families.entry(key).or_default().push(p);
        }
    }
    let mut out = Vec::new();
    for variants in families.values() {
        let mut unlisted = false;
        let stocks: Vec<(f64, f64)> = variants
            .iter()
            .map(|p| {
                unlisted |= p.dims.length_m.is_none();
                (p.dims.length_m.unwrap_or(length), if is_owned(p) { 0.0 } else { p.price_usd.unwrap_or(0.0) })
            })
            .collect();
        let Some(plan) = cutting::cut(&[length], &stocks, cutting::KERF) else {
            continue;
        };
        let Some(&(stock, _, _)) = plan.bought.first() else {
            continue;
        };
        let bought_price = plan.bought[0].1;
        let part = variants.iter().zip(&stocks).find(|(_, s)| (s.0 - stock).abs() < 1e-9 && (s.1 - bought_price).abs() < 1e-9).map_or(variants[0], |(p, _)| *p);
        let mut deltas = Vec::new();
        delta(&mut deltas, "od", od, part.dims.od_m);
        delta(&mut deltas, "wall", wall, wall_of(part));
        let wall_diff = wall_of(part).map_or(0.0, |w| (w - wall).abs());
        let mut c = plain(part, plan.total + wall_diff * 10.0, deltas);
        c.cost = Cost { total: plan.total, cut: Some(plan) };
        if part.dims.length_m.is_none() {
            c.warnings.push("length not listed".into());
        }
        out.push(c);
    }
    out
}

/// The products that meet `need`, owned items first, sorted ascending by score; then the near misses (see [`Candidate::near`]),
/// closest first, for needs matched by diameter.
pub fn candidates<'c>(need: &Need, catalog: &'c Catalog, owned: &'c [CatalogPart], filter: &Filter, chosen: &Choices, ctx: &Context) -> Vec<Candidate<'c>> {
    let rows: Vec<&'c CatalogPart> = catalog
        .parts
        .iter()
        .chain(owned)
        .filter(|p| {
            is_owned(p)
                || (p.price_usd.is_some()
                    && filter.vendors.as_ref().is_none_or(|v| v.contains(&p.vendor))
                    && !(filter.in_stock_only && p.available == Some(false)))
        })
        .collect();
    let mut out = matching(need, catalog, owned, &rows, chosen, ctx, false);
    out.sort_by(|a, b| a.score.total_cmp(&b.score));
    let diameter = match &need.kind {
        NeedKind::Tube { od, .. } | NeedKind::InnerTube { od, .. } | NeedKind::Nose { od, .. } | NeedKind::Coupler { od, .. } => Some(*od),
        NeedKind::Ring { od, .. } | NeedKind::Bulkhead { od, .. } => Some(*od),
        NeedKind::Transition { fore, aft, .. } => Some(fore.max(*aft)),
        _ => None,
    };
    if let Some(diameter) = diameter {
        let exact: BTreeSet<&str> = out.iter().map(|c| c.part.id.as_str()).collect();
        let mut near: Vec<Candidate<'c>> = matching(need, catalog, owned, &rows, chosen, ctx, true)
            .into_iter()
            .filter(|c| !exact.contains(c.part.id.as_str()))
            .map(|mut c| {
                let off = c.deltas.iter().filter(|d| matches!(d.what, "od" | "id")).map(|d| (d.product - d.design).abs()).fold(0.0, f64::max);
                c.near = true;
                c.score = NEAR_LAST + off / diameter * 1e9 + c.score.clamp(0.0, 1e8);
                c
            })
            .collect();
        near.sort_by(|a, b| a.score.total_cmp(&b.score));
        out.extend(near);
    }
    out
}

/// The products that meet `need`; with `near`, the diameter tolerances widen to [`NEAR`] of the diameter.
fn matching<'c>(
    need: &Need,
    catalog: &'c Catalog,
    owned: &'c [CatalogPart],
    rows: &[&'c CatalogPart],
    chosen: &Choices,
    ctx: &Context,
    near: bool,
) -> Vec<Candidate<'c>> {
    let tol = |diameter: f64, base: f64| if near { (diameter * NEAR).max(base) } else { base };
    let of = |cats: &[Category]| rows.iter().copied().filter(|p| cats.contains(&p.category)).collect::<Vec<_>>();
    match &need.kind {
        NeedKind::Tube { od, wall, length, .. } => tubes(*od, *wall, *length, None, tol(*od, TOL), &of(&[Category::BodyTube])),
        NeedKind::InnerTube { od, wall, length, motor_mm, .. } => {
            tubes(*od, *wall, *length, *motor_mm, tol(*od, TOL), &of(&[Category::MotorTube, Category::BodyTube]))
        }
        NeedKind::Nose { od, length, shape } => of(&[Category::NoseCone])
            .into_iter()
            .filter(|p| within(p.dims.od_m, *od, tol(*od, TOL)))
            .map(|p| {
                let mismatch = f64::from(!shape_matches(*shape, p.dims.nose_shape.as_deref()));
                let len_rank = p.dims.length_m.map_or(2.0, |l| (l - length).abs().min(1.0));
                let mut deltas = Vec::new();
                delta(&mut deltas, "od", *od, p.dims.od_m);
                delta(&mut deltas, "length", *length, p.dims.length_m);
                plain(p, mismatch * 1e9 + len_rank * 1e4 + price(p), deltas)
            })
            .collect(),
        NeedKind::Transition { fore, aft, length } => of(&[Category::Transition])
            .into_iter()
            .filter(|p| within(p.dims.fore_od_m, *fore, tol(*fore, TOL)) && within(p.dims.aft_od_m, *aft, tol(*aft, TOL)))
            .map(|p| {
                let mut deltas = Vec::new();
                delta(&mut deltas, "length", *length, p.dims.length_m);
                plain(p, price(p), deltas)
            })
            .collect(),
        NeedKind::Coupler { od, wall, length } => {
            let tube_bore = need
                .parent
                .and_then(|t| chosen.get(&t))
                .and_then(|c| c.product.as_deref())
                .and_then(|id| catalog.get(id).or_else(|| owned.iter().find(|o| o.id == id)))
                .and_then(bore_of)
                .unwrap_or(od - 2.0 * wall);
            of(&[Category::Coupler])
                .into_iter()
                .filter(|p| {
                    let slack = if near { tube_bore * NEAR } else { 0.0 };
                    p.dims.od_m.is_some_and(|o| o >= tube_bore - 0.0005 - slack && o <= tube_bore + 0.0001 + slack)
                })
                .map(|p| {
                    let mut deltas = Vec::new();
                    delta(&mut deltas, "od", *od, p.dims.od_m);
                    delta(&mut deltas, "length", *length, p.dims.length_m);
                    plain(p, price(p), deltas)
                })
                .collect()
        }
        // A ring drilled for a cluster's tubes is cut to the design: no catalogue ring has its holes.
        NeedKind::Ring { holes, .. } if *holes > 1 => Vec::new(),
        NeedKind::Ring { od, id, thickness, .. } => of(&[Category::CenteringRing])
            .into_iter()
            .filter(|p| within(p.dims.od_m, *od, tol(*od, TOL_FLAT)) && within(Some(p.dims.id_m.unwrap_or(0.0)), *id, tol(*id, TOL_FLAT)))
            .map(|p| {
                let mut deltas = Vec::new();
                delta(&mut deltas, "od", *od, p.dims.od_m);
                delta(&mut deltas, "id", *id, p.dims.id_m);
                delta(&mut deltas, "thickness", *thickness, p.dims.thickness_m);
                plain(p, price(p), deltas)
            })
            .collect(),
        NeedKind::Bulkhead { od, thickness, .. } => of(&[Category::Bulkhead])
            .into_iter()
            .filter(|p| within(p.dims.od_m, *od, tol(*od, TOL_FLAT)))
            .map(|p| {
                let mut deltas = Vec::new();
                delta(&mut deltas, "od", *od, p.dims.od_m);
                delta(&mut deltas, "thickness", *thickness, p.dims.thickness_m);
                plain(p, price(p), deltas)
            })
            .collect(),
        NeedKind::Fins { .. } | NeedKind::Chute { .. } | NeedKind::Streamer { .. } | NeedKind::ShockCord { .. } if near => Vec::new(),
        NeedKind::Fins { count, .. } => of(&[Category::FinSet])
            .into_iter()
            .filter(|p| p.dims.fin_count.is_none_or(|c| c >= *count))
            .map(|p| {
                let mut deltas = Vec::new();
                delta(&mut deltas, "fins", f64::from(*count), p.dims.fin_count.map(f64::from));
                plain(p, price(p), deltas)
            })
            .collect(),
        NeedKind::Chute { diameter, packed_diameter, drogue, bore, .. } => {
            let cats: &[Category] = if *drogue { &[Category::Drogue, Category::Parachute] } else { &[Category::Parachute] };
            let desc = ctx.descent.get(&need.part);
            of(cats)
                .into_iter()
                .filter(|p| p.dims.chute_diameter_m.is_some() && !matches!((p.dims.packed_diameter_m, bore), (Some(pd), Some(b)) if pd > *b))
                .map(|p| {
                    let d = p.dims.chute_diameter_m.unwrap_or(*diameter);
                    let mut deltas = Vec::new();
                    delta(&mut deltas, "diameter", *diameter, Some(d));
                    delta(&mut deltas, "packed", *packed_diameter, p.dims.packed_diameter_m);
                    let mut c = plain(p, 0.0, deltas);
                    if let Some(de) = desc {
                        let (cd, estimated) = descent::cd_of(&p.dims);
                        let r = descent::rate(de.mass, d, cd);
                        c.rate = Some((r, estimated));
                        c.score += descent::rank(r, de.target) * 1e4 + price(p);
                        if r > de.target.1 {
                            c.warnings.push(format!("descent {r:.1} m/s is over the {:.1} m/s target", de.target.1));
                        }
                        if p.dims.rated_mass_kg.is_some_and(|m| m < de.mass) {
                            c.warnings.push(format!("rated for {:.2} kg, descends {:.2} kg", p.dims.rated_mass_kg.unwrap_or(0.0), de.mass));
                        }
                    } else {
                        c.score += (d - diameter).abs() * 1e4 + price(p);
                    }
                    c
                })
                .collect()
        }
        NeedKind::Streamer { length, width } => of(&[Category::Streamer])
            .into_iter()
            .map(|p| {
                let (dl, dw) = (p.dims.length_m.map_or(10.0, |l| (l - length).abs()), p.dims.width_m.map_or(10.0, |w| (w - width).abs()));
                let mut deltas = Vec::new();
                delta(&mut deltas, "length", *length, p.dims.length_m);
                delta(&mut deltas, "width", *width, p.dims.width_m);
                plain(p, (dl + dw) * 1e4 + price(p), deltas)
            })
            .collect(),
        NeedKind::ShockCord { length } => of(&[Category::ShockCord])
            .into_iter()
            .map(|p| {
                let dl = p.dims.length_m.map_or(10.0, |l| (l - length).abs());
                let mut deltas = Vec::new();
                delta(&mut deltas, "length", *length, p.dims.length_m);
                plain(p, dl * 1e4 + price(p), deltas)
            })
            .collect(),
        // No category of the catalog sells a bay's rods or hardware, or a cup: they are bought at a hardware store or made (see `plan::is_local`).
        NeedKind::Rod { .. } | NeedKind::Hardware { .. } | NeedKind::Cup { .. } => Vec::new(),
    }
}
