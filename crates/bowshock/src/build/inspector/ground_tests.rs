//! The Ground tests window: the ground-test plan and log of every ejection charge of the rocket in one place (View > Ground tests…,
//! the Open… button under a charge in the inspector, `⇧⌘T` / `Ctrl+Shift+T`). The charges are grouped by the joint they fire: for
//! each, its role, the charge in use and the calculator's, the ladder of charges to fire (a click logs a shot at that step), and
//! the log of the shots fired (date, charge, pass or fail, a note).
//!
//! Nothing is stored here: the plan and the log are the charge parts' own [`ChargeSetup`], and every edit goes through the
//! document as one undo step ([`ejection::edit`], the call the inspector makes too), so Undo and Redo work with the window open.
//!
//! Module contract (see `ARCHITECTURE.md`): [`State`] is the window's state, [`Message`] its messages (wrapped in
//! `app::Message::GroundTests`); the app intercepts every other message while it is open and Escape closes it.

use bowshock_model::{ChargeRole, ChargeSetup, PartId, Rocket, MAX_TESTS, TEST_LADDER};
use iced::widget::{column, container, row, scrollable, text, text_input, Space};
use iced::{Background, Element, Fill, Length, Task, Theme, Widget};

use super::ejection::{self, ChargeEdit};
use crate::app::{self, Ctx};
use bowshock_ui::theme::{self, MONO, SANS_MEDIUM};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::units::{self, Quantity, UnitSystem};
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::chip::{chip, Severity};
use bowshock_ui::widgets::modal::modal;
use bowshock_ui::widgets::unit_input::unit_input;

/// Width of the window's card.
const CARD_W: f32 = 780.0;
/// Height of the card's body (the scrolling list of charges).
const BODY_H: f32 = 520.0;

/// The window's messages.
#[derive(Debug, Clone)]
pub enum Message {
    /// Open the window (the View menu, the shortcut, the inspector's Open…).
    Show,
    /// Close it (Escape, Done, a click outside).
    Close,
    /// A click inside the card.
    Nothing,
    /// A change to the plan or log of a charge; `true` while scrubbing (one merged undo step).
    Edit(PartId, ChargeEdit, bool),
}

/// The window's state: whether it is up.
#[derive(Default)]
pub struct State {
    open: bool,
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

    /// Handles a message. Edits go through `ctx.doc`.
    pub fn update(&mut self, message: Message, ctx: &mut Ctx) -> Task<app::Message> {
        match message {
            Message::Show => self.open = true,
            Message::Close => self.open = false,
            Message::Nothing => {}
            Message::Edit(id, change, live) => {
                if !ctx.doc.dragging() {
                    ejection::edit(ctx, id, change, live);
                }
            }
        }
        Task::none()
    }

    /// The window over a dimmed backdrop, `None` while closed.
    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Option<Element<'a, app::Message>> {
        if !self.open {
            return None;
        }
        let list = scrollable(column(groups(ctx)).spacing(SPACE_3).width(Fill).padding(iced::Padding { right: SPACE_3, ..iced::Padding::ZERO }))
            .width(Fill)
            .height(BODY_H)
            .style(theme::scroll);
        let done = button("Done", Weight::Primary).key("Esc").on_press(Message::Close);
        let buttons = row![
            text("Plans and logs are kept on the charges; every change can be undone.").size(TEXT_BODY).style(theme::faint),
            Space::new().width(Fill),
            Element::from(done)
        ]
        .align_y(iced::Center)
        .boxed();
        Some(modal("Ground tests", list.boxed(), buttons, CARD_W, Message::Nothing, Message::Close).map(app::Message::GroundTests).boxed())
    }
}

