//! The inspector: the right column that edits whatever is selected (design/components/Inspector, UnitInput, Symmetry, Staging).
//! A header (part silhouette, name with double-click rename, sub-type select, overflow menu), the symmetry bar of a linked
//! group, then the fixed sections 01 Geometry, 02 Position, 03 Material & finish, 04 Mass (with inline health chips) and
//! 05 Notes. With nothing selected it is the Rocket inspector; with a separation selected, the Staging sections.
//!
//! Module contract (see `ARCHITECTURE.md`): [`State`] is this module's state, [`Message`] its messages; the app calls
//! [`State::update`], [`State::view`] and [`State::on_key`] with the shared [`Ctx`]. Every edit goes through `ctx.doc`: a
//! scrubbed field is one merged undo step, a typed value one step. Geometry is edited with `Rocket::set_dim`, the same call
//! the viewport's handles make, so a field and a handle never disagree.
//!
//! **Focusing a field:** [`Message::Focus`] with a `bowshock_model::Dim` puts keyboard focus in the selected part's field for
//! that dimension (a handle's double click uses it). `Dim::Span` and `Dim::Height` are the one *Height* field.

mod assembly;
pub mod bay;
pub mod disc;
pub mod drill;
pub mod edit;
pub mod ejection;
pub mod form;
pub(crate) mod formulas;
pub mod ground_tests;
pub mod health;
pub mod multi;
pub mod part;
mod recovery;
pub mod refs_menu;
mod reveal;
mod rocket_view;
pub mod separation;
pub mod silhouette;
pub mod symmetry;

use crate::build::BuildCtx;
use std::mem::discriminant;

use bowshock_model::{
    Anchor, Dim, EventKind, FieldRef, FinPlanform, FinSection, Finish, MassRole, MaterialId, NoseShape, PartId, PartRef, RadialField, Rocket,
};
use iced::widget::{column, container, mouse_area, row, scrollable, stack, text, text_input, Space};
use iced::{keyboard, mouse, Element, Fill, Length, Task, Widget};

use self::edit::{StageOn, Trigger};
use self::form::{choose, Form};
use self::part::Params;
use crate::build::parts_bin::INSPECTOR_FIRST_FIELD;
use bowshock_app_core::symmetry::Rejoin;
use bowshock_app_core::{self as app, Action, Ctx, Request, Selection};
use bowshock_ui::theme::{self, MONO, SANS_SEMIBOLD};
use bowshock_ui::tokens::{text as type_scale, SPACE_2, SPACE_3};
use bowshock_ui::widgets::accordion::{self, Accordion};
use bowshock_ui::widgets::button::{button, icon_button, Weight};
use bowshock_ui::widgets::disclosure::Disclosed;
use bowshock_ui::widgets::field::rule;
use bowshock_ui::widgets::glyph::Mark;

pub use self::edit::Field;

/// The widget id of the rename field.
const RENAME_ID: &str = "inspector-rename";
/// Height of the header.
const HEADER_H: f32 = 44.0;
/// Width of the sub-type select in the header.
const SUBTYPE_W: f32 = 118.0;

/// Which stability threshold a settings field edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Band {
    /// Below it the rocket is unstable.
    Marginal,
    /// Above it the rocket is stable.
    Stable,
    /// Above it the rocket is over-stable.
    Over,
}

