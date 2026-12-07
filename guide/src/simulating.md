# Simulating flights

The **Simulate** screen has the flights list and launch conditions on the left, a strip of key numbers over one big view in the
centre (**Plots**, **Map**, **3D** or **Table**), and the results on the right.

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
  and latitude and longitude, which switch on Earth rotation). The Site field is a searchable list of built-in sites grouped by state or province (type a
  name, a club, a state or its code, such as `alabama` or `AL`); each is a launch pad or range coordinate from its organiser's own pages.
  Any other place is Custom.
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
descent rate, landing, flight time, spin and its crossing of the pitch frequency, the optimum ejection delay). The **Map** view is
the ground track at full size, sharing the plots' crosshair: pointing at a result moves it to the moment it happened. Dropped
stages are flown on their own and drawn dashed from the separation; the *Separated bodies* checkbox hides them. The Recovery card
has an *Eject* row for each joint that opened: its charge, and a chip saying whether the pins hold the load the flight put on the
joint and the charge breaks them (see [Recovery](recovery.md#ejection-charge-and-shear-pins)); in the 3D replay the charge parts the
two sides.

The Map's *Run dispersion* button runs the [Monte Carlo](analyzing.md#dispersion) for the flight the map shows (the reference when
several are ticked) and draws where its landings scatter, with a 95 % ellipse for it and for each body it releases. A spinner turns
while it runs. If that flight's result is stale, it is flown again with the study, since a study is drawn only around the run it
varies.

When the flight's site has a latitude and longitude, the Map and the **3D** replay's ground show its satellite imagery: USGS
aerial imagery in the United States, Sentinel-2 cloudless by EOX elsewhere (and where USGS has none), credited under the view. The
3D ground is sharpest round the pad and coarser farther out, and turns back into the drawn farmland beyond. Tiles download in the
background and are kept on your computer, so a site you have seen also shows offline; where a tile cannot be had, the plain
ground shows instead and a line under the view says so. **Preferences > Appearance > Satellite imagery** turns it off, and
**Preferences > Storage** clears the downloaded tiles.

With a latitude and longitude the flight also lands on the site's **terrain**: everything that comes down (the rocket, dropped
stages, released bodies, every dispersion run) lands where it meets the ground, so a landing on a hillside comes sooner and nearer,
one into a valley later and farther. Altitudes stay measured from the pad: apogee, the wind profile and altitude deployments (as
in OpenRocket). The elevation comes from the AWS Terrain Tiles (USGS 3DEP in the United States, SRTM and others elsewhere),
downloaded and kept like the imagery, out to 64 km from the pad. The 3D replay draws the same ground, with the imagery on it, and
its pieces come to rest on it. Until a site's terrain has arrived its flights fly over flat ground and the result says *flat
ground*; when it arrives they go stale, to be run again. **From terrain**, under Site altitude, sets the site altitude to the
terrain's height at the pad. **Preferences > Appearance > Terrain** turns it off. The Map does not shade the terrain.

## What the flight model is

Barrowman aerodynamics with a component drag build-up, thrust from the motor's curve, and by default a rigid body with pitch, yaw
and roll dynamics (a 3-DOF point mass is available in the library), integrated with RK4. Descent is under the deployed
canopies' drag area. See [Recovery](recovery.md) for what is not modelled yet.
