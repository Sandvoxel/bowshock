//! Supersonic validation of the `Aero` build-up against the two published reference models whose digitised data are committed in
//! `bowshock-gasdynamics`: the half-scale Arcas sounding rocket (NASA TN D-4014, Babb & Fuller 1967, Langley Unitary Plan tunnel,
//! Mach 1.5-4.63, Re = 9.84e6 per metre, transition strips: fully turbulent) and the Army-Navy Basic Finner (Dupuis & Hathaway,
//! DREV-TM-9703, free flight at sea level, and the DRDC wind-tunnel / free-flight stability points replotted by Yayla 2021).
//! Public API only: the file builds and runs unchanged on every revision of `Aero`.
//!
//! `cargo test -p bowshock-sim --test validation_arcas_anf -- --nocapture` prints one line per data point
//! (`quantity, Mach, data, Bowshock, error %`) and, per quantity, the mean absolute and the worst percentage error.
//!
//! # What is compared with what
//! * **Arcas axial force.** The data (`arcas::SUPERSONIC`, D-4014 Fig. 5 minus the chamber correction of Fig. 4(a)) are `C_A,corr`:
//!   the axial force with the base-ANNULUS pressure force removed, so it includes boattail, fins and fin anchors but not the base
//!   drag. They are therefore compared with Bowshock's `total - base` (never with `total`); the Bowshock base term is printed in
//!   the note column. "Fins off" is the same vehicle without its fin set; the fin increment is `(on) - (off)` of Bowshock against the
//!   `on - off` of the data. The short model's fins-off data carry the (non-flush) fin anchors in the boattail slots, which the model
//!   does not have.
//! * **Arcas `CN_alpha`.** The data are the secant over alpha = 0 to 4 degrees, `(C_N(4 deg) - C_N(0)) / 4 deg`, per radian on the
//!   body cross-section; `C_N(0)` was absorbed into the increment by the digitiser. Bowshock's `stability(mach, re_per_m, alpha).cn_alpha` is
//!   `C_N / alpha` at that alpha with `C_N(0) = 0`, so the secant is `stability(mach, re_per_m, 4 deg).cn_alpha` and the secant centre of
//!   pressure `(C_N(4) x_cp(4) - 0) / C_N(4) = stability(mach, 4 deg).cp`. The report's `x_cp` curve is read at small alpha; the value at
//!   alpha -> 0 (Bowshock without body lift) is printed as INFO rows and not asserted.
//! * **Basic Finner.** `anf::CD0` is the zero-incidence drag (base included, so Bowshock's `total`), zero-cant free-flight single fits,
//!   Mach 1.056-2.97. `CN_alpha` and `x_cp` of `anf::WIND_TUNNEL` / `anf::FREE_FLIGHT` are SLOPES at small incidence, so Bowshock is
//!   evaluated at alpha = 0. Rows with Mach below 1.05 are left out (this is the supersonic harness); the summary gives the full set
//!   (Mach >= 1.05) and the fully supersonic set (Mach >= 1.5). Reynolds number per metre: sea-level standard atmosphere at the
//!   Mach number (`rho a M / mu`), fully turbulent. The range models flew with a cold wall (DREV-TM-9703: the data friction is about
//!   12-14 % above the adiabatic-wall value of the build-up).
//!
//! # Modelling choices (and what is unknown)
//! * **Arcas nose:** the real nose has tabulated ordinates and reaches full radius at 9.375 in; as in `arcas.rs` it is modelled as a
//!   tangent ogive of the 10.6 in station of the shoulder (up to 7 % thicker in radius than the real profile): a known error of the
//!   nose wave drag and normal force that the data cannot separate from the others.
//! * **Arcas boattail and base:** conical boattail 1.81 in long from 2.25 in to the 1.47 in base diameter (D-4014 Fig. 1(a)); the
//!   reflex-lip detail of the base is not modelled; the tunnel's sting and the base flow it disturbs are not modelled (hence the base
//!   is excluded from the comparison). No fin anchors.
//! * **Arcas fins:** four fins, root chord 3.38 in, tip chord 2.165 in, span 2.103 in, 1.215 in tip sweep (30 degree leading edge),
//!   thickness 0.123 in (mean of the 0.150 in root and 0.096 in tip; which end is which is uncertain), leading edge 3.65 in ahead of
//!   the base (fin root on the cylinder and the boattail; the model has the fin stand on the full body radius). The fin SECTION is not
//!   stated in the sources committed here: the double wedge (sharp leading and trailing edge) used by the CFD gates of the repo
//!   (`tests/fin_gates/rockets.rs`) is taken; the sensitivity to the other sections available in `FinCrossSection` is printed.
//! * **Arcas long model:** the cylinder of `arcas_stab::LONG_TUBE_LENGTH`, same fins at the same distance from the base; only its
//!   `x_cp` is tabulated at Mach 1.5 and up.
//! * **Basic Finner:** conical nose of 2.84 cal (10 degree half angle, tip radius 0.004 cal taken as sharp), cylinder to 10 cal, four
//!   rectangular fins (chord 1 cal, exposed span 1 cal, 0.08 cal thick) flush with the base (as `examples/anf_gate.rs`). The real fin
//!   section is sharp at the leading edge and blunt (0.08 cal) at the trailing edge (`anf` docs: Abiza et al., Shelton et al.). No
//!   `FinCrossSection` has both: the double wedge is taken because the leading edge dominates the wave drag, and it LACKS the base
//!   suction of the blunt trailing edge (four fins x 0.08 cal x 1 cal = 0.41 of the reference area `pi/4 cal^2`), a known
//!   underestimate of the drag; `Square` (the `anf_gate` choice) has the trailing edge but also a blunt leading edge with
//!   stagnation drag, which the real fin does not have. The sensitivity to all sections is printed. Fin cant (2 degrees on the
//!   data shots) is roll only and ignored.

