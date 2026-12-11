use super::base::body_base_drag;
use super::crossflow::{body_lift_cd, RotationCd};
use super::drag::{boat_tail_cd, body_calc, button_drag, fin_calc, merge_afterbodies, terminal_base_ahead};
use super::jet::power_on_base_drag;
use super::tables::{blunt_nose_cd, cap_cd, fleeman_base_cd, roughness_correction, stagnation_cd, SkinMach};
use super::{
    axial_drag_multiplier, fin_fin_factor, lug_drag, Aero, CarryOver, Comp, ComponentAero, DragBreakdown, Exhaust, FinCalc, NormalForce, Pressure, ProtCalc,
    RollAero, Stability, LUG_ROUGHNESS,
};
use crate::atmosphere::Atmosphere;
use crate::drag_table::{DragTable, DragTablePoint, PowerRatio};
use crate::tube_fins::TubeFinCalc;
use crate::vehicle::{BodyKind, Protuberance, Vehicle};
use std::f64::consts::PI;
use std::sync::Arc;
/// The segments of the core body: those after the last separator (a zero-size tube) of the body list, which has every pod copy ahead of the core's segments
/// (`from_model::add_pods`). The helpers that walk the list as one stack ([`cylinder_share`], [`afterbody_length`], the nose of the calibration features)
/// must see the core alone: with pods they stopped at a pod's nose or a separator, or counted a pod's tube as the core's.
pub(super) fn core_segments(body: &[crate::vehicle::BodySegment]) -> &[crate::vehicle::BodySegment] {
    let separator = |s: &crate::vehicle::BodySegment| s.length == 0.0 && s.fore_radius == 0.0 && s.aft_radius == 0.0 && matches!(s.kind, BodyKind::Tube);
    let start = body.iter().rposition(separator).map_or(0, |i| i + 1);
    &body[start..]
}

/// Share of the span `root` (root chord, stations in m) that lies over body segments of constant radius.
pub(super) fn cylinder_share(body: &[crate::vehicle::BodySegment], root: (f64, f64)) -> f64 {
    let length = (root.1 - root.0).max(1e-12);
    let over: f64 = body
        .iter()
        .filter(|s| s.fore_radius > 0.0 && (s.fore_radius - s.aft_radius).abs() <= 1e-6 * s.fore_radius)
        .map(|s| (s.aft_station().min(root.1) - s.station.max(root.0)).max(0.0))
        .sum();
    (over / length).clamp(0.0, 1.0)
}

/// Normal-force slope of a body segment of negative slope (a boattail) at `mach`: above Mach 1.4 the slender-body loss `2 (A_aft - A_fore)/A_ref` is
/// scaled by `K(M)/2`, `K` the boattail curve of Moore's correlation (F. G. Moore and T. C. Hymer, *Improved Aeroprediction Code*, AP09, 2008, Fig. 5:
/// `-(CN_alpha)_B / [1 - (d_B/d)^2]` against Mach number is 2.0 at Mach 1.4, 1.0 at 1.9, 0.85 at 2.7 and 0.8 from 4: read from the figure, linear between
/// the points). The loss is the slender-body value at Mach 1.4 and half of it at Mach 1.9; Cohen (NACA RM E51C06) measured 0.8 of it at Mach 1.5-2 on
/// a 2-calibre boattail, the RM-10 body of NACA RM E50D28 (new training data) 0.97 at Mach 1.49 falling to 0.77 at 1.98. Moore's subsonic and
/// transonic curve (up to 3.2 near Mach 0.95) is **not** used: it made the subsonic scorecard worse. Segments that grow are unchanged.
fn boattail_slope(cna: f64, mach: f64) -> f64 {
    const K: [(f64, f64); 4] = [(1.4, 2.0), (1.9, 1.0), (2.7, 0.85), (4.0, 0.8)];
    if cna >= 0.0 || mach <= K[0].0 {
        return cna;
    }
    let k = match K.windows(2).find(|w| mach < w[1].0) {
        Some(w) => w[0].1 + (w[1].1 - w[0].1) * (mach - w[0].0) / (w[1].0 - w[0].0),
        None => K[3].1,
    };
    cna * 0.5 * k
}

/// Hoerner's boundary-layer displacement lift of a body of revolution with a cylindrical afterbody: "in an ogive plus cylinder combination the afterbody is
/// theoretically not expected to produce any lift ... There is consistent evidence, however, to the effect that such bodies have linear lift derivatives larger
/// than indicated by [slender-body theory]. An explanation may be found in the growth of the boundary layer (displacement) ... The effect seems to be in the
/// order of `(0.0001 to 0.0002) l/d` [per degree, on the square of the body diameter]" (S. F. Hoerner and H. V. Borst, *Fluid-Dynamic Lift*, 1975, ch. XIX
/// eq. 8); the middle of the range, 0.00015, is taken. Hoerner's `C_Lb` of that chapter is on `b^2`, the square of the span (`b = d` for a body of revolution: eq. 3, `dC_Lb/dalpha = (pi/2)(pi/180)` per degree, is the cone's `sin(2 alpha)` on its base area `pi d^2/4` times `pi/4`), so the lift is `0.00015 (l/d) d^2/A_ref` per degree: the code had `pi d^2/4` for `d^2` (a quarter of the way to Hoerner's middle, 21 % low). The growth of the displacement thickness is uniform along the body, so the lift is spread over the
/// constant-radius segments in proportion to their planform and acts at their middles. Hoerner's evidence is low-speed; supersonically the term fades out with the
/// weight the inviscid carry-over fades in (Mach 1.0-1.4, [`super::CARRY_BLEND_LO`]), as in Moore's AP09, whose supersonic body lift is the inviscid nose and afterbody
/// with no displacement lift on the cylinder (its displacement model only trims the boattail angle, AP09 section 2.6; changelog 37). Returns the share and the station of each body segment and the total
/// slope per radian on the reference area.
/// Moore's afterbody increment ([`afterbody_increment`], [`CarryOver::lift`]) is an empirical excess of the same kind, so on a cylinder behind a nose the two add. Taking the larger
/// of the two there, or fading this one out over Mach 0.4-0.8, was scored and not kept: training `CNa` rms z 3.91 to 4.06 and 4.08 (+3.8 and +4.3 %, over the 3 % allowed), with
/// `Xcp` better by 4-5 % and the holdout `CNa` within 1.2 %.
fn displacement_lift(v: &Vehicle, max_r: f64) -> (Vec<(f64, f64)>, f64) {
    const PER_DEGREE_PER_FINENESS: f64 = 0.00015;
    let flat = |s: &crate::vehicle::BodySegment| s.fore_radius > 0.0 && (s.fore_radius - s.aft_radius).abs() <= 1e-6 * s.fore_radius;
    let plan: f64 = v.body.iter().filter(|s| flat(s)).map(|s| s.length * s.aft_radius).sum();
    if plan <= 0.0 || max_r <= 0.0 {
        return (vec![(0.0, 0.0); v.body.len()], 0.0);
    }
    let (first, last) = v.body.iter().fold((f64::INFINITY, 0.0f64), |(a, b), s| (a.min(s.station), b.max(s.station + s.length)));
    let fineness = (last - first) / (2.0 * max_r);
    let a_ref = v.reference_area().max(1e-12);
    let slope = PER_DEGREE_PER_FINENESS * fineness * (180.0 / PI) * (2.0 * max_r).powi(2) / a_ref;
    (v.body.iter().map(|s| if flat(s) { (s.length * s.aft_radius / plan, s.station + 0.5 * s.length) } else { (0.0, 0.0) }).collect(), slope)
}

