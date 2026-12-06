//! Scripted solves for screenshots and tests: a developer hook, not a feature.
//!
//! A real solve of the example takes minutes and the headless driver (`bowshock drive`) waits for every running task before its
//! next step, so a screenshot of a solve *in progress* cannot be taken from a real one. With `BOWSHOCK_CFD_DEMO` set to a comma
//! separated list of [`Demo`] names, the next solves the screen starts play a scripted stream of the same [`cfd::Event`]s the
//! worker would send (the screen cannot tell them apart) instead of running the solver, one name per solve:
//!
//! ```text
//! BOWSHOCK_CFD_DEMO=mid cargo run -q -p bowshock -- drive --example crates/bowshock/scripts/cfd-progress.drive out/cfd-progress
//! ```
//!
//! The numbers are made up (a smooth transonic drag rise, iteration counts of the order the HANDOFF reports, one point that hits
//! the iteration cap) and so are the flow fields (`synthetic_field`: a cone shock, a stagnation region, a shoulder expansion and a
//! wake painted on the real grid of the body); nothing here comes from the solver. `mid` plays the picture of the point in flight
//! (at iterations 0, 500 and 1 000) and `done` the final field of every point. The real event stream is covered by the ignored tests
//! of [`super::cfd`].

use std::collections::VecDeque;

use bowshock_model::{CfdLiftPoint, CfdLiftTable, CfdPoint, CfdQuality};

use super::cfd::{self, Event, Job, Tally};
use super::solve::{Iteration, MachineInfo, MachineState, Outcome, PointDone};
use bowshock_core as solver;
use std::sync::Arc;

/// Which scripted solve to play.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Demo {
    /// A drag solve stopped partway: four points solved, the fifth running.
    Mid,
    /// A solve that finished: the drag table and, when the job has them, the 3D angles.
    Done,
    /// A drag solve that was cancelled with five points solved.
    Stopped,
    /// A solve whose drag table is done and whose 3D angles are stopped partway: the third Mach number is at its second angle.
    AngleMid,
    /// [`Demo::AngleMid`], cancelled.
    AngleStopped,
    /// A drag solve that is still setting up a remote GPU (building the worker there).
    RemoteSetup,
    /// A drag solve stopped partway on a remote GPU.
    RemoteMid,
    /// A drag solve shared by three machines (this computer, a remote GPU, one still building its worker), stopped partway with
    /// two points in flight.
    ShareMid,
    /// The angles of a solve shared by the same three machines, stopped partway.
    AngleShareMid,
    /// [`Demo::AngleMid`] with 3D flow fields: the finned finner of the fixture (`BOWSHOCK_FLOW3_FIXTURE`, default the one in
    /// `crates/bowshock/tests/data`) with its velocities scaled to the point's Mach number, as live snapshots and final fields.
    Flow3dMid,
    /// [`Demo::Done`] with 3D flow fields at the angle nodes.
    Flow3dDone,
}

impl Demo {
    fn parse(name: &str) -> Option<Demo> {
        Some(match name.trim() {
            "mid" => Demo::Mid,
            "done" => Demo::Done,
            "stopped" => Demo::Stopped,
            "angle-mid" => Demo::AngleMid,
            "angle-stopped" => Demo::AngleStopped,
            "remote-setup" => Demo::RemoteSetup,
            "remote-mid" => Demo::RemoteMid,
            "share-mid" => Demo::ShareMid,
            "angle-share-mid" => Demo::AngleShareMid,
            "flow3d-mid" => Demo::Flow3dMid,
            "flow3d-done" => Demo::Flow3dDone,
            _ => return None,
        })
    }
}

/// The scripts named by `BOWSHOCK_CFD_DEMO` (`Env::cfd_demo`), in order.
pub fn from_names(names: &[String]) -> VecDeque<Demo> {
    names.iter().filter_map(|n| Demo::parse(n)).collect()
}

/// The iteration cap the script's solver has (the real coarse viscous cap is 80 000; a smaller one keeps the stalled point's time
/// believable on a screenshot).
const CAP: usize = 30_000;
/// Seconds per iteration and per point of set-up the script's clock runs at.
const PER_ITERATION: f64 = 0.008;
const SETUP: f64 = 3.0;

