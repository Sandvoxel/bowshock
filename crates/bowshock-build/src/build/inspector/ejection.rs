//! The ejection charge's rows of the inspector, and the vent holes of a tube or coupler. A charge is a part (see
//! [`bowshock_model::InternalKind::EjectionCharge`]): black powder in a canister the user places in a tube, firing the joint at
//! the end of the tube it faces, against the shear pins of that joint. The model works the rest out from the parts
//! ([`bowshock_model::Ejection`]: the compartment, the charge from the pressure, the force on the bulkhead against the pins);
//! this builds the rows and says what an edit does. The flight adds what it asks of the pins (`bowshock_sim::joint_load`, flown
//! with the default launch like the other flight chips).
//!
//! Charges are a planning tool: nothing here changes what the flight or the recovery plan does. A parachute that opens a joint
//! with no charge in its tube gets one muted hint line with the calculator's grams and a button that places a charge there.

use std::time::{SystemTime, UNIX_EPOCH};

use bowshock_model::{
    ChargeRole, ChargeSetup, JointFit, PartId, PartKind, Packing, PinKind, Rocket, SizeBy, TestShot, Vent, CHARGE_LENGTH, HIGH_ALTITUDE, MAX_PINS, MAX_TESTS,
    MIN_MARGIN, PIN_SAFETY, VENT_MAX_COUNT,
};
use bowshock_sim::joint_load::LoadCause;
use iced::widget::{row, text, Space};
use iced::{Element, Fill, Widget};

use super::form::{choose, text_row, value_row};
use super::part::Params;
use super::Message;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_2, TEXT_LABEL};
use bowshock_ui::units::{self, Quantity, UnitSystem};
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::chip::{chip, Severity};
use bowshock_ui::widgets::field::{checkbox, labeled};
use bowshock_ui::widgets::tip;
use bowshock_ui::widgets::unit_input::{unit_input, State};

/// One change to an ejection charge's [`ChargeSetup`], from a field of the inspector.
#[derive(Clone, Debug, PartialEq)]
pub enum ChargeEdit {
    /// Primary or backup.
    Role(ChargeRole),
    /// The charge (kg); `None` is the calculator's.
    Charge(Option<f64>),
    /// The joint it fires, named by the part just aft of it; `None` is automatic.
    Joint(Option<PartId>),
    /// The number of shear pins.
    Pins(u8),
    /// What the pins are.
    Pin(PinKind),
    /// The strength (N) of a custom pin.
    PinStrength(f64),
    /// What the charge is sized from.
    SizeBy(SizeBy),
    /// The pressure (Pa) it is sized for; `None` is the default.
    Pressure(Option<f64>),
    /// The margin over what the pins need.
    Margin(f64),
    /// How snug the joint fits.
    Fit(JointFit),
    /// The friction hold (N) of the fit; `None` is the fit's.
    Friction(Option<f64>),
    /// What the parachute is packed with.
    Packing(Packing),
    /// A new shot of the ground-test log, today's date, the charge now in use, not passed.
    AddTest,
    /// A new shot of the ground-test log, today's date, this charge (kg), not passed (a step of the ladder).
    AddTestAt(f64),
    /// Remove shot `n` of the log.
    DeleteTest(usize),
    /// The date of shot `n`.
    TestDate(usize, String),
    /// The charge (kg) of shot `n`.
    TestCharge(usize, f64),
    /// Whether shot `n` came apart cleanly.
    TestPassed(usize, bool),
    /// The note of shot `n`.
    TestNote(usize, String),
}

