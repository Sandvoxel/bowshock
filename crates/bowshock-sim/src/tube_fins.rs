//! Tube fins: open tubes against the body with air flowing through them, each computed alone, times the tube count, on the reference area.
//! Normal force is Ribner's ring airfoil (1947); drag is friction plus bore, annulus and interstice pressure drag (Niskanen 2009, section 3.1.1).

use crate::aero::{lug_drag, FIN_STALL};
use crate::vehicle::TubeFinSet;
use std::f64::consts::PI;

const SUBSONIC_CP_POS: f64 = 0.25;
const SUPERSONIC_CP_OFFSET: f64 = 0.67;
const LOW_AR_CP_BRIDGE_START: f64 = (SUPERSONIC_CP_OFFSET - SUBSONIC_CP_POS) / (1.0 - 2.0 * SUBSONIC_CP_POS);

fn source_supersonic_cp(x: f64) -> f64 {
    (x - SUPERSONIC_CP_OFFSET) / (2.0 * x - 1.0)
}

fn source_supersonic_cp_gradient(x: f64) -> f64 {
    let d = 2.0 * x - 1.0;
    (2.0 * SUPERSONIC_CP_OFFSET - 1.0) / (d * d)
}

/// Supersonic CP as a fraction of the MAC from its leading edge, `(x - 0.67)/(2x - 1)`, `x = AR beta` (Fleeman 2001; Niskanen 2009 §3.2.2);
/// below `x = 1` a cubic Hermite from the quarter chord at `x = 0.84` replaces it (own bridge: the rule has a pole at `x = 1/2`).
fn supersonic_cp(x: f64) -> f64 {
    if x <= LOW_AR_CP_BRIDGE_START {
        return SUBSONIC_CP_POS;
    }
    if x >= 1.0 {
        return source_supersonic_cp(x);
    }
    let w = 1.0 - LOW_AR_CP_BRIDGE_START;
    let t = (x - LOW_AR_CP_BRIDGE_START) / w;
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * SUBSONIC_CP_POS + (-2.0 * t3 + 3.0 * t2) * source_supersonic_cp(1.0) + (t3 - t2) * w * source_supersonic_cp_gradient(1.0)
}

fn supersonic_cp_gradient(x: f64) -> f64 {
    if x <= LOW_AR_CP_BRIDGE_START {
        return 0.0;
    }
    if x >= 1.0 {
        return source_supersonic_cp_gradient(x);
    }
    let w = 1.0 - LOW_AR_CP_BRIDGE_START;
    let t = (x - LOW_AR_CP_BRIDGE_START) / w;
    let t2 = t * t;
    let sb = 6.0 * t2 - 6.0 * t;
    (sb * SUBSONIC_CP_POS - sb * source_supersonic_cp(1.0)) / w + (3.0 * t2 - 2.0 * t) * source_supersonic_cp_gradient(1.0)
}

/// Fin CP fraction of the MAC: quarter chord up to Mach 0.5, a quintic in Mach to Mach 2 (Niskanen 2009 §3.2.2; monotone variant
/// when the quintic would overshoot), then the supersonic rule.
pub(crate) fn fin_cp_fraction(mach: f64, ar: f64) -> f64 {
    if mach <= 0.5 {
        return SUBSONIC_CP_POS;
    }
    if mach >= 2.0 {
        return supersonic_cp(ar * (mach * mach - 1.0).sqrt());
    }
    let t = (mach - 0.5) / 1.5;
    let x2 = ar * 3f64.sqrt();
    let delta = supersonic_cp(x2) - SUBSONIC_CP_POS;
    if delta <= 0.0 {
        return SUBSONIC_CP_POS;
    }
    let slope = x2 * supersonic_cp_gradient(x2);
    let ratio = slope / delta;
    let (t2, t3) = (t * t, t * t * t);
    if ratio <= 5.0 / 3.0 {
        let (t4, t5) = (t3 * t, t3 * t * t);
        SUBSONIC_CP_POS
            + (10.0 * delta - 6.0 * slope) * t2
            + (-20.0 * delta + 14.0 * slope) * t3
            + (15.0 * delta - 11.0 * slope) * t4
            + (3.0 * slope - 4.0 * delta) * t5
    } else {
        // Monotone continuation of the limiting quintic (slope ratio 5/3), raised to ratio/(5/3).
        let limiting = t3 * (10.0 / 3.0 - 10.0 / 3.0 * t + t2);
        SUBSONIC_CP_POS + delta * limiting.powf(ratio / (5.0 / 3.0))
    }
}