use bowshock_gasdynamics::{anf, arcas, arcas_stab};
use bowshock_sim::vehicle::{BodyKind, BodySegment, FinCrossSection, FinPlanform, FinSet, NoseShape, Vehicle};
use bowshock_sim::{Aero, Atmosphere};

const IN: f64 = 0.0254;
/// Fin leading edge to the base plane of both Arcas models, 3.650 in (D-4014 Fig. 1: stations 37.300 in on the 40.950 in model).
const ARCAS_FIN_LE_TO_BASE: f64 = 3.650 * IN;
/// One caliber of the Basic Finner model, 0.03 m (Dupuis's model; `Aero` is scale free apart from the Reynolds number).
const ANF_CAL: f64 = 0.03;
/// The angle of attack of the Arcas `CN_alpha` secant.
const SECANT_ALPHA: f64 = 4.0 * std::f64::consts::PI / 180.0;

/// The Arcas fin section of the primary comparison (not stated in the committed sources, see the module docs).
const ARCAS_FIN_SECTION: FinCrossSection = FinCrossSection::DoubleWedge;
/// The Basic Finner fin section of the primary comparison (see the module docs).
const ANF_FIN_SECTION: FinCrossSection = FinCrossSection::DoubleWedge;

fn fin_set(count: u32, station: f64, r: f64, root: f64, tip: f64, span: f64, sweep: f64, thickness: f64, section: FinCrossSection) -> FinSet {
    FinSet {
        count,
        station,
        body_radius: r,
        root_chord: root,
        tip_chord: tip,
        span,
        sweep,
        thickness,
        cross_section: section,
        cant: 0.0,
        roughness: 0.0,
        planform: FinPlanform::Trapezoidal,
        angles: Vec::new(),
        parent: 0,
        bodies: 1,
        mid_chord_cos: None,
        root_extent: None,
    }
}

