use super::tables::stagnation_cd;
use super::FinCalc;
use crate::vehicle::FinCrossSection;
use bowshock_gasdynamics::blunt_trailing_edge::blunt_trailing_edge_drag;
use bowshock_gasdynamics::fin_wave::{
    biconvex_slope_integral, exact_wedge_wave_drag, round_nosed_slope_integral, swept_wave_fraction, transonic_ramp, wave_drag_coefficient,
};
use std::f64::consts::PI;
/// Roll angle (rad) of the crossflow Bowshock assumes: the lateral wind lies along +Y, the angle
/// a fin at roll angle 0 points to (a fin's roll angle is measured from +Y towards +X, see
/// [`crate::vehicle::FinSet::angles`]). A 1- or 2-fin set at angle 0 therefore sees the flow edge-on and gives no
/// lift; turn the set by 90 deg for full lift. The aerodynamic model is axisymmetric: the rigid-body flight model rolls (fin
/// cant) but the crossflow azimuth of the fin lift stays fixed here, so the roll angle only enters through this constant.
pub const CROSSFLOW_ROLL: f64 = 0.0;

/// `sum sin^2(CROSSFLOW_ROLL - phi_i)` over the fins at roll angles `angles` (`count` fins evenly
/// spaced from 0 when empty): a fin's normal force is proportional to the square of the sine of the
/// angle between its plane and the crossflow (Niskanen 2009, §3.2.2). For 3 or more evenly spaced
/// fins it is `N/2` whatever the roll.
pub fn roll_factor(angles: &[f64], count: u32) -> f64 {
    let s = |phi: f64| (CROSSFLOW_ROLL - phi).sin().powi(2);
    if angles.is_empty() {
        let n = f64::from(count);
        (0..count).map(|i| s(2.0 * PI * f64::from(i) / n)).sum()
    } else {
        angles.iter().map(|&a| s(a)).sum()
    }
}

/// Lift efficiency of `n` fins acting together on one body (fin-fin interference; Niskanen 2009,
/// §3.2.2): no loss up to 4 fins, then 0.948, 0.913, 0.854 and 0.81 for 5..8 fins, and 0.75 beyond.
pub fn fin_fin_factor(n: u32) -> f64 {
    match n {
        0..=4 => 1.0,
        5 => 0.948,
        6 => 0.913,
        7 => 0.854,
        8 => 0.81,
        _ => 0.75,
    }
}