/// A smooth zero-lift drag rise through the transonic range.
fn cd(mach: f64) -> f64 {
    0.40 + 0.30 * (-((mach - 1.15) / 0.45).powi(2)).exp()
}

/// Iterations of a point: more through the transonic range.
fn iterations(mach: f64) -> usize {
    let n = 2400.0 + 3800.0 * (-((mach - 1.0) / 0.3).powi(2)).exp();
    (n / 50.0).round() as usize * 50
}

/// The script's point at `mach`: the Mach number nearest 0.9 hits the iteration cap.
fn outcome(mach: f64, nodes: &[f64]) -> Outcome {
    let stalled = nodes.iter().copied().min_by(|a, b| (a - 0.9).abs().total_cmp(&(b - 0.9).abs()));
    if stalled == Some(mach) && (mach - 0.9).abs() < 0.2 {
        Outcome::Stalled
    } else if mach < 0.3 {
        Outcome::Settled
    } else {
        Outcome::Converged
    }
}

fn point(mach: f64, quality: CfdQuality) -> CfdPoint {
    let total = cd(mach);
    let (friction, base, fins) = (0.11, 0.09 + 0.02 * mach.min(1.0), 0.06);
    CfdPoint { mach, cd: total, friction, pressure: total - friction - base - fins, base, fins, other: 0.0, interference: 0.0, quality, restart: None }
}

fn quality(o: Outcome) -> CfdQuality {
    match o {
        Outcome::Converged => CfdQuality::Converged,
        Outcome::Settled => CfdQuality::Stationary,
        Outcome::Stalled | Outcome::Fallback => CfdQuality::Stalled,
    }
}

/// Snapshots of the drag point at `mach` at `iterations` (0 is the grid with the free stream on it), as a live local solve sends them.
fn snapshots(job: &Job, mach: f64, iterations: &[usize]) -> Vec<Event> {
    iterations.iter().filter_map(|&it| synthetic_field(job, mach, it)).map(|f| Event::Field(cfd::FieldRef(f))).collect()
}

/// The same for the 3D fixture's flow at `alpha_deg`.
fn fixture_snapshots(mach: f64, alpha_deg: f64, iterations: &[usize]) -> Vec<Event> {
    iterations.iter().filter_map(|&it| fixture_field(mach, alpha_deg, it)).map(|f| Event::Field(cfd::FieldRef(f))).collect()
}

/// The angle of attack of the fixture's flow (degrees).
const FIXTURE_ALPHA: f64 = 4.0;

/// The 3D fixture the `flow3d` demos play, read once.
fn fixture3d() -> Option<&'static Arc<solver::Field3>> {
    static FIXTURE: std::sync::OnceLock<Option<Arc<solver::Field3>>> = std::sync::OnceLock::new();
    FIXTURE
        .get_or_init(|| {
            let path = std::env::var("BOWSHOCK_FLOW3_FIXTURE")
                .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../bowshock/tests/data/anf_m2_a4.field3").to_string());
            let decoded = std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| super::flow_view::decode_fixture(&b));
            match decoded {
                Ok(f) => Some(Arc::new(f)),
                Err(e) => {
                    eprintln!("BOWSHOCK_CFD_DEMO=flow3d: {path}: {e}");
                    None
                }
            }
        })
        .as_ref()
}