/// The Arcas half-scale model, short (`long = false`, 40.95 in) or long (53.5 in); `fins` is the section of the four fins, `None` the
/// model without fins.
fn arcas_vehicle(long: bool, fins: Option<FinCrossSection>) -> Vehicle {
    let (d, r, r_base) = (arcas::BODY_DIAMETER, 0.5 * arcas::BODY_DIAMETER, 0.5 * arcas::BASE_DIAMETER);
    let (tube, total) = if long { (arcas_stab::LONG_TUBE_LENGTH, arcas_stab::LONG_TOTAL_LENGTH) } else { (arcas::TUBE_LENGTH, arcas::TOTAL_LENGTH) };
    let nose = arcas::NOSE_LENGTH;
    let body = vec![
        BodySegment {
            station: 0.0,
            length: nose,
            fore_radius: 0.0,
            aft_radius: r,
            kind: BodyKind::Nose(NoseShape::TangentOgive),
            tip_radius: 0.0,
            roughness: 0.0,
            aft_bore_radius: 0.0,
        },
        BodySegment { station: nose, length: tube, fore_radius: r, aft_radius: r, kind: BodyKind::Tube, tip_radius: 0.0, roughness: 0.0, aft_bore_radius: 0.0 },
        BodySegment {
            station: nose + tube,
            length: arcas::BOATTAIL_LENGTH,
            fore_radius: r,
            aft_radius: r_base,
            kind: BodyKind::Transition,
            tip_radius: 0.0,
            roughness: 0.0,
            aft_bore_radius: 0.0,
        },
    ];
    let fin_sets = fins
        .map(|section| {
            vec![fin_set(
                4,
                total - ARCAS_FIN_LE_TO_BASE,
                r,
                arcas::FIN_ROOT_CHORD,
                arcas::FIN_TIP_CHORD,
                arcas::FIN_SPAN,
                arcas::FIN_SWEEP,
                arcas::FIN_THICKNESS,
                section,
            )]
        })
        .unwrap_or_default();
    Vehicle { reference_diameter: d, body, tube_fins: vec![], fin_sets, protuberances: vec![], stages: vec![], labels: Default::default() }
}

/// The Army-Navy Basic Finner (geometry of `anf`, as `examples/anf_gate.rs`).
fn anf_vehicle(section: FinCrossSection) -> Vehicle {
    let r = 0.5 * ANF_CAL;
    let nose = anf::NOSE_LENGTH_CAL * ANF_CAL;
    let length = anf::LENGTH_CAL * ANF_CAL;
    let chord = anf::FIN_CHORD_CAL * ANF_CAL;
    Vehicle {
        reference_diameter: ANF_CAL,
        body: vec![
            BodySegment {
                station: 0.0,
                length: nose,
                fore_radius: 0.0,
                aft_radius: r,
                kind: BodyKind::Nose(NoseShape::Conical),
                tip_radius: 0.0,
                roughness: 0.0,
                aft_bore_radius: 0.0,
            },
            BodySegment {
                station: nose,
                length: length - nose,
                fore_radius: r,
                aft_radius: r,
                kind: BodyKind::Tube,
                tip_radius: 0.0,
                roughness: 0.0,
                aft_bore_radius: 0.0,
            },
        ],
        tube_fins: vec![],
        // The root trailing edge is flush with the base.
        fin_sets: vec![fin_set(anf::FIN_COUNT, length - chord, r, chord, chord, anf::FIN_SPAN_CAL * ANF_CAL, 0.0, anf::FIN_THICKNESS_CAL * ANF_CAL, section)],
        protuberances: vec![],
        stages: vec![],
        labels: Default::default(),
    }
}

/// Reynolds number per metre of the Basic Finner in sea-level free flight at `mach`.
fn anf_re_per_m(mach: f64) -> f64 {
    let air = Atmosphere::standard().at_msl(0.0);
    air.density * air.speed_of_sound * mach / air.viscosity
}

/// `C_N/alpha` secant and secant centre of pressure (calibers from the nose) of `a` at `alpha`, with `C_N(0) = 0`.
fn secant(a: &Aero, mach: f64, re_per_m: f64, alpha: f64, d: f64) -> (f64, f64) {
    let s = a.stability(mach, re_per_m, alpha);
    (s.cn_alpha, s.cp / d)
}

/// One compared data point.
struct Row {
    quantity: &'static str,
    mach: f64,
    data: f64,
    model: f64,
    /// The data point's own uncertainty, percent of `data` (0 where the source states none per point).
    unc: f64,
    note: String,
}

impl Row {
    fn new(quantity: &'static str, mach: f64, data: f64, model: f64, note: String) -> Self {
        Self { quantity, mach, data, model, unc: 0.0, note }
    }

