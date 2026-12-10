//! Bowshock's side of the supersonic comparison with RASAero II and with flight data (`docs/research/supersonic-gap.md`, `tools/supersonic-gap/`).
//!
//! ```text
//! cargo run --release -p bowshock-sim --example supersonic_gap -- ids
//! cargo run --release -p bowshock-sim --example supersonic_gap -- sea  <id> [flags]    # Cd by term at ISA sea level, Mach 0.05 to 5 (RASAero II's Aero Plots condition)
//! cargo run --release -p bowshock-sim --example supersonic_gap -- grid <id> [flags]    # Cd by term on a grid of Mach number and Reynolds number per metre (flight conditions)
//! cargo run --release -p bowshock-sim --example supersonic_gap -- fly  <id> [flags] [--table terms.csv] [--traj out.csv]   # one flight: apogee, peak speed, time to apogee
//! ```
//!
//! `<id>` is a RASAero II flight fixture (`crates/bowshock/assets/validation/flights/` or its `pending/`, which needs `BOWSHOCK_RASP_ENG`). The vehicle is the scorecard's
//! (`flights::input_for`: the default 20 um finish, the fixture's rail guide as two buttons), changed by the flags:
//!
//! * `--ras`: every surface at RASAero II's `Surface` setting of the fixture (`roughness_in`); `--rough-um X`: at `X` micrometres;
//! * `--noprot`: no rail buttons; `--guides D,H`: a rail guide of diameter `D` and height `H` inches, flown as the fixtures fly one (two buttons at 55 % and 85 % of
//!   the length); `--nofins`: no fins; `--sharp`: no nose bluntness;
//! * `--nojet`: the exhaust takes nothing off the base drag (`SimInput::jet_base_drag`);
//! * `--eng FILE`: the motor's thrust curve and masses from a RASP file (a fixture's `motor.file`), e.g. a curve reduced from the flight's own accelerometer;
//! * `--launch-lb W`: another launch weight (the CG stays); `--temp-f T`: another site temperature.
//!
//! `sea` and `grid` print CSV: `mach,re_per_m,friction,pressure,base,fin_friction,fin_le,fin_te,fin_wave,prot,total,power_on_total` (`power_on_total` with the jet of the
//! motor's mean thrust at sea-level pressure, as the flight's jet model has it; RASAero II's power-on Cd is its own exit-area rule). `fly --table` flies the build-up on a
//! drag table `mach,friction,pressure,base,fins,other` given at sea level (`Aero::with_table` corrects it for the Reynolds number and the jet of the moment): a term of
//! another program put in Bowshock's place.

#[path = "../tests/scorecard/mod.rs"]
mod scorecard;

use bowshock_motors::MotorDb;
use bowshock_sim::aero::Exhaust;
use bowshock_sim::atmosphere::Atmosphere;
use bowshock_sim::{simulate, Aero, DragTable, DragTablePoint, SimInput};
use scorecard::flights;
use serde_json::Value;

const FT: f64 = 0.3048;
const LB: f64 = 0.453_592_37;

/// The RASAero II fixtures that peak above Mach 1.2.
const IDS: [&str; 8] = ["proteus-6", "qu8k", "kinsel-a601", "fmj-balls-005", "fmj-black-rock-6", "kline-rogers-l500", "dont-debate-this", "torrent"];

struct Flags {
    ras: bool,
    rough_um: Option<f64>,
    noprot: bool,
    guides: Option<(f64, f64)>,
    nofins: bool,
    sharp: bool,
    nojet: bool,
    eng: Option<String>,
    launch_lb: Option<f64>,
    temp_f: Option<f64>,
    table: Option<String>,
    traj: Option<String>,
}

fn flags(args: &[String]) -> Result<Flags, String> {
    let mut f = Flags {
        ras: false,
        rough_um: None,
        noprot: false,
        guides: None,
        nofins: false,
        sharp: false,
        nojet: false,
        eng: None,
        launch_lb: None,
        temp_f: None,
        table: None,
        traj: None,
    };
    let mut it = args.iter();
    let value = |it: &mut std::slice::Iter<String>, flag: &str| it.next().cloned().ok_or_else(|| format!("{flag} needs a value"));
    let number = |s: String, flag: &str| s.parse::<f64>().map_err(|_| format!("{flag}: `{s}` is not a number"));
    while let Some(a) = it.next() {
        match a.as_str() {
            "--ras" => f.ras = true,
            "--noprot" => f.noprot = true,
            "--nofins" => f.nofins = true,
            "--sharp" => f.sharp = true,
            "--nojet" => f.nojet = true,
            "--guides" => {
                let v = value(&mut it, a)?;
                let (d, h) = v.split_once(',').ok_or_else(|| format!("{a}: want D,H in inches"))?;
                f.guides = Some((number(d.to_string(), a)?, number(h.to_string(), a)?));
            }
            "--rough-um" => f.rough_um = Some(number(value(&mut it, a)?, a)?),
            "--temp-f" => f.temp_f = Some(number(value(&mut it, a)?, a)?),
            "--launch-lb" => f.launch_lb = Some(number(value(&mut it, a)?, a)?),
            "--eng" => f.eng = Some(value(&mut it, a)?),
            "--table" => f.table = Some(value(&mut it, a)?),
            "--traj" => f.traj = Some(value(&mut it, a)?),
            other => return Err(format!("unknown flag `{other}`")),
        }
    }
    Ok(f)
}

