# Why the boost is flown too fast: thrust rebuilt from the flight accelerometers, candidate by candidate

Made at HEAD `45b9b0d` in a worktree. `[INFERENCE]` marks a conclusion that is not a direct reading of a table or a source. `--sealed` was never run.
Reproduce sections 2-4: `tools/flight-comparison/coast-logs/boost_thrust.py` (its output is kept as `boost_thrust.md` beside it; inputs in its header). Section 6: `scorecard --level3`.

## 1. Answer

1. **Hyperion's +18.6 % is impulse per unit mass, and on the evidence it is mass.** Two independent accelerometers (TeleMega axial; Blue Raven inertial speed) give 0.86-0.88 of the certified impulse at the file's 22.03 kg, the same factor through the whole burn, with a burn of normal length. A certified motor 12-14 % short is outside every published repeat test (section 5.1); a rocket 2.2-3.2 kg (10-15 %) above a design file that carries a "4000 g (subject to change)" ballasted payload is inside the published as-built spread `[INFERENCE]`. No program can be scored on this flight until its launch mass is known. The earlier estimate of +21 % mass (`flight-bias-cause.md`) is too large: it used the Blue Raven's peak speed alone.
2. **Where the mass is known, the boost is 1-7 % fast, and it splits into two terms of similar size:**
   * **delivered impulse 2 % below the certified value**: −1.8 % ± 0.6 % on the weighed Adventurer (four flights, three motor types), −2.3 % ± 1.2 % on Prometheus (two loggers, sourced mass), with burns mostly 2-5 % longer than the curve's. This is shared by OpenRocket and RASAero II. It agrees with the published repeat tests: −2.7 % (22 Tripoli pairs), −3.1 % with a burn 3.5 % longer (four static firings of a Cesaroni I470, EUCASS 2025);
   * **Bowshock's ambient-pressure thrust term**: +0.8 to +1.4 % of impulse at Lucerne (867 m), +2.3 % at Spaceport America (1401 m), +0.7 % on Hyperion. It is published physics (Sutton and Biblarz eq. 2-14) with two own assumptions already on the open list (sea-level curves; an estimated exit area). OpenRocket flies the curve as it is `[INFERENCE: from its documented thrust model, not checked by a run]`, one reason Bowshock's peak speed is the highest of the three on these flights.
3. **Not causes** (each quantified in section 4): propellant temperature (wrong sign on every flight here: all were flown 6-15 K above 20 °C, where a motor burns shorter and delivers slightly more), the motor's mass and burn-off profile (≤ 0.5 %), rail friction (≤ 0.06 m/s; measured rail-exit speeds are 0.95-1.05 of the model's), thrust misalignment and weathercocking (they move the apogee, not the speed along the path), the instruments (two loggers on one rocket differ by 2.8-3.5 % in peak speed; GPS heights agree with the integrated ones to 1-2 %).
4. **Change made** (patch): the app's Monte Carlo draws thrust about **0.973 of the certified impulse** (`bowshock_sim::DELIVERED_IMPULSE_BIAS` = −0.027, the median of the 22 published repeat tests; one-sigma 3 % as before). The nominal flight is **not** changed. The number was taken from the published tests before any flight was run with it, and one value was run, once.
5. **Not made:** a factor on the nominal flight (it failed leave-one-airframe-out in `flight-bias-cause.md` §5.3 and its holdout look is spent); a propellant-temperature model (no hobby maker publishes a coefficient, the effect is under 1 % and the logged burn times contradict its sign); any change to the ambient-pressure term (the logs cannot separate it from the delivered impulse).

## 2. Thrust from the logged acceleration

`F(t) = m(t) a(t) + D(t)`: `a` the proper axial acceleration, `m` the scorecard's mass less the propellant in proportion to the impulse so far, `D` the model's drag scaled to the measured speed (4-10 % of the impulse; the residual in the second after burnout, which should be zero, is 0.3-1.1 % of the average thrust).

