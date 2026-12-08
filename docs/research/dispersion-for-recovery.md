# Dispersion for recovery: research assessment and roadmap

Date: 2026-12-08. Scope: how to turn Bowshock's Monte Carlo landing study from a design-time scatter plot into something a flier
uses to *find the rocket and its separated parts*: wind inputs, recovery events, vehicle uncertainty, field outputs, live
updating from a GPS tracker, validation and sampling. It builds on `docs/research/descent-and-drift.md` (read that first: its P1
and P2 are implemented, P3-P6 are not) and does not repeat it; where a source is also listed there its number is given as
(dd n). No source file was changed. Numbers tagged [M] were measured for this report with a throw-away harness outside the repo
(section 1.3), deleted afterwards. **Revision 2026-12-08 (after the aero rebuild):** the [M] numbers of sections 1.3, 2.3, 3.1, 5.1,
5.7 and 7 were re-measured on the rebuilt model (default finish 20 um, Hoerner base drag; the bundled example now reaches 686 m, not
591 m); section 4.1 was rewritten on `docs/aero-calibration.md` and `docs/validation.md`. Figures not re-run are marked "pre-rebuild".

## TL;DR

* **The study that exists answers a different question from the one recovery asks.** `scatter()` in
  `crates/bowshock-app-core/src/aero.rs` flies `Launch::default()` (no site, no forecast profile, no terrain, gusts off) at a
  *constant* wind from one Analyze field (default 3 m/s), 100 runs, and draws one Gaussian ellipse per body. A flier needs "where
  will *this* rocket land *today* at *this* field, with what probability, and where is the part that has no tracker".
* **The wind is the whole study.** With the shipped sigmas, wind speed and direction make up 85-96 % of the landing variance
  (three fixtures, [M], section 1.3); every other vehicle term (thrust, drag, mass, rail) is 4-44 m against 67-212 m for the wind
  speed alone. So the wind-error model *is* the dispersion model. Today's is one scalar scale and one scalar turn applied to the whole
  profile. That is about right in column-mean size at 4 m/s but has the wrong shape: the cloud is 3:1 elongated in a 1.5 m/s wind,
  where the real forecast error is isotropic and independent of the wind speed (cross-wind spread 68 m against 213 m, [M],
  section 2.3). **One exception since the rebuild:** the new aerodynamic model-form draw (`aero_model_form = 1`, off in the app)
  is the second-largest term, 41-126 m, because it moves the apogee by 13 % (section 4.1).
* **What forecast error actually looks like**: 2-4 m/s mean vector error in the boundary layer against Doppler lidar (IFS, day
  ahead; flat continental worst at night and above the boundary layer, marine best) [12]; about 2 m/s per component against
  radiosondes [13]; no growth of the bias with lead time, only of the scatter [12]. A height-correlated Gaussian-process error
  of 2 m/s per component with a 500 m correlation depth is consistent with the column-mean error of 1.4-1.9 m/s that two
  independent studies give (dd 16), [S][17] and gives a 453 m 90 % radius for the bundled example where the shipped sigmas give
  404 m [M]. Correlation depth is second order (R90 moves by -17 % / +12 % from 200 m to 1,500 m); sigma is first order (R90 is
  proportional to it).
* **The biggest recovery gain is in the descent, not the forecast**: a tracker's packets are a free wind measurement. Observing
  the winds down to 300 m of a 686 m apogee cuts the *remaining* landing sigma to 29 %, and to 7 % at 100 m above the ground
  ([M], linear-response calculation, section 5.7). Published balloon work saw the same: landing error 36 % of the range before
  launch, 3.5 % at burst, 2 % a quarter of the way down [14]. Nobody publishes this for hobby rockets; it is Bowshock's
  largest open opportunity.
* **Recovery failures are discrete branches, not tails.** In the one large public tally 8.5 % of flights failed, 73 % of them
  after burnout, and "separation", "lawn dart" and "no chute" are 67 % of the failures [16]. They land *short* of the nominal
  point (ballistic: 39-43 % of nominal distance, 72-91 m/s at impact, [M]), so they do not widen the 90 % contour; they are
  separate clouds with their own weights and must be reported per branch (section 3.1).
* **Sampling is not a problem.** 100 runs of the bundled example take 66 ms on a 10-core machine, 20,000 take 12 s [M]. The
  100-run study has a 1-sigma error of 7.6 % on its 90 % radius and 11 % on the 99 % radius; 2,000 runs give 1.7 % and 3.1 %.
  Latin hypercube sampling cuts the variance of those estimates by a further 2-6x for free (pre-rebuild measurement; a property
  of the sampler, not of the aerodynamics). No surrogate is needed; a *linear wind-weighting* surrogate (landing offset = time
  spent in each height band times the wind error there) is nevertheless worth having, because it reproduced the Monte Carlo to
  8 % and makes the live update instantaneous and explainable.
* **The model's own error is now a scatter, not a bias, and the app's 5 % drag sigma is far too small for it.** After the aero
  rebuild the flight apogee is +4 % high on average on the holdout (mean |e| 8.5 %, 22 flights; training 5 %), with single
  flights from -17 % to +26 % (`docs/validation.md`). The calibrated model-form draw (`docs/aero-calibration.md`) puts the
  measured apogee inside its 90 % interval in 95 % of 22 flights; the app's scalar 5 % drag sigma does so in 59 % (section 4.1).
  Turning the draw on is a one-line change in the app and widens the landing R90 by 9-13 % (section 4.1).
* **Top recommendations** (ranked roadmap in section 8): (1) run the study on the flight's own site, profile and terrain;
  (2) replace scale-and-turn with a height-correlated isotropic wind-error model; (3) per-body probability contours, a
  labelled failure-branch mixture and a run count chosen by a confidence target; (4) KML/GPX export and a field polygon;
  (5) freeze the prediction at launch and score it against the tracker log; (6) predict from the last packet. Done since the
  first version: model-form uncertainty per Mach band with leave-one-configuration-out calibration; its app switch is a quick win.

Evidence tags as in `descent-and-drift.md`: **[V]** read at the source; **[S]** seen only as a snippet or through a secondary
source; **[R]** standard-reference recollection not re-read; **[A]** anecdotal; **[own]** arithmetic or judgement of this
report; plus **[M]** measured here in Bowshock's own simulator. Model output (RASAero, OpenRocket, CFD, RocketPy runs) is never
used as ground truth.

---

## 1. What Bowshock does today

### 1.1 The study and where it is shown

| Aspect | What the code does | Where |
|---|---|---|
| Sampling | Independent Gaussians drawn serially from SplitMix64 (Box-Muller), then the flights run in parallel over all cores; reproducible from `launch.seed`. | `crates/bowshock-sim/src/analysis.rs` `monte_carlo`, `rng.rs` |
| Inputs varied (1 sigma) | Wind speed 1 m/s, wind direction 10 deg, rail tilt 1 deg (both components), impulse 3 %, drag 5 %, dry mass 2 %, each canopy's CdA 10 %, each altitude trigger 10 m. | `Dispersion`; defaults in `bowshock-app-core/src/aero.rs` `dispersion()` |
| Wind | One speed scale and one direction turn applied to the ground wind and to every level of the profile; with a zero ground wind every level takes the sampled ground speed instead. | `analysis.rs:183-186` |
| Launch conditions | `Launch::default()` (rail 1.5 m, no wind levels, no site or latitude, turbulence off) with `wind_speed = cond.wind` (default 3 m/s, an Analyze field). The flight's own conditions, its forecast profile and its terrain are *not* used. | `aero.rs:277`, `:623` |
| Recovery | Each canopy's CdA and each altitude trigger vary; no failure branch exists. A joint whose trigger never fires stays closed (supported by the simulator, never sampled). | `analysis.rs:202-215`, `flight/descent.rs` |
| Bodies | Every dropped stage and every body released under recovery is flown to the ground; each run records its landing by name. | `flight/branch.rs`, `MonteCarloRun.bodies` |
| Statistics | Mean, per-axis sigma, 1-sigma ellipse axes and angle, CEP50 (median distance from the mean); per-body `Spread`. | `statistics`, `aero.rs` `Spread` |
| Display | Dots at 45 % opacity, a dashed 95 % ellipse per whole flight, dotted and fainter for dropped stages; landing labels with distance and bearing; a "Dispersion in Analyze" link from the Map view. | `bowshock-ui/src/widgets/ground_track.rs` (~764), `bowshock-simulate/src/simulate/map.rs` |
| Terrain | Terrarium tiles (AWS Terrain Tiles) built into a polar heightfield round the pad: nested squares 2, 8, 32, 128 km across at about 4, 16, 64, 256 m; `SimInput.terrain` lets a flight land on it. Analyze does not pass it. | `bowshock-simulate/src/simulate/terrain.rs`, `bowshock-sim/src/terrain.rs` |
| Forecast | Open-Meteo, one site, one hour, "best match" model: 10 m wind as the ground wind and 14 pressure levels (1000-200 hPa). | `bowshock-simulate/src/simulate/forecast.rs` |
| Field | A radius (`Conditions.field_radius`, default 300 m); a count outside it. A waiver ceiling `SiteCopy.waiver_ft` exists in the site record. | `bowshock-model/src/flights.rs` |
| Tracker | `MassRole::Tracker` exists as a part role (an avionics bay holds one); nothing uses it for recovery. | `bowshock-model/src/internal.rs` |

Compared with the other tools (section 2.6): OpenRocket's new Monte Carlo (development documentation) has more
inputs but independent Gaussians, one drag multiplier for every device and no failure modes [18]; RocketPy samples normals plus
a uniform choice of ensemble member [5]; neither has a map, terrain, or a tracker mode.

### 1.2 Gaps, in the order they hurt recovery

1. **The study is detached from the flight** (constant 3 m/s, no site, no profile, no terrain, no gusts).
2. **The wind error has one degree of freedom and the wrong shape** (section 2.3).
3. **No failure branches**; the "bodies" are only the ones the recovery plan separates.
4. **Contours are one ellipse per body**; no probability levels on a map, no confidence in the contour, no field polygon.
5. **Nothing leaves the app**: no KML or GPX, no waypoint list, no "where to walk first".
6. **Nothing comes in from the field**: no tracker packets, no flight log, hence no prediction from a partial descent and no
   record of how wrong the prediction was.
7. **Run count of 100** is fixed and has a 7-11 % one-sigma error on the 90 and 99 % radii (section 7).
8. **The aerodynamic model-form draw exists but is off in the app** (`aero_model_form` 0; `dispersion()` in `aero.rs`): the app's
   drag uncertainty is a scalar 5 %.

### 1.3 What drives the cloud today [M, re-measured on the rebuilt model]

Harness: a scratch crate outside the repo calling the public `monte_carlo` / `simulate` of `bowshock-sim` on three cases: the
bundled `hpr_l1_cert.bowshock` (one canopy, apogee 686 m, 141 s descent) and the two dual-deploy fixtures of
`examples/sim_timing.rs` (H128W, 36 in main at 152 m, apogee 662 m; J350W, 2 m main at 600 m, apogee 1,529 m). Wind 4 m/s at
10 m from 250 deg, a 1/7 power law to 2 km with +15 deg per km of veer, 5 deg rail, low turbulence, 2,000 runs per row, a 10-core
machine. One sigma at a time, then all together (primary body; the model-form draw off unless stated):

| Source (1 sigma) | cert sE / sN (m) | H128W sE / sN | J350W sE / sN |
|---|---|---|---|
| Gusts only (every sigma zero) | 8 / 7 | 4 / 4 | 7 / 7 |
| Wind speed 1 m/s | 212 / 53 | 67 / 16 | 162 / 19 |
| Wind direction 10 deg | 39 / 145 | 12 / 45 | 18 / 109 |
| Rail 1 deg | 23 / 20 | 21 / 21 | 44 / 43 |
| Thrust 3 % | 27 / 9 | 10 / 6 | 11 / 7 |
| Drag 5 % (`cd_scale`) | 27 / 9 | 8 / 6 | 19 / 8 |
| Mass 2 % | 15 / 8 | 7 / 4 | 7 / 7 |
| Canopy CdA 10 % (20 %) | 44 (88) / 13 (23) | 14 (28) / 5 (7) | 31 (61) / 7 (10) |
| Altitude trigger 10 m | 0 (pre-rebuild; structure unchanged) | 0 | 0 |
| **Aero model-form draw** (`aero_model_form = 1`, replaces `cd_scale`) | **126 / 30** | **41 / 21** | **88 / 22** |
| **All shipped sigmas** | **220 / 159** (R90 409 m) | **72 / 52** (R90 134 m) | **167 / 118** (R90 308 m) |
| All shipped, model-form draw instead of `cd_scale` | 254 / 163 (R90 462 m) | 83 / 57 (R90 150 m) | 189 / 122 (R90 335 m) |

* Wind speed plus direction account for 94-96 % (cert), 85-90 % (H128W) and 89-95 % (J350W) of the variance of each axis with the
  shipped sigmas. With the model-form draw in place of `cd_scale` it is about 70 % of the along-wind variance of the bundled
  example, the draw about a quarter.
