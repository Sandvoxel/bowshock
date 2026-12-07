//! The recovery plan and flight of an OpenRocket design given by path in `BOWSHOCK_ORK` (ignored: it needs the file). Prints
//! the plan per stage (sections, the joint each device opens, the cords per joint, the issues) and the simulated events and
//! branches: `BOWSHOCK_ORK=path cargo test -p bowshock-sim --test user_ork -- --ignored --nocapture`.

use bowshock_model::{PartId, Rocket};
use bowshock_motors::MotorDb;
use bowshock_sim::from_model::{sim_input, Phase};
use bowshock_sim::{simulate, Launch};

/// The display name of any part.
fn name(r: &Rocket, id: PartId) -> String {
    r.kind_of(id).map_or_else(|| format!("#{id}"), |p| p.name())
}

#[test]
#[ignore = "needs BOWSHOCK_ORK"]
fn print_the_plan_and_flight_of_an_ork() {
    let Ok(path) = std::env::var("BOWSHOCK_ORK") else { return };
    let mut db = MotorDb::bundled();
    let r = if path.ends_with(".bowshock") {
        Rocket::from_bytes(&std::fs::read(&path).expect("read")).expect("open")
    } else {
        let imp = bowshock_model::ork::import_file(&path).expect("import");
        for c in &imp.embedded_curves {
            let _ = db.add_rse_str(&c.rse);
        }
        imp.rocket
    };
    let stations = r.stations();
    println!("== Parts");
    for (i, p) in r.parts().iter().enumerate() {
        println!("  [{i}] {} {:.3}..{:.3} stage {:?}", p.display_name(), stations[i], stations[i + 1], r.stage_of(p.id));
        for q in r.internals().iter().filter(|q| q.parent == p.id) {
            let (a, b) = r.part_span(q.id).unwrap_or_default();
            println!("      {} ({}) {a:.3}..{b:.3}", q.display_name(), q.kind.name());
        }
    }
    println!("== Stages");
    for s in r.stages() {
        println!(
            "  {} {:.3}..{:.3} sep {:?}",
            s.name,
            s.fore_station,
            s.aft_station,
            s.separation.map(|x| (name(&r, x.joint_between.0), name(&r, x.joint_between.1)))
        );
    }
    let plan = r.recovery_plan();
    println!("== Sections");
    for s in &plan.sections {
        println!("  [{}] stage {} {} {:.3}..{:.3} {:.3} kg", s.index, s.stage, s.name, s.fore_station, s.aft_station, s.mass.mass);
    }
    println!("== Joints");
    for j in &plan.joints {
        let cords: Vec<String> =
            j.cords.iter().map(|c| format!("{} in {}", name(&r, *c), r.internal(*c).map_or_else(String::new, |p| name(&r, p.parent)))).collect();
        println!(
            "  {} | {} opened by {:?} cords {cords:?} tethered {} sections {}/{}",
            name(&r, j.joint.between.0),
            name(&r, j.joint.between.1),
            j.opened_by.iter().map(|d| name(&r, *d)).collect::<Vec<_>>(),
            j.tethered,
            j.fore_section,
            j.aft_section
        );
    }
    println!("== Devices");
    for d in &plan.devices {
        let opens = d.opens.map(|j| format!("{} | {}", name(&r, j.between.0), name(&r, j.between.1)));
        println!("  {} in {} at {:?}: opens {opens:?}, hangs from section {}", d.name, name(&r, d.parent), d.deploy, d.hangs_from);
    }
    println!("== Issues");
    for i in r.recovery_issues() {
        println!("  {}", i.describe(&r));
    }
    // A 5 m/s wind from the north, so the pieces land apart.
    let input = sim_input(&r, &db, Phase::Full, Launch { wind_speed: 5.0, ..Launch::default() }).expect("sim input");
    let result = simulate(&input);
    println!(
        "== Flight: {} lands {:.0} m at {:.0} deg, t {:.1} s, rates {:?}",
        result.summary.body, result.summary.landing.0, result.summary.landing.1, result.summary.flight_time, result.summary.descent_rates
    );
    for e in &result.trajectory.events {
        println!("  {:7.2} s {:7.1} m {:?} {:?}", e.t, e.altitude, e.kind, e.stage);
    }
    for b in &result.branches {
        println!(
            "== Branch {:?} {} from {:.2} s: lands {:.0} m at {:.0} deg, t {:.1} s, hit {:.1} m/s, canopies {:?}",
            b.kind, b.name, b.start, b.summary.landing.0, b.summary.landing.1, b.summary.flight_time, b.summary.ground_hit_velocity, b.canopies
        );
        for e in &b.trajectory.events {
            println!("  {:7.2} s {:7.1} m {:?}", e.t, e.altitude, e.kind);
        }
    }
}
