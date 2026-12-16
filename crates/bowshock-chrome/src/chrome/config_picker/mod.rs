//! The motor chooser (design/components/ConfigPicker): a modal that builds or edits a configuration: filters, sortable results
//! and the highlighted motor's detail. Each mount has its own pick; *Use motor* or *Apply* writes the draft.

mod catalogue;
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
}
