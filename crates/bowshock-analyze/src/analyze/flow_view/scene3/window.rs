//! The part of the grid the cut sheets show.

use bowshock_cfd::Field3;

/// The part of the grid a cut sheet shows: the grid reaches tens of body lengths, the picture is of the rocket and its shock. The sheets
/// are built from the cells that touch it and clipped to it exactly on the GPU.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    /// Axial range (the solver's `x`).
    pub x: (f32, f32),
    /// Largest distance from the axis.
    pub r_max: f32,
}

impl Window {
    /// A little ahead of the nose, to a quarter of a body length behind the base, out to about half a body length (at least three
    /// radii of the widest part) from the axis; for the vehicle box `bounds` in the world frame.
    pub fn around((lo, hi): ([f32; 3], [f32; 3])) -> Window {
        let length = (hi[2] - lo[2]).max(1e-6);
        let radius = hi[0].abs().max(lo[0].abs()).max(hi[1].abs()).max(lo[1].abs());
        Window { x: (lo[2] - 0.2 * length, lo[2] + 1.25 * length), r_max: (0.45 * length).max(3.0 * radius) }
    }

    /// This window grown by `s` about the vehicle `bounds` (world frame): the axial range from the nose and the radius.
    pub fn scaled(&self, s: f32, (lo, hi): ([f32; 3], [f32; 3])) -> Window {
        let (nose, tail) = (lo[2], hi[2]);
        Window { x: (nose - s * (nose - self.x.0), tail + s * (self.x.1 - tail)), r_max: self.r_max * s }
    }

    /// The whole grid of `f`.
    pub fn everything(f: &Field3) -> Window {
        let (lo, hi) = f.bounds();
        let r = f.nodes.iter().map(|p| p[1].hypot(p[2])).fold(0.0f32, f32::max);
        Window { x: (lo[0] - 1.0, hi[0] + 1.0), r_max: r + 1.0 }
    }

    /// Whether the point `p` (solver frame) is inside.
    pub fn contains(&self, p: [f32; 3]) -> bool {
        p[0] >= self.x.0 && p[0] <= self.x.1 && p[1].hypot(p[2]) <= self.r_max
    }

    /// Whether a quad with these corners (solver frame) touches the window.
    pub fn overlaps(&self, corners: [[f32; 3]; 4]) -> bool {
        let (mut x_lo, mut x_hi, mut r_lo) = (f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY);
        for p in corners {
            x_lo = x_lo.min(p[0]);
            x_hi = x_hi.max(p[0]);
            r_lo = r_lo.min(p[1].hypot(p[2]));
        }
        x_hi >= self.x.0 && x_lo <= self.x.1 && r_lo <= self.r_max
    }
}

/// How far from the vehicle the cut sheets reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Extent {
    /// The default window: the rocket and its shock.
    #[default]
    Near,
    /// 2.5 times that, for a bow shock or a wake that leaves it.
    Wide,
    /// The whole grid.
    Far,
}

impl Extent {
    /// All three, in the order of the buttons.
    pub const ALL: [Extent; 3] = [Extent::Near, Extent::Wide, Extent::Far];

    /// The button label.
    pub fn name(self) -> &'static str {
        match self {
            Extent::Near => "Near",
            Extent::Wide => "Wide",
            Extent::Far => "Far field",
        }
    }
}
