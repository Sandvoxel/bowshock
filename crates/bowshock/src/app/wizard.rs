//! New Rocket Wizard: a compact 1-step modal that sets the base airframe diameter, body length,
//! and optional motor mount tube so the user builds the rest of the rocket in Build.

use crate::app::{Ctx, Message as AppMessage, Mode};
use bowshock_build::build::BuildCtx;
use bowshock_model::snap::{MOTOR_DIAMETERS_MM, TUBE_SIZES};
use bowshock_model::{InternalKind, MaterialId, PartKind, Rocket};
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::field::{labeled, LABEL_W};
use bowshock_ui::widgets::modal::modal;
use bowshock_ui::widgets::unit_input::unit_input;
use iced::widget::{column, row, text, Space};
use iced::{Background, Center, Element, Fill, Task, Theme, Widget};

const MODAL_W: f32 = 520.0;
const MIN_DIAMETER: f64 = 0.018;
const MAX_DIAMETER: f64 = 0.50;
const MIN_LENGTH: f64 = 0.10;
const MAX_LENGTH: f64 = 5.0;
const EQ_TOL: f64 = 0.0005;

/// Stock diameter presets reusing `TUBE_SIZES` and `MOTOR_DIAMETERS_MM`.
pub fn diameter_presets() -> [(&'static str, f64); 7] {
    [tube_size("BT-50"), ("38 mm", motor_size(38.0)), tube_size("BT-60"), ("54 mm", motor_size(54.0)), tube_size("BT-80"), tube_size("3 in"), tube_size("4 in")]
}

fn tube_size(name: &str) -> (&'static str, f64) {
    TUBE_SIZES.iter().copied().find(|(n, _)| *n == name).expect("stock tube size")
}

fn motor_size(mm: f64) -> f64 {
    MOTOR_DIAMETERS_MM.iter().copied().find(|&d| (d - mm).abs() < 1e-9).expect("stock motor size") / 1000.0
}

/// One selectable motor-mount chip for a given airframe diameter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotorOption {
    /// Motor outer diameter (metres).
    pub diameter: f64,
    /// True when the motor diameter equals the airframe diameter (minimum diameter).
    pub minimum_diameter: bool,
}

impl MotorOption {
    pub fn label(self) -> String {
        if self.minimum_diameter {
            "Minimum diameter".to_string()
        } else {
            format!("{:.0} mm", self.diameter * 1000.0)
        }
    }
}

/// Fitting motor-mount options from `MOTOR_DIAMETERS_MM`: strictly smaller than `airframe_diameter`,
/// or `"Minimum diameter"` when equal (with a fallback minimum-diameter option below 24 mm).
pub fn motor_options(airframe_diameter: f64) -> Vec<MotorOption> {
    let mut out = Vec::new();
    for mm in MOTOR_DIAMETERS_MM {
        let d = mm / 1000.0;
        if (d - airframe_diameter).abs() <= EQ_TOL {
            out.push(MotorOption { diameter: d, minimum_diameter: true });
        } else if d < airframe_diameter - EQ_TOL {
            out.push(MotorOption { diameter: d, minimum_diameter: false });
        }
    }
    if out.is_empty() {
        out.push(MotorOption { diameter: airframe_diameter, minimum_diameter: true });
    }
    out
}

fn default_motor_for(airframe_diameter: f64) -> f64 {
    let opts = motor_options(airframe_diameter);
    opts.iter()
        .rev()
        .find(|o| !o.minimum_diameter && o.diameter <= airframe_diameter * 0.70 + 1e-9)
        .or_else(|| opts.first())
        .map_or(airframe_diameter, |o| o.diameter)
}

fn auto_body_length(diameter: f64) -> f64 {
    ((8.0 * diameter * 1000.0).round() / 1000.0).clamp(MIN_LENGTH, MAX_LENGTH)
}

/// Wizard modal messages.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    Open,
    Close,
    DiameterPreset(f64),
    Diameter(f64),
    BodyLength(f64),
    MotorDiameter(Option<f64>),
    Create,
}

