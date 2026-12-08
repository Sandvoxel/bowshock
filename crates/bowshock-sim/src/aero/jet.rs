//! Power-on base drag: the base pressure behind a body with a rocket jet, from Moore & Hymer's modified Brazzel correlation.
//!
//! Sources:
//!
//! * C. E. Brazzel and J. H. Henderson, "An Empirical Technique for Estimating Power-On Base Drag of Bodies-of-Revolution with a Single Jet Exhaust",
//!   AGARD Fluid Dynamics Panel Specialists' Meeting, Mulhouse (1966), DTIC AD0634662: the momentum-flux ratio `R_mf` as the correlating variable,
//!   the jet-Mach factor `T_j/T*_j` and the nozzle-position term `0.047 (5 - M) (2 x_j + x_j^2)`.
//! * F. G. Moore and T. C. Hymer, "Improved Power-On, Base Drag Methodology for the Aeroprediction Code", NSWCDD/TR-00/67 (2001), DTIC ADA390967, eqs. 8-11 and Table 1:
//!   the thrust-coefficient dependent coefficients `C1(C_T, M)`, `C2(C_T, M)` that extend Brazzel's correlation to the high thrust levels
//!   (`C_T` up to 70) of boosters, and the force `C_AB = -Cp_B [(d_B/d_r)^2 - (d_j/d_r)^2]` on the base annulus.
//! * Check against measurement: NASA TP-2005 (Covell 1982) Table II (`bowshock_reference::tp2005`): eleven strut-mounted cold-jet base pressures at Mach 1.65 to 2.5,
//!   `C_T` 5 to 34, reproduced to -8..+18 % in `p_b/p_inf` (the unit test below); the area-removal rule it replaces is 41-60 % low there.
//!
//! The correlations are for a supersonic exit flow and free-stream Mach 0.9 and above, and the data they rest on are cold-air jets of nozzle-to-base diameter ratio 0.8-0.93
//! (Henderson 1982, Craft & Brazzel 1970, TP-2005); the reprint itself warns of "increasingly erroneous results" at transonic Mach numbers. So the model is used from Mach 1.2
//! (blended in from 0.9, an **own** smoothstep), and below it the base drag is Moore & Hymer's no-engine-data option (eq. 15), half the power-off value, the published
//! rule for a rocket of moderate thrust without jet data (the free-flight Hermes jets, NACA RM SL55F15, raise the base drag at Mach 0.6-1.0, which a reduction does not capture; no
//! published subsonic correlation exists). The jet is described by the **own** estimates of `vehicle::StageMotor`: an exit Mach number [`EXIT_MACH`] and `gamma` [`GAMMA_JET`] (hobby nozzles:
//! expansion ratio 6-8) and the exit area estimated from the thrust; the exit pressure follows from the thrust, `F = p_j A_j (1 + gamma_j M_j^2) - p_inf A_j`.

/// Ratio of specific heats of the free stream.
const GAMMA: f64 = 1.4;
/// Ratio of specific heats of the exhaust of a composite propellant (own estimate; 1.2-1.25 for real motors, not in the motor files).
pub(crate) const GAMMA_JET: f64 = 1.2;
/// Mach number of the exhaust at the nozzle exit; see [`crate::vehicle::NOZZLE_EXIT_MACH`].
pub(crate) const EXIT_MACH: f64 = crate::vehicle::NOZZLE_EXIT_MACH;

/// What the exhaust of the burning motors is doing: total thrust (N) and the ambient static pressure (Pa).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exhaust {
    /// Total thrust of the burning motors (N).
    pub thrust: f64,
    /// Ambient static pressure (Pa).
    pub pressure: f64,
}

/// Moore & Hymer (2001) Table 1: free-stream Mach numbers of the rows (the first row stands for every lower Mach number, the last for every higher one).
const MACH: [f64; 8] = [0.9, 1.0, 1.25, 1.65, 2.0, 2.5, 3.0, 4.0];
/// `C1` at thrust coefficients 1 (and below), 2, 20, 40 and 70 (and above), one row per Mach number.
const C_T_COLUMNS: [f64; 5] = [1.0, 2.0, 20.0, 40.0, 70.0];
const C1: [[f64; 5]; 8] = [
    [0.19, 0.16, -0.06, 0.02, 0.0],
    [0.19, -0.085, -0.06, 0.02, 0.0],
    [0.19, -0.085, -0.01, 0.02, 0.0],
    [0.19, -0.175, -0.06, 0.04, 0.0],
    [0.19, -0.30, -0.20, 0.02, 0.0],
    [0.19, -0.45, -0.23, 0.01, 0.0],
    [0.19, -0.55, -0.22, -0.03, 0.0],
    [0.19, -0.65, -0.10, -0.04, 0.0],
];
/// `C2` at thrust coefficient 1 (and below) and 2 (and above), one row per Mach number.
const C2: [(f64, f64); 8] = [(1.24, 1.24), (1.28, 1.37), (1.28, 1.47), (1.28, 1.70), (1.28, 1.90), (1.28, 2.30), (1.28, 2.50), (1.28, 2.7)];

