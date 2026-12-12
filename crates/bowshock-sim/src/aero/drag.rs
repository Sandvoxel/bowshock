use super::fin::roll_factor;
use super::fin_lift::SUBSONIC_CP_POS;
use super::tables::{hemisphere_table, pressure_table};
use super::wing_theory::{LazyWing, Planform};
use super::{BodyCalc, FinCalc, Pressure};
use crate::vehicle::{BodyKind, BodySegment, FinPlanform, FinSet, NoseShape};
use std::f64::consts::PI;
/// `(Mach, f'(M, 0)/rad, f(M, 30 deg), f(M, 60 deg))` of Moore & Hymer's axial-force-at-AoA quartic (NSWCDD/TR-96/240 Table 1: body alone).
const AOA_BODY_ALONE: [(f64, f64, f64, f64); 13] = [
    (0.0, 0.31, -0.030, -1.00),
    (0.6, 0.31, -0.030, -1.00),
    (0.8, 0.31, -0.083, -1.00),
    (0.9, 0.31, -0.095, -0.81),
    (1.0, 0.40, -0.030, -0.54),
    (1.15, 0.67, 0.060, -0.36),
    (1.3, 0.65, 0.090, -0.27),
    (1.5, 0.63, 0.120, -0.04),
    (2.0, 0.49, 0.142, 0.19),
    (2.5, 0.29, 0.147, 0.24),
    (3.0, 0.20, 0.150, 0.30),
    (4.5, 0.18, 0.173, 0.38),
    (6.0, 0.16, 0.210, 0.40),
];

/// `(Mach, f'(M, 0)/rad, f(M, 30 deg), f(M, 60 deg))` for one fin set (AP09 section 2.7 Fig. 11; the printed `-.016` at M 0.6 between `-0.16` and `-0.160` is `-0.160`).
const AOA_BODY_TAIL: [(f64, f64, f64, f64); 15] = [
    (0.0, 0.20, -0.160, -0.79),
    (0.6, 0.20, -0.160, -0.66),
    (0.8, 0.15, -0.160, -0.46),
    (0.9, 0.12, -0.135, -0.38),
    (1.0, 0.120, -0.110, -0.26),
    (1.15, 0.160, -0.020, -0.18),
    (1.2, 0.186, 0.0, -0.12),
    (1.3, 0.200, 0.040, -0.06),
    (1.5, 0.258, 0.100, 0.06),
    (2.0, 0.330, 0.150, 0.20),
    (2.5, 0.350, 0.180, 0.28),
    (3.0, 0.346, 0.190, 0.30),
    (3.5, 0.325, 0.200, 0.32),
    (4.5, 0.230, 0.220, 0.33),
    (6.0, 0.180, 0.230, 0.34),
];

/// `(Mach, f'(M, 0)/rad, f(M, 30 deg), f(M, 60 deg))` for two or more fin sets (NSWCDD/TR-96/240 Table 3: wing-body-tail).
const AOA_WING_BODY_TAIL: [(f64, f64, f64, f64); 13] = [
    (0.0, 0.02, -0.48, -0.40),
    (0.6, 0.02, -0.40, -0.54),
    (0.8, 0.02, -0.37, -0.58),
    (0.9, 0.02, -0.35, -0.60),
    (1.0, 0.03, -0.33, -0.61),
    (1.15, 0.04, -0.30, -0.60),
    (1.3, 0.05, -0.27, -0.58),
    (1.5, 0.09, -0.23, -0.55),
    (2.0, 0.20, -0.12, -0.40),
    (2.5, 0.31, 0.0, -0.20),
    (3.0, 0.42, 0.11, 0.0),
    (3.5, 0.53, 0.22, 0.12),
    (4.5, 0.75, 0.41, 0.23),
];

