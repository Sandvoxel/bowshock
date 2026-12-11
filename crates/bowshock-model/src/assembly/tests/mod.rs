use std::collections::BTreeSet;

use super::*;
use crate::bulkhead::{Bulkhead, Hole};
use crate::config::MotorRef;
use crate::expr::{Expr, FieldRef, Op};
use crate::geometry::{NoseShape, PartKind, RadialKind, RadialPart};
use crate::handles::Dim;
use crate::internal::{DeployEvent, Deployment, InternalKind, MassRole};
use crate::material::MaterialId;
use crate::{FormatError, Rocket};

mod editing;
mod files;
mod formulas;
mod grouping;
mod lifecycle;
mod placing;

const D: f64 = 0.0762;

fn tube(length: f64, diameter: f64) -> PartKind {
    PartKind::BodyTube { length, diameter }
}

fn fin() -> RadialKind {
    RadialKind::FinSet { root_chord: 0.12, tip_chord: 0.05, span: 0.07, sweep: 0.05, thickness: 0.003 }
}

fn mount() -> InternalKind {
    InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.2, motor_mount: true, overhang: 0.0 }
}

/// A body tube of its own diameter at `index` (an ordinary insert would match the neighbour's).
fn add_tube(r: &mut Rocket, index: usize, length: f64, diameter: f64) -> PartId {
    let id = r.insert(index, tube(length, diameter)).unwrap();
    assert!(r.set_kind(id, tube(length, diameter)));
    id
}

fn altimeter(diameter: Option<f64>) -> InternalKind {
    InternalKind::MassComponent { mass: 0.05, length: 0.08, diameter, role: MassRole::Altimeter }
}

fn ring(outer: Option<f64>) -> InternalKind {
    InternalKind::Bulkhead(Bulkhead { outer_diameter: outer, ..Bulkhead::new(0.006) })
}

/// Everything a test needs to find again.
struct Rig {
    r: Rocket,
    nose: PartId,
    upper: PartId,
    bay: PartId,
    booster: PartId,
    /// In `bay`: bulkhead (auto), avionics (auto), wall ring (given diameter = the bay's bore), parachute (given packed diameter).
    bulkhead: PartId,
    avionics: PartId,
    wall_ring: PartId,
    chute: PartId,
    lug: PartId,
    fins: PartId,
    mount: PartId,
}

fn rig() -> Rig {
    let mut r = Rocket::default();
    let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: D, tip_radius: 0.0 }).unwrap();
    let upper = r.insert(1, tube(0.5, D)).unwrap();
    let bay = r.insert(2, tube(0.3, D)).unwrap();
    let booster = r.insert(3, tube(0.6, D)).unwrap();
    let bore = r.inner_diameter_at(bay, 0.1).unwrap();
    let bulkhead = r.attach_internal(bay, 0.0, InternalKind::Bulkhead(Bulkhead::new(0.006).with_hole(Hole::Solid))).unwrap();
    let avionics = r.attach_internal(bay, 0.05, altimeter(None)).unwrap();
    let wall_ring = r.attach_internal(bay, 0.2, ring(Some(bore))).unwrap();
    let chute = r
        .attach_internal(
            bay,
            0.14,
            InternalKind::Parachute {
                diameter: 0.5,
                cd: 0.8,
                line_count: 6,
                line_length: 0.5,
                line_material: MaterialId::KEVLAR_LINE,
                packed_length: 0.05,
                packed_diameter: Some(0.05),
                deploy: Deployment { event: DeployEvent::Ejection, delay: 0.0 },
            },
        )
        .unwrap();
    let lug = r.attach_radial(bay, 0.05, 1.0, 1, RadialKind::LaunchLug { length: 0.05, diameter: 0.01 }).unwrap();
    let fins = r.attach_radial(booster, 0.45, 0.3, 3, fin()).unwrap();
    let mount = r.attach_internal(booster, 0.3, mount()).unwrap();
    r.set_name(avionics, Some("Altimeter".to_string()));
    Rig { r, nose, upper, bay, booster, bulkhead, avionics, wall_ring, chute, lug, fins, mount }
}

/// The document without its assemblies: what must not change when one is made.
fn flat(r: &Rocket) -> Rocket {
    Rocket { assemblies: Vec::new(), instances: Vec::new(), next_id: 0, ..r.clone() }
}

fn bits(r: &Rocket) -> (Vec<u64>, u64, u64) {
    let stations = r.stations().iter().map(|s| s.to_bits()).collect();
    let dry = r.dry_mass();
    (stations, dry.mass.to_bits(), dry.cg.to_bits())
}

/// The bay as an assembly, placed twice more: `(rocket, identity, [first, second, third] instances)`.
fn bay_thrice() -> (Rig, AssemblyId, [InstanceId; 3]) {
    let mut rig = rig();
    let first = rig.r.group(&[rig.bay], "Avionics bay").unwrap();
    let identity = rig.r.assemblies()[0].identity.clone();
    let end = rig.r.parts().len();
    let second = rig.r.place(&identity, Placement::Stack { pod: None, index: end }).unwrap();
    let third = rig.r.place(&identity, Placement::Stack { pod: None, index: 2 }).unwrap();
    (rig, identity, [first, second.instance, third.instance])
}

fn rig_internal_instance() -> Rig {
    let mut rig = rig();
    rig.r.group(&[rig.avionics, rig.chute], "Payload").unwrap();
    rig
}
