//! The motor chooser (design/components/ConfigPicker): the large centred modal that builds a new configuration, or edits one in
//! place. Three regions under a header that names the mount and, for a staged rocket, one tab per stage (each shows the motor it
//! holds): the **filters** at the left (search, impulse classes as one A to O range, fits the mount or any size, maker, type,
//! adjustable delay, discontinued), the **results** in the middle and the **detail** of the highlighted motor at the right.
//!
//! * **Results.** One sortable table: a click on a header sorts by it and a second click reverses it. Each row shows the motor
//!   (designation, maker and what is special about it), its class and impulse, thrust, burn and delays, and how *this rocket*
//!   flies with it: apogee, rail-exit speed and the static margin off the rail ([`quick`]: flown in the background at summary
//!   fidelity, visible rows first, never while typing waits). A rail exit under [`MIN_RAIL_EXIT`](crate::simulate::flight::MIN_RAIL_EXIT)
//!   or a margin outside the document's bands gets a chip. Motors that do not fit the mount are dimmed with the reason (Any size
//!   lists them); discontinued motors are hidden unless asked for and carry a muted tag. With nothing typed, the motors used
//!   before come first.
//! * **Online.** There is no separate source: when a text finds few motors here the table offers *Search ThrustCurve.org*, which
//!   adds that site's results below the local ones. Picking one downloads its curve (on a worker thread), caches it in the user
//!   motors directory and selects it like any other. Offline, the row says so and everything local keeps working.
//! * **Detail.** The thrust curve ([`PlotView`](bowshock_ui::widgets::plot::PlotView)), what the rocket does with the motor, the delay
//!   it goes in with (read-only: the Inspector edits delays) and the specs. Up to [`MAX_PINS`] rows can be pinned (`P`): their curves overlay and their numbers read side by
//!   side.
//! * **Keys.** Typing focuses the search; `↑` `↓` (and `PgUp` `PgDn`, `Home`, `End`) move the highlighted motor, `Enter` uses it,
//!   `P` pins it, `Esc` cancels. A double click uses a row.
//!
//! The highlighted motor *is* the stage's pick: the footer's **Use motor** (a new configuration) or **Apply** (edit mode) writes it.
//!
//! Edit mode ([`Picker::edit`]) opens on an existing configuration: the table changes that
//! configuration's slots in place (its id, name, staging, recovery timing, ballast and every slot left alone stay), and the name
//! field renames it. *Save as copy* applies the same changes to a duplicate instead, to make a variant.

pub(crate) mod detail;
mod filters;
pub(crate) mod quick;
mod table;
#[cfg(test)]
mod tests;
mod view;

use std::collections::{BTreeMap, HashSet};
use std::time::Duration;

use bowshock_model::StabilityBands;
use bowshock_model::{ConfigId, MotorMount, MotorRef, PartId};
use bowshock_motors::search::{self as motor_search, Filter, Kind, Order, Query, Sort};
use bowshock_motors::thrustcurve::{Client, RemoteMotor, TcError};
use bowshock_motors::Motor;
use bowshock_sim::from_model;
use iced::{keyboard, Task, Theme};

use super::Message as ChromeMessage;
use crate::app::physics::MotorOrigin;
use crate::app::{self, Action, Ctx};
use crate::simulate::flight::{launch_of, Spec};
use bowshock_ui::tokens::Tokens;
use bowshock_ui::units::{Quantity, UnitSystem};
use bowshock_ui::widgets::plot::{Axis, Panel, PlotGroup, PlotMessage, PlotState, Series, SeriesColor};

/// Tolerance for a motor wider or longer than its mount (the bridge's own).
/// Labels of the stage tabs (a rocket with more stages than this does not exist in practice).
const STAGE_LABELS: [&str; 6] = ["Stage 1", "Stage 2", "Stage 3", "Stage 4", "Stage 5", "Stage 6"];
/// Height of a table row, hairline included, px.
pub(crate) const ROW_H: f32 = 40.0;
/// Height of a table group heading (`RECENT`, `THRUSTCURVE.ORG`), px.
const HEAD_H: f32 = 24.0;
/// Most rows the table lays out; the rest are counted in a last row that asks to narrow the list.
pub(crate) const MAX_ROWS: usize = 200;
/// A text that finds fewer motors than this offers the online search.
pub(crate) const FEW_LOCAL: usize = 6;
/// Most rows that can be pinned to compare.
pub const MAX_PINS: usize = 3;
/// Most motors remembered as recently used.
const MAX_RECENT: usize = 8;
/// Motors flown by one worker thread.
pub(crate) const QUICK_BATCH: usize = 4;
/// Rows flown beyond the ones on screen, so a short scroll finds numbers already there.
const QUICK_AHEAD: usize = 4;
/// Most flights waiting at once: scrolling quickly through the catalogue must not queue the whole of it.
pub(crate) const QUICK_PENDING: usize = 24;
/// The longest a live search or download may take before it is reported as unreachable.
const NETWORK_TIMEOUT: Duration = Duration::from_secs(12);
/// Id of the search field (for scripts: `click #motor-search`).
pub const SEARCH_ID: &str = "motor-search";
/// Id of the results table's scrollable.
const TABLE_ID: &str = "motor-table";

/// The ThrustCurve.org client of the chooser. `api_base` (`BOWSHOCK_THRUSTCURVE_API`) replaces the API root (a mirror, or an
/// unreachable address to see the offline state).
fn client(api_base: Option<&str>) -> Client {
    let client = Client::with_timeout(NETWORK_TIMEOUT);
    match api_base {
        Some(base) => client.with_base(base),
        None => client,
    }
}

/// What outlives one opening of the chooser: the motors used lately and the quick flights already done.
#[derive(Debug, Default)]
pub struct Session {
    /// Ids of the motors used, most recent first.
    recent: Vec<String>,
    /// The quick-flight answers.
    cache: quick::Cache,
}

