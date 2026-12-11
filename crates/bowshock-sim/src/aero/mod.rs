//! Barrowman aerodynamics: normal force, centre of pressure and drag build-up.
//!
//! * Normal force slope and CP follow Barrowman (1967) for noses, transitions and fins, with
//!   the extensions of Niskanen (2009, *Development of an Open Source model rocket simulation
//!   software*, ch. 3): viscous crossflow body lift `eta Cd_n A_plan/A_ref sin^2(alpha)/alpha` (Jorgensen, NASA TN D-7228 and TR R-474: crossflow
//!   drag coefficient against crossflow Mach and Reynolds number, finite-length factor; see [`crossflow`]) acting at the
//!   planform centroid (so the CP moves with angle of attack), the fin lift of [`fin_lift`] (Diederich with
//!   compressibility correction and the body-fin interference factor `K_fb = 1 + r/(s + r)` up to Mach 0.9; finite-span supersonic
//!   linear lifting-surface theory, [`wing_theory`], with its own centre of pressure and the slender-body wing-body interference
//!   `(1 + r/(s + r))^2` from Mach 1.2; a quartic and a smoothstep between), each
//!   fin's lift scaled by `sin^2` of its roll angle from the crossflow ([`CROSSFLOW_ROLL`]), and
//!   the fin-fin interference loss of 5 or more fins on one body ([`fin_fin_factor`]).
//! * Drag follows Niskanen (2009, section 3.4; after Hoerner, *Fluid-Dynamic Drag*, 1965): flat-plate
//!   skin friction (Schlichting) with the laminar/turbulent transition rule, roughness limit and
//!   compressibility corrections; nose/shoulder pressure drag: the exact Taylor-Maccoll cone, second-order
//!   shock expansion (Syvertson and Dennis, NACA Rep. 1328) for the ogive, von Karman and parabolic noses, and the NASA TR R-100
//!   (Stoney) transonic nose data below the Mach number where the theory applies ([`nose`], `tables`);
//!   stagnation and base drag (Fleeman); fin leading/trailing-edge drag per cross-section;
//!   launch lug drag (Darcy-Weisbach pipe flow, Swamee & Jain 1976) and rail button drag
//!   (Gaudet & Winter, RAE TM Aero 1538); and an angle-of-attack multiplier on axial drag that is our
//!   own engineering fit (see [`axial_drag_multiplier`]).
//!
//! Coefficients are referenced to the vehicle reference area; stations are from the nose tip.

mod base;
pub mod calibration;
mod crossflow;
mod drag;
mod fin;
mod fin_lift;
mod interference;
mod jet;
mod model;
mod nose;
mod tables;
#[cfg(test)]
mod tests;
mod uncertainty;
mod wing_theory;

use crate::drag_table::DragTable;
use crate::tube_fins::TubeFinCalc;
use crate::vehicle::{FinCrossSection, Labels};
pub use jet::Exhaust;
use std::sync::Arc;
use tables::Table;
pub use uncertainty::{AeroDraw, AeroUncertainty};
use wing_theory::LazyWing;

pub use drag::axial_drag_multiplier;
pub(crate) use drag::lug_drag;
pub use fin::{fin_fin_factor, roll_factor, CROSSFLOW_ROLL};
pub(crate) use fin_lift::FIN_STALL;

/// Per-component and total normal-force data at a flight condition.
#[derive(Clone, Debug, PartialEq)]
pub struct Stability {
    /// Total normal force coefficient slope, `CN/alpha`, per radian.
    pub cn_alpha: f64,
    /// Centre of pressure station from the tip (m).
    pub cp: f64,
    /// `(component name, CN_alpha per rad, CP station m)` for each component with lift.
    pub components: Vec<(String, f64, f64)>,
}