/// The inspector's messages.
#[derive(Debug, Clone)]
pub enum Message {
    /// Nothing (a select with one option).
    Noop,
    /// A field's value changed, in SI; `true` while scrubbing (one merged undo step), `false` when committed.
    Edit(Field, f64, bool),
    /// Focus the selected part's field for this dimension (a handle's double click).
    Focus(Dim),
    /// A field entered (`Some`) or left (`None`) pick mode: it typed a `{`, or closed or cancelled the reference.
    PickMode(Option<FieldRef>),
    /// A field, or a value in the part menu, was picked: the field in pick mode takes it as a reference chip.
    PickField(FieldRef),
    /// The part menu of a pick was dismissed.
    PickMenuClose,
    /// A formula was committed in a field: the text typed and the unit it was typed in.
    Formula(FieldRef, String, &'static bowshock_ui::units::Unit),
    /// A scrub was tried on a formula field: ask before it is replaced by a value.
    ScrubFormula(FieldRef),
    /// The answer to *Replace formula with a value?*
    ReplaceFormula(FieldRef, bool),
    /// A formula becomes the value it has (the fix for a broken reference).
    ConvertFormula(FieldRef),
    /// The `→ N` of a source field: list or hide its dependants.
    Dependants(FieldRef),
    /// Select a dependant and focus its field.
    Jump(FieldRef),
    /// Right-click on an explicit value: back to automatic.
    ResetAuto(Field),
    /// The number of copies of a radial group.
    Count(u8),
    /// A fin's plate section.
    CrossSection(FinSection),
    /// A fin's planform (the header's sub-type select).
    Planform(FinPlanform),
    /// A nose cone's shape family (the header's sub-type select).
    NoseShape(NoseShape),
    /// A mass component's role (the header's sub-type select).
    Role(MassRole),
    /// The part's material.
    Material(MaterialId),
    /// The profile of a fin group's fillet.
    FilletShape(bowshock_model::FilletShape),
    /// The material of a fin group's fillet.
    FilletMaterial(MaterialId),
    /// Whether a fin group is laminated tip to tip (the flutter estimate doubles its shear modulus).
    TipToTip(bool),
    /// Whether an airframe part's aft end is open (a hollow skirt or tube) or a closed base.
    OpenAft(bool),
    /// A fin group's through-the-wall tab on or off.
    TabOn(bool),
    /// Reach a fin group's tab to the motor mount under it (*To motor mount*).
    TabToMotor,
    /// A parachute's shroud-line material.
    LineMaterial(MaterialId),
    /// The part's surface finish.
    Finish(Finish),
    /// Which edge the offset is measured from.
    Anchor(Anchor),
    /// A recovery device's trigger.
    Trigger(Trigger),
    /// Whether an inner tube holds a motor.
    MotorMount(bool),
    /// The layout of an inner tube's cluster of motors; `None` is a lone tube.
    ClusterLayout(Option<bowshock_model::ClusterLayout>),
    /// A change to the bay settings of the selected coupler.
    Bay(bay::BayEdit),
    /// A change to the disc settings of the selected bulkhead.
    Disc(disc::DiscEdit),
    /// Plug the motor of this mount (no ejection charge) in the active configuration.
    Plug(bool),
    /// Set the ejection delay (s) of this mount's motor in the active configuration: the tip's one-click nearest delay.
    UseDelay(f64),
    /// Drill this mount's motor to fire at the second value (s), from the supplied delay in the first (`(shipped, fires)`), in
    /// the active configuration: the drill stepper and the suggestion's Apply. One undo step.
    Drill(f64, f64),
    /// What a staging event waits for (`(stage, which event, choice)`), in the active configuration.
    StageOn(usize, EventKind, StageOn),
    /// Switch the ignition tilt lockout of a stage on (at its default) or off, in the active configuration.
    TiltLockout(usize, bool),
    /// The joint stage `n` separates at: the airframe part just aft of it, or `None` for the automatic joint (the rocket's, not
    /// a configuration's).
    SeparationJoint(usize, Option<PartId>),
    /// The joint the selected parachute or streamer opens (the rocket's choice, not a configuration's).
    DeviceJoint(bowshock_model::JointChoice),
    /// The section the selected parachute or streamer hangs from, named by one of its airframe parts; `None` is automatic.
    DeviceHangsFrom(Option<PartId>),
    /// Whether the pieces an opened joint (named by the part just aft of it) lets go stay tied; `None` is automatic.
    JointTether(PartId, Option<bool>),
    /// The joint just fore of this airframe part separates at this event with no canopy, or not (`None`).
    JointSeparation(PartId, Option<bowshock_model::DeployEvent>),
    /// A change to an ejection charge part's settings or ground-test log; `true` while scrubbing (one merged undo step).
    Charge(PartId, ejection::ChargeEdit, bool),
    /// A change to the vent holes of a body tube or coupler; `true` while scrubbing (one merged undo step).
    Vent(PartId, ejection::VentEdit, bool),
    /// Place an ejection charge in the tube at the joint the recovery device (a parachute or streamer) opens, and select it.
    AddCharge(PartId),
    /// Open the Ground tests window.
    OpenGroundTests,
    /// Open the configuration picker on the active configuration (the motor row's button).
    OpenChooser,
    /// *Override…*: give the mass or CG an explicit value, starting from the computed one.
    StartOverride(Field),
    /// *Clear*: compute the mass or CG again.
    ClearOverride(Field),
    /// A press on a section head: the accordion opens that section (and closes the one that was open).
    Section(accordion::Message),
    /// A press on a disclosure row (`Fillet`, `Tab`, `Shoulders`, `Motor and ejection`, `Advanced`).
    Disclose(&'static str),
    /// Open the selected motor mount's `Motor and ejection` disclosure (Simulate's read-only optimum delay links here).
    RevealMotor,
    /// The part's note.
    Note(String),
    /// Double-click on the name.
    StartRename,
    /// The rename field is on screen: select its whole name, so typing replaces it.
    SelectRename,
    /// The rename field's text.
    RenameInput(String),
    /// Enter in the rename field.
    RenameCommit,
    /// Escape in the rename field.
    RenameCancel,
    /// Open or close the overflow menu.
    MenuOpen(bool),
    /// Overflow menu: duplicate the part.
    Duplicate,
    /// Overflow menu: delete the part.
    Delete,
    /// Rocket inspector's More menu: open the Scale overlay for the whole rocket.
    ScaleRocket,
    /// Fin GEOMETRY: pick an image to trace the fin outline from.
    OutlineFromImage,
    /// The picked image (`None` when the dialog was cancelled) for fin `id`, or why it could not be read.
    FinImage(PartId, Option<Result<Vec<u8>, String>>),
    /// Symmetry bar: the next copy of the group is the one the fields and *Detach* act on.
    NextInstance,
    /// Symmetry bar: *Detach*, the chosen copy leaves the group.
    Detach,
    /// Symmetry bar: *Split all*.
    SplitAll,
    /// Right-click on a field of a group: open its *Unlink for this fin* / *Relink field* menu.
    FieldMenu(Field),
    /// *Unlink for this fin*: the copy on show gets its own value of this field.
    Unlink(Field),
    /// *Relink field* (or a click on the broken-link icon): the copy follows the group's value of this field again.
    Relink(Field),
    /// Symmetry bar: *Relink*, every field the copy on show had unlinked follows the group again.
    RelinkAll,
    /// The user confirmed changing the count although it drops the group's per-copy overrides.
    ConfirmCount,
    /// The user backed out of that count change.
    CancelCount,
    /// *Rejoin group* on a free part: choose the group (or take the only one).
    RejoinStart,
    /// The group a free part should rejoin was chosen.
    RejoinWith(PartId),
    /// Whose settings win in the pending rejoin.
    RejoinChoose(bowshock_model::Winner),
    /// Back out of the pending rejoin.
    RejoinCancel,
    /// The rocket's name (Rocket inspector).
    RocketName(String),
    /// The rocket's designer (Rocket inspector).
    RocketDesigner(String),
    /// The rocket's description (Rocket inspector).
    RocketDescription(String),
    /// The rocket's tags, comma-separated as typed (Rocket inspector).
    RocketTags(String),
    /// One publisher field of an assembly, as typed (Rocket inspector, assemblies only).
    Publisher(PublisherField, String),
    /// One of the stability thresholds (calibers), from the Rocket inspector's settings.
    Band(Band, f64),
    /// The Health section's *Turn off for this rocket*: this check no longer runs for this document.
    TurnOffCheck(bowshock_app_core::checks::Id),
    /// The Health section's *Restore*: this document follows the settings for this check again.
    RestoreCheck(bowshock_app_core::checks::Id),
    /// Cut this tube at this station (the fix for a stage with no joint).
    SplitTube(PartId, f64),
    /// Select this part (a link of the parts list of a pod).
    SelectPart(PartId),
    /// The assembly panel's *Ungroup*.
    Ungroup,
    /// A row of the assembly panel's parts: open that member on its own.
    Peek(PartId),
    /// A member's *Select the assembly*: back to the whole instance.
    SelectAssembly(PartId),
}

/// A field of the publisher section of an assembly's Rocket inspector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublisherField {
    /// Who makes it.
    Manufacturer,
    /// The manufacturer's part number.
    PartNumber,
    /// Where to buy it.
    Url,
    /// List price, US dollars.
    Price,
    /// Under what terms it may be shared.
    Licence,
    /// What it fits, comma-separated.
    Fits,
}

impl PublisherField {
    /// The key of this field's typing draft in [`State::drafts`].
    fn draft_key(self) -> &'static str {
        match self {
            PublisherField::Manufacturer => "publisher:manufacturer",
            PublisherField::PartNumber => "publisher:part_number",
            PublisherField::Url => "publisher:url",
            PublisherField::Price => "publisher:price",
            PublisherField::Licence => "publisher:licence",
            PublisherField::Fits => "publisher:fits",
        }
    }
}

/// A comma-separated list as typed: split on `,`, trimmed, empties dropped.
pub(crate) fn parse_list(text: &str) -> Vec<String> {
    text.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
}

/// Applies one publisher field's text to `rocket`'s vendor; an all-empty vendor is dropped.
fn apply_publisher(rocket: &mut Rocket, field: PublisherField, value: &str) {
    let vendor = rocket.info.vendor.get_or_insert_with(bowshock_model::Vendor::default);
    match field {
        PublisherField::Manufacturer => vendor.manufacturer = value.to_string(),
        PublisherField::PartNumber => vendor.part_number = value.to_string(),
        PublisherField::Url => vendor.url = value.to_string(),
        PublisherField::Licence => vendor.licence = value.to_string(),
        PublisherField::Fits => vendor.fits = parse_list(value),
        PublisherField::Price => {
            let value = value.trim();
            if value.is_empty() {
                vendor.price_usd = None;
            } else if let Ok(price) = value.parse::<f64>() {
                vendor.price_usd = Some(price);
            }
        }
    }
    if rocket.info.vendor.as_ref().is_some_and(bowshock_model::Vendor::is_empty) {
        rocket.info.vendor = None;
    }
}