/// The chooser's messages.
#[derive(Debug, Clone)]
pub enum Message {
    /// The search text changed.
    Search(String),
    /// Enter in the search field, or on the list: use the highlighted motor.
    Confirm,
    /// A class letter of the range selector was clicked.
    Class(char),
    /// The table lists motors of every size (`true`), or only those that fit the mount.
    AnySize(bool),
    /// The maker filter (`None`: every maker).
    Maker(Option<String>),
    /// The motor type filter.
    Kind(Kind),
    /// The adjustable-delay filter.
    Adjustable(bool),
    /// Whether discontinued motors are listed.
    Discontinued(bool),
    /// Every filter back to its default.
    ClearFilters,
    /// A column header was clicked: sort by it, or reverse it.
    SortBy(Sort),
    /// A stage tab (model stage index, from 1).
    Tab(usize),
    /// A motor row was picked (index into the motor database).
    Select(usize),
    /// Pin the motor to compare, or unpin it.
    Pin(usize),
    /// Edit mode: the ballast mass of the configuration being edited, kg (zero removes it).
    BallastMass(f64),
    /// Edit mode: the station of that ballast from the nose tip, m.
    BallastStation(f64),
    /// The name field: the configuration's name (empty: named after its motors).
    Name(String),
    /// Add the configuration.
    Add,
    /// Edit mode: apply the picks and the name to the configuration.
    Apply,
    /// Edit mode: apply the picks and the name to a copy of the configuration, which becomes current.
    SaveCopy,
    /// Close without changing anything.
    Cancel,
    /// "Load .eng / .rse…": pick motor files of one's own.
    LoadFiles,
    /// A key press while the chooser is up: the key, the modifiers, and whether a widget (the search field) took it.
    Key(keyboard::Key, keyboard::Modifiers, bool),
    /// The table scrolled: its offset and the height of what shows.
    Scrolled(f32, f32),
    /// *Search ThrustCurve.org*: look the text up online.
    SearchOnline,
    /// The answer to the live search of `generation`.
    Results(u64, Result<Vec<RemoteMotor>, TcError>),
    /// A live search result was picked (index into the results).
    Pick(usize),
    /// The download of ThrustCurve motorId `.0` finished.
    Downloaded(String, Result<Box<Motor>, TcError>),
    /// Quick flights finished.
    Quick(Vec<(quick::Key, Option<quick::Quick>)>),
    /// The thrust curve plot (hover, zoom).
    Plot(PlotMessage),
    /// A press on the card or its backdrop: taken, so it reaches nothing below.
    Swallow,
}

/// What the chrome should do after a chooser message.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// Keep the chooser open.
    Stay,
    /// Close it.
    Close,
}

/// Work the chooser asks of the app, collected by [`Picker::take_effects`] after each message.
#[derive(Debug)]
pub enum Effect {
    /// Open the file dialog for the user's own `.eng` / `.rse` files.
    LoadFiles,
    /// Put the keyboard in the search field.
    FocusSearch,
    /// Scroll the table to this offset, px.
    ScrollTo(f32),
    /// Run live search `generation` for the text ([`search`]).
    Search(u64, String),
    /// Download this motor's curve ([`download`]).
    Download(Box<RemoteMotor>),
    /// Fly these motors ([`quick_task`]).
    Quick(Box<quick::Batch>),
}

/// A motor chosen for a mount, with its ejection delay.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Choice {
    pub(crate) motor: usize,
    /// Seconds after burnout; infinite for a plugged motor.
    pub(crate) delay: f64,
}

/// The configuration an edit-mode chooser changes.
#[derive(Debug, Clone)]
struct Editing {
    config: ConfigId,
    /// The configuration's own name when the chooser opened.
    original: String,
}

/// One slot of the edited configuration that the picks change.
#[derive(Debug, Clone, PartialEq)]
struct SlotChange {
    mount: PartId,
    /// Another motor (and the delay it is supplied with); `None` when only the delay changes.
    swap: Option<(MotorRef, Option<f64>)>,
    delay: f64,
}

/// The state of the live search.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Remote {
    /// Not asked.
    Idle,
    /// A search is running.
    Searching,
    /// What ThrustCurve.org answered.
    Results(Vec<RemoteMotor>),
    /// Why the search failed, as shown.
    Failed(String),
}

/// The motor chooser's state.
#[derive(Debug)]
pub struct Picker {
    /// The stage whose mount the table is for (model stage index, from 1).
    pub(crate) stage: usize,
    pub(crate) search: String,
    /// What the table is narrowed to (impulse classes, maker, type, adjustable delay, discontinued).
    pub(crate) filter: Filter,
    /// The classes of `filter` were set by opening the chooser around the current motor, not by the user: typing a search drops them.
    classes_auto: bool,
    pub(crate) order: Order,
    /// The user clicked a header: the order is theirs, so the recent motors no longer lead.
    order_chosen: bool,
    /// Every size is listed, those that do not fit faint with the reason; otherwise only motors that fit the mount.
    any_size: bool,
    /// The motor and delay picked for each mount.
    pub(crate) choices: BTreeMap<PartId, Choice>,
    /// Why each motor of the database (by index) does not fit the stage's mount, if it does not.
    pub(crate) problems: Vec<Option<&'static str>>,
    /// The motors the table lists, in order: the recent ones first when `n_recent` says so.
    pub(crate) listed: Vec<usize>,
    pub(crate) n_recent: usize,
    /// How many discontinued motors the filter holds back.
    pub(crate) hidden: usize,
    /// How many motors of other sizes the text and filters would list, when nothing that fits does.
    pub(crate) elsewhere: usize,
    /// Classes (A to O) with a motor the other filters let through.
    pub(crate) present: [bool; 15],
    /// The makers of the listable motors, alphabetical.
    makers: Vec<String>,
    /// Motors pinned to compare (indices into the database).
    pub(crate) pinned: Vec<usize>,
    /// Ids of the motors used lately, most recent first.
    pub(crate) recent: Vec<String>,
    /// The text the live search was asked for, its generation (bumped per search, so only the latest answer counts) and state.
    pub(crate) remote_query: String,
    generation: u64,
    pub(crate) remote: Remote,
    /// The motorId being downloaded.
    downloading: Option<String>,
    /// Why the last download failed.
    pub(crate) download_error: Option<String>,
    /// The configuration being edited; `None` when the chooser adds one.
    editing: Option<Editing>,
    /// The name typed for the configuration.
    pub(crate) name: String,
    /// The quick flights.
    pub(crate) quick: quick::Cache,
    /// The table's scroll offset and the height of its window, px.
    scroll: (f32, f32),
    /// The thrust curve plot of the highlighted and pinned motors.
    pub(crate) curve: (PlotGroup, PlotState),
    /// Work for the app, taken by [`take_effects`](Self::take_effects).
    effects: Vec<Effect>,
}

/// Why a live request failed, in the words the table shows.
fn failure(e: &TcError) -> String {
    match e {
        TcError::Unreachable(_) => "ThrustCurve unreachable".to_string(),
        other => other.to_string(),
    }
}

/// The filter a chooser opens with: everything, except motors out of production.
pub(crate) fn default_filter() -> Filter {
    Filter { hide_discontinued: true, ..Filter::default() }
}