/// Axial-force increment `CA(M, alpha) - CA0` on `A_ref` at `mach` and `alpha` (rad) for a vehicle with `lifting_sets` core fin sets and zero-alpha axial
/// force `ca0` (Moore & Hymer, NSWCDD/TR-96/240 eqs. 2-5 and AP09 section 2.7 Fig. 11; `CA(90 deg) = 0` so tail-first mirror symmetry has no jump there).
pub fn axial_force_increment(mach: f64, alpha: f64, lifting_sets: usize, ca0: f64) -> f64 {
    let a = alpha.abs();
    let a = if a > 0.5 * PI { PI - a } else { a };
    if a <= 1e-12 {
        return 0.0;
    }
    let table: &[(f64, f64, f64, f64)] = match lifting_sets {
        0 => &AOA_BODY_ALONE,
        1 => &AOA_BODY_TAIL,
        _ => &AOA_WING_BODY_TAIL,
    };
    let (fp0, f30, f60) = if lifting_sets >= 2 && mach > 4.5 {
        let t = ((mach - 4.5) / 1.5).clamp(0.0, 1.0);
        (0.75 + 0.05 * t, 0.41 + 0.04 * t, 0.23 + 0.03 * t)
    } else {
        let m = mach.clamp(table[0].0, table[table.len() - 1].0);
        let i = table.partition_point(|r| r.0 <= m).clamp(1, table.len() - 1);
        let ((m0, a0, b0, c0), (m1, a1, b1, c1)) = (table[i - 1], table[i]);
        let t = (m - m0) / (m1 - m0);
        (a0 + (a1 - a0) * t, b0 + (b1 - b0) * t, c0 + (c1 - c0) * t)
    };
    let h = PI / 6.0;
    let u = a / h;
    let c1 = h * fp0;
    let (r1, r2, r3) = (f30 - c1, 0.25 * f60 - 0.5 * c1, -ca0 / 9.0 - c1 / 3.0);
    let c4 = 0.5 * (r3 - 2.0 * r2 + r1);
    let c3 = (r2 - r1) - 3.0 * c4;
    let c2 = r1 - c3 - c4;
    u * (c1 + u * (c2 + u * (c3 + u * c4)))
}

/// Launch lug drag (Niskanen 2009 section 3.4.6): Darcy-Weisbach pressure drop
/// through the bore (Swamee-Jain friction factor) plus `0.7 (stagnation + base)` on the frontal ring.
pub(crate) fn lug_drag(re_per_m: f64, d_in: f64, inner_area: f64, frontal: f64, length: f64, eps: f64, stag: f64, base: f64, a_ref: f64) -> f64 {
    if re_per_m < 1e-3 {
        return 0.0;
    }
    let mut tube_cd = 0.0;
    if inner_area > 1e-12 && d_in > 0.0 {
        let re = (re_per_m * d_in).max(1.0);
        let f = 0.25 / (eps / (3.7 * d_in) + 5.74 / re.powf(0.9)).log10().powi(2);
        tube_cd = f * length / d_in;
    }
    (tube_cd * inner_area + 0.7 * (stag + base) * frontal) / a_ref
}

/// Drag coefficient of an infinite circular cylinder across the flow, on `d` times its length: Gaudet & Winter RAE TM Aero 1538 (1973) figs. 19-20, `C_D =
/// g(M) + 0.08 log10(Re_d)` from Mach 0.6 (read to 0.02); below, the subcritical 1.2 joined linearly in Mach (the Reynolds crisis is not modelled).
fn cylinder_cd(mach: f64, re_d: f64) -> f64 {
    const MACH: [f64; 17] = [0.6, 0.7, 0.8, 0.86, 0.94, 1.0, 1.06, 1.2, 1.26, 1.4, 1.6, 1.8, 2.0, 2.2, 2.5, 2.8, 3.2];
    const G: [f64; 17] = [0.98, 1.10, 0.95, 1.03, 1.69, 1.52, 1.40, 1.28, 1.15, 1.08, 1.02, 0.97, 0.94, 0.92, 0.90, 0.88, 0.89];
    let compressible = |m: f64| {
        let i = MACH.partition_point(|&x| x <= m).clamp(1, MACH.len() - 1);
        let t = ((m - MACH[i - 1]) / (MACH[i] - MACH[i - 1])).clamp(0.0, 1.0);
        G[i - 1] + (G[i] - G[i - 1]) * t + 0.08 * re_d.clamp(1e4, 1e6).log10()
    };
    if mach >= 0.6 {
        compressible(mach)
    } else {
        let t = ((mach - 0.2) / 0.4).clamp(0.0, 1.0);
        1.2 + (compressible(0.6) - 1.2) * t
    }
}