/// Normal force of the whole vehicle at one flight condition (see [`Aero::normal_force`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NormalForce {
    /// Total normal force coefficient slope, `CN/alpha`, per radian (as [`Stability::cn_alpha`]).
    pub cn_alpha: f64,
    /// Centre of pressure station from the tip (m).
    pub cp: f64,
    /// `sum CN_alpha_i x_i` over the components (m).
    s1: f64,
    /// `sum CN_alpha_i x_i^2` over the components (m^2).
    s2: f64,
}

impl NormalForce {
    /// `sum CN_alpha_i (x_i - cg)^2` (m^2): each lifting component, at its own CP station `x_i`, sees the angle of attack
    /// `w (x_i - cg)/V` from a pitch or yaw rate `w` about the centre of gravity at station `cg`, so the damping moment
    /// is `-1/2 rho V A_ref (sum CN_alpha_i (x_i - cg)^2) w` (strip theory: Barrowman 1967; Mandell, Caporaso & Bengen,
    /// *Topics in Advanced Model Rocketry*, 1973, the fin pitch damping term). The slender-body sum rule `CN_alpha (x_end - cg)^2` of Bryson (1953) and
    /// Sacks (NACA TN 3283, 1954) was scored against it: with the subsonic fin carry-over of [`FinCalc`] it over-predicts the Basic Finner CFD
    /// and free-flight pitch damping, with the strip sum it is within the scatter of the training data (`docs/aero-changelog.md`).
    pub fn damping_sum(&self, cg: f64) -> f64 {
        (self.s2 - 2.0 * cg * self.s1 + cg * cg * self.cn_alpha).max(0.0)
    }

    /// The normal force with every lifting component's slope scaled by `cn_scale` and the whole lift moved `cp_shift` metres aft
    /// (negative: forward), the model-form perturbation of [`AeroDraw`]. The centre of pressure moves by `cp_shift`; the sums of the
    /// damping follow as if each component had moved with it: `sum k CN_i (x_i + d) = k (s1 + d CN)` and
    /// `sum k CN_i (x_i + d)^2 = k (s2 + 2 d s1 + d^2 CN)`.
    #[must_use]
    pub fn perturbed(&self, cn_scale: f64, cp_shift: f64) -> NormalForce {
        NormalForce {
            cn_alpha: self.cn_alpha * cn_scale,
            cp: self.cp + cp_shift,
            s1: cn_scale * (self.s1 + cp_shift * self.cn_alpha),
            s2: cn_scale * (self.s2 + 2.0 * cp_shift * self.s1 + cp_shift * cp_shift * self.cn_alpha),
        }
    }
}

/// Roll moment coefficients of the fins at one Mach number (see [`Aero::roll`]): the moment about the nose axis, right-handed
/// about the nose direction (clockwise seen from behind, the sense in which a fin's roll angle increases), is
/// `q (forcing + damping w / V)` for a roll rate `w` in the same sense and air speed `V`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RollAero {
    /// Cant forcing `sum N K CN_alpha_1 A_ref cant arm` (m^3, `q` times it is the moment in N m).
    pub forcing: f64,
    /// Roll damping `-sum N K CN_alpha_1 A_ref arm2` (m^4, at most 0): each fin section at distance `r` from the axis meets
    /// the angle of attack `w r / V` (strip theory, Barrowman 1967).
    pub damping: f64,
}

/// Drag coefficient (reference-area based) broken into the categories the UI stacks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DragBreakdown {
    /// Body skin friction.
    pub friction: f64,
    /// Body pressure drag (nose/transition wave drag, stagnation on blunt faces).
    pub pressure: f64,
    /// Base drag (body bases; fin trailing edges are counted in `fins`).
    pub base: f64,
    /// Fins: skin friction plus leading/trailing-edge pressure drag.
    pub fins: f64,
    /// Launch lugs and rail buttons.
    pub protuberances: f64,
    /// Sum of all of the above.
    pub total: f64,
}

