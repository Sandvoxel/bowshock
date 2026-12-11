//! Fin normal force and centre of pressure against Mach number.
//!
//! * **Subsonic, Mach 0.9 and below:** Diederich's planform form of the lift slope with the Prandtl-Glauert compressibility
//!   `beta` and the sweep term of DATCOM 4.1.3.2 (`beta^2 + tan^2 Lambda`; Diederich, NACA TN 2335 / Rep. 1091; Barrowman 1967 App. A and Niskanen 2009
//!   eqs. 3.37-3.40 have `beta^2 (1 + tan^2 Lambda)`), the body-fin interference of NACA Rep. 1307 (Pitts, Nielsen and Kaattari): `K_W(B)` on the fin
//!   and the carry-over `K_B(W)` on the body at the centre of Chart 16, `K_W(B) + K_B(W) = (1 + tau)^2` with `tau = r/(s + r)`, and the CP at
//!   the quarter chord of the mean aerodynamic chord up to Mach 0.5, then Niskanen's transonic interpolation of eq. 3.36.
//! * **Supersonic, Mach 1.05 and above:** the finite-span linear lifting-surface theory of the planform
//!   ([`super::wing_theory`]: tip, root and sonic-edge effects; Malvestuto, Margolis and Ribner NACA TN 1860 / Rep. 1041, Harmon
//!   and Jeffreys NACA TN 2114, DATCOM Sec. 4.1.3.2 and 4.1.4.2 solve and chart the same problem) for the wing formed by the
//!   exposed panels, its centre of pressure from the chordwise loading of the same solution, and the body-fin interference of
//!   Pitts, Nielsen and Kaattari (NACA Rep. 1307): `K_W(B)` of slender-body theory acting on the fin and the carry-over `K_B(W)` on the
//!   body at its own centre, `K_W(B) + K_B(W) = (1 + tau)^2` where slender-body theory holds and the planar-model charts of the report
//!   (4(a), 4(b), 14(a), 14(b); [`super::interference`]) where the tip Mach cone falls on the body, mixed by the length of afterbody
//!   behind the fin (see [`FinCalc::carry_over_supersonic`]); see [`wing_in_body`].
//! * **Transonic band, Mach 0.9 to 1.05:** the lift slope is the quartic through the value and slope of both ends with zero
//!   curvature at 0.9 (the value and slope at its upper end are the table's), the CP and the load share of the fin a smoothstep between theirs. Linear theory and slender-body
//!   theory agree at sonic speed (the slope tends to `pi A/2` and the interference to `(1 + tau)^2`), which is why the
//!   supersonic form is carried down to Mach 1.05 (the first node of the lifting-surface table; Mach 1.0 is `beta = 0`), and the
//!   subsonic one up to 0.9, without further correction.
//! * **Roll forcing and damping:** [`FinCalc::roll_moments`].
//! * **Angle of attack:** the fin slope grows with the third-order Busemann term of Barrowman 1967 App. A,
//!   `CN = CN_alpha alpha (1 + (K3/K1) alpha^2)`, blended in over Mach 1.2 to 1.7 (the series is valid from about Mach 1.5),
//!   and the fin stalls at 20 degrees.

use super::interference::{afterbody_weight, carry_centre_subsonic, carry_centre_supersonic, carry_over_ordinate, carry_plateau};
use super::FinCalc;
use crate::tube_fins::fin_cp_fraction;
use std::f64::consts::{FRAC_PI_4, PI};

const GAMMA: f64 = 1.4;
/// Highest Mach number of the subsonic (Barrowman, Diederich) fin lift.
const M_SUB: f64 = 0.9;
/// Lowest Mach number of the supersonic (finite-span linear theory) fin lift: the first node of its table.
const M_SUP: f64 = 1.05;
/// Mach numbers between which the third-order Busemann angle-of-attack term grows from nothing to its full size: its series
/// is valid from about Mach 1.5 and the term is blended in from 1.2 so that the lift slope has no corner there.
const M_NONLINEAR: (f64, f64) = (1.2, 1.7);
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