fn fixture(id: &str) -> Result<(Value, bool), String> {
    for (dir, pending) in [(flights::dir(), false), (flights::dir().join("pending"), true)] {
        let path = dir.join(format!("{id}.json"));
        if let Ok(text) = std::fs::read_to_string(&path) {
            return serde_json::from_str(&text).map(|v| (v, pending)).map_err(|e| format!("{}: {e}", path.display()));
        }
    }
    Err(format!("no fixture `{id}`"))
}

fn input(id: &str, f: &Flags) -> Result<SimInput, String> {
    let (mut fx, pending) = fixture(id)?;
    if let Some(t) = f.temp_f {
        fx["site"]["temperature_f"] = serde_json::json!(t);
    }
    if let Some(w) = f.launch_lb {
        fx["launch_weight_lb"] = serde_json::json!(w);
    }
    let rasp = match (&f.eng, pending) {
        (Some(path), _) => {
            // an absolute path replaces the flights folder in `flights::vehicle`'s join
            let abs = std::fs::canonicalize(path).map_err(|e| format!("{path}: {e}"))?;
            fx["motor"]["file"] = serde_json::json!(abs.to_string_lossy());
            None
        }
        (None, true) => Some(
            std::env::var_os("BOWSHOCK_RASP_ENG")
                .and_then(|p| std::fs::read_to_string(p).ok())
                .ok_or("this fixture's motor is in RASAero II's rasp.eng only: set BOWSHOCK_RASP_ENG")?,
        ),
        (None, false) => None,
    };
    let mut input = flights::input_for(&fx, &MotorDb::bundled(), rasp.as_deref())?;
    let v = &mut input.vehicle;
    let rough = match (f.rough_um, f.ras) {
        (Some(um), _) => Some(um * 1e-6),
        (None, true) => Some(bowshock_model::Finish::custom(fx["roughness_in"].as_f64().unwrap_or(0.0) * 0.0254).roughness()),
        (None, false) => None,
    };
    if let Some(r) = rough {
        v.body.iter_mut().for_each(|b| b.roughness = r);
        v.fin_sets.iter_mut().for_each(|x| x.roughness = r);
    }
    if f.noprot {
        v.protuberances.clear();
    }
    if let Some((d, h)) = f.guides {
        let length = v.body.last().map_or(0.0, |b| b.aft_station());
        v.protuberances =
            [0.55, 0.85].map(|x| bowshock_sim::vehicle::Protuberance::RailButton { station: x * length, height: h * 0.0254, diameter: d * 0.0254 }).to_vec();
    }
    if f.nofins {
        v.fin_sets.clear();
    }
    if f.sharp {
        v.body.iter_mut().for_each(|b| b.tip_radius = 0.0);
    }
    input.jet_base_drag = !f.nojet;
    Ok(input)
}

const HEADER: &str = "mach,re_per_m,friction,pressure,base,fin_friction,fin_le,fin_te,fin_wave,prot,total,power_on_total";

fn row(aero: &Aero, mach: f64, re: f64, exhaust: Option<Exhaust>) -> String {
    let d = aero.drag(mach, re, None);
    let fin = aero.fin_drag_parts(mach, re);
    let on = exhaust.map_or(d.total, |e| aero.drag(mach, re, Some(e)).total);
    format!(
        "{mach:.3},{re:.4e},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{on:.5}",
        d.friction, d.pressure, d.base, fin[0], fin[1], fin[2], fin[3], d.protuberances, d.total
    )
}

/// The jet of the motor's mean thrust at sea-level pressure.
fn mean_jet(input: &SimInput) -> Option<Exhaust> {
    let curve = &input.vehicle.stages.last()?.motor.as_ref()?.curve;
    let burn = curve.burn_time();
    (burn > 0.0).then(|| Exhaust { thrust: curve.total_impulse() / burn, pressure: 101_325.0 })
}