/// A made-up 3D field after `iteration` iterations at `mach` and `alpha_deg`: the fixture's flow with its velocities scaled to the Mach
/// number, its disturbance (the part of the state and the wall pressures that differ from the free stream) scaled with the angle of
/// attack over the fixture's and with how far the solve has got (settled from iteration 2 000). Nothing here is solved.
fn fixture_field(mach: f64, alpha_deg: f64, iteration: usize) -> Option<Arc<solver::Field3>> {
    let base = fixture3d()?;
    let develop = if iteration >= 2000 { 1.0 } else { 1.0 - (-(iteration as f64) / 700.0).exp() } as f32;
    let strength = develop * (alpha_deg / FIXTURE_ALPHA) as f32;
    let speed = (mach / base.mach) as f32;
    let fs = base.freestream;
    let mut f = (**base).clone();
    f.mach = mach;
    f.alpha_deg = alpha_deg;
    f.iteration = iteration;
    f.freestream = [fs[0], fs[1] * f64::from(speed), fs[2], fs[3] * f64::from(speed), fs[4]];
    for (c, q) in f.prim.iter_mut().enumerate() {
        if f.solid[c] {
            continue;
        }
        let free = [fs[0] as f32, fs[1] as f32, fs[2] as f32, fs[3] as f32, fs[4] as f32];
        for m in 0..5 {
            q[m] = free[m] + strength * (q[m] - free[m]);
        }
        for m in 1..4 {
            q[m] *= speed;
        }
    }
    for w in &mut f.walls {
        w.cp *= strength;
    }
    Some(Arc::new(f))
}

/// A made-up flow field of the body of `job` at `mach` after `iteration` iterations, on the grid the real solver would use: a cone
/// shock (a bow shock for M just above 1, none below), the stagnation region at the nose, the suction at the shoulder, a thin
/// boundary layer and a dead-water wake behind the base. It is shaped like a flow, not computed from one; its shock grows out of the
/// body as the iterations go (settled from about 2 000).
fn synthetic_field(job: &Job, mach: f64, iteration: usize) -> Option<Arc<solver::Field3>> {
    let mut f = solver::Analysis::legacy(&job.plan.body)
        .ok()?
        .viscous(solver::FlightConditions { atmosphere: solver::Atmosphere::Isa { altitude_m: job.altitude.clamp(0.0, 20_000.0) } })
        .resolution(match job.grid {
            bowshock_model::CfdGrid::Coarse => solver::Resolution::Coarse,
            bowshock_model::CfdGrid::Draft => solver::Resolution::Draft,
            bowshock_model::CfdGrid::Medium => solver::Resolution::Medium,
        })
        .initial_field(mach)
        .ok()?;
    let develop = if iteration >= 2000 { 1.0 } else { 1.0 - (-(iteration as f64) / 700.0).exp() };
    if develop > 0.0 {
        paint(&mut f, develop);
    }
    f.iteration = iteration;
    Some(cfd::FieldRef::from_2d(&f).0)
}

