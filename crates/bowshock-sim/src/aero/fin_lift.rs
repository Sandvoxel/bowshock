//! Fin normal force and centre of pressure against Mach number.
//!
//! * **Subsonic, Mach 0.9 and below:** Diederich's planform form of the lift slope with the Prandtl-Glauert compressibility
//!   `beta` (Barrowman 1967 App. A; Niskanen 2009 eqs. 3.37-3.40; Diederich, NACA TN 2335 / Rep. 1091), the body-fin
//!   interference factor `K_fb = 1 + tau` with `tau = r/(s + r)` (Barrowman 1967; Niskanen 2009 eqs. 3.55-3.56) and the CP at
//!   the quarter chord of the mean aerodynamic chord up to Mach 0.5, then Niskanen's transonic interpolation of eq. 3.36 (kept for
//!   Mach numbers up to 0.9 so that the subsonic results do not change). Unchanged.
//! * **Supersonic, Mach 1.05 and above:** the finite-span linear lifting-surface theory of the planform
//!   ([`super::wing_theory`]: tip, root and sonic-edge effects; Malvestuto, Margolis and Ribner NACA TN 1860 / Rep. 1041, Harmon
//!   and Jeffreys NACA TN 2114, DATCOM Sec. 4.1.3.2 and 4.1.4.2 solve and chart the same problem) for the wing formed by the
//!   exposed panels, its centre of pressure from the chordwise loading of the same solution, and the body-fin interference of
//!   slender-body theory, `K_W(B) + K_B(W) = (1 + tau)^2` (Pitts, Nielsen and Kaattari, NACA Rep. 1307, from Spreiter NACA
//!   Rep. 962; see [`wing_in_body`]), `K_W(B)` acting on the fin and the carry-over `K_B(W)` on the body at the fin's CP.
//! * **Transonic band, Mach 0.9 to 1.05:** the lift slope is the quartic through the value and slope of both ends with zero
//!   curvature at 0.9 (the value and slope at its upper end are the table's), the CP and the load share of the fin a smoothstep between theirs. Linear theory and slender-body
//!   theory agree at sonic speed (the slope tends to `pi A/2` and the interference to `(1 + tau)^2`), which is why the
//!   supersonic form is carried down to Mach 1.05 (the first node of the lifting-surface table; Mach 1.0 is `beta = 0`), and the
//!   subsonic one up to 0.9, without further correction.
//! * **Angle of attack:** the fin slope grows with the third-order Busemann term of Barrowman 1967 App. A,
//!   `CN = CN_alpha alpha (1 + (K3/K1) alpha^2)`, blended in over Mach 1.2 to 1.7 (the series is valid from about Mach 1.5),
//!   and the fin stalls at 20 degrees.

use super::FinCalc;
use crate::tube_fins::fin_cp_fraction;
use std::f64::consts::PI;

const GAMMA: f64 = 1.4;
/// Highest Mach number of the subsonic (Barrowman, Diederich) fin lift.
const M_SUB: f64 = 0.9;
/// Lowest Mach number of the supersonic (finite-span linear theory) fin lift: the first node of its table.
const M_SUP: f64 = 1.05;
/// Mach numbers between which the third-order Busemann angle-of-attack term grows from nothing to its full size: its series
/// is valid from about Mach 1.5 and the term is blended in from 1.2 so that the lift slope has no corner there.
const M_NONLINEAR: (f64, f64) = (1.2, 1.7);
/// `X` of the fade of the body carry-over `K_B(W)` with `x = beta (r + s)/c_r` (body radius plus exposed span over the root chord).
const CARRY_FADE: f64 = 3.2;
/// Fin stall angle (20 deg): the angle-of-attack terms of the fin lift saturate there.
pub(crate) const FIN_STALL: f64 = 20.0 * PI / 180.0;
/// Fin CP of the subsonic theory as a fraction of the mean aerodynamic chord from its leading edge.
pub(super) const SUBSONIC_CP_POS: f64 = 0.25;

