//! The motor chooser (design/components/ConfigPicker): a modal that builds or edits a configuration: filters, sortable results
//! and the highlighted motor's detail. Each mount has its own pick; *Use motor* or *Apply* writes the draft.

mod confirm;
pub mod detail;
mod filters;
mod helpers;
pub mod quick;
mod table;
mod tasks;
#[cfg(test)]
mod tests;
mod update;
mod view;

pub use helpers::margin_color;
use helpers::{coarse, err_text, fine, number, rail_speed, symbol};
pub use tasks::{download, focus_search, quick_task, scroll_table, search};

use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use bowshock_model::StabilityBands;
use bowshock_model::{Ballast, ConfigId, MotorMount, PartId};
use bowshock_motors::search::{self as motor_search, Filter, Kind, Order, Query, Sort};
use bowshock_motors::thrustcurve::{Client, RemoteMotor, TcError};
use bowshock_motors::Motor;
use bowshock_sim::from_model;
use iced::{keyboard, Task, Theme};

use super::Message as ChromeMessage;
use bowshock_app_core::flight::{launch_of, Spec};
use bowshock_app_core::physics::MotorOrigin;
use bowshock_app_core::{self as app, Action, Ctx};
use bowshock_ui::tokens::Tokens;
use bowshock_ui::units::{Quantity, UnitSystem};
use bowshock_ui::widgets::plot::{Axis, Panel, PlotGroup, PlotMessage, PlotState, Series, SeriesColor};

/// Height of a table row, hairline included, px.
pub const ROW_H: f32 = 40.0;
/// Height of a table group heading (`RECENT`, `THRUSTCURVE.ORG`), px.
const HEAD_H: f32 = 24.0;
/// Most rows the table lays out; the rest are counted in a last row that asks to narrow the list.
pub const MAX_ROWS: usize = 200;
/// A text that finds fewer motors than this offers the online search.
pub const FEW_LOCAL: usize = 6;
/// Most rows that can be pinned to compare.
pub const MAX_PINS: usize = 3;
/// Most motors remembered as recently used.
const MAX_RECENT: usize = 8;
/// Motors flown by one worker thread.
pub const QUICK_BATCH: usize = 4;
/// Rows flown beyond the ones on screen, so a short scroll finds numbers already there.
const QUICK_AHEAD: usize = 4;
/// Most flights waiting at once: scrolling quickly through the catalogue must not queue the whole of it.
pub const QUICK_PENDING: usize = 24;
/// The longest a live search or download may take before it is reported as unreachable.
const NETWORK_TIMEOUT: Duration = Duration::from_secs(12);
/// Id of the search field (for scripts: `click #motor-search`).
pub const SEARCH_ID: &str = "motor-search";
/// Id of the results table's scrollable.
const TABLE_ID: &str = "motor-table";

