//! Self-tests: the comparison code on the fixture's own numbers (no wedge runner, no GPU).

use super::*;

/// A "wedge" that returns the 2D numbers of the fixture (and, optionally, scales them): every data gate must pass with scale 1 and fail
/// with a scale outside its band.
pub struct Echo {
    scale: f64,
}

impl WedgeRunner for Echo {
    fn facade_case(&self, c: &FacadeCase) -> Result<Numbers, String> {
        let (r, k) = (&c.reference, self.scale);
        Ok(Numbers {
            cd_total: r.cd_total * k,
            cd_nose: r.cd_nose * k,
            cd_aft: r.cd_aft.iter().map(|x| x * k).collect(),
            cd_friction: r.cd_friction.map(|x| x * k),
            cd_base: r.cd_base.map(|x| x * k),
            cp_base: r.cp_base,
            y_plus_max: r.y_plus_max,
            iterations: r.iterations,
            stop_reason: r.stop_reason.clone(),
        })
    }

    fn cone(&self, mach: f64, theta_deg: f64, ni: usize, nj: usize) -> Result<ConeNumbers, String> {
        let c = cases_of_kind("cone")
            .into_iter()
            .find(|c| num(&c["inputs"]["mach"]) == mach && num(&c["inputs"]["theta_deg"]) == theta_deg && c["inputs"]["ni"] == ni && c["inputs"]["nj"] == nj)
            .ok_or("no such cone in the fixture")?;
        Ok(ConeNumbers { cp: num(&c["numbers"]["cp_avg"]) * self.scale, beta_deg: num(&c["numbers"]["beta_deg"]) })
    }

    fn ogive_forebody_cd(&self, mach: f64, level: u32) -> Result<f64, String> {
        let c = cases_of_kind("ogive")
            .into_iter()
            .find(|c| num(&c["inputs"]["mach"]) == mach && c["inputs"]["level"] == level)
            .ok_or("no such ogive in the fixture")?;
        Ok(num(&c["numbers"]["cd_forebody"]) * self.scale)
    }

    fn plate(&self, case: &PlateCase) -> Result<Vec<(f64, f64, Option<f64>)>, String> {
        Ok(case.stations.iter().map(|st| (st.x, st.cf * self.scale, st.y_plus)).collect())
    }

    fn case2d(&self, case: &Case2d) -> Result<Value, String> {
        Ok(case.numbers.clone())
    }
}

pub fn run_all_data_gates(r: &dyn WedgeRunner) -> Report {
    let mut rep = Report::default();
    gate_w1(r, &mut rep);
    gate_w4(r, &mut rep);
    gate_plates(r, &mut rep, &["G1", "G2", "G2r"]);
    gate_v3(r, &mut rep);
    gate_v4(r, &mut rep, &["table-rans", "table-euler", "arcas"]);
    rep
}

#[test]
pub fn the_fixture_is_complete() {
    let ids: Vec<String> = fixture()["cases"].as_array().unwrap().iter().map(|c| s(&c["id"])).collect();
    let count = |prefix: &str| ids.iter().filter(|i| i.starts_with(prefix)).count();
    assert_eq!(count("g3-"), 2, "{ids:?}");
    assert_eq!(count("table-rans-"), 10);
    assert_eq!(count("table-euler-"), 10);
    assert_eq!(count("euler-base-"), 12);
    assert_eq!(count("arcas-off-"), 10);
    assert_eq!(count("tp2005-"), 11);
    assert_eq!(count("plate-"), 3);
    assert_eq!(count("cone-"), 4);
    assert_eq!(count("ogive-"), 2);
    assert_eq!(count("w4-"), 3);
    for c in fixture()["cases"].as_array().unwrap() {
        assert!(c.get("error").is_none(), "{} failed in the generator", c["id"]);
        assert!(c["wall_s"].as_f64().is_some_and(|w| w > 0.0), "{} has no wall time", c["id"]);
    }
    for c in facade_cases("G-V3").iter().chain(&facade_cases("G-V4")) {
        assert!(c.reference.cd_total.is_finite() && c.reference.cd_total > 0.0, "{}: cd_total {}", c.id, c.reference.cd_total);
    }
}

