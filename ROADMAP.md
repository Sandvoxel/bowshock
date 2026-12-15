# Bowshock roadmap

Bowshock is a desktop app for building, flying and analysing rockets; the libraries under `crates/` are its engine. This file lists
current work and what is still open. Nothing here has a date.

## Where it stands

The app has three screens (Build, Simulate, Analyze), the document format, OpenRocket `.ork` import, exports and printing, a motor
catalogue, assemblies and recovery joints and tethers. The guide in `guide/` describes it. The CFD solver Bowshock began as now lives in
its own repository, `Sandvoxel/bowshock-cfd`; the app has no CFD.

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

## Known gaps

- Installers are not signed yet (macOS asks for right-click > Open the first time; Windows shows SmartScreen). Linux ships as a
  `.deb` only; an AppImage is blocked on the packaging tool.

## Open questions: aerodynamics

Two supersonic and launch-hardware drag choices the owner wants flight or tunnel data for before changing anything. Neither is changed
now.

- **High-Mach roughness factor.** Bowshock's roughness-limited skin friction is multiplied by `1/(1+0.18 M²)`, so the roughness effect
  fades with Mach (rough over smooth 1.50 at Mach 1.2, 1.07 at Mach 4). Whether the effect really fades, or stays near +40 % over smooth
  at every Mach as a cutoff-Reynolds-number treatment of roughness would give, is not settled by the published data. The only flight
  checks known are Rogers' published AeroPac 104K two-stage (Mach 3+, GPS apogee within +8.72 %) and Full Metal Jacket Flight 3
  (+2.21 %). Wanted: own high-Mach flight data with a known surface finish.
  Decision it settles: whether to keep the fading factor, hold the rough/smooth ratio constant above some Mach, or tie it to the
  surface finish and heating.
  *Checked 2026-12-08* (`docs/aero-changelog.md` step 8): holding the ratio constant above Mach 1.1, or dropping the fading, worsens the scorecard flights (training mean |e| 4.9 -> 7.4 / 8.4 %; two high-Mach flights swing from +10-13 % to -5 .. -20 %); left as is.
- **Launch lug and rail guide drag magnitude.** Bowshock's lug is a Darcy-Weisbach bore plus `0.7 (stagnation + base)` on the ring, and its
  rail button a Gowen-Perkins cylinder at boundary-layer Mach. Both are crude: neither models a lug immersed in the boundary layer or its
  wake interference. Wanted: flight or tunnel drag of rockets with and without
  rail buttons or lugs at the same Mach. Decision it settles: which magnitude to use for lug and rail-button drag (and whether lug
  length and bore should enter it).
  *Checked 2026-12-08* (`docs/aero-changelog.md` steps 5 and 8): the rail-button drag was multiplying the Gowen-Perkins curve by the stagnation factor a second time (fixed); scaling the whole lug-and-button term of the scorecard flights by 0.5-2 moves holdout apogee error from 9.5 to 7.5 % without a
  published method behind a larger value, 4x is worse: magnitude left as is.
  *Rail buttons and guides decided 2026-12-10* (`docs/aero-changelog.md` entry 28, `docs/research/rail-guides.md`): cylinders standing on a wall under a turbulent boundary layer were measured on a balance at Mach 0.2-2.8 (Gaudet & Winter, RAE TM Aero 1538): 0.8-1.1 on the frontal area when as tall as the layer, 1.2-1.5 in the free stream, the rail button is now that correlation. **Still open: the launch lug** (the one measurement found, a teaching-tunnel report, reads 3 frontal discs against Bowshock's 0.7 and is too coarse to act on) and the button through Mach 1.

