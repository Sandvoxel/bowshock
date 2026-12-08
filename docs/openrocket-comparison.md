# Bowshock vs OpenRocket

How do Bowshock's results compare to OpenRocket's on the same rockets? Measured with OpenRocket 23.09 (the app in
`/Applications/OpenRocket.app`, run headless by `tools/openrocket-harness`), the importer `bowshock_model::ork`, and the
`compare_openrocket` example of `bowshock-sim`. Everything here is reproduced by

```sh
tools/compare-openrocket/run.sh [workdir]     # full tables land in <workdir>/comparison.md (a copy: docs/openrocket-comparison-tables.md)
```

## Method

* **Same rocket.** Each `.ork` is loaded by OpenRocket's own loader (reference) and by Bowshock's importer (`crates/bowshock-model/src/ork.rs`,
  also `bowshock import <file.ork> <out.bowshock>`). The user's designs were copied before use and never modified.
* **Same motors.** The harness exports the thrust curve OpenRocket used for every configuration as RASP `.eng` (with propellant and loaded mass);
  Bowshock flies exactly those curves (bundled curves are not used when an exported one exists).
* **Same conditions.** Static aerodynamics: ISA sea level, alpha 0 and 2 degrees, Mach 0.1-4.0 in steps of 0.05 (the tables list Mach 0.1-3.0). Flights: each stored OpenRocket simulation's
  rail length, rail angle and site altitude, ISA, **no wind** (a wind-free variant is run in OpenRocket, because its turbulence is random), and again
  with the simulation's **mean wind and no gusts** (a third OpenRocket variant, "wind"), for both Bowshock flight models.
  OpenRocket's own 50 ms time step overshoots the end of the rail, so its rail-exit speed is taken from a 2 ms run (the step changes it by 2 %;
  apogee and peak speed do not change).
* **Rockets.** OpenRocket's examples *A simple model rocket* (ogive nose, 1 stage, 3 fins, parachute), *Dual parachute deployment*
  (high power, single stage, fiberglass), *Two-stage rocket*, *Pods--airframes and winglets* (1- and 2-fin sets at several roll angles, a
  free-form 2-fin wing, fins on a pod), *Pods--powered with recovery deployment* (1-, 2- and 4-fin sets on a booster with motor pods) and
  *Tube fin rocket*; the user's *Spaceport Design (FINAL NEEDS REVIEW)* (two stages, 4+4 fins, rail buttons, 3 configurations) and
  *SpaceportSubscale Rev 4* (two stages, 8 configurations); and a variant of the simple rocket with a conical nose, which isolates the
  nose-cone effect described below.
* Differences are Bowshock relative to OpenRocket. "cal" is calibers of the reference diameter.
* **Finish.** OpenRocket's "regular paint" is 60 µm; since the 2026-12 revision of the finishes (`docs/aero-changelog.md`, step 3) Bowshock's "Regular paint" is the published 20 µm row of Hoerner's table, so the importer
  gives Bowshock a smoother surface than OpenRocket's for the same name. The tables below are at Bowshock's own finishes (what a user sees); `BOWSHOCK_ROUGHNESS_UM=60 tools/compare-openrocket/run.sh` flies Bowshock at OpenRocket's 60 µm for a
  like-for-like drag comparison (the item 1 table below quotes that run).
* **Updated 2026-12-08** for the drag revision of `docs/aero-changelog.md` (base drag, power-on base drag, finish, rail buttons, transonic fin wave drag); before it Bowshock's Cd was +10 .. +16 % above OpenRocket's at Mach 0.3.

## Results

