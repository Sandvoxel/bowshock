//! The flow viewer: the meridian slice of a solved flow (mirrored about the axis, coloured by Mach, Cp or schlieren, with the wall Cp under it) or the 3D scene.
//! The cells are drawn by the GPU ([`gpu`], [`gpu3`]); a canvas on top draws what is small and takes the mouse.

pub(in crate::analyze) mod axi;
mod bar;
mod camera;
mod common;
mod gpu;
mod gpu3;
mod map;
mod meridian;
mod overlay;
mod pick3;
mod picker;
mod prepared;
mod scene3;
mod scene_view;
mod screen;
mod state;

#[cfg(feature = "cfd")]
pub(in crate::analyze) use scene3::decode_fixture;
pub use screen::{centre, default_mach};
pub use state::State;

use iced::{Point, Size, Vector};
use map::Scalar;
use scene_view::SceneMsg;

/// What the solve screen gives most of its room to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Emphasis {
    /// The flow picture, the Cd curve a strip under it.
    #[default]
    Flow,
    /// The Cd curve, the flow picture a strip over it.
    Curve,
}

/// How the flow is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Side-on: the meridian plane (two different halves at an angle of attack), the wall Cp under it.
    Side,
    /// The 3D scene: the wall surface and cut sheets, orbited with the mouse.
    Scene,
}

impl Mode {
    /// Both, in the order of the buttons.
    pub const ALL: [Mode; 2] = [Mode::Side, Mode::Scene];

    /// The button label.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Side => "Side view",
            Mode::Scene => "3D",
        }
    }
}

/// The flow viewer's messages.
#[derive(Debug, Clone)]
pub enum Msg {
    /// Colour by another quantity.
    Scalar(Scalar),
    /// Show or hide the cell edges.
    Grid,
    /// Frame the body again.
    Fit,
    /// The picture was dragged by this many pixels.
    Pan(Vector),
    /// Zoom by `factor` about the pixel `at` of the picture.
    Zoom { factor: f32, at: Point },
    /// The pointer is at this pixel of the viewer (`None`: it left).
    Hover(Option<Point>),
    /// The picture's rectangle has this size.
    Resized(Size),
    /// The Flow field view of a finished table was opened or closed.
    Open(bool),
    /// The Mach number of the Flow field view moves by this many table points.
    Step(i32),
    /// The Mach number of the Flow field view is this one.
    Pick(f64),
    /// The angle of attack of the Flow field view moves by this many angles of the result.
    AlphaStep(i32),
    /// The solve screen's emphasis.
    Emphasis(Emphasis),
    /// Draw the flow side-on or as the 3D scene.
    Mode(Mode),
    /// A message of the 3D scene.
    Scene(SceneMsg),
    /// Fit the side view's colour range to what is on screen.
    FitRange,
    /// Back to the picture's own colour range.
    ResetRange,
}

/// What is under the pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hover {
    /// The pixel in the viewer.
    pub at: Point,
    /// The point of the meridian plane (`r` is a radius).
    pub x: f64,
    pub r: f64,
    /// The pointer is over the picture (rather than the wall Cp plot under it).
    pub in_field: bool,
    /// The flow cell there, if any.
    pub cell: Option<usize>,
    /// The pointer is below the axis, over the other half of a picture whose halves differ.
    pub lower: bool,
}