impl ChargeEdit {
    /// `setup` with this change made; `charge` (kg) is the charge in use now, which a new test shot fires.
    pub fn apply(self, mut setup: ChargeSetup, charge: f64) -> ChargeSetup {
        match self {
            ChargeEdit::Role(r) => setup.role = r,
            ChargeEdit::Charge(c) => setup.charge = c,
            ChargeEdit::Joint(j) => setup.joint = j,
            ChargeEdit::Pins(n) => setup.pins = n,
            ChargeEdit::Pin(kind) => setup.pin = kind,
            ChargeEdit::PinStrength(n) => setup.pin = PinKind::Custom(n),
            ChargeEdit::SizeBy(s) => setup.size_by = s,
            ChargeEdit::Pressure(p) => setup.pressure = p,
            ChargeEdit::Margin(m) => setup.margin = m,
            ChargeEdit::Fit(f) => setup.fit = f,
            ChargeEdit::Friction(f) => setup.friction = f,
            ChargeEdit::Packing(p) => setup.packing = p,
            ChargeEdit::AddTest | ChargeEdit::AddTestAt(_) => {
                let charge = if let ChargeEdit::AddTestAt(c) = self { c } else { charge };
                if setup.tests.len() < MAX_TESTS {
                    setup.tests.push(TestShot { date: today(), charge, passed: false, note: String::new() });
                }
            }
            ChargeEdit::DeleteTest(n) => {
                if n < setup.tests.len() {
                    setup.tests.remove(n);
                }
            }
            ChargeEdit::TestDate(n, date) => {
                if let Some(t) = setup.tests.get_mut(n) {
                    t.date = date;
                }
            }
            ChargeEdit::TestCharge(n, c) => {
                if let Some(t) = setup.tests.get_mut(n) {
                    t.charge = c;
                }
            }
            ChargeEdit::TestPassed(n, passed) => {
                if let Some(t) = setup.tests.get_mut(n) {
                    t.passed = passed;
                }
            }
            ChargeEdit::TestNote(n, note) => {
                if let Some(t) = setup.tests.get_mut(n) {
                    t.note = note;
                }
            }
        }
        setup
    }

    /// The undo step's label.
    pub fn undo_label(&self) -> &'static str {
        match self {
            ChargeEdit::Role(_) => "Set charge role",
            ChargeEdit::Charge(_) => "Edit ejection charge",
            ChargeEdit::Joint(_) => "Set charge joint",
            ChargeEdit::Pins(_) => "Edit shear pins",
            ChargeEdit::Pin(_) | ChargeEdit::PinStrength(_) => "Edit shear pin type",
            ChargeEdit::SizeBy(_) => "Set charge sizing",
            ChargeEdit::Pressure(_) => "Edit ejection pressure",
            ChargeEdit::Margin(_) => "Edit ejection margin",
            ChargeEdit::Fit(_) => "Set joint fit",
            ChargeEdit::Friction(_) => "Edit friction hold",
            ChargeEdit::Packing(_) => "Set packing",
            ChargeEdit::AddTest | ChargeEdit::AddTestAt(_) => "Add test shot",
            ChargeEdit::DeleteTest(_) => "Delete test shot",
            ChargeEdit::TestDate(..) | ChargeEdit::TestCharge(..) | ChargeEdit::TestPassed(..) | ChargeEdit::TestNote(..) => "Edit test shot",
        }
    }

    /// What a run of the same kind of edit merges on (a scrub or a typed text is one undo step), or `None` for an edit that
    /// is a step on its own.
    pub fn key(&self) -> Option<String> {
        Some(match self {
            ChargeEdit::Charge(_) => "charge".into(),
            ChargeEdit::Pressure(_) => "pressure".into(),
            ChargeEdit::Margin(_) => "margin".into(),
            ChargeEdit::Friction(_) => "friction".into(),
            ChargeEdit::PinStrength(_) => "pin-strength".into(),
            ChargeEdit::TestDate(n, _) => format!("date{n}"),
            ChargeEdit::TestCharge(n, _) => format!("shot{n}"),
            ChargeEdit::TestNote(n, _) => format!("note{n}"),
            _ => return None,
        })
    }
}

/// One change to the vent holes of a tube or coupler, from a field of the inspector.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VentEdit {
    /// Holes on (the default three, the rule's size) or off.
    On(bool),
    /// This many holes of the rule's diameter (the rule's suggestion).
    Suggested(u8),
    /// The number of holes.
    Count(u8),
    /// The diameter (m) of each; `None` is the rule's.
    Diameter(Option<f64>),
}

impl VentEdit {
    /// The vent holes `current` with this change made (`None` for none).
    pub fn apply(self, current: Option<Vent>) -> Option<Vent> {
        match self {
            VentEdit::On(true) => Some(current.unwrap_or_default()),
            VentEdit::On(false) => None,
            VentEdit::Suggested(count) => Some(Vent { count, diameter: None }),
            VentEdit::Count(count) => current.map(|v| Vent { count, ..v }),
            VentEdit::Diameter(diameter) => current.map(|v| Vent { diameter, ..v }),
        }
    }

