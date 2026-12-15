use super::*;
use crate::bulkhead::Bulkhead;
use crate::expr::{Expr, FieldRef};
use crate::geometry::{NoseShape, PartKind};
use crate::handles::Dim;
use crate::mass::MassProps;
use crate::scale::ScaleScope;

const BAND: f64 = 0.0254;
const D: f64 = 0.0762;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1e-9)
}

fn plain(length: f64) -> InternalKind {
    InternalKind::Coupler { outer_diameter: None, thickness: 0.0016, length, bay: None }
}

/// Nose, upper tube, a one-inch switch band and a lower tube; returns the band and `kind` placed through it, reaching one body
/// diameter each side (the way the parts bin makes a bay).
fn rocket_with(kind: impl FnOnce(f64) -> InternalKind) -> (Rocket, PartId, PartId) {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: D, tip_radius: 0.0 }).unwrap();
    r.insert(1, PartKind::BodyTube { length: 0.4, diameter: D }).unwrap();
    let band = r.insert(2, PartKind::BodyTube { length: BAND, diameter: D }).unwrap();
    r.insert(3, PartKind::BodyTube { length: 0.4, diameter: D }).unwrap();
    let bore = r.inner_diameter_at(band, 0.0).unwrap() - 2.0 * 0.0016;
    let coupler = r.attach_internal(band, 0.0, kind(bore)).unwrap();
    r.move_internal(coupler, band, -D).unwrap();
    (r, band, coupler)
}

fn bay_rocket() -> (Rocket, PartId, PartId) {
    rocket_with(|bore| InternalKind::Coupler { outer_diameter: None, thickness: 0.0016, length: BAND + 2.0 * D, bay: Some(Box::new(Bay::default_for(bore))) })
}

#[test]
fn defaults_follow_the_bin_bay() {
    let bay = Bay::default_for(0.0746);
    let end = BayEnd { closed: true, disc: Disc { thickness: 0.00635, stepped: Stepped::On, cap: 0.0032, hardware: Hardware::UBolt } };
    assert_eq!((bay.fore, bay.aft), (end, end));
    assert_eq!(bay.rods, Some(Rods { count: 2, diameter: 0.00635 }));
    assert_eq!(bay.bulkhead_material, MaterialId::BIRCH_PLYWOOD);
    // A narrow bore gets one #8 rod.
    assert_eq!(Bay::default_for(0.04).rods, Some(Rods { count: 1, diameter: 0.0042 }));
    assert_eq!(Bay::default_for(TWO_ROD_BORE).rods.unwrap().count, 2);
}

#[test]
fn pieces_list_every_solid_once() {
    let (r, _, bay) = bay_rocket();
    let len = BAND + 2.0 * D;
    let pieces = r.bay_pieces(bay);
    let kinds: Vec<PieceKind> = pieces.iter().map(|p| p.kind).collect();
    use PieceKind::{Cap, Disc as Plug, Rod, UBolt};
    assert_eq!(kinds, [Plug, Cap, UBolt, Plug, Cap, UBolt, Rod, Rod]);
    let size = r.resolved(bay).unwrap();
    // Fore: the plug inside the end at the bore, the cap outside it at the outer diameter.
    assert!(close(pieces[0].aft - pieces[0].fore, 0.00635) && pieces[0].fore == 0.0 && close(pieces[0].diameter, size.inner_diameter));
    assert!(close(pieces[1].fore, -0.0032) && pieces[1].aft == 0.0 && close(pieces[1].diameter, size.outer_diameter));
    // Aft.
    assert!(close(pieces[3].fore, len - 0.00635) && close(pieces[3].aft, len));
    assert!(close(pieces[4].fore, len) && close(pieces[4].aft, len + 0.0032));
    // Hardware stands outside the caps; rods run past both outer faces.
    assert!(pieces[2].aft <= pieces[1].fore + 1e-12 && pieces[5].fore >= pieces[4].aft - 1e-12);
    assert!(pieces[6].fore < pieces[1].fore && pieces[6].aft > pieces[4].aft);
    assert!(pieces.iter().all(|p| p.mass > 0.0 && p.length() > 0.0));
    assert!(close(pieces[6].angle, 0.0) && close(pieces[7].angle, PI));
    // The outer faces.
    let (fore, aft) = r.bay_span(bay).unwrap();
    let (c_fore, c_aft) = r.part_span(bay).unwrap();
    assert!(close(fore, c_fore - 0.0032) && close(aft, c_aft + 0.0032));
    // A coupler that is no bay has none of this.
    let (r2, _, plain_id) = rocket_with(|_| plain(0.2));
    assert!(r2.bay_pieces(plain_id).is_empty() && r2.bay_span(plain_id).is_none() && r2.bay(plain_id).is_none());
}

