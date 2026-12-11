//! The sweep of the 3D route: grouping, ordering, cold/warm/seeded starts, reruns and the choice of backend.

#[cfg(feature = "gpu")]
use super::gpu::Gpu3;
use super::plausible;
use super::runner::{Cpu3, Runner3};
use super::start::{Carried, Seed, Start, WarmTuning, SEED_DRIFT_TOL_FACTOR};
use super::timing::{drop_timed, record_facade, FacadeTiming};
use super::Kind;
use crate::analysis::legacy_lift::lift_quality;
use crate::analysis::run::{gpu_fallback_reason, guard, in_request_order};
use crate::analysis::{Analysis, Backend, BackendUsed, Condition, Polar, PolarPoint, Quality};
use crate::engine::result::StopReason;
use crate::engine::three_d::case::{Case3, WallFlow};
use crate::engine::three_d::run::PointResult3;
use crate::engine::three_d::warm::warm_plan;
use crate::error::Error;

impl Analysis {
    /// The first run of `case` (condition `c` on `kind`) of a point without a live solver: from the converged field of a neighbouring Mach number (`neighbour`), else from the wedge seed
    /// ([`Analysis::seeded`]; `seeds` caches the wedges of the sweep), else from the free stream. A run that ends `Failed` or `Stalled` is run again from the next start.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn cold_point<R: Runner3>(
        &self,
        runner: &R,
        case: &Case3,
        c: Condition,
        kind: Kind,
        level: u32,
        seeds: &mut std::collections::HashMap<String, Option<Seed>>,
        neighbour: Option<(&Carried, &WarmTuning)>,
        tm: &mut FacadeTiming,
    ) -> Result<(PointResult3, R::State), Error> {
        if let Some((from, tune)) = neighbour.filter(|(from, _)| from.fits(case)) {
            // judged as tightly as a seeded run: it too starts close to the answer
            let mut warm = case.clone();
            warm.numerics.drift_tol *= tune.drift_factor;
            let start = Start::Neighbour {
                from,
                rescale: tune.rescale,
                #[cfg(feature = "gpu")]
                cfl: tune.keep_cfl.then_some(from.cfl),
            };
            let (r, s) = runner.cold_from(&warm, &start)?;
            if r.stop_reason == StopReason::Cancelled || matches!(lift_quality(&r), Quality::Converged | Quality::Stationary) {
                tm.neighbour = "warm";
                return Ok((r, s));
            }
            tm.neighbour = "rerun";
            runner.recycle(s);
        }
        if !self.seeded(kind) {
            return runner.cold(case);
        }
        let key = format!("{:016x}|{:?}", c.mach.to_bits(), case.tier);
        if !seeds.contains_key(&key) {
            let t = std::time::Instant::now();
            let seed = runner.seed(&self.seed_case(case, c, level)?)?;
            tm.seed_s = t.elapsed().as_secs_f64();
            tm.seed_iters = seed.as_ref().map_or(0, |s| s.iterations);
            seeds.insert(key.clone(), seed);
        }
        let Some(seed) = &seeds[&key] else {
            tm.seed = "no-seed";
            return runner.cold(case);
        };
        // judged twice as tightly by the extrapolated-drift rule: it starts close to the answer and would stop on the first geometric tail of the slow base-wake adjustment
        let mut seeded = case.clone();
        seeded.numerics.drift_tol *= SEED_DRIFT_TOL_FACTOR;
        let (r, s) = runner.cold_from(&seeded, &Start::Seed(seed))?;
        if r.stop_reason == StopReason::Cancelled || matches!(lift_quality(&r), Quality::Converged | Quality::Stationary) {
            tm.seed = "seeded";
            return Ok((r, s));
        }
        // the seeded run did not settle: the plain cold run decides the point (the failed state is released first)
        tm.seed = "rerun";
        runner.recycle(s);
        runner.cold(case)
    }

    /// The conditions on the 3D solver (see the module docs): the points in the order of `conditions`.
    pub(in crate::analysis) fn run_solver3(&self, conditions: &[Condition]) -> Result<Polar, Error> {
        self.check_solver3(conditions)?;
        // zero incidence first, then by Mach number and angle (stable); results go back to the order asked for
        let mut order: Vec<usize> = (0..conditions.len()).collect();
        order.sort_by(|&a, &b| {
            let (a, b) = (conditions[a], conditions[b]);
            (a.alpha_deg != 0.0).cmp(&(b.alpha_deg != 0.0)).then(a.mach.total_cmp(&b.mach)).then(a.alpha_deg.total_cmp(&b.alpha_deg))
        });
        let sorted: Vec<Condition> = order.iter().map(|&k| conditions[k]).collect();
        let machs: Vec<f64> = sorted.iter().map(|c| c.mach).collect();
        let flow = self.wall_flow(&machs)?;
        let level = self.resolution.level();
        let (points, backend, fallback) = self.solve3_on(self.backend, &sorted, level, flow, true)?;
        let points = in_request_order(&order, points);
        Ok(Polar { points, backend, fallback, motor_on: self.motor.is_some() })
    }

    /// `sorted` on `backend`: the points, the backend that ran them and, under [`Backend::Auto`], why the GPU was not used.
    pub(super) fn solve3_on(
        &self,
        backend: Backend,
        sorted: &[Condition],
        level: u32,
        flow: Option<WallFlow>,
        keep: bool,
    ) -> Result<(Vec<PolarPoint>, BackendUsed, Option<String>), Error> {
        let cpu = || guard(|| self.sweep3(&Cpu3, sorted, level, flow, keep));
        match backend {
            Backend::Cpu => Ok((cpu()?, BackendUsed::Cpu, None)),
            Backend::Gpu => Ok((self.sweep3_gpu(sorted, level, flow, keep)?, BackendUsed::Gpu, None)),
            Backend::Auto => match self.sweep3_gpu(sorted, level, flow, keep) {
                Ok(p) => Ok((p, BackendUsed::Gpu, None)),
                Err(Error::Cancelled) => Err(Error::Cancelled),
                Err(e) => {
                    let why = gpu_fallback_reason(e);
                    Ok((cpu()?, BackendUsed::Cpu, Some(why)))
                }
            },
        }
    }

    #[cfg(feature = "gpu")]
    pub(super) fn sweep3_gpu(&self, sorted: &[Condition], level: u32, flow: Option<WallFlow>, keep: bool) -> Result<Vec<PolarPoint>, Error> {
        guard(|| self.sweep3(&Gpu3, sorted, level, flow, keep))
    }

    #[cfg(not(feature = "gpu"))]
    pub(super) fn sweep3_gpu(&self, _sorted: &[Condition], _level: u32, _flow: Option<WallFlow>, _keep: bool) -> Result<Vec<PolarPoint>, Error> {
        Err(Error::Unsupported("the `gpu` feature is not enabled".into()))
    }

    /// The sweep loop shared by the backends over `sorted`: the angles of one domain and Mach number are a group on one solver, the first from the free stream, its seed ([`Analysis::cold_point`]) or a
    /// neighbour's field ([`Carried`], with [`Analysis::warm_start`], in the order of [`warm_plan`]), the later ones warm; a warm point ending `Failed` or `Stalled` is re-run cold.
    pub(super) fn sweep3<R: Runner3>(
        &self,
        runner: &R,
        sorted: &[Condition],
        level: u32,
        flow: Option<WallFlow>,
        keep: bool,
    ) -> Result<Vec<PolarPoint>, Error> {
        use std::collections::HashMap;
        use std::time::Instant;
        // the groups: consecutive conditions of one domain and Mach number (the order of `sorted` keeps them together)
        let mut groups: Vec<(Kind, Vec<usize>)> = Vec::new();
        for (i, &c) in sorted.iter().enumerate() {
            let kind = self.kind_of(c);
            match groups.last_mut() {
                Some((k, members)) if *k == kind && sorted[members[0]].mach == c.mach => members.push(i),
                _ => groups.push((kind, vec![i])),
            }
        }
        // the steps in the order they are solved in: (group, the group whose field it starts from)
        let mut steps: Vec<(usize, Option<usize>)> = Vec::with_capacity(groups.len());
        let mut from = 0;
        while from < groups.len() {
            let to = (from..groups.len()).find(|&g| groups[g].0 != groups[from].0).unwrap_or(groups.len());
            if self.warm_start {
                let machs: Vec<f64> = (from..to).map(|g| sorted[groups[g].1[0]].mach).collect();
                let order = WarmTuning::of(groups[from].0).order;
                steps.extend(warm_plan(&machs, &order).into_iter().map(|s| (from + s.point, s.parent.map(|p| from + p))));
            } else {
                steps.extend((from..to).map(|g| (g, None)));
            }
            from = to;
        }
        // the fields still wanted by a group that is not solved yet, and how many groups want each
        let mut wanted: Vec<usize> = vec![0; groups.len()];
        for &(_, parent) in &steps {
            if let Some(p) = parent {
                wanted[p] += 1;
            }
        }
        let mut carried: HashMap<usize, Carried> = HashMap::new();
        let mut points: Vec<Option<PolarPoint>> = (0..sorted.len()).map(|_| None).collect();
        // the axisymmetric seeds of the sweep by Mach number and tier
        let mut seeds = HashMap::new();
        for (g, parent) in steps {
            let (kind, members) = (groups[g].0, &groups[g].1);
            let tune = WarmTuning::of(kind);
            let mut state: Option<R::State> = None;
            let mut last = sorted[members[0]];
            // the `cfl_max` the last run of the group ended with
            let mut cap: Option<f64> = None;
            for (j, &i) in members.iter().enumerate() {
                let c = sorted[i];
                last = c;
                let t_case = Instant::now();
                let case = self.solver3_case(c, level, Self::tier3(c, self.resolution, flow), keep)?;
                let mut tm = FacadeTiming {
                    what: "point",
                    mach: c.mach,
                    alpha_deg: c.alpha_deg,
                    kind: match kind {
                        Kind::Wedge => "wedge",
                        Kind::Sector => "sector",
                        Kind::Half => "half",
                    },
                    case_s: t_case.elapsed().as_secs_f64(),
                    ..Default::default()
                };
                if let Some(s) = &mut state {
                    let t = Instant::now();
                    let r = runner.warm(s, &case, if self.warm_start && tune.keep_cfl { cap } else { None })?;
                    cap = Some(r.final_cfl_cap().unwrap_or(case.numerics.implicit.cfl_max));
                    tm.run_s = t.elapsed().as_secs_f64();
                    if r.stop_reason == StopReason::Cancelled {
                        return Err(Error::Cancelled);
                    }
                    if matches!(lift_quality(&r), Quality::Converged | Quality::Stationary) {
                        points[i] = Some(self.point3(runner, s, &case, c, &r, keep, &mut tm)?);
                        record_facade(tm);
                        continue;
                    }
                }
                let t = Instant::now();
                let neighbour = parent.filter(|_| j == 0).and_then(|p| carried.get(&p)).map(|f| (f, &tune));
                let (mut r, mut s) = self.cold_point(runner, &case, c, kind, level, &mut seeds, neighbour, &mut tm)?;
                cap = Some(r.final_cfl_cap().unwrap_or(case.numerics.implicit.cfl_max));
                let mut next_warm = true;
                tm.run_s += t.elapsed().as_secs_f64();
                if r.stop_reason == StopReason::Cancelled {
                    return Err(Error::Cancelled);
                }
                if lift_quality(&r) == Quality::Failed {
                    next_warm = false;
                }
                tm.reused = runner.reused(&s);
                let mut point = self.point3(runner, &s, &case, c, &r, keep, &mut tm)?;
                // a settled zero-incidence point with a base suction no rocket has is solved once more at a low CFL ([`plausible`])
                if c.alpha_deg == 0.0 && plausible::suspect(&point) {
                    let t = Instant::now();
                    let mut low = case.clone();
                    low.numerics.implicit.cfl_max = low.numerics.implicit.cfl_max.min(plausible::RETRY_CFL_MAX);
                    let (r2, s2) = self.cold_point(runner, &low, c, kind, level, &mut seeds, None, &mut tm)?;
                    tm.run_s += t.elapsed().as_secs_f64();
                    if r2.stop_reason == StopReason::Cancelled {
                        return Err(Error::Cancelled);
                    }
                    let second = self.point3(runner, &s2, &low, c, &r2, keep, &mut tm)?;
                    let (kept, second_kept) = plausible::decide(point, second);
                    point = kept;
                    if second_kept {
                        runner.recycle(std::mem::replace(&mut s, s2));
                        r = r2;
                        cap = Some(r.final_cfl_cap().unwrap_or(low.numerics.implicit.cfl_max));
                    } else {
                        runner.recycle(s2);
                    }
                    next_warm = point.quality != Quality::Failed && lift_quality(&r) != Quality::Failed;
                }
                points[i] = Some(point);
                record_facade(tm);
                if j == 0 && wanted[g] > 0 && matches!(lift_quality(&r), Quality::Converged | Quality::Stationary) {
                    if let Some(field) = runner.carry(&s, &case, cap.unwrap_or(case.numerics.implicit.cfl_max))? {
                        carried.insert(g, field);
                    }
                }
                drop_timed(runner, state.take(), c);
                state = next_warm.then_some(s);
            }
            drop_timed(runner, state, last);
            if let Some(p) = parent {
                wanted[p] -= 1;
                if wanted[p] == 0 {
                    carried.remove(&p);
                }
            }
        }
        Ok(points.into_iter().map(|p| p.expect("every condition has a point")).collect())
    }
}
