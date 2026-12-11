//! Cross-validation gates (DESIGN3D item 55): the 3D engine on the public wind-tunnel data of rockets other than the Basic Finner, so that the Finner's error pattern (CD0 +3-7 % fully
//! turbulent, subsonic `CN_alpha` +11 %) is not mistaken for the solver's. The articles are in `fin_gates/rockets.rs`, the data in `bowshock_gasdynamics::{arcas_stab, yuska, grm}`.
//!
//! - G-X1 `arcas`: the Arcas short model (NASA TN D-4013 / D-4014): `CN_alpha` (secant 0-4 degrees, per rad) and `x_cp` on the Lift half domain, Mach 0.6 to 2.96.
//! - G-X2 `yuska`: the Lewis 1/5-scale sounding-rocket second stage (NASA TN D-3182, thick swept wedge fins): `CN_alpha` and `x_cp`, Mach 1.79-3.47, models A (roll 0 and 45), B, C.
//! - G-X3 `grm`: the Martin generalized research model B4 + F13 (AEDC-TR-75-125 Test 1, tabulated): `CN_alpha` and `x_cp`, Mach 0.8-1.3.
//! - G-X4 `arcas_long`, G-X5 `yuska_drag`, G-X6 `grm_drag`: the axial force without the base on the four-fin sector of the Coarse tier (`BOWSHOCK_FIN_TIER=coarse`, the product's table path).
//!
//! Backend, tier and Mach list as `fin_lift_gates` (`BOWSHOCK_WEDGE_BACKEND=gpu`, `BOWSHOCK_FIN_TIER=lift` for G-X1..3 and `coarse` for G-X4..6, `BOWSHOCK_GATE_MACHS=a,b`).
//! All `#[ignore]`d: `cargo test --release -p bowshock-cfd --test rocket_gates -- --ignored --nocapture <name>`.

#[path = "fin_gates/common.rs"]
mod common;
#[path = "fin_gates/rockets.rs"]
mod rockets;

use bowshock_cfd::engine::grid3::FinPhase;
use bowshock_gasdynamics::{arcas, arcas_stab, grm, yuska};
use common::{is_gate, machs, par_map, tier_kind, Band, Lines, Session, Solved, TierKind};
use rockets::{arcas_rocket, grm_rocket, yuska_rocket, Rocket};

fn yuska_re_per_ft(mach: f64) -> f64 {
    yuska::TEST_CONDITIONS.iter().find(|c| (c.0 - mach).abs() < 1e-9).unwrap_or_else(|| panic!("no Table II row for Mach {mach}")).3
}

fn arcas_for(mach: f64, long: bool) -> Rocket {
    let extra = if long { arcas_stab::LONG_TUBE_LENGTH - arcas::TUBE_LENGTH } else { 0.0 };
    if mach < 1.3 {
        arcas_rocket(extra, arcas::TRANSONIC_RE_PER_M, arcas::TRANSONIC_T0_K)
    } else {
        arcas_rocket(extra, arcas::SUPERSONIC_RE_PER_M, arcas::SUPERSONIC_T0_K)
    }
}