    /// The undo step's label.
    pub fn undo_label(self) -> &'static str {
        match self {
            VentEdit::Suggested(_) => "Apply suggested vent holes",
            VentEdit::On(_) => "Set vent holes",
            VentEdit::Count(_) => "Edit vent hole count",
            VentEdit::Diameter(_) => "Edit vent hole size",
        }
    }

    /// What a scrub of the same field merges on.
    pub fn key(self) -> &'static str {
        match self {
            VentEdit::Suggested(_) => "suggested",
            VentEdit::On(_) => "on",
            VentEdit::Count(_) => "count",
            VentEdit::Diameter(_) => "diameter",
        }
    }
}

/// Places a new ejection charge in the tube beside the joint recovery device `device` opens, at the end of the tube that joint
/// is at (the device's own tube when it is one of the two). `None` when the device opens no joint with a tube beside it.
pub fn add_charge(r: &mut Rocket, device: PartId) -> Option<PartId> {
    let plan = r.recovery_plan();
    let d = plan.device(device)?;
    let (fore, aft) = d.opens?.between;
    let is_tube = |id: PartId| r.part(id).is_some_and(|p| matches!(p.kind, PartKind::BodyTube { .. }));
    let tube = [d.parent, fore, aft].into_iter().find(|&t| (t == fore || t == aft) && is_tube(t))?;
    // The joint is the tube's aft end when the tube is the one fore of it.
    let offset = if tube == fore { r.part(tube)?.kind.length() - CHARGE_LENGTH } else { 0.0 };
    r.attach_internal(tube, offset.max(0.0), bowshock_model::InternalKind::EjectionCharge { setup: ChargeSetup::default() }).ok()
}

/// Today's date as `YYYY-MM-DD` (UTC).
fn today() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    iso_date(i64::try_from(secs / 86_400).unwrap_or(0))
}

/// The date `days` after 1970-01-01 as `YYYY-MM-DD` (the proleptic Gregorian calendar, H. Hinnant's `civil_from_days`).
fn iso_date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// A one-line muted note.
fn muted<'a>(words: impl Into<String>) -> Element<'a, Message> {
    text(words.into()).size(TEXT_LABEL).style(theme::muted).boxed()
}

/// The name of part `id`.
pub(super) fn name(rocket: &Rocket, id: PartId) -> String {
    rocket.part_label(id).unwrap_or_else(|| "?".to_string())
}

/// A joint as the parts either side of it name it: `Nose cone | Body tube`.
pub(super) fn between(rocket: &Rocket, j: &bowshock_model::RecoveryJoint) -> String {
    format!("{} | {}", name(rocket, j.between.0), name(rocket, j.between.1))
}

/// A numeric field wired to a message: automatic (dashed; an inactive `AUTO` badge to click when typed over) while `auto`. `set` makes the message
/// of a typed or scrubbed value (`true` while scrubbing); `reset` is the message of the badge click that returns to automatic.
fn field<'a>(
    p: &Params<'a>,
    label: &'static str,
    value: f64,
    quantity: Quantity,
    auto: bool,
    set: impl Fn(f64, bool) -> Message + Clone + 'a,
    reset: Option<Message>,
) -> Element<'a, Message> {
    let (scrub, commit) = (set.clone(), set);
    let input = unit_input(label, value, quantity, &p.form.ctx.units).on_scrub(move |v| scrub(v, true)).on_commit(move |v| commit(v, false));
    match (auto, reset) {
        (true, _) => input.state(State::Auto).into(),
        (false, Some(reset)) => input.state(State::AutoOff).on_badge(reset).into(),
        (false, None) => input.into(),
    }
}

/// The volume in the units of the system: cubic inches when it shows lengths in inches or feet, else litres.
fn volume_text(volume: f64, system: UnitSystem) -> String {
    if matches!(Quantity::Length.unit_for(system).symbol, "in" | "ft") {
        format!("{:.0} in³", volume / (0.0254_f64).powi(3))
    } else {
        format!("{:.1} L", volume * 1000.0)
    }
}

/// A mass in the system's units to a tenth of a gram.
pub(super) fn grams(kg: f64, system: UnitSystem) -> String {
    units::with_unit_scaled(kg, Quantity::Mass, system, 1)
}

