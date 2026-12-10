# Analysis

The **Analyze** screen has the analyses list, the method and conditions on the left, linked plots in the centre and the values at
the cursor on the right. A change to the rocket, the analysis, the method or a condition recomputes in the background; the plots
share one crosshair.

## The analyses

| Analysis | Shows | Notes |
| --- | --- | --- |
| **Aerodynamics** | static margin, CP and CG, drag against Mach | the margin uses the liftoff CG, or the burnout CG with the *burnout* option |
| **Stability** | static margin, CP and CG, normal force against angle of attack | at one fixed Mach; the largest angle is a condition |
| **Drag breakdown** | drag against Mach, stacked by source: skin friction, pressure, base, fins (and the rest) | |
| **Altitude** | Cd power-off and power-on, normal force slope CNα and the CP against Mach, one curve per altitude | the Reynolds number changes between the curves; see below |
| **Fin flutter** | the flutter margin along the flight | Martin (NACA TN 4197) in the form of Bennett (2023), for each fin set's own stock; the lowest ratio decides. The inspector's flutter chip uses the same numbers |
| **Dispersion** | landing scatter and apogee spread of a Monte Carlo of flights | see below |

## Method

| Method | What it is |
| --- | --- |
| **Barrowman** | Barrowman (1967) linear normal force and CP at zero angle of attack, with a component drag build-up (Niskanen 2009); the angle of attack is ignored |
| **Extended** | Barrowman plus body lift and induced drag at the set angle of attack |
| **CFD table** | a solved table (experimental; needs a build with `--features cfd` and Preferences > Experimental > CFD): see [CFD](cfd.md) |

## Conditions

The Mach range of the sweeps, the angle of attack, the altitude (it sets the Reynolds number), the fixed Mach and largest angle of
the angle sweep, the burnout-CG option, and a **finish** that overrides every part's surface finish (As built, Rough, Unfinished,
Regular paint, Smooth paint, Polished, each with its roughness in micrometres).

## Altitude

The Reynolds number of the flow over the rocket falls as it climbs, and the aerodynamic coefficients move with it. **Altitude**
draws the same Mach sweep at 0, 3, 6, 9 and 12 km above sea level in the standard atmosphere, and at the launch site of the selected
flight (dashed) when its air differs from the standard day, so you can see what altitude does to each quantity without flying.
Each plot is a family of curves, one per altitude, coloured from cyan at the ground to magenta at 12 km; the *At cursor* panel lists
every altitude's value at the crosshair, with the same colours, and the `i` beside *what changes with altitude* says what moves.
The panels are:

- **Drag coefficient Cd**, power-off: the whole base is open to the wake.
- **Cd with the motor burning**, power-on, at the first stage's average thrust (impulse over burn time) into the static pressure at that
  altitude, with the jet's base drag from Moore and Hymer's correlation (NSWCDD/TR-00/67, 2001; used from Mach 1.2, half the power-off base drag below Mach 0.9). It appears when the
  first stage has a motor in the active configuration.
- **Normal force slope CNα** and the **centre of pressure**, measured from the nose tip.

Only the Reynolds number differs between the curves, so only what depends on it moves. On a smooth finish the skin friction
coefficient rises as the Reynolds number falls (roughly as Re^-0.17 over these Reynolds numbers, between the turbulent power law's
-0.2 and the flatter log laws), so Cd is higher aloft. A rough or painted finish is limited by its roughness, not by the Reynolds
number: its friction stays put and Cd is nearly flat, so set the **finish** to *Polished* to see the effect at its largest. The wave
drag, CNα and CP are Mach effects, and below Mach 1 their curves sit on top of one another. The Method is Extended's (Barrowman has
no Reynolds number, and a CFD table is solved at one altitude), and the Mach range, angle of attack and finish are the conditions.

*Export > CSV* (or *Table*) writes the Mach × altitude table: one row per Mach number and configuration, and a column per altitude
for each of **Cd power-off**, **Cd power-on** (when the motor is known), **CNa** and **Xcp**, headed like `Cd power-off @ 3000 m`
(the launch site as `site 120 m`). The altitude in the headings follows the unit chosen for altitudes in Preferences.

## Comparing

*Compare* overlays another method, or a CSV exported from another tool: OpenRocket (its simulation export, or its drag and
stability lookup tables) and RASAero II (its Aero Plots CSV export). Columns are found by header name and unit suffixes are
honoured; a delimiter of comma, semicolon or tab is detected. The measured differences against OpenRocket are in
[docs/openrocket-comparison.md](https://github.com/Sandvoxel/bowshock/blob/main/docs/openrocket-comparison.md), and against RASAero II in
[docs/rasaero-comparison.md](https://github.com/Sandvoxel/bowshock/blob/main/docs/rasaero-comparison.md). *Export > RASAero .CDX1* writes the
rocket as a RASAero II file, so the same rocket can be run in both.

## Dispersion

A Monte Carlo of **50, 100 or 200** flights of the current configuration around a mean wind (a condition). Each run draws a wind
speed (1 m/s standard deviation), wind direction (10 degrees), launch rail tilt (1 degree), thrust (3 %), drag coefficient (5 %)
and dry mass (2 %). The results are the landing scatter and the apogee, maximum speed and flight-time spreads. The one-sigma
values are fixed in the app (the library's `Dispersion` type takes any). Each canopy's drag area is also drawn (20 %, sized from published
descent data: `docs/aero-calibration.md`, "Parachute drag"); the shape of the wind profile is not varied yet; see
[docs/research/descent-and-drift.md](https://github.com/Sandvoxel/bowshock/blob/main/docs/research/descent-and-drift.md).

The Simulate screen has a *Run dispersion* button that runs a Monte Carlo for a flight from there.
