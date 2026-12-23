//! Corrects a predicted apogee with what the same rocket really reached on its recorded flights.
//!
//! For each recorded flight, `l = ln(simulated / measured)`. With `n` of them the bias is `n / (n + 1) * mean(l)`, so one flight
//! counts half, and a corrected apogee is `simulated * exp(-bias)`.

/// A prediction corrected by past flights.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Correction {
    /// How many flights it uses.
    pub flights: usize,
    /// How far the model read from the measurements on average, in percent (positive: high).
    pub model_error_percent: f64,
    /// The factor to multiply a simulated apogee by.
    pub factor: f64,
}

impl Correction {
    /// `simulated` with the correction applied.
    pub fn apply(&self, simulated: f64) -> f64 {
        simulated * self.factor
    }
}

/// The correction from `(simulated, measured)` apogees (m) of recorded flights; pairs that are not finite and positive are ignored,
/// and with none left there is no correction.
pub fn correction(flights: impl IntoIterator<Item = (f64, f64)>) -> Option<Correction> {
    let logs: Vec<f64> = flights
        .into_iter()
        .filter(|(sim, meas)| sim.is_finite() && meas.is_finite() && *sim > 0.0 && *meas > 0.0)
        .map(|(sim, meas)| (sim / meas).ln())
        .collect();
    let n = logs.len();
    if n == 0 {
        return None;
    }
    let mean = logs.iter().sum::<f64>() / n as f64;
    let bias = n as f64 / (n as f64 + 1.0) * mean;
    Some(Correction { flights: n, model_error_percent: (mean.exp() - 1.0) * 100.0, factor: (-bias).exp() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_flights_give_no_correction() {
        assert_eq!(correction([]), None);
    }

    #[test]
    fn one_flight_counts_half() {
        // The model read 10 % high: half the log error is removed.
        let c = correction([(1100.0, 1000.0)]).unwrap();
        assert_eq!(c.flights, 1);
        assert!((c.model_error_percent - 10.0).abs() < 1e-9);
        assert!((c.apply(1000.0) - 1000.0 / (1.1f64).sqrt()).abs() < 1e-9);
    }

    #[test]
    fn two_flights_count_two_thirds_of_their_mean() {
        let c = correction([(1100.0, 1000.0), (800.0, 1000.0)]).unwrap();
        let mean = (1.1f64.ln() + 0.8f64.ln()) / 2.0;
        assert_eq!(c.flights, 2);
        assert!((c.factor - (-(2.0 / 3.0) * mean).exp()).abs() < 1e-12);
        assert!(c.model_error_percent < 0.0, "on average the model read low");
    }

    #[test]
    fn invalid_values_are_ignored() {
        let c = correction([(f64::NAN, 1000.0), (1000.0, 0.0), (-5.0, 1000.0), (1000.0, f64::INFINITY), (900.0, 1000.0)]).unwrap();
        assert_eq!(c, correction([(900.0, 1000.0)]).unwrap());
        assert_eq!(correction([(f64::NAN, 1.0), (1.0, -1.0)]), None);
    }
}