#[test]
fn an_open_end_makes_no_pieces_and_the_rods_run_to_the_coupler_end() {
    let (mut r, _, bay) = bay_rocket();
    let mut b = r.bay(bay).unwrap().clone();
    b.aft.closed = false;
    assert!(r.set_bay(bay, b.clone()));
    let kinds: Vec<PieceKind> = r.bay_pieces(bay).iter().map(|p| p.kind).collect();
    assert_eq!(kinds, [PieceKind::Disc, PieceKind::Cap, PieceKind::UBolt, PieceKind::Rod, PieceKind::Rod], "nothing aft but the rods");
    let len = BAND + 2.0 * D;
    let rod = r.bay_pieces(bay)[3];
    assert!(close(rod.aft, len) && rod.fore < -0.0032, "off the fore closure to the open end's coupler face");
    // The choices survive: close the end again and they are back.
    b.aft = BayEnd { closed: true, disc: Disc { thickness: 0.006, stepped: Stepped::Off, ..b.aft.disc } };
    assert!(r.set_bay(bay, b));
    assert_eq!(r.bay_pieces(bay).len(), 7);
    let (_, aft) = r.bay_span(bay).unwrap();
    assert!(close(aft, r.part_span(bay).unwrap().1), "an unstepped end sits inside the coupler");
}

#[test]
fn a_bay_round_trips_through_the_file_and_a_plain_coupler_writes_nothing_new() {
    let (mut r, _, bay) = bay_rocket();
    let mut b = r.bay(bay).unwrap().clone();
    b.fore.disc.hardware = Hardware::Eyebolt;
    b.aft = BayEnd { closed: true, disc: Disc { thickness: 0.009, stepped: Stepped::Off, ..b.aft.disc } };
    b.rods = Some(Rods { count: 3, diameter: 0.005 });
    b.bulkhead_material = MaterialId::AIRCRAFT_PLYWOOD;
    assert!(r.set_bay(bay, b.clone()));
    let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
    assert_eq!(back.bay(bay), Some(&b));
    assert_eq!(back, r);

    // A plain coupler has no `bay` key, and a coupler written before the field existed reads as plain.
    let json = serde_json::to_value(plain(0.1)).unwrap();
    assert!(json["Coupler"].get("bay").is_none(), "{json}");
    let old = serde_json::json!({"Coupler": {"outer_diameter": null, "thickness": 0.002, "length": 0.1}});
    assert_eq!(serde_json::from_value::<InternalKind>(old).unwrap(), InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.1, bay: None });
    let (plain_rocket, _, id) = rocket_with(|_| plain(0.2));
    assert_eq!(Rocket::from_bytes(&plain_rocket.to_bytes()).unwrap().bay(id), None);
}

