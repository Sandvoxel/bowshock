//! Lift carried over from the nose onto the cylinder behind it (NACA Rep. 1328, Appendix C).

use super::cone::{cone_flow, GAMMA};
use super::shock_expansion::{distribution, mach_from_prandtl_meyer, omega, prandtl_meyer, total_over_static, Profile, MIN_FAN_MACH};

/// Free-stream Mach numbers of the carry-over table.
pub(super) const CARRY_MACH: &[f64] = &[1.05, 1.1, 1.2, 1.3, 1.4, 1.5, 1.75, 2.0, 2.5, 3.0, 3.5, 4.0, 5.0, 6.0, 8.0, 10.0];

/// `0` at `lo`, `1` at `hi`, Perlin's smootherstep between (zero first and second derivative at both ends).
pub(in crate::aero) fn smootherstep(lo: f64, hi: f64, x: f64) -> f64 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * t * (10.0 + t * (6.0 * t - 15.0))
}

/// Normal force the flow over a cone nose induces on the cylinder behind it (NACA Rep. 1328, App. C, eqs. C1-C5): loading `a g2 exp(-g2 s)` per caliber,
/// returned as `(a, g2)`. Cone slope taken Newtonian (`2 cos^2 d_v`); `None` where the cone surface flow is not supersonic or `psi_a <= 0`.
pub(super) fn carry_over(m: f64, fineness: f64) -> Option<(f64, f64)> {
    let d_v = (0.5 / fineness).atan();
    let c = cone_flow(m, d_v)?;
    let (p_v, m_v) = (c.p_ratio, c.surface_mach);
    if m_v < MIN_FAN_MACH {
        return None;
    }
    let m_sa = mach_from_prandtl_meyer(prandtl_meyer(m_v) + d_v, m_v)?;
    let p_sa = p_v * total_over_static(m_v) / total_over_static(m_sa);
    if p_sa >= 0.999 || p_sa <= 0.0 {
        return None;
    }
    let psi = GAMMA * p_sa * m_sa * m_sa / (2.0 * (1.0 - p_sa) * (m_sa * m_sa - 1.0)) * omega(m_v) / omega(m_sa);
    let g2 = 2.0 * psi * d_v.sin();
    let dcn = cone_cna(d_v);
    let (mu_v, mu_sa) = ((1.0 / m_v).asin(), (1.0 / m_sa).asin());
    // G1 exp(-G2 f_n) with the exponents combined (each is large for a slender nose)
    let a = 2.0 / (psi * d_v.cos()) * (p_sa / p_v) * (2.0 * mu_v).sin() / (2.0 * mu_sa).sin() * dcn * (psi * d_v.cos() - g2 * fineness).exp();
    (a.is_finite() && g2.is_finite() && g2 > 0.0).then_some((a, g2))
}

/// `(dCN/dalpha)|tc` of a cone of half angle `d` (the report's Fig. 4, from Ferri and Kopal's yawing-cone solutions: 2 at a vanishing angle, 1.6 at 24
/// degrees) taken as the Newtonian `2 cos^2(d)` less 0.08, 0.05 to 0.1 above the figure at Mach 3 (a few per cent of the carry-over).
pub(in crate::aero) fn cone_cna(d: f64) -> f64 {
    2.0 * d.cos().powi(2) - 0.08
}

/// `(M, a, g2)` of the carry-over behind a nose over the Mach range where it exists: closed form for a cone ([`carry_over`]), tangent-element loading for curved profiles ([`distribution`], eq. 19).
/// Held at its first value below the lowest Mach where the elements apply; empty if it never exists.
pub(in crate::aero) fn carry_over_table(profile: Profile, fineness: f64) -> Vec<(f64, f64, f64)> {
    use std::collections::HashMap;
    use std::sync::{LazyLock, Mutex, PoisonError};
    type Key = (u8, u64, u64);
    static MEMO: LazyLock<Mutex<HashMap<Key, Vec<(f64, f64, f64)>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
    let key: Key = match profile {
        Profile::Cone => (0, 0, fineness.to_bits()),
        Profile::TangentOgive => (1, 0, fineness.to_bits()),
        Profile::VonKarman => (2, 0, fineness.to_bits()),
        Profile::Parabolic(k) => (3, k.to_bits(), fineness.to_bits()),
    };
    if let Some(t) = MEMO.lock().unwrap_or_else(PoisonError::into_inner).get(&key) {
        return t.clone();
    }
    let cone = || CARRY_MACH.iter().filter_map(|&m| carry_over(m, fineness).map(|(a, g)| (m, a, g))).collect::<Vec<_>>();
    let t = if profile == Profile::Cone {
        cone()
    } else {
        let chain: Vec<_> = CARRY_MACH.iter().filter_map(|&m| distribution(profile, fineness, m).and_then(|d| d.carry).map(|(a, g)| (m, a, g))).collect();
        if chain.is_empty() {
            cone()
        } else {
            chain
        }
    };
    let mut guard = MEMO.lock().unwrap_or_else(PoisonError::into_inner);
    if guard.len() >= 256 {
        guard.clear();
    }
    guard.insert(key, t.clone());
    t
}
