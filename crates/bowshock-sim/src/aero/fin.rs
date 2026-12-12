use super::tables::stagnation_cd;
use super::FinCalc;
use crate::vehicle::FinCrossSection;
use bowshock_gasdynamics::blunt_trailing_edge::blunt_trailing_edge_drag;
use bowshock_gasdynamics::fin_wave::{
    biconvex_slope_integral, exact_wedge_wave_drag, round_nosed_slope_integral, swept_wave_fraction, transonic_ramp, wave_drag_coefficient,
};
use std::f64::consts::PI;
/// Roll angle (rad) of the crossflow Bowshock assumes: the lateral wind lies along +Y (fin roll angles are measured from +Y towards +X, see
/// [`crate::vehicle::FinSet::angles`]); a 1- or 2-fin set at angle 0 sees the flow edge-on. The crossflow azimuth stays fixed.
pub const CROSSFLOW_ROLL: f64 = 0.0;

/// `sum sin^2(CROSSFLOW_ROLL - phi_i)` over the fins at roll angles `angles` (`count` fins evenly spaced from 0 when empty): a fin's normal force goes as the
/// square of the sine of its angle to the crossflow (Niskanen 2009, §3.2.2); `N/2` for 3 or more evenly spaced fins.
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
    /// Fin drag at Mach `mach` on `a_ref` (`cf`: skin friction of the mean chord, see `Aero::each_drag`), times the fin count: friction (Hoerner thickness
    /// factor), leading-edge pressure drag at `M cos(Lambda)`, trailing-edge base drag, wave drag (`bowshock_gasdynamics::fin_wave`).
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
        // the leading edge's frontal area over `t b`: the whole thickness of a plate, the nose circle `2 r_L` of an airfoil, and that only as the flow normal
        // to the edge passes the drag divergence (below it the measured drag of the section is flat: the nose recovers its suction)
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
        let le_blunt = if self.le_radius > 0.0 && !matches!(self.cross, FinCrossSection::Square | FinCrossSection::Rounded) {
            round_edge_cd(m_normal) * (2.0 * self.le_radius * self.span * self.n / a_ref) * self.cos_lead * self.cos_lead
        } else {
            0.0
        };
        [friction, le_cd * le_share * self.cos_lead * self.cos_lead * a_edge + le_blunt, te_cd * a_edge, wave]
    }

    /// The half-angles `(leading, trailing)` (rad) of the wedges of a section made of them (hexagonal, double wedge, `LeWedge` with a blunt trailing edge
    /// whose drag is the base drag); `None` for the other sections.
    fn wedge_half_angles(&self, tau: f64) -> Option<(f64, f64)> {
        let angle = |fraction: f64| (tau / (2.0 * fraction)).atan();
        match self.cross {
            FinCrossSection::DoubleWedge => Some((angle(0.5), angle(0.5))),
            FinCrossSection::Hexagonal(f) => Some((angle(f.clamp(0.01, 0.5)), angle(f.clamp(0.01, 0.5)))),
            FinCrossSection::LeWedge(f) => Some((angle(f.clamp(0.01, 1.0)), 0.0)),
            _ => None,
        }
    }

    /// The plateau of the wedge wave drag at `mach`, interpolated in a table of [`exact_wedge_wave_drag`] from Mach 1.15 to 12 in steps of 0.05 made on first
    /// use: each value costs microseconds (a bisection for the wave angle and one for the expanded Mach number) and a flight asks for it thousands of times.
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

/// Leading-edge radius of a symmetric four-digit NACA section over `tau^2 c`, `tau` its thickness ratio (Jacobs, Ward & Pinkerton, NACA Rep. 460: `r_t = 1.10
/// t^2`; 1.1019 from the thickness polynomial). The airfoil fin is that section ([`bowshock_model::FinSection::volume_factor`] takes its area).
pub(super) const NACA_NOSE_RADIUS: f64 = 1.1019;

/// Leading-edge pressure drag of a rounded fin edge on its frontal area: the drag rise of a circular cylinder across the flow (Barrowman 1967 eqs. 4-17 to
/// 4-19 after Hoerner's cylinder data; Niskanen 2009 eq. 3.89).
pub(super) fn round_edge_cd(m: f64) -> f64 {
    if m < 0.9 {
        (1.0 - m * m).powf(-0.417) - 1.0
    } else if m < 1.0 {
        1.0 - 1.785 * (m - 0.9)
    } else {
        1.214 - 0.502 / (m * m) + 0.1095 / m.powi(4)
    }
}