fn sea(id: &str, f: &Flags) -> Result<(), String> {
    let input = input(id, f)?;
    let aero = Aero::new(&input.vehicle);
    let air = Atmosphere::standard().at_msl(0.0);
    let jet = mean_jet(&input).filter(|_| !f.nojet);
    println!("{HEADER}");
    for i in 1..=100 {
        let m = 0.05 * f64::from(i);
        println!("{}", row(&aero, m, m * air.speed_of_sound / air.kinematic_viscosity(), jet));
    }
    Ok(())
}

fn grid(id: &str, f: &Flags) -> Result<(), String> {
    let input = input(id, f)?;
    let aero = Aero::new(&input.vehicle);
    println!("{HEADER}");
    for i in 2..=90 {
        let m = 0.05 * f64::from(i);
        for k in 0..=32 {
            let re = 10f64.powf(5.0 + 0.1 * f64::from(k));
            println!("{}", row(&aero, m, re, None));
        }
    }
    Ok(())
}

fn table(path: &str) -> Result<DragTable, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut points = Vec::new();
    for line in text.lines().skip(1).filter(|l| !l.trim().is_empty()) {
        let c: Vec<f64> = line.split(',').map(|x| x.trim().parse::<f64>().map_err(|_| format!("{path}: `{line}`"))).collect::<Result<_, _>>()?;
        if c.len() < 6 {
            return Err(format!("{path}: `{line}`: want mach,friction,pressure,base,fins,other"));
        }
        points.push(DragTablePoint { mach: c[0], friction: c[1], pressure: c[2], base: c[3], fins: c[4], other: c[5] });
    }
    if points.is_empty() {
        return Err(format!("{path}: no rows"));
    }
    Ok(DragTable { points, altitude: 0.0, power_on: Vec::new() })
}

fn fly(id: &str, f: &Flags) -> Result<(), String> {
    let mut input = input(id, f)?;
    if let Some(path) = &f.table {
        input.drag_tables = vec![Some(table(path)?)];
    }
    let res = simulate(&input);
    let s = &res.summary;
    let samples = &res.trajectory.samples;
    let burnout = samples.iter().rev().find(|x| x.thrust > 0.0);
    let (launch_mass, burnout_mass) = (samples.first().map_or(f64::NAN, |x| x.mass), burnout.map_or(f64::NAN, |x| x.mass));
    println!(
        "{id}: apogee {:.0} ft ({:.1} m), peak speed {:.0} ft/s, peak Mach {:.3}, time to apogee {:.2} s, burnout {:.2} s at {:.0} ft and {:.0} ft/s, launch mass {:.2} kg ({:.2} lb), burnout mass {:.2} kg",
        s.apogee / FT,
        s.apogee,
        s.max_velocity / FT,
        s.max_mach,
        s.time_to_apogee,
        burnout.map_or(f64::NAN, |x| x.t),
        burnout.map_or(f64::NAN, |x| x.altitude / FT),
        burnout.map_or(f64::NAN, |x| x.air_speed / FT),
        launch_mass,
        launch_mass / LB,
        burnout_mass
    );
    if let Some(path) = &f.traj {
        let mut out = String::from("t,altitude_m,air_speed,mach,thrust,mass,drag,cd,cd_friction,cd_pressure,cd_base,cd_fins,cd_prot,q,path_angle_deg\n");
        for x in samples.iter().take_while(|x| x.t <= s.time_to_apogee + 1.0) {
            out.push_str(&format!(
                "{:.3},{:.2},{:.3},{:.4},{:.2},{:.4},{:.3},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{:.2},{:.3}\n",
                x.t,
                x.altitude,
                x.air_speed,
                x.mach,
                x.thrust,
                x.mass,
                x.drag,
                x.cd,
                x.cd_friction,
                x.cd_pressure,
                x.cd_base,
                x.cd_fins,
                x.cd_protuberances,
                x.dynamic_pressure,
                x.flight_path_angle.to_degrees()
            ));
        }
        std::fs::write(path, out).map_err(|e| format!("{path}: {e}"))?;
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match (args.first().map(String::as_str), args.get(1)) {
        (Some("ids"), _) => {
            IDS.iter().for_each(|id| println!("{id}"));
            Ok(())
        }
        (Some(mode @ ("sea" | "grid" | "fly")), Some(id)) => flags(&args[2..]).and_then(|f| match mode {
            "sea" => sea(id, &f),
            "grid" => grid(id, &f),
            _ => fly(id, &f),
        }),
        _ => Err("usage: supersonic_gap ids | (sea|grid|fly) <id> [--ras] [--rough-um X] [--noprot] [--guides D,H] [--nofins] [--sharp] [--nojet] [--eng FILE] [--launch-lb W] [--temp-f T] [--table CSV] [--traj CSV]".to_string()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
