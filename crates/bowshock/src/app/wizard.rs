//! New Rocket Wizard: a compact 1-step modal that builds a flyable base rocket (nose, body tube,
//! motor mount, fins, parachute, default motor and nominal flight) from stock or custom dimensions.

use bowshock_build::build::BuildCtx;
use bowshock_model::snap::{MOTOR_DIAMETERS_MM, TUBE_SIZES};
use bowshock_model::{
    Bulkhead, DeployEvent, Deployment, Dim, FinSection, FlightDef, InternalKind, MassRole, MaterialId, MotorRef, NoseShape, PartKind, RadialKind, Rocket,
};
use bowshock_motors::{Motor, MotorDb};
use bowshock_sim::from_model::{balance, Phase};
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::field::{labeled, LABEL_W};
use bowshock_ui::widgets::modal::modal;
use bowshock_ui::widgets::segmented::segmented;
use bowshock_ui::widgets::unit_input::unit_input;
use iced::widget::{column, row, text, Space};
use iced::{Background, Center, Element, Fill, Task, Theme, Widget};

use crate::app::{Ctx, Message as AppMessage, Mode};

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
    NoseShape(NoseShape),
    FinCount(u8),
    MotorDiameter(f64),
    Create,
}

/// State of the New Rocket Wizard modal.
#[derive(Debug, Clone)]
pub struct NewRocketWizard {
    open: bool,
    pub diameter: f64,
    pub body_length: f64,
    pub nose_shape: NoseShape,
    pub fin_count: u8,
    pub motor_diameter: f64,
}

impl Default for NewRocketWizard {
    fn default() -> Self {
        Self::new()
    }
}

