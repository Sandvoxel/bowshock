//! Axis arithmetic: "nice" tick generation (1-2-5 steps) and number formatting shared by the plot canvases.

/// The 1-2-5 step closest to `span / target`, so about `target` ticks fit in `span`.
/// Heckbert, "Nice Numbers for Graph Labels", Graphics Gems I (1990).
pub fn nice_step(span: f64, target: usize) -> f64 {
    if !(span.is_finite() && span > 0.0) {
        return 1.0;
    }
    let raw = span / target.max(1) as f64;
    let mag = 10f64.powf(raw.log10().floor());
    let norm = raw / mag;
    let mantissa = if norm < 1.5 {
        1.0
    } else if norm < 3.5 {
        2.0
    } else if norm < 7.5 {
        5.0
    } else {
        10.0
    };
    mantissa * mag
}

/// The multiples of a [`nice_step`] that lie within `[lo, hi]`, aiming at roughly `target` ticks.
pub fn nice_ticks(lo: f64, hi: f64, target: usize) -> Vec<f64> {
    if !(lo.is_finite() && hi.is_finite()) || hi <= lo {
        return Vec::new();
    }
    let step = nice_step(hi - lo, target);
    let eps = step * 1e-9;
    let first = (lo / step - 1e-9).ceil() as i64;
    let last = (hi / step + 1e-9).floor() as i64;
    (first..=last).map(|k| k as f64 * step).filter(|v| *v >= lo - eps && *v <= hi + eps).map(|v| if v.abs() < eps { 0.0 } else { v }).collect()
}

/// The most ticks, up to `n`, whose labels stay apart on an axis `height` px tall (the end labels are nudged inwards).
pub fn even_count(n: usize, height: f32) -> usize {
    const PX_PER_INTERVAL: f32 = 19.0;
    n.min(((height / PX_PER_INTERVAL) as usize).saturating_sub(1)).max(2)
}

/// The tightest range containing `[lo, hi]` whose ends are multiples of a nice step (1, 2, 2.5 or 5 times a power of ten) with
/// at most `n + 1` intervals. A larger step wins a tie; a range that crosses 0 has a tick on 0.
pub fn even_range(lo: f64, hi: f64, n: usize) -> (f64, f64) {
    if !(lo.is_finite() && hi.is_finite()) || hi <= lo || n < 2 {
        return (lo, hi);
    }
    let max_intervals = (n + 1) as f64;
    let k0 = ((hi - lo) / max_intervals).log10().floor() as i32 - 1;
    let mut best: Option<(f64, f64, f64)> = None; // (span, step, a * step)
    for k in k0..k0 + 6 {
        for m in [1.0, 2.0, 2.5, 5.0] {
            let step = m * 10f64.powi(k);
            let a = (lo / step + 1e-9).floor();
            let b = (hi / step - 1e-9).ceil();
            // At least three intervals, so a ruled scale never collapses to two ticks.
            let b = b.max(a + 3.0);
            if b - a > max_intervals {
                continue;
            }
            let span = (b - a) * step;
            if best.is_none_or(|(s, st, _)| span < s - 1e-12 * s.abs() || (span <= s + 1e-12 * s.abs() && step > st)) {
                best = Some((span, step, a * step));
            }
        }
    }
    best.map_or((lo, hi), |(span, _, start)| (start, start + span))
}

/// Evenly spaced ticks from `lo` to `hi` inclusive and the decimals that print them exactly. For a range from [`even_range`]
/// the step is its nice step; any other range is divided into `n` ticks.
pub fn even_ticks(lo: f64, hi: f64, n: usize) -> (Vec<f64>, usize) {
    if !(lo.is_finite() && hi.is_finite()) || hi <= lo || n < 2 {
        return (Vec::new(), 0);
    }
    let span = hi - lo;
    let k0 = (span / (n + 1) as f64).log10().floor() as i32 - 1;
    let nice = (k0..k0 + 6)
        .flat_map(|k| [5.0, 2.5, 2.0, 1.0].map(|m| m * 10f64.powi(k)))
        .filter(|step| {
            let iv = span / step;
            (iv - iv.round()).abs() < 1e-6 && (3.0..=(n + 1) as f64).contains(&iv.round()) && ((lo / step) - (lo / step).round()).abs() < 1e-6
        })
        .fold(None, |best: Option<f64>, s| Some(best.map_or(s, |b| b.max(s))));
    let (count, step) = match nice {
        Some(step) => ((span / step).round() as usize + 1, step),
        None => (n, span / (n - 1) as f64),
    };
    let exact = |d: &i32| (step * 10f64.powi(*d) - (step * 10f64.powi(*d)).round()).abs() < 1e-6;
    let decimals = (0..=6).find(exact).unwrap_or(6) as usize;
    let tick = |i: usize| {
        let v = if i == count - 1 { hi } else { lo + step * i as f64 };
        if v.abs() < step * 1e-9 {
            0.0
        } else {
            v
        }
    };
    ((0..count).map(tick).collect(), decimals)
}

/// Decimal places needed to print multiples of `step` exactly (0 for 1, 10, 100; 1 for 0.5, 0.2; 2 for 0.05).
pub fn decimals_for(step: f64) -> usize {
    if !(step.is_finite() && step > 0.0) {
        return 0;
    }
    (-step.log10().floor()).max(0.0) as usize
}

/// `v` with `decimals` places, never `-0`.
pub fn fmt_fixed(v: f64, decimals: usize) -> String {
    let s = format!("{v:.decimals$}");
    if s.starts_with('-') && s[1..].chars().all(|c| c == '0' || c == '.') {
        s[1..].to_string()
    } else {
        s
    }
}

