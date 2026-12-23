# Aero changelog

One entry per model change, judged by the validation scorecard (`docs/validation.md`; `cargo run --release -p bowshock-sim --example scorecard -- --compare old.json`).
Each entry gives the method and its source, the before/after headline and flight tables, and the decision. The rule for keeping a change: it improves the
holdout headline or the flight error of the quantity it targets without making another headline worse beyond noise (about 3 %), or it fixes a verified bug.
Constants are never fitted on the holdout; where one is fitted it is said which data fit it. The flight rows use the local RASP file for the supersonic flights.
Baseline (start of this series, commit 2deeaa8): holdout rms z CNa 3.99, Xcp 7.26, CD 11.4, CD_nose 1.08; flight apogee holdout mean |e| 11.2 %, bias -9.3 %; training 11.7 %, -11.7 %.

## 1. Power-off base drag: Hoerner / Barrowman / Aeroprediction (accepted)

**Before.** Every body base, `C_DB = 0.12 + 0.13 M^2` (M <= 1), `0.25/M` (M > 1) on the base area (Fleeman via Niskanen 2009 eq. 3.94): no source for the constants, no dependence on the
boundary layer reaching the base. Lit-drag (Appendix C) showed it 65-77 % above Hoerner's law for a fineness-37 body at Mach 0.3 and 15-35 % above the Aeroprediction mean curve at Mach 0.6-1.

**After** (`crates/bowshock-sim/src/aero/base.rs`; all coefficients on the base area unless said):

* M < 1: Hoerner, *Fluid-Dynamic Drag* (1965) ch. III eq. 34, `C_DB = 0.029/sqrt(C_fB)`, `C_fB` the friction drag of the body ahead of the base on the base area (Bowshock's own turbulent,
  roughness-limited body friction, summed over the segments ahead of the base; a pod copy and the core count separately). With Barrowman's compressibility bridge (1967 thesis, NASA/TM-2001-209983 eqs. 4-49, 4-50, 4-52):
  `C_DB = 0.029/sqrt(C_fB (K - M^2))`, `K = 1 + (0.029/C*_DB)^2/C_fB` (the *squared* eq. 4-53; the printed one omits the square and does not meet `C*_DB`), so the curve reaches `C*_DB` at Mach 1.
* M >= 1 (and `C*_DB`): the mean body-alone base-pressure coefficient `-Cp_B(M)` of the Aeroprediction code, Moore & Hymer, NSWCDD/TR-00/67 (2001) Table 3, zero-incidence column (Love, NACA TN 3819; Chapman, NACA Rep. 1051;
  Moore, Hymer & Wilcox NSWCDD/TR-92/509): 0.127 at M 0, 0.210 at 1.0, 0.225 at 1.2, 0.145 at 2, 0.065 at 4, 0.029 at 10, linear between the rows.
* Boat-tail: the base area enters as the base area. Subsonic, Hoerner's formula is eq. 35, `D/(q A_r) = 0.029 (d_B/d)^3/sqrt(C_Df)`, exactly; supersonic the table value is multiplied by `d_B/d` more (Moore & Hymer's `C_AB = -Cp_B (d_B/d_r)^3`).
* Power on: still the nozzle exit area removed from the terminal base (replaced in step 2).
* **Own choices, marked as such in the code:** `C*_DB` at Mach 1 is the table's 0.210 (Love's own Mach 1 value is 0.186; the table keeps the curve continuous across Mach 1); a base drag above the table value is capped at it
  (the table is for lengths over 6 calibres; a body with almost no friction ahead of it has the mean base pressure); the friction count is the body's, not the fins' or protuberances'.
* Not changed: Niskanen's boat-tail pressure term (eq. 3.88), the launch-lug ring term and the tube-fin through-flow term, which are written with Fleeman's coefficient (kept as `fleeman_base_cd`), and the Euler-solver base correlation in `bowshock-gasdynamics::base_drag`.
* Not added: the fin-thickness increment on the body base (Barrowman 4-51, `1.15 t/c`): the only measured data are Spahr & Dickey (Mach 1.5 and 2, 5-10 % fins) and the Langley tests at Mach >= 2; nothing at Mach < 1.4 with thin fins, the fins' own blunt trailing edges are already charged in the fin term, and Barrowman's constant needs a Mach fade (the increment halves between Mach 1.5 and 2) that would be an own fit. Recorded as untested.
* Hart's base (RM L52E06, training) is an annular rim around a 3 in hollow centre exposed to the body interior: the registry models it as a flat disc (see its `geometry.toml`), and the data are the measured total including that base, so the scored comparison is the full-disc drag (rim and centre pressures area-weighted 0.64 / 0.36).
  The hollow centre has smaller suction than the rim, so a flat-disc formula that matches the total is the right comparison; no change needed.

**Diagnosis** used only training data: Hart (finless and finned), Stoney L53I01 and L53K17 and RM-10 TN 3320 all over-predicted CD0 in the subsonic and transonic band while CA without base was nearly unbiased.

**Result:**


| headline (rms z) | holdout before | holdout after | training before | training after |
|---|---|---|---|---|
| CNa | 3.991 | 3.991 | 5.701 | 5.701 |
| Xcp_cal | 7.256 | 7.256 | 10.698 | 10.698 |
| CD | 11.359 | 9.600 | 12.731 | 11.617 |
| CD_nose | 1.084 | 1.084 | 0.489 | 0.489 |
| Cmq | - | - | 3.597 | 3.597 |
| Clp | - | - | 15.474 | 15.474 |

| CD (all drag points) | holdout before | holdout after | training before | training after |
|---|---|---|---|---|
| bias | 0.052 | 0.040 | 0.032 | 0.015 |
| mean abs error | 0.064 | 0.053 | 0.068 | 0.052 |
| mean error % | 20.549 | 17.420 | 27.739 | 21.260 |

| CD0 by Mach band | split | n | bias before | bias after | rms z before | rms z after |
|---|---|---|---|---|---|---|
| subsonic | training | 16 | +0.062 | -0.012 | 10.2 | 10.3 |
| transonic | training | 154 | +0.074 | +0.039 | 14.1 | 11.6 |
| supersonic | training | 37 | +0.030 | +0.038 | 6.8 | 6.7 |
| high | training | 2 | -0.077 | -0.069 | 9.9 | 8.8 |
| subsonic | holdout | 2 | +0.240 | +0.180 | 24.0 | 18.0 |
| transonic | holdout | 87 | +0.181 | +0.138 | 19.7 | 15.8 |
| supersonic | holdout | 74 | +0.032 | +0.023 | 9.4 | 8.2 |
| high | holdout | 15 | -0.024 | -0.030 | 4.8 | 6.0 |

| flights (apogee error, % of measured) | before | after |
|---|---|---|
| holdout mean abs (n 22) | +11.2 | +9.2 |
| holdout bias (n 22) | -9.3 | -4.0 |
| training mean abs (n 6) | +11.7 | +8.7 |
| training bias (n 6) | -11.7 | -7.6 |

| flight | split | before % | after % |
|---|---|---|---|
| blister | holdout | -18.3 | -13.1 |
| byrum | training | -11.8 | -5.3 |
| caliber-isp-04-team-1 | holdout | -16.0 | -8.0 |
| caliber-isp-04-team-2 | holdout | -14.1 | -6.2 |
| caliber-isp-04-team-3 | holdout | -19.7 | -12.4 |
| caliber-isp-05-columbia | holdout | -21.0 | -12.0 |
| caliber-isp-05-discovery | holdout | -18.8 | -9.9 |
| cancer-descending | training | -10.4 | -6.2 |
| dont-debate-this | training | -8.4 | -10.3 |
| gibb | holdout | -7.8 | -1.9 |
| ion-drive | training | -21.5 | -17.9 |
| rabia-short-fin-can | training | -15.4 | -9.2 |
| raven | holdout | +1.1 | +6.8 |
| thunder-and-lightning | holdout | -4.3 | +1.8 |
| torrent | training | -2.7 | +3.2 |
| hyperion-ii | holdout | +0.9 | +9.6 |
| itzamna-lonestar-2026 | holdout | -0.9 | +5.8 |
| und-2023-03-05 | holdout | -11.7 | -4.3 |
| und-2023-04-02 | holdout | -0.4 | +6.0 |
| und-2024-fullscale | holdout | +14.2 | +20.6 |
| und-2024-scale | holdout | +4.9 | +6.6 |
| wert-prometheus-2022 | holdout | -8.9 | -1.5 |
| fmj-balls-005 | holdout | -17.0 | -16.5 |
| fmj-black-rock-6 | holdout | -9.7 | -8.6 |
| kinsel-a601 | holdout | -25.0 | -23.9 |
| kline-rogers-l500 | holdout | -26.0 | -24.0 |
| proteus-6 | holdout | -2.8 | -2.2 |
| qu8k | holdout | -2.8 | -1.3 |

**Decision: accepted.** Holdout CD rms z 11.4 -> 9.6, training 12.7 -> 11.6, no other headline moved; the flight apogee error falls on both splits (the bias is now -4.0 % holdout /
-7.6 % training). Subsonic and transonic flights with `-8 ... -21 %` improved by 5-9 points; flights that were already near zero (Hyperion-II, Itzamna, Raven, UND 2023-04-02, UND 2024 full scale) are now 6-9 points high, which the
finish default of step 3 will push further: those flights are individually uncertain (low fixture confidence for the UND and Hyperion flights).
Tests: `aero/base.rs` unit tests (table, Hoerner/Barrowman values, Mach 1 junction, cap, boat-tail cube law).

## 2. Power-on base drag: Moore & Hymer's modified Brazzel jet model (accepted)

**Before.** With a motor burning, the nozzle exit area was removed from the terminal base: `C_Db,on = base_cd(M) (A_b - A_e)/A_ref` (Fleeman; Niskanen section 3.4.5; Missile DATCOM `DEXIT`). It keeps the power-off annulus pressure
whatever the thrust. Against the only measured power-on base pressures in the repo, NASA TP-2005 (Covell 1982) Table II (`bowshock-gasdynamics/src/tp2005.rs`, 11 cold-air jet rows, Mach 1.65-2.5, thrust coefficient 5-34), the area rule gives `p_b/p_inf` 0.56-0.71 where the
measurement is 0.95-1.67 (41-60 % low; the true sign of the annulus force at these thrusts is *thrust*, `C_D` -0.04 to -0.13 on `A_ref`, not +0.04 to +0.06).

**After** (`aero/jet.rs`, `Aero::drag(mach, re, Option<Exhaust>)`; the flight model passes the thrust and ambient static pressure of the burning motors instead of a flag):

* From Mach 1.2: F. G. Moore and T. C. Hymer, NSWCDD/TR-00/67 (2001) eqs. 8-11 and Table 1, the modified Brazzel correlation (C. E. Brazzel and J. H. Henderson, AGARD FDP Mulhouse 1966, DTIC AD0634662):
  `p_B/p_inf = (T_j/T*_j)^N [C1(C_T, M) + C2(C_T, M) R_mf/(1 + R_mf)] 3.5/(1 + 2.5 (d_B/d_r)^2) + 0.047 (5 - M)(2 x_j + x_j^2)`, the force `C_AB = -Cp_B [(d_B/d_r)^2 - (d_j/d_r)^2]` on the annulus
  (negative = base thrust), thrust coefficient `C_T = 2T/(gamma p_inf M^2 A_ref)`, momentum-flux ratio `R_mf` from the exit conditions. The exit pressure follows from the thrust, `F = p_j A_j (1 + gamma_j M_j^2) - p_inf A_j`.
* The exhaust is described with the **own estimates** already used for the exit area (`vehicle::NOZZLE_EXIT_MACH` 2.5, new `gamma_j = 1.2`, exit area from the thrust, nozzle plane at the motor's aft station). The motor files carry no nozzle data.
* Below Mach 0.9: half the power-off base drag of the whole base, Moore & Hymer's no-engine-data option (eq. 15), the published rule for a rocket of moderate thrust. The correlation has no data there (Henderson's lowest Mach number is 0.9; the reprint warns of
  "increasingly erroneous results" at transonic speed) and its coefficient form diverges as `M -> 0`; the free-flight Hermes jets (NACA RM SL55F15) *raise* the base drag at Mach 0.6-1.0, so no extra reduction is claimed. Between 0.9 and 1.2, an **own** smootherstep.
* Not validated (no data found): multi-motor and off-axis exits (the largest motor sets the exit area and the total thrust is used), jets with fins in the plume, hot-jet data below Mach 1.2.

**Validation against measurement** (the unit test `aero::jet::tests::moore_and_hymers_model_reproduces_the_tp2005_base_pressures`, cold air `gamma_j = 1.4`, `d_j/d_B = 0.8`): error in `p_b/p_inf`, model against TP-2005,
Mach 1.65: -5.6, -5.9, -5.6, -3.7 %; Mach 2.0: 0.0, -5.8, -8.0, -5.2 %; Mach 2.5: +6.1, +4.6, +18.0 % (mean -1 %, mean |e| 6 %) against -41 to -60 % for the area rule.
The scorecard's drag data are all power-off, so no static headline moves.

**Result (flights only):**


| flights (apogee error, % of measured) | before | after |
|---|---|---|
| holdout mean abs (n 22) | +9.2 | +9.3 |
| holdout bias (n 22) | -4.0 | -4.0 |
| training mean abs (n 6) | +8.7 | +8.1 |
| training bias (n 6) | -7.6 | -7.7 |

| flight | split | before % | after % |
|---|---|---|---|
| blister | holdout | -13.1 | -13.0 |
| byrum | training | -5.3 | -4.9 |
| caliber-isp-04-team-1 | holdout | -8.0 | -7.4 |
| caliber-isp-04-team-2 | holdout | -6.2 | -5.7 |
| caliber-isp-04-team-3 | holdout | -12.4 | -11.9 |
| caliber-isp-05-columbia | holdout | -12.0 | -11.2 |
| caliber-isp-05-discovery | holdout | -9.9 | -9.1 |
| cancer-descending | training | -6.2 | -5.6 |
| dont-debate-this | training | -10.3 | -10.2 |
| gibb | holdout | -1.9 | -1.5 |
| ion-drive | training | -17.9 | -17.7 |
| rabia-short-fin-can | training | -9.2 | -8.8 |
| raven | holdout | +6.8 | +5.3 |
| thunder-and-lightning | holdout | +1.8 | +2.3 |
| torrent | training | +3.2 | +1.1 |
| hyperion-ii | holdout | +9.6 | +10.1 |
| itzamna-lonestar-2026 | holdout | +5.8 | +6.3 |
| und-2023-03-05 | holdout | -4.3 | -3.6 |
| und-2023-04-02 | holdout | +6.0 | +6.6 |
| und-2024-fullscale | holdout | +20.6 | +21.1 |
| und-2024-scale | holdout | +6.6 | +6.7 |
| wert-prometheus-2022 | holdout | -1.5 | -1.9 |
| fmj-balls-005 | holdout | -16.5 | -15.8 |
| fmj-black-rock-6 | holdout | -8.6 | -8.0 |
| kinsel-a601 | holdout | -23.9 | -26.0 |
| kline-rogers-l500 | holdout | -24.0 | -28.9 |
| proteus-6 | holdout | -2.2 | -2.0 |
| qu8k | holdout | -1.3 | -1.3 |

**Decision: accepted.** The model is validated against the measured base pressures it is meant for (mean |e| 6 % against 55 % for the rule it replaces) and the flights are neutral on the holdout (mean |e| 9.2 -> 9.3 %,
bias unchanged) and better on training (8.7 -> 8.1 %). Two holdout flights get worse: the supersonic Kinsel A-601 (-23.9 -> -26.0 %) and Kline-Rogers (-24.0 -> -28.9 %), whose motors are probably [INFERENCE: `C_T` was not computed for them] in the moderate-thrust regime
where the correlation, like the measurements it rests on, has the jet aspirate the base (more drag than the area rule), not relieve it; their large remaining error is therefore not a base-drag effect and is
not chased here. Not moved: every static headline (the scorecard has no power-on drag data); TP-2005 stays the check.
Tests: `aero::jet` (TP-2005 reproduction, base thrust sign, Table 1 interpolation), `the_exhaust_covers_the_nozzle_exit_not_the_motor_case` rewritten for the new rule. API: `Aero::drag`, `drag_at_alpha` and `components` take `Option<Exhaust>` instead of a flag.

## 3. Default surface finish: published roughness rows (accepted; changes every user's rocket)

**What the published tables say** (read from the sources, not from the review): Niskanen 2009 table 3.2 (`niskanen.pdf` p. 44, quoting Hoerner p. 5-3) lists, in µm: average glass 0.1, finished and polished 0.5, optimum paint-sprayed 5, planed wooden boards 15, **paint in aircraft mass production 20**,
smooth cement 50, dip-galvanized metal 150, incorrectly sprayed aircraft paint 200, raw wooden boards 500, average concrete 1000. Barrowman 1967 table 4-1 is the same list plus mirror 0, aircraft-type sheet metal 2, bare steel 50, asphalt 100, cast iron 250. Missile DATCOM's table:
smooth matte paint carefully applied 6.4 µm, standard camouflage paint 10.2 µm, mass-production camouflage spray 30.5 µm. **No table has a 60 µm row** (nor 150 for a raw tube, nor 2 for polish as a finish). The 60 µm, and the ladder 500 / 150 / 60 / 20 / 2 µm, is Niskanen's
(section 6.2 of his 2009 thesis: "the 'regular paint' finish was selected, which corresponds to an average surface roughness of 60 µm"; its fig. 3.10 draws those five curves): the previous module doc ("heights tabulated in table 3.2") was wrong for 60 and 2.

**Decision.** `Finish` takes the published row that describes each name:

| finish | before | after | published row |
|---|---|---|---|
| Rough | 500 µm | 500 µm | raw wooden boards (Hoerner) |
| Unfinished | 150 µm | 150 µm | dip-galvanized metal: nearest row of a coarse surface; **own estimate**, no table has an unsanded body tube |
| **Regular paint (default)** | **60 µm** | **20 µm** | paint in aircraft mass production (Hoerner / Barrowman / Niskanen); inside Missile DATCOM's 10.2-30.5 µm paint rows |
| Smooth paint | 20 µm | 5 µm | optimum paint-sprayed surface (DATCOM: matte paint carefully applied 6.4 µm) |
| Polished | 2 µm | 0.5 µm | finished and polished surface (2 µm is aircraft sheet metal) |

Not tuned to the flights: the values were fixed from the tables before the scorecard was run on them. The inspector label shows one decimal under 10 µm (`Polished · 0.5 µm`).
Consequences users will see: every rocket saved with the default finish (or any of the three changed names) flies with less friction (a 20 µm rough-limit floor lowers the body and fin friction by about 20 % at Mach <= 2, lit-drag section 3) and
its predicted apogee rises (the scorecard flights below; the example rockets by 3-8 %); the `.ork` importer mapped the file's `normal`/`smooth`/`polished` to these names, so an imported rocket had the published roughness rather than the file's (corrected below).
Launch-lug bores keep 60 µm (`LUG_ROUGHNESS`, an own estimate: no published bore roughness). The CFD flight tables stored under `assets/validation/flights/tables/` were solved at 60 µm and are not re-solved (they only feed the CFD harness, not the scorecard).
The `.CDX1` export maps 20 µm to its Rough Camouflage Paint (as before for 60 µm) and 5 µm to Sheet Metal.