#[test]
fn a_default_bay_weighs_the_coupler_two_stepped_bulkheads_rods_and_hardware() {
    // The bay in a 0.3 m tube: coupler 0.1 .. 0.3 from its fore face.
    let build = |bay: Option<Bay>| {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: D, tip_radius: 0.0 }).unwrap();
        let tube = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: D }).unwrap();
        let bore = r.inner_diameter_at(tube, 0.1).unwrap() - 2.0 * 0.0016;
        let kind = InternalKind::Coupler { outer_diameter: None, thickness: 0.0016, length: 0.2, bay: bay.map(|_| Box::new(Bay::default_for(bore))) };
        let id = r.attach_internal(tube, 0.1, kind).unwrap();
        r.move_internal(id, tube, 0.1).unwrap();
        (r, tube, id)
    };
    let (with, _, bay) = build(Some(Bay::default_for(0.07)));
    let (mut without, tube, coupler) = build(None);
    let size = without.resolved(coupler).unwrap();
    // The bin's bay: plug at the bore and cap at the outer diameter, at each end of the coupler (offsets in the tube).
    let (plug, cap, c_fore, c_aft) = (0.00635, 0.0032, 0.1, 0.3);
    let mut parts = vec![without.component_mass(coupler).unwrap()];
    for (offset, thickness, diameter) in [
        (c_fore, plug, size.inner_diameter),
        (c_fore - cap, cap, size.outer_diameter),
        (c_aft - plug, plug, size.inner_diameter),
        (c_aft, cap, size.outer_diameter),
    ] {
        let id = without
            .attach_internal(tube, offset, Bulkhead { outer_diameter: Some(diameter), ..Bulkhead::new(thickness) }.with_stepped(Stepped::Off).into())
            .unwrap();
        parts.push(without.component_mass(id).unwrap());
    }
    // Rods and hardware by hand: steel all-thread between the outer faces plus a nut thickness each side, two nuts each; U-bolts.
    let rho = 7850.0;
    let station = with.part_station(bay).unwrap();
    let pieces = with.bay_pieces(bay);
    let rods: Vec<&Piece> = pieces.iter().filter(|p| p.kind == PieceKind::Rod).collect();
    assert_eq!(rods.len(), 2);
    let d: f64 = 0.00635;
    let length = (0.2 + 2.0 * cap) + 2.0 * 0.8 * d;
    let nut = rho * ((3.0_f64.sqrt() / 2.0) * (1.8 * d).powi(2) - PI / 4.0 * d * d) * 0.8 * d;
    for rod in &rods {
        assert!(close(rod.mass, rho * PI / 4.0 * d * d * length + 2.0 * nut), "{}", rod.mass);
    }
    for p in pieces.iter().filter(|p| matches!(p.kind, PieceKind::Rod | PieceKind::UBolt)) {
        parts.push(MassProps::point(p.mass, station + (p.fore + p.aft) / 2.0));
    }
    let want = MassProps::combine(parts.iter().copied().map(|m| m.shifted(0.0)));
    let got = with.component_mass(bay).unwrap();
    assert!(close(got.mass, want.mass), "{} vs {}", got.mass, want.mass);
    assert!((got.cg - want.cg).abs() < 1e-9, "{} vs {}", got.cg, want.cg);
    // The pieces are heavier than the bare coupler and every one is counted.
    assert!(got.mass > parts[0].mass + pieces.iter().map(|p| p.mass).sum::<f64>() * 0.99);
    let hardware = pieces.iter().filter(|p| p.kind == PieceKind::UBolt).count();
    assert_eq!(hardware, 2);
}