/// `(C1, C2)` at thrust coefficient `c_t` and free-stream Mach number `mach`: linear in both, held beyond the table.
fn coefficients(c_t: f64, mach: f64) -> (f64, f64) {
    let m = mach.clamp(MACH[0], MACH[MACH.len() - 1]);
    let j = MACH.partition_point(|&x| x <= m).clamp(1, MACH.len() - 1) - 1;
    let t = (m - MACH[j]) / (MACH[j + 1] - MACH[j]);
    let c1_at = |row: &[f64; 5]| {
        let c = c_t.clamp(C_T_COLUMNS[0], C_T_COLUMNS[4]);
        let k = C_T_COLUMNS.partition_point(|&x| x <= c).clamp(1, 4) - 1;
        row[k] + (row[k + 1] - row[k]) * (c - C_T_COLUMNS[k]) / (C_T_COLUMNS[k + 1] - C_T_COLUMNS[k])
    };
    let c2_at = |(lo, hi): (f64, f64)| lo + (hi - lo) * (c_t - 1.0).clamp(0.0, 1.0);
    ((1.0 - t) * c1_at(&C1[j]) + t * c1_at(&C1[j + 1]), (1.0 - t) * c2_at(C2[j]) + t * c2_at(C2[j + 1]))
}

/// Base pressure over the free-stream static pressure behind a body of base diameter `d_b_ratio` (over the reference diameter) with a central jet
/// (Moore & Hymer eq. 11): `(T_j/T*_j)^N [C1 + C2 R/(1 + R)] 3.5/(1 + 2.5 (d_B/d_r)^2) + 0.047 (5 - M)(2 x_j + x_j^2)`,
/// `N = 1` for `C_T < 1`, `(12 - C_T)/11` up to 12, 0 above. `r_mf` is the momentum-flux ratio, `c_t` the thrust coefficient `T/(q A_ref)`, `t_ratio` the jet's `T_j/T*_j` and `x_j`
/// the nozzle exit's distance aft of the base plane in base diameters (-0.2 to 0.6, Brazzel's range; the term is faded in over Mach 1 to 1.2, where the data begin).
pub(super) fn base_pressure_ratio(mach: f64, c_t: f64, r_mf: f64, d_b_ratio: f64, x_j: f64, t_ratio: f64) -> f64 {
    let (c1, c2) = coefficients(c_t, mach);
    let n = if c_t < 1.0 {
        1.0
    } else if c_t < 12.0 {
        (12.0 - c_t) / 11.0
    } else {
        0.0
    };
    let shape = 3.5 / (1.0 + 2.5 * d_b_ratio * d_b_ratio);
    let x = x_j.clamp(-0.2, 0.6);
    let position = 0.047 * (5.0 - mach).max(0.0) * (2.0 * x + x * x) * ((mach - 1.0) / 0.2).clamp(0.0, 1.0);
    (t_ratio.powf(n) * (c1 + c2 * r_mf / (1.0 + r_mf)) * shape + position).max(0.0)
}

/// `T_j/T*_j = ((gamma+1)/2) / (1 + (gamma-1)/2 M_j^2)` of the jet; below free-stream Mach 1.5 it has the lower limit 0.7 (Moore & Hymer eq. 11b: 0.7 up to Mach 1.2, fading
/// linearly to the actual value at 1.5).
fn jet_temperature_ratio(mach: f64, gamma_j: f64, mach_j: f64) -> f64 {
    let actual = 0.5 * (gamma_j + 1.0) / (1.0 + 0.5 * (gamma_j - 1.0) * mach_j * mach_j);
    let fade = ((mach - 1.2) / 0.3).clamp(0.0, 1.0);
    (1.0 - fade) * actual.max(0.7) + fade * actual
}

