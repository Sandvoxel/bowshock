//! What the inspector's fields do to the rocket: pure edits of a `&mut Rocket`, wrapped by the update step in `Document::edit`.
//! Geometry goes through `Rocket::set_dim`, so a field and a viewport handle never disagree; other fields are [`Field`] variants.

use bowshock_model::{
    Bulkhead, ClusterLayout, Cup, DeployEvent, Deployment, Dim, EventKind, FinSection, FinTab, Finish, Hole, InternalKind, MassRole, MotorCluster, PartId,
    Rocket, StageEvent, StageTrigger,
};

/// Most a shroud-line count may be.
const MAX_LINES: f64 = 64.0;
/// Altitude a parachute is given when its trigger is switched to an altitude (500 ft, a typical main deployment).
pub const DEFAULT_DEPLOY_ALTITUDE: f64 = 152.4;
/// Altitude a staging event is given when its trigger is switched to an altitude (100 m).
pub const DEFAULT_STAGE_ALTITUDE: f64 = 100.0;
/// Smallest diameter, length or width an edited recovery or mass part may be given, metres.
const MIN_SIZE: f64 = 0.001;
/// Largest sweep angle a typed value may give, so `tan` stays finite.
const MAX_SWEEP_ANGLE: f64 = 85.0 * std::f64::consts::PI / 180.0;

/// One numeric field of the inspector.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Field {
    /// A dimension of the part, edited with `Rocket::set_dim`. `Dim::Position` is the offset from the chosen anchor.
    Dim(Dim),
    /// A trapezoidal fin's sweep angle: derived from the sweep length and the span, and typing it sets the sweep.
    SweepAngle,
    /// An axial part's inner diameter: derived from the diameter and the wall, and typing it sets the wall.
    BoreDiameter,
    /// An internal part's diameter that may follow its parent (`AUTO`): a ring's outer, a bulkhead's,
    /// a coupler's, a packed bundle's or a mass component's. Typing makes it explicit.
    AutoDiameter,
    /// A parachute's canopy diameter.
    CanopyDiameter,
    /// A parachute's or streamer's drag coefficient.
    Cd,
    /// A parachute's shroud-line count.
    LineCount,
    /// A parachute's shroud-line length.
    LineLength,
    /// A streamer's length.
    StreamerLength,
    /// A streamer's width.
    StreamerWidth,
    /// A shock cord's deployed length.
    CordLength,
    /// A mass component's mass (the part's mass itself, not an override).
    MassValue,
    /// The altitude a recovery device waits for, in the active configuration.
    DeployAltitude,
    /// The altitude at which the joint aft of the selected airframe part separates with no canopy (drogueless dual deploy).
    SeparationAltitude,
    /// The air speed below which a recovery device deploys on descent, in the active configuration.
    DeploySpeed,
    /// The tilt from vertical past which a recovery device deploys, in the active configuration.
    DeployTilt,
    /// An ignition's tilt lockout of stage `n` (`Stage::index`), in the active configuration.
    TiltLockout(usize),
    /// The delay after a recovery device's trigger, in the active configuration.
    DeployDelay,
    /// The length of the short switch band a bay coupler sits in (the band's own length, edited from the coupler).
    BandLength,
    /// The mass override.
    MassOverride,
    /// The drag coefficient override (on the rocket's reference area).
    CdOverride,
    /// The CG override, metres behind the part's fore face.
    CgOverride,
    /// The roughness of a part's custom finish (SI: metres; shown in µm, or mil in an inch system).
    Roughness,
    /// A fin group's own shear modulus for the flutter estimate, in GPa (a plain number: the document keeps it in Pa).
    ShearModulus,
    /// A fin group's through-the-wall tab: how deep it reaches below the root.
    TabHeight,
    /// A fin group's tab length along the root.
    TabLength,
    /// A fin group's tab position: its fore edge from the root's leading edge.
    TabPosition,
    /// A fin group's hexagonal section: the length of each wedge as a fraction of the chord (shown in percent).
    WedgeLength,
    /// The active configuration's ejection delay of a motor mount.
    EjectionDelay,
    /// The delay the active configuration's motor in a mount was supplied with (what is drilled down from); resetting it goes
    /// back to the motor database's.
    ShippedDelay,
    /// The active configuration's delay after the trigger of a staging event: the separation of stage `n` or the ignition of
    /// stage `n` (`Stage::index`).
    StageDelay(usize, EventKind),
    /// The altitude of the active configuration's altitude trigger for a staging event.
    StageAltitude(usize, EventKind),
    /// How many tubes (motors) a motor mount's cluster has.
    ClusterCount,
    /// The pitch of a motor mount's cluster, in tube diameters.
    ClusterSpacing,
    /// The turn of a motor mount's cluster about the axis.
    ClusterRotation,
}

