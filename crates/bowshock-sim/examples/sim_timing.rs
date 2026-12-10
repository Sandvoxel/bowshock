//! Timing harness for the flight simulation and the Monte Carlo dispersion study on long flights: the bundled certification
//! example, the two-stage example (the booster comes down on its own), the dual-deploy fixture with the nose let go (it lands on
//! its own) and the same with a J motor and a 2 m main opening at 600 m (a long descent).
//!
//! `cargo run --release -p bowshock-sim --example sim_timing [runs]` (default 20 Monte Carlo runs). With `loop <case> <seconds>`
//! it flies one case's Monte Carlo over and over for that long (for attaching a sampling profiler such as macOS `sample`); with
//! `dump` it prints every case's summaries, samples and a small study in full precision, to compare two builds.

use bowshock_model::{DeployEvent, Deployment, InternalKind, MassRole, MaterialId, NoseShape, PartKind, RadialKind, Rocket};
use bowshock_motors::MotorDb;
use bowshock_sim::from_model::{sim_input, Phase};
use bowshock_sim::{monte_carlo, simulate, Dispersion, Launch, SimInput, Turbulence};
use std::time::{Duration, Instant};

const CERT: &[u8] = include_bytes!("../../bowshock/assets/examples/hpr_l1_cert.bowshock");
const TWO_STAGE: &[u8] = include_bytes!("../../bowshock/assets/examples/two_stage.bowshock");

/// A parachute of diameter `d` (m) deploying on `event`.
fn chute(d: f64, event: DeployEvent) -> InternalKind {
    InternalKind::Parachute {
        diameter: d,
        cd: 0.8,
        line_count: 6,
        line_length: d,
        line_material: MaterialId::BRAIDED_NYLON_2MM,
        packed_length: 0.15,
        packed_diameter: None,
        deploy: Deployment { event, delay: 0.0 },
    }
}

