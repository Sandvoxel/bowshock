//! Parameters of the 3-D grid: fins, domain, fin stack and the grid parameter set.

use crate::engine::axisymmetric::body_grid::{BaseGridParams, LargeGridParams};
use crate::engine::planform::Planform;
use crate::solver::three_d::grid::PartRoughness;
use crate::spec::FinProfile;
use std::f64::consts::PI;

/// Trapezoidal fins in nose diameters.
#[derive(Clone, Debug)]
pub struct Fins3 {
    pub count: u32,
    pub root_chord: f64,
    pub tip_chord: f64,
    /// Radial extent from the body surface to the tip.
    pub span: f64,
    /// Axial distance root leading edge to tip leading edge, positive aft.
    pub sweep: f64,
    /// Maximum thickness.
    pub thickness: f64,
    /// Distance by which the root trailing edge lies ahead of the body base (0 = flush).
    pub te_to_base: f64,
    pub profile: FinProfile,
    /// The outline when it is not the trapezoid of the four numbers above ([`Fins3::with_planform`] keeps them consistent with it).
    pub planform: Option<Planform>,
}

/// The chord at which a pointed or elliptical planform is cut at the tip, as a fraction of the root chord.
pub const TIP_CHORD_FLOOR: f64 = 0.04;

impl Fins3 {
    /// These fins with the outline `pf`: the four trapezoid numbers become the outline's (root chord, tip chord, span, tip leading-edge sweep) and the mesher follows it.
    pub fn with_planform(mut self, pf: Planform) -> Fins3 {
        self.root_chord = pf.root_chord();
        self.tip_chord = pf.tip_chord();
        self.span = pf.span();
        self.sweep = pf.sweep();
        self.planform = Some(pf);
        self
    }
}

/// Where the fins sit relative to the pitch plane of a half domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FinPhase {
    /// Fins at `pi/n + 2 pi m/n`: the pitch plane lies between two fins (the "x" orientation of four fins).
    Between,
    /// Fins at `2 pi m/n`: a fin lies in the pitch plane at `theta = 0` (the "+" orientation of four fins).
    InPlane,
}

/// The solved part of the body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Domain3 {
    /// `theta` in `[0, pi]`, the pitch plane a symmetry plane: any incidence in the pitch plane.
    Half { phase: FinPhase },
    /// `theta` in `[0, pi/n]` of a body with `n` fins (`fins` required), zero incidence.
    Sector,
    /// A single cell of angle `dtheta` of an axisymmetric flow (no fins), zero incidence; `nk` is ignored.
    Wedge { dtheta: f64 },
}

/// Default angle of a wedge domain, 2 degrees: against it the revolved area-preserving nodes change the drag of the 2D-parity body by at most 0.15 % up to 12 degrees.
pub const WEDGE_ANGLE: f64 = 2.0 * PI / 180.0;

/// Azimuthal spacing next to the fin sides of a wall-resolved grid: the cells of every gap grow from the fin face by `growth_bl` inside the boundary layer (`delta`) and `growth_out` beyond,
/// until two stacks meet in mid-gap or the mid-gap plane is reached. Heights are lateral distances at the fin root radius; `Grid3Params::nk` is not used.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FinStack {
    /// Height of the first cell next to a fin side \[d\].
    pub y1: f64,
    /// Thickness of the turbulent boundary layer on the fin \[d\]: the growth switches from `growth_bl` to `growth_out` there.
    pub delta: f64,
    pub growth_bl: f64,
    pub growth_out: f64,
}

impl FinStack {
    /// The stack for `y+ = y_plus` of the first cell on a flat plate of the fin's root chord `chord` \[d\] at `re_c = rho c d / mu` and the grid's largest Mach number `mach`:
    /// `cf = 0.027 Re_x^(-1/7)`, `delta = 0.37 chord Re_x^(-1/5)`, growth 1.25 in the layer and 1.35 outside.
    pub fn from_flow(re_c: f64, mach: f64, chord: f64, y_plus: f64) -> FinStack {
        let re_d = re_c * mach;
        let re_x = re_d * chord;
        let cf = 0.027 * re_x.powf(-1.0 / 7.0);
        FinStack { y1: y_plus / (re_d * (0.5 * cf).sqrt()), delta: 0.37 * chord * re_x.powf(-0.2), growth_bl: 1.25, growth_out: 1.35 }
    }
}

