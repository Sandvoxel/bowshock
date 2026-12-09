//! Barrowman's method, for comparison with the [`Aero`](crate::Aero) model: it is self-contained, takes a [`Vehicle`] and nothing
//! else, and no flight uses it.
//!
//! # Normal force and centre of pressure
//!
//! The linear theory of Barrowman (1967, M.S. thesis, "The Practical Calculation of the Aerodynamic Characteristics of Slender
//! Finned Vehicles"; also the 1966 NARAM-8 CP report), as transcribed in Niskanen (2009) chapter 3:
//!
//! * nose: `CNα = 2` (on its own base area), CP at 0.466 L for the ogive, 2/3 L for the cone, 1/2 L for the parabola, 1/3 L for
//!   the ellipse, and the centroid rule `L − V/A` (Barrowman's general form) for the von Karman nose;
//! * conical transition: `CNα = 2[(d_aft/d)² − (d_fore/d)²]` at `X + L/3 · [1 + (1 − d_fore/d_aft)/(1 − (d_fore/d_aft)²)]`;
//! * fins: `CNα = 4N (s/d)² / (1 + sqrt(1 + (2 L_m/(C_r + C_t))²))` times the body interference factor `1 + r/(s + r)`, `L_m` the
//!   length of the mid-chord line, CP at `X_m (C_r + 2C_t)/(3(C_r + C_t)) + ((C_r + C_t) − C_r C_t/(C_r + C_t))/6` behind the root
//!   leading edge (the quarter of the mean aerodynamic chord);
//! * no body lift, no compressibility and no fin-to-fin carry-over; an elliptical fin is taken as its trapezoid
//!   (`root_chord`, `tip_chord`, `span`, `sweep`). Tube fins and protuberances carry no normal force.
//!
//! # Drag
//!
//! Barrowman's own thesis drag method is not available to this project, so the drag is Niskanen's (2009, section 3.4 and appendix B)
//! transcription of the Barrowman-lineage build-up, equation by equation (zero angle of attack, motor off):
//!
//! * skin friction (3.77-3.85): one `Cf` for the whole rocket from its Reynolds number `R = V L/ν`: `1.48·10⁻²` below 10⁴, the
//!   turbulent fit `1/(1.5 ln R − 5.6)²` (3.78) up to the roughness-critical `R_crit = 51 (R_s/L)^-1.039` (3.79), `0.032 (R_s/L)^0.2` above
//!   it (3.80); compressibility `×(1 − 0.1M²)` subsonic (3.82), `/(1 + 0.15M²)^0.58` supersonic (3.83), `/(1 + 0.18M²)` for the
//!   roughness-limited value, never below the turbulent one (3.84); then `Cf (1 + 1/(2 f_B)) A_wet,body + (1 + 2t/c̄) A_wet,fins` over
//!   `A_ref` (3.85), `f_B` the rocket's fineness ratio, `c̄` the fins' mean aerodynamic chord, fin area both sides;
//! * nose pressure drag: `0.8 sin²φ` at low subsonic speed (3.86), `φ` the joint angle between nose and body (zero for a smooth
//!   joint); raised as `a M^b + (C_D)_{M=0}` (3.87) to the conical nose's value `sin ε` at Mach 1 (B.6) with slope `4/(γ+1)(1 − ½C_D)`
//!   (B.5), a cubic to the supersonic `2.1 sin²ε + 0.5 sin ε/√(M²−1)` at Mach 1.3 (B.4); tangent ogives follow the conical curve
//!   (B.4 end, shape factor 1 at κ = 1, B.8). Shoulders: the same with the area difference as reference. Boattails: base area ×
//!   base drag × `1` for `γ < 1`, `(3 − γ)/2` for `1 < γ < 3`, `0` above (3.88), `γ = l/(d₁ − d₂)`;
//! * base drag `0.12 + 0.13M²` / `0.25/M` (3.94) on the last segment's base;
//! * fins (3.89-3.93): leading edge `(1 − M²)^-0.417 − 1`, `1 − 1.785(M − 0.9)`, `1.214 − 0.502/M² + 0.1095/M⁴` (3.89) for rounded and
//!   airfoil edges, the stagnation drag `0.85 q_stag/q` (B.1, B.2) for a square edge, times `cos²Γ_L` (3.91); trailing edge the full
//!   base drag for a square edge, half for a rounded one, none for a tapering one (3.92), on the frontal area `N t s`.
//!
//! Gaps against the thesis: the transonic blend of the friction compressibility factor over Mach 0.9-1.1 is ours (the thesis gives
//! only the subsonic and supersonic factors); the thesis' experimental curves (Stoney) for the elliptical, parabolic and von Karman
//! noses are not in its text, so those noses use the conical curve with their own joint angle for the subsonic part; our sharp-edged
//! fin sections (double wedge, hexagonal, biconvex, leading-edge wedge) have no thesis counterpart and take the airfoil leading edge
//! (the wedge's trailing edge is a full square base, the others tapering); the boattail reference area of (3.88) is read as the area
//! the boattail removes from the base; fin-body interference and protuberances are not counted; the thesis' boundary layer is
//! assumed fully turbulent, as there.

