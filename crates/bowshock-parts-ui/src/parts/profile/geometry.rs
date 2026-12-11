//! Geometry of the drawn parts: outlines, fins and hit shapes.

use super::*;

/// The upper outline of the airframe, nose tip to tail, m.
fn body_top(rocket: &Rocket) -> Vec<(f64, f64)> {
    let stations = rocket.stations();
    rocket.parts().iter().zip(&stations).flat_map(|(part, &z0)| part.kind.profile().into_iter().map(move |(z, r)| (z0 + z, r))).collect()
}

/// `top` closed round the axis.
fn mirrored(top: &[(f64, f64)]) -> Vec<(f64, f64)> {
    top.iter().copied().chain(top.iter().rev().map(|&(x, r)| (x, -r))).collect()
}

/// Each fin group's fin on the top side, m: `(id, polygon)`.
fn fins(rocket: &Rocket) -> Vec<(PartId, Vec<(f64, f64)>)> {
    rocket
        .radials()
        .iter()
        .filter(|r| r.kind.is_fin())
        .filter_map(|radial| {
            let outline = radial.kind.planform()?;
            let (z0, base) = (rocket.radial_station(radial)?, rocket.radial_base_radius(radial)?);
            Some((radial.id, outline.into_iter().map(|(z, h)| (z0 + z, base + h)).collect()))
        })
        .collect()
}

/// The drawing's extent: length (tail or fin trailing edge) and the largest height above the axis (body or fin tip), m.
pub(super) fn extents(rocket: &Rocket) -> (f64, f64) {
    let radius = body_top(rocket).iter().fold(0.0f64, |m, p| m.max(p.1));
    let fins = fins(rocket);
    let tip = fins.iter().flat_map(|(_, poly)| poly).fold(radius, |m, p| m.max(p.1));
    let tail = fins.iter().flat_map(|(_, poly)| poly).fold(rocket.length(), |m, p| m.max(p.0));
    (tail, tip)
}

/// Why an internal part does not fit its tube (past its end, wider than its bore), if it does not: the Build inspector's packing
/// rule.
fn misfit(rocket: &Rocket, id: PartId, outer: f64, units: UnitSystem) -> Option<String> {
    let part = rocket.internal(id)?;
    let parent = rocket.part(part.parent)?;
    let extent = part.kind.extent();
    let len = |m: f64| units::with_unit(m, Quantity::Length, units);
    let past = part.offset + extent - parent.kind.length();
    if !part.kind.may_overhang() && past > END_SLACK {
        return Some(format!("Past the tube's end by {}", len(past)));
    }
    let slack = if matches!(part.kind, InternalKind::Coupler { .. }) { COUPLER_SLACK } else { WIDE_SLACK };
    let bore = rocket.inner_diameter_at(part.parent, part.offset + extent / 2.0)?;
    (outer - bore > slack).then(|| format!("Too wide by {}", len(outer - bore)))
}