/// The rows of ejection charge part `id`: role, charge, joint, the pins and sizing, what it comes to, what the flight asks and
/// the ground-test plan. Empty for a part that is no charge.
pub fn rows<'a>(p: &Params<'a>, id: PartId) -> Vec<Element<'a, Message>> {
    let rocket: &'a Rocket = p.rocket;
    let Some(setup) = rocket.charge_setup(id) else { return Vec::new() };
    let system = p.form.ctx.units;
    let edit = move |change: ChargeEdit| Message::Charge(id, change, false);
    let mut rows: Vec<Element<'a, Message>> = Vec::new();

    let roles: Vec<(ChargeRole, String)> = ChargeRole::ALL.iter().map(|r| (*r, r.name().to_string())).collect();
    rows.push(labeled("Role", choose(roles, &setup.role, move |r| edit(ChargeEdit::Role(r)))));

    let Some(e) = rocket.charge(id) else {
        rows.push(muted("No compartment: put it in a body tube beside a joint."));
        return rows;
    };

    rows.push(field(
        p,
        "Charge",
        e.charge,
        Quantity::Mass,
        !e.stored,
        move |v, live| Message::Charge(id, ChargeEdit::Charge(Some(v)), live),
        Some(edit(ChargeEdit::Charge(None))),
    ));

    // The joint: the ends of its tube, or the automatic one.
    let auto = rocket.charge_auto_joint(id).map_or_else(|| "Auto".to_string(), |j| format!("Auto · {}", between(rocket, &j)));
    let mut options: Vec<(Option<PartId>, String)> = vec![(None, auto)];
    let joints = rocket.charge_joint_options(id);
    options.extend(joints.iter().map(|j| (Some(j.between.1), between(rocket, j))));
    let chosen = setup.joint.filter(|aft| joints.iter().any(|j| j.between.1 == *aft));
    rows.push(labeled("Joint", choose(options, &chosen, move |j| edit(ChargeEdit::Joint(j)))));

    // The pins and the sizing are the joint's primary charge's: a backup follows it.
    let aft = e.joint.between.1;
    let primary = (setup.role == ChargeRole::Backup)
        .then(|| rocket.charges_at(aft).into_iter().find(|&c| c != id && rocket.charge_setup(c).is_some_and(|s| s.role == ChargeRole::Primary)))
        .flatten();
    let rules = primary.and_then(|c| rocket.charge_setup(c)).unwrap_or(setup);
    match primary {
        Some(c) => rows.push(muted(format!("Pins and sizing follow {}", name(rocket, c)))),
        None => rows.extend(pin_rows(p, id, setup)),
    }

    // What it comes to.
    let d = e.compartment.inner_diameter;
    rows.push(text_row(
        "Volume",
        format!(
            "{} · Ø{} × {}",
            volume_text(e.volume, system),
            units::with_unit(d, Quantity::Length, system),
            units::with_unit(e.compartment.free_length, Quantity::Length, system)
        ),
    ));
    let recommended = match setup.role {
        ChargeRole::Primary => format!("{} at {}", grams(e.recommended, system), units::with_unit_scaled(e.sized_pressure, Quantity::Pressure, system, 1)),
        ChargeRole::Backup => format!("{} (backup rule)", grams(e.recommended, system)),
    };
    let use_it = (setup.charge.is_some_and(|c| (c - e.recommended).abs() > 1e-9)).then(|| {
        button("Use", Weight::Ghost).small().tooltip("Back to the calculator's charge").on_press(edit(ChargeEdit::Charge(None))).into()
    });
    rows.push(value_row("Recommended", recommended, use_it));

    let (severity, words) = if e.pins == 0 {
        (Severity::Ok, "no pins".to_string())
    } else if e.breaks() {
        (Severity::Ok, format!("×{:.1}", e.margin))
    } else {
        (Severity::Warn, format!("×{:.1}: below {MIN_MARGIN:.1}", e.margin))
    };
    let mut force = units::with_unit_scaled(e.force, Quantity::Force, system, 0);
    if setup.charge.is_some() {
        force.push_str(&format!(" at {}", units::with_unit_scaled(e.pressure, Quantity::Pressure, system, 1)));
    }
    rows.push(labeled(
        "Force",
        row![text(force).font(MONO).size(12.5).style(theme::ink), Element::from(chip(severity, words))].spacing(SPACE_2).align_y(iced::Center).boxed(),
    ));
    if !e.breaks() && e.pins > 0 {
        rows.push(text_row(
            "To break them",
            format!("{} for ×{:.1} margin", grams(e.mass_for_pins(e.pins), system), e.sized_margin.max(MIN_MARGIN)),
        ));
    }

    rows.extend(vent_inline(p, e.compartment.part, e.joint.between.1, e.fit, e.leak_area));
    rows.extend(flight_rows(p, &e));
    rows.push(muted(rules.packing.note()));
    rows.push(test_line(p, setup));
    rows
}