use crate::aero::DragBreakdown;
use crate::analysis::MachPoint;
use crate::vehicle::{BodyKind, BodySegment, FinCrossSection, FinSet, NoseShape, Vehicle};
use std::f64::consts::PI;

/// The normal force of Barrowman's theory.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Normal {
    /// `CNα` per radian, on the reference area.
    pub cn_alpha: f64,
    /// Centre of pressure (m from the tip).
    pub cp: f64,
}

/// Normal-force slope `CNα` (per radian, on the reference area) and centre of pressure (m from the tip) of Barrowman's theory.
pub fn normal_force(vehicle: &Vehicle) -> Normal {
    let d = vehicle.reference_diameter;
    let mut slope = 0.0;
    let mut moment = 0.0;
    let mut add = |cn: f64, x: f64| {
        slope += cn;
        moment += cn * x;
    };
    for seg in &vehicle.body {
        match seg.kind {
            BodyKind::Nose(shape) => {
                let r = seg.aft_radius;
                add(2.0 * (r / (0.5 * d)).powi(2), seg.station + nose_cp(seg, shape));
            }
            BodyKind::Transition => {
                let (df, da) = (2.0 * seg.fore_radius, 2.0 * seg.aft_radius);
                let cn = 2.0 * ((da / d).powi(2) - (df / d).powi(2));
                if cn != 0.0 && da > 0.0 {
                    let k = df / da;
                    add(cn, seg.station + seg.length / 3.0 * (1.0 + (1.0 - k) / (1.0 - k * k)));
                }
            }
            BodyKind::Tube => {}
        }
    }
    for fins in &vehicle.fin_sets {
        let (cn, x) = fin_normal_force(fins, d);
        add(cn, x);
    }
    Normal { cn_alpha: slope, cp: if slope != 0.0 { moment / slope } else { 0.0 } }
}

/// Distance from the fore face of a nose to its CP.
fn nose_cp(seg: &BodySegment, shape: NoseShape) -> f64 {
    let l = seg.length;
    match shape {
        NoseShape::Conical => 2.0 / 3.0 * l,
        NoseShape::TangentOgive => 0.466 * l,
        NoseShape::Parabolic => 0.5 * l,
        NoseShape::Elliptical => l / 3.0,
        NoseShape::VonKarman => {
            // Barrowman's general rule: the CP of a body of revolution is its length less volume over base area.
            let n = 200;
            let h = l / n as f64;
            let volume: f64 = (0..n).map(|i| PI * seg.radius_at((i as f64 + 0.5) * h).powi(2) * h).sum();
            let base = PI * seg.aft_radius * seg.aft_radius;
            if base > 0.0 {
                l - volume / base
            } else {
                0.5 * l
            }
        }
    }
}

