//! Rocket document model for the Bowshock builder. All lengths are SI metres, masses kilograms, angles radians.
//!
//! A [`Rocket`] is an axial stack of [`Part`]s (nose, tubes, transitions) carrying [`RadialPart`] groups (fins, lugs, rail
//! buttons) on its outside and [`InternalPart`]s (inner tubes, rings, recovery gear, avionics) inside, all sharing one
//! [`PartId`] space. Parts have materials ([`MaterialId`]) and finishes ([`Finish`]), mass and CG follow from geometry and material
//! ([`MassProps`], [`Rocket::dry_mass`]), motor [`Configuration`]s reference motors by name, and [`Stage`]s are derived from the
//! motor mounts. Flights (stored Simulate scenarios, [`FlightDef`]) are part of the document too. A document saves to and loads
//! from the binary `.bowshock` format ([`Rocket::to_bytes`], [`Rocket::from_bytes`]).
//!
//! A rocket also holds reusable assemblies (a bay, a stage, a set of fins): [`AssemblyDef`]s with [`AssemblyInstance`]s whose members
//! are ordinary parts ([`Rocket::group`], [`Rocket::place`], [`Rocket::update_assembly`]).
//!
//! The model has no UI and no physics dependencies; `bowshock-sim` and the app read it.

mod assembly;
mod bands;
mod bay;
mod bulkhead;
mod carried;
pub mod cdx1;
mod cfd;
mod check_override;
mod cluster;
mod config;
mod ejection;
mod expr;
mod fin_tab;
mod flights;
mod format;
mod geometry;
mod handles;
mod internal;
mod mass;
mod material;
mod meta;
mod nose;
mod notes;
pub mod ork;
mod pod;
mod recovery;
mod rocket;
mod scale;
mod snap;
mod sourcing;
mod stage;
mod symmetry;
mod vent;

/// Stable identifier of a part within a [`Rocket`], whatever class of part it is.
pub type PartId = u64;

pub use assembly::{
    AssemblyDef, AssemblyError, AssemblyId, AssemblyInstance, Fit, Fragment, FragmentKind, Host, InstanceId, InstanceUpdate, Placed, Placement, ASSEMBLY_MAGIC,
};

pub use bands::StabilityBands;
pub use bay::{default_rod_diameter, Bay, BayEnd, OpenBayEnd, Rods, MAX_RODS, ROD_NUMBER_8, ROD_QUARTER_INCH, TWO_ROD_BORE};
pub use bulkhead::{
    hardware_wire, Bulkhead, Cup, CupShape, Disc, Face, Hardware, Hole, Housing, Piece, PieceKind, Step, Stepped, DEFAULT_CAP, DEFAULT_CUP_DEPTH,
    DEFAULT_THICKNESS, MIN_THICKNESS,
};
pub use carried::{Carried, MotorCopy, ProductCopy};
pub use cfd::{CfdGrid, CfdJet, CfdLiftPoint, CfdLiftTable, CfdPoint, CfdPowerOn, CfdPowerPoint, CfdQuality, CfdRestart, CfdStore, CfdTable, MAX_CFD_TABLES};
pub use check_override::CheckOverride;
pub use cluster::{ClusterLayout, MotorCluster, MAX_CLUSTER, SPACING_RANGE};
pub use config::{
    fitted_motor_label, Ballast, ConfigError, ConfigId, Configuration, EventKind, MotorMount, MotorRef, MotorSlot, RecoveryTiming, StageEvent, StageTrigger,
};
pub use ejection::{
    backup_mass, charge_mass, charge_pressure, friction_enough, leak_area, pins_for, relative_speed, separation_energy, ChargeRole, ChargeSetup, Compartment,
    Ejection, JointFit, Packing, PinCheck, PinKind, SizeBy, TestShot, BACKUP_EXTRA, BACKUP_FACTOR, BP_ENERGY, CHARGE_DIAMETER, CHARGE_LENGTH, DEFAULT_MARGIN,
    DEFAULT_PRESSURE, FRICTION_LOOSE, FRICTION_NORMAL, FRICTION_TIGHT, GAMMA, HIGH_ALTITUDE, HOLDER_MASS, LBF, LEAK_GAP_LOOSE, LEAK_GAP_NORMAL, LEAK_GAP_TIGHT,
    LEAK_SHARE, MAX_CHARGE, MAX_FRICTION, MAX_PINS, MAX_TESTS, MIN_MARGIN, MIN_PINS, MIN_SIZED_PRESSURE, MIN_STROKE, NYLON_SHEAR_LOWER, NYLON_SHEAR_UPPER,
    PIN_SAFETY, PIN_TRAVEL, PSI, SEPARATION_EFFICIENCY, TEST_LADDER,
};
pub use expr::{dim_from_key, dim_key, dim_kind, EvalError, Expr, ExprError, FieldRef, Formula, FormulaError, FormulaStatus, Kind, Op, Value};
pub use fin_tab::{TabIssue, TabTarget};
pub use flights::{
    example_flights, sanitized_levels, AirStart, Conditions, DragSource, FlightDef, FlightId, FlightMotor, Location, PlotLayout, PlotPanel, PlotView, PlotX,
    Provenance, SiteCopy, SiteOrigin, SourceKind, Turbulence, ValueSource, WindLevel, MAX_LAUNCH_ANGLE, MAX_PANEL_SOURCES, MAX_PLOT_PANELS, MAX_PLOT_VIEWS,
    MAX_WIND_LEVELS,
};
pub use format::{peek, read_container, write_container, Container, FormatError, FormatVersion, Opened, Peek, FORMAT, FORMAT_BASE, MAGIC};
pub use geometry::{Anchor, FilletShape, FinPlanform, FinSection, FinTab, NoseShape, Part, PartKind, PodBody, RadialKind, RadialPart, Shoulder, MAX_COUNT};
pub use handles::{Dim, DimEdit, HandleKind, HandleSpec, HandleView};
pub use internal::{DeployEvent, Deployment, InternalKind, InternalPart, MassRole, PartClass, PartRef, System, AUTO_FILL};
pub use mass::MassProps;
pub use material::{carried_materials, materials, materials_of_kind, register_materials, Finish, Material, MaterialCopy, MaterialId, MaterialKind};
pub use meta::{DocInfo, Meta, SaveInfo, Summary, Vendor};
pub use nose::{blunting, NoseProfile};
pub use pod::PodFrame;
pub use recovery::{
    outline_area, tumble_drag_area, DeviceKind, JointChoice, OpenedJoint, RecoveryBody, RecoveryDevice, RecoveryIssue, RecoveryJoint, RecoveryPlan,
    RecoverySection, RecoveryState, TUMBLE_CD_BODY, TUMBLE_CD_FIN,
};
pub use rocket::{InsertError, InternalError, RadialError, Resolved, Rocket};
pub use scale::ScaleScope;
pub use snap::Target;
pub use sourcing::{
    bay_closure_id, bay_closure_of, bay_fitting_id, bay_fitting_of, bay_group_id, bay_group_of, bay_owner_of, BayFitting, Choice, Joint, Method, Pieces,
    PrintOptions,
};
pub use stage::{JointOption, Separation, SplitError, Stage, StageIssue};
pub use symmetry::{instance_letter, FieldOverride, InstanceParams, RadialField, Winner};
pub use vent::{hole_diameter, Vent, VentReport, VENT_AREA_PER_VOLUME, VENT_MAX_COUNT, VENT_MIN_COUNT};