impl Field {
    /// The label of the undo step an edit of this field makes.
    pub fn undo_label(self) -> String {
        let what = match self {
            Field::Dim(d) => d.label().to_lowercase(),
            Field::SweepAngle => "sweep angle".into(),
            Field::BoreDiameter => "inner diameter".into(),
            Field::AutoDiameter => "diameter".into(),
            Field::CanopyDiameter => "canopy diameter".into(),
            Field::Cd => "drag coefficient".into(),
            Field::LineCount => "line count".into(),
            Field::LineLength => "line length".into(),
            Field::StreamerLength => "streamer length".into(),
            Field::StreamerWidth => "streamer width".into(),
            Field::CordLength => "cord length".into(),
            Field::BandLength => "band length".into(),
            Field::MassValue | Field::MassOverride => "mass".into(),
            Field::CdOverride => "drag".into(),
            Field::DeployAltitude => "deploy altitude".into(),
            Field::SeparationAltitude => "separation altitude".into(),
            Field::DeployDelay => "deploy delay".into(),
            Field::DeploySpeed => "deploy speed".into(),
            Field::DeployTilt => "deploy tilt".into(),
            Field::TiltLockout(_) => "tilt lockout".into(),
            Field::CgOverride => "CG".into(),
            Field::ShearModulus => "shear modulus".into(),
            Field::Roughness => "roughness".into(),
            Field::TabHeight => "tab height".into(),
            Field::TabLength => "tab length".into(),
            Field::TabPosition => "tab position".into(),
            Field::WedgeLength => "wedge length".into(),
            Field::EjectionDelay => "ejection delay".into(),
            Field::ShippedDelay => "supplied delay".into(),
            Field::StageDelay(_, EventKind::Separation) => "separation delay".into(),
            Field::StageDelay(_, EventKind::Ignition) => "ignition delay".into(),
            Field::StageAltitude(_, EventKind::Separation) => "separation altitude".into(),
            Field::StageAltitude(_, EventKind::Ignition) => "ignition altitude".into(),
            Field::ClusterCount => "cluster count".into(),
            Field::ClusterSpacing => "cluster spacing".into(),
            Field::ClusterRotation => "cluster rotation".into(),
        };
        format!("Edit {what}")
    }

    /// The widget id of the field, so a request to focus a dimension finds it. `Span` and `Height` are one field.
    pub fn key(self) -> String {
        match self {
            Field::Dim(Dim::Span | Dim::Height) => "insp:Height".into(),
            Field::Dim(d) => format!("insp:{d:?}"),
            Field::AutoDiameter => "insp:Diameter".into(),
            other => format!("insp:{other:?}"),
        }
    }
}

/// The widget id key of the field that edits `dim` on a part (see [`Field::key`]). `Diameter` is the auto diameter of an
/// internal part too, so the key is the same.
pub fn focus_key(dim: Dim) -> String {
    Field::Dim(dim).key()
}

/// What an edit did.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Applied {
    /// The rocket was edited (the field exists on this part and the value was usable).
    pub done: bool,
    /// Why the value was limited, if it was ("MINIMUM LENGTH").
    pub limited: Option<&'static str>,
}

impl Applied {
    fn yes(limited: Option<&'static str>) -> Applied {
        Applied { done: true, limited }
    }

    fn no() -> Applied {
        Applied::default()
    }