/// Length of the constant-radius body behind the station `end` (the root trailing edge), up to the first segment that is not one.
pub(super) fn afterbody_length(body: &[crate::vehicle::BodySegment], end: f64) -> f64 {
    let mut reach = end;
    for s in body.iter().filter(|s| s.aft_station() > end) {
        if s.fore_radius <= 0.0 || s.aft_radius <= 0.0 || s.station > reach + 1e-9 {
            break;
        }
        reach = s.aft_station();
    }
    (reach - end).max(0.0)
}

impl Aero {
    /// Precomputes geometry-dependent quantities for `v`. Surface roughness uses the
    /// rough-surface model (fully turbulent, roughness-limited; the default); see [`Aero::perfect_finish`].
    pub fn new(v: &Vehicle) -> Self {
        let a_ref = v.reference_area().max(1e-12);
        let length = v.length();
        let mut bodies = Vec::with_capacity(v.body.len());
        for (i, s) in v.body.iter().enumerate() {
            let prev_aft = if i == 0 { 0.0 } else { v.body[i - 1].aft_radius };
            let next_fore = v.body.get(i + 1).map(|n| n.fore_radius);
            bodies.push(body_calc(s, prev_aft, next_fore, a_ref));
        }
        merge_afterbodies(&v.body, &mut bodies);
        for (i, b) in bodies.iter_mut().enumerate() {
            if let Some(area) = terminal_base_ahead(&v.body, i) {
                b.base_ahead = area;
            }
        }
        // The nose induces lift on the cylinder behind it: attach it to the tube segments that follow a nose and have its radius.
        for (i, s) in v.body.iter().enumerate() {
            let BodyKind::Nose(shape) = s.kind else { continue };
            let (r, end) = (s.aft_radius, s.station + s.length);
            let profile = match shape {
                crate::vehicle::NoseShape::TangentOgive => super::nose::Profile::TangentOgive,
                crate::vehicle::NoseShape::Parabolic => super::nose::Profile::Parabolic(0.5),
                crate::vehicle::NoseShape::VonKarman => super::nose::Profile::VonKarman,
                crate::vehicle::NoseShape::Conical | crate::vehicle::NoseShape::Elliptical => super::nose::Profile::Cone,
            };
            let fineness = s.sharp_length() / (2.0 * r).max(1e-12);
            let table = super::nose::carry_over_table(profile, fineness);
            if r <= 0.0 || s.fore_radius != 0.0 {
                continue;
            }
            if profile == super::nose::Profile::Cone && matches!(shape, crate::vehicle::NoseShape::Conical) {
                bodies[i].cone_lift = super::nose::cone_cna((0.5 * 2.0 * r / s.sharp_length().max(1e-12)).atan()) / 2.0;
            }
            if let Some(bn) = s.blunt_nose() {
                // the spherical cap ahead of the tangent point, as seen along the axis
                let x_t = bn.x_t - bn.apex();
                let r_t = s.radius_at(x_t);
                bodies[i].cap = Some(((r_t / r) * (r_t / r), s.station + 0.5 * x_t));
            }
            let mut j = i + 1;
            while j < v.body.len() {
                let t = &v.body[j];
                if !(matches!(t.kind, BodyKind::Tube) && (t.fore_radius - r).abs() < 1e-9 && (t.aft_radius - r).abs() < 1e-9) {
                    break;
                }
                let (s0, s1) = ((t.station - end) / (2.0 * r), (t.station + t.length - end) / (2.0 * r));
                bodies[j].carry = Some(CarryOver {
                    table: table.clone(),
                    fineness: s.sharp_length() / (2.0 * r),
                    area_ratio: PI * r * r / a_ref,
                    diameter: 2.0 * r,
                    vertex: s.station - (s.sharp_length() - s.length),
                    s0,
                    s1,
                    e: ((-s0).exp(), (-s1).exp()),
                });
                j += 1;
            }
        }
        let max_r = v.body.iter().map(|s| s.fore_radius.max(s.aft_radius)).fold(0.0, f64::max);
        let min_x = v.body.iter().map(|s| s.station).fold(f64::INFINITY, f64::min);
        let body_length = if v.body.is_empty() { 0.0 } else { length - min_x + 0.0001 };
        let mut fins: Vec<FinCalc> = v
            .fin_sets
            .iter()
            .enumerate()
            .map(|(i, f)| fin_calc(f, if v.fin_sets.len() > 1 { format!("Fin set {}", i + 1) } else { "Fins".to_string() }))
            .collect();
        // Fin-fin interference: the fins of every set on the same body whose root chords overlap act together.
        let together: Vec<f64> = fins
            .iter()
            .map(|f| {
                fins.iter().filter(|g| g.parent == f.parent && g.root.0 < f.root.1 && g.root.1 > f.root.0).map(|g| g.per_body).sum::<f64>().max(f.per_body)
            })
            .collect();
        for (f, n) in fins.iter_mut().zip(together) {
            let ff = fin_fin_factor(n.round() as u32);
            f.lift *= ff;
            f.unit_lift *= ff;
        }
        // Wing-tail interference: the sets on the core body that are in line with a set behind them and end ahead of its root leading edge.
        let ahead: Vec<Vec<usize>> = fins
            .iter()
            .map(|t| {
                fins.iter()
                    .enumerate()
                    .filter(|(_, w)| t.on_core && w.on_core && w.parent == t.parent && w.root.1 <= t.root.0 + 1e-9 && w.n == t.n && t.in_line_with(w))
                    .map(|(j, _)| j)
                    .collect()
            })
            .collect();
        for (f, a) in fins.iter_mut().zip(ahead) {
            f.ahead = a;
        }
        for f in fins.iter_mut().filter(|f| f.on_core) {
            f.cylinder = cylinder_share(core_segments(&v.body), f.root);
            f.afterbody = afterbody_length(core_segments(&v.body), f.root.1);
        }
        let prots = v
            .protuberances
            .iter()
            .map(|p| match *p {
                Protuberance::LaunchLug { length, outer_diameter, inner_diameter, .. } => ProtCalc::Lug {
                    inner_diameter,
                    inner_area: 0.25 * PI * inner_diameter * inner_diameter,
                    frontal: 0.25 * PI * (outer_diameter * outer_diameter - inner_diameter * inner_diameter).max(0.0),
                    length,
                    roughness: LUG_ROUGHNESS,
                },
                Protuberance::RailButton { station, height, diameter } => ProtCalc::Button { station, height, diameter },
            })
            .collect();
        // the exhaust covers the nozzle exit, not the motor case; the jet that leaves at the base is the one of the motor whose aft end is furthest aft (the booster's
        // of a stack: the sustainer's nozzle is inside the body and its size must not set the exit), the larger exit on a tie
        let (_, motor_d, exit_offset) = v
            .stages
            .iter()
            .filter_map(|s| s.motor.as_ref())
            .filter(|m| m.mount_aft_station - m.curve.length < length)
            .map(|m| (m.mount_aft_station, m.curve.nozzle_exit_diameter(), m.mount_aft_station - length))
            .fold((f64::NEG_INFINITY, 0.0, 0.0), |a, b| if b.0 > a.0 + 1e-9 || (b.0 > a.0 - 1e-9 && b.1 > a.1) { b } else { a });
        let tube_fins: Vec<TubeFinCalc> = v.tube_fins.iter().map(TubeFinCalc::new).collect();
        // roughness-limited friction `0.032 (eps/L)^0.2` of each body segment (L the rocket length), fin set (L its mean aerodynamic
        // chord: Hoerner treats a fin as a flat plate of its chord) and tube fin set (rocket length), in that order
        let limit = |eps: f64, len: f64| 0.032 * (eps / len.max(1e-9)).powf(0.2);
        let rough_limits = bodies
            .iter()
            .map(|b| limit(b.roughness, length))
            .chain(fins.iter().map(|f| limit(f.roughness, f.mac)))
            .chain(tube_fins.iter().map(|t| limit(t.roughness(), length)))
            .collect();
        let (displacement, displacement_slope) = displacement_lift(v, max_r);
        let strips = bodies.iter_mut().flat_map(|b| std::mem::take(&mut b.strips)).collect();
        Self {
            displacement,
            displacement_slope,
            d_ref: v.reference_diameter,
            a_ref,
            length,
            body_length,
            max_diameter: 2.0 * max_r,
            motor_exit_area: 0.25 * PI * motor_d * motor_d,
            exit_offset,
            perfect_finish: false,
            bodies,
            strips,
            rotation: RotationCd::new(body_length / (2.0 * max_r).max(1e-9)),
            fins,
            tube_fins,
            prots,
            rough_limits,
            labels: v.labels.clone(),
            table: None,
            factors: super::calibration::default_factors(),
        }
    }