| flight | mass | logger | impulse, measured / certified N s | ratio | model's impulse / certified | 10-90 % of impulse, measured / curve s | rail exit, measured / model m/s |
|---|---|---|---|---|---|---|---|
| hmc-adventurer-2022-j530-a | weighed | Teensy | 1116 / 1115 | 1.000 | 1.013 | 1.42 / 1.35 (+5 %) | 41.5 / 39.6 |
| hmc-adventurer-2022-j825r | weighed | Teensy | 955 / 975 | 0.979 | 1.008 | 0.81 / 0.79 (+3 %) | 48.2 / 47.7 |
| hmc-adventurer-2022-j570w | weighed | Teensy | 951 / 973 | 0.978 | 1.013 | 1.45 / 1.25 (+15 %, the 1998 file's shape) | 43.1 / 45.4 |
| hmc-adventurer-2022-j530-b (arced) | weighed | Teensy | 1084 / 1115 | 0.972 | 1.013 | 1.32 / 1.35 (−2 %) | 39.5 / 39.6 |
| wert-prometheus-2022 | sourced | TeleMetrum | 7312 / 7579 | 0.965 | 1.023 | 3.68 / 3.61 (+2 %) | 28.1 / 27.4 |
| wert-prometheus-2022 | sourced | TeleMega | 7486 / 7579 | 0.988 | 1.023 | 3.68 / 3.61 (+2 %) | 28.5 / 27.4 |
| hyperion-ii | design file | TeleMega | 6578 / 7450 | 0.883 | 1.007 | 2.33 / 2.17 (+7 %) | 29.5 / 33.3 |
| hyperion-ii | design file | Blue Raven | 6430 / 7450 | 0.863 | 1.007 | 2.35 / 2.17 (+8 %) | 28.5 / 33.3 |

* **Adventurer: 0.982 ± 0.006** (mean and standard error of four; SD 0.012) against the certified impulse, 0.971 against what Bowshock flies. The number is impulse over mass: a 60 g error in the 2.04 kg weighed once for two seasons is 2 % `[INFERENCE]`.
* **Prometheus: 0.977 ± 0.012** (two loggers) against the certified impulse, 0.955 against what Bowshock flies.
* **Hyperion: 0.86-0.88.** The measured thrust is 0.78-0.87 of the curve at every time from 0.2 to 2.6 s (both loggers). At the certified impulse that is a launch mass of 24.7-25.3 kg; at 0.98 of it, 24.3-24.8 kg; the file says 22.03 kg.

## 3. Where the speed 0.5 s after burnout comes from

A one-dimensional replay of the model's own flight (it reproduces the model's speed to 0.1 m/s), with the thrust replaced step by step. Percent of the measured speed.

| flight | logger | model m/s | measured thrust m/s | ambient-pressure term | impulse per unit mass | shape and timing | total |
|---|---|---|---|---|---|---|---|
| hmc-adventurer-2022-j530-a | Teensy | 335.9 | 331.9 | +1.3 % | +0.1 % | −0.2 % | +1.2 % |
| hmc-adventurer-2022-j825r | Teensy | 322.1 | 313.1 | +0.8 % | +2.1 % | −0.1 % | +2.8 % |
| hmc-adventurer-2022-j570w | Teensy | 300.2 | 293.4 | +1.4 % | +2.1 % | −1.2 % | +2.3 % |
| hmc-adventurer-2022-j530-b | Teensy | 335.3 | 321.8 | +1.4 % | +2.7 % | +0.1 % | +4.2 % |
| wert-prometheus-2022 | TeleMetrum | 325.2 | 305.1 | +2.6 % | +3.9 % | +0.1 % | +6.6 % |
| wert-prometheus-2022 | TeleMega | 325.2 | 313.5 | +2.5 % | +1.3 % | −0.1 % | +3.7 % |
| hyperion-ii | TeleMega | 311.5 | 272.8 | +0.8 % | +13.8 % | −0.5 % | +14.2 % |
| hyperion-ii | Blue Raven | 311.5 | 269.0 | +0.9 % | +16.3 % | −1.4 % | +15.8 % |

The 18.6 % and 5.1 % of `ork-gap.md` are Hyperion against the Blue Raven's own speed and Prometheus against the TeleMetrum's filtered speed; the second logger of each flight reads 3.5 % and 2.8 % higher at the peak (282.7 against 273.3 m/s; 327.5 against 318.7 m/s).

**Holdout peak speed, +6.2 % on four flights**: Hyperion +18.8 % (mass), Prometheus +7.1 % (the two terms above), Itzamna −1.6 %, Proteus 6 +0.4 %. Without Hyperion the three are +2.0 %.

## 4. The candidates