/// The fixture's own numbers through the comparison code: every data-driven gate passes.
#[test]
pub fn gate_self_test_fixture_numbers_pass() {
    let rep = run_all_data_gates(&Echo { scale: 1.0 });
    let tags = |id: &str| rep.lines.iter().filter(|l| l.starts_with(&format!("GATE {id} "))).count();
    for id in ["G-W1", "G-W4", "G-V1", "G-V2", "G-V3", "G-V4"] {
        assert!(tags(id) > 0, "gate {id} produced no line");
    }
    assert!(rep.lines.iter().all(|l| l.ends_with(" PASS")), "failed lines: {:?}", rep.lines.iter().filter(|l| l.ends_with(" FAIL")).collect::<Vec<_>>());
    println!("{} gate lines, all PASS", rep.lines.len());
}

/// 5 % off the 2D numbers is outside every band of the data gates (G-V2 plates compare with the correlation, so only their lines may pass).
#[test]
pub fn gate_self_test_five_percent_off_fails() {
    let rep = run_all_data_gates(&Echo { scale: 1.05 });
    for id in ["G-W1", "G-V3", "G-V4"] {
        let lines: Vec<&String> = rep.lines.iter().filter(|l| l.starts_with(&format!("GATE {id} "))).collect();
        assert!(!lines.is_empty(), "gate {id} produced no line");
        assert!(lines.iter().any(|l| l.ends_with(" FAIL")), "gate {id} passed 5 % off the reference");
    }
    assert!(rep.failed > 0);
}

/// A runner that is not implemented fails every gate line instead of passing.
#[test]
pub fn a_gate_without_a_runner_method_fails() {
    struct Nothing;
    impl WedgeRunner for Nothing {}
    let rep = run_all_data_gates(&Nothing);
    // the checks the harness does not carry print INFO naming their covering test; every other line fails
    assert!(rep.failed > 0 && rep.lines.iter().all(|l| l.contains(" FAIL") || l.starts_with("INFO")), "{:?}", rep.lines);
    let mut rep = Report::default();
    gate_v5(&Nothing, &mut rep);
    gate_p1(&Nothing, &mut rep);
    gate_jets(&Nothing, &mut rep);
    assert_eq!(rep.failed, rep.lines.iter().filter(|l| !l.starts_with("INFO")).count());
}

/// The band arithmetic and the G-V5 / G-P1 limits, on values on both sides of each limit (they need no fixture numbers).
#[test]
pub fn bands_and_limits() {
    let b = Band::Rel { rel: 0.02, abs: 0.002 };
    assert!(b.pass(1.019, 1.0) && !b.pass(1.021, 1.0));
    assert!(b.pass(0.0015, 0.0) && !b.pass(0.0025, 0.0), "absolute floor near zero");
    assert!(!b.pass(f64::NAN, 1.0) && !b.pass(1.0, f64::NAN));
    assert!(Band::Max.pass(300.0, 300.0) && !Band::Max.pass(300.1, 300.0));
    assert!(Band::Below.pass(4095.0, 4096.0) && !Band::Below.pass(4096.0, 4096.0));

    let mut rep = Report::default();
    check_p1(&mut rep, TablePerf { table_wall_s: 299.0, peak_device_mib: 3500.0, wedge_table_wall_s: 59.0 }, 26.0);
    assert_eq!(rep.failed, 0);
    check_p1(&mut rep, TablePerf { table_wall_s: 301.0, peak_device_mib: 4200.0, wedge_table_wall_s: 61.0 }, 26.0);
    assert_eq!(rep.failed, 3);

    let mut rep = Report::default();
    check_v5(&mut rep, "t", Scheme::Implicit, StateDiff { state: 0.9e-4, k: 0.9e-3, omega: 0.9e-3 });
    check_v5(&mut rep, "t", Scheme::Explicit, StateDiff { state: 0.9e-3, k: 0.9e-2, omega: 0.9e-2 });
    assert_eq!(rep.failed, 0);
    check_v5(&mut rep, "t", Scheme::Implicit, StateDiff { state: 2e-4, k: 2e-3, omega: 2e-3 });
    assert_eq!(rep.failed, 3, "implicit limits are tighter than the explicit ones");
}