    /// This model with the factors of the shipped calibration (`data/aero-calibration.json`: the posterior mean of every factor the fit accepted; none
    /// when it accepted none, which is the physics-only model).
    pub fn calibrated(mut self) -> Self {
        let f = super::calibration::Calibration::shipped().factors_in_use();
        self.factors = (!f.is_zero()).then(|| Arc::new(f));
        self
    }

    /// This model with the published terms alone: no calibration factor.
    pub fn physics_only(mut self) -> Self {
        self.factors = None;
        self
    }

    /// This model with exactly these calibration factors (the fit evaluates its design matrix with them).
    pub fn with_factors(mut self, factors: super::calibration::Factors) -> Self {
        self.factors = (!factors.is_zero()).then(|| Arc::new(factors));
        self
    }

    /// The calibration factors in force, `None` for the physics-only model.
    pub fn factors(&self) -> Option<&super::calibration::Factors> {
        self.factors.as_deref()
    }

    /// Lift multiplier of fin set `i` from the trailing vortices of the sets ahead of it ([`FinCalc::wake_factor`]): 1 for a rocket with one fin set.
    fn wake_factor(&self, i: usize, mach: f64, alpha: f64) -> f64 {
        let fin = &self.fins[i];
        if fin.ahead.is_empty() {
            return 1.0;
        }
        let shed = fin.ahead.iter().map(|&j| (&self.fins[j], self.fins[j].cna(mach, alpha, self.a_ref)));
        fin.wake_factor(shed, mach, alpha, self.a_ref)
    }

    /// Selects the smooth-surface skin friction (laminar-to-turbulent transition,
    /// roughness only limiting above Re 1e6) instead of the default fully turbulent,
    /// roughness-limited model.
    pub fn perfect_finish(mut self, on: bool) -> Self {
        self.perfect_finish = on;
        self
    }

    /// Reference diameter (m).
    pub fn reference_diameter(&self) -> f64 {
        self.d_ref
    }

