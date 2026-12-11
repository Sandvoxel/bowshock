//! The data types of the lanes scene: bars, groups, joints, marks and the scene itself.

use bowshock_model::{ConfigId, FragmentKind, InstanceId, PartClass, PartId, RadialPart, Rocket, Stage, System};
use bowshock_motors::MotorDb;
use bowshock_sim::from_model::Phase;

use bowshock_ui::units::UnitSystem;

/// Width of one bin of the mass shading, metres.
pub const MASS_BIN: f64 = 0.05;
/// Parts at most this long (m) are "short": drawn as blocks over what they sit in, never opening a sub-row of their own.
pub const THIN: f64 = 0.02;

/// What a bar stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarKey {
    /// A part of the rocket, of any class.
    Part(PartId),
    /// The motor configuration `config` puts in motor mount `mount`.
    Motor {
        /// The motor mount (an inner tube).
        mount: PartId,
        /// The configuration the motor belongs to.
        config: ConfigId,
    },
}

impl BarKey {
    /// The part the bar selects: the part itself, or a motor's mount.
    pub fn part(self) -> PartId {
        match self {
            BarKey::Part(id) => id,
            BarKey::Motor { mount, .. } => mount,
        }
    }
}

/// What the user may do to a bar by dragging.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Edit {
    /// The bar moves along the length.
    pub movable: bool,
    /// The aft end can be dragged to change the length.
    pub resize_aft: bool,
    /// The fore end can be dragged (the part's offset changes with its length).
    pub resize_fore: bool,
}

/// The pod set a bar belongs to: every part standing inside a pod is drawn in its own system's lane, bracketed with the others
/// of the same pod (the link glyph and `Pod ×2` of a symmetry group).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PodMark {
    /// The pod set (what the bracket selects).
    pub id: PartId,
    /// The group label: `Pod ×2` (the pod's name and its count; just the name for a single pod).
    pub label: String,
    /// Copies of the pod.
    pub count: u8,
}

/// The group label of a pod set, as its bar and the brackets of its parts show it.
pub fn pod_label(pod: &RadialPart) -> String {
    let base = pod.name.clone().unwrap_or_else(|| "Pod".to_string());
    if pod.count > 1 {
        format!("{base} ×{}", pod.count)
    } else {
        base
    }
}

/// One use of an assembly: the stretch of the axis its members span, drawn as a band behind them (see `canvas::draw`).
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    /// The instance.
    pub instance: InstanceId,
    /// The definition's name (`Assembly 1`).
    pub name: String,
    /// How many instances of that definition the document holds (the tag says `×2` from two).
    pub copies: usize,
    /// Stack, surface or internal.
    pub kind: FragmentKind,
    /// The members, ids of the document's parts.
    pub members: Vec<PartId>,
    /// Station of the fore edge of the first member.
    pub start: f64,
    /// Station of the aft edge of the last member.
    pub end: f64,
}

impl Group {
    /// The tag of the band: the name, and `×N` when the definition is placed more than once.
    pub fn label(&self) -> String {
        if self.copies > 1 {
            format!("{} ×{}", self.name, self.copies)
        } else {
            self.name.clone()
        }
    }
}

/// One bar: a part (or a motor) at its real station in its system's lane.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    /// What it is.
    pub key: BarKey,
    /// The lane.
    pub system: System,
    /// Station of the fore edge, metres from the tip.
    pub start: f64,
    /// Station of the aft edge.
    pub end: f64,
    /// Name shown in the bar (`Body tube`, `Fins ×3`, `H128W`).
    pub name: String,
    /// The key dimension, in the display unit (`871.4 · Ø76.2`); empty for none.
    pub dim: String,
    /// The per-copy overrides of a symmetry group, listed in mono on its bar (`B: cant`); empty for any other bar.
    pub overrides: String,
    /// Sub-row within the lane, from 0.
    pub sub: usize,
    /// Part of a stage that has dropped away in the phase on show.
    pub dropped: bool,
    /// Copies of a symmetry group (1 for a single part).
    pub count: u8,
    /// Which class of part (`None` for a motor).
    pub class: Option<PartClass>,
    /// The part it sits on or in.
    pub parent: Option<PartId>,
    /// The span of that parent, the container walls shown while dragging.
    pub container: Option<(f64, f64)>,
    /// What the container is called in the drag tag (`tube`, `nose`, `transition`).
    pub container_word: &'static str,
    /// Short (see [`THIN`]).
    pub thin: bool,
    /// A non-physical overlap: two discs at one station.
    pub warn: bool,
    /// Drawn as a dashed outline: a shock cord, or another configuration's motor.
    pub dashed: bool,
    /// The motor of a configuration other than the current one (comparison).
    pub alt: bool,
    /// A fin (fins read `from aft` in the drag tag).
    pub fin: bool,
    /// A part's shoulder inside the neighbouring tube: drawn as a short block, not something to snap to.
    pub shoulder: bool,
    /// The pod set the part stands in (`None` for a part of the core, and for the pod set itself).
    pub pod: Option<PodMark>,
    /// A pod set itself (its bar is in the Structure lane; its parts carry the [`PodMark`]).
    pub pod_set: bool,
    /// Drag abilities.
    pub edit: Edit,
}