* A column-mean wind error of 1 m/s is about 140 m of landing for a 141 s descent (`drift = time x wind`): the rule to show users.
* The altitude trigger does nothing to the *primary* because, in these fixtures, the main hangs from the other body; it moves
  that body (section 3.2).
* The cloud is elongated along the wind (216 x 154 m at 4 m/s) because speed error is along-wind and direction error across,
  and the direction error scales with the wind.
* **What the rebuild moved.** The bundled example now flies 686 m (591 m before), a 152 s flight and about 900 m of nominal drift
  (760 m before): the drift per metre of wind error grew with the descent time, so the wind rows are 15-25 % larger than in the
  first version and R90 of the shipped study is 409 m (354 m). The ranking did not change.

---

## 2. Wind

### 2.1 Forecast and observation sources, and how to get them

| Source | What it gives | How | Notes for Bowshock |
|---|---|---|---|
| Open-Meteo Forecast API | GFS (0.11 deg, pressure variables 0.25 deg), HRRR 3 km (CONUS; 18 h, 48 h at 00/06/12/18Z), RRFS 3 km, NBM, ECMWF IFS 0.25 deg, ICON, GEM, UKMO; 10, 80, 100 m (and derived 120 m) winds, 10 m gusts, winds and geopotential height on pressure levels; `models=`, `start_hour`, `past_days` | JSON over HTTPS, no key | [2][5]. Already used. Free tier is **non-commercial only**, 10,000 calls a day, data CC BY 4.0; subscribers may use it commercially [1]. The GFS page notes HRRR hourly "will be discontinued with the future release of RRFSv2" [2]: model names will move. |
| Open-Meteo Ensemble API | GFS ensemble (0.25 / 0.5 deg, 31 members), ECMWF IFS ensemble (0.25 deg, 51), ICON-EPS, GEM, UKMO | `ensemble-api.open-meteo.com`, `models=` | [3]. RocketPy found that only `gfs05` (31) and `ecmwf_ifs025` (51) return a complete set of pressure-level winds; `gfs025`, `icon_global`, `bom_access_global_ensemble` return none and `gem_global` has no pressure-level winds [5]. |
| Open-Meteo Historical Forecast / Previous Runs | Archived forecasts as issued (coverage from about 2022; pressure levels from about March 2021); previous-day offsets of whole days 1-7 only | same API | [4][5]. The replay source for validation (section 6). |
| NOAA NOMADS grib filter | GFS 0.25 deg, HRRR (`hrrr_2d`, `hrrr_sub`), GEFS, NAM; subset by lat/lon box, level and variable | HTTP GET returns a GRIB2 subset | [6]. Free, no licence issue; needs a GRIB2 reader. NOMADS OPeNDAP is deprecated (RocketPy disabled its GEFS path for that reason) [5]. |
| NOAA on AWS Open Data | GFS (`noaa-gfs-bdp-pds`), GEFS (`noaa-gefs-pds`), HRRR (`noaa-hrrr-pds`), anonymous S3 | `aws s3 ls --no-sign-request`, HTTPS | [7]. "Can be used as desired"; attribution requested, no implied endorsement. Whole-field GRIB2 files; single-variable byte ranges through the `.idx` files [R]. |
| ECMWF open data | IFS and AIFS, 0.25 deg (a 0.1 deg set added 20 Oct 2026), ensemble products, CC-BY-4.0 | `ecmwf-opendata` client, AWS, browse | [8]. The best global model without a fee; GRIB2 again. |
| Radiosonde soundings | Observed wind, T, RH, 00Z and 12Z at about 800 stations | University of Wyoming archive: `weather.uwyo.edu/wsgi/sounding?datetime=YYYY-MM-DD HH:00:00&id=<WMO>&src=FM35&type=TEXT:CSV` (also `TEXT:LIST`); Iowa Environmental Mesonet `json/raob.py?station=KOAX&ts=2024-07-24T00:00:00Z` | [9][10]. Ground truth for replay and a pre-launch cross-check for a morning launch; the US sondes' lowest 250 m are contaminated by pre-release data (dd 35). |
| NWS winds aloft (FB) | Winds and temperatures 3,000-53,000 ft at 6/12/24 h for forecast points named by airport identifier | `aviationweather.gov/data/api` | [11]. 3,000 ft steps are too coarse for a descent; useful as a sanity bound. This is the product the 2005 NAR study pointed fliers to [16]. |
| On-site | Handheld anemometer (about 2 m), pilot balloon, **a weather flight**: the NAR study's best practice is an early flight of the day "to check conditions aloft" [16] | manual / tracker log | The tracker log of the first flight of the day is a free wind profile (section 5.7). |

**Recommendation W1 - broaden and label the forecast ingestion.** Request the 80, 100 and 120 m winds and the 10 m gust
alongside the pressure levels (they fill the 10 m to about 300 m gap where the descent ends and shear is largest, and give two
measured points to fit the profile exponent instead of assuming 1/7: `alpha = ln(U80 / U10) / ln(8)` [own]); fetch the hours
either side of the launch and interpolate in time (23 % of the balloon landing error in Sirks et al. (dd 38)); let the user pick
the model; show *model, run time, lead time and age* in a badge; keep the previous run so the UI can show how much the
prediction moved between runs (the JSASS analysis of a GFS-driven landing prediction found the pinpoint prediction was good once
successive runs stopped changing, and advises re-predicting at each forecast update and watching the changes [15]). Add a
Wyoming/IEM sounding importer. Keep Open-Meteo for convenience; keep the NOAA/ECMWF route as the licence-clean fallback.
*Source:* [1][2][5][15]. *Benefit:* removes the gap near the ground and gives a free "how settled is the forecast" signal.
*Cost:* S-M: extend `variables()` and `Forecast` in `simulate/forecast.rs`, add hour interpolation and a badge in the wind panel
(`simulate/left.rs`); a GRIB2 path is L and not recommended until the licence matters. *Priority:* P1.

### 2.2 Forecast error: what is measured

| Study | Quantity | Result | Use |
|---|---|---|---|
| Pentikainen, O'Connor, Ortiz-Amezcua 2023, ECMWF IFS day-ahead (t+12..35 h) against Doppler lidar at six sites [V][12] | mean absolute wind vector error (MAEV) by height and hour | Marine and coastal sites generally below 3 m/s at all boundary-layer heights; flat continental (Southern Great Plains) below 3 m/s in the daytime boundary layer, **above 4 m/s at night and above the boundary layer**; a mountain-foot site above 3 m/s almost everywhere, direction error 60-85 deg at night in a mountain breeze the model cannot resolve; larger in summer near the surface; **no bias growth with lead time, scatter grows**; in low-level-jet cases the speed is about 2 m/s too low up to 500 m at night; the largest errors are frontal and storm **timing errors up to 4 h** | Sets sigma by site type and hour of day; says forecasts miss jets and fronts in *time* |
| Ingleby et al. 2022, RS41 ascent and descent winds against 3-15 h ECMWF forecasts, Europe autumn 2019 [V][13] | standard deviation of observation minus forecast | about 2 m/s (u component), slightly larger aloft, descent winds fit the forecast slightly better than ascent winds; mean near zero | Per-component point error of about 2 m/s |
| Rochester IT replay of 2,900 radiosonde tracks (dd 16) | drift error against GFS, NAM, HRRR | about 250 m at 3 min growing like the square root of time, bias not significant to 24 h | Column-mean error of about 1.4 m/s |
| ERA5 against 3.7 million soundings (Taszarek et al. 2021, as tabulated in [17]) [S] | RMSE of wind *speed* | 10 m 1.9; 0-1 km mean 1.9; 1-3 km mean 1.4; 850 hPa 1.9; 700 hPa 1.8 m/s; bias within +-0.35 m/s | A floor, speed only, and ERA5 assimilates the soundings |
| Yamada, Nagata, Nakao 2022, GFS-driven landing prediction of a parachute-less sounding-rocket capsule against its GPS record [V][15] | landing miss | about 1 km for the latest forecast; within 2 km already 80 h before; the actual landing inside the 1-sigma ellipse of an Earth-GRAM Monte Carlo (3,000 runs) | One flight, but the only published GFS-driven landing check of a sounding-rocket payload |
| Fields et al. 2013, 11 balloon missions [V][14] | landing error as a share of the range travelled | 36 % before launch (GFS winds), 3.5 % at burst, 2.1 % a quarter of the way through the descent | The size of the live-update gain (section 5.7) |

**Conversions** [own]. For an isotropic 2-D Gaussian error the mean vector magnitude is `sigma sqrt(pi/2) = 1.25 sigma`, so an
MAEV of 3 m/s is `sigma = 2.4` m/s per component and 4 m/s is 3.2; the "RMSE of speed" figures are the along-wind component of the error, so they compare with `sigma`
per component, not with the vector magnitude. A descent averages the error over height: for an exponentially correlated error of per-component sigma
`s` and correlation depth `L`, the column mean over a depth `H` has standard deviation `s sqrt((2L/H)(1 - (L/H)(1 - e^(-H/L))))`: 0.75 s for `L = 500` m, `H = 1,000` m;
0.57 s for `L = 200`; 0.86 s for `L = 1,000`; 0.53 s for `L = 500`, `H = 3,000`. With `s = 2` m/s the column-mean error is about
1.5 m/s: the same size as the 1.4 m/s of the radiosonde replay and the 1.4-1.9 m/s of ERA5, which is a consistency check, not
a calibration.

### 2.3 Height-correlated wind uncertainty (replacing scale-and-turn)

The published method is Box, Bishop and Hunt (dd 22): sample whole forecast-minus-measured *profiles* from a Gaussian process
fitted to years of data. The structure of such errors in the vertical is classical (forecast-error covariances from radiosondes,
Hollingsworth and Lonnberg 1986 [38], not extracted here).

**Model proposal** [own, from 2.2]. For each run and each horizontal component, draw `e(z)` from a zero-mean Gaussian process on
the wind nodes (ground wind, 10-120 m model winds, pressure levels) with covariance `sigma^2 exp(-|z - z'| / L)`; add it to the
east and north components of the profile and re-derive speed and direction. East and north independent. Defaults: `sigma = 2.0`
m/s per component, `L = 500 m` below about 1.5 km and 1,000-1,500 m above; scaled 0.8 for a marine, coastal or flat daytime
site, 1.25-1.5 at night, in a jet regime or in complex terrain; 2.5 m/s plus 25 % of the wind speed for a hand-entered constant wind
(a ground wind alone says nothing about the air above it, dd 3.4). Add a *time* offset (the forecast hour shifted by a
uniform draw within +-1 h, at most +-2 h for a front) because the large errors are timing errors [12].
Cholesky of an `n x n` matrix, `n` about 20, once per study: free.

What this does to the cloud [M, rebuilt model] (bundled example, 4 m/s at 10 m, everything else nominal, 1,500 runs):

| Wind-error model | 1-sigma axes (m) | R50 / R90 / R99 (m) |
|---|---|---|
| Shipped: scale 1 m/s, turn 10 deg | 216 x 154 | 218 / 404 / 597 |
| GP, 1.5 m/s per component, L 500 m | 164 x 158 | 195 / 340 / 472 |
| **GP, 2.0 m/s** | **218 x 211** | **259 / 453 / 627** |
| GP, 2.0 m/s, L 200 m | 183 x 172 | 213 / 377 / 521 |
| GP, 2.0 m/s, L 1,500 m | 242 x 238 | 292 / 507 / 726 |
| GP, 2.0 m/s, independent per node | 133 x 124 | 155 / 273 / 377 |

* R90 is proportional to sigma (340 -> 453 m from 1.5 to 2.0 m/s); the correlation depth moves it by only -17 % / +12 % over
  200-1,500 m; **independent per-level errors underestimate it by 40 %**, so "add noise to each level" is not an acceptable
  shortcut.
* Wind-speed dependence of the shipped model, light to strong wind (cross-wind sigma, R90): 1.5 m/s: 68 m, 326 m (GP 2 m/s: 213 m, 455 m);
  4 m/s: 154 m, 404 m (211 m, 453 m); 8 m/s: 210 m, 551 m (203 m, 441 m) [M]. The scale-and-turn cloud has a cross-wind width
  proportional to the wind, so it is **3.1x too narrow across the wind in a light breeze**, which is when most hobby flights happen, and
  too elongated at every speed (in a strong wind it is 25 % too wide in R90, because the 10 deg turn grows with the wind). A forecast's error does not shrink with the wind: direction error grows as the speed falls
  [12], and the model errors are dominated by timing and displacement.
* The same cloud holds for the other two fixtures (H128W: shipped 68 x 48, R90 126 m; GP 2 m/s 69 x 66, R90 143 m; J350W: 161 x 114,
  R90 300 m against 128 x 119, 262 m).