impl DragBreakdown {
    /// This breakdown with every category multiplied by `k`.
    pub fn scaled(&self, k: f64) -> DragBreakdown {
        DragBreakdown {
            friction: self.friction * k,
            pressure: self.pressure * k,
            base: self.base * k,
            fins: self.fins * k,
            protuberances: self.protuberances * k,
            total: self.total * k,
        }
    }

    /// This breakdown with `total` set to the sum of the categories.
    fn summed(mut self) -> DragBreakdown {
        self.total = self.friction + self.pressure + self.base + self.fins + self.protuberances;
        self
    }
}

/// Normal force and drag of one vehicle component (see [`Aero::components`]).
#[derive(Clone, Debug, PartialEq)]
pub struct ComponentAero {
    /// Display name of the component's source part.
    pub name: String,
    /// Model part the component was built from.
    pub part: Option<bowshock_model::PartId>,
    /// Normal force coefficient slope, per radian (0 for a component without lift).
    pub cn_alpha: f64,
    /// Centre of pressure station from the tip (m), NaN for a component without lift.
    pub cp: f64,
    /// Drag at the condition, axial-drag multiplier applied; a drag override is the whole drag, in the component's category.
    pub drag: DragBreakdown,
    /// Whether the drag is the label's override rather than the build-up.
    pub overridden: bool,
}

/// One component of the vehicle, by its index in the vehicle's list of that kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Comp {
    Body(usize),
    Fin(usize),
    TubeFin(usize),
    Prot(usize),
}

// ---------------------------------------------------------------------------------------------
// Geometry preprocessing.
// ---------------------------------------------------------------------------------------------

/// Nose/shoulder pressure-drag model of one body segment.
#[derive(Clone, Debug)]
enum Pressure {
    None,
    /// `stagnation_cd * area / A_ref`.
    Stagnation {
        area: f64,
    },
    /// `base_cd * area * scale / A_ref` (boat-tails).
    Base {
        area: f64,
        scale: f64,
    },
    /// A converging frustum of at most 15 degrees: from Mach 1.2 its own pressure drag from the method-of-characteristics solution of the afterbody (`supersonic`,
    /// [`nose::afterbody_pressure_cd`]; Stoney's afterbody equation, TR R-100 eq. 1, where that does not apply), Niskanen's rule (`fallback`, a
    /// [`Pressure::Base`] without its Mach dependence) below Mach 0.8, a smootherstep between (see [`drag::boat_tail_cd`]).
    BoatTail {
        /// Fore cross-section area (the maximum section of the afterbody), m^2.
        area_max: f64,
        /// Aft radius over fore radius.
        radius_ratio: f64,
        /// Afterbody slope, degrees.
        slope_deg: f64,
        /// Niskanen's annulus area and scale.
        annulus: f64,
        scale: f64,
        /// This segment's part of the afterbody's drag: 1 for a frustum alone, its annulus area over that of the whole run of frusta ([`drag::merge_afterbodies`]).
        share: f64,
        /// This frustum's own supersonic pressure drag on `area_max` against Mach number ([`nose::afterbody_pressure_cd`] at [`nose::AFTERBODY_MACH`]); `None` where
        /// the method never applies.
        supersonic: Option<Table>,
    },
    /// `table(M) * area / A_ref`.
    Table {
        table: Table,
        area: f64,
    },
    /// A spherically blunted nose (**own estimate**, see `tables::blunt_nose_cd`):
    /// `(table(M) (1 - k^2) + cap_cd(M) k^2) * area / A_ref` with `k = r_n / R`, `area` the nose base area, `table` the pressure
    /// drag of the sharp profile the tip sits on and `hemisphere` the nose table of a hemisphere (the cap's subsonic drag).
    BluntTable {
        table: Table,
        hemisphere: Table,
        tip_ratio: f64,
        area: f64,
    },
}

