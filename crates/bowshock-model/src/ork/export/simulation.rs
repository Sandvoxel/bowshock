//! The document's flights as stored OpenRocket simulations.

use super::Writer;
use crate::flights::{FlightDef, FlightMotor, Turbulence};

/// ISA temperature at `h` m (troposphere), K.
fn isa_temperature(h: f64) -> f64 {
    288.15 - 0.0065 * h.min(11_000.0)
}

/// ISA pressure at `h` m (troposphere), Pa.
fn isa_pressure(h: f64) -> f64 {
    101_325.0 * (1.0 - 0.0065 * h.min(11_000.0) / 288.15).powf(5.255_88)
}

impl Writer<'_, '_> {
    pub(super) fn simulations(&mut self) {
        let core = self.core;
        if core.flights().is_empty() {
            return;
        }
        self.x.open("simulations", &[]);
        for f in core.flights() {
            self.simulation(f);
        }
        self.x.close("simulations");
    }

    fn simulation(&mut self, f: &FlightDef) {
        let c = &f.conditions;
        let config = match &f.motor {
            FlightMotor::Config(id) if self.cfg_ids.iter().any(|x| x.0 == *id) => *id,
            FlightMotor::Motor(m) => {
                self.warn(format!("flight \"{}\" flies {} in the first mount: OpenRocket flies the active configuration", f.name, m.designation));
                self.core.active_config_id()
            }
            _ => self.core.active_config_id(),
        };
        if f.delay.is_some() {
            self.warn(format!("flight \"{}\": a delay set on the flight is not written (the motor's own is)", f.name));
        }
        if !c.wind_levels.is_empty() {
            self.warn(format!("flight \"{}\": the wind profile is written as its mean wind only", f.name));
        }
        if c.air_start.is_some() {
            self.warn(format!(
                "flight \"{}\": a start in the air (altitude and speed) is not written: an OpenRocket simulation always leaves the launch rod. An upper stage's air start is its ignition event and delay in the motor mount, which are written",
                f.name
            ));
        }
        self.x.open("simulation", &[("status", "outdated")]);
        self.x.leaf("name", &f.name);
        self.x.leaf("simulator", "RK4Simulator");
        self.x.leaf("calculator", "BarrowmanCalculator");
        self.x.open("conditions", &[]);
        let id = self.cfg(config);
        self.x.leaf("configid", &id);
        self.x.num("launchrodlength", c.rail_length);
        self.x.num("launchrodangle", c.launch_angle.to_degrees());
        self.x.num("launchroddirection", 90.0);
        self.x.num("windaverage", c.wind_speed);
        self.x.num(
            "windturbulence",
            match c.turbulence {
                Turbulence::Off => 0.0,
                Turbulence::Low => 0.05,
                Turbulence::Medium => 0.1,
                Turbulence::High => 0.2,
            },
        );
        self.x.num("launchaltitude", c.site_altitude);
        let (lat, lon) = c.location.map_or((45.0, 0.0), |l| (l.latitude, l.longitude));
        self.x.num("launchlatitude", lat);
        self.x.num("launchlongitude", lon);
        self.x.leaf("geodeticmethod", "spherical");
        if (c.temperature - isa_temperature(c.site_altitude)).abs() < 0.05 {
            self.x.empty("atmosphere", &[("model", "isa")]);
        } else {
            self.x.open("atmosphere", &[("model", "extendedisa")]);
            self.x.num("basetemperature", c.temperature);
            self.x.num("basepressure", isa_pressure(c.site_altitude));
            self.x.close("atmosphere");
        }
        self.x.num("timestep", 0.05);
        self.x.close("conditions");
        self.x.close("simulation");
    }
}
