//! Rocket operations on configurations: adding, selecting and editing them, motor slots, staging, recovery timing and ballast.

use super::{Ballast, ConfigError, ConfigId, Configuration, EventKind, MotorMount, MotorRef, MotorSlot, RecoveryTiming, StageEvent, StageTrigger};
use crate::internal::{DeployEvent, Deployment, InternalKind};
use crate::rocket::Rocket;
use crate::PartId;

/// `x`, or 0 when it is negative or not finite.
fn non_negative(x: f64) -> f64 {
    if x.is_finite() {
        x.max(0.0)
    } else {
        0.0
    }
}

impl Rocket {
    /// Every motor the document names: each configuration slot's motor, then each flight's own motor
    /// ([`FlightMotor::Motor`](crate::FlightMotor::Motor)), in that order, repeats included.
    pub fn motor_refs(&self) -> Vec<&MotorRef> {
        let slots = self.configs.iter().flat_map(|c| c.motors.iter().filter_map(|s| s.motor.as_ref()));
        let flights = self.flights.iter().filter_map(|f| match &f.motor {
            crate::flights::FlightMotor::Motor(m) => Some(m),
            _ => None,
        });
        slots.chain(flights).collect()
    }

    /// Makes every reference to the motor curve `from` (configuration slots, flights, the carried copy) name `to` instead.
    pub fn rename_motor_id(&mut self, from: &str, to: &str) {
        let slots = self.configs.iter_mut().flat_map(|c| c.motors.iter_mut().filter_map(|s| s.motor.as_mut()));
        let flights = self.flights.iter_mut().filter_map(|f| match &mut f.motor {
            crate::flights::FlightMotor::Motor(m) => Some(m),
            _ => None,
        });
        slots.chain(flights).filter(|m| m.id == from).for_each(|m| m.id = to.to_string());
        self.carried.motors.iter_mut().filter(|c| c.id == from).for_each(|c| c.id = to.to_string());
    }

    /// The copies of motor curves and catalogue products the document carries (see [`crate::Carried`]).
    pub fn carried(&self) -> &crate::carried::Carried {
        &self.carried
    }

    /// Replaces the carried copies (what a save refreshes from the motor database and the catalogue).
    pub fn set_carried(&mut self, c: crate::carried::Carried) {
        self.carried = c;
    }

    /// Every configuration, in the order they were made. There is always at least one.
    pub fn configurations(&self) -> &[Configuration] {
        &self.configs
    }

    /// The configuration with `id`.
    pub fn configuration(&self, id: ConfigId) -> Option<&Configuration> {
        self.configs.iter().find(|c| c.id == id)
    }

    /// Id of the active configuration (the one being flown and shown in the status strip).
    pub fn active_config_id(&self) -> ConfigId {
        self.active_config
    }

    /// The active configuration.
    pub fn active_configuration(&self) -> &Configuration {
        self.configs.iter().find(|c| c.id == self.active_config).unwrap_or(&self.configs[0])
    }

    /// Adds an empty configuration (no motors) named `name` (empty: named after its motors) and returns its id. It does not
    /// become active; see [`select_configuration`](Self::select_configuration).
    pub fn add_configuration(&mut self, name: impl Into<String>) -> ConfigId {
        let id = self.next_config_id;
        self.next_config_id += 1;
        self.configs.push(Configuration::new(id, name));
        id
    }

    /// Copies configuration `id` and returns the copy's id; a named one gets `" copy"` appended. The copy does not become active.
    pub fn duplicate_configuration(&mut self, id: ConfigId) -> Option<ConfigId> {
        let mut copy = self.configuration(id)?.clone();
        copy.id = self.next_config_id;
        self.next_config_id += 1;
        if !copy.name.is_empty() {
            copy.name.push_str(" copy");
        }
        let id = copy.id;
        self.configs.push(copy);
        Some(id)
    }

    /// Removes configuration `id`, returning it. The last configuration cannot be removed. Removing the active one activates
    /// its neighbour.
    pub fn remove_configuration(&mut self, id: ConfigId) -> Result<Configuration, ConfigError> {
        let i = self.configs.iter().position(|c| c.id == id).ok_or(ConfigError::NoSuchConfig)?;
        if self.configs.len() == 1 {
            return Err(ConfigError::LastConfiguration);
        }
        let removed = self.configs.remove(i);
        if self.active_config == id {
            self.active_config = self.configs[i.min(self.configs.len() - 1)].id;
        }
        Ok(removed)
    }

    /// Renames configuration `id` (an empty name means "named after the motors"). Returns whether it exists.
    pub fn rename_configuration(&mut self, id: ConfigId, name: impl Into<String>) -> bool {
        match self.configs.iter_mut().find(|c| c.id == id) {
            Some(c) => {
                c.name = name.into();
                true
            }
            None => false,
        }
    }