/// Every part of `rocket` as drawn in `layout`, in drawing order: airframe, fins, then internals.
pub(super) fn items(rocket: &Rocket, layout: &Layout, units: UnitSystem) -> Vec<Item> {
    let mut out = Vec::new();
    let stations = rocket.stations();
    for (i, part) in rocket.parts().iter().enumerate() {
        let z0 = stations[i];
        let top: Vec<(f64, f64)> = part.kind.profile().into_iter().map(|(z, r)| (z0 + z, r)).collect();
        let poly: Vec<Point> = mirrored(&top).into_iter().map(|p| layout.at(p)).collect();
        out.push(Item {
            id: part.id,
            look: Look::Airframe,
            bounds: bounds_of(poly.iter().copied()),
            polys: vec![poly],
            hit: None,
            station: z0,
            misfit: None,
            canopy: false,
            top: 1,
            name: part.display_name(),
            kind: format!("Airframe \u{b7} {}", part.kind.name().to_lowercase()),
        });
    }
    for (id, poly) in fins(rocket) {
        let top: Vec<Point> = poly.iter().map(|&p| layout.at(p)).collect();
        let bottom: Vec<Point> = poly.iter().map(|&(x, y)| layout.at((x, -y))).collect();
        let radial = rocket.radials().iter().find(|r| r.id == id);
        out.push(Item {
            id,
            look: Look::Fin,
            bounds: bounds_of(top.iter().copied()),
            polys: vec![top, bottom],
            hit: None,
            station: poly.iter().fold(f64::MAX, |m, p| m.min(p.0)),
            misfit: None,
            canopy: false,
            top: 1,
            name: radial.map_or_else(String::new, |r| r.display_name()),
            kind: format!("Fins \u{b7} {}", radial.map_or("fin set", |r| r.kind.name()).to_lowercase()),
        });
    }
    for part in rocket.internals() {
        let Some(resolved) = rocket.resolved(part.id) else { continue };
        let Some(index) = rocket.index_of(part.parent) else { continue };
        let z0 = stations[index] + part.offset;
        let (r, hole) = (resolved.outer_diameter / 2.0, (resolved.inner_diameter / 2.0).clamp(0.0, resolved.outer_diameter / 2.0));
        let (x0, x1) = (layout.x(z0), layout.x(z0 + resolved.length));
        let system = part.kind.system();
        let look = match part.kind {
            InternalKind::InnerTube { .. } | InternalKind::Coupler { .. } => Look::Walls(system),
            InternalKind::Bulkhead(_) | InternalKind::Parachute { .. } | InternalKind::Streamer { .. } => Look::Block(system),
            InternalKind::ShockCord { .. } => Look::Cord,
            _ => Look::Inert,
        };
        // Rings and bulkheads are thin: at least MIN_BAR along the axis, about their middle.
        let (x0, x1) = if (x1 - x0) < MIN_BAR && matches!(look, Look::Block(_)) {
            let mid = (x0 + x1) / 2.0;
            (mid - MIN_BAR / 2.0, mid + MIN_BAR / 2.0)
        } else {
            (x0, x1)
        };
        let (top, bottom) = (layout.axis - r as f32 * layout.scale, layout.axis + r as f32 * layout.scale);
        let outer = Rectangle { x: x0, y: top, width: (x1 - x0).max(1.0), height: (bottom - top).max(1.0) };
        let mut polys = match look {
            Look::Walls(_) | Look::Block(_) if hole > 0.0 => {
                // Two walls, each at least 2 px thick.
                let wall = (((r - hole) as f32) * layout.scale).max(2.0);
                vec![rect_poly(Rectangle { height: wall, ..outer }), rect_poly(Rectangle { y: outer.y + outer.height - wall, height: wall, ..outer })]
            }
            _ => vec![rect_poly(outer)],
        };
        // A cup is one piece: its sides stand aft of the disc, from the bore in to the mount's outer diameter.
        if let Some(cup) = rocket.bulkhead_cup(part.id) {
            let sides = Rectangle { x: x1, width: (layout.x(z0 + resolved.length + cup.depth) - x1).max(1.0), ..outer };
            let wall = (((r - cup.mount_diameter / 2.0).max(0.0) as f32) * layout.scale).max(2.0);
            polys.push(rect_poly(Rectangle { height: wall, ..sides }));
            polys.push(rect_poly(Rectangle { y: sides.y + sides.height - wall, height: wall, ..sides }));
        }
        let outer = bounds_of(polys.iter().flatten().copied());
        out.push(Item {
            id: part.id,
            look,
            polys,
            bounds: outer,
            hit: Some(at_least(outer, MIN_HIT)),
            station: z0,
            misfit: misfit(rocket, part.id, resolved.outer_diameter, units),
            canopy: matches!(part.kind, InternalKind::Parachute { .. }),
            top: 1,
            name: rocket.internal_label(part.id).unwrap_or_default(),
            kind: format!("{} \u{b7} {}", system.name(), rocket.internal_kind_label(part.id).unwrap_or_else(|| part.kind.name()).to_lowercase()),
        });
        // A bay's closures (or a bulkhead's cap): a bar each over the part, at its end and thickness, selectable as the discs they are
        // sourced as.
        for (id, disc) in bowshock_parts::require::closure_discs(rocket, part.id) {
            let (b0, b1) = (layout.x(z0 + disc.fore), layout.x(z0 + disc.aft));
            let (b0, b1) = if (b1 - b0) < MIN_BAR { ((b0 + b1) / 2.0 - MIN_BAR / 2.0, (b0 + b1) / 2.0 + MIN_BAR / 2.0) } else { (b0, b1) };
            let half = disc.diameter as f32 / 2.0 * layout.scale;
            let bar = Rectangle { x: b0, y: layout.axis - half, width: b1 - b0, height: (2.0 * half).max(1.0) };
            out.push(Item {
                id,
                look: Look::Block(system),
                polys: vec![rect_poly(bar)],
                bounds: bar,
                hit: Some(at_least(bar, MIN_HIT)),
                station: z0 + disc.fore,
                misfit: None,
                canopy: false,
                top: 1,
                name: bowshock_parts::require::closure_label(rocket, id),
                kind: format!("{} \u{b7} bulkhead", system.name()),
            });
        }
        // The rods of a bay (one item for all of them, each a thin bar at its height in this view) and each end's or face's bolt, outside
        // its disc.
        let pieces = if part.kind.bay().is_some() { rocket.bay_pieces(part.id) } else { rocket.bulkhead_pieces(part.id) };
        let rods: Vec<Vec<Point>> = pieces
            .iter()
            .filter(|p| p.kind == PieceKind::Rod)
            .map(|rod| {
                let thick = (rod.diameter as f32 * layout.scale).max(2.0);
                let y = layout.axis - (rod.axis_offset * rod.angle.cos()) as f32 * layout.scale;
                let (b0, b1) = (layout.x(z0 + rod.fore), layout.x(z0 + rod.aft));
                rect_poly(Rectangle { x: b0, y: y - thick / 2.0, width: (b1 - b0).max(1.0), height: thick })
            })
            .collect();
        if let Some(rod) = pieces.iter().find(|p| p.kind == PieceKind::Rod) {
            let id = bay_fitting_id(part.id, BayFitting::Rods);
            out.push(Item {
                id,
                look: Look::Rod(system),
                bounds: bounds_of(rods.iter().flatten().copied()),
                polys: rods,
                hit: None,
                station: z0 + rod.fore,
                misfit: None,
                canopy: false,
                top: 1,
                name: fitting_label(rocket, id),
                kind: format!("{} \u{b7} threaded rod", system.name()),
            });
        }
        for side in Face::ALL {
            let id = bay_fitting_id(part.id, BayFitting::Hardware(side));
            let Some(bolt) = pieces.iter().find(|p| p.side == Some(side) && matches!(p.kind, PieceKind::UBolt | PieceKind::Eyebolt)) else { continue };
            let half = bolt.diameter as f32 / 2.0 * layout.scale;
            // Off the axis on a ring, in the middle of its width.
            let centre = layout.axis - bolt.axis_offset as f32 * layout.scale;
            let (b0, b1) = (layout.x(z0 + bolt.fore), layout.x(z0 + bolt.aft));
            let bar = Rectangle { x: b0, y: centre - half, width: (b1 - b0).max(1.0), height: (2.0 * half).max(1.0) };
            out.push(Item {
                id,
                look: Look::Block(system),
                polys: vec![rect_poly(bar)],
                bounds: bar,
                hit: Some(at_least(bar, MIN_HIT)),
                station: z0 + bolt.fore,
                misfit: None,
                canopy: false,
                top: 1,
                name: fitting_label(rocket, id),
                kind: format!("{} \u{b7} {}", system.name(), if bolt.kind == PieceKind::Eyebolt { "eyebolt" } else { "u-bolt" }),
            });
        }
    }
    out
}