fn next_generation() -> u64 {
    static GENERATION: AtomicU64 = AtomicU64::new(1);
    GENERATION.fetch_add(1, Ordering::Relaxed)
}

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
    /// Which motors the table lists by size.
    Size(SizeChoice),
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
    /// Choose the mount the catalogue is for.
    Mount(PartId),
    /// A motor row was picked (index into the motor database).
    Select(usize),
    /// Double-click a motor row: use that motor.
    UseMotor(usize),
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
    /// Edit mode: apply the draft to the configuration.
    Apply,
    /// Edit mode: apply the draft to a copy of the configuration, which becomes current.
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
    /// The download for this picker request and mount finished.
    Downloaded(DownloadTarget, Result<Box<Motor>, TcError>),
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
    Download(DownloadTarget, Box<RemoteMotor>),
    /// Fly these motors ([`quick_task`]).
    Quick(Box<quick::Batch>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DownloadTarget {
    generation: u64,
    mount: PartId,
}

/// A motor chosen for a mount, with its ejection delay.
#[derive(Debug, Clone, Copy)]
pub struct Choice {
    pub motor: usize,
    /// Seconds after burnout; infinite for a plugged motor.
    pub delay: f64,
}

/// The configuration an edit-mode chooser changes.
#[derive(Debug, Clone)]
struct Editing {
    ballast: Option<Ballast>,
    /// The configuration's own name when the chooser opened.
    original: String,
}

/// The state of the live search.
#[derive(Debug, Clone, PartialEq)]
pub enum Remote {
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
    mounts: Vec<MotorMount>,
    mount_index: usize,
    config: ConfigId,
    pub search: String,
    /// What the table is narrowed to (impulse classes, maker, type, adjustable delay, discontinued).
    pub filter: Filter,
    /// The classes of `filter` were set by opening the chooser around the current motor, not by the user: typing a search drops them.
    classes_auto: bool,
    pub order: Order,
    /// The user clicked a header: the order is theirs, so the recent motors no longer lead.
    order_chosen: bool,
    /// Which motors are listed by size: those that fit the mount, also those an adapter fits, or every size (the misfits faint).
    size: SizeChoice,
    /// The motor and delay picked for each mount.
    pub choices: BTreeMap<PartId, Choice>,
    /// Why each motor of the database (by index) cannot be assigned to the selected mount, if it cannot.
    pub problems: Vec<Option<&'static str>>,
    /// The adapter each motor needs in the selected mount, `(motor, mount)` in mm, when it sits in one.
    pub adapters: Vec<Option<(u32, u32)>>,
    /// The motors the table lists, in order: the recent ones first when `n_recent` says so.
    pub listed: Vec<usize>,
    pub n_recent: usize,
    /// How many discontinued motors the filter holds back.
    pub hidden: usize,
    /// How many motors of other sizes the text and filters would list, when nothing that fits does.
    pub elsewhere: usize,
    /// Classes (A to O) with a motor the other filters let through.
    pub present: [bool; 15],
    /// The makers of the listable motors, alphabetical.
    makers: Vec<String>,
    /// Motors pinned to compare (indices into the database).
    pub pinned: Vec<usize>,
    /// Ids of the motors used lately, most recent first.
    pub recent: Vec<String>,
    /// The text the live search was asked for.
    pub remote_query: String,
    search_generation: Option<u64>,
    pub remote: Remote,
    downloading: Option<(DownloadTarget, String)>,
    /// Why the last download failed.
    pub download_error: Option<String>,
    /// The configuration being edited; `None` when the chooser adds one.
    editing: Option<Editing>,
    /// The name typed for the configuration.
    pub name: String,
    /// The quick flights.
    pub quick: quick::Cache,
    /// The table's scroll offset and the height of its window, px.
    scroll: (f32, f32),
    /// The thrust curve plot of the highlighted and pinned motors.
    pub curve: (PlotGroup, PlotState),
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
pub fn default_filter() -> Filter {
    Filter { hide_discontinued: true, ..Filter::default() }
}

/// Which motors the table lists by size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SizeChoice {
    /// Motors of the mount's diameter that are short enough.
    #[default]
    Fits,
    /// Those, and motors one size down that an AeroPack adapter holds.
    Adapter,
    /// Every size; the ones that do not fit are faint with the reason.
    Any,
}

/// The motor adapters AeroPack makes, `(motor, mount)` diameters in mm.
pub const ADAPTERS: [(u32, u32); 5] = [(24, 29), (29, 38), (38, 54), (54, 75), (75, 98)];
/// The standard motor diameters, mm.
const STANDARD_MM: [u32; 8] = [13, 18, 24, 29, 38, 54, 75, 98];
/// How much wider than its motor a mount's bore may be for the motor to sit in it directly, m.
const LOOSE: f64 = 0.0025;

/// How a motor goes into a mount.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// Straight in: the bore is its size.
    Direct,
    /// In an adapter, `(motor, mount)` in mm.
    Adapter(u32, u32),
    /// Narrower than the bore, with no adapter for it.
    Narrow,
    /// Wider than the bore.
    Wide,
    /// Longer than the mount has room for.
    Long,
}

impl Fit {
    /// Motor of size `diameter` × `length` (m) in `mount`, `tolerance` (m) over the bore or the room allowed.
    pub fn of(mount: &MotorMount, diameter: f64, length: f64, tolerance: f64) -> Fit {
        let bore = mount.inner_diameter;
        if diameter > bore + tolerance {
            return Fit::Wide;
        }
        if length > mount.room() + tolerance {
            return Fit::Long;
        }
        if bore - diameter <= LOOSE {
            return Fit::Direct;
        }
        let nominal = |mm: f64, slack: f64| STANDARD_MM.into_iter().find(|&s| mm >= f64::from(s) - 1.0 && mm - f64::from(s) <= slack);
        match (nominal(diameter * 1000.0, 1.0), nominal(bore * 1000.0, LOOSE * 1000.0)) {
            (Some(motor), Some(tube)) if ADAPTERS.contains(&(motor, tube)) => Fit::Adapter(motor, tube),
            _ => Fit::Narrow,
        }
    }