/// One comparison: a `GATE` line when `gated` and viscous (`KNOWN` when `known`: a documented discrepancy, the band is not widened), an `INFO` line saying whether the value is within
/// the band when it is viscous but not a gate (the data's documented offsets, the transonic readings), the inviscid `INFO` line of `Lines::check` otherwise.
#[allow(clippy::too_many_arguments)]
fn compare(lines: &mut Lines, gated: bool, viscous: bool, known: bool, id: &str, case: &str, measured: f64, reference: f64, band: Band) {
    let why = "DESIGN3D-X-item-55";
    if gated && viscous {
        if known {
            lines.check_known(true, id, case, measured, reference, band, why);
        } else {
            lines.check(true, id, case, measured, reference, band);
        }
    } else if viscous {
        let verdict = if band.pass(measured, reference) { "within" } else { "outside" };
        lines.info(id, case, &format!("{measured:.6} {reference:.6} {} (not gated: {verdict})", band.label()));
    } else {
        lines.check(false, id, case, measured, reference, band);
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Stability on the Lift half domain

/// One reference point of a stability gate: Mach, `CN_alpha` (per rad, reference area of the data) and `x_cp` (calibers from the nose tip); NaN when the data has none.
type StabPoint = (f64, f64, f64);

/// How a data set took its slope: the secant from zero incidence to one angle, or the least-squares line (free intercept) through the incidences `nodes` in degrees. The articles are
/// symmetric, so the solver's `f(-a) = -f(a)` and `f(0) = 0`: only the positive incidences are run.
#[derive(Clone, Copy)]
enum Slope {
    Secant(f64),
    Fit(&'static [f64]),
}

impl Slope {
    /// The slope per degree of the odd function whose values at the run incidences `alphas` are `at(i)`.
    fn per_degree(self, alphas: &[f64], at: &dyn Fn(usize) -> f64) -> f64 {
        let value = |a: f64| -> f64 {
            if a == 0.0 {
                return 0.0;
            }
            let i = alphas.iter().position(|&x| x == a.abs()).unwrap_or_else(|| panic!("incidence {a} is not run"));
            a.signum() * at(i)
        };
        match self {
            Slope::Secant(a) => value(a) / a,
            Slope::Fit(nodes) => {
                let n = nodes.len() as f64;
                let (ma, mf) = (nodes.iter().sum::<f64>() / n, nodes.iter().map(|&a| value(a)).sum::<f64>() / n);
                nodes.iter().map(|&a| (a - ma) * (value(a) - mf)).sum::<f64>() / nodes.iter().map(|&a| (a - ma) * (a - ma)).sum::<f64>()
            }
        }
    }
}

/// What one gate compares: the rocket of each Mach number, the fin roll phase, the incidences run (warm-started in this order), how the data took its `CN_alpha` and its `x_cp`
/// (`x_cp` of a fit is the ratio of the moment slope to the force slope, the incremental centre of pressure; of a secant `CM / CN` at that angle), and the bands.
struct StabGate<'a> {
    id: &'static str,
    tag: &'static str,
    make: &'a (dyn Fn(f64) -> Rocket + Sync),
    points: Vec<StabPoint>,
    phase: FinPhase,
    alphas: &'static [f64],
    cn: Slope,
    xcp: Slope,
    mach_max: f64,
    cn_band: Band,
    xcp_abs: f64,
    /// INFO only (a documented offset of the data, not a solver gate).
    info: bool,
    /// Mach numbers whose `CN_alpha` / `x_cp` lines are documented discrepancies (`FAIL KNOWN DESIGN3D-X-item-55`, the band is not widened).
    known_cn: &'static [f64],
    known_xcp: &'static [f64],
    /// Every incidence from the free stream instead of warm-started from the previous one: the Arcas short model at Mach 0.6 has two steady states at 4 degrees (CN 1.004 from a cold start,
    /// 0.849 after 2 degrees; DESIGN3D item 67), and the data's angles are independent runs.
    cold: bool,
}

fn run_stability(g: &StabGate) -> Lines {
    let keep = machs(&g.points.iter().map(|p| p.0).collect::<Vec<_>>());
    let items: Vec<StabPoint> = g.points.iter().copied().filter(|p| keep.contains(&p.0)).collect();
    let runs = par_map(&items, |p| -> Result<(Vec<Solved>, f64, bool), String> {
        let r = (g.make)(p.0);
        let cases: Vec<_> = g.alphas.iter().map(|&a| r.half(p.0, g.mach_max, a, g.phase, tier_kind())).collect();
        let mut s = Session::new(&cases[0])?;
        let mut out = Vec::new();
        for (k, c) in cases.iter().enumerate() {
            out.push(s.run(c, k > 0 && !g.cold)?);
        }
        Ok((out, r.area_factor(), is_gate(tier_kind(), &cases[0])))
    });
    let mut lines = Lines::default();
    for (p, run) in items.iter().zip(runs) {
        let case = format!("{}-M{:.3}", g.tag, p.0);
        match run {
            Ok((sol, q, viscous)) => {
                let gate = !g.info;
                let cn_at = |i: usize| q * sol[i].lift.cn;
                let m_at = |i: usize| sol[i].lift.cn * sol[i].lift.x_cp;
                let rad = 180.0 / std::f64::consts::PI;
                let cna = g.cn.per_degree(g.alphas, &cn_at) * rad;
                // the secant `CM / CN` at an angle is the run's own `x_cp`; a fit is the moment slope over the force slope (the area factor cancels)
                let xcp = match g.xcp {
                    Slope::Secant(a) => sol[g.alphas.iter().position(|&x| x == a).expect("the secant incidence is run")].lift.x_cp,
                    fit => fit.per_degree(g.alphas, &m_at) / fit.per_degree(g.alphas, &|i| sol[i].lift.cn),
                };
                if p.1.is_finite() {
                    compare(&mut lines, gate, viscous, g.known_cn.contains(&p.0), g.id, &format!("{case}:cn_alpha"), cna, p.1, g.cn_band);
                }
                if p.2.is_finite() {
                    compare(&mut lines, gate, viscous, g.known_xcp.contains(&p.0), g.id, &format!("{case}:x_cp"), xcp, p.2, Band::RelAbs(0.0, g.xcp_abs));
                }
                let all: Vec<String> = g
                    .alphas
                    .iter()
                    .enumerate()
                    .map(|(i, a)| format!("CNa({a}) {:.2} x_cp({a}) {:.3} [{}]", cn_at(i) / a.to_radians(), sol[i].lift.x_cp, sol[i].stop()))
                    .collect();
                lines.info(
                    g.id,
                    &format!("{case}:slopes"),
                    &format!(
                        "{}; CNa {cna:.2} x_cp {xcp:.3}; data CNa {:.2} x_cp {:.3}; error {:+.1} % / {:+.3} cal",
                        all.join(", "),
                        p.1,
                        p.2,
                        100.0 * (cna / p.1 - 1.0),
                        xcp - p.2
                    ),
                );
            }
            Err(e) => {
                println!("GATE {} {case} n/a n/a n/a FAIL ({e})", g.id);
                lines.failed += 1;
            }
        }
    }
    lines
}

fn arcas_points() -> Vec<StabPoint> {
    let mut v: Vec<StabPoint> = arcas_stab::SHORT_TRANSONIC.iter().filter(|r| r.1.is_finite()).map(|r| (r.0, r.1, r.3)).collect();
    v.extend(arcas_stab::SHORT_SUPERSONIC.iter().filter(|r| r.0 <= 3.0).map(|r| (r.0, r.1, r.3)));
    v
}

/// G-X1: the Arcas short model (l/d 18.2, tangent ogive, boattail with the reflex lip modelled as a plain boattail, double-wedge fins as G-F4) `CN_alpha` (secant 0 to 4 degrees, fins
/// on, roll 0, `arcas_stab::SHORT_*`: figure readings, +-0.9 per rad) and `x_cp`, Lift half domain, fins in the pitch plane, free wake behind the base (the 1 in sting of the transonic tests is
/// not modelled). Every incidence runs cold (`StabGate::cold`: the model has two steady states at 4 degrees at Mach 0.6 / 0.8, DESIGN3D item 67). Bands: `CN_alpha` 15 %, `x_cp` 0.35 cal (2 % of the
/// length; the reading uncertainty is 0.09 to 0.27 cal). `FAIL KNOWN` (DESIGN3D item 67): `x_cp` at Mach 0.6-1.2. At Mach 0.6 / 0.8 the solver's CN is strongly non-linear at 0-4 degrees (its
/// `CN(2)` is 0.283 / 0.170 against the data's 0.44 / 0.40, a model weakness of the fin lift at small incidence); at Mach 0.9-1.2 the response is linear and the `x_cp` error (+0.9 / -0.7 / -0.6 cal)
/// is the model's own: the data's steep transonic rise of `x_cp` is not reproduced.
#[test]
#[ignore = "validation: lift tier on the GPU"]
fn gate_x1_arcas_cn_alpha_and_xcp() {
    let make = |m: f64| arcas_for(m, false);
    let g = StabGate {
        id: "G-X1",
        tag: "arcas",
        make: &make,
        points: arcas_points(),
        phase: FinPhase::InPlane,
        alphas: &[2.0, 4.0],
        cn: Slope::Secant(4.0),
        xcp: Slope::Secant(4.0),
        mach_max: 2.96,
        cn_band: Band::Rel(0.15),
        xcp_abs: 0.35,
        info: false,
        known_cn: &[],
        known_xcp: &[0.6, 0.8, 0.9, 1.0, 1.2],
        cold: true,
    };
    run_stability(&g).finish();
}

/// The Yuska points of one table as `StabPoint`s.
fn yuska_points(t: &[(f64, f64, f64, f64)]) -> Vec<StabPoint> {
    t.iter().filter(|r| r.1.is_finite()).map(|r| (r.0, r.1, r.2)).collect()
}

/// G-X2: the Lewis 1/5-scale sounding-rocket second stage (NASA TN D-3182; `yuska::*`), `CN_alpha` at zero normal force (2 degree secant) and `x_cp/d` at Mach 2.00-3.47 of the 10 x 10 ft
/// tunnel: model A roll 0 (fins in the pitch plane) and roll 45 (between), the shortened model B and the trimmed-fin model C. The 8 x 6 ft tunnel's A points (Mach 1.79-2.08) are INFO: the
/// report's own Fig. 4 puts them 10 % above the 10 x 10 ft ones and blames flow angularity or the fin cant. Bands: `CN_alpha` 13 %, `x_cp` 0.25 cal (the report quotes +9 / -7 % and 1.5 % of
/// the body length, 0.16 cal, for its own theory against these data). `FAIL KNOWN` (DESIGN3D item 55): model A's `x_cp` at Mach 3.47 (-0.32 / -0.30 cal; the error grows with Mach
/// from -0.05 cal at Mach 2: the planform substitution of `yuska_rocket`) and model C's `CN_alpha` at Mach 2.38 (+13.0 %, the data point is off its own Mach trend: 10.30 / 9.21 / 9.00).
#[test]
#[ignore = "validation: lift tier on the GPU"]
fn gate_x2_yuska_cn_alpha_and_xcp() {
    let a = |m: f64| yuska_rocket(false, false, yuska_re_per_ft(m));
    let b = |m: f64| yuska_rocket(true, false, yuska_re_per_ft(m));
    let c = |m: f64| yuska_rocket(false, true, yuska_re_per_ft(m));
    let mk = |id, tag, make: &'static (dyn Fn(f64) -> Rocket + Sync), pts, phase, info| StabGate {
        id,
        tag,
        make,
        points: pts,
        phase,
        alphas: &[4.0, 3.0, 2.0, 1.0],
        cn: Slope::Fit(&[-3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0, 4.0]),
        xcp: Slope::Fit(&[-3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0, 4.0]),
        mach_max: 3.47,
        cn_band: Band::Rel(0.13),
        xcp_abs: 0.25,
        info,
        // the fit of the report (-3..4 degrees) reads 0.5 to 1 % above the 2 degree secant: C Mach 2.00 / 2.38 / 3.17 and B Mach 2.38 sit at +13.5 % against the 13 % band (DESIGN3D item 67)
        known_cn: match tag {
            "yuska-C-roll0" => &[2.0, 2.38, 3.17],
            "yuska-B-roll0" => &[2.38],
            _ => &[],
        },
        known_xcp: if tag.starts_with("yuska-A-roll") { &[3.47] } else { &[] },
        cold: false,
    };
    // leaked so the closures live for the gates' `'static` borrow
    let (a, b, c): (&'static (dyn Fn(f64) -> Rocket + Sync), &'static (dyn Fn(f64) -> Rocket + Sync), &'static (dyn Fn(f64) -> Rocket + Sync)) =
        (Box::leak(Box::new(a)), Box::leak(Box::new(b)), Box::leak(Box::new(c)));
    let mut lines = Lines::default();
    for g in [
        mk("G-X2", "yuska-A-roll0", a, yuska_points(&yuska::MODEL_A_ROLL0_10X10), FinPhase::InPlane, false),
        mk("G-X2", "yuska-A-roll45", a, yuska_points(&yuska::MODEL_A_ROLL45_10X10), FinPhase::Between, false),
        mk("G-X2", "yuska-B-roll0", b, yuska_points(&yuska::MODEL_B_ROLL0_10X10), FinPhase::InPlane, false),
        mk("G-X2", "yuska-C-roll0", c, yuska_points(&yuska::MODEL_C_ROLL0_10X10), FinPhase::InPlane, false),
        mk("G-X2", "yuska-A-8x6", a, yuska_points(&yuska::MODEL_A_ROLL0_8X6), FinPhase::InPlane, true),
    ] {
        let l = run_stability(&g);
        lines.failed += l.failed;
        lines.known += l.known;
        lines.gates += l.gates;
        lines.infos += l.infos;
    }
    lines.finish();
}

/// G-X3: the Martin generalized research model B4 + F13 (AEDC-TR-75-125 Test 1, 4T tunnel; `grm::FINS_ON`, tabulated, +-0.3 per rad and +-0.15 cal): `CN_alpha` (secant 0 to 4 degrees) and `x_cp`
/// at Mach 0.80-1.30, Lift half domain, fins in the pitch plane, fully turbulent (the report does not say how transition was fixed), no sting (not dimensioned). `CN_alpha` 13 %, `x_cp` 0.25 cal.
#[test]
#[ignore = "validation: lift tier on the GPU"]
fn gate_x3_grm_cn_alpha_and_xcp() {
    let make = |_m: f64| grm_rocket();
    let points: Vec<StabPoint> = grm::FINS_ON.iter().map(|r| (r.0, r.1, r.2)).collect();
    let g = StabGate {
        id: "G-X3",
        tag: "grm",
        make: &make,
        points,
        phase: FinPhase::InPlane,
        alphas: &[4.0, 2.0],
        cn: Slope::Secant(4.0),
        xcp: Slope::Fit(&[0.0, 2.0, 4.0]),
        mach_max: 1.3,
        cn_band: Band::Rel(0.13),
        xcp_abs: 0.25,
        info: false,
        known_cn: &[0.85, 0.92, 0.94],
        known_xcp: &[],
        cold: false,
    };
    run_stability(&g).finish();
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Axial force on the Coarse sector

/// The axial force without the base of the four-fin sector, `C_A,corr` of the data: pressure and friction of the body and the fins on the data's reference area.
///
/// `sting` is the radius of the support behind the base over the nose diameter (`0`: free wake): the tunnel models of NASA TN D-4013 hang on a 1 in sting behind the 1.47 in base.
fn sector_axial(r: &Rocket, mach: f64, mach_max: f64, fins: bool, sting: f64) -> Result<(Solved, f64, bool), String> {
    let kind = tier_kind();
    let case = if fins { r.sector_on_sting(mach, mach_max, kind, sting) } else { r.finless_on_sting(mach, mach_max, kind, sting) };
    let s = Session::new(&case).and_then(|mut s| s.run(&case, false))?;
    let v = r.area_factor() * (s.parts.total - s.parts.base - s.parts.friction.base);
    Ok((s, v, is_gate(kind, &case)))
}

#[allow(clippy::too_many_arguments)]
fn print_axial(lines: &mut Lines, id: &str, case: &str, (gated, viscous, known): (bool, bool, bool), v: f64, data: f64, band: Band, s: &Solved) {
    lines.info(
        id,
        &format!("{case}:parts"),
        &format!(
            "{v:.4} without base (total {:.4}; body pressure {:+.4}, base {:+.4}, fin pressure {:+.4} (leading-edge faces {:+.4}, trailing-edge faces {:+.4}), friction body {:.4} fins {:.4}; {}); data {data:.4}: {:+.1} %",
            s.parts.total,
            s.body_pressure(),
            s.parts.base,
            s.fin_pressure(),
            s.parts.fin_le,
            s.parts.fin_te,
            s.parts.body_friction(),
            s.fin_friction.unwrap_or(f64::NAN),
            s.stop(),
            100.0 * (v / data - 1.0)
        ),
    );
    compare(lines, gated, viscous, known, id, case, v, data, band);
}

/// Radius of the 1 in sting of the Arcas tunnel models (NASA TN D-4013 p. 4) over the 2.25 in nose diameter.
const ARCAS_STING: f64 = 0.5 / 2.25;

/// G-X4: the Arcas **long** model (l/d 23.77: the short model's cylinder 12.55 in longer, NASA TN D-4013 Fig. 12) `C_A,corr` fins on and off, zero incidence, on the test's 1 in sting
/// ([`ARCAS_STING`]), Mach 0.6 / 0.8 gated (fins on 15 %, fins off 12 % or 0.03, the increment 30 % or 0.03) and Mach 0.7-1.2 INFO (reading uncertainty 0.02 at Mach 0.9-1.0), as G-F4 for the
/// short model. The fins-off lines read +10.2 / +9.0 % with the sting and the boattail end-cell refinement (DESIGN3D item 65; free wake: +16.8 / +16.0 %, item 62, which found the friction right,
/// within 2 % of a flat-plate estimate, and the grid, the transition band and the reference area not the cause; item 65: the free-wake excess is grid-converged), all six lines PASS.
#[test]
#[ignore = "validation: Coarse sector on the GPU"]
fn gate_x4_arcas_long_axial_force() {
    let rows: Vec<(f64, f64, f64)> = arcas_stab::LONG_TRANSONIC.iter().map(|r| (r.0, r.2, r.3)).collect();
    let keep = machs(&rows.iter().map(|r| r.0).collect::<Vec<_>>());
    let rows: Vec<_> = rows.into_iter().filter(|r| keep.contains(&r.0)).collect();
    let runs = par_map(&rows, |&(m, _, _)| {
        let r = arcas_for(m, true);
        (sector_axial(&r, m, 1.2, false, ARCAS_STING), sector_axial(&r, m, 1.2, true, ARCAS_STING))
    });
    let mut lines = Lines::default();
    for (&(m, off, on), (a, b)) in rows.iter().zip(runs) {
        match (a, b) {
            (Ok((so, vo, go)), Ok((sn, vn, gn))) => {
                let (gated, viscous) = ([0.6, 0.8].contains(&m), go && gn);
                // fins off at Mach 0.6 / 0.8: +10.2 / +9.0 % on the sting (+16 % on a free wake, DESIGN3D items 62, 65), inside the band: no longer KNOWN
                print_axial(&mut lines, "G-X4", &format!("arcas-long-M{m:.2}:ca_fins_off"), (gated, viscous, false), vo, off, Band::RelAbs(0.12, 0.03), &so);
                print_axial(&mut lines, "G-X4", &format!("arcas-long-M{m:.2}:ca_fins_on"), (gated, viscous, false), vn, on, Band::Rel(0.15), &sn);
                compare(&mut lines, gated, viscous, false, "G-X4", &format!("arcas-long-M{m:.2}:increment"), vn - vo, on - off, Band::RelAbs(0.30, 0.03));
            }
            (a, b) => {
                println!("GATE G-X4 arcas-long-M{m:.2} n/a n/a n/a FAIL ({:?} / {:?})", a.err(), b.err());
                lines.failed += 1;
            }
        }
    }
    lines.finish();
}

/// G-X5: the Lewis sounding-rocket stage's axial force at zero incidence without the base (`yuska` Fig. 5, "adjusted to free-stream static pressure at the base"), the four-fin sector of the
/// Coarse tier, models A, B and C at the 10 x 10 ft Mach numbers (the 8 x 6 ft ones of model A INFO, and three of the four do not converge: DESIGN3D item 55): 12 %, every line
/// `FAIL KNOWN` (+19 to +34 %; [INFERENCE] causes, not separated by a run): the fin is the planform the mesher takes in place of the drawing's (area as drawn, leading-edge sweep 28 instead of 45 degrees), and the report's base
/// correction does not say whether it covers the fins' trailing-edge faces (0.9 of the body area, flush with the base): the `ca0-without-fin-te` lines take them out too.
#[test]
#[ignore = "validation: Coarse sector on the GPU"]
fn gate_x5_yuska_axial_force() {
    let mut rows: Vec<(&str, bool, bool, f64, f64, bool)> = Vec::new(); // (model, shortened, trimmed, mach, ca0, gated)
    let mut add = |name: &'static str, short: bool, trim: bool, t: &[(f64, f64, f64, f64)], gated: bool| {
        for r in t.iter().filter(|r| r.3.is_finite()) {
            rows.push((name, short, trim, r.0, r.3, gated));
        }
    };
    add("A", false, false, &yuska::MODEL_A_ROLL0_10X10, true);
    add("B", true, false, &yuska::MODEL_B_ROLL0_10X10, true);
    add("C", false, true, &yuska::MODEL_C_ROLL0_10X10, true);
    add("A-8x6", false, false, &yuska::MODEL_A_ROLL0_8X6, false);
    let keep = machs(&rows.iter().map(|r| r.3).collect::<Vec<_>>());
    rows.retain(|r| keep.contains(&r.3));
    let runs = par_map(&rows, |&(_, short, trim, m, _, _)| sector_axial(&yuska_rocket(short, trim, yuska_re_per_ft(m)), m, 3.47, true, 0.0));
    let mut lines = Lines::default();
    for (&(name, _, _, m, ca, gated), r) in rows.iter().zip(runs) {
        match r {
            Ok((s, v, viscous)) => {
                // all KNOWN: a fin planform the mesher takes in place of the drawing's, and the report's base correction does not say whether it covers the fins' trailing-edge faces
                // (the `without-fin-te` line takes them out too)
                print_axial(&mut lines, "G-X5", &format!("yuska-{name}-M{m:.2}:ca0"), (gated, viscous, true), v, ca, Band::Rel(0.12), &s);
                let v_te = v - 1.0 * s.parts.fin_te;
                compare(&mut lines, false, viscous, false, "G-X5", &format!("yuska-{name}-M{m:.2}:ca0-without-fin-te"), v_te, ca, Band::Rel(0.12));
            }
            Err(e) => {
                println!("GATE G-X5 yuska-{name}-M{m:.2} n/a n/a n/a FAIL ({e})");
                lines.failed += 1;
            }
        }
    }
    lines.finish();
}

/// G-X6: the generalized research model B4 + F13's forebody axial force at zero incidence (`grm::FINS_ON` `CAF`: the total with the base pressure force removed; `CA - CAB`), the sector of
/// the Coarse tier, Mach 0.80-1.30. 12 % (the report's `dCA` is 0.014, the repeats of the transonic points scatter by 0.02-0.05): Mach 0.92 / 0.94 INFO (scatter), Mach 0.80 / 0.85
/// `FAIL KNOWN` (+13.6 / +20.4 %; [INFERENCE] the friction of a fully turbulent solve against a tunnel run whose transition the report does not give, DESIGN3D item 55).
#[test]
#[ignore = "validation: Coarse sector on the GPU"]
fn gate_x6_grm_axial_force() {
    let rows: Vec<(f64, f64)> = grm::FINS_ON.iter().map(|r| (r.0, r.3)).collect();
    let keep = machs(&rows.iter().map(|r| r.0).collect::<Vec<_>>());
    let rows: Vec<_> = rows.into_iter().filter(|r| keep.contains(&r.0)).collect();
    let runs = par_map(&rows, |&(m, _)| sector_axial(&grm_rocket(), m, 1.3, true, 0.0));
    let mut lines = Lines::default();
    for (&(m, caf), r) in rows.iter().zip(runs) {
        match r {
            Ok((s, v, viscous)) => {
                // Mach 0.80 / 0.85: the subsonic friction (fully turbulent against a tunnel run of unknown transition) is KNOWN; 0.92 / 0.94 INFO (repeat scatter of the data 0.02-0.05)
                let (gated, known) = (!(0.92..=0.94).contains(&m), m < 0.9);
                print_axial(&mut lines, "G-X6", &format!("grm-M{m:.2}:caf"), (gated, viscous, known), v, caf, Band::Rel(0.12), &s)
            }
            Err(e) => {
                println!("GATE G-X6 grm-M{m:.2} n/a n/a n/a FAIL ({e})");
                lines.failed += 1;
            }
        }
    }
    lines.finish();
}

/// The mesher takes every test article: the sector of the Coarse tier builds (one cell count line each).
#[test]
fn the_rocket_grids_build() {
    for (name, r) in [
        ("arcas-short", arcas_for(0.8, false)),
        ("arcas-long", arcas_for(0.8, true)),
        ("yuska-A", yuska_rocket(false, false, 2.4e6)),
        ("yuska-B", yuska_rocket(true, false, 2.4e6)),
        ("yuska-C", yuska_rocket(false, true, 2.4e6)),
        ("grm", grm_rocket()),
    ] {
        let case = r.sector(2.0, 3.5, TierKind::Coarse);
        let s = case.build_solver().unwrap_or_else(|e| panic!("{name}: {e}"));
        println!("GRID {name}: {} x {} x {} cells", s.grid.ni, s.grid.nj, s.grid.nk);
        let half = r.half(2.0, 3.5, 2.0, FinPhase::InPlane, TierKind::Lift);
        let s = half.build_solver().unwrap_or_else(|e| panic!("{name} half domain: {e}"));
        println!("GRID {name} half domain: {} x {} x {} cells", s.grid.ni, s.grid.nj, s.grid.nk);
    }
}