/// Where a row sorts by fit: motors that fit first, then the ones a longer mount would take, then the ones a wider mount would.
fn tier(problem: Option<&'static str>) -> u32 {
    match problem {
        None => 0,
        Some("Too long for mount") => 1,
        Some(_) => 2,
    }
}

impl Picker {
    /// Opens the chooser on stage 1 to add a configuration, starting from the active configuration's motors; `Err` says why it
    /// cannot open.
    pub fn open(ctx: &Ctx) -> Result<Picker, &'static str> {
        Self::start(ctx, ctx.doc.rocket().active_config_id(), None)
    }

    /// Opens the chooser on configuration `id` to edit it in place: the configuration becomes the active one (the numbers in the
    /// table are for it) and the picks start as its motors, delays and plugs. `Err` says why it cannot open.
    pub fn edit(ctx: &mut Ctx, id: ConfigId) -> Result<Picker, &'static str> {
        let rocket = ctx.doc.rocket();
        let Some(config) = rocket.configuration(id) else {
            return Err("That configuration no longer exists");
        };
        let name = config.name.clone();
        if rocket.motor_mounts().is_empty() {
            return Err("Add a motor mount to the rocket first");
        }
        ctx.doc.edit("Switch configuration", |r| r.select_configuration(id));
        let mut picker = Self::start(ctx, id, Some(Editing { config: id, original: name.clone() }))?;
        picker.name = name;
        Ok(picker)
    }

    /// The chooser on stage 1 with the picks of configuration `config`; an adding chooser takes a usable delay for a slot that has
    /// none, an editing one keeps exactly what the slot has.
    fn start(ctx: &Ctx, config: ConfigId, editing: Option<Editing>) -> Result<Picker, &'static str> {
        let rocket = ctx.doc.rocket();
        let mounts = rocket.motor_mounts();
        if mounts.is_empty() {
            return Err("Add a motor mount to the rocket first");
        }
        let motors = ctx.physics.motors();
        let mut choices = BTreeMap::new();
        for slot in rocket.configuration(config).map_or(&[][..], |c| c.motors.as_slice()) {
            let Some(reference) = &slot.motor else { continue };
            if let Some(motor) = from_model::find_motor_index(motors, reference) {
                let keep = editing.is_some() || (slot.delay.is_finite() && slot.delay > 0.0);
                let delay = if keep { slot.delay } else { motors.motors[motor].delays.first().copied().unwrap_or(f64::INFINITY) };
                choices.insert(slot.mount, Choice { motor, delay });
            }
        }
        let first = ctx.physics.stages().first().map_or(1, |s| s.index);
        let mut picker = Picker {
            stage: first,
            search: String::new(),
            filter: default_filter(),
            classes_auto: false,
            order: Order::default(),
            order_chosen: false,
            any_size: false,
            choices,
            problems: Vec::new(),
            listed: Vec::new(),
            n_recent: 0,
            hidden: 0,
            elsewhere: 0,
            present: [false; 15],
            makers: Vec::new(),
            pinned: Vec::new(),
            recent: Vec::new(),
            remote_query: String::new(),
            generation: 0,
            remote: Remote::Idle,
            downloading: None,
            download_error: None,
            editing,
            name: String::new(),
            quick: quick::Cache::default(),
            scroll: (0.0, 480.0),
            curve: (PlotGroup::new(Axis::time()), PlotState::new((0.0, 1.0))),
            effects: vec![Effect::FocusSearch],
        };
        picker.rebuild(ctx);
        picker.narrow_to_current(ctx);
        picker.relist(ctx);
        picker.rebuild_curve(ctx);
        picker.reveal_chosen(ctx);
        picker.plan(ctx);
        Ok(picker)
    }

    /// Takes over what the last opening left (the recent motors and the quick flights already done).
    pub fn resume(&mut self, ctx: &Ctx, session: Session) {
        self.recent = session.recent;
        self.quick = session.cache;
        self.relist(ctx);
        self.reveal_chosen(ctx);
        self.plan(ctx);
    }

    /// What outlives the chooser: handed back to the next opening through [`resume`](Self::resume).
    pub fn into_session(mut self) -> Session {
        self.quick.abandon();
        Session { recent: self.recent, cache: self.quick }
    }

    /// Takes the work the chooser asked of the app since the last call.
    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    /// Narrows the table to the class of the motor now in the mount and its neighbours (a new configuration is usually a step
    /// up or down), so the list opens short and around the current choice. With no motor in the mount it shows all.
    fn narrow_to_current(&mut self, ctx: &Ctx) {
        let motors = &ctx.physics.motors().motors;
        let Some(choice) = self.chosen(ctx) else {
            return;
        };
        let class = motor_search::class_of(&motors[choice.motor]);
        let near = [(class as u8).saturating_sub(1) as char, class, (class as u8 + 1) as char];
        self.filter.classes = near.into_iter().filter(|c| ('A'..='O').contains(c) && self.present_class(ctx, *c)).collect();
        self.classes_auto = !self.filter.classes.is_empty();
    }

    /// Whether the table has a motor of class `c` for the stage (before any filter narrows it).
    fn present_class(&self, ctx: &Ctx, c: char) -> bool {
        let motors = &ctx.physics.motors().motors;
        self.problems.iter().enumerate().any(|(i, p)| (self.any_size || p.is_none()) && motor_search::class_of(&motors[i]) == c)
    }

    /// The motor mount the table is for: the first of the stage (a cluster flies its first motor).
    pub(crate) fn mount(&self, ctx: &Ctx) -> Option<MotorMount> {
        ctx.physics.mounts_of_stage(ctx.doc.rocket(), self.stage).into_iter().next()
    }

    /// The pick for the stage's mount.
    fn chosen(&self, ctx: &Ctx) -> Option<Choice> {
        self.mount(ctx).and_then(|m| self.choices.get(&m.id)).copied()
    }

    /// The picked motor of the stage (index into the database).
    pub(crate) fn chosen_motor(&self, ctx: &Ctx) -> Option<usize> {
        self.chosen(ctx).map(|c| c.motor)
    }

    /// Rebuilds the table after the motor database grew, and shows every class so the new motors are visible.
    pub fn refresh(&mut self, ctx: &Ctx) {
        self.filter = default_filter();
        self.classes_auto = false;
        self.rebuild(ctx);
        self.relist(ctx);
        self.plan(ctx);
    }

    /// Whether anything is running in the background (the app keeps frames coming for the spinners): a live search or
    /// download, or quick flights.
    pub fn busy(&self) -> bool {
        self.remote == Remote::Searching || self.downloading.is_some() || self.quick.busy()
    }

    /// Why motor of size `diameter` × `length` does not fit `mount`, if it does not.
    fn problem(mount: &MotorMount, diameter: f64, length: f64, tolerance: f64) -> Option<&'static str> {
        if diameter > mount.inner_diameter + tolerance {
            Some("Too wide for mount")
        } else if length > mount.length + mount.overhang + tolerance {
            Some("Too long for mount")
        } else {
            None
        }
    }

    /// Recomputes which motors fit the stage's mount, and the makers that can be listed.
    fn rebuild(&mut self, ctx: &Ctx) {
        let motors = &ctx.physics.motors().motors;
        self.problems = match self.mount(ctx) {
            Some(mount) => motors.iter().map(|m| Self::problem(&mount, m.diameter, m.length, ctx.checks.fit_tolerance())).collect(),
            None => Vec::new(),
        };
        let listable = (0..motors.len()).filter(|&i| self.problems.get(i).is_some_and(|p| self.any_size || p.is_none()));
        self.makers = motor_search::makers(motors, listable);
    }

    /// The motors that pass the size choice, as candidates for a search.
    fn candidates(&self) -> impl Iterator<Item = usize> + '_ {
        self.problems.iter().enumerate().filter(|(_, p)| self.any_size || p.is_none()).map(|(i, _)| i)
    }

    /// Recomputes the listed motors for the text, filters, size and order.
    fn relist(&mut self, ctx: &Ctx) {
        let motors = &ctx.physics.motors().motors;
        let query = Query::parse(&self.search);
        let group = |m: usize| tier(self.problems[m]);
        let mut found = motor_search::search(motors, self.candidates(), &query, &self.filter, self.order, group);
        // How many discontinued motors the filter holds back, and which classes the other filters leave motors in.
        self.hidden = if self.filter.hide_discontinued {
            let all = Filter { hide_discontinued: false, ..self.filter.clone() };
            motor_search::search(motors, self.candidates(), &query, &all, self.order, group).len() - found.len()
        } else {
            0
        };
        // What a text that finds nothing would find among the motors of other sizes.
        self.elsewhere = if found.is_empty() && !self.any_size {
            let every = (0..motors.len()).filter(|&m| self.problems.get(m).is_some());
            motor_search::search(motors, every, &query, &self.filter, self.order, group).len()
        } else {
            0
        };
        let without_classes = Filter { classes: Vec::new(), ..self.filter.clone() };
        let mut present = [false; 15];
        for m in self.candidates() {
            let class = motor_search::class_of(&motors[m]);
            if without_classes.admits(&motors[m]) && ('A'..='O').contains(&class) {
                present[class as usize - 'A' as usize] = true;
            }
        }
        self.present = present;
        // With nothing typed and no order asked for, the motors used lately lead.
        self.n_recent = 0;
        if query.is_empty() && !self.order_chosen && !self.recent.is_empty() {
            let listed: HashSet<usize> = found.iter().copied().collect();
            let recent: Vec<usize> = self.recent.iter().filter_map(|id| ctx.physics.motors().position(id)).filter(|m| listed.contains(m)).collect();
            found.retain(|m| !recent.contains(m));
            self.n_recent = recent.len();
            found.splice(0..0, recent);
        }
        self.listed = found;
    }

    /// Whether the table offers to search ThrustCurve.org: a text that finds few motors here.
    pub(crate) fn offers_online(&self) -> bool {
        self.search.trim().chars().count() >= 2 && self.listed.len() < FEW_LOCAL
    }

    /// Whether the live search was asked for the text now typed (its results, or its progress, are on show).
    pub(crate) fn online_asked(&self) -> bool {
        self.remote != Remote::Idle && self.remote_query == self.search.trim()
    }

    /// The Y of the top of the table row of listed motor `position`, px.
    fn y_of(&self, position: usize) -> f32 {
        let headings = if self.n_recent == 0 { 0.0 } else if position < self.n_recent { HEAD_H } else { 2.0 * HEAD_H };
        headings + position as f32 * ROW_H
    }

    /// Asks the table to scroll so listed row `position` (and the heading above it, when it is the first of its group) shows.
    fn reveal(&mut self, position: usize) {
        let (offset, height) = self.scroll;
        let row = self.y_of(position);
        let first_of_group = self.n_recent > 0 && (position == 0 || position == self.n_recent);
        let top = if first_of_group { row - HEAD_H } else { row };
        let target = if top < offset {
            top.max(0.0)
        } else if row + ROW_H > offset + height {
            row + ROW_H - height
        } else {
            return;
        };
        self.scroll.0 = target;
        self.effects.push(Effect::ScrollTo(target));
    }

    /// Scrolls to the picked motor (when the table opens around it).
    fn reveal_chosen(&mut self, ctx: &Ctx) {
        if let Some(position) = self.chosen_motor(ctx).and_then(|m| self.listed.iter().position(|&x| x == m)) {
            self.reveal(position);
        }
    }

    /// Selects `motor` for the stage's mount. Picking the motor already chosen keeps its delay (and plug).
    pub(crate) fn select(&mut self, ctx: &Ctx, motor: usize) {
        let Some(mount) = self.mount(ctx) else { return };
        if self.choices.get(&mount.id).is_none_or(|c| c.motor != motor) {
            let delay = ctx.physics.motors().motors[motor].delays.first().copied().unwrap_or(f64::INFINITY);
            self.choices.insert(mount.id, Choice { motor, delay });
        }
        self.rebuild_curve(ctx);
    }

    /// Moves the highlighted row by `delta` rows (the first or last listed one when nothing is highlighted yet).
    fn step(&mut self, ctx: &Ctx, delta: isize) {
        let shown = self.listed.len().min(MAX_ROWS);
        if shown == 0 {
            return;
        }
        let current = self.chosen_motor(ctx).and_then(|m| self.listed[..shown].iter().position(|&x| x == m));
        let next = match current {
            Some(i) => (i as isize + delta).clamp(0, shown as isize - 1) as usize,
            None if delta > 0 => 0,
            None => shown - 1,
        };
        self.select(ctx, self.listed[next]);
        self.reveal(next);
    }

    /// Shows motor `index` picked from the online results: the table is searched for its designation, and the motor is selected.
    fn show_picked(&mut self, ctx: &Ctx, index: usize) {
        self.search = ctx.physics.motors().motors[index].designation.clone();
        self.filter = default_filter();
        self.classes_auto = false;
        self.order_chosen = false;
        self.rebuild(ctx);
        if let Some(mount) = self.mount(ctx) {
            let delay = ctx.physics.motors().motors[index].delays.first().copied().unwrap_or(f64::INFINITY);
            self.choices.insert(mount.id, Choice { motor: index, delay });
        }
        self.relist(ctx);
        self.rebuild_curve(ctx);
        self.effects.push(Effect::ScrollTo(0.0));
        self.scroll.0 = 0.0;
    }

    /// A click on class `c` of the range selector: it starts a selection, a second class extends it to a range, and a click on
    /// a range or on the one class again starts over (or clears it).
    fn click_class(&mut self, c: char) {
        self.filter.classes = match self.filter.classes.as_slice() {
            [] => vec![c],
            [only] if *only == c => Vec::new(),
            [only] => {
                let (lo, hi) = (only.min(&c), only.max(&c));
                (*lo..=*hi).collect()
            }
            _ => vec![c],
        };
    }

    /// The motors in the detail's columns: the picked one, then the pinned ones.
    pub(crate) fn shown(&self, ctx: &Ctx) -> Vec<usize> {
        let mut shown: Vec<usize> = self.chosen_motor(ctx).into_iter().collect();
        for &m in &self.pinned {
            if !shown.contains(&m) {
                shown.push(m);
            }
        }
        shown
    }

    /// The colour of the detail's column `i` of `of` columns: the accent for a lone motor, a chart colour otherwise.
    fn column_color(i: usize, of: usize) -> SeriesColor {
        if of <= 1 {
            SeriesColor::Accent
        } else {
            SeriesColor::Series(i as u8 + 1)
        }
    }

    /// Rebuilds the thrust curve plot for the detail's motors.
    fn rebuild_curve(&mut self, ctx: &Ctx) {
        let motors = &ctx.physics.motors().motors;
        let shown = self.shown(ctx);
        let force = Quantity::Force.unit_for(ctx.units);
        let mut panel = Panel::new("THRUST", force.symbol).zero_based();
        for (i, &m) in shown.iter().enumerate() {
            let motor = &motors[m];
            let mut points: Vec<(f64, f64)> = Vec::with_capacity(motor.points.len() + 1);
            if motor.points.first().is_some_and(|p| p.0 > 0.0) {
                points.push((0.0, 0.0));
            }
            points.extend(motor.points.iter().map(|&(t, f)| (t, force.from_si(f))));
            let color = Self::column_color(i, shown.len());
            panel = panel.with(Series::new(motor.designation.clone(), points).color(color));
        }
        let group = PlotGroup::new(Axis::time()).panel(panel);
        self.curve.1.set_full(group.x_extent());
        self.curve.0 = group;
    }

    /// The quick-flight key of motor `motor` for the stage's mount, or `None` when there is none or the motor does not fit.
    pub(crate) fn quick_key(&self, ctx: &Ctx, motor: usize) -> Option<quick::Key> {
        let mount = self.mount(ctx)?;
        self.problems.get(motor).copied().flatten().is_none().then(|| {
            let motors = &ctx.physics.motors().motors;
            let others = self.choices.iter().filter(|(&id, _)| id != mount.id).map(|(&id, c)| (id, motors[c.motor].id.as_str(), c.delay));
            quick::Key { revision: ctx.doc.revision(), mount: mount.id, motor: motors[motor].id.clone(), others: quick::digest(others) }
        })
    }

    /// What the rocket does with motor `motor`: `None` while it is not known, `Some(None)` when it cannot fly with it.
    pub(crate) fn quick_of(&self, ctx: &Ctx, motor: usize) -> Option<Option<quick::Quick>> {
        self.quick.get(&self.quick_key(ctx, motor)?)
    }

    /// Asks for the quick flights the screen needs: the picked and pinned motors, then the rows on screen and a few beyond, as
    /// batches for worker threads.
    fn plan(&mut self, ctx: &Ctx) {
        let Some(mount) = self.mount(ctx) else { return };
        let shown_rows = self.listed.len().min(MAX_ROWS);
        let (offset, height) = self.scroll;
        let on_screen: Vec<usize> = (0..shown_rows)
            .filter(|&p| self.y_of(p) + ROW_H >= offset - QUICK_AHEAD as f32 * ROW_H && self.y_of(p) <= offset + height + QUICK_AHEAD as f32 * ROW_H)
            .map(|p| self.listed[p])
            .collect();
        let mut wanted: Vec<usize> = self.shown(ctx);
        wanted.extend(on_screen);
        let mut seen = HashSet::new();
        let mut missing: Vec<(quick::Key, usize)> = Vec::new();
        for m in wanted {
            if !seen.insert(m) {
                continue;
            }
            if let Some(key) = self.quick_key(ctx, m) {
                if !self.quick.knows(&key) {
                    missing.push((key, m));
                }
            }
        }
        if missing.is_empty() {
            return;
        }
        let room = QUICK_PENDING.saturating_sub(self.quick.pending());
        missing.truncate(room);
        if missing.is_empty() {
            return;
        }
        let motors = ctx.physics.motors();
        let mut rocket = ctx.doc.rocket().clone();
        let config = rocket.active_config_id();
        for (&id, c) in self.choices.iter().filter(|(&id, _)| id != mount.id) {
            let _ = rocket.set_motor(config, id, Some(from_model::motor_ref(&motors.motors[c.motor])));
            let _ = rocket.set_motor_delay(config, id, c.delay);
        }
        let mut others = bowshock_motors::MotorDb::default();
        for slot in rocket.active_configuration().motors.iter().filter(|s| s.mount != mount.id) {
            if let Some(motor) = slot.motor.as_ref().and_then(|r| from_model::find_motor(motors, r)) {
                others.upsert(motor.clone());
            }
        }
        let launch = launch_of(&Self::flight_spec(ctx));
        self.quick.start(missing.iter().map(|(k, _)| k.clone()));
        for chunk in missing.chunks(QUICK_BATCH) {
            let jobs = chunk.iter().map(|(key, m)| quick::Job { key: key.clone(), motor: motors.motors[*m].clone() }).collect();
            self.effects.push(Effect::Quick(Box::new(quick::Batch { rocket: rocket.clone(), mount: mount.id, others: others.clone(), launch: launch.clone(), jobs })));
        }
    }

    /// The conditions the quick flights fly in: the Simulate screen's selected flight, else the first stored one.
    fn flight_spec(ctx: &Ctx) -> Spec {
        let rocket = ctx.doc.rocket();
        let def = ctx.selected_flight.and_then(|id| rocket.flights().iter().find(|d| d.id == id)).or_else(|| rocket.flights().first());
        def.map(Spec::of).unwrap_or_default()
    }

    /// Handles a chooser message.
    pub fn update(&mut self, message: Message, ctx: &mut Ctx) -> Outcome {
        let mut relist = false;
        let mut plan = true;
        match message {
            Message::Search(s) => {
                // The classes around the current motor are a starting point: a search names what the user wants.
                if self.classes_auto && !s.trim().is_empty() {
                    self.filter.classes.clear();
                }
                self.classes_auto = false;
                self.search = s;
                self.scroll.0 = 0.0;
                self.effects.push(Effect::ScrollTo(0.0));
                relist = true;
            }
            Message::Confirm => {
                if self.blocked(ctx).is_none() {
                    return self.confirm(ctx);
                }
            }
            Message::Class(c) => {
                self.classes_auto = false;
                self.click_class(c);
                relist = true;
            }
            Message::AnySize(any) => {
                self.any_size = any;
                self.rebuild(ctx);
                relist = true;
            }
            Message::Maker(maker) => {
                self.filter.maker = maker;
                relist = true;
            }
            Message::Kind(kind) => {
                self.filter.kind = kind;
                relist = true;
            }
            Message::Adjustable(on) => {
                self.filter.adjustable = on;
                relist = true;
            }
            Message::Discontinued(show) => {
                self.filter.hide_discontinued = !show;
                relist = true;
            }
            Message::ClearFilters => {
                self.filter = default_filter();
                self.classes_auto = false;
                self.any_size = false;
                self.rebuild(ctx);
                relist = true;
            }
            Message::SortBy(sort) => {
                self.order = self.order.clicked(sort);
                self.order_chosen = true;
                relist = true;
            }
            Message::Tab(stage) => {
                self.stage = stage;
                self.filter.classes.clear();
                self.classes_auto = false;
                self.rebuild(ctx);
                self.narrow_to_current(ctx);
                relist = true;
                self.rebuild_curve(ctx);
                self.effects.push(Effect::ScrollTo(0.0));
                self.scroll.0 = 0.0;
            }
            Message::Select(motor) => self.select(ctx, motor),
            Message::Pin(motor) => {
                match self.pinned.iter().position(|&m| m == motor) {
                    Some(at) => {
                        self.pinned.remove(at);
                    }
                    None if self.pinned.len() < MAX_PINS => self.pinned.push(motor),
                    None => {}
                }
                self.rebuild_curve(ctx);
            }
            Message::BallastMass(mass) => {
                if let Some(config) = self.editing.as_ref().map(|e| e.config) {
                    ctx.doc.edit("Edit ballast", |r| {
                        // The first ballast goes in the nose, where it helps stability most.
                        let station = r.configuration(config).and_then(|c| c.ballast).map_or(0.1 * r.length(), |b| b.station);
                        let _ = r.set_ballast(config, Some(bowshock_model::Ballast { mass, station }));
                    });
                }
            }
            Message::BallastStation(station) => {
                if let Some(config) = self.editing.as_ref().map(|e| e.config) {
                    ctx.doc.edit("Move ballast", |r| {
                        if let Some(b) = r.configuration(config).and_then(|c| c.ballast) {
                            let _ = r.set_ballast(config, Some(bowshock_model::Ballast { station, ..b }));
                        }
                    });
                }
            }
            Message::Name(name) => self.name = name,
            Message::LoadFiles => self.effects.push(Effect::LoadFiles),
            Message::Cancel => return Outcome::Close,
            Message::Add => {
                if self.blocked(ctx).is_none() {
                    self.remember(ctx);
                    self.add(ctx);
                    return Outcome::Close;
                }
            }
            Message::Apply => {
                if self.blocked(ctx).is_none() {
                    self.remember(ctx);
                    self.apply(ctx, false);
                    return Outcome::Close;
                }
            }
            Message::SaveCopy => {
                if self.blocked(ctx).is_none() {
                    self.remember(ctx);
                    self.apply(ctx, true);
                    return Outcome::Close;
                }
            }
            Message::Key(key, modifiers, captured) => return self.key(ctx, &key, modifiers, captured),
            Message::Scrolled(offset, height) => self.scroll = (offset, height),
            Message::SearchOnline => {
                self.remote_query = self.search.trim().to_string();
                self.generation += 1;
                self.download_error = None;
                if self.remote_query.is_empty() {
                    self.remote = Remote::Idle;
                } else {
                    self.remote = Remote::Searching;
                    self.effects.push(Effect::Search(self.generation, self.remote_query.clone()));
                    // The online results sit under the local ones: bring them into view.
                    self.effects.push(Effect::ScrollTo(self.y_of(self.listed.len())));
                }
            }
            Message::Results(generation, result) => {
                if generation == self.generation {
                    self.remote = match result {
                        Ok(found) => Remote::Results(found),
                        Err(e) => Remote::Failed(failure(&e)),
                    };
                }
            }
            Message::Pick(i) => {
                let Remote::Results(found) = &self.remote else {
                    return Outcome::Stay;
                };
                let Some(remote) = found.get(i).cloned() else {
                    return Outcome::Stay;
                };
                if self.downloading.is_some() {
                    return Outcome::Stay;
                }
                self.download_error = None;
                match ctx.physics.motors().position(&remote.id()) {
                    // Downloaded before, or in the bundled catalogue and wanted as it is: the local copy is selected.
                    Some(index) if ctx.physics.motor_origin(index) == MotorOrigin::Downloaded => self.show_picked(ctx, index),
                    _ if remote.data_files == 0 => self.download_error = Some(format!("ThrustCurve has no thrust curve for {}", remote.designation)),
                    // New, or in the bundled catalogue: fetch ThrustCurve's current data, which then replaces the snapshot's copy.
                    _ => {
                        self.downloading = Some(remote.motor_id.clone());
                        self.effects.push(Effect::Download(Box::new(remote)));
                    }
                }
            }
            Message::Downloaded(motor_id, result) => {
                if self.downloading.as_deref() == Some(motor_id.as_str()) {
                    self.downloading = None;
                }
                match result {
                    Ok(motor) => {
                        let id = motor.id.clone();
                        let (index, note) = ctx.physics.add_downloaded(*motor);
                        if let Some(note) = note {
                            ctx.notify(note);
                        }
                        self.quick.forget(&id);
                        self.show_picked(ctx, index);
                    }
                    Err(e) => self.download_error = Some(failure(&e)),
                }
            }
            Message::Quick(answers) => {
                self.quick.store(answers);
            }
            Message::Plot(m) => {
                self.curve.1.update(m);
                plan = false;
            }
            Message::Swallow => plan = false,
        }
        if relist {
            self.relist(ctx);
        }
        if plan {
            self.plan(ctx);
        }
        Outcome::Stay
    }

    /// A key pressed while the chooser is up (`captured`: the search field took it).
    fn key(&mut self, ctx: &mut Ctx, key: &keyboard::Key, modifiers: keyboard::Modifiers, captured: bool) -> Outcome {
        use keyboard::key::Named;
        if modifiers.command() || modifiers.alt() {
            return Outcome::Stay;
        }
        match key {
            keyboard::Key::Named(Named::ArrowDown) => self.step(ctx, 1),
            keyboard::Key::Named(Named::ArrowUp) => self.step(ctx, -1),
            keyboard::Key::Named(Named::PageDown) => self.step(ctx, 8),
            keyboard::Key::Named(Named::PageUp) => self.step(ctx, -8),
            keyboard::Key::Named(Named::Home) if !captured => self.step(ctx, -100_000),
            keyboard::Key::Named(Named::End) if !captured => self.step(ctx, 100_000),
            // Enter in the search field arrives as its own submit; anywhere else it is this.
            keyboard::Key::Named(Named::Enter) if !captured => return self.update(Message::Confirm, ctx),
            keyboard::Key::Character(c) if !captured && c.as_str().eq_ignore_ascii_case("p") => {
                if let Some(motor) = self.chosen_motor(ctx) {
                    return self.update(Message::Pin(motor), ctx);
                }
            }
            // Typing anywhere goes to the search field.
            keyboard::Key::Character(c) if !captured && !c.is_empty() => {
                let text = format!("{}{}", self.search, c.as_str());
                self.effects.push(Effect::FocusSearch);
                return self.update(Message::Search(text), ctx);
            }
            _ => return Outcome::Stay,
        }
        self.plan(ctx);
        Outcome::Stay
    }

    /// Records the picks as the motors used lately.
    fn remember(&mut self, ctx: &Ctx) {
        let motors = &ctx.physics.motors().motors;
        for c in self.choices.values() {
            let id = motors[c.motor].id.clone();
            self.recent.retain(|r| *r != id);
            self.recent.insert(0, id);
        }
        self.recent.truncate(MAX_RECENT);
    }

    /// Why *Use motor* / *Apply* cannot be pressed right now, if it cannot. A motor that does not fit its mount can be picked
    /// (the table lists other sizes, dimmed) but not used; a slot that is not being changed is left as it is.
    pub(crate) fn blocked(&self, ctx: &Ctx) -> Option<&'static str> {
        if self.mount(ctx).is_none() {
            return Some("No motor mount");
        }
        if self.editing.is_none() && self.choices.is_empty() {
            return Some("Pick a motor");
        }
        let changed: Vec<PartId> = match &self.editing {
            Some(_) => self.changes(ctx).into_iter().filter(|c| c.swap.is_some()).map(|c| c.mount).collect(),
            None => self.choices.keys().copied().collect(),
        };
        let mounts = ctx.doc.rocket().motor_mounts();
        let motors = &ctx.physics.motors().motors;
        let misfit = changed.iter().any(|id| {
            let (mount, choice) = (mounts.iter().find(|m| m.id == *id), self.choices.get(id));
            mount.zip(choice).is_some_and(|(m, c)| Self::problem(m, motors[c.motor].diameter, motors[c.motor].length, ctx.checks.fit_tolerance()).is_some())
        });
        if misfit {
            Some("That motor does not fit the mount")
        } else if self.editing.is_some() && !self.is_dirty(ctx) {
            Some("Nothing changed")
        } else {
            None
        }
    }

    /// Uses the picks: adds the configuration or applies them to the edited one.
    fn confirm(&mut self, ctx: &mut Ctx) -> Outcome {
        self.remember(ctx);
        if self.editing.is_some() {
            self.apply(ctx, false);
        } else {
            self.add(ctx);
        }
        Outcome::Close
    }

    /// Adds the configuration and makes it current. It starts as a copy of the active one (its motors, staging and recovery
    /// timing), without the ballast, which belongs to the motor it balanced; stages with no pick keep what the copy has. It is
    /// named `name` when one was typed, else after its motors until it is renamed.
    fn add(&self, ctx: &mut Ctx) {
        let motors: Vec<(PartId, MotorRef, f64, Option<f64>)> = self
            .choices
            .iter()
            .map(|(&mount, c)| {
                let motor = &ctx.physics.motors().motors[c.motor];
                (mount, from_model::motor_ref(motor), c.delay, motor.shipped_delay())
            })
            .collect();
        let name = self.name.trim().to_string();
        ctx.doc.edit("Add configuration", |r| {
            let Some(id) = r.duplicate_configuration(r.active_config_id()) else {
                return;
            };
            r.rename_configuration(id, &name);
            let _ = r.set_ballast(id, None);
            for (mount, motor, delay, shipped) in motors {
                let _ = r.set_motor(id, mount, Some(motor));
                let _ = r.set_motor_delay(id, mount, delay);
                let _ = r.set_motor_shipped(id, mount, shipped);
            }
            r.select_configuration(id);
        });
    }

    /// What applying the picks would change in the edited configuration: the slots whose motor or delay differ from what it
    /// has. A pick equal to the slot is left out, so its supplied delay and drilling are untouched.
    fn changes(&self, ctx: &Ctx) -> Vec<SlotChange> {
        let Some(editing) = &self.editing else { return Vec::new() };
        let Some(config) = ctx.doc.rocket().configuration(editing.config) else { return Vec::new() };
        let db = ctx.physics.motors();
        self.choices
            .iter()
            .filter_map(|(&mount, c)| {
                let motor = &db.motors[c.motor];
                let slot = config.slot(mount);
                let same = slot.and_then(|s| s.motor.as_ref()).and_then(|m| from_model::find_motor_index(db, m)) == Some(c.motor);
                if same && slot.is_some_and(|s| s.delay == c.delay) {
                    return None;
                }
                Some(SlotChange { mount, swap: (!same).then(|| (from_model::motor_ref(motor), motor.shipped_delay())), delay: c.delay })
            })
            .collect()
    }

    /// Whether applying would change anything: a slot, or the name.
    fn is_dirty(&self, ctx: &Ctx) -> bool {
        self.editing.as_ref().is_some_and(|e| self.name.trim() != e.original) || !self.changes(ctx).is_empty()
    }

    /// Writes the picks and the name to the edited configuration as one undo step, keeping its id, and every slot, timing and
    /// ballast the picks do not touch. With `copy` they go to a duplicate instead (named `<name> copy` when the name was not
    /// edited) that becomes current, and the original stays as it was.
    fn apply(&self, ctx: &mut Ctx, copy: bool) {
        let Some(editing) = &self.editing else { return };
        let changes = self.changes(ctx);
        let (config, name, original) = (editing.config, self.name.trim().to_string(), editing.original.clone());
        ctx.doc.edit(if copy { "Duplicate configuration" } else { "Edit configuration" }, |r| {
            let id = if copy {
                let Some(id) = r.duplicate_configuration(config) else { return };
                id
            } else {
                config
            };
            if name != original {
                r.rename_configuration(id, name);
            }
            for change in changes {
                if let Some((motor, shipped)) = change.swap {
                    let _ = r.set_motor(id, change.mount, Some(motor));
                    let _ = r.set_motor_shipped(id, change.mount, shipped);
                }
                let _ = r.set_motor_delay(id, change.mount, change.delay);
            }
            if copy {
                r.select_configuration(id);
            }
        });
    }

    /// The pins, for the detail pane.
    fn is_pinned(&self, motor: usize) -> bool {
        self.pinned.contains(&motor)
    }
}

