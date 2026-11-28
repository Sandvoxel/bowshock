# Simulating flights

The **Simulate** screen has the flights list and launch conditions on the left, linked plots and an events strip in the centre, and
results with a ground track on the right.

## Flights

A **flight** is a stored scenario: a name, a motor choice and launch conditions. Flights are saved in the `.bowshock` document
(a new document has one, `Nominal`). Results are never saved; they are re-flown. A flight is flown against the rocket as it is when
you press Run, and a result whose rocket or conditions have changed since is drawn faint (stale) until it is run again.

* **Run all** (the top bar's Simulate button, or **F5**) flies every flight on worker threads and shows each result as it lands.
  **Run selected** flies only the flights selected for editing.
* Click a flight to select it, **Cmd/Ctrl-click** toggles one and **Shift-click** selects a range (**Cmd/Ctrl+A** selects all). With
  several selected, the Conditions panel edits all of them at once: fields they agree on show the value, the others show a dash,
  and an edit sets that field on every selected flight as one undo step.
* **Compare**: tick up to four flights to overlay them on every plot and turn the results into a comparison against the reference.
  A button flies every motor configuration of the rocket and compares them.

## Conditions

* **Motor**: any configuration of the rocket, or a motor you pick.
* **Launch**: launch angle, rail length, delay, a **Pad** or **Air start** (start altitude and speed), and the **Site** (altitude,
  and latitude and longitude, which switch on Earth rotation). Built-in sites are FAR (Mojave, CA), Spaceport America (NM) and the
  Black Rock Desert (NV).
* **Atmosphere**: ISA 1976 at the site altitude with a ground-temperature offset (the Temperature field), and a landing **field
  radius** to judge landings against.
* **Wind**: a constant ground wind (speed and the direction it blows from), a **wind profile** of layers by altitude (add levels by
  hand, or fill them with a power law), and **Turbulence** (Off, Low, Med, High gusts).
* **Wind forecast**: for a site with a location, **Fetch** loads the hourly forecast from the Open-Meteo API (no key; data under
  CC BY 4.0) for a launch date and hour: the 10 m wind as the ground wind, the winds on 14 pressure levels (about 1000 down to
  200 hPa) as the profile, and optionally the 2 m temperature. Besides this and the ThrustCurve.org motor search and downloads (and, with CFD, remote
  compute over SSH), the app works offline.
* **Drag**: **Extended** (the Analyze engineering model) or, when CFD is switched on, **CFD table** (a solved table stored in the
  document).

## Reading a result

Every quantity a flight records is a plot source (position, velocity, acceleration, aerodynamics, forces, mass and balance,
atmosphere, recovery). Each panel's title opens a searchable menu of them; *+ series* overlays another source of the same unit;
panels can be added, removed and moved. Layout presets are Flight profile, Aerodynamics, Forces, Stability, Roll and Custom; the
layout is stored in the document. Drag a band on a plot to zoom (**Enter** zooms, **Esc** steps back).

The right panel has the numbers (apogee, time to apogee, maximum velocity, Mach and acceleration, rail exit, stability off the rail,
descent rate, landing, flight time, spin and its crossing of the pitch frequency, the optimum ejection delay) with a *Run dispersion*
button (the [Monte Carlo](analyzing.md#dispersion)), and a ground track that shares the plots' crosshair: pointing at a result moves it to the moment it happened. Dropped stages
are flown on their own and drawn dashed from the separation; the *Dropped stages* checkbox hides them.

## What the flight model is

Barrowman aerodynamics with a component drag build-up, thrust from the motor's curve, and by default a rigid body with pitch, yaw
and roll dynamics (a 3-DOF point mass is available in the library), integrated with RK4. Descent is under the deployed
canopies' drag area. See [Recovery](recovery.md) for what is not modelled yet.
