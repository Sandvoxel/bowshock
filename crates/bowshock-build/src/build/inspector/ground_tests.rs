//! The Ground tests window: every ejection charge's plan and log, grouped by the joint it fires. Nothing is stored here;
//! edits go through [`ejection::edit`] as one undo step. The app intercepts other messages while it is open.

use std::fmt::Write as _;

use bowshock_model::{ChargeRole, ChargeSetup, PartId, Rocket, MAX_TESTS, TEST_LADDER};
use iced::advanced::widget::operation::{Animation, Operation, Outcome};
use iced::advanced::widget::{operate, Id};
use iced::widget::operation::scrollable::{scroll_to, AbsoluteOffset};
use iced::widget::{column, container, row, scrollable, text, text_input, Space};
use iced::{Background, Element, Fill, Length, Rectangle, Task, Theme, Widget};

use super::ejection::{self, ChargeEdit};
use super::form::text_row;
use bowshock_app_core::{Action, Ctx};
use bowshock_ui::theme::{self, MONO, SANS_MEDIUM};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::units::{self, Quantity, UnitSystem};
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::chip::{chip, Severity};
use bowshock_ui::widgets::field::labeled;
use bowshock_ui::widgets::modal::modal;
use bowshock_ui::widgets::unit_input::unit_input;

/// Width of the window's card.
const CARD_W: f32 = 820.0;
/// Maximum height of the scrolling list, after reserving room for the title and footer.
const BODY_H: f32 = 520.0;
const SCROLL_ID: &str = "ground-tests-scroll";

const COL_DATE: f32 = 96.0;
const COL_CHARGE: f32 = 108.0;
const COL_RESULT: f32 = 68.0;
const COL_ACTIONS: f32 = 82.0;

/// The window's messages.
#[derive(Debug, Clone)]
pub enum Message {
    /// Open the full log from the View menu, shortcut or recovery inspector.
    Show,
    /// Open the log at a specific ejection charge.
    Reveal(PartId),
    /// Close it (Escape, Done, a click outside).
    Close,
    /// A click inside the card.
    Nothing,
    /// A change to the plan or log of a charge; `true` while scrubbing (one merged undo step).
    Edit(PartId, ChargeEdit, bool),
    /// Copy a printable field checklist of every charge to the clipboard.
    CopySheet,
    /// Result of writing the test sheet to the clipboard.
    SheetCopied(Result<(), String>),
}

/// The window's state: whether it is up and any inline footer notice.
#[derive(Default)]
pub struct State {
    open: bool,
    notice: Option<(Severity, String)>,
}

impl State {
    /// Closed.
    pub fn new() -> State {
        State::default()
    }

    /// Whether the window is up.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Auto-closes the window if the rocket no longer has any ejection charges.
    pub fn sync(&mut self, rocket: &Rocket) {
        if self.open && rocket.charge_parts().is_empty() {
            self.open = false;
            self.notice = None;
        }
    }

    /// Handles a message. Edits go through `ctx.doc`.
    pub fn update(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        if ctx.doc.rocket().charge_parts().is_empty() {
            self.open = false;
            self.notice = None;
            return Task::none();
        }
        match message {
            Message::Reveal(id) if ctx.doc.rocket().charge_setup(id).is_none() => {}
            Message::Show | Message::Reveal(_) => {
                self.open = true;
                self.notice = None;
                if let Message::Reveal(id) = message {
                    return reveal(id);
                }
            }
            Message::Close => {
                self.open = false;
                self.notice = None;
            }
            Message::Nothing => {}
            Message::Edit(id, change, live) => {
                if !ctx.doc.dragging() {
                    ejection::edit(ctx, id, change, live);
                    self.notice = None;
                }
                self.sync(ctx.doc.rocket());
            }
            Message::CopySheet => {
                let sheet = format_test_sheet(ctx.doc.rocket(), ctx.units);
                return iced::clipboard::write(sheet).map(|res| Action::Own(Message::SheetCopied(res.map_err(|e| format!("{e:?}")))));
            }
            Message::SheetCopied(Ok(())) => {
                let msg = "Copied test sheet to clipboard.".to_string();
                ctx.notify(msg.clone());
                self.notice = Some((Severity::Ok, msg));
            }
            Message::SheetCopied(Err(why)) => {
                let msg = format!("Could not copy test sheet: {why}");
                ctx.notify(msg.clone());
                self.notice = Some((Severity::Err, msg));
            }
        }
        Task::none()
    }