/// `CNα` and CP station of one fin set.
fn fin_normal_force(f: &FinSet, d: f64) -> (f64, f64) {
    let (cr, ct, s) = (f.root_chord, f.tip_chord, f.span);
    let mid_sweep = f.sweep + 0.5 * (ct - cr);
    let lm = s.hypot(mid_sweep);
    let denominator = 1.0 + (1.0 + (2.0 * lm / (cr + ct)).powi(2)).sqrt();
    let interference = 1.0 + f.body_radius / (s + f.body_radius);
    let cn = 4.0 * f64::from(f.count) * (s / d).powi(2) / denominator * interference;
    let x = f.station + f.sweep * (cr + 2.0 * ct) / (3.0 * (cr + ct)) + ((cr + ct) - cr * ct / (cr + ct)) / 6.0;
    (cn, x)
}

/// Skin friction coefficient of the whole rocket (3.78-3.84) at Reynolds number `re` for a rocket of length `length` and mean
/// roughness `rough`, at `mach`. The blend of the subsonic and supersonic factors over Mach 0.9-1.1 is not the thesis'.
fn friction_coefficient(re: f64, mach: f64, length: f64, rough: f64) -> f64 {
    let turbulent = if re < 1.0e4 { 1.48e-2 } else { 1.0 / (1.5 * re.ln() - 5.6).powi(2) };
    let ratio = rough / length;
    let limited = rough > 0.0 && re > 51.0 * ratio.powf(-1.039);
    let rough_cf = 0.032 * ratio.powf(0.2);
    let sub = if limited { rough_cf } else { turbulent } * (1.0 - 0.1 * mach * mach);
    let sup_turbulent = turbulent / (1.0 + 0.15 * mach * mach).powf(0.58);
    let sup = if limited { (rough_cf / (1.0 + 0.18 * mach * mach)).max(sup_turbulent) } else { sup_turbulent };
    if mach < 0.9 {
        sub
    } else if mach > 1.1 {
        sup
    } else {
        let t = (mach - 0.9) / 0.2;
        sub * (1.0 - t) + sup * t
    }
}

/// Base drag coefficient on the base area (3.94).
fn base_cd(mach: f64) -> f64 {
    if mach < 1.0 {
        0.12 + 0.13 * mach * mach
    } else {
        0.25 / mach
    }
}

/// Stagnation pressure drag of a blunt cylinder (B.1, B.2).
fn stagnation_cd(m: f64) -> f64 {
    let ratio = if m < 1.0 { 1.0 + m * m / 4.0 + m.powi(4) / 40.0 } else { 1.84 - 0.76 / (m * m) + 0.166 / m.powi(4) + 0.035 / m.powi(6) };
    0.85 * ratio
}

/// Pressure drag of a conical nose of half-apex angle `eps` whose subsonic limit is `cd0` (3.86, 3.87, B.4-B.6), on its base area.
fn cone_pressure_cd(eps: f64, cd0: f64, m: f64) -> f64 {
    let (sin, sin2) = (eps.sin(), eps.sin().powi(2));
    let supersonic = |m: f64| 2.1 * sin2 + 0.5 * sin / (m * m - 1.0).sqrt();
    let cd1 = sin;
    let slope1 = 4.0 / 2.4 * (1.0 - 0.5 * cd1);
    if m >= 1.3 {
        return supersonic(m);
    }
    if m >= 1.0 {
        // Cubic Hermite from (1, cd1, slope1) to (1.3, B.4, its slope).
        let h = 0.3;
        let t = (m - 1.0) / h;
        let (p0, p1) = (cd1, supersonic(1.3));
        let d1 = -0.5 * sin * 1.3 * (1.3f64 * 1.3 - 1.0).powf(-1.5);
        let (t2, t3) = (t * t, t * t * t);
        return (2.0 * t3 - 3.0 * t2 + 1.0) * p0 + (t3 - 2.0 * t2 + t) * h * slope1 + (-2.0 * t3 + 3.0 * t2) * p1 + (t3 - t2) * h * d1;
    }
    // Below Mach 1: a M^b + cd0 through (1, cd1) with slope1 there (3.87).
    let a = cd1 - cd0;
    if a <= 0.0 {
        return cd0;
    }
    a * m.powf(slope1 / a) + cd0
}