/// Fills the flow cells of `f` with the made-up flow, `develop` in 0 to 1 of the way to its settled shape.
fn paint(f: &mut solver::Field, develop: f64) {
    let g = solver::field::GAMMA;
    let m = f.mach;
    // the body: its profile from the nose tip to the base corner
    let surface = f.surface();
    let start = surface.iter().position(|p| p[0] >= -1e-9).unwrap_or(0);
    let end = surface.iter().rposition(|p| p[1] > 1e-9).map_or(start, |e| e + 1);
    let profile: Vec<(f64, f64)> = surface[start..end].iter().map(|p| (f64::from(p[0]), f64::from(p[1]))).collect();
    let (Some(&(length, base_r)), true) = (profile.last(), profile.len() > 1) else { return };
    let radius = |x: f64| -> f64 {
        if !(0.0..=length).contains(&x) {
            return 0.0;
        }
        let i = profile.partition_point(|p| p.0 < x).clamp(1, profile.len() - 1);
        let (a, b) = (profile[i - 1], profile[i]);
        if b.0 > a.0 {
            a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0)
        } else {
            b.1
        }
    };
    let h = 0.01 * length;
    let slope = |x: f64| {
        let (a, b) = ((x - h).max(0.0), (x + h).min(length));
        (radius(b) - radius(a)) / (b - a).max(1e-9)
    };
    let nose_angle = (0..40).map(|k| slope(0.4 * length * f64::from(k) / 40.0)).fold(0.0f64, f64::max).atan();
    let r_max = profile.iter().map(|q| q.1).fold(0.0, f64::max);
    let shoulder = profile.iter().find(|p| p.1 >= 0.99 * r_max).map_or(0.3 * length, |p| p.0);

    // the shock: a cone of the Mach angle plus most of the nose angle, with a rounded tip; its strength fades behind the shoulder
    let supersonic = m > 0.97;
    // a transonic body gets a weak bow shock standing off the nose, as if it flew a little above Mach 1
    let m_shock = m.max(1.12);
    let beta = ((1.0 / m_shock).asin() + 0.9 * nose_angle).min(1.45);
    let (x_a, stand) = (-0.03 * length, 0.02 * length * (1.0 + 6.0 / (m_shock * m_shock)));
    let shock_r = |x: f64| beta.tan() * ((x - x_a).max(0.0) * (x - x_a + 2.0 * stand)).sqrt();
    let ms2 = (m_shock * beta.sin()).powi(2);
    let p_ratio = 1.0 + 2.0 * g / (g + 1.0) * (ms2 - 1.0).max(0.0);
    let rho_ratio = (g + 1.0) * ms2 / ((g - 1.0) * ms2 + 2.0);
    let entropy = rho_ratio / p_ratio.powf(1.0 / g);
    let cp_shock = 2.0 * (p_ratio - 1.0) / (g * m * m);
    let cp_wall = |x: f64| -> f64 {
        let t = slope(x).atan();
        let dip = if x > shoulder { -0.1 * (-(x - shoulder) / (0.05 * length)).exp() } else { 0.0 };
        (2.0 * t.sin().powi(2) + dip) * if x <= length { 1.0 } else { 0.0 }
    };
    let amp = 0.4 + 0.6 * develop;
    let (p_inf, h0) = (1.0 / g, 1.0 / (g - 1.0) + 0.5 * m * m);
    let width = 0.006 * length;

    let (ni, nj) = (f.ni, f.nj);
    for j in 0..nj {
        for i in 0..ni {
            let c = j * ni + i;
            if f.solid[c] {
                continue;
            }
            let (x, r) = f.centre(i, j);
            let (x, r) = (f64::from(x), f64::from(r));
            let rb = radius(x);
            let d = (r - rb).max(0.0);
            let wake =
                if x > length { (-(x - length) / (3.5 * base_r)).exp() * if r < base_r * 1.05 { 1.0 } else { (-(r - base_r) / base_r).exp() } } else { 0.0 };
            let (mut cp, mut inside, mut front) = (0.0, 0.0, 0.0);
            if supersonic {
                let rs = rb + (shock_r(x) - rb) * develop;
                if x > x_a && rs > rb {
                    front = 1.0 / (1.0 + (-(rs - r) / width).exp());
                    inside = ((r - rb) / (rs - rb)).clamp(0.0, 1.0);
                    let fade = if x > shoulder { 1.0 / (1.0 + (x - shoulder) / (0.9 * length)) } else { 1.0 };
                    cp = (cp_wall(x) + (cp_shock * fade - cp_wall(x)) * inside * inside) * front;
                }
            } else {
                cp = cp_wall(x) * (-d / (0.12 * length)).exp() / (1.0 - (m * m).min(0.9)).sqrt();
            }
            cp = cp * amp - 0.12 * wake * develop;
            let p = p_inf + cp * 0.5 * m * m;
            let rho = (p / p_inf).max(0.05).powf(1.0 / g) * (1.0 + (entropy - 1.0) * front);
            let mut speed = (2.0 * (h0 - g / (g - 1.0) * p / rho)).max(0.01).sqrt();
            if (0.0..=length).contains(&x) {
                let delta = 0.0025 + 0.01 * (x / length);
                speed *= (d / delta).tanh().max(0.0);
            }
            speed *= 1.0 - 0.85 * wake * develop;
            let angle = if supersonic { slope(x).atan() * (1.0 - inside) } else { slope(x).atan() * (-d / (0.1 * length)).exp() };
            f.rho[c] = rho as f32;
            f.u[c] = (speed * angle.cos()) as f32;
            f.v[c] = (speed * angle.sin()) as f32;
            f.p[c] = p as f32;
        }
    }
}