/// The pins and the sizing of a joint's primary charge: how many of what, what the charge is sized from, what it is packed with.
fn pin_rows<'a>(p: &Params<'a>, id: PartId, setup: &ChargeSetup) -> Vec<Element<'a, Message>> {
    let edit = move |change: ChargeEdit| Message::Charge(id, change, false);
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    let counts: Vec<(u8, String)> = (0..=MAX_PINS).map(|n| (n, if n == 0 { "No pins".to_string() } else { n.to_string() })).collect();
    let mut kinds: Vec<(PinKind, String)> = PinKind::PRESETS.iter().map(|k| (*k, k.name().replace(" nylon", ""))).collect();
    kinds.push((PinKind::Custom(setup.pin.lower()), "Custom".to_string()));
    rows.push(labeled(
        "Shear pins",
        row![choose(counts, &setup.pins, move |n| edit(ChargeEdit::Pins(n))), choose(kinds, &setup.pin, move |k| edit(ChargeEdit::Pin(k)))]
            .spacing(SPACE_2)
            .align_y(iced::Center)
            .boxed(),
    ));
    if let PinKind::Custom(n) = setup.pin {
        rows.push(field(p, "Pin strength", n, Quantity::Force, false, move |v, live| Message::Charge(id, ChargeEdit::PinStrength(v), live), None));
    }
    let fits: Vec<(JointFit, String)> = JointFit::ALL.iter().map(|f| (*f, f.name().to_string())).collect();
    rows.push(labeled("Fit", choose(fits, &setup.fit, move |f| edit(ChargeEdit::Fit(f)))));
    rows.push(field(
        p,
        "Friction hold",
        setup.friction.unwrap_or_else(|| setup.fit.friction()),
        Quantity::Force,
        setup.friction.is_none(),
        move |v, live| Message::Charge(id, ChargeEdit::Friction(Some(v)), live),
        Some(edit(ChargeEdit::Friction(None))),
    ));
    let sizes = vec![(SizeBy::Pressure, "Pressure".to_string()), (SizeBy::Force, "Force".to_string())];
    rows.push(labeled("Size by", choose(sizes, &setup.size_by, move |s| edit(ChargeEdit::SizeBy(s)))));
    match setup.size_by {
        SizeBy::Pressure => {
            let value = setup.pressure.unwrap_or(bowshock_model::DEFAULT_PRESSURE);
            rows.push(field(
                p,
                "Pressure",
                value,
                Quantity::Pressure,
                setup.pressure.is_none(),
                move |v, live| Message::Charge(id, ChargeEdit::Pressure(Some(v)), live),
                Some(edit(ChargeEdit::Pressure(None))),
            ));
        }
        SizeBy::Force => {
            rows.push(field(p, "Margin ×", setup.margin, Quantity::Scalar, false, move |v, live| Message::Charge(id, ChargeEdit::Margin(v), live), None));
        }
    }
    let packings: Vec<(Packing, String)> = Packing::ALL.iter().map(|k| (*k, k.name().to_string())).collect();
    rows.push(labeled("Packing", choose(packings, &setup.packing, move |k| edit(ChargeEdit::Packing(k)))));
    rows
}

