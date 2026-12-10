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
  Any other place is Custom. **Save as site…** (shown for a Custom place) names the current location and altitude and keeps it under
  **My sites**, the first group of the list, for every rocket; a row there has a pencil to rename it and a cross to delete it. My sites
  are the `[[site]]` tables of `~/.config/bowshock/sites.toml`, which you can edit by hand: `name`, `latitude`, `longitude` and
  `altitude` (m) are required; `organiser`, `waiver_ft` and `note` are optional. The list is read again each time the picker opens; a
  file that cannot be read gives no sites and is left as it is until you fix it.

  Each flight keeps a copy of the site you picked (built-in or yours) in the rocket file, and flies the altitude and location
  stored with it, so the rocket still says where it flew when you open it on another computer or the lists change. A site the
  lists do not have shows under **In this rocket**, with **Save to my sites** to keep it; a site that shares a name with a listed one
  but is somewhere else stays as stored. When a built-in site of the name the rocket carries has since moved, **Site updated: use new
  location?** offers its new place (one undo step, like picking any site). Typing another altitude or coordinates makes the flight Custom again.
  A name in the **Save as site…** prompt that is one of My sites turns the button into **Replace <name>**: the site takes the flight's
  altitude and location (its organiser, waiver and note stay). After you edit the altitude or coordinates of a flight that was at one
  of My sites, **Update <name>** does the same in one click. Built-in sites are never changed.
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

### Uncertainty bands

Under each headline number (apogee, maximum velocity, maximum Mach, and where it lands) a muted line reads `90 % range`, for example
`874–985 m`. It comes from 100 dispersed flights of the same flight, flown in the background right after the result appears, so it
shows `computing…` for a moment and never delays the result or blocks editing. Hover the line for what it varies: motor thrust (3 %),
dry mass (2 %), the aerodynamic model's own error (drag, lift and centre of pressure at each Mach, `docs/aero-calibration.md`), the
ground wind (1 m/s and 10° around the flight's own, so even a calm flight varies a little), rail tilt, each parachute's drag area
(20 %) and the altitude of an altitude deployment. The dispersed runs are centred on a motor that delivers 2.7 % less impulse than certified (the
median of published static repeat tests; the two weighed flights show 1.8 % and 2.3 %), so the band sits a little below the headline flight. It does not vary the mass the rocket really flew
at (a design file's mass is often low) or anything the model has no data for.

How far to trust the band: against the measured flights of the validation registry the same draw held 92 % of 50 apogees inside its 90 %
range and 76 % inside its 68 % range (67 % and 87 % on the 30 holdout flights; `docs/accuracy.md`, section 3). That is a wide band: its median
90 % range spans 38 % of the predicted apogee and its 68 % range 24 %, and the headline apogee itself read 10 % high on average (+10.0 %) on the
held-out flights; 62 % of the measured apogees (67 % of the held-out ones) fall below the band's median, so the band is centred high. The supersonic flights that need RASAero II's own motor curves, Proteus 6 among them, are not in that count. The landing band
is only the model's spread: no measured landing checks the descent. A result that has gone stale (the rocket or the conditions changed) shows its band faint with the rest.

In the Recovery card each canopy's descent rate (a drogue, a main) carries its own `90 % range`, for example `5.5–7.7 m/s`. It is mostly the
parachute: its drag area is varied by 20 % (one sigma), the spread of flown canopies against their stated drag coefficient that published
descent data give (Firth's 15 flights of one canopy, Knacke's `Cd` at hobby descent speeds; `docs/aero-calibration.md`, "Parachute drag"). Treat
it as **the least a descent rate can vary**: against the 13 logged main-canopy descents of the validation registry only six fell inside the 90 %
range, because a design file's mass and the canopy it states are often far from what flew (`docs/validation.md`, "Descent rate and descent time").
The `.ork` importer warns when a canopy's `Cd` is OpenRocket's `auto` (a default, not a figure for that canopy) and when a `Cd` above 1.3
is given on a nominal diameter (makers quote that on the projected area, which has about half the area).

A wide low end of the apogee range usually means some dispersed flights **lost stability**: within the model's own error of the centre
of pressure the rocket's margin at its highest Mach number goes negative and it turns over. When any did, a `Lost stability` row under
the apogee band says how many (`9 of 100 runs`), and when the flight itself turned over it reads `this flight`. Those flights are not
a spread of the design but a failure of it: the remedy is a larger margin at top speed (bigger or further aft fins, a lower top speed), not
a wider band. The margin at Mach 2 and above is the one to look at; a rocket with 2 cal on the pad can have none at Mach 2.6.

### Outside the data the model was tested against

When a flight goes where the model has little or no measured data, an *Outside the tested data* block under the results says so,
one chip per reason (hover for why), and the Rocket inspector's Health section lists the same for the default launch. These are
notices, not errors: the flight still flies and counts nothing against the rocket. The reasons are a peak Mach above 2.5, airfoil fins
above Mach 1.9, the motor's exhaust modelled at a thrust coefficient below the 5.5 its data start at (above Mach 1.2), and tube fins,
fins on pods or strap-ons, or a boattail behind fins, which no measurement covers. The limits and their sources are in one place,
`crates/bowshock-app-core/src/envelope.rs`.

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