#[test]
fn reaches_are_read_from_the_offset_and_length_and_move_them() {
    let (mut r, band, bay) = bay_rocket();
    assert!(close(r.dim(bay, Dim::BayReachFore).unwrap(), D) && close(r.dim(bay, Dim::BayReachAft).unwrap(), D));
    let (fore, aft) = r.part_span(bay).unwrap();
    // Fore: the offset follows, the aft end stays.
    let e = r.set_dim(bay, Dim::BayReachFore, 0.05).unwrap();
    assert!(e.limited.is_none());
    let p = r.internal(bay).unwrap();
    assert!(close(p.offset, -0.05) && close(p.kind.extent(), BAND + 0.05 + D));
    assert!(close(r.part_span(bay).unwrap().1, aft) && close(r.part_span(bay).unwrap().0, fore + (D - 0.05)));
    // Aft: the fore end stays.
    let fore = r.part_span(bay).unwrap().0;
    r.set_dim(bay, Dim::BayReachAft, 0.1).unwrap();
    assert!(close(r.part_span(bay).unwrap().0, fore) && close(r.dim(bay, Dim::BayReachAft).unwrap(), 0.1));
    assert!(close(r.dim(bay, Dim::Length).unwrap(), BAND + 0.05 + 0.1));
    // A negative reach is limited to none, with the reason.
    let e = r.set_dim(bay, Dim::BayReachFore, -0.01).unwrap();
    assert_eq!((e.applied, e.limited), (0.0, Some("NO REACH")));
    assert!(close(r.internal(bay).unwrap().offset, 0.0));
    assert!(r.dim(band, Dim::Length).is_some());
}

#[test]
fn thicknesses_and_rods_are_dimensions_and_formulas_can_drive_them() {
    let (mut r, _, bay) = bay_rocket();
    assert!(close(r.dim(bay, Dim::BayForeThickness).unwrap(), 0.00635) && close(r.dim(bay, Dim::BayAftCap).unwrap(), 0.0032));
    assert_eq!(r.dim(bay, Dim::BayRods), Some(2.0));
    assert!(close(r.dim(bay, Dim::BayRodDiameter).unwrap(), 0.00635));
    r.set_dim(bay, Dim::BayForeThickness, 0.01).unwrap();
    r.set_dim(bay, Dim::BayAftCap, 0.005).unwrap();
    r.set_dim(bay, Dim::BayRods, 3.4).unwrap();
    r.set_dim(bay, Dim::BayRodDiameter, 0.005).unwrap();
    let b = r.bay(bay).unwrap();
    assert_eq!((b.fore.disc.thickness, b.fore.disc.cap, b.fore.disc.stepped), (0.01, 0.0032, Stepped::On));
    assert_eq!((b.aft.disc.thickness, b.aft.disc.cap, b.aft.disc.stepped), (0.00635, 0.005, Stepped::On));
    assert_eq!(b.rods, Some(Rods { count: 3, diameter: 0.005 }));
    assert_eq!(r.set_dim(bay, Dim::BayRods, 99.0).unwrap().applied, f64::from(MAX_RODS));
    r.set_dim(bay, Dim::BayRods, 0.0).unwrap();
    assert_eq!(r.bay(bay).unwrap().rods, None);
    assert_eq!(r.dim(bay, Dim::BayRods), Some(0.0));
    // The aft closure follows the fore one by formula.
    r.set_formula(bay, Dim::BayAftThickness, Expr::Ref(FieldRef::new(bay, Dim::BayForeThickness))).unwrap();
    r.set_dim(bay, Dim::BayForeThickness, 0.012).unwrap();
    r.apply_formulas();
    assert!(close(r.dim(bay, Dim::BayAftThickness).unwrap(), 0.012));
    // A cap or thickness that the end has not is absent; so is everything on a plain coupler.
    let mut b = r.bay(bay).unwrap().clone();
    b.fore = BayEnd { closed: true, disc: Disc { thickness: 0.006, stepped: Stepped::Off, ..b.fore.disc } };
    b.aft.closed = false;
    r.set_bay(bay, b);
    assert_eq!((r.dim(bay, Dim::BayForeCap), r.dim(bay, Dim::BayAftThickness)), (None, None));
    assert!(r.set_dim(bay, Dim::BayAftCap, 0.003).is_none());
    let (r2, _, c) = rocket_with(|_| plain(0.2));
    assert!(r2.dim(c, Dim::BayReachFore).is_none() && r2.dim(c, Dim::BayRods).is_none());
    // Keys round-trip and the kinds are right.
    for dim in
        [Dim::BayReachFore, Dim::BayReachAft, Dim::BayForeThickness, Dim::BayAftThickness, Dim::BayForeCap, Dim::BayAftCap, Dim::BayRods, Dim::BayRodDiameter]
    {
        assert_eq!(crate::expr::dim_from_key(&crate::expr::dim_key(dim)), Some(dim));
        assert!(dim.is_bay());
    }
    assert_eq!(crate::dim_kind(Dim::BayRods), crate::Kind::Scalar);
    assert_eq!(crate::dim_kind(Dim::BayRodDiameter), crate::Kind::Length);
}

