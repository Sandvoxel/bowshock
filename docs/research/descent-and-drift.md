# Descent, recovery and drift: research assessment and improvement plan

Date: 2026-11-28. Scope: the descent / recovery / drift part of Bowshock's flight simulation, against OpenRocket and the
literature. No source was changed for this report.

## TL;DR

* **The user feedback is supported, but mostly by documentation and source code, not by published flight comparisons.**
  OpenRocket's own technical documentation says the descent is a 3-DOF point mass whose whole drag is the recovery device,
  with a default parachute Cd of 0.8 and, until release 24.12, one wind speed and direction at every altitude [1][3][4]. Its
  only published descent validation is two small model flights (descent-speed errors of 7 % and 13 %) [1]. No peer-reviewed,
  multi-flight comparison of predicted and measured landing position was found for OpenRocket, RockSim or RASAero.
* **Landing-position error is dominated by the wind, then by the descent rate (Cd·S and mass), then by what the rocket does
  between apogee and main deployment.** Inflation dynamics, apparent mass and canopy oscillation are small for drift.
  * Wind profile: a constant "ground wind" under-states the layer-mean wind of a 1 km descent by roughly 1.7× (1/7 power law,
    own arithmetic), and typical boundary-layer veer of 15-40° [19] adds a cross-track error of roughly 0.3-0.65 × drift.
  * Forecast winds: replaying 2,900 radiosonde tracks against NWP analyses gave drift errors of about 250 m at 3 minutes of
    flight, growing roughly as the square root of time [16]. That is the floor a forecast-driven predictor can reach.
  * Descent rate: vendor Cd·S is uncertain by about ±20 % (the vendor's own figure [10]), so ±10 % in descent rate and drift;
    informal flight-data analyses suggest 25-45 % errors for unvalidated ratings [12].
* **Bowshock already has the hard parts** (multi-level wind, an Open-Meteo forecast fetch, density-dependent descent rate,
  RK4 at 20 ms, dropped-stage branches, a 100-run dispersion study with a 95 % ellipse). What it lacks is listed in section 1.3;
  the three biggest gaps are: no drag from the airframe under a canopy, no model of the separated (drogueless) descent, and a
  dispersion study that varies neither the canopy Cd nor the wind profile's shape.
* **Top recommendations** (section 5): (1) descent-phase uncertainty in the dispersion study, with chute Cd, deployment and
  correlated wind-profile errors; (2) airframe drag under drogue and a separated-sections descent mode; (3) wind profile done
  properly (10 m reference, surface-layer law, forecast model choice, time interpolation, sounding import); (4) a canopy
  library with reference-area handling and Cd fitted from a flight log; (5) a flight-log overlay (altimeter/GPS) so users can
  see and correct the error themselves.

Evidence tags used below: **[V]** read at the source by the research pass; **[S]** seen only as a search-result snippet or
through a secondary source; **[R]** standard-reference recollection not re-read; **[A]** anecdotal (forum); **[own]** arithmetic
done for this report. Knacke's manual and the Ewing/Bixby/Knacke guide could not be fetched (DTIC refused automated access), so
every number attributed to them here is [S] or [R] and should be checked against the PDFs before it is put in code.

---

## 1. What Bowshock does today

### 1.1 Descent and recovery

| Aspect | What the code does | Where |
|---|---|---|
| Equations under a canopy | Point mass (3-DOF); attitude follows the relative wind; body rate zeroed at deployment. RK4. | `crates/bowshock-sim/src/flight/dynamics.rs` (`point_eval`), `flight/run.rs` |
| Canopy drag | `0.5 ρ v² · Σ CdA` over deployed devices, along the air-relative velocity. | `dynamics.rs` `point_eval` |
| Airframe drag under a canopy | Faded out as the canopies fill: weight `1 − open/full`. Once every canopy is full, the airframe contributes nothing, also under a small drogue. | `dynamics.rs` `point_eval` |
| Parachute CdA | `cd · π d² / 4` on the flat diameter; default `cd = 0.8`. Line count, line length and materials feed mass only. | `crates/bowshock-sim/src/from_model.rs` (`recovery`), `crates/bowshock-model/src/internal.rs` |
| Streamer CdA | `cd · length · width`, constant `cd` (default 0.4 in the kit; an `.ork` streamer without an explicit Cd appears to import as 0.8, see 1.3). | `from_model.rs`, `crates/bowshock-model/src/ork/builder/internal.rs` |
| Inflation | Drag area grows as `CdA·τ²` over `t = 8 D / v`, clamped to 0.2-1.5 s, `D` from CdA at Cd 0.75. No opening load is reported. | `flight/mod.rs` (`Chute`) |
| Deployment triggers | Apogee, altitude on descent, motor ejection, time from launch, air speed below, tilt above; each with a delay. | `flight/input.rs` (`Deploy`), `internal.rs` (`DeployEvent`) |
| Before a device opens | The intact rocket flies as a rigid body (or point mass): it arcs over and comes down nose first. There is no "separated at apogee, no canopy" state. | `flight/run.rs` |
| Dropped stages | Each is flown as a branch from the separation state with its own mass, aero and devices; an unstable booster tumbles through the rigid-body model. | `flight/branch.rs` |
| Atmosphere | ISA 1976 with a constant temperature offset from the site's ground temperature; density falls with altitude, so descent rate rises aloft. No humidity; no forecast pressure or temperature profile. | `crates/bowshock-sim/src/atmosphere.rs` |
| Earth | Flat by default; with a latitude, WGS 84 normal gravity and Coriolis. Landing is at the site's altitude: no terrain. | `flight/mod.rs`, `dynamics.rs` |
| Step | 5 ms during inflation, 20 ms under a full canopy. | `flight/run.rs`, `flight/branch.rs` |

### 1.2 Wind, gusts and dispersion

| Aspect | What the code does | Where |
|---|---|---|
| Mean wind | Ground wind at 0 m plus optional levels; east/north components interpolated linearly, held above the top level. | `flight/input.rs` (`wind_in`, `Launch::wind_profile`) |
| Profile sources | Manual table; a 1/7 power-law preset (10 m reference, levels at 50 m to 5 km); Open-Meteo forecast for one hour at the site (10 m wind as the ground wind, 14 pressure levels 1000-200 hPa at their geopotential height). No model is selected in the request, and nothing varies in time or horizontally during the flight. | `crates/bowshock/src/simulate/left.rs`, `crates/bowshock/src/simulate/forecast.rs` |
| Gusts | Ornstein-Uhlenbeck, time constant 1.5 s, σ = 5/10/20 % of the local mean wind, vertical component halved; one seed per flight. | `flight/run.rs`, `flight/input.rs` (`Turbulence`) |
| Dispersion study | 100 runs. 1σ: wind speed `0.25·u + 0.3 m/s`, direction 10°, rail 1°, impulse 3 %, drag 5 %, dry mass 2 %. A wind profile is scaled and turned as a whole. Output: scatter, 95 % ellipse, count outside the field radius, CEP. | `crates/bowshock-sim/src/analysis.rs` (`monte_carlo`), `crates/bowshock/src/simulate/flight.rs` (`tolerances`), `simulate/results.rs` |

### 1.3 What it ignores (the gaps)

1. **Airframe drag under a canopy.** With a small drogue, or a streamer, the tumbling or hanging airframe is a large part of the
   drag. Ignoring it over-predicts the drogue descent rate. One NASA Student Launch post-launch report shows the pattern:
   drogue rate predicted 159.8 ft/s, measured 95 ft/s [S][13].
2. **Separated, canopy-less descent.** Dual deploy without a drogue ("drogueless"), or a failed main, comes down as two tethered
   sections in a flat spin. Bowshock flies it as an intact rocket nose first, which is far faster and lands somewhere else.
3. **The dispersion study does not vary the descent.** `Tweaks.cd` scales airframe drag only, which is faded out under a
   canopy; the canopy CdA, the deployment altitude or delay, and a failed or late deployment are never varied. The landing
   ellipse is therefore driven by ascent and by a single wind scale factor.
4. **Wind-profile uncertainty has one degree of freedom.** Every level is scaled and turned together. Real forecast error is
   correlated over height but not perfectly [22], and it is what produces the cross-wind width of real landing ellipses.
5. **The 10 m wind is placed at 0 m**, and the profile is linear from there to the first level. A surface-layer law (log or
   power) between the ground and the first level is not applied to manual ground winds unless the preset is used.
6. **Forecast handling.** One hour, one point, "best match" model; no interpolation in time; no statement of the forecast's
   age or expected error; no import of a sounding or a pilot-balloon table.
7. **Canopy data.** One Cd per device on the flat-diameter area. Vendors quote Cd on different reference areas (a 2× trap, see
   3.1); Cd depends on canopy loading; there is no way to fit Cd from a flight.
8. **Streamers.** A constant Cd. OpenRocket uses a fitted law, `Cd·A = 0.034·(l + 1 m)·w` with a material-density
   correction [V][1], which for a 1 m streamer is Cd ≈ 0.07 on `l·w` [own]. The `.ork` import takes 0.8 when the file has no
   explicit Cd (`ork/builder/internal.rs`, the `unwrap_or(0.8)` on the streamer branch). If OpenRocket leaves an automatic
   streamer Cd out of the file, the imported streamer has roughly ten times the drag OpenRocket flies. This was read from
   the source, not tested: worth confirming with an `.ork` that has an automatic streamer.
9. **Not modelled, and mostly not worth modelling for drift** (section 4): canopy glide and oscillation, apparent mass,
   line stretch and snatch, terrain.
10. **Branches are not in the dispersion study**: boosters and other dropped stages get no landing scatter.

Bowshock's own comparison with OpenRocket (`docs/openrocket-comparison.md`) already notes that the remaining flight-time
differences (up to +5 %) are in canopy opening and descent rate.

---

## 2. OpenRocket's descent model and its documented limits

### 2.1 What the documentation says [V][1][2]

Niskanen's technical documentation (v13.05, 2013; the 2009 thesis has the same text in section 4.2.5):

* "When a parachute is deployed the rocket typically splits in half, and it is no longer practical to compute the orientation
  of the rocket. Therefore at this point the simulation changes to a simpler, three degree of freedom simulation, where only
  the position of the rocket is computed."
* "The entire drag coefficient of the rocket is assumed to come from the deployed recovery devices."
* "For parachutes the drag coefficient is by default 0.8 ... with the reference area being the area of the parachute" (the
  source cited is Hoerner's *Fluid-Dynamic Drag*).
* Streamers: an empirical fit to Niskanen's own wind-tunnel tests, validated to "relative errors in the range of 12-27 %";
  "a 25 % error in the normalized force coefficient translates to a 10-15 % error in the rocket's descent velocity."
* Tumbling boosters (added 2013): drop tests gave Cd 1.42 for fins and 0.56 for the body tube on profile area; "predicted
  terminal velocities varied between 3 %...14 % from the measured values."
* Wind: "The average wind speed is assumed to be constant with altitude and in a constant direction." "Different layers of air
  may have different wind velocities and directions. Modeling such complex patterns is beyond the scope of this project."
  Turbulence is pink noise with a 1/f^(5/3) spectrum.
* Validation (section 6.1): two flights of a small model on B4-4 and C6-3 motors; "The error in the descent speeds are 7 % and
  13 % respectively." There is no drift or landing-position validation in either document.

The documentation does not contain a sentence saying the recovery simulation is inaccurate; the limits are stated as
modelling scope, as quoted.

### 2.2 What the source does [V][3][4]

Read on the `unstable` branch on 2026-11-28:

* `BasicLandingStepper`: drag is the sum of `count·Cd·area` over deployed devices only; no airframe drag, attitude, lift or
  glide. Integration is explicit Euler with a recovery step of up to 0.5 s, shortened by an acceleration and jerk rule.
* Deployment is instantaneous. Open issue #1987: "OpenRocket currently calculates a worst-case snatch force which assumes
  that the recovery device opens instantaneously" [5]. Open issue #3435 lists parachute filling among effects where
  "OpenRocket models none of them" [6].
* `Parachute.java`: `DEFAULT_CD = 0.8`, with the comment `// TODO: HIGH: Better parachute CD estimate?`.
* Separated stages are simulated as their own branches (since 13.05). The two halves of a rocket under one canopy are not
  separate bodies.
* Multi-level wind arrived in 24.12: "Enter wind speed and direction at arbitrary set of altitudes for simulation" and "CSV
  Wind Data Import"; the velocity vector is interpolated linearly between levels. Before that the code's own comment was
  "The simulated wind is unaffected by the altitude." A Monte Carlo landing-dispersion feature is in the unreleased notes.
* Geodetic landing coordinates (flat, spherical, WGS 84) and Coriolis exist since 1.1.9.

### 2.3 User reports [A]

These are forum threads seen as search snippets (the forum refused automated fetches); treat them as anecdote.

* "Can you get info on how far a rocket will drift in OpenRocket?" [7]: drift is a "ballpark", better once descent rates are
  tuned to the real rocket.
* "Openrocket Sims vs Real Flights" [8]: with Open-Meteo winds entered, the simulated drift was shorter than the flight.
* "OpenRocket and Sphereachute Chute Data discrepancy" and "Hang Time Charts" [9]: users back-fit Cd (0.7 to 1.2) or Cd·A from
  altimeter descent times.
* What people use instead: David Snyder's GPS DriftCast, which pulls winds-aloft forecasts and can account for
  weathercocking [V via 14]; browser tools on Open-Meteo winds; and the hand rule drift = wind × descent time.

### 2.4 Published comparisons

* Niskanen: descent speed within 7 % and 13 % on two flights [V][1].
* Caballes et al. 2021 [V][15]: one flight with a Featherweight GPS tracker; the paper reports the simulated and measured
  lateral distance as both 840 ft. One flight, simulated at two wind settings, low rigour: weak evidence.
* RIT, IREC 2025 [V][16]: "The stable release of OpenRocket ... (23.09) does not have the ability to describe pressure,
  temperature, and wind vector profiles." The team added profiles externally. Its radiosonde replay result is in 3.4.
* Box, Bishop & Hunt 2011 [V][22] (Cambridge Rocketry Simulator, not OpenRocket): one validation flight; landing predicted at
  (135, 936) m, measured at (71, 1042) m, a 125 m miss inside the 1σ ellipse. The authors say one flight "can tell us nothing"
  about whether the uncertainty estimate is right.
* RocketPy (Ceotto et al. 2021) [17]: apogee errors of 0.45 % and −0.75 % are quoted in the project README [V]; no
  predicted-versus-measured landing number could be verified (the journal paper was not obtained).

**Assessment.** The claim "OpenRocket's descent is lacking and people do not rely on it for drift" is well supported as a
statement about the model (documentation and code) and as user sentiment (anecdotal). It is not supported by a published
error statistic, because nobody appears to have published one. That absence is itself an opportunity: a simulator that
publishes its own predicted-versus-GPS record would be the first.

---

## 3. Literature

### 3.1 Steady descent and canopy drag

* Terminal velocity: `v = sqrt(2 m g / (ρ Cd S))` [R]. So `v ∝ ρ^(-1/2)`: at 3 km ISA the same canopy falls 1.16× faster than at
  sea level, at 10 km 1.72× [own]. A ±15 K temperature change moves v by about ±2.5 %; humidity by under 1 % [own], which
  agrees with Niskanen's "less than 1 %" [1]. Bowshock already has the altitude dependence.
* Canopy Cd on nominal (cloth) area, Knacke Table 5-1 [S/R][18]: flat circular 0.75-0.80; conical 0.75-0.90; hemispherical
  0.62-0.77; cross 0.60-0.85; annular 0.85-0.95. Check against the manual before use.
* **Cd rises as canopy loading falls.** Secondary readings of Knacke's figures [S][11] give, for flat circular models, about
  0.91-0.97 at 15 ft/s against 0.79-0.82 at 25-30 ft/s; Knacke attributes the rise to "the change from oscillation to glide".
  Nakka [V][20] quotes full-size data on projected area of 1.26 restrained, 1.60 oscillating, 2.40 gliding, and notes that
  drop tests can show much higher Cd than wind tunnels because of gliding. The practical point: the same canopy has a
  different effective Cd under a light rocket than under a heavy one, by 10-20 %.
* **Reference area is a 2× trap.** Knacke uses cloth area S0; Fruity Chutes and Nakka's elliptical figures use projected
  area [S][10][V][21]. A hemisphere has S0 = 2·Sp, so Cd 1.5 on projected area is about 0.75 on cloth area [own].
* Suspension lines: lines of 0.6·D0 give about 0.80-0.88 of the drag of 1.0·D0 lines [S][11]. Forebody wake costs roughly
  5-20 % depending on trailing distance [R][18].
* **How uncertain is a vendor Cd?** Fruity Chutes states 1.5 (elliptical) and 2.2 (Iris Ultra) and says conditions "can cause
  the Cd to vary by up to 20 %" [S][10]. An informal, unreviewed analysis of 25 Student Launch flights [V page, not its
  sources][12] found measured/rated Cd·S of 0.90-1.50 for one canopy family and 0.54-0.85 for two others, and design masses
  20-27 % below weighed mass. No wind-tunnel test of commercial hobby canopies was found. **A defensible prior is ±20 % (1σ)
  on Cd·S for a canopy with data, ±30-45 % for an unvalidated rating**; mass error adds to it.

### 3.2 Inflation and opening loads

* Fill time: `t_f = n·D0 / v` with n about 8 for ribbon canopies [R][18]; Nakka, quoting Knacke, gives `t_f = n·D0 / v^0.85`
  (ft, ft/s) with n = 4.0 for standard and 2.5 for low-porosity solid cloth [V][21].
* Opening force: `F = q·(CdS)·Cx·X1`; Cx at infinite mass about 1.7 flat circular, 1.6 ellipsoidal, 1.2 cross [V via 21];
  X1 is Pflanz's reduction factor against the ballistic parameter, about 0.2 in Nakka's hobby example (strongly finite mass).
  Potvin's form: `F_max = ½ ρ V² (S·Cd)·Ck`, Ck a function of the mass ratio [V via 23][24]. Wolf 1974 [25] and Ludtke 1986
  [26] are the standard simplified inflation models.
* **For drift this is negligible**: a 2 m canopy opening at 25 m/s fills in 0.3-0.6 s and 8-16 m of altitude [own], under 1 %
  of a 300 m main descent. It matters for loads (shock cord, bulkhead, zipper), which is a separate feature.

### 3.3 Apparent mass, oscillation and glide

* Apparent mass is of the order of the air enclosed by the canopy [R]. At steady descent the acceleration is zero, so it does
  not change terminal velocity; it matters for opening load and pendulum frequency.
* Stability models: White & Wolf 1968 [27], Tory & Ayres 1977 [28], Doherr & Schilling 1992 [29], Cockrell AGARD-AG-295 [30].
  Typical oscillation: ±10-40° for solid flat circular, a few degrees for cross, ribbon and annular canopies [R][18].
* No verified glide ratio for round hobby canopies was found. An unstable solid canopy trims at an angle of attack and
  glides in a wandering direction, so it adds zero-mean scatter and raises effective Cd (3.1); it does not bias drift.

### 3.4 Wind

* **Profile shape.** Power law `u(z) = u_ref (z/z_ref)^α`, α ≈ 1/7 for neutral open terrain, about 0.11 over water [V via
  31][32]; α runs from under 0.1 (unstable) to above 0.35 (stable, rough) [R]. MIL-F-8785C log law:
  `u = W20·ln(h/z0)/ln(20/z0)` for 3 ft < h < 1000 ft [V via 33].
* **How wrong is a constant ground wind?** With α = 1/7, u(300 m) = 1.63 and u(1 km) = 1.93 × the 10 m wind; the mean over a
  constant-rate descent from 1 km is about 1.7× [own]. Above the boundary layer no surface law holds and forecast or
  sounding winds are needed. At night the ratio can be several times larger [R].
* **Veer.** A radiosonde climatology of 800+ stations finds the turning of wind through the boundary layer increases with
  wind speed and decreases with boundary-layer depth, and that models under-predict it [V abstract][34]; typical values are
  15-40° [S][19]. A 20-40° direction error is a cross-track miss of 0.35-0.65 × drift [own].
* **Forecast accuracy.**
  * RIT's replay of 2,900 radiosonde tracks (CONUS, June 2024) against GFS, NAM and HRRR [V][16]: "Up to a 24 hours of lead
    time, the wind vector bias is not significant, and the prediction error follows the characteristic of a random walk";
    "the 3 km NAM analysis predicted drift to within 250 m at a 3-minute flight time, growing with an approximately
    square-root relationship with time"; GFS gave the best forecasts and model choice mattered more than grid spacing. 250 m
    in 180 s is an effective mean-wind error of about 1.4 m/s [own].
  * HRRR against radiosondes [V][35]: low-level wind bias within about ±1 m/s out to 24 h; sonde winds themselves are
    unreliable below about 250 m.
  * RAP 6-h forecasts [V][36]: RMS vector errors 0.3-0.5 m/s lower than the model it replaced; absolute values of a few m/s at
    low levels [R].
* **Balloon and payload landing prediction**, the closest well-measured analogue:
  * Tawhiri (CUSF predictor) integrates GFS winds with a constant ascent rate and a descent at terminal velocity from a given
    sea-level descent rate [V][37].
  * Sirks et al. 2020 [V][38], 26-30 stratospheric parachute drops with GFS winds: uncertainty model
    `σ² = σ0² + h·d² + k·t_future²` with σ0 = 1.77 km, h = 3.1e-4, k = 3.6e-3 km²/h²; nearest-neighbour instead of interpolated
    winds "degrades the accuracy ... by 28 % (4 % from spatial interpolation and 23 % from temporal interpolation)"; the GFS
    ensemble spread was smaller than the other error sources; predicted descent speeds were 10-20 % low at low altitude.
  * Sirks et al. 2023 [V][39]: a 61 km drift predicted to σ ≈ 2 km, actual misses about 2.1-2.2 km (roughly 3.5 % of drift).
  * Sóbester et al. 2014 [40] is the standard Monte Carlo balloon model; its error figures could not be retrieved.
* **Turbulence.** Dryden / von Kármán (MIL-F-8785C, MIL-HDBK-1797) below 1000 ft: `σ_w = 0.1·W20`,
  `σ_u/σ_w = 1/(0.177 + 0.000823 h)^0.4`, `L_u = h/(0.177 + 0.000823 h)^1.2` (h in ft); L = 1750 ft above 2000 ft [V via 41][42].
  No published figure for its effect on parachute drift was found. A random-walk estimate, `σ_x ≈ σ_u·sqrt(2·T_L·T)` with
  `T_L = L/U`, gives about 140 m for σ_u = 1.5 m/s, L = 300 m, U = 8 m/s, T = 120 s, against 180 m and growing linearly for a
  1.5 m/s error in the mean wind [own]. Turbulence is second order, not negligible for short descents, and its time scale
  under a canopy is tens of seconds, far longer than Bowshock's 1.5 s gust constant.

### 3.5 Dispersion and impact prediction

* Sounding rockets are aimed by wind weighting from pilot-balloon and radiosonde winds taken shortly before launch
  (James & Harris 1961 [V][43]; NASA Sounding Rocket Program Handbook [V][44]). The handbook gives a guided vehicle a 3σ
  impact dispersion of 7.5 % of apogee, "an improvement over unguided rockets by a factor of 5-10". FAA guidance combines
  per-parameter 3σ dispersions by root-sum-square [S][45].
* Box, Bishop & Hunt 2011 [V][22] is the most relevant method paper: wind-forecast error is sampled as whole, height-correlated
  profiles (a Gaussian process fitted to five years of forecast-minus-measured differences), with multiplicative noise on the
  aerodynamic coefficients and σ = 0.1 on parachute Cd. Parachute Cd uncertainty stretches the landing ellipse along the wind;
  wind-direction error widens it.
* RocketPy [V][17] ships Monte Carlo with landing ellipses and GFS input.
* No study with a quantified variance split (wind versus Cd versus launch angle) was found; one 2025 conference paper calls
  wind "most significant" [S].

### 3.6 Rules people design to

NASA Student Launch 2022 handbook [V][46]: landing kinetic energy at most 75 ft-lbf per section; recovery area "limited to a
2,500 ft. radius from the launch pads"; descent time "limited to 90 seconds (apogee to touch down)"; drift to be calculated
for 0, 5, 10, 15 and 20 mph "with the assumption that apogee is reached directly above the launch pad", then checked with a
second method. The hand calculation, drift = wind × descent time, ignores shear, veer, the upwind apogee offset from
weathercocking (which partly cancels drift) and the faster descent aloft [own].

Dual deploy cuts drift by cutting time aloft: from 1,500 m, a single 5 m/s canopy takes 300 s; a 25 m/s drogue to 200 m and a
5 m/s main take about 92 s, 3.3× less [own].

---

## 4. What matters for drift, ranked

Worked case for scale: apogee 1,500 m, 8 m/s wind aloft, dual deploy (25 m/s to 200 m, then 5 m/s), about 92 s of descent and
about 700 m of drift. Magnitudes are [own] unless a source is given.

| Rank | Effect | Typical landing error if ignored or wrong | Support |
|---|---|---|---|
| 1 | Mean wind profile: speed aloft versus ground wind | 40-70 % of drift (constant ground wind versus real profile) | Power/log laws [31][33]; well supported |
| 2 | Wind direction with height (veer) and forecast error | Cross-track 0.3-0.65 × drift without a profile; with a good forecast, a floor near 250 m at 3 min growing as √t | [34][19]; [16] is a conference abstract, large sample |
| 3 | Descent rate: Cd·S, reference area, real mass | ±10 % of drift for ±20 % Cd·S; 2× if the reference area is confused | Vendor statement [10]; informal data [12]; moderate |
| 4 | Drogue-phase and drogueless descent rate (airframe drag, flat spin) | Drogue phase is about half the descent time in the worked case; a 40 % rate error there is about 20 % of drift | One report [13]; flyer experience [A]; weak but large |
| 5 | Deployment events: altitude, late or failed main, apogee detection | A main at apogee instead of 200 m is 3× the drift; a failed main lands short | Arithmetic; no dataset |
| 6 | Apogee position (weathercocking, rail angle) | 5-15 % of apogee altitude upwind | Ascent model; already in Bowshock |
| 7 | Turbulence under the canopy | About 100-150 m random, zero mean | Own estimate from Dryden scales [41] |
| 8 | Canopy glide and oscillation | Tens of metres of scatter; shows up as higher Cd | Qualitative [18][20] |
| 9 | Air density (temperature profile, humidity) | 1-3 % of descent rate | [1], arithmetic |
| 10 | Inflation time, apparent mass | Under 1 % | Arithmetic from [21] |
| 11 | Coriolis, geodetic effects | Metres | Already in Bowshock |

**Overkill for drift**: multi-body canopy dynamics (6- to 9-DOF parachute-payload models), fluid-structure inflation, apparent
mass tensors, a von Kármán turbulence field in three dimensions, terrain-following winds. Inflation and opening-load models
are worth having for structural checks, not for landing position.

---

## 5. Improvement plan for Bowshock

Effort: S is days, M is one to two weeks, L is longer. Ordered by accuracy gained per effort.

### P1. Put the descent into the dispersion study (S-M)

* **Model.** Add to `Dispersion`/`Tweaks`: canopy CdA scale per device (log-normal, σ 0.10 for a fitted canopy, 0.20 default,
  0.35 for "unknown"); deployment-altitude error (σ about 10-15 m for barometric altimeters) and delay error (motor ejection
  delay ±10-20 %); optional failure cases with stated probabilities (main fails: drogue only; no deployment: ballistic). Mass
  already varies. Report failure cases separately, not inside the ellipse.
* **Basis.** Box, Bishop & Hunt use σ = 0.1 on chute Cd [22]; vendor ±20 % [10]; informal flight data [12].
* **Also.** Run the branches in the study so boosters get landing scatter.
* **Gain.** The ellipse gains its along-wind length; today that term is absent.
* **Validate.** For a pure-drift case the ellipse's along-wind σ must equal `drift × σ_CdA / 2` analytically.

### P2. Airframe drag under drogue, and a separated-descent mode (M)

* **Model.** Under a canopy, keep an airframe drag area instead of fading it to zero: `CdA_body` = crossflow drag of the
  sections on their side-on area. OpenRocket's measured tumble coefficients are a ready source: Cd 0.56 on body-tube profile
  area and 1.42 on fin area [1]; Hoerner's crossflow cylinder (about 1.0-1.2) bounds it [R]. Add a deployment kind
  "separation only" so an apogee event with no canopy puts the rocket into this tumble state, as a point mass with that drag.
* **Data.** Section lengths and diameters (already in the model); which joint separates.
* **Gain.** Fixes the largest descent-rate bias in dual deploy (gap 1 and 2); likely tens of percent on drogue-phase time.
* **Validate.** Altimeter logs: the descent-rate plateau between apogee and main. OpenRocket's tumble tests claim 3-14 % [1].
  Collect drogueless and drogue descent rates from flyers; no published dataset exists.

### P3. Wind profile done properly (M)

* **Reference height.** Treat the entered ground wind as a 10 m wind, and fill between the ground and the first level with a
  log or power law (`α` or `z0` chosen from a terrain preset; default 1/7) instead of holding the 10 m value down to 0 and
  ramping linearly [31][33]. Add veer as an optional preset (for example 20° over the first kilometre) with a note that it
  is a climatological guess [34].
* **Forecast.** Let the user pick the model (GFS, HRRR in CONUS, ICON, ECMWF through Open-Meteo [47]); request the hours either
  side of launch and interpolate in time (temporal interpolation was worth 23 % in [38]); add the 25 hPa levels below 850 hPa
  and the 80 m wind; show model, run time and lead time in the UI.
* **Observed winds.** Import a sounding or winds-aloft table (CSV; University of Wyoming and NOAA RAOB text formats), and a
  "pilot balloon" entry form. OpenRocket 24.12 has CSV import [4]; matching its format is cheap.
* **Atmosphere.** Optionally take the forecast temperature profile for density (a 1-3 % effect; low priority).
* **Gain.** Removes the rank-1 and rank-2 errors when a forecast is used; halves them for manual entry.
* **Validate.** Replay public radiosonde tracks: a sonde descending under its parachute is a free drift dataset with known
  winds, the method of [16] and [38]. Target: reproduce about 250 m at 3 minutes.

### P4. Height-correlated wind uncertainty (M)

* **Model.** Replace "scale and turn the whole profile" with sampled error profiles added to the east and north components:
  a Gaussian process in height with σ(z) of about 1.5-2.5 m/s and a correlation depth of 1-2 km, growing with forecast lead
  time [22][16][38]. Keep a single-σ fallback for manual winds.
* **Turbulence.** For the descent, use a Dryden-like length scale (hundreds of metres, so tens of seconds under a canopy)
  rather than 1.5 s [41]; keep the fast gusts for the ascent's angle-of-attack response.
* **Gain.** Honest cross-wind ellipse width; the √t growth of [16] falls out.
* **Validate.** The ellipse should contain about 95 % of replayed radiosonde landings (calibration, not just accuracy).

### P5. Canopy library and Cd handling (S-M)

* **Model.** A canopy "type" (flat, hemispherical, elliptical, toroidal, cruciform, streamer) with the reference area stated
  (cloth or projected) and conversion between them; vendor presets with their published Cd and its basis [10]; optional
  loading correction of Cd at low descent rates [18][11]; line-length factor [11]. Show the resulting descent rate at the
  ground and at deployment altitude next to the part.
* **Streamers.** Adopt Niskanen's fitted law as the automatic Cd and fix the `.ork` default (gap 8) [1].
* **Fit from flight.** "Enter measured descent rate" or load an altimeter log, and back out Cd·S for that canopy and mass. This
  is what experienced flyers already do by hand [A][9].
* **Gain.** Removes the 2× reference-area trap and brings σ on Cd·S from about 0.3 to about 0.1 for fitted canopies.
* **Validate.** Vendor descent-rate charts; users' altimeter logs.

### P6. Flight-log overlay and a validation record (M)

* **Model.** Import altimeter CSV and GPS tracks (Featherweight, Eggfinder, TeleMetrum formats), overlay altitude-time and
  ground track on the simulation, and report descent-rate and landing error. Ship a small public set of flights in
  `bowshock-validate`, and publish predicted-versus-measured landing error.
* **Why.** This is the direct answer to "people do not rely on it": nobody has published this for any hobby simulator
  (section 2.4).

### P7. Opening loads (S, separate from drift)

* `F = q·CdS·Cx·X1` or Potvin's Ck with the mass ratio [18][21][24]; report the peak load and deceleration at each deployment
  and warn on deployment speed. Use `t_f = n·D0/v` with n by canopy type instead of one clamped constant. OpenRocket only has
  a worst-case instantaneous figure [5].

### Not recommended

Multi-body parachute dynamics, apparent-mass tensors, oscillation and glide as deterministic models, terrain-following wind.
Represent glide and oscillation as extra scatter in P1 and as the loading-dependent Cd in P5.

### UX ideas that answer the feedback

* **Landing zone, not landing point.** Show the 50 % and 95 % ellipses by default on the ground track and, with a site
  location, on a map with the field boundary; state "N % inside the field". Draw failure cases (drogue only, ballistic) as
  separate markers.
* **Drift budget.** A small table per flight: metres of drift in each phase (ascent offset, drogue, main) and which input each
  phase is most sensitive to (a one-at-a-time sensitivity: ±1 m/s wind, ±20 % Cd, ±50 m main altitude).
* **Wind-source badge.** "Constant", "Power law", "Forecast GFS, run 12Z, +5 h", "Sounding 14:05": with the expected drift
  error for that source, taken from the √t law [16], so the user sees why the forecast number deserves more trust.
* **Constant-wind warning.** When a flight above a few hundred metres uses one wind value, say that winds aloft are typically
  1.5-2× the 10 m wind and offer the power-law or forecast profile.
* **Descent rates up front.** Rate under each device at the ground and at deployment, landing kinetic energy per section,
  descent time, with Student Launch style limits (75 ft-lbf, 90 s, 2,500 ft) as optional checks [46].
* **Go / no-go helper.** For today's forecast hours, the probability of landing inside the field, and the rail tilt and
  azimuth that centres the ellipse (hobby-scale wind weighting [43]).
* **Calibrate from your flight.** After P5 and P6, one click to fit Cd·S from the log and re-run.

---

## 6. Caveats on this report

* Knacke [18] and Ewing, Bixby & Knacke [48] were not read at source; their numbers here come through Nakka's pages, an
  informal GitHub analysis and recollection. Check tables before coding from them.
* References [11] and [12] are an unreviewed analysis in a public repository; used only for order of magnitude.
* Forum threads are anecdotes seen as snippets.
* The IREC result [16] is a conference podium abstract, not a paper, though its sample (2,900 tracks) is large.
* Not found: Sóbester 2014 error figures; a RocketPy predicted-versus-measured landing number; one-hour wind persistence
  statistics; absolute low-level RMS vector errors for GFS/ECMWF/ICON; any systematic GPS drift dataset for hobby rockets.
* The streamer `.ork` import concern (1.3, item 8) was read from the code, not reproduced.

---

## References

1. S. Niskanen, *OpenRocket technical documentation*, v13.05, 2013. https://github.com/openrocket/openrocket/releases/download/OpenRocket_technical_documentation-v13.05/OpenRocket_technical_documentation-v13.05.pdf
2. S. Niskanen, *Development of an Open Source model rocket simulation software*, M.Sc. thesis, Helsinki University of Technology, 2009. https://github.com/openrocket/openrocket/releases/download/Development_of_an_Open_Source_model_rocket_simulation-thesis-v20090520/Development_of_an_Open_Source_model_rocket_simulation-thesis-v20090520.pdf
3. OpenRocket source, `unstable` branch (read 2026-11-28): `simulation/BasicLandingStepper.java`, `AbstractEulerStepper.java`, `BasicTumbleStepper.java`, `models/wind/PinkNoiseWindModel.java`, `MultiLevelPinkNoiseWindModel.java`, `rocketcomponent/Parachute.java`. https://github.com/openrocket/openrocket/tree/unstable/core/src/main/java/info/openrocket/core
4. OpenRocket release notes. https://github.com/openrocket/openrocket/blob/unstable/ReleaseNotes.md
5. OpenRocket issue #1987 (snatch force assumes instantaneous opening), 2023. https://github.com/openrocket/openrocket/issues/1987
6. OpenRocket issue #3435, 2026. https://github.com/openrocket/openrocket/issues/3435
7. The Rocketry Forum, "Can you get info on how far a rocket will drift in OpenRocket?" https://www.rocketryforum.com/threads/can-you-get-info-on-how-far-a-rocket-will-drift-in-openrocket.155968/
8. The Rocketry Forum, "Openrocket Sims vs Real Flights". https://www.rocketryforum.com/threads/openrocket-sims-vs-real-flights.194371/
9. The Rocketry Forum, "OpenRocket and Sphereachute Chute Data discrepancy", https://www.rocketryforum.com/threads/openrocket-and-sphereachute-chute-data-discrepancy.187484/ ; "Hang Time Charts", https://www.rocketryforum.com/threads/hang-time-charts-parachute-recovery.145499/
10. Fruity Chutes, "Iris Ultra Parachutes Cd Performance Log". https://fruitychutes.com/help_for_parachutes/iris-parachute-cd-performance-log
11. Informal secondary reading of Knacke's figures, GitHub nrdptel/fusionspace-eridanus issue #741. https://github.com/nrdptel/fusionspace-eridanus/issues/741
12. Informal analysis of 25 Student Launch flights, GitHub nrdptel/fusionspace-eridanus PR #1126. https://github.com/nrdptel/fusionspace-eridanus/pull/1126
13. Florida State University Panama City, 2026 NASA Student Launch Post-Launch Assessment Review. https://web1.eng.famu.fsu.edu/me/senior_design/2026/team533pc/files/FloridaStateUniversityPanamaCity-2026-PLAR-Report.pdf
14. R. Nakka, rocketry software page (GPS DriftCast). https://www.nakka-rocketry.net/softw.html
15. M. J. L. Caballes, M. Ajuwon, J. Bunkley, G. Chen, "Rocket Trajectory Prediction using OpenRocket Simulator and Featherweight GPS Tracker of a Solid Propellant Rocket", Proc. 10th Annual World Conference of the Society for Industrial and Systems Engineering, 2021. https://www.ieworldconference.org/content/SISE2021/Papers/Caballes2.pdf
16. Gorbachev, Bustinza-Nguyen & Scher (Rochester Institute of Technology), "Extending OpenRocket with MATLAB for thorough analysis and optimal design", 2025 IREC Accepted Podium Abstracts, ESRA, 2025. https://www.soundingrocket.org/uploads/9/0/6/4/9064598/irec2025_podium_abstracts__1_.pdf
17. G. Ceotto, R. N. Schmitt, G. F. Alves, L. A. Pezente, B. S. Carmo, "RocketPy: Six Degree-of-Freedom Rocket Trajectory Simulator", J. Aerospace Engineering 34(6), 2021, doi:10.1061/(ASCE)AS.1943-5525.0001331; SciPy proceedings version https://proceedings.scipy.org/articles/majora-212e5952-020 ; README https://github.com/RocketPy-Team/RocketPy
18. T. W. Knacke, *Parachute Recovery Systems Design Manual*, NWC TP 6575, Naval Weapons Center, 1991 (DTIC ADA247666). Not read at source.
19. Wind Energy Science preprint wes-2023-129 (wind veer statistics). https://wes.copernicus.org/preprints/wes-2023-129/wes-2023-129.pdf
20. R. Nakka, "Parachute Design and Construction". https://www.nakka-rocketry.net/paracon.html
21. R. Nakka, "Introduction to Rocket Design, Appendix K". https://nakka-rocketry.net/Appendix-K.htm
22. S. Box, C. M. Bishop, H. Hunt, "Stochastic Six-Degree-of-Freedom Flight Simulator for Passively Controlled High-Power Rockets", J. Aerospace Engineering 24(1):31-45, 2011, doi:10.1061/(ASCE)AS.1943-5525.0000051. https://pages.hmc.edu/spjut/AdvRoc/PDF/CambridgeRocketSimPaper.pdf
23. MIT Rocket Team wiki (opening shock; cites Potvin & Peek, OSCALC manual). https://wikis.mit.edu/confluence/x/W4_wBw
24. J. Potvin, E. Ray, CPAS momentum-impulse opening-load paper, NASA NTRS 20170003949, 2017. https://ntrs.nasa.gov/citations/20170003949
25. D. Wolf, "A Simplified Dynamic Model of Parachute Inflation", J. Aircraft 11(1):28-33, 1974, doi:10.2514/3.60317.
26. W. P. Ludtke, "Notes on a Generic Parachute Opening Force Analysis", NSWC TR 86-142, 1986.
27. F. M. White, D. F. Wolf, "A Theory of Three-Dimensional Parachute Dynamic Stability", J. Aircraft 5(1):86-92, 1968, doi:10.2514/3.43912.
28. C. Tory, R. Ayres, "Computer Model of a Fully Deployed Parachute", J. Aircraft 14(7):675-679, 1977, doi:10.2514/3.58839.
29. K.-F. Doherr, H. Schilling, "Nine-Degree-of-Freedom Simulation of Rotating Parachute Systems", J. Aircraft 29(5):774-781, 1992. https://elib.dlr.de/29812/
30. D. J. Cockrell, *The Aerodynamics of Parachutes*, AGARD-AG-295, 1987.
31. "Wind profile power law" (summarising Hsu, Meindl & Gilhousen 1994; Peterson & Hennessey 1978; Touma 1977). https://en.wikipedia.org/wiki/Wind_profile_power_law
32. S. A. Hsu, E. A. Meindl, D. B. Gilhousen, "Determining the Power-Law Wind-Profile Exponent under Near-Neutral Stability Conditions at Sea", J. Applied Meteorology 33:757-765, 1994.
33. MIL-F-8785C wind shear model, as transcribed by MathWorks. https://www.mathworks.com/help/aeroblks/windshearmodel.html
34. J. Lindvall, G. Svensson, boundary-layer wind turning from radiosondes, WGNE-WSE 2017 abstract. https://collaboration.cmc.ec.gc.ca/science/rpn/wgne_wse/pdfs/WGNE-WSE-2017_paper_95.pdf
35. R. G. Fovell, A. Gallagher, "Boundary Layer and Surface Verification of the High-Resolution Rapid Refresh, Version 3", Weather and Forecasting, 2020, doi:10.1175/WAF-D-20-0101.1. https://www.atmos.albany.edu/facstaff/rfovell/NWP/2020-fovell-gallagher.pdf
36. S. G. Benjamin et al., "A North American Hourly Assimilation and Model Forecast Cycle: The Rapid Refresh", Monthly Weather Review 144:1669, 2016, doi:10.1175/MWR-D-15-0242.1.
37. Cambridge University Spaceflight, Tawhiri API documentation. https://tawhiri.readthedocs.io/en/latest/api.html
38. E. L. Sirks et al., "Download by Parachute: Retrieval of Assets from High Altitude Balloons", JINST, 2020, arXiv:2004.10764. https://arxiv.org/abs/2004.10764
39. E. L. Sirks et al., data-recovery system flight results, Aerospace, 2023, arXiv:2311.08602. https://arxiv.org/abs/2311.08602
40. A. Sóbester, H. Czerski, N. Zapponi, I. Castro, "High-Altitude Gas Balloon Trajectory Prediction: A Monte Carlo Model", AIAA Journal 52(4):832-842, 2014, doi:10.2514/1.J052900.
41. Dryden wind turbulence model (MIL-F-8785C, MIL-HDBK-1797), as transcribed by MathWorks. https://www.mathworks.com/help/aeroblks/drydenwindturbulencemodelcontinuous.html
42. G. Deskos, A. del Carre, R. Palacios, 2019, arXiv:1908.00372. https://arxiv.org/abs/1908.00372
43. R. L. James, R. J. Harris, "Calculation of Wind Compensation for Launching of Unguided Rockets", NASA TN D-645, 1961. https://ntrs.nasa.gov/citations/20040008097
44. NASA Sounding Rocket Program Handbook, 810-HB-SRP. https://www.nasa.gov/wp-content/uploads/2023/09/sounding-rocket-program-handbook.pdf
45. FAA, "Attachment 4: Wind Weighting". https://www.faa.gov/sites/faa.gov/files/space/legislation_regulation_guidance/Attachment_4-Wind_Weighting.docx
46. NASA, 2022 Student Launch Handbook. https://www.nasa.gov/sites/default/files/atoms/files/2022_nasa_students_launch_handbook.pdf
47. Open-Meteo, GFS & HRRR forecast API documentation. https://open-meteo.com/en/docs/gfs-api
48. E. G. Ewing, H. W. Bixby, T. W. Knacke, *Recovery Systems Design Guide*, AFFDL-TR-78-151, 1978 (DTIC ADA070251). Not read at source.

---

## 7. Implementation status (2026-11-28, phase 2)

P1 (descent in the dispersion study) and P2 (airframe drag under a canopy, separated descent) are implemented; the rest of
section 5 is not. What the code does now (`crates/bowshock-sim/src/flight/descent.rs`, `from_model.rs`, `analysis.rs`):

* **Bodies.** `Rocket::recovery_plan()` (phase 1) is handed to the simulation as a `Descent`: the sections, the joints each
  device opens, and the section each device hangs from. After every deployment the sections still tied (a closed or tethered
  joint ties its two sides) form the bodies. The body holding the motor mount is the primary track; every other body is flown
  from the state at the split to the ground as a `Branch` of kind `Body` with its own drift (a body that splits again hands
  the pieces on, the heaviest continuing). A joint opens at its device's trigger, or at its stored separation event; if the
  event never fires it stays closed. Multi-stage rockets keep the old single-body descent (gap below).
* **Mass.** A body is the dry mass of its sections; the one holding the mount adds the motor as it is then (the casing after
  burnout, the propellant left when a split comes early). Until a joint opens the whole-stack mass is used; the sections add
  up to the stage's dry mass (tested).
* **Drag.** Point mass, `D = 1/2 rho v^2 (sum CdA_canopy + CdA_airframe)`, with the canopies' inflation as before:
  * no canopy open on the body, the airframe tumbles: `CdA = 0.56 A_profile + 1.42 A_fin` summed over its sections
    (OpenRocket's `BasicTumbleStepper`, drop-tested values, 3-14 % on terminal velocity [1]); `A_profile` is the integral of
    the diameter along the section, `A_fin` the planform of every copy of every fin set on it;
  * a canopy open: `CdA_airframe = 0.5 x` the end-on cross-section of each section (own estimate; the build-up gives the whole
    example 0.55), the tumble value or the whole-rocket build-up fading into it as the canopy fills, replacing the fade to
    zero of gap 1;
  * steady fall: `v = sqrt(2 m g / (rho CdA))` (tested within 2-3 %, and the drogue phase of the dual-deploy fixture lies
    between its tumble-only and canopy-only bounds).
* **Change on the bundled example** (HPR L1 example, 36 in chute, 5 deg rail, ground wind 3 m/s from 250 deg): descent rate
  5.662 -> 5.644 m/s (-0.3 %), flight time 109.2 -> 109.6 s, landing distance 146.3 -> 147.5 m (+0.8 %); in calm air
  4.802 -> 4.781 m/s (-0.4 %). The airframe hangs under a 0.525 m^2 canopy with 0.0046 m^2 of its own.
* **Dispersion (P1).** Each canopy's `CdA` varies independently (1 sigma 10 %, Box, Bishop & Hunt use 0.1 on the parachute Cd
  [22]) and each altitude deployment's altitude (1 sigma 10 m, barometric altimeter [P1]). Check: with only the canopy varying,
  the along-wind 1 sigma of the landing equals `drift_of_descent x sigma_CdA / 2` to within 15 % (400 runs). Every body's
  landing is recorded per run and shown with its own 95 % ellipse; the primary's is as before. Failure cases (a main that does
  not open) are still not modelled.
* **Gaps.** Multi-stage rockets; a hanging airframe's real drag (no data); the snatch and swing when a body is let go; the
  wind-profile items of P3 and P4; separation springs.