/// Busemann strip coefficients `(K1, K3)` of one *surface* of a sharp thin fin, `Cp = K1 eta + K2 eta^2 + K3 eta^3`
/// with `eta` the surface inclination to the stream (Barrowman 1967, eq. 3-7 and App. A eq. 2a-2c, Busemann's third-order
/// expansion; Niskanen 2009 eqs. 3.41-3.44 transcribe them).
///
/// `K1 = 2/beta`; `K3` is Barrowman's, *with* the `-12 M^2` term of his eq. 2c that Niskanen's eq. 3.44 drops. `K2` is not
/// returned: on a flat plate the windward (`eta = alpha`) and leeward (`eta = -alpha`) surfaces give
/// `Cp_w - Cp_l = 2 K1 alpha + 2 K3 alpha^3` and the even terms cancel. Both corrections were checked against the exact
/// oblique-shock / Prandtl-Meyer series, see `supersonic_fin_k3_matches_exact_series` in `tests.rs`. The series is not
/// used below Mach 1.5 (its coefficients grow without bound as `beta` tends to 0): the Mach number is held there.
pub(super) fn supersonic_k(mach: f64) -> (f64, f64) {
    let m = mach.clamp(1.5, 4.9);
    let b2 = m * m - 1.0;
    let beta = b2.sqrt();
    let k1 = 2.0 / beta;
    let k3 = ((GAMMA + 1.0) * m.powi(8) + (2.0 * GAMMA * GAMMA - 7.0 * GAMMA - 5.0) * m.powi(6) + 10.0 * (GAMMA + 1.0) * m.powi(4) - 12.0 * m * m + 8.0)
        / (6.0 * beta.powi(7));
    (k1, k3)
}

/// `0` at `lo`, `1` at `hi`, Perlin's smootherstep `6 t^5 - 15 t^4 + 10 t^3` between: zero slope and curvature at both ends, so the
/// blends it makes join their neighbours without corner of the first or the second derivative.
fn smooth(lo: f64, hi: f64, x: f64) -> f64 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * t * (10.0 + t * (6.0 * t - 15.0))
}

/// `K_W(B)` and `K_B(W)` of a planar wing on a cylindrical body in slender-body theory, with `tau = r/(r + s)` (body radius
/// over the semispan of the whole wing-body, `s` the exposed span), relative to the lift of the exposed panels joined at
/// their roots.
///
/// The crossflow of the slender wing-body (the circle of the body with the wing panels as slits) is mapped by `w = z + r^2/z`
/// onto a flat plate of semispan `s_m + r^2/s_m` (`s_m = r + s`); Spreiter (NACA Rep. 962, 1950, eqs. for `K_W(B)`) and
/// Lighthill (1952) give the loading of the panels in this way, Pitts, Nielsen and Kaattari (NACA Rep. 1307, 1957) use the result as
/// the slender-body limit of their supersonic and transonic factors. The lift carried by the panels is the integral of their
/// potential jump, `K_W(B) = 4 I(tau)/(pi (1 - tau)^2)` with `I = 1/2 integral from tau^2 to 1 of sqrt((1 - v)(v - tau^4))/v dv`
/// (elementary; the antiderivative is in the code). The whole combination (panels and the body's carry-over) lifts like the
/// body of constant radius `r` with a wing of semispan `s_m`, `pi q alpha (s_m^2 - r^2)^2/s_m^2`, against `pi q alpha s^2` of the exposed
/// panels alone, so `K_W(B) + K_B(W) = (1 + tau)^2`.
pub(super) fn wing_in_body(tau: f64) -> (f64, f64) {
    let tau = tau.clamp(0.0, 0.95);
    let total = (1.0 + tau) * (1.0 + tau);
    if tau < 1e-9 {
        return (1.0, 0.0);
    }
    // antiderivative of sqrt((a - v)(v - b))/v, a = 1, b = tau^4
    let (a, b) = (1.0, tau.powi(4));
    let anti = |v: f64| {
        let root = ((a - v) * (v - b)).max(0.0).sqrt();
        let t1 = 0.5 * (a + b) * ((2.0 * v - a - b) / (a - b)).clamp(-1.0, 1.0).asin();
        let t2 = (a * b).sqrt() * (((a + b) * v - 2.0 * a * b) / (v * (a - b))).clamp(-1.0, 1.0).asin();
        root + t1 - t2
    };
    let integral = 0.5 * (anti(1.0) - anti(tau * tau));
    let k_wb = 4.0 * integral / (PI * (1.0 - tau) * (1.0 - tau));
    (k_wb, total - k_wb)
}

impl FinCalc {
    /// Normal-force slope of one fin on the reference area, body-fin interference included (the body carry-over of the
    /// supersonic interference is counted here): Diederich with `K_fb` up to Mach 0.9, the finite-span linear theory with
    /// `(1 + tau)^2` from Mach 1.05, and between them a quartic through value and slope at both ends (zero curvature at 0.9).
    /// The Busemann third-order term makes it grow with the angle of attack, which is limited to the stall angle.
    pub(super) fn cna1(&self, mach: f64, alpha: f64, a_ref: f64) -> f64 {
        if self.area < 1e-12 || self.span < 1e-9 || self.cos_mid < 1e-9 {
            return 0.0;
        }
        let alpha = alpha.abs().min(PI - alpha.abs()).min(FIN_STALL);
        let lin = self.cna1_linear(mach, a_ref);
        let nonlinear = {
            let (k1, k3) = supersonic_k(mach);
            1.0 + smooth(M_NONLINEAR.0, M_NONLINEAR.1, mach) * (k3 / k1) * alpha * alpha
        };
        lin * nonlinear
    }

