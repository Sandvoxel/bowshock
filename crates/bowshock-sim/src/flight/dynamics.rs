use super::descent::Body;
use super::input::wind_in;
use super::{Chute, Ctx, Diag, Flow, Mode, Props, State};
use crate::aero::{DragBreakdown, RollAero};
use crate::attitude::{dot, from_axis, rotate, rotate_inv};
use crate::roll::pitch_frequency;
use std::f64::consts::{FRAC_PI_2, PI};

impl Ctx<'_> {
    /// The mean wind `[east, north]` at `h` above the site.
    pub(super) fn wind_at(&self, h: f64) -> [f64; 2] {
        wind_in(&self.wind, h)
    }

    /// The Coriolis acceleration `−2 Ω × v` of velocity `v` in the local east-north-up frame, zero without a latitude.
    pub(super) fn coriolis(&self, v: [f64; 3]) -> [f64; 3] {
        let Some(w) = self.omega else { return [0.0; 3] };
        let c = [w[1] * v[2] - w[2] * v[1], w[2] * v[0] - w[0] * v[2], w[0] * v[1] - w[1] * v[0]];
        [-2.0 * c[0], -2.0 * c[1], -2.0 * c[2]]
    }
}

impl Ctx<'_> {
    /// Mass, CG station, inertias, thrust and jet damping of the stages still flying at time `t` with `nsep` stages dropped.
    /// Parts carry their own inertias; a motor is a thin casing plus a solid propellant cylinder; all moved to the common CG by the parallel-axis theorem.
    pub(super) fn mass_props(&self, t: f64, nsep: usize) -> Props {
        let (mut m, mut mx, mut mx2, mut i_long, mut i_rot) = (0.0, 0.0, 0.0, 0.0, 0.0);
        let (mut thrust, mut burning, mut left) = (0.0, false, 0.0);
        // Propellant flow `mdot` and its moments about the nozzle exit stations: sums of mdot, mdot x, mdot x^2.
        let (mut d0, mut d1, mut d2) = (0.0, 0.0, 0.0);
        // Dry lumps that carry no inertia of their own (every lump of the flying stack zero) are each a uniform rod over the flying stack and a solid
        // cylinder of the reference diameter. Deciding this from the total instead let a motor whose case weighs nothing leave a stack of point masses with
        // almost no pitch inertia at burnout, which tumbled the rocket and ended the flight there (apogee 0).
        let flying = || self.input.vehicle.stages.iter().skip(nsep);
        let (no_long, no_rot) = (flying().all(|st| st.dry.i_long <= 0.0), flying().all(|st| st.dry.i_rot <= 0.0));
        let rod = if no_long { self.stack_length(nsep).max(1e-3).powi(2) / 12.0 } else { 0.0 };
        let disc = if no_rot { 0.5 * (0.5 * self.input.vehicle.reference_diameter).powi(2) } else { 0.0 };
        for (k, st) in self.input.vehicle.stages.iter().enumerate().skip(nsep) {
            let dm = st.dry.mass * self.tw.mass;
            m += dm;
            mx += dm * st.dry.cg;
            mx2 += dm * st.dry.cg * st.dry.cg;
            i_long += if no_long { dm * rod } else { st.dry.i_long * self.tw.mass };
            i_rot += if no_rot { dm * disc } else { st.dry.i_rot * self.tw.mass };
            if let Some(mo) = &st.motor {
                // A motor that has not lit (yet, or ever) is a full dead weight.
                let tau = self.sched.ignition[k].map_or(-1.0, |ign| t - ign);
                let c = &mo.curve;
                let burn = &self.burns[k];
                let xm = mo.cg_station();
                let (r, l) = (0.5 * c.diameter, c.length);
                let impulse = burn.total;
                let xe = mo.mount_aft_station;
                if mo.is_staggered() {
                    let inv_n = 1.0 / mo.cluster.len() as f64;
                    let casing_j = ((c.total_mass - c.propellant_mass) * inv_n).max(0.0);
                    for tube in &mo.cluster {
                        let tau_j = if self.sched.ignition[k].is_some() && tube.delay.is_finite() { tau - tube.delay.max(0.0) } else { -1.0 };
                        let mm_j = burn.mass(c, tau_j) * inv_n;
                        let prop_j = (mm_j - casing_j).max(0.0);
                        left += prop_j;
                        m += mm_j;
                        mx += mm_j * xm;
                        mx2 += mm_j * xm * xm;
                        let r2_j = tube.offset[0] * tube.offset[0] + tube.offset[1] * tube.offset[1];
                        i_long += casing_j * (0.5 * r * r + l * l / 12.0) + prop_j * (0.25 * r * r + l * l / 12.0) + mm_j * r2_j / 2.0;
                        i_rot += casing_j * r * r + 0.5 * prop_j * r * r + mm_j * r2_j;
                        let raw_j = c.thrust(tau_j) * inv_n;
                        if raw_j * self.tw.thrust > 0.0 {
                            burning = true;
                            thrust += raw_j * self.tw.thrust;
                        }
                        if raw_j > 0.0 && impulse > 0.0 {
                            let mdot = c.propellant_mass * raw_j / impulse;
                            d0 += mdot;
                            d1 += mdot * xe;
                            d2 += mdot * xe * xe;
                        }
                    }
                } else {
                    let mm = burn.mass(c, tau);
                    left += (mm - (c.total_mass - c.propellant_mass)).max(0.0);
                    m += mm;
                    mx += mm * xm;
                    mx2 += mm * xm * xm;
                    let casing = (c.total_mass - c.propellant_mass).max(0.0);
                    let propellant = (mm - casing).max(0.0);
                    i_long += casing * (0.5 * r * r + l * l / 12.0) + propellant * (0.25 * r * r + l * l / 12.0) + mm * mo.lateral_r2 / 2.0;
                    i_rot += casing * r * r + 0.5 * propellant * r * r + mm * mo.lateral_r2;
                    let raw = c.thrust(tau);
                    if raw * self.tw.thrust > 0.0 {
                        burning = true;
                        thrust += raw * self.tw.thrust;
                    }
                    if raw > 0.0 && impulse > 0.0 {
                        // Propellant burns in proportion to the impulse delivered (see `ThrustCurve::mass`).
                        let mdot = c.propellant_mass * raw / impulse;
                        d0 += mdot;
                        d1 += mdot * xe;
                        d2 += mdot * xe * xe;
                    }
                }
            }
        }
        if m < 1e-3 {
            return Props { mass: 1e-3, cg: 0.0, thrust, burning, i_long: 1e-9, i_rot: 1e-12, jet: 0.0, propellant: left };
        }
        let cg = mx / m;
        // A stack whose only mass is a motor (no dry mass) still gets a rod and a cylinder, so the rotational dynamics are never singular.
        let i_long = {
            let about_cg = i_long + mx2 - m * cg * cg;
            if about_cg > 1e-9 {
                about_cg
            } else {
                let l = self.stack_length(nsep).max(1e-3);
                m * l * l / 12.0
            }
        };
        let i_rot = if i_rot > 1e-12 { i_rot } else { 0.5 * m * (0.5 * self.input.vehicle.reference_diameter).powi(2) }.max(1e-12);
        Props { mass: m, cg, thrust, burning, i_long, i_rot, jet: (d2 - 2.0 * cg * d1 + cg * cg * d0).max(0.0), propellant: left }
    }

    /// Dry mass of the stages still flying with `nsep` dropped (kg), Monte Carlo scale included.
    pub(super) fn dry_total(&self, nsep: usize) -> f64 {
        self.input.vehicle.stages.iter().skip(nsep).map(|st| st.dry.mass * self.tw.mass).sum()
    }

    /// Length of the stack that is still flying (m): the vehicle, cut at the aft end of stage `nsep` once stages are dropped.
    pub(super) fn stack_length(&self, nsep: usize) -> f64 {
        let v = &self.input.vehicle;
        match v.stages.get(nsep) {
            Some(st) if nsep > 0 => v.length().min(st.aft_station),
            _ => v.length(),
        }
    }

    /// What the ambient pressure `ambient` (Pa) adds to the thrust of the burning motors at time `t` (N): [`crate::vehicle::ThrustCurve::pressure_thrust`] of
    /// each lit motor (every thrust curve is taken as a sea-level one). The Monte Carlo thrust scale applies to the curve, not to this.
    pub(super) fn pressure_thrust(&self, t: f64, nsep: usize, ambient: f64) -> f64 {
        let mut extra = 0.0;
        for (k, st) in self.input.vehicle.stages.iter().enumerate().skip(nsep) {
            let Some(mo) = &st.motor else { continue };
            let Some(ign) = self.sched.ignition[k] else { continue };
            if mo.is_staggered() {
                let inv_n = 1.0 / mo.cluster.len() as f64;
                let p_tube = mo.curve.pressure_thrust(ambient) * inv_n;
                for tube in &mo.cluster {
                    if tube.delay.is_finite() && mo.curve.thrust(t - ign - tube.delay.max(0.0)) * self.tw.thrust > 0.0 {
                        extra += p_tube;
                    }
                }
            } else if mo.curve.thrust(t - ign) * self.tw.thrust > 0.0 {
                extra += mo.curve.pressure_thrust(ambient);
            }
        }
        extra
    }

    /// Body-frame pitch/yaw torque `[my, mz]` (N m) from off-axis thrust of staggered cluster tubes: `r_k × (F_k, 0, 0) = (0, z_k F_k, -y_k F_k)`.
    pub(super) fn cluster_thrust_torque(&self, t: f64, nsep: usize, ambient: f64) -> [f64; 2] {
        let (mut my, mut mz) = (0.0, 0.0);
        for (k, st) in self.input.vehicle.stages.iter().enumerate().skip(nsep) {
            let Some(mo) = &st.motor else { continue };
            if !mo.is_staggered() {
                continue;
            }
            let Some(ign) = self.sched.ignition[k] else { continue };
            let inv_n = 1.0 / mo.cluster.len() as f64;
            let p_tube = mo.curve.pressure_thrust(ambient) * inv_n;
            for tube in &mo.cluster {
                if !tube.delay.is_finite() {
                    continue;
                }
                let raw_j = mo.curve.thrust(t - ign - tube.delay.max(0.0)) * inv_n * self.tw.thrust;
                if raw_j > 0.0 {
                    let f_j = (raw_j + p_tube).max(0.0);
                    my += tube.offset[1] * f_j;
                    mz -= tube.offset[0] * f_j;
                }
            }
        }
        [my, mz]
    }

    /// Equations of motion at `(t, st)`.
    pub(super) fn eval(&self, t: f64, st: &State, gust: [f64; 3], nsep: usize, mode: Mode, chutes: &[Chute], body: Option<&Body>) -> Diag {
        let mut p = self.mass_props(t, nsep);
        let air = self.atm.at_agl(st.pos[2].max(0.0));
        p.thrust = (p.thrust + self.pressure_thrust(t, nsep, air.pressure)).max(0.0);
        let mean = self.wind_at(st.pos[2].max(0.0));
        let wind = [mean[0] + gust[0], mean[1] + gust[1]];
        let rel = [st.vel[0] - wind[0], st.vel[1] - wind[1], st.vel[2] - gust[2]];
        let s = dot(rel, rel).sqrt();
        let flow = Flow {
            p,
            air,
            wind: wind[0].hypot(wind[1]),
            rel,
            s,
            mach: s / air.speed_of_sound,
            re_per_m: s * air.density / air.viscosity,
            g: self.g_surface * (6_371_000.0 / (6_371_000.0 + st.pos[2].max(0.0) + self.launch.site_altitude)).powi(2),
        };
        let mut d = if mode == Mode::Rigid {
            let torque = self.cluster_thrust_torque(t, nsep, air.pressure);
            self.rigid_eval(st, &flow, nsep, torque)
        } else {
            self.point_eval(t, st, &flow, nsep, mode == Mode::Rail, chutes, body)
        };
        // The rotating Earth (WGS 84, NIMA TR8350.2): the Coriolis acceleration in the local east-north-up frame, off the rail.
        if mode != Mode::Rail {
            let c = self.coriolis(st.vel);
            for (a, ci) in d.acc.iter_mut().zip(c) {
                *a += ci;
            }
        }
        Diag { propellant: flow.p.propellant, reynolds: flow.re_per_m * self.stack_length(nsep), ..d }
    }

    /// Point mass: the axis follows the relative wind (or the rail), drag opposes the relative velocity.
    pub(super) fn point_eval(&self, t: f64, st: &State, f: &Flow, nsep: usize, rail: bool, chutes: &[Chute], body: Option<&Body>) -> Diag {
        let (p, s, rel) = (&f.p, f.s, f.rel);
        let dir = if rail || s < 1.0 { self.axis } else { [rel[0] / s, rel[1] / s, rel[2] / s] };
        let q = 0.5 * f.air.density * s * s;
        // Deployed devices: canopy area ramps up (see `Chute`).
        let full: f64 = chutes.iter().map(|c| c.cd_area).sum();
        let open: f64 = chutes.iter().map(|c| c.area_at(t)).sum();
        let frac = if full > 0.0 { (open / full).min(1.0) } else { 0.0 };
        let mut drag = q * open;
        let mut cd = DragBreakdown::default();
        // What is flying: the whole stack's mass, or, once the airframe has come apart, the body's own (see `descent.rs`).
        let (mut mass, mut thrust) = (p.mass, p.thrust);
        // The airframe's drag area besides the canopies: the zero-lift build-up of the whole rocket fading out as the canopies
        // fill, or, once the airframe has come apart, the body tumbling (no canopy) or hanging in line (under one).
        let mut extra = 0.0;
        let whole = body.is_none_or(|b| b.whole);
        let use_build_up = whole && (full > 0.0 || !body.is_some_and(|b| b.opened));
        if let Some(b) = body {
            if !b.whole {
                let motors = (p.mass - self.dry_total(nsep)).max(0.0);
                mass = b.dry * self.tw.mass + if b.motor { motors } else { 0.0 };
                thrust = if b.motor { p.thrust } else { 0.0 };
            }
            let tumble = if use_build_up {
                0.0
            } else if full > 0.0 {
                (1.0 - frac) * b.tumble
            } else {
                b.tumble
            };
            // Under drogue-class canopies alone the airframe hangs broadside (H1, see `Deploy::drogue_class`); a main makes it end-on.
            let under = if chutes.iter().filter(|c| c.cd_area > 0.0).all(|c| c.drogue) { b.tumble } else { b.hang };
            extra = tumble + if full > 0.0 { frac * under } else { 0.0 };
        }
        if body.is_none() && full > 0.0 && chutes.iter().filter(|c| c.cd_area > 0.0).all(|c| c.drogue) {
            // No descent plan (H1, see `Deploy::drogue_class`): the whole airframe broadside under drogue-class canopies alone.
            extra = frac * self.tumble_cda;
        }
        if use_build_up && frac < 1.0 {
            let b = self.aeros[nsep.min(self.aeros.len() - 1)].drag(f.mach, f.re_per_m, p.exhaust(f.air.pressure));
            let w = (1.0 - frac) * self.tw.cd * self.tw.aero.map_or(1.0, |d| d.drag_multiplier(f.mach));
            cd = DragBreakdown {
                friction: w * b.friction,
                pressure: w * b.pressure,
                base: w * b.base,
                fins: w * b.fins,
                protuberances: w * b.protuberances,
                total: w * b.total,
            };
            drag += q * cd.total * self.a_ref;
        }
        if extra > 0.0 {
            // The tumbling or hanging airframe is form drag.
            let c = extra * self.tw.cd / self.a_ref;
            cd.pressure += c;
            cd.total += c;
            drag += q * extra * self.tw.cd;
        }
        let rd = if s > 1e-9 { [rel[0] / s, rel[1] / s, rel[2] / s] } else { [0.0; 3] };
        let alpha = if s > 1e-9 { dot(dir, rd).clamp(-1.0, 1.0).acos() } else { 0.0 };
        let mut acc = [0.0; 3];
        for i in 0..3 {
            acc[i] = (thrust * dir[i] - drag * rd[i]) / mass;
        }
        acc[2] -= f.g;
        if rail {
            let mut au = dot(acc, self.axis);
            if dot(st.vel, self.axis) <= 0.0 && au < 0.0 {
                au = 0.0;
            }
            acc = [au * self.axis[0], au * self.axis[1], au * self.axis[2]];
        }
        Diag {
            acc,
            ang_acc: [0.0; 3],
            thrust,
            drag,
            mass,
            cg: p.cg,
            cp: None,
            mach: f.mach,
            air: f.air,
            air_speed: s,
            alpha,
            cd,
            open,
            wind: f.wind,
            propellant: 0.0,
            reynolds: 0.0,
            axis: dir,
            omega: [0.0; 3],
            stiff: 0.0,
            pitch_freq: 0.0,
            q: from_axis(dir),
        }
    }

    /// Rigid body: forces and moments in the body frame (x along the nose); tail first (`alpha > pi/2`) uses the mirror angle `pi - alpha`.
    /// The moment is the normal force times the lever arm `x_cg - x_cp`, stabilising when the CP is aft of the CG.
    pub(super) fn rigid_eval(&self, st: &State, f: &Flow, nsep: usize, thrust_torque: [f64; 2]) -> Diag {
        let aero = &self.aeros[nsep.min(self.aeros.len() - 1)];
        let (p, s) = (&f.p, f.s);
        let vb = rotate_inv(st.q, f.rel);
        let lateral = vb[1].hypot(vb[2]);
        let (alpha, alpha_eff) = if s > 1e-9 {
            let a = lateral.atan2(vb[0]);
            (a, if a > FRAC_PI_2 { PI - a } else { a })
        } else {
            (0.0, 0.0)
        };
        let rho = f.air.density;
        let q = 0.5 * rho * s * s;

        // Axial drag.
        let b = aero.drag(f.mach, f.re_per_m, p.exhaust(f.air.pressure));
        let w = self.tw.cd * self.tw.aero.map_or(1.0, |d| d.drag_multiplier(f.mach));
        let cd = DragBreakdown {
            friction: w * b.friction,
            pressure: w * b.pressure,
            base: w * b.base,
            fins: w * b.fins,
            protuberances: w * b.protuberances,
            total: w * b.total,
        };
        let axial = -vb[0].signum() * q * (cd.total + w * aero.axial_increment(f.mach, alpha_eff, b.total)) * self.a_ref;

        // Normal force against the lateral velocity.
        let mut nf = aero.normal_force(f.mach, f.re_per_m, alpha_eff);
        if let Some(d) = self.tw.aero {
            nf = nf.perturbed(d.cn_multiplier(f.mach), d.cp_shift_cal(f.mach) * self.input.vehicle.reference_diameter);
        }
        let normal = q * self.a_ref * nf.cn_alpha * alpha_eff;
        let (fy, fz) = if lateral > 1e-9 { (-normal * vb[1] / lateral, -normal * vb[2] / lateral) } else { (0.0, 0.0) };

        // Moments about the CG: the normal force at the CP, then damping (fins and bodies at their CPs, crossflow drag on the
        // turning body, the exhaust leaving at the nozzle) and the roll of the canted fins.
        let arm = p.cg - nf.cp;
        let wl = st.w[1].hypot(st.w[2]);
        let linear = 0.5 * rho * s * self.a_ref * nf.damping_sum(p.cg) + p.jet;
        let cross_sum = match self.cross.get() {
            Some((k, bits, sum)) if k == nsep.min(self.aeros.len() - 1) && bits == p.cg.to_bits() => sum,
            _ => {
                let sum = aero.crossflow_sum(p.cg);
                self.cross.set(Some((nsep.min(self.aeros.len() - 1), p.cg.to_bits(), sum)));
                sum
            }
        };
        let crossflow = 0.5 * rho * aero.crossflow_damping_of(cross_sum, f.mach);
        let damp = linear + crossflow * wl;
        // Nothing rolls a body whose fins are not canted while it is not rolling: no forcing, no rate to damp (and no Mach-box roll table to build).
        let roll = if st.w[0] == 0.0 && !aero.can_roll() { RollAero::default() } else { aero.roll(f.mach) };
        // Roll moment about the nose direction (right-handed, so clockwise seen from behind, the way a fin's angle increases).
        let roll_moment = if s > 1e-9 { q * (roll.forcing + roll.damping * st.w[0] / s) } else { 0.0 };
        let (mut my, mut mz) = (-arm * fz - damp * st.w[1], arm * fy - damp * st.w[2]);
        if thrust_torque[0] != 0.0 || thrust_torque[1] != 0.0 {
            my += thrust_torque[0];
            mz += thrust_torque[1];
        }
        let mx = roll_moment;

        // Euler's equations of an axisymmetric body (I_y = I_z = i_long, I_x = i_rot).
        let (i, ix) = (p.i_long, p.i_rot);
        let ang_acc = [mx / ix, (my + (i - ix) * st.w[2] * st.w[0]) / i, (mz + (ix - i) * st.w[0] * st.w[1]) / i];

        // Translation: body forces into the inertial frame.
        let force = rotate(st.q, [p.thrust + axial, fy, fz]);
        let aero_force = rotate(st.q, [axial, fy, fz]);
        let acc = [force[0] / p.mass, force[1] / p.mass, force[2] / p.mass - f.g];
        let rd = if s > 1e-9 { [f.rel[0] / s, f.rel[1] / s, f.rel[2] / s] } else { [0.0; 3] };

        // The fastest rotational rates (pitch frequency, damping, roll damping) bound the RK4 step.
        let wn = (q * self.a_ref * nf.cn_alpha.abs() * (nf.cp - p.cg).abs() / i).sqrt();
        let stiff = wn.max(damp / i).max(0.5 * rho * s.max(1.0) * roll.damping.abs() / ix);
        let pitch_freq = pitch_frequency(q, self.a_ref, nf.cn_alpha, nf.cp - p.cg, i);
        Diag {
            acc,
            ang_acc,
            thrust: p.thrust,
            drag: -dot(aero_force, rd),
            mass: p.mass,
            cg: p.cg,
            cp: Some(nf.cp),
            mach: f.mach,
            air: f.air,
            air_speed: s,
            alpha,
            cd,
            open: 0.0,
            wind: f.wind,
            propellant: 0.0,
            reynolds: 0.0,
            axis: rotate(st.q, [1.0, 0.0, 0.0]),
            omega: st.w,
            stiff,
            pitch_freq,
            q: st.q,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flight::{build_aeros, simulate, Launch, SimInput, Tweaks};
    use crate::staging::Timeline;
    use crate::vehicle::{
        BodyKind, BodySegment, ClusterTube, FinCrossSection, FinPlanform, FinSet, MassProps, NoseShape, StageMass, StageMotor, ThrustCurve, Timing, Vehicle,
        CURVE_PRESSURE,
    };

    fn cluster_vehicle(cluster: Vec<ClusterTube>, lateral_r2: f64) -> Vehicle {
        let r = 0.05;
        Vehicle {
            reference_diameter: 2.0 * r,
            body: vec![
                BodySegment {
                    station: 0.0,
                    length: 0.25,
                    fore_radius: 0.0,
                    aft_radius: r,
                    kind: BodyKind::Nose(NoseShape::TangentOgive),
                    tip_radius: 0.0,
                    roughness: 0.0,
                    aft_bore_radius: 0.0,
                },
                BodySegment {
                    station: 0.25,
                    length: 0.85,
                    fore_radius: r,
                    aft_radius: r,
                    kind: BodyKind::Tube,
                    tip_radius: 0.0,
                    roughness: 0.0,
                    aft_bore_radius: 0.0,
                },
            ],
            tube_fins: vec![],
            fin_sets: vec![FinSet {
                count: 4,
                station: 0.90,
                body_radius: r,
                root_chord: 0.16,
                tip_chord: 0.08,
                span: 0.09,
                sweep: 0.08,
                thickness: 0.003,
                cross_section: FinCrossSection::Square,
                cant: 0.0,
                roughness: 0.0,
                planform: FinPlanform::Trapezoidal,
                angles: Vec::new(),
                parent: 0,
                bodies: 1,
                mid_chord_cos: None,
                root_extent: None,
                le_radius: 0.0,
            }],
            protuberances: vec![],
            stages: vec![StageMass {
                dry: MassProps { mass: 1.0, cg: 0.55, i_long: 0.12, i_rot: 0.002 },
                fore_station: 0.0,
                aft_station: 1.10,
                motor: Some(StageMotor {
                    curve: ThrustCurve {
                        points: vec![(0.0, 0.0), (0.05, 200.0), (1.0, 200.0), (1.05, 0.0)],
                        propellant_mass: 0.20,
                        total_mass: 0.44,
                        length: 0.20,
                        diameter: 0.038,
                        nozzle_diameter: None,
                    },
                    mount_aft_station: 1.10,
                    ignition: Timing::LAUNCH,
                    ejection_delay: None,
                    tilt_lockout: None,
                    lateral_r2,
                    cluster,
                }),
                separation: Timing::BURNOUT,
            }],
            labels: Default::default(),
        }
    }

    #[test]
    fn zero_delay_cluster_matches_nominal_flight_bit_for_bit() {
        let d = 0.022;
        let launch = Launch { rail_length: 1.2, wind_speed: 2.0, wind_from: 0.7, ..Launch::default() };
        let nominal = simulate(&SimInput::new(cluster_vehicle(Vec::new(), d * d), launch.clone(), vec![]));
        let tubes = vec![ClusterTube { offset: [d, 0.0], delay: 0.0 }, ClusterTube { offset: [-d, 0.0], delay: 0.0 }];
        let clustered = simulate(&SimInput::new(cluster_vehicle(tubes, d * d), launch, vec![]));
        assert_eq!(clustered.summary, nominal.summary);
        assert_eq!(clustered.trajectory.samples, nominal.trajectory.samples);
    }

    #[test]
    fn staggered_and_motor_out_cluster_torques_and_tilts_toward_late_or_dead_tube() {
        let d = 0.025;
        // Motor-out on -y tube: lit tube at +y pushes forward, creating Mz = -y * F < 0 that tilts the nose toward -y (South).
        let dead_minus_y = cluster_vehicle(vec![ClusterTube { offset: [d, 0.0], delay: 0.0 }, ClusterTube { offset: [-d, 0.0], delay: f64::INFINITY }], d * d);
        let input = SimInput::new(dead_minus_y.clone(), Launch { rail_length: 0.5, ..Launch::default() }, vec![]);
        let aeros = build_aeros(&input);
        let ctx = Ctx::build(&input, &input.launch, Tweaks::NOMINAL, &aeros, Timeline::of(&input.vehicle));
        let p_mid = ctx.mass_props(0.5, 0);
        assert!((p_mid.thrust - 100.0).abs() < 1e-12);
        let torque = ctx.cluster_thrust_torque(0.5, 0, CURVE_PRESSURE);
        assert!(torque[0].abs() < 1e-12 && (torque[1] - (-d * 100.0)).abs() < 1e-12, "torque={torque:?}");
        // Unlit tube retains its full propellant mass after the lit tube burns out.
        let p_end = ctx.mass_props(5.0, 0);
        assert!((p_end.propellant - 0.10).abs() < 1e-12, "propellant={}", p_end.propellant);

        // Full rigid-body flight: dead tube on -y (South) pulls landing South; dead tube on +y (North) pulls landing North.
        let fly = |v| simulate(&SimInput::new(v, Launch { rail_length: 0.5, ..Launch::default() }, vec![]));
        let r_south = fly(dead_minus_y);
        let dead_plus_y = cluster_vehicle(vec![ClusterTube { offset: [d, 0.0], delay: f64::INFINITY }, ClusterTube { offset: [-d, 0.0], delay: 0.0 }], d * d);
        let r_north = fly(dead_plus_y);
        assert!(r_south.summary.landing_position[1] < -5.0, "expected tilt toward -y (South): {:?}", r_south.summary.landing_position);
        assert!(r_north.summary.landing_position[1] > 5.0, "expected tilt toward +y (North): {:?}", r_north.summary.landing_position);

        // Staggered ignition on z axis: lit tube at +z (West), delayed tube at -z (East) -> My = +z * F > 0 tilts nose toward -z (East).
        let late_minus_z = cluster_vehicle(vec![ClusterTube { offset: [0.0, d], delay: 0.0 }, ClusterTube { offset: [0.0, -d], delay: 0.35 }], d * d);
        let z_input = SimInput::new(late_minus_z.clone(), Launch { rail_length: 0.5, ..Launch::default() }, vec![]);
        let z_aeros = build_aeros(&z_input);
        let z_ctx = Ctx::build(&z_input, &z_input.launch, Tweaks::NOMINAL, &z_aeros, Timeline::of(&z_input.vehicle));
        assert!((z_ctx.cluster_thrust_torque(0.2, 0, CURVE_PRESSURE)[0] - d * 100.0).abs() < 1e-12);
        assert!(z_ctx.cluster_thrust_torque(0.6, 0, CURVE_PRESSURE)[0].abs() < 1e-12);
        assert!((z_ctx.cluster_thrust_torque(1.2, 0, CURVE_PRESSURE)[0] - (-d * 100.0)).abs() < 1e-12);
        let r_east = fly(late_minus_z);
        assert!(r_east.summary.landing_position[0] > 1.0, "expected tilt toward -z (East): {:?}", r_east.summary.landing_position);
    }
}