#[derive(Clone, Debug)]
struct BodyCalc {
    name: String,
    cna: f64,
    cp: f64,
    plan_area: f64,
    plan_cp: f64,
    wet_area: f64,
    roughness: f64,
    pressure: Pressure,
    /// Forward-facing exposed annulus (step up in radius) area (m^2), stagnation drag.
    front_face: f64,
    /// Backward-facing exposed annulus area (m^2), base drag.
    back_face: f64,
    /// Part of `back_face` that is the floor of the hollow of an open aft end (m^2): 0 for a closed base ([`base`]'s open-end rule).
    bore_area: f64,
    /// Cross-section area (m^2) the base stands behind: the largest section of the afterbody that ends in it ([`drag::terminal_base_ahead`]), else `back_face`.
    base_ahead: f64,
    is_last: bool,
    /// `(station of strip centre, planform area of strip)` over the segment, for the crossflow damping (moved to [`Aero::strips`] by [`Aero::new`]).
    strips: Vec<(f64, f64)>,
    /// Normal force induced on a cylinder behind a nose (supersonic), see [`CarryOver`].
    carry: Option<CarryOver>,
    /// Blunted nose: `(share of the base area the tip sphere covers seen along the axis, station of the middle of the sphere)`; supersonically the
    /// sphere carries no normal force (its pressure acts through its centre: Newtonian), so the slender-body nose lift of that share is removed,
    /// blended in with the carry-over's weight from Mach 1.0 to 1.4 ([`CARRY_BLEND_LO`], [`CARRY_BLEND_TOP`]).
    cap: Option<(f64, f64)>,
    /// A conical nose: the normal-force slope of the yawing cone over the slender-body 2 (`nose::cone_cna`, the value the carry-over behind it is
    /// built on, NACA Rep. 1328 Fig. 4), taken in supersonically with the carry-over's weight; 1 for every other segment.
    cone_lift: f64,
}

/// The lift that the flow over the nose induces on the cylindrical segment behind it (NACA Rep. 1328 Appendix C, [`nose::carry_over_table`]).
#[derive(Clone, Debug)]
struct CarryOver {
    /// `(Mach, a, g2)`: the loading at `s` calibers behind the shoulder is `a g2 exp(-g2 s)` (nose-base-area normal-force slope per caliber).
    table: Vec<(f64, f64, f64)>,
    /// Nose fineness ratio, nose base area over the reference area, nose base diameter (m), station of the nose vertex (m).
    fineness: f64,
    area_ratio: f64,
    diameter: f64,
    vertex: f64,
    /// Start and end of the segment behind the shoulder, in nose base diameters.
    s0: f64,
    s1: f64,
    /// `exp(-s0)` and `exp(-s1)`: the ends of the segment in the subsonic increment's decay.
    e: (f64, f64),
}

impl CarryOver {
    /// Weight of the supersonic closed form against Moore's subsonic increment at `mach`: a smootherstep over Mach 1.0 to 1.4, moved up for
    /// slender noses so that it is fully on from `M/f_n = 0.4` (`f_n` the fineness ratio, nose length over base diameter): the closed form is
    /// derived and compared with measurements for `M/f_n` of 0.4 to 2 (Syvertson and Dennis, NACA Rep. 1328, whose theory only reduces to the
    /// slender-body result as `M/f_n` tends to 0), so it comes in from `M/f_n = 0.2` and not before Mach 1.0 (**own ramp**).
    fn closed_form_weight(&self, mach: f64) -> f64 {
        nose::smootherstep((CARRY_BLEND_LO).max(0.2 * self.fineness), (CARRY_BLEND_TOP).max(0.4 * self.fineness), mach)
    }