    /// The window over a dimmed backdrop, `None` while closed or when the rocket has no charges.
    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Option<Element<'a, Message>> {
        if !self.open || ctx.doc.rocket().charge_parts().is_empty() {
            return None;
        }
        let list = scrollable(column(groups(ctx)).spacing(SPACE_3).width(Fill).padding(iced::Padding { right: SPACE_3, ..iced::Padding::ZERO }))
            .id(SCROLL_ID)
            .width(Fill)
            .height(Length::Fill.max(BODY_H))
            .style(theme::scroll);
        let footer_note = match &self.notice {
            Some((Severity::Ok, msg)) => text(msg).style(theme::colored(|t| t.ok)),
            Some((Severity::Err, msg)) => text(msg).style(theme::colored(|t| t.err)),
            _ => text("Plans and logs are kept on the charges; every change can be undone.").style(theme::faint),
        }
        .size(TEXT_BODY)
        .width(Fill);
        let copy = button("Copy sheet", Weight::Secondary).tooltip("Copy a printable field checklist to the clipboard").on_press(Message::CopySheet);
        let done = button("Done", Weight::Primary).key("Esc").on_press(Message::Close);
        let buttons = row![footer_note, Element::from(copy), Element::from(done)].spacing(SPACE_2).align_y(iced::Center).boxed();
        Some(modal("Ground tests", list.boxed(), buttons, CARD_W, Message::Nothing, Message::Close))
    }
}

fn charge_id(id: PartId) -> Id {
    Id::from(format!("ground-tests-charge:{id}"))
}

fn reveal(id: PartId) -> Task<Action<Message>> {
    struct Locate {
        target: Id,
        content_top: f32,
        offset: Option<f32>,
    }

    impl Operation<f32> for Locate {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<f32>)) {
            operate(self);
        }

        fn container(&mut self, id: Option<&Id>, bounds: Rectangle, _viewport: &Rectangle) {
            if id.is_some_and(|id| *id == Id::new(SCROLL_ID)) {
                self.content_top = bounds.y;
            } else if id == Some(&self.target) {
                self.offset = Some((bounds.y - self.content_top - SPACE_2).max(0.0));
            }
        }

        fn finish(&self) -> Outcome<f32> {
            self.offset.map_or(Outcome::None, Outcome::Some)
        }
    }

    operate(Locate { target: charge_id(id), content_top: 0.0, offset: None })
        .then(|y| scroll_to(SCROLL_ID, AbsoluteOffset { x: None, y: Some(y) }, Animation::Instant))
}

pub(super) fn tested(setup: &ChargeSetup) -> bool {
    setup.tests.iter().any(|t| t.passed)
}

pub(super) fn status(tested: bool) -> (Severity, &'static str) {
    if tested {
        (Severity::Ok, "Tested")
    } else {
        (Severity::Warn, "Untested")
    }
}

/// How many of the charges have at least one passing shot, not how many shots passed.
pub(super) fn coverage(rocket: &Rocket, ids: &[PartId]) -> (bool, String) {
    let count = ids.iter().filter(|&&id| rocket.charge_setup(id).is_some_and(tested)).count();
    let total = ids.len();
    (count == total, format!("{count}/{total} tested"))
}

/// Quick summary rows and open button for an ejection charge part's dedicated inspector section.
pub(super) fn part_rows<'a>(id: PartId, setup: &ChargeSetup, system: UnitSystem) -> Vec<Element<'a, super::Message>> {
    let passed = setup.tests.iter().filter(|t| t.passed).count();
    let (sev, label) = status(passed > 0);
    let mut rows: Vec<Element<'a, super::Message>> = vec![labeled("Status", chip(sev, label).into())];
    if setup.tests.is_empty() {
        rows.push(text("No shots logged yet.").size(TEXT_LABEL).style(theme::muted).boxed());
    } else {
        rows.push(text_row("Logged", format!("{} ({passed} passed)", setup.tests.len())));
        if let Some(last) = setup.tests.iter().rev().find(|t| t.passed) {
            let mass = ejection::grams(last.charge, system);
            let detail = if last.date.is_empty() { mass } else { format!("{mass} \u{00B7} {}", last.date) };
            rows.push(text_row("Last pass", detail));
        }
    }
    let open =
        button("Show this charge", Weight::Secondary).small().tooltip("Open Ground tests at this charge").on_press(super::Message::RevealGroundTests(id));
    rows.push(bowshock_ui::widgets::target::mark(Element::from(open), iced::widget::Id::new("ground-test-reveal")));
    rows
}

