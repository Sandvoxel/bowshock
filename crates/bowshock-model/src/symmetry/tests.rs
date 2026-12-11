use std::f64::consts::TAU;

use super::{instance_letter, RadialField, Winner};
use crate::geometry::{NoseShape, PartKind, RadialKind, MAX_COUNT};
use crate::handles::Dim;
use crate::rocket::{RadialError, Rocket};
use crate::PartId;

fn finned(count: u8) -> (Rocket, PartId) {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2286, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
    let tube = r.insert(1, PartKind::BodyTube { length: 0.9, diameter: 0.0762 }).unwrap();
    let fins =
        r.attach_radial(tube, 0.78, 0.0, count, RadialKind::FinSet { root_chord: 0.12, tip_chord: 0.05, span: 0.0762, sweep: 0.06, thickness: 0.003 }).unwrap();
    (r, fins)
}

fn total_mass(r: &Rocket) -> f64 {
    r.radials().iter().map(|g| r.component_mass(g.id).unwrap().mass).sum()
}

#[test]
fn letters_count_like_spreadsheet_columns() {
    assert_eq!(instance_letter(0), "A");
    assert_eq!(instance_letter(2), "C");
    assert_eq!(instance_letter(25), "Z");
    assert_eq!(instance_letter(26), "AA");
}

#[test]
fn detach_frees_one_copy_at_its_own_angle_and_keeps_the_mass() {
    let (mut r, fins) = finned(3);
    let before = total_mass(&r);
    let free = r.detach_radial(fins, 1).unwrap();
    let (group, lone) = (r.radial(fins).unwrap(), r.radial(free).unwrap());
    assert_eq!((group.count, lone.count), (2, 1));
    // Copy B of three fins at 0, 120, 240 degrees leaves from 120.
    assert!((lone.angle - TAU / 3.0).abs() < 1e-12);
    assert_eq!(lone.name.as_deref(), Some("Fin B"));
    assert_eq!((lone.kind.clone(), lone.offset, lone.material), (group.kind.clone(), group.offset, group.material));
    assert!((total_mass(&r) - before).abs() < 1e-12, "{} vs {before}", total_mass(&r));
    // The rest is re-spaced from the first remaining copy.
    assert_eq!(group.angle, 0.0);
    // Detaching copy A starts the rest at B's angle.
    let (mut r, fins) = finned(4);
    r.detach_radial(fins, 0).unwrap();
    assert!((r.radial(fins).unwrap().angle - TAU / 4.0).abs() < 1e-12);
}

#[test]
fn the_remaining_copies_keep_their_original_letters() {
    let (mut r, fins) = finned(3);
    let a = r.detach_radial(fins, 0).unwrap();
    assert_eq!(r.radial(a).unwrap().name.as_deref(), Some("Fin A"));
    let g = r.radial(fins).unwrap();
    assert_eq!((g.copy_index(0), g.copy_index(1)), (1, 2), "the group reads B, C");
    // The next copy to leave is named by its own letter, not its place in the shrunken group.
    let b = r.detach_radial(fins, 0).unwrap();
    assert_eq!(r.radial(b).unwrap().name.as_deref(), Some("Fin B"));
    // The lettering survives a save, and a new count starts over.
    let (mut r, fins) = finned(4);
    r.detach_radial(fins, 0).unwrap();
    assert_eq!(r.radial(fins).unwrap().letters, vec![1, 2, 3]);
    assert_eq!(Rocket::from_bytes(&r.to_bytes()).unwrap(), r);
    let kind = r.radial(fins).unwrap().kind.clone();
    assert!(r.set_radial(fins, kind, 2));
    assert!(r.radial(fins).unwrap().letters.is_empty());
}