    fn flag(done: bool) -> Applied {
        Applied { done, limited: None }
    }
}

/// Applies `value` (SI) to `field` of part `id`, editing the group's own value of a radial part's field.
pub fn apply(r: &mut Rocket, id: PartId, field: Field, value: f64) -> Applied {
    apply_copy(r, id, usize::MAX, field, value)
}

/// Applies `value` (SI) to `field` of part `id` as seen from copy `copy` of a radial group: a field that copy has unlinked
/// (*Unlink for this fin*) sets the copy's own value, every other field the group's. (`usize::MAX` is no copy.)
pub fn apply_copy(r: &mut Rocket, id: PartId, copy: usize, field: Field, value: f64) -> Applied {
    if !value.is_finite() {
        return Applied::no();
    }
    match field {
        Field::Dim(dim) => match r.set_instance_dim(id, copy, dim, value) {
            Some(edit) => Applied::yes(edit.limited),
            None => Applied::no(),
        },
        Field::SweepAngle => {
            let Some(span) = r.instance_dim(id, copy, Dim::Span) else {
                return Applied::no();
            };
            let angle = value.clamp(-MAX_SWEEP_ANGLE, MAX_SWEEP_ANGLE);
            let limited = (angle != value).then_some("SWEEP ANGLE LIMIT 85°");
            match r.set_instance_dim(id, copy, Dim::Sweep, span * angle.tan()) {
                Some(edit) => Applied::yes(limited.or(edit.limited)),
                None => Applied::no(),
            }
        }
        Field::BoreDiameter => {
            let outer = match r.part(id) {
                Some(p) => Some(p.kind.fore_diameter().max(p.kind.aft_diameter())),
                None => r.dim(id, Dim::Diameter),
            };
            let Some(outer) = outer else {
                return Applied::no();
            };
            match r.set_dim(id, Dim::Wall, (outer - value) / 2.0) {
                Some(edit) => Applied::yes(edit.limited),
                None => Applied::no(),
            }
        }
        Field::BandLength => match super::bay::band_of(r, id).map(|band| r.set_dim(band, Dim::Length, value)) {
            Some(Some(edit)) => Applied::yes(edit.limited),
            _ => Applied::no(),
        },
        Field::AutoDiameter => Applied::flag(set_auto_diameter(r, id, Some(value))),
        Field::MassOverride => Applied::flag(r.set_mass_override(id, Some(value))),
        Field::CdOverride => Applied::flag(r.set_cd_override(id, Some(value))),
        Field::CgOverride => Applied::flag(r.set_cg_override(id, Some(value))),
        Field::ShearModulus => Applied::flag(r.set_fin_shear_modulus(id, Some(value * 1.0e9))),
        Field::Roughness => Applied::flag(r.set_finish(id, Finish::custom(value))),
        Field::TabHeight | Field::TabLength | Field::TabPosition => {
            let Some(tab) = r.radial(id).and_then(|fin| fin.tab) else {
                return Applied::no();
            };
            let v = value.max(0.0);
            let tab = match field {
                Field::TabHeight => FinTab { height: v, ..tab },
                Field::TabLength => FinTab { length: v, ..tab },
                _ => FinTab { position: v, ..tab },
            };
            Applied::flag(r.set_fin_tab(id, Some(tab)))
        }
        Field::WedgeLength => {
            if !matches!(r.radial(id).map(|fin| fin.cross_section), Some(FinSection::Hexagonal(_))) {
                return Applied::no();
            }
            let fraction = FinSection::clamp_wedge_fraction(value);
            let limited = (fraction != value).then_some("WEDGE LENGTH LIMIT 1–50 %");
            if r.set_fin_section(id, FinSection::Hexagonal(fraction)) {
                Applied::yes(limited)
            } else {
                Applied::no()
            }
        }
        Field::EjectionDelay => {
            let config = r.active_config_id();
            Applied::flag(r.set_motor_delay(config, id, value.max(0.0)).is_ok())
        }
        Field::ShippedDelay => {
            let config = r.active_config_id();
            Applied::flag(value > 0.0 && r.set_motor_shipped(config, id, Some(value)).is_ok())
        }
        Field::StageDelay(stage, kind) => Applied::flag(edit_stage_event(r, stage, kind, |e| e.delay = value.max(0.0))),
        Field::StageAltitude(stage, kind) => Applied::flag(edit_stage_event(r, stage, kind, |e| e.trigger = StageTrigger::Altitude(value.max(0.0)))),
        Field::DeployAltitude => Applied::flag(edit_deployment(r, id, |d| d.event = DeployEvent::Altitude(value.max(0.0)))),
        Field::SeparationAltitude => {
            let next = r.index_of(id).and_then(|i| r.parts().get(i + 1)).map(|p| p.id);
            Applied::flag(next.is_some_and(|next| r.set_joint_separation(next, Some(DeployEvent::Altitude(value.max(0.0))))))
        }
        Field::DeployDelay => Applied::flag(edit_deployment(r, id, |d| d.delay = value.max(0.0))),
        Field::DeploySpeed => Applied::flag(edit_deployment(r, id, |d| d.event = DeployEvent::SpeedBelow(value.max(0.0)))),
        Field::DeployTilt => Applied::flag(edit_deployment(r, id, |d| d.event = DeployEvent::TiltAbove(value.clamp(0.0, std::f64::consts::PI)))),
        Field::TiltLockout(stage) => {
            Applied::flag(edit_stage_event(r, stage, EventKind::Ignition, |e| e.tilt_lockout = Some(value.clamp(0.0, std::f64::consts::PI))))
        }
        Field::ClusterCount | Field::ClusterSpacing | Field::ClusterRotation => Applied::flag(edit_cluster(r, id, field, value)),
        other => Applied::flag(edit_internal(r, id, other, value)),
    }
}

