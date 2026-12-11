//! Menter SST k-omega constants, free-stream scalars, Aupoix rough-wall state and viscous-flow parameters ([`Viscous`], [`Turbulence`], Prandtl numbers)
//! shared by the axisymmetric and 3D solvers and engines.

/// Turbulence model of a viscous run: `Laminar` (`mu_t = 0`) or the Menter SST k-omega model (`turbulence.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turbulence {
    Laminar,
    Sst,
}

/// Viscous-flow parameters (non-dimensionalisation of `viscous.rs`: `rho_inf = c_inf = 1`, lengths in nose diameters).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viscous {
    /// Reynolds number `rho_inf c_inf d_nose / mu_inf` of the free stream.
    pub re_c: f64,
    /// Sutherland constant `110.4 K / T_inf[K]`.
    pub sutherland: f64,
    pub turbulence: Turbulence,
    /// First `i` index (column) of the no-slip surface: the wall upstream of it (e.g. the axis or the approach to a plate)
    /// stays a slip wall.
    pub wall_i_start: usize,
    /// Equivalent sand-grain roughness `ks` of the no-slip walls in nose diameters; `0.0` is a smooth wall. With `ks > 0` the SST model
    /// uses the Wilcox (1988) rough-wall `omega` at the wall and the Hellsten & Laine (1997) `F3` limiter correction, see `turbulence.rs`.
    pub roughness: f64,
}

/// Laminar Prandtl number.
pub const PRANDTL: f64 = 0.72;
/// Turbulent Prandtl number.
pub const PRANDTL_T: f64 = 0.9;

impl Viscous {
    /// Dynamic viscosity (Sutherland's law) at the static temperature `t` (free-stream temperature = 1).
    #[inline]
    pub fn mu(&self, t: f64) -> f64 {
        t.powf(1.5) * (1.0 + self.sutherland) / (t + self.sutherland) / self.re_c
    }

    /// Does the run use a rough wall (SST with `roughness > 0`)? Then `Solver::rough_wall` holds the Aupoix wall state of the wall cells.
    #[inline]
    pub fn rough(&self) -> bool {
        self.turbulence == Turbulence::Sst && self.roughness > 0.0
    }
}

/// Thermal condition of the no-slip walls of a 3D run (`Case3`, `RansOpts3`; the 2D solver has adiabatic walls only).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum WallThermal {
    /// Zero normal temperature gradient: the wall ghost mirrors `T` (the default; bit-identical to a build without the option).
    #[default]
    Adiabatic,
    /// Isothermal wall at `T_w / T_inf` (the free-stream static temperature is 1 in the solver's units).
    Isothermal(f64),
}

/// An isothermal wall resolved against the gas law: the wall temperature and the laminar viscosity `mu(T_w)` at it. Kernels take `Option<IsoWall>`, `None` for an adiabatic wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IsoWall {
    pub t_w: f64,
    pub mu_w: f64,
}

impl WallThermal {
    /// The isothermal wall of this setting for the gas `v` (`None`: adiabatic).
    pub fn iso(&self, v: &Viscous) -> Option<IsoWall> {
        match *self {
            WallThermal::Adiabatic => None,
            WallThermal::Isothermal(t_w) => {
                assert!(t_w.is_finite() && t_w > 0.0, "wall temperature must be positive: {t_w}");
                Some(IsoWall { t_w, mu_w: v.mu(t_w) })
            }
        }
    }
}

/// Dilatation-dissipation compressibility correction of the SST model (`RansOpts3::compressibility`): `beta*_c = beta* (1 + xi F(M_t))`, `beta_c = beta - beta* xi F(M_t)`,
/// `M_t^2 = 2 k / a^2` (Sarkar 1991, Wilcox 1992-2006, Zeman 1990 after Rumsey NASA/TM-2009-215705, Brown 2002 "sstc2"); `Off` leaves every kernel unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Compressibility {
    #[default]
    Off,
    Sarkar,
    Wilcox,
    Zeman,
    WilcoxShear,
}

/// Threshold turbulent Mach number of the Wilcox correction.
pub const MT0_WILCOX: f64 = 0.25;
/// Threshold and width of the Zeman form.
pub const MT0_ZEMAN: f64 = 0.2;
pub const LAMBDA_ZEMAN: f64 = 0.66;

impl Compressibility {
    /// The factor `xi`.
    pub const fn xi(self) -> f64 {
        match self {
            Compressibility::Off => 0.0,
            Compressibility::Sarkar => 1.0,
            Compressibility::Wilcox | Compressibility::WilcoxShear => 1.5,
            Compressibility::Zeman => 0.75,
        }
    }

    /// Is `M_t` masked by `1 - F1` (a shear-layer-only variant)?
    pub const fn masks_wall_layer(self) -> bool {
        matches!(self, Compressibility::WilcoxShear)
    }

