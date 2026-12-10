# Aerodynamic calibration and model-form uncertainty (layers 2 and 3)

Layer 1 of the own algorithm is the term-by-term build-up of `crates/bowshock-sim/src/aero/` (see `docs/aero-references.md`, `docs/aero-changelog.md`). This document is
layers 2 and 3: a calibration of named published terms against the measured registry, and the model-form uncertainty that remains for a configuration the fit has not seen.
Design: `docs/research/aero/lit-codes-and-algo.md` sections 4 to 7; everything below is what was built and what it found.

## Result, plainly

**No calibration factor survived the acceptance rules. The shipped model is the physics-only build-up** (`enabled_by_default: false`, every factor 0), **with the
model-form uncertainty layer.** That is a legitimate outcome of the rules, not a failure of the machinery: the fit machinery recovers a planted factor and rejects a
null one (unit test `the_fit_recovers_a_real_factor_and_the_selection_keeps_only_that`), and on the real registry the data say that the remaining error is not a
multiplicative error of the terms we know how to name.

| quantity | factor group | configurations that inform it | LOCO ELPD gain over physics-only | standard errors | posterior mass beyond a bound | verdict |
|---|---|---|---|---|---|---|
| zero-lift drag | skin friction (`kf`) | 14 | -82.7 | -1.4 | 0 % | rejected: worse |
| zero-lift drag | base drag (`kb_sub`, `kb_trans`, `kb_sup`) | 5 / 7 / 4 | -90.4 | -0.4 | 28 % | rejected: worse, mass at a bound |
| zero-lift drag | fin drag (`kw_sub`, `kw_trans`, `kw_sup`) | 9 / 11 / 5 | -220.3 | -1.1 | 1 % | rejected: worse |
| normal-force slope | body CNa (`knb`) | 13 | +1048.8 | +1.0 | 100 % | rejected: 1 se, the posterior is outside the bound |
| normal-force slope | fin CNa (`knf_sub`, `knf_trans`, `knf_sup`) | 7 / 10 / 8 | +643.7 | +0.9 | 100 % | rejected: 0.9 se, outside the bound |
| centre of pressure | body CP (`dcpn`) | 11 | +3884.6 | +1.0 | 100 % | rejected: 1 se, outside the bound |
| centre of pressure | fin CP (`dcpf_sub`, `dcpf_sup`) | 11 / 8 | +541.7 | +0.9 | 100 % | rejected: 0.9 se, outside the bound |

ELPD is the leave-one-configuration-out expected log predictive density summed over the training configurations of the quantity (14 for drag and normal force, 12 for
the centre of pressure); the standard error is that of the per-configuration differences. The four positive "gain" rows are dominated by one configuration
(the Blue Scout bodies of NASA TN D-1958: their normal-force slope and CP are far from the model, and any factor that moves them gains hundreds of log units in the one fold
that holds them out), which is why they are at 1 standard error, not 2, and why their posterior sits outside the physical bound. A factor that has to leave its bound
to explain the data is the design's alarm: the physics has a gap there. The holdout was then evaluated once for the (empty) final model: its headline numbers are the
physics-only ones, unchanged: CD 7.31, CNa 2.73, Xcp_cal 6.78 (rms of the error over the stated uncertainty; training 9.16, 4.58, 11.98).

Sensitivity (not used for the decision, nothing written; `CALIB_EXCLUDE=bluescout-tn-d1958 ... --calibrate`): without the Blue Scout configuration the body-CP factor passes
the ELPD rule (+6.1, 3.1 standard errors) but 16.5 % of its posterior is beyond the bound (the data want a body CP shift of more than 0.3 calibre), so it fails the
bound rule; body CNa (+21.7, 1.3 se), fin CNa (+3.8, 0.8 se), fin CP (+1.6, 1.8 se) and the three drag groups still fail. The conclusion does not depend on the
outlier.

### What the residuals say (physics gaps, not factors)

