//! Airframe internal loads along the axial stack: free-free beam d'Alembert axial force `N(x)`, transverse shear `V(x)`, bending moment `M(x)`, and thin-wall
//! shell stress / buckling margin (Bisplinghoff, Ashley & Halfman 1955 s. 3-2; Weingarten, Seide & Peterson, NASA SP-8007, 1968).

use std::f64::consts::PI;

use crate::aero::Aero;
use crate::atmosphere::Atmosphere;
use crate::flight::{EventKind, FlightResult, Sample};
use crate::vehicle::Vehicle;

/// Poisson ratio used to convert stock shear modulus `G` into Young's modulus `E = 2 (1 + nu) G` for isotropic shell buckling.
const POISSON: f64 = 0.30;

/// One mass element of the flying stack, measured from the nose tip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MassSpan {
    /// Mass (kg).
    pub mass: f64,
    /// Fore station (m).
    pub fore: f64,
    /// Aft station (m).
    pub aft: f64,
    /// Centre-of-gravity station (m).
    pub cg: f64,
    /// Transverse moment of inertia about [`cg`](Self::cg) (kg m^2).
    pub i_long: f64,
}

impl MassSpan {
    /// A uniform rod over `[fore, aft]` of `mass` (kg).
    pub fn uniform(mass: f64, fore: f64, aft: f64) -> Self {
        let len = (aft - fore).max(0.0);
        Self { mass, fore, aft: fore + len, cg: fore + 0.5 * len, i_long: mass * len * len / 12.0 }
    }

    /// A point mass at `station` (m).
    pub fn point(mass: f64, station: f64) -> Self {
        Self { mass, fore: station, aft: station, cg: station, i_long: 0.0 }
    }
}

/// Internal section loads at one axial `station` (m from the nose tip) at one flight instant.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StationLoad {
    /// Station from the nose tip (m).
    pub station: f64,
    /// Internal axial force (N): positive is tension pulling the section apart, negative is compression.
    pub axial: f64,
    /// Internal transverse shear force (N).
    pub shear: f64,
    /// Internal bending moment (N m).
    pub bending: f64,
}

/// Peak internal loads recorded at one `station` across an ascent/coast flight envelope.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StationEnvelope {
    /// Station from the nose tip (m).
    pub station: f64,
    /// Peak axial tension (N, `>= 0`).
    pub max_tension: f64,
    /// Peak axial compression magnitude (N, `>= 0`).
    pub max_compression: f64,
    /// Peak transverse shear magnitude `|V|` (N).
    pub max_shear: f64,
    /// Peak bending moment magnitude `|M|` (N m).
    pub max_bending: f64,
    /// Flight time at which [`max_bending`](Self::max_bending) occurred (s).
    pub time_at_max_bending: f64,
}

/// Peak wall stress and NASA SP-8007 local shell-buckling check of one structural tube or transition.
#[derive(Clone, Debug, PartialEq)]
pub struct ShellCheck {
    /// Part id in the [`bowshock_model::Rocket`].
    pub part: bowshock_model::PartId,
    /// Display name of the part.
    pub name: String,
    /// Station where combined stress peaked (m).
    pub station: f64,
    /// Flight time of peak combined stress (s).
    pub time: f64,
    /// Peak axial compressive stress `sigma_c = max(-N, 0) / A_wall` at that instant (Pa).
    pub axial_stress: f64,
    /// Peak bending stress `sigma_b = |M| r_o / I_wall` at that instant (Pa).
    pub bending_stress: f64,
    /// Combined peak compressive fibre stress `sigma_c + sigma_b` (Pa).
    pub combined_stress: f64,
    /// NASA SP-8007 interaction ratio `sigma_c / sigma_cr,c + sigma_b / sigma_cr,b` (`< 1` unbuckled); `None` when solid or `G = 0`.
    pub buckling_ratio: Option<f64>,
}

