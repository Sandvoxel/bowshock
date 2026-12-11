//! The gate functions: bands, comparisons and the `GATE` lines of each gate.

use super::*;

/// G-W1: Mach numbers of the Euler base cases.
pub const W1_MACHS: [f64; 4] = [0.5, 0.9, 1.3, 2.0];
/// G-W1: relative band and the absolute floor near zero.
pub const W1_BAND: Band = Band::Rel { rel: 0.02, abs: 0.002 };
/// G-W4 cone: Cp against Taylor-Maccoll, the 2 % target of the cone table in the README.
pub const W4_CONE_CP: Band = Band::Rel { rel: 0.02, abs: 0.0 };
/// G-W4 cone: shock angle, degrees. Chosen: the README gives no band, the 2D solver is within 0.13 deg of Taylor-Maccoll on every grid.
pub const W4_CONE_BETA_DEG: Band = Band::Abs(0.2);
/// G-W4 ogive: the forebody CD against the 2D CFD value (the README compares the CFD with the experiment and states no band; chosen 2 %).
pub const W4_OGIVE: Band = Band::Rel { rel: 0.02, abs: 0.0 };
/// G-V1 / G-V2 / G-V3 / G-V4 bands.
pub const V1_CF: Band = Band::Rel { rel: 0.03, abs: 0.0 };
pub const V2_CF: Band = Band::Rel { rel: 0.05, abs: 0.0 };
pub const V2_ROUGH_CF: Band = Band::Rel { rel: 0.10, abs: 0.0 };
pub const V3_CD: Band = Band::Rel { rel: 0.02, abs: 0.0 };
pub const V3_FRICTION: Band = Band::Rel { rel: 0.03, abs: 0.0 };
pub const V3_BASE: Band = Band::Rel { rel: 0.04, abs: 0.0 };
pub const V3_Y_PLUS_MAX: f64 = 3.0;
pub const V4_CD: Band = Band::Rel { rel: 0.02, abs: 0.0 };
/// Transonic points, where the 2D wake cycles.
pub const V4_CD_TRANSONIC: Band = Band::Rel { rel: 0.03, abs: 0.0 };
/// G-P1 limits.
pub const P1_TABLE_S: f64 = 300.0;
pub const P1_DEVICE_MIB: f64 = 4096.0;
pub const P1_WEDGE_TABLE_S: f64 = 60.0;
/// S9b: TP-2005 base pressure ratio `pb/p_inf = 1 + 0.7 M^2 cp_base` against the 2D value, absolute. Chosen (the 2D gate against the data is 0.15).
pub const J_PB_BAND: Band = Band::Abs(0.02);

pub fn v4_band(mach: f64) -> Band {
    if (0.9..=1.1).contains(&mach) {
        V4_CD_TRANSONIC
    } else {
        V4_CD
    }
}

/// Compares the pressure/friction/base parts of one wedge run with the 2D case in `rep` (G-W1 style: total, nose, each aft segment, base).
pub fn compare_parts(rep: &mut Report, id: &str, c: &FacadeCase, m: &Numbers, band: Band) {
    let r = &c.reference;
    rep.check(id, &format!("{}:cd_total", c.id), m.cd_total, r.cd_total, band);
    rep.check(id, &format!("{}:cd_nose", c.id), m.cd_nose, r.cd_nose, band);
    if m.cd_aft.len() == r.cd_aft.len() {
        for (k, (a, b)) in m.cd_aft.iter().zip(&r.cd_aft).enumerate() {
            rep.check(id, &format!("{}:cd_aft{k}", c.id), *a, *b, band);
        }
    } else {
        rep.error(id, &c.id, &format!("aft segments: wedge {} vs 2D {}", m.cd_aft.len(), r.cd_aft.len()));
    }
    match (m.cd_base, r.cd_base) {
        (Some(a), Some(b)) => {
            rep.check(id, &format!("{}:cd_base", c.id), a, b, band);
        }
        (None, Some(_)) => rep.error(id, &c.id, "the wedge returned no base drag"),
        _ => {}
    }
}