/// The drag coefficient of part `id` (summed over copies) at Mach 0.3, sea level, zero angle of attack, motor off: where an
/// override starts. `None` when the rocket cannot be built for the sim or the part has no aerodynamics.
pub fn computed_cd(r: &Rocket, motors: &bowshock_motors::MotorDb, id: PartId) -> Option<f64> {
    use bowshock_sim::from_model::{vehicle, Phase};
    const MACH: f64 = 0.3;
    let mut ids = vec![id];
    if let Some(body) = r.radial(id).and_then(|p| p.kind.pod_body()) {
        ids.extend(body.parts().iter().map(|p| p.id).chain(body.radials().iter().map(|p| p.id)));
    }
    let v = vehicle(r, motors, Phase::Full).ok()?;
    let air = bowshock_sim::Atmosphere::standard().at_msl(0.0);
    let re = MACH * air.speed_of_sound * air.density / air.viscosity;
    let comps = bowshock_sim::Aero::new(&v).components(MACH, re, None, 0.0);
    let mine: Vec<f64> = comps.iter().filter(|c| c.part.is_some_and(|p| ids.contains(&p))).map(|c| c.drag.total).collect();
    (!mine.is_empty()).then(|| mine.iter().sum())
}

/// The recovery and mass fields: they change the internal part's kind.
fn edit_internal(r: &mut Rocket, id: PartId, field: Field, value: f64) -> bool {
    let Some(mut kind) = r.internal(id).map(|p| p.kind.clone()) else {
        return false;
    };
    let size = value.max(MIN_SIZE);
    let changed = match (&mut kind, field) {
        (InternalKind::Parachute { diameter, .. }, Field::CanopyDiameter) => {
            *diameter = size;
            true
        }
        (InternalKind::Parachute { cd, .. } | InternalKind::Streamer { cd, .. }, Field::Cd) => {
            *cd = value.clamp(0.05, 3.0);
            true
        }
        (InternalKind::Parachute { line_count, .. }, Field::LineCount) => {
            *line_count = value.round().clamp(0.0, MAX_LINES) as u32;
            true
        }
        (InternalKind::Parachute { line_length, .. }, Field::LineLength) => {
            *line_length = value.max(0.0);
            true
        }
        (InternalKind::Streamer { length, .. }, Field::StreamerLength) => {
            *length = size;
            true
        }
        (InternalKind::Streamer { width, .. }, Field::StreamerWidth) => {
            *width = size;
            true
        }
        (InternalKind::ShockCord { length, .. }, Field::CordLength) => {
            *length = size;
            true
        }
        (InternalKind::MassComponent { mass, .. }, Field::MassValue) => {
            *mass = value.max(0.0);
            true
        }
        _ => false,
    };
    changed && r.set_internal_kind(id, kind)
}