    /// `(CN_alpha on the reference area, CP station)` of the lift the cylinder behind the nose carries at `mach`. Supersonic: the closed form
    /// of NACA Rep. 1328 Appendix C (`table`, held at its first value below its lowest Mach number). Below Mach 1.2: Moore's empirical
    /// afterbody increment ([`afterbody_increment`], AP09 Fig. 3) loaded like the closed form with one caliber of decay length (Moore's
    /// Fig. 4: the load acts 0.35 caliber behind the shoulder for a one-caliber afterbody and 0.245 of the afterbody length behind it for a
    /// long one; own fit of that figure). The two are blended by a smootherstep over Mach 1.0 to 1.4 ([`CARRY_BLEND_LO`], [`CARRY_BLEND_TOP`]).
    fn lift(&self, mach: f64) -> (f64, f64) {
        let w = self.closed_form_weight(mach);
        let (e0, e1) = self.e;
        let (mut lift, mut moment) = (0.0, 0.0);
        if w < 1.0 {
            // the subsonic increment: loading `delta exp(-s)` per caliber behind the shoulder
            let delta = (1.0 - w) * afterbody_increment(mach);
            lift += delta * (e0 - e1);
            moment += delta * ((self.fineness + self.s0 + 1.0) * e0 - (self.fineness + self.s1 + 1.0) * e1);
        }
        if w > 0.0 && !self.table.is_empty() {
            let t = &self.table;
            let i = t.partition_point(|p| p.0 <= mach).clamp(1, t.len().max(2) - 1);
            let (a, g) = if t.len() == 1 || mach <= t[0].0 {
                (t[0].1, t[0].2)
            } else if mach >= t[t.len() - 1].0 {
                (t[t.len() - 1].1, t[t.len() - 1].2)
            } else {
                let (p, q) = (t[i - 1], t[i]);
                let f = (mach - p.0) / (q.0 - p.0);
                (p.1 + (q.1 - p.1) * f, p.2 + (q.2 - p.2) * f)
            };
            let (e0, e1) = ((-g * self.s0).exp(), (-g * self.s1).exp());
            let closed = a * (e0 - e1);
            if closed > 0.0 {
                // first moment about the nose vertex, in calibers (Report 1328 eq. C2)
                lift += w * closed;
                moment += w * a * ((self.fineness + self.s0 + 1.0 / g) * e0 - (self.fineness + self.s1 + 1.0 / g) * e1);
            }
        }
        if lift <= 0.0 {
            return (0.0, 0.0);
        }
        (lift * self.area_ratio, self.vertex + self.diameter * moment / lift)
    }
}

/// Moore's empirical increment of the normal-force slope of a long cylinder behind a nose at subsonic and transonic speeds (per radian on the
/// nose base area; F. G. Moore, *Approximate Methods for Weapon Aerodynamics*, AIAA 2000, and Moore and Moore, AP09, API Report 3, 2008,
/// Fig. 3, read off the figure to +-0.02): none up to Mach 0.4, 0.055 at 0.6, 0.145 at 0.7, 0.25 at 0.8, 0.335 at 1.0 and 0.19 at 1.2 (AP09
/// revised value), the saturation value for an afterbody of three calibers or more.
fn afterbody_increment(mach: f64) -> f64 {
    const NODES: [(f64, f64); 6] = [(0.4, 0.0), (0.6, 0.055), (0.7, 0.145), (0.8, 0.25), (1.0, 0.335), (1.2, 0.19)];
    if mach <= NODES[0].0 {
        return 0.0;
    }
    let i = NODES.partition_point(|n| n.0 <= mach);
    if i >= NODES.len() {
        return NODES[NODES.len() - 1].1;
    }
    let (p, q) = (NODES[i - 1], NODES[i]);
    p.1 + (q.1 - p.1) * (mach - p.0) / (q.0 - p.0)
}

/// Mach numbers between which the supersonic nose-induced lift (Rep. 1328 Appendix C) takes over from the subsonic increment of Moore, as a
/// smootherstep: fully on from `CARRY_BLEND_TOP`.
const CARRY_BLEND_TOP: f64 = 1.4;
const CARRY_BLEND_LO: f64 = 1.0;

