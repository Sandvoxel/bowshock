//! What a flight is flown with: the launch conditions and motor choice ([`Spec`]), and the simulation input built from it
//! ([`prepare`], [`prepare_rocket`]). Shared by Simulate, Analyze's optimiser, the configuration picker and the print report.

use bowshock_model::{
    AirStart, Carried, Conditions, ConfigId, DragSource, FlightDef, FlightMotor, Location, MotorCopy, MotorMount, MotorRef, Provenance, Rocket, SiteCopy,
    WindLevel,
};
use bowshock_sim::from_model::{self, Phase};
#[cfg(feature = "cfd")]
use bowshock_sim::DragTable;
use bowshock_sim::{Launch, SimInput, Turbulence, WindPoint};

use crate::ctx::Ctx;

/// Identifies a flight within the screen.
pub type FlightId = u64;

/// What the flight burns.
#[derive(Debug, Clone, PartialEq)]
pub enum MotorChoice {
    /// Whatever the document's active configuration holds, now.
    Active,
    /// A named configuration of the document.
    Config(ConfigId),
    /// This motor in the first mount of the first stage, everything else as the active configuration has it.
    Motor(MotorRef),
}

impl From<&FlightMotor> for MotorChoice {
    fn from(motor: &FlightMotor) -> Self {
        match motor {
            FlightMotor::Active => MotorChoice::Active,
            FlightMotor::Config(id) => MotorChoice::Config(*id),
            FlightMotor::Motor(m) => MotorChoice::Motor(m.clone()),
        }
    }
}

impl From<&MotorChoice> for FlightMotor {
    fn from(choice: &MotorChoice) -> Self {
        match choice {
            MotorChoice::Active => FlightMotor::Active,
            MotorChoice::Config(id) => FlightMotor::Config(*id),
            MotorChoice::Motor(m) => FlightMotor::Motor(m.clone()),
        }
    }
}

/// The stored gust setting of `t`.
fn stored_turbulence(t: Turbulence) -> bowshock_model::Turbulence {
    match t {
        Turbulence::Off => bowshock_model::Turbulence::Off,
        Turbulence::Low => bowshock_model::Turbulence::Low,
        Turbulence::Med => bowshock_model::Turbulence::Medium,
        Turbulence::High => bowshock_model::Turbulence::High,
    }
}

/// The simulator's gust setting of `t`.
fn sim_turbulence(t: bowshock_model::Turbulence) -> Turbulence {
    match t {
        bowshock_model::Turbulence::Off => Turbulence::Off,
        bowshock_model::Turbulence::Low => Turbulence::Low,
        bowshock_model::Turbulence::Medium => Turbulence::Med,
        bowshock_model::Turbulence::High => Turbulence::High,
    }
}

/// A flight's conditions: everything that, when changed, makes its result stale. SI throughout (angles in radians,
/// temperature in kelvin).
#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    /// The motor.
    pub motor: MotorChoice,
    /// Ejection delay (s); `None` takes the configuration's own.
    pub delay: Option<f64>,
    /// Launch rail length (m).
    pub rail_length: f64,
    /// Rail tilt from vertical (rad).
    pub launch_angle: f64,
    /// Mean wind speed (m/s).
    pub wind_speed: f64,
    /// Direction the wind blows from, clockwise from north (rad).
    pub wind_from: f64,
    /// Gust intensity.
    pub turbulence: Turbulence,
    /// Site altitude above sea level (m).
    pub site_altitude: f64,
    /// Ground temperature (K).
    pub temperature: f64,
    /// The distance from the pad the rocket has to land within (m).
    pub field_radius: f64,
    /// Where the drag comes from.
    pub drag: DragSource,
    /// The wind above the ground (see [`Conditions::wind_levels`]).
    pub wind_levels: Vec<WindLevel>,
    /// The launch site's latitude and longitude.
    pub location: Option<Location>,
    /// The named site the altitude and location came from (see [`Conditions::site`]).
    pub site: Option<SiteCopy>,
    /// A start in the air instead of on the pad.
    pub air_start: Option<AirStart>,
    /// Where the site and weather values came from (not part of what a result is compared with: see [`Sources`]).
    pub provenance: Sources,
}