    /// The supersonic body-fin interference factor `K_W(B) + w K_B(W)` of one fin and its Mach derivative: the carry-over `K_B(W)`
    /// of the slender-body theory (`w = 1`, Mach 1) fades with `beta (r + s)/c_r` as `w = 1/(1 + (x/X)^2)` ([`CARRY_FADE`]).
    pub(super) fn k_supersonic(&self, mach: f64) -> (f64, f64) {
        let (k_wb, k_bw) = wing_in_body(self.tau);
        let x = |m: f64| (m * m - 1.0).max(0.0).sqrt() * self.span / (1.0 - self.tau).max(0.05) / self.root_chord.max(1e-9);
        let w = |m: f64| 1.0 / (1.0 + (x(m) / CARRY_FADE).powi(2));
        let h = 1e-4;
        (k_wb + k_bw * w(mach), k_bw * (w(mach + h) - w(mach - h)) / (2.0 * h))
    }

    /// [`FinCalc::cna1`] at zero angle of attack.
    fn cna1_linear(&self, mach: f64, a_ref: f64) -> f64 {
        let q = self.span * self.span / (self.area * self.cos_mid);
        let k_sub = 1.0 + self.tau;
        let sub = |m: f64| k_sub * 2.0 * PI * self.span * self.span / (1.0 + (1.0 + (1.0 - m * m) * q * q).sqrt()) / a_ref;
        if mach <= M_SUB {
            return sub(mach);
        }
        let table = self.wing.table();
        let sup = |m: f64| table.cl_alpha(m).0 * self.area * self.k_supersonic(m).0 / a_ref;
        if mach >= M_SUP {
            return sup(mach);
        }
        let sq = (1.0 + (1.0 - M_SUB * M_SUB) * q * q).sqrt();
        let sub_v = sub(M_SUB);
        let sub_d = k_sub * 2.0 * M_SUB * PI * self.span.powi(6) / ((self.area * self.cos_mid).powi(2) * a_ref * sq * (1.0 + sq).powi(2));
        let sup_v = sup(M_SUP);
        let (k_v, k_d) = self.k_supersonic(M_SUP);
        let sup_d = (table.cl_alpha(M_SUP).1 * k_v + table.cl_alpha(M_SUP).0 * k_d) * self.area / a_ref;
        // Quartic p(t), t = M - 0.9: p(0) = sub_v, p'(0) = sub_d, p''(0) = 0, p(h) = sup_v, p'(h) = sup_d.
        let h = M_SUP - M_SUB;
        let t = mach - M_SUB;
        let r1 = sup_v - sub_v - sub_d * h;
        let r2 = sup_d - sub_d;
        let a4 = (r2 - 3.0 * r1 / h) / h.powi(3);
        let a3 = (r1 - a4 * h.powi(4)) / h.powi(3);
        sub_v + sub_d * t + a3 * t.powi(3) + a4 * t.powi(4)
    }

    /// Total CN slope of the fin set: one fin's slope times the set's lift multiplier (roll dependence and fin-fin
    /// interference).
    pub(super) fn cna(&self, mach: f64, alpha: f64, a_ref: f64) -> f64 {
        self.cna1(mach, alpha, a_ref) * self.lift
    }

    /// The part of one fin's slope that acts on the fin itself, the rest being the lift the fin induces on the body
    /// (`K_W(B)` against `K_W(B) + K_B(W)`); the fin's roll moment comes from this part only, the body's lift has no arm.
    pub(super) fn cna1_on_fin(&self, mach: f64, alpha: f64, a_ref: f64) -> f64 {
        let (k_wb, _) = wing_in_body(self.tau);
        let share = 1.0 + smooth(M_SUB, M_SUP, mach) * (k_wb / self.k_supersonic(mach.max(M_SUP)).0 - 1.0);
        self.cna1(mach, alpha, a_ref) * share
    }