#[test]
fn a_bay_is_an_avionics_bay_before_any_electronics() {
    let (r, band, _) = bay_rocket();
    assert!(r.avionics_bays()[r.index_of(band).unwrap()]);
    let (r, band, _) = rocket_with(|_| plain(BAND + 2.0 * D));
    assert!(!r.avionics_bays()[r.index_of(band).unwrap()]);
}

#[test]
fn scaling_scales_the_bay_with_the_lengths() {
    let (mut r, _, bay) = bay_rocket();
    let before = r.component_mass(bay).unwrap().mass;
    r.scale(1.5, &ScaleScope::Whole, false);
    let b = r.bay(bay).unwrap();
    assert!(close(b.fore.disc.thickness, 0.00635 * 1.5) && close(b.fore.disc.cap, 0.0032 * 1.5) && b.fore.disc.stepped == Stepped::On);
    assert!(close(b.rods.unwrap().diameter, 0.00635 * 1.5) && b.rods.unwrap().count == 2);
    assert_eq!((b.fore.disc.hardware, b.aft.disc.hardware), (Hardware::UBolt, Hardware::UBolt));
    // Everything scales as a length, so the mass goes as the cube.
    assert!(close(r.component_mass(bay).unwrap().mass, before * 1.5_f64.powi(3)));
}

#[test]
fn set_bay_needs_a_coupler_and_clear_bay_makes_it_plain() {
    let (mut r, band, bay) = bay_rocket();
    assert!(!r.set_bay(band, Bay::default_for(0.07)), "a tube is no coupler");
    assert_eq!(r.bay_in(band), Some(bay));
    assert!(r.clear_bay(bay) && r.bay(bay).is_none() && !r.clear_bay(bay));
    assert_eq!(r.bay_in(band), None);
    assert!(r.set_bay(bay, Bay::default_for(0.07)) && r.bay(bay).is_some());
    // Bad numbers are made valid.
    let mut b = Bay::default_for(0.07);
    b.fore.disc.thickness = f64::NAN;
    b.rods = Some(Rods { count: 200, diameter: 0.005 });
    assert!(r.set_bay(bay, b));
    let b = r.bay(bay).unwrap();
    assert!(b.fore.disc.thickness >= 0.0005);
    assert_eq!(b.rods.unwrap().count, MAX_RODS);
}