The rule "no structured residuals" was applied to the leave-one-configuration-out residuals (mean residual of each configuration against the configuration's mean of
each feature, Pearson r, 12 to 14 configurations; `evidence.residual_structure` in the JSON):

* **Zero-lift drag: the log error grows with the body fineness, r = +0.79** (|r| > 0.6 is flagged "structured"), and with the fin sweep, r = -0.55 (just under the flag).
  The largest mean residuals are the Arcas fins-on models (+0.36 and +0.31 in log: the model is too low), the store (-0.32) and the DSTG/AGARD wind-tunnel model (-0.28: too
  high). A one-signed fineness trend is a missing physics term (the trailing-edge base and fin-section drag of the long slender bodies, noted in `docs/aero-changelog.md` and
  the design's section 5.1), not a friction or base factor: those were tried and did worse.
* **Normal-force slope:** no feature passes 0.6 (largest: Mach -0.48, log Reynolds number +0.48, nose fineness -0.43); two configurations carry it: the 4-fin model
  `delta4fin-rm-l53j06` (+0.41) and Blue Scout (+0.22).
* **Centre of pressure:** body fineness r = +0.58 (just under the flag); Blue Scout is +1.47 calibres off, the Arcas pair and the Jenke Basic Finner +0.45 to +0.50
  (the body-lift centroid of long bodies is too far forward: the open item of step 3 of the lift entry of the changelog).

These are recorded as physics gaps. No factor was added for any of them.

**Refit of 2026-12-08 (step 9 of `docs/aero-changelog.md`, the Stoney boat-tail term).** The physics changed after the first fit, so the stored `tau` was refitted with `BOWSHOCK_NEW_CALIBRATION_VERSION=1` (training only), the holdout evaluated again with the same override (knowingly: the holdout is no longer sealed for this model family) and `level3.json` regenerated. No factor survived again (same verdicts, ELPD -81.6 / -90.2 / -223.3); holdout headlines are the physics-only ones (CD 7.230, CNa 2.732, Xcp 6.775). The residual structure is nearly unchanged: body fineness r +0.76, fin sweep -0.54; the largest drag residuals are the store (-0.37), Arcas short / long fins on (+0.31 / +0.27) and DSTG (-0.28) (the first two sets of low-Reynolds tunnel models are partly laminar, the Arcas fins' transonic rise is larger than the linear-theory plateau). The numbers quoted above this note are those of the first fit.

**Refit after the boundary-layer displacement lift (2026-12-08, `docs/aero-changelog.md`, Hoerner & Borst ch. XIX).** The lift and CP changed, so `tau` was refitted once more with `BOWSHOCK_NEW_CALIBRATION_VERSION=1` and the holdout evaluated a third time (knowingly; same caveat as above). No factor survived (drag ELPD -81.6 / -90.2 / -223.3 as before; body and fin CNa +834.8 / +517.5 and body and fin CP +3269 / +439.6, each about 1 se, all with 100 % of the posterior at a bound). Holdout headlines equal the physics-only ones (CD 7.230, CNa 2.581, Xcp 6.089). Residual structure: drag against body fineness r +0.76 (unchanged); the CP against body fineness r +0.60 (now flagged), still led by Blue Scout (+1.49 cal mean), Arcas long / short fins on (+0.54 / +0.47) and the Jenke Basic Finner (+0.47); CNa has no flagged feature (largest: Mach -0.52). The `tau` and coverage tables below are those of this fit.

## Method

Code: `crates/bowshock-sim/tests/scorecard/calibrate.rs`; run with `cargo run --release -p bowshock-sim --example scorecard -- --calibrate` (training only, writes
`crates/bowshock-sim/data/aero-calibration.json`, takes about 15 s) and `-- --calibrate-holdout` (the one evaluation of the holdout; the file then refuses a second one).

**Data and split.** The registry of `tests/data/validation/` (30 configurations: 20 training, 10 holdout). Of them 14 training configurations carry drag data, 14 normal-force slope and 12 centre of pressure
(the others only nose drag, damping or none of the three); the holdout has 6, 7 and 7. Quantities: zero-lift drag (`CD0`, `CA_nobase`, with `total - base` for the latter) and normal-force slope as `ln(data / model)`, centre
of pressure as `data - model` in calibres. Points flagged `reference_only` are left out. `CD_nose`, `Cmq` and `Clp` are not calibrated. 765 training observations.
The registry's own uncertainty is the data sigma; a floor of 0.5 % (log) or 0.02 cal is added.

**Model** (per quantity; Gaussian, closed form; design section 5.3): `r_ci = x_ci . theta + delta_c(M_i) + eps_ci`.

* `theta ~ N(0, diag(s^2))` over the factors of `aero::calibration::FACTORS` (14 factors on 7 terms, priors `s` and bounds from the design table; the split of a design
  factor over Mach bands and the subsonic base and fin factors are the only additions): skin friction, base drag (subsonic, transonic, supersonic), fin drag (the same three
  bands), body and fin normal force, body and fin CP. Band weights `w_b(M)` are a C2 partition of unity (smootherstep hats between the centres 0.45, 0.75, 1.1, 1.9, 3.25, 5.0;
  `aero::calibration::band_weights`); above Mach 4 no factor acts (design: the sixth band is uncertainty only).
* **The design matrix is `Aero` itself**: `x_ci = d model / d theta`, by central difference around no correction, evaluated at every data condition (`Aero::with_factors`). The factors
  are applied inside `Aero` in `each_drag` and `each_component` (a drag override and a CFD table are untouched), so the fit and the application cannot disagree. Cross terms
  between factors of one quantity (a CNa factor changes the weights of the CP average) are neglected, as in the design.
* `delta_c(M)`: the configuration's model-form error, a Gaussian process in Mach with covariance `tau(M) tau(M') [rho + (1 - rho) Gibbs(M, M')]` where `tau(M)^2 = sum_b w_b tau_b^2`
  and `Gibbs` is the non-stationary kernel of Rasmussen and Williams (2006, eq. 4.32) with length scale 0.25 in Mach 0.9 to 1.3 and 0.8 elsewhere (prior-fixed, as the design
  decided). `rho` is the share that is one value for the whole configuration (the random effect).
* `eps ~ N(0, sigma_i^2 + floor^2)`.

**Hyperparameters** `tau_b` and `rho` by maximum marginal likelihood with `theta` integrated out (closed form via Woodbury; REML is the same for a fixed design), plus a
half-normal penalty on `tau_b` with the literature scale (Gelman 2006) and a weak logistic-normal one on `rho`; two Nelder-Mead starts. A band's `tau` is estimated only when at
least four configurations have two or more points in it; otherwise it keeps the literature prior (design section 5.4 step 3). A factor is fitted only when at least four
training configurations move the quantity by 3 % (CP: 0.05 cal) per unit factor at one of their points; otherwise it is "prior-only" and stays at 0.

**Selection.** Leave-one-configuration-out cross-validation (never random points): for each held-out configuration the hyperparameters and `theta` are re-fitted on the other
configurations (nested), and the log predictive density of the held-out configuration's whole vector (including the parameter uncertainty `x P x^T`) is scored. A factor *group*
is added (greedy, forward, one step at a time) when its ELPD beats the model without it by at least 2 standard errors (Vehtari, Gelman and Gabry 2017) and under 5 % of
its full-training posterior sits beyond a bound; after the cross-validation the holdout headline of the quantity must not be worse (that last check reverts a quantity to
physics-only and was not triggered here, since nothing was accepted). The holdout is a separate command that refuses to run twice for one fit (Dwork et al. 2015: after
one look the holdout is burned; a refit needs new sealed data, or `BOWSHOCK_NEW_CALIBRATION_VERSION=1` knowingly).

**Reproducibility.** The JSON stores the factor means, the posterior covariance, the band definitions, `tau` and the Gibbs length scales, the SHA-256 of every `data.csv` and
`geometry.toml` of the registry and the split. `cargo test -p bowshock-sim --test scorecard_regression` fails when a data file changed without a refit
(`the_calibration_was_fitted_to_this_registry`). A change of the *physics* after a fit makes the stored `tau` stale; the scorecard's baseline test catches the headline moving, a refit
is then a decision about sealed data (above).

## Layer 3: model-form uncertainty

`tau` is the one-sigma error of a quantity for a new configuration of the same kind, `exp(delta)` multiplying the drag and the slope, `delta` calibres added to the CP.

**Estimate.** From the leave-one-configuration-out residuals of the final model (here the physics-only one) per band: for each configuration and band, the mean over its
points of `(e^2 - data variance - parameter variance) / inflation^2`; configurations weighted equally; shrunk toward the literature value with two pseudo-configurations
(`(n * tau_hat^2 + 2 * tau_prior^2) / (n + 2)`) when at least four configurations inform the band; the literature prior as is otherwise. The extrapolation inflation (below) is
divided out so that `tau` is the scale at distance 0.

| quantity | M < 0.6 | 0.6-0.9 | 0.9-1.3 | 1.3-2.5 | 2.5-4 | > 4 | configurations per band (training) | `rho` |
|---|---|---|---|---|---|---|---|---|
| CD0 (log) | 0.180 | 0.155 | 0.266 | 0.167 | 0.120 (prior) | 0.200 (prior) | 4 / 11 / 11 / 5 / 1 / 0 | 0.10 |
| CNa (log) | 0.080 (prior) | 0.117 | 0.083 | 0.045 | 0.050 | 0.150 (prior) | 3 / 6 / 7 / 8 / 6 / 0 | 0.16 |
| Xcp (cal) | 0.586 | 0.554 | 0.827 | 0.463 | 0.679 | 0.600 (prior) | 4 / 7 / 7 / 8 / 4 / 0 | 0.23 |
| literature prior, CD0 / CNa / Xcp | 0.10 / 0.08 / 0.25 | 0.10 / 0.08 / 0.25 | 0.25 / 0.15 / 0.50 | 0.12 / 0.10 / 0.35 | 0.12 / 0.10 / 0.35 | 0.20 / 0.15 / 0.60 | | |

The estimates are 1.3 to 2.4 times the literature value for the CP in every band and 1.1 to 1.8 times for drag; for the normal-force slope they are 0.45 to 1.6 times (smaller supersonically,
where the carry-over of the fins is well modelled, 1.6 times from Mach 0.6 to 0.9, 0.7 times transonically). The literature numbers (design section 5.5) were therefore too small for drag
and the CP, and the shipped `tau` replaces them wherever data exist.

**Coverage** (fraction of points inside the central 68 % / 90 % interval, configurations weighted equally; interval = `sqrt(sigma^2 + parameter variance + (tau infl)^2)`):

| quantity | training LOCO 68 / 90 % | holdout (latest evaluation) 68 / 90 % | holdout configurations / points |
|---|---|---|---|
| CD0 | 68 / 90 | 92 / 98 | 6 / 377 |
| CNa | 82 / 92 | 73 / 93 | 7 / 255 |
| Xcp | 88 / 92 | 88 / 98 | 7 / 270 |

Per band: `docs/validation.md` ("Calibration and model-form uncertainty") and `evidence` in the JSON. Reading: the 90 % intervals hold on the holdout for every quantity and the
68 % ones are conservative for drag and the CP (over-covered: the holdout's drag error, rms 0.171 in log, is smaller than the training LOCO's 0.257, because the training set
holds the awkward transonic wind-tunnel models); the CNa 68 % is 73 % overall but lower in the two supersonic bands (the supersonic `tau` of 0.045 to 0.05 is the smallest of
the table and the holdout's supersonic slope error is larger). The coverage did not miss on the holdout, so no inflation was applied after it; the **Jackknife+-style inflation**
(`jackknife_factor`: the smallest multiplier of `tau` that brings the training LOCO coverage of the 90 % interval to 0.90, Barber, Candes, Ramdas and Tibshirani 2021) is stored per
quantity and is **1.00** for all three because the training LOCO coverage was already at or above 0.90 (0.90, 0.92, 0.92). The holdout was not used to tune anything.

**Extrapolation inflation** (Roy and Oberkampf 2011): the standardised distance `d` of the vehicle at a Mach number to the nearest training row in the feature space (log body fineness, nose
fineness, fin aspect ratio times `beta = max(|M^2 - 1|^0.5, 0.25)`, fin span over the reference diameter, fin leading-edge sweep, aft radius over the largest radius, log Reynolds number on the
length, Mach number; each divided by its standard deviation over the training rows, RMS over the features, so `d = 1` is one training standard deviation off in every feature),
`tau -> tau (1 + 0.5 min(d, 3))` (`Calibration::inflation`, `features`, `distance`). 167 training rows (at most 12 per configuration, spread over its Mach numbers) are stored in the JSON. For
the training configurations against the *other* configurations the inflation is 1.29 median, 1.42 at the 90th percentile, 1.51 at most (`d` up to 1.0): the training set is dense in
the feature space, so a new rocket of the same kind is inflated by about a third and a very different one by up to 2.5. Components with no validation data (tube fins, fins on pods or
strap-ons, a boattail behind fins: `unvalidated(vehicle)`) take a further factor 1.5 (the design's number; the UI should mark them "unvalidated"). Canards have no representation in the vehicle model yet.

**Correlation** of the configuration effects between the three quantities (standardised mean LOCO residual per configuration; Fisher-z shrinkage by `n / (n + 8)`, the effective prior sample
size of an LKJ(4) prior, to independence): CD0-CNa 0.06, CD0-CP 0.29, CNa-CP 0.39 (11, 9, 12 configurations in common).

## The Monte Carlo hook

`bowshock_sim::aero::{AeroUncertainty, AeroDraw}` (module `aero/uncertainty.rs`): `AeroUncertainty::new(Calibration::shipped(), &vehicle, scale)` builds, on a 25-node Mach grid, the three
fields' covariances (`tau` blended by band, inflated by the distance, times the Jackknife factor and `scale`; `rho` plus the Gibbs kernel) and the correlation mixing; `draw(&mut Rng)` gives one
flight's `AeroDraw` with `drag_multiplier(M) = exp(delta_D)`, `cn_multiplier(M) = exp(delta_N)` and `cp_shift_cal(M)`, interpolated by a monotone cubic.

`analysis::Dispersion` has a new field `aero_model_form`: `0` is off (**the default**; the app's dispersions and UI are unchanged), `1` is the estimated uncertainty, other values scale it. When on,
each flight draws once from a stream of its own (seed `launch.seed ^ 0xAE20F0F000000002`), so every other draw, and every result with the field at 0, is the same; the draw multiplies the
build-up drag (point-mass and rigid-body flight, dropped stages and descent bodies) and perturbs the normal force of the rigid body (slope, centre of pressure, and with them the damping sums and
the pitch stiffness: `NormalForce::perturbed`).

**The node at Mach 0.** The inflation of the node at Mach 0 is that of the node at 0.2: the distance to the training set uses the Reynolds number of sea-level air at the Mach number,
which is 0 at rest (log 0 against 14 in the data), so Mach 0 was read as the farthest point of the domain and the centre-of-pressure scale there was 2.0 calibres against 1.0 at Mach 0.2 for
a long sounding rocket (`wildhorn-euroc22`), interpolated into every pad and rail-exit state. A 2.5 cal pad margin then went negative in about 4 % of the draws (rail-exit tumbles of 250 to 1300 m).

**Lost stability.** `Summary::peak_angle_of_attack` (largest angle of attack between rail exit and apogee at 30 m/s or more); a dispersed run above 45 degrees counts as having lost stability
(`bowshock_app_core::uncertainty::LOST_STABILITY_ANGLE`) and the Simulate screen reports the count next to the apogee band.

**Interaction with `cd_scale`.** The aerodynamic draw *replaces* the `cd_scale` draw: `cd_scale` (5 % in the app) is a scalar, mach-independent stand-in for exactly the uncertainty the draw
resolves, so with `aero_model_form > 0` the drag scalar stays at its nominal 1 (the normal sample is still consumed so no other draw moves) and a non-zero `cd_scale` has no effect. To keep a
drag dispersion for something the model-form draw does not contain (a CFD table's own scatter, say), set `aero_model_form` to 0 and use `cd_scale`. The CN and CP draws have no scalar
counterpart and always act.

## Parachute drag: the canopy spread of the descent band

The Monte Carlo's canopy draw is a normal factor `1 + sigma z` on each parachute's drag area `Cd A` (`bowshock_sim::canopy_scale`, floor 0.3), drawn independently per device. `sigma` is
`bowshock_sim::CANOPY_CDA_SIGMA` = **0.20**; it was 0.10 (Box, Bishop and Hunt 2011, a figure for the `Cd` alone) until the descent validation of 2026-12-10
(`docs/research/descent.md`) showed main descent rates 25 % off with no common sign. **0.20 is sized from published descent data and not fitted to any flight of the scorecard.**

**Derivation** (the same text is the doc comment of the constant). In a steady descent the rate goes as `(Cd A)^-1/2`, so a speed `e` above the prediction is a drag area `(1 + e)^-2` of the entered one:
a spread of the speed is half the relative spread of `Cd A`, and the drag-area sigma is twice the speed sigma.

* **Firth**, "Drag Coefficient of a Model Rocket Recovery Parachute", *Peak of Flight* 662 (2025): 15 logged flights of one rocket under one 24 in flat hexagon landed between -15 % and +19 % of the maker's
  0.75 prediction (the edges of the series' speed band; the compilation below says they are not a per-flight minimum and maximum). `ln(1.19 / 0.85) = 0.336`. Read as the extremes of 15 normal draws
  (expected range 3.47 sigma) the speed sigma is 0.097; read as the 90 % edges (3.29 sigma) 0.102. Drag-area sigma: **0.19 to 0.20**. The 90 % interval of the shipped 0.20 is
  `(1 + 1.645 x 0.2)^-1/2` to `(1 - 1.645 x 0.2)^-1/2` = **-13 % to +22 %** in descent speed, against Firth's -15 % to +19 %; the 68 % interval is -9 % to +12 %.
* **Knacke**, NWC TP 6575 (1991), Figures 5-18 and 5-24 (read through the compilation, not re-read from the plots): a solid flat canopy has `Cd0` 0.85 to 1.05 at the 15 to 20 ft/s of a hobby main and 0.75 to 0.90
  above 30 ft/s, because an unstable canopy's drag rises as it slows from oscillation to glide (p. 5-17). If the flown `Cd` is anywhere in 0.85 to 1.05 and 0.78 was entered, the root-mean-square deviation
  is `sqrt((0.2 / sqrt 12)^2 + (0.95 - 0.78)^2) = 0.18`, **23 % of the entered `Cd`**. This is a bias of the entered number rather than a scatter, so it does not move the centre of the band (see the check below:
  the scorecard's mains are fast in seven flights and slow in three), but it says 0.20 is not generous.
* **Other series** (the same compilation, section 4): two rooftop drops 13 % and 23 % slower than a 0.75 rating; 29 balloon descents of a 7 ft Rocketman 10 % to 25 % faster than its table; the maker's own
  16-row Iris Ultra log -17 % to +3 % (median -7 %) of its rating, with seven rows from one tester, one day and one load spreading by about 15 %.

Sources: Firth, *Peak of Flight* 662, <https://www.apogeerockets.com/education/downloads/Newsletter662.pdf>; Knacke, *Parachute Recovery Systems Design Manual*, NWC TP 6575 (1991), archive.org DTIC ADA247666.
Firth's and Knacke's figures above are read through a third-party compilation, `docs/research/hobby-parachute-cd.md` of <https://github.com/nrdptel/fusionspace-eridanus> (read 2026-12-10; a secondary source whose
figures were not checked against the original plots and which is not in this repository; `docs/research/descent.md` cites it the same way).

**What the spread covers**: the `Cd` as flown against as entered, the area basis (nominal against projected diameter), the canopy's own variation and the speed dependence of `Cd`. **What it does not**:
the mass the rocket flew at (the dry-mass draw is 2 %, a descent rate moves by half of it), the wind's vertical component, a drogue's airframe drag (`docs/research/descent.md`: the model's drogue rate is 34 % to 82 % fast on the six training flights), and which of the stated canopies actually flew.

**Check against the logged descents** (`docs/validation.md`, "Descent rate and descent time", *Coverage of the descent-rate band*; evaluation only, the width was not tuned on it). For each scored rate the
scorecard flies 200 dispersed descents of the fixture's own recovery with only the canopies' drag areas drawn, reads each as the log is read (the least-squares slope over the same altitude window) and counts the
measured rates inside the central 68 % and 90 % intervals:

| scored main rates, n = 10 | inside 68 % | inside 90 % |
|---|---|---|
| spread 0.10 (the earlier app value) | 0 of 10 | 1 of 10 |
| spread 0.20 (shipped) | 2 of 10 | 3 of 10 |

The band **does not hold the measured spread**, shipped or not: the errors of the model's main rate against the logs have a root-mean-square of 0.27 in `ln` of the speed (about 27 %), which would take a drag-area
sigma of about 0.55 to cover as canopy alone; that is not the spread of a canopy (Firth's 15 flights, one canopy, mass known, give 0.10 in speed), it is two things the fixtures do not pin down. The five Harvey Mudd flights, with a weighed mass and a stated `Cd` of 0.75, are all
fast (+9 % to +60 %, four of them +9 % to +22 %: the sign Knacke predicts), while three of the four design-file flights are 28 % to 32 % slow; one scored main, UND 2023-04-02, is +6.5 %. No width given
to the canopy alone fits both signs, and fitting one would be tuning on the flights. The Simulate screen therefore says on hover that the range is the least a descent rate can vary, with these counts
(`bowshock_app_core::uncertainty::DESCENT_HOLDS`), and the importer warns on the two canopy inputs most often wrong (`auto`, and a `Cd` above 1.3 on a nominal diameter,
`bowshock-model` `ork/builder/internal.rs`).

Where: `analysis.rs` (`CANOPY_CDA_SIGMA`, `canopy_scale`, `MonteCarloRun::descent_rates`), `app-core/src/aero.rs` (`dispersion()`), `app-core/src/uncertainty.rs` (`Band::descent`),
`crates/bowshock-simulate/src/simulate/results.rs` (a range under each canopy's row of Recovery), `tests/scorecard/descent.rs` (`rate_bands`, `coverage`).

## Level 3: the apogee interval against measured apogees

`scorecard --level3` flies the dispersion Monte Carlo (400 runs per variant) on every flight fixture it can fly here (22 of the 30: six need the owner's local RASP file, two have no motor in the catalogue; stored in
`tests/data/validation/level3.json`) and counts the flights whose measured apogee lies inside the central 68 % / 90 % interval. Thrust 3 % and dry mass 2 % (the existing
sigmas) are in every row; wind, rail, canopy and deployment draws do not change a vertical flight's apogee appreciably and are 0. Evaluation only: nothing was tuned on it.

| dispersion | all 22 flights, inside 68 % / 90 % | training 6 | holdout 16 |
|---|---|---|---|
| thrust + mass only | 0.36 / 0.59 | 0.67 / 0.67 | 0.25 / 0.56 |
| + scalar drag `cd_scale` 5 % (the app's default) | 0.45 / 0.59 | 0.67 / 0.67 | 0.38 / 0.56 |
| + aerodynamic model form (`aero_model_form = 1`, replaces the scalar) | **0.82 / 0.95** | 1.00 / 1.00 | **0.75 / 0.94** |

With 22 flights the binomial standard error of a coverage is 0.08 to 0.10, so 0.82 and 0.95 are consistent with nominal 68 % and 90 % (over-covering a little at 68 %, as at level 1), and
the app's present intervals (0.36 / 0.59, 0.45 / 0.59) are clearly too narrow: the scalar 5 % drag dispersion captures a few more flights than none, the model-form draw most of them.
The one flight outside the model-form 90 % interval is `und-2024-fullscale` (measured 4370 ft against 5515 ft nominal, 26 % high: more than a drag effect; it is the worst flight of the
scorecard); with thrust and mass alone nine flights are outside it (`blister`, `ion-drive`, `torrent`, `raven`, `thunder-and-lightning`, `hyperion-ii`, `itzamna-lonestar-2026`,
`und-2023-04-02` and that one). The model overpredicts the holdout apogee on average (+3.9 %): the interval is symmetric in log drag, so a bias of that sign takes flights to the low edge. The interval does not contain measurement
or fixture error (weights, motor, altimeter) either, and the intervals are wide for the fastest flight (`dont-debate-this`, Mach 3+: 37 000 to 85 000 ft at 90 %).

## Files

`crates/bowshock-sim/src/aero/calibration.rs` (factor list, band weights, the JSON types, `Calibration::shipped`, features, inflation), `aero/uncertainty.rs`,
`aero/model.rs` (the factors in `each_drag` / `each_component`, `Aero::{calibrated, physics_only, with_factors, factors}`), `data/aero-calibration.json`, `analysis.rs`, `flight/{mod,dynamics}.rs`,
`tests/scorecard/{calibrate,flights,stats,report}.rs`, `examples/scorecard.rs`, `tests/data/validation/level3.json`, `docs/validation.md` (generated).

## Switching it off, and on

`Aero::new` applies the shipped factors only when the file says `enabled_by_default` (it does not). `Aero::physics_only()` is always available, `Aero::calibrated()` applies the file's factors
whatever the default, `Aero::with_factors(...)` takes any factors. The model-form draw is a separate switch (`Dispersion::aero_model_form`).

## References

* Gelman, A. (2006), Prior distributions for variance parameters in hierarchical models, *Bayesian Analysis* 1(3), 515-534 (half-normal prior on a group scale).
* Vehtari, A., Gelman, A. and Gabry, J. (2017), Practical Bayesian model evaluation using leave-one-out cross-validation and WAIC, *Statistics and Computing* 27, 1413-1432 (ELPD and its standard error).
* Roberts, D. R. et al. (2017), Cross-validation strategies for data with temporal, spatial, hierarchical, or phylogenetic structure, *Ecography* 40, 913-929 (group-structured folds; random folds leak).
* Rasmussen, C. E. and Williams, C. K. I. (2006), *Gaussian Processes for Machine Learning*, MIT Press, section 4.2.3, eq. 4.32 (the non-stationary Gibbs kernel).
* Barber, R. F., Candes, E. J., Ramdas, A. and Tibshirani, R. J. (2021), Predictive inference with the jackknife+, *Annals of Statistics* 49(1), 486-507 (the interval calibration from leave-one-out residuals).
* Roy, C. J. and Oberkampf, W. L. (2011), A comprehensive framework for verification, validation, and uncertainty quantification in scientific computing, *Computer Methods in Applied Mechanics and Engineering* 200, 2131-2144 (extrapolation of the validation-domain model-form uncertainty).
* Kennedy, M. C. and O'Hagan, A. (2001), Bayesian calibration of computer models, *J. Royal Statistical Society B* 63, 425-464; Brynjarsdottir, J. and O'Hagan, A. (2014), Learning about physical parameters: the importance of model discrepancy, *Inverse Problems* 30, 114007 (confounding of calibration parameters with discrepancy).
* Lewandowski, D., Kurowicka, D. and Joe, H. (2009), Generating random correlation matrices based on vines and extended onion method, *J. Multivariate Analysis* 100, 1989-2001 (LKJ prior behind the shrinkage of the correlations).
* Dwork, C. et al. (2015), The reusable holdout: preserving validity in adaptive data analysis, *Science* 349, 636-638 (one look at the holdout).