    /// Why this fit cannot be used. The catalogue's size filter does not change eligibility.
    fn problem(self) -> Option<&'static str> {
        match self {
            Fit::Direct | Fit::Adapter(..) => None,
            Fit::Narrow => Some("Too narrow for mount"),
            Fit::Wide => Some("Too wide for mount"),
            Fit::Long => Some("Too long for mount"),
        }
    }
}

/// Sort usable motors first, then those a longer mount would take, then the rest.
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
        Self::start(ctx, ctx.doc.rocket().active_config_id(), None, None)
    }

    /// Drafts changes to configuration `id` without making it active.
    pub fn edit(ctx: &Ctx, id: ConfigId) -> Result<Picker, &'static str> {
        Self::edit_on(ctx, id, None)
    }

    pub(super) fn edit_on(ctx: &Ctx, id: ConfigId, mount: Option<PartId>) -> Result<Picker, &'static str> {
        let config = ctx.doc.rocket().configuration(id).ok_or("That configuration no longer exists")?;
        let mut picker = Self::start(ctx, id, Some(Editing { original: config.name.clone(), ballast: config.ballast }), mount)?;
        picker.name.clone_from(&config.name);
        Ok(picker)
    }

    /// An adding chooser takes a usable delay for a slot that has none; an editing one keeps exactly what the slot has.
    fn start(ctx: &Ctx, config: ConfigId, editing: Option<Editing>, target: Option<PartId>) -> Result<Picker, &'static str> {
        let rocket = ctx.doc.rocket();
        let mounts = rocket.motor_mounts();
        if mounts.is_empty() {
            return Err("Add a motor mount to the rocket first");
        }
        let mount_index = match target {
            Some(id) => mounts.iter().position(|m| m.id == id).ok_or("That motor mount no longer exists")?,
            None => ctx.physics.stages().iter().flat_map(|s| &s.mounts).next().and_then(|id| mounts.iter().position(|m| m.id == *id)).unwrap_or(0),
        };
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
        let mut picker = Picker {
            mounts,
            mount_index,
            config,
            search: String::new(),
            filter: default_filter(),
            classes_auto: false,
            order: Order::default(),
            order_chosen: false,
            size: SizeChoice::Fits,
            choices,
            problems: Vec::new(),
            adapters: Vec::new(),
            listed: Vec::new(),
            n_recent: 0,
            hidden: 0,
            elsewhere: 0,
            present: [false; 15],
            makers: Vec::new(),
            pinned: Vec::new(),
            recent: Vec::new(),
            remote_query: String::new(),
            search_generation: None,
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
        picker.size_for_current(ctx);
        picker.narrow_to_current(ctx);
        picker.relist(ctx);
        picker.rebuild_curve(ctx);
        picker.reveal_chosen();
        picker.plan(ctx);
        Ok(picker)
    }

    /// Takes over what the last opening left (the recent motors and the quick flights already done).
    pub fn resume(&mut self, ctx: &Ctx, session: Session) {
        self.recent = session.recent;
        self.quick = session.cache;
        self.relist(ctx);
        self.reveal_chosen();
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
        let Some(choice) = self.chosen() else {
            return;
        };
        let class = motor_search::class_of(&motors[choice.motor]);
        let near = [(class as u8).saturating_sub(1) as char, class, (class as u8 + 1) as char];
        self.filter.classes = near.into_iter().filter(|c| ('A'..='O').contains(c) && self.present_class(ctx, *c)).collect();
        self.classes_auto = !self.filter.classes.is_empty();
    }

    /// Whether the catalogue has a motor of class `c` for the selected mount, before filtering.
    fn present_class(&self, ctx: &Ctx, c: char) -> bool {
        let motors = &ctx.physics.motors().motors;
        self.candidates().any(|i| motor_search::class_of(&motors[i]) == c)
    }

    /// The exact mount the catalogue is for.
    pub fn mount(&self) -> MotorMount {
        self.mounts[self.mount_index]
    }

    /// The pick for this mount.
    fn chosen(&self) -> Option<Choice> {
        self.choices.get(&self.mount().id).copied()
    }

    /// The picked motor of this mount (index into the database).
    pub fn chosen_motor(&self) -> Option<usize> {
        self.chosen().map(|c| c.motor)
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

    fn remote_problem(&self, ctx: &Ctx, motor: &RemoteMotor, known: Option<usize>) -> Option<&'static str> {
        let (diameter, length) = known.filter(|&i| ctx.physics.motor_origin(i) == MotorOrigin::Downloaded).map_or((motor.diameter, motor.length), |i| {
            let motor = &ctx.physics.motors().motors[i];
            (motor.diameter, motor.length)
        });
        Fit::of(&self.mount(), diameter, length, ctx.effective_checks().fit_tolerance()).problem()
    }

    /// Lists by `+ Adapter` when the current pick sits in an adapter, so the table shows it.
    fn size_for_current(&mut self, ctx: &Ctx) {
        let needs = self.chosen_motor().is_some_and(|m| self.adapters.get(m).copied().flatten().is_some());
        if needs && self.size == SizeChoice::Fits {
            self.size = SizeChoice::Adapter;
            self.rebuild_makers(ctx);
        }
    }

    /// Recomputes how each motor fits the selected mount, and the makers that can be listed.
    fn rebuild(&mut self, ctx: &Ctx) {
        let motors = &ctx.physics.motors().motors;
        let mount = self.mount();
        let tolerance = ctx.effective_checks().fit_tolerance();
        self.problems.clear();
        self.adapters.clear();
        self.problems.reserve(motors.len());
        self.adapters.reserve(motors.len());
        for motor in motors {
            let fit = Fit::of(&mount, motor.diameter, motor.length, tolerance);
            self.problems.push(fit.problem());
            self.adapters.push(match fit {
                Fit::Adapter(a, b) => Some((a, b)),
                _ => None,
            });
        }
        self.rebuild_makers(ctx);
    }

    fn rebuild_makers(&mut self, ctx: &Ctx) {
        let makers = motor_search::makers(&ctx.physics.motors().motors, self.candidates());
        self.makers = makers;
    }

    /// The motors that pass the size choice, as candidates for a search.
    fn candidates(&self) -> impl Iterator<Item = usize> + '_ {
        self.problems
            .iter()
            .enumerate()
            .filter(|(i, problem)| self.size == SizeChoice::Any || (problem.is_none() && (self.size == SizeChoice::Adapter || self.adapters[*i].is_none())))
            .map(|(i, _)| i)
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
        self.elsewhere = if found.is_empty() && self.size != SizeChoice::Any {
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
    pub fn offers_online(&self) -> bool {
        self.search.trim().chars().count() >= 2 && self.listed.len() < FEW_LOCAL
    }

    /// Whether the live search was asked for the text now typed (its results, or its progress, are on show).
    pub fn online_asked(&self) -> bool {
        self.remote != Remote::Idle && self.remote_query == self.search.trim()
    }

    /// The Y of the top of the table row of listed motor `position`, px.
    fn y_of(&self, position: usize) -> f32 {
        let headings = if self.n_recent == 0 {
            0.0
        } else if position < self.n_recent {
            HEAD_H
        } else {
            2.0 * HEAD_H
        };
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
    fn reveal_chosen(&mut self) {
        if let Some(position) = self.chosen_motor().and_then(|m| self.listed.iter().take(MAX_ROWS).position(|&x| x == m)) {
            self.reveal(position);
        }
    }

    /// Selects `motor` for the current mount. Picking the motor already chosen keeps its delay (and plug).
    pub fn select(&mut self, ctx: &Ctx, motor: usize) {
        self.downloading = None;
        let id = self.mount().id;
        if self.choices.get(&id).is_none_or(|c| c.motor != motor) {
            let delay = ctx.physics.motors().motors[motor].delays.first().copied().unwrap_or(f64::INFINITY);
            self.choices.insert(id, Choice { motor, delay });
        }
        self.rebuild_curve(ctx);
    }

    /// Moves the highlighted row by `delta` rows (the first or last listed one when nothing is highlighted yet).
    fn step(&mut self, ctx: &Ctx, delta: isize) {
        let shown = self.listed.len().min(MAX_ROWS);
        if shown == 0 {
            return;
        }
        let current = self.chosen_motor().and_then(|m| self.listed[..shown].iter().position(|&x| x == m));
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
        let designation = &ctx.physics.motors().motors[index].designation;
        if designation != &self.remote_query {
            self.clear_online();
        }
        self.search.clone_from(designation);
        self.filter = default_filter();
        self.classes_auto = false;
        self.order_chosen = false;
        self.select(ctx, index);
        self.size_for_current(ctx);
        self.relist(ctx);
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
    pub fn shown(&self) -> Vec<usize> {
        let mut shown: Vec<usize> = self.chosen_motor().into_iter().collect();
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
        let shown = self.shown();
        let force = Quantity::Force.unit_for(ctx.units);
        let mut panel = Panel::new("THRUST", force.symbol).zero_based();
        for (i, &m) in shown.iter().enumerate() {
            let motor = &motors[m];
            // the curve as it flies: the file at the certified impulse
            let points: Vec<(f64, f64)> = motor.flown_points().into_iter().map(|(t, f)| (t, force.from_si(f))).collect();
            let color = Self::column_color(i, shown.len());
            panel = panel.with(Series::new(motor.designation.clone(), points).color(color));
        }
        let group = PlotGroup::new(Axis::time()).panel(panel);
        self.curve.1.set_full(group.x_extent());
        self.curve.0 = group;
    }

    /// The quick-flight key of motor `motor` for this mount, or `None` when it does not fit.
    pub fn quick_key(&self, ctx: &Ctx, motor: usize) -> Option<quick::Key> {
        if self.problems.get(motor)?.is_some() {
            return None;
        }
        let mount = self.mount().id;
        let motors = &ctx.physics.motors().motors;
        let others = self.choices.iter().filter(|(&id, _)| id != mount).map(|(&id, c)| (id, motors[c.motor].id.as_str(), c.delay));
        let ballast = self.editing.as_ref().and_then(|e| e.ballast).map(|b| (b.mass.to_bits(), b.station.to_bits()));
        Some(quick::Key { revision: ctx.doc.revision(), config: self.config, mount, motor: motors[motor].id.clone(), others: quick::digest(others), ballast })
    }

    /// What the rocket does with motor `motor`: `None` while it is not known, `Some(None)` when it cannot fly with it.
    pub fn quick_of(&self, ctx: &Ctx, motor: usize) -> Option<Option<quick::Quick>> {
        self.quick.get(&self.quick_key(ctx, motor)?)
    }

    /// Asks for the quick flights the screen needs: the picked and pinned motors, then the rows on screen and a few beyond, as
    /// batches for worker threads.
    fn plan(&mut self, ctx: &Ctx) {
        let mount = self.mount();
        let shown_rows = self.listed.len().min(MAX_ROWS);
        let (offset, height) = self.scroll;
        let on_screen: Vec<usize> = (0..shown_rows)
            .filter(|&p| self.y_of(p) + ROW_H >= offset - QUICK_AHEAD as f32 * ROW_H && self.y_of(p) <= offset + height + QUICK_AHEAD as f32 * ROW_H)
            .map(|p| self.listed[p])
            .collect();
        let mut wanted: Vec<usize> = self.shown();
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
        let config = self.config;
        rocket.select_configuration(config);
        let _ = rocket.set_ballast(config, self.editing.as_ref().and_then(|e| e.ballast));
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
            self.effects.push(Effect::Quick(Box::new(quick::Batch {
                rocket: rocket.clone(),
                mount: mount.id,
                others: others.clone(),
                launch: launch.clone(),
                jobs,
            })));
        }
    }

    /// The conditions the quick flights fly in: the Simulate screen's selected flight, else the first stored one.
    fn flight_spec(ctx: &Ctx) -> Spec {
        let rocket = ctx.doc.rocket();
        let def = ctx.selected_flight.and_then(|id| rocket.flights().iter().find(|d| d.id == id)).or_else(|| rocket.flights().first());
        def.map(Spec::of).unwrap_or_default()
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
}