/// What the flight asks of the pins of the joint: the peak load and when, the pins that hold it at both bounds and whether the
/// ones the joint has do, and the note for a high joint.
fn flight_rows<'a>(p: &Params<'a>, e: &bowshock_model::Ejection) -> Vec<Element<'a, Message>> {
    let system = p.form.ctx.units;
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    let report = p.flight.as_ref().and_then(|f| f.joints.iter().find(|j| j.aft == e.joint.between.1).copied());
    if let Some(report) = report {
        let load = report.load;
        let check = e.pin_check(load.peak);
        let cause = match load.cause {
            LoadCause::Drag => "drag",
            LoadCause::TrappedAir => "trapped air",
            LoadCause::Burnout => "burnout",
            LoadCause::OpeningShock => "opening shock",
            LoadCause::Hanging => "hanging",
        };
        let peak = if load.peak > 0.0 {
            format!("{} at {:.0} s · {cause}", units::with_unit_scaled(load.peak, Quantity::Force, system, 0), load.time)
        } else {
            "none: only squeezed".to_string()
        };
        rows.push(text_row("Flight load", peak));
        if let Some(bay) = report.bay.filter(|b| b.peak > 0.0) {
            rows.push(text_row("Bay over-pressure", format!("{} at {:.0} s", units::with_unit_scaled(bay.peak, Quantity::Pressure, system, 2), bay.time)));
        }
        let (severity, label, note) = pins_needed(e, &check, system);
        rows.push(labeled("Pins needed", Element::from(chip(severity, label))));
        rows.push(muted(note));
        if !check.breaks_recommended {
            rows.push(text_row(
                "Charge",
                format!("breaks only {} pins: {} needed for those", e.max_pins(), grams(check.mass_to_break, system)),
            ));
        }
        if report.altitude > HIGH_ALTITUDE {
            rows.push(muted(format!(
                "Fires at {}: Fetter (2025) measured less pressure from black powder at altitude; add some charge and ground test.",
                units::with_unit_scaled(report.altitude, Quantity::Altitude, system, 0)
            )));
        }
    }
    rows
}

/// The recommendation for a joint's hold against the flight's peak load `check`: the chip (severity and words) and the muted
/// note under it. Either the friction fit is enough (no shear pins), or the pins that hold it together with the friction.
pub fn pins_needed(e: &bowshock_model::Ejection, check: &bowshock_model::PinCheck, system: UnitSystem) -> (Severity, String, String) {
    let friction = units::with_unit_scaled(check.friction, Quantity::Force, system, 0);
    if check.friction_enough {
        let note = format!(
            "Friction fit is enough (no shear pins): {friction} holds {} with ×{PIN_SAFETY:.0}{}",
            units::with_unit_scaled(check.load, Quantity::Force, system, 0),
            if e.pins > 0 { "; the pins fitted are extra" } else { "" }
        );
        return (Severity::Ok, "none".to_string(), note);
    }
    let few = check.recommended.saturating_sub(e.pins).max(1);
    let (severity, label) = if check.holds {
        (Severity::Ok, "pins hold".to_string())
    } else {
        (Severity::Warn, format!("{few} pin{} too few", if few > 1 { "s" } else { "" }))
    };
    let note = format!(
        "{} × {} (lower bound) / {} (upper), with {friction} of friction",
        check.recommended,
        e.pin.name().replace(" nylon", ""),
        check.recommended_upper
    );
    (severity, label, note)
}

/// The one muted line the inspector keeps of the ground tests (the plan and the log are in the Ground tests window): how many
/// shots are logged and the last that passed, with the button that opens it.
fn test_line<'a>(p: &Params<'a>, setup: &ChargeSetup) -> Element<'a, Message> {
    let open = button("Open…", Weight::Ghost).small().tooltip("The ground-test plan and log of every charge").on_press(Message::OpenGroundTests);
    row![text(super::ground_tests::summary(setup, p.form.ctx.units)).size(TEXT_LABEL).style(theme::muted).width(Fill), Element::from(open)]
        .spacing(SPACE_2)
        .align_y(iced::Center)
        .boxed()
}

/// Applies `change` to the setup of charge `id` in the document, as one undo step (a scrub, `live`, and the text typed into a
/// log's date or note merge into one). Used by the inspector and by the Ground tests window.
pub fn edit(ctx: &mut bowshock_app_core::Ctx, id: PartId, change: ChargeEdit, live: bool) {
    let typed = matches!(change, ChargeEdit::TestDate(..) | ChargeEdit::TestNote(..));
    let key = change.key().filter(|_| live || typed).map(|k| format!("charge:{id}:{k}"));
    let label = change.undo_label();
    let apply = |r: &mut Rocket| {
        let Some(setup) = r.charge_setup(id).cloned() else { return false };
        let charge = r.charge(id).map_or(0.0, |e| e.charge);
        r.set_charge_setup(id, change.apply(setup, charge))
    };
    match key {
        Some(key) => ctx.doc.edit_merging(label, &key, apply),
        None => ctx.doc.edit(label, apply),
    };
}