/// The inspector's state: what is being typed or open, not the rocket.
#[derive(Default)]
pub struct State {
    /// The name being edited, and the selection it belongs to.
    pub renaming: Option<(Selection, String)>,
    /// The selection the overflow menu is open for.
    menu: Option<Selection>,
    /// The open section of each part type's accordion.
    pub accordion: Accordion,
    /// The disclosure rows (`Fillet`, `Tab`, `Shoulders`, ...) that are open.
    pub disclosed: Disclosed,
    /// The field whose *Unlink for this fin* / *Relink field* menu is open: the group, the copy and the field.
    pub field_menu: Option<(PartId, usize, Field)>,
    /// A count change the user must confirm because it would drop the group's per-copy overrides.
    pub confirm_count: Option<(PartId, u8)>,
    /// A free part choosing which group to rejoin.
    rejoin_picking: Option<PartId>,
    /// The dimension that was last limited, and why (shown under its field).
    pub limit: Option<(PartId, Dim, &'static str)>,
    /// What the user last typed in a field whose text is parsed (tags, publisher), so re-rendering from the parsed value
    /// doesn't eat a trailing comma or decimal point. Shown while it still parses to the stored value.
    pub drafts: std::collections::BTreeMap<&'static str, String>,
}

impl State {
    /// An empty inspector state.
    pub fn new() -> Self {
        State::default()
    }

    /// The edge the offset of part `id` is measured from (the part's own anchor; see [`Rocket::anchor_of`]).
    pub fn anchor(&self, rocket: &Rocket, id: PartId) -> Anchor {
        rocket.anchor_of(id).unwrap_or(Anchor::Top)
    }

    /// Opens what holds the field of `dim` on part `id` (its accordion section, or the disclosure row it sits behind), so a
    /// handle's double click can put the cursor in it.
    fn reveal_dim(&mut self, rocket: &Rocket, id: PartId, dim: Dim) {
        let key = part::accordion_key(rocket, id);
        let (section, disclosure) = match dim {
            Dim::Position | Dim::Angle | Dim::Cant => ("position", None),
            Dim::FilletRadius => ("geometry", Some("fillet")),
            Dim::ShoulderLength
            | Dim::ShoulderDiameter
            | Dim::ShoulderThickness
            | Dim::ForeShoulderLength
            | Dim::ForeShoulderDiameter
            | Dim::ForeShoulderThickness => ("geometry", Some("shoulders")),
            _ => ("geometry", None),
        };
        self.accordion.update(accordion::Message::Set { key, open: Some(section) });
        if let Some(d) = disclosure.filter(|d| !self.disclosed.is_open(d)) {
            self.disclosed.toggle(d);
        }
    }

    /// The stage (from 1) the motor mount `mount` belongs to.
    pub fn stage_of_mount(&self, rocket: &Rocket, mount: PartId) -> usize {
        rocket.stage_of(mount).unwrap_or(1)
    }