impl FinCalc {
    /// Fin drag at Mach `mach`, referenced to `a_ref`. `cf` is the skin friction coefficient of the fin's own mean chord (Reynolds number
    /// `Re_c = Re/m x MAC`, roughness limit `0.032 (eps/MAC)^0.2`; see `Aero::each_drag`): Hoerner, *Fluid-Dynamic Drag* ch. II, treats a
    /// fin as a flat plate of its chord. The terms, all times the fin count:
    ///
    /// * friction `Cf (1 + 2 t/MAC) 2 A` on the exposed fin (Hoerner's section thickness factor, Niskanen 2009 eq. 3.85). The part of the
    ///   root chord inside the body is not charged: the only published junction drag found (Hoerner ch. VIII p. 8-10 eqs. 11-12, per junction
    ///   `C_Dc = 0.8 (t/c)^3 minus 0.0003` on `q c^2`, incompressible, wing on a plane wall, `delta/c` about 10 %) is negative below `t/c` of
    ///   about 7-8 % (Hoerner: "will be negative, at thickness ratios below t/c = 8 %"), i.e. for every rocket fin, and has no supersonic
    ///   counterpart;
    /// * leading-edge pressure drag, referenced to the edge area `t b`: the stagnation drag of a flat edge (square) or the rounded-edge fit
    ///   (rounded, airfoil) at the Mach number normal to the leading edge `M cos(Lambda)`, times `cos^2(Lambda)` (the dynamic pressure and
    ///   the axial component of the normal force; Hoerner's independence principle for yawed cylinders, ch. III), none for the sharp sections.
    ///   The rounded-edge fit is the drag rise of a circular cylinder, which Barrowman charges on the frontal area of the leading-edge circle,
    ///   `2 r_L b` (thesis eq. 4-21). On a slab with rounded edges that circle is as thick as the fin; on an airfoil it is the nose circle of
    ///   the section ([`NACA_NOSE_RADIUS`]), 7 % of the thickness of a 3 % fin, and the edge area is `2 r_L b`. **An airfoil carries this term only from the drag divergence of the
    ///   Mach number normal to its leading edge** (times `bowshock_gasdynamics::fin_wave::transonic_ramp`: nothing below `0.92 - t/c`, all of it from 1.05), because the measured drag of
    ///   round-nosed sections does not rise before it: the NACA 0006-63, this very section, is 0.0080 at Mach 0.31 and 0.0091 at Mach 0.86 where the cylinder rule on its nose circle adds
    ///   0.0050 (Lindsey, Daley & Humphreys, NACA TN 1211, fig. 6(a), R 0.7e6 to 1.5e6; the NACA 66-006 likewise; registry `supersonic-sections-subsonic-tn1211`), and a 3 % wing with a
    ///   round nose on a body is flat within 0.0003 on the wing area from Mach 0.61 to 0.93 and below the same wing with a sharp nose (Heitmeyer, RM A54A04, fig. 15). Measured: blunting an 8.4 %
    ///   circular-arc section to a nose circle of 24 and 36 % of its thickness raises its pressure drag by -0.04 to +0.17 on the circle's
    ///   frontal area from Mach 0.8 to 1.0 (read off the figure, +-0.05), where a cylinder's rise is 0.5 to 1.0 (Graham, ARC R&M 3465,
    ///   fig. 20; Wilby, ARC CP 921, found no increase with the nose radius on a 6.5 % section with six round noses), so below Mach 1 even this
    ///   is an upper bound. Above it: rounding the leading edge of an unswept 3 % wing to a semi-ellipse raised its minimum drag by 0.0016 to 0.0035
    ///   on the wing area at Mach 1.3 to 1.9 (Heitmeyer, NACA RM A54A04, fig. 15; registry `unswept-wing-nose-shape-rm-a54a04`), where a cylinder
    ///   as thick as the wing is 0.021 to 0.024 and this rule, with the wave drag below, 0.0019;
    /// * trailing-edge base drag on the trailing-edge area `t b`: Hoerner's blunt-trailing-edge relation to Mach 0.9 and Love's turbulent
    ///   two-dimensional base-pressure curve from Mach 1.15 (see [`bowshock_gasdynamics::blunt_trailing_edge`]), full for square and for the wedge with a blunt trailing edge (`LeWedge`), half for a
    ///   rounded edge (own estimate: the rear half of a cylinder section; the published data are for flat bases), none for the sharp and
    ///   airfoil sections;
    /// * wave drag on the planform area (`bowshock_gasdynamics::fin_wave`), rising smoothly from the Mach number of drag divergence (about 0.85-0.9 for a thin unswept fin:
    ///   `0.92 - t/c`) to the plateau at Mach 1.05 instead of switching on at Mach 1 (NACA TN 3501 and the Arcas fin increment: the measured rise), both Mach numbers divided by the cosine
    ///   of the mid-chord sweep (Mason eq. 7-4; the rise of a swept fin is delayed). **Above Mach 1.3 a swept fin with an unswept trailing edge carries only a fraction of the plateau until its leading edge is well
    ///   ahead of the Mach cone** (`bowshock_gasdynamics::fin_wave::swept_wave_fraction`: `1 - exp(-(x / 0.95)^1.5)`, `x = sqrt(M^2 - 1) / tan(sweep)`; two thirds at the sonic leading edge; fitted to NACA
    ///   Report 1238, registry `love-naca-rep1238-triangular-wings`), in place of the ramp from Mach 1.6. The plateau of the wedge sections (double wedge, hexagonal, and the wedge leading edge of `LeWedge`)
    ///   is `tau (Cp_leading + |Cp_trailing|)` with the pressure of the exact oblique shock on the leading wedge and the Prandtl-Meyer expansion on the trailing one
    ///   ([`FinCalc::wedge_wave`], NACA Rep. 1135), which is Ackeret's `S tau^2 / beta` for the thin wedges of a wind-tunnel fin and bounded for the steep bevels of a hobby fin (a
    ///   1/4 in fin with 1/8 in wedges has 45 degrees, where the linear theory charges `2/f` times `tau^2 / beta`, 2-4 times the stagnation pressure of the edge); biconvex sections take Ackeret's
    ///   `S = 16/3` and the round-nosed airfoil Hoerner's `K = 6.0`. Square and rounded sections are plates of parallel sides, whose linear-theory slope integral is zero (the edges are
    ///   the two terms above): Ackeret's theory does not apply to them.
    pub(super) fn drag(&self, mach: f64, cf: f64, a_ref: f64) -> f64 {
        self.drag_parts(mach, cf, a_ref).iter().sum()
    }