/// Reports of a unit settling from a transient: the monitor `target` approached with a decaying wobble, a report every 50
/// iterations up to `until`, the clock starting at `from` (s) and running at the script's rate, reported by `machine`.
fn trace(machine: usize, mach: f64, alpha_deg: Option<f64>, target: f64, from: f64, until: usize) -> Vec<Event> {
    let mut samples: Vec<f64> = Vec::new();
    (1..=until / 50)
        .map(|k| {
            let it = k * 50;
            let m = target * (1.0 + 0.08 * (-(it as f64) / 500.0).exp() * (it as f64 / 90.0).cos());
            samples.push(m);
            let window = &samples[samples.len().saturating_sub(10)..];
            let (lo, hi) = window.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| (l.min(*v), h.max(*v)));
            let spread = (window.len() == 10).then(|| (hi - lo) / (window.iter().sum::<f64>() / 10.0));
            Event::Iteration(Iteration {
                machine,
                at: from + it as f64 * PER_ITERATION,
                mach,
                alpha_deg,
                iteration: it,
                max_iterations: CAP,
                residual_orders: (it as f64 / 450.0).min(3.6),
                monitor: m,
                spread,
                tolerance: Some(0.002),
            })
        })
        .collect()
}

/// The machines of a script and where each is: the first events of every script.
fn fleet(demo: Demo) -> Vec<Event> {
    let info = |name: &str, remote: bool| MachineInfo { name: name.to_string(), remote };
    let ready = |index: usize, device: &str| Event::Machine { index, at: 0.0, state: MachineState::Ready(device.to_string()) };
    let building = |index: usize| Event::Machine {
        index,
        at: 0.0,
        state: MachineState::Connecting("Building the worker: Compiling bowshock-cfd v0.1.0 (31/118)".to_string()),
    };
    match demo {
        Demo::RemoteSetup => vec![Event::Machines(vec![info("omarchy", true)]), building(0)],
        Demo::RemoteMid => vec![Event::Machines(vec![info("omarchy", true)]), ready(0, "NVIDIA GeForce RTX 3080 Laptop GPU on omarchy")],
        Demo::ShareMid | Demo::AngleShareMid => vec![
            Event::Machines(vec![info("This computer", false), info("omarchy", true), info("lab", true)]),
            ready(0, "NVIDIA GeForce RTX 3090"),
            ready(1, "NVIDIA GeForce RTX 3080 Laptop GPU on omarchy"),
            building(2),
        ],
        _ => vec![Event::Machines(vec![info("This computer", false)]), ready(0, "Apple M1 Max")],
    }
}

/// How far a script has got.
struct Shape {
    /// Drag nodes solved.
    drag: usize,
    /// Stability Mach numbers solved (both angles).
    stability: usize,
    /// What follows the solved nodes.
    end: End,
}

pub enum End {
    /// The solve is over, with its table.
    Finished,
    /// The solve is cancelled.
    Cancelled,
    /// The solve is still running: the next node of the part that has not finished is in flight.
    Running,
}

impl Demo {
    fn shape(self, nodes: usize, stability: usize) -> Shape {
        let half = (stability / 2).min(stability.saturating_sub(1));
        match self {
            Demo::Mid | Demo::RemoteMid | Demo::ShareMid => Shape { drag: 4, stability: 0, end: End::Running },
            Demo::Stopped => Shape { drag: 5.min(nodes), stability: 0, end: End::Cancelled },
            Demo::AngleMid | Demo::Flow3dMid => Shape { drag: nodes, stability: half, end: End::Running },
            Demo::AngleStopped => Shape { drag: nodes, stability: half, end: End::Cancelled },
            Demo::AngleShareMid => Shape { drag: nodes, stability: 2.min(stability.saturating_sub(2)), end: End::Running },
            Demo::Done | Demo::Flow3dDone | Demo::RemoteSetup => Shape { drag: nodes, stability, end: End::Finished },
        }
    }

    /// The angle part has 3D fields (the fixture's), live and final.
    fn fields3d(self) -> bool {
        matches!(self, Demo::Flow3dMid | Demo::Flow3dDone)
    }
}