/// G-W1: the Euler base cases of the finless bodies against the 2D base grid.
pub fn gate_w1(r: &dyn WedgeRunner, rep: &mut Report) {
    for c in facade_cases("G-W1").into_iter().filter(|c| !c.rans && W1_MACHS.contains(&c.mach)) {
        match r.facade_case(&c) {
            // The inviscid wake of M 0.5 does not settle in 2D either (it hits the iteration cap: the reference is the value at that
            // iteration, not a steady state): reported, not gated.
            Ok(m) if c.reference.stop_reason == "MaxIterations" => {
                println!(
                    "INFO G-W1 {} not gated: the 2D reference stopped on the iteration cap ({} iterations); wedge cd_total {} 2D {}",
                    c.id,
                    c.reference.iterations,
                    fmt(m.cd_total),
                    fmt(c.reference.cd_total)
                );
            }
            // Decision (the director): the transonic point of the table is not gated. The 2D wake cycles at M 0.9; the wedge settles on a steady wake, and the two
            // differ by more than the band in the base and the total: reported with the numbers, not a gate.
            Ok(m) if c.id == "table-euler-M0.90" => {
                println!(
                    "INFO G-W1 {} not gated (transonic wake): wedge cd_total {} base {} 2D cd_total {} base {}",
                    c.id,
                    fmt(m.cd_total),
                    fmt(m.cd_base.unwrap_or(f64::NAN)),
                    fmt(c.reference.cd_total),
                    fmt(c.reference.cd_base.unwrap_or(f64::NAN))
                );
            }
            Ok(m) => compare_parts(rep, "G-W1", &c, &m, W1_BAND),
            Err(e) => rep.error("G-W1", &c.id, &e),
        }
    }
}

/// G-W4: the cone and ogive Euler cases of `bowshock_cfd::cases`.
pub fn gate_w4(r: &dyn WedgeRunner, rep: &mut Report) {
    for c in cases_of_kind("cone") {
        let (id, i) = (s(&c["id"]), &c["inputs"]);
        let (mach, theta, ni, nj) = (num(&i["mach"]), num(&i["theta_deg"]), i["ni"].as_u64().unwrap() as usize, i["nj"].as_u64().unwrap() as usize);
        match r.cone(mach, theta, ni, nj) {
            Ok(m) => {
                rep.check("G-W4", &format!("{id}:cp"), m.cp, num(&c["theory"]["cp"]), W4_CONE_CP);
                rep.check("G-W4", &format!("{id}:beta_deg"), m.beta_deg, num(&c["theory"]["beta_deg"]), W4_CONE_BETA_DEG);
            }
            Err(e) => rep.error("G-W4", &id, &e),
        }
    }
    for c in cases_of_kind("ogive") {
        let (id, i) = (s(&c["id"]), &c["inputs"]);
        match r.ogive_forebody_cd(num(&i["mach"]), i["level"].as_u64().unwrap() as u32) {
            Ok(m) => {
                rep.check("G-W4", &format!("{id}:cd_forebody"), m, num(&c["numbers"]["cd_forebody"]), W4_OGIVE);
            }
            Err(e) => rep.error("G-W4", &id, &e),
        }
    }
    // the transonic and subsonic smoke cases: the asserts of the tests of `bowshock_cfd::cases` (`checks` in the fixture), strict bounds on the numbers
    for c in cases_of_kind("case2d") {
        let case = Case2d { id: s(&c["id"]), inputs: c["inputs"].clone(), numbers: c["numbers"].clone() };
        match r.case2d(&case) {
            Ok(m) => {
                for check in c["checks"].as_array().expect("checks") {
                    let key = s(&check["key"]);
                    let name = format!("{}:{key}", case.id);
                    if let Some(allowed) = check.get("in") {
                        let mut allowed: Vec<String> = allowed.as_array().expect("in").iter().map(s).collect();
                        // Decision (the director): the 3D stop rule is the stationary-CN (axial force) one, so a smoke case that settles ends `CdStationary`, as well as on
                        // the residual drop the 2D case stops on.
                        if key == "stop_reason" && !allowed.iter().any(|a| a == "CdStationary") {
                            allowed.push("CdStationary".to_string());
                        }
                        rep.check_in("G-W4", &name, m[key.as_str()].as_str().unwrap_or(""), &allowed);
                    } else if let Some(want) = check.get("is") {
                        rep.check_is("G-W4", &name, m[key.as_str()].as_bool(), want.as_bool().expect("is"));
                    } else {
                        let value = m[key.as_str()].as_f64().unwrap_or(f64::NAN);
                        if let Some(lo) = check["gt"].as_f64() {
                            rep.check("G-W4", &format!("{name}>"), value, lo, Band::Above);
                        }
                        if let Some(hi) = check["lt"].as_f64() {
                            rep.check("G-W4", &format!("{name}<"), value, hi, Band::Below);
                        }
                    }
                }
            }
            Err(e) => rep.error("G-W4", &case.id, &e),
        }
    }
}

