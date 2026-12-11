//! What a cut sheet and the wall surface are coloured by.

use super::super::map::{GREY_DARK, GREY_LIGHT, RDBU, VIRIDIS};

/// What a cut sheet is coloured by, in the order of a `SheetVertex`'s values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scalar3 {
    /// Mach number, from 0.
    Mach,
    /// Pressure coefficient, symmetric about 0.
    Cp,
    /// Magnitude of the density gradient on a log scale.
    Schlieren,
    /// Eddy viscosity over molecular viscosity (RANS runs).
    Eddy,
}

impl Scalar3 {
    /// All four, in the order of the buttons.
    pub const ALL: [Scalar3; 4] = [Scalar3::Mach, Scalar3::Cp, Scalar3::Schlieren, Scalar3::Eddy];

    /// The button label.
    pub fn name(self) -> &'static str {
        match self {
            Scalar3::Mach => "Mach",
            Scalar3::Cp => "Cp",
            Scalar3::Schlieren => "Schlieren",
            Scalar3::Eddy => "Eddy ratio",
        }
    }

    /// Index among [`Scalar3::ALL`] (and in a vertex's values).
    pub fn index(self) -> usize {
        self as usize
    }

    /// The stops this scalar is coloured with.
    pub fn stops(self, dark: bool) -> &'static [[u8; 3]] {
        match (self, dark) {
            (Scalar3::Cp, _) => &RDBU,
            (Scalar3::Schlieren, true) => &GREY_DARK,
            (Scalar3::Schlieren, false) => &GREY_LIGHT,
            _ => &VIRIDIS,
        }
    }
}

/// What the wall surface is coloured by, in the order of a `WallVertex`'s values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallScalar {
    /// Pressure coefficient, symmetric about 0.
    Cp,
    /// Magnitude of the skin-friction coefficient vector, from 0.
    Cf,
}

impl WallScalar {
    /// Both, in the order of the buttons.
    pub const ALL: [WallScalar; 2] = [WallScalar::Cp, WallScalar::Cf];

    /// The button label.
    pub fn name(self) -> &'static str {
        match self {
            WallScalar::Cp => "Wall Cp",
            WallScalar::Cf => "Skin friction",
        }
    }

    /// Index among [`WallScalar::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }

    /// The stops this scalar is coloured with.
    pub fn stops(self) -> &'static [[u8; 3]] {
        match self {
            WallScalar::Cp => &RDBU,
            WallScalar::Cf => &VIRIDIS,
        }
    }
}