/// The one-line summary of a charge's log: `Ground tests: 2 · last pass 2.6 g`, or that none is logged yet.
pub fn summary(setup: &ChargeSetup, system: UnitSystem) -> String {
    let shots = setup.tests.len();
    if shots == 0 {
        return "Ground tests: none logged".to_string();
    }
    match setup.tests.iter().rev().find(|t| t.passed) {
        Some(t) => format!("Ground tests: {shots} · last pass {}", ejection::grams(t.charge, system)),
        None => format!("Ground tests: {shots} · none passed"),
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

/// The groups of the window: a head naming the joint, then a panel with one block per charge. A note when there are none.
fn groups(ctx: &Ctx) -> Vec<Element<'_, Message>> {
    let rocket = ctx.doc.rocket();
    let groups = grouped(rocket);
    if groups.is_empty() {
        let note = "No ejection charges. Open a parachute in the inspector and place one at the joint it opens.";
        return vec![text(note).size(TEXT_BODY).style(theme::muted).boxed()];
    }
    let mut out = Vec::new();
    for (joint, ids) in groups {
        let title = match joint {
            Some((fore, aft)) => format!("{} | {}", ejection::name(rocket, fore), ejection::name(rocket, aft)),
            None => "No joint".to_string(),
        };
        let mut blocks: Vec<Element<'_, Message>> = Vec::new();
        for (i, id) in ids.into_iter().enumerate() {
            if i > 0 {
                blocks.push(container(Space::new()).width(Fill).height(1).style(theme::hairline).boxed());
            }
            blocks.push(charge_block(ctx, id));
        }
        out.push(column![bowshock_ui::ui::label(title.to_uppercase()), container(column(blocks)).width(Fill).style(panel_style)].spacing(SPACE_2).boxed());
    }
    out
}

/// A panel one surface step above the card's ground, in a 1 px frame.
fn panel_style(theme: &Theme) -> container::Style {
    let t = theme::tokens(theme);
    container::Style { background: Some(Background::Color(t.bg_300)), border: theme::frame(t.line_100), ..container::Style::default() }
}

/// One charge: its name, role, the charge in use against the calculator's, the ladder and the log.
fn charge_block<'a>(ctx: &'a Ctx, id: PartId) -> Element<'a, Message> {
    let rocket = ctx.doc.rocket();
    let system = ctx.units;
    let Some(setup) = rocket.charge_setup(id) else { return Space::new().boxed() };
    let edit = move |change: ChargeEdit| Message::Edit(id, change, false);
    let mut head: Vec<Element<'a, Message>> = vec![
        text(ejection::name(rocket, id)).font(SANS_MEDIUM).size(TEXT_BODY).style(theme::ink).boxed(),
        faint(setup.role.name(), Length::Shrink),
        Space::new().width(Fill).boxed(),
    ];
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    if let Some(e) = rocket.charge(id) {
        let used = format!("{} in use · {} recommended", ejection::grams(e.charge, system), ejection::grams(e.recommended, system));
        head.push(text(used).font(MONO).size(TEXT_LABEL).style(theme::ink).boxed());
        // The ladder: the charges to fire, least first; a click logs a shot at that step.
        let mut ladder: Vec<Element<'a, Message>> = vec![faint("Ladder", Length::Shrink)];
        for (kg, share) in e.ladder().into_iter().zip(TEST_LADDER) {
            let (n, unit) = units::num_scaled(kg, Quantity::Mass, system, 1);
            let mut log = button("Log", Weight::Ghost).small().tooltip("Log a shot at this charge").on_press(edit(ChargeEdit::AddTestAt(kg)));
            if setup.tests.len() >= MAX_TESTS {
                log = log.disabled("The log is full");
            }
            let words = text(format!("{:.0} %  {n} {unit}", share * 100.0)).font(MONO).size(TEXT_LABEL).style(theme::ink);
            ladder.push(row![words.boxed(), Element::from(log)].spacing(SPACE_1).align_y(iced::Center).boxed());
        }
        body.push(row(ladder).spacing(SPACE_3).align_y(iced::Center).boxed());
    }
    if setup.tests.is_empty() {
        body.push(faint("No shots logged yet.", Length::Shrink));
    } else {
        let heads = vec![faint("DATE", 96.into()), faint("CHARGE", 108.into()), faint("RESULT", 64.into()), faint("NOTE", Fill)];
        body.push(row(heads).spacing(SPACE_2).boxed());
    }
    for (i, shot) in setup.tests.iter().enumerate() {
        let date = text_input("YYYY-MM-DD", &shot.date)
            .on_input(move |s| edit(ChargeEdit::TestDate(i, s)))
            .size(TEXT_LABEL)
            .font(MONO)
            .padding([4.0, SPACE_2])
            .style(theme::input)
            .width(96);
        let charge = unit_input("", shot.charge, Quantity::Mass, &system)
            .label_width(0.0)
            .on_scrub(move |v| Message::Edit(id, ChargeEdit::TestCharge(i, v), true))
            .on_commit(move |v| Message::Edit(id, ChargeEdit::TestCharge(i, v), false));
        let (severity, word) = if shot.passed { (Severity::Ok, "pass") } else { (Severity::Err, "fail") };
        let result = chip(severity, word).on_press(edit(ChargeEdit::TestPassed(i, !shot.passed)));
        let note = text_input("Note", &shot.note)
            .on_input(move |s| edit(ChargeEdit::TestNote(i, s)))
            .size(TEXT_LABEL)
            .padding([4.0, SPACE_2])
            .style(theme::input)
            .width(Fill);
        let delete = button("×", Weight::Ghost).small().tooltip("Delete this shot").on_press(edit(ChargeEdit::DeleteTest(i)));
        let cells: Vec<Element<'a, Message>> = vec![
            date.boxed(),
            container(Element::from(charge)).width(108).boxed(),
            container(Element::from(result)).width(64).boxed(),
            note.boxed(),
            Element::from(delete),
        ];
        body.push(row(cells).spacing(SPACE_2).align_y(iced::Center).boxed());
    }
    if setup.tests.len() < MAX_TESTS {
        let add = button("Add shot", Weight::Ghost).small().tooltip("Log a shot with today's date and the charge in use").on_press(edit(ChargeEdit::AddTest));
        body.push(row![Space::new().width(Fill).boxed(), Element::from(add)].boxed());
    }
    let head = row(head).spacing(SPACE_2).align_y(iced::Center).boxed();
    container(column![head, column(body).spacing(SPACE_2).boxed()].spacing(SPACE_1 + SPACE_2)).padding(SPACE_3).width(Fill).boxed()
}

/// A faint mono label `width` wide.
fn faint<'a>(words: impl text::IntoFragment<'a>, width: Length) -> Element<'a, Message> {
    text(words).font(MONO).size(TEXT_LABEL).style(theme::faint).width(width).boxed()
}