/// Base drag coefficient on `a_ref` of the annulus of the terminal base (area `base_area`, nozzle exit area `exit_area`, exit `x_j` metres aft of the base plane) with the
/// exhaust `exhaust` at Mach `mach`: `C_AB = -Cp_B (A_B - A_j)/A_ref`, `Cp_B = 2/(gamma M^2) (p_B/p_inf - 1)`; negative when the jet raises the base pressure above ambient ("base thrust").
/// The correlation divides the force by the dynamic pressure, so it is not meaningful at Mach numbers where that vanishes: the caller uses it from Mach 0.9.
pub(super) fn power_on_base_drag(mach: f64, exhaust: Exhaust, a_ref: f64, base_area: f64, exit_area: f64, x_j: f64) -> f64 {
    if exit_area <= 0.0 || base_area <= 0.0 || exhaust.pressure <= 0.0 || mach <= 0.0 {
        return 0.0;
    }
    let thrust = exhaust.thrust.max(0.0);
    let (gamma_j, mach_j) = (GAMMA_JET, EXIT_MACH);
    // exit pressure from the thrust: F = p_j A_j (1 + gamma_j M_j^2) - p_inf A_j
    let pj_ratio = ((thrust / (exhaust.pressure * exit_area) + 1.0) / (1.0 + gamma_j * mach_j * mach_j)).max(0.0);
    let m2 = mach * mach;
    let r_mf = gamma_j * pj_ratio * mach_j * mach_j * (exit_area / a_ref) / (GAMMA * m2);
    let c_t = 2.0 * thrust / (GAMMA * exhaust.pressure * m2 * a_ref);
    let d_b_ratio = (base_area / a_ref).sqrt();
    let d_b = 2.0 * (base_area / std::f64::consts::PI).sqrt();
    let pb = base_pressure_ratio(mach, c_t, r_mf, d_b_ratio, x_j / d_b.max(1e-9), jet_temperature_ratio(mach, gamma_j, mach_j));
    let cp_b = 2.0 / (GAMMA * m2) * (pb - 1.0);
    -cp_b * (base_area - exit_area).max(0.0) / a_ref
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_reference::tp2005::{base_pressure_ratio as measured, BODY_DIAMETER, NOZZLE_EXIT_DIAMETER, TABLE_II};

    /// NASA TP-2005 Table II, cold air jets (`gamma_j = 1.4`, `T_j/T*_j = 1.2/(1 + 0.2 M_e^2)`), `d_j/d_B = 0.8`, `x_j = 0`: the model's `p_b/p_inf` against the measured one.
    #[test]
    fn moore_and_hymers_model_reproduces_the_tp2005_base_pressures() {
        let dj = NOZZLE_EXIT_DIAMETER / BODY_DIAMETER;
        let mut errors = Vec::new();
        for row in TABLE_II {
            let (mach, mach_e) = (row.0, row.1);
            let pj = row.3 / (1.0 + 0.2 * mach_e * mach_e).powf(3.5);
            let r_mf = pj * dj * dj * mach_e * mach_e / (mach * mach);
            let c_t = 2.0 * r_mf + dj * dj * (2.0 / (GAMMA * mach * mach)) * (pj - 1.0);
            let t_ratio = 1.2 / (1.0 + 0.2 * mach_e * mach_e);
            let model = base_pressure_ratio(mach, c_t, r_mf, 1.0, 0.0, t_ratio);
            errors.push((model - measured(row)) / measured(row));
        }
        let mean = errors.iter().sum::<f64>() / errors.len() as f64;
        let mean_abs = errors.iter().map(|e| e.abs()).sum::<f64>() / errors.len() as f64;
        assert!(errors.iter().all(|&e| (-0.10..0.20).contains(&e)), "{errors:?}");
        assert!(mean.abs() < 0.03 && mean_abs < 0.08, "mean {mean}, mean |e| {mean_abs}");
        // the Fleeman area-removal rule (power-off base drag over the annulus) puts the base pressure at 0.56-0.71 of ambient there
    }

    /// The jet at these conditions gives base *thrust*: a negative base drag, the measured sign of the TP-2005 annulus force (-0.044 to -0.125 on `A_ref` at Mach 1.65 and 2).
    #[test]
    fn a_high_thrust_jet_gives_negative_base_drag() {
        let a_ref = 0.25 * std::f64::consts::PI * BODY_DIAMETER * BODY_DIAMETER;
        let a_j = 0.25 * std::f64::consts::PI * NOZZLE_EXIT_DIAMETER * NOZZLE_EXIT_DIAMETER;
        // thrust coefficient 12 at Mach 2 on sea-level air
        let (p, mach) = (101_325.0, 2.0);
        let thrust = 12.0 * 0.5 * GAMMA * p * mach * mach * a_ref;
        let cd = power_on_base_drag(mach, Exhaust { thrust, pressure: p }, a_ref, a_ref, a_j, 0.0);
        assert!(cd < 0.0, "{cd}");
        // no exhaust area, no jet effect
        assert_eq!(power_on_base_drag(mach, Exhaust { thrust, pressure: p }, a_ref, a_ref, 0.0, 0.0), 0.0);
    }

    #[test]
    fn table_one_is_interpolated_linearly_and_held_at_its_ends() {
        let (c1, c2) = coefficients(1.0, 0.5);
        assert!((c1 - 0.19).abs() < 1e-12 && (c2 - 1.24).abs() < 1e-12);
        let (c1, c2) = coefficients(2.0, 2.0);
        assert!((c1 + 0.30).abs() < 1e-12 && (c2 - 1.90).abs() < 1e-12);
        // halfway between Mach 2 and 2.5 at C_T 20
        let (c1, _) = coefficients(20.0, 2.25);
        assert!((c1 - 0.5 * (-0.20 - 0.23)).abs() < 1e-12);
        // C_T above 70 is the 70 column; Mach above 4 the 4 row
        assert_eq!(coefficients(500.0, 9.0), coefficients(70.0, 4.0));
    }
}