/// G-V1 and G-V2: the plates against their correlations; the 2D value is printed on the same line by the report of the test.
pub fn gate_plates(r: &dyn WedgeRunner, rep: &mut Report, only: &[&str]) {
    for c in plate_cases().into_iter().filter(|c| only.contains(&c.name.as_str())) {
        let (id, band) = match c.name.as_str() {
            "G1" => ("G-V1", V1_CF),
            "G2r" => ("G-V2", V2_ROUGH_CF),
            _ => ("G-V2", V2_CF),
        };
        match r.plate(&c) {
            Ok(m) if m.len() == c.stations.len() => {
                for (st, (x, cf, y_plus)) in c.stations.iter().zip(m) {
                    let case = format!("{}:x{x:.3}", c.id);
                    if !st.gated {
                        println!("INFO {id} {case} not gated: wedge cf {} 2D cf {} correlation {}", fmt(cf), fmt(st.cf), fmt(st.reference));
                        continue;
                    }
                    println!("INFO {id} {case} 2D cf {} (correlation {})", fmt(st.cf), fmt(st.reference));
                    rep.check(id, &format!("{case}:cf"), cf, st.reference, band);
                    if let (Some(y), Some(_)) = (y_plus, st.y_plus) {
                        if c.name == "G2" {
                            rep.check(id, &format!("{case}:y_plus"), y, 2.0, Band::Below);
                        }
                    }
                }
            }
            Ok(m) => rep.error(id, &c.id, &format!("{} stations returned, {} expected", m.len(), c.stations.len())),
            Err(e) => rep.error(id, &c.id, &e),
        }
    }
}

/// G-V3: the G3 body.
pub fn gate_v3(r: &dyn WedgeRunner, rep: &mut Report) {
    for c in facade_cases("G-V3") {
        match r.facade_case(&c) {
            Ok(m) => {
                let x = &c.reference;
                rep.check("G-V3", &format!("{}:cd_total", c.id), m.cd_total, x.cd_total, V3_CD);
                match (m.cd_friction, x.cd_friction) {
                    (Some(a), Some(b)) => {
                        rep.check("G-V3", &format!("{}:cd_friction", c.id), a, b, V3_FRICTION);
                    }
                    _ => rep.error("G-V3", &c.id, "no friction drag"),
                }
                match (m.cd_base, x.cd_base) {
                    (Some(a), Some(b)) => {
                        rep.check("G-V3", &format!("{}:cd_base", c.id), a, b, V3_BASE);
                    }
                    _ => rep.error("G-V3", &c.id, "no base drag"),
                }
                match m.y_plus_max {
                    Some(y) => {
                        rep.check("G-V3", &format!("{}:y_plus_max", c.id), y, V3_Y_PLUS_MAX, Band::Below);
                    }
                    None => rep.error("G-V3", &c.id, "no y+"),
                }
                println!("INFO G-V3 {} iterations wedge {} 2D {}; stop wedge {} 2D {}", c.id, m.iterations, x.iterations, m.stop_reason, x.stop_reason);
            }
            Err(e) => rep.error("G-V3", &c.id, &e),
        }
    }
}