/// Envelope of internal loads over a flight.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoadEnvelope {
    /// Per-station envelopes in the order requested.
    pub stations: Vec<StationEnvelope>,
    /// Largest `q * alpha` encountered before deployment (Pa rad), and its time (s).
    pub max_q_alpha: (f64, f64),
    /// Peak bending moment anywhere on the stack (N m), its station (m) and time (s).
    pub peak_bending: (f64, f64, f64),
    /// Peak axial compression anywhere on the stack (N), its station (m) and time (s).
    pub peak_compression: (f64, f64, f64),
    /// Shell stress and NASA SP-8007 buckling checks for each hollow axial body part.
    pub shells: Vec<ShellCheck>,
}

/// NASA SP-8007 (1968, eqs. 10, 13, 24) critical axial compressive and pure-bending stresses `(sigma_cr_axial, sigma_cr_bending)` (Pa) of a thin circular
/// cylinder of mean radius `r_mean`, wall `thickness` and Young's modulus `young_modulus`.
pub fn sp8007_critical_stresses(r_mean: f64, thickness: f64, young_modulus: f64) -> Option<(f64, f64)> {
    if !(r_mean > 0.0 && thickness > 0.0 && thickness < r_mean && young_modulus > 0.0) {
        return None;
    }
    let classical = young_modulus / (3.0 * (1.0 - POISSON * POISSON)).sqrt() * (thickness / r_mean);
    let phi = (r_mean / thickness).sqrt() / 16.0;
    let one_minus = 1.0 - (-phi).exp();
    let gamma_axial = (1.0 - 0.901 * one_minus).max(0.05);
    let gamma_bending = (1.0 - 0.731 * one_minus).max(0.05);
    Some((gamma_axial * classical, gamma_bending * classical))
}