    /// Normal-force slope and CP at `mach`, Reynolds number per metre `re_per_m` (`v/nu`, as in [`Aero::drag`]) and angle of attack `alpha` (rad).
    ///
    /// The slope includes the nonlinear viscous crossflow lift of the bodies (Jorgensen, NASA TR R-474: `eta Cd_n A_plan/A_ref sin^2(alpha)`
    /// at the planform centroid, `Cd_n` at the crossflow Mach number `M sin(alpha)` and crossflow Reynolds number `Re_d sin(alpha)`, `Re_d` on the
    /// largest body diameter) evaluated at `alpha`, so `cn_alpha * alpha` is the normal force coefficient `CN` there. `re_per_m` matters only
    /// at `alpha != 0` (and only at crossflow Mach numbers up to 0.5, see [`crossflow`]).
    pub fn stability(&self, mach: f64, re_per_m: f64, alpha: f64) -> Stability {
        let mut comps: Vec<(String, f64, f64)> = Vec::new();
        self.each_component(mach, re_per_m, alpha, |_, name, cna, cp, _| comps.push((name(), cna, cp)));
        let cn_alpha: f64 = comps.iter().map(|c| c.1).sum();
        let cp = if cn_alpha.abs() > 1e-9 { comps.iter().map(|c| c.1 * c.2).sum::<f64>() / cn_alpha } else { 0.5 * self.length };
        Stability { cn_alpha, cp, components: comps }
    }

    /// Calls `f(component, name, CN_alpha per rad, CP station)` for every component with lift at `mach`, `re_per_m` and `alpha`; the name
    /// is only built when `f` asks for it, so the flight code can sum the components without allocating.
    fn each_component(&self, mach: f64, re_per_m: f64, alpha: f64, mut f: impl FnMut(Comp, &dyn Fn() -> String, f64, f64, f64)) {
        let sin_a = alpha.abs().sin();
        let sinc = if alpha.abs() > 1e-9 { sin_a / alpha.abs() } else { 1.0 };
        let lift = self.factors.as_deref().map(|f| f.lift(mach));
        // Viscous crossflow of every body: Jorgensen's `eta Cd_n` at the flight condition (the same for all bodies; the body is the whole vehicle).
        let crossflow_cd = if alpha.abs() > 1e-9 { body_lift_cd(mach, re_per_m * self.max_diameter, alpha.abs(), self.fineness()) } else { 0.0 };
        for (i, b) in self.bodies.iter().enumerate() {
            let cone = 1.0 - super::nose::smootherstep(super::CARRY_BLEND_LO, super::CARRY_BLEND_TOP, mach) * (1.0 - b.cone_lift);
            let mut cna = boattail_slope(b.cna, mach) * sinc * cone;
            let mut moment = cna * b.cp;
            // `sum CN_i x_i^2` over the terms of the body, each at its own station: `moment^2/cna` is unbounded where a boat-tail's negative slender term
            // and its positive crossflow term cancel (`cna` through zero with the moment not)
            let mut second = cna * b.cp * b.cp;
            if let Some((share, at)) = b.cap {
                let loss = super::nose::smootherstep(super::CARRY_BLEND_LO, super::CARRY_BLEND_TOP, mach) * share * b.cna * sinc * cone;
                cna -= loss;
                moment -= loss * at;
                second -= loss * at * at;
            }
            if alpha.abs() > 1e-9 {
                // viscous crossflow lift: CN = eta Cd_n A_plan / A_ref sin^2(alpha), at the planform centroid.
                let extra = crossflow_cd * b.plan_area / self.a_ref * sin_a * sin_a / alpha.abs();
                cna += extra;
                moment += extra * b.plan_cp;
                second += extra * b.plan_cp * b.plan_cp;
            }
            let (share, at) = self.displacement[i];
            if share > 0.0 {
                let extra = share * self.displacement_slope * sinc * (1.0 - super::nose::smootherstep(super::CARRY_BLEND_LO, super::CARRY_BLEND_TOP, mach));
                cna += extra;
                moment += extra * at;
                second += extra * at * at;
            }
            if let Some(c) = &b.carry {
                let (extra, arm) = c.lift(mach);
                if extra != 0.0 {
                    cna += extra * sinc;
                    moment += extra * sinc * arm;
                    second += extra * sinc * arm * arm;
                }
            }
            if cna.abs() > 1e-12 {
                let mut cp = moment / cna;
                if let Some(k) = &lift {
                    // every term moves by `d` and scales by `k`
                    let d = k.body_cp * self.d_ref;
                    second = k.body_cna * (second + 2.0 * d * moment + d * d * cna);
                    cna *= k.body_cna;
                    cp += d;
                }
                f(Comp::Body(i), &|| b.name.clone(), cna, cp, second);
            }
        }
        for (i, fin) in self.fins.iter().enumerate() {
            let (k, shift) = lift.map_or((1.0, 0.0), |k| (k.fin_cna, k.fin_cp * fin.mac));
            let carry = fin.carry_at(mach);
            let (cna, cp) = (fin.cna_at(mach, alpha, self.a_ref, carry) * self.wake_factor(i, mach, alpha) * k, fin.set_cp_at(mach, carry) + shift);
            f(Comp::Fin(i), &|| fin.name.clone(), cna, cp, cna * cp * cp);
        }
        for (i, t) in self.tube_fins.iter().enumerate() {
            let cna = t.cna(alpha, self.a_ref);
            if cna.abs() > 1e-12 {
                f(
                    Comp::TubeFin(i),
                    &|| if self.tube_fins.len() > 1 { format!("Tube fins {}", i + 1) } else { "Tube fins".to_string() },
                    cna,
                    t.cp(mach),
                    cna * t.cp(mach) * t.cp(mach),
                );
            }
        }
    }

    /// Index of `c` in the list [`Aero::components`] returns: bodies, fin sets, tube fin sets, protuberances.
    fn flat_index(&self, c: Comp) -> usize {
        let (nb, nf, nt) = (self.bodies.len(), self.fins.len(), self.tube_fins.len());
        match c {
            Comp::Body(i) => i,
            Comp::Fin(i) => nb + i,
            Comp::TubeFin(i) => nb + nf + i,
            Comp::Prot(i) => nb + nf + nt + i,
        }
    }

