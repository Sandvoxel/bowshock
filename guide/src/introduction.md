# Introduction

![Bowshock's Build screen with the L2 dual-deploy example in cutaway](images/hero.png)

Bowshock is a desktop app for designing a rocket, flying it, and checking that it will be stable and come down where you expect.
It is for model, high-power and sounding-rocket builders: you assemble the rocket from a parts bin in a live 3D view, fly it in a
six-degree-of-freedom simulation, and sweep its aerodynamics, stability, fin flutter and landing scatter.

> **Pre-alpha.** Bowshock is early software. Its predictions have not been validated for flight safety. Check the stability margin
> and the apogee with another tool or by hand before you fly. The **PRE-ALPHA** chip in the top bar says the same.

## The three screens

The switch in the middle of the top bar moves between them.

| Screen | What you do there |
| --- | --- |
| **Build** | Assemble the rocket: parts, fins, motors, recovery, avionics. The CG, CP and stability margin are always on screen. |
| **Simulate** | Fly it: launch site, rail, wind, motors. Plots, a map of where everything lands, a 3D replay, and a table per flight phase. |
| **Analyze** | Study it without flying: stability and drag against Mach and angle of attack, a drag breakdown, fin flutter, and a Monte Carlo dispersion study. |

A rocket is one file, a `.bowshock` document. It holds the parts, materials, motor configurations, recovery plan, stored flights and
plot layouts. Every edit can be undone.

## How far to trust it

Bowshock's aerodynamics are engineering methods from the published literature (Barrowman, NACA and the Aeroprediction code),
checked against wind-tunnel and flight measurements. Against that data it is about as accurate as RASAero II on most
configurations, and its stability errors in the cases checked are on the safe side. Apogee predictions are typically within about
5–10 %, and farther off for supersonic flights. The [Accuracy](accuracy.md) chapter has the numbers and what they mean for you.

## Where to go next

| If you want to | Read |
| --- | --- |
| install Bowshock and open an example | [Getting started](getting-started.md) |
| build or change a rocket | [Building a rocket](building.md) |
| choose motors and set up configurations | [Motors and configurations](motors.md) |
| set up parachutes, charges and shear pins | [Recovery](recovery.md) |
| reuse an avionics bay or a fin can | [Assemblies and the library](assemblies.md) |
| fly it | [Simulating flights](simulating.md) |
| study stability, drag, flutter and dispersion | [Analysis](analyzing.md) |
| open, save, import and export | [Files, import and export](files.md) |
| change units, theme, or check for updates | [Preferences](preferences.md) |
| know how far to trust a number | [Accuracy](accuracy.md) |
| find a key | [Keyboard shortcuts](shortcuts.md) |
| fix a problem | [FAQ](faq.md) |
