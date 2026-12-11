//! Parameters of the line-implicit pseudo-time stepping ([`ImplicitParams`], [`DtMode`], [`LineSolve3`]) shared by the CPU solver ([`bowshock_cfd::solver::three_d::implicit`]), the
//! low-Mach preconditioning ([`bowshock_cfd::solver::three_d::lowmach`]), the GPU ports and the engine: what is not part of either solver's kernels.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DtMode {
    /// `dt = CFL A / (L_i + L_j)` (the explicit definition).
    Sum,
    /// `dt = CFL A / (2 min(L_i, L_j))`: sized by the weaker direction.
    MinDirection,
}

/// Cap of the `k` rate in the 3D pseudo-time step, `dt = CFL V / (L_i + L_j + min(L_k, cap (L_i + L_j)))` (`DtMode::Sum`): azimuthal clustering on a finned sector
/// makes `L_k` up to 1e7 times `L_i + L_j`. Applies from iteration `from_iter`, and then `cfl_max` is at most the cap's (see [`ImplicitParams::at_iter`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KCap {
    pub cap: f64,
    pub from_iter: usize,
    pub cfl_max: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImplicitParams {
    /// Pseudo-time CFL: starts at `cfl0` and is multiplied by `growth` every iteration up to `cfl_max`.
    pub cfl0: f64,
    pub cfl_max: f64,
    pub growth: f64,
    pub dt_mode: DtMode,
    /// Solve block-tridiagonal lines (`true`) or drop the off-diagonal blocks (`false`, point-implicit).
    pub lines: bool,
    /// Linearise the ghost-cell states (BCs) in the implicit operator.
    pub implicit_bc: bool,
    /// Defect-correction passes against the unfactored operator (1 = plain approximate factorization).
    pub sub_iters: usize,
    /// Dissipation matrix of the implicit operator: Roe-type `|A|` of the face (`true`) or the scalar Rusanov `lambda I` (`false`).
    pub roe: bool,
    /// Entropy-fix level (fraction of `c`) of the Roe-type dissipation matrix.
    pub eps_fix: f64,
    /// Weiss-Smith low-Mach preconditioning of the implicit left-hand side (reference velocity bounded below by `LOW_MACH_UREF_EPS c_inf` and
    /// `LOW_MACH_UINF_CUTOFF |u_inf|`); the converged state is unchanged, `false` is the plain scheme.
    pub low_mach_precond: bool,
    /// 3D only: how the three directional factors are solved ([`LineSolve3`]).
    pub line_solve: LineSolve3,
    /// `Some(omega)`: diagonally dominant approximate factorisation of the block lines (DDADI, `LineSolve3::Block` only; the factors are `D + O_d` with the full
    /// diagonal `D`) with the correction scaled by `omega`; the converged state is the plain scheme's. 3D GPU block scheme only; the 2D scheme ignores it.
    pub ddadi: Option<f64>,
    /// `delta`: the face dissipation of the implicit left-hand side is multiplied by `1 + delta` (converged state unchanged); for DDADI at `omega = 1`,
    /// where 0.3-0.5 keeps the odd-even mode above -1. 0 is the plain scheme.
    pub lhs_dis_boost: f64,
    /// 3D, `DtMode::Sum` only: the capped `k` rate of the pseudo-time step ([`KCap`]); `None` is the plain sum (the default).
    pub dt_k_cap: Option<KCap>,
}

/// Lower bound of the low-Mach reference velocity in units of the free-stream sound speed; 0.02, 0.05 and 0.1 gave identical iteration counts and `C_D`
/// on the example drag table, 0.1 is used.
pub const LOW_MACH_UREF_EPS: f64 = 0.1;

/// Turkel's cut-off of the low-Mach preconditioning: the reference velocity is also bounded below by this multiple of the free-stream speed, so
/// `P = I` in the free stream of a supersonic run (and nearly so in its far field). Free of cost; on the GPU the table runs were stable without it too.
pub const LOW_MACH_UINF_CUTOFF: f64 = 1.0;

/// How the directional factors of the 3D approximate factorisation ([`bowshock_cfd::solver::three_d::implicit`]) are solved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineSolve3 {
    /// Block-tridiagonal lines of 5x5 blocks in each direction (the scheme of [`bowshock_cfd::solver::three_d::implicit`]).
    Block,
    /// Diagonalised factors (Pulliam-Chaussee, five scalar tridiagonal systems per line) as the approximate inverse of one defect-correction pass against the block
    /// operator; `sub_iters` is unused. Same iterations and `C_N` (0.01 %) as `Block` on the 3D ANF case, 1.56x faster to the stop rule.
    DiagonalCorrected,
}

impl ImplicitParams {
    /// The parameters of iteration `iter`: with a [`KCap`] from `from_iter` on, `dt_k_cap` stays `Some` and `cfl_max` is at most the cap's; before that the plain sum (`dt_k_cap` `None`).
    pub fn at_iter(&self, iter: usize) -> ImplicitParams {
        match self.dt_k_cap {
            Some(k) if iter >= k.from_iter => ImplicitParams { cfl_max: self.cfl_max.min(k.cfl_max), ..*self },
            _ => ImplicitParams { dt_k_cap: None, ..*self },
        }
    }

    pub const DEFAULT: ImplicitParams = ImplicitParams {
        cfl0: 1.0,
        cfl_max: 30.0,
        growth: 1.02,
        dt_mode: DtMode::Sum,
        lines: true,
        implicit_bc: true,
        sub_iters: 2,
        roe: true,
        eps_fix: 0.1,
        low_mach_precond: false,
        line_solve: LineSolve3::Block,
        ddadi: None,
        lhs_dis_boost: 0.0,
        dt_k_cap: None,
    };

    /// Parameters for viscous runs: the weaker-direction pseudo-time step with a lower CFL limit and one more defect-correction pass.
    pub const VISCOUS: ImplicitParams = ImplicitParams { dt_mode: DtMode::MinDirection, cfl_max: 10.0, sub_iters: 3, ..ImplicitParams::DEFAULT };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `at_iter`: the plain sum before `from_iter` (cap dropped, `cfl_max` as given), the cap and `cfl_max` at most the cap's from there; no cap: unchanged.
    #[test]
    fn the_k_cap_starts_at_its_iteration() {
        let p = ImplicitParams { cfl_max: 100.0, dt_k_cap: Some(KCap { cap: 1.0, from_iter: 300, cfl_max: 25.0 }), ..ImplicitParams::DEFAULT };
        assert_eq!(p.at_iter(299), ImplicitParams { dt_k_cap: None, ..p });
        let q = p.at_iter(300);
        assert_eq!((q.cfl_max, q.dt_k_cap), (25.0, p.dt_k_cap));
        assert_eq!(p.at_iter(5000).cfl_max, 25.0);
        // a controller that lowered `cfl_max` below the cap's keeps its value
        assert_eq!(ImplicitParams { cfl_max: 17.5, ..p }.at_iter(400).cfl_max, 17.5);
        let plain = ImplicitParams::DEFAULT;
        assert_eq!(plain.at_iter(1000), plain);
    }
}