    /// The drag override of component `c`, if its label carries one.
    fn cd_override(&self, c: Comp) -> Option<f64> {
        let l = &self.labels;
        let list = match c {
            Comp::Body(i) => l.body.get(i),
            Comp::Fin(i) => l.fin_sets.get(i),
            Comp::TubeFin(i) => l.tube_fins.get(i),
            Comp::Prot(i) => l.protuberances.get(i),
        };
        list.and_then(|l| l.cd_override)
    }

    /// Normal force and drag of every component at `mach`, `re_per_m` (Reynolds number per metre) and angle of attack
    /// `alpha`, from the build-up (a CFD table is not split by component): the bodies, fin sets, tube fin sets and
    /// protuberances in the vehicle's order, named by the vehicle's labels. The drags sum to [`Aero::drag_at_alpha`]
    /// without a table.
    pub fn components(&self, mach: f64, re_per_m: f64, exhaust: Option<Exhaust>, alpha: f64) -> Vec<ComponentAero> {
        let k = axial_drag_multiplier(alpha);
        let mut out = Vec::with_capacity(self.bodies.len() + self.fins.len() + self.tube_fins.len() + self.prots.len());
        self.each_drag(mach, re_per_m, exhaust, true, |c, d| {
            let label = match c {
                Comp::Body(i) => self.labels.body(i),
                Comp::Fin(i) => self.labels.fin_set(i),
                Comp::TubeFin(i) => self.labels.tube_fin(i),
                Comp::Prot(i) => self.labels.protuberance(i),
            };
            let overridden = label.cd_override.is_some();
            out.push(ComponentAero { name: label.name, part: label.part, cn_alpha: 0.0, cp: f64::NAN, drag: d.scaled(k), overridden });
        });
        self.each_component(mach, re_per_m, alpha, |c, _, cna, cp, _| {
            let i = self.flat_index(c);
            out[i].cn_alpha = cna;
            out[i].cp = cp;
        });
        out
    }

    /// Normal-force slope and CP at `mach`, Reynolds number per metre `re_per_m` and angle of attack `alpha` (rad) together with the sums behind
    /// the pitch damping moment ([`NormalForce::damping_sum`]), without the per-component list of [`Aero::stability`] (no allocation): what the
    /// rigid-body flight model evaluates every step.
    pub fn normal_force(&self, mach: f64, re_per_m: f64, alpha: f64) -> NormalForce {
        let (mut s0, mut s1, mut s2) = (0.0, 0.0, 0.0);
        self.each_component(mach, re_per_m, alpha, |_, _, cna, cp, second| {
            s0 += cna;
            s1 += cna * cp;
            s2 += second;
        });
        NormalForce { cn_alpha: s0, cp: if s0.abs() > 1e-9 { s1 / s0 } else { 0.5 * self.length }, s1, s2 }
    }

    /// Static margin in calibers (positive = stable) for centre of gravity station `cg`, at Reynolds number per metre `re_per_m`.
    pub fn margin_cal(&self, mach: f64, re_per_m: f64, alpha: f64, cg: f64) -> f64 {
        (self.stability(mach, re_per_m, alpha).cp - cg) / self.d_ref
    }

    /// Body crossflow damping factor about a centre of gravity at station `cg`: `eta Cd_n sum A_strip |x - cg|^3` (m^5) over strips of
    /// the body planform. A body turning at rate `w` about its CG meets a crossflow `w (x - cg)` at each station and the crossflow drag of
    /// Jorgensen's viscous crossflow method (NASA TR R-474, the same `eta Cd_n` as the body lift of [`Aero::stability`], at the low crossflow Mach
    /// and Reynolds numbers of a turning body: [`RotationCd`]) gives the restoring moment `-1/2 rho K w |w|` (Zipfel 2014, *Modeling
    /// and Simulation of Aerospace Vehicle Dynamics*, the strip-theory damping of slender bodies). `mach` is the free-stream Mach number (the finite-length
    /// factor `eta` is 1 in a supersonic stream, see the `crossflow` module).
    pub fn crossflow_damping(&self, cg: f64, mach: f64) -> f64 {
        self.crossflow_damping_of(self.crossflow_sum(cg), mach)
    }

    /// The strip sum `sum A_strip |x - cg|^3` (m^5) of [`Aero::crossflow_damping`]: it depends on the centre of gravity alone, so a flight that is not
    /// burning (its CG fixed) works it out once.
    pub fn crossflow_sum(&self, cg: f64) -> f64 {
        self.strips.iter().map(|&(x, area)| area * (x - cg).abs().powi(3)).sum::<f64>()
    }

    /// [`Aero::crossflow_damping`] from the strip sum `sum` of [`Aero::crossflow_sum`].
    pub fn crossflow_damping_of(&self, sum: f64, mach: f64) -> f64 {
        self.rotation.at(mach) * sum
    }

    /// Fineness ratio (body length over largest diameter) the finite-length correction of the crossflow drag is read at.
    fn fineness(&self) -> f64 {
        self.body_length / self.max_diameter.max(1e-9)
    }

    /// Whether any fin of the core body is canted: only then is there a roll moment to start a roll from rest.
    pub fn can_roll(&self) -> bool {
        self.fins.iter().any(|f| f.on_core && f.cant != 0.0)
    }

    /// Fin roll forcing and damping at `mach` (see [`RollAero`]): the fins of the core body only.
    pub fn roll(&self, mach: f64) -> RollAero {
        let (mut forcing, mut damping) = (0.0, 0.0);
        for f in self.fins.iter().filter(|f| f.on_core) {
            let (arm, arm2) = f.roll_moments(mach, self.a_ref);
            forcing += f.n * f.unit_lift * f.cant * arm;
            damping -= f.n * f.unit_lift * arm2;
        }
        RollAero { forcing, damping }
    }

