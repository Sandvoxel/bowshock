//! The inspector's update: every message becomes a document edit or a state change.

use super::message::{apply_publisher, parse_list, Band, Message};
use super::{assembly, bay, edit, ejection, formulas, multi, part, reveal, Field, State, RENAME_ID};
use crate::build::parts_bin::INSPECTOR_FIRST_FIELD;
use crate::build::BuildCtx;
use crate::drag;
use bowshock_app_core::health::DelayFix;
use bowshock_app_core::symmetry::Rejoin;
use bowshock_app_core::{self as app, Action, Ctx, Request, Selection};
use bowshock_model::{Dim, PartId, RadialField, Rocket};
use bowshock_sim::from_model::Target;
use bowshock_ui::widgets::accordion;
use iced::Task;

impl State {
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

    /// Opens what holds `target` for the selection (the part's section and disclosure, or the rocket's limits) and, for a number, focuses it
    /// one message later, once the view has built the section.
    fn reveal_target(&mut self, target: Target, ctx: &mut BuildCtx<'_>) -> Task<Action<Message>> {
        let (section, disclosure, key): (&str, Option<&'static str>, Option<String>) = match target {
            Target::Dim(dim) => return self.update(Message::Focus(dim), ctx),
            Target::EjectionDelay => ("geometry", Some("motor"), Some(Field::EjectionDelay.key())),
            Target::Motor => ("geometry", Some("motor"), None),
            Target::Cluster => ("geometry", Some("cluster"), Some(Field::ClusterCount.key())),
            Target::Tab => ("geometry", Some("tab"), Some(Field::TabHeight.key())),
            Target::Flutter => ("flutter", None, Some(edit::focus_key(Dim::Thickness))),
            Target::DeviceSize => {
                let streamer = matches!(ctx.selection, Selection::Part(id) if ctx.doc.rocket().internal(id).is_some_and(|p| matches!(p.kind, bowshock_model::InternalKind::Streamer { .. })));
                ("geometry", None, Some((if streamer { Field::StreamerLength } else { Field::CanopyDiameter }).key()))
            }
            Target::Deployment => ("geometry", None, None),
            Target::Bay => ("bay", None, None),
            Target::StabilityLimits => ("limits", None, None),
        };
        let accordion_key = match ctx.selection {
            Selection::Part(id) => part::accordion_key(ctx.doc.rocket(), id),
            _ => "rocket",
        };
        self.accordion.update(accordion::Message::Set { key: accordion_key, open: Some(section) });
        if let Some(d) = disclosure.filter(|d| !self.disclosed.is_open(d)) {
            self.disclosed.toggle(d);
        }
        key.map_or_else(Task::none, |key| Task::done(Action::Own(Message::FocusKey(key))))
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
            Message::Noop | Message::FinImage(_, None) => {}
            Message::Focus(dim) => return self.focus_dim(ctx, dim),
            Message::Reveal(target) => return self.reveal_target(target, ctx),
            Message::ShowIssue(part, target) => {
                ctx.select_one(part);
                return target.map_or_else(Task::none, |target| self.reveal_target(target, ctx));
            }
            Message::FocusKey(key) => return Task::batch([iced::widget::operation::focus(iced::widget::Id::from(key.clone())), reveal::reveal(key)]),
            Message::Ungroup => return Task::done(Action::Request(Request::Ungroup)),
            Message::UnparkEnd(id) if editing => drag::unpark_at_end(ctx, id),
            Message::DeleteParked(id) if editing => drag::delete_parked(ctx, id),
            Message::UnparkEnd(_) | Message::DeleteParked(_) => {}
            Message::Peek(id) => ctx.peek_one(id),
            Message::SelectAssembly(id) => ctx.select_one(Some(id)),
            Message::StartRename | Message::SelectRename | Message::RenameInput(_) | Message::RenameCancel | Message::RenameCommit => {
                return self.update_rename(ctx, message, editing);
            }
            Message::MenuOpen(open) => self.menu = open.then_some(ctx.selection),
            Message::Section(message) => self.accordion.update(message),
            Message::Disclose(key) => self.disclosed.toggle(key),
            Message::RevealMotor => self.reveal_motor(ctx),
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
            Message::StartSize(m) => crate::build::inspector::start_size::update(m, ctx),
            Message::PrintCutouts => {
                self.menu = None;
                return Task::done(Action::Request(Request::PrintSelection));
            }
            Message::OutlineFromImage => {
                if let Selection::Part(id) = ctx.selection {
                    return app::dialogs::pick_bytes("Fin outline from image", ("Image", &["png", "jpg", "jpeg"]), move |res| {
                        let res = res.map(|r| r.map_err(|e| format!("Could not read the image: {e}")));
                        Action::Own(Message::FinImage(id, res))
                    });
                }
            }
            Message::FinImage(id, Some(bytes)) => self.apply_fin_image(ctx, id, bytes),
            _ if !editing => {}
            Message::Edit(field, value, live) => self.edit_field(ctx, field, value, live),
            Message::RocketName(_)
            | Message::RocketDesigner(_)
            | Message::RocketDescription(_)
            | Message::RocketTags(_)
            | Message::Publisher(_, _)
            | Message::Band(_, _)
            | Message::TurnOffCheck(_)
            | Message::FixDelay(_, _)
            | Message::RestoreCheck(_) => self.edit_rocket(ctx, message),
            Message::SplitTube(_, _)
            | Message::TiltLockout(_, _)
            | Message::StageOn(_, _, _)
            | Message::SeparationJoint(_, _)
            | Message::JointTether(_, _)
            | Message::JointSeparation(_, _)
            | Message::Charge(_, _, _)
            | Message::Vent(_, _, _)
            | Message::AddCharge(_) => self.edit_staging_and_recovery(ctx, message),
            Message::OpenChooser(mount) => return Task::done(Action::Request(Request::ChromeEditConfig(ctx.doc.rocket().active_config_id(), mount))),
            Message::OpenGroundTests => return Task::done(Action::Request(Request::GroundTestsShow)),
            Message::RevealGroundTests(id) => return Task::done(Action::Request(Request::GroundTestsReveal(id))),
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

    fn focus_dim(&mut self, ctx: &BuildCtx<'_>, dim: Dim) -> Task<Action<Message>> {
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
        Task::batch([iced::widget::operation::focus(iced::widget::Id::from(key.clone())), reveal::reveal(key)])
    }

    fn reveal_motor(&mut self, ctx: &BuildCtx<'_>) {
        if let Selection::Part(id) = ctx.selection {
            let key = part::accordion_key(ctx.doc.rocket(), id);
            self.accordion.update(accordion::Message::Set { key, open: Some("geometry") });
        }
        if !self.disclosed.is_open("motor") {
            self.disclosed.toggle("motor");
        }
    }

    fn update_rename(&mut self, ctx: &mut BuildCtx<'_>, message: Message, editing: bool) -> Task<Action<Message>> {
        match message {
            Message::StartRename => {
                let inst = ctx.selected_instance().and_then(|i| instance_name(ctx, i));
                let name = match ctx.selection {
                    Selection::Part(_) if inst.is_some() => inst,
                    Selection::Part(id) => ctx.doc.rocket().part_label(id),
                    Selection::None | Selection::Separation(_) | Selection::Parked(_) => None,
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
            _ => {}
        }
        Task::none()
    }

    fn apply_fin_image(&self, ctx: &mut BuildCtx<'_>, id: PartId, bytes: Result<Vec<u8>, String>) {
        let fin = ctx.doc.rocket().radial(id).filter(|r| r.kind.is_fin()).map(|r| (r.kind.extent(), r.kind.thickness().unwrap_or(0.003), r.count));
        let Some((root, thickness, count)) = fin else { return };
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

    fn edit_rocket(&mut self, ctx: &mut BuildCtx<'_>, message: Message) {
        match message {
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
            Message::FixDelay(mount, fix) => {
                ctx.doc.edit(fix.undo_label(), |r| fix.apply(r, mount));
            }
            Message::RestoreCheck(id) => ctx.override_check(id, None),
            _ => {}
        }
    }

    fn edit_staging_and_recovery(&mut self, ctx: &mut BuildCtx<'_>, message: Message) {
        match message {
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
            Message::Charge(id, change, live) => ejection::edit(ctx, id, change, live),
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
            _ => {}
        }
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
            Selection::None | Selection::Parked(_) => {}
        }
    }

    /// Everything that edits the selected part with a single call.
    fn edit_part(&mut self, ctx: &mut Ctx, id: PartId, message: Message) {
        let instance = ctx.symmetry.copy_in(ctx.doc.rocket(), id);
        match message {
            Message::ResetAuto(field) => reset_auto_field(ctx, id, field),
            Message::StartOverride(field) => edit_override(ctx, id, field, true),
            Message::ClearOverride(field) => edit_override(ctx, id, field, false),
            Message::Count(_)
            | Message::ConfirmCount
            | Message::CancelCount
            | Message::Duplicate
            | Message::Detach
            | Message::SplitAll
            | Message::FieldMenu(_)
            | Message::Unlink(_)
            | Message::Relink(_)
            | Message::RelinkAll
            | Message::RejoinStart
            | Message::RejoinWith(_)
            | Message::RejoinCancel
            | Message::RejoinChoose(_) => self.edit_symmetry(ctx, id, instance, message),
            message => edit_part_property(ctx, id, message),
        }
    }

    /// Group count, radial symmetry linking/rejoining, and part duplication.
    fn edit_symmetry(&mut self, ctx: &mut Ctx, id: PartId, instance: usize, message: Message) {
        let rocket = ctx.doc.rocket();
        match message {
            Message::Count(count) => {
                // Re-spacing a group loses its per-copy overrides: ask before throwing them away.
                if rocket.radial(id).is_some_and(|r| r.count != count && r.has_overrides()) {
                    self.confirm_count = Some((id, count));
                } else {
                    ctx.doc.edit(count_label(rocket, id), |r| edit::set_count(r, id, count));
                }
            }
            Message::ConfirmCount => {
                if let Some((_, count)) = self.confirm_count.take().filter(|(part, _)| *part == id) {
                    ctx.doc.edit(count_label(rocket, id), |r| edit::set_count(r, id, count));
                }
            }
            Message::CancelCount => self.confirm_count = None,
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
                    let letter = copy_letter(ctx.doc.rocket(), id, instance);
                    let label = format!("Unlink {} of fin {letter}", field.name());
                    ctx.doc.edit(&label, |r| r.unlink_field(id, instance, field));
                }
            }
            Message::Relink(Field::Dim(dim)) => {
                if let Some(field) = RadialField::of_dim(dim) {
                    let letter = copy_letter(ctx.doc.rocket(), id, instance);
                    let label = format!("Relink {} of fin {letter}", field.name());
                    ctx.doc.edit(&label, |r| r.relink_field(id, instance, field));
                }
            }
            Message::RelinkAll => {
                let letter = copy_letter(ctx.doc.rocket(), id, instance);
                let label = format!("Relink fin {letter}");
                ctx.doc.edit(&label, |r| r.relink_copy(id, instance));
            }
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
}

fn reset_auto_field(ctx: &mut Ctx, id: PartId, field: Field) {
    match field {
        Field::ShippedDelay => {
            let config = ctx.doc.rocket().active_config_id();
            ctx.doc.edit("Auto supplied delay", |r| r.set_motor_shipped(config, id, None).is_ok());
        }
        Field::Dim(Dim::InnerDiameter) => {
            ctx.doc.edit("Auto inner diameter", |r| edit::reset_inner_diameter(r, id));
        }
        Field::Dim(Dim::CupDepth) => {
            ctx.doc.edit("Auto cup depth", |r| edit::reset_cup_depth(r, id));
        }
        Field::Dim(d @ (Dim::ShoulderDiameter | Dim::ForeShoulderDiameter)) => {
            ctx.doc.edit("Auto shoulder diameter", |r| r.reset_shoulder_diameter(id, d == Dim::ShoulderDiameter));
        }
        _ => {
            ctx.doc.edit("Auto diameter", |r| edit::set_auto_diameter(r, id, None));
        }
    }
}

fn edit_override(ctx: &mut Ctx, id: PartId, field: Field, start: bool) {
    let rocket = ctx.doc.rocket();
    match (field, start) {
        (Field::ShearModulus, true) => {
            let g = rocket.radial(id).map_or(0.0, |r| r.material_shear().0);
            ctx.doc.edit("Override shear modulus", |r| r.set_fin_shear_modulus(id, Some(g)));
        }
        (Field::ShearModulus, false) => {
            ctx.doc.edit("Clear shear modulus override", |r| r.set_fin_shear_modulus(id, None));
        }
        (Field::MassOverride, true) => {
            // A pod part's mass is every copy's; its override is per copy.
            let copies = f64::from(rocket.pod_of(id).map_or(1, |pod| pod.count.max(1)));
            let computed = rocket.component_mass(id).map_or(0.0, |m| m.mass) / copies;
            ctx.doc.edit("Override mass", |r| r.set_mass_override(id, Some(computed)));
        }
        (Field::MassOverride, false) => {
            ctx.doc.edit("Clear mass override", |r| r.set_mass_override(id, None));
        }
        (Field::CdOverride, true) => {
            let cd = edit::computed_cd(rocket, ctx.physics.motors(), id).unwrap_or(0.5);
            ctx.doc.edit("Override drag", |r| r.set_cd_override(id, Some(cd)));
        }
        (Field::CdOverride, false) => {
            ctx.doc.edit("Clear drag override", |r| r.set_cd_override(id, None));
        }
        (_, true) => {
            let cg = rocket.component_mass(id).zip(rocket.part_station(id)).map_or(0.0, |(m, station)| (m.cg - station).max(0.0));
            ctx.doc.edit("Override CG", |r| r.set_cg_override(id, Some(cg)));
        }
        (_, false) => {
            ctx.doc.edit("Clear CG override", |r| r.set_cg_override(id, None));
        }
    }
}

fn edit_part_property(ctx: &mut Ctx, id: PartId, message: Message) {
    match message {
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
        Message::TipToTip(layup) => {
            ctx.doc.edit("Set tip-to-tip layup", |r| r.set_fin_tip_to_tip(id, layup));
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
            let fix = DelayFix { delay, shipped: None };
            ctx.doc.edit(fix.undo_label(), |r| fix.apply(r, id));
        }
        Message::Drill(shipped, fires) => {
            let fix = DelayFix { delay: fires, shipped: Some(shipped) };
            ctx.doc.edit(fix.undo_label(), |r| fix.apply(r, id));
        }
        Message::Plug(plugged) => {
            ctx.doc.edit("Set ejection charge", |r| edit::set_plugged(r, id, plugged));
        }
        _ => {}
    }
}

/// The letter of copy `instance` of radial group `id`, for undo labels.
fn copy_letter(rocket: &Rocket, id: PartId, instance: usize) -> String {
    bowshock_model::instance_letter(rocket.radial(id).map_or(instance, |r| r.copy_index(instance)))
}

/// The undo label of a count change: what the part is, so the history reads it.
fn count_label(rocket: &Rocket, id: PartId) -> &'static str {
    if rocket.is_pod(id) {
        "Set pod count"
    } else {
        "Set fin count"
    }
}

/// The name of the definition `instance` is a use of.
pub(super) fn instance_name(ctx: &Ctx, instance: bowshock_model::InstanceId) -> Option<String> {
    let rocket = ctx.doc.rocket();
    rocket.assembly(&rocket.instance(instance)?.assembly).map(|d| d.name.clone())
}
