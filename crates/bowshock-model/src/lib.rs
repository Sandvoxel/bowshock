//! Rocket document model for the Bowshock builder (SI: metres, kilograms, radians): parts, materials, mass, motor configurations,
//! stages, flights, reusable assemblies and the `.bowshock` file format. No UI or physics dependencies.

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
mod parked;
mod pod;
mod recovery;
mod rocket;
mod scale;
mod skip;
pub mod snap;
mod sourcing;
mod stage;
mod symmetry;
mod vent;

/// Stable identifier of a part within a [`Rocket`], whatever class of part it is.
pub type PartId = u64;

pub use assembly::{
    AssemblyDef, AssemblyError, AssemblyId, AssemblyInstance, Fit, Fragment, FragmentKind, Host, InstanceId, InstanceUpdate, Placed, Placement,
};

pub use bands::StabilityBands;
pub use bay::{Bay, BayEnd, OpenBayEnd, Rods, ROD_NUMBER_8, ROD_QUARTER_INCH};
pub use bulkhead::{
    hardware_wire, Bulkhead, Cup, CupShape, Disc, Face, Hardware, Hole, Housing, Piece, PieceKind, Step, Stepped, DEFAULT_CUP_DEPTH, DEFAULT_THICKNESS,
};
pub use carried::{Carried, MotorCopy, ProductCopy};
pub use cfd::{CfdGrid, CfdJet, CfdLiftPoint, CfdLiftTable, CfdPoint, CfdPowerOn, CfdPowerPoint, CfdQuality, CfdRestart, CfdStore, CfdTable};
pub use check_override::CheckOverride;
pub use cluster::{ClusterLayout, MotorCluster, MAX_CLUSTER};
pub use config::{
    fitted_motor_label, Ballast, ConfigError, ConfigId, Configuration, EventKind, MotorMount, MotorRef, MotorSlot, RecoveryTiming, StageEvent, StageTrigger,
};
pub use ejection::{
    backup_mass, friction_enough, leak_area, pins_for, relative_speed, ChargeRole, ChargeSetup, Compartment, Ejection, JointFit, Packing, PinCheck, PinKind,
    SizeBy, TestShot, CHARGE_LENGTH, DEFAULT_PRESSURE, FRICTION_LOOSE, FRICTION_NORMAL, GAMMA, HIGH_ALTITUDE, LBF, MAX_PINS, MAX_TESTS, MIN_MARGIN, PIN_SAFETY,
    PSI, TEST_LADDER,
};
pub use expr::{dim_kind, EvalError, Expr, ExprError, FieldRef, Formula, FormulaError, FormulaStatus, Kind, Op, Value};
pub use fin_tab::{TabIssue, TabTarget};
pub use flights::{
    example_flights, sanitized_levels, AirStart, Conditions, DragSource, FlightDef, FlightId, FlightMotor, Location, PlotLayout, PlotPanel, PlotView, PlotX,
    Provenance, SiteCopy, SiteOrigin, SourceKind, Turbulence, ValueSource, WindLevel, MAX_PANEL_SOURCES, MAX_PLOT_PANELS,
};
pub use format::{peek, read_container, write_container, Container, FormatError, FormatVersion, Opened, Peek, FORMAT, FORMAT_BASE, MAGIC};
pub use geometry::{
    Anchor, FilletShape, FinPlanform, FinSection, FinTab, NoseShape, Part, PartKind, PodBody, RadialKind, RadialPart, Shoulder, TipToTipCloth, TipToTipLayup,
    TipToTipWeave,
};
pub use handles::{Dim, DimEdit, HandleKind, HandleSpec, HandleView};
pub use internal::{DeployEvent, Deployment, InternalKind, InternalPart, MassRole, PartClass, PartRef, System};
pub use mass::MassProps;
pub use material::{carried_materials, materials, materials_of_kind, register_materials, Finish, Material, MaterialCopy, MaterialId, MaterialKind};
pub use meta::{DocInfo, Meta, SaveInfo, Summary, Vendor};
pub use nose::{blunting, NoseProfile};
pub use parked::{ParkAt, Parked, ParkedId, ParkedSettings, GHOST_GAP};
pub use pod::PodFrame;
pub use recovery::{
    outline_area, tumble_drag_area, DeviceKind, JointChoice, OpenedJoint, RecoveryBody, RecoveryDevice, RecoveryIssue, RecoveryJoint, RecoveryPlan,
    RecoverySection, RecoveryState, TUMBLE_CD_BODY,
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
pub use vent::{hole_diameter, Vent, VentReport, VENT_MAX_COUNT, VENT_MIN_COUNT};