    /// The terms of [`FinCalc::drag`]: `[friction, leading edge, trailing edge, wave]`.
    pub(super) fn drag_parts(&self, mach: f64, cf: f64, a_ref: f64) -> [f64; 4] {
        let chord = self.mac.max(1e-9);
        let tau = self.thickness / chord;
        let friction = cf * (1.0 + 2.0 * tau) * 2.0 * self.area * self.n / a_ref;
        let a_edge = self.n * self.span * self.thickness / a_ref;
        let m_normal = mach * self.cos_lead;
        let le_cd = match self.cross {
            FinCrossSection::Square => stagnation_cd(m_normal),
            FinCrossSection::Rounded | FinCrossSection::Airfoil => round_edge_cd(m_normal),
            FinCrossSection::DoubleWedge | FinCrossSection::Hexagonal(_) | FinCrossSection::Biconvex | FinCrossSection::LeWedge(_) => 0.0,
        };
        // the leading edge's frontal area over `t b`: the whole thickness of a plate, the nose circle `2 r_L` of an airfoil, and that only as the flow normal to the edge passes
        // the drag divergence (below it the measured drag of the section is flat: the nose recovers its suction)
        let le_share = match self.cross {
            FinCrossSection::Airfoil => (2.0 * NACA_NOSE_RADIUS * tau).min(1.0) * transonic_ramp(tau, mach, self.cos_lead),
            _ => 1.0,
        };
        let te_share = match self.cross {
            FinCrossSection::Square | FinCrossSection::LeWedge(_) => 1.0,
            FinCrossSection::Rounded => 0.5,
            FinCrossSection::Airfoil | FinCrossSection::DoubleWedge | FinCrossSection::Hexagonal(_) | FinCrossSection::Biconvex => 0.0,
        };
        // Hoerner's C_fB: the section's friction drag on the chord over the trailing-edge height h = t
        let c_fb = 2.0 * cf * (1.0 + 2.0 * tau) * chord / self.thickness.max(1e-12);
        let te_cd = te_share * blunt_trailing_edge_drag(mach, c_fb);
        // the fraction of the two-dimensional wave drag: the transonic ramp of the mid-chord sweep up to Mach 1.3, the sweep relief from Mach 1.6
        let fraction = swept_wave_fraction(transonic_ramp(tau, mach, self.cos_mid), mach, self.cos_lead, self.cos_mid);
        let wave_cd = match self.wedge_half_angles(tau) {
            Some((leading, trailing)) => fraction * self.wedge_wave(leading, trailing, tau, mach),
            None => {
                let shape_factor = match self.cross {
                    FinCrossSection::Biconvex => biconvex_slope_integral(),
                    FinCrossSection::Airfoil => round_nosed_slope_integral(),
                    _ => 0.0,
                };
                fraction * wave_drag_coefficient(shape_factor, tau, mach.max(1.0))
            }
        };
        let wave = wave_cd * self.n * self.area / a_ref;
        [friction, le_cd * le_share * self.cos_lead * self.cos_lead * a_edge, te_cd * a_edge, wave]
    }

    /// The half-angles `(leading, trailing)` (rad) of the wedges of a section made of them: a hexagonal section has a wedge of `f` of the chord at each edge (the half thickness over
    /// the wedge length, `tau / (2 f)`), a double wedge `f = 1/2`, a `LeWedge` one wedge and a blunt trailing edge (whose drag is the base drag). `None` for the other sections.
    fn wedge_half_angles(&self, tau: f64) -> Option<(f64, f64)> {
        let angle = |fraction: f64| (tau / (2.0 * fraction)).atan();
        match self.cross {
            FinCrossSection::DoubleWedge => Some((angle(0.5), angle(0.5))),
            FinCrossSection::Hexagonal(f) => Some((angle(f.clamp(0.01, 0.5)), angle(f.clamp(0.01, 0.5)))),
            FinCrossSection::LeWedge(f) => Some((angle(f.clamp(0.01, 1.0)), 0.0)),
            _ => None,
        }
    }

    /// The plateau of the wedge wave drag at `mach`, interpolated in a table of [`exact_wedge_wave_drag`] from Mach 1.15 to 12 in steps of 0.05 made on first use: each value costs
    /// microseconds (a bisection for the wave angle and one for the expanded Mach number) and a flight asks for it thousands of times.
    fn wedge_wave(&self, leading: f64, trailing: f64, tau: f64, mach: f64) -> f64 {
        const FIRST: f64 = 1.15;
        const STEP: f64 = 0.05;
        const N: usize = 218;
        let table = self.wedge_wave.get_or_init(|| (0..N).map(|i| exact_wedge_wave_drag(leading, trailing, tau, FIRST + STEP * i as f64)).collect());
        let x = ((mach - FIRST) / STEP).clamp(0.0, (N - 1) as f64);
        let i = (x as usize).min(N - 2);
        table[i] + (table[i + 1] - table[i]) * (x - i as f64)
    }
}

/// Leading-edge radius of a symmetric four-digit NACA section over `tau^2 c`, `tau` its thickness ratio (Jacobs, Ward & Pinkerton, NACA Rep. 460: `r_t = 1.10 t^2`;
/// 1.1019 from the thickness polynomial). The airfoil fin is that section ([`bowshock_model::FinSection::volume_factor`] takes its area).
pub(super) const NACA_NOSE_RADIUS: f64 = 1.1019;

/// Leading-edge pressure drag of a rounded fin edge on its frontal area: the drag rise of a circular cylinder across the flow (Barrowman 1967 eqs. 4-17 to 4-19 after
/// Hoerner's cylinder data; Niskanen 2009 eq. 3.89).
pub(super) fn round_edge_cd(m: f64) -> f64 {
    if m < 0.9 {
        (1.0 - m * m).powf(-0.417) - 1.0
    } else if m < 1.0 {
        1.0 - 1.785 * (m - 0.9)
    } else {
        1.214 - 0.502 / (m * m) + 0.1095 / m.powi(4)
    }
}