/// The motors a cluster starts with when a layout is picked for a lone tube: two in a row, three in a ring, a middle one and three round it in a
/// star, a 2 x 2 grid.
fn default_cluster_count(layout: ClusterLayout) -> u8 {
    match layout {
        ClusterLayout::Row => 2,
        ClusterLayout::Ring => 3,
        ClusterLayout::Star => 4,
        ClusterLayout::Grid => 4,
    }
}

/// Makes inner tube `id` a lone tube (`None`) or a cluster of `layout`, keeping the count, spacing and rotation it has when it already is one
/// (a new cluster starts at the layout's default count, touching, unturned).
pub fn set_cluster_layout(r: &mut Rocket, id: PartId, layout: Option<ClusterLayout>) -> bool {
    let cluster = layout.map(|layout| match r.cluster(id) {
        Some(c) => MotorCluster { layout, ..c },
        None => MotorCluster::new(layout, default_cluster_count(layout)),
    });
    r.cluster(id) != cluster && r.set_cluster(id, cluster)
}

/// The cluster fields: the count (two to [`MAX_CLUSTER`](bowshock_model::MAX_CLUSTER)), the pitch (at least touching) and the turn.
fn edit_cluster(r: &mut Rocket, id: PartId, field: Field, value: f64) -> bool {
    let Some(mut cluster) = r.cluster(id) else {
        return false;
    };
    match field {
        Field::ClusterCount => cluster.count = value.round().clamp(2.0, f64::from(bowshock_model::MAX_CLUSTER)) as u8,
        Field::ClusterSpacing => cluster.spacing = value,
        _ => cluster.rotation = value,
    }
    r.cluster(id) != Some(cluster) && r.set_cluster(id, Some(cluster))
}

/// Sets (or with `None` resets to automatic) the diameter that may follow the parent: a ring's outer, a
/// bulkhead's, a coupler's, a parachute's packed bundle's, a mass component's. Returns whether the part has one.
pub fn set_auto_diameter(r: &mut Rocket, id: PartId, value: Option<f64>) -> bool {
    let Some(mut kind) = r.internal(id).map(|p| p.kind.clone()) else {
        return false;
    };
    let value = value.map(|v| v.max(MIN_SIZE));
    match &mut kind {
        InternalKind::Bulkhead(Bulkhead { outer_diameter: d, .. })
        | InternalKind::Coupler { outer_diameter: d, .. }
        | InternalKind::Parachute { packed_diameter: d, .. }
        | InternalKind::MassComponent { diameter: d, .. } => *d = value,
        _ => return false,
    }
    r.set_internal_kind(id, kind)
}

/// Makes a centering ring's hole follow the tube it sits on again.
pub fn reset_inner_diameter(r: &mut Rocket, id: PartId) -> bool {
    let Some(mut kind) = r.internal(id).map(|p| p.kind.clone()) else {
        return false;
    };
    match &mut kind {
        InternalKind::Bulkhead(b) => b.hole = Hole::Auto,
        _ => return false,
    }
    r.set_internal_kind(id, kind)
}

/// Makes a cup's depth one outer diameter of its mount again.
pub fn reset_cup_depth(r: &mut Rocket, id: PartId) -> bool {
    let Some(mut kind) = r.internal(id).map(|p| p.kind.clone()) else {
        return false;
    };
    match &mut kind {
        InternalKind::Bulkhead(b) => b.cup = Cup::Auto,
        _ => return false,
    }
    r.set_internal_kind(id, kind)
}