    /// Zero-angle-of-attack drag at `mach` with `re_per_m = v/nu` (Reynolds number per metre).
    /// With an `exhaust` (the motors burning) the terminal base carries the power-on base drag: see [`Aero::power_on_base`].
    pub fn drag(&self, mach: f64, re_per_m: f64, exhaust: Option<Exhaust>) -> DragBreakdown {
        match &self.table {
            None => self.buildup(mach, re_per_m, exhaust, true),
            Some(table) => self.tabulated(table, mach, re_per_m, exhaust),
        }
    }

    /// The skin friction coefficient of component `k` of `rough_limits`: the flat-plate `cf` at its Reynolds number `re`, floored by the roughness-limited value on its
    /// length (times `rough_corr`, [`roughness_correction`] at the Mach number); a perfect finish takes the floor only where the flow is turbulent.
    fn rough_cf(&self, k: usize, re: f64, cf: f64, rough_corr: f64) -> f64 {
        let limited = self.rough_limits[k] * rough_corr;
        if self.perfect_finish {
            if re > 1e6 && limited > cf {
                limited
            } else {
                cf
            }
        } else {
            cf.max(limited)
        }
    }

    /// The build-up's fin drag at zero angle of attack by term, summed over the fin sets: `[friction, leading edge, trailing edge, wave]` (see [`FinCalc::drag`]). A diagnostic:
    /// no calibration factor, drag override or table is applied, so the sum is [`DragBreakdown::fins`] of the plain build-up without tube fins.
    pub fn fin_drag_parts(&self, mach: f64, re_per_m: f64) -> [f64; 4] {
        let m = mach.max(0.0);
        let skin = SkinMach::new(m, self.perfect_finish);
        let rough_corr = roughness_correction(m);
        let mut parts = [0.0; 4];
        for (i, fin) in self.fins.iter().enumerate() {
            let re_c = (re_per_m.max(0.0) * fin.mac).max(1.0);
            let cf = self.rough_cf(self.bodies.len() + i, re_c, skin.cf(re_c), rough_corr);
            for (sum, part) in parts.iter_mut().zip(fin.drag_parts(m, cf, self.a_ref)) {
                *sum += part;
            }
        }
        parts
    }

    /// The exhaust of the largest motor's nozzle (exit area estimated from its thrust, see [`crate::vehicle::ThrustCurve::nozzle_exit_diameter`]) expanded to the ambient
    /// static pressure `pressure` (Pa): `F = p A_e gamma_j M_e^2` (own estimate; for comparisons and tests that have no thrust curve at hand).
    pub fn matched_exhaust(&self, pressure: f64) -> Exhaust {
        Exhaust { thrust: pressure * self.motor_exit_area * super::jet::GAMMA_JET * super::jet::EXIT_MACH * super::jet::EXIT_MACH, pressure }
    }

    /// Whether any component carries a drag override (which only the build-up applies, not a CFD table).
    pub fn has_cd_override(&self) -> bool {
        self.labels.any_cd_override()
    }

    /// This model without the motor exhaust's effect on the base drag: the base keeps its power-off value while a motor burns (a diagnostic, see
    /// [`crate::flight::SimInput::jet_base_drag`]; the thrust is untouched).
    pub fn without_jet(mut self) -> Aero {
        self.motor_exit_area = 0.0;
        self
    }

    /// This model flying on `table`: its parts at the table's Reynolds number, corrected by the build-up for the
    /// Reynolds number and motor exhaust of the actual condition. The table is the whole vehicle's drag, so the components'
    /// drag overrides no longer apply.
    pub fn with_table(mut self, table: DragTable) -> Aero {
        self.table = Some(Arc::new(table));
        self.labels = self.labels.without_cd_overrides();
        self
    }

    /// Drag from the CFD table; see [`Aero::with_table`]. With the motor on and a table solved with the jet, each part is the table's times the jet's effect at this Mach number
    /// ([`DragTable::power_ratio`]: the base annulus around the exit with the jet on over the whole base without it); without one the build-up takes the exit area out of the base
    /// drag.
    fn tabulated(&self, table: &DragTable, mach: f64, re_per_m: f64, exhaust: Option<Exhaust>) -> DragBreakdown {
        let m = mach.max(0.0);
        let air = Atmosphere::standard().at_msl(table.altitude);
        let re_tab = |m: f64| m * air.speed_of_sound * air.density / air.viscosity;
        let jet = if exhaust.is_some() { table.power_ratio(m) } else { None };
        let now = self.buildup(m, re_per_m, exhaust.filter(|_| jet.is_none()), false);
        let tab = self.buildup(m, re_tab(m), None, false);
        let t = table.inside(m).unwrap_or_else(|| {
            let (first, last) = (&table.points[0], &table.points[table.points.len() - 1]);
            let end = if m > last.mach { last } else { first };
            let at_end = self.buildup(end.mach, re_tab(end.mach), None, false);
            let scale = |end: f64, here: f64, there: f64| {
                let r = here / there;
                if there.abs() < 1e-12 || !r.is_finite() {
                    end
                } else {
                    end * r
                }
            };
            DragTablePoint {
                mach: m,
                friction: scale(end.friction, tab.friction, at_end.friction),
                pressure: scale(end.pressure, tab.pressure, at_end.pressure),
                base: scale(end.base, tab.base, at_end.base),
                fins: scale(end.fins, tab.fins, at_end.fins),
                other: scale(end.other, tab.protuberances, at_end.protuberances),
            }
        });
        let jet = jet.unwrap_or(PowerRatio { mach: m, friction: 1.0, pressure: 1.0, base: 1.0 });
        let friction = (t.friction * jet.friction + now.friction - tab.friction).max(0.0);
        let pressure = (t.pressure * jet.pressure + now.pressure - tab.pressure).max(0.0);
        let fins = (t.fins + now.fins - tab.fins).max(0.0);
        let protuberances = (t.other + now.protuberances - tab.protuberances).max(0.0);
        let base = if tab.base < 1e-12 { t.base * jet.base } else { t.base * jet.base * now.base / tab.base }.max(0.0);
        DragBreakdown { friction, pressure, base, fins, protuberances, total: friction + pressure + base + fins + protuberances }
    }

