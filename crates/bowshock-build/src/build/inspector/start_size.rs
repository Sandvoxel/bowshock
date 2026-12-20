//! The starting size: when the first part lands on an empty rocket, a card at the top of the inspector offers the stock diameters
//! (and, for a body tube, a motor tube) so one click sizes it. It shows while that part is the rocket's only part and is selected.

use bowshock_app_core::{Ctx, Mode, Selection};
use bowshock_model::snap::{MOTOR_DIAMETERS_MM, TUBE_SIZES};
use bowshock_model::{InternalKind, MaterialId, PartId, PartKind, Rocket, ScaleScope};
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::field::LABEL_W;
use bowshock_ui::widgets::unit_input::unit_input;
use iced::widget::{column, container, row, text, Space};
use iced::{Background, Center, Element, Fill, Theme, Widget};

use crate::build::BuildCtx;

const MIN_DIAMETER: f64 = 0.010;
const MAX_DIAMETER: f64 = 0.50;
/// Two diameters this close are the same stock size, m.
const EQ_TOL: f64 = 0.0005;

/// The card's messages.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    /// Size the part to this diameter, m.
    Diameter(f64),
    /// Give the body tube a motor tube for a motor of this diameter, or none.
    Motor(Option<f64>),
    /// Close the card, keeping the size.
    Done,
}