fn to_chrome(message: Message) -> Action<ChromeMessage> {
    Action::Own(ChromeMessage::Picker(message))
}

/// Live search `generation` for `text` on a worker thread: answers [`Message::Results`].
pub fn search(generation: u64, text: String, api_base: Option<String>) -> Task<Action<ChromeMessage>> {
    app::worker::perform(
        move || client(api_base.as_deref()).search_text(&text),
        move |result| to_chrome(Message::Results(generation, result.unwrap_or_else(|| Err(TcError::Unreachable("the search stopped".into()))))),
    )
}

/// Downloads `motor`'s curve on a worker thread: answers [`Message::Downloaded`].
pub fn download(motor: Box<RemoteMotor>, api_base: Option<String>) -> Task<Action<ChromeMessage>> {
    let id = motor.motor_id.clone();
    let fetch = move || {
        let found = client(api_base.as_deref()).download(std::slice::from_ref(&*motor))?;
        found.into_iter().next().map(Box::new).ok_or(TcError::NoData(motor.designation.clone()))
    };
    app::worker::perform(fetch, move |result| {
        to_chrome(Message::Downloaded(id, result.unwrap_or_else(|| Err(TcError::Unreachable("the download stopped".into())))))
    })
}

/// Flies `batch` on a worker thread: answers [`Message::Quick`].
pub fn quick_task(batch: Box<quick::Batch>) -> Task<Action<ChromeMessage>> {
    let keys = batch.keys();
    app::worker::perform(move || quick::fly(*batch), move |result| to_chrome(Message::Quick(result.unwrap_or_else(|| keys.into_iter().map(|k| (k, None)).collect()))))
}

