//! Force coefficients of the wetted surface: wall classes, integrated wall forces, lift breakdown and drag parts.

use crate::engine::three_d::case::Case3;
use crate::engine::three_d::run::walls::{wall_forces, wall_forces_on};
use crate::solver::three_d::gas::Cons3;
use crate::solver::three_d::grid::{Grid3, Part, Symmetry};
use crate::solver::three_d::solver::Solver3;

/// Pressure-force coefficients of the body plus fins.
#[derive(Clone, Copy, Debug)]
pub struct LiftForces {
    /// Normal force coefficient (`+z`, towards the lee side at positive incidence).
    pub cn: f64,
    /// Axial (pressure) force coefficient, `+x` downstream.
    pub ca: f64,
    /// Centre of pressure of the normal force from the nose tip, nose diameters; NaN when `|sum Fz| < 1e-12`.
    pub x_cp: f64,
}

/// Wall forces of the current state of `s`: the `j = 0` boundary walls of the grid (the body of a sting grid, up to the base station) and every
/// face between a fluid and a wall cell. See [`lift_forces_upto`] for the wall pressure.
pub fn lift_forces(case: &Case3, s: &Solver3) -> LiftForces {
    lift_forces_upto(case, s, case.body.x_base())
}

/// [`lift_forces`] restricted to the wall faces with centroid `x <= x_max` (the faces of the base are never cut). The wall pressure is extrapolated linearly from the two first fluid cells
/// normal to the wall, `pw = p0 + (p0 - p1) d0 / (d1 - d0)` (`d`: face centre to cell centroid; the first-cell pressure when the second is solid), `dF = (pw - p_inf) area n_into_body`.
pub fn lift_forces_upto(case: &Case3, s: &Solver3, x_max: f64) -> LiftForces {
    forces_from(case, &s.grid, &wall_forces_on(s, x_max))
}

/// [`lift_forces_upto`] on a grid, a conserved state `u` (index `Grid3::cell`, e.g. downloaded from the GPU) and the free-stream pressure. The sting
/// is not counted.
pub fn forces_on(case: &Case3, g: &Grid3, u: &[Cons3], p_inf: f64, x_max: f64) -> LiftForces {
    forces_from(case, g, &wall_forces(g, u, p_inf, x_max))
}

/// [`forces_on`] of wall forces `w` already integrated (the GPU runner reduces them on the device).
pub(crate) fn forces_from(case: &Case3, g: &Grid3, w: &WallForces) -> LiftForces {
    let (mut fx, mut fz, mut mz) = (0.0, 0.0, 0.0);
    for (c, a) in w.by.iter().chain(&w.shear) {
        if !matches!(*c, Wall::Sting | Wall::Jet) {
            fx += a[0];
            fz += a[1];
            mz += a[2];
        }
    }
    coefficients(case, g, [fx, fz, mz])
}

/// Pressure-force coefficients of one part of the wetted surface; `x_cp` (nose diameters from the tip) is NaN when `|sum Fz| < 1e-12`.
#[derive(Clone, Copy, Debug)]
pub struct PartForces {
    pub cn: f64,
    pub ca: f64,
    pub x_cp: f64,
}

/// [`LiftForces`] split by the surface the pressure acts on. The parts sum to [`forces_on`] (`x_max` = the base station) without the base.
#[derive(Clone, Copy, Debug)]
pub struct LiftBreakdown {
    /// Body wall (`j = 0` faces) up to the end of the nose.
    pub nose: PartForces,
    /// Body wall behind the nose up to the base station.
    pub afterbody: PartForces,
    /// Fin side faces (faces between a fluid and a solid cell in `k`).
    pub fin_sides: PartForces,
    /// Fin leading and trailing edge faces (`i` faces of the fin boxes).
    pub fin_edges: PartForces,
    /// Fin tip faces (`j` faces of the fin boxes).
    pub fin_tips: PartForces,
}

impl LiftBreakdown {
    /// The whole fin: sides, edges and tip.
    pub fn fins(&self) -> PartForces {
        let parts = [self.fin_sides, self.fin_edges, self.fin_tips];
        let cn: f64 = parts.iter().map(|p| p.cn).sum();
        let ca: f64 = parts.iter().map(|p| p.ca).sum();
        let m: f64 = parts.iter().filter(|p| p.x_cp.is_finite()).map(|p| p.cn * p.x_cp).sum();
        PartForces { cn, ca, x_cp: if cn.abs() < 1e-12 { f64::NAN } else { m / cn } }
    }
}

/// [`forces_on`] split into nose, afterbody and fin faces (the walls of the grid's parts, the base and the sting not counted).
pub fn breakdown_on(case: &Case3, g: &Grid3, u: &[Cons3], p_inf: f64) -> LiftBreakdown {
    breakdown_from(case, g, &wall_forces(g, u, p_inf, case.body.x_base()))
}