#[test]
fn every_end_combination_is_valid() {
    let len = BAND + 2.0 * D;
    let (mut r, _, bay) = bay_rocket();
    let full = r.bay(bay).unwrap().clone();
    let bare = {
        let mut r2 = r.clone();
        r2.clear_bay(bay);
        r2.component_mass(bay).unwrap().mass
    };
    let open = BayEnd { closed: false, ..BayEnd::new() };
    for (fore_open, aft_open) in [(true, false), (false, true), (true, true)] {
        let mut b = full.clone();
        if fore_open {
            b.fore = open;
        }
        if aft_open {
            b.aft = open;
        }
        assert!(r.set_bay(bay, b));
        let pieces = r.bay_pieces(bay);
        let closed = usize::from(!fore_open) + usize::from(!aft_open);
        // Plug, cap and hardware per closed end; the rods only with a closed end to hang off.
        let rods = if closed == 0 { 0 } else { 2 };
        assert_eq!(pieces.len(), 3 * closed + rods, "{fore_open} {aft_open}");
        assert!(pieces.iter().all(|p| p.side.is_none() || p.side == Some(if fore_open { Face::Aft } else { Face::Fore }) || closed == 2));
        for rod in pieces.iter().filter(|p| p.kind == PieceKind::Rod) {
            // From the closed face (plus its nut) to the open end's coupler face.
            if fore_open {
                assert!(close(rod.fore, 0.0) && rod.aft > len + 0.0032);
            } else if aft_open {
                assert!(rod.fore < -0.0032 && close(rod.aft, len));
            }
        }
        let (fore, aft) = r.bay_span(bay).unwrap();
        let (c_fore, c_aft) = r.part_span(bay).unwrap();
        assert!(close(fore, c_fore - if fore_open { 0.0 } else { 0.0032 }) && close(aft, c_aft + if aft_open { 0.0 } else { 0.0032 }));
        assert!(r.component_mass(bay).unwrap().mass >= bare - 1e-12);
        assert_eq!(r.component_mass(bay).unwrap().mass > bare, closed > 0);
    }
    // A rod weighs a nut at each closed end only.
    let mut b = full.clone();
    b.aft = open;
    r.set_bay(bay, b);
    let one = r.bay_pieces(bay).iter().find(|p| p.kind == PieceKind::Rod).unwrap().mass;
    r.set_bay(bay, full);
    let two = r.bay_pieces(bay).iter().find(|p| p.kind == PieceKind::Rod).unwrap().mass;
    assert!(two > one);
}

#[test]
fn a_bay_coupler_at_the_nose_joint_works_with_an_open_fore_end() {
    let mut r = Rocket::default();
    let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: D, tip_radius: 0.0 }).unwrap();
    let tube = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: D }).unwrap();
    r.insert(2, PartKind::BodyTube { length: 0.5, diameter: D }).unwrap();
    let bore = r.inner_diameter_at(tube, 0.1).unwrap() - 2.0 * 0.0016;
    let mut bay = Bay::default_for(bore);
    bay.fore = BayEnd { closed: false, disc: Disc { hardware: Hardware::None, ..Disc::default() } };
    let plain_id = r.attach_internal(tube, 0.0, plain(0.2)).unwrap();
    let kind = InternalKind::Coupler { outer_diameter: None, thickness: 0.0016, length: 0.2, bay: Some(Box::new(bay)) };
    let id = r.attach_internal(tube, 0.0, kind).unwrap();
    for c in [plain_id, id] {
        // Straddling the nose joint: 0.05 in the tube's fore end... out the front.
        r.move_internal(c, tube, -0.05).unwrap();
    }
    let _ = nose;
    // Reach and pieces: the coupler is the bay's host, with no band under it.
    assert!(close(r.bay_reach(id).unwrap().0, 0.05));
    assert!(r.bay_pieces(id).iter().all(|p| p.side != Some(Face::Fore)));
    // Mass: heavier than the plain coupler by the aft closure, rod and hardware.
    let extra: f64 = r.bay_pieces(id).iter().map(|p| p.mass).sum();
    assert!(close(r.component_mass(id).unwrap().mass, r.component_mass(plain_id).unwrap().mass + extra));
    // Recovery: the tube holding it is an avionics bay; with only a plain coupler it is not.
    assert!(r.avionics_bays()[r.index_of(tube).unwrap()]);
    let mut plain_only = r.clone();
    plain_only.remove_internal(id);
    assert!(!plain_only.avionics_bays()[plain_only.index_of(tube).unwrap()]);
    // Ejection: behind the joint the gas starts at the closed aft end's cap; the open fore end is a plain coupler's.
    let mut bare = r.clone();
    bare.remove_internal(id);
    let mut with_bay = r.clone();
    with_bay.remove_internal(plain_id);
    let (with, without) = (with_bay.ejection_compartment(tube), bare.ejection_compartment(tube));
    let (with, without) = (with.expect("a compartment behind the nose joint"), without.expect("the same for a plain coupler"));
    assert!(!with.fore && close(with.start, without.start + 0.0032), "{} vs {}", with.start, without.start);
    assert!(close(with.stroke, without.stroke + 0.0032));
}