/// Rail button drag: a cylinder on a wall under a turbulent boundary layer (Gaudet & Winter, RAE TM Aero 1538, 1973), on `h d`: 0.65-0.77 of [`cylinder_cd`]
/// at `h = delta` (fig. 21), less `F(M, h/delta) cf` (eq. 6) for shorter, a layer/cylinder mix (eq. 7) for taller.
pub(super) fn button_drag(mach: f64, re_per_m: f64, station: f64, height: f64, diameter: f64, turbulent: f64, a_ref: f64) -> f64 {
    const MACH: [f64; 7] = [0.2, 0.5, 0.8, 1.05, 1.4, 2.2, 2.8];
    const AT_LAYER: [f64; 7] = [0.65, 0.69, 0.77, 0.79, 0.77, 0.72, 0.675];
    const CF_MEASURED: f64 = 0.0022;
    const DEPTH: [f64; 8] = [0.05, 0.1, 0.2, 0.3, 0.4, 0.6, 0.8, 1.0];
    const DEFECT_LOW_SPEED: [f64; 8] = [365.0, 300.0, 219.0, 165.0, 122.0, 69.0, 28.0, 0.0];
    const DEFECT_COMPRESSIBLE: [f64; 8] = [510.0, 480.0, 360.0, 283.0, 223.0, 125.0, 54.0, 0.0];
    let ref_area = height * diameter;
    if !(mach > 1e-9 && re_per_m > 0.0 && station > 0.0 && height > 0.0 && diameter > 0.0) {
        // no flow to measure the layer by: a button as tall as the layer in still air
        return 1.2 * AT_LAYER[0] * ref_area / a_ref;
    }
    let infinite = cylinder_cd(mach, re_per_m * diameter);
    let i = MACH.partition_point(|&m| m <= mach).clamp(1, MACH.len() - 1);
    let t = ((mach - MACH[i - 1]) / (MACH[i] - MACH[i - 1])).clamp(0.0, 1.0);
    let at_layer = infinite * (AT_LAYER[i - 1] + (AT_LAYER[i] - AT_LAYER[i - 1]) * t);
    let rex = re_per_m * station;
    let del = 0.37 * station / rex.powf(0.2);
    let cd = if height >= del {
        (del * at_layer + (height - del) * infinite) / height
    } else {
        let cf = ((2.0 * rex.max(1e5).log10() - 0.65).powf(-2.3) * turbulent).min(CF_MEASURED);
        let depth = height / del;
        let k = DEPTH.partition_point(|&x| x <= depth).clamp(1, DEPTH.len() - 1);
        let u = ((depth - DEPTH[k - 1]) / (DEPTH[k] - DEPTH[k - 1])).clamp(0.0, 1.0);
        let at = |f: &[f64; 8]| f[k - 1] + (f[k] - f[k - 1]) * u;
        let (low, high) = (at(&DEFECT_LOW_SPEED), at(&DEFECT_COMPRESSIBLE));
        let defect = low + (high - low) * ((mach - 0.2) / 0.6).clamp(0.0, 1.0);
        (at_layer - defect * cf).max(0.0)
    };
    cd * ref_area / a_ref
}

/// Largest afterbody slope of Stoney's equation: "less than about 15 deg; at or above this degree of convergence large discrepancies may be expected" (TR
/// R-100 p. 14). Steeper frusta keep Niskanen's rule, which treats the flow as separated.
const BOAT_TAIL_MAX_ANGLE: f64 = 15.0;