/// The hint under a parachute or streamer that opens the joint just fore of `aft`: one muted line with the calculator's charge
/// and a button that places one, only while no charge part fires that joint. Empty otherwise.
pub fn hint<'a>(p: &Params<'a>, device: PartId, aft: PartId) -> Vec<Element<'a, Message>> {
    if !p.rocket.charges_at(aft).is_empty() {
        return Vec::new();
    }
    let Some(e) = p.rocket.joint_ejection(aft) else { return Vec::new() };
    let system = p.form.ctx.units;
    let words = format!(
        "Add an ejection charge: ~{} at {}. Places a charge in the tube at this joint.",
        grams(e.recommended, system),
        units::with_unit_scaled(e.sized_pressure, Quantity::Pressure, system, 0)
    );
    vec![Element::from(button("Add ejection charge", Weight::Ghost).small().tooltip(words).on_press(Message::AddCharge(device)))]
}

/// The compact vent row of a charge's bay `tube`: the checkbox, the chip for what the holes do, the count and diameter while
/// there are holes, the rule's suggestion and a button that applies it. It edits the tube's own stored vent (the one the tube's
/// section shows), so the flight load and pins below follow at once. Empty when the bay cannot be vented.
fn vent_inline<'a>(p: &Params<'a>, tube: PartId, aft: PartId, fit: JointFit, leak_area: f64) -> Vec<Element<'a, Message>> {
    let Some(report) = p.rocket.vent_report(tube) else { return Vec::new() };
    let system = p.form.ctx.units;
    let edit = move |change: VentEdit| Message::Vent(tube, change, false);
    let mut head: Vec<Element<'a, Message>> = vec![checkbox("Vent holes", report.stored.is_some(), move |on| edit(VentEdit::On(on)))];
    head.push(Space::new().width(Fill).boxed());
    let (severity, words) = match (report.stored.is_some(), report.vented) {
        (_, true) => (Severity::Ok, "vented"),
        (true, false) => (Severity::Warn, "undersized"),
        (false, false) => (Severity::Warn, "sealed"),
    };
    head.push(chip(severity, words).into());
    let mut rows: Vec<Element<'a, Message>> = vec![row(head).spacing(SPACE_2).align_y(iced::Center).boxed()];
    if let Some(vent) = report.stored {
        let less = button("−", Weight::Ghost).small().tooltip("Fewer holes").on_press(edit(VentEdit::Count(vent.count.saturating_sub(1).max(1))));
        let more = button("+", Weight::Ghost).small().tooltip("More holes").on_press(edit(VentEdit::Count((vent.count + 1).min(VENT_MAX_COUNT))));
        let count = text(format!("{} ×", vent.count)).font(MONO).size(12.5).style(theme::ink);
        rows.push(row![Element::from(less), count, Element::from(more)].spacing(SPACE_2).align_y(iced::Center).boxed());
        // The size is a row of its own (a labelled field like the tube's own "Hole Ø"), so the stepper and the number never share
        // a width that is too small for both.
        rows.push(field(
            p,
            "Hole Ø",
            report.diameter,
            Quantity::Length,
            vent.diameter.is_none(),
            move |v, live| Message::Vent(tube, VentEdit::Diameter(Some(v)), live),
            Some(edit(VentEdit::Diameter(None))),
        ));
    }
    let rule = format!(
        "Altimeter rule (Knowles): {} × {} for {}",
        report.count,
        units::with_unit(report.suggested_diameter, Quantity::Length, system),
        volume_text(report.volume, system)
    );
    let leak_diameter = (4.0 * leak_area / std::f64::consts::PI).sqrt();
    let mut facts =
        vec![rule.clone(), format!("Joint leak ({} fit): like one Ø{} hole", fit.name(), units::with_unit_scaled(leak_diameter, Quantity::Length, system, 1))];
    let bay = p.flight.as_ref().and_then(|f| f.joints.iter().find(|j| j.aft == aft)).and_then(|j| j.bay);
    if let Some(holes) = bay.map(|b| (b.holes_for_limit, b.hole_diameter)) {
        let limit = units::with_unit_scaled(bowshock_sim::joint_load::BAY_LIMIT, Quantity::Pressure, system, 1);
        facts.push(match holes {
            (Some(0), _) => format!("Over-pressure under {limit}: the joint's own leak is enough"),
            (Some(n), d) => format!("Over-pressure under {limit}: {n} × {} at this size", units::with_unit(d, Quantity::Length, system)),
            (None, _) => format!("Over-pressure under {limit}: not with {VENT_MAX_COUNT} holes of this size, use bigger ones"),
        });
    }
    // The rule, the joint's leak and the bay's over-pressure limit are the checkbox row's hover; only the fix stays on the page.
    rows[0] = tip::hover(std::mem::replace(&mut rows[0], Space::new().boxed()), facts.join("\n"));
    if !report.vented {
        rows.push(suggestion(short_rule(&report, system), rule, tube, report));
    }
    rows
}