/// Precomputed aerodynamics of one tube fin set (all its tubes).
#[derive(Clone, Debug, PartialEq)]
pub struct TubeFinCalc {
    count: f64,
    station: f64,
    length: f64,
    inner_radius: f64,
    outer_radius: f64,
    /// Aspect ratio `2 r_in / L`.
    ar: f64,
    /// `2 AR'/(1 + AR') pi^2 r_in L` (m^2): the normal-force slope of one tube times the reference area.
    cna_const: f64,
    /// Interstice area of one tube (m^2).
    interstice: f64,
    /// Wetted area of one tube for friction drag (m^2).
    wetted: f64,
    roughness: f64,
}

impl TubeFinCalc {
    /// Precomputes the geometry of `t`.
    pub fn new(t: &TubeFinSet) -> Self {
        let (l, r_out, r_in) = (t.length.max(1e-9), t.outer_radius, t.inner_radius.clamp(0.0, t.outer_radius));
        let ar = 2.0 * r_in / l;
        let ar_prime = 2.0 * ar / PI;
        let cna_const = 2.0 * (ar_prime / (1.0 + ar_prime)) * PI * PI * r_in * l;
        let (interstice, wetted) = if t.gap <= 1e-9 && t.body_radius > 0.0 && r_out > 0.0 {
            let body = t.body_radius;
            let centres = body + r_out;
            let d = (centres * centres - r_out * r_out).sqrt();
            let theta1 = (r_out / centres).acos();
            let theta2 = 0.5 * PI - theta1;
            let interstice = d * r_out - r_out * r_out * theta1 - body * body * theta2;
            let outer = l * 2.0 * (PI - theta1) * r_out;
            let masked = l * 2.0 * theta2 * body;
            (interstice, outer - masked)
        } else {
            (0.0, l * 2.0 * PI * r_out)
        };
        Self {
            count: f64::from(t.count),
            station: t.station,
            length: l,
            inner_radius: r_in,
            outer_radius: r_out,
            ar,
            cna_const,
            interstice,
            wetted,
            roughness: t.roughness,
        }
    }

    /// Surface roughness height (m).
    pub fn roughness(&self) -> f64 {
        self.roughness
    }

    /// Normal-force slope of the whole set at angle of attack `alpha` (rad) on `a_ref`: `count CN_alpha min(|alpha|, 20 deg)
    /// / |alpha|`, so that `slope * alpha` is the stalled `CN`. Zero for a tube of outer radius under 1 mm (a vestigial tube).
    pub fn cna(&self, alpha: f64, a_ref: f64) -> f64 {
        if self.outer_radius < 0.001 {
            return 0.0;
        }
        let a = alpha.abs();
        let stall = if a > 1e-9 { a.min(FIN_STALL) / a } else { 1.0 };
        self.count * self.cna_const / a_ref * stall
    }

    /// CP station of the set at `mach` (m from the tip).
    pub fn cp(&self, mach: f64) -> f64 {
        self.station + fin_cp_fraction(mach, self.ar) * self.length
    }

    /// Friction drag coefficient of the whole set for flat-plate coefficient `cf`.
    pub fn friction_cd(&self, cf: f64, a_ref: f64) -> f64 {
        self.count * cf * self.wetted / a_ref
    }

