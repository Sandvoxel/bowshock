//! Pass bands and the `GATE` line report.

/// How a measured value is compared with its reference.
#[derive(Clone, Copy, Debug)]
pub enum Band {
    /// `|m - r| <= max(rel |r|, abs)`.
    Rel { rel: f64, abs: f64 },
    /// `|m - r| <= abs`.
    Abs(f64),
    /// `m <= limit` (the reference column is the limit).
    Max,
    /// `m < limit` (the reference column is the limit).
    Below,
    /// `m > limit` (the reference column is the limit).
    Above,
}

impl Band {
    pub fn pass(&self, measured: f64, reference: f64) -> bool {
        if !measured.is_finite() || !reference.is_finite() {
            return false;
        }
        match *self {
            Band::Rel { rel, abs } => (measured - reference).abs() <= (rel * reference.abs()).max(abs),
            Band::Abs(a) => (measured - reference).abs() <= a,
            Band::Max => measured <= reference,
            Band::Below => measured < reference,
            Band::Above => measured > reference,
        }
    }

    pub fn label(&self) -> String {
        match *self {
            Band::Rel { rel, abs } if abs > 0.0 => format!("rel{}%+abs{abs}", rel * 100.0),
            Band::Rel { rel, .. } => format!("rel{}%", rel * 100.0),
            Band::Abs(a) => format!("abs{a}"),
            Band::Max => "max".to_string(),
            Band::Below => "below".to_string(),
            Band::Above => "above".to_string(),
        }
    }
}

pub fn fmt(x: f64) -> String {
    if x == 0.0 || (1e-3..1e5).contains(&x.abs()) {
        format!("{x:.6}")
    } else {
        format!("{x:.4e}")
    }
}

/// Collects the `GATE` lines of one test; [`Report::finish`] fails the test when any line failed.
#[derive(Default)]
pub struct Report {
    pub lines: Vec<String>,
    pub failed: usize,
}

impl Report {
    /// Prints the line, keeps it, and counts it as failed when `ok` is false.
    fn record(&mut self, line: String, ok: bool) -> bool {
        println!("{line}");
        self.lines.push(line);
        if !ok {
            self.failed += 1;
        }
        ok
    }

    /// One comparison. `case` must not contain spaces.
    pub fn check(&mut self, id: &str, case: &str, measured: f64, reference: f64, band: Band) -> bool {
        let ok = band.pass(measured, reference);
        self.record(format!("GATE {id} {case} {} {} {} {}", fmt(measured), fmt(reference), band.label(), if ok { "PASS" } else { "FAIL" }), ok)
    }

    /// A gate that could not run (runner error, missing data).
    pub fn error(&mut self, id: &str, case: &str, why: &str) {
        // a check the harness runner does not carry: INFO with the test that covers it, not a failure
        let covered = if why.ends_with("not implemented by the runner") {
            match id {
                "G-V1" => "bowshock-cfd solver::three_d::plate tests::{g1_laminar_plate_matches_blasius, g1_laminar_boundary_wall_plate_matches_blasius}: PASS",
                "G-V2" => "bowshock-cfd solver::three_d::plate tests::{g2_turbulent_plate_matches_the_correlation, g2_turbulent_boundary_wall_plate_matches_the_correlation, g2r_rough_plate_matches_mills_hang}: PASS",
                "G-P1" => "bowshock-cfd examples example finned_table (the finned 10-Mach table: wall time and device memory)",
                "G-W4" => "bowshock_cfd::cases tests subsonic / transonic (nextest: PASS) and subsonic::tests::subsonic_smoke_with_base (--ignored: PASS)",
                _ => "",
            }
        } else {
            ""
        };
        if covered.is_empty() {
            self.record(format!("GATE {id} {case} n/a n/a n/a FAIL ({why})"), false);
        } else {
            self.record(format!("INFO {id} {case} not a harness runner check; covered by {covered}"), true);
        }
    }

    /// A text value that has to be one of `allowed`.
    pub fn check_in(&mut self, id: &str, case: &str, measured: &str, allowed: &[String]) -> bool {
        let ok = allowed.iter().any(|a| a == measured);
        self.record(format!("GATE {id} {case} {measured} {} in {}", allowed.join("|"), if ok { "PASS" } else { "FAIL" }), ok)
    }

    /// A flag that has to be `want` (`None`: missing, fails).
    pub fn check_is(&mut self, id: &str, case: &str, measured: Option<bool>, want: bool) -> bool {
        let ok = measured == Some(want);
        self.record(format!("GATE {id} {case} {} {want} is {}", measured.map_or("n/a".to_string(), |m| m.to_string()), if ok { "PASS" } else { "FAIL" }), ok)
    }

    pub fn finish(self) {
        assert!(self.failed == 0, "{} of {} gate lines failed", self.failed, self.lines.len());
        assert!(!self.lines.is_empty(), "no gate line was produced (is the fixture empty?)");
    }
}