/// Which trigger a recovery device waits for, without the altitude.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// At apogee.
    Apogee,
    /// On descent through an altitude.
    Altitude,
    /// With the motor's ejection charge.
    Ejection,
    /// After launch (the delay is the time from launch).
    Launch,
    /// On descent once the air speed falls below a value.
    SpeedBelow,
    /// Once the rocket tilts past an angle from vertical.
    TiltAbove,
}

/// Air speed a parachute is given when its trigger is switched to a speed (20 m/s, a typical drogue-to-main hand-off).
pub const DEFAULT_DEPLOY_SPEED: f64 = 20.0;
/// Tilt a parachute is given when its trigger is switched to a tilt (30°).
pub const DEFAULT_DEPLOY_TILT: f64 = 30.0 * std::f64::consts::PI / 180.0;

impl Trigger {
    /// Every trigger, in menu order.
    pub const ALL: [Trigger; 6] = [Trigger::Ejection, Trigger::Apogee, Trigger::Altitude, Trigger::Launch, Trigger::SpeedBelow, Trigger::TiltAbove];

    /// Display name.
    pub fn name(self) -> &'static str {
        match self {
            Trigger::Apogee => "Apogee",
            Trigger::Altitude => "Altitude",
            Trigger::Ejection => "Motor ejection",
            Trigger::Launch => "Time from launch",
            Trigger::SpeedBelow => "Below speed…",
            Trigger::TiltAbove => "Tilt above…",
        }
    }

    /// The trigger of `event`.
    pub fn of(event: DeployEvent) -> Trigger {
        match event {
            DeployEvent::Apogee => Trigger::Apogee,
            DeployEvent::Altitude(_) => Trigger::Altitude,
            DeployEvent::Ejection => Trigger::Ejection,
            DeployEvent::TimeFromLaunch => Trigger::Launch,
            DeployEvent::SpeedBelow(_) => Trigger::SpeedBelow,
            DeployEvent::TiltAbove(_) => Trigger::TiltAbove,
        }
    }
}

/// Applies `change` to the deployment of recovery device `id` in the active configuration (starting from what it has now: the
/// configuration's own, else the part's) and stores the result with the configuration.
fn edit_deployment(r: &mut Rocket, id: PartId, change: impl FnOnce(&mut Deployment)) -> bool {
    let Some(mut deploy) = r.active_deployment(id) else {
        return false;
    };
    change(&mut deploy);
    let config = r.active_config_id();
    r.set_deployment(config, id, deploy).is_ok()
}

/// Applies `change` to the active configuration's staging event `kind` of `stage` (starting from what it has now, the default
/// when it says nothing) and stores the result.
fn edit_stage_event(r: &mut Rocket, stage: usize, kind: EventKind, change: impl FnOnce(&mut StageEvent)) -> bool {
    let config = r.active_config_id();
    let mut event = r.active_configuration().event(stage, kind);
    change(&mut event);
    r.set_stage_event(config, event).is_ok()
}

/// Switches a recovery device's trigger in the active configuration, keeping its delay (an altitude trigger starts at
/// [`DEFAULT_DEPLOY_ALTITUDE`], or the altitude it already had).
pub fn set_trigger(r: &mut Rocket, id: PartId, trigger: Trigger) -> bool {
    edit_deployment(r, id, |deploy| {
        deploy.event = match (trigger, deploy.event) {
            (Trigger::Apogee, _) => DeployEvent::Apogee,
            (Trigger::Ejection, _) => DeployEvent::Ejection,
            (Trigger::Launch, _) => DeployEvent::TimeFromLaunch,
            (Trigger::Altitude, DeployEvent::Altitude(h)) => DeployEvent::Altitude(h),
            (Trigger::Altitude, _) => DeployEvent::Altitude(DEFAULT_DEPLOY_ALTITUDE),
            (Trigger::SpeedBelow, DeployEvent::SpeedBelow(v)) => DeployEvent::SpeedBelow(v),
            (Trigger::SpeedBelow, _) => DeployEvent::SpeedBelow(DEFAULT_DEPLOY_SPEED),
            (Trigger::TiltAbove, DeployEvent::TiltAbove(a)) => DeployEvent::TiltAbove(a),
            (Trigger::TiltAbove, _) => DeployEvent::TiltAbove(DEFAULT_DEPLOY_TILT),
        }
    })
}

