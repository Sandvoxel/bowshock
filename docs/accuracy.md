# How accurate is Bowshock?

A plain-language summary with the numbers behind it. Every figure names the file or command it comes from; a statement that nothing measured backs is marked **[inference]**. State of the numbers: commit `27344c6` plus the uncommitted working tree of 2026-12-09, including the subsonic base law of `docs/aero-changelog.md` entry 20
(`docs/validation.md`, `docs/flight-comparison.md`, `docs/openrocket-comparison.md` and `docs/rasaero-comparison.md` were regenerated from it; the `.ork` importer and exporter changes in that tree are not committed).

Detail is in [validation.md](validation.md) (the scorecard), [flight-comparison.md](flight-comparison.md) (like-for-like flights), [openrocket-comparison.md](openrocket-comparison.md), [rasaero-comparison.md](rasaero-comparison.md),
[aero-changelog.md](aero-changelog.md) (every change with its before and after) and [aero-calibration.md](aero-calibration.md) (the uncertainty bands).

Source tags: **V** `docs/validation.md`; **FC** `docs/flight-comparison.md`; **ORR** `tools/flight-comparison/openrocket-on-rasaero.csv` (OpenRocket flown on the 21 RASAero II fixtures); **OR** `docs/openrocket-comparison.md`; **RC** `docs/rasaero-comparison.md`;
**CL n** `docs/aero-changelog.md`, entry n; **BD** `docs/research/base-drag.md` (the evidence behind CL 20); **DX** `docs/research/supersonic-flight-diagnosis.md`; **BC** `docs/research/flight-bias-cause.md` (its per-flight split is not reproducible from the repository, the aggregates are in CL 19).
Numbers marked *scratch* came from experiment hooks that are not in the repository and cannot be reproduced from it.
OR and RC were regenerated on 2026-12-09 at the same state as this page, after CL 20 (the OpenRocket side of OR is its earlier harness output, not re-run; the RASAero II side of RC is the stored CSVs of its earlier run: RASAero II was not re-run for them; the seven `.ork` flights in RASAero II are FC §2.2, flown in a VM).

## 1. In one paragraph