    /// Handles one of the inspector's messages. Edits go through `ctx.doc`.
    pub fn update(&mut self, message: Message, ctx: &mut BuildCtx<'_>) -> Task<Action<Message>> {
        // A member of an assembly is never edited through the inspector: only navigation and the rocket's own fields go through.
        if !assembly::allowed_on_member(&message) {
            let member = ctx.peeked().into_iter().chain(ctx.selected_parts()).find(|&id| ctx.is_member(id));
            if let Some(id) = member {
                crate::assembly::refuse_member(ctx, id);
                return Task::none();
            }
        }
        if formulas::handles(&message) {
            return formulas::update(message, ctx);
        }
        // With several parts selected, edits of what they share go to every one; the single-part messages mean nothing.
        if ctx.is_multi() && multi::handles(&message) {
            if !ctx.doc.dragging() && !ctx.drag.active() {
                multi::update(ctx, message);
            }
            return Task::none();
        }
        // The unlink menu, a pending count change and the rejoin picker belong to the interaction that opened them.
        if !matches!(message, Message::FieldMenu(_)) {
            self.field_menu = None;
        }
        if !matches!(message, Message::Count(_) | Message::ConfirmCount | Message::NextInstance | Message::Noop) {
            self.confirm_count = None;
        }
        if !matches!(message, Message::RejoinStart | Message::RejoinWith(_) | Message::NextInstance | Message::Noop) {
            self.rejoin_picking = None;
        }
        // Nothing edits the rocket while a drag has it open.
        let editing = !ctx.doc.dragging() && !ctx.drag.active();
        match message {
            Message::Noop => {}
            Message::Focus(dim) => {
                let key = match ctx.selection {
                    Selection::Part(id) if Some(Field::Dim(dim)) == part::first_field(ctx.doc.rocket(), id) => INSPECTOR_FIRST_FIELD.to_string(),
                    Selection::Part(id) if dim == Dim::Diameter && part::first_field(ctx.doc.rocket(), id) == Some(Field::AutoDiameter) => {
                        INSPECTOR_FIRST_FIELD.to_string()
                    }
                    _ => edit::focus_key(dim),
                };
                if let Selection::Part(id) = ctx.selection {
                    self.reveal_dim(ctx.doc.rocket(), id, dim);
                }
                return Task::batch([iced::widget::operation::focus(iced::widget::Id::from(key.clone())), reveal::reveal(key)]);
            }
            Message::Ungroup => return Task::done(Action::Request(Request::Ungroup)),
            Message::Peek(id) => ctx.peek_one(id),
            Message::SelectAssembly(id) => ctx.select_one(Some(id)),
            Message::StartRename => {
                let instance_name = ctx.selected_instance().and_then(|i| instance_name(ctx, i));
                let name = match ctx.selection {
                    Selection::Part(_) if instance_name.is_some() => instance_name,
                    Selection::Part(id) => ctx.doc.rocket().part_label(id),
                    Selection::None | Selection::Separation(_) => None,
                };
                if let Some(name) = name {
                    self.renaming = Some((ctx.selection, name));
                    // The field does not exist until the view is rebuilt: select its text one message later.
                    return iced::widget::operation::focus(RENAME_ID).chain(Task::done(Action::Own(Message::SelectRename)));
                }
            }
            Message::SelectRename => return iced::widget::operation::text_input::select_all(RENAME_ID),
            Message::RenameInput(text) => {
                if let Some((_, buffer)) = &mut self.renaming {
                    *buffer = text;
                }
            }
            Message::RenameCancel => self.renaming = None,
            Message::RenameCommit => {
                if let Some((selection, name)) = self.renaming.take() {
                    let name = name.trim().to_string();
                    let identity = ctx.selected_instance().and_then(|i| ctx.doc.rocket().instance(i)).map(|i| i.assembly.clone());
                    match selection {
                        Selection::Part(id) if identity.is_some() && editing => {
                            if let Some(identity) = identity {
                                crate::assembly::rename(ctx, &identity, &name);
                            }
                            let _ = id;
                        }
                        Selection::Part(id) if ctx.is_member(id) => {
                            crate::assembly::refuse_member(ctx, id);
                        }
                        Selection::Part(id) if editing => {
                            let kind_name = ctx.doc.rocket().part_kind_label(id).map(str::to_string);
                            let name = (!name.is_empty() && Some(&name) != kind_name.as_ref()).then_some(name);
                            ctx.doc.edit("Rename part", |r| r.set_name(id, name));
                        }
                        _ => {}
                    }
                }
            }
            Message::MenuOpen(open) => self.menu = open.then_some(ctx.selection),
            Message::Section(message) => self.accordion.update(message),
            Message::Disclose(key) => self.disclosed.toggle(key),
            Message::RevealMotor => {
                if let Selection::Part(id) = ctx.selection {
                    let key = part::accordion_key(ctx.doc.rocket(), id);
                    self.accordion.update(accordion::Message::Set { key, open: Some("geometry") });
                }
                if !self.disclosed.is_open("motor") {
                    self.disclosed.toggle("motor");
                }
            }
            Message::NextInstance => {
                if let Selection::Part(id) = ctx.selection {
                    let next = ctx.symmetry.copy_in(ctx.doc.rocket(), id) + 1;
                    ctx.symmetry.instance = Some((id, next));
                }
            }
            Message::Anchor(anchor) => {
                if let (Selection::Part(id), true) = (ctx.selection, editing) {
                    ctx.doc.edit("Change anchor", |r| r.set_anchor(id, anchor));
                }
            }
            Message::SelectPart(id) => {
                ctx.select_one(Some(id));
                ctx.symmetry.instance = None;
            }
            Message::Delete => {
                self.menu = None;
                return Task::done(Action::Request(Request::Delete));
            }
            Message::ScaleRocket => {
                self.menu = None;
                return Task::done(Action::Request(Request::ScaleOpenWhole));
            }
            Message::OutlineFromImage => {
                if let Selection::Part(id) = ctx.selection {
                    return app::dialogs::pick_bytes("Fin outline from image", ("Image", &["png", "jpg", "jpeg"]), move |res| {
                        let res = res.map(|r| r.map_err(|e| format!("Could not read the image: {e}")));
                        Action::Own(Message::FinImage(id, res))
                    });
                }
            }
            Message::FinImage(id, Some(bytes)) => {
                let fin = ctx.doc.rocket().radial(id).filter(|r| r.kind.is_fin()).map(|r| (r.kind.extent(), r.kind.thickness().unwrap_or(0.003), r.count));
                if let Some((root, thickness, count)) = fin {
                    match bytes.and_then(|b| crate::build::fin_trace::trace(&b, root)) {
                        Ok(points) => {
                            let n = points.len();
                            let kind = bowshock_model::RadialKind::FreeformFin { points, thickness };
                            if ctx.doc.edit("Fin from image", |r| r.set_radial(id, kind, count)) {
                                ctx.notify(format!("Fin outline traced from the image ({n} points)"));
                            } else {
                                ctx.notify("The traced outline could not be applied");
                            }
                        }
                        Err(e) => ctx.notify(e),
                    }
                }
            }
            Message::FinImage(_, None) => {}
            _ if !editing => {}
            Message::Edit(field, value, live) => self.edit_field(ctx, field, value, live),
            Message::RocketName(name) => {
                ctx.doc.edit_merging("Rename rocket", "rocket:name", |r| r.name = name);
            }
            Message::RocketDesigner(designer) => {
                ctx.doc.edit_merging("Edit designer", "rocket:designer", |r| r.designer = designer);
            }
            Message::RocketDescription(description) => {
                ctx.doc.edit_merging("Edit description", "rocket:description", |r| r.info.description = description);
            }
            Message::RocketTags(text) => {
                let tags = parse_list(&text);
                self.drafts.insert("rocket:tags", text);
                ctx.doc.edit_merging("Edit tags", "rocket:tags", |r| r.info.tags = tags);
            }
            Message::Publisher(field, text) => {
                self.drafts.insert(field.draft_key(), text.clone());
                ctx.doc.edit_merging("Edit publisher", "rocket:publisher", |r| apply_publisher(r, field, &text));
            }
            Message::Band(band, value) => {
                ctx.doc.edit_merging("Edit stability limit", "rocket:bands", |r| {
                    let mut bands = r.stability_bands();
                    match band {
                        Band::Marginal => bands.marginal = value,
                        Band::Stable => bands.stable = value,
                        Band::Over => bands.over = value,
                    }
                    r.set_stability_bands(bands);
                });
            }
            Message::TurnOffCheck(id) => ctx.set_check_stance(id, bowshock_app_core::checks::Stance::Off),
            Message::RestoreCheck(id) => ctx.override_check(id, None),
            Message::SplitTube(tube, station) => {
                if ctx.doc.edit("Split tube", |r| r.split_tube(tube, station)).is_err() {
                    ctx.notify("Could not split the tube there");
                }
            }
            Message::TiltLockout(stage, on) => {
                let lockout = on.then_some(edit::DEFAULT_TILT_LOCKOUT);
                ctx.doc.edit("Set tilt lockout", |r| edit::set_tilt_lockout(r, stage, lockout));
            }
            Message::StageOn(stage, kind, on) => {
                ctx.doc.edit("Set staging trigger", |r| edit::set_stage_on(r, stage, kind, on));
            }
            Message::SeparationJoint(stage, joint) => {
                ctx.doc.edit("Move separation", |r| r.set_separation_joint(stage, joint));
            }
            Message::JointTether(aft, tethered) => {
                ctx.doc.edit("Set tether", |r| r.set_joint_tethered(aft, tethered));
            }
            Message::JointSeparation(aft, event) => {
                ctx.doc.edit("Set joint separation", |r| r.set_joint_separation(aft, event));
            }
            Message::Charge(id, change, live) => {
                ejection::edit(ctx, id, change, live);
            }
            Message::OpenChooser => return Task::done(Action::Request(Request::ChromeEditConfig(ctx.doc.rocket().active_config_id()))),
            Message::OpenGroundTests => return Task::done(Action::Request(Request::GroundTestsShow)),
            Message::Vent(id, change, live) => {
                let apply = |r: &mut Rocket| r.set_vent(id, change.apply(r.vent(id)));
                if live {
                    ctx.doc.edit_merging(change.undo_label(), &format!("vent:{id}:{}", change.key()), apply);
                } else {
                    ctx.doc.edit(change.undo_label(), apply);
                }
            }
            Message::AddCharge(device) => {
                if let Some(id) = ctx.doc.edit("Add ejection charge", |r| ejection::add_charge(r, device)) {
                    ctx.selection = Selection::Part(id);
                }
            }
            Message::Note(note) => {
                if let Selection::Part(id) = ctx.selection {
                    ctx.doc.edit_merging("Edit note", &format!("note:{id}"), |r| r.set_note(id, &note));
                }
            }
            message => {
                if let Selection::Part(id) = ctx.selection {
                    self.edit_part(ctx, id, message);
                }
            }
        }
        Task::none()
    }

    /// A numeric field changed.
    fn edit_field(&mut self, ctx: &mut Ctx, field: Field, value: f64, live: bool) {
        let label = field.undo_label();
        match ctx.selection {
            Selection::Part(selected) => {
                // The Bay section on a switch band edits the bay coupler in it.
                let id = match field {
                    Field::Dim(dim) if dim.is_bay() => bay::target(ctx.doc.rocket(), selected),
                    Field::BandLength => bay::target(ctx.doc.rocket(), selected),
                    _ => selected,
                };
                let mut value = value;
                if field == Field::Dim(Dim::Position) {
                    if let Some((_, parent_length, extent, _)) = part::placement(ctx.doc.rocket(), id) {
                        value = self.anchor(ctx.doc.rocket(), id).offset(value, extent, parent_length);
                    }
                }
                let copy = ctx.symmetry.copy_in(ctx.doc.rocket(), id);
                let key = format!("inspect:{id}:{copy}:{field:?}");
                // Typing a plain number into a formula field replaces the formula, in the same undo step.
                let apply = |r: &mut Rocket| {
                    if let Field::Dim(dim) = field {
                        r.clear_formula(id, dim);
                    }
                    edit::apply_copy(r, id, copy, field, value)
                };
                ctx.refs.error = None;
                let applied = if live { ctx.doc.edit_merging(&label, &key, apply) } else { ctx.doc.edit(&label, apply) };
                self.limit = match (field, applied.limited) {
                    (Field::Dim(dim), Some(why)) => Some((id, dim, why)),
                    _ => None,
                };
            }
            Selection::Separation(_) => {
                // Staging timing is stored per configuration; the field names its stage.
                let key = format!("inspect:separation:{field:?}");
                let apply = |r: &mut Rocket| edit::apply(r, 0, field, value);
                if live {
                    ctx.doc.edit_merging(&label, &key, apply);
                } else {
                    ctx.doc.edit(&label, apply);
                }
            }
            Selection::None => {}
        }
    }

