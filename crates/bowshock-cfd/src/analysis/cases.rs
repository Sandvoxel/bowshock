//! The solver cases of a sweep for tools and tests that drive the solvers themselves, and the input checks of the legacy drag route.

use super::legacy_drag::check_grid;
use super::validate::check_mach;
use super::{Analysis, Engine, Rans, MACH_RANGE};
use crate::engine::axisymmetric::case::Case;
use crate::engine::meshing::Wake;
use crate::engine::three_d::case::{Case3, Tier, WallFlow};
use crate::error::Error;
use crate::field::Field;

impl Analysis {
    /// The solver cases of a sweep in ascending Mach order, after the input checks of [`Analysis::run`]; with the Mach numbers' original
    /// positions and the Rans parameters.
    pub(super) fn prepare(&self, machs: &[f64]) -> Result<(Vec<usize>, Option<Rans>, Vec<Case>), Error> {
        if machs.is_empty() {
            return Err(Error::InvalidInput("no Mach numbers requested".into()));
        }
        for &m in machs {
            check_mach(m, MACH_RANGE, "")?;
        }
        self.check_grid_mach()?;
        self.check_reference_diameter()?;
        if let Some(rel) = self.drag_tolerance {
            if self.flight.is_none() {
                return Err(Error::InvalidInput("drag_tolerance needs Analysis::viscous".into()));
            }
            if !(rel.is_finite() && rel > 0.0 && rel <= 0.1) {
                return Err(Error::InvalidInput(format!("drag tolerance {rel} must be finite and in (0, 0.1]")));
            }
        }

        self.check_roughness_range()?;
        if self.roughness_m > 0.0 && (self.flight.is_none() || !self.dimensional) {
            return Err(Error::InvalidInput("roughness needs Analysis::viscous and a dimensional BodySpec".into()));
        }
        if let Some(t) = self.wall_temperature_ratio {
            if !(t.is_finite() && t > 0.0) {
                return Err(Error::InvalidInput(format!("wall temperature ratio {t} must be finite and > 0")));
            }
            if self.flight.is_none() {
                return Err(Error::InvalidInput("wall temperature needs Analysis::viscous".into()));
            }
            if self.engine != Engine::Solver3 {
                return Err(Error::Unsupported("an isothermal wall needs the 3D engine (Engine::Solver3)".into()));
            }
        }
        if let Some(f) = &self.fins {
            f.validate()?;
            if self.flight.is_none() {
                return Err(Error::InvalidInput("fins need flight conditions: call Analysis::viscous".into()));
            }
            if !self.dimensional {
                return Err(Error::InvalidInput("fins need a dimensional BodySpec".into()));
            }
        }

        if let Some(m) = &self.motor {
            if self.flight.is_none() {
                return Err(Error::InvalidInput("motor-on analysis needs Analysis::viscous".into()));
            }
            self.check_motor(m)?;
        }
        // cases in ascending Mach order (stable), results restored to input order by the caller
        let mut order: Vec<usize> = (0..machs.len()).collect();
        order.sort_by(|&a, &b| machs[a].total_cmp(&machs[b]));
        let rans = self.rans(machs)?;
        let level = self.resolution.level();
        let cases: Vec<Case> = order.iter().map(|&k| self.case(machs[k], level, rans.as_ref())).collect();
        // the grids do not depend on the Mach number: check the first one
        check_grid(&cases[0])?;
        Ok((order, rans, cases))
    }

    /// The solver cases of a sweep (ascending Mach order) for the validation crates, which drive the solvers themselves.
    #[doc(hidden)]
    pub fn engine_cases(&self, machs: &[f64]) -> Result<Vec<Case>, Error> {
        Ok(self.prepare(machs)?.2)
    }

    /// The cases of a sweep as single-cell wedges of the 3D engine (`Case3::wedge`; viscous: the wall-resolved coarse tier with the roughness and motor jet of the analysis),
    /// in ascending Mach order, for the validation tools that drive the solver themselves. Base-wake grid only (a sting analysis is `Err`); the numerics overrides are not applied.
    #[doc(hidden)]
    pub fn wedge_cases(&self, machs: &[f64]) -> Result<Vec<Case3>, Error> {
        if self.wake_used() != Wake::Base {
            return Err(Error::InvalidInput("the wedge is built on the base-wake grid".into()));
        }
        let (order, rans, _) = self.prepare(machs)?;
        let level = self.resolution.level();
        order
            .iter()
            .map(|&k| {
                let mut case = Case3::wedge(machs[k], self.body.clone(), level);
                if let Some(r) = &rans {
                    let flow = WallFlow { re_c: r.re_c, mach_max: r.mach_max, ks_body: self.roughness_m / self.d_nose, ks_fin: 0.0, sutherland: r.sutherland };
                    case = case.with_tier(Tier::Coarse(flow));
                    if let Some(jet) = r.jet {
                        case = case.with_motor(jet)?;
                    }
                }
                if let Some(tol) = self.drag_tolerance {
                    case = case.with_drag_tolerance(tol);
                }
                if let Some(cap) = self.max_iterations {
                    case.numerics.max_iter = case.numerics.max_iter.min(cap);
                }
                Ok(case)
            })
            .collect()
    }

    /// The grid of the analysis at `mach` with the free stream on it: the state a cold run starts from, as a [`Field`] (iteration
    /// 0). Builds the grid only; nothing is solved. `mach` is checked like the Mach numbers of [`Analysis::run`].
    pub fn initial_field(&self, mach: f64) -> Result<Field, Error> {
        let (_, _, cases) = self.prepare(&[mach])?;
        let case = &cases[0];
        let mut s = case.try_build_solver()?;
        s.u.fill(crate::solver::axisymmetric::gas::prim_to_cons(&crate::solver::axisymmetric::gas::freestream(mach)));
        Ok(Field::of_solver(&s, mach, 0, case.wake, self.field_scale()))
    }
}