Against wind-tunnel and free-flight data the lift and drag are within about 7-17 % mean error on held-out configurations, on ten configurations of which one supplies 56-76 % of the points (§2), and the centre of pressure sits 0.5-0.8 cal forward of the data on average.
Against real flights Bowshock over-predicts apogee: **holdout 9.8 % mean error, +7.4 % bias; training 6.5 % / +4.4 %** (§3). The excess is concentrated in rockets whose flown mass is unknown: the seven `.ork` flights read 12.8 % / +12.7 %, the 13 weighed Harvey Mudd rockets 7.2 % / +7.2 %, the flights with a recorded launch weight 8.4 % / +4.9 % (holdout) and 5.8 % / −0.5 % (training).
**On the seven `.ork` flights Bowshock is the furthest of the three programs from the measured apogee: 12.8 % / +12.7 %, against OpenRocket 7.5 % / +1.2 % and RASAero II 8.9 % / +5.2 % (10.2 % / +8.6 % at its smoother finish).** At the same inputs Bowshock flies 3.4-8.0 % above RASAero II and about 6 % above OpenRocket, with the gap made in the coast (§4). **Mass cannot explain that gap: all three programs fly the same mass.** The cause is not found; the candidates that remain, each with its size, are open issues (§7). The scored errors of Hyperion, Prometheus and Itzamna are understated by about 4 points for every program, because their bay thermometers were sun-heated (§3).
Where the launch weight is recorded the order reverses: on 13 subsonic flights Bowshock reads 5.2 % / +0.2 %, OpenRocket 7.6 % / −4.0 % and RASAero II 5.4 % / +1.4 % as published (5.7 % / −5.5 % on the altimeter's datum, an inference) (§4). Below Mach 1.2 Bowshock and RASAero II are level; the supersonic flights are where Bowshock is furthest off (§4).
Where Bowshock differs from OpenRocket or RASAero II the measurements decide some rows for Bowshock (lift, nose wave drag, the level of the subsonic base drag), some for the other program (supersonic centre of pressure, supersonic flight level), and many not at all (§5, §6).

## 2. Against wind-tunnel and free-flight data

**Data.** 38 scored configurations (28 training, 10 holdout; 7 more are sealed): normal-force slope (CNα), centre of pressure (Xcp), zero-lift drag with and without the base (CD0, CA), nose drag, and (training only) pitch and roll damping (`crates/bowshock-sim/tests/data/validation/`, V "Results by configuration").
**Error measure.** *Mean %* = mean of |model − data| / |data|; *bias* = mean(model − data). V also gives "rms z" (error ÷ the source's stated uncertainty, with floors of 3 % of CNα, 0.1 cal of Xcp, 0.005 of CD0); the held-out rms z of 2.5-6.2 is large because those uncertainties are small, so read the percent errors.

**How held-out data work** (V "The split: training, holdout and sealed").

* The unit is a whole configuration. **Training** is what the model was built or tuned on (the Basic Finner and Arcas, Stoney's nose drags, the Taylor-Maccoll cones, and any configuration moved there by a change that tuned on it). A dataset's side is fixed when it enters the registry, by its report number, before the model is run on it; at least one finned configuration below and one above Mach 1.2 must stay held out (`scorecard_regression`).
* **Holdout is not a clean test.** It is scored on every run and the model's development has been judged against it; V cites Dwork et al. 2015. Read "holdout" as "not tuned on", not "never seen". For flights it is worse: four of the 22 holdout flights were diagnosed one by one (CL 12 was made because of Kinsel A-601, −16.6 % → +7.3 %; CL 19 split the bias flight by flight).
* **Sealed** configurations are evaluated only by `scorecard --sealed`, once per released model version, and logged in `crates/bowshock-sim/tests/data/validation/sealed-log.json`. **The first sealed set has been spent**: scored once on 2026-12-08 (6 configurations, 7 flights; CL "Sealed evaluation"): CNα rms z **4.68**, Xcp 2.40, CD 4.14 and flights 13.8 % / +11.3 %, against 2.54 / 5.76 / 6.26 on the holdout (V). The sealed lift was worse than the holdout's, the CP and drag better; CNα was +9 % high overall and +24 % high at Mach 0.8-1.2 on the Tri-Service fins; supersonic CD0 was 20 % high on three NACA wing-body models. The seven flights then became training (a fixture bug was found: +5.7 % bias once corrected, CL "The spent sealed flights").
  The set was **re-sealed**: the six registry configurations stay sealed by name but have been seen once; `tmx2774-aft-fin-planforms` (24 rows, Mach 1.6-2.86) is genuinely unseen; no flight is sealed now (V "Batch of 2026-12-09"; `sealed-log.json` has the one entry). The next look mixes one first look and six second looks.

**Results by quantity and Mach band** (V "Results by quantity, Mach band and split"; mean % error, bias in the quantity's unit):

<!-- table:bands -->
| quantity | band (Mach) | holdout n | holdout mean % | holdout bias | training n | training mean % | training bias |
|---|---|---|---|---|---|---|---|
| CNα (/rad) | < 0.8 | 36 | 7.9 | +0.270 | 46 | 16.2 | −0.668 |
| | 0.8-1.2 | 57 | 7.1 | +0.100 | 93 | 13.9 | −0.247 |
| | 1.2-2.5 | 69 | 6.6 | +0.157 | 94 | 10.7 | +0.486 |
| | 2.5-5 | 93 | 11.2 | +0.060 | 53 | 10.3 | +0.224 |
| | **all** | **255** | **8.6** | +0.125 | 286 | 12.6 | +0.014 |
| Xcp (cal from nose) | < 0.8 | 47 | 13.1 | −0.376 | 51 | 7.9 | −0.621 |
| | 0.8-1.2 | 57 | 19.2 | −0.826 | 98 | 8.8 | −0.618 |
| | 1.2-2.5 | 69 | 8.7 | −0.458 | 102 | 7.0 | −0.110 |
| | 2.5-5 | 97 | 12.1 | −0.365 | 49 | 4.5 | −0.112 |
| | **all** | **270** | **12.9** (0.63 cal mean) | −0.488 | 300 | 7.3 | −0.363 |
| CD0 (total drag, with base) | < 0.8 | 2 | 9.1 | +0.028 | 19 | 12.5 | +0.023 |
| | 0.8-1.2 | 87 | 16.4 | +0.049 | 278 | 13.6 | +0.004 |
| | 1.2-2.5 | 74 | 16.8 | −0.030 | 130 | 13.7 | −0.008 |
| | 2.5-5 | 15 | 16.9 | −0.033 | 25 | 8.4 | −0.019 |
| | **all** | **178** | **16.5** | +0.009 | 461 | 13.2 | −0.000 |
| CA (axial force without base) | < 0.8 | 35 | 11.0 | +0.014 | 39 | 24.3 | +0.004 |
| | 0.8-1.2 | 59 | 7.2 | +0.009 | 91 | 27.1 | −0.008 |
| | 1.2-2.5 | 58 | 8.4 | −0.005 | 26 | 17.8 | −0.026 |
| | 2.5-5 | 47 | 7.7 | −0.006 | 23 | 8.3 | −0.020 |
| | **all** | **199** | **8.3** | +0.002 | 179 | 22.7 | −0.010 |
| nose pressure drag | all bands | 6 | 4.4 | −0.001 | 210 | 1.1 | −0.000 |
<!-- /table -->

The 12 `CD0` rows of `agardb-dstg-twt` (a model on a rear sting, which raises the subsonic base pressure) are reference only since CL 20, which is why the CD0 training counts are lower than in the earlier tables (BD §2). Pitch damping Cmq (32 points) and roll damping Clp (26) are training-only: 20 % and 24 % mean error (V).

What the table does and does not say:

* **Ten held-out configurations, unevenly weighted.** `allen2005-tail-rocket` supplies 152 of the 255 CNα points, 152 of 270 Xcp and 152 of 199 CA (V). The 178 CD0 points are **two configurations**: `cone-finned-body-rm-l54a27` (83 points, 15.9 % mean error, bias +0.061, high) and `rm10-naca-tn3320` (95 points, 17.1 %, bias −0.037, low); the +0.009 average bias is two errors of opposite sign, not an unbiased model.
* **Normal force**: held-out mean error 7-11 % at every band. Below Mach 0.8 the +0.270 bias is made by four points: `trailblazer2-tn-d1786` (Mach 0.16-0.20, the one held-out rocket at low speed) is +9.6 % high in CNα (4 × 2.277 of the 36 × 0.270 summed bias) and its CP is 0.37 cal aft (V).
* **Centre of pressure: forward of the data by 0.5 cal on average** (−0.49 overall, −0.83 transonic), 14 % of held-out points inside one stated uncertainty; `allen2005-tail-rocket` alone is −0.86 cal over 152 points (V). This is listed as an open issue (§6).
* **Drag**: 16.5 % mean error on total CD0, 8 % on the part without the base; nose pressure drag within 1-4 %, the best-scored quantity (its six held-out points are all at Mach 2.5 and above; the nose method is built from Stoney's data, which is training).
* Training columns are not better across the board: the model was not tuned to every training set (Blue Scout's Xcp rms z is 20, V).

**Model-form uncertainty.** The app can attach a one-sigma band per quantity and Mach band (V "Calibration and model-form uncertainty"): CNα 0.07-0.25 in log (0.12 at Mach 0.6-0.9, 0.25 below Mach 0.6), CP 0.37-0.75 cal, CD0 0.12-0.23 in log; coverage on training (leave-one-configuration-out) 62-100 % in the 68 % band and 84-100 % in the 90 % band.
**The current bands have no holdout check**: V's holdout coverage columns are empty and `data/aero-calibration.json` has `"holdout_evaluated": false`. The statement in `aero-calibration.md` that the 90 % intervals hold on the holdout describes an older fit (its CNα band below Mach 0.6 is 0.080, V's is 0.245). The band is off by default in the app's results (`Dispersion::aero_model_form` = 0).

## 3. Against real flights

**Data.** 42 flights (22 holdout, 20 training; V "Flight validation"): hobby, course and university rockets with a logged apogee, flown with the build-up drag at **one finish rule for all of them: the app's default 20 µm** (CL 16; a fixture states its real skin only if its source does), the flight's own site and rod, and the catalogue motor **at its certified impulse** (CL 19).
Seven are the `.ork` flights; six are "local" supersonic flights whose motor curves exist only in RASAero II's own `rasp.eng` (they reproduce only with `BOWSHOCK_RASP_ENG`). The design program's own setting (RASAero II's `roughness_in`; an `.ork`'s own finishes) is one extra column: holdout 10.1 % / +9.5 %, training 14.5 % / +13.4 % (V).

**Apogee error** (V; percent of the measured apogee; + = Bowshock too high):

<!-- table:apogee-bands -->
| split | peak-Mach band | n | mean \|error\| | bias | worst |
|---|---|---|---|---|---|
| holdout | subsonic | 9 | 8.2 | +7.1 | 25.3 |
| | transonic | 7 | 9.1 | +6.7 | 23.3 |
| | supersonic | 4 | 5.8 | −0.8 | 10.2 |
| | high (> 2.5) | 2 | 27.7 | +27.7 | 30.0 |
| | **all** | **22** | **9.8** | **+7.4** | 30.0 |
| training | subsonic | 3 | 6.2 | −6.2 | 15.1 |
| | transonic | 8 | 7.5 | +7.4 | 19.4 |
| | supersonic | 8 | 6.0 | +5.4 | 13.6 |
| | high | 1 | 4.7 | +4.7 | 4.7 |
| | **all** | **20** | **6.5** | **+4.4** | 19.4 |
<!-- /table -->

**Apogee error by where the flown mass comes from** (V; flights by `mass_provenance`):

<!-- table:apogee-mass -->
| split | mass | n | mean \|error\| | bias | worst |
|---|---|---|---|---|---|
| holdout | launch weight recorded for the flight | 15 | 8.4 | +4.9 | 30.0 |
| holdout | design file (`.ork` flights) | 7 | 12.8 | +12.7 | 25.3 |
| training | launch weight recorded | 6 | 5.8 | −0.5 | 15.1 |
| training | **dry weighed** (the 13 Harvey Mudd course flights: 7 E190 at +7.7 %, 6 Adventurer at +6.7 %) | 13 | 7.2 | +7.2 | 19.4 |
| training | design file (Wildhorn) | 1 | 2.0 | −2.0 | 2.0 |
<!-- /table -->

**The weighed rockets are still high.** The 13 Harvey Mudd rockets, whose dry mass was weighed, read 7.2 % / +7.2 % [computed from V's flight table]; they are not in the "recorded launch weight" rows, which are therefore not a clean test of the model either. With them the 19 training flights that have a recorded or weighed mass read 6.8 % / +4.8 % rather than 5.8 % / −0.5 % [computed from V's flight table]; the grouping by mass source was made after the errors were seen. The recorded-launch-weight holdout group still holds Proteus 6 and Qu8k (+25.5 %, +30.0 %); without them the 19 recorded-weight flights of both splits are 5.6 % / +0.8 % [computed from V's flight table; 5.7 % / +1.4 % before CL 20]. Thirteen of the 20 training flights are two Harvey Mudd airframes, so the training figure is closer to two rockets than to twenty.

**Peak speed and time to apogee** (V "Peak speed and time to apogee"): peak speed is scored on 11 flights, mean error 6.6 % / +5.8 % on the 4 holdout and 3.8 % / +2.3 % on the 7 training (the four UND speeds are barometer derivatives taken while the barometer lags and are reference only); time to apogee on 11 training flights, 2.3 % mean error, −0.3 % bias.

**Where the error is made** (CL 19; BC; **the split is weak and not reproducible**: scratch scripts, not kept). On the 21 flights with a log, total +8.8 % = +10.9 % before burnout, −1.9 % in the coast; holdout 7: +13.3 = +17.8 − 3.9; training 14: +6.6 = +7.5 − 0.9. **On the six rows with unadjusted inertial data (four 2022 Adventurer flights, Hyperion, Prometheus) it is +8.8 / −1.4.** Eight rows use an accelerometer closed with a fitted offset (±5 % in impulse per unit mass), four are UND barometer rows (the least reliable; one is +46.1 / −18.7), and on 9 of the 18 rows that have both numbers the coast part and the measured coast drag disagree in sign (BC §1). What it supports: the boost is short of impulse per unit mass on most logged flights. Causes found, in order of the apogee they carry:
(1) **flown mass above the file's**: sourced for Prometheus (13.93 kg dry against the `.ork`'s 11.75 kg: its flown mass is now the sourced one, apogee +5.3 % → −0.3 %), unrecorded for Hyperion and UND; (2) **the bundled AeroTech J570W file** is the 1998 test (1033.8 N s), the motor was re-certified in 2003 at 973.1 N s: four flights fly it (Raven +19.2 %, `hmc-e190-j570w` +20.0 %, Adventurer J570W +8.8 %, Byrum +4.1 %).
**How it was fixed:** every catalogue motor now flies its certified total impulse, the data file's curve scaled to the listing (`Motor::certified_scale`, CL 19; files more than 15 % off their listing, and user files, stay as they are): those four flights became +13.6, +13.5, +2.3 and −2.3 %, and the holdout moved from 10.5 % / +8.5 % to 10.2 % / +8.1 %, training from 7.1 % / +5.8 % to 6.4 % / +4.5 %. It also made one flight worse on purpose (Ion Drive −9.8 % → −14.8 %: its K550W file is 5.6 % above its listing and the flight was already low).
(3) **trajectories the scorecard does not fly** (Itzamna's logged tilt at burnout is 38°, the model's 13°; the two 2021 Adventurer flights weathercocked); (4) delivered impulse about 2 % below the certified value on the one weighed airframe (0.978 ± 0.008).
**Whether the drag is also low is open.** Against the headline model (20 µm, the fixture's mass) the measured coast drag is 1-2 % high on the weighed airframe (1.00, 1.00, 0.95, 0.89 after the second reduction, BD §4.1), 5-10 % high on Hyperion, high on Itzamna at the 20 µm default (1.28; 0.75-0.93 at the file's finishes), 9-34 % high on the E190 (not resolvable better than ±20 %, BD §4.3) and 5-17 % low on Prometheus (BC; BD §4.2); and at the same mass and finish Bowshock's coast drag is below RASAero II's and OpenRocket's on all seven `.ork` flights (FC §2.2, §3). A mass error is shared by all three programs, so it cannot explain a difference between them (§4). A global impulse factor (0.975) was fitted and **rejected** (leave-one-airframe-out: 4 of 9 airframes improved, airframe-weighted error 5.53 % → 6.05 %); like the calibration, it is not applied.

**Coverage of the uncertainty band** (V "Apogee intervals against the measured flights"; 36 flights; fraction of measured apogees inside the central 68 % / 90 % interval):

<!-- table:coverage -->
| dispersion | inside 68 % | inside 90 % | holdout (68 / 90 %, n 16) |
|---|---|---|---|
| thrust 3 % + dry mass 2 % | 0.39 | 0.53 | 0.38 / 0.50 |
| + scalar drag 5 % | 0.47 | 0.58 | 0.38 / 0.56 |
| + aero model form | **0.81** | **0.97** | 0.69 / 0.94 |
<!-- /table -->

So with the aerodynamic band the 68 % interval holds 81 % of the flights (69 % of the holdout) and the 90 % interval 97 % (94 %); thrust and mass spread alone cover 39 % / 53 %. The model-form band comes from the registry, not from flights. The flown mass of an unweighed design (published as-built median +7.4 % above the file, interquartile −1.4 to +13.1 %, BC) is much larger than the 2 % mass dispersion.

**Honest limits.**

1. Mean apogee error is 6-10 %; single flights are wrong by 13-30 % (Qu8k +30.0 %, Proteus 6 +25.5 %, UND 2024 full-scale +25.3 %, Itzamna +23.3 %, Hyperion +18.2 %; V flight table). The design-file flights flew lower than predicted by 12.7 % on average.
2. **The `.ork` flights are low-confidence fixtures (design-file mass), and they are the flights where Bowshock is furthest from the measurement: 12.8 % / +12.7 %, against OpenRocket 7.5 % / +1.2 % and RASAero II 8.9 % / +5.2 % on the same fixtures at the same masses.** Unreliable fixtures do not explain why Bowshock is the furthest of three. The recorded-weight flights (8.4 % / +4.9 % holdout, 5.8 % / −0.5 % training) are the better-defined test but not a clean one: the weighed Harvey Mudd rockets are +7.2 % high (above).
3. **The scored errors of Hyperion, Prometheus and Itzamna are understated by about 4 points, for all three programs.** Their site temperature is a sun-heated bay sensor, so the barometric conversion is 4-5 % too large against GPS and inertial height (against GPS Hyperion was +22.3 % where +17.2 % was scored; BC §4.4, FC §1). The correction that lowers an error was made (Prometheus's sourced mass); the one that raises errors (reanalysis temperatures) was not (§7).
4. Proteus 6 and Qu8k apogees are second integrals of accelerometers, 60-90 s long, with no second source (V instrument column; DX §8).
5. **Not validated at all: descent rate, drift and landing point, parachute deployment, everything after apogee** (V "What is not validated"); pitch and roll damping are training-only.
6. No hobby rocket's static CNα or CP is in the data.
7. Laminar-to-turbulent transition, boundary-layer cut-back of fins and separated flow are not modelled.

## 4. Head to head with the other programs

**Seven `.ork` flights** (FC §2, §2.2; mean |error| / bias against the measured apogee as the altimeter reads it):

| | apogee | peak speed (three flights with a measured peak) |
|---|---|---|
| OpenRocket (stored simulation) | **7.5 % / +1.2 %** (7.2 % / +1.5 % flown on the fixture's day) | 8.4 % / +6.9 % |
| RASAero II (flown in a VM, 30.5 µm; 10.2 µm) | **8.9 % / +5.2 %**; 10.2 % / +8.6 % | **7.1 % / +7.1 %** |
| Bowshock on OpenRocket's inputs (the `.ork`'s own finishes) | 9.0 % / +7.3 % | |
| **Bowshock as the scorecard flies it (20 µm)** | **12.8 % / +12.7 %** | 8.7 % / +7.6 % |

**On apogee Bowshock is the furthest of the three from the measurement, OpenRocket the nearest on average, RASAero II between**; flight by flight OpenRocket is nearest on Hyperion, Itzamna and UND 2024 full-scale, Bowshock on UND 2023-03-05 and Prometheus, RASAero II on UND 2023-04-02. **On peak speed RASAero II is nearest.** OpenRocket's figure is its stored simulation, which flies Prometheus at the `.ork`'s 18.47 kg; Bowshock and RASAero II fly the sourced 20.65 kg. All three read well above Hyperion's measured peak speed (+13 to +18 %). **The scored `.ork` errors of Hyperion, Prometheus and Itzamna are understated by about 4 points for all three programs** (sun-heated bay temperature, §3).
Bowshock minus OpenRocket on identical inputs: **mean +6.1 %** (+0.1 to +12.8 %); at RASAero II's 30.5 µm Bowshock is **3.4 to 8.0 % above RASAero II on every flight** (mean +5.4 %, BD §6.5). RASAero II's two finishes bracket Bowshock's 20 µm *roughness*, not its apogee: at 20 µm Bowshock is above RASAero II at **both** finishes on all seven flights (+4.0 to +10.2 % above the 30.5 µm run, +2.1 to +5.5 % above the 10.2 µm run, which is smoother than Bowshock's; FC §2.2). The gap is made after burnout (peak speeds agree with RASAero II within −3.9 to +2.0 %), in the coast.
**Mass is shared by all three programs and cannot explain the gap between them.** If the file masses are right, OpenRocket's and RASAero II's drag is nearer the truth; if the rockets flew 13-20 % heavier, Bowshock's is nearer and OpenRocket under-predicts these flights by about 6 % [inference: its error less Bowshock's like-for-like error]. Nothing measured shows which (FC §2.2). In OpenRocket's terms the difference is base drag +5.5 %, friction/pressure/fins/lugs −1.5 %, exhaust credit +1.4 %, rest +0.8 % on average (FC §3), and **a base raised to OpenRocket's level is contradicted** by free-flight base pressures (OpenRocket's law is 33-82 % above them at Mach 0.7-0.9), by free-flight and range total drag in the registry (+28 % / +40 % high with that law), and by the weighed Adventurer coast (the model would be 15-29 % too draggy; BD §1). The candidates that remain are open issues with sizes (§7).

**Subsonic flights with a recorded launch weight** (13 of the 20 RASAero II fixtures; BD §6.5, ORR): Bowshock 5.2 % / +0.2 %, OpenRocket 7.6 % / −4.0 %, RASAero II 5.4 % / +1.4 % as published. RASAero II's published apogees are geometric; put on the altimeter's datum with Bowshock's own conversion factor per flight they read 5.7 % / −5.5 % **[inference: the conversion is Bowshock's, not RASAero II's]**. On these flights, where the mass is known, both other programs read 4-5.5 % low and Bowshock is unbiased, which is the other side of the `.ork` result and the reason the base level was not raised (CL 20).

**Twenty RASAero II fixtures** flown in OpenRocket through the new `.ork` exporter (ORR; Proteus 6 excluded because OpenRocket tumbled; mean |error| / bias, %):

<!-- table:orr -->
| set | RASAero II | OpenRocket | Bowshock | OpenRocket vs RASAero II | Bowshock vs RASAero II |
|---|---|---|---|---|---|
| 20 flights vs measured | 5.7 / +2.3 | 8.5 / +0.4 | 6.8 / +2.3 | 7.7 / +3.5 | 9.6 / +5.5 |
| 13 flights, peak Mach < 1.2 | 5.4 / +1.4 | 7.6 / −4.0 | 5.2 / +0.2 | 5.2 / +1.6 | 8.2 / +6.1 |
| 7 flights, peak Mach ≥ 1.2 | 6.3 / +4.0 | 10.2 / +8.7 | 9.8 / +6.1 | 12.4 / +7.0 | 12.1 / +4.5 |
| 6 of those, without Kinsel A-601 | 6.7 / +5.3 | 4.8 / +3.0 | 10.2 / +5.9 | 6.3 / +0.1 | 12.2 / +3.3 |
<!-- /table -->

(Computed from the CSV; RASAero II's apogees are its author's published comparisons, not blind predictions. OpenRocket tumbled on Proteus 6.) Plainly:

* **Below Mach 1.2 Bowshock and RASAero II are level on mean error** (5.2 % and 5.4 %) and both are nearer than OpenRocket, which is low by 4.0 % on average; OpenRocket and RASAero II are close to each other there while Bowshock is above both.
* **Supersonic: OpenRocket is nearer the measurements than Bowshock** on six flights (4.8 % against 10.2 %); RASAero II is nearer than Bowshock on the seven (6.3 % against 9.8 %). **Kinsel A-601: OpenRocket +42.8 %, Bowshock +7.4 %, RASAero II −3.9 %** (OpenRocket's peak Mach 2.35, Bowshock's 2.08; ORR note: mass, CG, impulse and stability match the fixture and OpenRocket does not tumble, so the aerodynamic models differ, not the export). Qu8k: OpenRocket +4.6 %, RASAero II −4.3 %, Bowshock +30.0 %.
* Against RASAero II, excluding Proteus 6, OpenRocket is +3.5 % / 7.7 % and Bowshock +5.5 % / 9.6 %.

## 5. Where Bowshock differs from OpenRocket

OpenRocket 23.09. **Which side the measurements favour** is the last column; "none" means no measurement in the repository decides it. Sizes on the seven `.ork` rockets are from FC §3; sizes on the nine example rockets are from `docs/openrocket-comparison.md` (regenerated 2026-12-09 after CL 20), apogee in the rigid-body model (the powered-pods rocket is not comparable); "(OR)" cites that document.

| quantity | size | cause | evidence | favours |
|---|---|---|---|---|
| **Cd below Mach 0.8, base term** | total Cd −0.9 to −5.3 % at Mach 0.3 on the seven rockets (base −29 to −61 %); +5.5 % apogee on average (+1.0 to +8.6 %) | Bowshock: `C_DB = 0.040/√C_fB` on the base area, level to Mach 0.9 (CL 20); OpenRocket: Fleeman's `0.12 + 0.13 M²`. Base Cd 0.076 against 0.132 at Mach 0.3, 0.079 against 0.225 at 0.9 (Hyperion) | Free-flight base pressures of finned bodies with nothing behind the base (Hart, Peck): Bowshock's constant is their mean (K = 0.037-0.043; 0.037-0.050 over all bodies read), Fleeman's law is 33-82 % above them at Mach 0.7-0.9; training free-flight and range CD0 is +28 % (Mach < 0.8) and +40 % (0.8-0.95) high with Fleeman's base, +2.5 % / +13.7 % with the old law; weighed Adventurer coast, measured / Bowshock 1.00, 1.00, 0.95, 0.89, with Fleeman's base the model would be 15-29 % too draggy on all four (BD §1, §3, §4.1). On 13 subsonic flights with a recorded launch weight OpenRocket reads −4.0 % and RASAero II −5.5 % (inference), Bowshock +0.2 % (§4). Held-out transonic `cone-finned-body-rm-l54a27` is +15.9 % *high*, so a larger base term would be further off [inference]. **Weak points (BD §8):** the constant (0.029 to 0.050 is the spread of the readings; every clean set has fineness 11; the fall with 1/√C_fB for a longer body is Hoerner's law, untested), the Mach shape (Prometheus's measured coast Cd is flat from Mach 0.525 to 0.875 where the model rose; the Adventurer followed the old rise slightly better), finless bodies under-predicted by about 20 % | **Bowshock on the level** (four independent kinds of data); the Mach shape and the constant are open |
| **Base drag, Mach 1.2-2** | Bowshock +8 to +16 % above OpenRocket's | Aeroprediction mean curve against Fleeman `0.25/M` | the training Violent Agreement in-flight coast (Mach 0.55-1.47) is +19.1 % high, bias +0.051 (V; model above data) | none (data suggest Bowshock is, if anything, high) |
| **Drag rise from Mach 0.8 to 1.0 (pressure term)** | total Cd −17 to −31 % at Mach 0.9; OpenRocket's pressure term at Mach 0.9 is 0.041-0.154 of Cd, Bowshock's 0.0005-0.046 (Hyperion 0.145 / 0.0025, Prometheus 0.154 / 0.0005): as large a part of Hyperion's −30 % as the base term (0.143 against 0.146) | OpenRocket's transonic spike (its own Mach 0.9 behaviour, OR item 1); Bowshock's ramp of the fin wave drag (CL 6) and nose drag rise (CL 7) | no data isolates it on a hobby rocket; held-out transonic CD0 is mixed (+15.9 % and −17.1 %, two configurations); Arcas fin increments are 3-4× the model at Mach 0.95-1.1 (training, §7) | **none**; the data that exist (Arcas) say Bowshock's rise is too small |
| **Cd at Mach 1.2-2** | −3 to +15 % at Mach 1.2, −1 to +21 % at Mach 2 (seven rockets); the example rockets +4 to +25 % (OR) | base (above), exact nose wave drag (below), fin wave drag, Rep. 1307 carry-over | OpenRocket flown on six supersonic RASAero II fixtures is nearer the measured apogee than Bowshock (4.8 % against 10.2 %, ORR); RASAero II nearer still on seven | **OpenRocket and RASAero II** on the flights; none on the term |
| **Fin drag level** | fin term 0.083 against OpenRocket's fin sets 0.018 at Mach 0.3 (Hyperion); Bowshock's friction + fins + lugs is above OpenRocket's friction on all seven rockets (+12.6 to +27.3 % at Mach 0.3); fin term ×0.9 moves apogee 0.9 % (Hyperion, FC §3.1) | Bowshock charges fin friction on the fin's own chord, the blunt trailing edge and the leading edge; OpenRocket uses one friction coefficient from the rocket's length | tunnel fin increments (fins on − off; all five are *training*): Hart 0.26 data / 0.25 model, store 0.02 / 0.02, delta4fin 0.00 / 0.02 below Mach 0.8, but both Arcas models are low in every band (0.08 and 0.10 data against 0.06 below Mach 0.8, 0.27 and 0.33 against 0.08 at Mach 0.95-1.1) and Hart is 0.21 / 0.29 at Mach 1.1-1.6 (CL 10) | **leans Bowshock** (more fin drag than OpenRocket) on tunnel fins; no flight isolates it |
| **Finish** | Bowshock's own finish table for the same names would give +0.0 to +6.0 % apogee (mean +3.5 %, FC §2 walk, last column) | Bowshock's default is 20 µm (Hoerner's mass-production paint, a published row); OpenRocket's "regular paint" is 60 µm (no table has that row). The importer **keeps OpenRocket's roughness**; the scorecard headline flies 20 µm for every flight | published tables and measured hobby finishes (k_s 1-12 µm, CL "Finish") say 20 µm or smoother; the seven flights say rougher (60 µm everywhere +8.3 % bias, 20 µm +13.7 %, FC §2) and the weighed airframe's coast drag is 1-2 % above Bowshock's at 20 µm (BC) | **none** (the flown mass decides it; undecided) |
| **Nose wave drag, ogive** | Mach 1 / 2 nose pressure drag 0.050 / 0.061 against 0.0012 / 0.0004; whole-rocket Cd +4 to +25 % at Mach 1.2 (OR) | OpenRocket's code gives an ogive almost no wave drag, though its own documentation says an ogive is about a cone | nose drag against Stoney (training, the method's data) 1.1 %, Syvertson-Dennis (held out, six points, Mach ≥ 2.5) 4.4 %; changing the nose to a cone moves OpenRocket's Cd +11.6 % at Mach 1.2, Bowshock's +0.4 % (RC) | **Bowshock** |
| **Exhaust credit** | +1.4 % apogee on average (+0.3 to +2.0 %) on the seven rockets; on the Spaceport final it *lowers* the apogee by 1.8 / 2.6 / 1.2 points (+2.2 / +5.3 / +2.9 % with the jet, +4.0 / +7.9 / +4.1 % without); worth 5.3 / 5.7 points of the +23 / +36 % of Proteus 6 / Qu8k against RASAero II (FC §4) | Moore-Hymer jet model takes base drag out while a motor burns; OpenRocket has none | NASA TP-2005 cold jets (11 rows, Mach 1.65-2.5, thrust coefficient ≥ 5.5): model 6 % mean error, the area rule 55 %; nothing at moderate thrust; no flight resolves it | **none** on flights; the form is supported where data exist |
| **Thrust rises with altitude (OpenRocket has none)** | Spaceport final apogee against OpenRocket −0.7 / −1.4 / +0.9 % before the term (OR) → **+2.2 / +5.3 / +2.9 %** now; two-stage sims −0.0 / +6.1 %; the eight example rockets −2.3 to +6.1 % over every simulation | Bowshock adds `(101 325 Pa − p) A_exit` to the curve (CL 13); OpenRocket flies the curve as it is | physics (RASAero II does it; NFPA 1125 asks for sea-level curves); Proteus 6's measured peak speed: Bowshock +0.4 % (V), 3095 ft/s (−3.3 %) without the term (CL 13, estimated nozzle); the speed's own uncertainty is 3-5 % (DX §8); one flight. Size if curves were fired uncorrected at 81 kPa: 0.7-6.9 % of apogee (CL 18) | **Bowshock in principle; size undecided**; on the Spaceport final the apogee is +4.0 / +7.9 / +4.1 % above OpenRocket's with the jet credit off and the altitude thrust on (`compare_openrocket`) |
| **Lift and CP below Mach 0.9** | CNα +25 % at Mach 0.3 on the dual-parachute rocket; +22 to +35 % on the others; CP 0.2-0.6 cal aft (OR, re-checked: dual-parachute +25.3 %, CP +0.37 cal) | NACA Rep. 1307 carry-over `(1 + τ)²` against Barrowman's `1 + τ` | Basic Finner (Mach 0.7-0.97) CNα 16.5-18.8 /rad against Barrowman's 11.6-13.5 (OR); held-out CNα rms z 3.99 → 2.58 over the lift revisions (OR). Held-out subsonic CNα is high (+0.270 /rad, made by four Trailblazer II points: +9.6 %, V); with the current bands the difference is about 1 τ below Mach 0.6 (band 0.245) and 2-2.6 τ at Mach 0.6-0.9 (0.117) | **leans Bowshock** for direction (training finned models are 6-31 % low); size uncertain; **no hobby-rocket CNα or CP measured** |
| **Lift and CP above Mach 1.2** | CNα +79 to +107 % above Mach 1.5 (Mach 2: 8.96 OR, 14.45 Bowshock, 16.77 RASAero II on the simple rocket); CP 0.5-1.3 cal aft (OR) | finite-span linear theory plus Rep. 1307 carry-over against Niskanen's single-surface slope (half the flat-plate value) | Basic Finner CNα within 5.2 % / 5.1 % (24 points, Mach 1.05-2.75) where the OpenRocket-like slope was 14-20 % low; held-out supersonic CNα +6.6 % mean error (V); the sealed look: +8 % high supersonic | **Bowshock** |
| **Transonic lift bridge** | CNα +41 to +71 % at Mach 1.0-1.4 (OR) | documented quartic between Mach 0.9 and 1.05 against OpenRocket's code, which evaluates the slope at the current Mach | held-out transonic CNα +7.1 % mean error, 49 of the 57 points one configuration (V); the sealed look +24 % high on the Tri-Service fins | **Bowshock on the held-out data; on other planforms it can be high** |
| **Stability margin off the rail** | calm air +4.4 to +12.4 % (nine rockets, excluding the winglet rocket at −10.5 to −14.4 % and the tube-fin rocket at −3.0 %); **in wind +8.9 to +31.7 %** (Spaceport final N1000 2.20 against 1.67 cal), winglets −7.0 to −11.2 % | the larger CNα and CP aft (rows above); the rigid body evaluates it at its own angle of attack | no measured margin exists | **none** |
| **Body lift at angle of attack** | CNα at 2° +20 to +31 % (OR) | Jorgensen's crossflow lift against a constant coefficient | none | **none** |
| **Landing distance in wind** | −69.3 to +59.0 % (Spaceport final N1000 36 m against 117 m; subscale sim 3 46 m against 29 m; two-stage +24.2 / +46.4 %); simple rockets within −4.8 to +2.6 % | the rigid body turns into the wind harder; the descent is flown as a point mass in both programs | **no measured landing exists** | **none** |
| **Flight time under the parachute** | −2.4 to +7.6 % in wind (two-stage sim 2 +7.6 %); −3.5 to +8.0 % in calm air (nine rockets, powered-pods rocket excluded) | canopy opening and descent rate | no measured descent; descent is unvalidated (§3) | **none** |
| **Atmosphere aloft** | Prometheus "not drag" +3.8 % of apogee (FC §3, includes the altitude thrust) | Bowshock: standard lapse with the site's temperature offset held to 85 km; OpenRocket: its own atmosphere (Prometheus: 306.5 K at 1401 m cooling faster) | on the four supersonic RASAero II flights fading the offset out by 11 km lowers the apogee 1.2-2.4 % (DX §4, *scratch*) | **none** |
| **Rail-exit speed** | −2 to −4 % against OpenRocket's default 50 ms step, within 1 % against its 2 ms run | OpenRocket's step overshoots the rail end | none | OpenRocket's step, not the model |
| **OpenRocket 23.09 behaviours not copied** | tube-fin rocket CP +0.52 to +0.62 cal, Cd −9 to +17 % against 23.09 as shipped | tube-fin CP interpolation, bore drag ÷ β above Mach 1 (OpenRocket's own upstream fixes `c01d03a7`, `efabea53`, `a1d46a88`) | against the fixed code Bowshock's drag per tube agrees to 0.05 % (OR) | Bowshock agrees with OpenRocket's fixed code |

## 6. Where Bowshock differs from RASAero II

RASAero II 1.0.2.0's numbers are its stored outputs (RC, the example files) except the seven `.ork` flights, which were flown in a VM for FC §2.2. RC was regenerated 2026-12-09 after CL 20 with the stored CSVs (subsonic Cd rows moved by about 0.02 with the base law, mean Mach 0.3 difference against RASAero II −33 % → −31 %; dual-parachute CNα at Mach 0.3 18.44, worst CP −1.268 cal).
On 21 flights Bowshock − RASAero II is +6.4 % on average (mean |difference| 10.2 %, 17 beyond ±5 %); on the 11 flights flown below Mach 0.9 the gap correlates with the fin-edge area over the reference area at r = +0.53 (FC §4).

| quantity | size | cause | evidence | favours |
|---|---|---|---|---|
| **Lift and CP below Mach 0.9** | CNα +26 to +35 % at Mach 0.3 (+33 to +47 % at 0.8); CP 0.13-0.46 cal aft (RC item 3) | RASAero II and OpenRocket keep Barrowman's `1 + τ` | as the OpenRocket row above | leans Bowshock for direction; no hobby-rocket measurement |
| **CNα at Mach 1.2-4** | +10.9 % at Mach 1.2 (+0.5 to +29 %), −4.1 / −5.4 / −4.8 % at Mach 2 / 3 / 4 (−14 to +14 % per rocket) (RC item 3) | chart-based wing theory against Bowshock's Mach-box solution; RASAero II's fins are cut back (below) | Basic Finner within 5 %; RC compared the theory with RASAero II's wing values within ±5-9 % | none (each is within the other's range) |
| **Supersonic CP** | RASAero II's CP is aft of Bowshock's by 0.46 / 0.70 / 0.81 cal at Mach 2 / 3 / 4, mean of six rockets (RC item 3, regenerated with the boat-tail change) | body-lift centroid too far forward in Bowshock | Arcas `x_cp` was 6.1 % / 8.2 % forward (RC), 3.0 % / 5.0 % after Moore's boat-tail loss (CL "Supersonic centre of pressure"); Arcas Xcp bias −0.64 / −0.26 cal (long / short, high band); the Basic Finner family is 0.2-0.4 cal forward | **RASAero II** (Bowshock's CP is still forward on Arcas) |
| **Rail-guide and launch-lug drag** | a 7 mm lug 0.225 of Cd (RASAero II) against 0.033; the dual-parachute rocket's two guides 0.197 against 0.050 (Mach 0.3), 0.210 against 0.068 (Mach 2): 3.1-3.9× (RC item 1) | RASAero II models two lugs and two guides charged by frontal area and diameter × height; Bowshock a Darcy lug and a Gowen-Perkins cylinder | no published rocket-guide drag; NASA TN D-7369 (cylinders in a **laminar** boundary layer, Mach 2.3-4.6, 0.2-0.9 on the frontal area) brackets Bowshock's 0.82; flights want ×2-3 on the buttons (DX §5.3, *scratch*) | **none** |
| **Fin edge / thickness drag** | thick − thin fin Cd at Mach 0.3: 0.375 against 0.047 (simple), 0.509 against 0.170 (dual-parachute) (RC item 1) | RASAero II's thickness drag ≈ the frontal area of the fin edges; Bowshock's is a fraction of it subsonically | none for small round-edged hobby fins; Bowshock's 0.1 mm fins cost more than RASAero II's (0.479 against 0.361) | **none** |
| **Whole-rocket Cd** | RASAero II 11-97 % above OpenRocket on five of six rockets; Bowshock −16 to −40 % against RASAero II at Mach 0.3 on the six comparison rockets; bare bodies agree (−2.5 to +0.5 %) (RC item 1) | the two rows above | as above | **none** (on measured apogees below Mach 1.2 Bowshock and RASAero II tie, §4) |
| **Transition** | RASAero II's smooth setting is laminar-to-turbulent; Bowshock is fully turbulent. 3.4 points of apogee on Kline-Rogers (−4.8 → −1.4 %), 1.6 on Proteus 6 (CL 14) | not modelled | bare bodies at RASAero II's setting agree within ±2.3 % from Mach 1.2 to 4 (RC) | **none**; needs a measured transition Reynolds number |
| **Altitude thrust** | both add `(p_sea − p) A_exit` | Bowshock follows RASAero II's manual (CL 13) | Proteus 6's measured peak speed (above) | agree; **size of the reference pressure open** (§7) |
| **Fin cut-back by the boundary layer** | RASAero II's effective fin is smaller than the drawn one (≈ 20 % in span on the subscale rocket, reconstructed from its output) | Bowshock draws the full fin | no published source defines it | **none** |
| **Power-on base drag** | subsonic credit 0.0372 / 0.0331 / 0.0385 (Bowshock) against 0.0071 / 0.0157 / 0.0020 (RASAero II) (RC item 4); "no credit" changes the apogee by +1.7 % (Kline-Rogers), +0.8 % (Kinsel), −5.3 % (Proteus 6), −5.7 % (Qu8k) (FC §4) | Moore-Hymer jet model, bounded below its data | cold jets start at thrust coefficient 5.5 | **none** |
| **Wedge fin wave drag** | Kinsel A-601 −16.6 % → +3.5 % with exact oblique-shock pressures (CL 12); the hexagonal-fin fixtures' wedge length was over the root chord and is now over the mean chord with the harmonic mean of the bevels (CL 15) | Ackeret over-charged a 45° bevel | registry fins ≤ 10°: CD rms z 6.290 → 6.260 held out; Kinsel now +7.4 % against its GPS and +2.2 % against its highest other instrument, 44 924 ft (DX §2). The model's `tau = t/MAC` still under-charges the file's fin wave drag by 7-33 % (CL 15, not changed) | exact theory; **RASAero II is nearer on Kinsel** (−3.9 % against +7.4 %) |
| **Roughness fade with Mach** (`1/(1 + 0.18 M²)`) | roughness effect gone by Mach 4; RASAero II keeps about +40 % (RC item 1) | Bowshock's own factor | removing the fade turns Don't Debate This (a *training* flight, Mach 3.1) from +3.0 % to −15.7 % and Kline-Rogers to −16 % (DX §7, *scratch*) | **none** (a scratch lead) |
| **Body crossflow lift, small rockets** | about 1.6 /rad at 4° against RASAero II's 0.2-0.5 | Jorgensen's Reynolds-dependent crossflow drag (subcritical on 25 mm rockets) against RASAero II's supercritical coefficient | none | **none** |
| **Atmosphere aloft** | fading the offset out by 11 km lowers the four supersonic apogees 1.2-2.4 % (DX §4, *scratch*) | Bowshock holds the site offset to 85 km; RASAero II's is undocumented | none | **none** |
| **Proteus 6 / Qu8k** | Bowshock +25.5 % / +30.0 %; RASAero II +2.0 % / −4.3 % (OpenRocket tumbled / +4.6 %) | open (§7) | whole-Cd factor to the measured apogee 1.31 / 1.32 (to RASAero II's 1.28 / 1.37); no single term closes either gap within 1.7 (FC §4) | **RASAero II** |

## 7. Known open issues

| issue | evidence | what is being done / what would settle it |
|---|---|---|
| **Flight bias, concentrated where the flown mass is unknown** | holdout +7.4 %, training +4.4 % (V); the seven `.ork` flights +12.7 %, the weighed Harvey Mudd rockets +7.2 %, recorded-launch-weight flights +4.9 % / −0.5 %. Boost +10.9 %, coast −1.9 % in the weak split; +8.8 / −1.4 on the six unadjusted rows (CL 19, BC). Causes found: flown mass (Hyperion, UND, E190 unrecorded; Prometheus sourced), trajectories (Itzamna 38°), the **J570W file, now fixed** (CL 19). What is left on the three straight 2022 flights of the weighed airframe is +2.3, +3.0, +5.9 % (BC) | read the recorded-launch-weight headline beside the all-flight one (§3), with the weighed-rocket caveat; needs the weighed launch masses of Hyperion and UND, one weighing of the E190, a calibrated static test of delivered impulse. **Not an accepted score: Bowshock is the furthest of three programs on the `.ork` flights (§4)** |
| **Why Bowshock flies above RASAero II and OpenRocket at the same inputs (the `.ork` flights)** | +3.4 to +8.0 % above RASAero II, about +6 % above OpenRocket, made in the coast (§4). A raised base like OpenRocket's is contradicted (BD §1). Candidates, none isolated by a run: **(a) unmodelled excrescences**: joint steps, proud screw heads and waviness are 2-4 % of Cd of a 6 in rocket (Hoerner ch. V; Young & Paterson; Czarnecki & Monta; BD §5), rail buttons (which the model has, at about 0.7 on the frontal area against the published 0.45-0.47) most of the rest; **(b) Itzamna's real finish**: the file says 150-500 µm, the headline flies 20 µm (coast ratio 1.28, 0.75-0.93 at the file's finishes; BD §4.2); **(c) the fin leading-edge compressibility slope**: the model's fin term rises 0.078 → 0.116 from Mach 0.525 to 0.875 on Prometheus where the measured Cd is flat (`(1 − M²)^−0.417 − 1`, Niskanen eq. 3.89; half of the model's rise there; [inference: identified from the code, not isolated]); **(d) Hyperion's friction-like +10 %** (flat in Mach; +5 % after CL 20; fits a 35-40 µm finish [inference]; its mass and air brakes unknown) | a coast log of a rocket with thick rounded fins and a known mass (c), the flown mass of Hyperion and the UND rockets, a measured finish for Itzamna; a base pressure on a body of fineness 20 or more below Mach 0.9 (BD §8) |
| **Bay-temperature understatement** | the barometric conversion of Hyperion, Prometheus and Itzamna uses a sun-heated bay temperature and is 4-5 % too large: their scored errors are understated by about 4 points for every program (against GPS Hyperion +22.3 % where +17.2 % was scored; BC §4.4) | the correction was not made (it raises errors); the reanalysis temperatures the HMC 2022 fixtures use would apply |
| **The base constant** | 0.040 is the mean of the two finned free-flight bodies (0.037, 0.043); the readings span 0.037-0.050; the free-flight totals of partly laminar models lean toward 0.029 (with it: training flights 7.07 % / +5.25 %); clean sets all have fineness 11; the constant was scanned on the *training* data and three values were looked at against two holdout coast logs before it was frozen (CL 20, BD §6) | a clean base-pressure set at another fineness, in free flight |
| **Reference pressure of the thrust at altitude** | `CURVE_PRESSURE` = 101 325 Pa is an **upper bound** (own assumption; CL 18): if curves were fired uncorrected at 81 kPa the term is up to 3.4 % of thrust and the apogee falls 0.7-6.9 % (median ~2.1 %), the bias 2-3 points; the test sites of Tripoli's certifications are not published | kept at sea level (NFPA 1125, NAR); a per-motor test pressure would settle it |
| **Centre of pressure forward on held-out data** | −0.49 cal overall, −0.83 transonic, `allen2005-tail-rocket` −0.86 cal over 152 points, 14 % of points inside one sigma (V) | open; Moore's boat-tail loss (CL) improved Arcas, not this |
| **Proteus 6 and Qu8k** (+25.5 %, +30.0 %) | power-off drag above Mach 2 [inference: Proteus 6's measured peak speed is matched, +0.4 %, V]; the exhaust credit is worth 5.3 / 5.7 points of the 23 / 36 against RASAero II; whole-Cd factor 1.31 / 1.32 (FC §4); rail buttons ×3.5 reproduce RASAero II's apogee, speed and time (*scratch*) | accelerometer integrals with no second source; needs an independent apogee and supersonic base/fin data above Mach 2.5 |
| **Proteus 6's thrust curve starts at 0.25 s** | the model ramps linearly from zero (2.0 % of the impulse, CL 17); holding the first point from t = 0 added 5.2 % of apogee in the scratch diagnosis (DX §4) | no listing exists to check it |
| **Peak speed** | 4 holdout flights 6.6 % / +5.8 %, 7 training 3.8 % / +2.3 % (V); Hyperion +18.3 %; the UND speeds are unscored barometer artefacts | more flights with an inertial speed |
| **Descent, drift, landing** | not validated; landing in wind differs from OpenRocket by −70 to +60 % with no measurement (§5) | needs measured landings |
| **Transonic fin drag rise** | Arcas fin increments 3-4× the model at Mach 0.95-1.1 (0.27-0.33 against 0.08; all training); three physical candidates rejected (CL 10) | not changed (it would fit two curves); needs a second small-aspect-ratio fin set through Mach 0.95-1.1 |
| **Separated flares** | Blue Scout flare data are 1.3-2.4× the slender-body lift (CL "Hollow flare skirts"); V now gives Blue Scout CNα −0.92 /rad, Xcp −1.46 cal overall, Xcp rms z 20.3; TM X-653's 20° flare separated rows are reference only and its CNα is +1.05 /rad high (V) | the published flare method agrees with the model; nothing published covers flare angle or centre-body length |
| **Basic Finner supersonic family** | three independent sources: CP 0.2-0.4 cal forward, CNα 5-10 % low above Mach 2.3, while the same planform on the GRM body is within 2 %; CD0 −0.05 to −0.11 at Mach 1-4.3 (CL "Supersonic centre of pressure", CL 10) | no published method found |
| **Fin wave-drag normalisation** | `tau = t/MAC` under-charges the file's fin by 7-33 % on the hexagonal fixtures (CL 15) | needs a scorecard comparison on both splits |
| **Sealed-look findings** | CNα high on the Tri-Service fins; supersonic CD0 20 % high on NACA wing-body models; hobby-rocket flight drag (CL "Sealed evaluation") | open items |
| **Holdout flights are partly diagnosed** | see §2 | new sealed flights |

## 8. How to check it yourself

```sh
# The scorecard: rewrites docs/validation.md and target/scorecard.json (and the tracked flights-local.json with BOWSHOCK_RASP_ENG set)
BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng" cargo run --release -p bowshock-sim --example scorecard
cargo run --release -p bowshock-sim --example scorecard -- --compare old.json   # deltas against an earlier target/scorecard.json
cargo run --release -p bowshock-sim --example scorecard -- --level3             # apogee interval coverage (§3)
cargo test -p bowshock-sim --test scorecard_regression                           # fails if a headline is worse than baseline.json
cargo test -p bowshock-sim --test validation_arcas_anf --test nose_validation

# Like-for-like flights (§4); SKIP_OPENROCKET=1 reuses the OpenRocket output in the workdir
SKIP_OPENROCKET=1 BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng" tools/flight-comparison/run.sh /tmp/bowshock-flights
BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng" tools/flight-comparison/openrocket-on-rasaero.sh   # OpenRocket on the 21 RASAero II fixtures

# Regenerate the tables of the documents (each script writes only tables; the prose that quotes their numbers is read by hand afterwards)
WRITE_DOCS=1 SKIP_OPENROCKET=1 BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng" tools/flight-comparison/run.sh /tmp/bowshock-flights   # docs/flight-comparison.md
WRITE_DOCS=1 tools/compare-openrocket/run.sh /tmp/bowshock-openrocket                                       # tables of docs/openrocket-comparison*.md
WRITE_DOCS=1 SKIP_RASAERO=1 tools/compare-rasaero/run.sh /tmp/bowshock-rasaero                                # tables of docs/rasaero-comparison*.md
python3 tools/flight-comparison/update_accuracy_tables.py            # the tables of §2-§4 of this page, from docs/validation.md and the ORR CSV (--check to test)

# Static aerodynamics against the other programs
tools/compare-openrocket/run.sh [workdir]
SKIP_RASAERO=1 tools/compare-rasaero/run.sh [workdir]
```

Your own data: add a folder under `crates/bowshock-sim/tests/data/validation/` (`geometry.toml`, `data.csv`, `source.md`; V "The registry" and "The split") and run the scorecard. `scorecard -- --sealed` is for the maintainers: it spends the sealed set and refuses a second run of the same set.