impl Bar {
    /// The part the bar selects: the part itself, or a motor's mount.
    pub fn part(&self) -> PartId {
        self.key.part()
    }

    /// Length in metres.
    pub fn extent(&self) -> f64 {
        self.end - self.start
    }

    /// Packing order: the core (0), then pod sets (1), then the parts inside pods (2).
    pub(super) fn tier(&self) -> u8 {
        match (self.pod_set, self.pod.is_some()) {
            (_, true) => 2,
            (true, _) => 1,
            _ => 0,
        }
    }
}

/// A lane that has parts, and how many sub-rows they need.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lane {
    /// The system.
    pub system: System,
    /// Rows, at least 1.
    pub subs: usize,
}

/// A separation between two stages.
#[derive(Clone, Debug, PartialEq)]
pub struct Sep {
    /// `Stage::index` of the stage that separates here (what `Selection::Separation` holds).
    pub stage: usize,
    /// Station of the joint.
    pub station: f64,
    /// Name of the stage ahead of the joint.
    pub upper: String,
    /// Name of the stage behind it.
    pub lower: String,
    /// The stage behind has dropped away in the phase on show.
    pub lower_dropped: bool,
}

/// A joint that opens during the descent: where the airframe comes apart under recovery.
#[derive(Clone, Debug, PartialEq)]
pub struct JointMark {
    /// The airframe part just aft of the joint (what the plan names it by).
    pub aft: PartId,
    /// What a click on it selects: the first device that opens it, else the part aft of it.
    pub select: PartId,
    /// Station of the joint.
    pub station: f64,
    /// A cord ties the pieces.
    pub tethered: bool,
    /// When it opens: `apogee`, `ejection`, `apogee +1.5 s`.
    pub when: String,
    /// What opens it: `Drogue`, `Parachute +1`; none when no device does.
    pub by: Option<String>,
}

/// A harness: the dotted line a shock cord draws to the recovery gear it is tied to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Harness {
    /// Fore end of the line.
    pub from: f64,
    /// Aft end (the cord).
    pub to: f64,
    /// Sub-row it is drawn in.
    pub sub: usize,
}

/// CG, CP and the margin of what is on show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marks {
    /// Centre of gravity, station.
    pub cg: f64,
    /// Centre of pressure, station.
    pub cp: f64,
    /// Static margin, calibers.
    pub margin: f64,
}

/// The CG of a configuration other than the current one.
#[derive(Clone, Debug, PartialEq)]
pub struct OtherCg {
    /// The configuration's name.
    pub name: String,
    /// Its CG, station.
    pub cg: f64,
}

/// What [`Scene::build`] reads.
pub struct Inputs<'a> {
    /// The document.
    pub rocket: &'a Rocket,
    /// Its stages (firing order).
    pub stages: &'a [Stage],
    /// What flies.
    pub phase: Phase,
    /// Motor database, for the motors' lengths.
    pub motors: &'a MotorDb,
    /// Display units for the labels.
    pub units: UnitSystem,
    /// Draw every other configuration's motor too.
    pub compare: bool,
}

/// Everything the lanes draw.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    /// Length of the rocket, metres.
    pub length: f64,
    /// The lanes that have parts, in the fixed order.
    pub lanes: Vec<Lane>,
    /// Every bar.
    pub bars: Vec<Bar>,
    /// One group per assembly instance with bars.
    pub groups: Vec<Group>,
    /// Harness lines.
    pub harness: Vec<Harness>,
    /// Separations (one per stage joint).
    pub seps: Vec<Sep>,
    /// The joints the recovery plan opens.
    pub joints: Vec<JointMark>,
    /// Stations from which everything is dropped away, when the phase is an upper stage alone.
    pub dropped_from: Option<f64>,
    /// CG, CP and margin; set by the caller from the physics cache.
    pub marks: Option<Marks>,
    /// The committed `(cg, cp)` while a change is previewed: drawn faint where they were.
    pub was: Option<(f64, f64)>,
    /// Mass per [`MASS_BIN`] from the tip, kg.
    pub mass: Vec<f32>,
    /// The other configurations' CGs.
    pub other_cgs: Vec<OtherCg>,
}