    /// Pressure drag coefficient of the whole set (see the module docs) at `mach`, `re_per_m` = V/nu, with the stagnation and
    /// base coefficients `stag`, `base` of that Mach number.
    pub fn pressure_cd(&self, re_per_m: f64, stag: f64, base: f64, a_ref: f64) -> f64 {
        let inner_area = PI * self.inner_radius * self.inner_radius;
        let frontal = PI * (self.outer_radius * self.outer_radius - self.inner_radius * self.inner_radius);
        let tube = lug_drag(re_per_m, 2.0 * self.inner_radius, inner_area, frontal, self.length, self.roughness, stag, base, a_ref);
        self.count * (tube + (stag + base) * self.interstice / a_ref)
    }

    /// Wetted area of one tube (m^2), the part of its outer surface in the flow.
    pub fn wetted_area(&self) -> f64 {
        self.wetted
    }

    /// Interstice area of one tube (m^2).
    pub fn interstice_area(&self) -> f64 {
        self.interstice
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fin_cp_fraction_limits() {
        assert_eq!(fin_cp_fraction(0.3, 1.5), 0.25);
        // Supersonic CP at high AR*beta tends to mid-chord from ahead of it.
        let hi = fin_cp_fraction(3.0, 4.0);
        assert!(hi > 0.25 && hi < 0.5, "{hi}");
        // Value and slope agree on both sides of Mach 2.
        let (a, b) = (fin_cp_fraction(2.0 - 1e-6, 1.5), fin_cp_fraction(2.0 + 1e-6, 1.5));
        assert!((a - b).abs() < 1e-5);
    }

    /// Three tubes of 0.15 m with a 25.4 mm outer and 23.4 mm inner diameter against a 76.2 mm body (reference area
    /// `pi 0.0381^2 = 4.5604e-3 m^2`), at the station 1.0 m.
    fn set() -> TubeFinSet {
        TubeFinSet { count: 3, station: 1.0, length: 0.15, outer_radius: 0.0127, inner_radius: 0.0117, body_radius: 0.0381, gap: 0.0, roughness: 60e-6 }
    }

    const A_REF: f64 = PI * 0.0381 * 0.0381;

    /// Ribner's ring airfoil by hand for [`set`]: AR = 2 (0.0117)/0.15 = 0.156, AR' = 0.099313,
    /// `cnaconst = 2 (AR'/(1+AR')) pi^2 (0.0117)(0.15) = 3.12961e-3 m^2`, so `CN_alpha = 0.68626` per tube and 2.05879 for three.
    #[test]
    fn normal_force_slope_is_ribners_ring_airfoil() {
        let calc = TubeFinCalc::new(&set());
        assert!((calc.cna_const - 3.129_611e-3).abs() < 1e-8, "{}", calc.cna_const);
        assert!((calc.cna(0.0, A_REF) - 2.058_789).abs() < 1e-5, "{}", calc.cna(0.0, A_REF));
        // One tube is a third of it; no Mach dependence.
        let one = TubeFinCalc::new(&TubeFinSet { count: 1, ..set() });
        assert!((one.cna(0.0, A_REF) - 0.686_263).abs() < 1e-5);
    }

    /// CN = CN_alpha min(alpha, 20 deg): the slope falls past the stall angle.
    #[test]
    fn normal_force_stalls_at_twenty_degrees() {
        let calc = TubeFinCalc::new(&set());
        let cn = |a: f64| calc.cna(a, A_REF) * a;
        assert!((cn(0.1) - 2.058_789 * 0.1).abs() < 1e-5);
        assert!((cn(0.5) - 2.058_789 * FIN_STALL).abs() < 1e-5);
    }

    /// The CP is the quarter chord at low Mach (Niskanen 2009, section 3.2.2): 1.0 + 0.25 (0.15) = 1.0375 m.
    #[test]
    fn centre_of_pressure_is_the_quarter_chord_at_low_mach() {
        let calc = TubeFinCalc::new(&set());
        assert!((calc.cp(0.3) - 1.0375).abs() < 1e-12);
        // This tube's AR is 0.156, so even at Mach 3 (AR beta = 0.44, under the bridge start) the CP stays at the quarter chord.
        assert!((calc.cp(3.0) - 1.0375).abs() < 1e-12);
    }

    /// The CP of `t` at `mach` as a fraction of its chord from the fore end.
    fn cp_fraction(t: &TubeFinSet, mach: f64) -> f64 {
        (TubeFinCalc::new(t).cp(mach) - t.station) / t.length
    }

    /// Hand values of the CP rule (Niskanen 2009 eqs. 3.35-3.36 with the low-aspect-ratio bridge): `AR = 0.78` gives CP 0.400117 at Mach 2 and 0.311521 at Mach
    /// 1.2; `AR = 0.55` is inside the Hermite bridge (0.305133 at Mach 2) and takes the shape-preserving branch (0.250001 at Mach 1.2).
    #[test]
    fn centre_of_pressure_moves_with_mach_by_the_hand_values() {
        let short = TubeFinSet { length: 0.03, ..set() };
        assert!((cp_fraction(&short, 0.3) - 0.25).abs() < 1e-12);
        assert!((TubeFinCalc::new(&short).cp(0.3) - 1.0075).abs() < 1e-12);
        assert!((cp_fraction(&short, 1.2) - 0.311_520_773).abs() < 1e-8, "{}", cp_fraction(&short, 1.2));
        assert!((cp_fraction(&short, 2.0) - 0.400_117_465).abs() < 1e-8, "{}", cp_fraction(&short, 2.0));
        assert!((TubeFinCalc::new(&short).cp(2.0) - 1.012_003_524).abs() < 1e-8);
        let bridged = TubeFinSet { length: 0.04, inner_radius: 0.011, ..set() };
        assert!((cp_fraction(&bridged, 0.3) - 0.25).abs() < 1e-12);
        assert!((cp_fraction(&bridged, 1.2) - 0.250_001_142).abs() < 1e-8, "{}", cp_fraction(&bridged, 1.2));
        assert!((cp_fraction(&bridged, 2.0) - 0.305_133_187).abs() < 1e-8, "{}", cp_fraction(&bridged, 2.0));
    }

    /// The tubes of the *Tube fin rocket* comparison case (`r_in = 12.065 mm`, `L = 76.2 mm`, `AR sqrt(3) = 0.548`): the CP stays at the quarter chord until
    /// Mach 2.83, where the unbridged formula would put it ahead of the tube at Mach 2.
    #[test]
    fn long_tube_keeps_its_cp_at_the_quarter_chord() {
        let t = TubeFinSet {
            count: 6,
            station: 0.500_888,
            length: 0.0762,
            outer_radius: 0.012_395_2,
            inner_radius: 0.012_065,
            body_radius: 0.012_395_2,
            gap: 0.0,
            roughness: 60e-6,
        };
        for mach in [0.3, 0.8, 1.0, 1.2, 1.5, 2.0, 2.8] {
            assert!((cp_fraction(&t, mach) - 0.25).abs() < 1e-12, "M {mach}: {}", cp_fraction(&t, mach));
        }
        assert!(cp_fraction(&t, 3.0) > 0.26, "{}", cp_fraction(&t, 3.0));
    }

    /// The CP is continuous in Mach number (no jump at Mach 0.5 or 2, no pole at `AR beta = 0.5`) and moves only aft through
    /// the transonic interpolation, for long, bridged, short and stubby tubes (`AR` 0.156, 0.55, 0.78, 2).
    #[test]
    fn centre_of_pressure_is_continuous_and_monotone_in_mach() {
        let tubes =
            [set(), TubeFinSet { length: 0.04, inner_radius: 0.011, ..set() }, TubeFinSet { length: 0.03, ..set() }, TubeFinSet { length: 0.0117, ..set() }];
        for t in &tubes {
            for edge in [0.5, 2.0] {
                let (below, above) = (cp_fraction(t, edge - 1e-9), cp_fraction(t, edge + 1e-9));
                assert!((below - above).abs() < 1e-7, "AR {}: jump at M {edge}: {below} -> {above}", 2.0 * t.inner_radius / t.length);
            }
            let mut prev = cp_fraction(t, 0.3);
            for i in 1..=2700 {
                let mach = 0.3 + f64::from(i) * 1e-3;
                let x = cp_fraction(t, mach);
                assert!(x.is_finite() && (0.25..0.5).contains(&x), "M {mach}: {x}");
                assert!((x - prev).abs() < 1e-3, "M {mach}: {prev} -> {x}");
                if mach <= 2.0 {
                    assert!(x >= prev - 1e-12, "M {mach}: CP moved forward, {prev} -> {x}");
                }
                prev = x;
            }
        }
    }

    /// Interstice and wetted area by the tangent geometry: d = 0.049187, theta1 = 1.318116, theta2 = 0.252680,
    /// interstice = 4.5281e-5 m^2, outer surface 6.9474e-3 less the covered body 2.8881e-3 = 4.0593e-3 m^2.
    #[test]
    fn interstice_and_wetted_area() {
        let calc = TubeFinCalc::new(&set());
        assert!((calc.interstice_area() - 4.528_136e-5).abs() < 1e-9, "{}", calc.interstice_area());
        assert!((calc.wetted_area() - 4.059_310e-3).abs() < 1e-8, "{}", calc.wetted_area());
        // A tube clear of the body wets its whole outer surface and has no interstice.
        let free = TubeFinCalc::new(&TubeFinSet { gap: 0.01, ..set() });
        assert_eq!(free.interstice_area(), 0.0);
        assert!((free.wetted_area() - 0.15 * 2.0 * PI * 0.0127).abs() < 1e-12);
    }

    /// Pressure and friction drag by hand at Mach 0.3, V = 102 m/s, nu = 1.4607e-5 m^2/s: per tube `Cd = 0.037528`, three tubes 0.112583;
    /// friction with Cf = 0.004: 3 (0.004)(4.0593e-3)/A_ref.
    #[test]
    fn drag_matches_the_hand_calculation() {
        let calc = TubeFinCalc::new(&set());
        let stag = 0.85 * (1.0 + 0.09 / 4.0 + 0.3f64.powi(4) / 40.0);
        let base: f64 = 0.12 + 0.13 * 0.09;
        assert!((stag - 0.869_297).abs() < 1e-6 && (base - 0.1317).abs() < 1e-9);
        let pressure = calc.pressure_cd(102.0 / 1.4607e-5, stag, base, A_REF);
        assert!((pressure - 0.112_583).abs() < 2e-5, "{pressure}");
        let friction = calc.friction_cd(0.004, A_REF);
        assert!((friction - 3.0 * 0.004 * 4.059_310e-3 / A_REF).abs() < 1e-7, "{friction}");
        // Still air: only the interstice term is left.
        assert!(calc.pressure_cd(0.0, stag, base, A_REF) > 0.0);
    }

    /// Mach 2, V = 680.588 m/s by hand: per tube bore 0.015267, annular front face 0.018082, interstice 0.015259, so three tubes 0.145826;
    /// the bore keeps its subsonic pipe-flow form (dividing `f` by `beta` would diverge at Mach 1).
    #[test]
    fn supersonic_drag_has_no_prandtl_glauert_factor_on_the_bore() {
        let calc = TubeFinCalc::new(&set());
        let stag: f64 = 0.85 * (1.84 - 0.76 / 4.0 + 0.166 / 16.0 + 0.035 / 64.0);
        assert!((stag - 1.411_784).abs() < 1e-6);
        let pressure = calc.pressure_cd(680.588 / 1.4607e-5, stag, 0.125, A_REF);
        assert!((pressure - 0.145_826).abs() < 2e-5, "{pressure}");
    }
}