/// The events of a scripted solve of `job`: its drag nodes, then (when the job has stability nodes) its angles.
pub fn events(demo: Demo, job: &Job) -> Vec<Event> {
    let nodes = &job.nodes;
    let mut out = fleet(demo);
    if demo == Demo::RemoteSetup {
        return out;
    }
    let shape = demo.shape(nodes.len(), job.stability.len());
    // Shared by three machines, the first points were taken by the two that were ready.
    let owner = |i: usize| if demo == Demo::ShareMid { [0, 1, 0, 0][i % 4] } else { 0 };
    let mut at = 0.0;
    let mut tally = Tally { points: Vec::new(), notes: job.plan.notes.clone(), gpu: 0, cpu: 0, fallback: None };
    for (i, &mach) in nodes[..shape.drag].iter().enumerate() {
        let o = outcome(mach, nodes);
        let its = if o == Outcome::Stalled { CAP } else { iterations(mach) };
        let p = point(mach, quality(o));
        at += SETUP + its as f64 * PER_ITERATION;
        out.extend(synthetic_field(job, mach, its).map(|field| Event::PointField { field: cfd::FieldRef(field) }));
        out.push(Event::Point(PointDone {
            machine: owner(i),
            at,
            mach,
            alpha_deg: None,
            outcome: o,
            point: Some(p),
            lift: None,
            iterations: its,
            cpu: false,
            fallback: None,
        }));
        tally.points.push(p);
        tally.gpu += 1;
    }
    let angles = angle_events(demo, job, &shape, &mut out, &mut at);
    if shape.drag < nodes.len() {
        // the next drag point is in flight
        match demo {
            Demo::Mid => {
                // it has reached iteration 1 450 and has shown its flow at 500 and 1 000
                let mach = nodes[shape.drag];
                out.extend(trace(0, mach, None, cd(mach), at + SETUP, 1450));
                out.extend(snapshots(job, mach, &[0, 500, 1000]));
            }
            Demo::RemoteMid => {
                // a remote machine sends no snapshots
                let mach = nodes[shape.drag];
                out.extend(trace(0, mach, None, cd(mach), at + SETUP, 1450));
            }
            Demo::ShareMid => {
                // the next two points are in flight, one on each machine that is ready
                let (a, b) = (nodes[shape.drag], nodes[shape.drag + 1]);
                out.extend(trace(0, a, None, cd(a), at + SETUP, 1450));
                out.extend(snapshots(job, a, &[0, 500, 1000]));
                out.extend(trace(1, b, None, cd(b), at + SETUP, 800));
            }
            _ => out.extend(snapshots(job, nodes[shape.drag], &[0, 500])),
        }
    }
    match shape.end {
        End::Running => {}
        End::Cancelled => out.push(Event::Finished(Err(cfd::CANCELLED.to_string()))),
        End::Finished => {
            let mut table = cfd::table_from(job, tally, nodes.len(), at);
            table.lift = angles.map(|points| CfdLiftTable {
                key: bowshock_app_core::cfd_plan::lift_key(job.plan.geometry, &job.stability),
                solved_at: cfd::now(),
                solve_seconds: at,
                bands: crate::analyze::cfd::solves_3d(),
                backend: "GPU (Luma)".to_string(),
                points,
                notes: Vec::new(),
            });
            out.push(Event::Finished(Ok(table)));
        }
    }
    out
}