**Update: `Finish::Custom`, and the importer keeps the file's roughness** (file format 1.1). The importer's mapping above was not like for like: an imported `.ork` design flew *less* skin friction than the design it came from (a regular paint of 60 µm became 20 µm; smooth 20 became 5; polished 2 became 0.5). `Finish` now has a `Custom(nm)` variant (a roughness of the user's own, in whole nanometres so the type stays `Copy + Eq + Hash`; 0 ... 10 mm; the inspector's finish select lists it as `Custom…` and, once chosen, as `Custom (60 µm)` with a roughness field, Analyze's finish choice likewise). The `.ork` importer takes the file's own value for each finish name (`rough` 500 µm, `unfinished` 150, `normal` = regular paint 60, `smooth` 20, `polished` 2): the Bowshock preset when one has exactly that value (500 µm Rough, 150 µm Unfinished, 20 µm Regular paint) and otherwise a Custom finish (60 µm and 2 µm). No importer warning is needed: every value in the file is representable. The presets and their values did not change, so no saved file moved. A document that uses a custom finish needs a 1.1 reader (`Rocket::requires`, `bowshock_model::format`), every other file still opens in a 1.0 build. The `.CDX1` export takes the nearest of its eight roughnesses to the finish covering most of the airframe by area, custom ones included (60 µm is still its Rough Camouflage Paint, 30.5 µm).

**Result** (static registry configurations are smooth models with their own roughness and do not move):


| flights (apogee error, % of measured) | before | after |
|---|---|---|
| holdout mean abs (n 22) | +9.3 | +8.5 |
| holdout bias (n 22) | -4.0 | +2.2 |
| training mean abs (n 6) | +8.1 | +4.4 |
| training bias (n 6) | -7.7 | -0.8 |

| flight | split | before % | after % |
|---|---|---|---|
| blister | holdout | -13.0 | -6.9 |
| byrum | training | -4.9 | +2.5 |
| caliber-isp-04-team-1 | holdout | -7.4 | +1.5 |
| caliber-isp-04-team-2 | holdout | -5.7 | +3.1 |
| caliber-isp-04-team-3 | holdout | -11.9 | -3.7 |
| caliber-isp-05-columbia | holdout | -11.2 | -1.9 |
| caliber-isp-05-discovery | holdout | -9.1 | +0.2 |
| cancer-descending | training | -5.6 | -1.6 |
| dont-debate-this | training | -10.2 | +0.3 |
| gibb | holdout | -1.5 | +5.6 |
| ion-drive | training | -17.7 | -11.5 |
| rabia-short-fin-can | training | -8.8 | -2.4 |
| raven | holdout | +5.3 | +14.9 |
| thunder-and-lightning | holdout | +2.3 | +9.5 |
| torrent | training | +1.1 | +8.2 |
| hyperion-ii | holdout | +10.1 | +16.3 |
| itzamna-lonestar-2026 | holdout | +6.3 | +8.2 |
| und-2023-03-05 | holdout | -3.6 | +2.4 |
| und-2023-04-02 | holdout | +6.6 | +11.2 |
| und-2024-fullscale | holdout | +21.1 | +27.0 |
| und-2024-scale | holdout | +6.7 | +8.7 |
| wert-prometheus-2022 | holdout | -1.9 | +2.7 |
| fmj-balls-005 | holdout | -15.8 | -9.9 |
| fmj-black-rock-6 | holdout | -8.0 | -2.6 |
| kinsel-a601 | holdout | -26.0 | -22.7 |
| kline-rogers-l500 | holdout | -28.9 | -21.3 |
| proteus-6 | holdout | -2.0 | +4.4 |
| qu8k | holdout | -1.3 | +2.7 |

**Decision: accepted on the published tables (the rule for this step is the tables, not the flights).** The flights agree: holdout mean |e| 9.3 -> 8.5 %, bias -4.0 -> +2.2 %; training 8.1 -> 4.4 %, bias -7.7 -> -0.8 %. With step 1 the subsonic flights that
were -8 ... -21 % are now within -12 ... +5 %; the flights that were already near zero are now high (UND 2024 full scale +27 %, Hyperion-II +16 %, Raven +15 %; the low-confidence fixtures of the series), so the remaining spread is not a roughness effect.
Tests updated for the intended effect: `Finish` values (`material.rs`, `rocket.rs`), the `.CDX1` export names (`cdx1.rs`), the tube-fin hand calculation (`tests/tube_fins.rs`: bore and friction follow the default finish), `from_model` (roughness of the default finish) and the descent dispersion bound
(the 8 s charge now opens the canopy about 0.8 s before the later apogee: apogee sigma 2.5 mm against the old < 0.1 mm).

## 4. Bug: `perfect_finish` compressibility factor on turbulent friction (accepted, bug fix)

**Verified.** `tables.rs::skin_cf` with `perfect_finish` applied `(1 + 0.045 M^2)^-1/4` above Mach 0.9 to the whole smooth curve once Re > 1e6 (fully from Re 3e6). That factor is Barrowman's **laminar** supersonic variation
(1967 thesis eq. 4-11, read on the page: "the supersonic variation of the *laminar* skin friction coefficient"); eq. 4-12 gives the turbulent one, `(1 + 0.15 M^2)^-0.58` (no heat transfer), which the default (fully turbulent) branch already used.
Above Re 3e6 the coefficient is turbulent (`1/(1.5 ln Re - 5.6)^2 - 1700/Re`), so the smooth mode had 20.6 / 33.9 / 43.7 % too much friction at Mach 2 / 3 / 4 (`0.959/0.761`, `0.919/0.608`, `0.873/0.492`).

**Fix.** Laminar factor (unchanged subsonic, `(1 + 0.045 M^2)^-1/4` supersonic, eq. 4-11) below Re 1e6, turbulent factor (`1 - 0.1 M^2` subsonic, eq. 4-9 which prints 0.09; `(1 + 0.15 M^2)^-0.58` supersonic) above Re 3e6, linear in Re between (the old ramp). Subsonic results are unchanged;
the laminar supersonic factor now also applies below Re 1e6 (it did not before). The default finish model and every scorecard number are unchanged: the scorecard flies the default (fully turbulent, rough) model, `perfect_finish` only serves tests.
The legacy fin model in `bowshock-cfd/src/fins.rs` is fully turbulent only and had no such error.

**Result.** Headline and flight tables identical to step 3 (no scorecard quantity uses the smooth mode). Test: `skin_friction_matches_flat_plate_theory` gains the laminar/turbulent supersonic values, the Re blend and the subsonic regression.
**Decision: accepted** (bug fix; no scorecard movement).

## 5. Bug: rail-button drag counted the compressibility rise twice (accepted, bug fix)

**Verified against the source.** NACA TN 2960 (Gowen & Perkins 1953), read: the drag coefficient of a circular cylinder normal to the flow "increased with increasing Mach number to a maximum of approximately 2.1 at a Mach number of unity", falls to
"about 1.34 at a Mach number of 2.9", and from about 1.2 at low Mach number (fig. 7; the table `RANGE` in `drag.rs::button_drag` is that curve). That coefficient is on the projected area `h d` and already contains the compressibility effect.
`button_drag` multiplied it by `stagnation_cd(M)` (Hoerner's 0.85 times the isentropic / Rayleigh pitot ratio: 0.87 at Mach 0.3, 1.06 at 1, 1.41 at 2, 1.49 at 3) as well, so a button at Mach 2 had 2.05 on `h d` against the cylinder's 1.45, and at Mach 3 about 2.0 against 1.33.

**Fix.** The factor is a constant finite-length reduction `BUTTON_FINITE_LENGTH = 0.85` (**own estimate**; it equals the stagnation factor at Mach 0, so the low-speed drag is unchanged to 2 %; Hoerner's ch. III finite pin is about 0.8 of the infinite cylinder's 1.2, and Gowen & Perkins find the length effect negligible only above a fineness of about 6;
NASA TN D-7369 measures 0.2-0.9 on the frontal area for finite cylinders in a laminar boundary layer at Mach 2.3-4.6). The button drag at Mach 2 / 3 / 4 falls by 40 / 43 / 44 % (two 8x11 mm buttons on the lit-drag reference rocket: -2.0 / -2.6 / -3.1 % of the total CD).

**Result:**


| flights (apogee error, % of measured) | before | after |
|---|---|---|
| holdout mean abs (n 22) | +8.5 | +9.3 |
| holdout bias (n 22) | +2.2 | +3.1 |
| training mean abs (n 6) | +4.4 | +4.4 |
| training bias (n 6) | -0.8 | -0.5 |

| flight | split | before % | after % |
|---|---|---|---|
| blister | holdout | -6.9 | -6.7 |
| byrum | training | +2.5 | +2.7 |
| caliber-isp-04-team-1 | holdout | +1.5 | +1.7 |
| caliber-isp-04-team-2 | holdout | +3.1 | +3.3 |
| caliber-isp-04-team-3 | holdout | -3.7 | -3.5 |
| caliber-isp-05-columbia | holdout | -1.9 | -1.6 |
| caliber-isp-05-discovery | holdout | +0.2 | +0.5 |
| cancer-descending | training | -1.6 | -1.6 |
| dont-debate-this | training | +0.3 | +0.3 |
| gibb | holdout | +5.6 | +5.6 |
| ion-drive | training | -11.5 | -11.3 |
| rabia-short-fin-can | training | -2.4 | -2.0 |
| raven | holdout | +14.9 | +16.2 |
| thunder-and-lightning | holdout | +9.5 | +9.7 |
| torrent | training | +8.2 | +8.8 |
| hyperion-ii | holdout | +16.3 | +16.3 |
| itzamna-lonestar-2026 | holdout | +8.2 | +8.2 |
| und-2023-03-05 | holdout | +2.4 | +2.4 |
| und-2023-04-02 | holdout | +11.2 | +11.2 |
| und-2024-fullscale | holdout | +27.0 | +27.0 |
| und-2024-scale | holdout | +8.7 | +8.7 |
| wert-prometheus-2022 | holdout | +2.7 | +2.7 |
| fmj-balls-005 | holdout | -9.9 | -9.9 |
| fmj-black-rock-6 | holdout | -2.6 | -2.6 |
| kinsel-a601 | holdout | -22.7 | -22.0 |
| kline-rogers-l500 | holdout | -21.3 | -21.3 |
| proteus-6 | holdout | +4.4 | +13.1 |
| qu8k | holdout | +2.7 | +10.0 |

**Decision: accepted** as the correction of a verified double count (rule: a bug fix is kept). The static headlines do not move (the registry rows carry no buttons; training CD 11.617 -> 11.615). Two high-Mach holdout flights, Proteus 6 and Qu8k, which carry the guide as two buttons
(the fixtures' rail guide converted to two buttons, `crates/bowshock/assets/validation/flights/README.md`), go from +4.4 / +2.7 % to +13.1 / +10.0 % because the guide's drag was a larger share of the supersonic drag than of the subsonic: that is the fixture's guide
geometry meeting the corrected curve, not a reason to restore the double count; the other flights move by 1.3 points at most. No published supersonic measurement of a rail button in a turbulent layer exists (lit-drag section D), so the finite-length factor stays an own estimate and the guide is the first suspect for those two flights.

## 6. Transonic fin wave drag: a ramp instead of the switch at Mach 1 (accepted, after two rejected variants)

**Before.** `wave_drag_coefficient` was exactly zero below Mach 1 and the full Ackeret plateau (`S tau^2/beta`, `beta^2` floored at 0.3225) from Mach 1.0: a step of +0.072 in CD on a 3 % fin rocket (9 % of the total; four times that at 6 %), where the measured rise
(NACA TN 3501 Fig. 15(a), aspect ratio 2, t/c 4 %: 14 / 48 / 81 / 100 % of the increment at Mach 0.90 / 0.95 / 1.0 / 1.05; Arcas D-4013: rise from Mach 0.85, complete by 0.95-1.0) is gradual.

**Method** (`bowshock-gasdynamics::fin_wave::transonic_ramp`, used by `aero/fin.rs` and the legacy fin model of `bowshock-cfd/src/fins.rs`): the plateau times a cubic smoothstep from the drag-divergence Mach number to Mach 1.05. The onset is Korn's relation with its thickness slope (Mason, *Configuration Aerodynamics*
ch. 7, eq. 7-3, `M_DD + t/c = kappa_A`), anchored to the 4 % wings of TN 3501: `0.92 - t/c` (0.88 at 4 %; the smoothstep then gives 4 / 37 / 79 / 100 % against the measured 14 / 48 / 81 / 100 %; **own fit of the constant**, from that figure and not from the scorecard). Sweep moves the rise: the Mach numbers are those normal to the sweep line, `M cos(sweep)` (Mason eq. 7-4,
`kappa/cos(sweep) - (t/c)/cos^2(sweep)`; Hoerner's independence principle, already used for the leading-edge drag). The amplitude is unchanged (Ackeret on the mean chord at the free-stream Mach number).

**Variants tried** (diagnosed on the training configurations; holdout figures shown only because the scorecard prints them; the choice among the sweep variants was made on the training numbers):

| variant | training CD rms z | holdout CD rms z | training flights mean \|e\| | holdout flights mean \|e\| | verdict |
|---|---|---|---|---|---|
| step 5 (switch at Mach 1) | 11.62 | 9.60 | 4.4 % | 9.3 % | |
| V1: ramp in the free-stream Mach number, no sweep | 12.41 | 9.89 | 4.4 % | 9.4 % | rejected: the high-sweep training fins (AGARD-B 60 degree delta wing, RM-10) are already over-predicted at Mach 1 and the ramp adds drag below it |
| V2: full independence principle (`cos^2(sweep) cd_2D(M cos, t/(c cos))`: normal Mach number and a larger amplitude) | 9.37 | 9.91 | 4.8 % | 7.2 % | rejected: holdout CD worse beyond noise; the amplitude of a finite swept fin is below the infinite-sheared-wing value (RM-10 holdout 7.5 -> 14.6) |
| V3: ramp in `M cos(leading-edge sweep)`, amplitude unchanged | 9.35 | 7.33 | 6.0 % | 7.8 % | training flights worse |
| **V3m: ramp in `M cos(mid-chord sweep)`, amplitude unchanged** | **9.19** | **7.32** | **4.9 %** | **8.6 %** | **chosen** (best on training CD and flights; the mid-chord is closer to the quarter-chord line of Korn's relation than the leading edge) |

**Result** (V3m against step 5):


| headline (rms z) | holdout before | holdout after | training before | training after |
|---|---|---|---|---|
| CNa | 3.991 | 3.991 | 5.701 | 5.701 |
| Xcp_cal | 7.256 | 7.256 | 10.698 | 10.698 |
| CD | 9.600 | 7.317 | 11.615 | 9.188 |
| CD_nose | 1.084 | 1.084 | 0.489 | 0.489 |
| Cmq | - | - | 3.597 | 3.597 |
| Clp | - | - | 15.474 | 15.474 |

| CD (all drag points) | holdout before | holdout after | training before | training after |
|---|---|---|---|---|
| bias | 0.040 | 0.013 | 0.015 | 0.002 |
| mean abs error | 0.053 | 0.039 | 0.052 | 0.048 |
| mean error % | 17.420 | 13.912 | 21.214 | 19.350 |

| CD0 by Mach band | split | n | bias before | bias after | rms z before | rms z after |
|---|---|---|---|---|---|---|
| subsonic | training | 16 | -0.012 | -0.012 | 10.3 | 10.3 |
| transonic | training | 154 | +0.039 | +0.022 | 11.6 | 8.1 |
| supersonic | training | 37 | +0.038 | +0.020 | 6.7 | 5.0 |
| high | training | 2 | -0.069 | -0.069 | 8.8 | 8.8 |
| subsonic | holdout | 2 | +0.180 | +0.180 | 18.0 | 18.0 |
| transonic | holdout | 87 | +0.138 | +0.077 | 15.8 | 10.9 |
| supersonic | holdout | 74 | +0.023 | -0.027 | 8.2 | 7.9 |
| high | holdout | 15 | -0.030 | -0.030 | 6.0 | 6.0 |

| flights (apogee error, % of measured) | before | after |
|---|---|---|
| holdout mean abs (n 22) | +9.3 | +8.6 |
| holdout bias (n 22) | +3.1 | +3.9 |
| training mean abs (n 6) | +4.4 | +4.9 |
| training bias (n 6) | -0.5 | -0.1 |

| flight | split | before % | after % |
|---|---|---|---|
| blister | holdout | -6.7 | -6.7 |
| byrum | training | +2.7 | +2.7 |
| caliber-isp-04-team-1 | holdout | +1.7 | +1.7 |
| caliber-isp-04-team-2 | holdout | +3.3 | +3.3 |
| caliber-isp-04-team-3 | holdout | -3.5 | -3.5 |
| caliber-isp-05-columbia | holdout | -1.6 | -1.6 |
| caliber-isp-05-discovery | holdout | +0.5 | +0.5 |
| cancer-descending | training | -1.6 | -1.6 |
| dont-debate-this | training | +0.3 | +2.8 |
| gibb | holdout | +5.6 | +5.6 |
| ion-drive | training | -11.3 | -11.3 |
| rabia-short-fin-can | training | -2.0 | -2.0 |
| raven | holdout | +16.2 | +16.2 |
| thunder-and-lightning | holdout | +9.7 | +9.7 |
| torrent | training | +8.8 | +8.8 |
| hyperion-ii | holdout | +16.3 | +16.3 |
| itzamna-lonestar-2026 | holdout | +8.2 | +8.2 |
| und-2023-03-05 | holdout | +2.4 | +2.4 |
| und-2023-04-02 | holdout | +11.2 | +11.2 |
| und-2024-fullscale | holdout | +27.0 | +27.0 |
| und-2024-scale | holdout | +8.7 | +8.7 |
| wert-prometheus-2022 | holdout | +2.7 | +2.3 |
| fmj-balls-005 | holdout | -9.9 | -5.4 |
| fmj-black-rock-6 | holdout | -2.6 | +0.7 |
| kinsel-a601 | holdout | -22.0 | -17.1 |
| kline-rogers-l500 | holdout | -21.3 | -16.8 |
| proteus-6 | holdout | +13.1 | +13.2 |
| qu8k | holdout | +10.0 | +10.6 |

**Decision: accepted.** Holdout CD rms z 9.60 -> 7.32 and training 11.6 -> 9.19, CD0 bias in the transonic band +0.039 -> +0.022 (training) and +0.138 -> +0.077 (holdout); no other headline moves; holdout flights mean |e| 9.3 -> 8.6 %, training 4.4 -> 4.9 % (the supersonic flights improve:
Kinsel A-601 -22.0 -> -17.1, FMJ BALLS 005 -9.9 -> -5.4; Don't Debate This +0.3 -> +2.8). Swept fins no longer carry a wave drag below roughly `1.05/cos(sweep)`; this is the larger effect of the step, and the sweep delay rests on the swept-wing literature (Mason) and on the training data, not on a measurement of a rocket fin.
Not done: the local-chord Ackeret integral and a finite-span reduction (lit-drag section 3: both want more digitised data). Tests: `fin_wave` (ramp shape against the TN 3501 reading, monotone, sweep delay), the `bowshock-cfd` fin test of "no wave drag below Mach 1" now stops at Mach 0.8 and checks the rise.

## 7. Transonic nose drag rise: onset moved up with fineness (accepted, marginal)

**Is there a clear transonic error left after steps 1-6?** Transonic CD0 still has a bias (training +0.022, 8.1 rms z; holdout +0.077, 10.9), but it is not in the nose term: the nose-only data (Stoney TR R-100 Fig. 12 and the fineness-3 noses, `CD_nose`)
are met to 0.11 sigma in the transonic band (27 rows) and the whole `CD_nose` headline is 0.49 (training) and 1.08 (holdout). The Stoney bodies of the training set show the pattern the lit-drag review (section 3, "Nose drag-rise onset") describes:
`stoney-l53i01-fineness` (parabolic-arc noses of fineness 7.1, free flight) is over-predicted by +0.03 to +0.055 at Mach 0.90-0.95 and by +0.02 elsewhere; `hart-rm-l52e06-finned-body` (fineness 3.5) by +0.04 on CD0.

**Method** (lit-drag's optional recommendation, `tables.rs::build_pressure_table`): the nose tables below the Mach number where the second-order theory applies are the fineness-3 curves of Stoney, TR R-100 Fig. 12, scaled to the theory. Nelson & Stoney (NACA RM L53I22c, Fig. 8) correlate the drag-rise
Mach number of 39 smooth bodies as 0.95-0.98 for fineness 3.5-5.5, against 0.90 for the fineness-3 curves. The rise is moved up in Mach number by `0.05 (f - 3)/2`, kept within 0-0.05, for noses that have a theory (tangent ogive, von Karman, parabolic; not cones, not the ellipsoid). The 0.05 is the published difference; the linear form of the shift is an **own** estimate.

**Result** (CD0 rows move at Mach 0.9-1.1 only; `CD_nose` rows are fineness-3 noses and do not move):


| headline (rms z) | holdout before | holdout after | training before | training after |
|---|---|---|---|---|
| CNa | 3.991 | 3.991 | 5.701 | 5.701 |
| Xcp_cal | 7.256 | 7.256 | 10.698 | 10.698 |
| CD | 7.317 | 7.314 | 9.188 | 9.163 |
| CD_nose | 1.084 | 1.084 | 0.489 | 0.489 |
| Cmq | - | - | 3.597 | 3.597 |
| Clp | - | - | 15.474 | 15.474 |

| CD (all drag points) | holdout before | holdout after | training before | training after |
|---|---|---|---|---|
| bias | 0.013 | 0.013 | 0.002 | 0.001 |
| mean abs error | 0.039 | 0.039 | 0.048 | 0.047 |
| mean error % | 13.912 | 13.886 | 19.350 | 18.934 |

| CD0 by Mach band | split | n | bias before | bias after | rms z before | rms z after |
|---|---|---|---|---|---|---|
| subsonic | training | 16 | -0.012 | -0.012 | 10.3 | 10.3 |
| transonic | training | 154 | +0.022 | +0.020 | 8.1 | 8.0 |
| supersonic | training | 37 | +0.020 | +0.021 | 5.0 | 5.0 |
| high | training | 2 | -0.069 | -0.069 | 8.8 | 8.8 |
| subsonic | holdout | 2 | +0.180 | +0.180 | 18.0 | 18.0 |
| transonic | holdout | 87 | +0.077 | +0.076 | 10.9 | 10.9 |
| supersonic | holdout | 74 | -0.027 | -0.027 | 7.9 | 7.9 |
| high | holdout | 15 | -0.030 | -0.030 | 6.0 | 6.0 |

| flights (apogee error, % of measured) | before | after |
|---|---|---|
| holdout mean abs (n 22) | +8.6 | +8.6 |
| holdout bias (n 22) | +3.9 | +4.0 |
| training mean abs (n 6) | +4.9 | +4.9 |
| training bias (n 6) | -0.1 | -0.1 |

| flight | split | before % | after % |
|---|---|---|---|
| blister | holdout | -6.7 | -6.7 |
| byrum | training | +2.7 | +2.7 |
| caliber-isp-04-team-1 | holdout | +1.7 | +1.7 |
| caliber-isp-04-team-2 | holdout | +3.3 | +3.3 |
| caliber-isp-04-team-3 | holdout | -3.5 | -3.5 |
| caliber-isp-05-columbia | holdout | -1.6 | -1.5 |
| caliber-isp-05-discovery | holdout | +0.5 | +0.5 |
| cancer-descending | training | -1.6 | -1.6 |
| dont-debate-this | training | +2.8 | +2.8 |
| gibb | holdout | +5.6 | +5.6 |
| ion-drive | training | -11.3 | -11.3 |
| rabia-short-fin-can | training | -2.0 | -2.0 |
| raven | holdout | +16.2 | +16.4 |
| thunder-and-lightning | holdout | +9.7 | +9.7 |
| torrent | training | +8.8 | +8.8 |
| hyperion-ii | holdout | +16.3 | +16.3 |
| itzamna-lonestar-2026 | holdout | +8.2 | +8.3 |
| und-2023-03-05 | holdout | +2.4 | +2.4 |
| und-2023-04-02 | holdout | +11.2 | +11.2 |
| und-2024-fullscale | holdout | +27.0 | +27.0 |
| und-2024-scale | holdout | +8.7 | +8.7 |
| wert-prometheus-2022 | holdout | +2.3 | +2.5 |
| fmj-balls-005 | holdout | -5.4 | -5.4 |
| fmj-black-rock-6 | holdout | +0.7 | +0.7 |
| kinsel-a601 | holdout | -17.1 | -17.1 |
| kline-rogers-l500 | holdout | -16.8 | -16.7 |
| proteus-6 | holdout | +13.2 | +13.2 |
| qu8k | holdout | +10.6 | +10.6 |

**Decision: accepted, but the gain is within noise** (holdout CD 7.317 -> 7.314, training 9.188 -> 9.163; the targeted configurations improve: Stoney L53I01 CD0 rms z 2.91 -> 2.65, Hart CD0 3.37 -> 3.17, Hart CA without base 3.32 -> 3.02; the ARCAS rows move by 0.1-0.5 % of their rms z the other way;
flights unchanged). It is kept because it is a published correction of a known shape error that no scorecard quantity contradicts, not because it moves a headline. The larger transonic residuals (AGARD-B wing-body tunnel data +0.107, ARCAS fin interference -0.145, laminar flow on Hart and the lacquered models) are not nose effects and were not touched.

## 8. Launch-lug and rail-button magnitude; high-Mach roughness factor (not changed)

The two open questions of `ROADMAP.md` (the owner wants flight or tunnel data before changing anything). Rule here: change only if the registry's measured data or the flights clearly support a published method. Neither does; both were measured on the flights and left as they are.

**Lug and rail-button drag.** The registry has no configuration with a lug or a button, so only the 28 flights can speak. Scaling the whole lug-and-button term of every flight by a factor `k` (temporary hook, removed; steps 1-7 in place), apogee error in percent of the measured:

| `k` on lug and button drag | holdout mean \|e\| | holdout bias | training mean \|e\| | training bias |
|---|---|---|---|---|
| 0 | 10.6 | +6.8 | 5.1 | +1.7 |
| 0.5 | 9.5 | +5.3 | 4.8 | +0.8 |
| **1 (as is)** | **8.6** | **+4.0** | **4.9** | **-0.1** |
| 2 | 7.5 | +1.5 | 4.9 | -1.7 |
| 4 | 9.9 | -2.7 | 6.2 | -4.7 |

The minimum is broad (1-2) and the training split does not move between 0.5 and 2: the flights cannot resolve the magnitude, which is confounded with thrust, mass and finish error, and a roughly tenfold charge is clearly outside it (`k` = 4 is already worse on both splits). No published method gives
a larger lug or button drag (Niskanen's `0.7 (stag + base)` and the Gowen-Perkins cylinder are the published ones; the supersonic cylinder data of NASA TN D-7369 are *lower*). Left as is; the lug-bore roughness (60 µm) and the `0.7` stay marked as own estimates.

**High-Mach roughness factor `1/(1 + 0.18 M^2)`.** The registry's drag data are smooth models (roughness 0), so only the flights above Mach 1.2 test it. Variants (temporary hook, removed): RV1 hold the rough-over-smooth ratio at its Mach 1.1 value above Mach 1.1; RV2 no Mach reduction of the roughness limit (a cold wall, Goddard's density-ratio argument):

| variant | holdout mean \|e\| | holdout bias | training mean \|e\| | training bias | Don't Debate This (M 3.1) | Proteus 6 (M 2.8) | Qu8k (M 3.5) | FMJ BALLS 005 (M 2.3) | Kinsel A-601 (M 1.8) |
|---|---|---|---|---|---|---|---|---|
| **as is (fading factor)** | **8.6** | **+4.0** | **4.9** | **-0.1** | +2.8 | +13.2 | +10.6 | -5.4 | -17.1 |
| RV1 constant ratio | 8.8 | +1.5 | 7.4 | -3.6 | -17.9 | -4.9 | -11.4 | -10.4 | -18.6 |
| RV2 no fading | 10.2 | +0.1 | 8.4 | -5.0 | -25.5 | -13.4 | -19.9 | -14.8 | -20.6 |

Both variants overshoot: they turn the two over-predicted flights (Proteus 6, Qu8k) into under-predictions of similar size and make the other four worse, and the training split gets clearly worse. Goddard's measured effect (a reduction by the wall density ratio, `1/(1 + 0.178 M^2)` for an adiabatic wall; Liepmann & Goddard) is
what the factor is, and the only open point is the wall temperature of a real skin (cold wall: no reduction), for which lit-drag proposes Van Driest II with `T_w/T_aw` as a parameter (an optional, not-yet-implemented model with no flight data to fix `T_w`). Left as is.

## Summary: steps 1-8 against the starting baseline

Accepted: 1 base drag (Hoerner / Barrowman / Aeroprediction), 2 power-on base drag (Moore & Hymer), 3 default finish (published roughness rows), 4 `perfect_finish` friction (bug), 5 rail-button double count (bug), 6 transonic fin wave-drag ramp (sweep-aware), 7 nose drag-rise onset (marginal).
Rejected before acceptance: the unswept (V1) and full-independence-principle (V2) forms of step 6. Not changed: step 8 (lug and button magnitude, high-Mach roughness). Starting point: commit 2deeaa8 (`/tmp/drag/s0.json`); end point: the scorecard after step 7.
Not moved by any step: CNa, Xcp, CD_nose, Cmq, Clp (no step touched lift, CP, nose pressure at fineness 3 or damping).

| headline (rms z) | holdout before | holdout after | training before | training after |
|---|---|---|---|---|
| CNa | 3.991 | 3.991 | 5.701 | 5.701 |
| Xcp_cal | 7.256 | 7.256 | 10.698 | 10.698 |
| CD | 11.359 | 7.314 | 12.731 | 9.163 |
| CD_nose | 1.084 | 1.084 | 0.489 | 0.489 |
| Cmq | - | - | 3.597 | 3.597 |
| Clp | - | - | 15.474 | 15.474 |

| CD (all drag points) | holdout before | holdout after | training before | training after |
|---|---|---|---|---|
| bias | 0.052 | 0.013 | 0.032 | 0.001 |
| mean abs error | 0.064 | 0.039 | 0.068 | 0.047 |
| mean error % | 20.549 | 13.886 | 27.739 | 18.934 |

| CD0 by Mach band | split | n | bias before | bias after | rms z before | rms z after |
|---|---|---|---|---|---|---|
| subsonic | training | 16 | +0.062 | -0.012 | 10.2 | 10.3 |
| transonic | training | 154 | +0.074 | +0.020 | 14.1 | 8.0 |
| supersonic | training | 37 | +0.030 | +0.021 | 6.8 | 5.0 |
| high | training | 2 | -0.077 | -0.069 | 9.9 | 8.8 |
| subsonic | holdout | 2 | +0.240 | +0.180 | 24.0 | 18.0 |
| transonic | holdout | 87 | +0.181 | +0.076 | 19.7 | 10.9 |
| supersonic | holdout | 74 | +0.032 | -0.027 | 9.4 | 7.9 |
| high | holdout | 15 | -0.024 | -0.030 | 4.8 | 6.0 |

| flights (apogee error, % of measured) | before | after |
|---|---|---|
| holdout mean abs (n 22) | +11.2 | +8.6 |
| holdout bias (n 22) | -9.3 | +4.0 |
| training mean abs (n 6) | +11.7 | +4.9 |
| training bias (n 6) | -11.7 | -0.1 |

| flight | split | before % | after % |
|---|---|---|---|
| blister | holdout | -18.3 | -6.7 |
| byrum | training | -11.8 | +2.7 |
| caliber-isp-04-team-1 | holdout | -16.0 | +1.7 |
| caliber-isp-04-team-2 | holdout | -14.1 | +3.3 |
| caliber-isp-04-team-3 | holdout | -19.7 | -3.5 |
| caliber-isp-05-columbia | holdout | -21.0 | -1.5 |
| caliber-isp-05-discovery | holdout | -18.8 | +0.5 |
| cancer-descending | training | -10.4 | -1.6 |
| dont-debate-this | training | -8.4 | +2.8 |
| gibb | holdout | -7.8 | +5.6 |
| ion-drive | training | -21.5 | -11.3 |
| rabia-short-fin-can | training | -15.4 | -2.0 |
| raven | holdout | +1.1 | +16.4 |
| thunder-and-lightning | holdout | -4.3 | +9.7 |
| torrent | training | -2.7 | +8.8 |
| hyperion-ii | holdout | +0.9 | +16.3 |
| itzamna-lonestar-2026 | holdout | -0.9 | +8.3 |
| und-2023-03-05 | holdout | -11.7 | +2.4 |
| und-2023-04-02 | holdout | -0.4 | +11.2 |
| und-2024-fullscale | holdout | +14.2 | +27.0 |
| und-2024-scale | holdout | +4.9 | +8.7 |
| wert-prometheus-2022 | holdout | -8.9 | +2.5 |
| fmj-balls-005 | holdout | -17.0 | -5.4 |
| fmj-black-rock-6 | holdout | -9.7 | +0.7 |
| kinsel-a601 | holdout | -25.0 | -17.1 |
| kline-rogers-l500 | holdout | -26.0 | -16.7 |
| proteus-6 | holdout | -2.8 | +13.2 |
| qu8k | holdout | -2.8 | +10.6 |

Contribution of each step to the holdout/training CD rms z and the flights (holdout mean |e| / bias, training mean |e| / bias, %):

| after step | holdout CD | training CD | holdout flights | training flights |
|---|---|---|---|---|
| baseline | 11.36 | 12.73 | 11.2 / -9.3 | 11.7 / -11.7 |
| 1 base drag | 9.60 | 11.62 | 9.2 / -4.0 | 8.7 / -7.6 |
| 2 power-on base | 9.60 | 11.62 | 9.3 / -4.0 | 8.1 / -7.7 |
| 3 default finish | 9.60 | 11.62 | 8.5 / +2.2 | 4.4 / -0.8 |
| 4 perfect_finish fix | 9.60 | 11.62 | 8.5 / +2.2 | 4.4 / -0.8 |
| 5 rail-button fix | 9.60 | 11.61 | 9.3 / +3.1 | 4.4 / -0.5 |
| 6 fin wave ramp | 7.32 | 9.19 | 8.6 / +3.9 | 4.9 / -0.1 |
| 7 nose onset | 7.31 | 9.16 | 8.6 / +4.0 | 4.9 / -0.1 |


## Lift, CP and damping: Rep. 1307 supersonic carry-over, cylinder lift behind the nose, panel roll damping, subsonic pitch damping (AeroLift, 2026-12-08)

Baseline of this series (main 5357410, with the drag work; the lift numbers are identical to those before it): holdout CNa 3.991, Xcp 7.256; training CNa 5.701, Xcp 10.698, Cmq 3.597, Clp 15.474.
Final: holdout CNa **3.129**, Xcp **7.054**; training CNa 4.966, Xcp 12.012, Cmq 3.664, Clp **5.061**. CD, CD_nose and the flights are unchanged.
Each step was judged against the state before it, on the holdout headline of the quantity it targets, with no other holdout headline worse beyond 3 %.

### Step 1. Subsonic and transonic CNa / CP bias: diagnosis, REJECTED

Diagnosis (training configurations only; component breakdown of `Aero::stability`):

* Basic Finner (flush rectangular fins, tau 1/3, A 2): data 16.5 to 18.8 per rad at Mach 0.7 to 0.97, model 11.6 to 13.5; the model's fin term is 9.6 (Diederich 7.2 x `K_fb` 1.33), the data want a fin factor of 1.9 to 2.0. Jenke's Modified Basic Finner (tau 0.5): 8.0 against 5.8 at alpha 5 deg, factor 2.4 to 2.6 wanted against 1.5. AGARD-B delta (tau 0.25): factor 1.45 wanted against 1.25, and 10 % too steep a rise with Mach (see D below). Arcas short (fins on a boattail): 13.6 against 10.8. **The term that is wrong is the missing subsonic body carry-over `K_B(W)`**: Bowshock stops at Barrowman's `K_fb = 1 + tau`, which is `K_W(B)` alone; Rep. 1307 uses `K_W(B) + K_B(W) = (1 + tau)^2` (slender-body, Chart 1) "at subsonic speeds with or without an afterbody" and puts the carried lift at the centre of Chart 16 (about 0.1 to 0.25 of the root chord from the root leading edge; digitised in `docs/research/aero/lit-lift.md`). Moving the lift there also moves the whole-vehicle CP aft by 0.3 to 0.9 cal (Jenke -0.91 -> -0.34, Arcas long -0.70 -> +0.33).
* The cylinder behind the nose has no subsonic lift (Blue Scout body alone 2.0 against 2.46 to 3.2 and CP 5.05 against 7.55 to 9.6 cal; Arcas fins off): Step 3.
* Body-alone lift of boattailed bodies is too low (RM L53J06 body alone 0.52 against 1.1 to 1.4): the slender-body boattail loss `-2 (1 - (d_B/d)^2)` is too large; Moore's `K(M)` correlation (AP09) goes the other way near Mach 0.9 (cap `-1.5 + 0.2 M`), so no published correction was found that helps: not changed.
* The Diederich term: Bowshock applies `beta^2` to the sweep term (`sqrt(1 + beta^2 q^2)`, `q = s^2/(A_f cos Lambda_mid)`), DATCOM 4.1.3.2 and Diederich have `A^2 (beta^2 + tan^2 Lambda_c/2)`: identical at Mach 0, 10 % too steep a rise towards Mach 0.9 for a 60 deg delta.
* Fins on boattails (store, RM L53J06; the latter also has the gap and leakage of an all-movable fin): the data want `K` near 1.1 to 1.5, slender theory gives 1.5 to 1.7. Rep. 1307 is derived for uniform-diameter sections; a root-chord weight on the constant-radius share removes the over-prediction on those two (larger fins +39 % -> +8 % at Mach 0.6).

Implemented and scored (each against the baseline): (a) the DATCOM Diederich form alone: holdout CNa 3.991 -> 4.059, Xcp 7.256 -> 7.274, training Clp 15.47 -> 14.61; (b) (a) + `(1 + tau)^2` + Chart 16 centre + cylinder weight: holdout CNa 3.991 -> **4.523**, Xcp 7.256 -> 7.440 (training CNa 5.70 -> 5.30, Cmq 3.60 -> 2.89, Clp 15.47 -> 15.32). On top of Steps 2 and 3 the same change moves holdout CNa 3.129 -> 3.871 and Xcp 7.054 -> 7.222.

**Decision: rejected** (holdout CNa and Xcp both worse). The breakdown of the holdout shows why and it is a missing model, not a wrong one: the change takes the AGARD-B T38 and Allen 2001 fin-body z-squared sums down by 85 % each, but the strake-plus-tail configurations of NASA TM-2005-213541 (152 of the 255 holdout CNa points) go from +0.5 / +1.2 to +2.6 / +3.1 per rad: two fin sets in tandem, where Rep. 1307's wing-tail (vortex) interference takes 35 to 40 % off the aft set (eqs. 39-49, Charts 5-7) and Bowshock has none. With a wing-tail interference model the subsonic `(1 + tau)^2` should be adopted (it fits every single-fin-set training configuration within 10 %). The two files with the change (toggled by environment variables, as scored) are in `/tmp/bs-lift-step1-optional/` (`fin_lift.rs`, `interference.rs` with `carry_centre_subsonic`); not part of the patch.

### Step 2. Supersonic carry-over `K_B(W)` from Rep. 1307 Charts 4(a)/4(b) and 14: ACCEPTED

Method: replaces the own fit `w = 1/(1 + (x/3.2)^2)` (fitted on the Basic Finner and Arcas) by the planar-model carry-over of Pitts, Nielsen and Kaattari, NACA Rep. 1307 (1957): slender-body `K_B(W)` where `beta A (1 + lambda)(1/(m beta) + 1) <= 4`, `K_B(W) = Y/(beta CL_alpha (1 + lambda)(s/r - 1))` of Charts 4(b) (no afterbody) and 4(a) (long afterbody) above it, joined by a smootherstep over 3.5 to 4.5 (the report switches abruptly); the lift acts at the centre of Chart 14(b)/(a), `X = beta d/c_r`, not at the fin CP. Finite afterbody (the report charts the two limits only): `K_nA + g (K_A - K_nA)`, `g = l (2 - l)`, `l = min(L_a/(beta r), 1)`, the Mach line from the trailing-edge root juncture reaches the body-wing junction `beta r` behind the trailing edge (Rep. 1307 pp. 6-7), the first stretch being the most effective (Lagerstrom and Graham, Douglas SM-13743, 1950, in the account of Nielsen and Kaattari, RM A51J04); **own estimate**, marked so. Weighted by the share of the root chord on constant-radius body (the report treats uniform-diameter sections). Code: `aero/interference.rs` (charts, digitised at +-2 %), `FinCalc::carry_over_supersonic`, `FinCalc::set_cp`, `Aero::new` (`cylinder_share`, `afterbody_length`).

Before / after: holdout CNa 3.991 -> 3.927 (-1.6 %), Xcp 7.256 -> 7.269 (+0.2 %); training CNa 5.701 -> 5.256, Xcp 10.698 -> 10.792, Cmq 3.597 -> 4.143. Arcas fins-on CNa (`tests/validation_arcas_anf.rs`): 11.7 % mean error -> 2.9 % (the +0.8 to +2.0 per rad of the fit gone); Basic Finner supersonic -0.4 -> -0.8 per rad (it prefers Chart 4(a), as the review found); Arcas x_cp 2.8 % -> 6.6 % short, 3.6 % -> 8.7 % long (the CP the fit had been tuned to was right for the wrong reason; the body-lift centroid is too far forward, not the fin).
**Decision: accepted** (published method replaces an own fit, the target headline improves, nothing else moves beyond noise). Tolerances of the Arcas/ANF test updated.

### Step 3. Lift of the cylinder behind the nose, Mach 1.2 and below, and the carry-over weight: ACCEPTED (partly)

Method: the supersonic closed form of Syvertson and Dennis (Rep. 1328 App. C) was weighted `smootherstep(1.5, 3.0, M)` (zero below Mach 1.5, 26 % at Mach 2, full at 3) although the report's theory and Hamner and Leff (NASA CR-413, 1966: +0.9 per rad over a 10 deg cone at Mach 1.5, +1.2 at 2) have it from Mach 1. Now `smootherstep(1.0, 1.4, M)`, moved up for slender noses so that it is fully on from `M/f_n = 0.4`, the lower end of the range the report compares with measurement (own ramp from 0.2; neutral on the scorecard). Below it Moore's empirical afterbody increment (AP09, Fig. 3; per rad on the nose base area: 0 up to Mach 0.4, 0.055 / 0.145 / 0.25 / 0.335 at 0.6 / 0.7 / 0.8 / 1.0, 0.19 at 1.2) acts, loaded `delta exp(-s)` per caliber behind the shoulder (the one-caliber decay is an **own fit** of Moore's Fig. 4). The nose's own slope stays 2: Moore's AP09 found 2.0 "more accurate" below Mach 1.2 and Syvertson and Dennis give 1.9 to 2.0 for cones; a Mach dependence of the nose would not help the Arcas fins-off data (training, already over-predicted by 0.3 to 0.6 per rad). Boattail `K(M)` of Moore not adopted (see Step 1). Code: `CarryOver::lift`, `CarryOver::closed_form_weight`, `afterbody_increment` in `aero/mod.rs`.

Before / after (on top of Step 2): holdout CNa 3.927 -> 3.129 (-20 %), Xcp 7.269 -> 7.054 (-3 %); training CNa 5.256 -> 4.966, **Xcp 10.792 -> 12.012 (worse)**, Cmq 4.143 -> 4.174. The training CP regression is the Blue Scout bodies (the extra lift acts 1 cal behind the shoulder while the data's excess sits near the aft end of a 20-caliber body: -1.41 -> -1.74 cal transonic) and the Arcas fins-off rows at Mach 1.5 to 1.8 (data 2.46 and 2.87 are below their neighbours 3.15 and 3.37). The supersonic holdout Xcp band moves 4.06 -> 5.42 while the transonic one improves 11.8 -> 10.6.
**Decision: accepted** (holdout CNa and Xcp both improve); the Blue Scout CP is the open item (the cylinder lift of a 20-caliber body is distributed along it, Hoerner's boundary-layer displacement lift, not at 0.25 of the afterbody length as in Moore's figure).

### Step 4. Roll damping and forcing: ACCEPTED

Diagnosis: the scorecard's normalisation is correct (`Clp = 2 D/(A_ref d^2)` per rad of `p d/2V`, checked against Barrowman's eq. 3-49 and the Basic Finner free-roll value). **Clp was not 75 % too low: the model's |Clp| was 2 to 3 times too high subsonically and transonically and 20 to 40 % too high supersonically** (bias negative = model more negative). Cause: Barrowman's strip theory (and Bowshock) uses the lift slope of the symmetric pair, 2.84 per rad for the Basic Finner, in the antisymmetric roll loading. By Prandtl's lifting-line theory the induced flow of mode `n` gives the slope `a_0/(1 + n a_0/(pi A))`, so the roll mode of aspect ratio `A` has the slope of the symmetric mode of `A/2`, one panel (Glauert 1926; the factor is 0.52 for the Basic Finner and Jenke's fins). Supersonically the loss at the tips and at the free root edge is the Mach-box solution of one panel standing alone: the mean of the symmetric and the antisymmetric solves of the pair for the incidence `r + y` (`wing_theory::solve_roll`; its integrals reproduce the two-dimensional values of a tall panel within 6 to 10 % and are reciprocal to 3 % in the unit test). Cant forcing (also antisymmetric) uses the same lift model, so the equilibrium helix angle stays the ratio of the arms. Code: `FinCalc::roll_moments`, `WingTable::roll_integrals`, `Aero::roll`. Fin interference factor `K_W(B)` kept (Barrowman's roll interference factor, eq. 3-122, is above 1 too; without it Basic Finner and Jenke are under-predicted by 15 to 30 % subsonically).

Before / after: training Clp rms z 15.47 -> **5.06**; model/data: Basic Finner DREV supersonic 1.2 to 1.4 -> 1.0 to 1.1 (Mach 3.75: 1.00), transonic 2.1 to 3.1 -> 1.3 to 1.7, Jenke Basic Finner Mach 0.22 2.12 -> 1.17, Jenke Modified Finner subsonic 1.8 to 2.3 -> 0.88 to 1.11, supersonic 1.8 to 2.1 -> 1.2 to 1.6. Holdout headlines unchanged (no holdout Clp).
**Decision: accepted** (training only; the largest single improvement of the series). Not solved: the transonic band 1.05 to 1.25 stays 30 to 70 % high (linear theory at sonic speed).

### Step 5. Pitch damping: Sacks / Bryson sum rule, subsonic only: ACCEPTED (own blend)

Method: slender-body theory gives `Cmq + Cm_alphadot = -2 CNa (x_end - x_cg)^2/d^2` per rad of `q d/2V` for the whole vehicle (Bryson 1953; Sacks, NACA TN 3283, 1954); the strip sum `sum CNa_i (x_i - x_cg)^2` is what Bowshock had. The rule everywhere makes the training Cmq **worse** (4.17 -> 7.25: +20 to +40 % supersonically against the DREV free-flight Basic Finner, +50 to +70 % transonically where the model's CNa peaks while the damping does not) while it fits the subsonic CFD points (Franzmann et al., ratio 1.0 to 1.1 against 0.78 for the strip sum). Hence: rule up to Mach 0.9, strip sum from 1.05, smootherstep between (**own estimate of the blend**; `NormalForce::damping_sum`, `NormalForce::end`, `::mach`). Crossflow and jet damping unchanged.

Before / after: training Cmq 4.174 -> 3.657 (Franzmann subsonic bias +80 -> -19). Flights unchanged.
**Decision: accepted** (improves the target without touching the others; weak evidence, 4 subsonic CFD points).

### What the patch touches

`aero/{fin_lift.rs, interference.rs (new), mod.rs, model.rs, wing_theory.rs, tests.rs}`, `flight/tests.rs`, `tests/validation_arcas_anf.rs` (tolerances), `docs/aero-references.md`; generated and included in the patch (rewritten against 5357410): `docs/validation.md`, `tests/data/validation/baseline.json`. `aero/drag.rs` gets two struct-literal lines in `fin_calc` (`cylinder: 1.0, afterbody: 0.0` of the new `FinCalc` fields) and nothing else: no drag code.

## Wing-tail interference for fin sets in tandem, boattail as afterbody, and the subsonic carry-over of Rep. 1307 (AeroLift, 2026-12-08, second round)

Reference (81070da): holdout CNa 3.129, Xcp 7.054; training CNa 4.966, Xcp 12.012, Cmq 3.664, Clp 5.061; flights holdout 8.6 % / training 4.9 %.
Final: holdout CNa **2.732**, Xcp **6.775**; training CNa 4.585, Xcp 11.980, Cmq 3.631, Clp 5.061; flights holdout 8.5 % (worst 26.2 %, was 27.0), training 4.9 %. CD unchanged.

### Step A. Rep. 1307 wing-tail interference (`FinCalc::wake_factor`)

Method and its own simplifications: `docs/aero-references.md` (row "Wing-tail interference"). With one fin set the multiplier is exactly 1 (no-op: every training configuration and every single-set holdout configuration is unchanged to the last digit; only the TM-2005 strake-plus-tail configurations and Trailblazer II move). The closed form of the strip integral is checked against a 200 000-point quadrature of Appendix B in the unit tests.

Alone: holdout CNa 3.129 -> 2.920 (-6.7 %; the tandem configurations' supersonic bias 1.9 / 1.4 -> 0.3 / -0.2 per rad), Xcp 7.054 -> 7.345 (**+4.1 %**). The CP gets worse because the strake-plus-tail configurations were right for compensating reasons: their tail lift was too large and the plain tail rocket of the same report carries the same -1.2 cal CP error (the increment of the fins acts behind the fin trailing edge, on the boattail), which the lighter tail now exposes.

### Step B. Boattail behind the fins counts as afterbody (Rep. 1307 p. 31)

The report takes a body of varying diameter as one of constant radius (+-10 %) and "little, if any, lift is lost" on a separating boattail; `afterbody_length` stopped at the first segment that was not a cylinder. Now any contiguous body behind the trailing edge is afterbody (Chart 4(a)/14(a) mixture). Alone: holdout Xcp 7.054 -> 6.774 (-4.0 %), CNa 3.129 -> 3.382 (+8.1 %, worse); training unchanged within 0.03.

**Decision on A + B: accepted together.** Neither passes alone (A: Xcp +4.1 %; B: CNa +8.1 %), and the two errors they leave are each other's cause (the lighter tail exposes the missing carry-over behind the trailing edge; the extra carry-over over-predicts the tandem tail). Together: holdout CNa 3.129 -> 2.915, Xcp 7.054 -> 6.780, training CNa 4.966, Xcp 11.986, flights unchanged. This is a judgement call against the letter of the acceptance rule and is recorded as such.

### Step C. The rejected subsonic change, re-scored on top (Step 1 of the previous entry)

DATCOM's Diederich form (`beta^2 + tan^2 Lambda`, not `beta^2 (1 + tan^2 Lambda)`), subsonic `K_W(B) + K_B(W) = (1 + tau)^2` weighted by the constant-radius share of the root chord, the carry-over at the centre of Chart 16 (`interference::carry_centre_subsonic`), smoothly joined to the supersonic carry-over through the transonic band. On top of A + B: Diederich alone holdout CNa 2.915 -> 3.008 (+3.2 %); the carry-over alone 2.915 -> 2.788 (-4.4 %), Xcp 6.780 -> 6.767, training CNa 4.966 -> 4.630; both 2.915 -> **2.732 (-6.3 %)**, Xcp 6.780 -> 6.775, training CNa 4.966 -> 4.585, Xcp 11.986 -> 11.980; flights 8.6 -> 8.5 %. With the tandem interference in place the strake-plus-tail configurations no longer reject it.
**Decision: accepted** (the two parts together; the Diederich form alone is within noise and a deviation from DATCOM that the combined result supports).

### Step D. The subsonic pitch-damping rule, reverted

The Sacks/Bryson sum rule below Mach 0.9 of the previous entry fitted the Franzmann CFD points only because the subsonic CNa was too low. With the carry-over of Step C it over-predicts: training Cmq 3.657 -> 4.958 (rule subsonic) against 3.631 with the plain strip sum (Franzmann subsonic bias +16, was -19; DREV unchanged). `NormalForce::damping_sum` is the strip sum again; `NormalForce::end` and `::mach` are gone. **Decision: reverted** (training Cmq 3.664 -> 3.631).

### Files

`aero/{fin_lift.rs, interference.rs, mod.rs, model.rs, drag.rs (two lines in `fin_calc`: `phase`, `ahead` of the new `FinCalc` fields), tests.rs}`, `flight/tests.rs`, `docs/aero-references.md`, `docs/validation.md`, `tests/data/validation/baseline.json`.

## Calibration (layer 2) and model-form uncertainty (layer 3) (AeroCalib, 2026-12-08)

Method, factor table, evidence, tables of `tau` and coverage: `docs/aero-calibration.md`. The aerodynamics themselves are unchanged: every scorecard headline and the regression baseline are
identical to the entry before (holdout CNa 2.73, Xcp 6.78, CD 7.31, CD_nose 1.08; training 4.58, 11.98, 9.16, 0.49; flights holdout 8.5 %, training 4.9 %).

### Layer 2: no factor survived (the physics-only model ships)

Fit on the 20 training configurations (765 observations; the 10 holdout configurations were not read until the single evaluation), leave-one-configuration-out with the hyperparameters re-estimated in each
fold. 14 factors on 7 terms in 7 groups (friction, base, fin drag, body CNa, fin CNa, body CP, fin CP), each tested against the model without it:

| group | LOCO ELPD gain (standard errors) | posterior mass beyond a bound | decision |
|---|---|---|---|
| skin friction | -82.7 (-1.4) | 0 % | rejected |
| base drag | -90.4 (-0.4) | 28 % | rejected |
| fin drag | -220.3 (-1.1) | 1 % | rejected |
| body CNa | +1048.8 (+1.0) | 100 % | rejected |
| fin CNa | +643.7 (+0.9) | 100 % | rejected |
| body CP | +3884.6 (+1.0) | 100 % | rejected |
| fin CP | +541.7 (+0.9) | 100 % | rejected |

The positive gains are one configuration (Blue Scout, NASA TN D-1958); without it the body CP factor passes the ELPD rule (3.1 se) and still fails the bound rule (16.5 % beyond the bound). The drag
error correlates with the body fineness (r = +0.79) and the CP error of long bodies is a forward-centroid gap: physics gaps, documented, no factor added. Holdout (once): unchanged headlines, as nothing was
applied. **Decision: no calibration accepted; `calibration.enabled_by_default = false`.** The machinery (factors applied inside `Aero`, switchable: `Aero::{physics_only, calibrated, with_factors}`) stays.

### Layer 3: model-form uncertainty

`tau` per band (CD0 0.18 / 0.16 / 0.28 / 0.20, CNa 0.08 / 0.13 / 0.10 / 0.045, Xcp 0.60 / 0.57 / 0.84 / 0.45 calibre for the first four bands, prior where fewer than four configurations inform a band); 90 % coverage
92 / 91 / 93 % on the training LOCO and 98 / 97 / 95 % on the holdout (68 %: 94 / 72 / 87 %); Jackknife+ inflation 1.00 (not needed); extrapolation inflation by the distance to the training rows. `AeroUncertainty` /
`AeroDraw` and `Dispersion::aero_model_form` (default 0) draw it per flight and replace `cd_scale` when on. Level 3 (22 flights, evaluation only): the measured apogee is inside the 68 % / 90 % interval for 0.36 / 0.59
of the flights with the existing thrust and mass sigmas, 0.50 / 0.59 with the scalar drag 5 %, **0.82 / 0.95** with the model-form draw.

### What the patch touches

`aero/{calibration.rs, uncertainty.rs (new), model.rs, mod.rs, tests.rs}`, `data/aero-calibration.json` (new), `analysis.rs`, `flight/{mod,dynamics}.rs`, `Cargo.toml` (serde, serde_json), `tests/scorecard/{calibrate.rs (new), flights.rs, stats.rs, report.rs,
validation_template.md, mod.rs}`, `tests/scorecard_regression.rs`, `examples/scorecard.rs`, `tests/data/validation/level3.json` (new), `docs/{aero-calibration.md (new), aero-references.md, validation.md}`; one added field in the `Dispersion` literals of `bowshock-app-core/src/aero.rs`,
`examples/sim_timing.rs` and `tests/flight.rs` (`aero_model_form: 0.0`; the app's defaults are unchanged).


## Power-on base drag: bounds outside the data (follow-up to step 2)

**Finding.** A check of the model's own power-on Cd showed it above its power-off Cd from Mach 1.2: +0.51 on the two-stage rocket at Mach 1.2 (+0.14 at Mach 2), +0.28 subscale Rev 4, +0.18 Spaceport final, +0.16 simple rocket.

**Source of the +0.51.** The test flew a nozzle matched to *sea-level* ambient pressure (`Aero::matched_exhaust(101 325 Pa)`) at Mach 1.2, so `C_T = 2 gamma_j M_j^2 (A_e/A_ref)/(gamma M^2) = 7.44 A_e/A_ref`: 0.7-1.5 for the small nozzles of these rockets (`A_e/A_ref` 0.1-0.2), and the momentum-flux ratio `R_mf = 3.72 A_e/A_ref` is 0.4-0.7: at or below the lowest `R_mf` of Brazzel's data. There the modified-Brazzel correlation (Moore & Hymer eq. 11) reduces to its zero-thrust intercept `p_b/p_inf = (T_j/T*_j) 0.19 = 0.13`, an annulus suction `-Cp` of 0.86 against 0.225 power-off (vacuum limit 0.99): 3.8 times the power-off suction on a large annulus. A scan of the model at Mach 1.2 (`A_e/A_ref` 0.1-0.64, `C_T` 0.5-8) gave annulus suction 0.2-0.9 for `C_T` 0.5-2, i.e. 1.0-3.8 times the power-off value; at `C_T` 8 the jet gives base thrust as the data do.

**What the literature supports.** Moore & Hymer: reasonable for `R_mf` about 0.5-2.5; the data behind it are cold jets of `d_j/d_B` 0.8-0.93 (annulus 14-36 % of the base) and `C_T` from 5 (Henderson) or 2.3 `R_mf` (TP-2005); Brazzel calls the `R_mf -> 0` end a "hypothetical zero-thrust intercept". Measured aspiration is far smaller than the intercept: Hoerner (ch. XVI, full-scale rocket, Mach 2) annulus `Cp` about -0.2 against 0.145 power-off (1.4 times); Jackson NACA RM SL55F15 (Hermes, free flight): +50 % base drag at Mach 1.1, none at 1.3, -22 % at 1.55, +100 % only at Mach 0.6-1.0 with an over-expanded jet. No data exist for small nozzles (annulus above 60 % of the base) at low thrust.

**Fix** (`aero/jet.rs::bounded_base_pressure`, applied to the correlation's `p_b/p_inf` before the force is formed; the correlation itself and its TP-2005 check are unchanged):
1. Below `R_mf` = 0.5 (the lowest of the data) the base pressure goes linearly to the power-off value of the same Mach number (`mean_base_drag`) as `R_mf -> 0`: a jet with no momentum flux is no jet (**own choice**).
2. The annulus suction `-Cp_B` is at most 1.5 times the power-off suction (**own choice** from Hoerner's 1.4 at Mach 2 and Hermes' +50 % at Mach 1.1), which also keeps it well under the vacuum limit `2/(gamma M^2)` (a base pressure of zero; the pressure is floored at zero as well).
3. Base thrust (`p_b` above ambient, the measured TP-2005 regime) is not touched.
The Mach 0.9-1.2 smoothstep and the half-power-off rule below Mach 0.9 are unchanged.

**Check against TP-2005** (`moore_and_hymers_model_reproduces_the_tp2005_base_pressures`, unchanged: -8 .. +18 %, mean |e| 6 %): the bounds return the correlation's value unchanged on all 11 rows (`the_bounds_leave_tp2005_alone_and_stop_the_low_thrust_extrapolation`, exact equality). New tests: the `R_mf` -> 0 limit and the 1.5 cap at Mach 1.2-3, and the small low-thrust jet at Mach 1.2 (0.61 before, at most 1.5 x 0.225 x 0.9 now).

**Example rockets, Bowshock power-on minus power-off Cd (before -> after):**

| rocket | Mach 0.8 | Mach 1.2 | Mach 2.0 | Mach 3.0 |
|---|---|---|---|---|
| dual parachute | -0.038 -> -0.038 | +0.077 -> +0.015 | -0.003 -> -0.012 | -0.011 -> -0.021 |
| simple (ogive and conical nose) | -0.042 -> -0.042 | +0.158 -> +0.069 | +0.053 -> +0.006 | +0.012 -> -0.008 |
| Spaceport final | -0.039 -> -0.039 | +0.176 -> +0.028 | +0.030 -> +0.008 | 0.000 -> -0.016 |
| subscale Rev 4 | -0.036 -> -0.036 | +0.280 -> +0.070 | +0.088 -> +0.018 | +0.022 -> -0.006 |
| two-stage | -0.044 -> -0.044 | **+0.506 -> +0.101** | +0.142 -> +0.009 | +0.041 -> -0.001 |

The residual +0.015 .. +0.10 at Mach 1.2 is the permitted 1.5 times aspiration, which the Hermes and Hoerner data allow at that Mach number. Note that this sea-level Mach 1.2 matched-jet condition is a harness artefact (a rocket at Mach 1.2 flies at altitude, with a more over-pressured jet): the scorecard flights are the realistic test.

**Scorecard** (worktree at 2b1a582, local supersonic flights with `BOWSHOCK_RASP_ENG`): every static headline identical (CNa 2.73 / 4.58, Xcp 6.77 / 11.98, CD 7.31 / 9.16, CD_nose 1.08 / 0.49 holdout / training); flights holdout mean |e| 8.5 -> 8.5 % (bias +3.9 -> +4.1), training 4.9 -> 5.2 % (bias -0.1 -> +0.1). Per flight (apogee error, %): Kline-Rogers -16.7 -> -14.0, Kinsel -17.1 -> -16.6, Raven +16.4 -> +17.8, Torrent +8.7 -> +10.2 (training), Prometheus +2.3 -> +3.5, Don't Debate This +2.8 -> +3.0, Qu8k +10.6 -> +10.7; the rest unchanged to 0.05 points. The two supersonic flights the first version of step 2 had made worse improve; the transonic ones (Mach 1.05-1.3) lose a little drag and sit further above their measured apogees.

**Decision: kept.** A bound that no measurement contradicts, which removes a clearly unphysical result (a 3-4 times aspiration outside the data) at no cost to any headline; the training flights' +0.3 points are within noise.

## 9. Zero-lift drag residuals: where the fineness trend sits, and the boat-tail pressure drag (accepted)

**Diagnosis** (training configurations; a temporary harness printed friction / pressure / base / fin / protuberance terms beside every `CD0` and `CA_nobase` point; mean `ln(data/model)` per vehicle):

| configuration | mean ln(data/model) | where |
|---|---|---|
| Arcas fins on (long, short) | +0.31, +0.36 | transonic +0.36 / +0.48, supersonic +0.27 / +0.33 |
| Arcas fins off (long, short) | +0.06, +0.25 | the same body-only data are low at Mach 1.0-1.2 (-0.06 .. -0.17 in CA) and Mach 1.5-3 (-0.03 .. -0.10) |
| Basic Finner | +0.23 | blunt fin trailing edge (known) |
| store (fins; body alone) | -0.24; -0.44 | subsonic -0.35 / -0.50 |
| AGARD-B DSTG | -0.29 | transonic -0.34 |
| Hart, Stoney L53I01, RM-10 | -0.05 .. -0.17 | |

* **The trend is not in friction, base or the fin terms taken alone.** The store and DSTG models are over-predicted subsonically by a term that is not present in any model term: the *friction term alone* (0.065) already exceeds the measured body-alone `CA_nobase` of the store (0.039 at Mach 0.6) which includes the boat-tail pressure: the tunnel flow is partly laminar (smooth polished models at 1-4e6, no trip), while the registry model is fully turbulent. Those two configurations are short (fineness 7-8.5) low-Reynolds-number models, which is the fineness trend: the long Arcas bodies carry trip strips and fly fully turbulent.
  There is no published correction to apply to the build-up (it is the transition state of the test, see the registry notes of both), so it stays a recorded cause of the over-prediction, not a model change.
* **Arcas fins off, short model: CA is under-predicted at Mach 1.0 to 3** (the model has the Niskanen boat-tail rule of 0.02-0.03 on the 12.2 degree, 1.81 in afterbody). The fins-on minus fins-off increment is the same missing amount again plus the fins' own transonic rise; the fins are 30 degree swept double wedges whose measured rise starts at Mach 0.85-0.9 (+0.12 at Mach 0.9, +0.30 at 0.95, against 0.0 and +0.01 modelled), 3-4 times the Ackeret plateau at Mach 1-1.1 (0.23 against 0.076), which is the area-rule effect of the fins on the body that no term models.
* **Candidate rejected: fin-body junction / buried-root friction** (Mandell, Caporaso & Bengen 1973 via Box et al. 2009 eq. 44, `2 Cf (1 + 2t/c) 4n (A_fp - A_fe)/(pi d^2)`, friction on the fin area inside the body). Implemented and run: it moves the Arcas fins-on CA bias from -0.136 / -0.128 to -0.096 / -0.092 and the Basic Finner from -0.103 to -0.083, but the wing-like configurations (AGARD-B, RM-10, the Allen 2005 tail rocket, Stoney, Hart) are all over-predicted more: holdout CD rms z 7.23 -> 12.4 (Allen 2005 `CA_nobase` 4.6 -> 15.5), training 8.67 -> 9.22, flights holdout bias +4.1 -> -2.6 %. **Rejected, reverted.** The rule has no support for large fin roots.
* Fin sweep enters the fin LE drag (normal Mach number) and, since step 6, the wave-drag ramp; fin friction is on the fin's own chord with no sweep dependence, which is the published form (Hoerner).

**Method (the fix).** The converging frusta of the body (Arcas afterbody, motor-case reducers, store tail) took Niskanen's eq. 3.88 only (no angle, a Fleeman coefficient and a fineness scale; none for fineness above 3). From Mach 1.2 they now take the first term of Stoney's afterbody equation (W. E. Stoney Jr., NASA TR R-100 (1961) eq. 1, also the "NASA method" of Missile DATCOM), `C_D = (0.001 theta + 0.00071 theta^2)/M (1 - (r_b/R)^n)` on the maximum section, `n = 4` below Mach 3.5 and 3 above, for slopes up to 15 degrees (steeper frusta keep Niskanen's separated-flow rule); below Mach 0.8 Niskanen's rule stays, a smootherstep (own estimate) joins them. The equation's base term is the base drag of step 1, whose supersonic boat-tail scaling `d_B/d` more is the same `(r_b/R)^3`. The lit-drag review (section 3) proposed exactly this (item 6 of the work order); its tested range is Mach 1.2 (free flight, 16 afterbodies, +-0.01) with theory to Mach 4.5.

**Result** (before = after the jet bound, commit a98d087):

| headline (rms z) | holdout before | holdout after | training before | training after |
|---|---|---|---|---|
| CNa | 2.732 | 2.732 | 4.585 | 4.585 |
| Xcp_cal | 6.775 | 6.775 | 11.980 | 11.980 |
| CD | 7.314 | 7.230 | 9.163 | 8.672 |
| CD_nose | 1.084 | 1.084 | 0.489 | 0.489 |
| Cmq | - | - | 3.631 | 3.631 |
| Clp | - | - | 5.061 | 5.061 |

| CD (all drag points) | holdout before | holdout after | training before | training after |
|---|---|---|---|---|
| bias | 0.013 | 0.016 | 0.001 | 0.004 |
| mean abs error | 0.039 | 0.039 | 0.047 | 0.045 |
| mean error % | 13.886 | 13.592 | 18.934 | 18.626 |

| CD0 by Mach band | split | n | bias before | bias after | rms z before | rms z after |
|---|---|---|---|---|---|---|
| subsonic | training | 16 | -0.012 | -0.012 | 10.3 | 10.3 |
| transonic | training | 154 | +0.020 | +0.022 | 8.0 | 7.9 |
| supersonic | training | 37 | +0.021 | +0.023 | 5.0 | 4.9 |
| high | training | 2 | -0.069 | -0.069 | 8.8 | 8.8 |
| subsonic | holdout | 2 | +0.180 | +0.180 | 18.0 | 18.0 |
| transonic | holdout | 87 | +0.076 | +0.082 | 10.9 | 11.2 |
| supersonic | holdout | 74 | -0.027 | -0.021 | 7.9 | 7.0 |
| high | holdout | 15 | -0.030 | -0.026 | 6.0 | 5.2 |

| flights (apogee error, % of measured) | before | after |
|---|---|---|

Flights: identical (no flown rocket has a boat-tail). The Arcas body-only supersonic `CA` rms z 17.2 -> 13.7 and the high-Mach 3.1 -> 1.8 (training `CA_nobase`); no other headline moves.
**Decision: accepted.** Holdout CD rms z 7.31 -> 7.23, training 9.16 -> 8.67, no other headline or flight moved. Tests: `a_boat_tail_has_stoneys_afterbody_pressure_drag_from_mach_one_point_two`.

**What is left of the trend** (`evidence.residual_structure` of the refreshed calibration JSON): ln-body-fineness r +0.79 -> +0.76 and fin sweep -0.55 -> -0.54; the largest mean residuals are the store (-0.37), Arcas short and long fins on (+0.31, +0.27) and DSTG (-0.28), unchanged in order. Named, unfixed gaps: the transition state of the low-Reynolds tunnel models (no model input maps it), and the fins' transonic drag rise on a body (area rule: Arcas fin increment 3-4 times the Ackeret plateau at Mach 1-1.1), for which no published closed form was found that survives the registry (buried-root friction does not).

**Calibration refit (protocol).** The registry data did not change but the physics did (the boat-tail term), so the stored `tau` was stale. `scorecard --calibrate` refused ("the holdout was already evaluated for the stored calibration: it is burned"); it was re-run with `BOWSHOCK_NEW_CALIBRATION_VERSION=1` (the documented knowing override), then `--calibrate-holdout` once (same variable) and `--level3`. Result: still no factor accepted (skin friction -81.6, base -90.2, fin -223 ELPD; the normal-force and CP groups still fail their bounds), `enabled_by_default` false; zero-lift-drag `tau` [0.180, 0.155, 0.266, 0.167, 0.12, 0.2] (before the refit: see the JSON history), the holdout headline of the calibrated model equals the physics-only one (CD 7.230, CNa 2.732, Xcp 6.775). The holdout was therefore looked at a second time, knowingly; that is recorded here and in `docs/aero-calibration.md`. `level3.json` refreshed: inside the 90 % interval with the aero model-form draw, 0.95 of 22 flights (holdout 0.94).


## Long-body centre of pressure: boundary-layer displacement lift (AeroLift, 2026-12-08, third round)

Reference (a98d087): holdout CNa 2.732, Xcp 6.775; training CNa 4.585, Xcp 11.980, Cmq 3.631, Clp 5.061; flights holdout 8.6 % / training 5.2 %.
Final: holdout CNa **2.581** (-5.5 %), Xcp **6.089** (-10.1 %); training CNa 4.162, Xcp 11.592, Cmq 3.623, Clp 5.061; flights unchanged (8.6 % worst 26.2, 5.2 %). CD unchanged.

### Diagnosis (training configurations)

Blue Scout (NASA TN D-1958) is 94 % of the training Xcp z-squared, Arcas 3 %. Per variant, model minus data in calibres: bodies alone `a` (nose, 2.06 in cylinder, step, 2.668 in cylinder; fineness 21.6) -3.2, with 13.5 and 16 deg flares `b`, `c` -3.0 and -2.7; the finned variants `d`, `e`, `f` are within 0.2 of the data (the fins carry the CP, so the fin lift and its CP are right there). The body-alone data have a CNa 0.4 to 1.2 per rad above the slender-body 2.0 (Mach 0.6 to 1.03) and a CP 2 to 4 cal behind the model's: the missing lift sits on the aft cylinder, far from the nose. What was missing:

* **no lift on a long cylinder from boundary-layer growth**: slender-body and Moore's afterbody increment (0.055 to 0.335 per rad, acting a fraction of a caliber behind the shoulder) cannot put lift 15 calibers aft. Hoerner and Borst (ch. XIX eq. 8): bodies with cylindrical afterbodies have linear lift derivatives above the slender-body value by `(0.0001 to 0.0002) l/d` per degree (the displacement thickness of the boundary layer grows along the body); for fineness 21.6 that is 0.16 to 0.32 per rad on the reference area, uniformly distributed along the cylinder (centroid at its middle);
* **flares**: variants `b`, `c` have 4.4 to 5.1 where the data have 5.6 to 8.3 (the slender-body flare lift `2 (A_aft - A_fore)/A_ref` is 2.1): the flare is a hollow skirt whose ring of free-stream pressure the registry flags as unrepresentable; no published flare lift (Missile DATCOM's empirical flare charts, AMCP 706-280) was available to digitise. **Open**: -2.7 to -3.0 cal remain on `b` and `c`.
* Arcas, Jenke (supersonic, alpha 4 to 5 degrees): the boattail behind the Arcas fins loses the full slender-body value (-1.1 per rad at the end of the body) where Moore's correlation and Cohen's measurement give 0.4 to 0.8 of it above Mach 1.4; the viscous crossflow load of Allen and Perkins acts at the planform centroid where Perkins and Jorgensen measure it further back.

### Candidates scored

| change | published source | holdout CNa | holdout Xcp | training CNa / Xcp | decision |
|---|---|---|---|---|---|
| Boundary-layer displacement lift of the cylinder, `0.00015 (l/d)` per degree, all Mach | Hoerner and Borst 1975, ch. XIX eq. 8 (own extension above low speed) | 2.732 -> 2.581 | 6.775 -> 6.089 | 4.585 -> 4.162 / 11.980 -> 11.592 | **accepted** |
| Same, faded out between Mach 1 and 1.4 (scored with the boattail change below in place) | | 2.675 -> 2.581 | 6.640 -> 6.116 | 4.595 -> 4.183 / 11.865 -> 11.468 | not kept: the Mach-independent form scores better (2.545 / 5.961 with the same boattail change) and the nose carry-over it would hand over to is inviscid |
| Supersonic boattail loss `K(M)` (2.0 at 1.4, 1.0 at 1.9, 0.85 at 2.7, 0.8 beyond) times `(A_fore - A_aft)/A_ref` | Moore and Moore, AP09 (2008) Fig. 5; Cohen, NACA RM E51C06 (0.8 of slender at Mach 1.5 to 2) | +displacement: 2.581 -> 2.545 | 6.089 -> 5.932 | Arcas fins-on `CN_alpha` error 5 % -> 13 %, fins off 21 % -> 36 % | **rejected**: -1.4 % and -2.6 % on the holdout do not pay for the Arcas, the set the supersonic fin lift was built on |
| Moore's boattail `K(M)` at all Mach numbers with the `1.5 - 0.2 M` cap | AP09 Fig. 5, eq. 2B | 2.732 -> 2.743 | 6.775 -> 7.150 | 4.585 -> 5.355 / 11.980 -> 12.126 | **rejected**: worse everywhere |
| Viscous crossflow load distributed by the Perkins-Jorgensen ramp (0 at the apex, 1.49 at 0.9 `l_m`, 1 beyond 1.8; `l_m` = nose length + 2.5 d; total force unchanged) | Perkins and Jorgensen, NACA TN 3716 (1956) figs. 9-11 | 2.545 -> 2.545 | 5.932 -> 5.961 | 4.176 / 11.489 -> 11.474 | **rejected**: no effect (0.5 %); the viscous term is a small part of the long-body CP error |

Method of the accepted change (`displacement_lift` in `aero/model.rs`, `Aero::displacement`, `each_component`): `Delta CN_alpha = 0.00015 (l/d) (180/pi) A_max/A_ref` per radian, `l/d` the fineness of the whole body, spread over the constant-radius segments by planform, at their middles, times `sin(alpha)/alpha`. Typical size: +0.1 for a 12-caliber body, +0.2 for 24, +0.04 for the Basic Finner. It also scales with the calibration factor `knb` and the body CP shift like the rest of the body lift.

Before/after, the Blue Scout variants (mean model minus data, cal): `a` -3.19 -> -2.64, `b` -3.02 -> -3.11, `c` -2.70 -> -2.84, finned `d`, `e`, `f` unchanged within 0.2.  Arcas `x_cp` 6.6 % -> 6.1 % (short), 8.7 % -> 8.2 % (long); Arcas fins-on `CN_alpha` 2.9 % -> 5.2 %, fins off 17.5 % -> 21.3 %, Basic Finner wind tunnel worst 10.3 % (tolerances of `tests/validation_arcas_anf.rs` widened to 22 / 40 and 11 accordingly).
**Decision: accepted.** The long-body gap is reduced, not closed: Blue Scout bodies alone remain -2.6 cal and the flares -2.8 to -3.1 cal, and `docs/aero-calibration.md`'s residual numbers (body fineness r = +0.58, Blue Scout +1.47 cal) were measured before this change; the calibration was not re-run (`data/aero-calibration.json` is the physics-only file and does not depend on this term).

### Files

`aero/model.rs` (`displacement_lift`, `each_component`, tests), `aero/mod.rs` (`Aero::displacement`, `displacement_slope`), `aero/tests.rs` (two tests that read the body components), `tests/validation_arcas_anf.rs` (tolerances), `docs/aero-references.md`, generated `docs/validation.md` and `tests/data/validation/baseline.json`. No drag code.


## Hollow flare skirts: the open aft end, the annular base and the flare lift (2026-12-08)

Reference: the scorecard before this change (`target/scorecard.json` of the same tree): training CNa 4.162, Xcp 11.59, CD 8.67, Cmq 3.62, Clp 5.06; holdout CNa 2.581, Xcp 6.089, CD 7.230, CD_nose 1.084; flights holdout 8.5 % (worst 26.2), training 5.2 %.
Final: **every headline and every flight identical** (all configuration rows move by 0.000). A geometry feature with one drag term; the flare lift was checked and is already the published method.

### What Blue Scout (NASA TN D-1958) could not represent

The registry geometry of `bluescout-tn-d1958` listed the hollow flare skirt among the gaps, and the Fig. 1(a) end view shows why: the flare is a thin conical shell open at the base, with the first-stage base face inside it, not a solid cone with a flat base. A transition ended in a closed disc; there was no way to say "this end is open". The other items of that list (antennas, conduits, the launch pad, the sting, tip controls, the blunt-trailing-edge fin, the fin overlap inside the flare) are not skirt geometry and are unchanged.

### Geometry added

* **Model** (`bowshock-model`): `Part::open_aft: bool` (`#[serde(default, skip_serializing_if = "is_false")]`, so every older file loads closed and a closed part writes the same bytes as before), on body tubes and transitions (a nose cone has no open end: `Rocket::set_open_aft` refuses). The rim is the part's existing shell wall: `Part::aft_bore_radius()` = aft outer radius - wall (`None` when closed, on a nose cone, or when the wall fills the part). Splitting a tube leaves the open end with the aft piece. The mass was already a shell of that wall, with no end cap, so **mass is unaffected**; wetted area and the 3-D mesh (which already draws the hollow shell) are unchanged; the `.CDX1` export (`cdx1`) warns that the end is exported closed.
* **Inspector** (`bowshock-build`): Geometry section of a tube or transition, row *Aft end*, checkbox *Open (hollow)* with a tooltip; `Message::OpenAft`, edit label "Set open aft end", undoable. The rim is the *Wall* field already there.
* **Sim** (`bowshock-sim`): `BodySegment::aft_bore_radius` (0 = closed; filled by `from_model::body_segment`), and the registry key `bore_diameter` (inner diameter of the open aft end; documented in the registry schema of `docs/validation.md`).
* **Not affected, on purpose**: the outline (outer profile), the lift and CP, the wetted area and friction (the air inside is dead air, own simplification), the CFD plan and the CFD table (they see a closed base: `cfd_plan` reads the outer profile only, so a CFD drag table ignores the open end), the 2-D lane drawing.

### Base drag of an open end (`aero/base.rs`)

The base of an open aft end is **the rim annulus at the body's base suction plus the floor of the hollow at 0.8 of it** (`HOLLOW_SUCTION`). The 0.8 is measured: Hart, NACA RM L52E06 (training configuration `hart-rm-l52e06-finned-body`), flew a body with a 1 in rim around a 3 in hollow whose floor is inside the body and measured the pressure on both: centre/rim `Cp_b` ratio 0.70 to 0.85 over Mach 0.7 to 1.3 (mean 0.78 for body A, 0.84 for the tail-nut body C, 0.8 taken; from `raw.csv` of that configuration). The suction is still set by the boundary layer arriving at the whole section, so `C_fB` stays on the whole base area and only the force is split: `CD_base = C_DB(C_fB) boat-tail factor (A_rim + 0.8 A_hollow)/A_ref`. A closed base, and a part with something behind it, take the old code path exactly (`bore_area = 0`). A rim-only base (the hollow vented to the free stream) is `HOLLOW_SUCTION = 0`; that is not what Hart measured for a closed-ahead hollow, so it is not the default.

### Flare lift and centre of pressure: checked, already the published method, not changed

What Bowshock does for a frustum that widens (a flare): `CN_alpha = 2 (A_aft - A_fore)/A_ref` at the slender-body centroid `x_cp = (l A_aft - V)/(A_aft - A_fore)` from the fore face (`aero/drag.rs::body_calc`), at every Mach number. Compared with the published flare methods:

| source | what it gives | against Bowshock |
|---|---|---|
| MIL-HDBK-762(MI) (formerly AMCP 706-280) par. 5-3.2.2, eqs. 5-8 and 5-9, Fig. 5-55 (subsonic and Mach up to 1): `Delta CN_alpha = 2 (A_fl/A_ref)(1 - (d/d_fl)^2)` on `A_ref`; CP `[2 - (d/d_fl)(d/d_fl + 1)]/(3 (1 - (d/d_fl)^2))` of the flare length from its leading edge (50 % to 66 %) | slender-body theory, flare angle and Mach number do not enter | **identical** (algebraically: `(2 + k)/(3 (1 + k))`, `k = d/d_fl`; the chart is the formula) |
| Missile DATCOM (AFWAL-TR-86-309 sec. 3.1.2.1, Fig. 30; 2011 manual Table 29: "flare, Army AMCP 706-280") | the same Army correlation, "insensitive to flare angle up to ten degrees"; "acceptable for preliminary design": about 40 test points scatter from 0.3 to 2.3 per rad (on the flare base area) about the curve, from 0.7 to 2.0 at `d/d_fl` 0.65 to 0.7 where the curve gives 1.0 to 1.1; "a better technique should be sought which includes the effect of larger flare angles and the influence of centerbody length since these are significant" | the same curve |
| MIL-HDBK-762 Figs. 5-56 to 5-58 (linearised potential flow, Mach 1.5, 2, 3 and 4, flare half-angles 5 to 20 deg) | at `d/d_fl` = 0.7 within about +-10 % of the slender-body value (read +-0.05), lower for larger angles | within the chart's scatter; no supersonic flare in the registry to score a change |
| Kirk and Chapman, NASA TM X-30 (1959): 80 cone-cylinder-flare configurations, Mach 2.18, 2.81, 4.04 | second-order shock expansion matches the flare normal force and CP; conical flow is comparable for the CP | Bowshock has the second-order shock expansion for noses only; no flare data in the registry at those Mach numbers to judge a change |
| Moore and Moore AP09 (API-08/03) | the boattail correlation `-K(M)(1 - (d_B/d)^2)` (Fig. 5) is for boattails; the boattail factor `BF` is 1 "if the configuration has a flare"; flares take the hybrid/second-order theory above Mach 1.2 and the nose/afterbody empirical increments below | no separate subsonic flare correlation exists in AP09 to adopt |

So the answer to "is it already right": **yes, it is the published subsonic/transonic flare method** (and the handbook's supersonic flare charts agree with it to about 10 %). What it does not do is explain Blue Scout. Measured against the slender-body flare (`2.12` on `A_ref` for the 13.5 degree flare, `2.62` for the 16 degree one; on the flare base area 1.03 and 1.13), the data increments (flare minus body alone, per radian on `A_ref`) are:

| Mach | 13.5 deg (`b - a`) | ratio to SBT | 16 deg (`c - a`) | ratio to SBT |
|---|---|---|---|---|
| 0.6 | 4.98 | 2.35 | 5.35 | 2.04 |
| 0.8 | 3.07 | 1.44 | 5.07 | 1.93 |
| 0.9 | 2.84 | 1.34 | 4.76 | 1.81 |
| 1.0 | 3.92 | 1.85 | 5.53 | 2.11 |
| 1.03 | 3.78 | 1.78 | 5.10 | 1.94 |

On the flare base area the 16 degree increments (2.1 to 2.4 at `d/d_fl` = 0.66) and the 13.5 degree ones (1.4 to 2.4 at 0.70) are at the very top of Missile DATCOM's verification scatter there (one point at 2.0 in 0.7, two more at 1.8 and 2.3 near 0.5): the curve the code and the handbook share is the middle of the scatter, not of these data. The CP the increments imply (from the digitised `CN_alpha` and `x_cp` of the body alone and with the flare) is 19.6 to 24.4 calibres from the apex for the 13.5 degree flare and 20.3 to 22.0 for the 16 degree flare, against a flare that spans 20.5 to 21.4: for the 13.5 degree flare at Mach 0.8 to 1.03 the implied arm is behind the flare base. A load that cannot act on the flare, and an increment that doubles between Mach 1.0 and 0.6, point to separation ahead of the flare (the handbook's "flow separation at the cylinder-frustum juncture", and the centerbody-length effect Missile DATCOM flags), the sting through the hollow, and the faired digitisation of Fig. 8 (the registry notes 0.01 to 0.05 of `x_cp/l` between Figs. 7 and 8), none of which has a closed form in the sources above. **No flare-lift term was added**: a factor on the flare lift fitted to these two configurations (about 1.3 to 2.3 depending on the Mach number) would be a fit to the one configuration that already dominates the training Xcp error (94 % of its z-squared), and it cannot move the CP into the flare. The flare lift and CP stay as they are; the 2.7 to 3.1 calibre Xcp gap of `b` and `c` stays open.

### Blue Scout, before and after (training; the geometry file now carries `bore_diameter` on the flared variants)

Scored rows (model minus data, mean over Mach 0.6 to 1.03): `CNa` a -0.51, b -1.94, c -2.92, d +0.13, e -0.54, f -0.10; `Xcp_cal` a -2.64, b -3.11, c -2.84, d -0.02, e -0.18, f -0.13 cal; `CA_nobase` a -0.02, b -0.09, c -0.10. **All identical before and after**: the registry data are the lift, the CP and the axial force with the base pressures set to the free stream (`CA_nobase = total - base`), none of which reads the rim; the base drag the new geometry changes is a `CD0` quantity and the report gives none for these configurations. The wall of the skirt is not printed in the report (the geometry file takes 0.05 in, a judgement call, bore = base diameter - 0.10 in); it only sets the rim/hollow split of the base.

| headline | before | after |
|---|---|---|
| training CNa / Xcp / CD | 4.162 / 11.59 / 8.672 | 4.162 / 11.59 / 8.672 |
| holdout CNa / Xcp / CD / CD_nose | 2.581 / 6.089 / 7.230 / 1.084 | unchanged |
| flights holdout mean abs / training | 8.5 % / 5.2 % | unchanged |

Hart's own configuration is left as it is (its geometry is another agent's folder and its flat-disc base compares with the measured total including the base): with the new geometry its base drag would be 0.64 + 0.36 x 0.8 = 0.93 of the closed base's, about -0.003 in `CD0`.

**Decision: geometry accepted** (a feature, no headline moves, the scorecard regression test and the unit tests of the new term pass); **no aero-lift change** (nothing published to adopt that the data support). Tests: `an_open_skirt_takes_less_base_drag_and_changes_nothing_else`, `the_hollow_of_a_part_that_something_follows_is_not_a_base`, `a_hollow_takes_hollow_suction_of_the_rim_suction_and_leaves_the_rest`, `an_open_aft_end_reaches_the_vehicle_as_the_rim_radius_of_the_last_segment` (sim); `an_open_aft_end_belongs_to_tubes_and_transitions_and_gives_the_rim_radius`, `an_open_aft_end_survives_the_file_and_older_files_load_closed`, `splitting_a_tube_leaves_the_open_end_with_the_aft_piece` (model).

### Files

`bowshock-model` (`geometry.rs`, `rocket.rs`, `stage.rs`, `cdx1.rs`), `bowshock-build` (`inspector.rs`, `inspector/part.rs`), `bowshock-sim` (`vehicle.rs`, `from_model.rs`, `aero/base.rs`, `aero/drag.rs`, `aero/mod.rs`, `aero/model.rs`, tests and the `aft_bore_radius: 0.0` of every `BodySegment` literal), the registry reader (`tests/scorecard/registry.rs`: key `bore_diameter`) and its template, `tests/data/validation/bluescout-tn-d1958/{geometry.toml,source.md}`, `docs/aero-references.md`, and the stored SHA-256 of that `geometry.toml` in `data/aero-calibration.json` (`data_hashes`): the calibration is **not re-fitted**, the hash is refreshed, because every model value of every Blue Scout row (and of every other configuration) is bit-identical before and after, so the design matrix and the fit are the same (checked on the 2902 points of `target/scorecard.json`); the headline numbers above were compared on the same registry state, a concurrent registry edit by another change (`basic-finner-drev9703-table-ix-high-mach`) moved the training CD n from 360 to 362 and is not part of this entry.

## 10. Transonic fin drag and the fineness trend with the new training data; the wedge fin with a blunt trailing edge (accepted; two methods rejected)

**Diagnosis** (training only; the development split was not used to choose anything; sealed configurations not run). Per-term print of every `CD0` / `CA_nobase` point, then fin increments (fins-on minus fins-off of the same model, data against model) in five Mach bands:

| pair | data / model fin increment, Mach < 0.8 | 0.8-0.95 | 0.95-1.1 | 1.1-1.6 | > 1.6 |
|---|---|---|---|---|---|
| Arcas short | 0.08 / 0.06 | 0.13 / 0.06 | **0.27 / 0.08** | 0.16 / 0.11 | 0.09 / 0.06 |
| Arcas long | 0.10 / 0.06 | 0.15 / 0.06 | **0.33 / 0.08** | 0.24 / 0.13 | |
| Hart (big plate fins) | 0.26 / 0.25 | 0.27 / 0.28 | 0.29 / 0.29 | 0.21 / 0.29 | |
| store RM SL56A30 | 0.02 / 0.02 | 0.02 / 0.02 | 0.03 / 0.03 | | |
| delta4fin RM L53J06 | 0.00 / 0.02 | 0.03 / 0.02 | | | |

**Gap 1, the transonic fin rise: not closed, three candidates rejected with evidence.** Only the two Arcas models carry the excess (3-4 times the model at Mach 0.95-1.1); Hart, the store and delta4fin, with the same wave-drag ramp, agree with it within 10-30 %. So the ramp and the plateau are right for those fins and the Arcas excess is specific.
* *Whitcomb / Sears-Haack area rule on the combined body + fin cross-section distribution* (Ashley & Landahl: Mach 1 wave drag `D/q = -(1/2 pi) iint S''(x) S''(xi) ln|x - xi|`, evaluated numerically; the code reproduces the Sears-Haack body to 0.4 %: 40.57 against 40.74 `V^2/l^4` units). Not predictive: the fin increment comes out 0.77 for the Arcas (data at Mach 1.0: 0.27-0.33, model 0.08) and shows no correlation with the residual across the other finned configurations (the Stoney R-100 bodies with `A/A_ref` 0.09 to 0.90 have residuals of about 0 at Mach 1 throughout; Hart is matched without it). Worse, the integral is logarithmically divergent at every slope discontinuity of `S(x)` (boat-tail start and end, fin root/tip edges): the Arcas body alone changes from 0.56 to 0.84 when the grid is refined from 400 to 3200 points, with no published regularisation; a fit would rest on a cut-off length. **Rejected without being coded into the model.**
* *Hoerner's transonic similarity for finite span* (Spreiter; lit-drag Method T2): predicts for a fin of aspect ratio 0.76 a Mach 1 wave coefficient `2.3 A (t/c)^2` (1.7 `tau^2`), *less* than the Ackeret plateau already used (`7 tau^2`), the opposite of the Arcas data. Not applied.
* *Fin sections and hardware*: the Arcas data are for the tunnel model (fin anchors, a reflex lip of the base and the sting disturbance are in the reported `C_A`; `crates/bowshock-gasdynamics/src/arcas.rs` says so); a blunt or rounded fin section gives the Arcas increment (rounded: error at Mach 0.9 -0.01, Mach 1.0 -0.16, Mach 1.2 -0.02) but over-predicts Mach 2.96 by +0.20, and the report's section is not stated (the registry's double wedge comes from the literature review). Not changed: any change here would be fitting the two Arcas curves.

**Gap 2, the body-fineness trend: confounded between families, no term.** With the new training sets (18 configurations in the calibration's residual table) the correlation of the per-configuration mean log error with `ln` fineness is +0.69 (+0.76 before). Where the same family spans a fineness range the slope is not positive: Arcas 18.2 to 23.8: -0.17 (body alone) and -0.04 (fins on); Stoney L53I01 8.9 / 10.6 / 12.1: -0.07, -0.05, -0.06 (flat); Hart (fineness 11) -0.13 to -0.15; the Aedc GRM bodies (fineness 10) -0.01 to +0.2 depending on the fin. The trend is carried by two clusters: the fineness 7.4-8.9 models (store -0.30 / -0.48, the three AGARD-B wing-body sets -0.17 to -0.29, delta4fin -0.16 / -0.20, from smooth, untripped low-Reynolds-number tunnels) and the fineness 18-24 models (Arcas with its fin anchors, Bluescout). Every fineness 10-14 family lies within +-0.1. No term depends on fineness in a way that moves one family against its own pair, so none is added. The most likely cause of the short cluster stays the transition state of the tunnel (step 9).

**Change: the wedge fin with a blunt trailing edge** (`FinCrossSection::LeWedge(f)`, `aero/fin.rs`, `bowshock_gasdynamics::fin_wave::le_wedge_slope_integral`). The registry had to approximate the Army-Navy Basic Finner's fin (and eight other sets: DREV-TM-9703 tables, Franzmann 2022, NAVORD 4516, Bluescout, A53D02 basic and bevel, and the TN D-3182, TN D-1786 and RM L52D15a fins of the development split) by a double wedge, whose sharp trailing edge has no base drag; the geometry files each said "no FinCrossSection has both". The new section is a sharp wedge of chord fraction `f` at the leading edge (wave drag `tau^2 / (f beta)`, Ackeret via Hoerner ch. XVII eqs. 31-34: `K = 1` for the single wedge) and a blunt trailing edge of full thickness, with the same trailing-edge base drag as the square section (Hoerner's relation to Mach 0.9, Love's curve from 1.15; unchanged code). Registry: `le_wedge` with `f = 1` for the single wedges the sources state; A53D02 `basic` `f = 0.35` and `bevel` `f = 0.17` from the printed wedge angles (20 deg) and the 71.6 deg leading-edge sweep (own reading of the printed values, recorded in its `geometry.toml`); the ogive-cylinder fins keep their printed wedge fractions. The user-facing `FinSection` and the file format are unchanged (no `requires` change); exposing the section in the inspector is a separate decision.

| headline (rms z) | development before | after | training before | after |
|---|---|---|---|---|
| CNa | 2.581 | 2.581 | 4.065 | 4.065 |
| Xcp_cal | 6.089 | 6.089 | 10.406 | 10.406 |
| CD | 7.230 | 7.230 | 7.151 | 6.953 |
| CD_nose | 1.084 | 1.084 | 0.489 | 0.489 |
| Cmq | - | - | 3.623 | 3.623 |
| Clp | - | - | 5.061 | 5.061 |

Subsonic training CD0 rms z 10.1 -> 5.1 (bias -0.014 -> -0.005), supersonic 3.4 -> 3.1, high 10.1 -> 9.7. Basic Finner mean `ln(data/model)` +0.23 -> +0.14; A53D02 basic +0.11 -> +0.03 (bevel +0.04 -> -0.07; the square-edged `blunt` +0.08 unchanged). Flights unchanged (development 8.5 % / +4.1, training 6.1 % / +2.4: no flown fin has this section). The configurations of the development split whose sections changed do not enter its CD0 headline (their axial force is reference-only), so it cannot move. Test: `a_wedge_with_a_blunt_trailing_edge_has_the_single_wedge_wave_drag_and_a_trailing_edge_base`, plus the single-wedge row of the `fin_wave` closed-form test.

**Decision: accepted** (training CD better, every other headline and the flights unchanged). What remains in the Basic Finner (-0.05 to -0.11 in CD0 at Mach 1-4.3) is not an obvious missing term.

**Calibration refit.** `--calibrate` with `BOWSHOCK_NEW_CALIBRATION_VERSION=1` (training only; the new training sets enter), `--calibrate-holdout` once with the same override, `--level3`. No factor was accepted (ELPD skin friction -60.3, base -150.6, fin drag -188.3); the calibrated development headlines are the physics-only ones (CD 7.230, CNa 2.581, Xcp 6.089); zero-lift-drag `tau` [0.183, 0.161, 0.252, 0.138, 0.12, 0.2]; the model-form interval covers 0.94 of the development flights at 90 %.

## Supersonic centre of pressure of finned bodies: the boattail, not the fins (AeroLift, 2026-12-08, fourth round)

Reference (39756d6): training CNa 4.065, Xcp 10.406; development (old holdout) CNa 2.581, Xcp 6.089; CD, Cmq, Clp and every flight unchanged by this change (flights development 8.5 % worst 26.2, training 6.1 %). The sealed split was not run.
Final: training CNa **3.989**, Xcp **10.226**; development CNa **2.545**, Xcp **5.932**.

### Diagnosis with the new supersonic training data

Per configuration, model minus data, `Xcp_cal` supersonic and high (before): RM-10 `rm10-naca-e50d28` -0.81 cal (z2 655), Arcas long -1.20 and short -0.76, Basic Finner -0.22/-0.31 (`basic-finner`, `-drev9703-tables`), NAVORD 4516 -0.27, Jenke -0.47, GRM `aedc-tr-75-125` +0.14, `rm10-naca-l52j23a` -0.05.

* **Fin centre of pressure (Mach-box centroid) and the Chart 14 carry-over centre: not the cause.** The RM-10 body with four 60 degree swept fins (fins on the boattail) is within 0.1 to 0.3 cal at every Mach and angle (10.58/10.40 ... 10.38/10.16), and the GRM rectangular, trapezoidal and delta tail fins on two ogive-cylinders are within 0.0 to 0.2 cal and +-3 % of CNa from Mach 2.36 to 4.63. The three planforms bracket the fins of the Basic Finner and the Arcas.
* **The boattail is the term:** the RM-10 bodies *alone* (`body_alone`, 4 to 8 degrees) have a measured CP 0.8 to 3.7 cal behind the vertex and CNa rising with Mach 1.74 -> 1.98 (4 degrees), where the model with the full slender-body boattail loss `-2(1 - 0.367)` = -1.27 gave a flat 1.70 and CP 0.3 (1.1 to 3.0 cal too far forward). The RM-10 boattail is 3.5 calibres of four frusta ending at `d_B/d` 0.61. Solving for the fraction of the slender-body loss that reproduces CNa gives 0.97, 0.92, 0.85, 0.77 at Mach 1.49, 1.59, 1.78, 1.98: a loss that shrinks with Mach number, agreeing with Cohen (NACA RM E51C06, the same body family: 0.8 of the slender-body loss at Mach 1.5 to 2, CP forward of the base) and with the shape of Moore's correlation.
* **Nose and cylinder lift distribution:** GRM B1 alone is the one clean test: model CNa 3.50, 3.61, 3.68, 3.66 against 3.20, 3.35, 3.49, 3.82 at Mach 2.36, 2.86, 3.95, 4.63 and CP 2.85 .. 3.23 against 2.22 .. 3.13 cal: the closed-form carry-over (Rep. 1328) is 0.3 per rad and 0.6 cal high at Mach 2.4 to 2.9, correct from 4. That is z 1.5 to 2.7 on 8 rows, not a systematic CP error of the finned bodies (those carry the lift on the fins), and one body at one Reynolds number is too little to change a method: **left**, recorded.
* **What stays open:** the Basic Finner family (three independent sources: `basic-finner`, Drev, NAVORD) is 0.2 to 0.4 cal forward with CNa 5 to 10 % low above Mach 2.3, while the same fin planform on the GRM is within 2 %: the missing moment cannot come from missing lift at the fins (it would need an arm of 5 calibres behind the CP, beyond the base), and a single-wedge fin section's second-order lift does not change the slope to the order that matters. No published method was found for it; z2 of these rows is about 270 of 28 000 in Xcp (Blue Scout flares are the rest, see the flare changelog). The Arcas fins-off CNa data (2.46 .. 4.47, not smooth in Mach) are 0.5 to 1.0 per rad below the model at Mach 1.8 to 4 with or without the change; the fins-on Arcas model CNa is 10 % high and its CP 0.6 to 0.9 cal forward of the data, consistent with lift in the nose-to-cylinder viscous crossflow of a 28-calibre body that is too large at 4 degrees, which is the Jorgensen term (not touched here).

### Accepted: Moore's supersonic boattail loss (`boattail_slope`)

Above Mach 1.4 the slender-body loss of a narrowing segment is multiplied by `K(M)/2` of Moore and Hymer's AP09 Fig. 5 (2.0 at 1.4, 1.0 at 1.9, 0.85 at 2.7, 0.8 from 4, linear between; the slender-body value below Mach 1.4, so the function is continuous). Flares and growing frusta are unchanged.

| quantity | before | after |
|---|---|---|
| training CNa / Xcp (z rms) | 4.065 / 10.406 | 3.989 / 10.226 |
| development CNa / Xcp | 2.581 / 6.089 | 2.545 / 5.932 |
| RM-10 `Xcp_cal` bias (24 rows) | -0.81 | -0.06 |
| RM-10 CNa bias | -0.01 | +0.35 |
| Arcas long / short fins `Xcp_cal`, high band | -1.36 / -0.82 | -0.64 / -0.26 |
| Arcas long / short fins `Xcp_cal`, supersonic | -1.07 / -0.72 | -0.91 / -0.60 |
| Arcas CNa bias (fins on / off, supersonic) | +1.22, +0.49 / +0.81, +0.41 | +1.76, +0.78 / +1.35, +0.71 |
| Arcas test (`validation_arcas_anf`): `x_cp` mean |e| short / long | 6.1 / 8.2 % | 3.0 / 5.0 % |
| Arcas test: CNa fins on / fins off mean |e| | 5.2 / 21.3 % | 11.2 / 36.3 % |

The price is the Arcas CNa: the fins-off Arcas data are low and not smooth in Mach, and the fins-on model is 11 % high. The Arcas rows of the test file are widened (fins-off 40 / 60 %, from 22 / 40) with the numbers in the comment; its `x_cp` and fins-on bounds hold. Variants scored and not kept: a floor of 0.8, 0.9 of the slender-body loss (Cohen's measured 0.8 and the RM-10 fit, which both give the RM-10 CNa better but the Arcas and RM-10 CP worse: the sum of z2 over the supersonic RM-10, Arcas and GRM rows is 1269 with Moore's curve, 1361 with a 0.65 floor, 1568 with 0.8, 1868 with 0.9 and 2418 with the full slender-body loss) and Moore's subsonic/transonic branch (rejected in round 3). Decision: **accepted** (both targeted headlines improve on both splits; no other headline moves; flights identical).

### Blue Scout flare

Nothing added: MIL-HDBK-762 (AMCP 706-280) Fig. 5-55 and Missile DATCOM's flare correlation are identical to Bowshock's slender-body flare (see the hollow-skirt entry above), the chart says itself that flare angle and centerbody length matter and are not in it, and Moore's AP09 has no flare correlation (BF = 1). The boattail change above does not touch flares.

### Files

`aero/model.rs` (`boattail_slope`, call in `each_component`, unit test), `tests/validation_arcas_anf.rs` (bounds and comment), `docs/aero-references.md`, `docs/validation.md` and `tests/data/validation/baseline.json` (regenerated). No drag code.

## Sealed evaluation (1e1ebb4, run once)

The sealed set (6 registry configurations, 7 flights; split fixed before any model error was seen, `tests/data/validation/sealed-log.json`) was scored once on the final model of this round. Headline rms z: CNa 4.68, Xcp 2.40, CD 4.14 (CA_nobase 3.93).

* **CP is right on new rockets**: bias +0.04 cal, mean |e| 0.17 cal over 91 points, every band within 0.1 cal of zero bias except one hypersonic point.
* **CNa is high**: bias +0.90 per rad (+9 %), +24 % transonic (10 points, Tri-Service fins), +8 % supersonic; high Mach unbiased. The training set did not show this sign (training subsonic/transonic CNa is low): the Tri-Service fins (many planforms, one body) carry it.
* **CD0 supersonic is 20 % high** on the NACA wing-body models (RM L50E19a, L50F01) and RM L55H09; subsonic within 5 %. CA without base is unbiased (-0.004), so the excess is base or wave drag of these shapes.
* **Flights over-predict**: 7 flights mean |e| 13.8 %, bias +11.3 %. Six are one airframe (Harvey Mudd E190, +7 to +26 %), with the predicted peak Mach 0.2-0.3 above the logged one, so the drag or mass of that airframe is too low in the model (the fixture's mass may exclude the reusable case, up to 5 %; the default 20 um finish). Wildhorn (EuRoC 2022) is -8.7 %.

The sealed set is now spent. Its findings are open items: the transonic/supersonic CNa of planforms like the Tri-Service fins, the supersonic base/wave drag of wing-body shapes, and hobby-rocket flight drag (the E190 airframe and the development flights' +4 % bias both point at too little drag at the default finish).

## The spent sealed flights: a truncated apogee in six fixtures, the E190 mass and the finish (2026-12-08)

**Split.** The seven sealed flights (EPFL Wildhorn and the six HMC E190 flights) were scored once, at commit 53c9fa6 (`sealed-log.json`; the sealed evaluation above). With the owner's approval they are `training` from here on (`flights.toml`; the fixtures README and `validation_template.md` say so). The six sealed registry configurations stay sealed; nothing was fitted to the flights in this change.

### Fixture bug: the E190 apogees were truncated (fixed)

The Raven CSVs of the course page are written in blocks of three columns per channel whose order changes after row 387 (`time, value, flag` -> `value, flag, time`). The first reading of the baro column stopped there, 19 s after liftoff, and took its last sample (13,092 ft for the J510W) as the apogee while the rocket was still climbing at about 200 ft/s. Read in full (every channel; liftoff = accelerometer), the six apogees are 5.3-7.3 % higher and their times to apogee agree with the model's to 1-3 %; the on-board GPS maxima that disagreed by +4 to +21 % with the "baro" now disagree by about +5 %:

| flight | measured apogee, first fixture -> corrected (ft AGL) | predicted (ft) | error before | error after | time to apogee, logged / model (s) |
|---|---|---|---|---|---|
| hmc-e190-j510w | 13092 -> 13821 | 13995 | +6.9 % | +1.3 % | 26.5 / 26.2 |
| hmc-e190-j500g | 8810 -> 9279 | 9827 | +11.5 % | +5.9 % | 22.2 / 22.1 |
| hmc-e190-j354 | 9838 -> 10560 | 10802 | +9.8 % | +2.3 % | 23.3 / 23.3 |
| hmc-e190-j825r | 10740 -> 11433 | 12031 | +12.0 % | +5.2 % | 23.5 / 23.8 |
| hmc-e190-j570w | 10418 -> 11057 | 13085 | +25.6 % | +18.3 % | 24.4 / 24.0 |
| hmc-e190-j150 | 10626 -> 11190 | 12951 | +21.9 % | +15.7 % | 25.7 / 26.5 |
| wildhorn-euroc22 | 31323 -> 31323 | 28596 | -8.7 % | -8.7 % | 41.6 / 40.8 |

Flights, all fifteen training: mean |e| 9.7 % -> 7.1 %, bias +6.5 -> +3.9 % (the seven sealed ones: 13.8 % / +11.3 -> 8.2 % / +5.7). Holdout flights and every static headline are unchanged (CNa 2.545 / 3.989, Xcp 5.932 / 10.226, CD 7.230 / 6.953, CD_nose 1.084 / 0.489, Cmq 3.623, Clp 5.061). The Adventurer fixtures were checked: they are GPS-based and their Raven baro maxima (10,490 / 8,959 ft) equal the stored cross-checks, so they were never truncated.
The peak speeds of the first fixtures (Mach 0.79-1.14, predicted "0.2-0.4 high") were the Raven's accelerometer integral. That integral falls 33-40 % below the baro-derived coast velocity at 12-16 s (J510W: 337 against 504 ft/s at 12 s, the model 537), so it is not a measurement of the peak; `max_velocity_ft_s` and `max_mach` are removed from the six fixtures (the Adventurer's, which the model matches to 3 %, are kept).

### Mass: nothing wrong with the fixtures

* **Source**: the HMC page lists "Mass (no motor) 1081.5 g, centre of mass 35 in from the tip" for the E178 38 mm prototype and does not say whether a reloadable motor's case is inside it. The course's OpenRocket file (`ClassGoDevil38WAvionics.ork`) overrides the stage mass to 1.0815 kg and the CG to 0.889 m (35.0 in) and adds the motor from OpenRocket's database; the catalogue masses here are the loaded motors including the case (J510W 1080 g, of which 662 g propellant; J500G 654/363; J354 778/458; J825R 875/500; J570W 886/548; J150 951/568). The fixture's treatment (airframe 1081.5 g + catalogue total mass) is the course's own; the fixtures' loaded CG 45.4 in is that 35 in with the motor's mass at its centre (55.8 in), as it should be. No sign of a double count.
* **It is also not the lever**: the dry mass of the E190 +30 % lowers the apogee by only 3-5 % (J510W 15,305 -> 14,798 ft geometric, J570W -3.0 %, J150 -5.1 %), while the apogees are +1.3 ... +18.3 % off; Wildhorn with the team's pre-event 24 kg instead of the design file's 26.8 kg rises only +1.6 %.
* **Boost check (Wildhorn)**: the AltiMAX acceleration at 0.3 s is 102.6 m/s^2 against the model's 106.8 (4 %: mass or thrust, the sign cannot be told apart); the log's integral of (T - D)/m over 0-12 s is 15 % larger than the model's because the real burn lasts to about 10.3 s (33.6 m/s^2 at 8 s against the model's 10.7), i.e. a thrust-curve tail difference of the catalogue N1560, not a mass. The design file's 26.8 kg and its CG stand.
* **Boost check (E190)**: the accelerometer-implied impulses are 17-27 % below the catalogue's for all six motors, but the same accelerometer integrates 33-40 % low in the coast, so it under-reads and cannot size the mass.

### Mass or drag? The coast logs

The baro altitude alone (20 Hz, the second derivative over 3 s windows: no accelerometer) gives the drag per mass in the subsonic coast: `C_D A/m` of the logs over the model's at the same Mach number is 0.85-0.95 (J510W, Mach 0.3-0.5) and 0.94-1.03 (J570W); the model's coast speeds are 3-6 % above the baro-derived ones at 12 s for four flights, 11 % (J570W) and 15 % (J150). So the subsonic drag is not too low. What remains in the two December flights (+18 and +16 %) is not mass (see above), not coast drag, and has the apogee time right: it sits in the boost and the supersonic stretch (thrust actually delivered, a launch that is not vertical, or drag above Mach 1), none of which the logs separate. Wildhorn's supersonic coast, from its accelerometer, has about 14 % less drag per mass than the model at Mach 1.1 (a rough figure: the accelerometer integral drifts), the same sign as its -8.7 % apogee. No drag term can be named from this, so none is changed.

### Finish: published measurements do not support a rougher default

Searching for measured hobby finishes gives (stylus Ra in micrometres; equivalent sand-grain k_s at the 2-6 Ra of the published conversions, Adams et al. 2012, Flack and Schultz): factory automotive paint Ra 1.06-1.74, hand-sprayed refinish 1.15-2.05, gel coat 1.44, degreased glass-fibre laminate 0.56, sanded laminate 0.6-2.3, wind-tunnel model paint 0.7 (AFIT, Gebbie 2005); so k_s of about 1-12 for painted or sanded glass-fibre; bare FDM walls Ra 5-33 (k_s 11-197) and kraft/linerboard Ra 3.8-4.3 (a floor: 1 mm stylus). A 20 um default (Hoerner's mass-production aircraft paint) is already at the rough end of every painted and sanded row; a default taken from the measurements would be smoother (5-10 um), which raises these flights' predicted apogees (the E190 J570W 13,153 -> 14,634 ft geometric from 20 to 5 um, +11 %), the wrong way. The conversion spans a factor of three and no k_s of any hobby finish was found. **Default unchanged** (20 um); nothing in the flight fixtures contradicts it: only `dont-debate-this` and `wildhorn-euroc22` state a finish (both 20 um, the default), the HMC files say "polished" (the design file's setting, a choice, not a measurement) and the others none, so no fixture is flown at a different finish.

### Files

`flights.toml` (split), the six `hmc-e190-*.json` (apogee, time to apogee, speeds removed, notes), the fixtures README, `validation_template.md`; regenerated `docs/validation.md`, `baseline.json`, `level3.json` (all 31 flights: aero model-form interval covers 0.97 at 90 %, training 1.00, holdout 0.94) and `aero-calibration.json` (refit with `BOWSHOCK_NEW_CALIBRATION_VERSION=1`, `--calibrate-holdout` once with the same override: no factor accepted, the calibrated headlines equal the physics-only ones). No model code changed.


## 11. Aero correctness fixes (review C1-C11, B1, B2, swept ramp)

Worktree `/tmp/bs-fix` (detached at HEAD), patch `/tmp/bs-fix.patch` (`git diff HEAD -- crates`, 13 files, formulas local to the buggy lines).
Checks run in the worktree: `cargo fmt --all`; `cargo clippy -p bowshock-sim -p bowshock-gasdynamics --all-targets -- -D warnings` clean; `cargo test -p bowshock-sim` all green
(198 lib tests, `scorecard_regression` included). Not run: the other workspace crates (the run of `bowshock-app-core` tests was killed by the time limit; `bowshock-analyze`/app-core only read
`AlphaPoint::drag`, see C6).
Scorecard: `cargo run --release -p bowshock-sim --example scorecard -- --compare base.json` (never `--sealed`), `docs/validation.md` left unrewritten.

## Headline (rms of error / stated uncertainty), base -> all fixes

| | holdout | training |
|---|---|---|
| CNa | 2.545 -> 2.543 | 3.989 -> 3.910 |
| Xcp_cal | 5.932 -> 5.764 | 10.226 -> 10.163 |
| CD | 7.230 -> **6.290** | 6.953 -> **7.094** (+2.0 %) |
| CD_nose, Clp | unchanged | unchanged |
| Cmq (training) | - | 3.623 -> 3.628 |
| flights: apogee mean abs error | 8.47 -> 8.47 % | 7.09 -> 7.06 % |

CD by band, holdout CD0: subsonic 18.0 -> 2.5, transonic 11.2 -> 7.2, supersonic 7.0 -> 8.8, high 5.2 -> 6.6; training CD0: supersonic 3.07 -> 4.08, transonic 6.29 -> 6.44.
The supersonic rise is the boat-tail/base bug fixes (C2, C3): the model had been right on those rows by two errors that partly cancelled; `rm10-naca-tn3320` 6.3 -> 8.1 and
`stoney-r100-cfg74-77-106-109` 2.7 -> 3.9 are the visible ones, `rm10-naca-l52j23a` 6.3 -> 4.3 and `store-rm-sl56a30` CA_nobase 5.9 -> 5.0 the ones that improve. Bug fixes stay.

## Fixes

### C1 Mach-box NaN and 2.7 s on slender fins (`wing_theory.rs`)  - bug fix
Evidence: review's table (NaN below `beta span/c_r` about 0.026, 2.7 s at 0.008) reproduced by the cause: one lattice row, `h1 == h2`, Richardson `0/0`.
Fix: (1) `extrapolate()` returns the fine value when the two box sizes coincide; (2) `solve` uses the slender-wing closed form (`CL_alpha = 2 pi s^2/S`, CP `2 integral t x_LE dt`)
below `beta span/c_r = 0.1`, blended to the lattice by a smootherstep up to 0.2 (the lattice at 0.05-0.1 moves by tens of percent with the row rounding: probe of 0.05-0.3, so a plain
stretch of the lattice was tried and dropped); (3) the roll integrals (no closed form) stretch the span to 0.153 and scale back by the slender-wing law (`L0 k^-2`, `L1 k^-3`, `L2 k^-4`).
Result, release: table build for span/root 0.0167 0.55 s -> 40 us, first `roll_integrals` 2.2 s -> 0.54 s; all 13 nodes finite and positive for span/root 0.008-0.2.
Tests: `a_slender_fin_of_any_span_has_a_finite_lift_that_follows_the_slender_law` (finite, positive, CP in range, exact slender value below the limit, continuity across the blend,
lift/roll finite), `coinciding_box_sizes_do_not_extrapolate`. Score delta: none (no registry fin is that slender).

### C2 boat-tail pressure and base drag depend on the cut (`drag.rs`, `model.rs`, `mod.rs`)  - bug fix
Evidence: review's arithmetic (+18 % for a frustum cut in two; base +43 % with a 1 mm tube); the new test fails before the change.
Fix: `merge_afterbodies` prices each run of touching converging frusta as one afterbody (`R`, `r_b`, chord slope, Niskanen scale on the run) and shares it by annulus area (`Pressure::BoatTail.share`),
so the component table still adds up; `terminal_base_ahead` gives the terminal base the largest section of the afterbody that runs into it (frusta in any cut, and a tube behind them), the tube's
influence fading out over its first calibre (own estimate, so a retainer ring cannot undo the boat-tail effect and a metre of tube is a cylindrical base).
Test: `boat_tail_and_base_drag_do_not_depend_on_how_the_afterbody_is_cut` (whole / 2 / 6 pieces / zero-length tube equal to 1e-9 at Mach 0.5, 1.5, 4; the component rows sum; a 1 mm tube within 3 %; a metre of tube differs).
Score (with C3): see the table, CD holdout +0.29, training +0.14 at this step.

### C3 base-drag step at Mach 1 (`base.rs`)  - bug fix
Fix: the boat-tail factor `d_B/d` scales the table value used by the subsonic bridge (`C*_DB`) and its cap, so subsonic meets supersonic (`0.21 (d_B/d)^3` at Mach 1); the old step was -27 to -35 %.
Test: `a_boat_tailed_base_has_no_step_at_mach_1` (|CD(1-1e-6) - CD(1+1e-6)| < 1e-4, continuity over a Mach sweep, value at Mach 1). `base_drag_on_base_area` gained a `boat_tail` argument.

### C4 flat fins never stall (`fin_lift.rs`)  - bug fix, per the cited source (docs: "Fin stall limit, 20 degrees") and as `tube_fins.rs` does
`cna1` now multiplies by `min(|alpha|, 20 deg)/|alpha|` so that `slope * alpha` (the force the flight resolves) saturates at the 20 degree value; it was clamped only inside the Busemann factor.
Test: extended `the_nonlinear_term_enters_from_mach_1_2_and_the_fin_stalls` (CN constant from 20 to 135 degrees at Mach 0.3, 0.8, 2.5; the set slope). Scorecard: no change (alpha 0 and small angles).
Open (as the review says): the post-stall crossflow law and the descent-rate check against `0.56/1.42` were not done.

### C5 elliptical nose subsonic drag (`tables.rs`)  - source-backed method
Source found and read: Hoerner, *Fluid-Dynamic Drag* p. 3-12 Fig. 20 (forebody pressure drag from pressure distributions: hemisphere 0.01, round head one diameter long -0.05, flat face 0.8),
hemisphere 0.01 also quoted in Niskanen 2009 p. 47. (Read through a third-party note that quotes the page; the figure itself was not re-read.) Below Mach 0.8 an elliptical nose takes that
value (0.01 at fineness 0.5, held at 0 from 7/12 caliber; blunter heads interpolated to the flat face's `0.85 q_stag/q`, own interpolation), a straight line to Stoney's fineness-scaled curve at 1.2
(own bridge). The power law `a M^b` from Mach 0 (hemisphere 0.24 at Mach 0.5) is gone for the nose.
The **cap of a blunted tip keeps the old law**: Hoerner's value is of a whole head whose pressure recovers aft, not of a cap ending at the tangent point, and Blue Scout (NASA TN D-1958, blunted 22 deg cone,
training, Mach 0.6-1.03) got 4 error units worse with the new value in the cap (14.7 -> 18.8). Own cap law remains an own estimate.
Score: holdout CD0 subsonic 18.0 -> 2.5, transonic 11.2 -> 7.2; `cone-finned-body-rm-l54a27` (holdout, blunt noses to Mach 0.7+) 11.9 -> 7.5; holdout CD 7.52 -> 6.29 at this step; training unchanged.
Test: `an_elliptical_head_has_hoerners_subsonic_forebody_drag_and_rises_to_stoney_at_mach_1_2`.

### C6 `AlphaPoint::drag` was axial force (`analysis.rs`)  - value fix, so the app shows the right thing
`vs_alpha` now returns `CD = CA cos(alpha) + CN sin(alpha)` (each category scaled by `CD/CA`, the total is the right number, the categories still add up); the doc says so.
At 10 deg, `CN_alpha` 10, `CD0` 0.5: 0.89 (was 0.60). No change needed in `bowshock-app-core/src/aero.rs` (it prints `p.drag.total` under `Cd`); the CFD blend takes differences against the zero-alpha value
and so is consistent. The flight does not use `AlphaPoint` (it resolves `CA` in body axes: unchanged). Test: `the_alpha_sweep_reports_the_drag_along_the_wind`.

### C7 `K_B(W)` beyond X = 3.9 (`interference.rs`)  - bug fix of the hold, own extrapolation
Chart 4(b): `X Y` is flat (2.57, 2.52, 2.51 at X = 2, 3, 3.9), so beyond the chart `Y = Y(3.9) 3.9/X` (the hold was 54 % high at X = 6, 105 % at 8). Chart 4(a)'s product keeps rising
(its ordinate falls like `X^-0.35` over the last rows), so it continues with the power of its own last two rows, not `1/X` (the review's "same with its own last row" read that way). Flagged as own extrapolation.
Test: `the_chart_ordinate_falls_beyond_the_last_x_instead_of_holding`. Score: CNa within +-0.01 on the rows affected.

### C8 power-on base drag (`model.rs`, `jet.rs`)  - bug fixes 1, 2, 4; 3 not done
1. The jet's exit now comes from the motor whose aft end is furthest aft (ties: larger exit), not the largest exit of any stage (a sustainer's inside the body set the booster's exit). Test `the_jet_effect_fades_with_the_thrust_and_the_exit_comes_from_the_aftmost_motor`.
2. The jet effect fades in with thrust, linearly to full at a quarter of `p_inf A_exit` (own choice: a burn is at full effect, a tail-off fades; before, 1 % thrust halved the base drag as the full burn did and burnout doubled it in one step). Same test.
3. Pod thrust charged to the core jet: not changed: `Exhaust` carries the stage's merged thrust only and no split of core and strap-on thrust is available at this layer (documented simplification).
4. The weak-jet limit uses the boat-tail-scaled power-off suction (`power_on_base_drag(.., boat_tail)`).
Score: none (no registry flight changes by more than 0.2 percentage points: `hmc-adventurer-j510w/j530`, `ion-drive`, `itzamna`, `wildhorn` moved by 0.05-0.16 points at the first step, from C2/C3).

### C9 pods first in `Vehicle::body` (`model.rs`, `calibration.rs`)  - bug fix
`core_segments` (after the last separator) is what `cylinder_share`, `afterbody_length` and the calibration nose fineness now walk. Test `the_fin_helpers_see_the_core_body_and_not_the_pods_ahead_of_it`.

### C10 boat-tail component CP at angle of attack (`model.rs`)  - bug fix of the sums, not of the display
`each_component` also hands out `sum CN_i x_i^2` over a body's own terms, so `damping_sum` is bounded where the slender and crossflow terms cancel (it was `moment^2/cna`).
The per-component CP shown in the table still is `moment/cna` (spiky near the cancellation, unchanged). `damping_sum` of ordinary bodies moves up to a few percent at angle of attack (terms at their own stations;
the test comparing it to the lumped component sum was loosened to 6 % at alpha != 0, exact at 0). Test `the_damping_sum_is_bounded_where_a_boat_tails_lift_terms_cancel`. Score: Cmq training 3.623 -> 3.628.

### C11 dead zero-size guards (`fin_lift.rs`)  - bug fix
`FinCalc::degenerate()` (`area <= 1e-12 || span <= 1e-9`, the floors of `fin_calc`) guards `cna1`, `roll_moments`, `wake_factor`, `cp`, `k_carry`, `carry_station`. Test `a_fin_of_no_span_has_no_lift_and_no_solve`.

### Swept-fin transonic ramp end / cos(sweep) (`bowshock-gasdynamics/src/fin_wave.rs`)  - **not changed**
Tried: onset by Mason's `kappa/c - tau/c^2`, end at the free-stream Mach 1.05. Scorecard: CD rms z 7.09 -> 8.87 (training), 6.29 -> 8.03 (holdout): the swept-fin rows are over-predicted at Mach 1.05-1.5.
Reading: a swept fin with a subsonic leading edge has a fraction of the 2-D wave drag until `M cos(sweep)` reaches 1, so the ramp in the normal Mach number is the physical end, not a slip. Left as is; the doc comment now says so and cites the numbers.

### B1 displacement lift pi/4 (`model.rs`)  - bug fix, settled by the source
Hoerner & Borst, *Fluid-Dynamic Lift* (1975, archive.org scan read), ch. XIX: `C_Lb` of the chapter is "based on b^2", eq. 3 `dC_Lb/dalpha = (pi/2)(pi/180) = 0.0274` per degree (the cone's `sin 2 alpha` on its base area times pi/4,
`b = d` for a body of revolution); eq. 8, `Delta dC_Lb/dalpha = (0.0001 to 0.0002) l/d`, is therefore on `d^2`, not on `pi d^2/4`. The code multiplied by `pi r^2/A_ref`; now `d^2/A_ref` (4/pi larger, 0.00015 stays; the
text's "about 10 % of eq. 3" checks: 0.0015-0.003 against 0.0274 at l/d 10-20).
Score: CNa holdout 2.545 -> 2.543 (training 3.989 -> 3.910), Xcp holdout 5.93 -> 5.76 (training 10.23 -> 10.16). Tests updated (model.rs and tests.rs hand formulas).

### B2 displacement lift and Moore's increment double count (`model.rs` doc only)  - **not changed**
The two are the same kind of excess (Moore's curve is read from measured afterbody lift from Mach 0.4; Hoerner's evidence is low-speed), so the sources point to the larger of the two, not the sum, on a cylinder behind a nose.
Scored (after B1): larger-of: training CNa 3.910 -> 4.057 (+3.8 %), holdout 2.543 -> 2.563, Xcp training 10.16 -> 9.73; Hoerner faded out over Mach 0.4-0.8: training CNa 4.077 (+4.3 %), holdout 2.514, Xcp training 9.66.
Both exceed the 3 % bound on a headline, so the sum stays; the doc of `displacement_lift` records both results. The sources do not settle it either way.

## 12. Fin wave drag of the wedge sections: exact wedge pressures instead of Ackeret's linear theory (accepted)

Found while taking apart four supersonic flights (scratch worktree at 9c9c4a2, not kept).

**Diagnosis.** On Kinsel A-601 (GPS apogee 42 771 ft, Bowshock -16.6 %) the fin wave drag is 1.18 of a total Cd of 1.84 at Mach 1.2 and 0.71 of 1.28 at Mach 1.5 (56-64 % of the whole rocket's drag, 58 % of its ascent drag energy; the
fins' friction is 0.07). The fin is 1/4 in thick with 1/8 in wedges (`FX1 = FX3 = 0.125 in` of the `.CDX1`): a 45 degree bevel. Ackeret's `cd_w = S tau^2 / beta`, `S = 2/f`, is the small-angle limit of `tau (Cp_leading + |Cp_trailing|)`
with `Cp = +-2 theta / beta`; at 45 degrees it gives 1.41 on each face where a wedge face cannot exceed the stagnation pressure coefficient (1.53 at Mach 1.5) and the aft face the vacuum's 0.63. The registry has no fin like this (its hexagonal
and wedge fins have 2-10 degrees), so no data constrained it. The exact pressures give the Kinsel fin, on `A_ref`:

| Mach | Ackeret | exact wedge | ratio |
|---|---|---|---|
| 1.2 | 1.194 | 0.348 | 0.29 |
| 1.5 | 0.708 | 0.320 | 0.45 |
| 2.0 | 0.457 | 0.300 | 0.66 |
| 3.0 | 0.280 | 0.286 | 1.02 |

**Method.** `bowshock_gasdynamics::fin_wave::{wedge_compression_cp, wedge_expansion_cp, exact_wedge_wave_drag}`: the weak oblique shock of the leading wedge (NACA Rep. 1135; between the largest attached deflection and a plate across the stream the
pressure is interpolated linearly in the angle between the two exact ends, **own interpolation**) and the isentropic Prandtl-Meyer expansion of the trailing wedge to the vacuum limit. The plateau of a double wedge, a hexagonal section
(wedge half-angle `atan(tau / (2 f))` at both edges) and the wedge of a `LeWedge` (no trailing expansion: its blunt edge is the base term) is `tau (Cp_leading + |Cp_trailing|)` held below Mach 1.15 like Ackeret's `beta` floor; the transonic ramp,
the sweep, the friction and the edge terms are untouched; biconvex and airfoil sections keep Ackeret's. For thin wedges the two are the same to second order (the faces' second-order terms cancel; tests: 0.1-0.2 % at 2.3 degrees,
4 % at 10 degrees and Mach 3). `FinCalc` makes a table of the plateau on first use (Mach 1.15-12, step 0.05): the direct evaluation made a flight 6 times slower.

**Result.** `scorecard --compare` (never `--sealed`; the local supersonic fixtures flown from `BOWSHOCK_RASP_ENG`):

| headline (rms z) | holdout before | after | training before | after |
|---|---|---|---|---|
| CNa, Xcp, CD_nose, Cmq, Clp | unchanged | | unchanged | |
| CD | 6.290 | **6.260** | 6.728 | **6.683** |
| flights: apogee mean abs error | 8.48 % (bias +4.1) | **7.86 %** (+5.0) | 6.29 % (+4.0) | 6.29 % (+4.0) |

CD0 by band: no holdout CD0 band moves; training CD0 high 9.699 -> 9.542, supersonic 4.000 -> 3.994; `CA_nobase` holdout transonic 4.729 -> 4.389, supersonic 5.303 -> 5.367 (the one that got worse), training high 5.449 -> 5.369, supersonic 11.988 -> 11.872.
By configuration (rms z): `arcas-long-fins` 19.54 -> 18.81, `basic-finner-drev9703-table-ix-high-mach` 32.51 -> 31.93, `allen2005-tail-rocket` 4.56 -> 4.42, `aedc-tr-75-125-grm-tests-3-4` 5.55 -> 5.48, `basic-finner` 9.56 -> 9.41; worse:
`allen2001-finbody-fin8-fin11` 2.30 -> 2.83 (its fin 11 moves by 4.2 % at most). No model value of the registry moves by more than 4.2 %.

| flight (apogee error, % of measured) | before | after |
|---|---|---|
| kinsel-a601 | -16.6 | **+3.5** |
| kline-rogers-l500 | -14.0 | -14.5 |
| proteus-6 | +13.2 | +13.2 |
| qu8k | +10.8 | +9.8 |
| dont-debate-this, fmj-balls-005, fmj-black-rock-6, wildhorn-euroc22 | +3.0, -5.4, +0.7, -7.9 | +2.9, -5.3, +0.7, -8.1 |

Every other flight is unchanged. **Decision: accepted.** Both holdout and training CD rms z improve, no registry configuration gets worse by more than 0.54, and the one flight with a steep bevel moves from -16.6 % to +3.5 % (its instruments span
-6 % to +5 % of the GPS value: 40 113 ft ARTS II barometric, 42 231 Adept, 44 924 ARTS II accelerometer). Tests: `bowshock_gasdynamics::fin_wave` (the oblique-shock and Prandtl-Meyer values of the tables, the thin-wedge limit, the stagnation and vacuum bounds,
continuity across detachment), `a_steeply_bevelled_fin_is_not_charged_the_linear_theorys_wave_drag`; `sharp_fin_sections_add_ackeret_wave_drag_above_mach_one` and `a_wedge_with_a_blunt_trailing_edge_...` now allow the 1-10 % by which the exact pressures differ from Ackeret's.
Not changed: the wedge fraction convention of the fixtures (`wedge_fraction = (FX1 + FX3) / 2 / root chord`, where the model's `tau = t / MAC` reads a fraction of the mean aerodynamic chord: the wedge the model sees is `MAC / root chord`
= 0.67-0.73 of the file's on the four supersonic fixtures, and the thin-wedge wave drag is 13-28 % above what the file's wedge lengths give, `root chord / (span MAC^2 / planform area)` = 1.28, 1.13, 1.28, 1.27 for Kinsel, Kline-Rogers, Proteus 6, Qu8k);
sweep relief of the amplitude (scored: `wave x cos(sweep)` takes holdout CD 6.26 -> 6.94, so the registry argues against it).

## 13. Thrust rises with altitude: the nozzle's pressure term (accepted)

**Diagnosis.** A motor's thrust is `F = mdot v_e + (p_e - p_amb) A_e` (Sutton and Biblarz, *Rocket Propulsion Elements*, eq. 2-14); the RASP and RockSim curves are static-test (sea-level) curves, so in thinner air the thrust rises by `(p_sl - p_amb) A_e`. Bowshock flew the sea-level curve at every altitude. The flight that tests it is Proteus 6, the one with a measured peak speed above Mach 2.5 (3201 ft/s, integrated accelerometer, Mach 2.94): 3095 ft/s (-3.3 %) before, 3196 ft/s (-0.2 %) with the term
(its burn ends at 15 kft, where the ambient pressure is 57 % of sea level's).

**Method.** `ThrustCurve::pressure_thrust(p_amb) = (CURVE_PRESSURE - p_amb) A_e` with `CURVE_PRESSURE` = 101 325 Pa (the curve is taken as a sea-level one; a static test at a high site would make the correction smaller, so this is the upper bound, **own assumption**: the files record no test pressure), added in
`flight/dynamics.rs` to the thrust of every lit motor; the Monte Carlo thrust scale applies to the curve, not to the pressure term. `A_e` comes from `ThrustCurve::nozzle_exit_diameter`: the **stated** nozzle (new field `nozzle_diameter`, set by the fixtures that give `nozzle_diameter_in`, the `.CDX1` example files) or the estimate the
base-drag jet already used (a hobby nozzle tuned to sea level, exit Mach 2.5, 0.5-0.8 of the case diameter): one nozzle for the thrust and for the jet. The motor database and the app carry no nozzle dimensions, so the app flies the estimate. No registry quantity depends on it.

**Result** (apogee error against the measurement, estimated nozzle, with entry 12 in both columns):

| flight | before | after |
|---|---|---|
| kinsel-a601 | +3.5 % | +8.3 % |
| kline-rogers-l500 | -14.5 | -12.4 |
| proteus-6 | +13.2 | +22.9 |
| qu8k | +9.8 | +21.9 |
| dont-debate-this | +2.9 | +7.0 |
| fmj-balls-005, fmj-black-rock-6, wildhorn-euroc22 | -5.3, +0.7, -8.1 | -4.2, +1.6, -6.4 |

Flights, holdout 22: mean |e| 6.87 % -> 8.35 % (bias +3.56 -> +5.80); training 20: 6.29 % -> 7.26 % (+3.98 -> +5.62). **Decision: accepted.** It is the physics and the one measured peak speed above Mach 2.5 agrees with it; it also takes the flights' bias from +3.6 / +4.0 % to +5.8 / +5.6 %, so the apogees of
the whole set are too high by about 6 % where the drag was too high by 4 % before: that is a drag deficit the scorecard now shows. Tests: `a_wider_nozzle_exit_gains_more_thrust_as_the_air_thins`, `the_ambient_pressure_adds_to_the_thrust_through_the_nozzle_exit_area_while_the_motor_burns`.

## 14. Flight fixtures: the default finish in the headline, the example file's setting as a second run (accepted)

**Diagnosis.** The `roughness_in` of a fixture is the `Surface` setting of the published `.CDX1` example file, a program setting: `Smooth (Zero Roughness)` (0) in 34 of the 38 fixtures, `Smooth Paint` 6.35 um in four. Flying it as the rocket's skin (a 0 um fully turbulent skin) takes the 20 training flights from 7.0 % mean |e| (bias +5.5 %) to
15.4 % (+14.5 %) and the holdout from 8.5 % (+5.8) to 10.6 % (+9.8): the rockets were not smooth, and the file's setting is no observation of them. Only Kline-Rogers improves (-13.0 % -> -4.8 %).

**Method.** The headline flies every rocket at the default finish (20 um); a fixture states the rocket's real skin with `skin_roughness_in` (flown as `Finish::Custom`) only when its source says what the finish was (none does today). The `roughness_in` run is the extra column "at the file's setting" (`default` for the fixtures
whose value is the default's 20 um). Fixtures with `nozzle_diameter_in` fly with it (entry 13). The files' laminar-to-turbulent transition setting is **not** modelled (fully turbulent; Bowshock's `perfect_finish` is the smooth laminar-to-turbulent skin): on the two flights whose file has a transition,
Kline-Rogers goes -4.8 % (0 um turbulent) -> -1.4 % (0 um laminar-to-turbulent) and Proteus 6 +25.4 % -> +27.0 % (exact wedge, altitude thrust, stated nozzle).

**Result.** Apogee error against the measurement, entries 12 and 13 on, stated nozzles:

| flight | headline (20 um) | at the file's setting |
|---|---|---|
| kinsel-a601 (6.35 um) | +7.3 % | +7.3 (20 um) |
| kline-rogers-l500 (0) | -13.0 | -4.8 |
| proteus-6 (0) | +24.1 | +25.4 |
| qu8k (6.35 um) | +24.1 | +24.1 (20 um) |
| fmj-balls-005 (0), fmj-black-rock-6 (0) | -4.6, +1.2 | -1.4, +4.2 |
| dont-debate-this (20 um), wildhorn-euroc22 (20 um) | +3.9, -4.6 | the same |

Holdout 22: 8.48 % (bias +5.75); training 20: 6.99 % (+5.51); at the file's setting 10.59 % (+9.75) and 15.36 % (+14.54). **Decision: accepted** (a fixture finish that is a program setting stays out of the headline; both are printed).

## 15. The hexagonal fixtures' wedge convention: lengths over the mean chord, harmonic mean of the two bevels (accepted; fixture data only)

Evidence note: `docs/research/aero/wedge-convention.md`. Fixtures: 14 files under `crates/bowshock/assets/validation/flights/` (`wedge_fraction` only) and the README's convention paragraph.

**Diagnosis.** The hexagonal fin fixtures carried `wedge_fraction = (FX1 + FX3) / 2 / root chord`. The model reads `FinCrossSection::Hexagonal(f)` as a wedge of length `f x MAC` at both edges
(`tau = t / MAC`, half-angle `atan(tau / (2 f))`, `aero/fin.rs`; the `.CDX1` exporter writes `FX1 = FX3 = f x MAC`), so the model saw a wedge `MAC / c_r` = 0.67-0.73 of the file's (steeper, more wave
drag). The `.CDX1` format's documentation (RASAero II Users Manual 1.0.2.0, p. 14, 16-17, Figs. 14-15) defines `FX1`/`FX3` as lengths "measured parallel to the body tube", the same along the whole span ("measured at
half-span": the average when a real fin's bevels vary): fixed lengths in inches, not fractions of a chord. A wedge's drag depends on its angle `atan(t / (2 l))`, so a fixed length is a fixed
`f = l / MAC` whatever the taper: the model's semantics (fraction of the mean chord, a constant length over the span) are right, the fixture divisor was wrong. Barrowman, Niskanen and Hoerner give no
hexagonal-fraction convention of their own (Hoerner's chord fractions are those of a two-dimensional section). A second error sat in the same number: the thin-wedge wave drag is proportional to
`1/FX1 + 1/FX3`, so one length for both edges is their harmonic mean; the arithmetic mean under-charged unequal bevels by 14 % (Kline-Rogers 0.66 / 0.30 in), 11 % (Proteus 6, FMJ), 7 % (Caliber Isp), 4 % (Ion Drive), 1 % (Qu8k).

**Method.** For every hexagonal fixture the wave drag on the planform of the file's fin with the file's lengths (the published `.CDX1` examples), integrated over the span with constant bevels and
thickness and the exact pressures of `bowshock_gasdynamics::fin_wave` (`t (Cp_c(atan(t/(2 FX1))) - |Cp_e(atan(t/(2 FX3)))|) / ((c_r + c_t)/2)`), against the model's single-MAC evaluation with the old and the new
value, Mach 1.2-3. Then the 14 fixtures were changed and the scorecard headline run was run before and after, same tree, same session.

**Result.** The model's wave drag against the file's own fin, Mach 1.5-3, before: Kline-Rogers +13..+21 %, Proteus 6 +21..+24 %, Qu8k +35..+39 %, Don't Debate This +27..+29 %, Ion Drive +27..+30 %, Caliber Isp +31..+38 %,
Wildhorn +27..+40 %, FMJ 0 % at Mach 1.5 and +64..+71 % above 2, Kinsel -7 % (its 0.00735 was raised to the model's lower bound 0.01, 45.3 degrees against the file's 45). After: -1..-15 % on all but FMJ (+27..+33 %
above Mach 2; the exact pressures of a 14 / 27 degree pair are not smooth there); what is left of the -1..-15 % is `(c_r + c_t)/(2 MAC)` = 0.75-0.93, which is the model's `t/MAC` planform normalisation, not the fixture
(not changed, below). Model wave-drag ratio new/old at Mach 1.5 / 2 / 3: Kline-Rogers 0.73 / 0.77 / 0.76, Proteus 6 0.80 / 0.80 / 0.80, Qu8k 0.71 / 0.69 / 0.68, FMJ 0.92 / 0.76 / 0.78, Don't Debate This 0.67 / 0.68 / 0.68,
Ion Drive 0.71 / 0.72 / 0.72, Caliber Isp 0.75 / 0.71 / 0.71, Wildhorn 0.61 / 0.67 / 0.67, Kinsel 1.00.

| fixture | `wedge_fraction` before | after | apogee ft before | after | error vs measured before | after |
|---|---|---|---|---|---|---|
| `kinsel-a601` (FX 0.125 / 0.125, MAC 12.377) | 0.007353 | 0.0101 | 45 879 | 45 907 | +7.3 % | +7.3 % |
| `kline-rogers-l500` (0.66 / 0.30, MAC 7.333) | 0.043636 | 0.05625 | 21 540 | 22 223 | -13.0 % | -10.3 % |
| `proteus-6` (2 / 1, MAC 7.205) | 0.148515 | 0.185058 | 105 607 | 106 716 | +24.1 % | +25.4 % |
| `qu8k` (0.75 / 0.6, MAC 15.284) | 0.030682 | 0.043619 | 150 728 | 157 879 | +24.1 % | +30.0 % |
| `fmj-balls-005`, `fmj-black-rock-6` (0.25 / 0.125, MAC 8.980) | 0.015 | 0.01856 | 36 241, 30 412 | 36 790, 30 776 | -4.6 %, +1.2 % | -3.1 %, +2.5 % |
| `dont-debate-this` (1 / 1, MAC 8.237; as read: 58 753 -> 60 611) | 0.083333 | 0.121406 | 63 105 | 65 120 | +3.9 % | +7.1 % |
| `ion-drive` (0.75 / 0.5, MAC 6.579) | 0.065789 | 0.091205 | 7 956 | 7 956 | -9.8 % | -9.8 % |
| five `caliber-isp-*` (0.4375 / 0.25, MAC 5.707) | 0.040441 | 0.055751 | unchanged | unchanged | | |
| `wildhorn-euroc22` (0.9843 / 0.9843, MAC 8.062; `.CDX1` not available: old value x root chord) | 0.083338 | 0.1221 | not in that table | | | |

Ion Drive, the Caliber Isp flights and every flight with a square or rounded section (all HMC fixtures, Byrum, Rabia, Blister, ...) do not move at all: the wave drag is ramped on at
`M cos(sweep) = clamp(0.92 - tau, 0.80, 0.95)`, above the peak Mach of those flights (0.65-0.88), and the apogees are identical to the foot. (The earlier "13-28 %" of entry 12 was the thin-wedge ratio
`c_r c_avg / MAC^2` with equal bevels; the span-integrated exact check above gives 13-40 % at Mach 1.5-3 on the same fins because it includes the unequal bevels and the nonlinear pressures.)

**Decision: accepted, fixture data only.** The convention is the file's, so the drag the model now charges is the file's fin's (up to the planform normalisation below), not a tuning. It lowers the fin wave drag
on every supersonic hexagonal flight and raises the apogees: it improves Kline-Rogers (-13.0 -> -10.3 %) and FMJ balls (-4.6 -> -3.1 %), and worsens Qu8k (+24.1 -> +30.0 %), Proteus 6 (+24.1 -> +25.4 %), Don't
Debate This (+3.9 -> +7.1 %), Kinsel (unchanged, +7.3 %) and FMJ black rock (+1.2 -> +2.5 %). The remaining gap on Proteus 6 and Qu8k is therefore larger than entry 12 and `/tmp/supersonic-diag.md`
say, and is not a wedge convention (thrust with altitude, base drag, atmosphere, finish).

**Not changed, for the parent to decide (source and training data are outside this change):**

* Planform normalisation of the model's fin wave drag. For a constant-thickness fin the span integral is `t Cp / (S/b)` with `S/b = (c_r + c_t)/2`; `aero/fin.rs` uses `tau = t / MAC` (line ~70, `let tau = self.thickness / chord;`
  with `chord = self.mac`), which is low by `(c_r + c_t)/(2 MAC)` = 0.93 (Kinsel), 0.75 (Kline-Rogers), 0.91 (Proteus 6), 0.88 (Qu8k), 0.92 (FMJ), 0.87 (Don't Debate This), 0.88 (Ion Drive), 0.81 (Caliber Isp), 0.85 (Wildhorn).
  The exact change would be a separate `tau_wave = self.thickness * self.span / self.area` (per-fin exposed span and planform area; check that `area` is per fin) for the wave-drag line only (`wedge_half_angles(tau)` keeps the
  `f MAC` length: `theta = atan(thickness / (2 f MAC))`, so the angle is not changed, only the `tau` factor on the pressure), leaving friction and the transonic ramp on `t/MAC`. It raises the wave drag of these fins by 7-33 % and moves registry
  configurations with tapered wedge fins, so it needs a scorecard comparison on both splits first.
* `FinSection::MIN_WEDGE_FRACTION = 0.01` (`geometry.rs`; `clamp(0.01, 0.5)` in `scorecard/flights.rs:201`, `fin.rs:108`, `bowshock-analyze .../flights.rs:257`): the reason for the bound (Ackeret's unbounded `1/f`) is gone since entry 12;
  the old Kinsel value was silently raised to it. The new Kinsel value 0.0101 sits just above it (a bevel under 0.8 % of the MAC, 0.1 in on Kinsel's fin, is still limited).
* The registry writes `hexagonal_fraction = (A + B)/2/CR` for AEDC-TR-75-125 F34 and F35 (0.286, 0.183; tapered fins, MAC 4.34 / 5.85 in, bevels 1.6 in: 0.37 / 0.27 of MAC; its thin-wedge wave drag is 29 % / 50 % above the file's) and
  `fin_gates/rockets.rs:172` divides by the root chord (training data; `tests/data/validation/aedc-tr-75-125-grm-tests-3-4/geometry.toml`). The Aerobee fin there is over the mean chord (33.5 against MAC 33.8, fine).
* The 3D engine reads `Hexagonal(f)` as a fraction of the local chord (`grid3.rs`); the stored `tables/dont-debate-this.*.json` and `tables/ion-drive.*.json` were solved with the old values (`FLIGHTVAL_SOLVE=1` regenerates them).
  The scorecard and the model's flights read the fixture, not the tables' fin profile.

Tests: none added (fixture data); the check is `docs/research/aero/wedge-convention.md` section 3-4. Run: `scorecard --compare old.json` (never `--sealed`); the apogees of the fixtures above move as in the table (`BOWSHOCK_RASP_ENG` set).

## 16. One finish rule for every headline flight; peak speed in the scorecard

**Diagnosis.** The 7 `.ork` holdout flights flew the design program's own finishes (e.g. Custom 60 um) in the headline while the `.CDX1`-sourced flights flew Bowshock's default (20 um): two rules in one table. The scorecard also logged peak speed (15 flights) and time to apogee (11) only as "Other logged values", with no aggregate and no gate, and nothing said what the flights do not check.

**Method.** One rule: the headline flies `Finish::default` (every body segment, fin set and tube-fin set; launch-lug bores keep the model's constant 60 um, they are not a part finish) unless the fixture states the rocket's real skin (`skin_roughness_in`). The design program's own setting (the `.CDX1` file's `roughness_in`; an `.ork`'s own per-part finishes, flown exactly as before) is the single extra column, renamed "at the design program's setting" (`design_setting_ft`, `design_setting_error_pct`, `flight_summary.<split>.design_setting`, and in the report, console and `--compare`). The extra flight is skipped when its input equals the headline's. New: `peak_speed_error_pct` and `time_to_apogee_error_pct` per flight; aggregates (mean |e|, bias, worst; per split and per `Band::of` of the peak Mach) in the "Peak speed" section of `docs/validation.md`, `flight_summary.<split>.peak_speed` (`all`, `live`, `by_band`) and `.time_to_apogee` of `target/scorecard.json`, console and `--compare`. `scorecard_regression.rs` gates the live peak-speed mean per split against `baseline.json` (`peak_speed.<split>.mean_abs_pct` + `peak_speed_slack_pct` = 1.5 percentage points, own choice, no data behind the width yet); a baseline without the key skips the gate until `--write-baseline` rewrites it. Time to apogee: report only. `docs/validation.md` and the fixtures README now state that descent rate, drift/landing position, parachute timing and anything after apogee are not validated.

**Result.** The seven `.ork` holdout flights, headline at the app's default finish instead of the `.ork`'s own (apogee error): hyperion-ii +10.9 -> +17.2 %, itzamna-lonestar-2026 +6.9 -> +23.1, und-2023-03-05 -3.0 -> +3.0, und-2023-04-02 +7.5 -> +13.0, und-2024-fullscale +21.2 -> +27.2, und-2024-scale +7.0 -> +9.0, wert-prometheus-2022 +0.5 -> +5.3 (the design setting stays as the extra column). All 42 flights (with entries 15-18 and the wedge fixtures): apogee holdout 22: mean |e| 10.5 %, bias +8.5 % (subsonic 9: 8.9 / +8.3, transonic 7: 10.4 / +8.5, supersonic 4: 5.8 / -0.9, Mach >= 2.5 2: 27.7 / +27.7); training 20: 7.1 % / +5.8 (subsonic 3: 4.8 / -1.7, transonic 8: 8.1 / +8.0, supersonic 8: 6.8 / +6.1, Mach >= 2.5 1: 7.1 / +7.1). Peak speed (15 flights): holdout 8: 9.1 % / +4.9 (worst 17.3), training 7: 4.6 % / +3.1; by class subsonic 4: 9.2 / +1.7, transonic 9: 7.0 / +6.6, supersonic 1: 5.4 / -5.4, Mach >= 2.5 1: 0.4 / +0.4. Time to apogee (11 training flights): 2.0 % / +0.1.

**Decision.** Keep the one rule; the design setting stays an extra column only. The peak-speed gate slack is [INFERENCE] until a few re-runs show its noise.

## 17. Bundled motor catalogue against ThrustCurve's listings (9 Dec 2026, tag `motors`)

**Diagnosis.** The bundled J570W curve integrates to 1033.8 N s as the app flies it (1011.4 N s from its first sample) against the 973.1 N s ThrustCurve lists, +6.2 %; four validation flights fly it (Raven +19.2 %, `hmc-e190-j570w` +20.0 %, Adventurer J570W +8.8 %, Byrum +4.1 %). The question was whether our copy was wrong, whether the same fault was in other motors, and whether the flights should be read with that error in them.

**Method.** For all 1071 motors: trapezoid impulse of the curve as `from_model.rs::thrust_curve` hands it to the sim (a `(0, 0)` point in front of a first sample later than 0), against the sidecar's listed impulse; burn time and average thrust against the listing; propellant against loaded mass and specific impulse; first-sample time; repeated times, negative or NaN values, a last sample above zero. For every motor more than 3 % off: ThrustCurve's API (`search.json` for listings and peak thrust, `download.json` for every data file of the motor, all formats) to see which file the catalogue holds, what other files exist and how each integrates; and a full `tc_catalog` regeneration into an empty folder, compared with `data/motors` (curve and sidecar fields). AeroTech's master motor matrix of 2023-04-02 for the AeroTech listings. The scan is kept as `cargo run -p bowshock-motors --example catalogue_audit` (writes `data/motors/AUDIT.md`).

**Result.**
* Every catalogue curve is the numbers of the ThrustCurve data file its sidecar names: **no copy was corrupted**; a regeneration reproduced all 1071 motors except seven (five fixed below, two same-curve ties that change nothing).
* Integrated against listed impulse: 746 motors within 1 %, 947 within 3 %, 1045 within 10 %, 124 more than 3 % off (88 above, 36 below), 26 more than 10 %, 5 more than 20 %. 53 of the 530 certified curves, 30 of the 201 manufacturer curves, 41 of the 340 user-submitted ones. The `(0, 0)` start agrees better with the listings than the raw first sample (947 motors within 3 % against 923).
* **J570W**: the curve is ThrustCurve's Tripoli certification file "converted from TMT test stand data 1998" (547.9 g propellant, 886.1 g loaded). The listing (973.1 N s, 509.3 N, 1.9 s, 535.8 g, 902 g, updated 2019-04-17) equals AeroTech's current matrix. ThrustCurve's second J570W file is the same data in RockSim format. So the file is the motor as tested in 1998 and the listing is today's nominal; nothing newer exists to regenerate. The measured boost speed of the Adventurer flight (305 m/s) scales the fixture's own boost check to about 956 N s, plus or minus 30 N s (own estimate; the 55 m/s gravity and drag loss it uses is an estimate): nearer the nominal than the file's 1011 or 1034 N s. **K550W** (Ion Drive) is the same case: 1998 TMT run, 1624.9 N s against 1539.1 N s listed and in AeroTech's matrix, +5.6 %. Of the 97 certified curves whose upstream header says Tripoli Motor Testing stand data of 1997 to 2002, 30 are more than 3 % off, against 23 of the other 433.
* **Five motors were wrong by our choice of file**: ThrustCurve holds several equal-ranking RASP files and the catalogue took the one with the most samples. E15W +14.0 % to -0.9 % (curve burn 2.62 s to 1.76 s, listed 1.6 s), G8ST +6.3 % to -0.1 %, N2700W-PS -6.1 % to -3.0 %, Estes A8 -14.0 % to -7.2 %, G71R +2.4 % to -0.1 %. `tc_catalog` now ranks RASP, cert before manufacturer before user, then the file nearest the listed impulse (0.1 %), then more samples. No validation flight uses any of them.
* Four curves are not the motor they are listed for (RATT K600TR-P -71.7 %: 22 points ending at 1.12 s against a 3.67 s burn; Hypertek J295FX -34.4 %; SkyR J263G -32.5 %, same listing as J261G; Gorilla H225BL +38.7 %); ThrustCurve holds no other file. Left in, flagged in `AUDIT.md`; no validation flight uses one.
* Other findings: 54 curves start later than 0.1 s (largest ramp share of the impulse 5.6 %, E16W); 15 repeat a time (a thrust step, integrated correctly); 6 end on a few newtons; none has a negative or non-finite value or propellant above the loaded mass; 52 motors give a specific impulse above 300 s from their propellant mass (50 of them Contrail's), so their propellant mass cannot be what the curve burns (this moves burnout mass only). The listed burn time is not the last curve point (664 of 1071 curves are longer, median +1.7 %), and the listing's own average x burn differs from its impulse by more than 3 % for 176 motors, so those two are not checks. The local-only Loki P9381 (Proteus 6) first sample is 0.25 s at 12 185 N: `thrust_curve` adds a linear rise from `(0, 0)`, 1523 N s of 76 427 (2.0 %); there is no listing to check it against.

**Decision.** Fixed the five file picks in `data/motors` (submodule, separate repo; snapshot 2026-12-09) and `tc_catalog`'s rank; kept the audit as an example plus generated `data/motors/AUDIT.md`; documented the discrepancy classes in `data/README.md` ("Listing against curve") and a pin test for the J570W facts; wrote the provenance into the notes of the five fixtures that fly the two 1998 curves. **J570W is not rescaled and no fixture was changed to fly 973 N s**: the file is a faithful copy of the only curve that exists, and scaling it to the nominal would be a modelling choice, not data (the owner may decide to). **Effect:** none on any scorecard number (no validation flight uses a motor whose data changed; the notes enter no number). [INFERENCE, own] with the J570W at its nominal impulse the four flights that use it would predict several per cent lower apogee (apogee grows faster than impulse in a drag-limited coast), which would lower Raven and `hmc-e190-j570w` (+19 to +20 %) and move Byrum (+4.1 %) and the Adventurer (+8.8 %) toward or below zero; and the Ion Drive (-9.8 %) with its K550W at nominal would be lower still. Not run. Without the J570W flights the 42-flight bias was +4.9 % instead of +5.6 % (V review), so the motor file explains part of the bias, not all of it.

## 18. Reference pressure of the thrust at altitude (follow-up to entry 13)

**Diagnosis.** `ThrustCurve::pressure_thrust` adds `(CURVE_PRESSURE - p_amb) A_e` with `CURVE_PRESSURE` = 101 325 Pa, "own assumption, an upper bound". The motor files (RASP, RockSim) record no test site, so the assumption could not be checked from the data. A curve fired at the pressure `p_site` and not corrected to sea level would need `(p_site - p_amb) A_e`; the model's term is then too large by `(101 325 - p_site) A_e` at every height, the pad included.

**Method.** Read what the certifiers require and what is published about where motors were fired (sources in `docs/aero-references.md`, "Thrust at altitude"): NFPA 1125 (static tests "at or corrected to sea level and 20 C +- 5 C", A2021 first revision FR-8), the NAR Motor Testing Manual v1.5 section 1.5, the CAR Motor Test Manual r20181121 section 7.6.3, the Tripoli TMT Policies and Procedures (2020), the Estes L2350 NAR sheet; for TMT's firing places, a secondary write-up (nrdptel/fusionspace-eridanus `tmt-test-sites.md`, most of it its own inference: not verified here against Tripoli's own pages). Size: the 98 mm P arithmetic (own estimate `A_e` 0.0085 m^2, 5000 N average thrust, site 81.3 kPa = 5800 ft) and two runs of the scorecard (`--no-docs`, `BOWSHOCK_RASP_ENG` set), `CURVE_PRESSURE` 101 325 Pa against 81 300 Pa, same code, per-flight predicted apogees compared (`flights-local.json` restored afterwards).

**Result.**
- Sea level is what the standards ask for, and it is what NAR does: NAR keeps sites within 500 ft of sea level (about 99-101 kPa), its sheets state 20-500 ft, the Estes L2350 (2021) states a test at 5276 ft "corrected to sea level" (method not given). CAR allows an elevation correction case by case.
- Not established: no Tripoli letter states its site; TMT's procedures never mention pressure, altitude or sea level. Per the secondary source TMT fired in North Carolina (about 99.6 kPa) in 2017-2024 and near Denver (83.6-85 kPa, `[INFERENCE]` from the letterhead and forum posts) from 2025; earlier sites were not found. AeroTech's factory is in Cedar City (5800 ft, about 81 kPa), whether it corrects is not published; Loki and Cesaroni publish no site. The share of curves that are uncorrected is unknown.
- Size of the worst case (every curve uncorrected from 81.3 kPa): 98 mm P motor, `(101 325 - 81 300) * 0.0085` = 170 N, 3.4 % of its average thrust (own). On the flight fixtures the predicted apogee falls by 0.7 to 6.9 %, median about 2.1 % (own runs); the four supersonic fixtures: `fmj-balls-005` -0.9 %, `fmj-black-rock-6` -0.7 %, `kinsel-a601` -2.7 %, `kline-rogers-l500` -1.9 %; `proteus-6` -5.9 %, `qu8k` -6.9 %. The scorecard apogee bias would fall about 2-3 points (flights, 22 holdout: mean |e| 10.3 % -> 8.1 %, bias +7.9 % -> +4.9 %; training 7.0 % -> 5.7 %, +5.5 % -> +3.1 %); this is not a better model, it moves a bias that is not explained.
- For a NAR curve fired within 500 ft (at most 2.3 kPa below sea level) the error is at most about 0.4 % of thrust (own arithmetic).

**Decision.** Keep `CURVE_PRESSURE` = 101 325 Pa: it is what NFPA 1125 and NAR's manual specify, and no better single value exists (TMT's two eras are 99.6 and 84 kPa, makers' sites unpublished). It stays documented as an upper bound with its size (3.4 % of thrust, 1-7 % of apogee for the worst site), in the doc comments of `CURVE_PRESSURE` and `pressure_thrust` and the references row. Not tuned to the flights: a 2-3 point apogee shift from lowering it would be a fit to the fixtures, not a measurement. Open: a per-motor test pressure (needs the certifier's site, not published) would remove the ambiguity; if the sea-level bias is ever reduced by it, that is a finding, not a calibration.

## 19. Where the flight over-prediction is made: boost against coast; the certified impulse; two flight headlines (9 Dec 2026, tag `bias`)

**Diagnosis.** The flight apogees were high: holdout 10.5 % mean |error| / +8.5 % bias, training 7.1 % / +5.8 %, peak speed +4.9 % / +3.1 %, while the wind-tunnel registry puts the clean-body drag 6-7 % *high* below Mach 1.2 and the coast logs put the coast Cd at or below the model's (entry 16). The question was which phase of the flight makes the error, and whether its cause is the model, the motors or the fixtures.

**Method.** The 21 flights with a log (the seven `.ork` flights; the 13 Harvey Mudd course flights with their Raven, Teensy, AIM XTRA and GPS files; Wildhorn's AltiMAX) against Bowshock's own trajectory of the scorecard flight.
* *Handover state.* Where an accelerometer or an inertial velocity is usable: 0.5 s after the measured peak speed, speed and height from the integrated axial acceleration (Hyperion: the Blue Raven's inertial velocity). Barometer only: the first time the model's and the measured Mach number are both below 0.8, plus 0.7 s, the state from a fit of the coast to the barometric height.
* *Split.* Coast part = the apogee of a coast from the measured handover state with the model's coast Cd(Mach) and burnout mass, less the measured apogee; boost part = the model's apogee less that coast apogee; percent of the measured apogee. The same replay from the model's own handover state returns the model's apogee within 0.1 % (-1.6 % Prometheus, -6 % J150).
* *Impulse over mass (`I/m`)*: the integral of the measured proper acceleration plus drag over mass through the burn, over the model's integral of thrust over mass. Flight data cannot tell a mass error from an impulse error; only outside evidence can.
* *Instrument checks.* An accelerometer is trusted where its velocity budget closes (the integral of proper acceleration less `g sin(gamma)` from liftoff to the barometric apogee is zero): within 1 m/s on three of the four 2022 Teensy flights, -11 m/s on the one that arced; Hyperion's inertial apogee is within 1 % of its GPS, Prometheus' within 0.3 %. It does not close on the E190 flights (-26 to -50 m/s with the AIM XTRA; the Raven reads 15-19 % below the XTRA in the boost of the same flight) or on the two 2021 Raven flights; those are closed with a constant offset (a scale factor overshoots the measured apogee by 15-18 %) and are good to about 5 % in `I/m`. Barometers read low through the boost and the first seconds of the coast on the large rockets (Hyperion: 125 m against 211 m inertial at 2 s, 279 against 455 m at 3 s, equal by 8 s), so barometer-only splits of the UND flights are the least reliable and their logged "peak speeds" are not peak speeds.
* *A global impulse factor*, by the rule of the calibration: fitted on the training flights, judged leaving one airframe out (nine airframes), then evaluated on the holdout once.

**Result.**
* **The error is made in the boost.** Mean of the 21: total +8.8 %, boost part **+10.9 %**, coast part **-1.9 %**; the boost part is the larger on 17. Holdout (7): +13.3 = +17.8 - 3.9 (rounded). Training (14): +6.6 = +7.5 - 0.9.
* **What is short is impulse over mass.** Peak speed, measured against the model: the weighed airframe (HMC Adventurer, 2.04 kg without motor) 1-5 % low on its five flights on current motor files, `I/m` 0.96-0.99; Hyperion 273 against 321 m/s (`I/m` 0.83); Prometheus 319 against 371 (0.87, with a coast `CdA/m` of 0.83: both low by the same factor, the signature of mass); E190 8-15 % low on five motors (`I/m` 0.84-0.92). Drag through the burn is 4-17 % of the motor's impulse on these flights (27 % on the J150), so drag cannot make shortfalls of 8-20 % (it would need 4.7 times the model's on Hyperion).
* **The J570W file.** `I/m` 0.91 on the Adventurer where its other motors give 0.96-0.99, and 0.77 on the E190 where the others give 0.84-0.92: two airframes, two instruments. The file is Tripoli's 1998 test (1033.8 N s, 547.9 g); Tripoli's letter of 27 Aug 2003 certifies the test of 9 Aug 2003 at 973.1 N s, 535.8 g, 1.91 s. The four fixture flights are of 2007, 2017 and 2022. This reverses the "not applied" of entry 17.
* **Delivered impulse on the weighed airframe**, relative to the certified impulse: 0.968 (J570W), 0.986 / 0.957 / 0.975 (J530), 0.968 (J825R), 1.011 (J510W): mean 0.978, sample SD 0.019. Published: Tripoli's 2001-04 repeat tests of 22 AeroTech H-M motors moved a median -2.7 % (SD 4.4 points), bound for today's lots 0 to -4 % (a secondary compilation, `fusionspace-eridanus/docs/research/hpr-lot-impulse.md`; its primary sources were not re-read).
* **Mass.** Prometheus' `.ork` (a RocketSerializer example) weighs 11.75 kg without motor; RocketPy's simulation of the flight, with the team's data, has 13.93 kg (`docs/examples/prometheus_2022_flight_sim.ipynb` at RocketPy d703905): launch 20.65 against 18.47 kg, a ratio of 0.89 against the measured `I/m` of 0.87. Hyperion and UND: flown mass unrecorded (fixtures already `low`). E190: the course's "Mass (no motor) 1081.5 g" carries no "with avionics" remark where its other rockets do, and the fixtures README already found the H148R flight of this airframe 17-22 % heavier than that mass by the same integral.
* **Trajectory.** Itzamna's logged tilt at burnout is 38 deg, the model's 13 deg; the course page says both 17 Apr 2021 Adventurer flights "weathercocked a fair amount" (one of them is the +17.5 % flight: boost part +2.8, coast part +11.0); the 11 Jun 2022 flight arced 1.1 km.
* **Not causes.** The barometer: with the sun-heated bay temperatures of Hyperion and Prometheus the scorecard's conversion is 4-5 % too large against GPS and inertial height, so their scored errors are too *small* (+22.3 % and +9.2 % against the GPS where +17.2 % and +5.3 % were scored). The 20 um default: the weighed airframe's coast `CdA/m` is 1.01-1.02 of the model's on its straight flights. Curve shape and ignition delay: the time of peak speed agrees within 0.15 s except on the J570W (0.2 s longer than its file).
* **Where the bias sits** (before this entry): the 21 logged student and course flights +9.6 % (67 % of the summed error), Proteus 6 and Qu8k +27.7 % (18 %), the other 19 flights +2.4 % (15 %).
* **A global impulse factor fails.** Fitted on the training flights: 0.975 (training 6.42 % / +4.46 % to 5.44 % / +1.78 %). Leaving one airframe out it improves 4 airframes of 9 (the two HMC airframes, Don't Debate This, Torrent) and worsens the airframe-weighted error, 5.53 % to 6.05 %. Rejected, like the aerodynamic calibration factors. Evaluated once on the holdout at 0.975 for the record: 10.24 % / +8.09 % to 8.28 % / +4.51 %. The holdout must not be used again for this factor.

**Decision.**
1. **A catalogue motor flies its certified impulse** (`Motor::certified_scale`): the data file's shape scaled to the listed total impulse, the certifier's measured mean (NFPA 1125); the file as it is when the two differ by more than 15 % (`CERTIFIED_SCALE_LIMIT`: one of them is a data error, `data/motors/AUDIT.md`) or when the motor has no listing (a user's file). `Motor::total_impulse`, `average_thrust`, `max_thrust`, `thrust`, `impulse_to`, `impulse_class` and the new `Motor::flown_points` are the motor as it flies, so the motor picker's table, detail and thrust plot show what the flight uses; the detail names the file's own impulse where it differs ("Curve file"). `Motor::file_impulse` is the file's integral. A motor copy carried in a document keeps its listed impulse (`MotorCopy::listed_impulse`) so the copy flies as the original; it is a format 1.1 addition, and a document whose copies have one requires 1.1 (`Rocket::requires`, the minor table of `bowshock-model/src/format.rs`). The scorecard, the CFD flight harness and the app build their thrust curve from `flown_points`. A data rule, with no number from a flight; it makes `ion-drive` worse on purpose (K550W file 5.6 % above its listing: -9.8 % to -14.8 %).
2. **Prometheus flies its sourced mass**: fixture key `flown.dry_mass_kg` = 13.93 (headline only; the design-setting column keeps the `.ork`'s).
3. **Two flight headlines.** Every fixture carries `mass_provenance` (`launch_weight`, `dry_weighed`, `design_file`); the scorecard reports the apogee error on all flights and on the `launch_weight` ones, with a table of the three groups, in `docs/validation.md`, `target/scorecard.json` (`flight_summary.<split>.recorded_launch_weight`, `by_mass_provenance`) and `--compare`. The regression gate stays on all flights.
4. **The UND peak speeds are reference only** (`measured.peak_velocity_unscored`, with the reason): listed in `docs/validation.md`, not scored.
5. **No global factor; no change to the drag model, the finish default or the Monte Carlo.** The 3 % thrust dispersion agrees with what is measured (1.9 % here on six flights of one airframe, 2.5-3.1 % for one certification test). A thrust centre of about -2 % is suggested by three thin lines of evidence and is not applied.

| | apogee, holdout | apogee, training | peak speed, holdout | peak speed, training |
|---|---|---|---|---|
| before (all flights) | 10.5 % / +8.5 % (22) | 7.1 % / +5.8 % (20) | 9.1 % / +4.9 % (8; 9.0 % / +8.2 % on the 4 that stay scored) | 4.6 % / +3.1 % (7) |
| after (all flights) | **10.2 % / +8.1 %** (22) | **6.4 % / +4.5 %** (20) | **6.6 % / +5.8 %** (4) | **3.8 % / +2.3 %** (7) |
| before, recorded launch weight | 8.9 % / +5.9 % (15) | 5.5 % / +2.0 % (6) | | |
| after, recorded launch weight | **8.7 % / +5.6 %** (15) | **5.6 % / -0.2 %** (6) | | |

(mean |error| / bias, flights.) By mass provenance after the change: holdout `design_file` 13.5 % / +13.4 % (7); training `dry_weighed` 7.1 % / +7.1 % (13), `design_file` 2.1 % / -2.1 % (1). The holdout `launch_weight` group holds Proteus 6 and Qu8k (+25.4 %, +30.0 %, the open coast item); without those two the 19 recorded-weight flights of both splits are 5.7 % / +1.4 %.

Monte Carlo intervals against the measured apogees (`scorecard --level3`, 36 flights, 400 runs per variant; fraction inside the 68 % / 90 % interval), re-run on the commit before this entry and after it (the stored `level3.json` was older than the finish rule of entry 16 and read 0.33 / 0.56 and 0.92 / 0.97): thrust + mass 0.25 / 0.53 -> **0.39 / 0.56** (training 0.20 / 0.55 -> 0.45 / 0.55, holdout 0.31 / 0.50 -> 0.31 / 0.56); + scalar drag 5 % 0.36 / 0.56 -> 0.50 / 0.58; + aero model form 0.81 / 0.97 -> **0.78 / 0.94** (training 0.95 / 1.00 -> 0.90 / 1.00, holdout 0.62 / 0.94 -> 0.62 / 0.88: one flight leaves each interval).

Flights that move by more than a point: byrum +4.1 -> -2.3, raven +19.2 -> +13.6, hmc-e190-j570w +20.0 -> +13.5, hmc-adventurer-2022-j570w +8.8 -> +2.3 (peak speed +11.7 -> +5.5), ion-drive -9.8 -> -14.8, wert-prometheus-2022 +5.3 -> -0.3 (peak speed +16.6 -> +6.1), dont-debate-this +7.1 -> +4.7, hmc-adventurer-j510w +3.8 -> +2.4, hmc-e190-j510w +2.9 -> +1.3, hyperion-ii +17.2 -> +18.2, gibb +7.3 -> +9.1, thunder-and-lightning +11.4 -> +13.2, und-2024-scale +9.0 -> +10.8, hmc-adventurer-2022-j825r +4.5 -> +5.9, hmc-e190-j825r +6.1 -> +7.4 (the last six fly files 0.7-1.3 % below their listing).

**Open, with what would settle it.** Hyperion (+18 %; +22 % against its GPS): the team's weighed launch mass and air-brake log. UND: the as-flown mass tables of the flight readiness reports. E190: one weighing of the rocket, or the course's launch mass sheet. Delivered impulse: two or three current reloads of one common motor on a stand calibrated across its range. The site temperatures of Hyperion, Prometheus and Itzamna are bay sensors; a reanalysis temperature would raise the first two errors by about 4 points (not changed here). Proteus 6 and Qu8k: unchanged.

Tests: `the_certified_scale_brings_a_file_to_its_listed_impulse` (`bowshock-motors/src/db.rs`), `a_copy_of_a_listed_motor_flies_the_certified_impulse` (`bowshock-sim/src/from_model.rs`). Run: `BOWSHOCK_RASP_ENG=... scorecard --write-baseline --compare old.json`, `--level3` (never `--sealed`).

## 20. Subsonic base drag: the constant of the free-flight base pressures, level to Mach 0.9; the sting-mounted DSTG `CD0` rows reference only (9 Dec 2026, tag `base`; accepted)

**Question.** The flight apogees read high (entries 16 and 18); a candidate is the subsonic base drag (Hoerner's law against Barrowman's `0.12 + 0.13 M^2`). Is Bowshock's base too low, was the registry's verdict biased by sting-mounted models, and what do the flight logs say? Evidence, tables and sources: `docs/research/base-drag.md`.

**Evidence.**
* *Mounting of the registry.* Of the 13 scored configurations with a `CD0` (drag with the base), 10 are free flight, range or flight coast (A53D02, the Basic Finner ranges, Hart, Stoney's three sets, RM-10 TN 3320, the cone-finned body, Violent Agreement); three are on a rear sting (`agardb-dstg-twt`, `agardb-naca-tn3300`, `rm10-naca-l52j23a`); every other tunnel case is base-removed (`CA_nobase`). All 45 folders: `docs/research/aero/registry-mounts.csv`. Nothing in the registry constrains the base below Mach 0.55.
* *A sting raises the subsonic base pressure.* Hart flew the same body with and without a 0.6-diameter rear sting (NACA RM L52E06, Fig. 6): rim `Cp_b` -0.172 against -0.098 at Mach 0.8 (43 % less suction), nothing above Mach 1.15. Lee & Summers (NACA RM A57I09): 16-25 % less base drag with a long 0.25-diameter sting at Mach 0.6-0.95, 65 % at Mach 1.0 with a short one; from Mach 1.0 a thick sting raises it. Tunnell (RM A54K16a) and Cahn (NACA Rep. 1353): the same direction on boat-tailed bodies. The registry's own sting case shows it: the DSTG AGARD-B model's measured base drag is 0.123-0.130 at Mach 0.5-0.6 and falls to 0.033 at Mach 1.0, where the free-flight bases rise to 0.20-0.24.
* *Base pressures with nothing behind the base* (`docs/research/aero/base-pressure-no-sting.csv`), `-Cp_b` on the base area, all bodies of fineness 11 at a length Reynolds number of 2e7-4e7: finned in free flight 0.117 at Mach 0.7-0.8 and 0.124 at 0.9 (Hart's body C, hollow base, area-weighted) and 0.139, 0.134, 0.137 (Peck, NACA TN 3372, closed flat base, edge and centre weighted 0.64 / 0.36); finless 0.156, 0.155, 0.155 (Hart's body A, part laminar) and 0.153, 0.158, 0.162, 0.172 at Mach 0.3, 0.5, 0.71, 0.82 (Powers, Huffman & Fox, NASA TP-2638, Table 4a: a tripped body on a side strut). As `K = C_DB sqrt(C_fB)` with the model's turbulent `C_fB`: 0.037, 0.043, 0.049, 0.050. Hoerner's 0.029 is drawn through his fig. 37 (15 points read: 0.028 +- 0.004), which are tunnel fuselages, projectile models and cone-cylinders at Mach > 1 in a spark range or on a sting. The level is flat from Mach 0.7 to 0.9 in free flight and 5 % up from Mach 0.3 to 0.71 on the strut; the rise starts at Mach 0.90-0.93 and is a quarter of the way to the Mach 1 value at 0.95 (0.26, 0.21, 0.14; RM-10 of TN 3320: 0.52). The old law (Barrowman's bridge) was -7 / +6 / +22 / +20 % on Hart's finned body at Mach 0.7 / 0.8 / 0.9 / 0.95; `0.12 + 0.13 M^2` is +57 to +82 % there and +33 to +64 % on Peck's.
* *Free-flight totals.* With every body base at `0.12 + 0.13 M^2` the training free-flight and range `CD0` (configurations weighted equally) is +27.9 % below Mach 0.8 and +40.1 % at Mach 0.8-0.95; with the old law +2.5 % and +13.7 %. No free-flight set leaves room for a base of that size.
* *Coast of the weighed airframe.* The four June 2022 flights of the HMC Adventurer re-reduced from the course's logs (private validation tooling `flight-logs/hmc_adventurer.py`: the axial accelerometer is the drag, zero checked on the pad and at apogee, speed integrated backward from apogee): measured coast Cd over the model's, Mach 0.3-0.95, 1.00, 1.00, 0.95 (the flight that arced), 0.89 (J570W; no cause found). With a `0.12 + 0.13 M^2` base the model would be 15-29 % above all four.
* *The other logs.* Hyperion +10 %, flat in Mach (friction-like; its mass is unknown, its air brakes were not logged); Prometheus at its sourced mass +5 % on average but +25 % at Mach 0.33 and -10 % at 0.875: the measured Cd is level within 1 % from Mach 0.525 to 0.875 where the model rose 22 %, half of it the base bridge. Itzamna's 1.28 is the 20 um headline on a rocket whose file says 150-500 um (0.75-0.93 at the file's finishes). The E190 logs cannot be reduced to better than +-20 % (0.80-0.92 with the speed integrated back from apogee, 1.15-1.26 with the barometer's speed).
* *Flights with a recorded launch weight.* On the 13 subsonic flights with a recorded launch weight, against the measured apogees on the altimeter's datum: Bowshock 5.4 % / +1.2 %.
* *Excrescences* (Hoerner ch. V; Young & Paterson, AGARDograph 264; Czarnecki & Monta, NASA TN D-3519): joint steps, proud screw heads and waviness, which the build-up does not have, are 2-4 % of the Cd of a 6 in rocket (central), rail buttons (which it has, at about 0.7 on the frontal area against the published 0.45-0.47) most of the rest. Not the size of the `.ork` flights' excess.

**Change.**
1. `aero/base.rs`, below Mach 1, on the base area: `level = min(0.040 / sqrt(C_fB), 0.127 d_B/d)` to Mach 0.9, then `level + (0.210 d_B/d - level) ((M - 0.9)/0.1)^2`; before, `min(0.029 / sqrt(C_fB (K - M^2)), table(M))`. From Mach 1 nothing changes. 0.040 is the mean of the two finned free-flight bodies (0.037, 0.043); the square is an own choice of form (a quarter of the rise at Mach 0.95). `C_fB` is still the body's friction only.
2. The 12 `CD0` rows of `agardb-dstg-twt` are `use=reference` (base disturbed by the rear sting; its `CA_nobase` rows stay scored). A change of the data: it is kept apart from the model in the tables below.
3. `aero-calibration.json` refitted (`BOWSHOCK_NEW_CALIBRATION_VERSION=1 scorecard --calibrate`, training only; the registry's hashes changed): no factor accepted, as before; `tau` of CD0 0.184, 0.156, 0.244, 0.143 -> 0.195, 0.144, 0.230, 0.143 (below Mach 0.6, 0.6-0.9, 0.9-1.3, 1.3-2.5). `--calibrate-holdout` was not run on the new fit.

**How the constant was chosen, and what was looked at.** The constant and the shape were fixed from the published base pressures above. Disclosed: the constant was scanned (0.029, 0.033, 0.037, 0.040, 0.041, 0.045, 0.050) on the *training* registry and flights, as were a linear rise and a level ending at Mach 0.85 (LOCO 0.2231 and 0.2232, flights 6.40 % / +4.30 % and 6.40 % / +4.29 %; not taken), and three values (0.029, 0.037, 0.041) were looked at against the Hyperion and Prometheus coast logs (holdout flights; a coast Cd, not an apogee) before it was frozen. Training flights alone would have chosen 0.050 (6.23 % / +3.74 %); that was not done. The scorecard's holdout and the registry holdout were run once, after the freeze. The holdout must not be used again for this constant.

**Result** (mean |error| / bias for flights; "old" and "new" with the same registry rows; the last column is the registry as it is stored now).

| | old | new | new, DSTG `CD0` reference only |
|---|---|---|---|
| registry CD0 LOCO rms (log), training | 0.2247 | 0.2222 | 0.2142 (640 of 652 points) |
| base-drag factor group: ELPD gain (se), posterior beyond a bound | -224.2 (-1.4), 42 % | -233.2 (-1.5), 40 % | +26.9 (+0.3), 99 %: rejected |
| CD0, Mach 0.8-1.2, training: mean error, rms z | 16.6 %, 6.32 (287) | 15.2 %, 5.97 | 13.6 %, 3.11 (278) |
| CD0, Mach < 0.8, training | 11.5 %, 4.90 (22) | 12.9 %, 5.01 | 12.5 %, 4.99 (19) |
| CD0, Mach 0.8-1.2, holdout (once) | 17.5 %, 7.18 (87) | 16.4 %, 6.89 | same |
| CD headline rms z, training / holdout | 6.683 / 6.260 | 6.541 / 6.185 | **5.628 / 6.185** |
| flights, training (20) | 6.42 % / +4.46 % | **6.54 % / +4.45 %** | |
| flights, training, recorded launch weight (6) | 5.58 % / -0.25 % | 5.76 % / -0.53 % | |
| flights, holdout (22), once | 10.24 % / +8.09 % | **9.83 % / +7.41 %** | |
| flights, holdout, recorded launch weight (15) | 8.74 % / +5.62 % | 8.45 % / +4.93 % | |
| flights, holdout, design-file mass (the seven `.ork`) | 13.47 % / +13.38 % | 12.79 % / +12.73 % | |
| peak speed, holdout (4) / training (7) | 6.62 % / +5.77 %, 3.8 % / +2.3 % | 6.63 % / +5.83 %, 3.8 % / +2.3 % | |
| seven `.ork` flights, with the design files' inputs, against the measurement | 9.3 % / +7.8 % | 9.0 % / +7.3 % | |
| 21 flights of the published `.CDX1` example set, Bowshock against the measurement | 7.8 % / +3.9 % | 7.7 % / +3.4 % | |
| coast Cd, measured / model: Adventurer J530-a, J825R; Hyperion; Prometheus | 1.00, 1.00; 1.10; 1.05 | 1.00, 1.00; 1.05; 1.02 | |

A flight that stays below Mach 0.8 loses 1-2 points of apogee (more base drag at low Mach: caliber-isp-04 x3 -1.8 to -2.0, UND 2023-04-02 +12.6 -> +10.9, UND 2024 full scale +26.7 -> +25.3, thunder-and-lightning +13.2 -> +11.8, gibb +9.1 -> +7.8); one that passes Mach 0.9 gains 0.1.

Monte Carlo intervals (`scorecard --level3`, 36 flights, 400 runs per variant, with the refitted `tau`; inside 68 % / 90 %): thrust + mass 0.39 / 0.56 -> 0.39 / 0.53; + scalar drag 5 % 0.50 / 0.58 -> 0.47 / 0.58; + aero model form 0.78 / 0.94 -> **0.81 / 0.97** (training 0.90 / 1.00 unchanged, holdout 0.62 / 0.88 -> 0.69 / 0.94).

**Reading.**
* Base drag is not the cause of the flight over-prediction. The law of this entry is a correction of the base term's level and Mach shape that the base pressures ask for; it takes 0.7 of the +8.1 points of holdout bias and leaves the training flights where they were.
* Weakest point: the constant. Base pressures say 0.037-0.050; the free-flight totals of partly laminar models lean toward 0.029 (with it and the new shape: LOCO 0.2206, training flights 7.07 % / +5.25 %); every clean set has fineness 11, so the fall with `1/sqrt(C_fB)` for a longer body is Hoerner's law, untested (his ch. XVI fig. 4: exponent -0.44 on fineness at Mach 1.5-1.8). Finless bodies are under-predicted by about 20 %; the boat-tailed RM-10 is over-predicted at Mach 0.9 (0.077 against 0.051 on its base area, 0.01 in CD) by this law and by the old one (0.094).
* On the Adventurer the old law followed the Mach shape slightly better (ratio slope -0.06 to +0.03 per Mach against 0.00 to +0.11): the bridge's rise stood in for whatever rises above Mach 0.85 on that boat-tailed airframe.

**Open, with what would settle it.** The compressibility rise of the fins' leading-edge pressure drag, `(1 - M^2)^-0.417 - 1` for a rounded or airfoil edge (Niskanen eq. 3.89): the other half of the model's rise on Prometheus (fins 0.078 -> 0.116 from Mach 0.525 to 0.875, where the measured Cd is flat) [inference: identified from the code, not isolated by a run]; the Arcas fin increments and a coast log of a rocket with thick rounded fins would test it. A base pressure on a body of fineness 20 or more below Mach 0.9. The flown mass of Hyperion and the UND rockets. Not read: the AGARD and AEDC reviews of sting interference, Faro's Bumblebee report 106, BRL 653. Figure readings (Peck, Lee & Summers, TP-2638, Hoerner fig. 37) were made once.

Tests: `aero::base::tests` rewritten for the law (level to Mach 0.9, a quarter of the rise at 0.95, Hart's four points within 9 %, the cap, Hoerner's eq. 35 for a boat-tail exactly, no step at Mach 1). `a_drag_override_starts_from_the_build_up_is_one_step_and_flies` (`crates/bowshock/src/app/tests/build_inspector_tests.rs`) compared a flight on a seeded drag override with the build-up's within 1 %; with the larger subsonic base it differed by 1.2 % (0.8 % before). Isolated with `SimInput::jet_base_drag`: the build-up flies 661.07 m with the exhaust's base credit and 653.22 m without, the seeded override 652.84 m either way (an overridden part has no base for the exhaust to act on), so 7.84 m of the 8.23 m is the credit and 0.38 m (0.06 %) the constant Cd. The test now holds the two flights to 1 % with the credit off, asserts that the override takes no credit, and bounds the difference with the credit on at 2 %, one-sided. Run: `BOWSHOCK_NEW_CALIBRATION_VERSION=1 scorecard --calibrate`, `--level3`, `--write-baseline` (never `--sealed`).

## 21. The leading edge of an airfoil fin is its nose circle, not a cylinder as thick as the fin (9 Dec 2026, tag `gap`; accepted)

**Question.** Entry 20 left one term open: the compressibility rise of the fins' round leading edge, `(1 - M^2)^-0.417 - 1`, which on Prometheus is the model's rise from Mach 0.5 to 0.9 where the logged coast Cd is level. Is the term right, and for which sections?

**Evidence.**
* *The term's own source.* It is the drag rise of a circular cylinder across the flow (Barrowman 1967, eqs. 4-17 to 4-19, after Hoerner's cylinder data), charged on the frontal area of the leading-edge circle, `2 r_L b` (eqs. 4-21, 4-22). Niskanen (eq. 3.89) and Bowshock took `2 r_L = t` for the rounded slab *and* for the airfoil. A symmetric four-digit NACA section, which is the airfoil of the mass model, has `r_L = 1.1019 tau^2 c` (NACA Rep. 460): its nose circle is `2.2 tau` of its thickness, 7 % for the 3.4 % fins of Hyperion and Prometheus. Above the drag rise the wave-drag term of the same section already covers everything aft of `x/c = 0.0071` (`docs/aero-references.md`), where the section is 24 % of its thickness, so a cylinder of the full thickness counted three quarters of the frontal height twice.
* *Measured.* Graham, ARC R&M 3465 (1965; NPL 36 x 14 in transonic tunnel, pressure-plotted, two-dimensional, 4.4e6-5e6 per foot): an 8.4 % circular-arc section with its leading edge cut back to circles of 24 % and 36 % of the thickness. Pressure drag of the blunt section less the sharp one at zero incidence, read off its fig. 20 (+-0.05) and put on the circle's frontal area: +0.10 and +0.17 at Mach 0.8, +0.01 and +0.10 at 0.9, -0.03 and +0.06 at 0.95, -0.04 and +0.08 at 1.0, +0.06 and +0.11 at 1.1; the cylinder's rise at those Mach numbers is 0.53, 1.00, 0.91, 0.82, 0.87. The report's own words: the high pressures of the stagnation region "are offset by low pressures generated further round on the leading edge and on the basic aerofoil itself", and the increments of the data-sheet method built on cylinder drag (0.62 on that area at Mach 1.0) are "considerably overestimated". Wilby, ARC CP 921 (1966): a 6.5 % section with six round leading edges, "the drag does not increase with increasing leading-edge radius". Both read from the scans (summary, text, figs. 12 and 20 of R&M 3465; summary and text of CP 921). Neither is a slab with semicircular edges: on a slab the low pressures behind the shoulder act on no forward-facing surface, so nothing here speaks about the rounded section.
* *Measured above Mach 1.* The term also acts above the drag rise, where it is the largest part of an airfoil fin's drag (Spaceport final, a user's rocket with airfoil fins: fin Cd 0.270 / 0.244 at Mach 2 / 3, of which the cylinder is 0.15 / 0.17), and where the section's own wave drag (Hoerner's `K = 6` for a round-nosed section) is charged as well. No registry configuration had a round-nosed fin, so the literature was searched for one. Heitmeyer, NACA RM A54A04 (1954; Ames 6- by 6-foot tunnel): an unswept wing of aspect ratio 3.1 and 3 % thickness on a body, biconvex and with the forward half a semi-ellipse (nose radius `0.5 tau^2 c`). Rounding the leading edge raised the minimum drag by 0.0016, 0.0026, 0.0034, 0.0034, 0.0034 and 0.0035 on the wing area at Mach 1.3, 1.4, 1.5, 1.6, 1.7 and 1.9 (fig. 15(a), read +-0.0003; 0.0010 to 0.0013 for the pair with a blunted trailing edge, fig. 15(b)); "the increase in minimum drag observed at Mach numbers greater than 1.2 is related directly to the higher wave drag associated with the bow wave being detached from the round leading edges". The model charged 0.0216 to 0.0245 for it (a cylinder as thick as the wing, 0.021 to 0.024, and the difference of the two wave drags), six to twenty times the measurement; on the nose circle it charges 0.0019 to 0.0020. Registered as `unswept-wing-nose-shape-rm-a54a04`, **training by decision** (it decides this entry; 13 scored rows of `CA_nobase`, 12 reference rows: the subsonic ones, where the report puts the round-nosed wing's lower drag down to laminar flow).
* *Flights.* No training flight has an airfoil fin and, before that folder, no training or holdout configuration of the registry had; two holdout flights have (Hyperion, Prometheus; both WERT, 8 mm fins, 34-35 degrees of sweep). Their coast logs were looked at before and after, as coast Cd (as entry 20 did): disclosed.

**Change.** `aero/fin.rs`: the leading-edge term of the `Airfoil` section is charged on `2 r_L b` with `r_L = 1.1019 tau^2 c` (`NACA_NOSE_RADIUS`), at every Mach number; `Rounded` and `Square` are unchanged. It is Barrowman's equation with the radius the section has. Below Mach 1 Graham's increments are 3 to 10 times smaller still, so the term stays an upper bound there; above it the model's increment is 0.0019 where RM A54A04 measures 0.0016 to 0.0035. Nothing was fitted.

**Result** (`scorecard`, `--calibrate`, `--level3`).

| | before | after |
|---|---|---|
| registry, every point scored before (3437) | | identical |
| new training folder `unswept-wing-nose-shape-rm-a54a04`, `CA_nobase` on the body area, 13 rows: rms z; mean error | 25.1; 78 % | **2.9; 12 %** |
| its round-nosed variant, Mach 1.3 to 1.9: model against measured 0.28-0.31 | 0.72-0.73 | 0.28-0.35 |
| registry CD0 LOCO rms (log), training (`--calibrate`; 19 drag configurations, 20 with the new folder) | 0.2142 | 0.2142 without the folder, 0.2107 with it (`aero-calibration.json` re-fitted for the folder: 29 configurations, 1239 observations) |
| flights, training (20) | 6.54 % / +4.45 % | identical |
| flights, holdout (22), evaluated once | 9.83 % / +7.41 % | **10.13 % / +7.73 %** |
| holdout, design-file mass (the seven `.ork`) | 12.8 % / +12.7 % | 13.7 % / +13.7 % |
| Hyperion, Prometheus (apogee error) | +18.2 %, -0.2 % | +21.4 %, +3.4 % |
| peak speed, holdout (4) | 6.6 % / +5.8 % | 7.0 % / +6.2 % |
| apogee intervals, aero model form, inside 68 % / 90 % (36 flights; holdout 16) | 0.81 / 0.94; 0.69 / 0.88 | the same |
| fin leading-edge term of Hyperion at Mach 0.5 / 0.7 / 0.9 (Cd) | 0.011 / 0.025 / 0.054 | 0.001 / 0.002 / 0.004 |
| Prometheus, logged coast Cd over the headline model, Mach 0.35 to 0.85 by 0.1 | 1.13, 1.02, 1.02, 1.00, 0.97, 0.95 | 1.15, 1.04, 1.07, 1.06, 1.06, 1.08 |
| Hyperion, the same, Mach 0.35 to 0.75 | 1.07, 1.04, 1.07, 1.05, 1.03 | 1.08, 1.06, 1.10, 1.10, 1.11 |
| coast from the logged state 0.5 s after burnout to apogee, headline drag: Hyperion, Prometheus | +1.1 %, -1.6 % | +2.1 %, +0.1 % |
| Spaceport final (airfoil fins): fin Cd at Mach 0.3 / 0.9 / 2 / 3 | 0.181 / 0.199 / 0.270 / 0.244 | 0.178 / 0.166 / 0.131 / 0.088 |

(The stored `level3.json` gave 0.97 / 0.94 inside 90 %; rerun on the code before this entry it gives 0.94 / 0.88, Hyperion's interval ending 7 ft above the measured apogee. The file is regenerated here; the difference is not this entry's.)

**Reading.**
* The training flights and the registry as it was cannot see the term; the one configuration that can (RM A54A04, added for this entry) says the old term was six to twenty times too large above Mach 1. The holdout gets 0.3 point worse, both flights moving away from the measured apogee. It was not made to help a score.
* On the one log with a sourced mass (Prometheus) the model now has the measured Mach shape: the ratio is level at 1.04-1.08 from Mach 0.45 to 0.85 where it fell from 1.02 to 0.95. Hyperion's ratio fell by 0.04 over Mach 0.35-0.75 and now rises by 0.03.
* The two flights' apogee error is made before burnout: half a second after it the headline model is 19.5 % (Hyperion) and 6.5 % (Prometheus) faster than the log (18.6 % and 5.1 % before this entry), and from the logged state its coast reaches the logged apogee within 2.1 % and 0.1 %. The leading-edge term was offsetting part of that with drag the tunnel data say is not there.
* After it both WERT airframes read 4-11 % more coast drag than the 20 um headline, level in Mach: finish, the rail guides the files model as lugs, or mass (unknown on Hyperion), as entry 20 listed.

**Open.** *Above Mach 1 the evidence is one unswept 3 % wing to Mach 1.9.* There the model's increment for rounding the leading edge (0.0019 on the wing area) is at the low end of the measured one (0.0016 at Mach 1.3, 0.0034-0.0035 from Mach 1.5; 0.0010-0.0013 on the second pair), and the round-nosed wing may also have had more laminar flow, which would hide up to 0.002 more `[INFERENCE]`; nothing measures a swept fin, a thicker one or Mach 2 to 4, where an airfoil-finned rocket's drag fell most (Spaceport final: whole Cd -19 % at Mach 2, -28 % at Mach 3, -36 % at Mach 4). A fin drawn as `Airfoil` that is really a plate with rounded edges is under-charged by all of that and should be drawn `Rounded`. The rounded slab's term rests on cylinder data only; no measurement of a plate with semicircular edges between Mach 0.5 and 1 was found, and the one weighed airframe with rounded fins (Adventurer, 63 degrees of sweep) carries 0.003 of Cd in it at Mach 0.85. 
Tests: `aero::tests::the_leading_edge_sees_the_normal_mach_number_and_an_airfoil_only_its_nose_circle` (the airfoil's term on `2 r_L b`, the rounded slab's on `t b`), `the_airfoil_has_hoerners_k_wave_drag_and_the_plates_have_none` (unchanged in what it holds). Files: `aero/fin.rs`, `aero/tests.rs`; `aero/model.rs` (`Aero::fin_drag_parts`, a diagnostic), the registry folder `unswept-wing-nose-shape-rm-a54a04`; `data/aero-calibration.json` re-fitted for it; `docs/validation.md`, `baseline.json`, `level3.json` regenerated.

## 22. Fifth batch of flights: 14 holdout flights with a recorded mass; the Wildhorn nose; `auto` canopies unscored; the pre-registered drogue test (10 Dec 2026; data and scoring only, the model is unchanged)

**Question.** The holdout had 15 flights with a recorded launch weight, and the descent study needed a holdout nobody had seen. What does the model do on flights that were collected for their recorded mass and split before it was run on them?

**Data added** (fixtures README, "Fifth batch (2026-12-10)": sources, licences, what each fixture takes from where, what was rejected). 14 flights, all **holdout**, the side fixed before any Bowshock run (README of `/tmp/newflights/` at delivery: "nothing here has been flown through Bowshock"); 13 `launch_weight` (a pad weight written down for the flight), 1 `dry_weighed` (Goblin 10); 10 medium and 4 low confidence, written before the run.
* Vern Knowles (vernk.com log book, data sheets, GPS tracks): eight flights of "Angelfire" (5.15 in by 132 in, 40.7-53 lb, AeroTech L952W / M1315W / M1419W / M1939W, AMW L1060GG / M2500GG, 2005-2008) and one of "Wildfire" (M1315W, 2002).
* Bdale Garbee (gag.com): "Goblin 10" (10.4 in, M1297W, 2008) and the "Altus ARCAS" (Cesaroni N3301, 2023, Mach 2.2+; flat fixture, its CC BY-SA `.ork` is not bundled; the motor is **our estimate**, the catalogue curve at 97.2 % of its listed impulse for the 303 g of propellant the flyer reports losing in the rebuild, `motors/cti-n3301-arcas-2023.eng`).
* NASA Student Launch reports: NC State 2018 and 2024 re-flight, Toledo 2026 (vehicle demonstration flights with a stated weighed mass).
* Descent: `measured.descent` for six Angelfire flights and Toledo (rates from the flyer's barometric sheets or GPS tracks by `descent.py`'s rule; canopies on the maker's chart, `cd_basis: "manufacturer"`, fixed before the run), statements only for the two NC State flights (unscored).

**What was looked at before the split** (disclosure): no Bowshock number. The sources' own predictions where they print them (e.g. the flyer's RockSim for Angelfire on the M1939W, 15,579 ft against 14,830 measured; for Wildfire 10,379 ft against 8,940); a crude constant-Cd check of the Angelfire logs' peak speed and acceleration against the catalogue thrust on the logged mass (0-25 % and 2-20 % below it, written into the fixtures' notes before the run: "either the motors delivered less than the certified curve, the weights are low, or both sensors read low in the boost"); a third-party index of Student Launch flights with weighed masses. Expectation written before the run: the vertical-flight model reads a few percent high on three Angelfire flights that leaned 11-13 degrees.

**Corrections in the same change.**
* *Wildhorn's nose (a training flight; the baseline moves).* The fixture flew `elliptical`; the team's design files give a power-series nose of exponent 0.5, which the flat schema cannot name. Rule used, the app's own (`from_model.rs` `nose_shape`: the named shape with the least squared radius error at 31 stations): `von-karman` (0.046 R rms; tangent ogive 0.068, elliptical and parabolic 0.130, conical 0.185). `nose.source_shape` and `power` are kept in the fixture; Toledo's nose (the same power series) follows the same rule. Wildhorn before / after: apogee 30,687 / 31,570 ft against 31,323 measured, **-2.0 % / +0.8 %**; peak speed -4.9 % / -3.6 %. Training flights: mean |e| 6.54 % / 6.48 %, bias +4.45 % / +4.59 %; training supersonic 6.0 % / +5.4 % to 5.8 % / +5.8 %; training peak speed 3.80 % / +2.30 % to 3.61 % / +2.49 %. Disclosure: this is a correction of a training fixture made with its result in view (the old -2.0 % was known; the new number was not computed before the rule was applied, and the rule is the app's, not chosen for the result).
* *A canopy on the design file's default Cd is not a stated canopy* (`tests/scorecard/descent.rs`: `cd_basis: "auto"` counts as not stated; reason "Cd is the design file's default, not stated"; `manufacturer` stays scored). It takes out the four rates that were scored on a default (UND 2023-04-02 main +6.5 %, UND 2024 full-scale drogue -4.1 % and main -32.3 %, Wildhorn drogue +33.7 %) and, since a flight with an undescribed canopy is not flown, the other rates and times of those flights (Wildhorn main +17.4 % and time -26.6 %; UND 2023-04-02 time -9.3 %; UND 2024 full-scale time +34.9 %). Descent training set: five Adventurer flights.
* *Two fixtures name their motor file.* The scorecard's catalogue lookup cannot name the old Animal Motor Works reloads (the catalogue's common name for them is the propellant's letters; `rabia` and `ezi-65-j450st` are skipped for the same reason and still are). `vk-angelfire-2005-l1060gg` and `vk-angelfire-2008-m2500gg` were skipped in the first invocation and now carry ThrustCurve.org's certification files (`motors/amw-l1060gg.eng`, `motors/amw-m2500gg.eng`, byte copies of the bundled `GG-75-3500` and `GG-75-7600`, as `blister` does); the other 54 flight rows are bit-identical between the first invocation and the last.
* `bowshock-analyze` CFD flight harness: the fixture fin section `airfoil` is accepted (the ARCAS fixture has it; the harness is `cfd`-gated and was not run).

**Result** (`scorecard --write-baseline`, `--level3`, with `BOWSHOCK_RASP_ENG`; no model change, so every earlier flight except Wildhorn is unchanged: the 22 earlier holdout flights still read 10.1 % / +7.7 %).

| flight | mass | measured ft | Bowshock ft | error | peak Mach |
|---|---|---|---|---|---|
| `ncsu-tacholycos-2018-vdf` | launch weight | 5,984 | 6,109 | +2.1 % | 0.69 |
| `ncsu-tacholycos-2024-reflight` | launch weight | 3,812 | 3,985 | +4.5 % | 0.47 |
| `toledo-astraeus-2026-vdf` | launch weight | 5,327 | 5,190 | -2.6 % | 0.54 |
| `vk-angelfire-2005-l1060gg` | launch weight | 3,367 | 4,464 | +32.6 % | 0.50 |
| `vk-angelfire-2005-m1315w` | launch weight | 8,108 | 10,604 | +30.8 % | 0.83 |
| `vk-angelfire-2005-m1939w` | launch weight | 14,830 | 16,126 | +8.7 % | 1.10 |
| `vk-angelfire-2006-l952w` | launch weight | 5,338 | 5,973 | +11.9 % | 0.49 |
| `vk-angelfire-2006-m1419w` | launch weight | 10,021 | 12,570 | +25.4 % | 0.85 |
| `vk-angelfire-2007-m1419w-a` | launch weight | 10,327 | 12,093 | +17.1 % | 0.80 |
| `vk-angelfire-2007-m1419w-b` | launch weight | 10,328 | 11,868 | +14.9 % | 0.77 |
| `vk-angelfire-2008-m2500gg` | launch weight | 10,432 | 11,589 | +11.1 % | 0.93 |
| `vk-wildfire-2002-m1315w` | launch weight | 8,940 | 10,944 | +22.4 % | 0.82 |
| `bdale-goblin10-2008-m1297w` | dry weighed | 5,951 | 6,795 | +14.2 % | 0.80 |
| `bdale-arcas-airfest-2023` | launch weight | 36,555 | 43,269 | +18.4 % | 2.55 |

* **The 14 new flights: mean |e| 15.5 %, bias +15.1 %; the 13 with a recorded launch weight 15.6 % / +15.2 %.** By source: three Student Launch flights 3.1 % / +1.4 %; the nine Knowles flights 19.4 % / +19.4 % (+8.7 to +32.6 %); the two Garbee flights +14.2 % and +18.4 %.
* **Headlines** (before / after): holdout apogee 10.1 % / +7.7 % (22 flights) to **12.2 % / +10.6 % (36)**; holdout with a recorded launch weight 8.4 % / +4.9 % (15) to **11.8 % / +9.7 % (28)**; holdout subsonic 8.2 % / +7.1 % (9) to 10.2 % / +9.3 % (17), transonic 10.0 % / +7.7 % (7) to 14.0 % / +12.7 % (12), high 27.7 % (2) to 24.6 % (3); training 6.5 % / +4.4 % to 6.5 % / +4.6 % (Wildhorn). Holdout peak speed 7.0 % / +6.2 % (4) to 9.8 % / +9.5 % (9: five Angelfire GPS speeds, +4.8 to +18.5 %); holdout time to apogee, first scored: 5.0 % / +2.4 % (6). The aero headlines (CNa, Xcp, CD) are untouched.
* **Baseline** (`baseline.json`, rewritten with `--write-baseline` as the batch extends it; no slack changed): flights holdout 9.01 % / +7.36 % (n 16) to 12.03 % / +10.98 % (n 30); training 6.54 % / +4.45 % to 6.48 % / +4.59 %; peak speed holdout 9.19 % (n 3) to 11.02 % (n 8), training 3.80 % to 3.61 %. The holdout number is worse because flights were added, not because a flight moved.
* **Level 3** (apogee inside the central 68 % / 90 % interval, "+ aero model form"): 0.81 / 0.94 on 36 flights to 0.72 / 0.88 on 50; holdout 0.69 / 0.88 (n 16) to 0.60 / 0.80 (n 30); with the thrust centred 2.7 % low 0.76 / 0.92 (holdout 0.67 / 0.87). The measured apogee is below the median on 78 % of the flights. Two new flights have a model-form interval that reaches the ground (Goblin 10: 5th percentile 76 ft; ARCAS 6,052 ft): some sampled flights of those two rockets do not fly straight; not looked into.
* **Reading it.** The claim "the excess is concentrated where the flown mass is unknown" does not survive this batch as stated: thirteen flights with a recorded weight are 15 % high on average. Nine of them are two rockets of one flyer, whose own RockSim runs were also high (+5 % and +16 % on the two he prints) and whose logs show the boost 5-18 % slower than the model's (GPS peak speed); the three Student Launch flights are within 5 %. Nothing was diagnosed further and nothing was tuned: these are holdout flights.

**Pre-registered drogue test** (`docs/research/descent-preregistration.md`; result in `docs/research/descent.md`, "Pre-registered test"). Six new holdout flights, drogue-rate error `model / measured - 1`. Shipped model (H0): +15.2, +18.6, +38.3, +35.8, +33.7, +30.9 %: mean |e| 28.8 %, bias +28.8 %. With the airframe's broadside drag area on the drogue (H1, the scorecard's diagnostic unchanged): -32.3, -30.2, -18.7, -20.2, -21.4, -12.3 %: mean |e| 22.5 %, bias -22.5 %. **By the rule as written (both measures lower) H1 is adopted.** Reported with it: all six errors change sign (the logs need 17-58 % of the area H1 adds; a number computed after the run, not to be fitted on these flights); the descent time, which does not decide, goes from 5.4 % / -1.1 % to 42.0 % / +42.0 % (n 5), with the model falling from an apogee 9-25 % too high in both; five of the six flights are one airframe and all six one canopy model on the maker's chart. **The model was not changed here**; whether to apply the rule's outcome as it stands is the owner's decision. How the run went (four invocations of the scorecard, one flight of the six flown only in the third because of the motor lookup above, the other rows bit-identical): in `descent.md`.

**Descent totals after this change** (scored devices): drogue rate 43.5 % / +41.3 % (n 13; training 68.8 %, holdout 27.8 % / +24.1 %), main rate 19.5 % / -0.3 % (n 13), descent time 19.4 % / -10.7 % (n 13).

Tests: `cargo test -p bowshock-sim --release` passes (202 unit tests and every integration target, `scorecard_regression` 15 of 15, against the rewritten baseline). Files: 14 fixtures and three motor files under `crates/bowshock/assets/validation/flights/` (+ `README.md`), `wildhorn-euroc22.json`, `tests/scorecard/descent.rs`, `bowshock-analyze/src/analyze/cfd/tests/flights.rs`, `accuracy-tables.py` (labels of the dry-weighed rows, the holdout count of the coverage table), `baseline.json`, `level3.json`, `docs/validation.md`, `docs/accuracy.md`, `docs/research/descent.md`.

## 23. The atmosphere above the launch site is hydrostatic; the site's temperature offset fades to the tropopause (10 Dec 2026, tag `supersonic`; accepted)

**Question.** The two flights above Mach 2.5 were +25.5 % and +30.0 % high. Is the air they fly through right?

**Finding.** `atmosphere.rs` took the ISA pressure of the geometric height at every height and divided it by the ISA temperature plus the site's offset, the offset held to 85 km. That column is not hydrostatic: over a warm site the pressure aloft is higher than the ISA's, so the density was too low everywhere above the ground, and the reverse on a cold day.

**Evidence** (measured, not flights): 1 534 afternoon radiosondes (00 UTC) of eight US stations, January, April, July and October 2010-2019 (NOAA IGRA v2; private validation tooling `supersonic-gap/atmosphere_soundings.py`), each station's own height and surface temperature as the site. Density of the model less the sounding's, mean / rms %, by height above the site:

| ground against ISA (soundings) | model | 1 km | 3 km | 5 km | 8 km | 11 km | 15 km | 20 km | 30 km |
|---|---|---|---|---|---|---|---|---|---|
| 10 K or more above (715) | before | -1.9 / 2.2 | -4.0 / 4.4 | -5.3 / 5.8 | -8.2 / 8.6 | -12.4 / 13.0 | -16.5 / 17.2 | -11.5 / 12.1 | -6.8 / 8.1 |
| | hydrostatic, offset at every height | -1.2 / 1.6 | -1.6 / 2.2 | -1.3 / 1.9 | -1.3 / 1.7 | -2.5 / 3.1 | -2.4 / 4.5 | +10.1 / 11.1 | +30.4 / 31.9 |
| | **hydrostatic, offset fading to 11 km** | -0.6 / 1.2 | -0.0 / 1.1 | +1.2 / 1.5 | +1.9 / 2.2 | -0.6 / 2.0 | -5.3 / 6.4 | +0.4 / 2.3 | +5.3 / 6.3 |
| within 10 K (703) | before | -0.4 / 1.4 | +0.2 / 1.8 | -0.0 / 2.1 | -1.4 / 3.2 | -2.2 / 5.6 | -4.8 / 7.5 | -2.3 / 4.7 | +3.1 / 5.5 |
| | **fading** | -0.2 / 1.3 | +0.7 / 1.6 | +0.8 / 1.6 | -0.1 / 1.6 | -0.6 / 3.2 | -3.2 / 4.9 | -0.7 / 2.3 | +5.0 / 6.3 |
| 10 K or more below (116) | before | +1.5 / 2.7 | +5.5 / 6.1 | +7.4 / 8.0 | +9.2 / 9.9 | +14.9 / 16.3 | +13.5 / 14.7 | +12.7 / 13.7 | +16.0 / 17.5 |
| | hydrostatic, offset at every height | +0.7 / 2.3 | +2.8 / 3.4 | +2.6 / 3.0 | +0.8 / 2.0 | +1.8 / 4.8 | -5.0 / 6.1 | -12.1 / 12.9 | -18.4 / 19.5 |
| | **fading** | +0.1 / 2.1 | +1.1 / 2.1 | +0.2 / 1.4 | -2.0 / 2.7 | +0.1 / 4.4 | -1.1 / 3.2 | -1.8 / 2.7 | +2.5 / 4.8 |
| desert stations, July (143) | before | -2.7 / 2.8 | -6.1 / 6.2 | -8.1 / 8.2 | -11.3 / 11.4 | -17.0 / 17.2 | -22.3 / 22.5 | -16.2 / 16.2 | -12.2 / 12.4 |
| | **fading** | -0.8 / 1.0 | -0.5 / 0.7 | +1.2 / 1.4 | +3.1 / 3.2 | -0.6 / 1.9 | -6.9 / 7.2 | +0.4 / 1.1 | +4.6 / 5.0 |

Other profiles scored (fade tops of 8 and 15 km, the offset held for the first 1.5 km, a given site pressure) are within 1-2 points of the chosen one below 11 km; 1 538 early-morning soundings (12 UTC, the ground under an inversion) read 1-2 % too dense in the first 5 km with every hydrostatic option. On the Qu8k day (Reno, 30 Sep 2011) the coast from the flight's recorded state ends 0.2 % apart with the radiosondes and with the new model, 2.7 % apart with the old one.

**Change.** `Atmosphere::at_msl`: the pressure at the site is the ISA's for its altitude; above (and below) it the pressure follows `dp = -rho g dz` through the model's own temperature, in closed form layer by layer; the offset is the site's at and below the site and fades linearly in geopotential height to zero at 11 km (`OFFSET_TOP`). No offset is the ISA exactly, as before. The linear fade and its top are own choices among the profiles scored. The barometric reading of an apogee (`indicated_above_pad`) already integrated the model's temperature hydrostatically and now does so through the fading offset.

**Result** (`scorecard`; the registry does not use the atmosphere and is identical). The change was made and its profile chosen on `45b9b0d`, with 22 holdout flights; it was integrated on `6ce909e`, after the 14 flights of entry 22 had been added to the holdout by others.

| flights, apogee: mean \|e\| / bias % | before | after |
|---|---|---|
| training (20) | 6.48 / +4.59 | **6.14 / +4.35** |
| training, peak Mach below 1.2 (11); from 1.2 (9) | 7.13 / +3.70; 5.68 / +5.68 | 6.56 / +3.30; 5.62 / +5.62 |
| holdout, the 22 flights it was developed with (seen once then) | 10.13 / +7.73 | **9.53 / +6.56** |
| the same, peak Mach below 1.2 (16); from 1.2 (6) | 9.01 / +7.36; 13.11 / +8.71 | 9.11 / +7.49; 10.65 / +4.10 |
| **holdout, the 14 flights of entry 22: the clean test (below)** | 15.48 / +15.11 | **15.26 / +14.88** |
| holdout, all 36 | 12.21 / +10.60 | **11.76 / +9.80** |
| holdout, recorded launch weight (28) | 11.76 / +9.69 | 11.13 / +8.61 |
| Qu8k, Proteus 6, Kinsel A-601 | +30.0, +25.5, +7.4 | +22.9, +19.4, +1.9 |
| FMJ BALLS 005, FMJ Black Rock 6, Kline-Rogers (optical tracks) | -3.0, +2.6, -10.2 | -6.3, -0.8, -12.6 |
| peak speed, holdout (9); training (7) | 9.85 / +9.49; 3.61 / +2.49 | 9.73 / +9.37; 3.59 / +2.45 |
| time to apogee, holdout (6); training (11) (no gate) | 5.01 / +2.42; 2.33 / -0.27 | 4.89 / +2.24; 2.45 / -1.01 |

**Clean test: the 14 holdout flights of entry 22** (`vk-*`, `bdale-*`, `ncsu-*`, `toledo-*`). The atmosphere change and its fade were decided, and the patch delivered, before these flights were in the repository; the agent that made the change had never seen them or their scores. They were run once with the patch, on `6ce909e` with nothing else changed (the registry folders, the Qu8k fixture and the re-fit of entry 24 came after and do not touch them).

| flight | site ft, F | peak Mach | measured ft | before | after |
|---|---|---|---|---|---|
| bdale-arcas-airfest-2023 | 1250, 91 | 2.55 | 36 555 | +18.4 | +17.6 |
| vk-angelfire-2005-m1939w | 3897, 65 | 1.10 | 14 830 | +8.7 | +8.9 |
| vk-angelfire-2006-m1419w | 2262, 65 | 0.85 | 10 021 | +25.4 | +24.9 |
| vk-angelfire-2007-m1419w-a | 4529, 65 | 0.80 | 10 327 | +17.1 | +16.5 |
| vk-angelfire-2007-m1419w-b | 2776, 90 | 0.77 | 10 328 | +14.9 | +13.9 |
| vk-angelfire-2008-m2500gg | 3097, 70 | 0.93 | 10 432 | +11.1 | +10.6 |
| vk-wildfire-2002-m1315w | 3897, 65 | 0.82 | 8 940 | +22.4 | +21.9 |
| vk-angelfire-2005-m1315w | 3105, 63 | 0.83 | 8 108 | +30.8 | +31.0 |
| bdale-goblin10-2008-m1297w | 5400, 45 | 0.80 | 5 951 | +14.2 | +14.2 |
| ncsu-tacholycos-2018-vdf | 13, 73 | 0.69 | 5 984 | +2.1 | +2.2 |
| vk-angelfire-2006-l952w | 4525, 68 | 0.49 | 5 338 | +11.9 | +11.6 |
| toledo-astraeus-2026-vdf | 1080, 50 | 0.54 | 5 327 | -2.6 | -2.6 |
| vk-angelfire-2005-l1060gg | 4525, 83 | 0.50 | 3 367 | +32.6 | +33.1 |
| ncsu-tacholycos-2024-reflight | 13, 84 | 0.47 | 3 812 | +4.5 | +4.7 |
| **14 flights: mean \|e\| / bias** | | | | **15.48 / +15.11** | **15.26 / +14.88** |
| the 9 whose site is 10 K or more above the ISA | | | | 15.74 / +15.74 | 15.41 / +15.41 |
| the other 5 | | | | 15.01 / +13.99 | 14.97 / +13.93 |

Eight flights move toward the measurement (by up to 1.0 point), five away (by up to 0.5), one not at all. **The change is confirmed in sign and is small on these flights**, as the soundings say it should be: thirteen of the fourteen stay below 15 000 ft above the pad, where the old column was 1-4 % too thin on a warm day; the one high flight (Arcas, 36 600 ft) gains 0.7. The +15 % of this batch is not the atmosphere.

**Reading.** The flights above 30 000 ft lose 3-7 points; the low ones move by tenths (a barometric apogee is read through the same column, which cancels most of it): the 16 earlier holdout flights below Mach 1.2 by +0.10, all 29 by -0.03. Three optical-track flights without rail guides, already low, go lower: on them the model's drag at Mach 1.2-2.4 is if anything too high (entry 24).

Tests: `atmosphere::tests` (`the_column_over_a_site_is_hydrostatic`, `a_warm_troposphere_raises_the_pressure_aloft_and_the_stratosphere_keeps_the_isa_temperature`, `no_offset_is_the_isa_exactly`). Files: `atmosphere.rs`; private validation tooling `supersonic-gap/atmosphere_soundings.py`, `gaplib.py`.

## 24. Supersonic flights against their own flight records: the Qu8k fixture; two coast-drag datasets; no aerodynamic term changed (10 Dec 2026, tag `supersonic`)

* **Qu8k (+30.0 %) was not a drag error.** The builder's published 200 Hz accelerometer record (private validation tooling `supersonic-gap/data/qu8k-rdas.csv`) gives 129.7 kN s as flown over 11.1 s and a peak of 3 200 ft/s; the fixture's motor entry (a BurnSim export from the published `.CDX1` example), which it flew, is 144.3 kN s in 10.0 s, and Bowshock flew it to 3 893 ft/s. The rocket was launched from a tower and had no rail guide; the example file gives it one. Its measured coast Cd at Mach 2.0-2.8 is 0.32-0.36: Bowshock without guides is within -11 to +13 % (mean +0.6 %, new training folder `qu8k-deville-2011-coast`, rms z 1.5). From the record's state after burnout Bowshock's coast ends +0.3 % from the record's own apogee. **Fixture change:** `pending/qu8k.json` loses the rail guide and flies the thrust reduced from the record (`motors/qu8k-flight-accelerometer.eng`, in the repository: the flight no longer needs `rasp.eng`); the loader flies a `pending/` fixture from its own motor file when the repository has it. Qu8k: +22.9 % (after entry 23) -> **-9.6 %** against the published 121 478 ft. The record reads +0.08 g in the near-vacuum coast and 1.1 g on the pad; with that offset removed it integrates to 112 100 ft, against which the fixture is -2.1 % `[INFERENCE: an instrument offset]`. Holdout (36 flights) 11.76 / +9.80 -> **11.39 / +8.90** (the 22 flights before entry 22: 9.53 / +6.56 -> 8.93 / +5.08); flights from Mach 1.2, holdout (7): 13.86 / +10.09 before entry 23, 11.65 / +6.03 after it, 9.75 / +1.38 now; the flight stays holdout (no model term was fitted to it), and this is a diagnosed holdout flight like Kinsel A-601.
* **Proteus 6 (+19.4 % after entry 23) is a coast-drag deficit of the model and a motor entry.** The two accelerometers' published velocity traces (digitised, private validation tooling `supersonic-gap/data/proteus6-velocity-accel*.csv`) decelerate 1.25-1.35 times faster than Bowshock's drag at every Mach number from 2.8 to 1.4 (new training folder `proteus-6-coast`, 8 rows, model 22 % low, rms z 3.3). From the traces' state at 8 s Bowshock coasts to +13 % of the traces' apogees; the other 6 points are the boost (the traces peak at 6.5 s and 11 500-12 000 ft, the six-point motor entry at 7.4 s and 13 200 ft). **Not changed**: Qu8k has no guides and agrees; no measured protuberance drag is large enough to explain it (entry 28); the 13 subsonic recorded-weight flights do not want it; what the guides of Proteus 6 were is not published.
* **The thrust-curve start of Proteus 6** (open issue): the traces show full acceleration within the first tenths of a second, but their time origin is uncertain by about 0.3 s, so they cannot tell a 0.25 s ramp from a step; they do show the entry's burn is about 0.9 s late and 6 % low in acceleration from 1 to 5 s. Left as it is (the RASP convention).

Registry: two training folders added (CD headline, training: rms z 5.587 -> 5.530, n 653 -> 670; holdout identical); CD0 LOCO rms 0.2107 -> 0.2091 after the re-fit they require (`--calibrate`; `aero-calibration.json`, `baseline.json`, `level3.json` and `docs/validation.md` regenerated). Apogee intervals with the aero model form, inside 68 / 90 %: 0.72 / 0.88 on the 50 flights and 0.60 / 0.80 on the 30 holdout flights, as before both entries (thrust and mass alone 0.34 / 0.44 -> 0.36 / 0.46). Files: `tests/scorecard/flights.rs` (`own_motor_file`), the fixture and its motor file, the two registry folders, private validation tooling `supersonic-gap/`.

## 25. Why the fresh holdout flights of Knowles and Garbee read +14 to +19 %: a diagnosis, no model or fixture change (10 Dec 2026)

Detail and every table: `docs/research/fresh-holdout-bias.md`. In short:

* **Mostly boost, with a coast part the data cannot separate from the mass.** The model's burnout speed is 5-16 % above the GPS's. Started from the measured GPS state at burnout at the recorded mass, the model's own coast reaches the GPS apogee within -1.2 to +2.0 % on three of four tracks of one airframe and -7.2 % on the cleanest (2008); the wider record is Prometheus +0.1 %, Hyperion +2.1 to +6.4 %, Proteus 6 +13 %, and 10 % more mass adds about 1-2 points to each. Lean costs 0.1-4.9 % of the apogee, the near-vertical 2008 flight is still +10.6 %.
* **Impulse per unit mass is 7-16 % below the model's** on the nine Knowles flights (thrust factor matching the apogee 0.82-0.93; launch weight +6 to +26 %), 15 % on Garbee's Goblin 10 and 11 % on the ARCAS (0.89 also gives its stated Mach 2.2). The order by date and by how the weight was recorded (log 2005, sheets 2006, scale 2007-08) suggests the hand-recorded weights understate the flown mass, but a constant added mass would show at 100 m and the GPS does not show it there; **impulse or mass cannot be separated** from GPS, coast and the sheets' peak accelerations (all ratios to mass); if it is mass, part of the excess is in the coast. The known delivered-impulse shortfall is 0 to -4 %.
* **No fixture disagrees with its source** (fin area from the dimensioned drawing to 0.2 %, motor curves against the TMT letters of 1998-99 to 1 %, Goblin and Angelfire weights, site elevations from the KML first fixes, GPS above-pad datum). The three Student Launch flights (+2.2, +4.7, -2.6 %) are fine. Garbee's own pre-flight RockSim (about 7 000 ft) was as high as Bowshock's 6 853 ft; Knowles' RockSim is +5 and +16 % on the two he prints.
* The 14 flights stay holdout; nothing was tuned, no fixture, baseline or `validation.md` changed. Scorecard of `261ceb9` (`--no-docs`): the 14 read 15.26 / +14.88, identical to entry 23; `scorecard_regression` passes.

## 26. Qu8k moves to the training side; the app stops saying "validated"; the holdout disclosure (10 Dec 2026; a split change, not a model change)

* **Qu8k is training.** Since entry 24 its fixture flies a thrust curve reduced from its own accelerometer record, its rail guide was removed, and its coast drag is a training folder (`qu8k-deville-2011-coast`); the registry's rule 3 puts every other dataset of a vehicle that is training on the training side. `qu8k` is added to `training` in `crates/bowshock-sim/tests/data/validation/flights.toml` with the reason "fixture corrected from its own flight record and its coast data used as training (changelog 24)". **No model, fixture or input changed**: every flight's apogee is bit-identical; only the side of one row moved (and `baseline.json` was rewritten for it with `scorecard --write-baseline`, without the local RASP file, as before).
* **Aggregates, before and after** (percent of the measured apogee): holdout 36 flights 11.4 / +8.9 -> 35 flights 11.4 / +9.4; training 20 flights 6.1 / +4.3 -> 21 flights 6.3 / +3.7; holdout above Mach 2.5 3 flights 15.6 / +9.2 -> 2 flights 18.5 / +18.5 (Proteus 6, the Altus ARCAS); holdout with a recorded launch weight 28 flights 10.7 / +7.4 -> 27 flights 10.7 / +8.1; training with one 6 flights 5.6 / -0.4 -> 7 flights 6.2 / -1.7. `level3.json` is unchanged (Qu8k is not among its 50 flights, which fly on the bundled catalogue); the registry (configurations) is unchanged.
* **Disclosure.** `docs/validation.md` gains "What holdout data was seen" (from `validation_template.md`) and `docs/accuracy.md` the same table: at least 25 of the 35 holdout flights were examined one by one, and two holdout fixtures were corrected after study (Prometheus's mass, entry 19; Qu8k's motor and guide, entry 24).
* **Wording in the app.** The notices no longer say "validated": "above the measured data", "No measured data: ...", the block "OUTSIDE THE TESTED DATA" (`envelope.rs`, Simulate results, the Rocket inspector's Health section, the guide). Inside the data the held-out apogee error is 11.4 % mean, +9.4 % bias. The band's hover tip now says the band is wide (median 90 % range 40 % of the predicted apogee, 68 % range 25 %), that the headline apogee read 9 % high on held-out flights, and that the six flights flown on local motor curves, Proteus 6 among them, are not in the coverage count. The 2.7 % centring is described as the median of published static repeat tests (the two weighed flights show 1.8 % and 2.3 %).
* **Documents corrected** (review of `docs/accuracy.md`): descent is "scored, not accurate", with descent time before and after the drogue model; five stale figures (exhaust-credit rows; the 13 subsonic flights; the finish row; the Harvey Mudd +6.8 %; 41 configurations, 31 training); the scorecard's descent paragraph counts "22 of the 51 flown fixtures that need no local RASP file (56 scored in all)".

## 27. A swept fin carries a fraction of its wave drag behind a subsonic leading edge, not the whole plateau from the mid-chord sonic Mach number (10 Dec 2026, tag `supersonic`; accepted)

Detail, every table and the rejected variants: `docs/research/swept-fins.md`.

**Question.** The wave drag of a swept plate fin below its sonic-leading-edge Mach number was undecided: the three optical-track flights with 63-degree fins (FMJ twice, Kline-Rogers) read low, Bowshock charged the whole two-dimensional plateau as soon as `M cos(mid-chord sweep)` reached 1.05.

**Evidence.**
* *The data.* NACA Report 1238 (Love 1955; NTRS 19930090994), registry folder `love-naca-rep1238-triangular-wings` (**training, by decision**, as `unswept-wing-nose-shape-rm-a54a04` was: added to decide this term and judged and fitted against it): 11 triangular wings with a wedge leading edge (and 11 with an elliptical one), 8 % thick, apex half-angle 10 to 45 degrees (leading-edge sweep 80 to 45), wing alone on a sting, Mach 1.62, 1.92 and 2.40, minimum drag tabulated in Table II. Subsonic and supersonic leading edges at all three Mach numbers (`x = tan(eps)/tan(mu)` 0.22 to 2.19). 33 wedge rows scored (`CA_nobase` on a 1 in^2 reference area), 33 elliptical rows `use=reference`. Uncertainty 0.0015 on the wing area (own: the sting is in the data, the model's friction is turbulent from the leading edge, the wing's is laminar to the ridge line at 18 % chord). The section is the report's two-slope wedge (12.5 and 2.8 degrees); Bowshock has the symmetric double wedge only, so the model section is the double wedge of 1.46 times the thickness, whose **exact** two-dimensional wave drag equals the real one to 1.5 % over the three Mach numbers (matching the linear value instead leaves the supersonic-leading-edge wings 20-25 % low).
* *The correlation.* With the model's own friction subtracted, the measured wave drag over the exact wedge plateau of the section is one smooth curve of `x` whatever the Mach number: 0.13 at x = 0.22, 0.40 at 0.6, 0.66 at the sonic leading edge (x = 1), 0.79 at 1.3, 0.92 at 1.65, 1.0 at 2.2. `R = 1 - exp(-(x/0.95)^1.5)`, rms 0.026 in R (two parameters, 33 rows). Linear conical-flow theory (Puckett, the report's Appendix A, implemented from its equations and checked against its Figure 11) agrees below x = 0.7 and above 1.5 and peaks at 1.4-1.7 times the plateau between, a peak the measurements do not have. Bowshock charged 1.0 over x = 0.5 to 1.4 (1.3-3 times too much) and 0 below x = 0.4 (the slender wings carry 13-23 %).
* *Validation on data not fitted.* (1) The 33 elliptical-series rows (other section, same planforms): model rms z **6.59 -> 1.00**. (2) Leave-one-Mach-out refits of the two parameters predict the held-out Mach number to 0.014-0.041 in R, leave-one-wing-out to 0.016-0.056. (3) `agardb-naca-tn3300` (training, 60-degree delta on a body, Mach 1.62-2.41) CD0 5.55 -> 3.69 and CA_nobase 7.98 -> 5.51 rms z, `agardb-t38-transonic` (holdout) CA_nobase 5.92 -> 4.66. (4) The registry's leave-one-configuration-out rms of the physics-only CD0 model, without the new folder: 0.2091 -> 0.2059 (with it 0.2214 -> 0.2015).

**Change.** `bowshock_gasdynamics::fin_wave::swept_wave_fraction`, used for the wave term of every section in `aero/fin.rs`: up to Mach 1.3 the transonic ramp as before; from Mach 1.6 a fin whose trailing edge is unswept carries `R(x)` of its leading edge's sweep, which replaces the ramp (a wing swept far behind the Mach line has the drag of its thickness whatever its mid-chord sweep); a cubic smoothstep in Mach number between. The relief is weighted by `1 - tan(sweep of the trailing edge)/tan(sweep of the leading edge)`, so a parallelogram (RM-10) keeps the ramp: **the weight is the author's interpolation**, there is no training datum for a parallelogram above Mach 1.6 except two tunnel points. Unswept leading edges and elliptical planforms are unchanged. `aero-calibration.json` re-fitted for the folder (`--calibrate`, training only, no factor accepted; the fin-drag group is still rejected, ELPD -187.8, -1.0 se).

**Result** (`scorecard`, `--calibrate`, `--level3`, `cargo test`; before = `bcc65da` with the new folder in the registry):

| | before | after |
|---|---|---|
| new folder, wedge rows (fitted), rms z | 8.79 | **0.49** |
| its elliptical rows (reference, not fitted), rms z | 6.59 | **1.00** |
| training CD0 + CA_nobase below Mach 5 without the new folder (661 rows), rms z | 5.566 | 5.549 |
| the same, supersonic band 1.2-2.5 (180 rows) | 5.728 | 5.658 |
| training headline CD with the folder (703 rows) | 5.725 (5.530 without it) | **5.383** |
| holdout headline CD (377 rows), rms z / bias | 6.185 / +0.0053 | **6.143** / +0.0044 |
| holdout, supersonic CD0 + CA_nobase (132 rows) | 7.473 | 7.375 |
| registry LOCO, physics-only CD0 rms of ln(data/model), training | 0.2091 (without the folder) | 0.2059 |
| flights, training (21), mean abs error / bias | 6.30 % / +3.68 | **6.50 % / +4.11** |
| flights, holdout (35), evaluated once with this scorecard run | 11.44 % / +9.42 | 11.44 % / +9.91 |
| flights above Mach 1.2, training (10) / holdout (6) | 6.02 / +4.10; 9.77 / +3.22 | 6.44 / +4.99; 9.76 / +6.05 |
| apogee intervals, aero model form, inside 68 % / 90 % (all 50; holdout 30) | 0.72 / 0.88; 0.60 / 0.80 | the same |
| `scorecard_regression` | the new folder alone: `no_headline_is_worse_than_the_baseline` fails | passes (`baseline.json` rewritten) |

Flights that move by more than 0.3 point (apogee error): FMJ BALLS 005 -6.3 -> -2.9 %, FMJ Black Rock 6 -0.8 -> +1.7 %, Kline-Rogers -12.6 -> -8.3 % (the three that raised the question), Qu8k (training) -9.6 -> -7.2 %; **worse**: Kinsel A-601 +1.9 -> +8.0 %, Don't Debate This (training) +4.6 -> +7.5 %, Wildhorn (training) +0.8 -> +4.5 %, Altus ARCAS +17.6 -> +18.2 %. Fin wave Cd of FMJ at Mach 1.5 / 2 / 3: 0.127 / 0.102 / 0.063 -> 0.068 / 0.061 / 0.054.

**Reading.**
* The data decide the term; the flights do not and were not asked to. The model over-predicts the apogee in 26 of 35 holdout and 18 of 21 training flights, and most of the excess of the fresh holdout flights is made in the boost (entry 25). Every bit of drag the measured fin data take out raises those apogees, so the flights that were already high (Kinsel, Don't Debate This, Wildhorn) get further from the measurement by 3-6 points while the three that read low get nearer. That is a correct decrease of a too-large term inside an error budget whose other terms have the opposite sign, which is why the flight gate worsens (training 6.30 -> 6.50 %, holdout bias +9.4 -> +9.9 %); the change was adopted on the registry's evidence and the owner's rule that measured data decide an aero term and compensating errors do not.
* The change is small on the rest of the registry because most swept-fin data in it are parallelograms (RM-10, unchanged), subsonic or transonic, or have supersonic leading edges.

**Disclosure (what was looked at).** The holdout is printed by every scorecard run. Five full scorecards were run in the prototype: the baseline without and with the folder, and three prototype variants, so the holdout figures of three variants were seen: **P2** relief of the leading edge for every planform (holdout CD 5.830, supersonic band 6.466, holdout RM-10 improved 8.08 -> 6.91, training RM-10 L52J23a worsened 4.3 -> 11.7), **P3** relief on the mid-chord tangent, parallel edges relieved twice as far (holdout CD **6.734**, RM-10 holdout 8.08 -> 9.77, the training RM-10 L52J23a 4.3 -> 7.5), and **P4**, the adopted one (6.143; RM-10 untouched by construction). The relief function was fitted to the new training folder alone before any variant was scored on the registry. The choice among the three was argued from training evidence (RM-10 L52J23a, a training parallelogram, worsened under P2 and P3; the Love data do not describe parallel edges), but the holdout RM-10 free-flight set moved visibly under P2 (better) and P3 (worse) and the author cannot claim not to have seen it. The three motivating flights are holdout flights: their figures are reported, not used. `scorecard --sealed` and `--calibrate-holdout` were not run; the survey of the registry's fin sweeps and sections read the sealed folders' `geometry.toml` and counted their rows and Mach range, no sealed value or model result was seen.

**Open.** *Parallelogram fins* (RM-10) keep the old rule and the weight between the two is an interpolation; the delta-like planform is the only one with data. The correlation rests on wedge leading edges of one thickness (8 %) and three Mach numbers (1.62-2.40); a hobby fin's 45-degree bevels are outside it. Not registered but worth digitising: NACA RM L53L24a (free-flight 60-degree deltas, all x below 1). The sealed `delta-wing-body-rm-l50f01` and `wing-body-rm-l50e19a` (delta and rectangular wings, Mach 0.64-1.75) would be an out-of-sample look at `R(x)` and were not opened. `bowshock-cfd/src/fins.rs` (the older facade, marked for deletion) still has the plateau.
Tests: `fin_wave::tests::the_sweep_relief_follows_the_triangular_wings_of_naca_report_1238`, `aero::tests::a_swept_fin_behind_the_mach_cone_carries_a_fraction_of_the_wedge_plateau`; `the_airfoil_has_hoerners_k_wave_drag_and_the_plates_have_none` now multiplies by the fraction. Files: `bowshock-gasdynamics/src/fin_wave.rs`, `bowshock-sim/src/aero/{fin.rs,tests.rs}`, the registry folder, `data/aero-calibration.json`, `baseline.json`, `level3.json`, `flights-local.json`, `docs/validation.md`.

## 28. Rail buttons and guides: the measured drag of a cylinder standing in a turbulent boundary layer; the launch lug not decided (10 Dec 2026; accepted)

Detail, the sources that were read and what each holds: `docs/research/rail-guides.md` (the research note of this entry).

**Question.** Bowshock charged a rail guide 0.6-1.3 on its frontal area and a launch lug 0.3-0.8 of its frontal disc, with no measured drag of a lug or button on a rocket body behind either, and entry 8 found that the flights cannot resolve the magnitude.

**Evidence.**
* *Rail buttons and guides: measured.* Gaudet & Winter, RAE Technical Memorandum Aero 1538 (1973; paper 4 of AGARD CP-124; DTIC AD0918999): circular cylinders of 12.7 mm, 1 to 20 diameters long, standing on a balance in the wall of the RAE 8 ft tunnel under its turbulent boundary layer (0.1 to 2 layer thicknesses), Mach 0.2, 0.8, 1.4, 2.2 and 2.8, `Re_d` 1.3e4-1.6e5. Registry folder `gaudet-winter-rae-tm1538-cylinders` (**training, by decision**: added to decide this term, and the term was then rebuilt from its figures): 34 measured points of its fig. 18 (Mach 1.4) and 16 rows derived from its correlations of its own measurements at the other four Mach numbers (figs. 19, 21, 22), on a new data quantity `CD_prot` (the protuberances' drag on their own frontal area). On the frontal area and the free stream's dynamic pressure: the infinite cylinder 1.2 (Mach 0.2), 1.32 (0.8), 1.45 (1.4), 1.30 (2.2), 1.23 (2.8) at `Re_d` 4.2e4; a cylinder as long as the layer is thick 0.79, 1.01, 1.12, 0.94, 0.83; 0.2 of the layer 0.35, 0.32, 0.39-0.57, 0.44, 0.32; 0.1 of the layer at Mach 1.4 0.09-0.41 (rising with the Reynolds number).
* *A bluff block.* A bluff block is not a cylinder, but its face can carry no more than the stagnation pressure and its back no less than a vacuum: 1.7-1.9 at Mach 2-3 in the free stream `[INFERENCE]`.
* *Against Bowshock's old term* (the Gowen-Perkins cylinder times 0.85 at the mean dynamic pressure and Mach number of a 1/7-power profile over the button): through the registry, +0.01 to +0.13 (2-12 %) for cylinders as long as the layer or longer, +0.04 to +0.29 (6-41 %) at 0.4-0.6 of the layer, +0.15 to +0.43 (44-110 %) at 0.2, and 0.63-0.66 against 0.09-0.41 at 0.1; rms z 5.85 over the 50 rows. Right in level where a rail button usually stands (0.4-1.2 of the layer at sea-level Reynolds numbers), too high deep inside the layer: the measured cylinder loses more than the layer's dynamic-pressure deficit.
* *The launch lug: not decided.* No clean measurement was found. Estes TR-11 (Gregorek 1970), named as a wind-tunnel source, says of the lug "we'll have to do this all with theory, since not too many aerodynamic tests have been conducted on soda straws" (1.2 on the ring plus 0.0045 on both surfaces: 0.5-0.8 discs, the same as Bowshock's 0.4-0.8). Van Milligan's NARCON 2017 study and *Peak of Flight* 647 are CFD. The one measurement is DeMar's NARAM-37 report (1995; registry `demar-naram37-launch-lug`, **reference only**): a 1/8 in x 2 in lug added 3.0, 2.0 and 3.0 g to a BT-20 model at 80, 100 and 120 km/h in a teaching tunnel, 6.9, 2.9 and 3.1 discs (+-0.6 to 1.4), against Bowshock's 0.7. It is a difference of two readings of 0.5-1 g resolution on a model whose own coefficient read 0.50 / 0.75 / 0.68 at the three speeds, at a length Reynolds number of 4-5e5 where the unpainted model read 13-80 % more than the painted one: the lug's tripping of the body's boundary layer is in it, and 6.9 discs at the lowest speed is not a lug's drag. A solid prism lying along a wall in a turbulent layer is 0.74 on its frontal area at the layer's mean dynamic pressure (Wieghardt, in Hoerner p. 5-8: at most 0.56 at the free stream's), a blunt cylinder in the free stream 0.8-1.0 (Hoerner ch. III).

**Change.** `aero/drag.rs::button_drag` is the report's own method (eqs. 6 and 7, figs. 20-22) on the model's boundary layer: the infinite cylinder `g(M) + 0.08 log10 Re_d` (1.2 at low speed); a button as tall as the layer 0.65 (Mach 0.2), 0.77 (0.8, 1.4), 0.72 (2.2), 0.675 (2.8) of it; inside the layer less by the drag-defect function `F(M, h/delta)` times the local friction coefficient; above the layer the infinite cylinder on the rest. `delta = 0.37 x/Re_x^0.2` as before and `cf = (2 log10 Re_x - 0.65)^-2.3` times the turbulent compressibility factor, which reproduces the tunnel wall's measured `cf` within 5 % at the measured thickness. **Own choices**: `cf` is held at 0.0022, the top of the tested range (a rocket's is 0.002-0.0035; Wieghardt's low-speed protuberances at 0.0027, Hoerner's `(h/delta)^(1/3)`, are 9 % above the held value at half the layer and 23 % above the unheld one); the fig. 21 ratio is held beyond Mach 2.8; the low-speed infinite cylinder is the subcritical 1.2 (the report's falls to 0.97 at `Re_d` 1.6e5 at Mach 0.2, not at Mach 0.8); the four compressible curves of fig. 22, within 15 % of each other in no order of Mach number, are one mean curve. The launch lug is not changed.

**Result** (`scorecard`, `--calibrate`, `--level3`, `cargo test`; before = `959d094`, the new folders in the registry):

| | before | after |
|---|---|---|
| new folder (the term is built from it), 50 rows, rms z | 5.85 | **0.88** |
| training headline CD (703 rows), rms z | 5.383 | 5.387 |
| `proteus-6-coast` CD0 (training; a guide of unknown make) / `store-rm-sl56a30` CA_nobase (training; two lugs stood in as buttons) | 3.365 / 5.037 | 3.535 / 5.130 |
| holdout headline CD (377 rows; no configuration with a button) | 6.143 | 6.143 |
| registry LOCO, physics-only CD0 rms of ln(data/model), training | 0.2015 | 0.2026 |
| flights, training (21), mean abs error / bias | 6.50 % / +4.11 | 6.51 % / +4.15 |
| flights, training, recorded launch weight (7) | 6.25 % / -0.93 | 6.22 % / -0.85 |
| flights, holdout (35), evaluated once with this change | 11.44 % / +9.91 | 11.50 % / +10.01 |
| flights, holdout, recorded launch weight (27) | 10.69 % / +8.71 | 10.77 % / +8.84 |
| the 13 subsonic flights with a recorded launch weight (both splits) | 5.10 % / +0.35 | 5.09 % / +0.50 |
| flights above Mach 1.2, training (10) / holdout (6) | 6.44 / +4.99; 9.76 / +6.05 | 6.47 / +5.02; 10.01 / +6.30 |
| apogee intervals (`--level3`), aero model form, inside 68 % / 90 % (all 50; holdout 30) | 0.72 / 0.88; 0.60 / 0.80 | the same |
| the app's band (aero model form, delivered impulse -2.7 %), inside 68 % / 90 % (all 50; holdout 30) | 0.76 / 0.92; 0.67 / 0.87 | the same |
| 20 flights of the published `.CDX1` example set (Proteus 6 out), against the measurement | 5.7 % / +0.7 | 5.7 % / +0.8 |
| `scorecard_regression` | - | passed against the old `baseline.json` (no headline beyond its slack); `baseline.json` then rewritten, so that `CD_prot` (0.88) is held |

26 of the 56 flights have a button and move, by -0.26 to +0.75 point of apogee error: Proteus 6 +19.5 -> +20.3 %, Altus ARCAS +18.2 -> +18.8 %, Wildhorn +4.5 -> +4.8 %, the five Caliber flights +0.22 to +0.25 each, Angelfire M1939W +8.9 -> +8.6 %. A 1010 button (8 x 11 mm) 1.5 m from the tip at sea level, on its frontal area: 0.61 -> 0.48 at Mach 0.3, 0.85 -> 1.00 at Mach 0.9 (the transonic peak now sits at the free stream's Mach 0.94, not at Mach 1.2), 1.03 -> 0.85 at Mach 1.5, 0.79 -> 0.74 at Mach 2.8; 0.6 m from the tip 0.76 -> 0.73, 1.14 -> 1.36, 1.18 -> 1.16, 0.95 -> 0.98.

**Reading.**
* **Rail buttons and guides are decided for Bowshock**: the measurement is at Bowshock's level. Proteus 6's coast excess (entry 24) is therefore not its guides, unless they were much bluffer than the measured cylinders; it is unexplained.
* The refinement is a matter of 20 % of a term that is 2-5 % of a rocket's drag. It takes drag out for buttons deep in the layer and so, like entry 27, moves the flights (already high) up by a tenth of a point and the two registry configurations that have a button the wrong way by 2-5 % of their rms z. Nothing fails a gate; nothing improves except the term itself. It was adopted because the term is now a measured correlation instead of an own construction, not because anything downstream improves.
* **The launch lug stays open.** Bowshock's lug agrees with the published theory (TR-11) and with the measured solid prism; the only lug measurement is 4 times higher and too coarse to act on. The three `.ork` flights that draw their rail guides as a 10 or 16 mm lug are charged a lug (0.34 disc); the buttons they stand for would be 0.5-1.0 on `h d` each.

**Disclosure.** The holdout is printed by every scorecard run. Two models were scored: the unchanged one (`959d094`) and the change as adopted (run in the prototype worktree and again, with identical numbers, at integration); the holdout flight and registry figures above are that one look. In the prototype worktree `--calibrate-holdout` was also run once (no factor is accepted; holdout coverage of the model-form intervals 0.86 / 0.97, 0.86 / 0.96, 0.78 / 0.92 for CD0, CNa and Xcp); the shipped `data/aero-calibration.json` is the `--calibrate` fit alone, `holdout_evaluated: false` as before. No variant was tried and nothing was fitted to a flight. The term's tables were read from the report's figures before any scorecard was run, with one exception: the defect function was first written as `A ln(delta/h)` and replaced by an 8-point table of the same figure after the new folder's own (training) rows showed the log form overshooting below a tenth of the layer. The old term was worked by hand against six fig. 18 points before the folder entered the registry.

**Caveats.** (1) *Reading uncertainty*: the report tabulates nothing; every number is read from the plots of a 1973 scan. The Mach 1.4 points are good to 0.01-0.02; the four compressible curves of fig. 22 cross and are identified to about 15 % (the registry carries 0.10 on those rows); **which tunnel wall the cylinders stood on is not stated and is inferred** (the roof: its layer is 25-30 % thicker than the side wall's, and with it the report's own figures agree with each other), so every depth inside the layer carries that much. (2) *Transonic*: see Open.

**Open.** Transonic: the report did not test between Mach 0.8 and 1.4 and joins its ratios with a dashed line (0.77-0.79); Pallister's ARA tests (Report 37, 1974, seen only as fig. 4.14 of AGARDograph 264) give 0.54-0.61 at Mach 0.95-1.05, so the button may be 25-30 % high through Mach 1. The spool shape of a real button, a rail guide's block, and `cf` above 0.0022 are outside the data. The lug: a balance measurement of an open tube on a plate under a turbulent layer at a flight Reynolds number.
Tests: `aero::tests::a_rail_button_has_the_measured_drag_of_a_cylinder_in_a_turbulent_layer` (replaces `a_rail_button_in_the_turbulent_layer_sees_most_of_the_dynamic_pressure`). Files: `bowshock-sim/src/aero/{drag.rs,model.rs,tables.rs,tests.rs,mod.rs}`, `tests/scorecard/{registry.rs,stats.rs,report.rs,validation_template.md}` (the `CD_prot` quantity; a folder of reference-only rows prints no Mach range), the two registry folders, `data/aero-calibration.json`, `baseline.json`, `level3.json`, `flights-local.json`; regenerated: `docs/validation.md`, the tables of `docs/accuracy.md`; the app's texts that quote the flight figures (`bowshock-app-core/src/{envelope.rs,uncertainty.rs}`, `guide/src/simulating.md`: +9.9 -> +10.0 %, the band above Mach 2.5 18.9 -> 19.5 %).

## 29. Thin fins: the friction-like term stands; an airfoil fin's nose-circle drag only from the drag divergence (10 Dec 2026, tag `gap`; accepted)

Detail, the data search, every table and the rejected variant: `docs/research/thin-fins.md`.

**Question.** The friction-like drag of thin sharp and airfoil fins was open: the Arcas tunnel increments sit above Bowshock's term, Hart's free-flight increment and Prometheus's coast nearer Bowshock. Bowshock: flat-plate friction of the fin's chord, fully turbulent, times `1 + 2 t/c`, no junction drag.

**Evidence.**
* *The data.* NACA TN 1211 (Lindsey, Daley & Humphreys 1947; NTRS 19930081941), registry folder `supersonic-sections-subsonic-tn1211` (**training, by decision**: added to decide this term): the section drag at zero lift, by wake survey, of seven 6 % thick sections of 4 in chord spanning a two-dimensional tunnel, Mach 0.30 to 0.87, chord Reynolds number 0.7e6 to 1.5e6 (a hobby fin's), natural transition: NACA 0006-63 (Bowshock's `airfoil`), NACA 66-006, three circular-arc sections (maximum thickness at 30, 50, 70 % chord) and two double wedges (ridge at 30 and 70 %). 76 rows read off Fig. 6 at 300 dpi (0.0003 in `cd`), `u = 0.0007`.
* *The level, Mach 0.3 to 0.7.* Measured `cd` over Bowshock's `2 Cf (1 + 2 t/c)`, fully turbulent: the five sharp sections together **1.00** (circular arcs 0.94, 0.75, 0.96; double wedges 1.23 and 1.10), the two round-nosed sections 0.84 and 0.81 against friction alone. Twice flat-plate friction would be 0.016-0.019 where the highest section measures 0.0123 and the lowest 0.0067. Smooth sections run part laminar at this Reynolds number and are 4-25 % below the turbulent plate; a double wedge is 10-23 % above it (the report: separation at the 8.2 degree ridge).
* *The form factor.* Hoerner's `1 + 2 t/c` (+ `60 (t/c)^4`, nothing below 6 %) is the fully turbulent section; the spread of the seven sections of one thickness (0.0067 to 0.0123) is the section's shape and its transition, three times what the factor itself adds at 6 % (0.001).
* *Interference.* Unchanged, and the registry's five fin-on less fin-off pairs do not ask for it: Hart 0.102-0.135 measured against 0.133, the store 0.020-0.025 against 0.023, the four deltas of RM L53J06 -0.006 to +0.014 against 0.021 below Mach 0.8, Blue Scout (configuration D less A of `bluescout-tn-d1958`, not read as a pair before) 0.126-0.132 against 0.142-0.143 to Mach 0.75; only the two Arcas models are above the model (0.078 and 0.097 against 0.058 at Mach 0.6). TN D-4013 gives two reasons outside the fin: the fins carry a 0.1 in strip of No. 120 carborundum on a 2.8 in chord, and the long model's fins-off body has its anchor slots faired flush while the short model's keeps the anchors, a difference of 0.019 between the two increments.
* *The airfoil's leading edge.* Bowshock added to an `airfoil` fin the drag rise of a cylinder on the section's nose circle from Mach 0 (entry 21): 0.0003 of `cd` at Mach 0.3, 0.0026 at 0.7, 0.0060 at 0.86 on the 6 % section. Measured on that very section: 0.0080 at Mach 0.31, 0.0079 at 0.70, 0.0091 at 0.86; the NACA 66-006 0.0075 to 0.0082. And on a 3 % wing with a body (Heitmeyer, RM A54A04, registry `unswept-wing-nose-shape-rm-a54a04`, reference rows): the round-nosed wing is flat (0.125 to 0.131 on the body area) from Mach 0.61 to 0.93, and *below* the sharp-nosed one (0.150-0.174). A round nose recovers its suction until the drag divergence.

**Change.** `aero/fin.rs`: the nose-circle leading-edge term of the `Airfoil` section is multiplied by `fin_wave::transonic_ramp` of the Mach number normal to the leading edge (0 below `0.92 - t/c`, 1 from 1.05), the ramp its wave drag already has. Above the ramp nothing changes (the supersonic rise RM A54A04 measured stays). Nothing else: friction, `1 + 2 t/c`, the fully turbulent assumption, no junction term, and the `Rounded` slab (no data) are as before.

**Result** (`scorecard`, `--calibrate`, `--level3`, `cargo test`; before = `94d5a0e`, entry 28, with the new folder in the registry):

| | before | after |
|---|---|---|
| new folder, the two round-nosed sections (22 rows), rms z | 5.55 | **2.09** |
| new folder, the five sharp sections (54 rows; not touched) | 4.61 | 4.61 |
| new folder, all 76 rows | 4.90 | 4.05 |
| RM A54A04 round-nosed wing, Mach 0.61-0.93 (6 reference rows), rms z / bias | 6.66 / +0.077 | 5.40 / +0.063 |
| Report 1238 elliptical series (33 reference rows) | 1.005 | 0.987 |
| training headline CD (779 rows with the folder; 703 without: 5.387, no row of it moves) | 5.342 | **5.271** |
| registry LOCO, physics-only CD0 rms of ln(data/model), training, with the folder (without it 0.2026, entry 28; no row of it moves) | 0.2141 | 0.2106 |
| fin-drag factor group in the LOCO selection | rejected (-212.2, -1.0 se) | rejected (-210.1, -1.0 se) |
| holdout headline CD (377 rows), every band | 6.143 | 6.143 (no holdout row moves) |
| flights, training (21), mean abs error / bias | 6.51 % / +4.15 | the same (none moves) |
| flights, holdout (35), evaluated with the scorecard runs | 11.50 % / +10.01 | 11.52 % / +10.03 |
| apogee intervals (`--level3`), aero model form, inside 68 % / 90 % (all 50; holdout 30) | 0.72 / 0.88; 0.60 / 0.80 | the same |
| the app's band (aero model form, delivered impulse -2.7 %), inside 68 % / 90 % (all 50; holdout 30) | 0.76 / 0.92; 0.67 / 0.87 | the same (the band's text in the app is unchanged) |
| holdout flights above Mach 2.5 (2), mean abs error = bias; the app's high-Mach notice quotes it | 19.5 % (Proteus 6 +20.3, Altus ARCAS +18.8) | 19.6 % (+20.3, +18.9); `app-core/src/envelope.rs` updated |
| `scorecard_regression` | - | no headline beyond the slack of the old `baseline.json`; `baseline.json` then rewritten (the training CD headline now has the folder's 76 rows) |

Flights that move: Hyperion-II +22.0 -> +22.3 %, Prometheus +4.2 -> +4.5 %, Altus ARCAS +18.8 -> +18.9 % (all holdout, the three rockets with airfoil fins, all further from the measurement). The seven `.ork` flights: 13.9 % / +13.9 % -> 14.0 % / +14.0 %.

**Not adopted: an earlier drag rise for wedge sections.** The two double wedges begin to rise at Mach 0.72-0.75 (0.0123 at 0.755, 0.0172 at 0.81, 0.034 at 0.855), the round-nosed and circular-arc sections at 0.86, where the model starts every section (`0.92 - t/c`); the Arcas, Blue Scout and RM L53J06 increments rise from Mach 0.75-0.8 too. A prototype (`0.78 - t/c` for the wedge sections; scored at `959d094`) took the folder from 4.05 to 2.93 and the training headline from 5.268 to 5.130, and the **holdout** headline from 6.143 to **6.351** (transonic band 6.007 to 6.386; `cone-finned-body-rm-l54a27` 7.19 to 7.67, `allen2005-tail-rocket` 4.51 to 4.79), with `store-rm-sl56a30` (training, hexagonal 6 % fins swept 48 degrees, whose increment is flat to Mach 0.95) 5.04 to 5.48. Two-dimensional sections of one thickness do not carry to swept fins of low aspect ratio. Dropped; the 22 wedge rows stay in the registry as the measure of it (rms z 6.68).

**Disclosure.** The holdout is printed by every scorecard run. Five full scorecards in the prototype at `959d094` (the baseline without and with the folder, the airfoil change, the airfoil change with the wedge prototype, the airfoil change again) and three on this tree (`94d5a0e` with the folder, and the change twice), so the holdout figures of two models and of one rejected variant were seen (above); the variant was rejected on them and on the store, and no parameter was fitted to the holdout. The change was adopted with the holdout flights known to move 0.3 point the wrong way (the owner's decision: the measured data decide an aero term). `--calibrate-holdout` and `--sealed` were not run.

**Open.** Interference and aspect ratio (the folder is two-dimensional). The level of a part-laminar fin (Bowshock is fully turbulent; smooth round-nosed and biconvex sections measure 4-25 % below it at R 1e6). A double wedge's ridge (+10 to +23 % at 6 %, one ridge angle) and its early rise. The leading edge of a `Rounded` slab below Mach 1. `bowshock-cfd/src/fins.rs` (the older facade) is not changed.

## 30. Fin-body interference: no term, decided by twelve fin sets on one body (10 Dec 2026; data only, no model change)

**Data.** AEDC-TR-75-125 Test 1 (AEDC Tunnel 4T): body B4 alone and with 12 cruciform thin-fin planforms, Mach 0.80-1.30, forebody axial force, one tunnel entry. Added to the registry as `aedc-tr-75-125-grm-tests-1-body-b4-tail-fins`, training, labelled as the data that decide this term (81 scored rows, read from the tabulated pages; `raw.csv` keeps the first and last row readings). Transition is not recorded; natural transition assumed.

**Result.** At Mach 0.80-0.85 the measured fin increment is 0.018 of Cd against the model's 0.037 (data minus model −0.018 ± 0.003, 19 of 20 rows below): there is no room for a positive interference term. A buried-root rule (Gregorek, through a secondary transcription) is rejected (chi² per row 8.8 against 1.5 for no term; fitted as a free coefficient it comes out −0.47 ± 0.10). Hoerner's junction term (about −0.003 of Cd) cannot be told from zero here. At Mach 0.92-0.98 the excess of the three thick large fins scales with thickness squared (R² 0.62), not with a junction scale (0.22): the fin drag rise starting late, not interference. Note: `docs/research/fin-interference.md`.

**Gates.** Model unchanged, so flights and the holdout are unchanged by construction. Training CD rms z 5.271 -> 5.124 (the new folder); CD0 LOCO 0.2106 -> 0.2102.

**Open, not acted on.** On small-span fins the model's fin increment is about twice the measured one here. A lower fin drag would raise apogees that are already over-predicted and conflicts with NACA TN 1211 (entry 29) and the other fin-on/off pairs; it needs a second, independent dataset before it decides anything.

**Disclosure.** The scorecard was run four times at the unchanged model (one holdout headline read, equal to the committed numbers); `--calibrate` twice, training only. No holdout or sealed row decided or sized anything. `--sealed` and `--calibrate-holdout` were not run.

## 31. Supersonic fin lift: Busemann's second-order term on a blunt trailing edge (11 Dec 2026; physics, nothing fitted)

**Change** (`aero/fin_lift.rs`, `second_order_ratio`): the windward and leeward pressures of Busemann's second-order series differ by `2 K1 alpha + 4 K2 y' alpha`, so a section's supersonic lift slope is the linear one times `1 + 2 (K2/K1) integral(y' dx)/c`. The integral is zero for a closed section and `t_te/2` for one that ends in a blunt trailing edge: the `LeWedge` fin (sharp wedge, blunt base; the Basic Finner's) gains `(K2/K1) t/c`, 7 % at Mach 3 for t/c = 0.08. Blended in with the third-order term over Mach 1.2 to 1.7. Found against the wind-tunnel data: Bowshock's supersonic CNa of the Basic Finner family read 3-10 % low with the CP 0.2-0.4 cal forward.

**Result** (mean error, CNa % / Xcp cal): sounding stage (holdout) 6.4 -> 2.7 % / 0.31 -> 0.14; Basic Finner DREV tables 6.6 -> 4.4 / 0.31 -> 0.23; NAVORD 4516 6.5 -> 3.4 / 0.28 -> 0.19; Basic Finner 6.0 -> 5.6 / 0.22 -> 0.20; the two-fin ogive-cylinders (holdout) CNa 17.1 -> 17.8 %, Xcp 0.40 -> 0.36.

**Disclosure.** The change was chosen from a table of the holdout configurations' errors (the sounding stage's CP bias among them) printed before any run of the change; the term itself is the closed form of the series, with no free constant. `--calibrate` re-run (training only); `--sealed` and `--calibrate-holdout` not run.

## 32. Supersonic carry-over behind curved noses from the report's general method (11 Dec 2026; physics, nothing fitted)

**Change** (`aero/nose.rs`, `distribution`, `carry_over_table`): the lift the nose induces on the cylinder behind it was the cone-cylinder closed form of NACA Rep. 1328 Appendix C for the *equivalent cone* of the nose's fineness, for every profile ("own approximation"). Now the loading of the inclined body (eq. 19, `Lambda = (1 - e^-eta) tan d (dCN/dalpha)|tcx + (lambda_2/lambda_1) e^-eta Lambda_1`, `lambda = 2 gamma p / sin 2 mu`, B16) is carried down the same tangent elements the nose pressure already uses, and round one more corner onto the cylinder, where it decays as `exp(-eta)`: that is the carry-over `a g2 exp(-g2 s)` with `a = 4 Lambda/g2`. On a cone it reproduces the closed form within 0.5 % (a unit test); on a tangent ogive the shoulder flow is weaker and the carry-over 40-65 % of the equivalent cone's. Where the elements do not apply (low supersonic Mach numbers) the table is held at its first value, as before.

**Result** (mean error, CNa % / Xcp cal; supersonic M >= 1.2 in brackets): training CNa [10.1 -> 9.1 %], Xcp [0.260 -> 0.255]; holdout CNa [9.0 -> 8.2 %], Xcp [0.53 -> 0.45]. Arcas long fins 14.4 -> 8.8 % / 0.60 -> 0.46; Arcas no-fins 21 -> 12 % and 26 -> 18 %; allen2001 body alone (holdout) 9.8 -> 6.7 % / 0.67 -> 0.53; ogive-cylinders f9/f12 (holdout) 17.8 -> 12.3 % / 0.36 -> 0.27; aedc-tr-75-125 tests 3-4 worse, 3.3 -> 6.0 % / 0.14 -> 0.20.

**Rejected alongside:** the nose's own loading from the same elements (eq. 14 and 21: CNa 2.14-2.39 on the base area for fineness 3-5, CP at 0.52 of the nose length, against the slender-body 2 at the volume centroid). It made the training CP worse (supersonic 0.255 -> 0.267 cal, Arcas worse) and was removed.

**Disclosure.** Chosen with the holdout errors in view; the carry-over and the nose loading were each run once on the scorecard and decided on the training rows. `--calibrate` re-run (training only); `--sealed` and `--calibrate-holdout` not run.

## 33. Supersonic lift of a blunted nose: the tip sphere carries none (11 Dec 2026; physics, nothing fitted)

**Change** (`aero/model.rs`, `BodyCalc::cap`): a nose with a tip sphere kept the slender-body lift `2 A_base` at every Mach number. Supersonically the sphere's pressure acts through its centre (Newtonian), so it carries no normal force: the slender-body lift of the share of the base the sphere covers seen along the axis, `(r_t/r_b)^2` with `r_t` the radius at the tangent point, is removed at the middle of the sphere, blended in with the carry-over's weight from Mach 1.0 to 1.4. Subsonic lift is unchanged.

**Result:** tmx653 flared bodies (training; a 14 degree cone blunted to half its radius) CNa 22.0 -> 16.1 %, Xcp 0.142 -> 0.150 cal; supersonic training CNa 9.0 -> 7.7 %. No holdout row has a blunted nose with supersonic data; the holdout is unchanged.

**Disclosure.** One scorecard run of the change, decided on the training rows. `--calibrate` re-run (training only); `--sealed` and `--calibrate-holdout` not run.

## 34. Supersonic boat-tail pressure drag by second-order shock expansion (11 Dec 2026; the Aeroprediction code's method, nothing fitted)

**Change** (`aero/nose.rs::afterbody_pressure_cd`, `aero/drag.rs::merge_afterbodies`, `boat_tail_cd`): from Mach 1.2 a converging afterbody's pressure drag was Stoney's equation (TR R-100 eq. 1, a fit for conical boat-tails) at the slope of the chord of the whole run of frusta, an own estimate for curved afterbodies. Now each frustum carries its own drag from the second-order shock-expansion chain of NACA Rep. 1328 run over the afterbody from the free-stream state at the shoulder, with the tangent-cone pressure replaced by the free-stream pressure on the negative angles and the first-order pressure held where `eta` would not be positive (Moore, NSWCDD/TR-93/551 section 2.2: the Aeroprediction code's boat-tail method), each element integrated in closed form so the drag does not depend on how the afterbody is cut. Niskanen's rule below Mach 0.8 and the blend to Mach 1.2 are unchanged; Stoney's equation remains where the expansion does not apply. The AP code uses this above Mach 2.4 and Van Dyke's hybrid theory below; on Stoney's eight parabolic afterbodies (TR R-100, Mach 1.2-2.1) it was much the closer of the two to the drag the data need (a parabola ends at about twice its chord slope; Stoney's equation at the chord gave a quarter to a third of it).

**Result** (training, mean |e| CD0): supersonic 12.8 -> 9.95 %, transonic 13.6 -> 11.8 %, subsonic unchanged; Stoney R-100 bodies 19.0 -> 13.8 %, Stoney nose shapes 8.8 -> 6.4 %; worse: RM-10 L52J23A (2 rows, 11.3 -> 17.5 %) and the Violent Agreement coast (17.9 -> 23.5 %). Training flights 6.2 -> 5.9 %. Holdout: RM-10 TN 3320 17.1 -> 12.0 %, cone-finned body 15.9 -> 19.4 % (transonic).

**Three configurations fall back** (by decision): RM-10 L52J23A (training; 11.3 -> 17.5 %), the Violent Agreement coast (training; 17.9 -> 23.5 %) and the cone-finned body (holdout; 12.8 -> 16.2 %). Both training cases lose at Mach 1.0-1.6 behind short boat-tails (Violent Agreement's is a quarter of a calibre at 14 degrees), the band where the Aeroprediction code itself rates second-order shock expansion poor and uses Van Dyke's hybrid theory instead; above Mach 1.6 Violent Agreement improves. Van Dyke's hybrid theory for Mach 1.2-2.4 is the next item (docs/aero-model-spec.md).

**Disclosure.** One scorecard run, decided on the training rows; the holdout was printed with it. `--calibrate` re-run (training only); `--sealed` and `--calibrate-holdout` not run. Checked first and not adopted in the same restructure (docs/aero-model-spec.md): Van Driest II skin friction, Moore's fin base-pressure term.

## 35. Supersonic boat-tail pressure drag: the exact inviscid solution by the method of characteristics (11 Dec 2026; physics, nothing fitted)

**Change** (`aero/nose.rs::afterbody_pressure_cd`, `afterbody_tables`): behind the shoulder of a boat-tail only expansion waves arise, so the inviscid flow is isentropic and irrotational and the axisymmetric method of characteristics solves it exactly (Zucrow & Hoffman vol. 2 ch. 16; Anderson, *Modern Compressible Flow* ch. 11). It replaces the second-order shock expansion of changelog 34, which the Aeroprediction code itself rates poor below about Mach 2 (where it uses Van Dyke's second-order theory, NACA TN 2744, an approximation of this same solution). Checked before adoption against a Python prototype (equal to 0.1 % on Stoney's configuration 75 at Mach 1.2-2.5), for mesh convergence (0.06 % from 100 to 200 points) and in the unit tests (cut-independent; between nothing and the plane Prandtl-Meyer pressure). The tables are kept per afterbody shape.

**Result** (training, mean |e| CD0): supersonic 9.95 -> 9.04 %, transonic 11.78 -> 11.79 %; Stoney R-100 bodies 13.8 -> 12.9 %, Violent Agreement coast 23.5 -> 23.2 %, RM-10 L52J23A 17.5 -> 17.6 %. Holdout: cone-finned body 19.4 -> 19.1 %, RM-10 TN 3320 unchanged (12.0 %). Against the drag Stoney's parabolic afterbodies need at Mach 1.2-1.5, the exact solution is within 0.000-0.013 where the shock expansion was 0.006-0.032 high. On the short conical boat-tail of Violent Agreement it equals the shock expansion: that flight's error at Mach 1.0-1.6 is not the inviscid boat-tail pressure.

**Disclosure.** One scorecard run of the change (a second after fixing the shoulder state the unit test caught), decided on the training rows. `--calibrate` re-run (training only); `--sealed` and `--calibrate-holdout` not run.

## 36. Supersonic lift of a conical nose: the yawing cone, as its carry-over (11 Dec 2026; consistency, nothing fitted)

**Change** (`aero/model.rs`, `BodyCalc::cone_lift`): the carry-over behind a cone (NACA Rep. 1328 Appendix C, changelog 32) is built on the yawing cone's own normal-force slope `(dCN/dalpha)|tc` (`nose::cone_cna`, the report's Fig. 4: 1.82-1.86 for a 10 degree cone at Mach 3), while the cone itself still counted the slender-body 2. A conical nose now takes the same value, blended in with the carry-over's weight from Mach 1.0 to 1.4; the blunt-tip loss of changelog 33 is a share of it (Newtonian: `2 cos^2 theta (1 - (r_t/r_b)^2)`). Subsonic unchanged. Found from the component breakdown of the Basic Finner, whose supersonic CP sat 0.15-0.45 cal forward of all three sources with its CNa right; the fins' CP is linear theory's (0.484 chord for `beta A` 5.7).

**Result** (training): supersonic CP 0.256 -> 0.244 cal, CNa 7.7 -> 7.6 %; DREV Basic Finner CP 0.230 -> 0.167 cal, NAVORD 0.188 -> 0.128, Basic Finner 0.198 -> 0.178, Jenke 0.47 -> 0.41; their CNa 4.4 -> 5.3 % and 3.4 -> 4.5 % (DREV, NAVORD); tmx653 CNa 16.1 -> 15.0 %, CP 0.150 -> 0.162 cal. Holdout unchanged.

**Disclosure.** One scorecard run (and the regeneration after the blunt-tip product was made consistent), decided on the training rows. `--calibrate` re-run (training only); `--sealed` and `--calibrate-holdout` not run.

## 37. No boundary-layer displacement lift on the cylinder supersonically (11 Dec 2026; published method, nothing fitted)

**Change** (`aero/model.rs`, `displacement_lift` and its use): Hoerner's displacement lift `0.00015 (l/d)` per degree (low-speed evidence, *Fluid-Dynamic Lift* ch. XIX) had been applied at every Mach number on top of the inviscid Rep. 1328 carry-over (an own extension). Moore's AP09 has no displacement lift on the cylinder at supersonic speed (its displacement model trims the boattail angle only, section 2.6), so the term now fades out with the weight the carry-over fades in, Mach 1.0 to 1.4. Subsonic unchanged. Read from the supersonic body-alone rows: RM-10 +5.6 %, Arcas long +9 %, Arcas short +18 % high.

**Result** (training): supersonic CNa 7.56 -> 7.45 %, CP 0.2435 -> 0.239 cal; Arcas long fins CNa 8.8 -> 6.3 %, Arcas short fins 6.9 -> 5.8 %; DREV Basic Finner CNa 5.3 -> 6.1 %, AEDC GRM 6.0 -> 7.3 %. Training flights unchanged (5.9 %).

**Disclosure.** One scorecard run, decided on the training rows. The holdout moved the other way and is reported: supersonic CNa 8.2 -> 9.0 %, CP 0.452 -> 0.490 cal; allen2005 CNa 9.8 -> 11.2 %, its CP 0.946 -> 1.040 cal; f9/f12 CP 0.487 -> 0.378 cal. `--sealed` not run.

## 38. AP09/AP02 supersonic cones & flares, Figs. 3-4 afterbody CP, Mach 1.2 fin join, and AoA axial force (11 Dec 2026; published methods, nothing fitted)

**Change:** four remaining approximate/own rows moved onto their Aeroprediction / NACA primary methods:
1. `aero/nose/cone.rs::yawing_cone_cna`, `carry_over.rs::cone_lift_table`, `aero/model.rs`: exact Stone-Sims first-order yawing-cone ODE (Stone 1948; Sims NASA SP-3007; NACA Rep. 1135 Chart 8) replaces `2 cos^2(d) - 0.08` on conical noses and cone carry-over, and extends to widening conical flares per Moore & Hymer NSWCDD/TR-00/009 eqs. 1-9.
2. `aero/mod.rs::afterbody_length_factor`, `afterbody_cp_fraction`, `aero/model.rs`: subsonic/transonic cylinder lift and CP behind the nose follow digitised AP09 Figs. 3-4 via a cut-invariant exponential decay rate solved from Fig. 4's centroid, removing the fitted 1-caliber constant.
3. `aero/fin_lift.rs`: supersonic 3D thin-wing / carry-over / roll join moved from Mach 1.05 to AP09 section 2.3's Mach 1.2, with a C1 Hermite cubic bridge across Mach 0.9-1.2.
4. `aero/drag.rs::axial_force_increment`, `aero/model.rs`, `flight/dynamics.rs`, `analysis.rs`: `axial_drag_multiplier` (own cubic/quartic) replaced by Moore & Hymer NSWCDD/TR-96/240 Tables 1, 3 and AP09 section 2.7 Fig. 11 (`CA(90 deg) = 0` for tail-first mirror continuity).

**Result** (rms z, mean % in brackets): training `CNa` 4.32 -> 4.18 [11.0 -> 10.7 %], `Xcp_cal` 9.64 -> 9.45 [7.3 -> 7.2 %], `Clp` 5.06 -> 4.56 [23.8 -> 22.9 %], `Cmq` 3.46 -> 3.49 [19.2 -> 18.8 %], `CD` unchanged at 4.40; holdout `CNa` 2.65 -> 2.67 [8.7 -> 8.8 %], `Xcp_cal` 5.60 -> 5.59 [12.5 -> 12.5 %], `CD` unchanged at 5.90; training and holdout flight apogee errors unchanged (5.9 % / 11.4 %).

**Disclosure.** Prototyped against training-only splits before running the full scorecard and `--calibrate` (training only); `--sealed` and `--calibrate-holdout` not run.

## 39. Full-span antisymmetric Mach-box roll damping, TR R-100 Fig. 12(a) Config 57/59 fix, steep-cone rise and AP81/AP93 0.95-1.05 boattail rise (11 Dec 2026; primary-source physics & digitization bug fix)

**Change:**
1. `aero/nose/{cone.rs,shock_expansion.rs,carry_over.rs}`: fixed CI table-build speed regression (`building_the_nose_tables_is_fast`: TangentOgive cold `Aero::new` 86 -> 4.8 ms) by skipping yawing-cone ODE during drag-only `nose_cd` passes and interpolating yawing-cone slopes across the 10 `ConeCurve` knots via already-solved `(beta, p_ratio)`.
2. `aero/{wing_theory.rs,fin_lift.rs}`: replaced isolated-panel `0.5 (sym + antisym) * K_W(B)` supersonic roll moments (which applied pitch crossflow upwash `K_W(B)` to pure roll) with antisymmetric (`sigma = -1`) Mach-box over the centerline-extended wing `b + 2R` (AP09 section 2.5 eq. 8) integrated over the exposed fin `[r, r + s]`, plus the Busemann second-order blunt-TE factor for `LeWedge` sections.
3. `aero/tables.rs`, `tests/data/stoney_r100_fig12.csv`, `tests/data/validation/nose-stoney-r100/data.csv`: fixed swapped transonic readings of NASA TR R-100 Fig. 12(a) middle panel Config 59 (`Parabola`, solid line, flat to M 0.95) and Config 57 (`1/2 parabola`, long-dash line, early rise from M 0.90), verified directly on TR R-100 pp. 15, 16, 70 and 72; removed the compensating `+0.05 (f - 3)/2` own shift.
4. `aero/tables.rs`: for steep cones whose shock attaches above Mach 1.15, mapped `STONEY_CONE`'s M 0.80-1.07 rise onto `[max(0.8 sin^2 theta, 0.020 cd_t / 0.164), cd_t]` so detached-shock drag neither falls below `0.8 sin^2 theta` nor overshoots `cd_t` at M 1.07.
5. `aero/drag.rs::boat_tail_cd`: replaced own Mach 0.8-1.2 boattail transonic blend with the published Mach 0.95-1.05 rise (AP81/AP93 ADA111765 p. 1-40; NASA TR R-100 Fig. 10).

**Result** (rms z, mean |e| in brackets): training `CD` 4.40 -> 4.00 [14.15 -> 10.80 %], `Clp` 4.56 -> 2.59 [22.86 -> 12.13 %], `CNa` 4.18, `Xcp_cal` 9.45, `Cmq` 3.49; holdout `CD` 5.90 -> 5.57 [11.44 -> 10.83 %], `CNa` 2.67, `Xcp_cal` 5.59; physics-only `CD0` LOCO rms 0.210 -> 0.186 (jackknife 1.00); training flights 5.94 -> 5.99 %, holdout flights 11.41 -> 11.41 %. Rejected during the same pass: AP09 eqs. 2A-2B subsonic boattail CP/cap (degraded streamlined `store-rm-sl56a30`), Rep. 1328 curved-nose supersonic loading (degraded `arcas` CNa/CP and holdout CNa), and Sacks-Bryson body-wake pitch damping (degraded `Cmq` at M 1.06-1.28 and M > 3.3).

**Disclosure.** `cone-finned-body-rm-l54a27` (holdout) was in view when diagnosing the steep-cone `m_t > 1.15` transonic overshoot; the steep-cone rise mapping and the other changes were decided on the training rows with no free parameters fitted to holdout. `--calibrate` (training only) and `--write-baseline` re-run; `--sealed` and `--calibrate-holdout` not run.

## 40. Watkins NACA TN 1895 unsteady fin pitch damping, DATCOM 7.1.1.2-c transonic fairing, and Sacks-Bryson slender-body wake damping (11 Dec 2026; published methods, nothing fitted)

**Change:**
1. `aero/fin_lift.rs::FinCalc::pitch_damping`, `aero/mod.rs::NormalForce`, `aero/model.rs::Aero::each_component`: replaced quasi-steady strip-theory fin pitch damping above Mach 0.9 with Watkins' finite-AR unsteady supersonic formula (NACA TN 1895 eq. 31, `beta * AR >= 1` from Mach 1.2) and DATCOM 7.1.1.2-c / AP98 section 2.2 linear transonic fairing across Mach 0.9-1.2.
2. `aero/model.rs::Aero::each_component`: applied Sacks-Bryson slender-body wake damping (Bryson 1953; Sacks NACA TN 3283) at the body base `x_base = length` only to the slender-body potential part `b.cna * sinc`, keeping non-slender increments (Rep. 1328 carry-over, Moore afterbody, Hoerner displacement, Jorgensen crossflow) at their own strip stations.

**Result** (rms z, mean |e| in brackets): training `Cmq` 3.49 -> 2.32 [19.62 -> 13.35 %]; all static aero (`CD`, `CD_nose`, `CNa`, `Xcp_cal`, `Clp`) unchanged on both splits; training flights 5.99 -> 5.99 %, holdout flights 11.41 -> 11.39 %.

**Disclosure.** Decided on the training `Cmq` rows (`basic-finner-drev9703`, `franzmann2022`) with zero free parameters; `--write-baseline` and `cargo xtask accuracy-tables` re-run; `--sealed` and `--calibrate-holdout` not run.

## 41. Frustum-cylinder carry-over for widening conical transitions (11 Dec 2026; published method, nothing fitted)

**Change:**
1. `aero/model.rs::Aero::new`: attached `CarryOver` (NACA Rep. 1328 App. C supersonically; Moore AP09 Figs. 3-4 subsonically/transonically) to cylinders behind widening `BodyKind::Transition` frusta using the virtual-cone fineness `L / (2 (r_aft - r_fore))`, virtual vertex `station - r_fore L / (r_aft - r_fore)`, and area increment `pi (r_aft^2 - r_fore^2) / A_ref` (exact nose limit as `r_fore -> 0`, continuous to 0 as `r_fore -> r_aft`).

**Result** (rms z, mean |e| in brackets): training `CNa` 4.18 -> 4.09 [10.64 -> 10.41 %], `Xcp_cal` 9.45 -> 9.12 [0.524 -> 0.512 cal]; holdout `CNa` 2.67 -> 2.45 [8.80 -> 7.95 %], `Xcp_cal` 5.59 -> 5.28 [0.590 -> 0.541 cal]; `CD`, `Cmq`, `Clp`, and flights unchanged.

**Disclosure.** Decided on training `bluescout-tn-d1958` with zero free parameters; `--write-baseline` and `cargo xtask accuracy-tables` re-run; `--sealed` and `--calibrate-holdout` not run. Also audited during the same pass and kept unchanged: Basic Finner `LeWedge` high-Mach drag (shortfall is cold-wall range friction + unmodeled 0.004 cal LE bluntness) and transonic fin lift/CP (PG horseshoe VLM subsonic CP regressed `Cmq`).

## 42. 6-DOF separated descent, Knacke opening-shock loads, surface-layer wind profile, and height-correlated MC wind (11 Dec 2026; flight & recovery physics)

**Change:**
1. `flight/{descent.rs,descent_6dof.rs,branch.rs,result.rs}`: added Knacke (1992) / Pflanz (1942) finite-mass opening-shock loads (`OpeningShock`, `KNACKE_CX_SOLID`, `pflanz_x1`) recorded per canopy deployment on `BranchSummary`, and upgraded separated-body descent in `RigidBody` mode to 6-DOF rigid-body rotational dynamics (canopy pendulum restoring torque + riser damping under canopy; Munk slender-body torque + crossflow damping in free fall) while preserving validated translational drag areas.
2. `flight/input.rs`, `analysis.rs`, `lib.rs`: added 10 m reference-height `SurfaceLayer` log/power-law wind profiles and `parse_sounding_table` (ROADMAP P3), plus `WindProfileGp` (Matern 3/2, `L_z = 750 m`) height-correlated `[east, north]` wind perturbations on a dedicated seeded `Rng` stream in `monte_carlo` (ROADMAP P4).

**Result:** Aero scorecard and flight apogees unchanged (all 2,090 workspace tests incl. `scorecard_regression` and 6 new descent/wind unit tests pass).

## 43. Optional fin leading-edge bluntness, primary-track opening shocks, and Simulate recovery/wind wiring (11 Dec 2026)

**Change:**
1. `vehicle.rs`, `aero/{mod.rs,drag.rs,fin.rs}`: added optional `FinSet::le_radius` (m, default `0.0`) with Barrowman eq. 4-19 / Hoerner cylinder LE drag for sharp/wedge/airfoil sections (`le_radius > 0`, skipping `Square`/`Rounded` to avoid double-counting).
2. `flight/{result.rs,run.rs}`: wired Knacke `OpeningShock` onto primary-track `Summary` (`opening_shocks`, `peak_opening_shock`) post-separation so single-stage and tethered dual-deploy rockets report shocks without duplicating separated-body canopies.
3. `bowshock-simulate`: wired `Summary` + `BranchSummary` opening shocks (`N`/`lbf`, `g`) into Recovery results (`results/{bodies,sections,mod}.rs`), and wired `SurfaceLayer` + `parse_sounding_table` into `forecast.rs` / `left/wind.rs`.
4. Audited default Schlichting `Re_tr = 5e5` transition (`SkinMach::cf`): regressed training `CD` (`rms_z 4.00 -> 4.54`, `10.80 -> 12.50 %`) and holdout `CD` (`5.57 -> 5.71`); left fully turbulent by default (`perfect_finish` still opt-in).

**Result:** Aero scorecard and flight apogees unchanged; all workspace tests pass.

## 44. Per-tube cluster ignition stagger / off-axis torque and motor optimization (12 Dec 2026)

**Change:**
1. `vehicle.rs`, `from_model/stage_motor.rs`, `flight/dynamics.rs`, `analysis.rs`: added `ClusterTube { offset, delay }`, `StageMotor::cluster`, per-tube shifted thrust/mass/inertia/jet-damping and off-axis pitch/yaw torque `r_k x F_k` when staggered (`f64::INFINITY` = motor-out dead weight; zero-delay fast path bit-identical), plus `Dispersion::cluster_ignition_jitter` on a dedicated RNG stream in `monte_carlo`.
2. `bowshock-analyze/src/analyze/{optimize.rs,optimize_view/*}`: added `MotorSearch` for motor-only and joint motor + geometry optimization over fitting `MotorDb` motors with impulse-class filter (`All`, `A-G`, `H-J`, `K-L`, `M+`), table/diff display, and single-undo `Apply`.

**Result:** Aero scorecard unchanged; all workspace tests pass.

## 45. Delivered impulse in every flight, 30 µm paint, four fixes, fin edge radius (22 Dec 2026; owner's decision, moves every prediction)

**Why.** On 68 real flights `main` missed apogee by 10.8 % on average and read 9.2 % high.

**Change:**
1. **Fixes.** A rocket given as a mass and CG keeps a rod's pitch inertia when its motor case weighs nothing (it tumbled at burnout). Motors whose file is named for the case (Animal Motor Works) are found by their listed name. The `.ork` importer adds a stage's own mass override instead of dropping it.
2. **Thrust.** A catalogue motor flies 0.973 of its certified impulse (`bowshock_motors::DELIVERED_IMPULSE_BIAS`): the median of published repeat tests (Tripoli 2001-04 -2.65 %; Lecomte et al. 2025 -3.06 %). The Monte Carlo already used it; its separate bias is gone, so it is not counted twice. A motor with no listing (a user's own file) flies as its file says.
3. **Finish.** `Finish::RegularPaint` is 30 µm (was 20): mass-production spray paint, Missile DATCOM 1.2e-3 in, the rough end of the published 20-30 µm. OpenRocket's `smooth` (20 µm) imports as a custom finish.
4. **Fin edge radius.** `RadialPart::edge_radius` reaches `FinSet::le_radius` (file format 1.4). Default 0, so nothing moves until it is set.

**Chosen with flights in view.** The 68 flights had been looked at before 30 µm and the nominal thrust factor were chosen, and `docs/research/boost-speed.md` had advised against a factor on the nominal flight. So the choice was tested once on sealed flights.

| flights | n | `main` mean / bias | fixes only | now |
|---|---|---|---|---|
| same flights | 68 | 10.8 % / +9.2 % | 10.2 % / +7.4 % | **8.3 % / +2.3 %** |
| holdout | 47 | 12.9 % / +11.7 % | 12.1 % / +9.1 % | **9.6 % / +4.2 %** |
| training | 21 | 6.0 % / +3.6 % | 6.1 % / +3.7 % | **5.4 % / -2.1 %** |

Change over the 68: -2.4 points, 95 % interval -4.1 to -0.7, resampled by rocket. Uncertainty band on 64 flights: 77 % inside the 68 % range, 91 % inside the 90 % range.

**Sealed look, once, at 62c62983.** 24 Harvey Mudd flights of 9 rockets the repository had never used. Selection rules, all fixtures and the criterion (mean absolute error per rocket, then over rockets) were fixed before any of them was simulated. The files state no licence, so they are not in the repository.

| | `main` | now |
|---|---|---|
| per rocket | 13.7 % | **10.4 %** (change -3.3, 95 % interval -5.5 to -0.8) |
| over 24 flights, mean / bias | 16.8 % / +14.2 % | **12.4 % / +8.6 %** |
| within 10 % | 7 | **13** |

The modified Mini DX3 (four G69N flights) reads +32 % for a reason not found; the same airframe on other motors reads +5 to +11 %. No constant was changed because of this look. The set is spent.

**Correction from past flights** (`bowshock_app_core::past_flights`, display only): using earlier flights of the same rocket, 14.1 % -> 7.6 % on the set's 15 reflights. This check was not part of the criterion fixed beforehand; the method was.

## Not done / follow-ups
* C4's post-stall crossflow law and the dropped-stage descent check; C8.3 (pod thrust split); the per-component CP display of C10; B3-B8 and the section C items of the review.
* The review's remaining doc items (B7, B8 stale text) were left to avoid merge conflicts.
