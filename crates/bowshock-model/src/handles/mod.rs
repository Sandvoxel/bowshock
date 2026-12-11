//! Direct-edit dimensions: every geometric dimension of a part as a [`Dim`], read with [`crate::Rocket::dim`], written with [`crate::Rocket::set_dim`]
//! (limited, with the reason), and listed per part as [`HandleSpec`]s for the viewport's handles. All values SI: metres and radians.

mod edit;
mod fin;
mod limits;
mod read;
mod specs;
#[cfg(test)]
mod tests;

/// One geometric dimension of a part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dim {
    /// Length along the axis (axial part, inner tube, coupler, mass component, launch lug).
    Length,
    /// Length of an axial part, an inner tube or a coupler dragged from its *fore* end: the aft end stays where it is (the
    /// part grows or shrinks forward). Reads and clamps as [`Dim::Length`].
    ForeLength,
    /// The part's (aft) outer diameter: nose base, tube, transition aft, inner tube or coupler outer, lug diameter.
    Diameter,
    /// A transition's fore diameter.
    ForeDiameter,
    /// Shell wall thickness (axial parts, inner tubes, couplers).
    Wall,
    /// Nose shape parameter (Haack `C`, power-series `n`).
    Shape,
    /// Radius of a nose cone's spherical tip (0 is pointed).
    TipRadius,
    /// Offset of the fore edge from the parent's fore face (radial and internal parts).
    Position,
    /// Fin span (the height above the surface).
    Span,
    /// Fin root chord.
    RootChord,
    /// Fin tip chord.
    TipChord,
    /// Fin sweep.
    Sweep,
    /// Plate, ring, bulkhead or engine-block thickness.
    Thickness,
    /// Thickness of the cap of a stepped bulkhead.
    Cap,
    /// How deep the sides of a cup reach aft of its disc.
    CupDepth,
    /// Fin cant angle.
    Cant,
    /// Angle of the first copy around the axis.
    Angle,
    /// Clear distance from the parent's surface to a pod.
    Gap,
    /// Rail button height.
    Height,
    /// Hole diameter of a ring.
    InnerDiameter,
    /// How far a motor mount's motor sticks out behind it.
    Overhang,
    /// Packed length of recovery gear.
    PackedLength,
    /// Length of the aft shoulder (nose cones and transitions).
    ShoulderLength,
    /// Outer diameter of the aft shoulder (follows the tube it enters until set).
    ShoulderDiameter,
    /// Wall thickness of the aft shoulder.
    ShoulderThickness,
    /// Length of a transition's fore shoulder.
    ForeShoulderLength,
    /// Outer diameter of a transition's fore shoulder.
    ForeShoulderDiameter,
    /// Wall thickness of a transition's fore shoulder.
    ForeShoulderThickness,
    /// Radius of the fillet along a fin's root.
    FilletRadius,
    /// How far a bay coupler reaches out of the front of its band (the offset and length follow; the aft end stays).
    BayReachFore,
    /// How far a bay coupler reaches out of the back of its band (the length follows; the fore end stays).
    BayReachAft,
    /// Thickness of the disc of a bay's fore end (the plug, where the end is stepped).
    BayForeThickness,
    /// Thickness of the disc of a bay's aft end (the plug, where the end is stepped).
    BayAftThickness,
    /// Thickness of the cap of a bay's stepped fore end.
    BayForeCap,
    /// Thickness of the cap of a bay's stepped aft end.
    BayAftCap,
    /// Number of threaded rods through a bay (a whole number; 0 for none).
    BayRods,
    /// Diameter of a bay's threaded rods.
    BayRodDiameter,
    /// A freeform fin's vertex (moved with [`crate::Rocket::set_vertex`], not [`crate::Rocket::set_dim`]).
    Vertex(usize),
}