impl NewRocketWizard {
    pub fn new() -> Self {
        let diameter = tube_size("3 in").1;
        NewRocketWizard {
            open: false,
            diameter,
            body_length: auto_body_length(diameter),
            nose_shape: NoseShape::TangentOgive,
            fin_count: 3,
            motor_diameter: default_motor_for(diameter),
        }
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
                self.motor_diameter = default_motor_for(self.diameter);
            }
            Message::Diameter(d) => {
                self.diameter = d.clamp(MIN_DIAMETER, MAX_DIAMETER);
                let opts = motor_options(self.diameter);
                if !opts.iter().any(|o| (o.diameter - self.motor_diameter).abs() <= EQ_TOL) {
                    self.motor_diameter = default_motor_for(self.diameter);
                }
            }
            Message::BodyLength(l) => {
                self.body_length = l.clamp(MIN_LENGTH, MAX_LENGTH);
            }
            Message::NoseShape(shape) => self.nose_shape = shape,
            Message::FinCount(n) => self.fin_count = if n == 4 { 4 } else { 3 },
            Message::MotorDiameter(d) => {
                self.motor_diameter = d.clamp(MIN_DIAMETER, self.diameter);
            }
            Message::Create => {
                let rocket = self.build(ctx.physics.motors());
                ctx.doc.replace(rocket, None);
                ctx.loaded();
                ctx.drag.reload();
                ctx.mode = Mode::Build;
                self.open = false;
            }
        }
        Task::none()
    }

    /// Builds a clean, flyable rocket from the current wizard fields.
    pub fn build(&self, db: &MotorDb) -> Rocket {
        let d = self.diameter.clamp(MIN_DIAMETER, MAX_DIAMETER);
        let body_len = self.body_length.clamp(MIN_LENGTH, MAX_LENGTH);
        let motor_d = self.motor_diameter.clamp(MIN_DIAMETER, d);
        let wall: f64 = if d <= 0.030 {
            0.0004
        } else if d <= 0.050 {
            0.0010
        } else if d <= 0.080 {
            0.0016
        } else {
            0.0020
        };
        let nose_len = ((3.5 * d * 1000.0).round() / 1000.0).max(0.05);
        let shoulder_len = (0.75 * d).clamp(0.02, (body_len * 0.15).max(0.02));

        let mut r = Rocket::default();
        r.name = preset_name(d);

        // Nose cone.
        let nose = r.insert(0, PartKind::NoseCone { shape: self.nose_shape, length: nose_len, diameter: d, tip_radius: 0.0 }).unwrap();
        let _ = r.set_material(nose, if d < 0.060 { MaterialId::POLYSTYRENE } else { MaterialId::FIBERGLASS });
        let _ = r.set_thickness(nose, wall.max(0.0012));
        let _ = r.set_dim(nose, Dim::ShoulderLength, shoulder_len);

        // Body tube.
        let body = r.insert(1, PartKind::BodyTube { length: body_len, diameter: d }).unwrap();
        let _ = r.set_material(body, if d < 0.070 { MaterialId::CARDBOARD } else { MaterialId::KRAFT_PHENOLIC });
        let _ = r.set_thickness(body, wall);

        // Motor mount (and centering rings when sub-diameter with radial clearance).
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

        if airframe_bore - mount_od >= 0.002 {
            let ring_t = (d * 0.06).clamp(0.003, 0.009);
            for (at, label) in [(mount_offset, "Forward centering ring"), ((body_len - ring_t).max(0.0), "Aft centering ring")] {
                let ring = r.attach_internal(body, at, InternalKind::Bulkhead(Bulkhead::new(ring_t))).unwrap();
                let _ = r.set_name(ring, Some(label.to_string()));
                let _ = r.set_material(ring, MaterialId::AIRCRAFT_PLYWOOD);
            }
        }

        // Fins (scaled for solid static stability for 3 or 4 fins).
        let root_chord = (1.8 * d).min(body_len * 0.35).max(0.03);
        let tip_chord = 0.45 * root_chord;
        let span = if self.fin_count == 3 { 1.25 * d } else { 1.10 * d };
        let sweep = 0.55 * root_chord;
        let fin_t = if d < 0.045 {
            0.0024
        } else if d < 0.080 {
            0.0032
        } else {
            0.0048
        };
        let fins = r
            .attach_radial(
                body,
                (body_len - root_chord).max(0.0),
                0.0,
                self.fin_count,
                RadialKind::FinSet { root_chord, tip_chord, span, sweep, thickness: fin_t },
            )
            .unwrap();
        let _ = r.set_material(
            fins,
            if d < 0.045 {
                MaterialId::BALSA
            } else if d < 0.080 {
                MaterialId::BIRCH_PLYWOOD
            } else {
                MaterialId::FIBERGLASS
            },
        );
        let _ = r.set_fin_section(fins, FinSection::Rounded);

        // Recovery: shock cord + parachute forward in the body tube.
        let cord_len = (3.0 * (nose_len + body_len)).clamp(0.5, 4.0);
        let cord_pack = (0.04 * body_len).clamp(0.015, 0.08);
        let cord = r.attach_internal(body, 0.005, InternalKind::ShockCord { length: cord_len, packed_length: cord_pack }).unwrap();
        let _ = r.set_material(cord, if d < 0.050 { MaterialId::ELASTIC_CORD_2MM } else { MaterialId::KEVLAR_LINE });

        let chute_dia = (d * 12.0).clamp(0.30, 1.50);
        let chute_pack = (0.14 * body_len).clamp(0.04, (mount_offset - shoulder_len).max(0.04));
        let chute_offset = (shoulder_len + 0.005).min((mount_offset - chute_pack).max(0.01));
        let chute = r
            .attach_internal(
                body,
                chute_offset,
                InternalKind::Parachute {
                    diameter: chute_dia,
                    cd: 0.8,
                    line_count: if chute_dia < 0.5 { 6 } else { 8 },
                    line_length: chute_dia,
                    line_material: if d < 0.050 { MaterialId::BRAIDED_NYLON_2MM } else { MaterialId::BRAIDED_NYLON_3MM },
                    packed_length: chute_pack,
                    packed_diameter: None,
                    deploy: Deployment { event: DeployEvent::Ejection, delay: 0.0 },
                },
            )
            .unwrap();

        // Fit a default motor from the catalogue so Simulate/Analyze work immediately.
        let mount_id = (mount_od - 2.0 * mount_wall).max(0.0);
        if let Some(motor) = pick_default_motor(&r, db, mount, mount_id, mount_len) {
            let cfg = r.active_config_id();
            let _ = r.set_motor(cfg, mount, Some(MotorRef::new(motor.designation.clone(), motor.manufacturer.clone())));
            if let Some(delay) = pick_delay(motor) {
                let _ = r.set_motor_shipped(cfg, mount, motor.shipped_delay());
                let _ = r.set_motor_delay(cfg, mount, delay);
            } else {
                let _ = r.set_motor_delay(cfg, mount, f64::INFINITY);
                // Plugged motor: switch parachute deployment to apogee so no ejection-charge warning fires.
                let _ = r.set_deployment(cfg, chute, Deployment { event: DeployEvent::Apogee, delay: 0.0 });
            }
        }

        // Tail-heavy setups (e.g. minimum diameter or short custom bodies) get nose ballast to stay safely stable.
        if let Ok(bal) = balance(&r, db, Phase::Full, 0.3, 0.0, true) {
            let target_cal = 1.4;
            if bal.margin_cal < 1.2 && bal.reference_diameter > 0.0 {
                let z_target = bal.cp - target_cal * bal.reference_diameter;
                let bal_len = (0.15 * nose_len).clamp(0.015, 0.05);
                let bal_off = (0.15 * nose_len).min((nose_len - bal_len).max(0.0));
                let z_bal = bal_off + 0.5 * bal_len;
                if z_target > z_bal + 1e-3 && bal.cg > z_target {
                    let mass = bal.mass * (bal.cg - z_target) / (z_target - z_bal);
                    if mass.is_finite() && mass > 0.0 {
                        let id = r
                            .attach_internal(nose, bal_off, InternalKind::MassComponent { mass, length: bal_len, diameter: None, role: MassRole::Ballast })
                            .unwrap();
                        let _ = r.set_name(id, Some("Nose ballast".to_string()));
                    }
                }
            }
        }

        let mut flight = FlightDef::nominal(1);
        flight.conditions.rail_length = if d < 0.045 { 1.2 } else { 1.8 };
        r.set_flights(vec![flight]);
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

        let nose_shapes =
            [(NoseShape::TangentOgive, "Ogive"), (NoseShape::VonKarman, "Von Kármán"), (NoseShape::Conical, "Conical"), (NoseShape::Elliptical, "Elliptical")];
        let nose_row = labeled("Nose shape", segmented(&nose_shapes, self.nose_shape, move |s| wrap(Message::NoseShape(s))));

        let fins_row = labeled("Fin count", segmented(&[(3u8, "3"), (4u8, "4")], self.fin_count, move |n| wrap(Message::FinCount(n))));

        let motor_chips: Vec<Element<'a, AppMessage>> = motor_options(self.diameter)
            .into_iter()
            .map(|opt| {
                let active = (self.motor_diameter - opt.diameter).abs() <= EQ_TOL;
                chip_button(opt.label(), active, Message::MotorDiameter(opt.diameter))
            })
            .collect();
        let motor_row = labeled("Motor mount", row(motor_chips).spacing(SPACE_1).align_y(Center).boxed());

        let blurb = text("Creates a flyable starter airframe with nose cone, body tube, motor mount, fins, parachute and a nominal flight.")
            .size(TEXT_BODY)
            .style(theme::muted);

        let fields = column![diameter_input, presets_row, length_input, nose_row, fins_row, motor_row].spacing(SPACE_2);
        let body = column![blurb, fields].spacing(SPACE_3 + 2.0).boxed();

        let cancel: Element<'a, AppMessage> = button("Cancel", Weight::Secondary).key("Esc").on_press(wrap(Message::Close)).into();
        let create: Element<'a, AppMessage> = button("Create rocket", Weight::Primary).key("↵").on_press(wrap(Message::Create)).into();
        let buttons = row![Space::new().width(Fill), cancel, create].spacing(SPACE_2).align_y(Center).boxed();

        Some(modal("New rocket wizard", body, buttons, MODAL_W, nothing(), wrap(Message::Close)))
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

fn pick_delay(motor: &Motor) -> Option<f64> {
    if motor.delays.is_empty() {
        return None;
    }
    let target = 7.0;
    motor.delays.iter().copied().min_by(|a, b| (a - target).abs().total_cmp(&(b - target).abs()))
}

fn pick_default_motor<'a>(rocket: &Rocket, db: &'a MotorDb, mount: bowshock_model::PartId, mount_id: f64, mount_len: f64) -> Option<&'a Motor> {
    let mut fits: Vec<&'a Motor> = db.fitting(mount_id, Some(mount_len)).filter(|m| m.burn_time() > 0.0 && m.average_thrust() > 0.0).collect();
    if fits.is_empty() {
        return None;
    }
    // Prefer in-production motors with ejection delays; fall back cleanly if none exist (e.g. 75/98 mm).
    let active: Vec<&'a Motor> = fits.iter().copied().filter(|m| !m.discontinued()).collect();
    if !active.is_empty() {
        fits = active;
    }
    let with_delay: Vec<&'a Motor> = fits.iter().copied().filter(|m| !m.delays.is_empty()).collect();
    if !with_delay.is_empty() {
        fits = with_delay;
    }
    fits.sort_by(|a, b| a.total_impulse().total_cmp(&b.total_impulse()));

    let dry_mass = rocket.dry_mass().mass;
    let mut probe = rocket.clone();
    let cfg = probe.active_config_id();

    let mut good: Vec<&'a Motor> = Vec::new();
    for m in &fits {
        let twr = m.average_thrust() / ((dry_mass + m.total_mass) * 9.80665);
        if twr < 5.0 {
            continue;
        }
        let _ = probe.set_motor(cfg, mount, Some(MotorRef::new(m.designation.clone(), m.manufacturer.clone())));
        if balance(&probe, db, Phase::Full, 0.3, 0.0, true).is_ok_and(|b| b.margin_cal >= 1.0) {
            good.push(m);
        }
    }
    if !good.is_empty() {
        return Some(good[good.len() / 3]);
    }
    let strong: Vec<&'a Motor> = fits.iter().copied().filter(|m| m.average_thrust() / ((dry_mass + m.total_mass) * 9.80665) >= 8.0).collect();
    if !strong.is_empty() {
        return Some(strong[strong.len() / 3]);
    }
    fits.first().copied()
}