    /// Base drag (coefficient on `A_ref`) of the terminal base while the exhaust `e` runs, given the power-off value `off` of the whole base of area `base_area`.
    ///
    /// From Mach 1.2 the jet's own base pressure: Moore & Hymer's modified Brazzel correlation on the annulus around the nozzle exit ([`super::jet`]), which is negative (base thrust)
    /// at the thrust levels of boosters; below Mach 0.9 half the power-off drag of the whole base (Moore & Hymer's no-engine-data option, eq. 15, a published rule for moderate
    /// thrust; replaces Fleeman's removal of the exit area); a smoothstep between (own estimate). The whole jet effect fades in with the thrust, linearly from none at zero to
    /// full from a quarter of the ambient pressure force on the nozzle exit area (**own choice**: low enough that a burn is at full effect except for its tail-off, high enough that a nozzle whose thrust is below it, not flowing as designed, is not counted as a jet): a tail-off to 1 % of the thrust
    /// halved the base drag as much as the full thrust did, so the base drag doubled in one step at burnout. `ahead_area` is the section the base stands behind
    /// ([`super::base::body_base_drag`]), for the boat-tail factor of the power-off suction the weak-jet limit relaxes to.
    fn power_on_base(&self, mach: f64, e: Exhaust, off: f64, base_area: f64, ahead_area: f64) -> f64 {
        if self.motor_exit_area <= 0.0 || base_area <= 0.0 {
            return off;
        }
        let w = super::nose::smootherstep(0.9, 1.2, mach);
        let low = 0.5 * off;
        let on = if w <= 0.0 {
            low
        } else {
            let boat_tail = (base_area / ahead_area.max(base_area)).sqrt();
            let jet = power_on_base_drag(mach, e, self.a_ref, base_area, self.motor_exit_area, self.exit_offset, boat_tail);
            (1.0 - w) * low + w * jet
        };
        let strength = if e.pressure > 0.0 { (e.thrust / (0.25 * e.pressure * self.motor_exit_area)).clamp(0.0, 1.0) } else { 1.0 };
        off + strength * (on - off)
    }

    /// The Barrowman build-up: the sum of [`Aero::each_drag`] over the components; `calibrated` applies the calibration factors (a CFD table
    /// takes the physics terms, which it corrects for the Reynolds number and the jet).
    fn buildup(&self, mach: f64, re_per_m: f64, exhaust: Option<Exhaust>, calibrated: bool) -> DragBreakdown {
        let mut sum = DragBreakdown::default();
        self.each_drag(mach, re_per_m, exhaust, calibrated, |_, d| {
            sum.friction += d.friction;
            sum.pressure += d.pressure;
            sum.base += d.base;
            sum.fins += d.fins;
            sum.protuberances += d.protuberances;
        });
        sum.summed()
    }

    /// Calls `f(component, drag)` for every component in the order of [`Aero::flat_index`] with its zero-alpha build-up
    /// drag: bodies carry friction, pressure and base drag, fin and tube fin sets `fins`, lugs and buttons `protuberances`.
    /// A component whose label has a drag override gets that value instead, all in its own category (`pressure` for a body).
    fn each_drag(&self, mach: f64, re_per_m: f64, exhaust: Option<Exhaust>, calibrated: bool, mut f: impl FnMut(Comp, DragBreakdown)) {
        let m = mach.max(0.0);
        let ar = self.a_ref;
        let re_per_m = re_per_m.max(0.0);
        let re_len = (re_per_m * self.length).max(1.0);
        let stag = stagnation_cd(m);
        let base = fleeman_base_cd(m);
        let factors = self.factors.as_deref().filter(|_| calibrated).map(|f| f.drag(m));
        let mut emit = |c: Comp, d: DragBreakdown| {
            let d = match self.cd_override(c) {
                None => match factors {
                    Some(k) => DragBreakdown { friction: d.friction * k.friction, base: d.base * k.base, fins: d.fins * k.fins, ..d },
                    None => d,
                },
                Some(v) => match c {
                    Comp::Body(_) => DragBreakdown { pressure: v, ..DragBreakdown::default() },
                    Comp::Fin(_) | Comp::TubeFin(_) => DragBreakdown { fins: v, ..DragBreakdown::default() },
                    Comp::Prot(_) => DragBreakdown { protuberances: v, ..DragBreakdown::default() },
                },
            };
            f(c, d.summed());
        };

        // Skin friction: a flat-plate Cf at the Reynolds number `re` of the component's reference length (the whole rocket for the bodies
        // and tube fins, each fin set's own mean aerodynamic chord), floored per finish by the roughness-limited value 0.032 (eps/L)^0.2
        // on that same length (Schlichting; Niskanen 2009 eq. 3.80), component `k` of `rough_limits`.
        let skin = SkinMach::new(m, self.perfect_finish);
        let cf = skin.cf(re_len);
        let rough_corr = roughness_correction(m);
        let comp_cf = |k: usize, re: f64, cf: f64| self.rough_cf(k, re, cf, rough_corr);
        // Cylindrical-body correction 1 + 1/(2 fB), fB = body length / max diameter (tech doc eq. 3.85).
        let f_b = self.body_length / self.max_diameter.max(1e-9);
        let body_friction = (1.0 + 1.0 / (2.0 * f_b.max(1e-9))) / ar;

        // Friction drag of the body ahead of each base: the boundary layer that arrives at it (Hoerner). A pod copy and the core are
        // separate bodies of the list, closed by a zero-size separator (`from_model::separator`): the count starts afresh after one.
        let mut friction_ahead = 0.0;
        for (i, b) in self.bodies.iter().enumerate() {
            let friction = comp_cf(i, re_len, cf) * b.wet_area * body_friction;
            // Pressure drag of bodies: nose/shoulder tables plus stagnation on forward-facing steps.
            let pressure = match &b.pressure {
                Pressure::None => 0.0,
                Pressure::Stagnation { area } => stag * area / ar,
                Pressure::Base { area, scale } => base * area * scale / ar,
                Pressure::BoatTail { area_max, radius_ratio, slope_deg, annulus, scale, share, supersonic } => {
                    boat_tail_cd(m, *area_max, *radius_ratio, *slope_deg, base * annulus * scale / ar, *share, supersonic.as_ref(), ar)
                }
                Pressure::Table { table, area } => table.at(m) * area / ar,
                Pressure::BluntTable { table, hemisphere, tip_ratio, area } => blunt_nose_cd(table.at(m), cap_cd(m, hemisphere), *tip_ratio) * area / ar,
            } + stag * b.front_face / ar;
            // Base drag (see [`super::base`]); the exhaust covers the nozzle exit area of the terminal base.
            friction_ahead += friction;
            let mut base_cd = body_base_drag(m, friction_ahead, b.back_face, b.bore_area, b.base_ahead, ar);
            if let (Some(e), true) = (exhaust, b.is_last) {
                base_cd = self.power_on_base(m, e, base_cd, b.back_face, b.base_ahead);
            }
            if b.wet_area < 1e-12 {
                friction_ahead = 0.0;
            }
            emit(Comp::Body(i), DragBreakdown { friction, pressure, base: base_cd, ..DragBreakdown::default() });
        }

        let nb = self.bodies.len();
        for (i, fin) in self.fins.iter().enumerate() {
            let re_c = (re_per_m * fin.mac).max(1.0);
            let cf_fin = comp_cf(nb + i, re_c, skin.cf(re_c));
            emit(Comp::Fin(i), DragBreakdown { fins: fin.drag(m, cf_fin, ar), ..DragBreakdown::default() });
        }
        // Tube fins: friction on the outer surface and the through-flow pressure drag, no base drag (`crate::tube_fins`).
        let nf = nb + self.fins.len();
        for (i, t) in self.tube_fins.iter().enumerate() {
            let fins = t.friction_cd(comp_cf(nf + i, re_len, cf), ar) + t.pressure_cd(re_per_m, stag, base, ar);
            emit(Comp::TubeFin(i), DragBreakdown { fins, ..DragBreakdown::default() });
        }

        for (i, p) in self.prots.iter().enumerate() {
            let protuberances = match *p {
                ProtCalc::Lug { inner_diameter, inner_area, frontal, length, roughness } => {
                    lug_drag(re_per_m, inner_diameter, inner_area, frontal, length, roughness, stag, base, ar)
                }
                ProtCalc::Button { station, height, diameter } => button_drag(m, re_per_m, station, height, diameter, skin.turbulent(), ar),
            };
            emit(Comp::Prot(i), DragBreakdown { protuberances, ..DragBreakdown::default() });
        }
    }