    /// Makes `id` the active configuration. Returns whether it exists.
    pub fn select_configuration(&mut self, id: ConfigId) -> bool {
        let exists = self.configuration(id).is_some();
        if exists {
            self.active_config = id;
        }
        exists
    }

    fn config_mut(&mut self, id: ConfigId) -> Result<&mut Configuration, ConfigError> {
        self.configs.iter_mut().find(|c| c.id == id).ok_or(ConfigError::NoSuchConfig)
    }

    /// The slot of configuration `config` for `mount`, created empty if missing.
    fn slot_mut(&mut self, config: ConfigId, mount: PartId) -> Result<&mut MotorSlot, ConfigError> {
        if !self.motor_mounts().iter().any(|m| m.id == mount) {
            return Err(ConfigError::NotAMotorMount);
        }
        let c = self.config_mut(config)?;
        let i = match c.motors.iter().position(|s| s.mount == mount) {
            Some(i) => i,
            None => {
                c.motors.push(MotorSlot::empty(mount));
                c.motors.len() - 1
            }
        };
        Ok(&mut c.motors[i])
    }

    /// Puts `motor` (or none) in `mount` for configuration `config`. Another motor forgets the supplied delay recorded for the
    /// last one (see [`MotorSlot::shipped`]).
    pub fn set_motor(&mut self, config: ConfigId, mount: PartId, motor: Option<MotorRef>) -> Result<(), ConfigError> {
        let slot = self.slot_mut(config, mount)?;
        if slot.motor != motor {
            slot.shipped = None;
        }
        slot.motor = motor;
        Ok(())
    }

    /// Sets the ejection delay of the motor in `mount` (`f64::INFINITY` plugs it); the supplied delay is kept ([`MotorSlot::drilled`]).
    pub fn set_motor_delay(&mut self, config: ConfigId, mount: PartId, delay: f64) -> Result<(), ConfigError> {
        self.slot_mut(config, mount)?.delay = delay;
        Ok(())
    }

    /// Records the delay (s) the motor in `mount` was supplied with; `None` or a non-positive or non-finite value forgets it
    /// (see [`MotorSlot::shipped`]). The firing delay does not change.
    pub fn set_motor_shipped(&mut self, config: ConfigId, mount: PartId, shipped: Option<f64>) -> Result<(), ConfigError> {
        self.slot_mut(config, mount)?.shipped = shipped.filter(|s| s.is_finite() && *s > 0.0);
        Ok(())
    }

    /// Sets a staging event of configuration `config` (a negative or non-finite delay or altitude becomes 0). Refused with
    /// [`ConfigError::InvalidTrigger`] for a separation that waits for a separation.
    pub fn set_stage_event(&mut self, config: ConfigId, event: StageEvent) -> Result<(), ConfigError> {
        if !event.trigger.valid_for(event.kind) {
            return Err(ConfigError::InvalidTrigger);
        }
        let event = StageEvent {
            delay: non_negative(event.delay),
            trigger: match event.trigger {
                StageTrigger::Altitude(h) => StageTrigger::Altitude(non_negative(h)),
                other => other,
            },
            tilt_lockout: event.tilt_lockout.filter(|a| a.is_finite() && event.kind == EventKind::Ignition).map(|a| a.clamp(0.0, std::f64::consts::PI)),
            ..event
        };
        let c = self.config_mut(config)?;
        match c.events.iter_mut().find(|e| e.stage == event.stage && e.kind == event.kind) {
            Some(entry) => *entry = event,
            None => c.events.push(event),
        }
        Ok(())
    }

    /// The deployment of recovery device `part` in configuration `config`: the configuration's own if it has one, else the
    /// part's. `None` if either does not exist or the part is not a parachute or streamer.
    pub fn deployment(&self, config: ConfigId, part: PartId) -> Option<Deployment> {
        let own = match self.internal(part)?.kind {
            InternalKind::Parachute { deploy, .. } | InternalKind::Streamer { deploy, .. } => deploy,
            _ => return None,
        };
        Some(self.configuration(config)?.deployment(part).unwrap_or(own))
    }

    /// [`deployment`](Self::deployment) in the active configuration.
    pub fn active_deployment(&self, part: PartId) -> Option<Deployment> {
        self.deployment(self.active_config, part)
    }