    /// `xi F(M_t)` from `mt2 = 2 k / a^2` (already weighted with `1 - F1` for the masked variant).
    #[inline]
    pub fn xi_f(self, mt2: f64) -> f64 {
        let f = match self {
            Compressibility::Off => 0.0,
            Compressibility::Sarkar => mt2,
            Compressibility::Wilcox | Compressibility::WilcoxShear => (mt2 - MT0_WILCOX * MT0_WILCOX).max(0.0),
            Compressibility::Zeman => {
                let x = (mt2.sqrt() - MT0_ZEMAN).max(0.0) / LAMBDA_ZEMAN;
                1.0 - (-x * x).exp()
            }
        };
        self.xi() * f
    }

    /// Command-line name: `off`, `sarkar`, `wilcox`, `zeman`, `wilcox-shear`.
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "off" | "none" => Compressibility::Off,
            "sarkar" => Compressibility::Sarkar,
            "wilcox" => Compressibility::Wilcox,
            "zeman" => Compressibility::Zeman,
            "wilcox-shear" | "sstc2" => Compressibility::WilcoxShear,
            _ => return None,
        })
    }
}

/// Free-stream specific turbulence kinetic energy.
pub const K_INF: f64 = 9e-9;

/// Free-stream specific dissipation rate `1e-6 re_c`.
pub fn omega_inf(re_c: f64) -> f64 {
    1e-6 * re_c
}

/// Model constants of the SST model (see the module documentation); public so that GPU ports can take them from here.
pub const A1: f64 = 0.31;
pub const BETA_STAR: f64 = 0.09;
pub const SIGMA_K1: f64 = 0.85;
pub const SIGMA_K2: f64 = 1.0;
pub const SIGMA_W1: f64 = 0.5;
pub const SIGMA_W2: f64 = 0.856;
pub const BETA1: f64 = 0.075;
pub const BETA2: f64 = 0.0828;
pub const GAMMA1: f64 = 5.0 / 9.0;
pub const GAMMA2: f64 = 0.44;

/// Fixed-point iterations of `aupoix_wall` (and its GPU twin); the map contracts by at most about 0.65 per iteration, 4 leave the G2r plate unconverged, 5 or more converge.
pub const AUPOIX_ITERATIONS: usize = 16;

/// Upper bound of `nu_t,w / nu`: the cap `1e5 / re_c` of the eddy viscosity of the cells (`eddy_viscosity`) in units of the free-stream `nu`. Where the
/// smooth `omega_w` bound is active (`d` large against the roughness) `nu_t,w` grows with `u_tau^2` and the fixed point has no solution without it.
pub const NU_T_WALL_MAX: f64 = 1e5;

/// Wall cells over which the roughness is phased in from `Viscous::wall_i_start` (`ks rough_ramp(i)`); a step start feeds turbulence into the slip cells ahead
/// and oscillates with period 2 at transonic speed (ramps of 2-3 cells still do, 4 and 16 do not).
pub const ROUGH_RAMP_CELLS: usize = 8;

/// Fraction of the roughness `ks` that wall cell `i` carries: `min(1, (i + 1 - wall_i_start) / ROUGH_RAMP_CELLS)`.
#[inline]
pub fn rough_ramp(i: usize, wall_i_start: usize) -> f64 {
    ((i + 1).saturating_sub(wall_i_start) as f64 / ROUGH_RAMP_CELLS as f64).min(1.0)
}

/// Aupoix (2015) "Colebrook" rough-wall state `[k_w, omega_w, nu_t,w]` (`nu_t,w = k_w / omega_w`) of a no-slip wall cell (viscosity `nu`, speed `speed`, distance `d`,
/// sand grain `ks > 0`), from `AUPOIX_ITERATIONS` fixed-point iterations of `u_tau^2 = (nu + nu_t,w) speed / d`; evaluated so as to stay finite at rest.
pub fn aupoix_wall(nu: f64, speed: f64, d: f64, ks: f64) -> [f64; 3] {
    let smooth = 60.0 * nu / (BETA1 * d * d);
    let at = |u2: f64| -> [f64; 3] {
        let u_tau = u2.sqrt();
        let ks_plus = (u_tau * ks / nu).max(1e-30);
        let t = (ks_plus / 125.0).tanh();
        let k_plus = (((ks_plus / 30.0).log10() + 1.0 - t) * t).tanh().max(0.0) / BETA_STAR.sqrt();
        let om_rough = 300.0 * nu / (ks * ks) / (15.0 / (4.0 * ks_plus)).tanh() + 191.0 * u_tau / ks * (1.0 - (-ks_plus / 250.0).exp());
        let (k_w, om_w) = (k_plus * u2, om_rough.min(smooth));
        [k_w, om_w, (k_w / om_w).min(NU_T_WALL_MAX * nu)]
    };
    let mut u2 = nu * speed / d;
    for _ in 0..AUPOIX_ITERATIONS {
        u2 = (nu + at(u2)[2]) * speed / d;
    }
    at(u2)
}