impl Dim {
    /// The name shown on handle labels and tags (upper case).
    pub fn label(self) -> String {
        match self {
            Dim::Length | Dim::ForeLength => "LENGTH".into(),
            Dim::Diameter => "DIAMETER".into(),
            Dim::ForeDiameter => "FORE DIAMETER".into(),
            Dim::Wall => "WALL".into(),
            Dim::Shape => "SHAPE".into(),
            Dim::TipRadius => "TIP RADIUS".into(),
            Dim::Position => "POSITION".into(),
            Dim::Span | Dim::Height => "HEIGHT".into(),
            Dim::RootChord => "ROOT CHORD".into(),
            Dim::TipChord => "TIP CHORD".into(),
            Dim::Sweep => "SWEEP".into(),
            Dim::Thickness => "THICKNESS".into(),
            Dim::Cap => "CAP THICKNESS".into(),
            Dim::CupDepth => "CUP DEPTH".into(),
            Dim::Cant => "CANT".into(),
            Dim::Angle => "ANGLE".into(),
            Dim::Gap => "GAP".into(),
            Dim::InnerDiameter => "INNER DIAMETER".into(),
            Dim::Overhang => "OVERHANG".into(),
            Dim::PackedLength => "PACKED LENGTH".into(),
            Dim::ShoulderLength => "SHOULDER LENGTH".into(),
            Dim::ShoulderDiameter => "SHOULDER DIAMETER".into(),
            Dim::ShoulderThickness => "SHOULDER THICKNESS".into(),
            Dim::ForeShoulderLength => "FORE SHOULDER LENGTH".into(),
            Dim::ForeShoulderDiameter => "FORE SHOULDER DIAMETER".into(),
            Dim::ForeShoulderThickness => "FORE SHOULDER THICKNESS".into(),
            Dim::FilletRadius => "FILLET RADIUS".into(),
            Dim::BayReachFore => "REACH FORE".into(),
            Dim::BayReachAft => "REACH AFT".into(),
            Dim::BayForeThickness => "FORE CLOSURE".into(),
            Dim::BayAftThickness => "AFT CLOSURE".into(),
            Dim::BayForeCap => "FORE CAP".into(),
            Dim::BayAftCap => "AFT CAP".into(),
            Dim::BayRods => "RODS".into(),
            Dim::BayRodDiameter => "ROD DIAMETER".into(),
            Dim::Vertex(i) => format!("VERTEX {}", i + 1),
        }
    }

    /// Whether the dimension is one of an avionics bay's ([`crate::Rocket::bay`]).
    pub fn is_bay(self) -> bool {
        matches!(
            self,
            Dim::BayReachFore
                | Dim::BayReachAft
                | Dim::BayForeThickness
                | Dim::BayAftThickness
                | Dim::BayForeCap
                | Dim::BayAftCap
                | Dim::BayRods
                | Dim::BayRodDiameter
        )
    }
}

/// The shape of a handle: a square moves in a straight line, a circle along an arc or a curve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleKind {
    /// A length, diameter, thickness or position.
    Linear,
    /// An angle around the axis.
    Angular,
    /// A shape setting, slid along the profile.
    Curve,
}

/// Where a handle is seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleView {
    /// On the part, side-on.
    Side,
    /// In the aft-view inset (thickness, angles around the axis).
    Aft,
    /// Inside the shell: shown in Cutaway.
    Inside,
}

/// One handle of a part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandleSpec {
    /// The dimension it edits.
    pub dim: Dim,
    /// Square or circle.
    pub kind: HandleKind,
    /// Shown on select (the rest need `Alt` or the 2D profile).
    pub primary: bool,
    /// Where it is drawn.
    pub view: HandleView,
}

/// The shoulder a dimension belongs to: `(aft, field)` with field 0 length, 1 outer diameter, 2 wall.
fn shoulder_dim(dim: Dim) -> Option<(bool, u8)> {
    Some(match dim {
        Dim::ShoulderLength => (true, 0),
        Dim::ShoulderDiameter => (true, 1),
        Dim::ShoulderThickness => (true, 2),
        Dim::ForeShoulderLength => (false, 0),
        Dim::ForeShoulderDiameter => (false, 1),
        Dim::ForeShoulderThickness => (false, 2),
        _ => return None,
    })
}

/// The result of an applied edit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DimEdit {
    /// The value that was set (the request, limited).
    pub applied: f64,
    /// Why the request was limited, if it was.
    pub limited: Option<&'static str>,
}