/// Zero-angle drag build-up at `mach`, with `re_per_m` the Reynolds number per metre of length (`V/ν`). Motor off.
pub fn drag(vehicle: &Vehicle, mach: f64, re_per_m: f64) -> DragBreakdown {
    let aref = vehicle.reference_area();
    let rref = 0.5 * vehicle.reference_diameter;
    let length = vehicle.length();
    let mut out = DragBreakdown::default();
    if aref <= 0.0 || length <= 0.0 {
        return out;
    }
    // Wetted areas, and the area-weighted roughness over body and fins.
    let mut wet_body = 0.0;
    let mut rough_area = 0.0;
    let mut max_d: f64 = 0.0;
    for seg in &vehicle.body {
        let n = 64;
        let h = seg.length / n as f64;
        let mut area = 0.0;
        for i in 0..n {
            let (r0, r1) = (seg.radius_at(i as f64 * h), seg.radius_at((i + 1) as f64 * h));
            area += PI * (r0 + r1) * h.hypot(r1 - r0);
        }
        wet_body += area;
        rough_area += seg.roughness * area;
        max_d = max_d.max(2.0 * seg.fore_radius.max(seg.aft_radius));
    }
    let mut wet_fins = 0.0;
    let mut fin_friction_scale = 0.0;
    for f in &vehicle.fin_sets {
        let area = 2.0 * f64::from(f.count) * f.fin_area();
        wet_fins += area;
        rough_area += f.roughness * area;
        let (cr, ct) = (f.root_chord, f.tip_chord);
        let mac = if cr + ct > 0.0 { 2.0 / 3.0 * (cr + ct - cr * ct / (cr + ct)) } else { 0.0 };
        if mac > 0.0 {
            fin_friction_scale += (1.0 + 2.0 * f.thickness / mac) * area;
        }
    }
    let wet = wet_body + wet_fins;
    if wet > 0.0 && max_d > 0.0 {
        let cf = friction_coefficient(re_per_m * length, mach, length, rough_area / wet);
        let body = (1.0 + 0.5 * max_d / length) * wet_body;
        out.friction = cf * body / aref;
        out.fins += cf * fin_friction_scale / aref;
    }
    // Body pressure drag (3.86-3.88, B).
    for seg in &vehicle.body {
        let (rf, ra, l) = (seg.fore_radius, seg.aft_radius, seg.length.max(1e-12));
        match seg.kind {
            BodyKind::Nose(_) => {
                // The nose cone's joint angle is the slope of its profile at the base; the supersonic curve is the conical one of the
                // same length and diameter (ogives: shape factor 1).
                let h = 1.0e-3 * l;
                let phi = ((ra - seg.radius_at(l - h)) / h).atan();
                let eps = (ra / l).atan();
                out.pressure += cone_pressure_cd(eps, 0.8 * phi.sin().powi(2), mach) * (ra / rref).powi(2);
            }
            BodyKind::Transition if ra > rf => {
                let eps = ((ra - rf) / l).atan();
                out.pressure += cone_pressure_cd(eps, 0.8 * eps.sin().powi(2), mach) * (ra * ra - rf * rf) / (rref * rref);
            }
            BodyKind::Transition if ra < rf => {
                let gamma = l / (2.0 * (rf - ra));
                let k = if gamma < 1.0 {
                    1.0
                } else if gamma < 3.0 {
                    (3.0 - gamma) / 2.0
                } else {
                    0.0
                };
                out.pressure += (rf * rf - ra * ra) / (rref * rref) * base_cd(mach) * k;
            }
            _ => {}
        }
    }
    // Base drag of the last segment's aft face (3.94).
    if let Some(last) = vehicle.body.iter().max_by(|a, b| a.aft_station().total_cmp(&b.aft_station())) {
        out.base = base_cd(mach) * (last.aft_radius / rref).powi(2);
    }
    // Fin pressure drag (3.89-3.93), on the frontal area N t s.
    for f in &vehicle.fin_sets {
        let edge = f64::from(f.count) * f.span * f.thickness / aref;
        let cos_le = f.span / f.span.hypot(f.sweep).max(1e-12);
        let (square_le, te) = match f.cross_section {
            FinCrossSection::Square => (true, 1.0),
            FinCrossSection::Rounded => (false, 0.5),
            FinCrossSection::LeWedge(_) => (false, 1.0),
            FinCrossSection::Airfoil | FinCrossSection::DoubleWedge | FinCrossSection::Hexagonal(_) | FinCrossSection::Biconvex => (false, 0.0),
        };
        let le = if square_le { stagnation_cd(mach) } else { leading_edge_cd(mach) };
        out.fins += (le * cos_le * cos_le + te * base_cd(mach)) * edge;
    }
    out.total = out.friction + out.pressure + out.base + out.fins;
    out
}