#[derive(Clone, Debug)]
struct FinCalc {
    name: String,
    n: f64,
    area: f64,
    span: f64,
    ar: f64,
    cos_mid: f64,
    cos_lead: f64,
    mac_lead: f64,
    /// Lift multiplier of the set on top of one fin's slope (which includes the body-fin interference): `sum sin^2(theta - phi_i)`
    /// over the fins (`N/2` for 3+ evenly spaced fins) times the fin-fin factor.
    lift: f64,
    /// Root chord span `(leading edge, trailing edge)` stations, for the fin-fin interference count.
    root: (f64, f64),
    parent: u64,
    /// Fins on each body the set stands on.
    per_body: f64,
    /// Mean aerodynamic chord `∫c² dy / ∫c dy`.
    mac: f64,
    thickness: f64,
    roughness: f64,
    cross: FinCrossSection,
    /// The fin-fin factor: the lift multiplier of one fin that sees the flow face-on (the roll moments).
    unit_lift: f64,
    /// `r/(r + s)`: body radius over the semispan of the whole wing-body, the parameter of the body-fin interference.
    tau: f64,
    /// `K_W(B)` and `K_B(W)` of slender-body theory at `tau` ([`fin_lift::wing_in_body`]), worked out once.
    wb: (f64, f64),
    /// The plateau of the subsonic carry-over centre ([`FinCalc::carry_plateau`]).
    plateau: f64,
    /// The coefficients of the quartic of the transonic band of the lift slope, with the `A_ref` they were made for, solved on first use
    /// ([`FinCalc::cna1_linear`]).
    quartic: std::sync::OnceLock<(u64, [f64; 4])>,
    /// The plateau of the wave drag of a wedge section (`bowshock_reference::fin_wave::exact_wedge_wave_drag`) against Mach number, solved on first use ([`FinCalc::wedge_wave`]).
    wedge_wave: std::sync::OnceLock<Vec<f64>>,
    /// Root chord (m) and the station of its leading edge (m from the tip), for the centre of pressure of the lifting-surface theory.
    root_chord: f64,
    root_le: f64,
    /// Lift slope and chordwise loading of the planform against Mach number, solved on first use ([`wing_theory`]).
    wing: LazyWing,
    /// Cant angle (rad).
    cant: f64,
    /// Arm from the body axis of the fin's lift (chord-weighted mean span station, m).
    roll_arm: f64,
    /// Chord-weighted mean-square arm from the body axis (m^2).
    roll_arm2: f64,
    /// Whether the set stands on the core body (pod fins are not on the rocket's axis).
    on_core: bool,
    /// Share of the root chord that stands on a body of constant radius: the wing-body interference of NACA Rep. 1307 is derived for
    /// "uniform-diameter sections", so the lift carried over onto the body is weighted by it (see [`FinCalc::k_subsonic`]).
    cylinder: f64,
    /// Length (m) of the constant-radius body behind the root trailing edge: the afterbody of the supersonic planar model of the carry-over.
    afterbody: f64,
    /// Roll offset of the first fin of the set from the +Y axis, modulo the spacing `2 pi/N` (rad): two sets are in line when their counts and offsets agree.
    phase: f64,
    /// Indices of the fin sets ahead of this one whose wing vortices pass through it ([`FinCalc::wake_factor`]).
    ahead: Vec<usize>,
}

#[derive(Clone, Debug)]
enum ProtCalc {
    Lug { inner_diameter: f64, inner_area: f64, frontal: f64, length: f64, roughness: f64 },
    Button { station: f64, height: f64, diameter: f64 },
}

/// Surface roughness assumed for launch-lug bores, 60 um: an own estimate (Niskanen 2009 takes the regular paint of OpenRocket for the bore; no published roughness of a lug
/// bore exists, and the surface finish of the airframe, [`bowshock_model::Finish`], does not apply inside it).
const LUG_ROUGHNESS: f64 = 60e-6;

