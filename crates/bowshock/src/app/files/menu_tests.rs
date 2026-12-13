//! Save, the modal dialogs and importing `.ork` files that embed thrust curves.

use super::*;
fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("bowshock-{}-{name}", std::process::id()))
}

/// Saving clears the dirty dot and says what was saved; the saved file enters the recent list.
#[test]
fn save_clears_dirty_and_reports() {
    let path = temp("hpr_l1_cert.bowshock");
    let mut ctx = Ctx::new();
    example(&mut BuildCtx::new(&mut ctx, &mut bowshock_build::drag::Drags::default()));
    ctx.doc.edit("Rename", |r| r.name = "x".to_string());
    assert!(ctx.doc.is_dirty());
    save_to(&mut ctx, &path);
    std::fs::remove_file(&path).ok();
    assert!(!ctx.doc.is_dirty());
    assert_eq!(ctx.notice.as_ref().map(|n| n.0.clone()), Some(format!("Saved {}.{EXTENSION}", ctx.doc.title())));
    assert_eq!(ctx.recent.paths().len(), 1);
}

/// The export and print dialogs hold the app: other commands are swallowed, Escape closes them, and an empty rocket opens none.
#[test]
fn the_export_and_print_dialogs_are_modal() {
    use crate::app::App;
    use bowshock_build::export;
    use bowshock_chrome::print;
    let mut app = App::with_example();
    let _ = app.update(Message::Export(export::Message::Open));
    assert!(app.export.is_open());
    let _ = app.update(Message::New);
    assert!(!app.ctx().doc.rocket().parts().is_empty(), "New is swallowed while the dialog is up");
    let _ = app.update(Message::Cancel);
    assert!(!app.export.is_open());
    let _ = app.update(Message::Print(print::Message::Open));
    assert!(app.print.is_open());
    let _ = app.update(Message::Cancel);
    assert!(!app.print.is_open());
    let _ = app.update(Message::New);
    let _ = app.update(Message::Export(export::Message::Open));
    assert!(!app.export.is_open(), "nothing to export from an empty rocket");
}

#[test]
fn print_enter_only_opens_a_picker_when_save_is_enabled() {
    use crate::app::{App, KeyPress};
    use bowshock_chrome::print::{self, Section};
    use iced::keyboard::{key::Named, Key, Modifiers};

    let mut app = App::with_example();
    let press = |key, captured| Message::Key(KeyPress { key: Key::Named(key), modifiers: Modifiers::empty(), captured });
    let _ = app.update(Message::Print(print::Message::Open));
    for section in [Section::Report, Section::Parts, Section::Fins, Section::Rings, Section::Wraps, Section::Marking, Section::Table] {
        let _ = app.update(Message::Print(print::Message::Toggle(section, false)));
    }
    assert_eq!(app.update(press(Named::Enter, false)).units(), 0, "the disabled Save button must not have an active default key");
    let _ = app.update(Message::Print(print::Message::Toggle(Section::Parts, true)));
    assert_eq!(app.update(press(Named::Enter, true)).units(), 0, "Enter handled by a widget must not reach the default action");
    assert_eq!(app.update(press(Named::Enter, false)).units(), 1, "Enter must start one picker once there is something to print");
    assert_eq!(app.update(press(Named::Enter, false)).units(), 0, "repeating Enter must not start a second picker");
    let _ = app.update(press(Named::Escape, false));
    assert!(app.print.is_open(), "Escape must not close the dialog while its picker is pending");
}

/// A ZIP of stored entries (the importer does not check CRCs).
fn stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut zip, mut central) = (Vec::new(), Vec::new());
    for (name, data) in entries {
        let offset = zip.len() as u32;
        for (bytes, header) in [(&mut zip, true), (&mut central, false)] {
            bytes.extend_from_slice(if header { &[0x50, 0x4b, 3, 4] } else { &[0x50, 0x4b, 1, 2, 20, 0] });
            bytes.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            bytes.extend_from_slice(&(data.len() as u32).to_le_bytes());
            bytes.extend_from_slice(&(data.len() as u32).to_le_bytes());
            bytes.extend_from_slice(&(name.len() as u16).to_le_bytes());
            bytes.extend_from_slice(&[0, 0]);
            if !header {
                bytes.extend_from_slice(&[0; 10]);
                bytes.extend_from_slice(&offset.to_le_bytes());
            }
            bytes.extend_from_slice(name.as_bytes());
            if header {
                bytes.extend_from_slice(data);
            }
        }
    }
    let start = zip.len() as u32;
    zip.extend_from_slice(&central);
    zip.extend_from_slice(&[0x50, 0x4b, 5, 6, 0, 0, 0, 0]);
    zip.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    zip.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    zip.extend_from_slice(&(central.len() as u32).to_le_bytes());
    zip.extend_from_slice(&start.to_le_bytes());
    zip.extend_from_slice(&[0, 0]);
    zip
}