/// The stock diameters offered: common tubes and motor sizes.
pub fn presets() -> [(&'static str, f64); 7] {
    [tube("BT-50"), ("38 mm", motor(38.0)), tube("BT-60"), ("54 mm", motor(54.0)), tube("BT-80"), tube("3 in"), tube("4 in")]
}

fn tube(name: &str) -> (&'static str, f64) {
    TUBE_SIZES.iter().copied().find(|(n, _)| *n == name).expect("stock tube size")
}

fn motor(mm: f64) -> f64 {
    MOTOR_DIAMETERS_MM.iter().copied().find(|&d| (d - mm).abs() < 1e-9).expect("stock motor size") / 1000.0
}

/// The motor diameters that fit an airframe of `diameter`: smaller ones, and one equal to it (minimum diameter).
pub fn motor_options(diameter: f64) -> Vec<(f64, String)> {
    MOTOR_DIAMETERS_MM
        .iter()
        .map(|mm| mm / 1000.0)
        .filter(|&d| d <= diameter + EQ_TOL)
        .map(|d| (d, if (d - diameter).abs() <= EQ_TOL { "Minimum diameter".to_string() } else { format!("{:.0} mm", d * 1000.0) }))
        .collect()
}

/// The part the card is for, while it shows: the rocket's only part, selected, in Build.
pub fn showing(ctx: &Ctx) -> Option<PartId> {
    let id = ctx.start_size?;
    let parts = ctx.doc.rocket().parts();
    (parts.len() == 1 && parts[0].id == id && ctx.selection == Selection::Part(id) && ctx.mode == Mode::Build).then_some(id)
}

/// Offers the card for `id` if it is the first part on a rocket that was empty (`before` is what the rocket held).
pub fn offer(ctx: &mut BuildCtx<'_>, before: &[PartId], id: PartId) {
    if before.is_empty() && ctx.doc.rocket().parts().len() == 1 {
        ctx.start_size = Some(id);
    }
}

/// The diameter of an axial part (a transition's larger end).
fn diameter(kind: &PartKind) -> f64 {
    match *kind {
        PartKind::BodyTube { diameter, .. } | PartKind::NoseCone { diameter, .. } => diameter,
        PartKind::Transition { fore_diameter, aft_diameter, .. } => fore_diameter.max(aft_diameter),
    }
}

/// The motor tube in part `id`, if any: its id and the motor diameter it takes.
fn mount_in(r: &Rocket, id: PartId) -> Option<(PartId, f64)> {
    r.internals_of(id).find_map(|p| match p.kind {
        InternalKind::InnerTube { motor_mount: true, outer_diameter, thickness, .. } => Some((p.id, outer_diameter - 2.0 * thickness)),
        _ => None,
    })
}

/// Sizes part `id` to `d` (its proportions kept) and keeps its motor tube's motor if it still fits.
pub fn resize(r: &mut Rocket, id: PartId, d: f64) -> bool {
    let Some(old) = r.part(id).map(|p| diameter(&p.kind)) else { return false };
    let d = d.clamp(MIN_DIAMETER, MAX_DIAMETER);
    let motor = mount_in(r, id).map(|(mount, m)| {
        r.remove_internal(mount);
        m
    });
    r.scale(d / old, &ScaleScope::Whole, false);
    if let Some(m) = motor.and_then(|m| motor_options(d).into_iter().map(|(o, _)| o).find(|o| (o - m).abs() <= EQ_TOL)) {
        add_mount(r, id, m);
    }
    true
}

/// Gives body tube `id` a motor tube for a motor of diameter `motor` at its aft end, or takes it away.
pub fn set_motor(r: &mut Rocket, id: PartId, motor: Option<f64>) -> bool {
    if let Some((mount, _)) = mount_in(r, id) {
        r.remove_internal(mount);
    }
    motor.is_none_or(|m| add_mount(r, id, m))
}

/// A motor tube for a motor of diameter `motor` in body tube `id`: a thin wall that fits the bore, a little over five calibres long
/// (at most half the tube), flush with the aft end.
fn add_mount(r: &mut Rocket, id: PartId, motor: f64) -> bool {
    let Some(p) = r.part(id) else { return false };
    let PartKind::BodyTube { length, diameter } = p.kind else { return false };
    let bore = (diameter - 2.0 * p.thickness).max(0.0);
    let wall = (motor * 0.03).clamp(0.0008, 0.0016);
    let (od, wall) = if motor + 2.0 * wall <= bore {
        (motor + 2.0 * wall, wall)
    } else if motor <= bore - 0.0002 {
        (bore, ((bore - motor) / 2.0).clamp(0.0001, wall))
    } else {
        ((diameter - 0.0002).max(0.002), 0.0001)
    };
    let mount_length = (motor * 5.5).clamp(0.08, length * 0.55);
    let kind = InternalKind::InnerTube { outer_diameter: od, thickness: wall, length: mount_length, motor_mount: true, overhang: 0.0 };
    let material = if diameter < 0.070 { MaterialId::CARDBOARD } else { MaterialId::KRAFT_PHENOLIC };
    r.attach_internal(id, (length - mount_length).max(0.0), kind).is_ok_and(|m| r.set_material(m, material))
}

/// Handles a message.
pub fn update(message: Message, ctx: &mut BuildCtx<'_>) {
    let Some(id) = showing(ctx) else { return };
    match message {
        Message::Diameter(d) => {
            ctx.doc.edit_merging("Starting size", "start-size", |r| resize(r, id, d));
            ctx.camera_fit = true;
        }
        Message::Motor(m) => {
            ctx.doc.edit_merging("Starting size", "start-size", |r| set_motor(r, id, m));
        }
        Message::Done => ctx.start_size = None,
    }
}

/// The card, while it shows, for the top of the inspector.
pub fn view<'a, M: Clone + 'a>(ctx: &Ctx, wrap: fn(Message) -> M) -> Option<Element<'a, M>> {
    let id = showing(ctx)?;
    let units = ctx.settings.units;
    let rocket = ctx.doc.rocket();
    let part = rocket.part(id)?;
    let d = diameter(&part.kind);
    let chips: Vec<Element<'a, M>> =
        presets().into_iter().map(|(label, p)| chip(label.to_string(), (d - p).abs() <= EQ_TOL, wrap(Message::Diameter(p)))).collect();
    let custom: Element<'a, M> = unit_input("Diameter", d, Quantity::Length, &units).label_width(LABEL_W).on_commit(move |v| wrap(Message::Diameter(v))).into();
    let done: Element<'a, M> = button("Done", Weight::Secondary).on_press(wrap(Message::Done)).into();
    let mut rows: Vec<Element<'a, M>> = vec![
        row![text("Starting size").size(TEXT_BODY), Space::new().width(Fill), done].align_y(Center).boxed(),
        text("Pick a diameter. Parts you add next match it.").size(TEXT_BODY).style(theme::muted).boxed(),
        row(chips).spacing(SPACE_1).wrap().boxed(),
        custom,
    ];
    if matches!(part.kind, PartKind::BodyTube { .. }) {
        let current = mount_in(rocket, id).map(|(_, m)| m);
        let mut motors = vec![chip("None".to_string(), current.is_none(), wrap(Message::Motor(None)))];
        for (m, label) in motor_options(d) {
            motors.push(chip(label, current.is_some_and(|c| (c - m).abs() <= EQ_TOL), wrap(Message::Motor(Some(m)))));
        }
        rows.push(text("Motor tube").size(TEXT_BODY).style(theme::muted).boxed());
        rows.push(row(motors).spacing(SPACE_1).wrap().boxed());
    }
    let card = container(column(rows).spacing(SPACE_2)).padding(SPACE_3).width(Fill).style(|theme: &Theme| {
        let t = theme::tokens(theme);
        iced::widget::container::Style { background: Some(Background::Color(t.accent_soft)), border: theme::frame(t.accent), ..Default::default() }
    });
    Some(container(card).padding(SPACE_2).boxed())
}

fn chip<'a, M: Clone + 'a>(label: String, active: bool, message: M) -> Element<'a, M> {
    iced::widget::button(text(label).font(MONO).size(TEXT_LABEL))
        .padding([3.0, 7.0])
        .on_press(message)
        .style(move |theme: &Theme, status| {
            let t = theme::tokens(theme);
            let mut style = theme::ghost(theme, status);
            if active {
                style.background = Some(Background::Color(t.accent_soft));
                style.text_color = t.accent;
                style.border = theme::frame(t.accent);
            } else {
                style.border = theme::frame(t.line_100);
            }
            style
        })
        .boxed()
}

#[cfg(test)]
mod tests;