/// Formats a printable Markdown field checklist of every charge grouped by joint.
pub fn format_test_sheet(rocket: &Rocket, system: UnitSystem) -> String {
    let name = if rocket.name.is_empty() { "Untitled rocket" } else { rocket.name.as_str() };
    let mut out = format!("# Ground Test Sheet \u{2014} {name}\n");
    for (joint, ids) in grouped(rocket) {
        let title = joint_title(rocket, joint);
        let _ = write!(out, "\n## {title}\n");
        for id in ids {
            let Some(setup) = rocket.charge_setup(id) else { continue };
            let _ = write!(out, "\n### {} ({})\n", ejection::name(rocket, id), setup.role.name());
            if let Some(e) = rocket.charge(id) {
                let _ = write!(out, "- In use: {} | Recommended: {}", ejection::grams(e.charge, system), ejection::grams(e.recommended, system));
                if e.pins > 0 {
                    let _ = write!(out, " | Shear pins: {} \u{00D7} {}", e.pins, e.pin.name());
                }
                out.push('\n');
                let steps: Vec<String> = e
                    .ladder()
                    .into_iter()
                    .zip(TEST_LADDER)
                    .map(|(kg, share)| format!("{:.0}% \u{00B7} {}", share * 100.0, ejection::grams(kg, system)))
                    .collect();
                let _ = writeln!(out, "- Ladder: {}", steps.join(", "));
            }
            out.push_str("\n| Date | Charge | Result | Note |\n| --- | --- | --- | --- |\n");
            for shot in &setup.tests {
                let res = if shot.passed { "Pass" } else { "Fail" };
                let note = shot.note.replace('|', "/");
                let _ = writeln!(out, "| {} | {} | {res} | {note} |", shot.date, ejection::grams(shot.charge, system));
            }
            let blanks = 3usize.saturating_sub(setup.tests.len()).max(1);
            for _ in 0..blanks {
                out.push_str("| YYYY-MM-DD |  | [ ] Pass / [ ] Fail |  |\n");
            }
        }
    }
    out
}

fn joint_title(rocket: &Rocket, joint: Option<(PartId, PartId)>) -> String {
    match joint {
        Some((fore, aft)) => format!("{} | {}", ejection::name(rocket, fore), ejection::name(rocket, aft)),
        None => "No joint".to_string(),
    }
}

/// The charges of `rocket` grouped by the joint they fire, in the order the joints first appear; a joint's primary charge comes
/// before its backups. A charge in no tube (so firing no joint) is grouped under `None`.
fn grouped(rocket: &Rocket) -> Vec<(Option<(PartId, PartId)>, Vec<PartId>)> {
    let mut groups: Vec<(Option<(PartId, PartId)>, Vec<PartId>)> = Vec::new();
    for id in rocket.charge_parts() {
        let joint = rocket.charge(id).map(|e| e.joint.between);
        match groups.iter_mut().find(|(j, _)| *j == joint) {
            Some((_, ids)) => ids.push(id),
            None => groups.push((joint, vec![id])),
        }
    }
    for (_, ids) in &mut groups {
        ids.sort_by_key(|id| rocket.charge_setup(*id).is_some_and(|s| s.role == ChargeRole::Backup));
    }
    groups
}

/// The joint cards of the window: header with status chip, then one block per charge.
fn groups(ctx: &Ctx) -> Vec<Element<'_, Message>> {
    let rocket = ctx.doc.rocket();
    let groups = grouped(rocket);
    let mut out = Vec::new();
    for (joint, ids) in groups {
        let title = joint_title(rocket, joint);
        let (complete, label) = coverage(rocket, &ids);
        let sev = status(complete).0;
        let header = container(
            row![bowshock_ui::ui::label(title.to_uppercase()), Space::new().width(Fill), Element::from(chip(sev, label))]
                .spacing(SPACE_2)
                .align_y(iced::Center),
        )
        .padding([SPACE_2, SPACE_3])
        .width(Fill)
        .boxed();
        let mut blocks: Vec<Element<'_, Message>> = vec![header];
        for id in ids {
            blocks.push(container(Space::new()).width(Fill).height(1).style(theme::hairline).boxed());
            blocks.push(charge_block(ctx, id));
        }
        out.push(container(column(blocks)).width(Fill).style(panel_style).boxed());
    }
    out
}

/// A panel one surface step above the card's ground, in a 1 px frame.
fn panel_style(theme: &Theme) -> container::Style {
    let t = theme::tokens(theme);
    container::Style { background: Some(Background::Color(t.bg_300)), border: theme::frame(t.line_100), ..container::Style::default() }
}