#[test]
fn detaching_keeps_the_remaining_copies_at_their_original_angles() {
    let (mut r, fins) = finned(3);
    let free = r.detach_radial(fins, 1).unwrap();
    let a = r.radial(fins).unwrap().angles();
    assert!((a[0] - 0.0).abs() < 1e-12 && (a[1] - 2.0 * TAU / 3.0).abs() < 1e-12, "{a:?}");
    // The overrides' copy indices and the JSON round trip survive.
    assert_eq!(Rocket::from_bytes(&r.to_bytes()).unwrap(), r);
    // Rotating the group rotates the remaining copies together.
    let g = r.radial(fins).unwrap().clone();
    r.move_radial(fins, g.parent, g.offset, 0.5).unwrap();
    let a = r.radial(fins).unwrap().angles();
    assert!((a[1] - a[0] - 2.0 * TAU / 3.0).abs() < 1e-9 && (a[0] - 0.5).abs() < 1e-9);
    r.move_radial(fins, g.parent, g.offset, 0.0).unwrap();
    // Rejoining the fin restores an evenly spaced group; a new count re-spaces.
    r.rejoin_radial(free, fins, Winner::Group).unwrap();
    let g = r.radial(fins).unwrap();
    assert!(g.instance_angles.is_none() && g.count == 3);
    let a = g.angles();
    assert!((a[1] - a[0] - TAU / 3.0).abs() < 1e-9 || (a[1] - a[0] + 2.0 * TAU / 3.0).abs() < 1e-9, "{a:?}");
    let (mut r, fins) = finned(4);
    r.detach_radial(fins, 3).unwrap();
    let kind = r.radial(fins).unwrap().kind.clone();
    assert!(r.set_radial(fins, kind, 2));
    assert!(r.radial(fins).unwrap().instance_angles.is_none());
}

#[test]
fn detach_shares_out_a_group_mass_override() {
    let (mut r, fins) = finned(3);
    r.set_mass_override(fins, Some(0.09));
    let free = r.detach_radial(fins, 2).unwrap();
    assert!((r.radial(free).unwrap().mass_override.unwrap() - 0.03).abs() < 1e-12);
    assert!((r.radial(fins).unwrap().mass_override.unwrap() - 0.06).abs() < 1e-12);
    assert!((total_mass(&r) - 0.09).abs() < 1e-12);
}

#[test]
fn split_all_makes_one_free_part_per_copy() {
    let (mut r, fins) = finned(4);
    let before = total_mass(&r);
    let ids = r.split_all_radial(fins).unwrap();
    assert_eq!(ids.len(), 4);
    assert_eq!(ids[0], fins);
    assert!(r.radials().iter().all(|g| g.count == 1));
    let angles: Vec<f64> = ids.iter().map(|id| r.radial(*id).unwrap().angle).collect();
    for (i, a) in angles.iter().enumerate() {
        assert!((a - TAU * i as f64 / 4.0).abs() < 1e-12);
    }
    let names: Vec<_> = ids.iter().map(|id| r.radial(*id).unwrap().name.clone().unwrap()).collect();
    assert_eq!(names, ["Fin A", "Fin B", "Fin C", "Fin D"]);
    assert!((total_mass(&r) - before).abs() < 1e-12);
    assert!(ids.iter().all(|id| r.is_free_fin(*id)));
}

#[test]
fn single_copies_and_unknown_ids_are_refused_or_unchanged() {
    let (mut r, fins) = finned(1);
    assert_eq!(r.detach_radial(fins, 0), Err(RadialError::NoSuchRadial));
    assert_eq!(r.split_all_radial(fins), Ok(vec![fins]));
    assert_eq!(r.detach_radial(999, 0), Err(RadialError::NoSuchRadial));
    let (mut r, fins) = finned(3);
    assert_eq!(r.detach_radial(fins, 3), Err(RadialError::NoSuchRadial));
}

#[test]
fn ids_stay_unique_and_the_document_round_trips() {
    let (mut r, fins) = finned(3);
    r.split_all_radial(fins).unwrap();
    let mut ids = r.ids();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), r.ids().len());
    let again = Rocket::from_bytes(&r.to_bytes()).unwrap();
    assert_eq!(again, r);
}

