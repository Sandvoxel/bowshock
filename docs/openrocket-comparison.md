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

## Results

Below Mach 0.9 Bowshock still reproduces OpenRocket's Barrowman fin lift and CP (CNα within 0.1 % and CP within 0.001 cal at alpha 0; at alpha 2 degrees CNα is within 1.5 % and CP within 0.1 cal, because
Bowshock's body lift is now Jorgensen's crossflow lift instead of a constant coefficient). Above Mach 1 it **does not, on purpose**: the supersonic aerodynamics were reworked
(finite-span fin lift and CP, exact cone and shock-expansion nose drag, fin drag on the fin's own chord, `docs/aero-references.md`), against the published data of `docs/rasaero-comparison.md`
(Arcas, Basic Finner, Stoney, exact cones) rather than against OpenRocket, whose supersonic fin lift is the single-surface slope of Niskanen eq. 3.49 and whose ogive has no wave drag (items 1-3 below).
Worst case over the tabulated Mach numbers (0.1-3.0), alpha 0 and 2 degrees; the first three columns are by Mach band (≤ 0.9 / 1.0-1.4 / ≥ 1.5); apogee and peak speed over all stored flights of the first flown
configuration, rigid-body model, with and without wind (Bowshock minus OpenRocket):

| rocket | worst CP Δ (cal), Mach ≤ 0.9 / 1.0-1.4 / ≥ 1.5 | worst CNα Δ | worst Cd Δ | apogee Δ (rigid body, all flights) | max v Δ |
|---|---|---|---|---|---|
| A simple model rocket | +0.06 / -0.23 / +0.99 | -1.4 % / +36.4 % / +93.3 % | +11.2 % / +13.6 % / +14.0 % | -4.2 .. -0.6 % | -1.1 .. +0.2 % |
| simple rocket, conical nose | +0.05 / -0.25 / +0.91 | -1.4 % / +36.4 % / +93.3 % | -13.0 % / -7.7 % / +3.6 % | -4.4 .. -0.8 % | -1.2 .. +0.4 % |
| Dual parachute deployment | +0.10 / +0.69 / +1.86 | -1.5 % / +46.7 % / +99.5 % | +14.2 % / +22.7 % / +27.7 % | -7.7 .. -1.9 % | -1.9 .. -0.1 % |
| Two-stage rocket | +0.03 / +0.21 / +1.14 | -0.7 % / +38.2 % / +100.0 % | +14.8 % / +25.8 % / +28.6 % | -5.8 .. -2.4 % | -2.6 .. +1.0 % |
| **Spaceport final** (user) | +0.06 / +0.71 / +1.67 | -1.1 % / +50.2 % / +112.4 % | +16.9 % / +18.5 % / +26.0 % | -4.3 .. -3.2 % | -2.8 .. -2.0 % |
| **Spaceport subscale Rev 4** (user) | +0.08 / +1.00 / +2.19 | -1.4 % / +65.3 % / +104.5 % | +11.4 % / +30.0 % / +21.3 % | -2.7 .. -1.3 % | -1.0 .. -0.5 % |
| Pods, airframes and winglets | +0.03 / +0.28 / +1.20 | -0.7 % / -24.8 % / +114.7 % | +12.3 % / +8.0 % / +10.2 % | -6.2 .. -0.4 % | -2.0 .. +0.8 % |
| Pods, powered | +6.21 / +21.94 / +39.04 | -0.9 % / +39.1 % / +92.1 % | +15.3 % / +20.2 % / +22.3 % | not comparable (pod motors) |  |
| Tube fin rocket | +0.74 / +0.74 / +4.32 | -0.5 % / -0.4 % / +3.4 % | +0.6 % / -10.0 % / +26.0 % | +0.3 .. +0.4 % | +0.7 .. +0.7 % |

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
| simple | 0.3 | 0.3198 | 0.3198 | 11.970 | 11.970 | 0.6339 | 0.6972 (+10.0 %) |
| simple | 1.2 | 0.3327 | 0.3366 | 13.875 | 18.922 | 0.8798 | 0.9994 (+13.6 %) |
| simple | 2.0 | 0.3090 | 0.3337 | 8.959 | 15.064 | 0.6821 | 0.7768 (+13.9 %) |
| simple | 3.0 | 0.2774 | 0.3019 | 6.262 | 12.104 | 0.5583 | 0.6327 (+13.3 %) |
| simple, conical nose | 1.0 | 0.3316 | 0.3254 | 13.186 | 15.067 | 1.0068 | 0.9291 (-7.7 %) |
| simple, conical nose | 2.0 | 0.3136 | 0.3364 | 8.959 | 15.064 | 0.7412 | 0.7677 (+3.6 %) |
| simple, conical nose | 3.0 | 0.2839 | 0.3053 | 6.262 | 12.104 | 0.6067 | 0.6219 (+2.5 %) |
| dual parachute | 0.3 | 1.2047 | 1.2047 | 14.711 | 14.711 | 0.8148 | 0.9286 (+14.0 %) |
| dual parachute | 1.2 | 1.2347 | 1.2665 | 16.230 | 23.815 | 0.9030 | 1.1078 (+22.7 %) |
| dual parachute | 2.0 | 1.1457 | 1.2479 | 10.032 | 18.234 | 0.7008 | 0.8806 (+25.6 %) |
| two-stage | 0.3 | 1.5423 | 1.5423 | 29.064 | 29.064 | 0.8946 | 1.0215 (+14.2 %) |
| two-stage | 1.2 | 1.5824 | 1.6006 | 34.995 | 48.145 | 1.0695 | 1.3454 (+25.8 %) |
| two-stage | 2.0 | 1.3977 | 1.5136 | 11.364 | 22.284 | 0.9115 | 1.1381 (+24.9 %) |
| Spaceport final | 0.3 | 3.5186 | 3.5188 | 18.626 | 18.626 | 0.6377 | 0.7422 (+16.4 %) |
| Spaceport final | 1.0 | 3.5736 | 3.5698 | 20.090 | 23.726 | 0.8119 | 0.9546 (+17.6 %) |
| Spaceport final | 2.0 | 3.3577 | 3.6008 | 13.176 | 25.565 | 0.5849 | 0.7259 (+24.1 %) |
| Spaceport final | 3.0 | 3.1025 | 3.3465 | 8.844 | 18.783 | 0.4558 | 0.5743 (+26.0 %) |
| subscale Rev 4 | 0.3 | 1.7074 | 1.7075 | 16.928 | 16.928 | 0.6842 | 0.7572 (+10.7 %) |
| subscale Rev 4 | 1.2 | 1.7372 | 1.8040 | 18.587 | 30.718 | 0.9348 | 1.1316 (+21.1 %) |
| subscale Rev 4 | 2.0 | 1.5491 | 1.7160 | 9.119 | 18.090 | 0.7472 | 0.8901 (+19.1 %) |

Flights without wind (OpenRocket | Bowshock; the point-mass and rigid-body models fly identically without wind, apart from the descent rate
under a parachute; every simulation of every rocket is in `docs/openrocket-comparison-tables.md`):

| rocket / simulation | apogee (m) | max v (m/s) | rail-exit v (m/s) | stability off rail (cal) | flight time (s) |
|---|---|---|---|---|---|
| simple, sim 1 (A8) | 51.1 \| 50.6 (-0.9 %) | 29.3 \| 29.4 (+0.2 %) | 15.27 \| 15.31 (+0.2 %) | 2.99 \| 3.00 (+0.1 %) | 16.0 \| 15.5 (-3.1 %) |
| dual parachute, sim 1 (H669) | 593.5 \| 565.6 (-4.7 %) | 135.5 \| 135.3 (-0.2 %) | 52.94 \| 53.29 (+0.7 %) | 4.46 \| 4.43 (-0.8 %) | 61.8 \| 63.7 (+3.1 %) |
| dual parachute, sim 3 (J570) | 2225.0 \| 2053.2 (-7.7 %) | 388.7 \| 381.2 (-1.9 %) | 53.76 \| 54.00 (+0.5 %) | 3.28 \| 3.25 (-0.7 %) | 129.6 \| 124.7 (-3.8 %) |
| two-stage, sim 1 | 678.7 \| 639.2 (-5.8 %) | 158.9 \| 154.8 (-2.6 %) | 19.89 \| 19.78 (-0.5 %) | 2.19 \| 2.17 (-0.9 %) | 63.4 \| 62.9 (-0.9 %) |
| **Spaceport final**, sim 1 (M1939 + O5500) | 9087.9 \| 8699.0 (-4.3 %) | 442.0 \| 429.6 (-2.8 %) | 36.42 \| 36.48 (+0.2 %) | 2.51 \| 2.51 (-0.3 %) | 371.2 \| 368.4 (-0.8 %) |
| **Spaceport final**, sim 2 (N1000 + O5500) | 10718.5 \| 10374.4 (-3.2 %) | 410.0 \| 401.5 (-2.1 %) | 14.64 \| 14.70 (+0.4 %) | 2.87 \| 2.87 (-0.1 %) | 402.5 \| 402.1 (-0.1 %) |
| **Spaceport final**, sim 4 (M1800 + O5500) | 8045.3 \| 7768.7 (-3.4 %) | 430.1 \| 421.6 (-2.0 %) | 23.17 \| 23.18 (+0.1 %) | 2.64 \| 2.63 (-0.4 %) | 338.2 \| 337.6 (-0.2 %) |
| **subscale Rev 4**, sim 1 (J425 + K535) | 2219.9 \| 2175.0 (-2.0 %) | 197.2 \| 195.9 (-0.6 %) | 16.94 \| 16.91 (-0.2 %) | 4.90 \| 4.85 (-1.1 %) | 176.8 \| 175.9 (-0.5 %) |
| **subscale Rev 4**, sim 3 (H550 + J425) | 645.6 \| 636.6 (-1.4 %) | 89.5 \| 89.1 (-0.5 %) | 14.21 \| 14.18 (-0.2 %) | 5.74 \| 5.68 (-1.0 %) | 76.5 \| 76.7 (+0.4 %) |

Apogee is 0.6-7.7 % below OpenRocket's in every row and peak speed within 2.8 %: Bowshock's drag is now above OpenRocket's (items 1 and 2), which it was not before the rework (apogee -2.5 .. +3.2 %).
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
| simple, sim 1 (A8), 2 m/s | 50.6 \| 50.0 (-1.1 %) \| 50.3 (-0.6 %) | 29.2 \| 29.3 (+0.2 %) \| 29.3 (+0.2 %) | 15.9 \| 15.6 (-1.8 %) \| 15.6 (-1.8 %) |
| dual parachute, sim 1 (H669), 2 m/s | 592.8 \| 565.0 (-4.7 %) \| 565.4 (-4.6 %) | 135.4 \| 135.2 (-0.1 %) \| 135.3 (-0.1 %) | 63.9 \| 63.7 (-0.2 %) \| 63.7 (-0.3 %) |
| dual parachute, sim 3 (J570), 2 m/s | 2224.1 \| 2050.8 (-7.8 %) \| 2052.5 (-7.7 %) | 388.6 \| 381.2 (-1.9 %) \| 381.2 (-1.9 %) | 129.3 \| 124.6 (-3.7 %) \| 124.7 (-3.6 %) |
| two-stage, sim 1, 2 m/s | 652.2 \| 630.1 (-3.4 %) \| 636.7 (-2.4 %) | 153.1 \| 154.6 (+1.0 %) \| 154.7 (+1.0 %) | 61.5 \| 62.5 (+1.5 %) \| 62.9 (+2.2 %) |
| **Spaceport final**, sim 1 (M1939 + O5500), 2 m/s | 9079.0 \| 8637.4 (-4.9 %) \| 8691.3 (-4.3 %) | 441.9 \| 429.6 (-2.8 %) \| 429.6 (-2.8 %) | 371.7 \| 366.8 (-1.3 %) \| 368.2 (-0.9 %) |
| **Spaceport final**, sim 2 (N1000 + O5500), 2 m/s | 10702.2 \| 9812.6 (-8.3 %) \| 10360.2 (-3.2 %) | 409.9 \| 401.9 (-2.0 %) \| 401.5 (-2.1 %) | 401.6 \| 388.2 (-3.3 %) \| 401.8 (+0.1 %) |
| **Spaceport final**, sim 4 (M1800 + O5500), 2 m/s | 8036.6 \| 7649.3 (-4.8 %) \| 7761.4 (-3.4 %) | 430.0 \| 421.6 (-1.9 %) \| 421.6 (-2.0 %) | 338.7 \| 334.3 (-1.3 %) \| 337.4 (-0.4 %) |
| **subscale Rev 4**, sim 1 (J425 + K535), 2 m/s | 2206.7 \| 2067.8 (-6.3 %) \| 2163.0 (-2.0 %) | 197.2 \| 196.9 (-0.1 %) \| 195.9 (-0.6 %) | 176.3 \| 169.7 (-3.8 %) \| 175.4 (-0.5 %) |
| **subscale Rev 4**, sim 3 (H550 + J425), 6.7 m/s | 635.6 \| 554.1 (-12.8 %) \| 627.6 (-1.3 %) | 89.5 \| 90.8 (+1.5 %) \| 89.1 (-0.5 %) | 75.8 \| 71.2 (-6.1 %) \| 76.4 (+0.7 %) |

| rocket / simulation | stability off rail (cal) | peak AoA, 2 s after rail exit (°) | landing distance (m) |
|---|---|---|---|
| simple, sim 1 (A8), 2 m/s | 2.28 \| 3.00 (+31.1 %) \| 2.41 (+5.4 %) | 7.3 \| 0.0 (-100.0 %) \| 7.4 (+2.0 %) | 19 \| 14 (-29.2 %) \| 18 (-4.8 %) |
| dual parachute, sim 1 (H669), 2 m/s | 3.92 \| 4.43 (+12.9 %) \| 3.94 (+0.5 %) | 2.1 \| 0.0 (-100.0 %) \| 2.1 (+2.2 %) | 97 \| 78 (-18.8 %) \| 100 (+3.6 %) |
| dual parachute, sim 3 (J570), 2 m/s | 2.73 \| 3.25 (+19.0 %) \| 2.77 (+1.3 %) | 2.1 \| 0.0 (-100.0 %) \| 2.1 (+1.2 %) | 175 \| 118 (-32.5 %) \| 177 (+1.0 %) |
| two-stage, sim 1, 2 m/s | 1.84 \| 2.17 (+17.4 %) \| 1.84 (-0.1 %) | 5.5 \| 0.0 (-100.0 %) \| 5.8 (+4.7 %) | 32 \| 23 (-29.0 %) \| 46 (+45.1 %) |
| **Spaceport final**, sim 1 (M1939 + O5500), 2 m/s | 1.94 \| 2.51 (+29.5 %) \| 1.95 (+0.9 %) | 3.0 \| 0.0 (-100.0 %) \| 3.1 (+2.9 %) | 275 \| 495 (+79.7 %) \| 288 (+4.6 %) |
| **Spaceport final**, sim 2 (N1000 + O5500), 2 m/s | 1.67 \| 2.87 (+72.1 %) \| 1.68 (+0.9 %) | 7.4 \| 0.0 (-100.0 %) \| 7.7 (+4.1 %) | 117 \| 3030 (+2488.5 %) \| 143 (+22.0 %) |
| **Spaceport final**, sim 4 (M1800 + O5500), 2 m/s | 1.78 \| 2.63 (+47.2 %) \| 1.80 (+1.1 %) | 4.9 \| 0.0 (-100.0 %) \| 4.9 (+1.4 %) | 237 \| 941 (+297.7 %) \| 257 (+8.5 %) |
| **subscale Rev 4**, sim 1 (J425 + K535), 2 m/s | 3.63 \| 4.85 (+33.8 %) \| 3.69 (+1.8 %) | 6.6 \| 0.0 (-100.0 %) \| 6.7 (+1.9 %) | 19 \| 559 (+2828.8 %) \| 27 (+39.7 %) |
| **subscale Rev 4**, sim 3 (H550 + J425), 6.7 m/s | 4.26 \| 5.68 (+33.4 %) \| 4.35 (+2.2 %) | 8.0 \| 0.0 (-100.0 %) \| 8.0 (+0.3 %) | 29 \| 313 (+986.8 %) \| 24 (-18.0 %) |

What changed and why:

* **Apogee in wind**: the point mass turns the thrust into the relative wind the instant it leaves the rail, so it tips over early; apogee fell
  by up to 13 % in the rows above (-12.8 % on the subscale sim 3 at 6.7 m/s; -8.3 % on the Spaceport final N1000). The rigid
  body has to turn, which takes about a pitch period, and tracks the calm-air difference to OpenRocket (-0.6 .. -7.7 %, the largest being the dual parachute's J570 flight, whose Cd is the furthest above OpenRocket's):
  the wind itself costs the rigid body 0 .. 1.6 % relative to its calm flight. Peak speed was never affected (it is reached with the axis on the flight path).
* **Stability off the rail**: OpenRocket evaluates it at the angle of attack the rocket has leaving the rail (the CP moves forward with it: 12-42 % lower than at
  zero angle in these winds). The point mass has none; the rigid body evaluates the margin at its own angle of attack and agrees within
  5.4 % (worst: the simple rocket; Spaceport N1000 on its 5.7 m rod, +0.9 %).
* **Angle of attack** after the rail: within 4.7 % of OpenRocket's peak in all nine rows (the first sample after the rail, `atan(wind / speed)`).
* **Landing**: with the axis free, the distance from the pad is within 5 % of OpenRocket's on the simple rocket, dual parachute and
  Spaceport final sim 1 rows (-4.8 .. +4.6 %), +8.5 % on the Spaceport final M1800, +22 % on its N1000 (143 m against 117 m), -18 % on subscale sim 3, +40 % on subscale sim 1 (27 m against 19 m) and +45 % on the two-stage (46 m
  against 32 m). The point mass was off by up to a factor of 26 (3030 m against 117 m on the Spaceport final's N1000).
* **Flight time**: differences are descent under the parachute, which both models fly as a point mass; unchanged from the calm table.

Remaining gaps. Tail-first flight after apogee without a parachute uses the same drag as nose-first (OpenRocket's own flip is more
detailed); the aerodynamics are axisymmetric (no crossflow azimuth, so 1- and 2-fin sets keep the fixed `CROSSFLOW_ROLL` and a spinning rocket does not
modulate its lift); pod fins and tube fins have no roll damping; staging transients (separation impulse, upper-stage attitude) are not modelled. The
two-stage and subscale sim 1 landing points (large relative, small absolute: 11 m and 6 m) are the rows to look at first. Ground-hit velocity is not
compared in wind: OpenRocket's looks like the vertical component (4.18 m/s with and without wind on the simple rocket) while Bowshock's includes
the drift.

## Differences above 5 %, and why

1. **Cd: Bowshock is now above OpenRocket's on every finned rocket, +10 .. +16 % at Mach 0.3 and +14 .. +30 % at Mach 1.2-3 (it was within 1 % subsonically).** Two causes.
   *Fin drag.* OpenRocket takes one skin-friction coefficient from the rocket's length and finish and applies it to every component; Bowshock now evaluates each fin's friction on its own chord (Reynolds number of the mean chord,
   roughness limit `0.032 (eps/c)^0.2` on the chord, Hoerner), charges a blunt trailing edge the base drag of Hoerner (subsonic) and of Love, NACA TN 3819 (supersonic), evaluates the leading edge at the Mach number normal to it and gives round-nosed airfoil sections Ackeret wave drag.
   The fin term of the simple rocket at Mach 0.3 is 0.047 in OpenRocket and 0.203 in Bowshock (full tables, "Drag by category"); RASAero II's is larger still (`docs/rasaero-comparison.md`), and Bowshock's fin increment
   against the Arcas data went from 48 % to 31 % low. *Nose.* OpenRocket's technical documentation (Niskanen 2013, appendix B) says "at supersonic velocities the drag of a tangent ogive is approximately the
   same as the drag of a conical nose cone with the same length and diameter". Its code (`SymmetricComponentCalc.calculateNoseInterpolator`) instead
   takes the sine of the surface angle at 99 % of the length, which is about 0 for a tangent ogive: OpenRocket gives the simple rocket's nose
   Cd_pressure = 0.0012 at Mach 1 and 0.0004 at 2 (Bowshock: 0.063 and 0.061, from the second-order shock-expansion method of Syvertson and Dennis, NACA Rep. 1328, since this rework; before it the same shape had the cone's 0.12 and 0.07).
   Evidence that this is OpenRocket's code and not the nose model: with the nose changed to conical (the same code path in both programs) the Cd difference is -13.0 % (Mach ≤ 0.9, the Mach 0.9 spike of OpenRocket's own drag), -7.7 % (1.0-1.4) and +3.6 % (≥ 1.5), against
   +14.0 % for the ogive rocket at Mach ≥ 1.5 (Bowshock's ogive is now below its cone at Mach 1.2 and above it at Mach 3-4, both by theory, where OpenRocket's documentation says they are equal). (A report of the same behaviour in OpenRocket 24.12 exists as upstream issue 3391, not confirmed by its maintainers.) Not copied.
2. **CNα and CP above Mach 1: Bowshock's lift is 1.4-2.1 times OpenRocket's (on the six rockets of the first table: +36 .. +65 % at Mach 1.0-1.4, +93 .. +112 % above 1.5) and its CP is aft of OpenRocket's by 0.2-1.0 cal at Mach 1.0-1.4 and 0.9-2.2 cal above (known, deliberate).**
   OpenRocket's supersonic fin lift is Niskanen's eq. 3.49, `A (K1 + K2 α + K3 α²)/A_ref` with one surface's `Cp`, half the slope of the flat plate (Bowshock used to share it, and agreed with OpenRocket to four digits at Mach 2), and its CP the empirical `(AR β - 0.67)/(2 AR β - 1)` of Fleeman.
   Bowshock now solves the finite-span linear-theory problem of the planform (Malvestuto, Margolis and Ribner NACA TN 1860; Harmon and Jeffreys TN 2114; the Mach-box method, `aero/wing_theory.rs`) with the slender-body body-fin interference `(1 + r/(r + s))^2` of Pitts, Nielsen and Kaattari (NACA Rep. 1307), and takes the CP from the chordwise loading of that solution.
   Independent support: the Basic Finner (DREV-TM-9703; 24 wind-tunnel and free-flight points, Mach 1.05-2.75) is reproduced within 2-5 % mean (worst 9.5 %) where Bowshock's earlier slope was 14-20 % low, with its CP within 1.7-2.3 % (before 2.2-2.5 %); the Arcas sounding rocket (NASA TN D-4014) within 12 % mean in CNα and 2.8-3.6 % in CP (before 11 % and 1.1-1.2 %); RASAero II's CNα is 1.2-2.3 times OpenRocket's
   (Mach 2: 8.96 | 15.06 | 16.77 for OpenRocket | Bowshock | RASAero II, simple rocket) (`docs/rasaero-comparison.md`). The CP of OpenRocket is nearer to the nose; Bowshock's is aft of it because the fin carries more of the lift, together with the nose's lift on the cylinder behind it (Syvertson and Dennis, NACA Rep. 1328; Bowshock's nose and boattail potential lift stays at the slender-body 2 per radian, as in OpenRocket).
   OpenRocket's own transonic bridge is also not the documented one: it interpolates the fin CNα between Mach 0.9 and 1.5 with a quartic whose slope at Mach 0.9 is documented as the Diederich slope *at 0.9*; its code evaluates that slope at the current Mach
   number (`FinSetCalc.calculateFinCNa1`, `subD = 2 * mach * ...`), so its curve is not a single polynomial. Bowshock bridges Mach 0.9-1.05 with the documented quartic (test `transonic_fin_cna_is_a_single_quartic_with_the_slope_taken_at_mach_0_9`, aero tests).
3. **Motor-exhaust base-drag credit.** Bowshock removes the motor's exit area from the base drag while the motor burns; OpenRocket's static and flight
   drag never do. The columns "BS without the exhaust base-drag credit" of the full tables switch it off: it is worth 0.1-0.6 % of apogee on the small rockets and about 1 % on the Spaceport final (sim 1: -4.3 % with the credit, -5.4 % without). Physically motivated, kept.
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

| Mach | CP OR 23.09 (m) | CP OR, upstream fixes (m) | CP BS (m) | ΔCP vs fixed | Cd OR 23.09 | Cd OR, upstream fixes | Cd BS | ΔCd vs fixed | ΔCd vs fixed, nose excluded |
|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 0.4966 | 0.4966 | 0.4966 | 0.00 cal | 1.7811 | 1.7811 | 1.7867 | +0.3 % | +0.4 % |
| 0.8 | 0.4785 | 0.4966 | 0.4966 | 0.00 cal | 1.9104 | 1.9104 | 1.9169 | +0.3 % | |
| 1.0 | 0.4785 | 0.4966 | 0.4966 | 0.00 cal | 1.9860 | 1.9860 | 2.0349 | +2.5 % | +0.4 % |
| 1.2 | 0.4785 | 0.4966 | 0.4966 | 0.00 cal | 2.2060 | 1.9680 | 1.9848 | +0.9 % | +0.4 % |
| 1.5 | 0.4785 | 0.4966 | 0.4966 | 0.00 cal | 1.8244 | 1.8738 | 1.9247 | +2.7 % | |
| 2.0 | 0.3878 | 0.4966 | 0.4966 | 0.00 cal | 1.5839 | 1.7812 | 1.8316 | +2.8 % | +0.4 % |

CNα is 39.847 in both up to Mach 1.5, and +0.5 % / +3.3 % at Mach 2 / 3 in Bowshock (the nose's lift on the cylinder behind it, item 2 above; the ring-airfoil lift itself has no Mach dependence). Against OpenRocket 23.09 as shipped the CP
differs by +0.73 cal from Mach 0.8 to 1.5 and +4.4 cal at Mach 2, and Cd by -10.0 % (Mach 1.2) to +15.6 % (Mach 2); the sweep's worst Cd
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
Against them Bowshock's CP agrees to within 0.002 cal and its drag per tube to 0.05 % at every Mach number; the whole-rocket Cd differs
by +0.3 to +2.8 %, all of which except 0.4 % is the ogive-nose wave-drag difference of item 1 in the previous section (nose pressure drag,
OpenRocket against Bowshock: 0.0010 vs 0.0422 at Mach 1, 0.0378 vs 0.0470 at Mach 1.2, 0.0003 vs 0.0434 at Mach 2). Without the nose, Cd
agrees within 0.4 % at Mach 0.3, 0.9, 1.0, 1.2 and 2.0 (the Mach numbers with per-component output).

Bowshock's tube-fin model was not changed for this: the gaps are on the reference side. Its low-aspect-ratio CP hold, the 0.7 factor on the
tube's annular front face and the interstice charge are documented, with their reasoning, in `tube_fins.rs`. Raising the annulus factor
to the square-edged-fin value 1.0 would add about +5 % Cd at Mach 0.3 and +8 % at Mach 2 to this rocket, and would not move the CP.

**Flights.** OpenRocket flies this rocket on a D12-7 held by the outer body tube itself (a `motormount` on the `bodytube`). The importer
gives such a body tube a massless inner tube of its bore and length as the mount (with a warning), so the motor sits where OpenRocket
puts it (aft end of the tube plus the 6.35 mm overhang). Liftoff mass 0.076 vs 0.077 kg (+0.2 %), CG 0.4528 vs 0.4529 m; burnout
0.055 kg both. The stored simulation (1 m rod, no wind, ISA):

| metric | OpenRocket | Bowshock | Δ | Bowshock without the exhaust base-drag credit | Δ |
|---|---|---|---|---|---|
| apogee (m) | 282.9 | 288.3 | +1.9 % | 282.3 | -0.2 % |
| max velocity (m/s) | 119.4 | 122.9 | +3.0 % | 119.2 | -0.1 % |
| max Mach | 0.351 | 0.362 | +3.0 % | | |
| time to apogee (s) | 5.92 | 5.95 | +0.5 % | | |
| rail-exit velocity (m/s, OR at 2 ms step) | 18.54 | 18.58 | +0.2 % | | |
| stability off the rail (cal) | 1.883 | 1.865 | -1.0 % | | |
| ground-hit velocity (m/s) | 3.84 | 3.90 | +1.6 % | | |
| flight time (s) | 75.5 | 72.9 | -3.5 % | | |

The flight stays below Mach 0.36, where the tube fins agree (table above); the apogee and speed differences are the exhaust base-drag
credit (item 3 of the previous section), and without it both agree within 0.2 %.