/// A design whose configurations fly the given `(designation, manufacturer, digest)` motors from one mount.
fn ork_with(motors: &[(&str, &str, &str)]) -> String {
    let ids = ["c1", "c2", "c3", "c4"];
    let configs: String = ids
        .iter()
        .take(motors.len())
        .enumerate()
        .map(|(i, id)| format!("<motorconfiguration configid=\"{id}\"{}/>", if i == 0 { " default=\"true\"" } else { "" }))
        .collect();
    let motors: String = motors
        .iter()
        .zip(ids)
        .map(|((d, m, g), id)| {
            format!("<motor configid=\"{id}\"><manufacturer>{m}</manufacturer><digest>{g}</digest><designation>{d}</designation><diameter>0.038</diameter><length>0.356</length><delay>none</delay></motor>")
        })
        .collect();
    format!(
        "<openrocket version=\"1.11\"><rocket><name>t</name>{configs}<subcomponents><stage><name>s</name><subcomponents>\
         <nosecone><name>n</name><material type=\"bulk\" density=\"1050\">p</material><length>0.2</length><thickness>0.002</thickness><shape>ogive</shape><shapeparameter>1.0</shapeparameter><aftradius>0.025</aftradius></nosecone>\
         <bodytube><name>body</name><material type=\"bulk\" density=\"680.0\">Cardboard</material><length>0.86</length><radius>0.0508</radius><thickness>0.0013</thickness><subcomponents>\
         <innertube><name>mount</name><axialoffset method=\"bottom\">0.0</axialoffset><length>0.6</length><outerradius>0.0205</outerradius><thickness>0.0015</thickness>\
         <motormount><ignitionevent>automatic</ignitionevent><overhang>0.0</overhang>{motors}</motormount></innertube>\
         </subcomponents></bodytube></subcomponents></stage></subcomponents></rocket></openrocket>"
    )
}

const RSE: &str = "<engine-database><engine-list><engine mfg=\"AeroTech\" code=\"Q32N\" dia=\"38\" len=\"356\" initWt=\"647\" propWt=\"380.5\" delays=\"1000\">\
    <data><eng-data t=\"0\" f=\"0\" m=\"647\"/><eng-data t=\"1\" f=\"30\" m=\"500\"/><eng-data t=\"20\" f=\"0\" m=\"266.5\"/></data></engine></engine-list></engine-database>";

fn open_zip(ctx: &mut Ctx, tag: &str, ork: &str, curves: &[(&str, &str)]) {
    let names: Vec<String> = curves.iter().map(|(d, _)| format!("thrustcurves/{d}.rse")).collect();
    let mut entries: Vec<(&str, &[u8])> = vec![("rocket.ork", ork.as_bytes())];
    entries.extend(names.iter().zip(curves).map(|(n, (_, text))| (n.as_str(), text.as_bytes())));
    let path = std::env::temp_dir().join(format!("bowshock-embedded-{tag}-{}.ork", std::process::id()));
    std::fs::write(&path, stored_zip(&entries)).unwrap();
    open(&mut BuildCtx::new(ctx, &mut bowshock_build::drag::Drags::default()), &path);
    std::fs::remove_file(&path).ok();
}

