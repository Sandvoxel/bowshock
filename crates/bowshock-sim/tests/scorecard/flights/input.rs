//! Split lists and the `SimInput` built from a fixture.

use bowshock_motors::MotorDb;
use bowshock_sim::{Launch, SimInput};
use serde_json::Value;

use super::super::registry::Split;
use super::conditions::launch;
use super::dir;
use super::fixture::{headline_roughness, num, vehicle, Setting};

/// The ids of the `training` and `sealed` lists of `flights.toml`; every other flight is holdout.
#[derive(Clone, Debug, Default)]
pub struct SplitLists {
    pub training: Vec<String>,
    pub sealed: Vec<String>,
}

impl SplitLists {
    /// Reads `flights.toml` (no file: every flight is holdout).
    pub fn load() -> SplitLists {
        let path = super::super::registry::root().join("flights.toml");
        let Ok(text) = std::fs::read_to_string(&path) else { return SplitLists::default() };
        SplitLists::parse(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    pub fn parse(text: &str) -> Result<SplitLists, String> {
        let table: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
        let list = |key: &str| -> Vec<String> {
            table.get(key).and_then(toml::Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default()
        };
        Ok(SplitLists { training: list("training"), sealed: list("sealed") })
    }

    /// The split of flight `id`; a flight listed in both lists is sealed (sealed wins, so a sealed flight cannot leak through the training list).
    pub fn split_of(&self, id: &str) -> Split {
        if self.sealed.iter().any(|s| s == id) {
            Split::Sealed
        } else if self.training.iter().any(|s| s == id) {
            Split::Training
        } else {
            Split::Holdout
        }
    }
}

/// The flight input of an `ork` fixture (`ork/README.md`): the OpenRocket design imported, the flight's motor configuration selected, the motors of the catalogue plus
/// the `.eng` files the fixture names.
pub(super) fn ork_input(f: &Value, launch: &Launch, setting: Setting) -> Result<SimInput, String> {
    use bowshock_sim::from_model::{sim_input, Phase};
    let base = dir().join("ork");
    let file = f["ork"].as_str().ok_or("missing `ork`")?;
    let imp = bowshock_model::ork::import_file(base.join(file)).map_err(|e| format!("{file}: {e}"))?;
    let mut rocket = imp.rocket;
    let index = f["configuration"].as_u64().unwrap_or(0) as usize;
    let id = rocket.configurations().get(index).map(|c| c.id).ok_or_else(|| format!("{file}: no configuration {index}"))?;
    rocket.select_configuration(id);
    let mut db = MotorDb::default();
    for m in f["motors"].as_array().into_iter().flatten() {
        if let Some(eng) = m["file"].as_str() {
            db.load_eng_file(base.join(eng)).map_err(|e| format!("{eng}: {e:?}"))?;
        }
    }
    db.motors.extend(MotorDb::bundled().motors);
    let mut input = sim_input(&rocket, &db, Phase::Full, launch.clone()).map_err(|e| format!("{file}: {e}"))?;
    if setting == Setting::Headline {
        // the mass the rocket flew at, when a source states it (`flown.dry_mass_kg`: everything but the motor); the design's own mass stays in the design-setting flight
        if let Some(dry) = num(&f["flown"], "dry_mass_kg") {
            match input.vehicle.stages.as_mut_slice() {
                [stage] => stage.dry.mass = dry,
                _ => return Err(format!("{file}: `flown.dry_mass_kg` needs a single-stage rocket")),
            }
        }
        // every surface at the headline finish: body segments, fins and tube fins carry one; launch-lug bores keep the model's own constant (not a finish of the part)
        let r = headline_roughness(f);
        input.vehicle.body.iter_mut().for_each(|b| b.roughness = r);
        input.vehicle.fin_sets.iter_mut().for_each(|x| x.roughness = r);
        input.vehicle.tube_fins.iter_mut().for_each(|x| x.roughness = r);
    }
    Ok(input)
}

/// The flight input of a fixture at `setting` (see [`vehicle`], [`ork_input`]).
pub(super) fn input_of(f: &Value, launch: &Launch, db: &MotorDb, rasp: Option<&str>, setting: Setting) -> Result<SimInput, String> {
    if f["kind"] == "ork" {
        ork_input(f, launch, setting)
    } else {
        Ok(SimInput::new(vehicle(f, db, rasp, setting)?, launch.clone(), Vec::new()))
    }
}

/// The flight input of a fixture as the scorecard flies it, its launch in `SimInput::launch`. `rasp` is the text of the local RASP file for a `pending/` fixture.
pub fn input_for(f: &Value, db: &MotorDb, rasp: Option<&str>) -> Result<SimInput, String> {
    let launch = launch(f)?;
    input_of(f, &launch, db, rasp, Setting::Headline)
}