/// Pressure drag of a converging frustum on the reference area: from Mach 1.05 the characteristics drag of the afterbody (`supersonic`, held at Mach 1.2
/// below it) or Stoney's equation (NASA TR R-100 eq. 1; `share`), below Mach 0.95 Niskanen's rule (eq. 3.88, `fallback`), a smootherstep between
/// (AP81/AP93 ADA111765 p. 1-40; NASA TR R-100 Fig. 10).
#[allow(clippy::too_many_arguments)]
pub(super) fn boat_tail_cd(
    mach: f64,
    area_max: f64,
    radius_ratio: f64,
    slope_deg: f64,
    niskanen: f64,
    share: f64,
    supersonic: Option<&super::tables::Table>,
    a_ref: f64,
) -> f64 {
    let w = super::nose::smootherstep(0.95, 1.05, mach);
    if w <= 0.0 {
        return share * niskanen;
    }
    let high = match supersonic {
        Some(t) => t.at(mach.max(1.2)) * area_max / a_ref,
        None => {
            let n = if mach < 3.5 { 4 } else { 3 };
            share * (0.001 * slope_deg + 0.00071 * slope_deg * slope_deg) / mach * (1.0 - radius_ratio.powi(n)) * area_max / a_ref
        }
    };
    (1.0 - w) * share * niskanen + w * high
}

/// Numerically integrates a body segment's geometry and selects its pressure-drag model.
pub(super) fn body_calc(s: &BodySegment, prev_aft: f64, next_fore: Option<f64>, a_ref: f64) -> BodyCalc {
    // The cap of a blunted tip is a few strips of a 64-strip nose: it gets 256.
    let blunt = s.blunt_nose();
    let n: usize = if blunt.is_some() { 256 } else { 64 };
    let l = s.length.max(1e-12);
    let dx = l / n as f64;
    let (mut vol, mut plan, mut plan_m, mut wet) = (0.0, 0.0, 0.0, 0.0);
    let mut strips: Vec<(f64, f64)> = Vec::with_capacity(n);
    let mut r_prev = s.radius_at(0.0);
    for i in 0..n {
        let x_mid = (i as f64 + 0.5) * dx;
        let r_next = s.radius_at((i + 1) as f64 * dx);
        let r = 0.5 * (r_prev + r_next);
        let slope = (r_next - r_prev) / dx;
        vol += PI * r * r * dx;
        plan += 2.0 * r * dx;
        plan_m += 2.0 * r * dx * x_mid;
        wet += 2.0 * PI * r * (1.0 + slope * slope).sqrt() * dx;
        strips.push((s.station + x_mid, 2.0 * r * dx));
        r_prev = r_next;
    }
    let (r0, r1) = (s.fore_radius, s.aft_radius);
    let a_fore = PI * r0 * r0;
    let a_aft = PI * r1 * r1;
    let da = a_aft - a_fore;
    let (cna, cp_local) = match s.kind {
        BodyKind::Tube => (0.0, 0.5 * l),
        _ if da.abs() < 1e-12 => (0.0, 0.5 * l),
        _ => (2.0 * da / a_ref, (l * a_aft - vol) / da),
    };
    let (name, shape) = match s.kind {
        BodyKind::Nose(sh) => ("Nose cone", Some(sh)),
        BodyKind::Tube => ("Body tube", None),
        BodyKind::Transition => ("Transition", None),
    };

    // Pressure drag (Niskanen 2009 section 3.4.3).
    let frontal = (a_fore - a_aft).abs();
    let fineness = s.length / (2.0 * (r1 - r0).abs()).max(1e-12);
    let pressure = if matches!(s.kind, BodyKind::Tube) || (r0 - r1).abs() < 1e-9 {
        Pressure::None
    } else if s.length < 0.001 {
        if r0 < r1 {
            Pressure::Stagnation { area: frontal }
        } else {
            Pressure::Base { area: frontal, scale: 1.0 }
        }
    } else if r1 < r0 {
        // Boat-tail drag derived from base drag.
        let scale = if fineness >= 3.0 {
            0.0
        } else if fineness <= 1.0 {
            1.0
        } else {
            (3.0 - fineness) / 2.0
        };
        let slope_deg = ((r0 - r1) / l).atan().to_degrees();
        if slope_deg <= BOAT_TAIL_MAX_ANGLE {
            Pressure::BoatTail { area_max: a_fore, radius_ratio: r1 / r0, slope_deg, annulus: frontal, scale, share: 1.0, supersonic: None }
        } else if scale > 0.0 {
            Pressure::Base { area: frontal, scale }
        } else {
            Pressure::None
        }
    } else {
        // A blunted nose's pressure drag is that of the sharp profile its tip sits on, so its fineness and the slope near its base
        // are those of the sharp nose (`sharp_length`); the tip itself is `Pressure::BluntTable`'s cap (own estimate).
        let ls = s.sharp_length();
        let r = if blunt.is_some() { s.radius_at(s.length - 0.01 * ls) } else { s.radius_at(0.99 * s.length) };
        let tangent_ogive = matches!(shape, Some(NoseShape::TangentOgive));
        let sinphi = if tangent_ogive { 0.0 } else { (r1 - r) / ((r1 - r).hypot(0.01 * ls)) };
        let table = pressure_table(shape, ls / (2.0 * (r1 - r0).abs()).max(1e-12), sinphi);
        match blunt {
            Some(b) => Pressure::BluntTable { table, hemisphere: hemisphere_table(), tip_ratio: b.tip_radius / r1, area: frontal },
            None => Pressure::Table { table, area: frontal },
        }
    };

    let next_r = next_fore.unwrap_or(0.0);
    BodyCalc {
        name: name.to_string(),
        cna,
        cp: s.station + cp_local,
        plan_area: plan,
        plan_cp: s.station + if plan > 0.0 { plan_m / plan } else { 0.5 * l },
        wet_area: wet,
        roughness: s.roughness,
        pressure,
        front_face: PI * (r0 * r0 - prev_aft * prev_aft).max(0.0),
        back_face: PI * (r1 * r1 - next_r * next_r).max(0.0),
        // the hollow of an open aft end is a base only where nothing follows it
        bore_area: if next_r < 1e-9 { PI * s.aft_bore_radius.clamp(0.0, r1).powi(2) } else { 0.0 },
        base_ahead: if r1 < r0 && next_r < 1e-9 { a_fore } else { PI * (r1 * r1 - next_r * next_r).max(0.0) },
        is_last: next_fore.is_none(),
        strips,
        carry: None,
        cap: None,
        cone_lift: None,
    }
}