    /// The same with the point's own uncertainty, percent of `data`.
    fn with_unc(self, unc: f64) -> Self {
        Self { unc, ..self }
    }

    /// Bowshock against the data, percent.
    fn error(&self) -> f64 {
        100.0 * (self.model / self.data - 1.0)
    }

    /// The part of the error beyond the point's own uncertainty, percent (0 inside it).
    fn excess(&self) -> f64 {
        (self.error().abs() - self.unc).max(0.0)
    }
}

/// Mean absolute percent error, worst percent error **beyond each point's own uncertainty** ([`Row::excess`]), and the mean signed percent error, of the rows of
/// `quantity` with Mach >= `from`.
fn stats(rows: &[Row], quantity: &str, from: f64) -> Option<(usize, f64, f64, f64)> {
    let r: Vec<&Row> = rows.iter().filter(|r| r.quantity == quantity && r.mach >= from).collect();
    if r.is_empty() {
        return None;
    }
    let n = r.len() as f64;
    Some((
        r.len(),
        r.iter().map(|r| r.error().abs()).sum::<f64>() / n,
        r.iter().map(|r| r.excess()).fold(0.0, f64::max),
        r.iter().map(|r| r.error()).sum::<f64>() / n,
    ))
}

/// Mach 1.05 (the lowest supersonic Basic Finner stability point) and the fully supersonic bound of the second summary.
const FROM_ALL: f64 = 1.05;
const FROM_SUPERSONIC: f64 = 1.5;

/// Asserted tolerances, percent: `(quantity, [mean |err| and worst |err| over Mach >= 1.05, the same over Mach >= 1.5])`. Each is the
/// error of the build-up with the published supersonic methods (the `/tmp/validation-after.txt` numbers of the change that introduced
/// them, recorded in `docs/aero-references.md`) plus about 3 percentage points on the mean and 4 on the worst case, so that a
/// regression of the method shows and the scatter does not. The values the data themselves allow:
/// * Arcas `CN_alpha`: +-0.9 per rad (+-1.2 / +-1.3 per rad at Mach >= 2.96), i.e. 7-10 % of 9-14 on the fins-on and 20-40 % of 2.5-4.5 on the fins-off data
///   (the fins-off data are not smooth in Mach: 2.46, 2.87, 3.37, 3.00, 3.64, 4.47). Measured: fins on 11.7 % mean (worst 16.3 %), fins off 11.1 % (29.6 %), plus
///   3 and 4 points, never above the bounds of the build-up before the nose-induced lift (13 / 23 fins on, 23 / 45 fins off);
/// * Arcas `x_cp`: +-0.09 cal (short, +-0.12 cal long): 0.6 % of 14 cal. Measured 3.0 % (worst 4.8 %) short and 5.0 % (7.2 %) long, all too far forward
///   (before the carry-over of NACA Rep. 1307 Charts 4 and 14 replaced the own fit `w` that had been tuned on this table: 2.8 / 4.2 % and 3.6 / 6.4 %, and with the
///   fins-on `CN_alpha` 11.7 % too high, 2.9 % with the carry-over and 5.2 % with Hoerner's boundary-layer displacement lift of the long body, fins off 21 % against 17.5 %; 11.2 % and 36.3 % (worst 56.9 %) with Moore's supersonic boattail loss, which moves the Arcas `x_cp` from 6.1 / 8.2 to 3.0 / 5.0 % and the RM-10 body of NACA RM E50D28 by 0.8 cal but lifts the fins-off body, whose measured slope is not smooth in Mach and 0.5-1.0 per rad below the model at Mach 1.8-4): the fin lift is right and the lift of the body, whose centroid is too far forward, is not;
/// * Arcas `C_A,corr`: +-0.012 (4-6 % of 0.2-0.5), plus the fin anchors, the 7 % thicker nose and the unknown fin section (the sensitivity block
///   below spans -33 % to +23 % of the data on the fin increment with the section alone);
/// * ANF `C_D0`: single-fit shots, probable error printed as 0 %, 2 % between the two Mach 3 shots, about 5 % for the Mach and cold-wall effects (see `anf`),
///   and the double wedge standing in for the real sharp-leading, blunt-trailing section lacks the trailing-edge base (about 0.1 of Cd);
/// * ANF `CN_alpha` (measured wind tunnel 2.3 / 5.3 %, free flight 4.8 / 9.5 %, Mach >= 1.5 1.9 / 2.9 and 4.5 / 9.5) and `x_cp` (wind tunnel 1.7 / 2.8, free flight 2.3 / 7.7;
///   was 3.1 / 7.5 and
///   4.3 / 7.8): +-3 % digitisation of each of `C_N,alpha` and `C_m,alpha` (+-0.1 cal in `x_cp` at 3 cal of lever arm), and the 11 % tunnel-to-tunnel
///   spread in `CN_alpha` / 0.4 cal in `x_cp` at Mach 3 (Dupuis & Berner), 0.05 in `C_N,alpha` shot-to-shot in the transonic band.
const TOLERANCES: &[(&str, [f64; 4])] = &[
    ("ARCAS C_A,corr fins off", [27.0, 33.0, 27.0, 33.0]),
    ("ARCAS C_A,corr fins on", [29.0, 37.0, 29.0, 37.0]),
    ("ARCAS fin increment on-off", [34.0, 49.0, 34.0, 49.0]),
    ("ARCAS CNa fins on", [13.0, 21.0, 13.0, 21.0]),
    ("ARCAS CNa fins off", [40.0, 60.0, 40.0, 60.0]),
    ("ARCAS x_cp short", [7.0, 9.5, 7.0, 9.5]),
    ("ARCAS x_cp long", [9.5, 11.5, 9.5, 11.5]),
    ("ANF CD0", [21.0, 27.0, 24.0, 27.0]),
    ("ANF CNa wind tunnel", [6.0, 11.0, 5.0, 7.0]),
    ("ANF CNa free flight", [8.0, 13.0, 8.0, 12.0]),
    ("ANF x_cp wind tunnel", [5.0, 7.0, 5.0, 7.0]),
    ("ANF x_cp free flight", [6.0, 11.0, 5.0, 8.0]),
];