/// One charge: its name, role, the charge in use against the calculator's, the ladder pills and the aligned log table.
fn charge_block<'a>(ctx: &'a Ctx, id: PartId) -> Element<'a, Message> {
    let rocket = ctx.doc.rocket();
    let system = ctx.units;
    let Some(setup) = rocket.charge_setup(id) else { return Space::new().boxed() };
    let edit = move |change: ChargeEdit| Message::Edit(id, change, false);
    let (severity, label) = status(tested(setup));
    let head: Vec<Element<'a, Message>> = vec![
        text(ejection::name(rocket, id)).font(SANS_MEDIUM).size(TEXT_BODY).style(theme::ink).boxed(),
        faint(setup.role.name(), Length::Shrink),
        Space::new().width(Fill).boxed(),
        chip(severity, label).into(),
    ];
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    if let Some(e) = rocket.charge(id) {
        let used = format!("{} in use \u{00B7} {} recommended", ejection::grams(e.charge, system), ejection::grams(e.recommended, system));
        body.push(text(used).font(MONO).size(TEXT_LABEL).style(theme::ink).boxed());
        let mut ladder: Vec<Element<'a, Message>> = vec![faint("Ladder", Length::Shrink)];
        for (kg, share) in e.ladder().into_iter().zip(TEST_LADDER) {
            let (n, unit) = units::num_scaled(kg, Quantity::Mass, system, 1);
            let label = format!("{:.0}% \u{00B7} {n} {unit}", share * 100.0);
            let mut pill = button(label, Weight::Secondary).small().tooltip("Log a shot at this charge").on_press(edit(ChargeEdit::AddTestAt(kg)));
            if setup.tests.len() >= MAX_TESTS {
                pill = pill.disabled("The log is full");
            }
            ladder.push(pill.into());
        }
        body.push(row(ladder).spacing(SPACE_2).align_y(iced::Center).boxed());
    }
    if setup.tests.is_empty() {
        body.push(faint("No shots logged yet.", Length::Shrink));
    } else {
        let heads = vec![
            faint("DATE", COL_DATE.into()),
            faint("CHARGE", COL_CHARGE.into()),
            faint("RESULT", COL_RESULT.into()),
            faint("NOTE", Fill),
            container(Space::new()).width(COL_ACTIONS).boxed(),
        ];
        body.push(row(heads).spacing(SPACE_2).align_y(iced::Center).boxed());
    }
    for (i, shot) in setup.tests.iter().enumerate() {
        let date = text_input("YYYY-MM-DD", &shot.date)
            .on_input(move |s| edit(ChargeEdit::TestDate(i, s)))
            .size(TEXT_LABEL)
            .font(MONO)
            .padding([4.0, SPACE_2])
            .style(theme::input)
            .width(COL_DATE);
        let charge = unit_input("", shot.charge, Quantity::Mass, &system)
            .label_width(0.0)
            .on_scrub(move |v| Message::Edit(id, ChargeEdit::TestCharge(i, v), true))
            .on_commit(move |v| Message::Edit(id, ChargeEdit::TestCharge(i, v), false));
        let (severity, word) = if shot.passed { (Severity::Ok, "Pass") } else { (Severity::Err, "Fail") };
        let result = chip(severity, word).on_press(edit(ChargeEdit::TestPassed(i, !shot.passed)));
        let note = text_input("Note", &shot.note)
            .on_input(move |s| edit(ChargeEdit::TestNote(i, s)))
            .size(TEXT_LABEL)
            .padding([4.0, SPACE_2])
            .style(theme::input)
            .width(Fill);
        let mut action_cells: Vec<Element<'a, Message>> = vec![Space::new().width(Fill).boxed()];
        if shot.passed {
            let in_use = setup.charge.is_some_and(|c| (c - shot.charge).abs() < 1e-9);
            let mut use_btn = button("Use", Weight::Ghost).small().tooltip("Use this passing charge on the rocket");
            use_btn = if in_use { use_btn.disabled("Already in use") } else { use_btn.on_press(edit(ChargeEdit::Charge(Some(shot.charge)))) };
            action_cells.push(use_btn.into());
        }
        let delete = button("\u{00D7}", Weight::Ghost).small().tooltip("Delete this shot").on_press(edit(ChargeEdit::DeleteTest(i)));
        action_cells.push(delete.into());
        let actions = container(row(action_cells).spacing(SPACE_1).align_y(iced::Center)).width(COL_ACTIONS).boxed();
        let cells: Vec<Element<'a, Message>> = vec![
            date.boxed(),
            container(Element::from(charge)).width(COL_CHARGE).boxed(),
            container(Element::from(result)).width(COL_RESULT).boxed(),
            note.boxed(),
            actions,
        ];
        body.push(row(cells).spacing(SPACE_2).align_y(iced::Center).boxed());
    }
    if setup.tests.len() < MAX_TESTS {
        let add = button("Add shot", Weight::Ghost).small().tooltip("Log a shot with today's date and the charge in use").on_press(edit(ChargeEdit::AddTest));
        body.push(row![Space::new().width(Fill).boxed(), Element::from(add)].boxed());
    }
    let head = row(head).spacing(SPACE_2).align_y(iced::Center).boxed();
    let head = container(head).id(charge_id(id)).width(Fill);
    container(column![head, column(body).spacing(SPACE_2).boxed()].spacing(SPACE_1 + SPACE_2)).padding(SPACE_3).width(Fill).boxed()
}