/// Gives a mass component another role; a ballast weight becomes lead and anything else aluminium unless the user picked
/// another stock (the role does not change a material that is neither of those defaults).
pub fn set_role(r: &mut Rocket, id: PartId, role: MassRole) -> bool {
    let Some(part) = r.internal(id) else {
        return false;
    };
    let mut kind = part.kind.clone();
    let old_default = kind.default_material();
    let was_default = part.material == old_default;
    match &mut kind {
        InternalKind::MassComponent { role: current, .. } => *current = role,
        _ => return false,
    }
    let new_default = kind.default_material();
    let done = r.set_internal_kind(id, kind);
    if done && was_default {
        r.set_material(id, new_default);
    }
    done
}

/// Turns an inner tube into (or out of) a motor mount.
pub fn set_motor_mount(r: &mut Rocket, id: PartId, mount: bool) -> bool {
    let Some(mut kind) = r.internal(id).map(|p| p.kind.clone()) else {
        return false;
    };
    match &mut kind {
        InternalKind::InnerTube { motor_mount, .. } => *motor_mount = mount,
        _ => return false,
    }
    r.set_internal_kind(id, kind)
}

/// What a staging event waits for, as its select offers it (the altitude is a field of its own).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageOn {
    /// The burnout of the stage (a separation) or of the stage below (an ignition).
    Burnout,
    /// The separation of the stage below (an ignition only).
    Separation,
    /// Launch: the delay is the time from launch.
    Launch,
    /// Climbing through an altitude.
    Altitude,
}

impl StageOn {
    /// The choice that `trigger` is.
    pub fn of(trigger: StageTrigger) -> StageOn {
        match trigger {
            StageTrigger::Burnout => StageOn::Burnout,
            StageTrigger::Separation => StageOn::Separation,
            StageTrigger::TimeFromLaunch => StageOn::Launch,
            StageTrigger::Altitude(_) => StageOn::Altitude,
        }
    }
}

/// Switches what the active configuration's staging event `kind` of `stage` waits for, keeping its delay (and an altitude it
/// already had; a new one starts at [`DEFAULT_STAGE_ALTITUDE`]). A separation cannot wait for a separation.
pub fn set_stage_on(r: &mut Rocket, stage: usize, kind: EventKind, on: StageOn) -> bool {
    edit_stage_event(r, stage, kind, |e| {
        e.trigger = match (on, e.trigger) {
            (StageOn::Burnout, _) => StageTrigger::Burnout,
            (StageOn::Separation, _) => StageTrigger::Separation,
            (StageOn::Launch, _) => StageTrigger::TimeFromLaunch,
            (StageOn::Altitude, StageTrigger::Altitude(h)) => StageTrigger::Altitude(h),
            (StageOn::Altitude, _) => StageTrigger::Altitude(DEFAULT_STAGE_ALTITUDE),
        }
    })
}

/// The tilt lockout an ignition is given when it is switched on (20°, a common electronics default).
pub const DEFAULT_TILT_LOCKOUT: f64 = 20.0 * std::f64::consts::PI / 180.0;

/// Sets (or with `None` removes) the tilt lockout of stage `stage`'s ignition in the active configuration (see
/// [`StageEvent::tilt_lockout`]).
pub fn set_tilt_lockout(r: &mut Rocket, stage: usize, lockout: Option<f64>) -> bool {
    edit_stage_event(r, stage, EventKind::Ignition, |e| e.tilt_lockout = lockout)
}

/// Plugs (no ejection charge) or unplugs the motor in `mount` of the active configuration. Unplugging gives it a 0 s delay.
pub fn set_plugged(r: &mut Rocket, mount: PartId, plugged: bool) -> bool {
    let config = r.active_config_id();
    let delay = if plugged { f64::INFINITY } else { 0.0 };
    r.set_motor_delay(config, mount, delay).is_ok()
}