/// The thrust curves stored in an `.ork` fly the motors that carry their digest: every name of the digest is a user motor with
/// the curve's data, the document's references name them by id, and nothing is fetched for them.
#[test]
fn an_ork_with_stored_thrust_curves_flies_them_without_a_lookup() {
    let mut ctx = Ctx::new();
    ctx.env.fetch_motors = true;
    let ork = ork_with(&[("Q33N", "AeroTech", "d1"), ("Q32N", "AeroTech", "d1"), ("Q34N", "Kuhns", "d1")]);
    open_zip(&mut ctx, "all", &ork, &[("d1", RSE)]);
    let rocket = ctx.doc.rocket();
    assert_eq!(rocket.configurations().len(), 3);
    let db = ctx.physics.motors();
    let curve = bowshock_motors::parse_rse(RSE).unwrap().remove(0);
    for (designation, manufacturer) in [("Q33N", "AeroTech"), ("Q32N", "AeroTech"), ("Q34N", "Kuhns")] {
        let reference = rocket
            .configurations()
            .iter()
            .flat_map(|c| c.motors.iter().filter_map(|s| s.motor.clone()))
            .find(|m| m.designation == designation)
            .unwrap_or_else(|| panic!("{designation} is not in a configuration"));
        assert!(reference.id.starts_with("eng:") && reference.manufacturer == manufacturer, "{reference:?}");
        let motor = find_motor(db, &reference).unwrap_or_else(|| panic!("{designation} does not resolve"));
        assert_eq!(motor.id, reference.id);
        assert_eq!((motor.designation.as_str(), motor.manufacturer.as_str()), (designation, manufacturer));
        assert_eq!(motor.points, curve.points);
        assert!((motor.total_impulse() - curve.total_impulse()).abs() < 1e-9 && motor.total_impulse() > 100.0);
        assert!((motor.total_mass - 0.647).abs() < 1e-9 && (motor.propellant_mass - 0.3805).abs() < 1e-9);
        let index = db.position(&motor.id).unwrap();
        assert_eq!(ctx.physics.motor_origin(index), super::super::physics::MotorOrigin::File);
    }
    assert!(super::super::motor_fetch::missing(rocket, db).is_empty());
    ctx.physics.sync(ctx.doc.rocket(), ctx.doc.revision(), ctx.units, false);
    assert!(!ctx.physics.warnings().iter().any(|w| w.message.contains("not in the motor database")), "{:?}", ctx.physics.warnings());
    assert!(ctx.import_notes.iter().any(|n| n == "3 motors use thrust curves stored in the file (Q33N, Q32N, Q34N)"), "{:?}", ctx.import_notes);
    let _ = super::super::motor_fetch::start(&mut ctx);
    assert!(!ctx.notice.as_ref().is_some_and(|n| n.0.starts_with("Fetching")), "no lookup for motors the file carries");
}

/// A catalogue motor keeps the catalogue entry, and a digest without a stored curve stays missing (and is looked up).
#[test]
fn a_catalogue_motor_or_an_unstored_digest_is_not_taken_from_the_file() {
    let mut ctx = Ctx::new();
    let ork = ork_with(&[("H128W", "AeroTech", "d1"), ("X999Q", "Nobody", "d9"), ("Q32N", "AeroTech", "d1")]);
    open_zip(&mut ctx, "mixed", &ork, &[("d1", RSE)]);
    let rocket = ctx.doc.rocket();
    let named = |d: &str| rocket.configurations().iter().flat_map(|c| c.motors.iter().filter_map(|s| s.motor.clone())).find(|m| m.designation == d).unwrap();
    assert!(named("H128W").id.is_empty(), "the catalogue's H128W stays a name");
    assert!(named("X999Q").id.is_empty());
    assert!(named("Q32N").id.starts_with("eng:"));
    assert_eq!(super::super::motor_fetch::missing(rocket, ctx.physics.motors()), vec![MotorRef::new("X999Q", "Nobody")]);
    assert!(ctx.import_notes.iter().any(|n| n == "1 motor uses a thrust curve stored in the file (Q32N)"), "{:?}", ctx.import_notes);
    // A curve that cannot be read is noted, and its motor is left to the lookup.
    let ork = ork_with(&[("Q35N", "AeroTech", "0123456789abcdef")]);
    open_zip(&mut ctx, "broken", &ork, &[("0123456789abcdef", "<engine-database/>")]);
    assert!(ctx.import_notes.iter().any(|n| n.starts_with("thrust curve 01234567… in the file could not be read: ")), "{:?}", ctx.import_notes);
    assert_eq!(super::super::motor_fetch::missing(ctx.doc.rocket(), ctx.physics.motors()), vec![MotorRef::new("Q35N", "AeroTech")]);
}
