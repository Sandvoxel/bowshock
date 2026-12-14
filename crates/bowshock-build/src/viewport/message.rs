//! The viewport's messages and the choices they carry.

use std::time::Instant;

use bowshock_model::{ParkedId, PartId};
use glam::IVec3;
use iced::{Rectangle, Size, Vector};

use crate::viewport::manipulate::{self, Hover};
use crate::viewport::pick::{Pick, SurfaceTarget};
use bowshock_app_core::render::mesh::Cut;
use bowshock_app_core::render::scene::InsideView;

/// 3D or the side-on 2D profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Projection {
    /// Free orbit.
    ThreeD,
    /// Locked side-on.
    Profile,
}

/// The toolbar's grid step: what a plain handle drag moves by, metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridStep(pub f64);

impl GridStep {
    /// The choices, metres.
    pub const ALL: [GridStep; 5] = [GridStep(0.0001), GridStep(0.0005), GridStep(0.001), GridStep(0.005), GridStep(0.01)];
}

/// The viewport's messages: camera, toolbar, and what its overlays report.
#[derive(Debug, Clone)]
pub enum Message {
    /// Orbit by a drag of this many px.
    Orbit(Vector),
    /// Pan by a drag of this many px.
    Pan(Vector),
    /// Move the view this many metres along the rocket's axis (positive: towards the tail), as the zoomed lanes travel.
    Travel(f32),
    /// Zoom by `factor` about `offset` px from the viewport centre (y down).
    Zoom { factor: f32, offset: Vector },
    /// Fit the model into a viewport of this logical size.
    Fit(Size),
    /// The viewport changed size or place in the window (remembered so [`View::fit`] knows the size to fit to and where the
    /// cursor is in the viewport).
    Resized(Rectangle),
    /// Snap to a ViewCube region: each component in {-1, 0, 1}, not all zero. The camera ends up looking along `-dir`.
    Snap(IVec3),
    /// Return to the home view.
    Home,
    /// Turn the picture a quarter turn about the view direction: `1` clockwise, `-1` anticlockwise (ViewCube roll arrows).
    Roll(i8),
    /// Turn the picture by a drag of this many px (`Alt` + right-drag).
    RollBy(Vector),
    /// Animation frame.
    Tick(Instant),
    /// The toolbar's 3D / 2D switch.
    Projection(Projection),
    /// The toolbar's Solid / Cutaway / X-ray / Exploded switch (also keys `1`..`4`).
    InsideView(InsideView),
    /// The toolbar's snap step.
    Step(GridStep),
    /// Hide or show the Build screen's side panes.
    ToggleSidePanes,
    /// What is under the cursor changed.
    Hover(Hover),
    /// A click on a part (or on empty space, `None`). Two on the same part in quick succession focus it; two on empty space fit.
    Select(Option<Pick>),
    /// Select a part by id (a click on a part in the exploded view).
    SelectPart(Option<PartId>),
    /// Shift-click or Cmd/Ctrl-click on a part: adds it to the selection or, if selected, removes it.
    Toggle(Pick),
    /// Right-click in place on a part: select it (unless it is already selected) and open its context menu.
    PartMenu(Pick),
    /// A click on a parked section's ghost: select it.
    SelectParked(ParkedId),
    /// A parked section's ghost was pressed and dragged: carry it back (see `drag::start_parked`).
    GrabParked(ParkedId),
    /// The same with Ctrl/Cmd held: a copy of the section is in hand and the ghost stays.
    GrabParkedCopy(ParkedId),
    /// Select the separation of this stage (a click on its diamond).
    SelectSeparation(usize),
    /// The separation diamond of this stage was dragged: it now sits at the joint just aft of this airframe part (`None`: the
    /// automatic joint). The first one opens the drag's single undo step.
    SeparationTo(usize, Option<PartId>),
    /// The diamond was released (`true`: keep the move as one undo step) or Esc was pressed (`false`: put it back).
    SeparationEnd(bool),
    /// A part was pressed and dragged: pick it up.
    Grab(Pick),
    /// A part was pressed and dragged with Ctrl/Cmd held: a copy of it is in hand, the part itself stays put.
    GrabCopy(Pick),
    /// An axial part was pressed `f64` metres behind its fore face: if it is then picked up, this is where it is held.
    Held(PartId, f64),
    /// A handle edit (see `manipulate`).
    Edit(manipulate::Edit),
    /// Focus a part: turn square-on to it in an orthographic view that fills the viewport with it, and select it (also sent by a
    /// double-click on a Station Lanes bar).
    Focus(PartId),
    /// Go back from a focus (`Esc`).
    ExitFocus,
    /// The cutaway wedge changed (the section handle).
    Cut(Cut),
    /// The dragged axial part's nearest attach node changed.
    SnapNode(Option<usize>),
    /// The dragged radial part's surface target changed, and whether it has been pulled free of the rocket it came from.
    Surface(Option<SurfaceTarget>, bool),
    /// Released over the viewport with an axial part carried: the app decides what that does (`drag::end_carry`).
    DropAxial,
    /// Released over the viewport with a radial part carried.
    DropRadial,
    /// The dragged internal part's landing changed.
    InternalTarget(Option<crate::drag::InternalTarget>),
    /// Released over the viewport with an internal part carried.
    DropInternal,
    /// Pressed over the viewport with a part held and no button down (click to place): puts it down on its target, if it has one.
    PlaceHere,
    /// The mouse wheel turned during a radial drag: one step through the symmetry counts (like `X` / `Shift+X`), no zoom.
    CopiesStep(bool),
    /// The dragged axial part's nearest attach node is on a pod's stack: `(pod, node index)`.
    SnapPodNode(Option<(PartId, usize)>),
    /// The dragged axial part is over a tube's side: it would attach radially there (it becomes a pod).
    AxialSurface(Option<SurfaceTarget>),
}