Below Mach 0.9 Bowshock still reproduces OpenRocket's Barrowman fin lift and CP (CNα within 0.1 % and CP within 0.001 cal at alpha 0; at alpha 2 degrees CNα is within 1.5 % and CP within 0.1 cal, because
Bowshock's body lift is now Jorgensen's crossflow lift instead of a constant coefficient). Above Mach 1 it **does not, on purpose**: the supersonic aerodynamics were reworked
(finite-span fin lift and CP, exact cone and shock-expansion nose drag, fin drag on the fin's own chord, `docs/aero-references.md`), against the published data of `docs/rasaero-comparison.md`
(Arcas, Basic Finner, Stoney, exact cones) rather than against OpenRocket, whose supersonic fin lift is the single-surface slope of Niskanen eq. 3.49 and whose ogive has no wave drag (items 1-3 below).
Worst case over the tabulated Mach numbers (0.1-3.0), alpha 0 and 2 degrees; the first three columns are by Mach band (≤ 0.9 / 1.0-1.4 / ≥ 1.5); apogee and peak speed over all stored flights of the first flown
configuration, rigid-body model, with and without wind (Bowshock minus OpenRocket):

| rocket | worst CP Δ (cal), Mach ≤ 0.9 / 1.0-1.4 / ≥ 1.5 | worst CNα Δ | worst Cd Δ | apogee Δ (rigid body, all flights) | max v Δ |
|---|---|---|---|---|---|
| A simple model rocket | +0.06 / -0.23 / +0.99 | -1.4 % / +36.4 % / +93.3 % | -32.2 % / -11.3 % / +8.4 % | +1.6 .. +9.2 % | +0.8 .. +4.0 % |
| simple rocket, conical nose | +0.05 / -0.25 / +0.91 | -1.4 % / +36.4 % / +93.3 % | -33.6 % / -19.8 % / -2.4 % | +1.8 .. +9.1 % | +0.8 .. +4.5 % |
| Dual parachute deployment | +0.10 / +0.69 / +1.86 | -1.5 % / +46.7 % / +99.5 % | -14.0 % / +10.5 % / +14.6 % | +1.4 .. +6.6 % | -1.2 .. +0.8 % |
| Two-stage rocket | +0.03 / +0.21 / +1.14 | -0.7 % / +38.2 % / +100.0 % | -9.8 % / +17.9 % / +20.7 % | +7.2 .. +10.7 % | +3.9 .. +5.6 % |
| **Spaceport final** (user) | +0.06 / +0.71 / +1.67 | -1.1 % / +50.2 % / +112.4 % | -27.0 % / -9.7 % / +13.5 % | -4.5 .. +0.1 % | -8.0 .. -4.5 % |
| **Spaceport subscale Rev 4** (user) | +0.08 / +1.00 / +2.19 | -1.4 % / +65.3 % / +104.5 % | -29.5 % / +12.5 % / +13.3 % | +2.1 .. +8.7 % | +0.3 .. +3.0 % |
| Pods, airframes and winglets | +0.03 / +0.28 / +1.20 | -0.7 % / -24.8 % / +114.7 % | -23.2 % / -4.8 % / +5.0 % | +1.4 .. +5.9 % | +1.0 .. +3.4 % |
| Pods, powered | +6.21 / +21.94 / +39.04 | -0.9 % / +39.1 % / +92.1 % | -7.2 % / +11.7 % / +13.6 % | not comparable (pod motors) |  |
| Tube fin rocket | +0.74 / +0.74 / +4.32 | -0.5 % / -0.4 % / +3.4 % | -17.8 % / -18.5 % / +14.9 % | +12.0 .. +12.1 % | +8.5 .. +8.5 % |

(*Pods, powered*: OpenRocket's CP is singular above Mach 0.5, see the fins section; *Tube fin rocket*: OpenRocket 23.09's tube-fin CP and bore drag, see its section.)

Mass and CG at liftoff (first configuration; OpenRocket | Bowshock):

| rocket | mass (kg) | CG (m from tip) | ΔCG (cal) |
|---|---|---|---|
| simple model rocket | 0.065 \| 0.064 (-0.3 %) | 0.2480 \| 0.2476 | -0.01 |
| dual parachute | 1.613 \| 1.613 (-0.0 %) | 0.9629 \| 0.9639 | +0.02 |
| two-stage | 2.574 \| 2.572 (-0.1 %) | 1.3302 \| 1.3306 | +0.00 |
| Spaceport final | 53.408 \| 53.408 (+0.0 %) | 3.1438 \| 3.1436 | -0.00 |
| Spaceport subscale Rev 4 | 9.132 \| 9.176 (+0.5 %) | 1.3416 \| 1.3450 | +0.04 |

Static aerodynamics, alpha 0 (the rockets above, first configuration; CP in m from the nose tip):

| rocket | Mach | CP OR | CP BS | CNα OR | CNα BS | Cd OR | Cd BS |
|---|---|---|---|---|---|---|---|
| simple | 0.3 | 0.3198 | 0.3198 | 11.970 | 11.970 | 0.6339 | 0.5269 (-16.9 %) |
| simple | 1.2 | 0.3327 | 0.3366 | 13.875 | 18.922 | 0.8798 | 0.9385 (+6.7 %) |
| simple | 2.0 | 0.3090 | 0.3337 | 8.959 | 15.064 | 0.6821 | 0.7394 (+8.4 %) |
| simple | 3.0 | 0.2774 | 0.3019 | 6.262 | 12.104 | 0.5583 | 0.6017 (+7.8 %) |
| simple, conical nose | 1.0 | 0.3316 | 0.3254 | 13.186 | 15.067 | 1.0068 | 0.8075 (-19.8 %) |
| simple, conical nose | 2.0 | 0.3136 | 0.3364 | 8.959 | 15.064 | 0.7412 | 0.7321 (-1.2 %) |
| simple, conical nose | 3.0 | 0.2839 | 0.3053 | 6.262 | 12.104 | 0.6067 | 0.5920 (-2.4 %) |
| dual parachute | 0.3 | 1.2047 | 1.2047 | 14.711 | 14.711 | 0.8148 | 0.7357 (-9.7 %) |
| dual parachute | 1.2 | 1.2347 | 1.2665 | 16.230 | 23.815 | 0.9030 | 0.9975 (+10.5 %) |
| dual parachute | 2.0 | 1.1457 | 1.2479 | 10.032 | 18.234 | 0.7008 | 0.7893 (+12.6 %) |
| two-stage | 0.3 | 1.5423 | 1.5423 | 29.064 | 29.064 | 0.8946 | 0.8535 (-4.6 %) |
| two-stage | 1.2 | 1.5824 | 1.6006 | 34.995 | 48.145 | 1.0695 | 1.2605 (+17.9 %) |
| two-stage | 2.0 | 1.3977 | 1.5136 | 11.364 | 22.284 | 0.9115 | 1.0726 (+17.7 %) |
| Spaceport final | 0.3 | 3.5186 | 3.5188 | 18.626 | 18.626 | 0.6377 | 0.5471 (-14.2 %) |
| Spaceport final | 1.0 | 3.5736 | 3.5698 | 20.090 | 23.726 | 0.8119 | 0.7329 (-9.7 %) |
| Spaceport final | 2.0 | 3.3577 | 3.6008 | 13.176 | 25.565 | 0.5849 | 0.6549 (+12.0 %) |
| Spaceport final | 3.0 | 3.1025 | 3.3465 | 8.844 | 18.783 | 0.4558 | 0.5173 (+13.5 %) |
| subscale Rev 4 | 0.3 | 1.7074 | 1.7075 | 16.928 | 16.928 | 0.6842 | 0.5520 (-19.3 %) |
| subscale Rev 4 | 1.2 | 1.7372 | 1.8040 | 18.587 | 30.718 | 0.9348 | 1.0516 (+12.5 %) |
| subscale Rev 4 | 2.0 | 1.5491 | 1.7160 | 9.119 | 18.090 | 0.7472 | 0.8387 (+12.3 %) |

Flights without wind (OpenRocket | Bowshock; the point-mass and rigid-body models fly identically without wind, apart from the descent rate
under a parachute; every simulation of every rocket is in `docs/openrocket-comparison-tables.md`):

| rocket / simulation | apogee (m) | max v (m/s) | rail-exit v (m/s) | stability off rail (cal) | flight time (s) |
|---|---|---|---|---|---|
| simple, sim 1 (A8) | 51.1 \| 51.9 (+1.6 %) | 29.3 \| 29.6 (+0.8 %) | 15.27 \| 15.31 (+0.3 %) | 2.99 \| 3.00 (+0.1 %) | 16.0 \| 15.8 (-1.4 %) |
| dual parachute, sim 1 (H669) | 593.5 \| 614.0 (+3.5 %) | 135.5 \| 135.7 (+0.1 %) | 52.94 \| 53.31 (+0.7 %) | 4.46 \| 4.43 (-0.8 %) | 61.8 \| 66.2 (+7.2 %) |
| dual parachute, sim 3 (J570) | 2225.0 \| 2293.9 (+3.1 %) | 388.7 \| 383.9 (-1.2 %) | 53.76 \| 54.02 (+0.5 %) | 3.28 \| 3.25 (-0.7 %) | 129.6 \| 134.9 (+4.1 %) |
| two-stage, sim 1 | 678.5 \| 727.5 (+7.2 %) | 159.0 \| 165.1 (+3.9 %) | 19.89 \| 19.79 (-0.5 %) | 2.19 \| 2.17 (-0.9 %) | 63.4 \| 68.4 (+7.8 %) |
| **Spaceport final**, sim 1 (M1939 + O5500) | 9087.9 \| 8824.9 (-2.9 %) | 442.0 \| 417.1 (-5.6 %) | 36.42 \| 36.48 (+0.2 %) | 2.51 \| 2.51 (-0.3 %) | 371.2 \| 372.3 (+0.3 %) |
| **Spaceport final**, sim 2 (N1000 + O5500) | 10718.5 \| 10239.4 (-4.5 %) | 410.0 \| 377.3 (-8.0 %) | 14.64 \| 14.70 (+0.4 %) | 2.87 \| 2.87 (-0.1 %) | 402.5 \| 399.2 (-0.8 %) |
| **Spaceport final**, sim 4 (M1800 + O5500) | 8045.3 \| 8054.0 (+0.1 %) | 430.1 \| 410.8 (-4.5 %) | 23.17 \| 23.18 (+0.1 %) | 2.64 \| 2.63 (-0.4 %) | 338.2 \| 346.8 (+2.5 %) |
| **subscale Rev 4**, sim 1 (J425 + K535) | 2219.9 \| 2411.3 (+8.6 %) | 197.2 \| 203.0 (+2.9 %) | 16.94 \| 16.91 (-0.2 %) | 4.90 \| 4.85 (-1.1 %) | 176.8 \| 190.6 (+7.8 %) |
| **subscale Rev 4**, sim 3 (H550 + J425) | 645.6 \| 659.3 (+2.1 %) | 89.5 \| 90.2 (+0.7 %) | 14.21 \| 14.18 (-0.2 %) | 5.74 \| 5.68 (-1.0 %) | 76.5 \| 78.4 (+2.5 %) |

Apogee is -4.5 .. +8.6 % from OpenRocket's (above it on the model and high-power rockets, +1.6 .. +8.6 %, below it by 2.9 .. 4.5 % on the Spaceport final's M1939 and N1000 flights) and peak speed -8.0 .. +3.9 %: the drag
revision of 2026-12 moved Bowshock's coast drag below OpenRocket's subsonically (Hoerner's base drag, items 1 and 3) and the Spaceport final's peak speed below it (the power-on base drag at Mach 1.2-1.4, item 3). With OpenRocket's own 60 µm roughness
the apogee differences are +0.6 / -1.2 / -3.8 / +1.5 / -7.8 / -7.8 / +3.6 % (simple A8, dual parachute H669 and J570, two-stage, Spaceport final sim 1 and 2, subscale sim 1).
CP and CNα agree to 0.003 cal / 0.2 % below Mach 0.9 (alpha 0). The flight-time differences (up to 3.8 %) are in the descent under the parachute (canopy opening and descent rate), not in the dynamics.

## Flights with wind: point mass before, rigid body after

Until this change Bowshock flew a 3-DOF point mass whose axis was always on the relative wind: no angle of attack, no weathercocking, no
moments. It now flies a rigid body by default (`FlightModel::RigidBody`, pitch, yaw and roll with quaternion attitude; the old model stays as
`FlightModel::PointMass` for regression and costs about the same to run, 5-7 ms per flight in a release build). Equations and their sources are in the module docs of
`crates/bowshock-sim/src/flight.rs` and in `docs/aero-references.md`: the normal force at the CP about the moving CG, aerodynamic pitch/yaw
damping `1/2 rho V A_ref sum CNα_i (x_i - x_cg)^2`, body crossflow damping, jet damping, thrust along the body axis, the rail holding the
attitude, inertias from the parts with the propellant's falling as it burns, fin-cant roll forcing and damping, and the descent under a
parachute flown as a point mass.

The reference is OpenRocket run with the file's **mean wind and its gusts switched off** (the stored simulations all use 2 m/s except
subscale sim 3, 6.7 m/s; OpenRocket's own turbulence is random, so the stored runs with gusts are not reproducible); Bowshock flies the same
wind without gusts, vertical rod. Cells are OpenRocket \| point mass (Δ) \| rigid body (Δ):

| rocket / simulation | apogee (m) | max v (m/s) | flight time (s) |
|---|---|---|---|
| simple, sim 1 (A8), 2 m/s | 50.6 \| 51.3 (+1.5 %) \| 51.6 (+2.0 %) | 29.2 \| 29.5 (+0.8 %) \| 29.5 (+0.8 %) | 15.9 \| 16.0 (+0.7 %) \| 16.0 (+0.6 %) |
| dual parachute, sim 1 (H669), 2 m/s | 592.8 \| 613.4 (+3.5 %) \| 613.8 (+3.6 %) | 135.4 \| 135.6 (+0.2 %) \| 135.6 (+0.2 %) | 63.9 \| 66.3 (+3.8 %) \| 66.3 (+3.8 %) |
| dual parachute, sim 3 (J570), 2 m/s | 2224.1 \| 2291.1 (+3.0 %) \| 2293.1 (+3.1 %) | 388.6 \| 383.9 (-1.2 %) \| 383.9 (-1.2 %) | 129.5 \| 134.9 (+4.2 %) \| 134.9 (+4.2 %) |
| two-stage, sim 1, 2 m/s | 675.2 \| 717.0 (+6.2 %) \| 724.6 (+7.3 %) | 158.9 \| 165.0 (+3.9 %) \| 165.0 (+3.9 %) | 63.1 \| 67.9 (+7.6 %) \| 68.3 (+8.3 %) |
| **Spaceport final**, sim 1 (M1939 + O5500), 2 m/s | 9079.0 \| 8764.5 (-3.5 %) \| 8817.4 (-2.9 %) | 441.9 \| 417.0 (-5.6 %) \| 417.1 (-5.6 %) | 371.7 \| 370.9 (-0.2 %) \| 372.2 (+0.1 %) |
| **Spaceport final**, sim 2 (N1000 + O5500), 2 m/s | 10702.1 \| 9703.5 (-9.3 %) \| 10226.0 (-4.4 %) | 409.9 \| 377.0 (-8.0 %) \| 377.2 (-8.0 %) | 401.6 \| 385.9 (-3.9 %) \| 399.0 (-0.7 %) |
| **Spaceport final**, sim 4 (M1800 + O5500), 2 m/s | 8036.6 \| 7929.0 (-1.3 %) \| 8046.4 (+0.1 %) | 430.0 \| 410.7 (-4.5 %) \| 410.8 (-4.5 %) | 338.7 \| 343.4 (+1.4 %) \| 346.6 (+2.3 %) |
| **subscale Rev 4**, sim 1 (J425 + K535), 2 m/s | 2206.7 \| 2294.0 (+4.0 %) \| 2398.3 (+8.7 %) | 197.2 \| 204.0 (+3.5 %) \| 203.0 (+3.0 %) | 176.3 \| 183.9 (+4.3 %) \| 190.1 (+7.8 %) |
| **subscale Rev 4**, sim 3 (H550 + J425), 6.7 m/s | 635.6 \| 575.9 (-9.4 %) \| 650.4 (+2.3 %) | 89.5 \| 91.9 (+2.7 %) \| 90.2 (+0.8 %) | 75.8 \| 72.8 (-3.9 %) \| 78.1 (+2.9 %) |

| rocket / simulation | stability off rail (cal) | peak AoA, 2 s after rail exit (°) | landing distance (m) |
|---|---|---|---|
| simple, sim 1 (A8), 2 m/s | 2.28 \| 3.00 (+31.1 %) \| 2.41 (+5.4 %) | 7.3 \| 0.0 (-100.0 %) \| 7.4 (+2.0 %) | 19 \| 14 (-27.1 %) \| 19 (-2.7 %) |
| dual parachute, sim 1 (H669), 2 m/s | 3.92 \| 4.43 (+12.9 %) \| 3.94 (+0.5 %) | 2.1 \| 0.0 (-100.0 %) \| 2.1 (+2.1 %) | 97 \| 79 (-18.4 %) \| 103 (+6.3 %) |
| dual parachute, sim 3 (J570), 2 m/s | 2.73 \| 3.25 (+19.0 %) \| 2.77 (+1.4 %) | 2.1 \| 0.0 (-100.0 %) \| 2.1 (+1.2 %) | 175 \| 120 (-31.6 %) \| 187 (+6.7 %) |
| two-stage, sim 1, 2 m/s | 1.84 \| 2.17 (+17.4 %) \| 1.84 (-0.1 %) | 5.5 \| 0.0 (-100.0 %) \| 5.8 (+4.6 %) | 35 \| 33 (-6.6 %) \| 46 (+29.4 %) |
| **Spaceport final**, sim 1 (M1939 + O5500), 2 m/s | 1.94 \| 2.51 (+29.5 %) \| 1.95 (+0.9 %) | 3.0 \| 0.0 (-100.0 %) \| 3.1 (+2.9 %) | 275 \| 502 (+82.3 %) \| 291 (+5.5 %) |
| **Spaceport final**, sim 2 (N1000 + O5500), 2 m/s | 1.67 \| 2.87 (+72.1 %) \| 1.68 (+0.9 %) | 7.4 \| 0.0 (-100.0 %) \| 7.7 (+4.1 %) | 117 \| 3006 (+2473.7 %) \| 143 (+22.5 %) |
| **Spaceport final**, sim 4 (M1800 + O5500), 2 m/s | 1.78 \| 2.63 (+47.3 %) \| 1.80 (+1.1 %) | 4.9 \| 0.0 (-100.0 %) \| 4.9 (+1.4 %) | 237 \| 1016 (+329.2 %) \| 251 (+5.9 %) |
| **subscale Rev 4**, sim 1 (J425 + K535), 2 m/s | 3.63 \| 4.85 (+33.7 %) \| 3.69 (+1.8 %) | 6.6 \| 0.0 (-100.0 %) \| 6.7 (+1.9 %) | 19 \| 646 (+3288.9 %) \| 15 (-19.5 %) |
| **subscale Rev 4**, sim 3 (H550 + J425), 6.7 m/s | 4.26 \| 5.68 (+33.4 %) \| 4.35 (+2.2 %) | 8.0 \| 0.0 (-100.0 %) \| 8.0 (+0.3 %) | 29 \| 328 (+1039.7 %) \| 26 (-10.9 %) |

What changed and why:

* **Apogee in wind**: the point mass turns the thrust into the relative wind the instant it leaves the rail, so it tips over early; apogee falls
  by up to 12.7 % relative to its calm flight in the rows above (-12.7 % on the subscale sim 3 at 6.7 m/s; -5.2 % on the Spaceport final N1000). The rigid
  body has to turn, which takes about a pitch period, and tracks the calm-air difference to OpenRocket (-4.4 .. +8.7 % in the rows above, the same spread as the calm table):
  the wind itself costs the rigid body 0 .. 1.4 % relative to its calm flight. Peak speed was never affected (it is reached with the axis on the flight path).
* **Stability off the rail**: OpenRocket evaluates it at the angle of attack the rocket has leaving the rail (the CP moves forward with it: 12-42 % lower than at
  zero angle in these winds). The point mass has none; the rigid body evaluates the margin at its own angle of attack and agrees within
  5.4 % (worst: the simple rocket; Spaceport N1000 on its 5.7 m rod, +0.9 %).
* **Angle of attack** after the rail: within 4.7 % of OpenRocket's peak in all nine rows (the first sample after the rail, `atan(wind / speed)`).
* **Landing**: with the axis free, the distance from the pad is within 5 % of OpenRocket's on the simple rocket, dual parachute and
  Spaceport final sim 1 rows (-2.7 .. +6.7 %), +5.9 % on the Spaceport final M1800, +22.5 % on its N1000 (143 m against 117 m), -10.9 % on subscale sim 3, -19.5 % on subscale sim 1 (15 m against 19 m) and +29 % on the two-stage (46 m
  against 35 m). The point mass was off by up to a factor of 26 (3006 m against 117 m on the Spaceport final's N1000).
* **Flight time**: differences are descent under the parachute, which both models fly as a point mass; unchanged from the calm table.

Remaining gaps. Tail-first flight after apogee without a parachute uses the same drag as nose-first (OpenRocket's own flip is more
detailed); the aerodynamics are axisymmetric (no crossflow azimuth, so 1- and 2-fin sets keep the fixed `CROSSFLOW_ROLL` and a spinning rocket does not
modulate its lift); pod fins and tube fins have no roll damping; staging transients (separation impulse, upper-stage attitude) are not modelled. The
two-stage and subscale sim 1 landing points (large relative, small absolute: 11 m and 6 m) are the rows to look at first. Ground-hit velocity is not
compared in wind: OpenRocket's looks like the vertical component (4.18 m/s with and without wind on the simple rocket) while Bowshock's includes
the drift.

## Differences above 5 %, and why

1. **Cd: Bowshock is below OpenRocket's subsonically (-5 .. -19 % at Mach 0.3, -8 .. -34 % at Mach 0.9) and above it from Mach 1.2 (+7 .. +18 % at Mach 1.2, +8 .. +18 % at Mach 2) on the finned rockets (before the 2026-12 revision it was +10 .. +16 % above at Mach 0.3).** Four causes.
   *Base drag.* OpenRocket (Niskanen eq. 3.94, after Fleeman) uses `0.12 + 0.13 M^2` on the base area whatever the boundary layer; Bowshock uses Hoerner's law, which falls with the friction drag arriving at the base (the simple rocket's base term at Mach 0.3 is 0.132 in OpenRocket and 0.057 in Bowshock;
   `docs/aero-changelog.md` step 1: the Fleeman form is 65-77 % above Hoerner's for a fineness-37 body and it was the largest error of Bowshock's coast drag against the scorecard flights). From Mach 1.2 Bowshock's base drag is the Aeroprediction mean curve, 8-16 % above Fleeman's.
   *Finish.* Bowshock's "Regular paint" is 20 µm, OpenRocket's 60 µm: the friction columns below differ by 20 % for that reason alone (simple rocket at Mach 0.3: 0.330 at 60 µm, 0.265 at 20 µm; OpenRocket 0.321). Like-for-like at 60 µm (`BOWSHOCK_ROUGHNESS_UM=60`) the Cd differences are: simple rocket -2.7 % (Mach 0.3) / -23.6 % (0.9) / +15.6 % (1.2) / +16.8 % (2.0);
   dual parachute +3.3 / -3.0 / +20.5 / +22.1 %; two-stage +5.3 / -1.0 / +25.3 / +24.0 %; Spaceport final +3.0 / -15.3 / +18.3 / +23.5 %; subscale Rev 4 -2.2 / -19.1 / +22.9 / +21.8 %. The Mach 0.9 column is mostly the base term (0.225 in OpenRocket's Fleeman curve against 0.104 in Bowshock's, the simple rocket).
   *Fin drag.* OpenRocket takes one skin-friction coefficient from the rocket's length and finish and applies it to every component; Bowshock evaluates each fin's friction on its own chord (Reynolds number of the mean chord,
   roughness limit `0.032 (eps/c)^0.2` on the chord, Hoerner), charges a blunt trailing edge the base drag of Hoerner (subsonic) and of Love, NACA TN 3819 (supersonic), evaluates the leading edge at the Mach number normal to it, gives round-nosed airfoil sections Ackeret wave drag and, since the revision, lets that wave drag rise from Mach 0.88 (unswept 4 % fin) through
   Mach 1.05 instead of switching on at Mach 1, delayed by the sweep. The fin term of the simple rocket at Mach 0.3 is 0.047 in OpenRocket and 0.172 in Bowshock (full tables, "Drag by category", 20 µm); RASAero II's is larger still (`docs/rasaero-comparison.md`), and Bowshock's fin increment
   against the Arcas data went from 48 % to 31 % low. *Nose.* OpenRocket's technical documentation (Niskanen 2013, appendix B) says "at supersonic velocities the drag of a tangent ogive is approximately the
   same as the drag of a conical nose cone with the same length and diameter". Its code (`SymmetricComponentCalc.calculateNoseInterpolator`) instead
   takes the sine of the surface angle at 99 % of the length, which is about 0 for a tangent ogive: OpenRocket gives the simple rocket's nose
   Cd_pressure = 0.0012 at Mach 1 and 0.0004 at 2 (Bowshock: 0.050 and 0.061, from the second-order shock-expansion method of Syvertson and Dennis, NACA Rep. 1328, since this rework; before it the same shape had the cone's 0.12 and 0.07).
   Evidence that this is OpenRocket's code and not the nose model: with the nose changed to conical (the same code path in both programs) the Cd difference is -33.6 % (Mach ≤ 0.9, the Mach 0.9 spike of OpenRocket's own drag), -19.8 % (1.0-1.4) and -2.4 % (≥ 1.5), against
   -32.2 / -11.3 / +8.4 % for the ogive rocket (Bowshock's ogive is below its cone at Mach 1.2 and above it at Mach 3-4, both by theory, where OpenRocket's documentation says they are equal). (A report of the same behaviour in OpenRocket 24.12 exists as upstream issue 3391, not confirmed by its maintainers.) Not copied.
2. **CNα and CP above Mach 1: Bowshock's lift is 1.4-2.1 times OpenRocket's (on the six rockets of the first table: +36 .. +65 % at Mach 1.0-1.4, +93 .. +112 % above 1.5) and its CP is aft of OpenRocket's by 0.2-1.0 cal at Mach 1.0-1.4 and 0.9-2.2 cal above (known, deliberate).**
   OpenRocket's supersonic fin lift is Niskanen's eq. 3.49, `A (K1 + K2 α + K3 α²)/A_ref` with one surface's `Cp`, half the slope of the flat plate (Bowshock used to share it, and agreed with OpenRocket to four digits at Mach 2), and its CP the empirical `(AR β - 0.67)/(2 AR β - 1)` of Fleeman.
   Bowshock now solves the finite-span linear-theory problem of the planform (Malvestuto, Margolis and Ribner NACA TN 1860; Harmon and Jeffreys TN 2114; the Mach-box method, `aero/wing_theory.rs`) with the slender-body body-fin interference `(1 + r/(r + s))^2` of Pitts, Nielsen and Kaattari (NACA Rep. 1307), and takes the CP from the chordwise loading of that solution.
   Independent support: the Basic Finner (DREV-TM-9703; 24 wind-tunnel and free-flight points, Mach 1.05-2.75) is reproduced within 2-5 % mean (worst 9.5 %) where Bowshock's earlier slope was 14-20 % low, with its CP within 1.7-2.3 % (before 2.2-2.5 %); the Arcas sounding rocket (NASA TN D-4014) within 12 % mean in CNα and 2.8-3.6 % in CP (before 11 % and 1.1-1.2 %); RASAero II's CNα is 1.2-2.3 times OpenRocket's
   (Mach 2: 8.96 | 15.06 | 16.77 for OpenRocket | Bowshock | RASAero II, simple rocket) (`docs/rasaero-comparison.md`). The CP of OpenRocket is nearer to the nose; Bowshock's is aft of it because the fin carries more of the lift, together with the nose's lift on the cylinder behind it (Syvertson and Dennis, NACA Rep. 1328; Bowshock's nose and boattail potential lift stays at the slender-body 2 per radian, as in OpenRocket).
   OpenRocket's own transonic bridge is also not the documented one: it interpolates the fin CNα between Mach 0.9 and 1.5 with a quartic whose slope at Mach 0.9 is documented as the Diederich slope *at 0.9*; its code evaluates that slope at the current Mach
   number (`FinSetCalc.calculateFinCNa1`, `subD = 2 * mach * ...`), so its curve is not a single polynomial. Bowshock bridges Mach 0.9-1.05 with the documented quartic (test `transonic_fin_cna_is_a_single_quartic_with_the_slope_taken_at_mach_0_9`, aero tests).
3. **Power-on base drag.** OpenRocket's static and flight drag never change with the motor burning; Bowshock replaced the removal of the nozzle's exit area (Fleeman) by the Moore & Hymer jet model (`docs/aero-changelog.md` step 2: half the power-off base drag below Mach 0.9, the jet's own base pressure from Mach 1.2).
   The columns "BS without the exhaust base-drag credit" of the full tables switch the jet effect off (exit area 0). Subsonically the two agree to 0.1-0.3 % of apogee (dual parachute sim 1: +3.5 % with, +3.4 % without). Under thrust at Mach 1.2-1.5 the jet model aspirates the base of the
   large motors of the Spaceport final (thrust coefficient of order 4 [INFERENCE: a hand estimate at Mach 1.2, 3 km, not computed in the harness]; the correlation's measured data in the repo, NASA TP-2005, begin at 5.5): apogee -2.9 / -4.5 / +0.1 % against OpenRocket with the jet effect and +7.4 / +6.4 / +8.0 % without (sims 1, 2, 4), peak speed -5.6 / -8.0 / -4.5 % against +2.4 / +2.6 / +2.9 %.
   This is the largest single effect of the revision on these rockets and the least validated one (the scorecard flights move by -5 .. +2 points of apogee with it, `docs/aero-changelog.md` step 2); kept because it is the published method that reproduces the measured high-thrust base pressures (mean error 6 % against 55 % for the old rule).
4. **Rail-exit speed -2 .. -4 % against OpenRocket at its default step**: OpenRocket's 50 ms step overshoots the rail end; against its own 2 ms run
   the difference is within 1 %.

Not a Bowshock-vs-OpenRocket difference: OpenRocket's own results vary a little from run to run on staged rockets (two-stage sim 1 apogee 678.7 and 666.6 m
in runs of the harness), so differences of 1-2 % on those are within its noise.

## Fin lift: roll angle, fin-fin interference and free-form fins

Three parts of the fin normal force were added to Bowshock's model (`crates/bowshock-sim/src/aero.rs`, from Barrowman 1967 and Niskanen 2009
§3.2.2), each tested against hand values of its formula:

* **Roll angle.** Each fin's normal-force slope is scaled by `sin²(θ - φ)`, `φ` its roll angle and `θ` the crossflow direction. Bowshock's
  flight is axisymmetric in its aerodynamics, so the crossflow is fixed along +Y (`aero::CROSSFLOW_ROLL = 0`, the angle a fin at roll 0 points to; this is also
  the orientation OpenRocket's static analysis uses by default; the rigid-body flight model rolls under fin cant, but the roll angle does not feed back
  into the fin lift). 3 or more evenly spaced fins give `N/2` at any roll, as before; a 1- or 2-fin
  set now gives 0 at roll 0 and its full `1 x` / `2 x` one-fin lift at 90 degrees, instead of the old roll average `N/2`. Fins on a pod stand at
  the pod's angle plus their own.
* **Fin-fin interference.** Fin sets on the same body whose root chords overlap count together; 5, 6, 7, 8 and more fins keep 0.948, 0.913,
  0.854, 0.81 and 0.75 of their lift (`aero::fin_fin_factor`). Each pod copy counts its own fins.
* **Free-form fins** are still flown as the trapezoid of the same area, span and centroid, but the subsonic lift slope now uses the free-form
  outline's span-averaged mid-chord sweep (strips of the real outline) instead of the trapezoid's, and the interference count uses the real root
  chord. A free-form outline with a narrow root strake and a tall tab gives a much less swept trapezoid-equivalent than its real mid-chord line.

Below Mach 0.9 the body-fin interference factor stays `K_fb = 1 + r/(s + r)`. OpenRocket's development branch (after 24.12) replaces it, at every Mach number, with the slender-body
fin-in-body and body-in-fin loads of NACA Report 1307 (Pitts, Nielsen & Kaattari 1957; `(1 + τ)²` in the slender limit, `τ = r/(s + r)`), with
the body load at its own CP. That raises fin-set CNα by roughly `τ`, 25-35 % on these rockets subsonic, so it is **not** adopted subsonically while the
reference is the released 23.09; from Mach 1.05 Bowshock does use it (item 2 above), the fin carrying `K_W(B)` and the body the carry-over `K_B(W)`.

Before / after, subsonic (Mach 0.1-0.9, alpha 0 and 2 degrees, first configuration), worst difference:

| rocket | CNα before | CNα after | CP before (cal) | CP after (cal) |
|---|---|---|---|---|
| simple model rocket | 0.0 % | 0.0 % | 0.000 | 0.000 |
| simple, conical nose | 0.0 % | 0.0 % | 0.000 | 0.000 |
| dual parachute | 0.0 % | 0.0 % | 0.001 | 0.001 |
| two-stage | 0.0 % | 0.0 % | 0.000 | 0.000 |
| Spaceport final | 0.0 % | 0.0 % | 0.002 | 0.002 |
| Spaceport subscale Rev 4 | 0.0 % | 0.0 % | 0.001 | 0.001 |
| Pods, airframes and winglets | **-46.8 %** | **0.1 %** | **-0.538** | **+0.017** |
| Pods, powered (Mach ≤ 0.5) | **-26.9 %** | **0.0 %** | **-0.383** | **+0.005** |
| Pods, powered (Mach 0.55-0.9) | -26.9 % | 0.0 % | 5.9 | 6.2 (OpenRocket, below) |
| Tube fin rocket (Mach ≤ 0.5) | 0.0 % | 0.0 % | 0.000 | 0.000 |
| Tube fin rocket (Mach 0.55-0.9) | 0.0 % | 0.0 % | 0.730 | 0.730 (OpenRocket 23.09, see its section) |

The winglet rocket's sets, OpenRocket | Bowshock CNα at Mach 0.3: free-form 2-fin wing at 90° 18.279 | 18.296, vertical stabilizer at 0°
0 | 0, ventral fins at ±150° 0.3108 | 0.3108 each (5 fins on the airframe: 0.948),
horizontal stabilizer (2 fins at 90° on a pod) 2.170 | 2.170 (all subsonic; supersonically the programs differ, item 2 of the previous section). Flights of the winglet rocket: apogee -6.2 .. -0.4 %,
stability off the rail +1.4 .. +1.7 % (before: -8 .. -11 %).

Remaining gaps, with causes:

* **Pods, powered, CP above Mach 0.5** (+3.8 cal at Mach 0.8, +38 cal at 1.5) is on the reference side: two 1-fin strakes (root 88.9 mm,
  span 6.35 mm, swept past the root: aspect ratio 0.14) get a CP of -19 m at Mach 0.9 and -31 m at Mach 1.2 in OpenRocket's per-component output,
  the low-aspect-ratio pole of the supersonic CP rule `(AR β - 0.67)/(2 AR β - 1)` entering its transonic interpolation. Bowshock bounds the
  fin CP between the quarter chord and the supersonic value (see `fin_cp_fraction`). CNα agrees there. The powered-pods *flights* are not
  comparable: the pod motors, staging and "never" events of that design are modelled differently (warned by the importer).
* **Transonic CNα** now differs by up to +40 % (Mach 1.0-1.4): Bowshock's transonic band is bridged to its own supersonic theory (item 2 of the previous section), where OpenRocket's quartic is not the documented one.

Across all nine rockets the subsonic CNα at alpha 0 agrees within 0.1 % and the CP within 0.002 cal (at 2 degrees within 1.5 % and 0.1 cal: Jorgensen's crossflow lift against the constant coefficient), except where the reference's own CP is singular
(the powered pods' strakes above Mach 0.5, 23.09's tube-fin CP above Mach 0.5).

## What the importer maps, and what it cannot

See the module docs of `bowshock_model::ork`. Mass agrees to 0.0 % on the user's Spaceport final and to 0.5 % on the subscale
(component overrides, stage overrides, density differences, fin tabs, capped shoulders are mapped; remaining difference: fin and launch-lug mass
formulas of the model differ by about 1 % from OpenRocket's). Motors are matched by designation and manufacturer; OpenRocket has several database
entries under one designation (the Spaceport final has two different `O5500X-PS`), so the harness exports each configuration's curve and the comparison
loads the configuration's own file. An upper-stage motor reaching a few millimetres past a stage joint (OpenRocket's default overhang) is moved
forward by that amount with a warning so the model's staging rule finds the joint.

Examples run for exploration, not part of the acceptance set (`run.sh` extras; results in `docs` not kept):

* *Clustered motors* (only one of the cluster flies: apogee far off, warned), *Parallel booster staging* (strap-on motor/aerodynamics are
  modelled differently), *Base drag hack* (uses an OpenRocket drag override, which has no equivalent: warned), *Three-stage rocket*
  (after the overhang fix: CP and mass agree, apogee +2.3 %, the remaining Cd gap is the exhaust credit, 3). The two *Pods* examples are now
  part of the set above.
* Secant ogives, non-conical transitions, `upperignition` separation, "never" deployment and cluster configurations are approximated with a warning.

## Tube fin rocket (OpenRocket example)

OpenRocket's *Tube fin rocket* (6 tubes of the body's radius, 76.2 mm long, ogive nose, launch lug) imports as a pod of one open tube
(`RadialKind::Pod`), which the sim flies as tube fins (`crates/bowshock-sim/src/tube_fins.rs`). The importer reads an `auto` tube radius as the
outer radius of the tube it stands on (checked against OpenRocket: 0.01240 m both). Static aerodynamics, α = 0, ISA sea level:

| Mach | CP OR 23.09 (m) | CP OR, upstream fixes (m) | CP BS (m) | ΔCP vs fixed | Cd OR 23.09 | Cd OR, upstream fixes | Cd BS (60 µm) | ΔCd vs fixed | ΔCd vs fixed, nose excluded (not re-run) |
|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 0.4966 | 0.4966 | 0.4966 | 0.00 cal | 1.7811 | 1.7811 | 1.6994 | -4.6 % | n/a |
| 0.8 | 0.4785 | 0.4966 | 0.4966 | 0.00 cal | 1.9104 | 1.9104 | 1.7836 | -6.6 % | n/a |
| 1.0 | 0.4785 | 0.4966 | 0.4966 | 0.00 cal | 1.9860 | 1.9860 | 1.9783 | -0.4 % | n/a |
| 1.2 | 0.4785 | 0.4966 | 0.4966 | 0.00 cal | 2.2060 | 1.9680 | 2.0024 | +1.7 % | n/a |
| 1.5 | 0.4785 | 0.4966 | 0.4966 | 0.00 cal | 1.8244 | 1.8738 | 1.9459 | +3.8 % | n/a |
| 2.0 | 0.3878 | 0.4966 | 0.4966 | 0.00 cal | 1.5839 | 1.7812 | 1.8516 | +4.0 % | n/a |

CNα is 39.847 in both up to Mach 1.5, and +0.5 % / +3.3 % at Mach 2 / 3 in Bowshock (the nose's lift on the cylinder behind it, item 2 above; the ring-airfoil lift itself has no Mach dependence). Against OpenRocket 23.09 as shipped the CP
differs by +0.73 cal from Mach 0.8 to 1.5 and +4.4 cal at Mach 2, and Cd by -9.2 % (Mach 1.2) to +16.9 % (Mach 2) at 60 µm; the sweep's worst Cd
difference, about -30 % (measured before the nose rework on a finer Mach grid), is at Mach 1.05, where 23.09's Cd spikes to 3.02 (item 3). All of that is three behaviours of OpenRocket 23.09 that
OpenRocket's development branch has since changed:

1. **Tube-fin CP between Mach 0.5 and 2.** 23.09 puts the tube's CP at its *leading edge* over the whole range (its per-component output:
   0.5009 m = the tube's fore end at Mach 0.9-1.2, against the quarter chord 0.5199 m at Mach 0.3), a jump at Mach 0.5 instead of the
   documented interpolation (Niskanen 2013, eq. 3.36). Fixed upstream in commit `c01d03a7` ("Fix tube-fin CP interpolation initialization";
   not in the 24.12 release).
2. **Tube-fin CP at Mach 2.** 23.09 evaluates the empirical supersonic CP `(AR β - 0.67)/(2 AR β - 1)` (Niskanen 2013 eq. 3.35, Fleeman) at
   `AR β = 0.548`, near its pole at 0.5: -1.25 chords, i.e. 95 mm *ahead* of the tubes (per-component output 0.4054 m against a fore end
   at 0.5009 m). Bowshock holds the quarter chord where the formula drops below it (`AR β ≤ 0.84`); upstream changed it the same way in
   `efabea53` ("Regularize low-aspect-ratio fin CP").
3. **Bore drag above Mach 1.** 23.09 divides the Darcy friction factor of open tubes (tube fins and launch lugs) by `β = sqrt(M² - 1)`,
   which diverges at Mach 1: per tube, Cd 0.2620 at Mach 1.2 against 0.2237 without the factor (Bowshock 0.2238), 0.1970 against 0.2286 at
   Mach 2 (Bowshock 0.2286). Removed upstream in `a1d46a88` ("Remove Prandtl-Glauert correction factor"; in the 24.12 release).

The "upstream fixes" columns are OpenRocket 23.09's own per-component numbers with those three behaviours replaced by hand: the tubes' CNα
(37.85 of 39.85) moved to the quarter chord, and the bore term `f L/D (A_bore/A_ref)` multiplied back by β for the six tubes and the lug
(ISA sea level, ν = 1.4607e-5 m²/s, 60 µm roughness, Swamee-Jain f; this reproduces 23.09's per-tube pressure drag to 0.05 % below Mach 1).
Against them Bowshock's CP agrees to within 0.002 cal and its drag per tube to 0.05 % at every Mach number (at OpenRocket's 60 µm roughness: the tube terms use Fleeman's base coefficient as before); the whole-rocket Cd (Bowshock at 60 µm, `BOWSHOCK_ROUGHNESS_UM=60`) differs
by -6.6 to +4.0 %, which is now the sum of the ogive-nose wave-drag difference and the base-drag difference of items 1 and 3 in the previous section (body base, 0.132 in OpenRocket and 0.044 in Bowshock at Mach 0.3). The columns "nose excluded" of the earlier revision are not re-run. At Bowshock's own 20 µm finish the Cd is -16.6 % (Mach 0.3) to +5.6 % (Mach 2) from OpenRocket 23.09's.

Bowshock's tube-fin model was not changed for this: the gaps are on the reference side. Its low-aspect-ratio CP hold, the 0.7 factor on the
tube's annular front face and the interstice charge are documented, with their reasoning, in `tube_fins.rs`. Raising the annulus factor
to the square-edged-fin value 1.0 would add about +5 % Cd at Mach 0.3 and +8 % at Mach 2 to this rocket, and would not move the CP.

**Flights.** OpenRocket flies this rocket on a D12-7 held by the outer body tube itself (a `motormount` on the `bodytube`). The importer
gives such a body tube a massless inner tube of its bore and length as the mount (with a warning), so the motor sits where OpenRocket
puts it (aft end of the tube plus the 6.35 mm overhang). Liftoff mass 0.076 vs 0.077 kg (+0.2 %), CG 0.4528 vs 0.4529 m; burnout
0.055 kg both. The stored simulation (1 m rod, no wind, ISA):

| metric | OpenRocket | Bowshock | Δ | Bowshock without the exhaust effect | Δ |
|---|---|---|---|---|---|
| apogee (m) | 282.9 | 292.1 | +3.2 % | 290.9 | +2.8 % |
| max velocity (m/s) | 119.4 | 122.5 | +2.6 % | 121.8 | +2.0 % |
| max Mach | 0.351 | 0.361 | +2.6 % | | |
| time to apogee (s) | 5.92 | 6.03 | +1.8 % | | |
| rail-exit velocity (m/s, OR at 2 ms step) | 18.54 | 18.58 | +0.2 % | | |
| stability off the rail (cal) | 1.883 | 1.865 | -1.0 % | | |
| ground-hit velocity (m/s) | 3.92 | 3.88 | -0.9 % | | |
| flight time (s) | 75.5 | 74.5 | -1.3 % | | |

(Bowshock at OpenRocket's 60 µm roughness; at its own 20 µm finish the apogee is 316.8 m, +12.0 % from OpenRocket's, +11.5 % without the exhaust effect.)

The flight stays below Mach 0.36, where the tube fins agree (table above); the +2.8 .. +3.2 % apogee difference at the same roughness is consistent with the base drag (OpenRocket's Fleeman 0.132 against Bowshock's 0.044 on the tube's base, item 1 of the previous section; not isolated by a run) and
the rest of the +12 % of the default-finish run is the 20 µm finish. The half base drag of the exhaust effect (item 3) is worth 0.4 % of the apogee.