| candidate | size on these flights | evidence | verdict |
|---|---|---|---|
| 1a. delivered impulse below certified | −1.8 ± 0.6 %, −2.3 ± 1.2 % of impulse; 0.1-3.9 % of burnout speed | section 2; published −2.7 % and −3.1 % (section 5.1) | **real, about 2-3 %**; shared by the three programs |
| 1b. propellant temperature | pads at 299-308 K, 6-15 K above the 20 °C of a certified curve: burn 1-4.5 % *shorter*, impulse 0.1-1.2 % *higher* by the published coefficients | measured burns are 2-5 % *longer* and the impulse lower | **wrong sign**; not a cause here |
| 2. motor mass and burn-off | the design sheet's M2505 is 6.205 kg against the catalogue's 6.258 kg (0.2 % of launch mass); propellant burned in proportion to impulse or to time moves the burnout speed by under 0.5 % `[INFERENCE: propellant is 15-20 % of launch mass]` | — | not a cause |
| 3. rail friction and rail exit | μ 0.3 on the side load of a rail leaning 2-6°: 1-21 N over 3-5 m, **0.01-0.06 m/s** `[own arithmetic]` | measured rail-exit speed 0.95-1.05 of the model's on the six weighed and sourced rows | not a cause |
| 4. thrust misalignment, weathercocking | gravity loss changes by `g t (cos θ1 − cos θ2)`: 0.07 m/s for Hyperion's 8.6° against the model's 7.6°; induced drag at 8° and 40 m/s is about 3 N against 2500 N of thrust `[own arithmetic]` | the speeds compared are along the path | not a cause of the speed; it is a cause of the *apogee* on Itzamna (38°) and the arced Adventurer flights (`flight-bias-cause.md` §4.3) |
| 5. instruments | two loggers per flight: peak speed 2.8-3.5 % apart, impulse 2.3 % apart; GPS heights in the coast are 0.98-1.02 of the integrated heights; on the Adventurer the speed after burnout integrated forward through the high-g sensor and backward from the apogee through the low-g sensor alone agree to 0.3-1.6 % | `boost_thrust.md` | **±2 %**: it bounds the answer, it does not make it. Hyperion's loggers read 1-2 % *low* against GPS, so at most 2 of its 14-16 points |
| 6. flown mass above stated | Hyperion 10-15 % | section 2 | the largest term, on the one flight whose mass is not recorded; shared by the three programs |
| (found) ambient-pressure thrust | +0.7 to +2.3 % of impulse | `ThrustCurve::pressure_thrust`; `accuracy.md` §7 "Reference pressure" | physics, with an estimated exit area; not in OpenRocket `[INFERENCE]` |

**On the exit area** `[INFERENCE]`: the estimate gives 0.73-0.80 of the case diameter for the 38 mm J motors here (27.6 and 30.4 mm) where the three stated nozzles the code cites are 0.55-0.64 of theirs. At 0.6 the term on the Adventurer would be 0.8 % instead of 1.3 %. Measuring the exit of a Pro38 and an RMS-38 nozzle with calipers would settle half a percent of impulse.

## 5. Published data

### 5.1 Delivered against certified impulse