/// The stability part of the script (`shape.stability` Mach numbers solved, then the one or two in flight): appends its events to `out`
/// and returns the points of the solved ones, `None` when the job has no stability nodes.
fn angle_events(demo: Demo, job: &Job, shape: &Shape, out: &mut Vec<Event>, at: &mut f64) -> Option<Vec<CfdLiftPoint>> {
    let nodes = &job.stability;
    if nodes.is_empty() || shape.drag < job.nodes.len() {
        return None;
    }
    let owner = |i: usize| if demo == Demo::AngleShareMid { i % 2 } else { 0 };
    let mut points: Vec<CfdLiftPoint> = Vec::new();
    // CN grows with the angle (slightly sub-linearly) and with Mach up to the transonic range; CP sits about 60 % of the length aft.
    let lift = |mach: f64, a: f64| {
        let cn = a.to_radians() * (2.4 + 0.5 * mach.min(1.2)) * (1.0 - 0.01 * a);
        let x_cp = 0.85 + 0.04 * mach.min(1.5);
        // the moment about the nose tip on a made-up 76 mm reference diameter, as the solver gives it
        CfdLiftPoint { mach, alpha_deg: a, cn, x_cp, cd: None, cm: Some(-cn * x_cp / 0.076), quality: CfdQuality::Converged }
    };
    for (i, &mach) in nodes[..shape.stability].iter().enumerate() {
        let mut hand = Vec::new();
        for &a in bowshock_app_core::cfd_plan::LIFT_ALPHAS.iter() {
            let its = 1800;
            out.extend(trace(owner(i), mach, Some(a), lift(mach, a).cn, *at + SETUP, its));
            *at += SETUP + its as f64 * PER_ITERATION;
            let p = lift(mach, a);
            if demo.fields3d() {
                out.extend(fixture_field(mach, a, its).map(|field| Event::PointField { field: cfd::FieldRef(field) }));
            }
            hand.push(PointDone {
                machine: owner(i),
                at: 0.0,
                mach,
                alpha_deg: Some(a),
                outcome: Outcome::Converged,
                point: None,
                lift: Some(p),
                iterations: its,
                cpu: false,
                fallback: None,
            });
            points.push(p);
        }
        for mut d in hand {
            d.at = *at;
            out.push(Event::Point(d));
        }
    }
    if shape.stability < nodes.len() {
        let [a2] = bowshock_app_core::cfd_plan::LIFT_ALPHAS;
        if demo == Demo::AngleShareMid {
            // the next two Mach numbers, one on each machine that is ready: the first is at iteration 600, the other at iteration 900
            let (a, b) = (nodes[shape.stability], nodes[shape.stability + 1]);
            out.extend(trace(0, a, Some(a2), lift(a, a2).cn, *at + SETUP, 600));
            out.extend(trace(1, b, Some(a2), lift(b, a2).cn, *at + SETUP, 900));
        } else {
            // the next Mach number is at iteration 600, and shows its flow at 500 and 1 000
            let mach = nodes[shape.stability];
            out.extend(trace(0, mach, Some(a2), lift(mach, a2).cn, *at + SETUP, 600));
            if demo.fields3d() {
                out.extend(fixture_snapshots(mach, a2, &[0, 500, 1000]));
            }
        }
    }
    Some(points)
}

/// A tracker fed the events of a script: the machines, iterations and points (not the end).
#[cfg(any(test, feature = "test-support"))]
pub fn tracked(units: Vec<super::solve::Unit>, events: &[Event]) -> super::solve::Tracker {
    let mut t = super::solve::Tracker::new(units);
    for e in events {
        match e {
            Event::Machines(m) => t.set_machines(m),
            Event::Machine { index, at, state } => t.on_machine(*index, *at, state.clone()),
            Event::Iteration(i) => t.on_iteration(i),
            Event::Point(p) => t.on_done(p),
            _ => {}
        }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyze::solve::{Slot, Tracker};

    #[test]
    fn the_names_parse_in_order_and_unknown_names_are_skipped() {
        let parsed: VecDeque<Demo> = "done, angle-mid,nonsense,stopped".split(',').filter_map(Demo::parse).collect();
        assert_eq!(parsed, VecDeque::from([Demo::Done, Demo::AngleMid, Demo::Stopped]));
    }

    #[test]
    fn the_script_is_the_stream_the_tracker_expects() {
        let nodes = [0.1, 0.5, 0.8, 0.9, 1.0, 1.1, 1.3, 1.7, 2.3, 3.0];
        let job = Job {
            plan: crate::analyze::cfd::test_plan(),
            altitude: 0.0,
            nodes: nodes.to_vec(),
            stage: 1,
            grid: bowshock_model::CfdGrid::Coarse,
            compute: Default::default(),
            cpu_only: false,
            stability: Vec::new(),
            power_on: Vec::new(),
        };
        let t = tracked(Tracker::drag_units(&nodes), &events(Demo::Mid, &job));
        assert_eq!(t.done_count(), 4);
        assert_eq!(t.lives().next().unwrap().1.iteration, 1450);
        assert!(matches!(t.slot(3), Slot::Done(d) if d.outcome == Outcome::Stalled), "Mach 0.9 hit the cap");
        assert!(t.eta().is_some(), "four points are solved: the estimate is up");
    }
}