/// Where a flight's site and weather values came from, kept with its [`Spec`]. Two specs that differ only here fly the same
/// flight, so it never makes a result stale: it compares equal to any other.
#[derive(Debug, Clone, Default)]
pub struct Sources(pub Provenance);

impl PartialEq for Sources {
    fn eq(&self, _: &Sources) -> bool {
        true
    }
}

impl Default for Spec {
    /// The stored default flight's conditions ([`Conditions::default`]): 5° rail, 2.2 m/s breeze from 250°, low turbulence, 120 m
    /// site at 15 °C, 300 m field.
    fn default() -> Self {
        Spec::of(&FlightDef::nominal(0))
    }
}

impl Spec {
    /// The conditions stored in `def`.
    pub fn of(def: &FlightDef) -> Spec {
        let c = &def.conditions;
        Spec {
            motor: MotorChoice::from(&def.motor),
            delay: def.delay,
            rail_length: c.rail_length,
            launch_angle: c.launch_angle,
            wind_speed: c.wind_speed,
            wind_from: c.wind_from,
            turbulence: sim_turbulence(c.turbulence),
            site_altitude: c.site_altitude,
            temperature: c.temperature,
            field_radius: c.field_radius,
            drag: def.drag,
            wind_levels: c.wind_levels.clone(),
            location: c.location,
            site: c.site.clone(),
            air_start: c.air_start,
            provenance: Sources(c.provenance.clone()),
        }
    }

    /// The stored form of these conditions for flight `id` called `name`.
    pub fn stored(&self, id: FlightId, name: &str) -> FlightDef {
        FlightDef {
            id,
            name: name.to_string(),
            motor: FlightMotor::from(&self.motor),
            delay: self.delay,
            conditions: Conditions {
                rail_length: self.rail_length,
                launch_angle: self.launch_angle,
                wind_speed: self.wind_speed,
                wind_from: self.wind_from,
                turbulence: stored_turbulence(self.turbulence),
                site_altitude: self.site_altitude,
                temperature: self.temperature,
                field_radius: self.field_radius,
                wind_levels: self.wind_levels.clone(),
                location: self.location,
                site: self.site.clone(),
                air_start: self.air_start,
                provenance: self.provenance.0.clone(),
            },
            drag: self.drag,
        }
    }
}

/// The designations the flight burns, in firing order (`H128W`, `I284W → H128W`), or `No motor`.
pub fn motor_label(ctx: &Ctx, spec: &Spec) -> String {
    let rocket = ctx.doc.rocket();
    match &spec.motor {
        MotorChoice::Motor(m) => m.designation.clone(),
        MotorChoice::Active => designations(rocket, rocket.active_config_id()),
        MotorChoice::Config(id) => designations(rocket, *id),
    }
}

fn designations(rocket: &Rocket, id: ConfigId) -> String {
    let Some(config) = rocket.configuration(id) else { return "—".to_string() };
    let mounts = rocket.motor_mounts();
    let mut motors: Vec<(f64, String)> = config
        .motors
        .iter()
        .filter_map(|s| {
            let d = s.fitted_label()?;
            let mount = mounts.iter().find(|m| m.id == s.mount);
            Some((mount.map_or(0.0, |m| m.fore_station), mount.map_or_else(|| d.clone(), |m| m.labelled(&d))))
        })
        .collect();
    motors.sort_by(|a, b| b.0.total_cmp(&a.0));
    if motors.is_empty() {
        "No motor".to_string()
    } else {
        motors.iter().map(|m| m.1.as_str()).collect::<Vec<_>>().join(" → ")
    }
}

/// The launch conditions of `spec`. The rail leans into the wind (the usual practice, and why a track hooks back on itself).
pub fn launch_of(spec: &Spec) -> Launch {
    Launch {
        rail_length: spec.rail_length,
        angle_from_vertical: spec.launch_angle,
        direction: spec.wind_from,
        site_altitude: spec.site_altitude,
        ground_temperature: spec.temperature,
        wind_speed: spec.wind_speed,
        wind_from: spec.wind_from,
        wind_levels: spec.wind_levels.iter().map(|l| WindPoint { altitude: l.altitude, speed: l.speed, from: l.from }).collect(),
        turbulence: spec.turbulence,
        seed: 1,
        latitude: spec.location.map(|l| l.latitude.to_radians()),
        air_start: spec.air_start.map(|a| (a.altitude, a.speed)),
    }
}

