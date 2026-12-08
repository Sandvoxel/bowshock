//! Supersonic nose pressure drag against published data: the exact Taylor-Maccoll cone (Sims, NASA SP-3004), the free-flight and
//! wind-tunnel nose drags of NASA TR R-100 (Stoney) and the measured pressure distributions on tangent ogives of NACA Report
//! 1328 (Syvertson and Dennis). The data are committed in `tests/data/` with their sources and reading uncertainties; run with
//! `-- --nocapture` for the comparison tables.

use bowshock_sim::{Aero, BodyKind, BodySegment, Labels, NoseShape, Vehicle};

const SIMS_TABLE_9: &str = include_str!("data/sims_sp3004_table9.csv");
const STONEY_FIG_12: &str = include_str!("data/stoney_r100_fig12.csv");
const SD_FIG_6: &str = include_str!("data/syvertson_dennis_fig6.csv");

/// Minimum free-stream Mach number for a completely supersonic conical flow field (surface Mach number 1), NASA SP-3004 Table 1:
/// `(half angle deg, Mach)`.
const SIMS_TABLE_1: &[(f64, f64)] = &[
    (2.5, 1.0121844),
    (5.0, 1.0383341),
    (7.5, 1.0735583),
    (10.0, 1.1159051),
    (12.5, 1.1643198),
    (15.0, 1.2182190),
    (17.5, 1.2773745),
    (20.0, 1.3419094),
    (22.5, 1.4123337),
    (25.0, 1.4895952),
    (27.5, 1.5751393),
    (30.0, 1.6710795),
];

/// Data rows of a CSV with `#` comments and one header line.
fn rows(csv: &str) -> Vec<Vec<&str>> {
    csv.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).skip(1).map(|l| l.split(',').collect()).collect()
}

fn nose(shape: NoseShape, fineness: f64) -> Vehicle {
    let r = 0.03;
    Vehicle {
        reference_diameter: 2.0 * r,
        body: vec![BodySegment {
            station: 0.0,
            length: 2.0 * r * fineness,
            fore_radius: 0.0,
            aft_radius: r,
            kind: BodyKind::Nose(shape),
            tip_radius: 0.0,
            roughness: 0.0,
            aft_bore_radius: 0.0,
        }],
        tube_fins: vec![],
        fin_sets: vec![],
        protuberances: vec![],
        stages: vec![],
        labels: Labels::default(),
    }
}

/// Nose pressure drag coefficient on the base area at Mach `m`.
fn pressure(v: &Vehicle, m: f64) -> f64 {
    Aero::new(v).drag(m, m * 340.0 / 1.46e-5, None).pressure
}

/// The Mach numbers at which the nose table is built from the theory (`aero::tables::THEORY_MACH`): the table is exact there.
const GRID: &[f64] = &[1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 4.5, 5.0, 6.0, 7.0, 8.0, 10.0];

/// The nose pressure drag of a cone-only vehicle is the Taylor-Maccoll surface pressure coefficient (a cone's pressure drag on
/// its base area is its surface Cp). Sims' printed values sit 2e-5 (Mach 1.5) to 5e-6 (Mach 4) above a converged integral of the
/// same equation (0.2 % of Cp at 2.5 degrees, 0.02 % at 10 degrees), so the tolerance is 3e-5 + 2e-4 Cp.
#[test]
fn cone_pressure_drag_is_the_taylor_maccoll_surface_pressure() {
    let (mut n, mut worst) = (0, 0.0f64);
    let mut failures = Vec::new();
    for r in rows(SIMS_TABLE_9) {
        let (m, deg, cp): (f64, f64, f64) = (r[0].parse().unwrap(), r[1].parse().unwrap(), r[2].parse().unwrap());
        let m_min = SIMS_TABLE_1.iter().find(|p| p.0 == deg).unwrap().1;
        if !GRID.contains(&m) || m < m_min {
            continue;
        }
        // a cone of half angle `deg` has fineness 1/(2 tan(deg))
        let v = nose(NoseShape::Conical, 0.5 / deg.to_radians().tan());
        let got = pressure(&v, m);
        worst = worst.max((got - cp).abs() / (3e-5 + 2e-4 * cp));
        if (got - cp).abs() >= 3e-5 + 2e-4 * cp {
            failures.push(format!("Mach {m}, cone {deg} deg: Aero {got:.5} vs Sims {cp:.5} ({:+.1} %)", 100.0 * (got - cp) / cp));
        }
        n += 1;
    }
    println!("cone Cp: {n} cells of NASA SP-3004 Table 9, worst deviation {worst:.2} of the tolerance, {} outside it", failures.len());
    println!("{}", failures.join("\n"));
    assert!(n > 80 && failures.is_empty());
}