/// State of the New Rocket Wizard modal.
#[derive(Debug, Clone)]
pub struct NewRocketWizard {
    open: bool,
    pub diameter: f64,
    pub body_length: f64,
    pub motor_diameter: Option<f64>,
}

impl Default for NewRocketWizard {
    fn default() -> Self {
        Self::new()
    }
}

impl NewRocketWizard {
    pub fn new() -> Self {
        let diameter = tube_size("3 in").1;
        NewRocketWizard { open: false, diameter, body_length: auto_body_length(diameter), motor_diameter: Some(default_motor_for(diameter)) }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open(&mut self) {
        *self = Self::new();
        self.open = true;
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub fn update(&mut self, message: Message, ctx: &mut BuildCtx<'_>) -> Task<AppMessage> {
        match message {
            Message::Open => self.open(),
            Message::Close => self.close(),
            Message::DiameterPreset(d) => {
                self.diameter = d.clamp(MIN_DIAMETER, MAX_DIAMETER);
                self.body_length = auto_body_length(self.diameter);
                if self.motor_diameter.is_some() {
                    self.motor_diameter = Some(default_motor_for(self.diameter));
                }
            }
            Message::Diameter(d) => {
                self.diameter = d.clamp(MIN_DIAMETER, MAX_DIAMETER);
                if let Some(m) = self.motor_diameter {
                    let opts = motor_options(self.diameter);
                    if !opts.iter().any(|o| (o.diameter - m).abs() <= EQ_TOL) {
                        self.motor_diameter = Some(default_motor_for(self.diameter));
                    }
                }
            }
            Message::BodyLength(l) => {
                self.body_length = l.clamp(MIN_LENGTH, MAX_LENGTH);
            }
            Message::MotorDiameter(d) => {
                self.motor_diameter = d.map(|v| v.clamp(MIN_DIAMETER, self.diameter));
            }
            Message::Create => {
                let rocket = self.build();
                ctx.doc.replace(rocket, None);
                ctx.loaded();
                ctx.drag.reload();
                ctx.mode = Mode::Build;
                self.open = false;
            }
        }
        Task::none()
    }

    /// Builds a starter airframe with just a body tube and optional motor mount tube.
    pub fn build(&self) -> Rocket {
        let d = self.diameter.clamp(MIN_DIAMETER, MAX_DIAMETER);
        let body_len = self.body_length.clamp(MIN_LENGTH, MAX_LENGTH);
        let wall: f64 = if d <= 0.030 {
            0.0004
        } else if d <= 0.050 {
            0.0010
        } else if d <= 0.080 {
            0.0016
        } else {
            0.0020
        };

        let mut r = Rocket::default();
        r.name = preset_name(d);

        let body = r.insert(0, PartKind::BodyTube { length: body_len, diameter: d }).unwrap();
        let _ = r.set_material(body, if d < 0.070 { MaterialId::CARDBOARD } else { MaterialId::KRAFT_PHENOLIC });
        let _ = r.set_thickness(body, wall);

        if let Some(raw_m) = self.motor_diameter {
            let motor_d = raw_m.clamp(MIN_DIAMETER, d);
            let airframe_bore = (d - 2.0 * wall).max(0.0);
            let desired_wall = (motor_d * 0.03).clamp(0.0008, 0.0016);
            let (mount_od, mount_wall) = if motor_d + 2.0 * desired_wall <= airframe_bore {
                (motor_d + 2.0 * desired_wall, desired_wall)
            } else if motor_d <= airframe_bore - 0.0002 {
                let w = ((airframe_bore - motor_d) / 2.0).clamp(0.0001, desired_wall);
                (airframe_bore, w)
            } else {
                ((d - 0.0002).max(0.002), 0.0001)
            };
            let mount_len = (motor_d * 5.5).clamp(0.08, body_len * 0.55);
            let mount_offset = (body_len - mount_len).max(0.0);
            let mount = r
                .attach_internal(
                    body,
                    mount_offset,
                    InternalKind::InnerTube { outer_diameter: mount_od, thickness: mount_wall, length: mount_len, motor_mount: true, overhang: 0.0 },
                )
                .unwrap();
            let _ = r.set_material(mount, if d < 0.070 { MaterialId::CARDBOARD } else { MaterialId::KRAFT_PHENOLIC });
        }
        r
    }

    /// Modal card over a dimmed backdrop when open.
    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Option<Element<'a, AppMessage>> {
        if !self.open {
            return None;
        }
        let nothing = || AppMessage::Chrome(bowshock_chrome::chrome::Message::Nothing);
        let wrap = AppMessage::Wizard;

        let diameter_input: Element<'a, AppMessage> = unit_input("Airframe Ø", self.diameter, Quantity::Length, &ctx.units)
            .label_width(LABEL_W)
            .on_commit(move |v| wrap(Message::Diameter(v)))
            .on_scrub(move |v| wrap(Message::Diameter(v)))
            .into();

        let preset_chips: Vec<Element<'a, AppMessage>> = diameter_presets()
            .into_iter()
            .map(|(label, d)| {
                let active = (self.diameter - d).abs() <= EQ_TOL;
                chip_button(label.to_string(), active, Message::DiameterPreset(d))
            })
            .collect();
        let presets_row: Element<'a, AppMessage> =
            row![Space::new().width(LABEL_W), row(preset_chips).spacing(SPACE_1).align_y(Center)].spacing(SPACE_2).align_y(Center).boxed();

        let length_input: Element<'a, AppMessage> = unit_input("Body length", self.body_length, Quantity::Length, &ctx.units)
            .label_width(LABEL_W)
            .on_commit(move |v| wrap(Message::BodyLength(v)))
            .on_scrub(move |v| wrap(Message::BodyLength(v)))
            .into();

        let mut motor_chips: Vec<Element<'a, AppMessage>> = vec![chip_button("None".to_string(), self.motor_diameter.is_none(), Message::MotorDiameter(None))];
        for opt in motor_options(self.diameter) {
            let active = self.motor_diameter.is_some_and(|m| (m - opt.diameter).abs() <= EQ_TOL);
            motor_chips.push(chip_button(opt.label(), active, Message::MotorDiameter(Some(opt.diameter))));
        }
        let motor_row = labeled("Motor tube", row(motor_chips).spacing(SPACE_1).align_y(Center).boxed());

        let blurb = text("Sets the base body tube and optional motor mount so you can build the rest in Build.").size(TEXT_BODY).style(theme::muted);

        let fields = column![diameter_input, presets_row, length_input, motor_row].spacing(SPACE_2);
        let body = column![blurb, fields].spacing(SPACE_3 + 2.0).boxed();

        let cancel: Element<'a, AppMessage> = button("Cancel", Weight::Secondary).key("Esc").on_press(wrap(Message::Close)).into();
        let create: Element<'a, AppMessage> = button("Start", Weight::Primary).key("↵").on_press(wrap(Message::Create)).into();
        let buttons = row![Space::new().width(Fill), cancel, create].spacing(SPACE_2).align_y(Center).boxed();

        Some(modal("New rocket setup", body, buttons, MODAL_W, nothing(), wrap(Message::Close)))
    }
}

fn chip_button<'a>(label: String, active: bool, message: Message) -> Element<'a, AppMessage> {
    iced::widget::button(text(label).font(MONO).size(TEXT_LABEL))
        .padding([3.0, 7.0])
        .on_press(AppMessage::Wizard(message))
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

fn preset_name(diameter: f64) -> String {
    if let Some((label, _)) = diameter_presets().into_iter().find(|(_, d)| (*d - diameter).abs() <= EQ_TOL) {
        format!("{label} rocket")
    } else {
        format!("{:.0} mm rocket", diameter * 1000.0)
    }
}
