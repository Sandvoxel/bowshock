//! Assembly of a [`PolarPoint`] from a finished 3D run: the state guards, forces and drag by surface, warnings, field and uncertainty bands.

use super::runner::Runner3;
use super::timing::FacadeTiming;
use crate::analysis::legacy_drag::FARFIELD_DP_FAILED;
use crate::analysis::{Analysis, Condition, Drag, FinDrag, Forces, PointDetail, PolarPoint, Quality, Rollback, WallCp, Warning};
use crate::engine::result::StopReason;
use crate::engine::three_d::case::Case3;
use crate::engine::three_d::field::field3_of;
use crate::engine::three_d::run::{wall_samples, PointResult3, Wall, COLLAPSE_FLOOR};
use crate::error::Error;
use crate::solver::three_d::gas::{cons_to_prim3, Cons3, GAMMA};
use crate::solver::three_d::grid::{Grid3, PART_FLUID};
use crate::spec::BodySpec;

/// Local Mach number above which a cell of collapsed density or pressure is unphysical ([`unphysical_cell`]).
const UNPHYSICAL_MACH: f64 = 20.0;

/// An unphysical cell in the solved state: a density or pressure that is not positive (or NaN), or collapsed below [`COLLAPSE_FLOOR`] of the free stream's at a local Mach
/// number above [`UNPHYSICAL_MACH`] (a vacuum at a fin edge, not a legitimate expansion such as the Yuska wedge trailing edges, p 0.06 of the free stream).
pub(super) fn unphysical_cell(w: &[f64; 5], fs: &[f64; 5]) -> bool {
    if !(w[0] > 0.0 && w[4] > 0.0) {
        return true;
    }
    let low = w[0] < COLLAPSE_FLOOR * fs[0] || w[4] < COLLAPSE_FLOOR * fs[4];
    low && (w[1] * w[1] + w[2] * w[2] + w[3] * w[3]).sqrt() > UNPHYSICAL_MACH * (GAMMA * w[4] / w[0]).sqrt()
}

/// Quality of a 3D point, first match wins: `Failed` on a non-finite or blown-up state, a collapsed cell, a non-finite force or drag, an outer-boundary pressure more than
/// 100 % off the free stream or a base Cp below the vacuum limit `-2 / (gamma M^2)`; otherwise by how the run stopped.
pub(super) fn quality3(stop: StopReason, mach: f64, collapsed_state: bool, finite: bool, farfield_dp: f64, cp_base: f64) -> Quality {
    let below_vacuum = cp_base < -2.0 / (GAMMA * mach * mach); // false for NaN
    if collapsed_state || !finite || farfield_dp > FARFIELD_DP_FAILED || below_vacuum {
        return Quality::Failed;
    }
    Quality::of_stop(stop)
}

