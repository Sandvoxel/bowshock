use super::fin::roll_factor;
use super::fin_lift::SUBSONIC_CP_POS;
use super::tables::{hemisphere_table, pressure_table};
use super::wing_theory::{LazyWing, Planform};
use super::{BodyCalc, FinCalc, Pressure};
use crate::vehicle::{BodyKind, BodySegment, FinPlanform, FinSet, NoseShape};
use std::f64::consts::PI;
/// Multiplier turning zero-alpha drag into axial drag at angle of attack `alpha` (Niskanen 2009 section 3.4.7;
/// the shape is our own engineering fit): a cubic from 1 at 0 to 1.3 at 17 deg, then a quartic falling to 0 at 90 deg.
pub fn axial_drag_multiplier(alpha: f64) -> f64 {
    let a = alpha.abs();
    let a = if a > PI / 2.0 { PI - a } else { a };
    let a17 = 17f64.to_radians();
    if a < a17 {
        // Hermite cubic: p(0) = 1, p(a17) = 1.3, zero slope at both ends.
        let t = a / a17;
        1.0 + 0.3 * t * t * (3.0 - 2.0 * t)
    } else {
        // p(x) = c3 t^3 + c4 t^4 with t = x - pi/2: zero value, slope and curvature at 90 deg.
        let t = a - PI / 2.0;
        let ta = a17 - PI / 2.0;
        let c4 = -3.9 / ta.powi(4);
        let c3 = 5.2 / ta.powi(3);
        (c3 * t.powi(3) + c4 * t.powi(4)).max(0.0)
    }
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

/// Drag coefficient of a circular cylinder of infinite length across the flow, on `d` times its length: Gaudet & Winter, RAE Technical Memorandum Aero 1538 (1973), figs. 19 and 20,
/// `C_D = g(M) + 0.08 log10(Re_d)` from Mach 0.6 up (their own cylinders at Mach 0.8, 1.4, 2.2 and 2.8 and Reynolds numbers of 1.3e4 to 1.6e5 on the diameter; Welsh's flight test
/// between them through Mach 1; Gowen & Perkins, Stanton, Walter & Lange to Mach 4.9), read off fig. 20 to 0.02 (0.05 and 0.02 in Mach number on the transonic peak). At Mach 0.2
/// their cylinder is 1.2 up to `Re_d` 5e4 and falls to 0.97 at 1.6e5 (the critical Reynolds number); the fall is not modelled (it moves with roughness and stream turbulence, and
/// is gone at Mach 0.8), so the low-speed value is the subcritical 1.2, joined linearly in Mach number to the Mach 0.6 curve.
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

/// Rail button drag: the measured drag of a circular cylinder standing on a wall under a turbulent boundary layer (Gaudet & Winter, RAE Technical Memorandum Aero 1538, 1973: cylinders
/// of 12.7 mm, 0.1 to 2 boundary-layer thicknesses long, on a balance in the wall of the RAE 8 ft tunnel at Mach 0.2, 0.8, 1.4, 2.2 and 2.8; registry
/// `gaudet-winter-rae-tm1538-cylinders`, training). Their method, on the frontal area `h d` and the free stream's dynamic pressure:
///
/// * a button as tall as the layer has the fraction `C_D,delta / C_D,inf` of the infinite cylinder's coefficient [`cylinder_cd`]: 0.65 at Mach 0.2, 0.77 at 0.8 and 1.4, 0.72 at 2.2
///   and 0.675 at 2.8 (fig. 21; held beyond Mach 2.8, where the line of the figure would go on falling);
/// * a shorter one has less by a drag-defect function times the local skin-friction coefficient, `C_D = C_D,delta - F(M, h/delta) cf` (eq. 6): fig. 22, one curve at Mach 0.2 and
///   four within 15 % of each other, in no order of Mach number, at Mach 0.8 to 2.8 (their mean here). Drawn down to `h = 0.05 delta` (held below) and measured at `cf` of 0.0012
///   to 0.0022: `cf` is held at 0.0022 above that (Wieghardt's low-speed protuberances at `cf` 0.0027, Hoerner's `(h/delta)^(1/3)`, are 9 % above the held value at half the layer
///   and 23 % above the unheld one);
/// * a taller one has the layer's part and the infinite cylinder's coefficient on the rest, `C_D = (delta/h) C_D,delta + (1 - delta/h) C_D,inf` (eq. 7).
///
/// The layer is the turbulent one of the rest of the build-up: thickness `0.37 x / Re_x^0.2` and the local friction coefficient `(2 log10 Re_x - 0.65)^-2.3` (both Schlichting)
/// times the turbulent compressibility factor `turbulent` of [`super::tables::SkinMach`], which together give the tunnel wall's measured `cf` within 5 % at the measured thickness.
/// (Before 2026-12 the drag was the cylinder curve of Gowen & Perkins times 0.85 at the mean dynamic pressure and Mach number of a 1/7-power profile over the button's height: 2 to
/// 12 % above these measurements for a button as tall as the layer or taller, 6 to 40 % above at 0.4 to 0.6 of it, 45 to 110 % above at 0.2.)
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

/// Largest afterbody slope of Stoney's equation: "less than about 15 deg; at or above this degree of convergence large discrepancies may be expected" (TR R-100 p. 14). Steeper
/// frusta keep Niskanen's rule, which treats the flow as separated.
const BOAT_TAIL_MAX_ANGLE: f64 = 15.0;

/// Pressure drag of a converging frustum on the reference area. From Mach 1.2: the first term of Stoney's semi-empirical afterbody equation (W. E. Stoney Jr., NASA TR R-100 (1961), eq. 1,
/// also the "NASA method" of Missile DATCOM), `C_D = (0.001 theta + 0.00071 theta^2)/M (1 - (r_b/R)^n)` on the maximum section `pi R^2`, `theta` the slope in degrees,
/// `n = 4` below Mach 3.5 and 3 above (the base term of the equation, `C_D,b (r_b/R)^3`, is the base drag of [`super::base`]). It is a second-order-theory fit tested at Mach 1.2
/// (free flight, 16 afterbodies, +-0.01) and valid for M >= 1.5 theory. Below Mach 0.8 Niskanen's rule (eq. 3.88, `fallback`, the Fleeman base coefficient times the
/// annulus area and a fineness scale: a subsonic interpolation) and between the two a smootherstep (own estimate; Missile DATCOM fairs the same range with a cubic).
///
/// From Mach 1.2 the frustum's own pressure drag by second-order shock expansion over the whole afterbody (`supersonic`, [`super::nose::afterbody_pressure_cd`], the
/// Aeroprediction code's boat-tail method above Mach 2.4; on Stoney's own parabolic afterbodies it is the closer of the two from Mach 1.2, changelog 34), held at its
/// Mach 1.2 value into the blend; Stoney's equation (`share` of the run's) where it does not apply. The result is this frustum's, on `a_ref`.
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
    let w = super::nose::smootherstep(0.8, 1.2, mach);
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
    }
}