    /// Everything that edits the selected part with a single call.
    fn edit_part(&mut self, ctx: &mut Ctx, id: PartId, message: Message) {
        let rocket = ctx.doc.rocket();
        let instance = ctx.symmetry.copy_in(rocket, id);
        match message {
            Message::ResetAuto(Field::ShippedDelay) => {
                let config = rocket.active_config_id();
                ctx.doc.edit("Auto supplied delay", |r| r.set_motor_shipped(config, id, None).is_ok());
            }
            Message::ResetAuto(Field::Dim(Dim::InnerDiameter)) => {
                ctx.doc.edit("Auto inner diameter", |r| edit::reset_inner_diameter(r, id));
            }
            Message::ResetAuto(Field::Dim(Dim::CupDepth)) => {
                ctx.doc.edit("Auto cup depth", |r| edit::reset_cup_depth(r, id));
            }
            Message::ResetAuto(Field::Dim(d @ (Dim::ShoulderDiameter | Dim::ForeShoulderDiameter))) => {
                ctx.doc.edit("Auto shoulder diameter", |r| r.reset_shoulder_diameter(id, d == Dim::ShoulderDiameter));
            }
            Message::ResetAuto(_) => {
                ctx.doc.edit("Auto diameter", |r| edit::set_auto_diameter(r, id, None));
            }
            Message::Count(count) => {
                // Re-spacing a group loses its per-copy overrides: ask before throwing them away.
                if rocket.radial(id).is_some_and(|r| r.count != count && r.has_overrides()) {
                    self.confirm_count = Some((id, count));
                } else {
                    ctx.doc.edit(count_label(rocket, id), |r| edit::set_count(r, id, count));
                }
            }
            Message::CrossSection(section) => {
                ctx.doc.edit("Set cross-section", |r| r.set_fin_section(id, section));
            }
            Message::Planform(planform) => {
                ctx.doc.edit("Set planform", |r| edit::set_planform(r, id, planform));
            }
            Message::NoseShape(shape) => {
                ctx.doc.edit("Set nose shape", |r| edit::set_nose_shape(r, id, shape));
            }
            Message::Role(role) => {
                ctx.doc.edit("Set role", |r| edit::set_role(r, id, role));
            }
            Message::Material(material) => {
                ctx.doc.edit("Set material", |r| r.set_material(id, material));
            }
            Message::FilletShape(shape) => {
                ctx.doc.edit("Set fillet shape", |r| r.set_fillet_shape(id, shape));
            }
            Message::FilletMaterial(material) => {
                ctx.doc.edit("Set fillet material", |r| r.set_fillet_material(id, material));
            }
            Message::TipToTip(on) => {
                ctx.doc.edit("Set tip-to-tip fins", |r| r.set_fin_tip_to_tip(id, on));
            }
            Message::OpenAft(on) => {
                ctx.doc.edit("Set open aft end", |r| r.set_open_aft(id, on));
            }
            Message::TabOn(on) => {
                if on {
                    ctx.doc.edit("Add fin tab", |r| r.add_fin_tab(id));
                } else {
                    ctx.doc.edit("Remove fin tab", |r| r.set_fin_tab(id, None));
                }
            }
            Message::TabToMotor => {
                ctx.doc.edit("Reach tab to motor mount", |r| r.set_fin_tab_to_motor_mount(id));
            }
            Message::StartOverride(Field::ShearModulus) => {
                let g = rocket.radial(id).map_or(0.0, |r| r.material_shear().0);
                ctx.doc.edit("Override shear modulus", |r| r.set_fin_shear_modulus(id, Some(g)));
            }
            Message::ClearOverride(Field::ShearModulus) => {
                ctx.doc.edit("Clear shear modulus override", |r| r.set_fin_shear_modulus(id, None));
            }
            Message::LineMaterial(material) => {
                ctx.doc.edit("Set line material", |r| edit::set_line_material(r, id, material));
            }
            Message::Finish(finish) => {
                ctx.doc.edit("Set finish", |r| r.set_finish(id, finish));
            }
            Message::DeviceJoint(choice) => {
                ctx.doc.edit("Set opened joint", |r| r.set_device_joint(id, choice));
            }
            Message::DeviceHangsFrom(anchor) => {
                ctx.doc.edit("Set hangs from", |r| r.set_device_hangs_from(id, anchor));
            }
            Message::Trigger(trigger) => {
                ctx.doc.edit("Set deployment", |r| edit::set_trigger(r, id, trigger));
            }
            Message::Bay(change) => {
                let target = bay::target(ctx.doc.rocket(), id);
                ctx.doc.edit(change.undo_label(), |r| change.apply(r, target));
            }
            Message::Disc(change) => {
                ctx.doc.edit(change.undo_label(), |r| change.apply(r, id));
            }
            Message::MotorMount(mount) => {
                ctx.doc.edit("Set motor mount", |r| edit::set_motor_mount(r, id, mount));
            }
            Message::ClusterLayout(layout) => {
                let label = if layout.is_some() { "Set motor cluster" } else { "Remove motor cluster" };
                ctx.doc.edit(label, |r| edit::set_cluster_layout(r, id, layout));
            }
            Message::UseDelay(delay) => {
                let config = ctx.doc.rocket().active_config_id();
                ctx.doc.edit("Set ejection delay", |r| r.set_motor_delay(config, id, delay.max(0.0)).is_ok());
            }
            Message::Drill(shipped, fires) => {
                let config = ctx.doc.rocket().active_config_id();
                ctx.doc.edit("Drill ejection delay", |r| {
                    r.set_motor_shipped(config, id, Some(shipped)).is_ok() && r.set_motor_delay(config, id, fires.max(0.0)).is_ok()
                });
            }
            Message::Plug(plugged) => {
                ctx.doc.edit("Set ejection charge", |r| edit::set_plugged(r, id, plugged));
            }
            Message::StartOverride(Field::MassOverride) => {
                // A pod part's mass is every copy's; its override is per copy.
                let copies = f64::from(rocket.pod_of(id).map_or(1, |pod| pod.count.max(1)));
                let computed = rocket.component_mass(id).map_or(0.0, |m| m.mass) / copies;
                ctx.doc.edit("Override mass", |r| r.set_mass_override(id, Some(computed)));
            }
            Message::StartOverride(Field::CdOverride) => {
                let cd = edit::computed_cd(rocket, ctx.physics.motors(), id).unwrap_or(0.5);
                ctx.doc.edit("Override drag", |r| r.set_cd_override(id, Some(cd)));
            }
            Message::StartOverride(_) => {
                let cg = rocket.component_mass(id).zip(rocket.part_station(id)).map_or(0.0, |(m, station)| (m.cg - station).max(0.0));
                ctx.doc.edit("Override CG", |r| r.set_cg_override(id, Some(cg)));
            }
            Message::ClearOverride(Field::MassOverride) => {
                ctx.doc.edit("Clear mass override", |r| r.set_mass_override(id, None));
            }
            Message::ClearOverride(Field::CdOverride) => {
                ctx.doc.edit("Clear drag override", |r| r.set_cd_override(id, None));
            }
            Message::ClearOverride(_) => {
                ctx.doc.edit("Clear CG override", |r| r.set_cg_override(id, None));
            }
            Message::Duplicate => {
                self.menu = None;
                if let Some(new) = ctx.doc.edit("Duplicate part", |r| edit::duplicate(r, id)) {
                    ctx.selection = Selection::Part(new);
                }
            }
            Message::Detach => {
                self.menu = None;
                if let Some(new) = ctx.doc.edit("Detach fin", |r| r.detach_radial(id, instance).ok()) {
                    ctx.selection = Selection::Part(new);
                    ctx.symmetry.instance = None;
                }
            }
            Message::SplitAll => {
                self.menu = None;
                ctx.doc.edit("Split all fins", |r| r.split_all_radial(id).ok());
                ctx.symmetry.instance = None;
            }
            Message::FieldMenu(field) => {
                let open = (id, instance, field);
                self.field_menu = if self.field_menu == Some(open) { None } else { Some(open) };
            }
            Message::Unlink(Field::Dim(dim)) => {
                if let Some(field) = RadialField::of_dim(dim) {
                    let letter = bowshock_model::instance_letter(ctx.doc.rocket().radial(id).map_or(instance, |r| r.copy_index(instance)));
                    let label = format!("Unlink {} of fin {letter}", field.name());
                    ctx.doc.edit(&label, |r| r.unlink_field(id, instance, field));
                }
            }
            Message::Relink(Field::Dim(dim)) => {
                if let Some(field) = RadialField::of_dim(dim) {
                    let letter = bowshock_model::instance_letter(ctx.doc.rocket().radial(id).map_or(instance, |r| r.copy_index(instance)));
                    let label = format!("Relink {} of fin {letter}", field.name());
                    ctx.doc.edit(&label, |r| r.relink_field(id, instance, field));
                }
            }
            Message::RelinkAll => {
                let letter = bowshock_model::instance_letter(ctx.doc.rocket().radial(id).map_or(instance, |r| r.copy_index(instance)));
                let label = format!("Relink fin {letter}");
                ctx.doc.edit(&label, |r| r.relink_copy(id, instance));
            }
            Message::ConfirmCount => {
                if let Some((_, count)) = self.confirm_count.take().filter(|(part, _)| *part == id) {
                    ctx.doc.edit(count_label(rocket, id), |r| edit::set_count(r, id, count));
                }
            }
            Message::CancelCount => self.confirm_count = None,
            Message::RejoinStart => match rocket.rejoin_candidates(id).as_slice() {
                [] => ctx.notify("No group of the same kind to rejoin"),
                [group] => ctx.symmetry.rejoin = Some(Rejoin { part: id, group: *group }),
                _ => self.rejoin_picking = Some(id),
            },
            Message::RejoinWith(group) => {
                self.rejoin_picking = None;
                if rocket.can_rejoin(id, group) {
                    ctx.symmetry.rejoin = Some(Rejoin { part: id, group });
                }
            }
            Message::RejoinCancel => {
                self.rejoin_picking = None;
                ctx.symmetry.rejoin = None;
            }
            Message::RejoinChoose(winner) => {
                if let Some(join) = ctx.symmetry.rejoin.take().filter(|j| j.part == id) {
                    if ctx.doc.edit("Rejoin group", |r| r.rejoin_radial(join.part, join.group, winner).is_ok()) {
                        ctx.selection = Selection::Part(join.group);
                        ctx.symmetry.instance = None;
                    }
                }
            }
            _ => {}
        }
    }

