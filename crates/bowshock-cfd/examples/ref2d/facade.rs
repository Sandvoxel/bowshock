//! Facade cases: the `Analysis` runs of the reference groups.

use super::*;

// ---------------------------------------------------------------------------------------------------------------------------------
// Facade cases

pub struct Facade {
    pub id: String,
    pub group: &'static str,
    pub gates: &'static [&'static str],
    pub body: BodySpec,
    pub atmosphere: Option<Atmosphere>,
    pub wake: Option<Wake>,
    pub res: Resolution,
    pub mach: f64,
    pub roughness: f64,
    pub tolerance: Option<f64>,
    pub motor: Option<MotorSpec>,
    pub fins: Option<FinSpec>,
    pub backend: Backend,
    pub keep_wall: bool,
    /// Experimental or analytic data the case is compared with elsewhere (kept next to the inputs for the reader).
    pub data: Value,
}

pub fn round6(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}

pub fn finite(x: f64) -> Value {
    if x.is_finite() {
        json!(x)
    } else {
        Value::Null
    }
}

pub fn wake_name(w: Option<Wake>, rans: bool) -> &'static str {
    match w.unwrap_or(if rans { Wake::Base } else { Wake::Sting }) {
        Wake::Base => "base",
        Wake::Sting => "sting",
    }
}

pub fn resolution_name(r: Resolution) -> String {
    format!("{r:?}").to_lowercase()
}

impl Facade {
    pub fn rans(&self) -> bool {
        self.atmosphere.is_some()
    }

    pub fn inputs(&self) -> Value {
        json!({
            "kind": "facade",
            "equations": if self.rans() { "rans" } else { "euler" },
            "body": body_json(&self.body),
            "atmosphere": self.atmosphere.as_ref().map(atmosphere_json),
            "wake": wake_name(self.wake, self.rans()),
            "resolution": resolution_name(self.res),
            "mach": self.mach,
            "roughness_m": self.roughness,
            "drag_tolerance": self.tolerance,
            "motor": self.motor.as_ref().map(motor_json),
            "fins": self.fins.as_ref().map(fins_json),
            "grid_mach": null,
        })
    }

    /// Runs the case; the error text of a failed run goes into the record, it does not stop the generator.
    pub fn run(&self) -> Result<Value, String> {
        let mut a = Analysis::legacy(&self.body).map_err(|e| e.to_string())?.resolution(self.res).backend(self.backend);
        if let Some(atmosphere) = self.atmosphere {
            a = a.viscous(FlightConditions { atmosphere });
        }
        if let Some(w) = self.wake {
            a = a.wake(w);
        }
        if self.roughness > 0.0 {
            a = a.roughness(self.roughness);
        }
        if let Some(t) = self.tolerance {
            a = a.drag_tolerance(t);
        }
        if let Some(m) = self.motor {
            a = a.motor(m);
        }
        if let Some(f) = &self.fins {
            a = a.fins(f.clone());
        }
        let t0 = Instant::now();
        let polar = a.run(&[self.mach]).map_err(|e| e.to_string())?;
        let wall_s = t0.elapsed().as_secs_f64();
        let want_gpu = self.backend == Backend::Gpu;
        if want_gpu && polar.backend != BackendUsed::Gpu {
            return Err(format!("GPU requested, ran on {:?}: {:?}", polar.backend, polar.fallback));
        }
        let p = &polar.points[0];
        let (d, r) = (&p.drag, &p.detail);
        let cd_aft: f64 = r.cd_aft.iter().sum();
        let cd_solver_total = r.cd_nose + cd_aft + r.cd_friction + if r.cd_base_solver.is_finite() { r.cd_base_solver } else { 0.0 };
        let mut numbers = Map::new();
        numbers.insert("cd_total_facade".into(), json!(d.total));
        numbers.insert("cd_solver_total".into(), json!(cd_solver_total));
        numbers.insert("cd_pressure_forebody".into(), json!(d.forebody_pressure));
        numbers.insert("cd_nose".into(), json!(r.cd_nose));
        numbers.insert("cd_aft".into(), json!(r.cd_aft));
        numbers.insert("cd_friction".into(), if self.rans() { json!(r.cd_friction) } else { Value::Null });
        numbers.insert("cd_base_solver".into(), finite(r.cd_base_solver));
        numbers.insert("cd_base_facade".into(), json!(d.base));
        numbers.insert("base_modelled".into(), json!(d.base_modelled));
        numbers.insert("cp_base".into(), finite(r.cp_base));
        numbers.insert("y_plus_max".into(), finite(r.y_plus_max));
        numbers.insert("fins_empirical".into(), d.fins.map_or(Value::Null, |f| json!({"friction": f.friction, "pressure": f.pressure})));
        numbers.insert("iterations".into(), json!(r.iterations));
        numbers.insert("residual_drop_orders".into(), finite(r.residual_drop_orders));
        numbers.insert("stop_reason".into(), json!(format!("{:?}", r.stop_reason)));
        numbers.insert("stop_reason_text".into(), json!(r.stop_reason.to_string()));
        numbers.insert("quality".into(), json!(format!("{:?}", p.quality)));
        numbers.insert("warnings".into(), json!(p.warnings.iter().map(|w| format!("{w:?}")).collect::<Vec<_>>()));
        numbers.insert("farfield_dp".into(), finite(r.farfield_dp));
        if self.keep_wall {
            let wall: Vec<Value> = r.wall.iter().map(|w| json!([round6(w.x), round6(w.r), round6(w.cp)])).collect();
            numbers.insert("wall_x_r_cp".into(), Value::Array(wall));
        }
        let gpu = bowshock_cfd::gpu_name();
        Ok(json!({
            "id": self.id,
            "group": self.group,
            "gates": self.gates,
            "inputs": self.inputs(),
            "data": self.data,
            "backend": format!("{:?}", polar.backend),
            "precision": match polar.backend { BackendUsed::Cpu => "f64", BackendUsed::Gpu => "df32" },
            "gpu": if polar.backend == BackendUsed::Gpu { json!(gpu) } else { Value::Null },
            "numbers": Value::Object(numbers),
            "wall_s": wall_s,
        }))
    }
}

