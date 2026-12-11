//! The cases of the 3D route: domain, tier and numerics of each condition, the input checks and the fins as the engine takes them.

use super::start::SEED_MAX_ITERATIONS;
use super::Kind;
use crate::analysis::validate::check_mach;
use crate::analysis::{Analysis, Condition, Engine, Resolution, LIFT_ALPHA_MAX_DEG, LIFT_MACH_RANGE, MACH_RANGE};
use crate::engine::meshing::Wake;
use crate::engine::planform::Planform;
use crate::engine::three_d::case::{Case3, Tier, WallFlow, DRAFT_SAFE_BELOW_MACH};
use crate::engine::three_d::grid::Fins3;
use crate::error::Error;
use crate::solver::sst::WallThermal;
use crate::spec::FinOutline;

/// Cells across the thickness of a fin on the half domain of the lift tier.
const HALF_FIN_CELLS_ACROSS: usize = 2;

impl Analysis {
    /// Which domain solves `c`.
    pub(super) fn kind_of(&self, c: Condition) -> Kind {
        if c.alpha_deg != 0.0 {
            Kind::Half
        } else if self.fins.is_some() {
            Kind::Sector
        } else {
            Kind::Wedge
        }
    }

    /// The input checks of the route.
    pub(super) fn check_solver3(&self, conditions: &[Condition]) -> Result<(), Error> {
        if self.flight.is_none() {
            if self.drag_tolerance.is_some() {
                return Err(Error::InvalidInput("drag_tolerance needs Analysis::viscous".into()));
            }
            if self.roughness_m > 0.0 {
                return Err(Error::InvalidInput("roughness needs Analysis::viscous and a dimensional BodySpec".into()));
            }
            if self.motor.is_some() {
                return Err(Error::InvalidInput("motor-on analysis needs Analysis::viscous".into()));
            }
        }
        if let Some(m) = &self.motor {
            self.check_motor(m)?;
        }
        for c in conditions {
            let (range, what) = if c.alpha_deg == 0.0 { (MACH_RANGE, "") } else { (LIFT_MACH_RANGE, " for a condition with an angle of attack") };
            check_mach(c.mach, range, what)?;
            if c.alpha_deg != 0.0 && !(c.alpha_deg > 0.0 && c.alpha_deg <= LIFT_ALPHA_MAX_DEG) {
                return Err(Error::InvalidInput(format!("incidence {} deg is outside (0, {LIFT_ALPHA_MAX_DEG}]", c.alpha_deg)));
            }
        }
        self.check_grid_mach()?;
        self.check_reference_diameter()?;
        self.check_roughness_range()?;
        if let Some(f) = &self.fins {
            f.validate_for(Engine::Solver3)?;
            self.fins3_solver3()?;
            if !self.dimensional {
                return Err(Error::InvalidInput("fins need a dimensional BodySpec".into()));
            }
        }
        Ok(())
    }

    /// The fins as the 3D engine takes them: the trapezoid of the spec, or its outline ([`Analysis::fin_outline`]) through the engine's [`Planform`].
    pub(super) fn fins3_solver3(&self) -> Result<Option<Fins3>, Error> {
        let Some(f3) = self.fins3() else { return Ok(None) };
        let (d, spec) = (self.d_nose, self.fins.as_ref().expect("fins3 has fins"));
        Ok(Some(match &self.fin_outline {
            FinOutline::Trapezoid => f3,
            FinOutline::Ellipse => f3.with_planform(Planform::ellipse(spec.root_chord / d, spec.span / d)?),
            FinOutline::Polygon(points) => {
                let scaled: Vec<(f64, f64)> = points.iter().map(|p| (p.0 / d, p.1 / d)).collect();
                f3.with_planform(Planform::from_polygon(&scaled)?)
            }
        }))
    }

    /// The flow the walls of a wall-resolved grid are sized for: the viscous knobs of the analysis (`viscous`, `roughness`, the fins' roughness, `grid_mach`)
    /// as the engine's [`WallFlow`]; `None` for an Euler analysis.
    pub(super) fn wall_flow(&self, machs: &[f64]) -> Result<Option<WallFlow>, Error> {
        let Some(rans) = self.rans(machs)? else {
            return Ok(None);
        };
        Ok(Some(WallFlow {
            re_c: rans.re_c,
            mach_max: rans.mach_max,
            ks_body: self.roughness_m / self.d_nose,
            ks_fin: self.fins.as_ref().map_or(0.0, |f| f.roughness) / self.d_nose,
            sutherland: rans.sutherland,
        }))
    }

    /// The engine's tier of condition `c`: Euler without wall flow; with it the lift tier at an angle of attack and, at zero incidence, `Coarse` for
    /// [`Resolution::Coarse`], `Draft` for [`Resolution::Draft`] and `Fine` for the finer resolutions.
    pub(super) fn tier3(c: Condition, resolution: Resolution, flow: Option<WallFlow>) -> Tier {
        match flow {
            None => Tier::Euler,
            Some(f) if c.alpha_deg != 0.0 => Tier::Lift(f),
            Some(f) if resolution == Resolution::Draft => Tier::draft(f),
            Some(f) if resolution == Resolution::Coarse => Tier::Coarse(f),
            Some(f) => Tier::Fine(f),
        }
    }