    /// Drag at angle of attack `alpha`: the zero-alpha build-up scaled by the axial-drag
    /// multiplier (1 at 0 deg, 1.3 at 17 deg, falling to 0 at 90 deg), which is the drag
    /// component along the rocket axis.
    pub fn drag_at_alpha(&self, mach: f64, re_per_m: f64, exhaust: Option<Exhaust>, alpha: f64) -> DragBreakdown {
        self.drag(mach, re_per_m, exhaust).scaled(axial_drag_multiplier(alpha))
    }
}

#[cfg(test)]
mod body_lift_tests {
    use super::*;

    #[test]
    fn the_supersonic_boattail_loses_less_than_the_slender_body_value_and_joins_it_at_mach_1_4() {
        let slender = -1.27;
        assert_eq!(boattail_slope(slender, 0.9), slender);
        assert_eq!(boattail_slope(slender, 1.4), slender);
        assert_eq!(boattail_slope(0.7, 3.0), 0.7);
        assert!((boattail_slope(slender, 1.9) - 0.5 * slender).abs() < 1e-12);
        assert!((boattail_slope(slender, 2.7) - 0.425 * slender).abs() < 1e-12);
        assert!((boattail_slope(slender, 6.0) - 0.4 * slender).abs() < 1e-12);
        let mut last = slender;
        for i in 0..=100 {
            let v = boattail_slope(slender, 1.4 + 0.03 * i as f64);
            assert!(v >= last - 1e-12, "the loss only falls with Mach number");
            last = v;
        }
    }

    #[test]
    fn the_displacement_lift_is_hoerners_on_the_constant_radius_segments() {
        use crate::vehicle::{BodyKind, BodySegment, NoseShape};
        let seg = |station: f64, length: f64, fore: f64, aft: f64, kind| BodySegment {
            station,
            length,
            fore_radius: fore,
            aft_radius: aft,
            kind,
            tip_radius: 0.0,
            roughness: 0.0,
            aft_bore_radius: 0.0,
        };
        let r = 0.02;
        let v = Vehicle {
            reference_diameter: 2.0 * r,
            body: vec![
                seg(0.0, 0.1, 0.0, r, BodyKind::Nose(NoseShape::TangentOgive)),
                seg(0.1, 0.3, r, r, BodyKind::Tube),
                seg(0.4, 0.1, r, r, BodyKind::Tube),
                seg(0.5, 0.1, r, 0.01, BodyKind::Transition),
            ],
            tube_fins: vec![],
            fin_sets: vec![],
            protuberances: vec![],
            stages: vec![],
            labels: Default::default(),
        };
        let (parts, slope) = displacement_lift(&v, r);
        // fineness 0.6/0.04 = 15: 0.00015 x 15 per degree on the square of the diameter (Hoerner's `b^2`; `4/pi` of the reference area here), 57.3 degrees per radian
        assert!((slope - 0.00015 * 15.0 * (180.0 / PI) * 4.0 / PI).abs() < 1e-12, "{slope}");
        // spread over the two tubes by their length, none on the nose or the boattail, at their middles
        assert_eq!((parts[0].0, parts[3].0), (0.0, 0.0));
        assert!((parts[1].0 - 0.75).abs() < 1e-12 && (parts[2].0 - 0.25).abs() < 1e-12);
        assert!((parts[1].1 - 0.25).abs() < 1e-12 && (parts[2].1 - 0.45).abs() < 1e-12);
        // a body without a cylinder has none
        let cone = Vehicle { body: vec![seg(0.0, 0.1, 0.0, r, BodyKind::Nose(NoseShape::Conical))], ..v };
        assert_eq!(displacement_lift(&cone, r).1, 0.0);
    }
}