pub fn error_record(id: &str, group: &str, inputs: Value, err: &str) -> Value {
    json!({"id": id, "group": group, "inputs": inputs, "error": err})
}

pub fn run_facades(cases: Vec<Facade>, errors: &mut usize) -> Vec<Value> {
    let mut out = Vec::new();
    for c in cases {
        println!("ref2d: {} ...", c.id);
        match c.run() {
            Ok(v) => {
                println!(
                    "ref2d: {}  backend {}  cd_solver_total {:.5}  iters {}  stop {}  wall {:.1} s",
                    c.id,
                    v["backend"],
                    v["numbers"]["cd_solver_total"].as_f64().unwrap_or(f64::NAN),
                    v["numbers"]["iterations"],
                    v["numbers"]["stop_reason"],
                    v["wall_s"].as_f64().unwrap_or(f64::NAN)
                );
                out.push(v);
            }
            Err(e) => {
                println!("ref2d: {} FAILED: {e}", c.id);
                *errors += 1;
                out.push(error_record(&c.id, c.group, c.inputs(), &e));
            }
        }
    }
    out
}

pub fn isa(h: f64) -> Atmosphere {
    Atmosphere::Isa { altitude_m: h }
}

pub fn facade(id: String, group: &'static str, gates: &'static [&'static str], body: BodySpec, mach: f64, backend: Backend) -> Facade {
    Facade {
        id,
        group,
        gates,
        body,
        atmosphere: None,
        wake: None,
        res: Resolution::Coarse,
        mach,
        roughness: 0.0,
        tolerance: None,
        motor: None,
        fins: None,
        backend,
        keep_wall: false,
        data: Value::Null,
    }
}

pub fn g3_cases() -> Vec<Facade> {
    [(Backend::Cpu, "cpu"), (Backend::Gpu, "gpu")]
        .into_iter()
        .map(|(backend, tag)| Facade {
            atmosphere: Some(isa(0.0)),
            keep_wall: true,
            data: json!({"README_G3": {"cd_total": 0.21300, "friction": 0.09003, "base": 0.12257, "cp_base": -0.1226, "y_plus_max": 0.648}}),
            ..facade(format!("g3-{tag}"), "g3", &["G-V3"], g3_body(), 0.5, backend)
        })
        .collect()
}

/// The 10 Mach numbers of the app's drag table over [0.1, 3.0] (`analyze/cfd/plan.rs::nodes`).
pub const TABLE_NODES: [f64; 10] = [0.1, 0.5, 0.8, 0.9, 1.0, 1.1, 1.3, 1.7, 2.3, 3.0];
/// Altitude of the app's table solve (m).
pub const TABLE_ALTITUDE_M: f64 = 120.0;
/// `DRAG_TOLERANCE` of `analyze/cfd/plan.rs`.
pub const TABLE_DRAG_TOLERANCE: f64 = 0.002;

/// Body, fin set and roughness of the example rocket as the app's plan maps them.
pub fn example_plan() -> (BodySpec, FinSpec, f64) {
    let body = tube_body(0.2286, 0.0762, 0.9134);
    let fins = FinSpec {
        count: 3,
        root_chord: 0.12,
        tip_chord: 0.05,
        span: 0.0762,
        sweep: 0.06,
        thickness: 0.00318,
        roughness: 6e-5,
        root_te_to_base: 0.0,
        profile: FinProfile::Square,
    };
    (body, fins, 6e-5)
}

pub fn table_cases(rans: bool) -> Vec<Facade> {
    let (body, fins, roughness) = example_plan();
    TABLE_NODES
        .iter()
        .map(|&m| {
            let id = format!("table-{}-M{m:.2}", if rans { "rans" } else { "euler" });
            if rans {
                Facade {
                    atmosphere: Some(isa(TABLE_ALTITUDE_M)),
                    roughness,
                    tolerance: Some(TABLE_DRAG_TOLERANCE),
                    fins: Some(fins.clone()),
                    keep_wall: true,
                    ..facade(id, "table-rans", &["G-V4"], body.clone(), m, Backend::Gpu)
                }
            } else {
                Facade { wake: Some(Wake::Base), keep_wall: true, ..facade(id, "table-euler", &["G-V4", "G-W1"], body.clone(), m, Backend::Gpu) }
            }
        })
        .collect()
}

pub fn euler_base_cases() -> Vec<Facade> {
    let bodies: [(&str, BodySpec); 3] = [("g3-transition", transition_body()), ("arcas", arcas_body()), ("two-stage-46d", two_stage_body())];
    let mut out = Vec::new();
    for (name, body) in bodies {
        for m in [0.5, 0.9, 1.3, 2.0] {
            out.push(Facade {
                wake: Some(Wake::Base),
                keep_wall: true,
                ..facade(format!("euler-base-{name}-M{m:.2}"), "euler-base", &["G-W1"], body.clone(), m, Backend::Gpu)
            });
        }
    }
    out
}

pub fn arcas_cases() -> Vec<Facade> {
    let mut out = Vec::new();
    let rows = arcas::TRANSONIC
        .iter()
        .map(|&(m, off, _)| (m, off, "D4013", arcas::TRANSONIC_T0_K, arcas::TRANSONIC_RE_PER_M))
        .chain(arcas::SUPERSONIC.iter().map(|&(m, off, _)| (m, off, "D4014", arcas::SUPERSONIC_T0_K, arcas::SUPERSONIC_RE_PER_M)));
    for (m, data_off, report, t0, re) in rows {
        out.push(Facade {
            atmosphere: Some(tunnel(m, t0, re)),
            res: Resolution::Medium,
            data: json!({"report": report, "ca_fins_off": data_off, "t0_k": t0, "re_per_m": re}),
            ..facade(format!("arcas-off-M{m:.2}"), "arcas", &["G-V4"], arcas_body(), m, Backend::Gpu)
        });
    }
    out
}

pub fn tp2005_cases() -> Vec<Facade> {
    let body = tube_body(tp2005::NOSE_LENGTH, tp2005::BODY_DIAMETER, tp2005::BASE_STATION - tp2005::NOSE_LENGTH);
    tp2005::TABLE_II
        .iter()
        .map(|&row| {
            let (minf, me, _, ptj_pinf) = row;
            let atmosphere = tunnel(minf, tp2005::T0_K, tp2005::RE_PER_M);
            let p_inf = atmosphere.state().expect("tunnel state").pressure_pa;
            let motor = MotorSpec {
                exit_diameter: tp2005::NOZZLE_EXIT_DIAMETER,
                exit_mach: me,
                exit_pressure_pa: ptj_pinf / (1.0 + 0.2 * me * me).powf(3.5) * p_inf,
                total_temperature_k: tp2005::JET_TOTAL_TEMPERATURE_K,
            };
            Facade {
                atmosphere: Some(atmosphere),
                res: Resolution::Medium,
                motor: Some(motor),
                data: json!({"pb_over_pinf_data": tp2005::base_pressure_ratio(row), "ptj_over_pinf": ptj_pinf, "gate_band_abs": 0.15}),
                ..facade(format!("tp2005-M{minf:.2}-Me{me:.2}"), "tp2005", &["G-V4"], body.clone(), minf, Backend::Gpu)
            }
        })
        .collect()
}
