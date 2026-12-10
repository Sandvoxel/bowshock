# Introduction

Bowshock is a desktop app for designing a rocket, flying it and checking whether it will be stable and where it will land. It is
aimed at model, high-power and sounding-rocket builders who want a parts-bin workflow and a physics model they can inspect.

The app has three screens, switched from the top bar (or the **View** menu):

| Screen | What you do there |
| --- | --- |
| **Build** | Drag parts from the parts bin onto a live 3D rocket, edit every dimension with handles or the inspector, line parts up in Station Lanes, set up recovery, motors and configurations. CG, CP and the stability margin are always on screen. |
| **Simulate** | Fly the rocket: launch conditions, wind (constant, layered or a forecast), flights you can compare, results and a ground track. |
| **Analyze** | Sweep the rocket: aerodynamics and stability against Mach and angle of attack, drag breakdown, fin flutter, and a Monte Carlo dispersion study. |

A rocket is one document (`.bowshock`). It holds the parts, materials, motor configurations, recovery plan, stored flights and
plot layouts. Undo and redo cover every edit. An OpenRocket design (`.ork`) can be imported ([Import and export](import-export.md)).

## What is under it

The app is a shell over a set of Rust libraries: the document model, a Barrowman aerodynamics and rigid-body flight
simulation, a motor database, and (experimental, optional) a CFD solver. They are described in [the developer
section](library/index.md) and the repository's [README](https://github.com/Sandvoxel/bowshock#readme).

## How far to trust it

Aerodynamics are the engineering models of Barrowman (1967) and Niskanen (2009), extended with body lift and induced drag; they
are not a wind-tunnel substitute. Against OpenRocket on the same designs the differences are small in stability and larger in drag;
the measured comparison is in
[docs/openrocket-comparison.md](https://github.com/Sandvoxel/bowshock/blob/main/docs/openrocket-comparison.md). The CFD
solver is experimental and off by default ([CFD](cfd.md)). Descent and drift modelling is simpler than ascent; its known gaps are
listed in [docs/research/descent-and-drift.md](https://github.com/Sandvoxel/bowshock/blob/main/docs/research/descent-and-drift.md).
Simulate puts a [90 % range](simulating.md#uncertainty-bands) under its headline numbers and marks flights that leave what the model has measured data for ([accuracy summary](https://github.com/Sandvoxel/bowshock/blob/main/docs/accuracy.md)).

## Where to go

| If you want to | Read |
| --- | --- |
| install and open the app | [Getting started](getting-started.md) |
| build a rocket | [Building a rocket](building.md) |
| reuse a bay, a stage or a fin set | [Assemblies and the library](assemblies.md) |
| set up parachutes and where the rocket splits | [Recovery](recovery.md) |
| fly it | [Simulating flights](simulating.md) |
| sweep stability, drag, flutter, dispersion | [Analysis](analyzing.md) |
| use the CFD solver | [CFD (experimental)](cfd.md) |
| bring in an OpenRocket design, export a model or print templates | [Import and export](import-export.md) |
| change units, theme or how parts are placed | [Preferences](preferences.md) |
| find a key | [Keyboard shortcuts](shortcuts.md) |
| something is wrong | [FAQ and troubleshooting](faq.md) |