/// Puts the keyboard in the search field.
pub fn focus_search() -> Task<Action<ChromeMessage>> {
    iced::widget::operation::focus(SEARCH_ID)
}

/// Scrolls the results table to `offset` px.
pub fn scroll_table(offset: f32) -> Task<Action<ChromeMessage>> {
    use iced::advanced::widget::operation::Animation;
    use iced::widget::operation::scrollable::{scroll_to, AbsoluteOffset};
    scroll_to(TABLE_ID, AbsoluteOffset { x: None, y: Some(offset) }, Animation::Instant)
}

/// The colour a margin is shown in against the document's thresholds: `ok` in the stable band, `warn` when marginal or
/// over-stable, `err` when unstable.
pub fn margin_color(t: &Tokens, bands: StabilityBands, margin: f64) -> iced::Color {
    if margin < bands.marginal {
        t.err
    } else if margin < bands.stable || margin > bands.over {
        t.warn
    } else {
        t.ok
    }
}

/// Text in the `err` colour.
fn err_text(t: &Theme) -> iced::widget::text::Style {
    iced::widget::text::Style { color: Some(bowshock_ui::theme::tokens(t).err), selection: None }
}

/// `value` (SI) as the number of `quantity`'s display unit, rounded for reading: whole from 10 up, one decimal from 1, two below,
/// and in thousands (`21.4k`) from 10 000 up, so the biggest motors still fit a column.
fn coarse(value: f64, quantity: Quantity, units: UnitSystem) -> String {
    let shown = quantity.unit_for(units).from_si(value);
    let a = shown.abs();
    if a >= 10_000.0 && shown.is_finite() {
        return format!("{}k", number(shown / 1000.0, 1));
    }
    let decimals = if !shown.is_finite() || a >= 10.0 {
        0
    } else if a >= 1.0 {
        1
    } else {
        2
    };
    number(shown, decimals)
}