**Recommendation W2 - isotropic, height-correlated wind error with a site/hour/source-dependent sigma.** *Source:* [12][13]
(sigma), (dd 22) (method), (dd 16) (column-mean cross-check). *Benefit:* the cloud has the right size and shape in light wind,
the one place today's model is worst by a large factor; the same covariance powers the live update. *Cost:* M: a
`WindError { sigma, sigma_rel, corr_len, bl_corr_len, time_offset }` struct next to `Dispersion` (it stays `Copy`), a ~60-line
sampler in `monte_carlo` replacing `analysis.rs:183-186`, a "Wind confidence" control with the presets above in
`aero::Conditions`, tests that the along-wind sigma equals `sqrt(tau' K tau)` (see 7.3). *Priority:* P0.
**Quick win inside it:** before the full GP, replace the direction sigma by an independent east/north sigma applied to every
level (the 100 % correlated limit): a day's work, fixes the 3.1x light-wind error, keeps the code path.

### 2.4 Ensembles as Monte Carlo inputs

GEFS (31 members, 0.5 deg) and ECMWF's 51-member ensemble are served by Open-Meteo [3][5]; NOAA's GEFS is also on AWS [7]. RocketPy
selects a member uniformly at random and treats everything else as normals [5]. Points for and against:

* **For:** members carry *flow-dependent* structure a stationary GP cannot: a front arriving at 14:00 in some members and at 17:00
  in others, a jet that is there or not. That is exactly what ruins launch-day predictions [12].
* **Against:** at the hobby scale ensembles are under-dispersed. The ERA5 10-member spread near the ground is 0.4-0.6 m/s
  against measured errors of 1.4-1.9 m/s ([17], [S]); the Sirks et al. study found the GFS ensemble spread smaller than the other
  error sources (dd 38); 0.25 deg (25 km) cells do not see terrain-induced winds at all [12].
* **Hybrid** [own]: use the members as the *prior profiles* and add the GP of 2.3 with the variance the ensemble lacks,
  `sigma_resid^2 = sigma_total^2 - sigma_ens^2(z)` (never negative), so the cloud is never narrower than the verification says it
  should be and keeps the member-to-member structure.
* **Best use now: the launch-window chart.** Run the study per forecast hour and member and chart P(inside the field) for the
  next 12 hours (the "go/no-go helper" of dd section 5). At 0.7-2 s per 1,000 runs [M] a day of hourly studies takes under a minute.

**Recommendation W3 - ensemble members as profiles with GP residual; launch-window chart.** *Source:* [3][5][12][17].
*Benefit:* go/no-go by hour; honest bimodality when a front is in the forecast. *Cost:* M-L: members as `Vec<Vec<WindLevel>>`,
a per-hour driver in app-core, a chart in Simulate; ensemble API call 1 per hour set. *Priority:* P2.

### 2.5 Surface layer, boundary layer, gusts

* **Surface layer.** The 10 m wind to the ground should follow the stability-corrected logarithmic law (Monin-Obukhov similarity;
  Businger-Dyer functions) rather than a constant: the AMS glossary gives the form [35]. Practical content [own]: neutral, `z0 = 0.03 m`
  (short grass): `U(2 m) = 0.72 U(10 m)`; at night the stable surface layer decouples and the wind at 100-300 m can be several
  times the 10 m wind, in the day mixing flattens the profile. The two model winds at 80 and 100 m (section 2.1) give a measured
  exponent per hour; use stable/unstable offsets from the forecast's 2 m minus 80 m temperature difference.
* **Low-level jet.** At the Great Plains site the IFS reproduced the jet's height but its core was 2 m/s too slow and the shear
  below it too small, from the model's coarse vertical resolution [12]. Launch fields in the plains and deserts at dawn are exactly
  this case: use the night multiplier and warn.
* **Terrain.** Mountain-foot sites show 60-85 deg direction error at night [12]. For hilly fields offer a WindNinja
  downscaling note (a mass-conserving diagnostic solver for surface winds in complex terrain, [36]) as a future option, not a
  dependency.
* **Gusts at descent scales.** Bowshock's gust is a first-order Gauss-Markov process with `tau = 1.5 s`, sigma a fraction of the
  mean wind (`flight/run.rs:124-127`). Measured effect [M, rebuilt model]: all-sigmas-zero with turbulence "Low" (5 %) gives a landing sigma of
  4-8 m. Under a canopy the body follows the wind with a lag `w/g` (0.6-0.8 s for a main, 2-3 s for a drogue: the dropsonde result
  of Hock and Franklin 1999 as summarised in [17]) so gusts shorter than a few seconds are filtered; what moves the landing is
  turbulence at scales `L/U` = tens of seconds (Dryden/von Karman, hundreds of metres; dd 3.4). With `T_L` about 60 s the same 5 %
  intensity gives `sigma_x ~ sigma_u sqrt(2 T_L T) = 0.2 x sqrt(2 x 60 x 141) = 26 m` against the 8 m now, about 105 m at "High"
  (20 %) [own]. The forecast supplies the intensity: 10 m `wind_gusts_10m` against the mean wind gives `sigma_u ~ (gust - U) / 3`
  for a 3 s gust [R] (U 5, gust 9 m/s: 27 %), better than a three-step preset.
* **After touchdown** a canopy that stays inflated drags the airframe downwind. It is not modelled by any tool in this survey, nor
  measured in any published data found; tracker logs record it (the transmitter keeps sending after landing; section 6).

**Recommendation W4 - descent-scale turbulence and forecast gust factor.** *Source:* [12][17] (lag), dd 3.4 (Dryden). *Benefit:*
the turbulence term grows from a few metres to the right tens of metres; turbulence follows the forecast. *Cost:* S: a descent
`tau` of `L/U` in `run.rs`, keep 1.5 s for the ascent's angle-of-attack response; one more variable in `forecast.rs`.
*Priority:* P3 (the GP of W2 already carries the mesoscale part).

### 2.6 What published rocketry dispersion tools and ranges do

| Tool / authority | Method (as published) | Wind | Recovery | Source |
|---|---|---|---|---|
| RocketPy `MonteCarlo` | Normal for each parameter, uniform choice for discrete ones; inputs and outputs logged as JSON lines; example of the Valetudo (80 mm, K motor): impulse 2.5 %, rail inclination +-1 deg, heading +-2 deg, drag +-3.8 %, drogue CdS +-15 %, recovery lag 1 +- 0.5 s, sensor lag 0.73 +- 0.16 s, ensemble member uniform over 10 | GEFS / ECMWF ensemble member, nothing else | no failure modes | [V][5] |
| OpenRocket (development documentation) | Independent normals / uniforms / lognormals per parameter, seeded streams per parameter; R50/R90/R95 empirical radii, 1-3 sigma ellipses with the 39/86/99 % warning; "increase the run count until the decision-relevant quantiles stabilize", bootstrap bounds as future work; cites FAA AC 450.117-1 (500-1,000 trajectories typical) | wind speed shift at every level, direction; no height correlation | deployment timing and one drag multiplier for all devices; per-device inflation and failure modes "future work" | [V][18] |
| Cambridge stochastic simulator (Box, Bishop, Hunt 2011) | GP wind-error profiles fitted to 5 years of forecast-minus-measured; multiplicative noise on aero coefficients; chute Cd sigma 0.1; one validation flight, 125 m miss inside the 1-sigma ellipse | height-correlated | | (dd 22) |
| NAR "Launching Safely in the 21st Century" (2005) | RockSim/Splash, **1,500 launches**, winds 0-20 mph from 320 deg with 45 deg sigma, rod 5 deg sigma, **10 % recovery failure**; landing maps with the pad; conclusion: place people and vehicles *crosswind* of the pads, set site- and wind-specific altitude limits so nothing leaves the field | | explicit failure branch | [V][16] |
| NASA Wallops (GSFC-STD-8009) | Dispersion "in terms of one, two, and three sigma ellipses for all impacting bodies"; effects listed: thrust offset and misalignment, aerodynamic error, **uncompensated wind**, launcher misalignment, weight and impulse error, ignition delay, flight history; "a statistically significant number of runs"; unguided rail vehicles **wind weighted**; the NOTAM area is the 2-sigma nominal impact dispersion | wind weighting, measured winds | | [V][19] §4.5.3.1.9, §4.3.3.4.6, §4.3.3.1.4 |
| NASA sounding rockets (dd 43, 44) | Wind weighting of launcher azimuth and elevation from pilot-balloon and radiosonde winds; 3-sigma impact dispersion of a guided vehicle 7.5 % of apogee | measured | | (dd 43)(dd 44) |
| Spaceport America Cup (ESRA IREC) | GPS tracking mandatory on every rocket "to expedite rocket recovery" (Rules & Requirements §2.4); the tracker must be powered independently of the flight computer; hardware that drifts outside "the safe recovery area" is abandoned or recovered at the team's expense; drogue descent 20-40 m/s, main at or below 450 m AGL, landing below 11 m/s, drogue and main in contrasting colours so a *drogue-only* descent can be seen; mission control gives the last received coordinates on request | | | [V][20] (DTEG §4.1, §4.8, §6.2-6.4, §6.7) |
| US rules (14 CFR 101.25, Class 2/3 high-power) | no uninvolved person or property within the greater of **a quarter of the maximum expected altitude** and 457 m (1,500 ft) | | | [V][21] §101.25(g) |
| NASA Student Launch (dd 46) | 2,500 ft recovery radius, 90 s descent, drift calculated for 0, 5, 10, 15, 20 mph | | | (dd 46) |

The common elements Bowshock lacks: a polygonal or radial boundary the cloud is scored against *with a stated probability*
(Wallops: ellipses for every impacting body; ESRA: recovery area; the FAR standoff is a ready check: P(landing within 1/4 apogee
of anything not ours)), failure branches (NAR), measured wind rather than forecast alone (Wallops wind weighting), and per-body results.

---

## 3. Recovery events

### 3.1 Failure modes as discrete probability branches

**Base rates.** The one large public tally is the NAR committee's analysis of 6,169 flights over seven years of one club's
logs (mostly model and mid-power; independent check against a second club): **8.5 % of flights had a recordable failure; 27 % of
the failures were in powered flight and 73 % after burnout**; shares of the failures: separation 28 %, lawn dart 23 %, unstable 19 %,
no chute 16 %, motor CATO 6 %, core sample 5 %, shred 2 %, motor unrestrained 1 %; "separation, lawn dart and no chute account for
93 % of *recovery* failures" [V][16]. A later coding of the same club's 13,670 logs [S][17] (an unreviewed analysis in a public repository; used
for orders of magnitude only) gives per-flight rates by installed impulse; for H-J: separation 2.6 %, lawn dart 1.6 %, core
sample 1.1 %, no chute 0.5 % (a floor; the miss audit adds up to 39 %); and, among flights with no coded mode, **tangled or partly
opened chutes 1.3 %, late ejection 0.7 %, early ejection 0.3 %** of all flights. Complex (staged or clustered) flights fail 2.1x as
often. **Dual-deploy electronics faults are too rare in those logs for a rate** (12 comments) [17].

**What the branches do to the landing** [M, rebuilt model], deterministic flights in the dual-deploy fixtures at the same 4 m/s profile
(primary body distance from the pad, impact speed):

| Branch | H128W: distance, impact | J350W: distance, impact | Note |
|---|---|---|---|
| Nominal | 308 m, 13 m/s | 688 m, 15 m/s | |
| Main opens at twice its altitude (early) | 318 m | 741 m | separated body +287 m / +1,543 m east |
| Main at half its altitude (late) | 303 m | 663 m | separated body -122 m / -1,119 m east |
| Main never opens (drogue only) | 300 m (97 %), 15 m/s | 643 m (93 %), 18 m/s | joint stays closed: one body |
| Drogue never opens (main only) | 158 m (51 %) | 431 m (63 %) | falls to the main's altitude first |
| Nothing opens (ballistic) | **133 m (43 %), 72 m/s** | **271 m (39 %), 91 m/s** | tumbling airframe |
| Main CdA x 0.5 (partial inflation) | primary unchanged | primary unchanged | separated body 473 -> 393 m / 2,614 -> 1,943 m east |

In these fixtures the nose is deliberately not tethered, so the nose-and-main-bay body is a separate body: it lands 225 m from the primary (H128W)
and **about 2.1 km from** it (J350W), a body that flies 439 s against the primary's 109 s. [M] A real,
tethered rocket would be one body; the lesson stands for a lost nose, a broken tether, a zippered airframe: the separated body is
where search effort is wasted. All numbers are for the nominal wind; the sensitivity of the *separated* body to the main's
altitude is 1.9 m of landing per metre of altitude (H128W) and 2.6 (J350W), so a 10 m altimeter sigma is 19-26 m of landing there
and nothing at the primary.