fn arcas_rows() -> Vec<Row> {
    let (on, off) = (Aero::new(&arcas_vehicle(false, Some(ARCAS_FIN_SECTION))), Aero::new(&arcas_vehicle(false, None)));
    let (long_on, d) = (Aero::new(&arcas_vehicle(true, Some(ARCAS_FIN_SECTION))), arcas::BODY_DIAMETER);
    let re = arcas::SUPERSONIC_RE_PER_M;
    let mut rows = Vec::new();

    // Axial force without the base annulus at alpha = 0.
    for &(mach, ca_off, ca_on) in &arcas::SUPERSONIC {
        let (d_on, d_off) = (on.drag(mach, re, None), off.drag(mach, re, None));
        let note = |x: &bowshock_sim::DragBreakdown| format!("(total {:.4} = {:.4} + base {:.4})", x.total, x.total - x.base, x.base);
        rows.push(Row::new("ARCAS C_A,corr fins off", mach, ca_off, d_off.total - d_off.base, note(&d_off)));
        rows.push(Row::new("ARCAS C_A,corr fins on", mach, ca_on, d_on.total - d_on.base, note(&d_on)));
        rows.push(Row::new(
            "ARCAS fin increment on-off",
            mach,
            ca_on - ca_off,
            (d_on.total - d_on.base) - (d_off.total - d_off.base),
            format!("(fins term {:.4})", d_on.fins),
        ));
    }

    // Normal-force slope and centre of pressure: the short model, fins on and off.
    for &(mach, cna_on, cna_off, xcp) in &arcas_stab::SHORT_SUPERSONIC {
        let (cn_on, cp_on) = secant(&on, mach, re, SECANT_ALPHA, d);
        let (cn_off, _) = secant(&off, mach, re, SECANT_ALPHA, d);
        let cp0 = on.stability(mach, re, 0.0).cp / d;
        rows.push(Row::new("ARCAS CNa fins on", mach, cna_on, cn_on, format!("(alpha->0 slope {:.2})", on.stability(mach, re, 0.0).cn_alpha)));
        rows.push(Row::new("ARCAS CNa fins off", mach, cna_off, cn_off, format!("(alpha->0 slope {:.2})", off.stability(mach, re, 0.0).cn_alpha)));
        rows.push(Row::new("ARCAS x_cp short", mach, xcp, cp_on, format!("({:+.2} cal)", cp_on - xcp)));
        rows.push(Row::new("INFO ARCAS x_cp short alpha->0", mach, xcp, cp0, format!("({:+.2} cal)", cp0 - xcp)));
    }
    // The transonic band of D-4013 (Mach 0.9-1.2, the bridge between the subsonic and the supersonic theory): printed, not asserted.
    for &(mach, cna_on, _, xcp) in arcas_stab::SHORT_TRANSONIC.iter().filter(|p| p.0 >= 0.9 && !p.1.is_nan()) {
        let re = arcas::TRANSONIC_RE_PER_M;
        let (cn_on, cp_on) = secant(&on, mach, re, SECANT_ALPHA, d);
        rows.push(Row::new("INFO ARCAS D-4013 CNa fins on", mach, cna_on, cn_on, format!("(alpha->0 slope {:.2})", on.stability(mach, re, 0.0).cn_alpha)));
        rows.push(Row::new("INFO ARCAS D-4013 x_cp short", mach, xcp, cp_on, format!("({:+.2} cal)", cp_on - xcp)));
    }
    for &(mach, xcp) in &arcas_stab::LONG_SUPERSONIC {
        let (_, cp) = secant(&long_on, mach, re, SECANT_ALPHA, d);
        rows.push(Row::new("ARCAS x_cp long", mach, xcp, cp, format!("({:+.2} cal)", cp - xcp)));
    }
    rows
}

