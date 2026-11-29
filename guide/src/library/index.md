# The bowshock-core library

`bowshock-core` is the CFD drag library underneath the Bowshock app. The app's **CFD table** method (experimental, behind the
`cfd` cargo feature) calls it; you can also call it from your own Rust code, which is what this part of the guide is for. If you
want to design and fly rockets, read the [user guide](../getting-started.md) instead.

`bowshock-core` computes the zero-lift drag of an axisymmetric rocket body as a function of Mach number,
from Mach 0.1 to 3. You describe the body in metres, optionally add fins, flight conditions and a
motor, and get one drag coefficient per Mach number, split into

- **forebody pressure drag**: nose and aft sections, from an axisymmetric Euler or RANS solution,
- **skin friction**: from the RANS solution (viscous analyses only),
- **base drag**: from the solver's base wake (viscous analyses), or from an empirical correlation,
- **fin drag**: friction plus leading/trailing-edge and wave pressure drag, from an empirical model.

The flow solver is a finite-volume code on structured grids. It runs on the GPU through
[Luma](https://github.com/flipnoteman/Luma) (wgpu, Vulkan) and falls back to the CPU when no GPU is
available. All of it is reached through a small Rust API: [`BodySpec`](body.md) describes the body,
[`Analysis`](sweeps.md) is a builder that you configure and run, and [`Polar`](results.md) is the
result. The library has no command-line tool and no file format of its own (documents, motors and flights are the
app's business: see [`bowshock-model`](https://github.com/Sandvoxel/bowshock/tree/main/crates/bowshock-model)); this part of the guide is written for Rust
programmers who call the crate from their own code. The
[API reference](../api/bowshock_core/index.html) lists every item.

## Limits

Read these before trusting a number:

- **Axisymmetric bodies only.** The body is a nose followed by tubes and conical transitions,
  ending in a flat base.
- **Zero lift, or the 3D Euler solver.** `run(&[0.5, 0.9])` is the zero-lift drag. A `Condition::new(mach, alpha_deg)` at an angle of attack
  (Mach 0.3 to 3, up to 15 degrees) is the 3D Euler solver: the normal force, the centre of pressure and the axial pressure force in
  `PolarPoint::forces`, but no drag (the total, the base and the friction are not given), see [Results](results.md).
- **Fully turbulent, smooth walls.** Viscous analyses solve the Reynolds-averaged Navier-Stokes
  equations with the k-omega SST model; there is no transition model and no wall roughness.
- **Mach 0.1 to 3.** Other values are an `InvalidInput` error.
- **Fins are an empirical model.** Fin drag follows Niskanen (2009, M.Sc. thesis).
  Fin-body interference drag is neglected, and the fins do not enter the flow
  solution. On the Arcas wind-tunnel model the fin drag increment is under-predicted by 16-65 %
  (Mach 0.6-3.0); the fins-on total is 16-25 % low at Mach 0.9-1.8 (see
  [Validation](validation.md#arcas-sounding-rocket-d1)).
- **The motor jet is a cold-air model, and motor-on base pressure is not validated.** The jet is
  air with gamma = 1.4 leaving the nozzle exit at a uniform supersonic state; there is no real-gas
  exhaust and no nozzle lip angle. Against strongly under-expanded jets (NASA TP-2005) the base
  pressure is 0.2-1.0 p_inf too low and does not rise with the jet (see
  [Validation](validation.md#motor-on-base-pressure-nasa-tp-2005-d2)). Treat power-on base drag
  as qualitative.
- **Inviscid base drag is a correlation.** The Euler equations give no physical base pressure,
  so Euler analyses add a Mach-only free-flight correlation.

The 3D Euler solver (angle of attack, resolved fins) exists in `bowshock-cfd` and is reachable through `Condition::new(mach, alpha_deg)`; the app uses it for its CFD table.

## Where to go

| If you want to | Read |
| --- | --- |
| add the crate and run a first analysis | [Getting started](getting-started.md) |
| describe your rocket | [The body](body.md), [Fins](fins.md) |
| set altitude or wind-tunnel conditions | [Flight conditions](flight.md) |
| choose resolution, backend, Euler or RANS | [Mach sweeps](sweeps.md) |
| compute drag with the motor running | [Motor-on base flow](motor.md) |
| interpret a `Polar` | [Results](results.md) |
| see how far to trust the numbers | [Validation](validation.md) |
| know how long a sweep takes | [Performance](performance.md) |