/// The app's dual-deploy fixture (`tests/descent.rs`) without the nose tether: nose | main bay (main) | av bay | booster (drogue,
/// fins, motor). `motor` is its motor, `main` the main's diameter (m) and `main_at` its deployment altitude (m).
fn dual_deploy(motor: &str, main: f64, main_at: f64) -> Rocket {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2286, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
    let main_bay = r.insert(1, PartKind::BodyTube { length: 0.40, diameter: 0.0762 }).unwrap();
    let av_bay = r.insert(2, PartKind::BodyTube { length: 0.25, diameter: 0.0762 }).unwrap();
    let booster = r.insert(3, PartKind::BodyTube { length: 0.65, diameter: 0.0762 }).unwrap();
    r.attach_radial(booster, 0.65 - 0.120, 0.0, 3, RadialKind::FinSet { root_chord: 0.120, tip_chord: 0.050, span: 0.0762, sweep: 0.060, thickness: 0.00318 })
        .unwrap();
    let mount = r
        .attach_internal(booster, 0.30, InternalKind::InnerTube { outer_diameter: 0.042, thickness: 0.002, length: 0.340, motor_mount: true, overhang: 0.0 })
        .unwrap();
    let m = r.attach_internal(main_bay, 0.04, chute(main, DeployEvent::Altitude(main_at))).unwrap();
    let d = r.attach_internal(booster, 0.04, chute(0.3, DeployEvent::Apogee)).unwrap();
    r.set_name(m, Some("Main".to_string()));
    r.set_name(d, Some("Drogue".to_string()));
    r.attach_internal(booster, 0.22, InternalKind::ShockCord { length: 3.0, packed_length: 0.08 }).unwrap();
    r.attach_internal(av_bay, 0.10, InternalKind::MassComponent { mass: 0.06, length: 0.07, diameter: Some(0.03), role: MassRole::Altimeter }).unwrap();
    let coupler = r.attach_internal(av_bay, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
    r.move_internal(coupler, av_bay, -0.1).unwrap();
    let id = r.active_config_id();
    r.set_motor(id, mount, Some(bowshock_model::MotorRef::new(motor, "AeroTech"))).unwrap();
    r.set_motor_shipped(id, mount, Some(10.0)).unwrap();
    r.set_motor_delay(id, mount, 8.0).unwrap();
    r
}

/// The app's default conditions, roughly: a 5° rail, a breeze and low turbulence.
fn launch() -> Launch {
    Launch { angle_from_vertical: 5f64.to_radians(), wind_speed: 3.0, wind_from: 250f64.to_radians(), turbulence: Turbulence::Low, ..Launch::default() }
}

/// The cases: a name and the input.
fn cases() -> Vec<(&'static str, SimInput)> {
    let db = MotorDb::bundled();
    let input = |r: &Rocket| sim_input(r, &db, Phase::Full, launch()).unwrap();
    vec![
        ("cert", input(&Rocket::from_bytes(CERT).unwrap())),
        ("two_stage", input(&Rocket::from_bytes(TWO_STAGE).unwrap())),
        ("dual_h128", input(&dual_deploy("H128W", 0.9144, 152.4))),
        ("dual_j_big", input(&dual_deploy("J350W", 2.0, 600.0))),
    ]
}

/// The app's dispersions (`analyze::compute::dispersion`).
fn sigma() -> Dispersion {
    Dispersion {
        wind_speed: 1.0,
        wind_dir: 10f64.to_radians(),
        launch_angle: 1f64.to_radians(),
        thrust_scale: 0.03,
        thrust_bias: 0.0,
        cd_scale: 0.05,
        mass: 0.02,
        canopy_cda: bowshock_sim::CANOPY_CDA_SIGMA,
        deploy_altitude: 10.0,
        aero_model_form: 0.0,
    }
}

/// The mean wall time of `f` over enough repetitions to fill about `budget`.
fn time(budget: Duration, mut f: impl FnMut()) -> Duration {
    let start = Instant::now();
    let mut n = 0u32;
    while n == 0 || start.elapsed() < budget {
        f();
        n += 1;
    }
    start.elapsed() / n
}

/// Prints, per case, the flight's numbers and the mean wall time of one `simulate` and of one `monte_carlo` of `runs` runs; or runs
/// the `loop` and `dump` modes of the module docs.
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cases = cases();
    match args.first().map(String::as_str) {
        Some("loop") => {
            let (_, input) = cases.iter().find(|(n, _)| Some(*n) == args.get(1).map(String::as_str)).expect("a case name");
            let secs: f64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(10.0);
            let start = Instant::now();
            while start.elapsed().as_secs_f64() < secs {
                std::hint::black_box(monte_carlo(input, 20, &sigma()));
            }
            return;
        }
        Some("dump") => {
            // Every number of every case's flight and of a small dispersion study, to compare builds.
            for (name, input) in &cases {
                let r = simulate(input);
                println!("{name} {:?}", r.summary);
                for b in &r.branches {
                    println!("{name}/{} {:?}", b.name, b.summary);
                }
                println!("{name} samples {:?}", r.trajectory.samples.iter().map(|s| (s.t, s.position, s.mass)).collect::<Vec<_>>());
                println!("{name} mc {:?}", monte_carlo(input, 4, &sigma()));
            }
            return;
        }
        _ => {}
    }
    let runs: usize = args.first().and_then(|s| s.parse().ok()).unwrap_or(20);
    println!("{:<11} {:>8} {:>8} {:>8} {:>7} {:>8} {:>10} {:>10}", "case", "apogee", "t_fl", "bodies", "samples", "dist", "simulate", "mc");
    for (name, input) in &cases {
        let r = simulate(input);
        let samples = r.trajectory.samples.len() + r.branches.iter().map(|b| b.trajectory.samples.len()).sum::<usize>();
        let t_sim = time(Duration::from_millis(1500), || {
            std::hint::black_box(simulate(input));
        });
        let t_mc = time(Duration::from_secs(3), || {
            std::hint::black_box(monte_carlo(input, runs, &sigma()));
        });
        println!(
            "{name:<11} {:>8.1} {:>8.2} {:>8} {:>7} {:>8.1} {:>8.1}ms {:>8.1}ms",
            r.summary.apogee,
            r.summary.flight_time,
            r.branches.len(),
            samples,
            r.summary.landing.0,
            t_sim.as_secs_f64() * 1e3,
            t_mc.as_secs_f64() * 1e3
        );
        for b in &r.branches {
            println!("    {:<20} t_fl {:>7.2} dist {:>7.1}", b.name, b.summary.flight_time, b.summary.landing.0);
        }
    }
}