/// Free-free beam section loads `(N, V, M)` at `stations` for one flight `sample`, given mass distribution `masses` and `thrust_station` (m).
/// At both free ends (`x <= 0` and `x >= length`), `axial`, `shear` and `bending` close to zero by Newton-Euler equilibrium.
pub fn section_loads(vehicle: &Vehicle, aero: &Aero, masses: &[MassSpan], thrust_station: f64, sample: &Sample, stations: &[f64]) -> Vec<StationLoad> {
    let total_mass: f64 = masses.iter().map(|m| m.mass).sum();
    if total_mass <= 1e-12 || stations.is_empty() {
        return stations.iter().map(|&station| StationLoad { station, ..StationLoad::default() }).collect();
    }
    let cg = masses.iter().map(|m| m.mass * m.cg).sum::<f64>() / total_mass;
    let i_long: f64 = masses.iter().map(|m| m.i_long + m.mass * (m.cg - cg).powi(2)).sum();
    let air = Atmosphere::standard().at_msl(sample.altitude_msl);
    let re_per_m = sample.air_speed * sample.air_density / air.viscosity.max(1e-9);
    let alpha_raw = sample.angle_of_attack.abs();
    let alpha = if alpha_raw > 0.5 * PI { PI - alpha_raw } else { alpha_raw };
    let exhaust = (sample.thrust > 0.0).then_some(crate::aero::Exhaust { thrust: sample.thrust, pressure: sample.air_pressure });
    let comps = aero.components(sample.mach.max(0.0), re_per_m, exhaust, alpha);
    let q_s = sample.dynamic_pressure * vehicle.reference_area();
    let damp_q = if sample.air_speed > 1.0 { 0.5 * sample.air_density * sample.air_speed * vehicle.reference_area() * sample.pitch_rate.abs() } else { 0.0 };

    // Component stations and forces: `(station, axial_drag, normal_force)`.
    let mut aero_loads: Vec<(f64, f64, f64)> = Vec::with_capacity(comps.len() + 1);
    for (idx, c) in comps.iter().enumerate() {
        let x_drag = component_station(vehicle, idx);
        let x_cp = if c.cp.is_finite() { c.cp } else { x_drag };
        let f_axial = q_s * c.drag.total;
        let f_normal = q_s * c.cn_alpha * alpha + damp_q * c.cn_alpha * (x_cp - cg).abs() * (x_cp - cg).signum();
        aero_loads.push((x_cp, 0.0, f_normal));
        if f_axial != 0.0 {
            aero_loads.push((x_drag, f_axial, 0.0));
        }
    }
    if sample.thrust != 0.0 {
        aero_loads.push((thrust_station, -sample.thrust, 0.0));
    }

    let sum_axial: f64 = aero_loads.iter().map(|p| p.1).sum();
    let sum_normal: f64 = aero_loads.iter().map(|p| p.2).sum();
    let moment_cg: f64 = aero_loads.iter().map(|p| p.2 * (p.0 - cg)).sum();
    let ax = sum_axial / total_mass;
    let az = sum_normal / total_mass;
    let alpha_dot = if i_long > 1e-12 { moment_cg / i_long } else { 0.0 };

    stations
        .iter()
        .map(|&x| {
            let (mut ext_a, mut ext_v, mut ext_m) = (0.0, 0.0, 0.0);
            for &(xk, fa, fn_k) in &aero_loads {
                if xk <= x {
                    ext_a += fa;
                    ext_v += fn_k;
                    ext_m += fn_k * (x - xk);
                }
            }
            let (mut m_fore, mut in_v, mut in_m) = (0.0, 0.0, 0.0);
            for ms in masses {
                if x <= ms.fore && !(ms.aft <= ms.fore && x >= ms.fore) {
                    continue;
                }
                let (m_sub, cg_sub, i_sub) = if x >= ms.aft || ms.aft <= ms.fore + 1e-12 {
                    (ms.mass, ms.cg, ms.i_long)
                } else {
                    let f = ((x - ms.fore) / (ms.aft - ms.fore)).clamp(0.0, 1.0);
                    (ms.mass * f, ms.fore + f * (ms.cg - ms.fore), ms.i_long * f * f * f)
                };
                m_fore += m_sub;
                let fv = m_sub * (az + alpha_dot * (cg_sub - cg));
                in_v += fv;
                in_m += fv * (x - cg_sub) - i_sub * alpha_dot;
            }
            StationLoad { station: x, axial: m_fore * ax - ext_a, shear: ext_v - in_v, bending: ext_m - in_m }
        })
        .collect()
}

/// Midpoint station of component `idx` in [`Aero::components`] order (`bodies`, `fins`, `tube_fins`, `protuberances`).
fn component_station(v: &Vehicle, idx: usize) -> f64 {
    let nb = v.body.len();
    if idx < nb {
        let s = &v.body[idx];
        return s.station + 0.5 * s.length;
    }
    let nf = v.fin_sets.len();
    if idx < nb + nf {
        let f = &v.fin_sets[idx - nb];
        return f.station + 0.5 * f.root_chord;
    }
    let nt = v.tube_fins.len();
    if idx < nb + nf + nt {
        let t = &v.tube_fins[idx - nb - nf];
        return t.station + 0.5 * t.length;
    }
    match v.protuberances.get(idx - nb - nf - nt) {
        Some(crate::vehicle::Protuberance::LaunchLug { station, length, .. }) => station + 0.5 * length,
        Some(crate::vehicle::Protuberance::RailButton { station, .. }) => *station,
        None => 0.0,
    }
}