/// Aerodynamic model of one vehicle configuration.
#[derive(Clone, Debug)]
pub struct Aero {
    /// Boundary-layer displacement lift of the constant-radius body: `(share of the lift, station of its centre)` of each body segment and the lift
    /// itself (`CN_alpha` per radian, [`DISPLACEMENT_LIFT`]); see [`Aero::displacement_lift`].
    displacement: Vec<(f64, f64)>,
    displacement_slope: f64,
    d_ref: f64,
    a_ref: f64,
    length: f64,
    body_length: f64,
    max_diameter: f64,
    motor_exit_area: f64,
    /// Distance (m) of the nozzle exit plane aft of the rocket's aft end (negative: inside it), of the motor with the largest exit.
    exit_offset: f64,
    perfect_finish: bool,
    bodies: Vec<BodyCalc>,
    /// Every body's `(station of strip centre, planform area of strip)` in order, for the crossflow damping ([`Aero::crossflow_sum`]).
    strips: Vec<(f64, f64)>,
    /// The body's `eta Cd_n` for the crossflow of a turning body, as far as it does not depend on the Mach number.
    rotation: crossflow::RotationCd,
    fins: Vec<FinCalc>,
    tube_fins: Vec<TubeFinCalc>,
    prots: Vec<ProtCalc>,
    /// The roughness-limited skin friction `0.032 (eps/L)^0.2` of each body segment, fin set and tube fin set, in that order (`L` the
    /// rocket length; for a fin set its mean aerodynamic chord), before its Mach correction: it depends on the geometry alone, so it is
    /// worked out once rather than at every drag evaluation.
    rough_limits: Vec<f64>,
    /// Names, source parts and drag overrides of the components (see [`Labels`]).
    labels: Labels,
    /// CFD drag table flown instead of the build-up, which then supplies the corrections.
    table: Option<Arc<DragTable>>,
    /// The calibration factors applied to the build-up terms ([`calibration`]); `None` is the physics-only model.
    factors: calibration::Applied,
}

#[cfg(test)]
mod carry_over_tests {
    use super::*;

    #[test]
    fn moores_afterbody_increment_is_the_figure_it_was_read_from() {
        for (m, v) in [(0.3, 0.0), (0.4, 0.0), (0.6, 0.055), (0.7, 0.145), (0.8, 0.25), (1.0, 0.335), (1.2, 0.19), (2.0, 0.19)] {
            assert!((afterbody_increment(m) - v).abs() < 1e-12, "Mach {m}");
        }
        assert!((afterbody_increment(0.75) - 0.1975).abs() < 1e-12);
    }

    #[test]
    fn the_lift_behind_the_nose_grows_through_the_transonic_range_and_has_no_jump_where_the_two_methods_meet() {
        let aero = Aero::new(&tests::typical());
        let carry = aero.bodies[1].carry.as_ref().expect("the tube behind the nose carries the nose's lift");
        let lift = |m: f64| carry.lift(m).0;
        // none below Mach 0.4, then Moore's rise
        assert_eq!(lift(0.3), 0.0);
        assert!(lift(0.6) > 0.0 && lift(0.6) < lift(0.8) && lift(0.8) < lift(1.0));
        // a 0.5 m tube of 0.025 m radius is 10 calibers: the increment is saturated (1 - e^-10 of it), per radian on the nose base area
        let saturated = |m: f64| afterbody_increment(m) * carry.area_ratio;
        assert!(lift(1.0) <= saturated(1.0) && lift(1.0) > 0.999 * saturated(1.0));
        // continuous across the blend (Mach 1.0 to 1.4) and beyond: the steps of 0.01 in Mach stay small
        let l: Vec<f64> = (90..=200).map(|i| lift(f64::from(i) / 100.0)).collect();
        assert!(l.windows(2).all(|w| (w[1] - w[0]).abs() < 0.06), "{l:?}");
        // the load acts behind the shoulder, within the tube
        for m in [0.7, 1.0, 1.2, 2.0] {
            let cp = carry.lift(m).1;
            assert!(cp > carry.vertex + carry.diameter * carry.fineness && cp < carry.vertex + carry.diameter * (carry.fineness + carry.s1), "Mach {m}: {cp}");
        }
    }
}