/// [`breakdown_on`] of the solver state: pressure plus, for a viscous solver, the shear of the classes.
pub fn breakdown_of(case: &Case3, s: &Solver3) -> LiftBreakdown {
    breakdown_from(case, &s.grid, &wall_forces_on(s, case.body.x_base()))
}

/// [`breakdown_on`] of wall forces `w` already integrated up to the base station (the GPU runner reduces them on the device).
pub(crate) fn breakdown_from(case: &Case3, g: &Grid3, w: &WallForces) -> LiftBreakdown {
    let part = |classes: &dyn Fn(Wall) -> bool| {
        let mut a = [0.0; 3];
        for (c, f) in w.by.iter().chain(&w.shear) {
            if classes(*c) {
                for q in 0..3 {
                    a[q] += f[q];
                }
            }
        }
        let f = coefficients(case, g, a);
        PartForces { cn: f.cn, ca: f.ca, x_cp: f.x_cp }
    };
    LiftBreakdown {
        nose: part(&|c| c == Wall::Body(0)),
        afterbody: part(&|c| matches!(c, Wall::Body(s) if s > 0)),
        fin_sides: part(&|c| c == Wall::FinSide),
        fin_edges: part(&|c| matches!(c, Wall::FinLe | Wall::FinTe)),
        fin_tips: part(&|c| c == Wall::FinTip),
    }
}

/// Whether the domain is an axisymmetric wedge or a fin sector: zero incidence, the axial force is the monitor and CN is not defined (reported as 0).
pub(crate) fn zero_incidence(g: &Grid3) -> bool {
    matches!(g.sym, Symmetry::Wedge | Symmetry::Sector { .. })
}

pub(crate) fn coefficients(case: &Case3, g: &Grid3, [fx, fz, mz]: [f64; 3]) -> LiftForces {
    let q = 0.5 * case.mach * case.mach;
    let s_ref = std::f64::consts::FRAC_PI_4;
    let norm = (2.0 * std::f64::consts::PI / g.theta_span) / (q * s_ref);
    if zero_incidence(g) {
        return LiftForces { cn: 0.0, ca: norm * fx, x_cp: f64::NAN };
    }
    LiftForces { cn: norm * fz, ca: norm * fx, x_cp: if fz.abs() < 1e-12 { f64::NAN } else { mz / fz } }
}

/// A class of wall faces: the part behind the face and the direction it faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wall {
    /// Surface of body segment `n` (`0` the nose).
    Body(u16),
    /// The rear face of the body (the base).
    Base,
    /// The sting.
    Sting,
    /// Fin side faces (normal in `k`).
    FinSide,
    /// Fin leading edge (the solid is behind the face in `+i`).
    FinLe,
    /// Fin trailing edge.
    FinTe,
    /// Fin tip (normal in `j`).
    FinTip,
    Appendage,
    /// The nozzle exit of a motor-on case (the `+i` faces of `Part::Jet` cells): an inflow with the jet state, not a wall; no pressure force of the exit is counted.
    Jet,
}

/// The class of a wall face between a fluid cell and a cell of `part`: `dir` the direction of the face (0, 1, 2 = `i`, `j`, `k`), `solid_low` whether
/// the solid is on the low-index side of the face.
pub(crate) fn wall_class(part: Part, dir: usize, solid_low: bool) -> Wall {
    match part {
        Part::Body(_) if dir == 0 && solid_low => Wall::Base,
        Part::Body(s) => Wall::Body(s),
        Part::Sting => Wall::Sting,
        Part::Fin(_) => match dir {
            0 if solid_low => Wall::FinTe,
            0 => Wall::FinLe,
            1 => Wall::FinTip,
            _ => Wall::FinSide,
        },
        Part::Appendage(_) => Wall::Appendage,
        Part::Jet => Wall::Jet,
    }
}

/// Dimensional pressure-force sums `[Fx, Fz, Mz]` (`Mz = sum x Fz`) of the solved domain per wall class (not scaled to the whole body).
#[derive(Clone, Debug, Default)]
pub struct WallForces {
    pub by: Vec<(Wall, [f64; 3])>,
    /// The viscous (shear) force `[Fx, Fz, Mz]` per wall class, empty for Euler and for the device-side reduction of the GPU runner (pressure only).
    pub shear: Vec<(Wall, [f64; 3])>,
}

impl WallForces {
    pub(super) fn add(&mut self, class: Wall, d: [f64; 3]) {
        accumulate(&mut self.by, class, d);
    }

    /// The pressure sums of `class` (zero when no face of it exists).
    pub fn get(&self, class: Wall) -> [f64; 3] {
        self.by.iter().find(|(c, _)| *c == class).map_or([0.0; 3], |(_, a)| *a)
    }

    /// The shear sums of `class`.
    pub fn get_shear(&self, class: Wall) -> [f64; 3] {
        self.shear.iter().find(|(c, _)| *c == class).map_or([0.0; 3], |(_, a)| *a)
    }