/// Dry mass spans `(model_stage_from_1, MassSpan)` of `rocket`, spanning axial, radial and internal parts over their true axial extents.
fn dry_mass_spans(rocket: &bowshock_model::Rocket) -> Vec<(usize, MassSpan)> {
    let mut out = Vec::new();
    for (id, mp) in rocket.component_masses() {
        if mp.mass <= 0.0 {
            continue;
        }
        let stage = rocket.pod_of(id).map_or_else(|| rocket.stage_of(id), |pod| rocket.stage_of(pod.parent)).unwrap_or(1);
        let (mut fore, mut aft) = rocket.part_span(id).unwrap_or((mp.cg, mp.cg));
        fore = fore.min(mp.cg);
        aft = aft.max(mp.cg);
        if mp.i_long > 0.0 && aft - fore < 1e-3 {
            (fore, aft) = (mp.cg - 5e-4, mp.cg + 5e-4);
        }
        out.push((stage, MassSpan { mass: mp.mass, fore, aft, cg: mp.cg, i_long: mp.i_long }));
    }
    out
}

/// Propellant remaining in each attached stage `nsep..full.stages.len()` at `sample`, and the active aft thrust-ring station (m).
fn stage_propellant_and_thrust(full: &Vehicle, windows: &[(Option<f64>, Option<f64>)], nsep: usize, stack_len: f64, sample: &Sample) -> (Vec<f64>, f64) {
    let slice = &full.stages[nsep..];
    let mut state = vec![0_u8; slice.len()]; // 0 burned, 1 unlit, 2 burning
    let (mut unlit_prop, mut burning_cap) = (0.0, 0.0);
    let mut thrust_station = None;
    for (j, st) in slice.iter().enumerate() {
        let Some(m) = &st.motor else { continue };
        let (t_ign, t_bo) = windows[nsep + j];
        let burned = t_bo.is_some_and(|tb| sample.t > tb + 1e-6 || (sample.t >= tb - 1e-9 && sample.thrust <= 1e-6));
        let unlit = !burned && t_ign.is_none_or(|ti| sample.t < ti - 1e-9);
        if unlit {
            state[j] = 1;
            unlit_prop += m.curve.propellant_mass;
        } else if !burned {
            state[j] = 2;
            burning_cap += m.curve.propellant_mass;
            if thrust_station.is_none() {
                thrust_station = Some(m.mount_aft_station.min(stack_len));
            }
        }
    }
    let rem = (sample.propellant_mass - unlit_prop).max(0.0);
    let props = slice
        .iter()
        .enumerate()
        .map(|(j, st)| match (&st.motor, state[j]) {
            (Some(m), 1) => m.curve.propellant_mass,
            (Some(m), 2) if burning_cap > 1e-12 => (rem * m.curve.propellant_mass / burning_cap).min(m.curve.propellant_mass),
            _ => 0.0,
        })
        .collect();
    let fallback = slice.iter().find_map(|st| st.motor.as_ref().map(|m| m.mount_aft_station.min(stack_len))).unwrap_or(stack_len);
    (props, thrust_station.unwrap_or(fallback))
}