fn anf_rows() -> Vec<Row> {
    let a = Aero::new(&anf_vehicle(ANF_FIN_SECTION));
    let mut rows = Vec::new();
    for &(mach, cd0) in anf::CD0.iter().filter(|p| p.0 >= FROM_ALL) {
        let dr = a.drag(mach, anf_re_per_m(mach), None);
        rows.push(Row::new("ANF CD0", mach, cd0, dr.total, format!("(base {:.4}, fins {:.4}, body pressure {:.4})", dr.base, dr.fins, dr.pressure)));
        // The real fin has a blunt (0.08 cal) trailing edge that no `FinCrossSection` combines with a sharp leading edge: the comparison above is therefore
        // limited to the double wedge, which lacks that base drag. The printed (not asserted) row adds it by hand: four fins x 0.08 cal x 1 cal of base area
        // over the reference area pi/4 cal^2, at Love's supersonic base pressure (`bowshock_gasdynamics::blunt_trailing_edge`).
        let te = bowshock_gasdynamics::blunt_trailing_edge::blunt_trailing_edge_drag(mach, 0.004) * 4.0 * 0.08 / (std::f64::consts::FRAC_PI_4);
        rows.push(Row::new("INFO ANF CD0 + hand-added trailing-edge base", mach, cd0, dr.total + te, format!("(trailing-edge base {te:.4})")));
    }
    for (label_cna, label_cp, data) in
        [("ANF CNa wind tunnel", "ANF x_cp wind tunnel", anf::WIND_TUNNEL), ("ANF CNa free flight", "ANF x_cp free flight", anf::FREE_FLIGHT)]
    {
        for p in data.iter().filter(|p| p.mach >= FROM_ALL) {
            let (cn, cp) = secant(&a, p.mach, anf_re_per_m(p.mach), 0.0, ANF_CAL);
            rows.push(
                Row::new(label_cna, p.mach, p.cn_alpha, cn, format!("(own uncertainty {:.0} %)", 100.0 * p.cn_alpha_unc)).with_unc(100.0 * p.cn_alpha_unc),
            );
            rows.push(
                Row::new(label_cp, p.mach, p.x_cp_cal, cp, format!("({:+.2} cal; own uncertainty {:.2} cal)", cp - p.x_cp_cal, p.x_cp_unc_cal))
                    .with_unc(100.0 * p.x_cp_unc_cal / p.x_cp_cal),
            );
        }
    }
    rows
}