impl Analysis {
    /// The point of the run `r` of `c` on `case`, left in `state`: [`Drag`] and [`PointDetail`] from the class forces and the wall samples, [`Forces`] at
    /// an angle of attack. What `drag` holds at an angle of attack is the axial force split by surface (its total is `forces.ca`, not a drag).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn point3<R: Runner3>(
        &self,
        runner: &R,
        state: &R::State,
        case: &Case3,
        c: Condition,
        r: &PointResult3,
        keep: bool,
        tm: &mut FacadeTiming,
    ) -> Result<PolarPoint, Error> {
        let (g, q) = (runner.grid(state), self.area_ratio());
        let t_post = std::time::Instant::now();
        let post = runner.post(state, case)?;
        tm.post_s = t_post.elapsed().as_secs_f64();
        let t_host = std::time::Instant::now();
        let p_inf = case.freestream()[4];
        let q_inf = 0.5 * c.mach * c.mach;
        let d = &post.drag;

        // the guards: the state, the outer boundaries, the base
        let fs = case.freestream();
        let unphysical = post.u.iter().enumerate().any(|(cell, u)| g.part[cell] == PART_FLUID && unphysical_cell(&cons_to_prim3(u), &fs));
        let farfield_dp = farfield_dp(g, &post.u, p_inf);
        let samples = wall_samples(g, &post.u);
        let cp = |pw: f64| (pw - p_inf) / q_inf;
        let (mut base_area, mut base_cp) = (0.0, 0.0);
        for w in samples.iter().filter(|w| w.class == Wall::Base) {
            base_area += w.face.area;
            base_cp += cp(w.pw) * w.face.area;
        }
        let cp_base = if base_area > 0.0 { base_cp / base_area } else { f64::NAN };
        let has_base = case.grid.base.is_some();

        // pressure and friction by surface; the friction is the RANS run's shear (zero, and `None`, for Euler)
        let viscous = case.viscous.is_some();
        let fr = &d.friction;
        let forebody = (d.nose + d.aft.iter().sum::<f64>()) * q;
        let fin_pressure = (d.fin_sides + d.fin_edges + d.fin_tips) * q;
        let fin_friction = d.fin_friction() * q;
        let body_friction = (d.body_friction() + fr.base) * q;
        let fins = self.fins.is_some().then_some(FinDrag { friction: fin_friction, pressure: fin_pressure });
        let base = d.base * q;
        let total = forebody + body_friction + base + fin_pressure + fin_friction;
        let drag = Drag { forebody_pressure: forebody, friction: viscous.then_some(body_friction), base, base_modelled: false, fins, total };

        let forces = (c.alpha_deg != 0.0).then(|| {
            let (cn, ca, x_cp) = (r.cn * q, r.ca * q, r.x_cp * self.d_nose);
            Forces { cn, cm: if x_cp.is_finite() { -cn * x_cp / self.d_ref } else { 0.0 }, x_cp, ca }
        });
        let finite = total.is_finite() && forces.is_none_or(|f| f.cn.is_finite() && f.ca.is_finite());
        let quality = quality3(r.stop_reason, c.mach, unphysical, finite, farfield_dp, cp_base);

        let mut warnings = Vec::new();
        if (0.7..1.05).contains(&c.mach) && self.has_sharp_corner() {
            warnings.push(Warning::SharpCornerTransonic);
        }
        if farfield_dp > 0.02 {
            warnings.push(Warning::FarFieldDisturbed { dp: farfield_dp });
        }
        // a run the CFL controller took back is a point obtained on a second attempt at other numerics, and says so
        if let (Some(first), Some(last)) = (r.cfl_events.first(), r.cfl_events.last()) {
            warnings.push(Warning::RestartedAtLowerCfl { rollbacks: r.cfl_events.len(), cfl_from: first.cfl_before, cfl_to: last.cfl_after });
        }

        // the wall Cp along the body of an axisymmetric or sector domain (a half domain has a ring of faces at every station: none)
        let x_base = self.body.x_base();
        let mut wall: Vec<WallCp> = if c.alpha_deg == 0.0 {
            samples
                .iter()
                .filter(|w| matches!(w.class, Wall::Body(_)) && w.face.c[0] < x_base)
                .map(|w| WallCp { x: w.face.c[0] * self.d_nose, r: w.face.c[1].hypot(w.face.c[2]) * self.d_nose, cp: cp(w.pw) })
                .collect()
        } else {
            Vec::new()
        };
        wall.sort_by(|a, b| a.x.total_cmp(&b.x));
        let detail = PointDetail {
            iterations: r.iterations,
            residual_drop_orders: r.drop_orders,
            stop_reason: r.stop_reason,
            cd_nose: d.nose * q,
            cd_aft: d.aft.iter().map(|a| a * q).collect(),
            cd_friction: if viscous { body_friction } else { 0.0 },
            cd_base_solver: if has_base { base } else { f64::NAN },
            cp_base: if has_base { cp_base } else { f64::NAN },
            wall,
            y_plus_max: if viscous && r.y_plus_max.is_finite() { r.y_plus_max } else { f64::NAN },
            farfield_dp,
            cfl_limit: Some(r.final_cfl_cap().unwrap_or(case.numerics.implicit.cfl_max)),
            rollbacks: r
                .cfl_events
                .iter()
                .map(|e| Rollback { iteration: e.iteration, restored_to: e.restored_to, cfl_before: e.cfl_before, cfl_after: e.cfl_after })
                .collect(),
        };
        tm.host_s = t_host.elapsed().as_secs_f64();
        let t_field = std::time::Instant::now();
        let field3 = (keep && self.keep_fields).then(|| {
            let mut f = field3_of(case, g, &post.u, r.iterations, self.field_scale());
            if !post.eddy.is_empty() {
                f.eddy_ratio = post.eddy.clone();
                for (w, cf) in f.walls.iter_mut().zip(&post.cf) {
                    w.cf = *cf;
                }
            }
            f
        });
        tm.field_s = t_field.elapsed().as_secs_f64();
        // the bands come from the measured terms of `uncertainty`, not from a second sweep
        let usable = quality != Quality::Failed;
        let features = crate::uncertainty::BodyFeatures {
            boattail: self.body_spec.as_ref().is_some_and(BodySpec::boattail),
            friction_share: drag.friction.filter(|_| drag.total > 0.0).map_or(0.0, |f| f / drag.total),
        };
        let cd_band = (usable && drag.total.is_finite()).then(|| crate::uncertainty::cd_band(drag.total, c.mach, self.resolution, features));
        let x_cp_band = forces.filter(|f| usable && f.x_cp.is_finite()).map(|_| {
            let cal = crate::uncertainty::x_cp_band_cal();
            crate::uncertainty::Band { low: cal.low * self.d_ref, high: cal.high * self.d_ref }
        });
        Ok(PolarPoint {
            mach: c.mach,
            alpha_deg: c.alpha_deg,
            drag,
            forces,
            detail,
            quality,
            warnings,
            cd_uncertainty: cd_band.map(crate::uncertainty::Band::half_width),
            cd_band,
            x_cp_band,
            field: None,
            field3,
        })
    }
}

/// Largest relative deviation of the pressure from the free stream over the fluid cells of the outer boundaries (inflow, outflow, far field): `|p / p_inf - 1|`.
fn farfield_dp(g: &Grid3, u: &[Cons3], p_inf: f64) -> f64 {
    let (ni, nj, nk) = (g.ni, g.nj, g.nk);
    let mut dp: f64 = 0.0;
    for k in 0..nk {
        for j in 0..nj {
            for i in 0..ni {
                if i != 0 && i != ni - 1 && j != nj - 1 {
                    continue;
                }
                let cell = (k * nj + j) * ni + i;
                if g.part[cell] == PART_FLUID {
                    dp = dp.max((cons_to_prim3(&u[cell])[4] / p_inf - 1.0).abs());
                }
            }
        }
    }
    dp
}