    /// CP station of the fin set at `mach`: Niskanen's subsonic CP ([`fin_cp_fraction`]: the quarter chord of the mean aerodynamic
    /// chord, drifting aft above Mach 0.5) up to Mach 0.9, the centre of pressure of the chordwise loading of the finite-span solution
    /// ([`super::wing_theory`]) from Mach 1.05, a smootherstep between.
    pub(super) fn cp(&self, mach: f64) -> f64 {
        let sub = self.mac_lead + fin_cp_fraction(mach, self.ar) * self.mac;
        if mach <= M_SUB || self.area < 1e-12 {
            return sub;
        }
        let sup = self.root_le + self.wing.table().x_cp(mach) * self.root_chord;
        sub + smooth(M_SUB, M_SUP, mach) * (sup - sub)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `K_W(B)` by direct Simpson quadrature of the loading integral, independent of the closed form.
    fn k_wing_numeric(tau: f64) -> f64 {
        let f = |u: f64| ((1.0 - u * u) * (1.0 - tau.powi(4) / (u * u))).max(0.0).sqrt();
        let n = 20_000;
        let h = (1.0 - tau) / f64::from(n);
        let mut sum = f(tau) + f(1.0);
        for i in 1..n {
            sum += f(tau + h * f64::from(i)) * if i % 2 == 1 { 4.0 } else { 2.0 };
        }
        4.0 * (sum * h / 3.0) / (PI * (1.0 - tau) * (1.0 - tau))
    }

    #[test]
    fn slender_wing_body_interference_matches_its_defining_integral_and_total() {
        assert_eq!(wing_in_body(0.0), (1.0, 0.0));
        for tau in [0.05, 0.2, 0.29, 0.5, 0.7] {
            let (k_wb, k_bw) = wing_in_body(tau);
            // the closed form of the loading integral
            assert!((k_wb - k_wing_numeric(tau)).abs() < 2e-4, "tau {tau}: {k_wb} vs {}", k_wing_numeric(tau));
            // the total of the slender-body theory
            assert!((k_wb + k_bw - (1.0 + tau) * (1.0 + tau)).abs() < 1e-12);
            // the panels carry more than the exposed panels alone and less than everything
            assert!(k_wb > 1.0 && k_wb < k_wb + k_bw && k_bw > 0.0, "tau {tau}: {k_wb} {k_bw}");
        }
        // hand values of the integral: tau = 0.5 gives K_W(B) = 1.4503 (K_B(W) = 0.7997)
        assert!((wing_in_body(0.5).0 - 1.4503).abs() < 1e-3);
    }

    #[test]
    fn the_fin_cp_is_niskanens_subsonically_and_the_loading_centre_supersonically() {
        let v = crate::aero::tests::typical();
        let aero = crate::aero::Aero::new(&v);
        let fin = &aero.fins[0];
        for m in [0.1, 0.3, 0.5] {
            assert!((fin.cp(m) - (fin.mac_lead + 0.25 * fin.mac)).abs() < 1e-12, "Mach {m}");
        }
        // up to Mach 0.9 it is Niskanen's subsonic interpolation, unchanged from before the supersonic theory
        for m in [0.7, 0.9] {
            assert!((fin.cp(m) - (fin.mac_lead + fin_cp_fraction(m, fin.ar) * fin.mac)).abs() < 1e-12, "Mach {m}");
        }
        for m in [1.2, 2.0, 4.0] {
            let table = fin.wing.table();
            assert!((fin.cp(m) - (fin.root_le + table.x_cp(m) * fin.root_chord)).abs() < 1e-12, "Mach {m}");
        }
        // the supersonic CP of a tapered, swept fin lies inside its root chord
        let cp = fin.cp(2.0);
        assert!(cp > fin.root_le && cp < fin.root_le + fin.root_chord, "{cp}");
    }

    #[test]
    fn the_nonlinear_term_enters_from_mach_1_2_and_the_fin_stalls() {
        let v = crate::aero::tests::typical();
        let a_ref = v.reference_area();
        let aero = crate::aero::Aero::new(&v);
        let fin = &aero.fins[0];
        let a10 = 10f64.to_radians();
        // below Mach 1.2 the slope does not depend on the angle of attack
        assert_eq!(fin.cna1(0.8, a10, a_ref), fin.cna1(0.8, 0.0, a_ref));
        assert_eq!(fin.cna1(1.2, a10, a_ref), fin.cna1(1.2, 0.0, a_ref));
        // above Mach 1.7 it grows by 1 + K3/K1 alpha^2
        let (k1, k3) = supersonic_k(2.5);
        assert!((fin.cna1(2.5, a10, a_ref) / fin.cna1(2.5, 0.0, a_ref) - (1.0 + k3 / k1 * a10 * a10)).abs() < 1e-12);
        // and saturates at the stall angle
        assert_eq!(fin.cna1(2.5, 25f64.to_radians(), a_ref), fin.cna1(2.5, FIN_STALL, a_ref));
    }
}