/// Gives a parachute another shroud-line material.
pub fn set_line_material(r: &mut Rocket, id: PartId, material: bowshock_model::MaterialId) -> bool {
    let Some(mut kind) = r.internal(id).map(|p| p.kind.clone()) else {
        return false;
    };
    match &mut kind {
        InternalKind::Parachute { line_material, .. } if material.kind() == bowshock_model::MaterialKind::Line => *line_material = material,
        _ => return false,
    }
    r.set_internal_kind(id, kind)
}

/// Changes the number of copies of a radial group.
pub fn set_count(r: &mut Rocket, id: PartId, count: u8) -> bool {
    match r.radial(id).map(|p| p.kind.clone()) {
        Some(kind) => r.set_radial(id, kind, count),
        None => false,
    }
}

/// Gives a nose cone another profile family (parametric ones start at their conventional parameter). The tip radius stays when the
/// new family has a tangent sphere that size and is dropped (the nose becomes pointed) when it has none.
pub fn set_nose_shape(r: &mut Rocket, id: PartId, shape: bowshock_model::NoseShape) -> bool {
    match r.part(id).map(|p| p.kind.clone()) {
        Some(bowshock_model::PartKind::NoseCone { length, diameter, tip_radius, .. }) => {
            r.set_kind(id, bowshock_model::PartKind::NoseCone { shape, length, diameter, tip_radius })
        }
        _ => false,
    }
}

/// Gives a fin another planform (see `RadialKind::with_planform`).
pub fn set_planform(r: &mut Rocket, id: PartId, planform: bowshock_model::FinPlanform) -> bool {
    let Some(radial) = r.radial(id) else {
        return false;
    };
    let (kind, count) = (radial.kind.with_planform(planform), radial.count);
    r.set_radial(id, kind, count)
}

/// A copy of part `id`, placed right after it (axial) or in the same place (radial, internal) with the same values, name,
/// material, finish and overrides. Returns the new part's id. A nose cone cannot be duplicated.
pub fn duplicate(r: &mut Rocket, id: PartId) -> Option<PartId> {
    if let Some(part) = r.part(id).cloned() {
        let new = match r.pod_part_index(id) {
            Some((pod, index)) => r.insert_in_pod(pod, index + 1, part.kind.clone()).ok()?,
            None => {
                let index = r.index_of(id)?;
                r.insert(index + 1, part.kind.clone()).ok()?
            }
        };
        r.set_name(new, part.name.clone());
        r.set_material(new, part.material);
        r.set_finish(new, part.finish);
        r.set_kind(new, part.kind.clone());
        r.set_thickness(new, part.thickness);
        r.set_mass_override(new, part.mass_override);
        r.set_cg_override(new, part.cg_override);
        return Some(new);
    }
    if let Some(radial) = r.radial(id).cloned() {
        let new = r.attach_radial(radial.parent, radial.offset, radial.angle, radial.count, radial.kind.clone()).ok()?;
        r.set_name(new, radial.name.clone());
        r.set_material(new, radial.material);
        r.set_finish(new, radial.finish);
        r.set_fin_section(new, radial.cross_section);
        r.set_cant(new, radial.cant);
        r.set_overrides(new, radial.overrides.clone());
        r.set_mass_override(new, radial.mass_override);
        r.set_cg_override(new, radial.cg_override);
        return Some(new);
    }
    let part = r.internal(id).cloned()?;
    // A second motor mount is a second stage: the copy is an ordinary inner tube until the user makes it one.
    let mut kind = part.kind.clone();
    if let InternalKind::InnerTube { motor_mount, .. } = &mut kind {
        *motor_mount = false;
    }
    let new = r.attach_internal(part.parent, part.offset, kind).ok()?;
    r.set_name(new, part.name.clone());
    r.set_material(new, part.material);
    r.set_mass_override(new, part.mass_override);
    r.set_cg_override(new, part.cg_override);
    r.set_cluster(new, part.cluster_of());
    Some(new)
}

#[cfg(test)]
mod tests;