/// Places for printing the ends of a range `span` wide: whole numbers for wide ranges, 2 for ordinary ones, more when
/// zoomed far in (`0 – 24`, `2.10 – 4.80`, `3.000 – 3.040`).
pub fn range_decimals(span: f64) -> usize {
    if !(span.is_finite() && span > 0.0) || span >= 10.0 {
        0
    } else if span >= 0.1 {
        2
    } else {
        (-span.log10().floor()) as usize + 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_are_one_two_five() {
        assert_eq!(nice_step(100.0, 5), 20.0);
        assert_eq!(nice_step(10.0, 5), 2.0);
        assert_eq!(nice_step(3.0, 6), 0.5);
        assert_eq!(nice_step(0.9, 4), 0.2);
        assert_eq!(nice_step(0.0, 4), 1.0);
        assert_eq!(nice_step(f64::NAN, 4), 1.0);
    }

    #[test]
    fn ticks_lie_inside_the_range_on_multiples_of_the_step() {
        let t = nice_ticks(0.0, 96.0, 6);
        assert_eq!(t, vec![0.0, 20.0, 40.0, 60.0, 80.0]);
        let t = nice_ticks(-34.0, 140.0, 5);
        assert_eq!(t, vec![-20.0, 0.0, 20.0, 40.0, 60.0, 80.0, 100.0, 120.0, 140.0]);
        let t = nice_ticks(0.8, 3.2, 5);
        assert_eq!(t, vec![1.0, 1.5, 2.0, 2.5, 3.0]);
        for t in nice_ticks(0.137, 0.482, 4) {
            assert!((0.137..=0.482).contains(&t));
        }
    }

    #[test]
    fn ticks_have_no_negative_zero_or_drift() {
        let t = nice_ticks(-0.3, 0.3, 6);
        assert!(t.iter().all(|v| !(*v == 0.0 && v.is_sign_negative())));
        assert!(t.contains(&0.0));
        // Multiples are computed as k * step, so a long run does not accumulate error.
        let t = nice_ticks(0.0, 1.0, 100);
        assert_eq!(t.len(), 101);
        assert!((t[30] - 0.3).abs() < 1e-12);
    }

    #[test]
    fn degenerate_ranges_have_no_ticks() {
        assert!(nice_ticks(1.0, 1.0, 5).is_empty());
        assert!(nice_ticks(2.0, 1.0, 5).is_empty());
        assert!(nice_ticks(f64::NAN, 1.0, 5).is_empty());
    }

    #[test]
    fn decimals_follow_the_step() {
        assert_eq!(decimals_for(100.0), 0);
        assert_eq!(decimals_for(1.0), 0);
        assert_eq!(decimals_for(0.5), 1);
        assert_eq!(decimals_for(0.2), 1);
        assert_eq!(decimals_for(0.05), 2);
        assert_eq!(decimals_for(0.0), 0);
    }

    #[test]
    fn formatting() {
        assert_eq!(fmt_fixed(-0.0001, 2), "0.00");
        assert_eq!(fmt_fixed(-1.5, 1), "-1.5");
        assert_eq!(range_decimals(96.0), 0);
        assert_eq!(range_decimals(2.7), 2);
        assert_eq!(range_decimals(0.04), 4);
    }
}

#[cfg(test)]
mod even_tests {
    use super::*;

    fn check(lo: f64, hi: f64) -> (Vec<f64>, usize) {
        let (a, b) = even_range(lo, hi, 5);
        assert!(a <= lo + 1e-12 && b >= hi - 1e-12, "[{a}, {b}] must contain [{lo}, {hi}]");
        let (t, d) = even_ticks(a, b, 5);
        assert!((4..=7).contains(&t.len()), "{t:?}");
        let step = t[1] - t[0];
        let mag = 10f64.powf(step.log10().floor());
        let m = step / mag;
        assert!([1.0, 2.0, 2.5, 5.0, 10.0].iter().any(|n| (m - n).abs() < 1e-6), "step {step} is not 1-2-2.5-5");
        if lo < 0.0 && hi > 0.0 {
            assert!(t.contains(&0.0), "{t:?} must include 0");
        }
        (t, d)
    }

    #[test]
    fn ranges_crossing_zero_have_a_zero_tick() {
        let (t, _) = check(-1.5, 2.7);
        assert_eq!(t, vec![-2.0, -1.0, 0.0, 1.0, 2.0, 3.0]);
        check(-0.3, 0.9);
        check(-35.0, 410.0);
    }

    #[test]
    fn the_range_fits_the_data_and_is_not_stretched_to_zero() {
        // The static margin of the example: a curve from -1.36 to 2.54 with thresholds at 1 and 3 gets -2…4, not -2…6.
        assert_eq!(even_range(-1.4, 3.1, 5), (-2.0, 4.0));
        // All-positive data stays away from 0 (no range 0…4 for a curve between 1.9 and 2.5 and thresholds 1 and 3).
        let (lo, hi) = even_range(0.95, 3.1, 5);
        assert!(lo > 0.0 && hi <= 3.5, "{lo}…{hi}");
    }

    #[test]
    fn positive_and_tiny_ranges_get_nice_steps() {
        let (t, d) = check(0.8, 3.2);
        assert_eq!((t, d), (vec![0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5], 1));
        let (t, d) = check(0.0, 0.9);
        assert_eq!((t, d), (vec![0.0, 0.25, 0.5, 0.75, 1.0], 2));
    }
}