/// A faint mono label `width` wide.
fn faint<'a>(words: impl text::IntoFragment<'a>, width: Length) -> Element<'a, Message> {
    text(words).font(MONO).size(TEXT_LABEL).style(theme::faint).width(width).boxed()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_model::{InternalKind, NoseShape, PartKind, TestShot};

    fn ctx_with_charge() -> (Ctx, PartId) {
        let mut ctx = Ctx::default();
        let id = ctx.doc.edit("Setup rocket", |r| {
            r.name = "Test Bird".to_string();
            r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
            let tube = r.insert(1, PartKind::BodyTube { length: 0.6, diameter: 0.0762 }).unwrap();
            r.attach_internal(tube, 0.0, InternalKind::EjectionCharge { setup: ChargeSetup::default() }).unwrap()
        });
        (ctx, id)
    }

    #[test]
    fn show_is_ignored_without_charges_and_closes_if_charges_empty() {
        let mut ctx = Ctx::default();
        let mut state = State::new();
        let _ = state.update(Message::Show, &mut ctx);
        assert!(!state.is_open());
        assert!(state.view(&ctx).is_none());

        let (mut ctx, id) = ctx_with_charge();
        let _ = state.update(Message::Show, &mut ctx);
        assert!(state.is_open());
        assert!(state.view(&ctx).is_some());

        ctx.doc.edit("Remove charge", |r| r.remove_internal(id));
        assert!(ctx.doc.rocket().charge_parts().is_empty());
        let _ = state.update(Message::Nothing, &mut ctx);
        assert!(!state.is_open());
    }

    #[test]
    fn use_applies_passing_shot_charge_as_one_undo_step() {
        let (mut ctx, id) = ctx_with_charge();
        let mut state = State::new();
        let _ = state.update(Message::Show, &mut ctx);
        let shot_kg = 0.0024;
        let _ = state.update(Message::Edit(id, ChargeEdit::AddTestAt(shot_kg), false), &mut ctx);
        let _ = state.update(Message::Edit(id, ChargeEdit::TestPassed(0, true), false), &mut ctx);
        assert_eq!(ctx.doc.rocket().charge_setup(id).unwrap().charge, None);

        let _ = state.update(Message::Edit(id, ChargeEdit::Charge(Some(shot_kg)), false), &mut ctx);
        assert_eq!(ctx.doc.undo_label(), Some("Edit ejection charge"));
        assert_eq!(ctx.doc.rocket().charge_setup(id).unwrap().charge, Some(shot_kg));

        ctx.doc.undo();
        assert_eq!(ctx.doc.rocket().charge_setup(id).unwrap().charge, None);
        assert_eq!(ctx.doc.rocket().charge_setup(id).unwrap().tests.len(), 1);
    }

    #[test]
    fn format_test_sheet_renders_joint_ladder_and_logged_shots() {
        let (mut ctx, id) = ctx_with_charge();
        ctx.doc.edit("Log shot", |r| {
            let mut setup = r.charge_setup(id).unwrap().clone();
            setup.tests.push(TestShot { date: "2026-12-10".into(), charge: 0.0021, passed: true, note: "Clean separation".into() });
            r.set_charge_setup(id, setup)
        });
        let sheet = format_test_sheet(ctx.doc.rocket(), UnitSystem::MM_G_S);
        assert!(sheet.contains("# Ground Test Sheet \u{2014} Test Bird"), "{sheet}");
        assert!(sheet.contains("## Nose cone | Body tube"), "{sheet}");
        assert!(sheet.contains("### Ejection charge (Primary)"), "{sheet}");
        assert!(sheet.contains("Ladder:") && sheet.contains("70%") && sheet.contains("100%") && sheet.contains("115%"), "{sheet}");
        assert!(sheet.contains("| 2026-12-10 | 2.1 g | Pass | Clean separation |"), "{sheet}");
        assert!(sheet.contains("[ ] Pass / [ ] Fail"), "{sheet}");
    }
}