    /// The shortcut `key` maps to while the inspector is on screen, if any. Only called for keys no widget handled.
    pub fn on_key(&self, key: &keyboard::Key, _modifiers: keyboard::Modifiers, ctx: &Ctx) -> Option<Message> {
        match key {
            keyboard::Key::Named(keyboard::key::Named::Escape) if self.renaming.is_some() => Some(Message::RenameCancel),
            keyboard::Key::Named(keyboard::key::Named::Escape) if self.menu.is_some() => Some(Message::MenuOpen(false)),
            keyboard::Key::Named(keyboard::key::Named::Escape) if self.field_menu.is_some() => Some(Message::Noop),
            keyboard::Key::Named(keyboard::key::Named::Escape) if self.confirm_count.is_some() => Some(Message::CancelCount),
            keyboard::Key::Named(keyboard::key::Named::Escape) if self.rejoin_picking.is_some() || ctx.symmetry.rejoin.is_some() => Some(Message::RejoinCancel),
            _ => None,
        }
    }

    /// The inspector pane.
    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let rocket = ctx.doc.rocket();
        let selection = match ctx.selection {
            Selection::Part(id) if rocket.kind_of(id).is_none() => Selection::None,
            other => other,
        };
        let (header, sections, bar) = match selection {
            Selection::Part(id) if ctx.selected_instance().is_some() => {
                let instance = ctx.selected_instance().unwrap_or_default();
                (self.instance_header(ctx, id, instance), assembly::instance_sections(ctx, instance), None)
            }
            Selection::Part(id) if ctx.peeked().is_some() || (!ctx.is_multi() && ctx.is_member(id)) => {
                (self.part_header(ctx, id), assembly::member_sections(ctx, id), None)
            }
            Selection::Part(_) if ctx.is_multi() && ctx.selection_has_member() => {
                let ids = ctx.selected_parts();
                (self.simple_header(format!("{} parts", ids.len()), None), assembly::mixed_sections(ctx), None)
            }
            Selection::Part(_) if ctx.is_multi() => {
                let (header, sections) = multi::view(ctx, self, self.menu == Some(selection));
                (header, sections, None)
            }
            Selection::Part(id) => self.part_view(ctx, id),
            Selection::Separation(n) => match separation::view(ctx, n) {
                Some((title, station, sections)) => (self.simple_header(title, Some(station)), sections, None),
                None => self.rocket_view(ctx),
            },
            Selection::None => self.rocket_view(ctx),
        };
        let mut cells: Vec<Element<'a, Message>> = vec![header, rule()];
        if let Some(bar) = bar {
            cells.push(bar);
            cells.push(rule());
        }
        cells.push(scrollable(column(sections)).id(reveal::SCROLL_ID).direction(theme::thin_scrollbar()).style(theme::scroll).width(Fill).height(Fill).boxed());
        let body = column(cells);
        let panel = container(body).width(Fill).height(Fill).style(theme::panel);