    pub(super) fn add_shear(&mut self, class: Wall, d: [f64; 3]) {
        accumulate(&mut self.shear, class, d);
    }
}

fn accumulate(sums: &mut Vec<(Wall, [f64; 3])>, class: Wall, d: [f64; 3]) {
    match sums.iter_mut().find(|(c, _)| *c == class) {
        Some((_, a)) => {
            for q in 0..3 {
                a[q] += d[q];
            }
        }
        None => sums.push((class, d)),
    }
}

/// The zero-lift drag of a wedge or a sector split by surface, coefficients on `pi/4` like [`LiftForces::ca`]: what the 2D facade reports as
/// `cd_nose`, `cd_aft`, `cd_base`.
#[derive(Clone, Debug)]
pub struct DragParts {
    pub nose: f64,
    /// One per aft segment (`body.segments` order).
    pub aft: Vec<f64>,
    pub base: f64,
    pub fin_sides: f64,
    /// Leading plus trailing edge faces of the fins: `fin_le + fin_te`.
    pub fin_edges: f64,
    /// The leading-edge faces alone (the stagnation overpressure).
    pub fin_le: f64,
    /// The trailing-edge faces alone (the blunt base of the fin; a positive number is a suction, as for the body base).
    pub fin_te: f64,
    pub fin_tips: f64,
    /// The friction (shear) drag of the same classes, zero for Euler (and for the device-side reduction of the GPU runner).
    pub friction: FrictionParts,
    /// Nose + aft + base + fins, pressure plus friction (the sting not counted).
    pub total: f64,
}

/// The friction drag of the wall classes of [`DragParts`], coefficients on `pi/4`.
#[derive(Clone, Debug, Default)]
pub struct FrictionParts {
    pub nose: f64,
    pub aft: Vec<f64>,
    pub base: f64,
    pub fin_sides: f64,
    pub fin_edges: f64,
    pub fin_tips: f64,
    /// The sum of the parts above.
    pub total: f64,
}

impl DragParts {
    /// The pressure drag: the parts without the friction.
    pub fn pressure_total(&self) -> f64 {
        self.total - self.friction.total
    }

    /// The friction of the body (nose and afterbody) and of the fins.
    pub fn body_friction(&self) -> f64 {
        self.friction.nose + self.friction.aft.iter().sum::<f64>()
    }

    pub fn fin_friction(&self) -> f64 {
        self.friction.fin_sides + self.friction.fin_edges + self.friction.fin_tips
    }
}

/// [`DragParts`] of the state `u` of `g` for the case `case` (axial force only; every segment of the body of `case`).
pub fn drag_parts(case: &Case3, g: &Grid3, u: &[Cons3], p_inf: f64) -> DragParts {
    drag_parts_from(case, g, &wall_forces(g, u, p_inf, f64::INFINITY))
}

/// [`drag_parts`] of wall forces `w` integrated over every face (the GPU runner reduces them on the device).
pub fn drag_parts_from(case: &Case3, g: &Grid3, w: &WallForces) -> DragParts {
    let q = 0.5 * case.mach * case.mach;
    let norm = (2.0 * std::f64::consts::PI / g.theta_span) / (q * std::f64::consts::FRAC_PI_4);
    let cd = |c: Wall| norm * w.get(c)[0];
    let cf = |c: Wall| norm * w.get_shear(c)[0];
    let nseg = case.body.segments.len();
    let aft: Vec<f64> = (0..nseg).map(|s| cd(Wall::Body(s as u16 + 1))).collect();
    let (nose, base) = (cd(Wall::Body(0)), cd(Wall::Base));
    let (fin_sides, fin_le, fin_te, fin_tips) = (cd(Wall::FinSide), cd(Wall::FinLe), cd(Wall::FinTe), cd(Wall::FinTip));
    let fin_edges = fin_le + fin_te;
    let mut friction = FrictionParts {
        nose: cf(Wall::Body(0)),
        aft: (0..nseg).map(|s| cf(Wall::Body(s as u16 + 1))).collect(),
        base: cf(Wall::Base),
        fin_sides: cf(Wall::FinSide),
        fin_edges: cf(Wall::FinLe) + cf(Wall::FinTe),
        fin_tips: cf(Wall::FinTip),
        total: 0.0,
    };
    friction.total = friction.nose + friction.aft.iter().sum::<f64>() + friction.base + friction.fin_sides + friction.fin_edges + friction.fin_tips;
    let total = nose + aft.iter().sum::<f64>() + base + fin_sides + fin_edges + fin_tips + friction.total;
    DragParts { nose, aft, base, fin_sides, fin_edges, fin_le, fin_te, fin_tips, friction, total }
}

/// [`drag_parts`] of the solver state: the pressure and, for a viscous solver, the friction of every class.
pub fn drag_parts_on(case: &Case3, s: &Solver3) -> DragParts {
    drag_parts_from(case, &s.grid, &wall_forces_on(s, f64::INFINITY))
}
