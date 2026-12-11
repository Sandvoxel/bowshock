//! Empirical base drag of a blunt base in free flight.

/// Base drag of a blunt base in free flight on the base area: `0.12 + 0.13 M^2` for M < 1, `0.25 / M` for M >= 1
/// (Niskanen, M.Sc. thesis, Helsinki Univ. of Technology, 2009, eq. 3.94, after Fleeman).
pub fn base_drag_coefficient(mach: f64) -> f64 {
    if mach < 1.0 {
        0.12 + 0.13 * mach * mach
    } else {
        0.25 / mach
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn correlation_values() {
        for (m, cd) in [(0.0, 0.12), (0.5, 0.1525), (1.0, 0.25), (2.0, 0.125)] {
            assert!((base_drag_coefficient(m) - cd).abs() < 1e-15, "M = {m}: {}", base_drag_coefficient(m));
        }
    }

    #[test]
    fn correlation_is_continuous_at_mach_one() {
        assert!((base_drag_coefficient(1.0 - 1e-12) - base_drag_coefficient(1.0)).abs() < 1e-11);
    }
}