/// Leading-edge pressure drag of a rounded fin edge, flow perpendicular to it (3.89).
fn leading_edge_cd(mach: f64) -> f64 {
    if mach < 0.9 {
        (1.0 - mach * mach).powf(-0.417) - 1.0
    } else if mach < 1.0 {
        1.0 - 1.785 * (mach - 0.9)
    } else {
        1.214 - 0.502 / mach.powi(2) + 0.1095 / mach.powi(4)
    }
}

/// Barrowman's numbers at `mach` as a [`MachPoint`]: margin from `cg`, drag at the Reynolds number per metre `re_per_m`.
pub fn point(vehicle: &Vehicle, cg: f64, mach: f64, re_per_m: f64) -> MachPoint {
    points(vehicle, cg, &[(mach, re_per_m)]).remove(0)
}

/// [`point`] for each `(mach, re_per_m)` of `at`: the stability, which does not depend on the Mach number, is worked out once.
pub fn points(vehicle: &Vehicle, cg: f64, at: &[(f64, f64)]) -> Vec<MachPoint> {
    let nf = normal_force(vehicle);
    at.iter()
        .map(|&(mach, re_per_m)| MachPoint {
            mach,
            margin_cal: (nf.cp - cg) / vehicle.reference_diameter,
            cp: nf.cp,
            cn_alpha: nf.cn_alpha,
            drag: drag(vehicle, mach, re_per_m),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vehicle::{FinCrossSection, FinPlanform, Labels};

    fn seg(station: f64, length: f64, kind: BodyKind) -> BodySegment {
        BodySegment {
            station,
            length,
            fore_radius: if matches!(kind, BodyKind::Nose(_)) { 0.0 } else { 0.025 },
            aft_radius: 0.025,
            kind,
            tip_radius: 0.0,
            roughness: 0.0,
            aft_bore_radius: 0.0,
        }
    }

    /// Ogive nose 0.2 m, tube 0.4 m, 3 fins (Cr 0.1, Ct 0.05, s 0.06, sweep 0.04) at 0.5 m, d = 0.05 m.
    pub(crate) fn simple() -> Vehicle {
        Vehicle {
            reference_diameter: 0.05,
            body: vec![seg(0.0, 0.2, BodyKind::Nose(NoseShape::TangentOgive)), seg(0.2, 0.4, BodyKind::Tube)],
            fin_sets: vec![FinSet {
                count: 3,
                station: 0.5,
                body_radius: 0.025,
                root_chord: 0.1,
                tip_chord: 0.05,
                span: 0.06,
                sweep: 0.04,
                thickness: 0.002,
                cross_section: FinCrossSection::Square,
                cant: 0.0,
                roughness: 0.0,
                planform: FinPlanform::Trapezoidal,
                mid_chord_cos: None,
                root_extent: None,
                angles: Vec::new(),
                parent: 0,
                bodies: 1,
            }],
            tube_fins: Vec::new(),
            protuberances: Vec::new(),
            stages: Vec::new(),
            labels: Labels::default(),
        }
    }

    #[test]
    fn matches_the_hand_calculation() {
        // Fins: 4·3·(0.06/0.05)² / (1 + sqrt(1 + (2·0.061847/0.15)²)) · (1 + 0.025/0.085) = 9.7391 at 0.5 + 0.037222 m;
        // nose: 2 at 0.466·0.2 m.
        let nf = normal_force(&simple());
        assert!((nf.cn_alpha / 11.7391 - 1.0).abs() < 0.01, "{}", nf.cn_alpha);
        assert!((nf.cp / 0.461574 - 1.0).abs() < 0.01, "{}", nf.cp);
    }

    #[test]
    fn drag_is_positive_and_summed() {
        for m in [0.1, 0.3, 0.95, 2.0] {
            let d = drag(&simple(), m, m * 340.0 / 1.5e-5);
            assert!(d.total > 0.0 && (d.total - (d.friction + d.pressure + d.base + d.fins)).abs() < 1e-12);
        }
    }

    #[test]
    fn friction_follows_the_thesis_equations() {
        // (3.78) at R = 10⁶, smooth, M = 0: 1/(1.5 ln 10⁶ − 5.6)² = 1/(15.1224)² = 0.0043731.
        assert!((friction_coefficient(1.0e6, 0.0, 1.0, 0.0) / 0.0043731 - 1.0).abs() < 1e-3);
        // Below 10⁴ (3.81) and the subsonic factor (3.82).
        assert!((friction_coefficient(5.0e3, 0.5, 1.0, 0.0) - 1.48e-2 * 0.975).abs() < 1e-12);
        // Roughness-limited (3.79, 3.80): R_s/L = 1e-5 gives R_crit = 51·1e-5^-1.039 ≈ 7.9e6.
        assert!((friction_coefficient(1.0e8, 0.0, 1.0, 1.0e-5) / (0.032 * 1.0e-5f64.powf(0.2)) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn drag_has_no_kink_through_the_low_subsonic_range() {
        // No switch of formula at R = 5.4·10⁵ (Mach 0.15-0.2 on a metre-long rocket): from Mach 0.1 to 0.3 the friction-dominated
        // drag falls smoothly, so its curve stays convex and each step's change shrinks.
        let cd: Vec<f64> = (10..=30).map(|i| drag(&simple(), i as f64 * 0.01, i as f64 * 0.01 * 340.0 / 1.46e-5).total).collect();
        assert!(cd.windows(3).all(|w| w[0] - 2.0 * w[1] + w[2] > 0.0), "{cd:?}");
    }

    #[test]
    fn the_cone_curve_meets_its_boundary_conditions() {
        let eps = 0.1f64;
        assert!((cone_pressure_cd(eps, 0.8 * eps.sin().powi(2), 1.0) - eps.sin()).abs() < 1e-12, "(B.6) at Mach 1");
        let sup = 2.1 * eps.sin().powi(2) + 0.5 * eps.sin() / (1.3f64 * 1.3 - 1.0).sqrt();
        assert!((cone_pressure_cd(eps, 0.0, 1.3) - sup).abs() < 1e-12, "(B.4) at Mach 1.3");
        assert!((cone_pressure_cd(eps, 0.0, 1.0 - 1e-9) - cone_pressure_cd(eps, 0.0, 1.0 + 1e-9)).abs() < 1e-6, "continuous at Mach 1");
    }
}