* **Tripoli Motor Testing repeat tests, 2001-04**: 22 AeroTech H-M motors, median **−2.65 %**, mean −2.61 %, 17 of 22 lower, sample SD 4.4 points (2.5-3.1 % for one test). Compiled from the archived TMT letters in [hpr-lot-impulse.md](https://github.com/nrdptel/fusionspace-eridanus/blob/main/docs/research/hpr-lot-impulse.md) §2; **I read the compilation, not the letters**. Its own caveats: the pairs are 20 years old, nine changed propellant mass by more than 2 %, the test sites are unknown.
* **Lecomte, Gelain, Di Matteo, Hendrick, EUCASS 2025** (DOI 10.13009/EUCASS2025-024), table 3, read: Cesaroni Pro38 540I470, four firings, 523.59 N s against 540.10 (**−3.06 %**), burn time 1.18 s against 1.14 (**+3.5 %**); Pro75 2412K, three firings, −10.15 %, which the authors put down to motors near their expiry date. No stand calibration is given.
* The same compilation's bound for today's production: **0 to −4 %**.
* NFPA 1125: the printed impulse is the mean of the certification firings, whose SD must be within 6.7 % of it; "at or corrected to sea level and 20 °C".

### 5.2 Temperature

AP/HTPB/Al propellants: chamber-pressure sensitivity 0.15-0.32 %/K (five propellants), so a burn 1.5-3.1 % shorter and thrust as much higher per 10 K; impulse +0.1 to +0.8 % per 10 K; one hobby set (71 F-class motors at −18, room and 49 °C): burn −2.2 %, impulse +0.2 % per 10 K ([propellant-temperature.md](https://github.com/nrdptel/fusionspace-eridanus/blob/main/docs/research/propellant-temperature.md), [hobby-motor-temperature-firings.md](https://github.com/nrdptel/fusionspace-eridanus/blob/main/docs/research/hobby-motor-temperature-firings.md), which cite Florczak et al. 2014 and Corrêa et al. 2006; compilations read, not the papers). No hobby maker publishes a coefficient.

### 5.3 As-built mass

Finished rockets are a median 7.4 % heavier than their design files, interquartile −1.4 to +13.1 % (24 pairs; `flight-bias-cause.md` §4.2). Hyperion's design summary: payload "Ballast to reach target mass ... 4000 g (subject to change)" ([DSS.md](https://github.com/werocketry/Hyperion-II/blob/main/DSS.md)); the team's own OpenRocket run of the v3 file predicts 306.7 m/s at 22.02 kg where 273-283 m/s was logged.

## 6. The change, and the gates

`Dispersion::thrust_bias` (new; the thrust factor of a dispersed flight is `1 + thrust_bias + thrust_scale N(0,1)`), set to `DELIVERED_IMPULSE_BIAS` = −0.027 in the app's Monte Carlo (`bowshock_app_core::aero::dispersion`) and in a fourth row of `scorecard --level3`. The Monte Carlo's note in Analyze says so.

| gate | before | after |
|---|---|---|
| apogee, training (20 flights) | 6.5 % / +4.4 % | unchanged (the nominal flight is not touched) |
| apogee, holdout (22 flights) | 10.1 % / +7.7 % | unchanged |
| peak speed, training (7) / holdout (4) | 3.8 % / +2.3 %; 7.0 % / +6.2 % | unchanged |
| Level 3, all 36 flights: inside 68 % / 90 % | 0.81 / 0.94 | **0.83 / 0.97** |
| Level 3, training (20) | 0.90 / 1.00 | 0.90 / 1.00 |
| Level 3, holdout (16) | 0.69 / 0.88 | **0.75 / 0.94** |
| measured apogee below the predicted median (0.5 is centred): all / training / holdout | 0.72 / 0.75 / 0.69 | **0.53 / 0.55 / 0.50** |
| predicted median against measured, mean: training / holdout | +4.3 % / +7.0 % | +1.4 % / +3.5 % |

(mean |error| / bias; `scorecard --level3`, 400 flights per row; "before" is the row `+ aero model form`, the app's dispersion until now.) The predicted median moves by −3.0 % on average (−1.7 to −5.1 %).

**Holdout disclosure.** The Level 3 run prints training and holdout together; I ran it twice with the new row (the second time only to rename the row; same numbers) and saw the holdout coverage both times. The value −0.027 was fixed from section 5.1 before the first run and no other value was run. While choosing to study this at all I read the logs of the two holdout flights Hyperion-II and Prometheus (sections 2-3); neither was used to choose the number, but the Prometheus result (−2.3 %) is one of the reasons I believe it, so **treat the holdout rows above as seen, not as a clean test**.

**What the change does not do.** It does not make the nominal apogee right; it makes the interval say where flights have landed. The bands are still wider than they need be (0.83 inside a 68 % interval).

**Seen in passing:** with the bias, `wildhorn-euroc22`'s 5 % point drops from 17,964 ft to 3,110 ft: more than 5 % of its dispersed flights fail to fly a normal ascent. Not investigated.

## 7. What would settle the rest

| open | what would settle it |
|---|---|
| Hyperion's launch mass | the team's weighed mass (werocketry); until then the flight tests no program |
| delivered impulse of today's motors, −2 to −3 % | 2-3 current reloads of one common motor on a stand calibrated across its range, at a known pressure |
| the ambient-pressure term on 38 mm motors | the nozzle exit diameters (calipers) |
| whether the Adventurer's 0.982 is impulse or mass | a second weighing with the flight's avionics; the 2023-24 HMC rockets whose mass is stated "with avionics" |
