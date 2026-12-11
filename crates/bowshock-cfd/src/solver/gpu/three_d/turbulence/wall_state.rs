impl LazySolver3 {
    // -----------------------------------------------------------------------------------------------------------------
    // wall treatment

    /// The friction velocity of the law of the wall (`turbulence::u_tau_law`): `WALL_ITERATIONS` Newton steps from `u_vis` (each evaluated, `staging`), zero at rest (the
    /// iteration there is a 0/0 whose result is replaced).
    fn u_tau3(&self, nu: &A, speed: &A, d: &A) -> A {
        let mut u = (nu * speed / d).sqrt();
        for _ in 0..cpu3::WALL_ITERATIONS {
            u = self.staged3(newton_step3(&u, nu, speed, d));
        }
        select(&speed.gt(c(0.0)), u, c(0.0))
    }

    /// Smooth-wall state `[k_w, omega_w, mu_t,w]` of the automatic treatment (`turbulence::wall_state_smooth`): the friction velocity is the root of the law of the wall
    /// (`law3`) by `WALL_ITERATIONS` Newton steps from `u_vis` (each evaluated, `staging`), zero at rest.
    fn wall_smooth3(&self, rho: &A, nu: &A, speed: &A, d: &A) -> [A; 3] {
        let u_tau = self.u_tau3(nu, speed, d);
        self.wall_state_at_u_tau3(rho, nu, speed, d, &u_tau)
    }

    /// The wall state `[k_w, omega_w, mu_t,w]` of the log-layer wall values at the friction velocity `u_tau` (`turbulence::wall_state_smooth` and
    /// `wall_state_rough_law` after their friction velocity): `omega_w` from the viscous and the log value, the eddy viscosity that makes the discrete shear the law's.
    fn wall_state_at_u_tau3(&self, rho: &A, nu: &A, speed: &A, d: &A, u_tau: &A) -> [A; 3] {
        let moving = speed.gt(c(0.0));
        let yp = d * u_tau / nu;
        let yb = &yp / c(cpu3::Y_BOOST);
        let yb2 = &yb * &yb;
        let boost = c(1.0) + c(cpu3::OMEGA_BOOST - 1.0) / (c(1.0) + &yb2 * &yb2);
        let omega_vis = c(6.0) * nu / (c(sst2::BETA1) * d * d) * &boost;
        let omega_log = u_tau / (c(sst2::BETA_STAR.sqrt() * cpu3::KAPPA) * d);
        let k_w = k_wall3(u_tau, &yp);
        let nu_t = (u_tau * u_tau * d / speed - nu).maximum(c(0.0)).minimum(c(sst2::NU_T_WALL_MAX) * nu);
        [k_w, hypot3(&omega_vis, &omega_log), rho * select(&moving, nu_t, c(0.0))]
    }

    /// The friction velocity of the rough law of the wall (`turbulence::u_tau_rough_law`): `U = u_tau (U+(d u_tau / nu) - ln(1 + 0.3 ks u_tau / nu) / kappa)`, the root by
    /// `ROUGH_LAW_ITERATIONS` Newton steps from `u_vis` (each evaluated, `staging`), a step limited to halving `u` and to `u <= U`; zero at rest. `d >= ks`.
    fn u_tau_rough3(&self, nu: &A, speed: &A, d: &A, ks: &A) -> A {
        let mut u = (nu * speed / d).sqrt();
        for _ in 0..cpu3::ROUGH_LAW_ITERATIONS {
            let (yp, kp) = (d * &u / nu, ks * &u / nu);
            let (up, dup) = law3(&yp);
            let kappa = cpu3::KAPPA;
            let shift = (c(1.0) + c(0.3) * &kp).ln() / c(kappa);
            let dshift = c(0.3 / kappa) / (c(1.0) + c(0.3) * &kp);
            let (g, dg) = (&up - &shift, &dup * d / nu - &dshift * ks / nu);
            let next = (&u - (&u * &g - speed) / (&g + &u * &dg)).maximum(c(0.5) * &u).minimum(speed);
            u = self.staged3(next);
        }
        select(&speed.gt(c(0.0)), u, c(0.0))
    }

    /// Aupoix (2015) rough-wall state `[k_w, omega_w, nu_t,w]` (`turbulence::aupoix_wall`, as the 2D `LazySolver::aupoix_wall`): `AUPOIX_ITERATIONS` fixed-point iterations
    /// of `u_tau^2 = (nu + nu_t,w) U / d`, each evaluated (`staging`). `ks` positive.
    fn aupoix3(&self, nu: &A, speed: &A, d: &A, ks: &A) -> [A; 3] {
        let smooth = c(60.0) * nu / (c(sst2::BETA1) * d * d);
        let at = |u2: &A| -> [A; 3] {
            let u_tau = u2.sqrt();
            let ks_plus = (&u_tau * ks / nu).maximum(c(1e-30));
            let t = (&ks_plus / c(125.0)).tanh();
            let log10 = (&ks_plus / c(30.0)).ln() * c(std::f64::consts::LOG10_E);
            let k_plus = ((log10 + c(1.0) - &t) * &t).tanh().maximum(c(0.0)) * c(1.0 / sst2::BETA_STAR.sqrt());
            let om_rough = c(300.0) * nu / (ks * ks) / (c(15.0 / 4.0) / &ks_plus).tanh() + c(191.0) * &u_tau / ks * (c(1.0) - (-&ks_plus / c(250.0)).exp());
            let (k_w, om_w) = (k_plus * u2, om_rough.minimum(&smooth));
            let nu_t = (&k_w / &om_w).minimum(c(sst2::NU_T_WALL_MAX) * nu);
            [k_w, om_w, nu_t]
        };
        let mut u2 = nu * speed / d;
        for _ in 0..sst2::AUPOIX_ITERATIONS {
            u2 = self.staged3((nu + &at(&u2)[2]) * speed / d);
        }
        at(&u2)
    }

    /// `turbulence::wall_speed` of the gathered wall cells from their velocity components: `|u - (u.e) e|` with `e` the unit direction of a no-slip face, the largest over
    /// the cell's no-slip faces.
    fn wall_speed_at3(&self, tg: &TGeo3, u: &A, v: &A, w: &A) -> A {
        let (Some(ns), Some(e)) = (&tg.wall_ns, &tg.wall_e) else { return (u * u + v * v + w * w).sqrt() };
        let q2 = u * u + v * v + w * w;
        let mut t2 = c(0.0) * &q2;
        for f in 0..6 {
            let un = u * &e[f][0] + v * &e[f][1] + w * &e[f][2];
            t2 = t2.maximum(select(&ns[f], (&q2 - &un * &un).maximum(c(0.0)), c(0.0)));
        }
        t2.sqrt()
    }

    /// [`LazySolver3::wall_speed_at3`] on the grid: the unpadded primitives `p`, zero at the cells that are no wall cells.
    pub(crate) fn wall_speed_grid3(&self, tg: &TGeo3, p: &Rec3) -> Result<A> {
        let (Some(idx), Some(pos)) = (&tg.wall_idx, &tg.wall_pos) else { return Ok(c(0.0) * &p[0]) };
        let s = self.wall_speed_at3(tg, &p[1].take(idx), &p[2].take(idx), &p[3].take(idx));
        Ok(select(&tg.wall_cell, s.take(pos), c(0.0)))
    }

    /// `turbulence::wall_state_pass`: wall state `[k_w, omega_w, mu_t,w]` of every fluid cell with a no-slip face (zero elsewhere) from the primitives `p`, viscosity `mu`, wall distance `dwall`
    /// and roughness `ks` (`None`: smooth); computed on the gathered wall cells only (the iterations are transcendental) and scattered into zeros.
    fn wall_state_pass3(&self, tg: &TGeo3, p: &Rec3, mu: &A, dwall: &A, ks: Option<&A>, gamma: Option<&A>) -> Result<[A; 3]> {
        let Some(idx) = &tg.wall_idx else { return Ok(std::array::from_fn(|_| c(0.0) * &p[0])) };
        let at = |a: &A| a.take(idx);
        let (rho, mu, d) = (at(&p[0]), at(mu), at(dwall));
        let (u, v, w) = (at(&p[1]), at(&p[2]), at(&p[3]));
        // the density and kinematic viscosity of the law of the wall: the cell's, or the ones at the wall temperature of an isothermal wall (`turbulence::wall_props`)
        let (rho, nu) = match tg.iso {
            None => {
                let nu = &mu / &rho;
                (rho, nu)
            }
            Some(i) => {
                let rho_w = c(GAMMA) * at(&p[4]) / c(i.t_w);
                let nu = c(i.mu_w) / &rho_w;
                (rho_w, nu)
            }
        };
        let speed = self.wall_speed_at3(tg, &u, &v, &w);
        // a laminar cell (prescribed transition, `turbulence::wall_state_pass`) is a plain resolved wall: speed 0, smooth
        let laminar = gamma.map(|g| at(g).lt(c(0.5)));
        let speed = match &laminar {
            Some(l) => select(l, c(0.0), &speed),
            None => speed,
        };
        let smooth = self.wall_smooth3(&rho, &nu, &speed, &d);
        let state = match ks {
            None => smooth,
            Some(ks) => {
                let ks = match &laminar {
                    Some(l) => select(l, c(0.0), at(ks)),
                    None => at(ks),
                };
                let rough_cell = ks.gt(c(0.0));
                let ks_safe = select(&rough_cell, &ks, c(1.0));
                let [k_w, om_w, nu_t] = self.aupoix3(&nu, &speed, &d, &ks_safe);
                let aupoix = [k_w, om_w, &rho * &nu_t];
                // `turbulence::wall_state`: a runaway of the Aupoix state (`nu_t,w / nu` from `ROUGH_RUNAWAY_FROM`: a cell far above the roughness) is replaced by the smooth state,
                // smoothstep up to `ROUGH_RUNAWAY_FULL`; from `d = ROUGH_LAW_FROM ks` the rough law of the wall takes over (smoothstep in `ln(d / ks)`, whole from `ROUGH_LAW_FULL ks`)
                let mix = |w: &A, a: &[A; 3], b: &[A; 3]| -> [A; 3] { std::array::from_fn(|e| &a[e] * (c(1.0) - w) + &b[e] * w) };
                let smoothstep = |x: &A| x * x * (c(3.0) - c(2.0) * x);
                let t = ((&nu_t / &nu - c(cpu3::ROUGH_RUNAWAY_FROM)) / c(cpu3::ROUGH_RUNAWAY_FULL - cpu3::ROUGH_RUNAWAY_FROM)).maximum(c(0.0)).minimum(c(1.0));
                let blended = mix(&smoothstep(&t), &aupoix, &smooth);
                let state = std::array::from_fn(|e| select(&t.gt(c(0.0)), &blended[e], &aupoix[e]));
                let x = ((&d / &ks_safe).ln() / c((cpu3::ROUGH_LAW_FULL / cpu3::ROUGH_LAW_FROM).ln()) - c(cpu3::ROUGH_LAW_FROM.ln() / (cpu3::ROUGH_LAW_FULL / cpu3::ROUGH_LAW_FROM).ln()))
                    .maximum(c(0.0))
                    .minimum(c(1.0));
                let w = smoothstep(&x);
                // the rough law at `d >= ks` only (the Newton bracket is positive there); the cells below take the Aupoix state whatever it returns
                let d_r = d.maximum(&ks_safe);
                let u_rough = self.u_tau_rough3(&nu, &speed, &d_r, &ks_safe);
                let rough = self.wall_state_at_u_tau3(&rho, &nu, &speed, &d_r, &u_rough);
                let blended = mix(&w, &state, &rough);
                let state: [A; 3] = std::array::from_fn(|e| select(&w.gt(c(0.0)), &blended[e], &state[e]));
                let pick = |r: &A, s: &A| select(&rough_cell, r, s);
                [pick(&state[0], &smooth[0]), pick(&state[1], &smooth[1]), pick(&state[2], &smooth[2])]
            }
        };
        // scattered back by a gather over the grid (`wall_pos`) and a select, not `zeros_on` + `put`: a host-side clear aborts the recording of the loop step (the replay
        // would re-trace and run the whole step eagerly every iteration: 25 ms of host time per iteration on the wedge)
        let pos = tg.wall_pos.as_ref().expect("wall cells have positions");
        Ok(std::array::from_fn(|e| select(&tg.wall_cell, state[e].take(pos), c(0.0))))
    }

    // -----------------------------------------------------------------------------------------------------------------
    // the update
}