/// A rail exit speed as [`coarse`] shows it, but with one decimal within 1 m/s of
/// the rail-exit minimum, rounded down under it, so a speed just short of the minimum never
/// reads as the minimum (14.96 shows 14.9, not 15.0).
fn rail_speed(value: f64, units: UnitSystem, min: f64) -> String {
    if (value - min).abs() < 1.0 {
        let shown = Quantity::Velocity.unit_for(units).from_si(value);
        number(if value < min { (shown * 10.0).floor() / 10.0 } else { shown }, 1)
    } else {
        coarse(value, Quantity::Velocity, units)
    }
}

/// Like [`coarse`], three significant figures: for the smaller numbers (burn time, masses, calibers, delays).
fn fine(value: f64, quantity: Quantity, units: UnitSystem) -> String {
    let shown = quantity.unit_for(units).from_si(value);
    let a = shown.abs();
    let decimals = if !shown.is_finite() || a >= 100.0 {
        0
    } else if a >= 10.0 {
        1
    } else if a >= 1.0 {
        2
    } else {
        3
    };
    number(shown, decimals)
}

/// `shown` to `decimals` places, with no `-0` and `—` for a number that is not finite.
fn number(shown: f64, decimals: usize) -> String {
    if !shown.is_finite() {
        return "—".to_string();
    }
    let text = format!("{shown:.decimals$}");
    match text.strip_prefix('-') {
        Some(rest) if rest.chars().all(|c| c == '0' || c == '.') => rest.to_string(),
        _ => text,
    }
}

/// The symbol of `quantity`'s display unit.
fn symbol(quantity: Quantity, units: UnitSystem) -> &'static str {
    quantity.unit_for(units).symbol
}
