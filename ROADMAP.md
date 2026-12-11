# Bowshock roadmap

Bowshock began as a CFD drag library and is now a desktop app for building, flying and analysing rockets; the libraries under
`crates/` are its engine. This file lists current work and what is still open. Nothing here has a date.

## Where it stands

The app has three screens (Build, Simulate, Analyze), the document format, OpenRocket `.ork` import, exports and printing, a motor
catalogue, assemblies and recovery joints and tethers. The guide in `guide/` describes it. CFD is built behind the `cfd` cargo feature
and an Experimental setting ([the guide's CFD chapter](guide/src/cfd.md)).

## Current work

- **Recovery, phase 2: flying the separated bodies.** The document now says where the rocket splits, what is tied together and which
  bodies fall together after each deploy event, but the flight simulation still flies the intact rocket under the deployed canopies'
  drag area (the airframe's own drag fades out as the canopies fill). Next: fly each body of the descent with its own tumble drag,
  including the drogueless descent. The physics background is in
  [docs/research/descent-and-drift.md](docs/research/descent-and-drift.md).
- **Descent and drift recommendations** from [docs/research/descent-and-drift.md](docs/research/descent-and-drift.md), section 5, in
  the order it ranks them: P1 descent inputs in the dispersion study (canopy Cd, deployment, failure cases); P2 airframe drag under
  drogue and a separated-descent mode; P3 a proper wind profile (10 m reference, surface-layer law, forecast model choice, sounding
  import); P4 height-correlated wind uncertainty; P5 a canopy library and Cd handling; P6 a flight-log overlay and a validation
  record; P7 opening loads. The report also lists ideas it does not recommend and UX ideas.
- **CFD maturation.** The CFD table path is experimental. Maturing it is waiting on the GPU library
  [Luma](https://github.com/flipnoteman/Luma), which the solver is built on and which is pinned to a git revision.
- **Comparison with OpenRocket.** Measured differences are in [docs/openrocket-comparison.md](docs/openrocket-comparison.md); drag
  differs more than stability.

## Known gaps

- Installers are not signed yet (macOS asks for right-click > Open the first time; Windows shows SmartScreen). Linux ships as a
  `.deb` only; an AppImage is blocked on the packaging tool.
- The CFD solver's fin drag is empirical and under-predicted against wind-tunnel data, and the motor-on base pressure is not
  validated (see the [library validation chapter](guide/src/library/validation.md)).

## Open questions: aerodynamics

Two supersonic and launch-hardware drag choices the owner wants flight or tunnel data for before changing anything. Neither is changed
now.

- **High-Mach roughness factor.** Bowshock's roughness-limited skin friction is multiplied by `1/(1+0.18 M²)`, so the roughness effect
  fades with Mach (rough over smooth 1.50 at Mach 1.2, 1.07 at Mach 4). Body friction is then 5-8 % below RASAero II's at Mach 1.2-2,
  10 % below at Mach 3 and 20-28 % below at Mach 4-5. RASAero II (cutoff-Reynolds model: the cutoff Reynolds number rises with Mach and is
  constant above Mach 3) keeps about +40 % over smooth at every Mach, and its manual recommends rough camouflage and fully turbulent flow
  above Mach 3 to allow for aerodynamic-heating damage. The only flight checks known are Rogers' published AeroPac 104K two-stage (Mach 3+,
  GPS apogee within +8.72 %) and Full Metal Jacket Flight 3 (+2.21 %). Wanted: own high-Mach flight data with a known surface finish.
  Decision it settles: whether to keep the fading factor, hold the rough/smooth ratio constant above some Mach, or tie it to the
  surface finish and heating.
  *Checked 2026-12-08* (`docs/aero-changelog.md` step 8): holding the ratio constant above Mach 1.1, or dropping the fading, worsens the scorecard flights (training mean |e| 4.9 -> 7.4 / 8.4 %; two high-Mach flights swing from +10-13 % to -5 .. -20 %); left as is.
- **Launch lug and rail guide drag magnitude.** Bowshock's lug is a Darcy-Weisbach bore plus `0.7 (stagnation + base)` on the ring, and its
  rail button a Gowen-Perkins cylinder at boundary-layer Mach. RASAero II charges `5.75 A/Sref` for a lug (about 0.45 Cd on the 25 mm
  example rocket's single 7 mm lug, against Bowshock's 0.033-0.04) and `4.5 ... d h / Sref` for a rail guide (0.197 against Bowshock's
  0.051 at Mach 0.3): RASAero II's is roughly ten times ours. Both are crude: neither models a lug immersed in the boundary layer or its
  wake interference, and RASAero II's lug does not depend on lug length or bore. Wanted: flight or tunnel drag of rockets with and without
  rail buttons or lugs at the same Mach. Decision it settles: which magnitude to use for lug and rail-button drag (and whether lug
  length and bore should enter it).
  *Checked 2026-12-08* (`docs/aero-changelog.md` steps 5 and 8): the rail-button drag was multiplying the Gowen-Perkins curve by the stagnation factor a second time (fixed); scaling the whole lug-and-button term of the scorecard flights by 0.5-2 moves holdout apogee error from 9.5 to 7.5 % without a
  published method behind a larger value, 4x is worse: magnitude left as is.
  *Rail buttons and guides decided 2026-12-10* (`docs/aero-changelog.md` entry 28, `docs/research/rail-guides.md`): cylinders standing on a wall under a turbulent boundary layer were measured on a balance at Mach 0.2-2.8 (Gaudet & Winter, RAE TM Aero 1538): 0.8-1.1 on the frontal area when as tall as the layer, 1.2-1.5 in the free stream, a third to a half of RASAero II's charge; the rail button is now that correlation. **Still open: the launch lug** (the one measurement found, a teaching-tunnel report, reads 3 frontal discs against Bowshock's 0.7 and RASAero II's 5.7 and is too coarse to act on) and the button through Mach 1.

---

# Library-era plan (historical)

Everything below is the plan written when `bowshock-core` was to be a command-line and Rust tool. Milestones M0 to M4 were done on
the `usable-release` branch and produced the `bowshock-core` library the app's CFD table uses. M5 (CLI) is superseded by the app
and M7 (docs and release) was moved, as marked in each. It is kept for the record of what was decided and measured.

### Where it stood

The solver is validated and the numerics are sound, but the only way to use it is to run one of eight
validation binaries on a hard-coded body. There is no public "body in, coefficients out" entry point, the
geometry types live next to experiment tables in `bowshock-cases`, and the output is inviscid pressure drag
only.

### Target

**User:** someone designing a model or sounding rocket who wants a drag curve for a flight simulator and does
not want to learn CFD.

**"Useful" means this works:**

```sh
bowshock polar rocket.toml --mach 0.3:2.5:0.1 -o cd.csv
```

- Input: a dimensional description of an axisymmetric body (nose, tubes, transitions, boattail) and flight
  conditions.
- Output: total zero-lift `CD` vs Mach with a breakdown (forebody pressure, skin friction, base), plus a
  per-point convergence flag and uncertainty estimate.
- No panics, no NaN in the output, no solver knobs required.
- The same thing is available as a Rust API.

### Decisions this plan assumed

Each has a default so work can start; changing one changes the milestones named.

| # | Decision | Default assumed here | If changed |
|---|---|---|---|
| 1 | Angle of attack / normal force / centre of pressure | Out of scope. The solver is axisymmetric; these need 3D flow or an empirical method. | Everything after M1 changes; decide before M2. |
| 2 | Fins | Out of scope for CFD. Body-alone drag only; say so in the output. | Needs 3D or an empirical fin-drag add-on (new milestone). |
| 3 | Viscous model | Correlation first (M4a), integral boundary layer second (M4b). RANS deferred. | RANS replaces M4b and needs a new grid topology. |
| 4 | GPU | Optional backend behind a feature; CPU is the default and the only thing CI runs. | If GPU is mandatory, M6 moves before M5. |

Decisions taken for the M0-M4 implementation: (1) angle of attack deferred, results carry `alpha = 0`; (3) RANS (k-omega SST) directly, no correlation / integral stage; (4) the GPU is the default backend (`gpu` cargo feature on by default) with an automatic CPU fallback.

### Milestones

```mermaid
graph LR
  M0[M0 Hygiene] --> M1[M1 Public API]
  M1 --> M2[M2 Real geometry]
  M1 --> M3[M3 Robustness]
  M2 --> M4[M4 Viscous drag]
  M3 --> M4
  M4 --> M5[M5 CLI and outputs]
  M1 --> M6[M6 GPU backend and performance]
  M5 --> M7[M7 Docs and release]
  M6 --> M7
```

M0 to M5 is the first useful release. M6 makes it fast; M7 makes it findable.

#### M0 — Hygiene

Goal: a stranger can clone, build and test, and regressions are caught automatically.

Status: done on branch `usable-release`. Deviations: the `Params` check is done differently (one `params!` macro generates the Rust and WGSL structs); the CI workflow has never been observed running (nothing was pushed).

- [x] Pin Luma to a revision instead of `branch = "main"` (`Cargo.toml`; the lockfile currently has `f29290fb`).
- [x] Add CI: `cargo fmt --check`, `cargo clippy`, and `cargo test --release` for `bowshock-core`,
      `bowshock-reference`, `bowshock-cases` (47 tests, about 30 s locally). Exclude `bowshock-gpu-cases`,
      which needs a Vulkan device.
- [x] Add `rustfmt.toml` with the line width the code actually uses, then format once.
- [x] Remove the `WARMRAMP` environment variable read from `crates/bowshock-cases/src/transonic.rs` (make it a
      parameter or delete it).
- [x] Fix stale text: `cd cfd` and "28 unit tests" in `crates/bowshock-core/README.md`; `bowshock-cfd` in the
      banner strings of every binary in `crates/bowshock-validate/src/bin/` (then `bowshock-cli`).
- [x] Add a test that the Rust `Params` struct and the WGSL `Params` block in `shaders::common` have the
      same size and field order. — done differently: both are generated from one `params!` macro in `bowshock-gpu/src/lib.rs`, so there was nothing to compare (the macro and the WGSL are gone with the array-op solver).

Exit: CI is green on a machine without a GPU — not observed: the workflow is in `.github/workflows/ci.yml` but nothing was pushed, so it has never run.

#### M1 — Public API

Goal: one crate a user depends on, with a small typed surface. This is the milestone everything else hangs on.

Status: done on branch `usable-release`. Deviations: the supersonic `cone` and `ogive` validation cases keep their own runners; no separate `Convergence` struct; the API is `Analysis::new(&BodySpec)` / `Analysis::from_internal(BaseBody)`.

- [x] New facade crate `bowshock-core` re-exporting only the user surface.
- [x] Move `Nose`, `Body`, `BaseBody` and the grid generators out of `bowshock-cases` into a geometry module
      with no dependency on experiment data.
- [x] One runner for every Mach number. Today `ConeCase`, `OgiveCase`, `TransonicCase` and `SubsonicCase`
      each carry their own grid, scheme, limiter and stop rule. Replace with a single analysis that picks
      scheme, low-Mach correction, limiter and domain from the Mach number, using the settings the
      validation cases already established.
- [x] Typed results: `StopReason` enum instead of `&'static str` compared by text; a `Convergence` struct
      (iterations, orders dropped, `CD` range over the last window); a crate error type instead of
      `LumaError::InvalidShape` and `panic!`. — the `Convergence` struct is not a separate struct: iterations, `drop_orders`, `cd_range` and `stop_reason` are fields of `PointResult`.
- [x] Make `Solver` fields private where a setter maintains an invariant (`block` / `n_active`, `scheme` /
      multigrid hierarchy).
- [ ] Rebuild the validation cases on top of the new runner so they exercise the same code users run. — not done: the supersonic `cone` and `ogive` validation cases keep their own runners (typed `StopReason` only); the transonic and subsonic families run on `bowshock_core::run` / `bowshock_core::gpu`, numbers unchanged to 1e-9.

Sketch (names open):

```rust
let body = Body::builder()
    .nose(Nose::TangentOgive { fineness: 3.0 })
    .cylinder(6.0)
    .build()?;
let polar = Analysis::new(&body).resolution(Resolution::Medium).run(&[0.5, 0.9, 1.2, 2.0])?;
for p in &polar.points {
    println!("{} {} {:?}", p.mach, p.cd_forebody, p.convergence.stop);
}
```

The API as built is `Analysis::new(&BodySpec)?` / `Analysis::from_internal(BaseBody)`, not a `Body::builder()`; the sketch above is kept as written.

Exit: the `transonic` and `subsonic` validation tables are reproduced through the public API alone, with
unchanged numbers.

#### M2 — Real geometry

Goal: describe an actual rocket, not a unit-diameter nose on a fixed cylinder.

Status: done on branch `usable-release`. Deviations: the blunted tip (a tangent sphere on the sharp family) is implemented but no blunted body has been solved or checked against a sphere-cone reference; Haack and power-series noses (infinite tip slope) are accepted unblunted and run.

- [x] Dimensional input (lengths in metres, reference diameter explicit); non-dimensionalise internally.
- [x] Piecewise body profile: nose, any number of tubes, conical transitions (expanding and contracting),
      boattail, flat base. `BaseBody` already has a boattail and sting; generalise it rather than add a
      second type.
- [x] Geometry validation with clear errors: non-monotone `x`, zero-length segments, slope discontinuities
      steeper than the grid can take.
- [x] Blunt and rounded tips. The H-grid has vertical grid lines, so an infinite tip slope is not
      representable as is. Either implement a tip treatment or reject such bodies with an error that says
      why. Decide by measuring how badly a Haack or power-series tip behaves today. — done as a nose option: `NoseShape::Blunted { base, tip_radius }` replaces the tip of the sharp family with a tangent sphere (`bowshock-reference::blunt_nose`; the nose length stays the length as built) and the solver's wall is that profile; the model draws the same outline. No solve of a blunted body has been run yet: the grid's behaviour at the round tip is unmeasured and the tip is not checked against a sphere-cone reference solution. Haack and power-series noses (infinite tip slope) are still accepted unblunted and run (body C in the robustness matrix is a Von Karman nose).
- [x] Grid sizing from the body: cells per diameter by resolution level, domain extent in body lengths, as
      `TransonicCase::with_body` and `SubsonicCase::with_body` already do.
- [x] Grid quality check before solving (minimum cell area, maximum stretching ratio).

Exit: three bodies with a transition and a boattail run from Mach 0.3 to 2.5 without manual grid parameters.

#### M3 — Robustness and trust

Goal: every point either converges or says why not, and carries an error estimate.

Status: done on branch `usable-release`. Deviations: warm starts are not the default; cold starts are, with warm starts opt-in and a cold re-run on failure, because measurements reversed the plan.

- [x] Sweep test: a matrix of bodies and Mach numbers must finish with finite output. Run the small version
      in CI and the full one before a release. — the small matrix runs in `cargo test -p bowshock-core` (CI line); the full one is `#[ignore]`.
- [x] Per-point quality flag derived from `Convergence` (converged / `CD` stationary / stalled / failed).
      The README already documents residual stall at 3 to 4 orders in subsonic and transonic runs; make
      that visible in the result instead of in prose.
- [x] Grid-convergence estimate: run two resolution levels and report the difference as an uncertainty.
- [x] Known weak spots get an explicit treatment or an explicit warning: sharp shoulders below Mach 1.05
      (not grid-converged per the README) and unsteady inviscid wakes behind a blunt base.
- [ ] Warm-started Mach sweeps as the default path (the machinery exists in `transonic::run_on` and
      `subsonic::run_on`), with a cold restart as the fallback when a warm start fails. — not done: reversed on evidence: cold starts are the default; warm starts are opt-in (`.warm_start(true)`) with a cold re-run when a warm point ends Failed or Stalled. Measured: 2-5x more iterations than cold starts at every Mach spacing tried (0.05 to 0.3), and the GPU implicit scheme diverges on a warm start to Mach 0.8 (also on `main` before this work).

Exit: the sweep test passes, and no code path reachable from the public API panics on user input.

#### M4 — Viscous drag

Goal: total drag, since pressure drag alone is a small part of subsonic `CD`.

Status: done on branch `usable-release`. Deviations: the viscous model is RANS (k-omega SST) built directly, with no correlation (M4a) or integral boundary-layer (M4b) stage, by user decision; the exit criterion ("two published total-CD configurations") was replaced by the flat-plate gates G1 and G2, the body friction gate G3 and the Fox Euler-vs-RANS table.

- [ ] **M4a, correlation.** Flat-plate skin friction with a compressibility correction over the wetted
      area, from Reynolds number. Needs flight conditions as input (altitude or density, viscosity, speed
      of sound). Keep the existing base-drag correlation in `bowshock_reference::base_drag` and extend it
      for a boattailed base. — not done: replaced by RANS (k-omega SST): `Analysis::viscous`.
- [ ] **M4b, integral boundary layer.** March a laminar and turbulent integral method along the wall using
      the Euler edge velocity, so pressure gradients affect friction. One-way coupling first; displacement
      feedback only if validation shows it is needed. — not done: replaced by RANS (k-omega SST): `Analysis::viscous`.
- [x] Report the breakdown: forebody pressure, friction, base, total. Label base and friction as modelled.
- [ ] Validate total `CD` against published total-drag data. The free-flight totals behind the Stoney nose
      series already cited in `transonic.rs` are a starting point. — not done: replaced by the flat-plate gates, the body friction gate and the Fox Euler-vs-RANS pressure table.

Exit: total `CD` vs Mach for at least two published configurations, with the error stated next to each. — replaced by the flat-plate gates G1 and G2, the body friction gate G3 and the Fox Euler-vs-RANS table; no published total-drag configuration was used.

#### M5 — CLI and outputs

Superseded: there is no `bowshock polar` command or TOML input. The `bowshock` binary is the desktop app (its subcommands are `import`, `drive`, `gallery` and `icons`); the drag library is called from Rust and by the app's CFD table. The items below were not built.

Goal: usable without writing Rust.

- [ ] Single `bowshock` binary with subcommands: `polar` (the user path) and `validate <case>` (replaces the
      eight binaries, whose argument parsing and CSV writers are currently duplicated).
- [ ] TOML input file for the body and flight conditions; a real argument parser with `--help`.
- [ ] Output: CSV of Mach, `CD` and its components, quality flag and uncertainty. Confirm the column layout
      against what RocketPy's drag-curve input expects when implementing.
- [ ] Optional wall `Cp` distribution per Mach number, for users who want loads.
- [ ] I/O errors reported, not `unwrap()`ed.

Exit: the command in "Target" works on a fresh checkout following only the README.

#### M6 — GPU backend and performance

Goal: the GPU is a switch, not a second codebase, and the speed claims are measured against a fair baseline.

Status: the GPU solver is now the Luma array-op solver (`bowshock-cfd`'s `gpu` module, formerly the `bowshock-gpu` crate, no custom kernels), including the viscous terms and SST.

- [ ] `Backend::{Cpu, Gpu}` on the public analysis; the GPU solver (`bowshock-cfd`'s `gpu` feature) behind a cargo feature so CPU-only users
      do not compile wgpu.
- [ ] Record a baseline first: wall time for a standard sweep on CPU and GPU. Set targets from that.
- [ ] CPU: remove per-iteration allocation in `implicit.rs` (`assemble` allocates the three block arrays
      for both directions every step; the j-line solves gather into per-column vectors) and in
      `Solver::smooth_residual`. Check rayon granularity on small grids.
- [x] Generate the f32 and double-float WGSL kernels from one source where possible, so a physics change is
      made twice (Rust and WGSL), not three times. — superseded: `bowshock-gpu` is plain Luma array ops, one source (`body.rs`, `implicit.rs`) included once per precision; there is no WGSL left.
- [ ] Re-measure the speed-up after the CPU work and update `crates/bowshock-cfd/README.md`.

Exit: the same sweep runs on either backend through the same API and agrees within the tolerances already
used in `crates/bowshock-gpu-cases/tests`.

#### M7 — Docs and release

Moved: the guide is now app-first, and the library chapters (including the validation tables) live under `guide/src/library/`. Publishing to crates.io, a changelog and a versioning policy were not done. The items below were not done as written.

- [ ] Root README becomes a user guide: install, one worked example, what the numbers mean, limits.
- [ ] Move the two long crate READMEs (54 KB and 79 KB of measurement tables) to `docs/validation/`, one
      file per case, and regenerate the tables from the `validate` subcommand.
- [ ] Rustdoc on every public item; an `examples/` directory using only the public API.
- [ ] Publish the CPU crates to crates.io. The GPU crate cannot be published while Luma is a git
      dependency; ship it from git until that changes.
- [ ] `CHANGELOG.md` and a stated versioning policy.

### Deferred (as of the library plan)

- Angle of attack, normal force and centre of pressure.
- Fins and other non-axisymmetric parts.
- RANS (SST). Revisit only if M4b validation shows the integral method is not enough.
- Real-gas effects and Mach numbers above the validated range.

> **3D status (2026-11-17):** the items above marked out of scope (angle of attack, normal force, centre of pressure, fins) are built in the 3D viscous solver on the `cfd-3d` branch
> (not default, not pushed): see `crates/bowshock-cfd/HANDOFF3D.md`.