/// Grid parameters: the meridian grid of the 2D case (sting grid, or base-wake grid when `base` is set) plus the fins, the domain and the azimuthal resolution.
#[derive(Clone, Debug)]
pub struct Grid3Params {
    pub sting: LargeGridParams,
    /// The base-wake meridian grid: used instead of `sting` when set (fins stand on it as on the sting grid).
    pub base: Option<BaseGridParams>,
    pub fins: Option<Fins3>,
    /// Azimuthal cells over the domain (plan default `24 << level` over `[0, pi]`, see [`Grid3Params::default_nk`]); ignored with a `fin_stack`.
    pub nk: usize,
    /// Grid level: sets the cells over the fin root chord (`32 << level`) unless `fin_chord_cells` overrides it.
    pub level: u32,
    /// Cells over the fin root chord (`None`: `32 << level`).
    pub fin_chord_cells: Option<usize>,
    /// Cells across a fin's thickness (>= 1), in `k`: for the solid fin and the fluid columns ahead of and behind it; a half fin on a symmetry plane owns half, rounded down, at least one.
    /// With a `fin_stack` they add to the stack's cells; without, they come out of the domain's `nk`.
    pub fin_cells_across: usize,
    /// Radial cells from the body wall to the fin tip (`None`: the sting grid's own spacing, the tip row snapped to the nearest node). With `Some(n)` the radial fractions are regraded:
    /// `n` cells over the span, then a geometric fan (growth `<= 1.2`, at least the sting grid's outer count) to the far boundary; `nj` grows accordingly.
    pub span_cells: Option<usize>,
    pub domain: Domain3,
    /// Wall-resolved azimuthal spacing next to the fin sides (`None`: uniform cells in every gap, `nk` of them over the domain).
    pub fin_stack: Option<FinStack>,
    /// Roughness of the body and the fins, carried on the grid for the wall treatment (`Grid3::wall_ks`).
    pub roughness: PartRoughness,
    /// Rounded fins keep the first chord cell of the root row down the span (`FinPlan::row_offsets`); off by default.
    pub fin_le_rows: bool,
    /// A wide flat leading-edge face on a heavily swept fin (`wide_swept_flat`) takes `SWEPT_FLAT_ACROSS` cells across and a needle of `SWEPT_FLAT_LE_COLUMNS` columns; on by default.
    pub fin_across_swept: bool,
}

impl Grid3Params {
    /// Default azimuthal cell count of a grid level.
    pub fn default_nk(level: u32) -> usize {
        24usize << level
    }

    /// Half domain on the sting grid, fins between the pitch plane and each other (the layout of the incidence solves).
    pub fn half(sting: LargeGridParams, fins: Option<Fins3>, nk: usize, level: u32) -> Grid3Params {
        Grid3Params {
            sting,
            base: None,
            fins,
            nk,
            level,
            fin_chord_cells: None,
            span_cells: None,
            domain: Domain3::Half { phase: FinPhase::Between },
            fin_stack: None,
            fin_cells_across: 1,
            roughness: PartRoughness::default(),
            fin_le_rows: false,
            fin_across_swept: true,
        }
    }
}

impl Grid3Params {
    /// The grid one sequencing level down: every axial and radial cell count halved (the azimuth with its fin stack is kept), so the cells of this grid are the 2 x 2 children
    /// (in `i`, `j`) of the result's; section ends and the fin edges and tip row fall on even indices. `Err` names an odd count (a diameter step is one cell; a nozzle's rows are not halved).
    pub fn coarsened(&self) -> Result<Grid3Params, String> {
        let half = |what: &str, n: usize| -> Result<usize, String> {
            if n >= 2 && n.is_multiple_of(2) {
                Ok(n / 2)
            } else {
                Err(format!("{what} = {n} cannot be halved"))
            }
        };
        let mut c = self.clone();
        let segs = |what: &str, n_seg: &[usize]| -> Result<Vec<usize>, String> { n_seg.iter().map(|&n| half(what, n)).collect() };
        c.sting.n_up = half("sting n_up", self.sting.n_up)?;
        c.sting.n_nose = half("sting n_nose", self.sting.n_nose)?;
        c.sting.n_seg = segs("sting n_seg", &self.sting.n_seg)?;
        c.sting.n_ext = half("sting n_ext", self.sting.n_ext)?;
        c.sting.nj = half("sting nj", self.sting.nj)?;
        if let Some(b) = &self.base {
            if b.nozzle.is_some() {
                return Err("a motor's nozzle rows are not halved".to_string());
            }
            let cb = c.base.as_mut().expect("base");
            cb.n_up = half("base n_up", b.n_up)?;
            cb.n_nose = half("base n_nose", b.n_nose)?;
            cb.n_seg = segs("base n_seg", &b.n_seg)?;
            cb.n_wake = half("base n_wake", b.n_wake)?;
            cb.n_gap = half("base n_gap", b.n_gap)?;
            cb.nj_out = half("base nj_out", b.nj_out)?;
            if b.n_sting > 0 {
                cb.n_sting = half("base n_sting", b.n_sting)?;
            }
        }
        if self.fins.is_some() {
            c.fin_chord_cells = Some(half("cells over the fin root chord", self.fin_chord_cells.unwrap_or(32usize << self.level))?);
            if let Some(n) = self.span_cells {
                c.span_cells = Some(half("span_cells", n)?);
            }
        }
        Ok(c)
    }
}