#[test]
fn an_unlinked_field_belongs_to_one_copy_and_the_rest_stay_shared() {
    let (mut r, fins) = finned(3);
    assert!(r.unlink_field(fins, 1, RadialField::Cant));
    assert!(!r.unlink_field(fins, 1, RadialField::Cant), "already unlinked");
    assert!(!r.unlink_field(fins, 3, RadialField::Cant), "no copy D");
    assert!(!r.unlink_field(fins, 1, RadialField::Length), "a fin has no length");
    // It starts at the group's value; editing the copy leaves the group and the siblings alone.
    assert_eq!(r.radial(fins).unwrap().override_of(1, RadialField::Cant), Some(0.0));
    let edit = r.set_instance_dim(fins, 1, Dim::Cant, 0.7).unwrap();
    // The cant limit (15 degrees) applies to a copy exactly as to the group.
    assert!((edit.applied - 15f64.to_radians()).abs() < 1e-12 && edit.limited.is_some());
    let edit = r.set_instance_dim(fins, 1, Dim::Cant, 0.0175).unwrap();
    assert_eq!(edit.limited, None);
    let g = r.radial(fins).unwrap();
    assert_eq!((g.cant, g.effective(0).cant, g.effective(2).cant), (0.0, 0.0, 0.0));
    assert_eq!(g.effective(1).cant, 0.0175);
    assert_eq!(r.instance_dim(fins, 1, Dim::Cant), Some(0.0175));
    assert_eq!(r.instance_dim(fins, 0, Dim::Cant), Some(0.0));
    // A field that is not overridden edits the group, and so reaches every copy that follows it.
    r.set_instance_dim(fins, 1, Dim::Span, 0.09).unwrap();
    assert_eq!(r.radial(fins).unwrap().effective(1).kind.fin_span(), Some(0.09));
    assert_eq!(r.radial(fins).unwrap().effective(0).kind.fin_span(), Some(0.09));
    assert_eq!(r.radial(fins).unwrap().override_summary(), "B: cant");
    // Relinking returns it to the group's value.
    assert!(r.relink_field(fins, 1, RadialField::Cant) && !r.relink_field(fins, 1, RadialField::Cant));
    assert_eq!(r.radial(fins).unwrap().effective(1).cant, 0.0);
    assert!(!r.radial(fins).unwrap().has_overrides());
}

#[test]
fn a_freeform_fin_or_a_single_copy_cannot_unlink_what_it_does_not_have() {
    let (mut r, fins) = finned(1);
    assert!(!r.unlink_field(fins, 0, RadialField::Cant), "nothing to unlink from");
    let (mut r2, fins2) = finned(3);
    r2.set_radial(fins2, RadialKind::FreeformFin { points: vec![(0.0, 0.0), (0.04, 0.05), (0.1, 0.0)], thickness: 0.003 }, 3);
    assert!(!r2.unlink_field(fins2, 0, RadialField::Span) && r2.unlink_field(fins2, 0, RadialField::Thickness));
    // Turning the fin into an ellipse drops the overrides of fields that no longer exist (a tip chord).
    r.set_radial(fins, RadialKind::FinSet { root_chord: 0.12, tip_chord: 0.05, span: 0.0762, sweep: 0.06, thickness: 0.003 }, 3);
    assert!(r.unlink_field(fins, 2, RadialField::TipChord) && r.unlink_field(fins, 2, RadialField::Cant));
    r.set_radial(fins, RadialKind::EllipticalFin { root_chord: 0.12, span: 0.0762, thickness: 0.003 }, 3);
    assert_eq!(r.radial(fins).unwrap().overridden_fields(2), [RadialField::Cant]);
}

#[test]
fn mass_follows_the_overridden_copy() {
    let (mut r, fins) = finned(3);
    let before = total_mass(&r);
    r.unlink_field(fins, 2, RadialField::Span);
    // Nothing has changed yet: the copy holds the group's own value.
    assert!((total_mass(&r) - before).abs() < 1e-15);
    r.set_instance_dim(fins, 2, Dim::Span, 0.1524).unwrap();
    let one = |span: f64| {
        let mut t = r.clone();
        t.relink_field(fins, 2, RadialField::Span);
        t.set_dim(fins, Dim::Span, span).unwrap();
        t.component_mass(fins).unwrap().mass / 3.0
    };
    let want = 2.0 * one(0.0762) + one(0.1524);
    let got = r.component_mass(fins).unwrap().mass;
    assert!((got - want).abs() < 1e-12 * want, "{got} vs {want}");
    assert!(got > before);
}

#[test]
fn detach_keeps_the_effective_values_and_reindexes_the_rest() {
    let (mut r, fins) = finned(4);
    r.unlink_field(fins, 1, RadialField::Cant);
    r.set_instance_dim(fins, 1, Dim::Cant, 0.05).unwrap();
    r.unlink_field(fins, 3, RadialField::Span);
    r.set_instance_dim(fins, 3, Dim::Span, 0.1).unwrap();
    let free = r.detach_radial(fins, 1).unwrap();
    let (lone, rest) = (r.radial(free).unwrap(), r.radial(fins).unwrap());
    assert_eq!(lone.cant, 0.05);
    assert!(!lone.has_overrides());
    // D becomes C of the three that are left.
    assert_eq!((rest.count, rest.overrides.len()), (3, 1));
    assert_eq!(rest.effective(2).kind.fin_span(), Some(0.1));
    assert_eq!(rest.override_summary(), "C: height");
    assert_eq!(rest.effective(0).cant, 0.0);
    // Split all freezes each copy's effective values.
    let ids = r.split_all_radial(fins).unwrap();
    let spans: Vec<_> = ids.iter().map(|id| r.radial(*id).unwrap().kind.fin_span().unwrap()).collect();
    assert_eq!(spans, [0.0762, 0.0762, 0.1]);
    assert!(r.radials().iter().all(|g| !g.has_overrides()));
}