/// Stoney's nose pressure drags, fineness ratio 3. Tolerances (`0.004 + 10 %` above Mach 1.2): the free-flight values are the measured total drag less friction,
/// base and afterbody-and-fin drag (the report: CD and M accurate to 0.01), the figure is read to 0.004; above Mach 1.2 the
/// tolerance is 0.004 + 10 % of the value (the second-order method itself is within about 8 % of the second-order theory and the
/// wind tunnel at fineness 3), in the drag rise (Mach 0.9 to 1.2, where the curves move by 0.1 in CD per 0.1 in Mach and the
/// Mach reading is uncertain by 0.01) 0.02 + 15 %. The shapes of the sim map onto the report's as: cone, K = 1 parabola
/// for the tangent ogive (tip angles 18.4 and 18.9 degrees), K = 1/2 parabola, von Karman, ellipsoid.
#[test]
fn nose_pressure_drag_follows_stoney_tr_r100() {
    let shapes = [
        ("cone", NoseShape::Conical),
        ("parabola_k1", NoseShape::TangentOgive),
        ("parabola_k05", NoseShape::Parabolic),
        ("von_karman", NoseShape::VonKarman),
        ("ellipsoid", NoseShape::Elliptical),
    ];
    let mut report = Vec::new();
    let mut failures = 0;
    for (name, shape) in shapes {
        let v = nose(shape, 3.0);
        for r in rows(STONEY_FIG_12).into_iter().filter(|r| r[0] == name) {
            let (kind, m, cd): (&str, f64, f64) = (r[2], r[3].parse().unwrap(), r[4].parse().unwrap());
            let got = pressure(&v, m);
            let tol = if m >= 1.2 {
                0.004 + 0.10 * cd
            } else if m >= 0.9 {
                0.02 + 0.15 * cd
            } else {
                0.02
            };
            let bad = (got - cd).abs() > tol;
            report.push(format!("{name:13} {kind:11} M {m:5.2}  data {cd:.4}  Aero {got:.4}  ({:+.4}){}", got - cd, if bad { "  OUTSIDE" } else { "" }));
            failures += usize::from(bad);
        }
    }
    println!("{}", report.join("\n"));
    assert_eq!(failures, 0);
}

/// The pressure drag of a tangent ogive integrated from the surface pressures measured on it (NACA Report 1328 Fig. 6,
/// five pressure taps per model, Cp linear between them, `integral of Cp d(r^2/R^2)` with the circular-arc profile) against the
/// nose drag of the sim. The integral from five taps is good to about 3 %, the laminar low-Reynolds-number tunnel tests carry a viscous
/// pressure rise that the inviscid method does not (tolerance 0.004 + 5 %); Mach 4.24 and 5.05 lie between the Mach numbers at which
/// the table is built (linear interpolation).
#[test]
fn tangent_ogive_drag_matches_the_pressure_integral_of_the_ames_tests() {
    let data = rows(SD_FIG_6);
    let mut report = Vec::new();
    let mut failures = 0;
    for (f, m) in [(5.0, 3.00), (5.0, 4.24), (5.0, 5.05), (3.0, 3.00), (3.0, 4.24), (3.0, 5.05)] {
        let pts: Vec<(f64, f64)> = data
            .iter()
            .filter(|r| r[0].parse::<f64>().unwrap() == f && r[1].parse::<f64>().unwrap() == m)
            .map(|r| (r[2].parse().unwrap(), r[3].parse().unwrap()))
            .collect();
        let (r_b, l) = (0.5, f);
        let rho = (r_b * r_b + l * l) / (2.0 * r_b);
        let t = |u: f64| ((((rho * rho - (l - u * l).powi(2)).sqrt() + r_b - rho) / r_b).powi(2)).max(0.0);
        let cp = |u: f64| {
            let i = pts.partition_point(|p| p.0 < u).clamp(1, pts.len() - 1);
            let (a, b) = (pts[i - 1], pts[i]);
            a.1 + (b.1 - a.1) * (u - a.0) / (b.0 - a.0)
        };
        let n = 4000;
        let measured: f64 = (0..n)
            .map(|i| {
                0.5 * (cp(f64::from(i) / f64::from(n)) + cp(f64::from(i + 1) / f64::from(n)))
                    * (t(f64::from(i + 1) / f64::from(n)) - t(f64::from(i) / f64::from(n)))
            })
            .sum();
        let got = pressure(&nose(NoseShape::TangentOgive, f), m);
        let bad = (got - measured).abs() >= 0.004 + 0.05 * measured;
        report.push(format!(
            "tangent ogive f {f} Mach {m}: pressure integral {measured:.4}, Aero {got:.4} ({:+.4}){}",
            got - measured,
            if bad { "  OUTSIDE" } else { "" }
        ));
        failures += usize::from(bad);
    }
    println!("{}", report.join("\n"));
    assert_eq!(failures, 0);
}

/// A nose table is built in `Aero::new` (and memoised per nose); a cold build, which integrates a few hundred cone flows, must
/// stay at a few milliseconds.
#[test]
fn building_the_nose_tables_is_fast() {
    let mut worst = 0.0f64;
    for shape in [NoseShape::Conical, NoseShape::TangentOgive, NoseShape::VonKarman, NoseShape::Parabolic] {
        // a fineness no other test uses, so the table is not in the memo
        let v = nose(shape, 3.317 + 0.1 * f64::from(shape as u8));
        let t = std::time::Instant::now();
        let _ = Aero::new(&v);
        let ms = t.elapsed().as_secs_f64() * 1e3;
        println!("cold Aero::new of a {shape:?} nose: {ms:.2} ms");
        worst = worst.max(ms);
    }
    assert!(worst < 50.0, "{worst} ms");
}