    /// Gives recovery device `part` the deployment `deploy` in configuration `config` only (the part's own value is the default
    /// of the others). A negative or non-finite delay (or altitude) becomes 0.
    pub fn set_deployment(&mut self, config: ConfigId, part: PartId, deploy: Deployment) -> Result<(), ConfigError> {
        if !matches!(self.internal(part).map(|p| &p.kind), Some(InternalKind::Parachute { .. } | InternalKind::Streamer { .. })) {
            return Err(ConfigError::NotARecoveryDevice);
        }
        let deploy = Deployment {
            delay: non_negative(deploy.delay),
            event: match deploy.event {
                DeployEvent::Altitude(h) => DeployEvent::Altitude(non_negative(h)),
                DeployEvent::SpeedBelow(v) => DeployEvent::SpeedBelow(non_negative(v)),
                DeployEvent::TiltAbove(a) => DeployEvent::TiltAbove(non_negative(a).min(std::f64::consts::PI)),
                other => other,
            },
        };
        let c = self.config_mut(config)?;
        match c.recovery.iter_mut().find(|r| r.part == part) {
            Some(entry) => entry.deploy = deploy,
            None => c.recovery.push(RecoveryTiming { part, deploy }),
        }
        Ok(())
    }

    /// Sets (or with `None` removes) the ballast of configuration `config`. A mass that is not positive removes it; the
    /// station is kept within the rocket.
    pub fn set_ballast(&mut self, config: ConfigId, ballast: Option<Ballast>) -> Result<(), ConfigError> {
        let length = self.length();
        let c = self.config_mut(config)?;
        c.ballast = ballast
            .filter(|b| b.mass.is_finite() && b.mass > 0.0)
            .map(|b| Ballast { mass: b.mass, station: if b.station.is_finite() { b.station.clamp(0.0, length) } else { 0.0 } });
        Ok(())
    }

    /// Display name of configuration `id`: its name, or the motors in firing order (aft-most mount first) like
    /// `"I284W → H128W"` or `"3× H128W"`; `"No motor"` if it has none.
    pub fn configuration_name(&self, id: ConfigId) -> Option<String> {
        let c = self.configuration(id)?;
        if !c.name.is_empty() {
            return Some(c.name.clone());
        }
        let mounts = self.motor_mounts();
        let mut motors: Vec<(f64, String)> = c
            .motors
            .iter()
            .filter_map(|s| {
                let label = s.fitted_label()?;
                let mount = mounts.iter().find(|m| m.id == s.mount);
                Some((mount.map_or(0.0, |m| m.fore_station), mount.map_or_else(|| label.clone(), |m| m.labelled(&label))))
            })
            .collect();
        motors.sort_by(|a, b| b.0.total_cmp(&a.0));
        Some(if motors.is_empty() { "No motor".to_string() } else { motors.iter().map(|m| m.1.as_str()).collect::<Vec<_>>().join(" → ") })
    }

    /// The motor mounts (inner tubes with `motor_mount`) of the core and of pods, fore to aft. A pod's mount stands for one
    /// motor per pod copy ([`MotorMount::copies`]) and is left out of the stages.
    pub fn motor_mounts(&self) -> Vec<MotorMount> {
        let mut mounts: Vec<MotorMount> = self
            .internals
            .iter()
            .chain(self.pod_internals())
            .filter_map(|p| {
                let InternalKind::InnerTube { outer_diameter, thickness, length, motor_mount: true, overhang } = p.kind else {
                    return None;
                };
                let fore = self.part_station(p.parent)? + p.offset;
                let pod = self.pod_of(p.parent);
                Some(MotorMount {
                    id: p.id,
                    parent: p.parent,
                    fore_station: fore,
                    aft_station: fore + length,
                    overhang,
                    motor_aft_station: fore + length + overhang,
                    inner_diameter: (outer_diameter - 2.0 * thickness).max(0.0),
                    length,
                    blocked: self.mount_blocked(p.id),
                    ahead: self.mount_ahead(p.id),
                    pod: pod.map(|p| p.id),
                    copies: pod.map_or(1, |p| p.count.max(1)),
                    outer_diameter,
                    cluster: p.cluster_of(),
                })
            })
            .collect();
        mounts.sort_by(|a, b| a.fore_station.total_cmp(&b.fore_station).then(a.id.cmp(&b.id)));
        mounts
    }

    /// Drops motor slots whose mount is no longer a motor mount.
    pub(crate) fn prune_configs(&mut self) {
        let mounts: Vec<PartId> = self.internals.iter().chain(self.pod_internals()).filter(|p| p.kind.is_motor_mount()).map(|p| p.id).collect();
        for c in &mut self.configs {
            c.motors.retain(|s| mounts.contains(&s.mount));
        }
        let devices: Vec<PartId> = self
            .internals
            .iter()
            .chain(self.pod_internals())
            .filter(|p| matches!(p.kind, InternalKind::Parachute { .. } | InternalKind::Streamer { .. }))
            .map(|p| p.id)
            .collect();
        for c in &mut self.configs {
            c.recovery.retain(|r| devices.contains(&r.part));
        }
    }
}