**Observations that matter for the search** [own, from the table]: (a) drogue-only, main-only and ballistic branches land **at or short of the
nominal point** (93-97 %, 51-63 % and 39-43 % of its distance) and so do not enlarge a 90 % contour (a
mixture's weight is small: 1-3 %); (b) a ballistic landing is 70-90 m/s: it is a safety event and a recovery of
parts, not of an intact rocket; (c) a *late* main moves the separated body toward the pad, an *early* one downwind and far.

**Model proposal** [own]. Per run and per device sample a branch with user-set probabilities (defaults from the table above, shown to the user as
priors, never hidden): *opens* (1 - sum), *late* (altitude x U(0.3, 0.8) or delay + U(1, 3) s), *early* (altitude x U(1.5, 3), or at apogee),
*partial or tangled* (CdA x U(0.3, 0.7)), *never opens* (trigger set unreachable; the simulator leaves the joint closed),
and for the whole recovery system *ballistic*. Tag every `MonteCarloRun` with its branch set. **Report the nominal cloud and each branch's
cloud separately, labelled with its probability**; never fold a failure case into the 90 % ellipse (as dd P1 already says, and as
the NAR maps do by plotting failures as a separate set of points [16]).

**Recommendation E1 - failure branches in the study.** *Source:* [16][17], [M] table above. *Benefit:* the flier sees *where
to look if the main did not come out* (and how fast it hit); the nominal contour stays meaningful. *Cost:* S-M: a `RecoveryFailures`
struct in `analysis.rs` (probabilities per branch), branch tag in `MonteCarloRun`, UI chips and per-branch colours in
`ground_track.rs`; the simulator already supports every branch (`Deploy::Altitude` of an unreachable value, device `cd_area`
scaling, `Descent` closed joints). *Priority:* P1.

### 3.2 Deployment timing and altitude errors

* Barometric altitude trigger: 10-15 m (dd P1). In RocketPy's Valetudo example the flight computer's sensor lag is 0.73 +- 0.16 s
  and the deployment lag 1 +- 0.5 s [V][5].
* Motor-ejection delay: NFPA 1125 tolerances as paraphrased by ThrustCurve: delay within 1.5 s or 20 % (whichever greater, up to 3 s) of
  the average [S][22]. A delay 1.5 s short deploys the canopy 1.5 s before apogee while the rocket still rises at about 15 m/s (g t); 1.5 s long deploys at 15 m/s downward; for the *landing*
  both are small (1.5 s at apogee is about 11 m of altitude), for the *loads* they are not (dd P7).
* Measured here [M]: the altitude sigma moves the *separated* body 19-26 m per 10 m and the primary not at all in the fixtures (the
  slope is from the 2x and 0.5x rows above; the primary row is pre-rebuild).

Nothing further to model; keep `deploy_altitude` and add a delay sigma for `Deploy::Ejection` and time triggers (S, in the same
struct as E1).

### 3.3 Canopy Cd and opening time

Distributions: NASA's CPAS project fits drag area, fill constant, over-inflation and timing to normal, log-normal or uniform
distributions chosen from test evidence rather than one generic shape [18][37 (abstract not read)]; (dd 3.1) gives +-20 % (1 sigma) for a canopy with
data and +-30-45 % for an unvalidated rating, and Box et al. use 10 %. Effect [M]: 10 % CdA gives 14-44 m of landing sigma, 20 % gives 28-88 m,
i.e. second to the wind but, unlike every other vehicle term, *symmetric around a shifted mean* (a lognormal draw lengthens the
along-wind tail). Keep the log-normal; give the user the presets of dd P5 (0.10 fitted, 0.20 default, 0.35 unknown); correlate drogue
and main weakly (same family, same air density), a +0.3 correlation widens the sum by about 14 % [own]. Opening time
(`t = 8 D/v` clamped 0.2-1.5 s) changes the landing by under 1 % (dd 3.2): not worth a distribution for recovery.

### 3.4 Separated bodies, tethers, ballistic fallback

* Bodies are already flown separately (`flight/descent.rs`, `branch.rs`); a joint that never opens keeps its bodies one. Recovery needs
  *which body has the tracker*. `MassRole::Tracker` is a part role in the model; the recovery plan knows which section each
  component sits in. **Recommendation E2:** label each body's cloud with "tracker" or "no tracker" and, for the body without one,
  state the search task: its contour, its landing distance relative to the tracked body, its expected visibility (colour, size).
  *Cost:* S (a lookup from the part tree to the body index in `bowshock-app-core`); *priority:* P1 (inside R3).
* A tether that fails, a zipper, a nose that separates untethered, a drogue-less main-bay: all are *branches* (3.1), each with a
  landing 1-2 km from the primary in the fixtures. Where to put the probability: the tether break is a structural event the
  loads work (dd P7) can predict; until then it is a user prior.
* Ballistic fallback: already flown as the tumble state of dd P2 ([M]: 39-43 % of the nominal distance; 72-91 m/s). Show it as
  its own point with its impact speed and kinetic energy (the NAR study's metric: "a one-pound rocket with 140 ft/s terminal velocity
  impacts with 410 J" [16]; the Student Launch limit is 75 ft-lbf, dd 46).

---

## 4. Vehicle uncertainty

### 4.1 Aerodynamic model-form error by Mach band

*Rewritten 2026-12-08 after the aero rebuild.* The first version of this report found the flight apogee 13 % low (14 of 15 flights) and
recommended a Mach-banded drag sigma plus a bias warning. The rebuild (`docs/aero-changelog.md`, term by term) removed that bias and the
workstream added exactly the layer asked for: a calibration of named published terms against the measured registry, and a model-form
uncertainty per quantity and Mach band (`docs/aero-calibration.md`), scored against the registry and against real altimeter apogees
(`docs/validation.md`). What they say:

**Flight apogee against measured apogee** (`docs/validation.md`, % of the measured barometric or tracked apogee, model read as the altimeter would):

| Peak-Mach band | holdout n | mean abs error | bias | worst | training n | mean abs error | bias |
|---|---|---|---|---|---|---|---|
| subsonic | 9 | 8.0 % | +7.2 % | 26.2 % | 3 | 5.2 % | -3.4 % |
| transonic | 7 | 7.7 % | +5.4 % | 17.8 % | 1 | 2.2 % | -2.2 % |
| supersonic | 4 | 9.1 % | -8.8 % | 16.6 % | 1 | 10.2 % | +10.2 % |
| high (2.5-5) | 2 | 12.0 % | +12.0 % | 13.2 % | 1 | 3.0 % | +3.0 % |
| **all** | **22** | **8.5 %** | **+4.1 %** | **26.2 %** | **6** | **5.2 %** | **+0.1 %** |

The holdout is not sealed (the scorecard says so), the fixtures are single-stage rockets with one altimeter each, and fixture confidence
is "low" for several of the largest errors (the UND full-scale flights, +11 % and +26 %, the Hyperion-II +16 %). The sign has flipped
from the first version: the model now over-predicts the holdout apogee by 4 % on average (7 % for the subsonic flights, the ones most
fliers fly), with single flights from -17 % to +26 %.

**Model-form sigma per Mach band** (`docs/aero-calibration.md`; `tau` is the one-sigma error for a new configuration of the same kind:
`exp(delta)` multiplies drag and normal-force slope, `delta` calibres are added to the centre of pressure; leave-one-configuration-out
estimates, shrunk to the literature value where fewer than four configurations inform a band):

| Quantity | M < 0.6 | 0.6-0.9 | 0.9-1.3 | 1.3-2.5 | 2.5-4 | > 4 |
|---|---|---|---|---|---|---|
| zero-lift drag CD0 (log) | 0.180 | 0.155 | 0.266 | 0.167 | 0.120 (prior) | 0.200 (prior) |
| normal-force slope CNa (log) | 0.080 (prior) | 0.117 | 0.083 | 0.045 | 0.050 | 0.150 (prior) |
| centre of pressure Xcp (calibres) | 0.586 | 0.554 | 0.827 | 0.463 | 0.679 | 0.600 (prior) |

Held-out coverage of the 68 % / 90 % interval: CD0 92 / 98 % (6 configurations, 377 points), CNa 73 / 93 % (7, 255), Xcp 88 / 98 % (7, 270);
training leave-one-out 68 / 90, 82 / 92, 88 / 92 %. Every quantity's 90 % interval holds on the holdout. The drag sigma is **15-27 %**, not the
8-15 % this report first proposed: the first guess was too small, and it is 3-5 times the app's 5 % `cd_scale`. **No calibration factor survived
the acceptance rules**: the shipped model is the physics-only build-up plus this uncertainty layer, and the residuals are recorded as physics
gaps (the log drag error grows with body fineness, r = +0.79).

**Apogee interval against the measured flights** (`scorecard --level3`, 400 Monte Carlo runs per variant, thrust 3 % and mass 2 % in every row;
22 flights that can be flown here, 6 training and 16 holdout; evaluation only, nothing tuned on it):

| Dispersion | measured apogee inside the 68 % / 90 % interval, all 22 | holdout 16 |
|---|---|---|
| thrust + mass only | 0.36 / 0.59 | 0.25 / 0.56 |
| + the app's scalar drag `cd_scale` 5 % | 0.45 / 0.59 | 0.38 / 0.56 |
| + aerodynamic model form (`aero_model_form = 1`, replaces the scalar) | **0.82 / 0.95** | **0.75 / 0.94** |

With 22 flights the coverage has a standard error of 0.08-0.10, so 0.82 / 0.95 is consistent with nominal 68 / 90 %, and the app's
present interval (0.45 / 0.59) is clearly too narrow. The one flight outside the model-form 90 % interval is a full-scale UND flight 26 % high.

**What the Monte Carlo hook does now** (`Dispersion::aero_model_form`; 0 off, 1 the estimated uncertainty, other values scale it; default 0):
each flight draws once, from a stream of its own, a smooth-in-Mach multiplier on the build-up drag (also for dropped stages and descent bodies)
and a perturbation of the rigid body's normal-force slope and centre of pressure, with the damping and pitch stiffness that follow. `tau` is
inflated by the distance of the vehicle from the training configurations (1.3 median, up to 2.5) and by 1.5 for components with no validation
data (tube fins, pods, a boattail behind fins). It **replaces** the `cd_scale` draw (that stays at 1; a non-zero `cd_scale` then has no effect).

**What it does to the study [M, rebuilt model]** (4 m/s profile, 2,000 runs, fixtures of section 1.3):

| | apogee sd, bundled / H128W / J350W | landing sigma E, model-form draw alone | landing R90, all shipped sigmas with `cd_scale` -> with the draw |
|---|---|---|---|
| `cd_scale` 5 % | 2.7 / 2.8 / 3.1 % | 27 / 8 / 19 m | 409 / 134 / 308 m |
| `aero_model_form = 1` | **12.5 / 13.4 / 13.7 %** | **126 / 41 / 88 m** | **462 / 150 / 335 m (+13 / +12 / +9 %)** |

The bundled example's apogee interval goes from 656-717 m (5-95 %) to 549-821 m; no draw produced an unstable or tumbling flight in 2,000 runs
(impact speeds unchanged: 99th percentile 6.6 m/s for the bundled example), although `tau` of the CP is 0.46-0.83 calibre. The model-form
draw is now the second-largest term of the landing cloud after the wind, through the time aloft (apogee x descent time), not through the drag
under the canopy.

**Is turning it on in the app a quick win? Yes: P0.** `dispersion()` in `bowshock-app-core/src/aero.rs` (line 195) has `aero_model_form: 0.0`; setting it to 1.0
is a one-line change that moves the app's apogee coverage from 59 % to 95 % at the 90 % level for the price of a 9-13 % wider landing R90. It
needs a label and three cautions: (1) the app's "drag 5 %" field stops acting (hide it or say so; do not let the two be summed); (2) the apogee
spread displayed jumps from about 3 % to about 13 %, so call it "model-form uncertainty (calibrated on 30 configurations)", not "drag"; (3) the draw
is for a *new* configuration of the kind: a rocket the user has already flown and measured deserves a narrower one (see below). The runs stay
reproducible and the draw has its own stream, so no other result moves.

**What is still missing for recovery:**
1. **App exposure**: no switch or label in Analyze, no readout of the apogee interval or of P(apogee above `SiteCopy.waiver_ft`) (a second quick win, since
   the runs already hold the apogee), and no statement of which flights the 95 % was measured on.
2. **CNa and CP draws reach weathercocking in the rigid-body model, but nothing reports it.** The study does not record the apogee position or the
   stability margin, there is no separate switch for drag versus normal force and centre of pressure, so the weathercocking contribution to the
   landing cannot be separated from the time-aloft contribution, and the vertical-flight Level 3 test (wind, rail, canopy at 0) does not exercise it. A
   `Dispersion` switch per field (drag, CNa, CP) plus apogee position and minimum margin in `MonteCarloRun` is a small change and makes the CP sigma checkable.
3. **Interaction with `cd_scale`**: replaced, as above; for flights on a CFD drag table the draw multiplies the build-up drag only, so its effect on a
   CFD-table flight is untested (the documentation says to use `cd_scale` for a CFD table's own scatter).
4. **The descent is outside the model-form layer**: the airframe drag under a canopy and the tumble drag (`HANGING_CD`, 0.56 / 1.42) have no validation data
   and no sigma beyond the canopy's 10 %; only the apogee interval was validated, **not the landing**. Item 5 of the roadmap (freeze, import, score) is
   what turns the landing cloud into a calibrated statement.
5. **Conditioning on the user's own flight**: a draw for "a new configuration" is wide (apogee sd 13 %) for a rocket whose altimeter log the user holds. Conditioning the
   configuration part of the draw (the `rho` share) on one measured apogee would cut the apogee spread and the along-wind width of the landing cloud; M effort, and it
   is the "fit from flight" of dd P5 done with the new uncertainty model.
6. **The subsonic bias**: +7.2 % on the nine subsonic holdout flights means a symmetric interval sits low for the most common flights; a bias is the aero
   workstream's to remove, not the study's to sample.

### 4.2 Thrust variability per motor

Certification: NFPA 1125 as paraphrased by ThrustCurve (2001 edition): at least 10 samples for model motors and **2 for high power**;
total impulse standard deviation must not exceed **6.7 %**; delay within 1.5 s or 20 %; average thrust within 20 % (or 10 N for high
power); "most modern manufacturers hold tighter tolerances" [S][22]. ThrustCurve's download API returns the simulator data files uploaded for a
motor, so several curves per motor exist for some motors (not counted here) [22]. Bowshock's default of 3 % impulse is therefore a
reasonable commercial default; a 6.7 % study is the certification ceiling. Effect [M, rebuilt model]: 3 % impulse is 27 m (cert) and 11 m (J350W) of
landing sigma; 6.7 % about 2.2x that. Weight of evidence is thin; **recommendation V2:** keep one impulse sigma, add burn-time sigma
(RocketPy's example uses 19 %!) only when the motor DB has several curves for the motor to compute it from. *Cost:* S-M in
`bowshock-motors`. *Priority:* P3.

### 4.3 Weathercocking and the rail

The rigid-body model (default) flies the attitude: a stable rocket weathercocks into the relative wind after the rail, a ballistic
trajectory moves *upwind* (the NAR study shows low-power trajectories at 0 and 10 mph, with thrust-to-weight 6-20, "the effects of
weathercocking are substantial" [16]; NASA Glenn's beginner pages describe the mechanism [S]). Sampled since the rebuild, when `aero_model_form` is on:
the CNa and CP draws (CP sigma 0.46-0.83 calibre, section 4.1), which perturb the rigid body's stability margin; not sampled: CG and the off-rail
disturbance. Rail tilt 1 deg gives 21-44 m of landing sigma [M]. The NAR study's rule that a rocket should be guided "until they have attained a forward velocity of at least 4 times
the velocity at which the wind is blowing or gusting" [16] is a usable trigger: when `rail_exit_speed / wind < 4`, the angle-of-attack kick at the rail
end is large; widen the launch-angle sigma by `atan(wind / rail_exit_speed)` [own]. Sample CG by +-0.1 caliber (a measured CG is good to a few millimetres,
[own]); the CP part is the model-form draw, which should report the minimum stability margin it produced (section 4.1, missing item 2).
**Recommendation V3:** off-rail kick and CG sigma; report margin and apogee position per run. *Cost:* S-M (`Tweaks` gains `cg_shift`; `Launch` gets the kick; two fields in `MonteCarloRun`). *Priority:* P3.

---

## 5. Outputs a flier can use

### 5.1 Probability maps and contours, per body

* Show **R50, R90, R99** (empirical radii about the sample mean, nearest rank, as OpenRocket does [18]) and a probability *map*, not
  just a 95 % ellipse. Honest labelling matters: the 1, 2, 3-sigma ellipses of a bivariate normal contain **39, 86, 99 %**, not
  68, 95, 99.7 % [18].
* **Ellipse or density?** For a unimodal single-body cloud the ellipse is good: for the bundled example's 20,000-run population
  (axes 219 x 156 m) a Gaussian predicts radii of 220 / 410 / 596 m for 50 / 90 / 99 % against 217 / 409 / 623 measured
  (-2 %, 0 %, +4.6 %) [M]. It fails where recovery needs it most: **mixtures** (nominal plus failure branches), truncated tails
  (wind speed clipped at zero, a lognormal CdA) and the terrain- and boundary-masked cloud. There use a **highest-density-region**
  contour of a Gaussian kernel estimate (Hyndman 1996 [28]): grid the samples, smooth with bandwidth `h = n^(-1/6) sigma` per axis
  (Scott's rule for two dimensions [R]), take the density value below which `1 - p` of the *samples* lie as the contour level for the probability `p`; trace
  with marching squares. Cost: no new dependency; 200 x 200 grid, a separable blur.
* **How stable is the contour?** Show it. With `n` runs the one-sigma relative error of `R_p` for a 2-D normal is
  `sqrt(p(1-p)) / (f(R_p) R_p) / sqrt(n)` with `f(r) = (r/s^2) exp(-r^2/2s^2)`: **0.72/sqrt(n) for R50, 0.65/sqrt(n) for R90, 1.08/sqrt(n) for R99** [own].
  Measured on a 20,000-run population by bootstrap [M]:

  | n | R50 | R90 | R99 |
  |---|---|---|---|
  | 100 (today) | 7.5 % | 7.6 % | 11.1 % |
  | 400 | 3.8 % | 3.7 % | 6.2 % |
  | 1,000 | 2.5 % | 2.4 % | 4.1 % |
  | 2,000 | 1.5 % | 1.7 % | 3.1 % |
  | 4,000 | 1.1 % | 1.1 % | 2.2 % |

  The theory (6.5 / 10.8 % at n = 100) is slightly optimistic. Show "R90 = 409 m +-2 %" (a bootstrap interval) next to the number and let
  the run count grow until the interval reaches a target (OpenRocket's own documentation says the same: repeat "until the
  decision-relevant quantiles stabilize" [18]).
* **One panel per body**, ordered by what the flier must find: the tracked body, then each untracked body. Never one ellipse for
  the whole flight.

**Recommendation O1 - per-body probability map with confidence.** *Source:* [18][28]; [M] table. *Benefit:* contours that mean 50/90/99 %,
that show their own noise, valid for mixtures. *Cost:* M: `bowshock-sim/src/landing_map.rs` (KDE, HDR levels, contour polygons, bootstrap
interval; ~400 lines with tests); `Spread` gains radii; drawing in `ground_track.rs` (raster tint plus polylines); readout rows in
`bowshock-analyze/readout.rs`. *Priority:* P0 (with R3 of the roadmap).

### 5.2 A boundary the cloud is scored against

`field_radius` is a circle. The IREC "safe recovery area" and every club's field are polygons; the FAR standoff is a distance from
the *neighbours*. Allow a drawn or imported (KML) boundary and no-go areas (a road, a lake, a neighbour's property, a power line)
and report **P(inside the field)**, **P(in each no-go area)** and **P(within a quarter of apogee of anything not ours)**
(14 CFR 101.25(g) [21]) per body. NAR's best practice is the same idea at club scale: choose the launch altitude and the wind
limits so that the 90 % contour stays inside the field [16]. *Cost:* S-M (polygon in `Conditions`, point-in-polygon on the samples;
KML import is the parser of 5.5 run backwards). *Priority:* P1.

### 5.3 Terrain-aware landing

* **Fly over the terrain.** `SimInput.terrain` already makes a flight land on the DEM; Analyze never passes it. Share the
  `Arc<Terrain>` across the runs (it is immutable) when the flight has a location. Effects: the landing altitude, the time under the
  last canopy (a 60 m rise shortens a 5 m/s descent by 12 s), the slope at the landing point. Deployment altitudes stay relative to the
  pad (a barometric altimeter is zeroed at the pad), which the simulator does and documents (`input.rs`).
* **Landing altitude and slope** for the search sheet (ground the searcher must cross), from the same heightfield.
* **Line of sight** [own]. Tracker radios are line of sight; Featherweight's own manual says that when a rocket lands "beyond the line of
  sight to the ground station, because of terrain features or the Earth's curvature, LoRa communication is blocked" and the
  user goes to the last in-flight packet; it also has a "lost rocket" relay through other fliers' airborne trackers [V][23]. The
  heightfield is *polar about the pad*, so a radial horizon scan from the pad (antenna 2 m) is a loop over the segments: P(landing in
  terrain shadow from the pad) per body is cheap and tells the flier whether to expect the last packet to be the high one.
* **Hazard layers** (water, tree cover, roads, power lines) from OpenStreetMap or a land-cover raster: the NAR study notes that
  the fatalities in sport rocketry were all from attempted retrieval from power lines [16] (footnote 3). Useful, but data licensing and fetch
  dominate the cost: L, P3.

**Recommendation T1 - terrain in the study; landing altitude and shadow probability.** *Source:* Bowshock's own terrain [33][V code]; [23]. *Benefit:*
correct time-under-canopy on hills, a number for "will I lose the signal". *Cost:* M (pass `terrain` from the flight's `Terrains::of(site)` into the
Analyze job, which means reaching the Simulate terrain cache from app-core: the one structural cost; radial horizon scan ~80 lines).
*Priority:* P2.

### 5.4 Drift under drogue and under main; time aloft; time on the ground

* Record each run's position at apogee, at every deployment and at touchdown (events are already produced by the simulator). Show
  (a) the **apogee cloud** ("where to look first"), (b) the **main-deployment cloud**, (c) the drift budget per phase and the one-at-a-time
  sensitivities (dd UX ideas).
* Time aloft per phase gives the countdown in the live view ("ground in 45 s").
* **Time on the ground** is a tracker question: a Featherweight tracker draws about 86 mA average, so a 400 mAh cell gives about 4.5 h of
  continuous operation; a tracker that loses its ground station goes into a lost-rocket mode five minutes after landing and sleeps
  progressively longer, 8 s at first and about 1 min after a day [V][23]. A BigRedBee LoRa tracker logs 20 minutes of flight data and reports at 1 Hz [V][24]. The
  recovery clock the flier needs: **battery endurance, sunset (no flight and, for safety, no search in the dark; 14 CFR 101.25(d) is a
  flight rule [21]) and the drag that a wind of 10 m/s gives an inflated canopy**. *Cost:* S: a tracker catalogue (mAh, mA) in
  `bowshock-parts`, sunset from latitude and date. *Priority:* P3.

### 5.5 KML and GPX for phones

* **KML** (OGC KML 2.2, [32]): one `Document`, a folder per body; `Placemark`s for the pad, the nominal landing, the apogee and
  main-deployment points; a `Polygon` (`clampToGround`) per contour with a translucent `PolyStyle` and the probability in the name and
  description; a `gx:Track` for the nominal ground track; the field boundary. Google Earth and common phone apps read it [R], and the
  Featherweight, BigRedBee and Altus Metrum trackers all export KML of the flight [V][23][24][25] (TeleGPS exports CSV and KML; the Featherweight app
  exports a KML of the flight; BigRedBee downloads a KML), so the users' tool chain exists.
* **GPX 1.1** ([32]): waypoints (`wpt`) for the search list ("1: 38 % - 6 min walk"), the pad and the last packet; a `trk` per contour
  (GPX has no polygon, a closed track is the convention); a `rte` for the walking order. Hiking apps and handheld GPS units read it.
* Coordinates: the flight's `Location` plus east/north offsets (a local tangent plane is within 0.01 % at 10 km) and WGS-84 for exactness.
  The export needs a site latitude/longitude: prompt for one if the flight has none.
* Hand-written XML with proper escaping, no dependency.

**Recommendation O2 - KML/GPX export.** *Source:* [32], tracker manuals [23][24][25]. *Benefit:* the cloud, the contours and the search
list on the flier's phone, offline, with no new hardware. *Cost:* S: `bowshock-app-core/src/export/{kml,gpx}.rs`
(~250 lines + tests), a button on the Map view next to "Dispersion in Analyze". *Priority:* P0 (a quick win).

### 5.6 "Where to walk first"

An ordering problem on the probability map. Classical search theory (Koopman, Stone) says: allocate effort where the *marginal*
detection per unit effort is highest, and with a uniform cost per cell, visit cells in decreasing probability [R]. With unequal cost, use the ratio. The
inputs Bowshock has or can get: cell probability (5.1, after the terrain/hazard masks), the searcher's start (the phone's position, else the
pad), the ground slope (5.3) and a walking speed from Tobler's hiking function `v = 6 exp(-3.5 |slope + 0.05|)` km/h [R], and a *sweep width* (how far
away the object is seen: a user setting, about 50-100 m for a bright canopy, 5-15 m for an airframe in tall grass [own guess]).

**Greedy index** [own]: score of a cell `p_i x P(detect | swept) / t_i` with `t_i` the time to reach and sweep it from the *current* position; pick the
best, move, repeat (a greedy orienteering heuristic; for 20-40 waypoints a 2-opt pass is enough). Output: three or four waypoints with their cumulative
probability of detection and the elapsed time ("50 % found by 20 min"), as GPX waypoints and on the map. With a last packet (5.7) the prior is
the conditional cloud, usually a few tens of metres wide.
*Source:* [R] for the theory (Koopman 1956-57, Oper. Res. 4-5; Stone 1975, *Theory of Optimal Search*; Tobler 1993, NCGIA TR 93-1: not re-read); the
radiosonde-chasing community's tools (SondeHub tracker, predicted landing areas) address the same recovery task [27] [S].
*Benefit:* turns a map into a plan. *Cost:* M (cell grid from 5.1/5.3; greedy loop; 300 lines). *Priority:* P2.

### 5.7 Live updating from the tracker's last packet

**Hardware.** All of the common trackers send position about once a second: the Featherweight tracker once a second over LoRa at 915 MHz
(and logs 10 Hz in ascent, 1 Hz in descent, 6,144 samples; its ground station has a USB serial port with ASCII text packets starting `@`) [V][23];
the BigRedBee LoRa trackers send a report at 1 Hz and store 20 minutes [V][24]; Altus Metrum TeleGPS logs one sample a second by default (32 bytes) and
streams telemetry to a TeleDongle/TeleBT, exporting CSV and KML [V][25]; the Eggfinder transmits NMEA that is logged with an OpenLog [S][26];
IREC recommends APRS for custom trackers (the APRS101 specification, linked from [20]). A common minimum: time, latitude, longitude, GPS altitude,
(speed). **Input options by cost:** (1) paste or load the CSV/KML after the flight (S); (2) a text-file watcher on the tracker app's log; (3) serial from the
Featherweight ground station or a KISS/AGW TNC for APRS (M, platform-specific).

**What the literature says the update buys.** Fields et al. (balloon payloads, 11 missions) replace the forecast winds by the winds measured during the ascent, fit
the descent rate to the GPS altitude track (`Cd_est = 2 m g / (rho A v^2)`) and re-predict at every step: **36 % of the range before launch, 3.5 % at burst, 2.1 % a quarter of the way
through the descent** [V][14]. SondeHub's tracker uses Cambridge's Tawhiri with GFS winds for its predictions [V][27], re-run from the latest telemetry [S]; the amateur sonde trackers go further and fit
the descent rate and measured drift [S].

**What it buys a rocket** [M, rebuilt model, linear-response calculation, 2 m/s GP with 500 m depth, observation noise 0.7 m/s, wind weighting
of the bundled example; seconds in each height band under the canopy: 2, 5, 8, 16, 21, 31, 44, 15 s for the nodes at 0, 20, 50, 100, 200, 300, 500, 750 m]:

| Winds observed down to (apogee 686 m) | Remaining landing sigma (per axis) | Share of the unobserved sigma (230 m) | Approx. R90 |
|---|---|---|---|
| nothing (pre-launch) | 230 m | 100 % | 494 m |
| 500 m | 121 m | 53 % | 260 m |
| 300 m | 67 m | 29 % | 144 m |
| 200 m | 39 m | 17 % | 84 m |
| 100 m | 16 m | 7 % | 35 m |
| 50 m | 6 m | 3 % | 14 m |

The wind from the *descent* is what is measured, so the conditioning is Gaussian-process regression (optimal interpolation): the
observed layers above carry information about the unobserved layers below through the error correlation, most strongly for the nearest layers.

**Algorithm** [own, in the spirit of [14]]:
1. *Phase detection* from the packets: apogee (sign of the vertical rate), drogue (a rate plateau), main (a second plateau), touchdown (speed near zero).
2. *Fit the descent*: the sea-level descent rate `K` with `v(z) = K sqrt(rho0 / rho(z))` over the recent samples, weighted to the newest (the canopy in use now, hence the CdA the
   next layer will use); posterior `sigma_K` of 3-5 %. Replace the nominal CdA of the *current* device by the fitted one, and scale the not-yet-opened device's CdA by the observed
   ratio only with a wide prior.
3. *Measured wind*: ground velocity of the body is the wind with a lag correction `u = s + (w/g) ds/dt` (`w` the descent rate; under a 25 m/s drogue the correction is 0.2-1.8 m/s,
   under a main under 0.2 m/s above 50 m) [17] (dropsonde method of Hock and Franklin 1999, not re-read), smoothed over about 10 s to remove the swing on the shock cord (period `2 pi sqrt(L/g)`: 3.5 s for 3 m of line).
4. *Condition the GP* on the observed band; draw posterior wind profiles for the layers below; keep the unobserved part of the model (gusts, CdA of the unopened main, branch probabilities).
5. *Re-fly the remainder* from the current position, velocity, time and altitude: only the descent, a few hundred time steps; **2,000 runs in well under a second** [M, 0.6 ms a run on the whole flight]. Update at 1 Hz or every few seconds.
6. *Final approach*: a position-velocity filter over the last 30-60 s (GPS noise 3-5 m, the canopy swing) takes over the nearest layers.
7. *When packets stop*: persist the last packet, keep the conditional prediction, offer the last fix as the first waypoint, and use the terrain shadow (5.3) to say whether the gap
   was expected. The Featherweight lost-rocket relay (the tracker transmits again after five minutes on a shared channel) means a late packet may still come [V][23].
8. *Outputs*: current position, predicted landing with R50/R90 contours, time to ground, the descent-rate fit and its residual (a warning for a failed main: the fitted CdA drops by an order of magnitude).

Evidence boundary: no published check of a hobby rocket's *descent-derived* wind against a sounding; the nearest case is the RS41 descents against forecast, which scatter by about 2 m/s,
the two errors combined [V][13]. The canopy glide is the unbounded bias term (dd 3.3; [17]).

**Recommendation L1 - predict from the last packet (batch first, live second).** *Source:* [14][13][17], [M]. *Benefit:* the largest accuracy gain available anywhere in this report
(3x smaller cloud with 300 m of a 686 m apogee to go, 14x at 100 m), exactly when the flier needs it. *Cost:* M for the batch version (CSV/KML import, phase
detection, descent fit, GP conditioning, the remainder re-flight: `bowshock-sim` gets a "start from state" entry beside `air_start`; `app-core` gets a `tracker` module; a window in
Simulate); L for live serial/APRS input. *Priority:* P1 (after W2 and R5).

---

## 6. Validation: published comparisons and how Bowshock can collect its own

**Published predicted-versus-actual landings** (all small; none for OpenRocket or RASAero; dd 2.4):

| Case | Prediction | Result | Evidence |
|---|---|---|---|
| Cambridge rocket simulator, one flight (dd 22) | GP-wind Monte Carlo | 125 m miss inside the 1-sigma ellipse; the authors say one flight "can tell us nothing" about the uncertainty | [V] |
| Hobby flight, OpenRocket and Featherweight tracker (dd 15) | OpenRocket at two wind settings | simulated and measured lateral distance both 840 ft; one flight | [V] |
| JAXA RATS capsule (Yamada et al. 2022) | Earth-GRAM Monte Carlo and GFS forecast trajectories | actual landing inside the 1-sigma GRAM ellipse; latest GFS forecast about 1 km away; forecasts 80 h out within 2 km | [V][15] |
| 11 balloon-payload missions (Fields et al. 2013) | pre-launch GFS prediction; in-flight updating | 36 % -> 3.5 % -> 2.1 % of range | [V][14] |
| 26-30 stratospheric parachute drops (Sirks et al.; dd 38-39) | GFS-based with an uncertainty model | miss about 3.5 % of drift, sigma about 2 km | [V] |
| RIT, 2,900 radiosonde tracks (dd 16) | GFS, NAM, HRRR replay | about 250 m at 3 min growing like sqrt(t) | [V, abstract] |

**How Bowshock can build its own record**, in the order of effort:

1. **Freeze the prediction at launch.** When a flight launches, store with it: the forecast snapshot (model, run time, lead, the profile), the dispersion settings, the sample
   landings of every body (or their KDE), the field and the site. A few kilobytes in the flight record (`FlightDef` in `bowshock-model/src/flights.rs`). Cost S; without it nothing else works.
2. **Tracker-log importer** (Featherweight CSV/KML, TeleGPS CSV/KML and `.telem`, BigRedBee KML, NMEA from an Eggfinder/OpenLog): extract the landing point (the last stationary fix), the post-landing
   movement (canopy drag, which is visible in 1 Hz data after landing), the descent profile and **the wind-from-descent profile** (5.7 step 3). Cost M; the same parser feeds L1.
3. **Score each flight**: the miss vector; the Mahalanobis distance under the predicted covariance (expected chi-square with 2 d.o.f.: half of landings should fall inside the R50
   contour); the *probability level at which the actual landing lies* (its highest-density rank), which for a calibrated forecast is uniform across flights (the probability-integral-transform check of Gneiting, Balabdaoui and Raftery 2007
   [31]; the multivariate rank histograms of Gneiting et al. 2008 for 2-D wind ensembles [31]); and the wind residual by height band (forecast minus descent wind), which is a direct measurement of `sigma(z)` and `L` for W2.
4. **Replay public radiosonde descents** (Wyoming, IEM, SondeHub's open telemetry API [9][10][27]): thousands of parachute descents with GPS tracks, known landings and known soundings, the method of
   the RIT study (dd 16) and Sirks et al. It calibrates the wind-error model and the descent integrator before a single rocket log exists. The Open-Meteo historical-forecast archive provides the forecasts as issued [4].
5. **A small public benchmark set.** The scorecard already keeps 28 public flights with a measured apogee (22 holdout and 6 training; `crates/bowshock/assets/validation/flights/*.json`, flown by `bowshock-sim/tests/scorecard/flights.rs` [39][40]); extend that record, not a new one, with what a landing check needs: the tracker's landing point and descent log, the forecast used (model, run, profile) and the prediction, with the flier's permission and licence (the apogee-only fixtures are public facts; a GPS log is the flier's data). And, optionally, **opt-in sharing of anonymised residuals** (height-band wind residual, miss in units of the predicted R50; no location or time).
   Sample size is the problem: a coverage check with 20 flights cannot tell 90 % from 70 % (the Clopper-Pearson interval for 18 of 20 is about 68-99 % [R]); that is why the sonde replay (item 4) comes first.

**Recommendation R5 - freeze, import, score.** *Source:* [14][15][31]. *Benefit:* the first published hobby predicted-versus-measured record, and the calibration data for W2's sigma and L.
*Cost:* M (items 1-3), L with the shared set. *Priority:* P1.

---

## 7. Sampling and performance

### 7.1 Cost today [M]

Rebuilt model, release build, 10-core machine: 100 runs of the Monte Carlo of the bundled example take 66 ms; 20,000 runs 11.8 s, i.e. **0.6 ms per run, about 1.2 s for 2,000**
(0.6-1.4 s per 1,000-run study over the three fixtures). Pre-rebuild `sim_timing` figures for the other fixtures: 71 ms per 100 runs (H128W), 135 ms (J350W, with a 424 s
separated body), 195 ms (the two-stage example with a booster branch); the rebuild did not change the flight loop's cost class. The model-form draw adds one draw per run and no measurable time.
A launch-window chart (24 hours x 2,000 runs) is about half a minute. Compute is not the constraint.

### 7.2 How many runs; Latin hypercube; quasi-Monte Carlo

* **Counts**: section 5.1's table. Choose `n` by a confidence target rather than a constant: the bootstrap interval of R90 below 2-3 % (about 1,000-2,000 runs for one body), R99 below 4 % (about 4,000-10,000), a single failure branch of weight `w` needs `n w` of at least
  100 samples to draw its own contour (3 % weight: 3,000 runs). FAA AC 450.117-1 quoted in [18] gives 500-1,000 trajectories as typical for a normal-trajectory case, not as a convergence guarantee; Wallops asks for a "statistically significant number of runs" [19] without a figure.
* **Latin hypercube (LHS)** [V theory: Dong and Nakayama 2017 show the LHS quantile estimator is asymptotically unbiased with smaller variance than i.i.d. sampling and give confidence intervals for it [29]; Operations Research 65(6)]. Measured [M, pre-rebuild; a property of the sampler, not of the aero, so not repeated]: five Gaussian dimensions (rail x and y, wind speed, wind direction,
  canopy CdA), 200 runs, 100 replicate studies of each kind on the bundled example: standard deviation of the study's sigma_E 9.6 -> 3.8 m (5.2 % -> 2.1 %), sigma_N 7.9 -> 4.8 m, **R90 17.4 -> 11.8 m (5.1 % -> 3.4 %; a variance ratio of 2.2, so LHS at n = 200 matches plain sampling at about n = 440)**, R50 5.7 % -> 3.5 %. The gain is largest for moments, smaller for tails, free, and keeps the seed reproducible.
* **Scrambled Sobol'** (Owen-scrambled, Burley 2020 [30]; a small Rust crate `sobol_burley` exists) gives faster-than-1/sqrt(n) convergence for smooth integrands [R] but breaks the "one more run just adds a point" property unless `n` is a power of two; use it for the leading dimensions only.
* **Effective dimension is low.** The landing offset from the descent wind is a *linear* functional of the wind error: `dx = sum_j T_j e_j`, with `T_j` the time spent in the tent of node `j`. With a 20-dimensional GP the landing depends on only **two** Gaussian combinations (east and north) to first order. So: draw those two with a 2-D stratified/Sobol' design (a rotated, stratified radial sampler gives the tails of the 99 % contour cheaply), the orthogonal 18 dimensions i.i.d.
  (they matter only through the nonlinearity), plus the vehicle terms by LHS. [own]

### 7.3 A cheap, exact-enough surrogate for the wind part: wind-weighting

Sounding-rocket ranges have computed this for decades: NASA's SENS-5D program computes "the wind-weighting functions needed to evaluate ballistic wind and unit-wind effects" on the impact point [V][34], and James and Harris
(dd 43) use them to aim the launcher. For a descent where the body moves with the wind, **the landing offset caused by a wind error `e(z)` is `T . e`**, with `T_j` the time spent in band `j`. [M] For the bundled example (apogee 686 m, 141 s of descent, GP 2 m/s with 500 m depth) the formula
`sqrt(T' K T)` gives **230 m per axis** against the **212 / 216 m** (east / north) of the full 2,000-run simulation (the full flight also includes the ascent and the model's lag): within 8 %.
Uses: (1) the whole covariance in microseconds, so sliders and the live update are instant and the ellipse needs no sampling; (2) a **wind budget by altitude**: which height band's wind error costs the most metres (for the example, 300-750 m, where 44-45 s of the 141 s is spent in the 500 m tent); (3) a regression test for the Monte Carlo ("the along-wind sigma equals
`sqrt(T' K T)` to 10 %", as dd P1 asked for the CdA); (4) the engine of the conditional update of 5.7. It is not a substitute for the nonlinear branches, terrain and gusts, which the Monte Carlo keeps.

**Recommendation S1 - LHS/Sobol' on the leading modes, adaptive run count with confidence intervals, and the wind-weighting surrogate.** *Source:* [29][30][34]; [M]. *Benefit:* 2x fewer runs for the same contour accuracy, a stated confidence, an explanation of *where* the uncertainty comes from, and an instant live update. *Cost:* M: a `sampler` module in
`bowshock-sim` (LHS needs an inverse normal CDF and a permutation per dimension: 80 lines; keep `Rng`), time-in-band from the nominal trajectory (60 lines), bootstrap (40 lines). *Priority:* P2.

### 7.4 Other surrogates

A Gaussian-process or polynomial-chaos emulator over (CdA, deployment altitude, wind parameters) is possible, but at 0.6 ms a run it buys nothing; reserve it for a future design-optimisation loop (find the main altitude and canopy that keep P(inside field) above 95 %), where 10^5 evaluations are wanted.

---

## 8. Ranked roadmap

Effort: S is days, M is one to two weeks, L is longer (as in `descent-and-drift.md`). P0 means before anything else in this list.

| # | Item | Why | Source | Cost in Bowshock | Effort | Priority |
|---|---|---|---|---|---|---|
| 1 | **Run the study on the flight's own conditions**: site, wind profile (forecast or manual), turbulence, latitude, deployment events, field; stop using `Launch::default()` plus `cond.wind` | The study currently answers a different question (section 1); every other item depends on it | [M] section 1; code | `scatter()` and `jobs()` in `bowshock-app-core/src/aero.rs` take `launch_of(&Spec)` (`app-core/src/flight.rs:192`) of the flight chosen on the Map/Analyze screen; the "Dispersion in Analyze" link passes the flight id; `Conditions.wind` becomes an override | S-M | P0 |
| 2 | **Wind-error model v2** (isotropic, height-correlated GP, site/hour/source sigma, time offset) | Wind is 85-96 % of the variance; today's shape is 3.1x too narrow across the wind in a light breeze | [12][13] (dd 22) | `Dispersion` + `WindError`; sampler in `analysis.rs`; presets in `aero::Conditions`; test against `sqrt(T'KT)` | M | P0 |
| 3 | **Per-body probability map**: R50/R90/R99 and HDR contours, bootstrap confidence, run count chosen by a target, failure branches as labelled clouds with their weights, tracker/no-tracker label per body, P(inside field polygon) | What a flier reads; branches are where recovery fails | [16][17][18][28]; [M] tables 3.1, 5.1 | `landing_map.rs`; `RecoveryFailures`; `MonteCarloRun.branch`; `ground_track.rs`; `readout.rs`; polygon in `Conditions` | M | P0-P1 |
| 4 | **KML and GPX export**, search list and field import | The cloud and a waypoint list on the phone, offline | [32][23][24][25] | `app-core/src/export/{kml,gpx}.rs`, Map-view button | S | P0 |
| 5 | **Freeze the prediction at launch; import tracker logs; score the miss; replay radiosonde descents** | The validation record nobody has, and the calibration data for item 2 | [14][15][31][9][10][27] | prediction snapshot in `FlightDef`; `tracker` parsers; scoring; replay example in `bowshock-validate` | M | P1 |
| 6 | **Predict from the last packet**: phase detection, descent-rate fit, GP-conditioned winds, re-fly the remainder; batch first, live serial/APRS later | 3x smaller cloud at 300 m, 14x at 100 m | [14][13][17]; [M] table 5.7 | "start from state" in `bowshock-sim` (beside `air_start`); tracker module in app-core; Simulate window | M (batch), L (live) | P1 |
| 7 | **Forecast ingestion upgrade**: 80/100/120 m winds and gusts, hours either side with interpolation, model picker, run/lead/age badge, run-to-run stability, sounding import | Fills the near-ground gap; says how much to trust the forecast | [1][2][5][15] | `simulate/forecast.rs`, `left.rs` | S-M | P1 |
| 8 | **Terrain in the study**: shared `Arc<Terrain>` in Analyze, landing altitude and slope, P(radio shadow) from the pad by radial horizon scan | Correct time under canopy on hills; "will I lose the signal" | [33][23] | route the terrain cache into the Analyze job; ~80 lines | M | P2 |
| 9 | **"Where to walk first"**: greedy probability-per-walking-time order with Tobler speeds and a sweep width; GPX route | Turns the map into a plan | [R] Koopman, Stone, Tobler | cell grid over 5.1 and 5.3; ~300 lines | M | P2 |
| 10 | **Sampler upgrade**: LHS/Owen-Sobol' on the leading modes, common random numbers for sensitivities, wind-weighting surrogate and wind-budget-by-altitude plot | 2x fewer runs; explains the cloud; instant sliders | [29][30][34]; [M] section 7 | `sampler.rs`; `T_j` from the nominal trajectory | M | P2 |
| 11 | **Vehicle uncertainty, what is left after the rebuild**: (a) switch the app's Analyze study to the model-form draw (`aero_model_form = 1`), hide `cd_scale`, label it, show the apogee interval and P(apogee > waiver); (b) separate drag / CNa / CP switches and apogee position and minimum stability margin per run; (c) condition the draw on the user's own flight; (d) off-rail kick, CG, per-motor impulse and ejection-delay sigma | The model's error is now a scatter of 8-13 % in apogee, not a bias; the app's 5 % drag interval covers 59 % of measured apogees at the 90 % level, the draw 95 % ([39][40]); the draw widens landing R90 by 9-13 % [M] | [39][40]; [22][16] | one line in `dispersion()` for (a) (`bowshock-app-core/src/aero.rs:195`); `Dispersion` fields and two `MonteCarloRun` fields for (b); a conditioning step on the draw for (c) | S for (a), S-M for (b), M for (c), S-M for (d) | **P0 (a)**, P1 (b), P2 (c, d) |
| 12 | **Ensemble members + GP residual; launch-window chart** (P(inside field) by hour) | Go/no-go; honest bimodality around fronts | [3][5][12][17] | ensemble fetch; per-hour driver in app-core; chart in Simulate | M-L | P2 |
| 13 | **Descent-scale turbulence and forecast gust factor; post-touchdown drag distance from logs** | Turbulence term from 8 m to a realistic tens of metres; a missing landing physics term measured | [12][17] | `run.rs` tau; `forecast.rs` | S | P3 |
| 14 | **Hazard layers** (water, trees, roads, power lines) from OSM or land cover | Safety and "can I retrieve it" | [16] | data fetch and licensing dominate | L | P3 |

**Done since the first version of this report** (aero rebuild, `docs/aero-changelog.md`, `docs/aero-calibration.md`): *model-form uncertainty per Mach band*
(the Mach-banded drag sigma of old item 11, now calibrated with leave-one-configuration-out error: 15-27 % in drag, with normal-force slope and
centre of pressure too), the *calibrated sigma table* (coverage 92 / 98 % on held-out drag, 73 / 93 and 88 / 98 % for CNa and Xcp), the
*hook* (`Dispersion::aero_model_form`, off by default) and the *apogee-coverage check* against 22 flown flights (0.82 / 0.95 at 68 / 90 %). The old "bias-corrected model" and the "-13 % waiver warning" are
obsolete (bias +4 %, holdout mean error 8.5 %). Level 3 changes the ranking in one place: the vehicle term is no longer last, because with
the draw the model's own uncertainty is the largest vehicle term of the landing cloud (126 m east against 212 m for the shipped wind-speed term, bundled example), and it is one line to enable. It does
not change the order of items 1-6: the wind and the use of the flight's own conditions still dominate.

Not recommended: a 6-9 DOF canopy model for the landing point (dd section 4); CFD for dispersion; presenting an ensemble's spread as the error bar
(it is a third to a fifth of the measured error near the ground, [S][17]); one ellipse for a mixture; independent noise per wind level.

### Quick wins (each a day or two)

1. In the Analyze default `dispersion()`: add independent east/north wind sigma (2 m/s) applied to every level, and drop the direction sigma. Fixes the 3.1x light-wind cross-wind error with ~20 lines in `analysis.rs`.
2. Default the run count to 1,000-2,000 (`Conditions.runs`): 0.6-1.4 s for the bundled example, R90 error 7.6 % -> 1.7-2.4 %.
3. Show R50/R90/R99 (empirical radii) beside the ellipse, and label the ellipse "39/86/99 % for 1/2/3 sigma", not 68/95/99.7.
4. Use the flight's wind profile and site in `scatter()` (item 1) even before the new wind model: one `launch_of(&spec)` call.
5. KML export of the pad, the nominal landings and the ellipses of each body (no KDE needed): 150 lines of text formatting.
6. Report P(apogee > `SiteCopy.waiver_ft`) from the runs that already exist, with the apogee interval from the model-form draw (item 11a) and the scorecard's measured error (holdout mean 8.5 %, bias +4 %, worst 26 %) printed beside it.
7. Mark each body "tracker" / "no tracker" from `MassRole::Tracker` in the label.
8. Request `wind_speed_80m`, `wind_speed_100m` and `wind_gusts_10m` in `forecast.rs` and show the fitted exponent next to the 1/7 default.
9. Store the forecast snapshot and the study's settings with the flight when it is launched (item 5, step 1).
10. Show "R90 = 409 m +-2 %" using a bootstrap of the samples already in memory.
11. **Switch the model-form draw on** (`aero_model_form: 1.0` in `dispersion()`, `bowshock-app-core/src/aero.rs:195`), hide the `cd_scale` field while it is on, and label it "model-form uncertainty". **Yes, this is a quick win:** one line plus a label, apogee coverage 59 % -> 95 % (90 % level, 22 flights), landing R90 +9-13 %, no unstable flights in 2,000 runs [M]. Do it together with quick win 6, so that the wider apogee interval is not shown without the waiver number it matters for.

---

## 9. Caveats on this report

* [M] numbers are from one harness, three fixtures, one wind profile (4 m/s at 10 m, 1/7 power law, +15 deg per km veer), the default rigid-body model and the bundled motors, **re-measured on the rebuilt aero (default finish 20 microns, Hoerner base drag) in 2026-12-08** unless marked "pre-rebuild": the LHS gain, the 10 m altitude-trigger row and the other-fixture `sim_timing` figures were not repeated. The *ranking* (wind over everything else, GP versus scale-and-turn shape, LHS gain, the bootstrap table) is robust to those choices; the metres are not general. The dual-deploy fixtures leave the nose untethered on purpose, so their two-body results show what a separated body does, not what a tethered rocket does.
* The aero model-form numbers are those of `docs/validation.md` (22 holdout and 6 training flights, all with barometric altimeters or tracked apogees) and `docs/aero-calibration.md` as read on 2026-12-08. The holdout is not sealed, the fixtures' confidence is "low" for several of the large errors, and the Level 3 coverage rests on 22 flights (standard error 0.08-0.10). Only the *apogee* interval was scored against measurements; the landing cloud under the model-form draw is a model result, [M], not validated. The model-form sigma is for "a new configuration of the same kind" and is deliberately wide for a rocket whose own flights are known.
* The live-update table is a linear-response calculation (landing offset = time in band x wind error, plus Gaussian conditioning); it ignores canopy glide, CdA uncertainty of the unopened canopy and gusts. It is an upper bound on the gain, not a forecast of one.
* The wind sigmas (2 m/s, 500 m, the site/hour multipliers) are **priors from forecast-error statistics** of other models and sites (IFS against lidar and sondes; ERA5 against sondes). No HRRR/GFS error profile for a launch field was found, no hobby-field data exist, and the numbers must be calibrated by item 5 before they are presented as a probability.
* [17] is an unreviewed analysis in a public repository (the tallies and the Taszarek and Hock-Franklin figures quoted through it); the primary NAR study [16] and the lidar and sonde papers [12][13] were read. Taszarek et al. 2021, Hock and Franklin 1999, Hollingsworth and Lonnberg 1986, CPAS (NTRS 20130011421), the FAA AC 450.117-1, Koopman, Stone and Tobler were not read.
* The OnAir radiosonde predictor's header (a public GPL project) was read for its *design* (fit of a sea-level descent rate, Kalman filter on the last fixes, wind correlation lengths, an ensemble for uncertainty); none of its code or constants was used, and nothing here should be copied from GPL sources (Tawhiri, SondeHub, OnAir are design analogues only).
* Not found: a hobby-rocket landing-error dataset; a failure-rate table for dual-deploy electronics; a measurement of post-touchdown canopy drag; the size of the vertical correlation depth of *forecast* wind error for a boundary layer in a US desert or plains launch field; whether ThrustCurve holds more than one curve for most motors.

---

## References

Numbers continue `descent-and-drift.md`'s style but restart; its references are cited as (dd n).

1. Open-Meteo, Terms and Privacy (free tier non-commercial; limits; CC BY 4.0). https://open-meteo.com/en/terms
2. Open-Meteo, GFS & RRFS/HRRR Forecast API documentation. https://open-meteo.com/en/docs/gfs-api
3. Open-Meteo, Ensemble API documentation. https://open-meteo.com/en/docs/ensemble-api
4. Open-Meteo, Previous Runs API and Historical Forecast API. https://open-meteo.com/en/docs/previous-runs-api , https://open-meteo.com/en/docs/historical-forecast-api
5. RocketPy documentation: Open-Meteo; Ensemble; Monte Carlo analysis (Valetudo). https://docs.rocketpy.org/en/develop/user/environment/1-atm-models/open_meteo.html , https://docs.rocketpy.org/en/latest/user/environment/1-atm-models/ensemble.html , https://docs.rocketpy.org/en/latest/notebooks/monte_carlo_analysis/monte_carlo_analysis.html
6. NOAA NOMADS, Grib Filter (HRRR, GFS, GEFS) and help. https://nomads.ncep.noaa.gov/gribfilter.php?ds=hrrr_2d , https://nomads.ncep.noaa.gov/info.php?page=gribfilter
7. Registry of Open Data on AWS: NOAA GFS https://registry.opendata.aws/noaa-gfs-bdp-pds/ ; GEFS https://registry.opendata.aws/noaa-gefs/ ; HRRR https://registry.opendata.aws/noaa-hrrr-pds/
8. ECMWF, Open data (IFS and AIFS real-time forecasts, CC-BY-4.0). https://www.ecmwf.int/en/forecasts/datasets/open-data , https://confluence.ecmwf.int/spaces/DAC/pages/272310539/ECMWF+open+data%3A+real-time+forecasts+from+IFS+and+AIFS
9. University of Wyoming Atmospheric Science Radiosonde Archive. https://weather.uwyo.edu/upperair/sounding.shtml (CSV example: https://weather.uwyo.edu/wsgi/sounding?datetime=2016-11-28%2012%3A00%3A00&id=17064&src=FM35&type=TEXT%3ACSV)
10. Iowa Environmental Mesonet, RAOB JSON service. https://mesonet.agron.iastate.edu/json/raob.py?help
11. NOAA Aviation Weather Center, Data API and winds/temps (FB) product information. https://aviationweather.gov/data/api/ , https://www.connect.aviationweather.gov/help/data/
12. P. Pentikainen, E. J. O'Connor, P. Ortiz-Amezcua, "Evaluating wind profiles in a numerical weather prediction model with Doppler lidar", Geosci. Model Dev. 16:2077-2094, 2023, doi:10.5194/gmd-16-2077-2023. https://gmd.copernicus.org/articles/16/2077/2023/gmd-16-2077-2023.pdf
13. B. Ingleby et al., "On the quality of RS41 radiosonde descent data", Atmos. Meas. Tech. 15:165-183, 2022, doi:10.5194/amt-15-165-2022. https://amt.copernicus.org/articles/15/165/2022/amt-15-165-2022.pdf
14. T. D. Fields, M. J. Heninger, J. C. LaCombe, E. L. Wang, "In-flight Landing Location Predictions using Ascent Wind Data for High Altitude Balloons", AIAA 2013-1294, doi:10.2514/6.2013-1294. https://guidedparafoils.org/wp-content/uploads/2019/06/Fields_InFlightPrediction.pdf
15. K. Yamada, Y. Nagata, T. Nakao, "Landing Point Analysis and Forecast Wind Data Validation for Low-Ballistic-Coefficient Flight Vehicles with a Deployable Aeroshell", Trans. JSASS 65(6):244-252, 2022, doi:10.2322/tjsass.65.244. https://www.jstage.jst.go.jp/article/tjsass/65/6/65_T-22-06/_pdf
16. NAR Special Committee on Range Operation and Procedure, "Launching Safely in the 21st Century", 29 Oct 2005 (analysis of 6,169 MASA flights; Appendix C failure rates; section 5 trajectory analysis with Splash/RockSim). https://assets.zyrosite.com/Yg21M7RM7MSaQpNz/launchsafe-TQxWMfjtrNVQrGeU.pdf
17. Secondary, unreviewed analyses in a public repository: MASA recovery and structural failure modes by impulse class https://github.com/nrdptel/fusionspace-eridanus/blob/main/docs/research/masa-recovery-modes.md ; wind reconstructed from a GPS-tracked descent, with ERA5 verification figures https://github.com/nrdptel/fusionspace-eridanus/blob/main/docs/research/wind-from-descent.md
18. OpenRocket documentation, "Monte Carlo flight and landing-dispersion analysis" (development guide). https://openrocket.readthedocs.io/en/latest/dev_guide/landing_dispersion_analysis.html (cites FAA AC 450.117-1 https://www.faa.gov/documentLibrary/media/Advisory_Circular/AC_450.117-1.pdf and NASA/TP-2010-216447, https://ntrs.nasa.gov/citations/20100038453)
19. NASA GSFC-STD-8009, Wallops Flight Facility Range Safety Manual, sections 4.3.3.1.4, 4.3.3.4.6, 4.5.3.1.9. https://www.nasa.gov/wp-content/uploads/2023/09/gsfc-std-8009-range-safety-manual.pdf
20. Experimental Sounding Rocket Association, IREC Design, Test, & Evaluation Guide, rev. 2025 V1.1.4 (sections 4, 6.2-6.4, 6.7). https://www.soundingrocket.org/uploads/9/0/6/4/9064598/2025-irec_dteg_v1.1.4_02-01-25.pdf ; IREC Rules & Requirements Document v1.6 (section 2.4, GPS rocket tracking). https://www.soundingrocket.org/uploads/9/0/6/4/9064598/irec_rules_and_requirements_document_v_1.6_.pdf
21. 14 CFR 101.25, Operating limitations for Class 2 and Class 3 high power rockets. https://www.ecfr.gov/current/title-14/chapter-I/subchapter-F/part-101/subpart-C/section-101.25
22. ThrustCurve, Motor Certification (NFPA 1125 tidbits) and API. https://www.thrustcurve.org/info/certification.html , https://www.thrustcurve.org/info/api.html
23. Featherweight Altimeters, GPS Tracker User's Manual, 2025-02-20 (telemetry, ground-station serial packets, logging, lost-rocket relay, battery). https://www.featherweightaltimeters.com/uploads/1/0/9/5/109510427/gps_tracker_manual_2025feb20b.pdf
24. BigRedBee, LoRa GPS Rocket Trackers (1 Hz reports, 20 min on-board log, KML download). https://shop.bigredbee.com/products/brb-lora-gps-trackers
25. Altus Metrum, TeleGPS Owner's Manual (default 1 s logging, CSV and KML export, map). https://altusmetrum.org/AltOS/doc/telegps.html
26. Eggtimer Rocketry, Eggfinder GPS tracker user's guide and OpenLog manual (NMEA tracks); seen as search snippets only. https://eggtimerrocketry.com/wp-content/uploads/2018/06/Eggfinder_Users_Guide_RevB6.pdf
27. CUSF / SondeHub Predictor (Tawhiri); SondeHub Tracker user guide. https://predict.sondehub.org/ , https://tawhiri.readthedocs.io/en/latest/ , https://github.com/projecthorus/sondehub-tracker/wiki/SondeHub-Tracker-User-Guide
28. R. J. Hyndman, "Computing and Graphing Highest Density Regions", The American Statistician 50(2):120-126, 1996, doi:10.1080/00031305.1996.10474359. https://www.tandfonline.com/doi/abs/10.1080/00031305.1996.10474359
29. H. Dong, M. K. Nakayama, "Quantile Estimation with Latin Hypercube Sampling", Operations Research 65(6):1678-1695, 2017, doi:10.1287/opre.2017.1637 (abstract only). https://pubsonline.informs.org/doi/10.1287/opre.2017.1637 ; preprint https://web.njit.edu/~marvin/papers/lhsquant-or-final.pdf
30. B. Burley, "Practical Hash-based Owen Scrambling", J. Computer Graphics Techniques 9(4), 2020. https://jcgt.org/published/0009/04/01/ ; crate https://github.com/cessen/sobol_burley
31. T. Gneiting, F. Balabdaoui, A. E. Raftery, "Probabilistic forecasts, calibration and sharpness", J. R. Stat. Soc. B 69(2):243-268, 2007. https://academic.oup.com/jrsssb/article-pdf/69/2/243/49794500/jrsssb_69_2_243.pdf ; T. Gneiting, L. I. Stanberry, E. P. Grimit, L. Held, N. A. Johnson, "Assessing probabilistic forecasts of multivariate quantities, with an application to ensemble predictions of surface winds", Univ. Washington Tech. Rep. 537, 2008. https://stat.uw.edu/sites/default/files/files/reports/2008/tr537.pdf
32. OGC KML 2.2.0, OGC 07-147r2. https://portal.ogc.org/files?artifact_id=27810 ; GPX 1.1 schema. https://www.topografix.com/gpx/1/1
33. Tilezen/Mapzen Terrain Tiles, Terrarium format. https://github.com/tilezen/joerd/blob/master/docs/formats.md
34. NASA, SENS-5D trajectory and wind-sensitivity calculations (wind-weighting functions; title truncated in the search listing), 1976, NTRS 19760010978. https://ntrs.nasa.gov/citations/19760010978
35. AMS Glossary of Meteorology, Monin-Obukhov similarity theory; Businger-Dyer relationship. https://glossary.ametsoc.org/wiki/monin-obukhov-similarity-theory , https://glossary.ametsoc.org/wiki/businger-dyer-relationship
36. N. S. Wagenbrenner et al., "Downscaling surface wind predictions from numerical weather prediction models in complex terrain with WindNinja", Atmos. Chem. Phys. 16:5229-5241, 2016. https://acp.copernicus.org/articles/16/5229/2016/acp-16-5229-2016.html
37. L. M. Romero, E. S. Ray, "Application of Statistically Derived CPAS Parachute Parameters", NASA NTRS 20130011421, 2013 (cited through [18]; not read). https://ntrs.nasa.gov/citations/20130011421
38. D. Hollingsworth, P. Lonnberg, "The statistical structure of short-range forecast errors as determined from radiosonde data. Part I: the wind field" and "Part II: the covariance of height and wind errors", Tellus A 38, 1986 (not extracted). https://www.ecmwf.int/sites/default/files/elibrary/1984/9981-statistical-structure-short-range-forecast-errors-determined-radiosonde-data-part-i-wind-field.pdf , https://tellusjournal.org/articles/10.3402/tellusa.v38i2.11708
39. Bowshock validation scorecard, `docs/validation.md` (generated by `cargo run --release -p bowshock-sim --example scorecard`; data registry `crates/bowshock-sim/tests/data/validation/`; flight fixtures `crates/bowshock/assets/validation/flights/`, whose measured apogees come from Rogers, *RASAero II Comparisons with Altitude Data*, https://www.rasaero.com/comparisons-alt.htm, and the Rocket Flight Database, https://doi.org/10.5281/zenodo.19976138, per that folder's README).
40. Bowshock aerodynamic calibration and model-form uncertainty, `docs/aero-calibration.md` (leave-one-configuration-out sigma per Mach band for CD0, CNa and Xcp; Level 3 apogee coverage; hook `Dispersion::aero_model_form`), and the term-by-term rebuild record `docs/aero-changelog.md`.