        match (&self.menu, selection) {
            (Some(Selection::None), Selection::None) => {
                let backdrop = mouse_area(Space::new().width(Fill).height(Fill)).interaction(iced::mouse::Interaction::Idle).on_press(Message::MenuOpen(false));
                let items: Vec<Element<'a, Message>> = vec![button("Scale rocket…", Weight::Ghost).width(Fill).on_press(Message::ScaleRocket).into()];
                let menu = container(container(column(items).width(150)).style(theme::overlay))
                    .padding(iced::Padding { top: HEADER_H - 6.0, right: SPACE_2, bottom: 0.0, left: 0.0 })
                    .align_right(Fill);
                stack![panel, backdrop, menu].boxed()
            }
            (Some(open), now) if *open == now && matches!(now, Selection::Part(_)) => {
                let backdrop = mouse_area(Space::new().width(Fill).height(Fill)).interaction(iced::mouse::Interaction::Idle).on_press(Message::MenuOpen(false));
                let can_copy =
                    matches!(now, Selection::Part(id) if rocket.part(id).is_none_or(|p| !matches!(p.kind, bowshock_model::PartKind::NoseCone { .. })));
                let mut items: Vec<Element<'a, Message>> = Vec::new();
                // A linked group's Detach and Split all live here, not in a bar of their own.
                if let Selection::Part(id) = now {
                    let group = rocket.radial(id).filter(|r| r.count > 1 && !r.kind.is_pod() && !ctx.is_multi());
                    if let Some(r) = group {
                        if r.overridden_fields(ctx.symmetry.copy_in(rocket, id)).is_empty() {
                            items.push(button("Detach this copy", Weight::Ghost).width(Fill).on_press(Message::Detach).into());
                        }
                        items.push(button("Split all", Weight::Ghost).width(Fill).on_press(Message::SplitAll).into());
                    }
                }
                if can_copy && !ctx.is_multi() {
                    items.push(button("Duplicate", Weight::Ghost).width(Fill).on_press(Message::Duplicate).into());
                }
                items.push(button("Delete", Weight::Ghost).width(Fill).on_press(Message::Delete).into());
                let menu = container(container(column(items).width(150)).style(theme::overlay))
                    .padding(iced::Padding { top: HEADER_H - 6.0, right: SPACE_2, bottom: 0.0, left: 0.0 })
                    .align_right(Fill);
                stack![panel, backdrop, menu].boxed()
            }
            _ => panel.boxed(),
        }
    }

    fn simple_header<'a>(&'a self, title: String, tag: Option<String>) -> Element<'a, Message> {
        let mut cells: Vec<Element<'a, Message>> =
            vec![text(title).font(SANS_SEMIBOLD).size(type_scale::UI_TITLE.size).style(theme::ink).boxed(), Space::new().width(Fill).boxed()];
        if let Some(tag) = tag {
            cells.push(text(tag).font(MONO).size(12.5).style(theme::muted).boxed());
        }
        container(row(cells).align_y(iced::Center)).padding([0.0, SPACE_3]).height(HEADER_H).center_y(HEADER_H).boxed()
    }

    /// The Rocket inspector: header and sections.
    fn rocket_view<'a>(&'a self, ctx: &'a Ctx) -> (Element<'a, Message>, Vec<Element<'a, Message>>, Option<Element<'a, Message>>) {
        let (title, sections) = rocket_view::view(ctx, self);
        // Read only: the top bar's title is the one place the rocket is renamed.
        let title: Element<'a, Message> =
            text(title).font(SANS_SEMIBOLD).size(type_scale::UI_TITLE.size).style(theme::ink).wrapping(text::Wrapping::None).boxed();
        let more: Element<'a, Message> = more_button(Message::MenuOpen(self.menu != Some(Selection::None)));
        let header = container(
            row![
                silhouette::rocket_silhouette(ctx.doc.rocket()),
                title,
                Space::new().width(Fill),
                text("ROCKET").font(MONO).size(10.5).style(theme::faint),
                more
            ]
            .spacing(SPACE_2)
            .align_y(iced::Center),
        )
        .padding([0.0, SPACE_3])
        .height(HEADER_H)
        .center_y(HEADER_H)
        .boxed();
        (header, sections, None)
    }

    /// The header of an assembly instance: its silhouettes, the definition's name (inline rename) and `ASSEMBLY`.
    fn instance_header<'a>(&'a self, ctx: &'a Ctx, id: PartId, instance: bowshock_model::InstanceId) -> Element<'a, Message> {
        let rocket = ctx.doc.rocket();
        let name: Element<'a, Message> = match &self.renaming {
            Some((Selection::Part(p), buffer)) if *p == id => self.rename_field(buffer),
            _ => {
                let title = instance_name(ctx, instance).unwrap_or_else(|| "Assembly".to_string());
                let name = rename_title(text(title).font(SANS_SEMIBOLD).size(type_scale::UI_TITLE.size).style(theme::ink).boxed());
                row![name, pencil()].spacing(2).align_y(iced::Center).boxed()
            }
        };
        let renaming = matches!(&self.renaming, Some((Selection::Part(p), _)) if *p == id);
        let mut cells: Vec<Element<'a, Message>> = vec![assembly::silhouettes(rocket, &rocket.members(instance)), name];
        if !renaming {
            cells.push(Space::new().width(Fill).boxed());
            cells.push(text("ASSEMBLY").font(MONO).size(10.5).style(theme::faint).boxed());
        }
        container(row(cells).spacing(SPACE_2).align_y(iced::Center)).padding([0.0, SPACE_2 + 2.0]).height(HEADER_H).center_y(HEADER_H).boxed()
    }

    fn rename_field<'a>(&'a self, buffer: &'a str) -> Element<'a, Message> {
        text_input("Name", buffer)
            .id(RENAME_ID)
            .on_input(Message::RenameInput)
            .on_submit(Message::RenameCommit)
            .size(type_scale::UI_TITLE.size)
            .font(SANS_SEMIBOLD)
            .padding([2.0, SPACE_2])
            .style(theme::input)
            .width(Length::Fill)
            .boxed()
    }

    /// The header, sections and symmetry bar of the selected part.
    fn part_view<'a>(&'a self, ctx: &'a Ctx, id: PartId) -> (Element<'a, Message>, Vec<Element<'a, Message>>, Option<Element<'a, Message>>) {
        let rocket = ctx.doc.rocket();
        let flight = match rocket.kind_of(id) {
            Some(PartRef::Radial(r)) if r.kind.is_fin() => self.flight_for(ctx),
            Some(PartRef::Internal(p)) if p.kind.is_motor_mount() => self.flight_for(ctx),
            Some(PartRef::Internal(p))
                if matches!(
                    p.kind,
                    bowshock_model::InternalKind::Parachute { .. }
                        | bowshock_model::InternalKind::Streamer { .. }
                        | bowshock_model::InternalKind::EjectionCharge { .. }
                ) =>
            {
                self.flight_for(ctx)
            }
            _ => None,
        };
        let limit = self.limit.filter(|(part, ..)| *part == id).map(|(_, dim, why)| (dim, why));
        let link = symmetry::Link::of(self, ctx, rocket, id);
        let copy = ctx.symmetry.copy_in(rocket, id);
        let params = Params { form: Form { ctx, limit, first: part::first_field(rocket, id) }, state: self, rocket, id, flight, link, copy };
        let sections = part::view(&params);
        let bar = symmetry::bar(self, ctx, id);
        (self.part_header(ctx, id), sections, bar)
    }

    /// The flight the health chips judge against (the one the physics cache holds for this revision).
    fn flight_for(&self, ctx: &Ctx) -> Option<std::rc::Rc<bowshock_app_core::health::Flight>> {
        ctx.physics.flight()
    }

    fn part_header<'a>(&'a self, ctx: &'a Ctx, id: PartId) -> Element<'a, Message> {
        let rocket = ctx.doc.rocket();
        if rocket.kind_of(id).is_none() {
            return self.simple_header("Rocket".into(), None);
        }
        let name: Element<'a, Message> = match &self.renaming {
            Some((Selection::Part(p), buffer)) if *p == id => self.rename_field(buffer),
            _ => {
                let mut cells: Vec<Element<'a, Message>> = vec![rename_title(
                    text(rocket.part_label(id).unwrap_or_default()).font(SANS_SEMIBOLD).size(type_scale::UI_TITLE.size).style(theme::ink).boxed(),
                )];
                if let Some(r) = rocket.radial(id).filter(|r| r.count > 1 && !r.kind.is_pod()) {
                    // A group that lost a copy names the letters it has left (`Fin set ×2 · A, C`); else the copy on show.
                    let left = crate::build::lanes::remaining_copies(r);
                    let label = match left.trim().strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
                        Some(letters) => format!(" ×{} · {letters}", r.count),
                        None => format!(" · {}", bowshock_model::instance_letter(r.copy_index(ctx.symmetry.copy_in(rocket, id)))),
                    };
                    let tag = text(label).font(SANS_SEMIBOLD).size(type_scale::UI_TITLE.size).style(theme::ink);
                    let tag = mouse_area(tag).on_press(Message::NextInstance).interaction(mouse::Interaction::Pointer).boxed();
                    cells.push(bowshock_ui::widgets::tip::hover(tag, "The copy shown here, and in the viewport's handles. Click for the next one."));
                }
                row![row(cells).align_y(iced::Center), pencil()].spacing(2).align_y(iced::Center).boxed()
            }
        };
        let renaming = matches!(&self.renaming, Some((Selection::Part(p), _)) if *p == id);
        let mut cells: Vec<Element<'a, Message>> = vec![silhouette::silhouette(rocket, id), name];
        if !renaming {
            cells.push(Space::new().width(Fill).boxed());
        }
        if let Some(subtype) = subtype(rocket, id) {
            cells.push(container(subtype).width(SUBTYPE_W).boxed());
        }
        cells.push(more_button(Message::MenuOpen(self.menu != Some(Selection::Part(id)))));
        container(row(cells).spacing(SPACE_2).align_y(iced::Center)).padding([0.0, SPACE_2 + 2.0]).height(HEADER_H).center_y(HEADER_H).boxed()
    }
}

