//! The inspector's messages and the small types they carry.

use super::bay;
use super::disc;
use super::edit::{Field, StageOn, Trigger};
use super::ejection;
use bowshock_model::{Anchor, Dim, EventKind, FieldRef, FinPlanform, FinSection, Finish, MassRole, MaterialId, NoseShape, PartId, Rocket};
use bowshock_ui::widgets::accordion;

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
    /// A warning's target: open the section holding it, scroll to it and focus it when it is a number.
    Reveal(bowshock_sim::from_model::Target),
    /// A health row was clicked: select its part (the rocket without one) and reveal its target.
    ShowIssue(Option<bowshock_model::PartId>, Option<bowshock_sim::from_model::Target>),
    /// Focus the field with this widget id and scroll it into view (what [`Message::Reveal`] asks for once the section is open).
    FocusKey(String),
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
    /// Tip-to-tip CLT composite layup of a fin group (`None` for plain fins).
    TipToTip(Option<bowshock_model::TipToTipLayup>),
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
    /// *Unpark at end*: put the parked section back at the aft end of the rocket.
    UnparkEnd(bowshock_model::ParkedId),
    /// *Delete*: delete the parked section.
    DeleteParked(bowshock_model::ParkedId),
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
    /// Reveal a specific charge in the Ground tests window.
    RevealGroundTests(PartId),
    /// Open the configuration picker on this motor mount.
    OpenChooser(PartId),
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
    /// Overflow menu: print the cutouts of the selected parts.
    PrintCutouts,
    /// The starting-size card of the first part placed.
    StartSize(crate::build::inspector::start_size::Message),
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
    /// The Health section's *Apply* on an ejection-delay issue: set that mount's delay to the best its motor gives.
    FixDelay(bowshock_model::PartId, bowshock_app_core::health::DelayFix),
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
    pub(super) fn draft_key(self) -> &'static str {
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
pub(super) fn parse_list(text: &str) -> Vec<String> {
    text.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
}

/// Applies one publisher field's text to `rocket`'s vendor; an all-empty vendor is dropped.
pub(super) fn apply_publisher(rocket: &mut Rocket, field: PublisherField, value: &str) {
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