/// The fin section sensitivity of the axial force: not asserted.
fn sensitivity() {
    let sections = [
        ("DoubleWedge", FinCrossSection::DoubleWedge),
        ("Hexagonal(0.25)", FinCrossSection::Hexagonal(0.25)),
        ("Biconvex", FinCrossSection::Biconvex),
        ("Rounded", FinCrossSection::Rounded),
        ("Square", FinCrossSection::Square),
    ];
    println!("\nINFO fin section sensitivity (not asserted): Arcas fins-on C_A,corr (data) and Basic Finner C_D0 (data)");
    println!("section          Arcas M1.5 1.8 2.3 2.96 | ANF M1.056 1.332 1.85 2.364 2.741 2.97");
    let arcas_data: Vec<String> = arcas::SUPERSONIC.iter().map(|p| format!("{:.3}", p.2)).collect();
    let anf_data: Vec<String> = anf::CD0.iter().filter(|p| p.0 >= FROM_ALL).map(|p| format!("{:.3}", p.1)).collect();
    println!("{:<16} {} | {}", "data", arcas_data.join(" "), anf_data.join(" "));
    for (name, section) in sections {
        let ar = Aero::new(&arcas_vehicle(false, Some(section)));
        let an = Aero::new(&anf_vehicle(section));
        let a: Vec<String> = arcas::SUPERSONIC
            .iter()
            .map(|p| {
                let d = ar.drag(p.0, arcas::SUPERSONIC_RE_PER_M, None);
                format!("{:.3}", d.total - d.base)
            })
            .collect();
        let b: Vec<String> = anf::CD0.iter().filter(|p| p.0 >= FROM_ALL).map(|p| format!("{:.3}", an.drag(p.0, anf_re_per_m(p.0), None).total)).collect();
        println!("{:<16} {} | {}", name, a.join(" "), b.join(" "));
    }
}

#[test]
fn arcas_and_basic_finner_against_the_published_data() {
    let mut rows = arcas_rows();
    rows.extend(anf_rows());

    println!("\nArcas fins section: {:?}; Basic Finner fins section: {:?}", ARCAS_FIN_SECTION, ANF_FIN_SECTION);
    println!("{:<34} {:>6} {:>9} {:>9} {:>8}  note", "quantity", "Mach", "data", "Bowshock", "err %");
    for r in &rows {
        println!("{:<34} {:>6.3} {:>9.4} {:>9.4} {:>+8.1}  {}", r.quantity, r.mach, r.data, r.model, r.error(), r.note);
    }

    println!("\nsummary (percent error of Bowshock against the data)");
    println!(
        "{:<34} {:>3} {:>9} {:>9} {:>9}   {:>3} {:>9} {:>9} {:>9}",
        "quantity", "n", "mean|e|", "worst>unc", "mean e", "n", "mean|e|", "worst>unc", "mean e"
    );
    println!("{:<34} {:^34}   {:^34}", "", "Mach >= 1.05", "Mach >= 1.5");
    let mut seen: Vec<&str> = Vec::new();
    for r in &rows {
        if !seen.contains(&r.quantity) {
            seen.push(r.quantity);
        }
    }
    for q in &seen {
        let cell = |from| match stats(&rows, q, from) {
            Some((n, mean, worst, bias)) => format!("{n:>3} {mean:>9.1} {worst:>9.1} {bias:>+9.1}"),
            None => format!("{:>3} {:>9} {:>9} {:>9}", 0, "-", "-", "-"),
        };
        println!("{:<34} {}   {}", q, cell(FROM_ALL), cell(FROM_SUPERSONIC));
    }

    sensitivity();

    for (q, tol) in TOLERANCES {
        for (from, mean_tol, worst_tol) in [(FROM_ALL, tol[0], tol[1]), (FROM_SUPERSONIC, tol[2], tol[3])] {
            let Some((_, mean, worst, _)) = stats(&rows, q, from) else { panic!("no rows for {q} at Mach >= {from}") };
            assert!(mean <= mean_tol, "{q}, Mach >= {from}: mean |error| {mean:.1} % exceeds {mean_tol:.1} %");
            assert!(worst <= worst_tol, "{q}, Mach >= {from}: worst |error| beyond the point's own uncertainty {worst:.1} % exceeds {worst_tol:.1} %");
        }
    }
}