/// Whether `s` is a converging frustum with its own boat-tail drag (the branch of [`body_calc`]'s `r1 < r0` with a length of a millimetre or more).
fn converges(s: &BodySegment) -> bool {
    !matches!(s.kind, BodyKind::Tube) && s.length >= 0.001 && s.fore_radius - s.aft_radius >= 1e-9
}

/// Pressure drag of afterbodies of several converging frusta, independent of how it is cut: each run of touching frusta is priced as one chord cone (own
/// estimate for curved ones), shared out by annulus area `Delta A` (`share`); per-piece Stoney sums overcharge a split frustum by 18 % at Mach 2.
pub(super) fn merge_afterbodies(body: &[BodySegment], calcs: &mut [BodyCalc]) {
    let mut i = 0;
    while i < body.len() {
        if !converges(&body[i]) {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < body.len()
            && converges(&body[j])
            && (body[j].fore_radius - body[j - 1].aft_radius).abs() < 1e-9
            && (body[j].station - body[j - 1].aft_station()).abs() < 1e-6
        {
            j += 1;
        }
        {
            let (r0, r1) = (body[i].fore_radius, body[j - 1].aft_radius);
            // each frustum's own supersonic pressure drag from the method of characteristics over the whole run
            let run: Vec<(f64, f64, f64)> = body[i..j].iter().map(|s| (s.fore_radius, s.aft_radius, s.length)).collect();
            let rows = super::nose::afterbody_tables(&run);
            let supersonic: Vec<Option<super::tables::Table>> =
                (0..j - i).map(|k| (!rows.is_empty()).then(|| super::tables::Table::new(rows.iter().map(|(m, c)| (*m, c[k])).collect()))).collect();
            let length = body[j - 1].aft_station() - body[i].station;
            let annulus = PI * (r0 * r0 - r1 * r1);
            let fineness = length / (2.0 * (r0 - r1));
            let scale = if fineness >= 3.0 {
                0.0
            } else if fineness <= 1.0 {
                1.0
            } else {
                (3.0 - fineness) / 2.0
            };
            let slope_deg = ((r0 - r1) / length).atan().to_degrees();
            for k in i..j {
                let share = PI * (body[k].fore_radius.powi(2) - body[k].aft_radius.powi(2)) / annulus;
                calcs[k].pressure = if slope_deg <= BOAT_TAIL_MAX_ANGLE {
                    Pressure::BoatTail {
                        area_max: PI * r0 * r0,
                        radius_ratio: r1 / r0,
                        slope_deg,
                        annulus,
                        scale,
                        share,
                        supersonic: supersonic[k - i].clone(),
                    }
                } else if scale > 0.0 {
                    Pressure::Base { area: annulus * share, scale }
                } else {
                    Pressure::None
                };
            }
        }
        i = j;
    }
}

/// Cross-section area (m^2) the base at the aft end of segment `i` stands behind: the largest section of the chain of non-growing segments running into it
/// (Moore and Hymer's `(d_B/d)^3`); `None` where the base is not terminal or the last segment grows (a flare ends in its own section).
pub(super) fn terminal_base_ahead(body: &[BodySegment], i: usize) -> Option<f64> {
    let last = &body[i];
    if body.get(i + 1).is_some_and(|n| n.fore_radius >= 1e-9) || last.aft_radius < 1e-9 || last.aft_radius > last.fore_radius + 1e-9 {
        return None;
    }
    let mut r_max = last.fore_radius;
    let mut j = i;
    // length of the constant-radius run that ends the body (the tube behind the boat-tail)
    let mut tube = 0.0;
    let mut in_tube = true;
    if (last.aft_radius - last.fore_radius).abs() < 1e-9 {
        tube = last.length;
    } else {
        in_tube = false;
    }
    while j > 0 {
        let (prev, here) = (&body[j - 1], &body[j]);
        let touching = (prev.aft_radius - here.fore_radius).abs() < 1e-9 && (prev.aft_station() - here.station).abs() < 1e-6;
        if !touching || matches!(prev.kind, BodyKind::Nose(_)) || prev.fore_radius < 1e-9 || prev.aft_radius > prev.fore_radius + 1e-9 {
            break;
        }
        r_max = r_max.max(prev.fore_radius);
        if in_tube && (prev.aft_radius - prev.fore_radius).abs() < 1e-9 {
            tube += prev.length;
        } else {
            in_tube = false;
        }
        j -= 1;
    }
    // A short tube behind the boat-tail is in its wake: its section is felt over the first calibre of tube and fades to nothing there (**own estimate**; a
    // millimetre of tube must not undo the boat-tail effect).
    let fade = (1.0 - tube / (2.0 * last.aft_radius)).clamp(0.0, 1.0);
    let own = PI * last.aft_radius * last.aft_radius;
    Some(own + fade * (PI * r_max * r_max - own))
}

pub(super) fn fin_calc(f: &FinSet, name: String) -> FinCalc {
    let area = f.fin_area().max(1e-12);
    let span = f.span.max(1e-9);
    let ar = 2.0 * span * span / area;
    let (cos_mid, cos_lead, x_cp, mac) = match f.planform {
        FinPlanform::Trapezoidal => {
            let (cr, ct, m) = (f.root_chord, f.tip_chord, f.sweep);
            let lm = (span * span + (m + 0.5 * (ct - cr)).powi(2)).sqrt();
            let le = (span * span + m * m).sqrt();
            let sum = (cr + ct).max(1e-12);
            let x = m * (cr + 2.0 * ct) / (3.0 * sum) + (sum - cr * ct / sum) / 6.0;
            (f.mid_chord_cos.unwrap_or(span / lm), span / le, x, 2.0 / 3.0 * (sum - cr * ct / sum))
        }
        FinPlanform::Elliptical => {
            // Straight mid-chord line; leading-edge sweep averaged over 47 spanwise segments.
            const DIV: usize = 48;
            let lead = |y: f64| 0.5 * f.root_chord * (1.0 - (1.0 - (y / span).powi(2)).max(0.0).sqrt());
            let dy = span / (DIV - 1) as f64;
            let mut c = 0.0;
            for i in 1..DIV {
                let dx = lead(i as f64 * dy) - lead((i - 1) as f64 * dy);
                c += dy / dx.hypot(dy);
            }
            // Area-weighted quarter-chord at 0.2878 c_r; MAC = 8 c_r / (3 pi).
            (1.0, c / (DIV - 1) as f64, 0.2878 * f.root_chord, 8.0 / (3.0 * PI) * f.root_chord)
        }
    };
    // Spanwise strip integrals for the roll moments (chord-weighted strip theory, Barrowman 1967 / Niskanen 2009 section
    // 3.2.3): the arm of the fin's lift and the chord-weighted mean-square arm, both from the body axis.
    let chord = |y: f64| match f.planform {
        FinPlanform::Trapezoidal => f.root_chord + (f.tip_chord - f.root_chord) * y / span,
        FinPlanform::Elliptical => f.root_chord * (1.0 - (y / span).powi(2)).max(0.0).sqrt(),
    };
    const STRIPS: usize = 32;
    let (mut c0, mut c1, mut c2) = (0.0, 0.0, 0.0);
    for i in 0..STRIPS {
        let y = (i as f64 + 0.5) / STRIPS as f64 * span;
        let (c, r) = (chord(y).max(0.0), f.body_radius + y);
        (c0, c1, c2) = (c0 + c, c1 + c * r, c2 + c * r * r);
    }
    let (roll_arm, roll_arm2) = if c0 > 0.0 { (c1 / c0, c2 / c0) } else { (f.body_radius + 0.5 * span, (f.body_radius + 0.5 * span).powi(2)) };
    let mut calc = FinCalc {
        name,
        n: f64::from(f.count),
        area,
        span,
        ar,
        cos_mid,
        cos_lead,
        mac_lead: f.station + x_cp - SUBSONIC_CP_POS * mac,
        lift: roll_factor(&f.angles, f.count),
        unit_lift: 1.0,
        tau: f.body_radius / (span + f.body_radius),
        wb: super::fin_lift::wing_in_body(f.body_radius / (span + f.body_radius)),
        quartic: std::sync::OnceLock::new(),
        wedge_wave: std::sync::OnceLock::new(),
        root_chord: f.root_chord,
        root_le: f.station,
        wing: LazyWing::new(Planform { cr: f.root_chord, ct: f.tip_chord, sweep: f.sweep, span, elliptical: matches!(f.planform, FinPlanform::Elliptical) }),
        cant: f.cant,
        roll_arm,
        roll_arm2,
        on_core: f.bodies <= 1,
        cylinder: 1.0,
        afterbody: 0.0,
        phase: match f.angles.first() {
            Some(a) if f.count > 0 => a.rem_euclid(2.0 * PI / f64::from(f.count)),
            _ => 0.0,
        },
        ahead: Vec::new(),
        root: f.root_extent.unwrap_or((f.station, f.station + f.root_chord)),
        parent: f.parent,
        per_body: f64::from(f.count) / f64::from(f.bodies.max(1)),
        mac,
        thickness: f.thickness,
        le_radius: f.le_radius,
        roughness: f.roughness,
        cross: f.cross_section,
        plateau: 0.0,
    };
    calc.plateau = calc.carry_plateau();
    calc
}
