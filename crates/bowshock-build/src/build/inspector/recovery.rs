//! The recovery rows of the inspector: the joint a device opens and what it hangs from, what a shock cord ties, and a joint that
//! separates with no canopy. All are the rocket's, not a configuration's; the words come from [`crate::build::recovery`].

use bowshock_model::{DeployEvent, JointChoice, PartId, Rocket};
use iced::widget::{container, row, text};
use iced::{Element, Widget};

use super::form::{choose, text_row};
use super::part::Params;
use super::Message;
use crate::build::recovery as words;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::SPACE_2;
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::field::labeled;

fn head<'a>(title: &'static str) -> Element<'a, Message> {
    container(row![text(title).font(MONO).size(9.5).style(theme::muted)].align_y(iced::Center)).padding([SPACE_2, 0.0]).boxed()
}

fn name(rocket: &Rocket, id: PartId) -> String {
    rocket.part_label(id).unwrap_or_else(|| "?".to_string())
}

/// What a parachute or streamer opens, and what it hangs from.
pub fn device_rows<'a>(p: &Params<'a>, id: PartId) -> Vec<Element<'a, Message>> {
    let rocket = p.rocket;
    let plan = rocket.recovery_plan();
    let Some(device) = plan.device(id) else { return Vec::new() };
    let choice = rocket.device_joint_choice(id);

    let between = |j: &bowshock_model::RecoveryJoint| format!("{} | {}", name(rocket, j.between.0), name(rocket, j.between.1));
    let derived = rocket.device_default_joint(id);
    let mut options: Vec<(JointChoice, String)> = vec![(
        JointChoice::Auto,
        match derived {
            Some(j) => format!("Auto · {}", between(&j)),
            None => "Auto · no joint to open".to_string(),
        },
    )];
    for j in rocket.recovery_joints().iter().filter(|j| j.eligible()) {
        let coupled = if j.coupled { " · coupled" } else { "" };
        options.push((JointChoice::Joint(j.between.1), format!("{} | {}{coupled}", name(rocket, j.between.0), name(rocket, j.between.1))));
    }
    options.push((JointChoice::Closed, "None · deploys in place".to_string()));

    let mut rows = vec![head("RECOVERY"), labeled("Opens joint", choose(options, &choice, Message::DeviceJoint))];

    let mut hang: Vec<(Option<PartId>, String)> = Vec::new();
    let own = plan.section_of(device.parent).and_then(|s| plan.sections.get(s));
    hang.push((None, format!("Auto · {}", own.map_or("?", |s| s.name.as_str()))));
    for s in &plan.sections {
        hang.push((Some(s.anchor), s.name.clone()));
    }
    let hung = device.hang_chosen.then(|| plan.sections[device.hangs_from].anchor);
    rows.push(labeled("Hangs from", choose(hang, &hung, Message::DeviceHangsFrom)));

    if let Some(open) = device.opens.and_then(|j| plan.joint_by_aft(j.between.1)) {
        let tie = if open.tether_chosen { Some(open.tethered) } else { None };
        let tie_options = vec![
            (None, format!("Auto · {}", if open.cords.is_empty() { "not tied" } else { "tied (cord)" })),
            (Some(true), "Tied".to_string()),
            (Some(false), "Not tied".to_string()),
        ];
        let aft = open.joint.between.1;
        rows.push(labeled("Tether", choose(tie_options, &tie, move |t| Message::JointTether(aft, t))));
        if rocket.charges_at(aft).is_empty() {
            rows.extend(super::ejection::hint(p, id, aft));
        } else {
            rows.push(
                button("Ground tests\u{2026}", Weight::Ghost)
                    .small()
                    .tooltip("Open the ground-test plan and log for all charges")
                    .on_press(Message::OpenGroundTests)
                    .into(),
            );
        }
    }
    rows
}

/// The joint a shock cord ties, from the plan.
pub fn cord_rows<'a>(p: &Params<'a>, id: PartId) -> Vec<Element<'a, Message>> {
    let plan = p.rocket.recovery_plan();
    let ties = plan
        .joints
        .iter()
        .find(|j| j.cords.contains(&id))
        .map_or_else(|| "No opened joint to tie".to_string(), |j| format!("{} | {}", name(p.rocket, j.joint.between.0), name(p.rocket, j.joint.between.1)));
    vec![head("RECOVERY"), text_row("Ties", ties)]
}

/// Whether the joint just aft of an airframe part separates with no canopy, and what opens it otherwise.
pub fn joint_rows<'a>(p: &Params<'a>, id: PartId) -> Vec<Element<'a, Message>> {
    let rocket = p.rocket;
    let Some(next) = rocket.index_of(id).and_then(|i| rocket.parts().get(i + 1)).map(|n| n.id) else { return Vec::new() };
    let plan = rocket.recovery_plan();
    let current = rocket.joint_separation(next);
    // At altitude keeps the altitude it has, else starts at the main's usual 152.4 m (500 ft); the field below sets it.
    let altitude = match current {
        Some(DeployEvent::Altitude(h)) => h,
        _ => super::edit::DEFAULT_DEPLOY_ALTITUDE,
    };
    let mut options: Vec<(Option<DeployEvent>, String)> = vec![
        (None, "Stays together".to_string()),
        (Some(DeployEvent::Apogee), "At apogee".to_string()),
        (Some(DeployEvent::Ejection), "On ejection".to_string()),
        (Some(DeployEvent::Altitude(altitude)), "At altitude".to_string()),
    ];
    if let Some(e) = current.filter(|e| !options.iter().any(|(o, _)| *o == Some(*e))) {
        options.push((Some(e), words::event_word(e, p.form.ctx.settings.units)));
    }
    let mut rows = vec![head("RECOVERY"), labeled("Aft joint", choose(options, &current, move |e| Message::JointSeparation(next, e)))];
    if let Some(DeployEvent::Altitude(h)) = current {
        rows.push(p.form.num("Altitude", h, bowshock_ui::units::Quantity::Altitude, super::edit::Field::SeparationAltitude));
    }
    if let Some(open) = plan.joint_by_aft(next).filter(|j| !j.opened_by.is_empty()) {
        let by: Vec<String> = open.opened_by.iter().map(|d| name(rocket, *d)).collect();
        rows.push(text_row("Opened by", format!("{} · {}", by.join(", "), words::when(open.trigger, p.form.ctx.settings.units))));
    }
    rows
}