/// A charge in `parent` at `offset` that fires the joint just fore of `joint`.
fn charge_at(r: &mut Rocket, parent: PartId, offset: f64, joint: PartId) -> PartId {
    let setup = crate::ChargeSetup { joint: Some(joint), ..Default::default() };
    r.attach_internal(parent, offset, InternalKind::EjectionCharge { setup }).unwrap()
}

/// `bay` with its ends open as asked.
fn open_ends(r: &mut Rocket, id: PartId, fore: bool, aft: bool) {
    let mut bay = r.bay(id).unwrap().clone();
    (bay.fore.closed, bay.aft.closed) = (!fore, !aft);
    assert!(r.set_bay(id, bay));
}

#[test]
fn an_open_bay_end_facing_a_charges_compartment_is_found() {
    let (mut r, _, bay) = bay_rocket();
    let [upper, band, lower] = [1, 2, 3].map(|i| r.parts()[i].id);
    let (fore_charge, aft_charge) = (charge_at(&mut r, upper, 0.25, band), charge_at(&mut r, lower, 0.1, lower));
    assert!(r.open_bay_ends_at_charges().is_empty(), "both ends closed: the gas pushes on the discs");
    // The fore end open: the charge in the tube fore of the bay fires into it.
    open_ends(&mut r, bay, true, false);
    assert_eq!(r.open_bay_ends_at_charges(), vec![OpenBayEnd { bay, end: Face::Fore, charge: fore_charge }]);
    // A solid bulkhead between the charge and the end closes the compartment before the bay.
    let wall = r.attach_internal(upper, 0.3, InternalKind::Bulkhead(Bulkhead::new(0.01).with_hole(crate::bulkhead::Hole::Solid))).unwrap();
    assert!(r.open_bay_ends_at_charges().is_empty());
    r.remove_internal(wall);
    // The aft end open: the charge behind the band is the one it faces.
    open_ends(&mut r, bay, false, true);
    assert_eq!(r.open_bay_ends_at_charges(), vec![OpenBayEnd { bay, end: Face::Aft, charge: aft_charge }]);
    open_ends(&mut r, bay, true, true);
    assert_eq!(r.open_bay_ends_at_charges().len(), 2);
    // Without a charge there is nothing to warn of.
    r.remove_internal(fore_charge);
    r.remove_internal(aft_charge);
    assert!(r.open_bay_ends_at_charges().is_empty());
}

#[test]
fn a_coupler_ending_inside_a_shoulder_is_housed_by_it() {
    let (mut r, _, _) = bay_rocket();
    let [nose, upper] = [0, 1].map(|i| r.parts()[i].id);
    let c = r.attach_internal(upper, 0.0, plain(0.05)).unwrap();
    r.move_internal(c, upper, -0.02).unwrap();
    // Spans 0.02 into the nose and 0.03 into the tube.
    assert_eq!(r.shoulder_housing(c), None, "no shoulder");
    r.set_dim(nose, Dim::ShoulderLength, 0.04).unwrap();
    assert_eq!(r.shoulder_housing(c), Some(nose));
    r.set_dim(nose, Dim::ShoulderLength, 0.02).unwrap();
    assert_eq!(r.shoulder_housing(c), None, "reaches past the shoulder's end");
    // The bay through the band is in no shoulder.
    let (r2, _, bay) = bay_rocket();
    assert_eq!(r2.shoulder_housing(bay), None);
}