/// Whether `s` is a converging frustum with its own boat-tail drag (the branch of [`body_calc`]'s `r1 < r0` with a length of a millimetre or more).
fn converges(s: &BodySegment) -> bool {
    !matches!(s.kind, BodyKind::Tube) && s.length >= 0.001 && s.fore_radius - s.aft_radius >= 1e-9
}

/// Pressure drag of afterbodies made of several converging frusta, which must not depend on how the afterbody is cut. [`body_calc`] prices each
/// frustum alone; Stoney's term summed over the pieces of one cone is `f(theta) sum (r_i^4 - r_{i+1}^4)/r_i^2`, more than `f(theta) (R^4 - r_b^4)/R^2` of
/// the cone described whole (+18 % for a frustum split in two at Mach 2). Each run of consecutive converging frusta (touching, each starting at the
/// radius the last ended at) is therefore priced as one afterbody: `R` where it starts, `r_b` where it ends, the slope of its chord, Niskanen's
/// fineness scale on the whole run; the result is shared out between the frusta in proportion to their annulus area `Delta A` (`share`), which keeps the component table.
/// For a curved (parabolic) afterbody the chord cone is an **own estimate**.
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
            // each frustum's own supersonic pressure drag from the shock-expansion chain over the whole run
            let run: Vec<(f64, f64, f64)> = body[i..j].iter().map(|s| (s.fore_radius, s.aft_radius, s.length)).collect();
            let rows: Vec<(f64, Vec<f64>)> =
                super::nose::AFTERBODY_MACH.iter().filter_map(|&m| super::nose::afterbody_pressure_cd(&run, m).map(|c| (m, c))).collect();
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

/// Cross-section area (m^2) the base at the aft end of segment `i` stands behind, when that end closes a body (nothing follows it): the largest section of
/// the afterbody, i.e. of the chain of non-growing segments that run into it (a boat-tail, however it is cut, and the tube behind it). Moore and Hymer's
/// `(d_B/d)^3` is on the diameter of the section ahead of the afterbody; it was taken from the last segment alone, so a boat-tail followed by a millimetre
/// of tube, or cut in two, changed the base drag (a long tube behind it fades the effect out, see the end of the function). `None` where the base is not terminal or the last segment grows (a flare ends in its own section).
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
    // A short tube behind the boat-tail is still in its wake; a long one is a cylindrical base of its own: the boat-tail's section is felt over the first
    // calibre of tube and fades to nothing there (**own estimate**: a retainer ring or a millimetre of tube must not undo the boat-tail effect, a metre of tube must).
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
        roughness: f.roughness,
        cross: f.cross_section,
        plateau: 0.0,
    };
    calc.plateau = calc.carry_plateau();
    calc
}