    /// The case of condition `c` at grid `level`, with the numerics overrides, progress, snapshots and the test hook applied.
    pub(super) fn solver3_case(&self, c: Condition, level: u32, tier: Tier, snapshots: bool) -> Result<Case3, Error> {
        self.case_of(self.kind_of(c), c, level, tier, snapshots)
    }

    /// The case of `c` on the domain `kind` (the one of the condition, or the wedge of a seed); with a motor, the nozzle rows and the jet state of
    /// [`Analysis::motor`] in the free stream's units (after the tier: the nozzle rows are sized from the wall spacing).
    pub(super) fn case_of(&self, kind: Kind, c: Condition, level: u32, tier: Tier, snapshots: bool) -> Result<Case3, Error> {
        let body = self.body.clone();
        let mut case = match kind {
            Kind::Wedge => Case3::wedge(c.mach, body, level).with_tier(tier),
            Kind::Sector => Case3::sector(c.mach, body, self.fins3_solver3().expect("checked").expect("a sector has fins"), tier, level),
            Kind::Half => Case3::base_half(c.mach, c.alpha_deg.to_radians(), body, self.fins3_solver3().expect("checked"), tier, level),
        };
        // two cells across the fin on the wall-resolved half domain, as the sector's half fin has: one cell over-estimates the leading-edge drag
        if kind == Kind::Half && matches!(case.tier, Tier::Lift(_)) {
            case.grid.fin_cells_across = HALF_FIN_CELLS_ACROSS;
        }
        if matches!(tier, Tier::Draft(..)) && c.mach < DRAFT_SAFE_BELOW_MACH {
            case = case.draft_subsonic();
        }
        if let Some(t) = self.wall_temperature_ratio {
            case.wall_thermal = WallThermal::Isothermal(t);
        }
        if self.wake == Some(Wake::Sting) {
            case.grid.base = None;
        }
        if let Some(jet) = self.rans(&[c.mach])?.and_then(|r| r.jet) {
            case = case.with_motor(jet)?;
        }
        if let Some(n) = &self.numerics {
            case.numerics.limiter = n.limiter;
            case.numerics.low_mach = n.low_mach;
            case.numerics.first_order_iters = n.first_order_iters;
            case.numerics.max_iter = n.max_iter;
        }
        if let Some(cap) = self.max_iterations {
            case.numerics.max_iter = case.numerics.max_iter.min(cap);
        }
        if let Some(tol) = self.drag_tolerance {
            case.numerics.rel_tol = tol;
        }
        case.progress = self.progress.as_ref().map(|p| p.scaled(self.area_ratio()));
        case.snapshots = if snapshots { self.field3_sink.clone() } else { None };
        if let Some(hook) = self.case3_hook {
            hook(&mut case);
        }
        Ok(case)
    }

    /// The axisymmetric counterpart of the finned case `case` of `c`: the wedge of its body, Mach number and tier (`case.tier`: the meridian of the wall-resolved tiers is the
    /// same), with the numerics overrides and the test hook of the analysis, silent (no progress, no snapshots) and capped at [`SEED_MAX_ITERATIONS`].
    pub(super) fn seed_case(&self, case: &Case3, c: Condition, level: u32) -> Result<Case3, Error> {
        let mut wedge = self.case_of(Kind::Wedge, c, level, case.tier, false)?;
        wedge.progress = None;
        // `BOWSHOCK_SEED_MAX_IT` / `BOWSHOCK_SEED_DRIFT` (a factor on the wedge's `drift_tol`): measurement knobs of the seed's iterations
        let num = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<f64>().ok());
        let cap = num("BOWSHOCK_SEED_MAX_IT").map_or(SEED_MAX_ITERATIONS, |n| n as usize);
        wedge.numerics.max_iter = wedge.numerics.max_iter.min(cap);
        wedge.numerics.drift_tol *= num("BOWSHOCK_SEED_DRIFT").unwrap_or(1.0);
        Ok(wedge)
    }

    /// Whether the cold runs of `kind` start from the axisymmetric wedge: the finned sector at zero incidence, unless [`Analysis::seed_axisymmetric`] is off or `BOWSHOCK_NO_SEED` is set.
    /// The half domain at incidence is not seeded: its seeded points took 1.4 to 1.9 times the iterations of the cold ones, and each paid its own wedge.
    pub(super) fn seeded(&self, kind: Kind) -> bool {
        self.seed_axisymmetric && self.fins.is_some() && kind == Kind::Sector && std::env::var_os("BOWSHOCK_NO_SEED").is_none()
    }
}