/// The first motor mount of `rocket`'s first stage, else its first mount (see [`first_mount`]).
pub fn first_mount_of(rocket: &Rocket) -> Option<MotorMount> {
    let mounts = rocket.motor_mounts();
    let first = rocket.stages().into_iter().find(|s| s.index == 1);
    let of_stage = first.and_then(|s| mounts.iter().find(|m| s.mounts.contains(&m.id)).cloned());
    of_stage.or_else(|| mounts.into_iter().next())
}

/// Builds the simulation input for `spec` from the document and returns it with the ejection delay it flies. The document is
/// cloned, never touched: the flight's motor and delay are swapped into the clone.
pub fn prepare(ctx: &Ctx, spec: &Spec) -> Result<(SimInput, f64), String> {
    let rocket = ctx.doc.rocket().clone();
    let (input, delay) = prepare_rocket(rocket.clone(), ctx.physics.motors(), spec)?;
    #[cfg(feature = "cfd")]
    let input = {
        let mut input = input;
        if spec.drag == DragSource::CfdTable && ctx.cfd_enabled() {
            input.drag_tables = (0..input.vehicle.stages.len()).map(|k| drag_table(&rocket, ctx, k + 1).ok()).collect();
        }
        input
    };
    Ok((input, delay))
}

/// What `rocket` carries in its file (see [`Rocket::carried`]) as it should be saved now: the copy of every motor it names (from
/// `db` when the database has it, else the copy it already carried), and the carried products its sourcing still chooses.
pub fn carried_for_save(rocket: &Rocket, db: &bowshock_motors::MotorDb) -> Carried {
    let mut motors: Vec<MotorCopy> = Vec::new();
    for reference in rocket.motor_refs() {
        if motors.iter().any(|m| m.id == reference.id) {
            continue;
        }
        let copy = from_model::find_motor(db, reference)
            .map(from_model::motor_copy)
            .or_else(|| rocket.carried().motors.iter().find(|m| m.id == reference.id).cloned());
        motors.extend(copy);
    }
    let products =
        rocket.carried().products.iter().filter(|p| rocket.sourcing().values().any(|c| c.product.as_deref() == Some(p.id.as_str()))).cloned().collect();
    Carried { motors, products }
}

/// The simulation input of `spec` flown by `rocket` with `motors` (no CFD tables: those live with the session), and the ejection
/// delay it flies. What [`prepare`] builds on and what a worker thread without a [`Ctx`] calls.
pub fn prepare_rocket(rocket: Rocket, motors: &bowshock_motors::MotorDb, spec: &Spec) -> Result<(SimInput, f64), String> {
    prepare_rocket_for(rocket, motors, spec, Phase::Full)
}

/// [`prepare_rocket`] for a specific simulation [`Phase`] (used by Analyze's per-flight Dispersion).
pub(crate) fn prepare_rocket_for(mut rocket: Rocket, motors: &bowshock_motors::MotorDb, spec: &Spec, phase: Phase) -> Result<(SimInput, f64), String> {
    let mount = first_mount_of(&rocket);
    match &spec.motor {
        MotorChoice::Active => {}
        MotorChoice::Config(id) => {
            if !rocket.select_configuration(*id) {
                return Err("that configuration no longer exists".to_string());
            }
        }
        MotorChoice::Motor(motor) => {
            let mount = mount.as_ref().ok_or("the rocket has no motor mount")?;
            rocket.set_motor(rocket.active_config_id(), mount.id, Some(motor.clone())).map_err(|e| e.to_string())?;
        }
    }
    if let (Some(delay), Some(mount)) = (spec.delay, mount.as_ref()) {
        rocket.set_motor_delay(rocket.active_config_id(), mount.id, delay).map_err(|e| e.to_string())?;
    }
    let delay = mount.and_then(|m| rocket.active_configuration().slot(m.id).map(|s| s.delay)).unwrap_or(0.0);
    let input = from_model::sim_input(&rocket, motors, phase, launch_of(spec)).map_err(|e| format!("Cannot fly: {e}"))?;
    if input.vehicle.stages.iter().all(|s| s.motor.is_none()) {
        return Err("Cannot fly: no motor in the configuration".to_string());
    }
    Ok((input, delay))
}