#[test]
fn rejoin_lets_the_group_or_the_part_win() {
    let (mut r, fins) = finned(3);
    let free = r.detach_radial(fins, 1).unwrap();
    r.set_dim(free, Dim::Span, 0.09).unwrap();
    r.set_dim(free, Dim::Cant, 0.02).unwrap();
    assert!(r.can_rejoin(free, fins) && !r.can_rejoin(fins, free) && !r.can_rejoin(free, free));
    assert_eq!(r.rejoin_candidates(free), [fins]);
    let mut by_group = r.clone();
    assert_eq!(by_group.rejoin_radial(free, fins, Winner::Group), Ok(3));
    assert!(by_group.radial(free).is_none());
    let g = by_group.radial(fins).unwrap();
    assert_eq!((g.count, g.kind.fin_span(), g.cant), (3, Some(0.0762), 0.0));
    let mut by_part = r.clone();
    assert_eq!(by_part.rejoin_radial(free, fins, Winner::Part), Ok(3));
    let g = by_part.radial(fins).unwrap();
    assert_eq!((g.count, g.kind.fin_span(), g.cant), (3, Some(0.09), 0.02));
    assert!(by_part.radial(free).is_none());
    // A lug is not a fin, and a full group takes no more.
    let tube = r.parts()[1].id;
    let lug = r.attach_radial(tube, 0.1, 1.0, 1, RadialKind::LaunchLug { length: 0.05, diameter: 0.01 }).unwrap();
    assert_eq!(r.rejoin_radial(lug, fins, Winner::Group), Err(RadialError::NoSuchRadial));
    let (mut full, big) = finned(MAX_COUNT);
    let other = full.attach_radial(full.parts()[1].id, 0.5, 0.0, 1, full.radial(big).unwrap().kind.clone()).unwrap();
    assert_eq!(full.rejoin_radial(other, big, Winner::Group), Err(RadialError::BadCount));
}

#[test]
fn rejoin_keeps_the_total_mass_when_the_group_wins() {
    let (mut r, fins) = finned(3);
    r.set_mass_override(fins, Some(0.09));
    let free = r.detach_radial(fins, 2).unwrap();
    let before = total_mass(&r);
    r.rejoin_radial(free, fins, Winner::Group).unwrap();
    assert!((total_mass(&r) - before).abs() < 1e-12, "{} vs {before}", total_mass(&r));
}

#[test]
fn overrides_survive_the_json_round_trip_and_old_documents_load() {
    let (mut r, fins) = finned(3);
    r.unlink_field(fins, 1, RadialField::Cant);
    r.set_instance_dim(fins, 1, Dim::Cant, 0.02).unwrap();
    assert_eq!(Rocket::from_bytes(&r.to_bytes()).unwrap(), r);
    // A document with no overrides never mentions them (the field defaults), so older files load unchanged.
    let (plain, _) = finned(3);
    assert!(!crate::format::cbor_text(&plain).contains("overrides"));
}

#[test]
fn removing_the_count_drops_the_overrides() {
    let (mut r, fins) = finned(3);
    r.unlink_field(fins, 2, RadialField::Cant);
    let kind = r.radial(fins).unwrap().kind.clone();
    assert!(r.set_radial(fins, kind.clone(), 3) && r.radial(fins).unwrap().has_overrides());
    // Fewer copies drop the overrides of copies that no longer exist.
    assert!(r.set_radial(fins, kind.clone(), 2));
    assert!(!r.radial(fins).unwrap().has_overrides());
    r.unlink_field(fins, 1, RadialField::Cant);
    // A different count re-spaces the group, and its overrides would be lost.
    assert!(r.set_radial(fins, kind, 4));
    assert!(!r.radial(fins).unwrap().has_overrides());
}
