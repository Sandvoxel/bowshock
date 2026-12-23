//! Validation helper (not part of the scorecard): the zero-alpha drag build-up of flight fixtures, component by component and fin term by fin term,
//! at sea level (ISA, 15 C) and the given Mach numbers, plus each vehicle's geometry as a plain spec another program can rebuild (the OpenRocket
//! comparison of `bowshock-validation/model-fixes/`).
//! Run: `cargo run --release -p bowshock-sim --example drag_parts -- <outdir> <mach,mach,...> <fixture.json relative to the flights folder>...`

#[path = "../tests/scorecard/mod.rs"]
mod scorecard;

use std::fmt::Write as _;

use bowshock_motors::MotorDb;
use bowshock_sim::vehicle::{BodyKind, FinCrossSection, NoseShape, Protuberance};
use bowshock_sim::Aero;
use scorecard::flights;
use serde_json::Value;

fn main() {
    let mut args = std::env::args().skip(1);
    let out = std::path::PathBuf::from(args.next().expect("usage: drag_parts <outdir> <machs> <fixture>..."));
    let machs: Vec<f64> = args.next().expect("machs").split(',').map(|m| m.parse().expect("a Mach number")).collect();
    std::fs::create_dir_all(&out).expect("create the output directory");
    let db = MotorDb::bundled();
    // ISA sea level
    let (a, rho, mu) = (340.294, 1.225, 1.7894e-5);
    for name in args {
        let f: Value = serde_json::from_slice(&std::fs::read(flights::dir().join(&name)).expect("read the fixture")).expect("fixture json");
        let id = f["id"].as_str().expect("fixture id").to_string();
        let input = match flights::input_for(&f, &db, None) {
            Ok(i) => i,
            Err(e) => {
                eprintln!("{id}: {e}");
                continue;
            }
        };
        let v = &input.vehicle;
        let aero = Aero::new(v);
        let mut csv = String::from("mach,component,friction,pressure,base,fins,protuberances,total\n");
        let mut fins = String::from("mach,fin_set,friction,leading_edge,trailing_edge,wave\n");
        for &m in &machs {
            let re = m * a * rho / mu;
            let mut sum = [0.0; 6];
            for c in aero.components(m, re, None, 0.0) {
                let d = c.drag;
                let _ = writeln!(
                    csv,
                    "{m},{},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6}",
                    c.name.replace(',', " "),
                    d.friction,
                    d.pressure,
                    d.base,
                    d.fins,
                    d.protuberances,
                    d.total
                );
                for (k, x) in [d.friction, d.pressure, d.base, d.fins, d.protuberances, d.total].into_iter().enumerate() {
                    sum[k] += x;
                }
            }
            let _ = writeln!(csv, "{m},TOTAL,{:.6},{:.6},{:.6},{:.6},{:.6},{:.6}", sum[0], sum[1], sum[2], sum[3], sum[4], sum[5]);
            for (n, p) in aero.fin_drag_parts(m, re) {
                let _ = writeln!(fins, "{m},{},{:.6},{:.6},{:.6},{:.6}", n.replace(',', " "), p[0], p[1], p[2], p[3]);
            }
        }
        std::fs::write(out.join(format!("{id}.bowshock.csv")), csv).expect("write");
        std::fs::write(out.join(format!("{id}.bowshock-fins.csv")), fins).expect("write");
        // geometry spec: SI units, one part per line
        let mut spec = format!("# {id}\nref_diameter {}\n", v.reference_diameter);
        for s in &v.body {
            let kind = match s.kind {
                BodyKind::Nose(sh) => format!(
                    "nose {}",
                    match sh {
                        NoseShape::TangentOgive => "ogive",
                        NoseShape::Conical => "conical",
                        NoseShape::VonKarman => "haack",
                        NoseShape::Elliptical => "ellipsoid",
                        NoseShape::Parabolic => "parabolic",
                    }
                ),
                BodyKind::Tube => "tube -".into(),
                BodyKind::Transition => "transition -".into(),
            };
            let _ = writeln!(spec, "{kind} {} {} {} {} {}", s.station, s.length, s.fore_radius, s.aft_radius, s.roughness);
        }
        for fs in &v.fin_sets {
            let cross = match fs.cross_section {
                FinCrossSection::Square => "square",
                FinCrossSection::Rounded => "rounded",
                FinCrossSection::Airfoil => "airfoil",
                _ => "airfoil",
            };
            let _ = writeln!(
                spec,
                "fins {} {} {} {} {} {} {} {} {} {}",
                fs.count, fs.station, fs.root_chord, fs.tip_chord, fs.sweep, fs.span, fs.thickness, cross, fs.body_radius, fs.roughness
            );
        }
        for p in &v.protuberances {
            match *p {
                Protuberance::LaunchLug { station, length, outer_diameter, inner_diameter } => {
                    let _ = writeln!(spec, "lug {station} {length} {outer_diameter} {inner_diameter}");
                }
                Protuberance::RailButton { station, height, diameter } => {
                    let _ = writeln!(spec, "button {station} {height} {diameter}");
                }
            }
        }
        std::fs::write(out.join(format!("{id}.spec")), spec).expect("write");
        // flight inputs as the scorecard flies them (single-stage, single-motor rockets only): the dry stage, the flown thrust curve as a RASP file,
        // and the launch, for flying the same rocket in another program
        let stages = &v.stages;
        let motors: Vec<_> = stages.iter().filter_map(|s| s.motor.as_ref()).collect();
        if stages.len() == 1 && motors.len() == 1 && motors[0].cluster.len() <= 1 {
            let (st, m) = (&stages[0], motors[0]);
            let c = &m.curve;
            let l = &input.launch;
            let mut eng = format!(
                "; flown curve of {id} as Bowshock flies it\nBOWSHOCK {:.1} {:.1} 0 {:.5} {:.5} Bowshock\n",
                c.diameter * 1000.0,
                c.length * 1000.0,
                c.propellant_mass,
                c.total_mass
            );
            for &(t, f) in &c.points {
                let _ = writeln!(eng, "{t:.4} {f:.3}");
            }
            eng += ";\n";
            std::fs::write(out.join(format!("{id}.eng")), eng).expect("write");
            let sim = format!(
                "dry_mass {}\ndry_cg {}\nmotor_aft {}\nmotor_diameter {}\nmotor_length {}\nrail_length {}\nangle_from_vertical {}\nsite_altitude {}\nground_temperature {}\nwind_speed {}\n",
                st.dry.mass, st.dry.cg, m.mount_aft_station, c.diameter, c.length, l.rail_length, l.angle_from_vertical, l.site_altitude, l.ground_temperature, l.wind_speed
            );
            std::fs::write(out.join(format!("{id}.sim")), sim).expect("write");
        }
    }
}
