//! `FieldRef` and the dimension keys used in the text form of a reference (`body_tube#3.od`).

use crate::{Dim, PartId};

/// The key of a dimension in the text form of a reference.
pub fn dim_key(dim: Dim) -> String {
    match dim {
        Dim::Length => "length".into(),
        Dim::ForeLength => "fore_length".into(),
        Dim::Diameter => "od".into(),
        Dim::ForeDiameter => "fore_od".into(),
        Dim::Wall => "wall".into(),
        Dim::Shape => "shape".into(),
        Dim::Position => "position".into(),
        Dim::Span => "span".into(),
        Dim::RootChord => "root_chord".into(),
        Dim::TipChord => "tip_chord".into(),
        Dim::Sweep => "sweep".into(),
        Dim::Thickness => "thickness".into(),
        Dim::Cap => "cap".into(),
        Dim::CupDepth => "cup_depth".into(),
        Dim::Cant => "cant".into(),
        Dim::Angle => "angle".into(),
        Dim::Gap => "gap".into(),
        Dim::Height => "height".into(),
        Dim::InnerDiameter => "id".into(),
        Dim::Overhang => "overhang".into(),
        Dim::PackedLength => "packed_length".into(),
        Dim::ShoulderLength => "shoulder_length".into(),
        Dim::ShoulderDiameter => "shoulder_od".into(),
        Dim::ShoulderThickness => "shoulder_thickness".into(),
        Dim::ForeShoulderLength => "fore_shoulder_length".into(),
        Dim::ForeShoulderDiameter => "fore_shoulder_od".into(),
        Dim::ForeShoulderThickness => "fore_shoulder_thickness".into(),
        Dim::FilletRadius => "fillet".into(),
        Dim::TipRadius => "tip_radius".into(),
        Dim::BayReachFore => "bay_reach_fore".into(),
        Dim::BayReachAft => "bay_reach_aft".into(),
        Dim::BayForeThickness => "bay_fore_thickness".into(),
        Dim::BayAftThickness => "bay_aft_thickness".into(),
        Dim::BayForeCap => "bay_fore_cap".into(),
        Dim::BayAftCap => "bay_aft_cap".into(),
        Dim::BayRods => "bay_rods".into(),
        Dim::BayRodDiameter => "bay_rod_od".into(),
        Dim::Vertex(i) => format!("vertex{i}"),
    }
}

/// The dimension a key names, the inverse of [`dim_key`].
pub fn dim_from_key(key: &str) -> Option<Dim> {
    Some(match key {
        "length" => Dim::Length,
        "fore_length" => Dim::ForeLength,
        "od" => Dim::Diameter,
        "fore_od" => Dim::ForeDiameter,
        "wall" => Dim::Wall,
        "shape" => Dim::Shape,
        "position" => Dim::Position,
        "span" => Dim::Span,
        "root_chord" => Dim::RootChord,
        "tip_chord" => Dim::TipChord,
        "sweep" => Dim::Sweep,
        "thickness" => Dim::Thickness,
        "cap" => Dim::Cap,
        "cup_depth" => Dim::CupDepth,
        "cant" => Dim::Cant,
        "angle" => Dim::Angle,
        "gap" => Dim::Gap,
        "height" => Dim::Height,
        "id" => Dim::InnerDiameter,
        "overhang" => Dim::Overhang,
        "packed_length" => Dim::PackedLength,
        "shoulder_length" => Dim::ShoulderLength,
        "shoulder_od" => Dim::ShoulderDiameter,
        "shoulder_thickness" => Dim::ShoulderThickness,
        "fore_shoulder_length" => Dim::ForeShoulderLength,
        "fore_shoulder_od" => Dim::ForeShoulderDiameter,
        "fore_shoulder_thickness" => Dim::ForeShoulderThickness,
        "fillet" => Dim::FilletRadius,
        "tip_radius" => Dim::TipRadius,
        "bay_reach_fore" => Dim::BayReachFore,
        "bay_reach_aft" => Dim::BayReachAft,
        "bay_fore_thickness" => Dim::BayForeThickness,
        "bay_aft_thickness" => Dim::BayAftThickness,
        "bay_fore_cap" => Dim::BayForeCap,
        "bay_aft_cap" => Dim::BayAftCap,
        "bay_rods" => Dim::BayRods,
        "bay_rod_od" => Dim::BayRodDiameter,
        other => Dim::Vertex(other.strip_prefix("vertex")?.parse().ok()?),
    })
}

/// A dimension of a part: the unit a formula refers to. A reference to one fin of a linked group is the group's own, as the
/// group is one part in the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FieldRef {
    /// The part.
    pub part: PartId,
    /// Which dimension.
    pub dim: Dim,
}

impl FieldRef {
    /// A reference to `dim` of `part`.
    pub fn new(part: PartId, dim: Dim) -> Self {
        FieldRef { part, dim }
    }

    /// The text of the reference's token without braces, `body_tube#3.od`; `name` is the part's name (slugged).
    pub fn token(self, name: &str) -> String {
        format!("{}#{}.{}", slug(name), self.part, dim_key(self.dim))
    }

    /// Reads a token written by [`token`](Self::token) (with or without the name): returns the reference and the slug.
    pub fn from_token(token: &str) -> Option<(FieldRef, String)> {
        let (slug, rest) = token.trim().split_once('#')?;
        let (id, key) = rest.split_once('.')?;
        Some((FieldRef { part: id.trim().parse().ok()?, dim: dim_from_key(key.trim())? }, slug.trim().to_string()))
    }
}

/// A part name as a token slug: lower case letters and digits, other runs becoming one underscore.
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    out.trim_end_matches('_').to_string()
}
