+++
category = "major"
+++

#### The first pre-alpha

This is Bowshock's first public release: a desktop app for model, high-power and sounding-rocket builders to design a rocket, fly it,
and check that it will be stable and come down where expected. It is pre-alpha: expect rough edges, and check the stability margin and
the apogee with another method before you fly.

- **Build** the rocket from a parts bin in a live 3D view: nose cones, tubes, transitions, fins, pods, internal parts, avionics bays and
  materials, with the CG, CP and stability margin always on screen and health checks that flag problems as you go.
- **Motors** from the ThrustCurve.org catalogue (or your own `.eng`/`.rse` files), clusters and stages, and several motor configurations
  per rocket.
- **Recovery**: deployment events, where the rocket splits, ejection charges sized with shear pins and vent holes.
- **Simulate** six-degree-of-freedom flights for your launch site, rail and wind: plots, a map of where every section lands, a 3D replay
  and a per-phase table, with uncertainty ranges.
- **Analyze** stability and drag against Mach number and angle of attack, the drag breakdown, fin flutter and Monte Carlo dispersion, and
  **Optimize** dimensions or the motor for a goal such as a target apogee.
- **Files**: one `.bowshock` document per rocket with its undo history, crash recovery, OpenRocket `.ork` import and export, OBJ/STL
  models, a PDF design report with full-size templates, CSV, and RASAero II `.CDX1` export.
- **Eight example rockets** under File > Examples, from a low-power Lark to a minimum-diameter Mach 2 rocket.

Installers for macOS, Windows and Linux are attached below; they are not signed yet (see the guide's Getting started for the first-launch
steps). The user guide for this version is at https://sandvoxel.github.io/bowshock/v0.1.0/.