/// The header's sub-type select: a nose's shape family, a fin's planform, a mass component's role.
/// The undo label of a count change: what the part is, so the history reads it.
fn count_label(rocket: &Rocket, id: PartId) -> &'static str {
    if rocket.is_pod(id) {
        "Set pod count"
    } else {
        "Set fin count"
    }
}

fn subtype<'a>(rocket: &Rocket, id: PartId) -> Option<Element<'a, Message>> {
    match rocket.kind_of(id)? {
        PartRef::Axial(p) => match p.kind {
            bowshock_model::PartKind::NoseCone { shape, .. } => {
                let options: Vec<(NoseShape, String)> = NoseShape::LIST.iter().map(|s| (*s, s.name().to_string())).collect();
                let current = NoseShape::LIST.iter().find(|s| discriminant(*s) == discriminant(&shape)).copied().unwrap_or(shape);
                Some(choose(options, &current, Message::NoseShape))
            }
            _ => None,
        },
        PartRef::Radial(r) => {
            let planform = r.kind.fin_planform()?;
            let options: Vec<(FinPlanform, String)> = FinPlanform::ALL.iter().map(|p| (*p, p.name().to_string())).collect();
            Some(choose(options, &planform, Message::Planform))
        }
        PartRef::Internal(p) => match p.kind {
            bowshock_model::InternalKind::MassComponent { role, .. } => Some(choose(part::role_options(), &role, Message::Role)),
            _ => None,
        },
    }
}

/// The name of the definition `instance` is a use of.
fn instance_name(ctx: &Ctx, instance: bowshock_model::InstanceId) -> Option<String> {
    let rocket = ctx.doc.rocket();
    rocket.assembly(&rocket.instance(instance)?.assembly).map(|d| d.name.clone())
}

/// The title text as a click target: one click starts the inline rename (the text cursor says it is editable).
fn rename_title<'a>(name: Element<'a, Message>) -> Element<'a, Message> {
    mouse_area(name).on_press(Message::StartRename).interaction(mouse::Interaction::Text).boxed()
}

/// The pencil beside a title: the visible way to start the rename.
fn pencil<'a>() -> Element<'a, Message> {
    let button = icon_button(Mark::Pencil, "Rename").shortcut("F2").on_press(Message::StartRename).width(24);
    container(Element::from(button)).id(iced::widget::Id::new("inspector-pencil")).boxed()
}

/// The header's `…` button (drive target `#inspector-more`).
pub(super) fn more_button<'a>(on_press: Message) -> Element<'a, Message> {
    container(Element::from(icon_button(Mark::Ellipsis, "More").on_press(on_press))).id(iced::widget::Id::new("inspector-more")).boxed()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drag::Drags;

    fn send(state: &mut State, ctx: &mut Ctx, message: Message) {
        let mut drag = Drags::default();
        let _ = state.update(message, &mut BuildCtx::new(ctx, &mut drag));
    }

    #[test]
    fn description_and_tags_edit_the_document_info() {
        let (mut state, mut ctx) = (State::new(), Ctx::default());
        send(&mut state, &mut ctx, Message::RocketDescription("Dual-deploy bay".into()));
        assert_eq!(ctx.doc.rocket().info.description, "Dual-deploy bay");
        assert_eq!(ctx.doc.undo_label(), Some("Edit description"));
        ctx.doc.undo();
        assert_eq!(ctx.doc.rocket().info.description, "");
        assert!(!ctx.doc.can_undo());

        send(&mut state, &mut ctx, Message::RocketTags(" a, b ,, c ".into()));
        assert_eq!(ctx.doc.rocket().info.tags, ["a", "b", "c"]);
        assert_eq!(ctx.doc.undo_label(), Some("Edit tags"));
        ctx.doc.undo();
        assert!(ctx.doc.rocket().info.tags.is_empty());
        assert!(!ctx.doc.can_undo());
    }

    #[test]
    fn publisher_fields_set_and_clear_the_vendor() {
        let (mut state, mut ctx) = (State::new(), Ctx::default());
        send(&mut state, &mut ctx, Message::Publisher(PublisherField::Manufacturer, "Acme".into()));
        send(&mut state, &mut ctx, Message::Publisher(PublisherField::Price, "12.5".into()));
        send(&mut state, &mut ctx, Message::Publisher(PublisherField::Price, "12.x".into()));
        send(&mut state, &mut ctx, Message::Publisher(PublisherField::Fits, "54 mm, 75 mm".into()));
        let vendor = ctx.doc.rocket().info.vendor.clone().expect("vendor set");
        assert_eq!((vendor.manufacturer.as_str(), vendor.price_usd), ("Acme", Some(12.5)));
        assert_eq!(vendor.fits, ["54 mm", "75 mm"]);
        send(&mut state, &mut ctx, Message::Publisher(PublisherField::Price, String::new()));
        send(&mut state, &mut ctx, Message::Publisher(PublisherField::Fits, String::new()));
        send(&mut state, &mut ctx, Message::Publisher(PublisherField::Manufacturer, String::new()));
        assert_eq!(ctx.doc.rocket().info.vendor, None);
    }
}