/// Structural load envelope and NASA SP-8007 shell-buckling checks for `rocket` over `result` (through upper-stage boost up to first recovery deployment).
pub fn rocket_loads(
    rocket: &bowshock_model::Rocket,
    motors: &bowshock_motors::MotorDb,
    result: &FlightResult,
) -> Result<LoadEnvelope, crate::from_model::BridgeError> {
    let full = crate::from_model::vehicle(rocket, motors, crate::from_model::Phase::Full)?;
    let num_stages = full.stages.len().max(1);
    let part_stations = rocket.stations();
    let mut query_stations: Vec<f64> = Vec::with_capacity(2 * rocket.parts().len() + 1);
    for (i, p) in rocket.parts().iter().enumerate() {
        query_stations.push(part_stations[i]);
        query_stations.push(part_stations[i] + 0.5 * p.kind.length());
    }
    if let Some(&last) = part_stations.last() {
        query_stations.push(last);
    }

    let all_dry = dry_mass_spans(rocket);
    let ballast = rocket.active_configuration().ballast.filter(|b| b.mass > 0.0);
    let mut stacks: Vec<(Vehicle, Aero, Vec<MassSpan>, usize)> = Vec::with_capacity(num_stages);
    for nsep in 0..num_stages {
        let first = 1 + nsep;
        let v = if nsep == 0 { full.clone() } else { crate::from_model::vehicle(rocket, motors, crate::from_model::Phase::UpperFrom(first))? };
        let aero = Aero::new(&v);
        let mut dry: Vec<MassSpan> = all_dry.iter().filter(|(st, _)| *st >= first).map(|(_, sp)| *sp).collect();
        if let Some(b) = ballast.filter(|b| b.station <= v.length() + 1e-6) {
            dry.push(MassSpan::point(b.mass, b.station));
        }
        let attached_parts = rocket.parts().iter().take_while(|p| rocket.stage_of(p.id).is_some_and(|st| st >= first)).count();
        stacks.push((v, aero, dry, attached_parts));
    }

    let mut sep_times: Vec<f64> = result.trajectory.events.iter().filter(|e| e.kind == EventKind::Separation).map(|e| e.t).collect();
    sep_times.sort_by(f64::total_cmp);
    let windows: Vec<(Option<f64>, Option<f64>)> = (0..num_stages)
        .map(|k| {
            let ign = result.trajectory.events.iter().find(|e| e.kind == EventKind::Ignition && e.stage == Some(k)).map(|e| e.t);
            let bo = result.trajectory.events.iter().find(|e| e.kind == EventKind::Burnout && e.stage == Some(k)).map(|e| e.t);
            (ign, bo)
        })
        .collect();
    let until = result.trajectory.events.iter().filter(|e| matches!(e.kind, EventKind::Deploy(_))).map(|e| e.t).fold(f64::INFINITY, f64::min);

    let mut env: Vec<StationEnvelope> = query_stations.iter().map(|&station| StationEnvelope { station, ..StationEnvelope::default() }).collect();
    let mut max_q_alpha = (0.0_f64, 0.0_f64);
    let mut peak_bending = (0.0_f64, 0.0_f64, 0.0_f64);
    let mut peak_compression = (0.0_f64, 0.0_f64, 0.0_f64);
    let mut shell_best: Vec<Option<ShellCheck>> = vec![None; rocket.parts().len()];
    let mut spans = Vec::with_capacity(all_dry.len() + num_stages + 1);

    for s in result.trajectory.samples.iter().filter(|s| s.t <= until && s.mass > 0.0) {
        let nsep = sep_times.partition_point(|&ts| ts <= s.t + 1e-9).min(stacks.len() - 1);
        let (v, aero, dry, attached_parts) = &stacks[nsep];
        if *attached_parts == 0 {
            continue;
        }
        let qa = s.dynamic_pressure * s.angle_of_attack.abs();
        if qa > max_q_alpha.0 {
            max_q_alpha = (qa, s.t);
        }
        spans.clear();
        spans.extend_from_slice(dry);
        let (props, thrust_station) = stage_propellant_and_thrust(&full, &windows, nsep, v.length(), s);
        for (st, prop) in full.stages[nsep..].iter().zip(props) {
            if let Some(m) = &st.motor {
                let casing = (m.curve.total_mass - m.curve.propellant_mass).max(0.0);
                let aft = m.mount_aft_station.min(v.length());
                let fore = (m.mount_aft_station - m.curve.length).max(0.0).min(aft);
                spans.push(MassSpan::uniform(casing + prop, fore, aft));
            }
        }
        let n_query = 2 * *attached_parts + 1;
        let loads = section_loads(v, aero, &spans, thrust_station, s, &query_stations[..n_query]);
        for (slot, l) in env[..n_query].iter_mut().zip(&loads) {
            slot.max_tension = slot.max_tension.max(l.axial.max(0.0));
            let comp = (-l.axial).max(0.0);
            if comp > slot.max_compression {
                slot.max_compression = comp;
            }
            if comp > peak_compression.0 {
                peak_compression = (comp, l.station, s.t);
            }
            slot.max_shear = slot.max_shear.max(l.shear.abs());
            let bend = l.bending.abs();
            if bend > slot.max_bending {
                slot.max_bending = bend;
                slot.time_at_max_bending = s.t;
            }
            if bend > peak_bending.0 {
                peak_bending = (bend, l.station, s.t);
            }
        }
        for (pi, part) in rocket.parts()[..*attached_parts].iter().enumerate() {
            if matches!(part.kind, bowshock_model::PartKind::NoseCone { .. }) {
                continue;
            }
            for (k, r_o) in [
                (2 * pi, 0.5 * part.kind.fore_diameter()),
                (2 * pi + 1, 0.25 * (part.kind.fore_diameter() + part.kind.aft_diameter())),
                (2 * pi + 2, 0.5 * part.kind.aft_diameter()),
            ] {
                let t_wall = part.thickness.clamp(0.0, r_o);
                let r_i = (r_o - t_wall).max(0.0);
                let area = PI * (r_o * r_o - r_i * r_i);
                let inertia = 0.25 * PI * (r_o.powi(4) - r_i.powi(4));
                if area <= 1e-12 || inertia <= 1e-18 {
                    continue;
                }
                let l = &loads[k];
                let sigma_c = (-l.axial).max(0.0) / area;
                let sigma_b = l.bending.abs() * r_o / inertia;
                let combined = sigma_c + sigma_b;
                if shell_best[pi].as_ref().is_none_or(|prev| combined > prev.combined_stress) {
                    let g = part.material.material().shear_modulus;
                    let young = 2.0 * (1.0 + POISSON) * g;
                    let r_mean = 0.5 * (r_o + r_i);
                    let buckling_ratio = sp8007_critical_stresses(r_mean, t_wall, young).map(|(cr_c, cr_b)| sigma_c / cr_c + sigma_b / cr_b);
                    shell_best[pi] = Some(ShellCheck {
                        part: part.id,
                        name: part.display_name(),
                        station: l.station,
                        time: s.t,
                        axial_stress: sigma_c,
                        bending_stress: sigma_b,
                        combined_stress: combined,
                        buckling_ratio,
                    });
                }
            }
        }
    }

    Ok(LoadEnvelope { stations: env, max_q_alpha, peak_bending, peak_compression, shells: shell_best.into_iter().flatten().collect() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vehicle::{BodyKind, BodySegment, FinCrossSection, FinPlanform, FinSet, Labels, NoseShape};

    fn test_vehicle() -> Vehicle {
        let r = 0.038;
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
                    roughness: 20e-6,
                    aft_bore_radius: 0.0,
                },
                BodySegment {
                    station: 0.25,
                    length: 0.95,
                    fore_radius: r,
                    aft_radius: r,
                    kind: BodyKind::Tube,
                    tip_radius: 0.0,
                    roughness: 20e-6,
                    aft_bore_radius: 0.0,
                },
            ],
            tube_fins: vec![],
            fin_sets: vec![FinSet {
                count: 4,
                station: 1.02,
                body_radius: r,
                root_chord: 0.16,
                tip_chord: 0.06,
                span: 0.08,
                sweep: 0.08,
                thickness: 0.003,
                cross_section: FinCrossSection::Hexagonal(0.25),
                cant: 0.0,
                roughness: 20e-6,
                planform: FinPlanform::Trapezoidal,
                angles: Vec::new(),
                parent: 0,
                bodies: 1,
                mid_chord_cos: None,
                root_extent: None,
                le_radius: 0.0,
            }],
            protuberances: vec![],
            stages: vec![],
            labels: Labels::default(),
        }
    }

    #[test]
    fn free_free_beam_closes_to_zero_at_both_ends_and_peaks_inside() {
        let v = test_vehicle();
        let aero = Aero::new(&v);
        let masses = [MassSpan::uniform(0.35, 0.0, 0.25), MassSpan::uniform(1.10, 0.25, 1.20), MassSpan::point(0.25, 0.45)];
        let sample = Sample {
            t: 1.2,
            altitude_msl: 600.0,
            air_speed: 260.0,
            mach: 0.78,
            air_density: 1.15,
            air_pressure: 94_000.0,
            dynamic_pressure: 0.5 * 1.15 * 260.0 * 260.0,
            angle_of_attack: 6f64.to_radians(),
            thrust: 850.0,
            pitch_rate: 0.35,
            mass: 1.70,
            ..Sample::default()
        };
        let stations: Vec<f64> = (0..=24).map(|i| 1.20 * f64::from(i) / 24.0).collect();
        let loads = section_loads(&v, &aero, &masses, 0.95, &sample, &stations);
        let (fore, aft) = (loads.first().unwrap(), loads.last().unwrap());
        assert!(fore.axial.abs() < 1e-9 && fore.shear.abs() < 1e-9 && fore.bending.abs() < 1e-9, "{fore:?}");
        assert!(aft.axial.abs() < 1e-9 && aft.shear.abs() < 1e-9 && aft.bending.abs() < 1e-9, "{aft:?}");
        let max_m = loads.iter().map(|l| l.bending.abs()).fold(0.0, f64::max);
        let min_n = loads.iter().map(|l| l.axial).fold(0.0, f64::min);
        assert!(max_m > 10.0, "expected substantial bending moment at M 0.78 / 6 deg, got {max_m}");
        assert!(min_n < -200.0, "expected axial compression ahead of thrust bulkhead, got {min_n}");
    }

    #[test]
    fn sp8007_buckling_scales_with_thickness_over_radius_and_knockdown_grows_for_thinner_shells() {
        let e = 2.0 * 1.3 * 4.14e9;
        let (cr_thick, _) = sp8007_critical_stresses(0.038, 0.002, e).unwrap();
        let (cr_thin, _) = sp8007_critical_stresses(0.038, 0.001, e).unwrap();
        // Halving wall thickness cuts classical stress by 2 and lowers the SP-8007 knockdown factor gamma, so critical stress falls more than 2x.
        assert!(cr_thin < 0.5 * cr_thick && cr_thin > 0.25 * cr_thick, "{cr_thin} vs {cr_thick}");
        assert!(sp8007_critical_stresses(0.038, 0.0, e).is_none());
    }

    #[test]
    fn rocket_loads_compresses_fin_can_ahead_of_aft_thrust_ring_and_keeps_bending_continuous() {
        let bytes = include_bytes!("../../bowshock/assets/examples/hpr_l1_cert.bowshock");
        let rocket = bowshock_model::Rocket::from_bytes(bytes).unwrap();
        let motors = bowshock_motors::MotorDb::bundled();
        let launch = crate::flight::Launch { wind_speed: 6.0, ..Default::default() };
        let input = crate::from_model::sim_input(&rocket, &motors, crate::from_model::Phase::Full, launch).unwrap();
        let result = crate::flight::simulate(&input);
        let env = rocket_loads(&rocket, &motors, &result).unwrap();
        assert!(env.peak_compression.0 > 50.0 && env.peak_bending.0 > 0.2, "{env:?}");
        // Aft-most body tube surrounds the motor mount ahead of `mount_aft_station`, so boost puts its shell in compression.
        let aft_shell = env.shells.last().expect("body tube shell");
        assert!(aft_shell.axial_stress > 0.0 && aft_shell.bending_stress > 0.0, "{aft_shell:?}");
        assert!(aft_shell.buckling_ratio.is_some_and(|r| r > 0.0 && r < 1.0), "{aft_shell:?}");
        // Spanning couplers, inner tubes and fins over their true extents leaves no step jump in bending across any internal CG.
        let v = crate::from_model::vehicle(&rocket, &motors, crate::from_model::Phase::Full).unwrap();
        let aero = Aero::new(&v);
        let spans: Vec<MassSpan> = dry_mass_spans(&rocket).into_iter().map(|(_, s)| s).collect();
        let sample = result
            .trajectory
            .samples
            .iter()
            .max_by(|a, b| (a.dynamic_pressure * a.angle_of_attack.abs()).total_cmp(&(b.dynamic_pressure * b.angle_of_attack.abs())))
            .unwrap();
        let fine: Vec<f64> = (0..=400).map(|i| v.length() * f64::from(i) / 400.0).collect();
        let curve = section_loads(&v, &aero, &spans, v.length(), sample, &fine);
        let peak = curve.iter().map(|l| l.bending.abs()).fold(0.0, f64::max).max(1e-6);
        assert!(curve.windows(2).all(|w| (w[1].bending - w[0].bending).abs() < 0.03 * peak));
        assert!(curve.last().unwrap().bending.abs() < 1e-9);
    }

    #[test]
    fn staged_rocket_loads_track_sustainer_boost_past_separation_without_depleting_unlit_sustainer() {
        let bytes = include_bytes!("../../bowshock/assets/examples/two_stage.bowshock");
        let rocket = bowshock_model::Rocket::from_bytes(bytes).unwrap();
        let motors = bowshock_motors::MotorDb::bundled();
        let launch = crate::flight::Launch {
            wind_speed: 0.0,
            wind_levels: vec![
                crate::flight::WindPoint { altitude: 400.0, speed: 0.0, from: 0.0 },
                crate::flight::WindPoint { altitude: 420.0, speed: 25.0, from: 0.0 },
            ],
            ..Default::default()
        };
        let input = crate::from_model::sim_input(&rocket, &motors, crate::from_model::Phase::Full, launch).unwrap();
        let result = crate::flight::simulate(&input);
        let t_sep = result.trajectory.events.iter().find(|e| e.kind == EventKind::Separation).unwrap().t;
        let full = crate::from_model::vehicle(&rocket, &motors, crate::from_model::Phase::Full).unwrap();
        let windows: Vec<(Option<f64>, Option<f64>)> = (0..full.stages.len())
            .map(|k| {
                let ign = result.trajectory.events.iter().find(|e| e.kind == EventKind::Ignition && e.stage == Some(k)).map(|e| e.t);
                let bo = result.trajectory.events.iter().find(|e| e.kind == EventKind::Burnout && e.stage == Some(k)).map(|e| e.t);
                (ign, bo)
            })
            .collect();
        // Mid-booster burn: unlit sustainer (stage 1) keeps 100 % of its propellant.
        let mid_booster = result.trajectory.samples.iter().find(|s| s.t > 0.2 && s.t < t_sep - 0.1 && s.thrust > 10.0).unwrap();
        let (props, thrust_x) = stage_propellant_and_thrust(&full, &windows, 0, full.length(), mid_booster);
        let sustainer_prop = full.stages[1].motor.as_ref().unwrap().curve.propellant_mass;
        assert!((props[1] - sustainer_prop).abs() < 1e-12, "unlit sustainer depleted early: {props:?}");
        assert!((thrust_x - full.stages[0].motor.as_ref().unwrap().mount_aft_station.min(full.length())).abs() < 1e-9);
        // Full envelope vs truncated-at-separation: sustainer boost after separation increases upper-stage speed and loads.
        let env = rocket_loads(&rocket, &motors, &result).unwrap();
        let mut truncated = result.clone();
        truncated.trajectory.events.push(crate::flight::Event { t: t_sep, kind: EventKind::Deploy("Cut".into()), altitude: 0.0, stage: None });
        let env_before_sep = rocket_loads(&rocket, &motors, &truncated).unwrap();
        assert!(env.max_q_alpha.1 > t_sep && env.peak_bending.0 > env_before_sep.peak_bending.0, "{env:?} vs {env_before_sep:?}");
        assert!(env.stations[1].max_compression > env_before_sep.stations[1].max_compression);
    }
}