/// Busemann's second-order coefficient `K2 = ((gamma + 1) M^4 - 4 beta^2) / (4 beta^4)` of [`supersonic_k`]'s series, over `K1`, at the same Mach
/// numbers (held at 1.5 below).
///
/// On a section whose surfaces are inclined by `y'(x)` to the chord, the windward and leeward pressures at the angle of attack `alpha` differ by
/// `2 K1 alpha + 4 K2 y' alpha` (the `eta^2` terms of `eta = y' +- alpha`), so the lift slope is the linear one times `1 + 2 (K2/K1) integral(y' dx)/c` for
/// each pair of surfaces: zero for a closed section (it begins and ends with no thickness), `(K2/K1) t_te/c` for a section that ends in a blunt trailing edge of
/// thickness `t_te` (the wedge leading edge on a blunt base, `LeWedge`: the Basic Finner's fin). Second-order theory, Busemann 1935; the same
/// expansion Barrowman 1967 App. A uses for `K3`.
pub(super) fn second_order_ratio(mach: f64) -> f64 {
    let m = mach.clamp(1.5, 4.9);
    let b2 = m * m - 1.0;
    let (k1, k2) = (2.0 / b2.sqrt(), ((GAMMA + 1.0) * m.powi(4) - 4.0 * b2) / (4.0 * b2 * b2));
    k2 / k1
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
    #[cfg(test)]
    pub(super) fn cna1(&self, mach: f64, alpha: f64, a_ref: f64) -> f64 {
        self.cna1_at(mach, alpha, a_ref, self.carry_at(mach))
    }

    /// The supersonic carry-over `(K_B(W), station)` that [`FinCalc::cna1_at`], [`FinCalc::set_cp_at`] and the rest use at `mach`, `None` up to Mach 0.9
    /// where they use the subsonic one. Above Mach 0.9 it is the value of Mach `mach` held at its Mach 1.05 value below that: worked out once per evaluation
    /// and handed to each of them, instead of five times.
    pub(super) fn carry_at(&self, mach: f64) -> Option<(f64, f64)> {
        (mach > M_SUB && !self.degenerate()).then(|| self.carry_over_supersonic(mach.max(M_SUP)))
    }

    /// [`FinCalc::cna1`] with the carry-over `carry` of [`FinCalc::carry_at`] already worked out.
    pub(super) fn cna1_at(&self, mach: f64, alpha: f64, a_ref: f64, carry: Option<(f64, f64)>) -> f64 {
        if self.degenerate() || self.cos_mid < 1e-9 {
            return 0.0;
        }
        let raw = alpha.abs();
        let alpha = raw.min(PI - raw).min(FIN_STALL);
        let lin = self.cna1_linear(mach, a_ref, carry);
        let nonlinear = {
            let (k1, k3) = supersonic_k(mach);
            // the blunt trailing edge of an open section (a `LeWedge`) adds Busemann's second-order lift ([`second_order_ratio`]); a closed section has none
            let open_te = match self.cross {
                crate::vehicle::FinCrossSection::LeWedge(_) => self.thickness / self.mac.max(1e-12),
                _ => 0.0,
            };
            1.0 + smooth(M_NONLINEAR.0, M_NONLINEAR.1, mach) * ((k3 / k1) * alpha * alpha + second_order_ratio(mach) * open_te)
        };
        // the stall: beyond the stall angle `slope * alpha` stays the lift at that angle, as for the tube fins (`TubeFinCalc::cna`)
        let stall = if raw > 1e-9 { raw.min(FIN_STALL) / raw } else { 1.0 };
        lin * nonlinear * stall
    }

    /// A fin of no area or no span (the floors of `fin_calc` make these `1e-12` and `1e-9`, never less): no lift, and no lifting-surface solve.
    pub(super) fn degenerate(&self) -> bool {
        self.area <= 1e-12 || self.span <= 1e-9
    }

    /// The supersonic body-fin interference factor `K_W(B) + K_B(W)` of one fin and its Mach derivative ([`FinCalc::carry_over_supersonic`]).
    pub(super) fn k_supersonic(&self, mach: f64) -> (f64, f64) {
        let total = |m: f64| self.wb.0 + self.carry_over_supersonic(m).0;
        let h = 1e-4;
        (total(mach), (total(mach + h) - total(mach - h)) / (2.0 * h))
    }

    /// The carry-over `K_B(W)` of slender-body theory ([`wing_in_body`]), weighted by the share of the root chord that stands on a body of
    /// constant radius: NACA Rep. 1307 treats "uniform-diameter sections", and over a boattail or flare the lift carried onto the body is not
    /// predicted by the method (the fin keeps `K_W(B)` alone).
    fn k_slender(&self) -> f64 {
        self.wb.1 * self.cylinder
    }

    /// The carry-over `K_B(W)` at supersonic speeds and the station (m) it acts at: NACA Rep. 1307's planar model. With `A` the aspect ratio of
    /// the exposed wing alone, `lambda` its taper, `m = cot(Lambda_LE)`, `beta = sqrt(M^2 - 1)`, the slender-body value is used where
    /// `beta A (1 + lambda)(1/(m beta) + 1)` is 4 or less and the planar-model value of Chart 4 above it (the tip Mach cone then falls on the
    /// body); the report switches abruptly there, here the two are joined by a smootherstep from 3.5 to 4.5. Chart 4 gives
    /// `K_B(W) = Y / (beta C_L,alpha (1 + lambda)(s/r - 1))` for no afterbody (4(b)) and a long one (4(a)); the finite afterbody behind this fin
    /// ([`FinCalc::afterbody`]) is the mixture of [`afterbody_weight`] (own estimate). The centre is that of Chart 14 for the same mixture (the
    /// increment of 4(a) over 4(b) acts where the moments of the two charts say), from the root leading edge. Weighted by the share of the root
    /// chord on a cylinder like the subsonic factor.
    fn carry_over_supersonic(&self, mach: f64) -> (f64, f64) {
        let k_slender = self.k_slender();
        let beta = (mach * mach - 1.0).max(1e-6).sqrt();
        let r = self.tau * self.span / (1.0 - self.tau).max(0.05);
        let cr = self.root_chord.max(1e-12);
        let taper = self.taper();
        let m_cot = self.cot_lead_sweep();
        let beta_m = beta * m_cot;
        let criterion = beta * self.ar * (1.0 + taper) * (if m_cot.is_finite() { 1.0 / beta_m } else { 0.0 } + 1.0);
        let x = 2.0 * beta * r / cr;
        let cla = self.wing.table().cl_alpha(mach).0.max(1e-9);
        let planar = |afterbody: bool| carry_over_ordinate(afterbody, x, beta_m) / (beta * cla * (1.0 + taper) * (self.span / r.max(1e-12)));
        let (k_no, k_long) = (planar(false), planar(true));
        let g = afterbody_weight(self.afterbody, beta, r);
        let k_planar = (k_no + g * (k_long - k_no)) * self.cylinder;
        let (x_no, x_long) = (carry_centre_supersonic(false, x), carry_centre_supersonic(true, x));
        let centre = {
            // moment of the mixture over its lift; the increment's own centre is where the two charts' moments differ
            let (d_k, d_m) = (k_long - k_no, k_long * x_long - k_no * x_no);
            let m = k_no * x_no + g * d_m;
            let k = k_no + g * d_k;
            if k.abs() < 1e-9 {
                x_no
            } else {
                (m / k).min((cr + self.afterbody) / cr)
            }
        };
        let w = smooth(3.5, 4.5, criterion);
        ((1.0 - w) * k_slender + w * k_planar, self.root_le + cr * centre)
    }

    /// The plateau of the subsonic carry-over centre of this fin ([`carry_plateau`]).
    pub(super) fn carry_plateau(&self) -> f64 {
        carry_plateau(self.taper(), self.tau)
    }

    /// Taper ratio `c_t/c_r` of the planform, from its area.
    fn taper(&self) -> f64 {
        ((2.0 * self.area / self.span - self.root_chord).max(0.0) / self.root_chord.max(1e-12)).min(1.0)
    }

    /// `m = cot(Lambda_LE)`, the cotangent of the leading-edge sweep (infinite for an unswept edge).
    fn cot_lead_sweep(&self) -> f64 {
        let sin = (1.0 - self.cos_lead * self.cos_lead).max(0.0).sqrt();
        if sin < 1e-6 {
            f64::INFINITY
        } else {
            self.cos_lead / sin
        }
    }

    /// The subsonic carry-over `K_B(W)`: the slender-body value of [`wing_in_body`] weighted by [`FinCalc::k_slender`]'s root-chord share on constant-radius
    /// body (NACA Rep. 1307 uses it at subsonic speeds with or without an afterbody: "at subsonic speeds no distinction is made"; Mach number enters through
    /// the wing-alone lift only).
    fn k_carry_subsonic(&self) -> f64 {
        self.k_slender()
    }

    /// `K_B(W)` at `mach`: the subsonic value up to Mach 0.9, the supersonic value ([`FinCalc::carry_over_supersonic`]) from Mach 1.05, a smootherstep
    /// between (the supersonic value of Mach 1.05 is held below it).
    #[cfg(test)]
    pub(super) fn k_carry(&self, mach: f64) -> f64 {
        self.k_carry_at(mach, self.carry_at(mach))
    }

    fn k_carry_at(&self, mach: f64, carry: Option<(f64, f64)>) -> f64 {
        let sub = self.k_carry_subsonic();
        match carry {
            None => sub,
            Some(c) => sub + smooth(M_SUB, M_SUP, mach) * (c.0 - sub),
        }
    }

    /// Fraction of the fin set's normal force carried by the fins themselves, `K_W(B)` over `K_W(B) + K_B(W)`; the rest is the lift the fins induce on
    /// the body, acting at [`FinCalc::carry_station`].
    #[cfg(test)]
    pub(super) fn fin_share(&self, mach: f64) -> f64 {
        self.fin_share_at(mach, self.carry_at(mach))
    }

    fn fin_share_at(&self, mach: f64, carry: Option<(f64, f64)>) -> f64 {
        let k_wb = self.wb.0;
        k_wb / (k_wb + self.k_carry_at(mach, carry))
    }

    /// Station (m) of the lift the fins induce on the body: the centre of Rep. 1307 Chart 16 (lifting-line image vortices) below Mach 0.9, that of
    /// Chart 14 ([`FinCalc::carry_over_supersonic`]) from Mach 1.05, a smootherstep between.
    #[cfg(test)]
    pub(super) fn carry_station(&self, mach: f64) -> f64 {
        self.carry_station_at(mach, self.carry_at(mach))
    }

    fn carry_station_at(&self, mach: f64, carry: Option<(f64, f64)>) -> f64 {
        let beta = (1.0 - mach.min(M_SUB).powi(2)).sqrt();
        let sub = self.root_le + self.root_chord * carry_centre_subsonic(self.ar * beta, self.plateau);
        match carry {
            None => sub,
            Some(c) => sub + smooth(M_SUB, M_SUP, mach) * (c.1 - sub),
        }
    }

    /// [`FinCalc::cna1`] at zero angle of attack; `carry` is [`FinCalc::carry_at`] of `mach`.
    fn cna1_linear(&self, mach: f64, a_ref: f64, carry: Option<(f64, f64)>) -> f64 {
        let p = self.span * self.span / self.area;
        let t2 = 1.0 / (self.cos_mid * self.cos_mid) - 1.0;
        let denom = |m: f64| (1.0 + p * p * (1.0 - m * m + t2)).sqrt();
        let sub = |m: f64| (self.wb.0 + self.k_slender()) * 2.0 * PI * self.span * self.span / (1.0 + denom(m)) / a_ref;
        if mach <= M_SUB {
            return sub(mach);
        }
        let table = self.wing.table();
        if mach >= M_SUP {
            // `carry` is the one of `mach` itself here
            let k = self.wb.0 + carry.unwrap_or_else(|| self.carry_over_supersonic(mach)).0;
            return table.cl_alpha(mach).0 * self.area * k / a_ref;
        }
        // Quartic p(t), t = M - 0.9: p(0) = sub_v, p'(0) = sub_d, p''(0) = 0, p(h) = sup_v, p'(h) = sup_d. Its coefficients are constants of the fin.
        let q = self.quartic.get_or_init(|| (a_ref.to_bits(), self.quartic_of(a_ref)));
        let [sub_v, sub_d, a3, a4] = if q.0 == a_ref.to_bits() { q.1 } else { self.quartic_of(a_ref) };
        let t = mach - M_SUB;
        sub_v + sub_d * t + a3 * t.powi(3) + a4 * t.powi(4)
    }

    /// `[p(0), p'(0), a3, a4]` of the quartic of the transonic band of [`FinCalc::cna1_linear`].
    fn quartic_of(&self, a_ref: f64) -> [f64; 4] {
        let p = self.span * self.span / self.area;
        let t2 = 1.0 / (self.cos_mid * self.cos_mid) - 1.0;
        let k_sub = self.wb.0 + self.k_slender();
        let denom = |m: f64| (1.0 + p * p * (1.0 - m * m + t2)).sqrt();
        let sub = |m: f64| k_sub * 2.0 * PI * self.span * self.span / (1.0 + denom(m)) / a_ref;
        let table = self.wing.table();
        let sup = |m: f64| table.cl_alpha(m).0 * self.area * self.k_supersonic(m).0 / a_ref;
        let sq = denom(M_SUB);
        let sub_v = sub(M_SUB);
        let sub_d = k_sub * 2.0 * M_SUB * PI * self.span * self.span * p * p / (a_ref * sq * (1.0 + sq).powi(2));
        let sup_v = sup(M_SUP);
        let (k_v, k_d) = self.k_supersonic(M_SUP);
        let sup_d = (table.cl_alpha(M_SUP).1 * k_v + table.cl_alpha(M_SUP).0 * k_d) * self.area / a_ref;
        let h = M_SUP - M_SUB;
        let r1 = sup_v - sub_v - sub_d * h;
        let r2 = sup_d - sub_d;
        let a4 = (r2 - 3.0 * r1 / h) / h.powi(3);
        let a3 = (r1 - a4 * h.powi(4)) / h.powi(3);
        [sub_v, sub_d, a3, a4]
    }

    /// Total CN slope of the fin set: one fin's slope times the set's lift multiplier (roll dependence and fin-fin
    /// interference).
    pub(super) fn cna(&self, mach: f64, alpha: f64, a_ref: f64) -> f64 {
        self.cna_at(mach, alpha, a_ref, self.carry_at(mach))
    }

    /// [`FinCalc::cna`] with the carry-over `carry` of [`FinCalc::carry_at`] already worked out.
    pub(super) fn cna_at(&self, mach: f64, alpha: f64, a_ref: f64, carry: Option<(f64, f64)>) -> f64 {
        self.cna1_at(mach, alpha, a_ref, carry) * self.lift
    }

    /// Roll forcing per radian of cant `(m^3)` and roll damping `-L_p/(q p/V)` `(m^4)` of one fin: the moments about the rocket's axis of the
    /// lift that a cant angle and the helix angle `p r/V` of its sections produce. Both are antisymmetric loads of the fin pair (opposite fins
    /// meet opposite angles), so one lift model serves both, and the equilibrium helix angle `p d/2V` of a canted fin set stays the ratio of the
    /// arms, as in strip theory.
    ///
    /// * Subsonic (up to Mach 0.9): chord-weighted strip theory (Barrowman 1967, eqs. 3-44 to 3-51) with the lift slope of the antisymmetric mode.
    ///   The flow induced by an antisymmetric loading of the pair is that of the symmetric mode of a wing of half the aspect ratio (Prandtl's
    ///   lifting-line theory: mode `n` has the slope `a_0/(1 + n a_0/(pi A))`, so the roll mode `n = 2` of aspect ratio `A` has the slope of
    ///   the symmetric mode of `A/2`, one panel): Diederich's form ([`FinCalc::cna1_linear`]) with the aspect ratio of one panel, times `K_W(B)`
    ///   (the interference factor of the roll damping is above 1 as well, Barrowman 1967 eq. 3-122). Barrowman applies the symmetric slope of the
    ///   pair, about twice as large.
    /// * Supersonic (from Mach 1.05): the Mach-box solution of one panel standing alone with a uniform incidence and with an incidence `y`
    ///   ([`super::wing_theory`], the panel alone being the mean of the symmetric and the antisymmetric loading of the pair), times `K_W(B)`:
    ///   tip, root and Mach-cone losses included, where the strip theory has none.
    /// * Between: a smootherstep.
    pub(super) fn roll_moments(&self, mach: f64, a_ref: f64) -> (f64, f64) {
        if self.degenerate() || self.cos_mid < 1e-9 {
            return (0.0, 0.0);
        }
        let k_wb = self.wb.0;
        let p = self.span * self.span / self.area;
        let t2 = 1.0 / (self.cos_mid * self.cos_mid) - 1.0;
        let sub = |m: f64| {
            let lift = k_wb * PI * self.span * self.span / (1.0 + (1.0 + 0.25 * p * p * (1.0 - m * m + t2)).sqrt());
            (lift * self.roll_arm, lift * self.roll_arm2)
        };
        let _ = a_ref;
        if mach <= M_SUB {
            return sub(mach);
        }
        let cr = self.root_chord;
        let r_cr = self.tau * self.span / (1.0 - self.tau).max(0.05) / cr;
        let sup = |m: f64| {
            let [l0, l1, l2] = self.wing.table().roll_integrals(m);
            (k_wb * cr.powi(3) * (r_cr * l0 + l1), k_wb * cr.powi(4) * (r_cr * r_cr * l0 + 2.0 * r_cr * l1 + l2))
        };
        if mach >= M_SUP {
            return sup(mach);
        }
        let (s, lo, hi) = (smooth(M_SUB, M_SUP, mach), sub(M_SUB), sup(M_SUP));
        (lo.0 + s * (hi.0 - lo.0), lo.1 + s * (hi.1 - lo.1))
    }

    /// Whether this set's fins lie in the planes of the fins of `wing` (same count, same roll offset): the case the wing-tail interference of
    /// [`FinCalc::wake_factor`] treats.
    pub(super) fn in_line_with(&self, wing: &FinCalc) -> bool {
        let step = 2.0 * PI / self.n.max(1.0);
        let d = (self.phase - wing.phase).rem_euclid(step);
        d.min(step - d) < 1e-3
    }

    /// Lift multiplier of this set (the tail) from the trailing vortices of the fin sets ahead of it (`shed`: each with its own normal-force
    /// slope on the reference area at the flight condition): NACA Rep. 1307's wing-tail interference (Pitts, Nielsen and Kaattari 1957, eqs. 35-45 and
    /// Appendix B), by strip theory.
    ///
    /// Each panel of a forward set sheds one fully rolled-up vortex of circulation `Gamma = L/(2 rho V (f - g))` (eq. 35, `L` the lift of the
    /// pair, `f` the lateral position of the vortex, `g = r^2/f` its image in the body), at the lateral position `f = pi/4` of the semispan from
    /// the axis (the value of slender-body theory and of the wing alone in the lifting line, eq. 39 and Charts 5 and 6; those charts, which move
    /// it by a few per cent for large aspect ratios, are not digitised: **own simplification**) and, streaming back in the free-stream
    /// direction, at the height `h = d sin(alpha)` above the tail's plane (eq. 41, `d` the distance from the wing trailing edge to the tail's CP). With
    /// the images in the body (circle of the tail's body radius, opposite circulation) the vortices induce the vertical velocity `w(y)` across the
    /// tail panels; strip theory (a uniform section lift slope, so the load is the chord-weighted mean of the local angle of attack, eq. B3 to B13)
    /// gives the change of the tail's lift `(1/c) integral of c(y) w(y)/(V alpha) dy` relative to its own: the multiplier is 1 plus that. The
    /// integral is closed (the chord is linear in `y`). **Own regularisation**: the singularity of a line vortex on the tail tip is removed by a core
    /// radius of a tenth of the panel span, added to the vortex height. The multiplier is not allowed below zero. The wing's own interference,
    /// `K_W(B) + K_B(W)`, is in the circulation through `shed`; the lift retained on the body between the sets (eq. 49) vanishes with equal body
    /// radii.
    pub(super) fn wake_factor<'a>(&self, shed: impl Iterator<Item = (&'a FinCalc, f64)>, mach: f64, alpha: f64, a_ref: f64) -> f64 {
        let _ = mach;
        if self.degenerate() {
            return 1.0;
        }
        let alpha = alpha.abs().min(PI - alpha.abs()).min(FIN_STALL);
        let r = self.tau * self.span / (1.0 - self.tau).max(0.05);
        let s = r + self.span;
        let (c_tip, c_root) = (self.taper() * self.root_chord, self.root_chord);
        // chord c(y) = a + b y over the exposed panel y in [r, s]
        let b = (c_tip - c_root) / self.span;
        let a = c_root - b * r;
        let area = a * (s - r) + 0.5 * b * (s * s - r * r);
        if area <= 1e-12 {
            return 1.0;
        }
        let core = 0.1 * self.span;
        // integral over the panel of c(y) (yv - y)/((yv - y)^2 + q^2) dy
        let moment = |yv: f64, q2: f64| {
            let prim = |y: f64| {
                let t = y - yv;
                let a1 = a + b * yv;
                -0.5 * a1 * (t * t + q2).ln() - b * (t - q2.sqrt() * (t / q2.sqrt()).atan())
            };
            prim(s) - prim(r)
        };
        let mut change = 0.0;
        for (w, cna) in shed {
            let rw = w.tau * w.span / (1.0 - w.tau).max(0.05);
            let f = FRAC_PI_4 * (rw + w.span);
            let g = rw * rw / f;
            if f - g < 1e-9 {
                continue;
            }
            let d = (self.root_le + 0.5 * self.root_chord - (w.root_le + w.root_chord)).max(0.0);
            let h = d * alpha.sin();
            let q2 = h * h + core * core;
            // vortex positions (lateral, height) of the right vortex and its image in the circle of the tail's body radius
            let (yi, hi) = (f * r * r / (f * f + h * h), h * r * r / (f * f + h * h));
            let q2i = hi * hi + core * core;
            // strength per speed and per angle of attack: `Gamma/(V alpha) = A_ref cna/(4 (f - g))`, the tail sees `w/V = -Gamma/(2 pi V) sum`
            let gamma = a_ref * cna / (4.0 * (f - g));
            // right vortex (+), left (-), their images (-, +): the left ones are at negative y, out of the panel's side, their velocity is the mirror
            let sum = moment(f, q2) - moment(-f, q2) - moment(yi, q2i) + moment(-yi, q2i);
            change -= gamma / (2.0 * PI) * sum / area;
        }
        (1.0 + change).max(0.0)
    }

    /// CP station of the fin set at `mach`: Niskanen's subsonic CP ([`fin_cp_fraction`]: the quarter chord of the mean aerodynamic
    /// chord, drifting aft above Mach 0.5) up to Mach 0.9, the centre of pressure of the chordwise loading of the finite-span solution
    /// ([`super::wing_theory`]) from Mach 1.05, a smootherstep between.
    pub(super) fn cp(&self, mach: f64) -> f64 {
        let sub = self.mac_lead + fin_cp_fraction(mach, self.ar) * self.mac;
        if mach <= M_SUB || self.degenerate() {
            return sub;
        }
        let sup = self.root_le + self.wing.table().x_cp(mach) * self.root_chord;
        sub + smooth(M_SUB, M_SUP, mach) * (sup - sub)
    }

    /// CP station of the whole fin set including the lift it induces on the body: the fins' [`FinCalc::cp`] and the carry-over at
    /// [`FinCalc::carry_station`], weighted by [`FinCalc::fin_share`].
    #[cfg(test)]
    pub(super) fn set_cp(&self, mach: f64) -> f64 {
        self.set_cp_at(mach, self.carry_at(mach))
    }

    /// [`FinCalc::set_cp`] with the carry-over `carry` of [`FinCalc::carry_at`] already worked out.
    pub(super) fn set_cp_at(&self, mach: f64, carry: Option<(f64, f64)>) -> f64 {
        let share = self.fin_share_at(mach, carry);
        share * self.cp(mach) + (1.0 - share) * self.carry_station_at(mach, carry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vehicle::FinCrossSection;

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

    /// The fins of the Basic Finner of the registry (four rectangular fins, root chord and exposed span one caliber, flush with the base of a
    /// one-caliber tube behind the nose; `typical()` with its fin set replaced).
    fn finner() -> crate::aero::Aero {
        let mut v = crate::aero::tests::typical();
        let d = v.reference_diameter;
        let f = &mut v.fin_sets[0];
        (f.root_chord, f.tip_chord, f.span, f.sweep, f.station) = (d, d, d, 0.0, 0.65 - d);
        crate::aero::Aero::new(&v)
    }

    #[test]
    fn the_supersonic_carry_over_is_chart_4_between_its_afterbody_limits() {
        let mut aero = finner();
        let fin = &mut aero.fins[0];
        assert_eq!(fin.afterbody, 0.0);
        assert!((fin.cylinder - 1.0).abs() < 1e-12);
        // Mach 2, beta A (1 + lambda)(1/(m beta) + 1) = 6.9 > 4: the planar model. Basic Finner, tau = 1/3, X = 2 beta r/c_r = 1.73
        let (none, x_none) = fin.carry_over_supersonic(2.0);
        let slender = wing_in_body(fin.tau).1;
        assert!(none > 0.10 && none < 0.25 && none < 0.6 * slender, "no afterbody {none} (slender {slender})");
        // the centre of Chart 14(b) from X = 1: two thirds of the root chord behind the root leading edge
        assert!(((x_none - fin.root_le) / fin.root_chord - 0.667).abs() < 0.01, "{}", (x_none - fin.root_le) / fin.root_chord);
        // a long afterbody (more than beta r behind the trailing edge) gives Chart 4(a): about twice as much, acting behind the trailing edge
        fin.afterbody = 10.0 * fin.root_chord;
        let (long, x_long) = fin.carry_over_supersonic(2.0);
        assert!(long > 0.28 && long < 0.45 && long > 1.6 * none, "long afterbody {long}");
        assert!(x_long > x_none && (x_long - fin.root_le) / fin.root_chord > 1.0, "{}", (x_long - fin.root_le) / fin.root_chord);
        // in between it grows with the afterbody length, most in the first stretch, and is not beyond the limits
        let at = |fin: &mut FinCalc, l: f64| {
            fin.afterbody = l;
            fin.carry_over_supersonic(2.0).0
        };
        let beta_r = (4.0f64 - 1.0).sqrt() * fin.tau * fin.span / (1.0 - fin.tau);
        let (a, b, c) = (at(fin, 0.25 * beta_r), at(fin, 0.5 * beta_r), at(fin, beta_r));
        assert!(none < a && a < b && b < c && c <= long + 1e-12, "{none} {a} {b} {c} {long}");
        assert!(a - none > 0.4 * (long - none), "the first quarter of the reach should give more than 40 % of the increment");
    }

    /// `typical()` with a second, forward set of four strakes (same roll angles): the tandem the wing-tail interference is for.
    fn tandem() -> crate::aero::Aero {
        let mut v = crate::aero::tests::typical();
        let mut strakes = v.fin_sets[0].clone();
        (strakes.station, strakes.root_chord, strakes.tip_chord, strakes.span, strakes.sweep) = (0.2, 0.06, 0.03, 0.03, 0.02);
        v.fin_sets.insert(0, strakes);
        crate::aero::Aero::new(&v)
    }

    #[test]
    fn one_fin_set_has_no_wake_and_a_tandem_tail_loses_lift_to_the_forward_set() {
        let single = crate::aero::Aero::new(&crate::aero::tests::typical());
        assert!(single.fins[0].ahead.is_empty());
        let aero = tandem();
        assert!(aero.fins[0].ahead.is_empty() && aero.fins[1].ahead == vec![0]);
        let (strake, tail) = (&aero.fins[0], &aero.fins[1]);
        let a_ref = aero.a_ref;
        for (m, alpha) in [(0.3, 0.0), (0.8, 0.1), (2.0, 0.05), (3.0, 0.2)] {
            let eps = tail.wake_factor(std::iter::once((strake, strake.cna(m, alpha, a_ref))), m, alpha, a_ref);
            assert!((0.0..1.0).contains(&eps), "Mach {m} alpha {alpha}: {eps}");
        }
        // the downwash grows with the lift of the forward set and with nothing shed there is none
        let eps = |lift: f64| tail.wake_factor(std::iter::once((strake, lift)), 0.3, 0.0, a_ref);
        assert!((eps(0.0) - 1.0).abs() < 1e-12 && eps(2.0) < eps(1.0) && eps(1.0) < 1.0);
        // by linearity in the shed lift
        assert!(((1.0 - eps(2.0)) / (1.0 - eps(1.0)) - 2.0).abs() < 1e-9);
        // and the whole rocket's normal force is below the sum of its independent sets
        let st = aero.stability(0.3, 3e6, 0.0);
        let alone: f64 = aero.fins.iter().map(|f| f.cna(0.3, 0.0, a_ref)).sum();
        let fins: f64 = st.components.iter().filter(|c| c.0.starts_with("Fin")).map(|c| c.1).sum();
        assert!(fins < alone, "{fins} against {alone}");
    }

    #[test]
    fn the_wake_integral_is_the_chord_weighted_mean_of_the_vortex_induced_angle() {
        // Rep. 1307 Appendix B by quadrature: vortices at +-f and their images, vertical velocity w/V = -(Gamma/2 pi V) sum s_k (y_k - y)/((y_k - y)^2 + q^2)
        let aero = tandem();
        let (strake, tail) = (&aero.fins[0], &aero.fins[1]);
        let a_ref = aero.a_ref;
        let (m, alpha) = (0.5, 0.15);
        let cna = strake.cna(m, alpha, a_ref);
        let got = tail.wake_factor(std::iter::once((strake, cna)), m, alpha, a_ref) - 1.0;
        let r = tail.tau * tail.span / (1.0 - tail.tau);
        let s = r + tail.span;
        let rw = strake.tau * strake.span / (1.0 - strake.tau);
        let f = std::f64::consts::FRAC_PI_4 * (rw + strake.span);
        let g = rw * rw / f;
        let d = (tail.root_le + 0.5 * tail.root_chord - (strake.root_le + strake.root_chord)).max(0.0);
        let h = d * alpha.sin();
        let core = 0.1 * tail.span;
        let (yi, hi) = (f * r * r / (f * f + h * h), h * r * r / (f * f + h * h));
        let chord = |y: f64| tail.root_chord + (tail.taper() * tail.root_chord - tail.root_chord) * (y - r) / tail.span;
        let n = 200_000;
        let (mut num, mut den) = (0.0, 0.0);
        for k in 0..n {
            let y = r + (s - r) * (f64::from(k) + 0.5) / f64::from(n);
            let v = |yk: f64, hk: f64| (yk - y) / ((yk - y).powi(2) + hk * hk + core * core);
            let sum = v(f, h) - v(-f, h) - v(yi, hi) + v(-yi, hi);
            num += chord(y) * sum;
            den += chord(y);
        }
        let want = -a_ref * cna / (4.0 * (f - g)) / (2.0 * PI) * num / den;
        assert!((got - want).abs() < 2e-4 * want.abs().max(1e-3), "{got} vs {want}");
    }

    #[test]
    fn a_fin_standing_on_a_boattail_keeps_no_carry_over_and_one_behind_it_has_an_afterbody() {
        use crate::vehicle::{BodyKind, BodySegment};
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
        let body = [
            seg(0.0, 0.3, 0.0, 0.025, BodyKind::Nose(crate::vehicle::NoseShape::TangentOgive)),
            seg(0.3, 0.2, 0.025, 0.025, BodyKind::Tube),
            seg(0.5, 0.1, 0.025, 0.015, BodyKind::Transition),
        ];
        // the root chord from 0.45 to 0.55: half on the tube, none on the nose, half on the boattail
        assert!((crate::aero::model::cylinder_share(&body, (0.45, 0.55)) - 0.5).abs() < 1e-12);
        assert_eq!(crate::aero::model::cylinder_share(&body, (0.52, 0.58)), 0.0);
        // behind a root trailing edge on the tube the constant-radius afterbody ends where the boattail begins; none behind one on the boattail
        // Rep. 1307 (p. 31): a body of varying diameter is taken as one of constant radius, so the boattail behind counts as afterbody
        assert!((crate::aero::model::afterbody_length(&body, 0.45) - 0.15).abs() < 1e-12);
        assert!((crate::aero::model::afterbody_length(&body, 0.55) - 0.05).abs() < 1e-12);
        assert_eq!(crate::aero::model::afterbody_length(&body, 0.6), 0.0);
    }

    #[test]
    fn the_carried_lift_comes_in_between_mach_0_9_and_1_05_and_the_fin_keeps_its_share() {
        let aero = finner();
        let fin = &aero.fins[0];
        // subsonic: slender-body `K_W(B)` on the fin and `K_B(W)` on the body, `(1 + tau)^2` in all
        let (k_wb, k_bw) = wing_in_body(fin.tau);
        assert!((fin.k_carry(0.5) - k_bw).abs() < 1e-12 && (fin.fin_share(0.5) - k_wb / (k_wb + k_bw)).abs() < 1e-12);
        // the subsonic carry-over acts at the centre of Chart 16, a fifth to a quarter of the root chord behind the root leading edge
        let x = (fin.carry_station(0.5) - fin.root_le) / fin.root_chord;
        assert!(x > 0.1 && x < 0.26, "{x}");
        let shares: Vec<f64> = (90..=120).map(|i| fin.fin_share(f64::from(i) / 100.0)).collect();
        assert!(shares.windows(2).all(|w| (w[1] - w[0]).abs() < 0.05), "{shares:?}");
        assert!(shares[shares.len() - 1] < 0.95 && shares[shares.len() - 1] > 0.5 && shares[0] < 0.8);
        // the whole set's CP is between the fin's and the carried lift's
        let (a, b) = (fin.cp(2.0), fin.carry_station(2.0));
        let cp = fin.set_cp(2.0);
        assert!(cp >= a.min(b) - 1e-12 && cp <= a.max(b) + 1e-12);
    }

    #[test]
    fn the_roll_moments_are_the_panel_alone_not_the_pair() {
        let aero = finner();
        let fin = &aero.fins[0];
        let a_ref = aero.a_ref;
        // subsonic: Diederich's slope at the aspect ratio of one panel, about half that of the pair, times K_W(B)
        let (arm, arm2) = fin.roll_moments(0.3, a_ref);
        let pair = fin.cna1(0.3, 0.0, a_ref) * a_ref * fin.fin_share(0.3) * fin.roll_arm2;
        assert!(arm2 / pair > 0.45 && arm2 / pair < 0.6, "damping against the pair's strip theory: {}", arm2 / pair);
        assert!((arm / arm2 - fin.roll_arm / fin.roll_arm2).abs() < 1e-12);
        // supersonic: the Mach-box panel is a little below the strip theory of the pair's slope (tip and root losses), never above it
        for m in [1.5, 2.0, 3.0] {
            let (_, damping) = fin.roll_moments(m, a_ref);
            let strip = fin.cna1(m, 0.0, a_ref) * a_ref * fin.fin_share(m) * fin.roll_arm2;
            assert!(damping > 0.5 * strip && damping < 1.02 * strip, "Mach {m}: {damping} against {strip}");
        }
        // continuous through the transonic band
        let d: Vec<f64> = (80..=125).map(|i| fin.roll_moments(f64::from(i) / 100.0, a_ref).1).collect();
        assert!(d.windows(2).all(|w| (w[1] - w[0]).abs() < 0.2 * w[0]), "{d:?}");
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
        // and stalls at 20 degrees: `slope * alpha`, the normal force, stops growing there (C4; it kept growing linearly to 90 degrees), as for the tube fins
        for mach in [0.3, 0.8, 2.5] {
            let cn = |deg: f64| fin.cna1(mach, deg.to_radians(), a_ref) * deg.to_radians();
            let stalled = cn(20.0);
            assert!(stalled > cn(10.0), "Mach {mach}");
            for deg in [25.0, 45.0, 90.0, 135.0] {
                assert!((cn(deg) - stalled).abs() < 1e-12 * stalled, "Mach {mach}, {deg} deg: {} vs {stalled}", cn(deg));
            }
            assert!((fin.cna(mach, 60f64.to_radians(), a_ref) * 60f64.to_radians() - fin.lift * stalled).abs() < 1e-12 * stalled);
        }
    }

    #[test]
    fn a_blunt_trailing_edge_adds_busemanns_second_order_lift_and_a_closed_section_none() {
        // K2/K1 at Mach 3 from the closed form: K1 = 2/sqrt(8), K2 = (2.4 * 81 - 32) / (4 * 64)
        assert!((second_order_ratio(3.0) - (2.4 * 81.0 - 32.0) / 256.0 / (2.0 / 8f64.sqrt())).abs() < 1e-12);
        let with = |cross| {
            let mut v = crate::aero::tests::typical();
            v.fin_sets[0].cross_section = cross;
            let aero = crate::aero::Aero::new(&v);
            let fin = &aero.fins[0];
            (fin.cna1(3.0, 0.0, v.reference_area()), fin.cna1(0.8, 0.0, v.reference_area()), fin.thickness / fin.mac)
        };
        let (open, open_sub, t_c) = with(FinCrossSection::LeWedge(1.0));
        let (closed, closed_sub, _) = with(FinCrossSection::DoubleWedge);
        // supersonic: the open section lifts (K2/K1) t/c more than the closed one; subsonic the sections lift alike
        assert!((open / closed - (1.0 + second_order_ratio(3.0) * t_c)).abs() < 1e-12, "{open} {closed}");
        assert_eq!(open_sub, closed_sub);
    }

    #[test]
    fn a_fin_of_no_span_has_no_lift_and_no_solve() {
        // C11: the floors of `fin_calc` (area 1e-12, span 1e-9) made the `<` guards unreachable and a zero-span fin reached the Mach-box solver
        let mut v = crate::aero::tests::typical();
        v.fin_sets[0].span = 0.0;
        let a_ref = v.reference_area();
        let aero = crate::aero::Aero::new(&v);
        for mach in [0.3, 0.95, 1.1, 2.0] {
            let fin = &aero.fins[0];
            assert!(fin.degenerate());
            assert_eq!(fin.cna(mach, 0.0, a_ref), 0.0);
            assert_eq!(fin.roll_moments(mach, a_ref), (0.0, 0.0));
            assert_eq!(fin.wake_factor(std::iter::empty(), mach, 0.1, a_ref), 1.0);
            assert!(fin.set_cp(mach).is_finite() && fin.cp(mach).is_finite());
            assert!(aero.stability(mach, super::super::tests::re_for_tests(mach), 0.05).cn_alpha.is_finite());
        }
    }
}