/// The rule's suggestion in a few words: `Suggested: 2 × 4.0 mm`.
fn short_rule(report: &bowshock_model::VentReport, system: UnitSystem) -> String {
    format!("Suggested: {} × {}", report.count, units::with_unit(report.suggested_diameter, Quantity::Length, system))
}

/// The suggestion line with a button that applies it to `tube`; the rule it comes from is the line's hover.
fn suggestion<'a>(line: String, rule: String, tube: PartId, report: bowshock_model::VentReport) -> Element<'a, Message> {
    let apply = button("Apply suggested", Weight::Ghost).small().tooltip("Set the holes to the rule's size for this bay").on_press(Message::Vent(
        tube,
        VentEdit::Suggested(report.count),
        false,
    ));
    let line = tip::hover(text(line).size(TEXT_LABEL).style(theme::muted).width(Fill).boxed(), rule);
    row![line, Element::from(apply)].spacing(SPACE_2).align_y(iced::Center).boxed()
}

/// The vent holes rows of body tube or coupler `id`: a checkbox, the count and diameter when there are holes, and the rule's
/// suggestion for the bay with whether the holes it has vent it. Empty for a part that cannot be vented.
pub fn vent_rows<'a>(p: &Params<'a>, id: PartId) -> Vec<Element<'a, Message>> {
    let Some(report) = p.rocket.vent_report(id) else { return Vec::new() };
    let system = p.form.ctx.units;
    let edit = move |change: VentEdit| Message::Vent(id, change, false);
    let mut rows: Vec<Element<'a, Message>> =
        vec![labeled("Vent holes", checkbox("Holes in this bay", report.stored.is_some(), move |on| edit(VentEdit::On(on))))];
    let rule = format!(
        "Rule: {} × {} for {} (¼\" per 100 in³, Knowles)",
        report.count,
        units::with_unit(report.suggested_diameter, Quantity::Length, system),
        volume_text(report.volume, system)
    );
    match report.stored {
        Some(vent) => {
            let counts: Vec<(u8, String)> = (1..=VENT_MAX_COUNT).map(|n| (n, n.to_string())).collect();
            rows.push(labeled("Hole count", choose(counts, &vent.count, move |n| edit(VentEdit::Count(n)))));
            rows.push(field(
                p,
                "Hole Ø",
                report.diameter,
                Quantity::Length,
                vent.diameter.is_none(),
                move |v, live| Message::Vent(id, VentEdit::Diameter(Some(v)), live),
                Some(edit(VentEdit::Diameter(None))),
            ));
            let (severity, words) =
                if report.vented { (Severity::Ok, "vented") } else { (Severity::Warn, "undersized: counts as sealed") };
            rows.push(labeled("Bay", Element::from(chip(severity, words))));
            if !report.vented {
                rows.push(suggestion(short_rule(&report, system), rule, id, report));
            }
        }
        None => rows.push(suggestion(short_rule(&report, system), format!("{rule}. No holes: counts as sealed."), id, report)),
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_calendar_dates_come_out_right() {
        assert_eq!(iso_date(0), "1970-01-01");
        assert_eq!(iso_date(19_723), "2024-01-01");
        assert_eq!(iso_date(19_782), "2024-02-29");
        assert_eq!(iso_date(20_453), "2025-12-31");
    }

    #[test]
    fn a_new_test_shot_fires_the_charge_in_use() {
        let setup = ChargeEdit::AddTest.apply(ChargeSetup::default(), 0.0026);
        assert_eq!(setup.tests.len(), 1);
        assert_eq!(setup.tests[0].charge, 0.0026);
        assert!(!setup.tests[0].passed);
        assert_eq!(setup.tests[0].date.len(), 10);
        let setup = ChargeEdit::DeleteTest(0).apply(setup, 0.0);
        assert!(setup.tests.is_empty());
    }
}