/// G-V4: the cases of the fixture tagged `G-V4` in `groups`, total CD, with the parts printed (not gated).
pub fn gate_v4(r: &dyn WedgeRunner, rep: &mut Report, groups: &[&str]) {
    for c in facade_cases("G-V4").into_iter().filter(|c| groups.contains(&c.group.as_str())) {
        match r.facade_case(&c) {
            // An inviscid wake that cycles is not compared sample against sample: the 2D reference of such a case hit its iteration cap (its value is the phase it stopped
            // in), and the wedge stops on the mean-stationary rule (a window mean, reported as INFO by the runner). Reported, not gated, as in G-W1.
            Ok(m) if !c.rans && (c.reference.stop_reason == "MaxIterations" || m.stop_reason.contains("mean stationary")) => {
                println!(
                    "INFO G-V4 {} not gated: an inviscid wake that cycles (2D stop {}, {} iterations; wedge stop {}, {} iterations); wedge cd_total {} 2D {}",
                    c.id,
                    c.reference.stop_reason,
                    c.reference.iterations,
                    m.stop_reason,
                    m.iterations,
                    fmt(m.cd_total),
                    fmt(c.reference.cd_total)
                );
            }
            Ok(m) => {
                rep.check("G-V4", &format!("{}:cd_total", c.id), m.cd_total, c.reference.cd_total, v4_band(c.mach));
                println!(
                    "INFO G-V4 {} parts wedge friction {:?} nose {} aft {:?} base {:?} | 2D friction {:?} nose {} aft {:?} base {:?} | iterations wedge {} 2D {}",
                    c.id,
                    m.cd_friction,
                    fmt(m.cd_nose),
                    m.cd_aft,
                    m.cd_base,
                    c.reference.cd_friction,
                    fmt(c.reference.cd_nose),
                    c.reference.cd_aft,
                    c.reference.cd_base,
                    m.iterations,
                    c.reference.iterations
                );
            }
            Err(e) => rep.error("G-V4", &c.id, &e),
        }
    }
}

/// S9b: the TP-2005 jet cases, base pressure ratio.
pub fn gate_jets(r: &dyn WedgeRunner, rep: &mut Report) {
    for c in facade_cases("G-V4").into_iter().filter(|c| c.group == "tp2005") {
        match r.facade_case(&c) {
            Ok(m) => {
                let ratio = |cp: Option<f64>| cp.map(|cp| 1.0 + 0.7 * c.mach * c.mach * cp).unwrap_or(f64::NAN);
                rep.check("G-J", &format!("{}:pb_over_pinf", c.id), ratio(m.cp_base), ratio(c.reference.cp_base), J_PB_BAND);
            }
            Err(e) => rep.error("G-J", &c.id, &e),
        }
    }
}

/// G-V5 band for one combination: `(state, k and omega)`.
pub fn v5_limits(scheme: Scheme) -> (f64, f64) {
    match scheme {
        Scheme::Explicit => (1e-3, 1e-2),
        Scheme::Implicit => (1e-4, 1e-3),
    }
}

pub fn check_v5(rep: &mut Report, case: &str, scheme: Scheme, d: StateDiff) {
    let (state, scalar) = v5_limits(scheme);
    rep.check("G-V5", &format!("{case}:state"), d.state, state, Band::Max);
    rep.check("G-V5", &format!("{case}:k"), d.k, scalar, Band::Max);
    rep.check("G-V5", &format!("{case}:omega"), d.omega, scalar, Band::Max);
}

pub fn gate_v5(r: &dyn WedgeRunner, rep: &mut Report) {
    for domain in [TinyDomain::Wedge, TinyDomain::Sector] {
        for precision in [Prec::F32, Prec::Df32] {
            for scheme in [Scheme::Explicit, Scheme::Implicit] {
                let case = format!("{domain:?}-{precision:?}-{scheme:?}").to_lowercase();
                match r.gpu_vs_cpu(domain, precision, scheme) {
                    Ok(d) => check_v5(rep, &case, scheme, d),
                    Err(e) => rep.error("G-V5", &case, &e),
                }
            }
        }
    }
}

pub fn check_p1(rep: &mut Report, p: TablePerf, baseline_2d_table_s: f64) {
    println!("INFO G-P1 2D RANS table baseline (ref2d.json, 10 points, df32): {} s", fmt(baseline_2d_table_s));
    rep.check("G-P1", "finned-table-wall-s", p.table_wall_s, P1_TABLE_S, Band::Max);
    rep.check("G-P1", "finned-table-device-mib", p.peak_device_mib, P1_DEVICE_MIB, Band::Below);
    rep.check("G-P1", "wedge-table-wall-s", p.wedge_table_wall_s, P1_WEDGE_TABLE_S, Band::Max);
}

/// Sum of the wall times of the 2D RANS table of the fixture.
pub fn baseline_table_s() -> f64 {
    facade_cases("G-V4").iter().filter(|c| c.group == "table-rans").map(|c| c.wall_s).sum()
}

pub fn gate_p1(r: &dyn WedgeRunner, rep: &mut Report) {
    match r.table_perf() {
        Ok(p) => check_p1(rep, p, baseline_table_s()),
        Err(e) => rep.error("G-P1", "finned-table", &e),
    }
}