#[cfg(feature = "cfd")]
/// The CFD drag table stage `stage` (1 is the whole rocket) flies on: the stored one when its geometry is the rocket's now.
/// `Err` says why it flies on the build-up instead; the flight corrects for the Reynolds number.
pub fn drag_table(rocket: &Rocket, ctx: &Ctx, stage: usize) -> Result<DragTable, String> {
    ctx.physics.drag_table(rocket, stage)
}

#[cfg(feature = "cfd")]
/// What to tell about `spec`'s drag source: why a stack of the rocket flies on the build-up although the CFD table was asked for,
/// or, when it does fly on the table, that the parts' drag overrides do not apply to it.
pub fn drag_note(ctx: &Ctx, spec: &Spec) -> Option<String> {
    if spec.drag != DragSource::CfdTable || !ctx.cfd_enabled() {
        return None;
    }
    let rocket = ctx.doc.rocket();
    let stages = 1..=rocket.stages().len().max(1);
    let fallback = stages.clone().find_map(|stage| drag_table(rocket, ctx, stage).err());
    // with the solved jet asked for (opt-in, DESIGN3D item 58), a stack whose table has no power-on part for the motor it flies (the table was solved before the motor changed, or
    // without the part) takes the exit area out of the base drag
    let no_jet = || {
        ctx.physics.solved_jet
            && stages.clone().any(|stage| {
                drag_table(rocket, ctx, stage).is_ok_and(|t| t.power_on.is_empty())
                    && ctx.physics.cfd_plan(stage).is_some_and(|p| p.as_ref().is_ok_and(|p| p.motor.is_some()))
            })
    };
    fallback
        .or_else(|| has_cd_override(rocket).then(|| "Cd overrides apply to Extended drag only.".to_string()))
        .or_else(|| no_jet().then(|| "The CFD table has no solved jet for this motor: while it burns the motor's exit area is taken out of the base drag. Re-solve in Analyze > CFD table.".to_string()))
}

#[cfg(feature = "cfd")]
/// Whether any part of `rocket` (a pod's included) has a drag override.
fn has_cd_override(rocket: &Rocket) -> bool {
    let radial = |r: &bowshock_model::RadialPart| {
        r.cd_override.is_some()
            || r.kind.pod_body().is_some_and(|b| b.parts().iter().any(|p| p.cd_override.is_some()) || b.radials().iter().any(|p| p.cd_override.is_some()))
    };
    rocket.parts().iter().any(|p| p.cd_override.is_some()) || rocket.radials().iter().any(radial)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_leans_into_the_wind_and_carries_the_site() {
        let launch = launch_of(&Spec::default());
        assert!((launch.angle_from_vertical - 5f64.to_radians()).abs() < 1e-12);
        assert_eq!(launch.direction, launch.wind_from);
        assert_eq!((launch.site_altitude, launch.ground_temperature, launch.wind_speed), (120.0, 288.15, 2.2));
    }

    #[test]
    fn carried_for_save_copies_db_motors_and_keeps_carried_ones() {
        let mut rocket = Rocket::from_bytes(include_bytes!("../../bowshock/assets/examples/hpr_l1_cert.bowshock")).unwrap();
        let db = bowshock_motors::MotorDb::bundled();
        let carried = carried_for_save(&rocket, &db);
        assert!(!carried.motors.is_empty());
        assert!(carried.motors.iter().all(|c| db.get(&c.id).is_some()));

        // A motor the database lacks keeps the copy the rocket already carries.
        let mount = rocket.motor_mounts()[0].id;
        let mut ghost = db.get(&carried.motors[0].id).unwrap().clone();
        ghost.id = "eng:ghost".into();
        ghost.designation = "GHOST1".into();
        rocket.set_motor(rocket.active_config_id(), mount, Some(from_model::motor_ref(&ghost))).unwrap();
        let mut had = carried.clone();
        had.motors = vec![from_model::motor_copy(&ghost)];
        rocket.set_carried(had);
        let saved = carried_for_save(&rocket, &db);
        assert!(saved.motors.iter().any(|c| c.id == "eng:ghost" && c.designation == "GHOST1"));
    }
}
