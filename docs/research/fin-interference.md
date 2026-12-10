# Fin-body interference drag: report to Main

**Result.** Bowshock's treatment stands (no fin-body interference drag). The deciding data are new: AEDC-TR-75-125 Test 1 (twelve fin planforms on one 3.75 in body, fins on less fins off, Mach 0.80-1.30), registered as a **training** configuration labelled as the data that decide this term. At Mach 0.80-0.85 the measured fin increment is 0.018 of Cd against the model's 0.037 (data minus model -0.018 +- 0.003, 19 of 20 rows below): no room for a positive term, and the only published rule for one (Gregorek / Mandell buried-root friction) is rejected (chi^2 per row 8.8 against 1.5). No model code was changed; flights and holdout numbers are unchanged by construction.

**Landed in** changelog entry 30: the new registry folder `crates/bowshock-sim/tests/data/validation/aedc-tr-75-125-grm-tests-1-body-b4-tail-fins/` (`data.csv`, `geometry.toml`, `source.md`, `raw.csv`), the re-fitted `crates/bowshock-sim/data/aero-calibration.json` and `baseline.json` (the regression test requires the re-fit), regenerated `docs/validation.md`, pointers in `docs/accuracy.md` §7 and `docs/research/thin-fins.md` §9. Verified: `cargo test --release -p bowshock-sim` (all pass, including `scorecard_regression`), scorecard, `--calibrate`. Not run: `--sealed`; `--calibrate-holdout`. No model code changed.

**Not done.** Test 2 of the same report (Mach 0.59, Reynolds number sweep, would say whether the factor of two on small fins is a laminar run): parts and PDF pages listed in section 9. Hoerner, Gregorek TR-11, Harris & Appleby were not read directly (TR-11 is a scan without a text layer; both read through a sibling project's note, marked SECONDARY).

---

# Fin-body interference drag of thin fins, decided with measured data

Open item of `docs/accuracy.md` §7 ("the fin-body interference of thin sharp or airfoil fins") and of `docs/research/thin-fins.md` §4 and §9 (four of six fin-on less fin-off pairs at or below the model, only Arcas above; the measurement asked for: fins on a cylinder, chord Reynolds number 1e6-3e6, Mach 0.3-0.9). Worked in a scratch worktree at `bc6c2c8`. **No model code was changed. One training configuration was added to the registry.** `--sealed` and `--calibrate-holdout` were not run; no sealed folder and no holdout configuration was opened for this work (section 8).

## 1. Verdict

1. **Bowshock's treatment stands: no fin-body interference drag.** The exposed fin is charged friction, leading- and trailing-edge pressure and wave drag (`crates/bowshock-sim/src/aero/fin.rs`, `FinCalc::drag_parts`); the root chord inside the body and the junction are not charged (`fin.rs` doc, Hoerner ch. VIII eqs. 11-12 are negative for `t/c` below 7-8 %). Twelve fin planforms of one body, fins on less fins off, measured in one tunnel run (AEDC-TR-75-125 Test 1, section 2), say the same: **at Mach 0.80 and 0.85 the measured fin increment is 0.0183 of Cd, the model's 0.0366: data minus model is -0.0184 +- 0.0028 (n 20, 19 of 20 below)**. There is no room for a positive term there, and the model's own fin drag is generous by a factor of two at these Mach numbers on this body.
2. **The rule that would add one is rejected by the same rows.** The only published rule for hobby fins, Gregorek's (Estes TR-11, 1970, eq. 21, repeated by Mandell et al. 1973 and by Box, Bishop & Hunt 2009 eq. 44: the friction of the fin extended to the body axis, root chord times body radius), is uncited in its source; added to the model it makes the Mach 0.80-0.85 rows 8.8 times their uncertainty away instead of 1.5 (section 5). Fitted as a free coefficient on the same area it is -0.47 +- 0.10 of Gregorek's, i.e. not positive.
3. **Hoerner's junction term** (negative for thin fins, -0.003 of Cd on these fins) **cannot be told from zero** by these rows (chi^2 per row 1.19 against 1.47 for none): Bowshock's omission stands as the boundary of what is measured.
4. **What the data do show is not an interference term.** At Mach 0.92-0.98 the fin increments of the three big thick fins (F33, F34, F35: 0.13 ft^2, 0.25 in thick) are 0.04-0.14 above the model; the excess follows the thickness-squared scaling of wave drag (R^2 0.62 at Mach 0.92) and not the root chord times radius of a junction (R^2 0.22). It is the fin drag rise that Bowshock starts later than these fins do (the open item of `thin-fins.md` §6: an earlier rise for wedge sections, rejected on the holdout), not a body effect.
5. **The registry gains Test 1 as training, labelled as the data that decide this term** (`aedc-tr-75-125-grm-tests-1-body-b4-tail-fins`, 81 scored rows). The model is unchanged, so every flight and holdout number is unchanged; the calibration was re-fitted (no factor accepted, as before).

## 2. Data found

| source | what it is | used |
|---|---|---|
| NACA/AEDC **AEDC-TR-75-125** (Gomillion 1976; AEDC Tunnel 4T, Test 1, December 1970; DTIC ADB010053 Vol I, ADB010054 Vol II) | the Martin Generalized Research Model: body B4 (35.6 in, 3.75 in diameter, 2.5-calibre tangent ogive) alone and with **twelve cruciform tail-fin planforms** F11-F13, F16, F21-F23, F31-F35 (aspect ratio 0.25-1.0, root chord 1.9-10 in, thickness 0.125-0.25 in, `t/c` at the root 2.5-6.7 %, modified double wedge with 0.015 in edge radius), Mach 0.80-1.30, **2.3e6 per foot (Reynolds number on the root chord 0.4e6-1.9e6)**, forebody axial force CAF = CA - CAB, tabulated | **added to the registry, training** (section 3) |
| same report, Test 2 (Tunnel 4T, body B3 4 in, fins F14, F15, F21, F32, F36) | **Mach 0.59 with the Reynolds number swept 0.3e6-4.9e6 per foot** for B3 alone (free transition, parts 5-16) and F15 on B3 (grit on the body: parts 24-41; free: parts 47-50) | **not read** (the pages are fainter and three sheets per part; parts and pages are listed in section 9) |
| same report, Tests 6-7 (NSRDC 7x10, Mach 0.80-1.10) | fins F11-F36 on body B1/B2, body alone; CA not available in Test 6; transition unknown in Test 7 | not read |
| NACA RM L52E06 (Hart), RM SL56A30 (store), RM L53J06, NASA TN D-1958 (Blue Scout), TN D-4013 (Arcas) | the fin-on / fin-off pairs of `thin-fins.md` §4 | already in training |
| Estes TR-11 (Gregorek 1970; <https://openrocket.info/assets/estes_drag.pdf>, a scan with no text layer: **not read here**; the statement and eq. 21 are as transcribed in the junction-drag note of another project, `nrdptel/fusionspace-eridanus`, `docs/research/junction-drag.md`, **[SECONDARY]**) | the "up to 10 %" interference statement and eq. 21: the friction of the fin extended to the axis, with no source cited; repeated by Mandell et al. 1973 and Box, Bishop & Hunt 2009 eq. 44 (not read either) | the rule is tested against Test 1 (section 5); not data |
| Hoerner, *Fluid-Dynamic Drag* ch. VIII | the junction correlation `C_Dc = 0.8 (t/c)^3 - 0.0003` on `q c^2`, `t/c` of the data 0.10-0.57, wing on a wall | tested as the negative candidate (section 5) |
| Harris & Appleby, Cranfield CoA Note 29 (1955; <https://dspace.lib.cranfield.ac.uk/handle/1826/11132>; read through the same secondary note, **[SECONDARY]**, the report itself was not fetched) | one rocket body with four square-edged plate fins of three spans and none, Mach 0.12, chord Reynolds number about 2e5; increments 0.00-0.03 +-0.02 of Cd | **not registered**: ±0.02 against increments of 0.00-0.03, and a Reynolds number a decade below a rocket's; read as support only |
| NACA TR 540 (Jacobs & Ward 1935), NACA TN 3501 (Nelson & McDevitt), the Abbott airship fins | low-speed 9-18 % thick wings on fuselages and airship fins; isolated wings with an unknown fence tare | not registered: the thickness, Reynolds number and body are not a thin fin on a tube |
| NASA TM 4-20-59L (Wornom 1959), body (fineness 8.5) with and without fins pylon-mounted under a swept wing, Mach 0.8-1.43 | forebody loads with and without fins | not read: the pylon and the wing interference are in both |
| NASA TM-2001-210652 (Allen; `allen2001-*`, holdout), NACA RM L52D15a (`ogive-cyl-f9-f12-naca-l52d15a`, holdout), NACA RM L55H09 (`finned-parabolic-rm-l55h09`, sealed) | more fin-on / fin-off pairs | **not opened** (reserved: holdout and sealed) |

Not found: a transition-tripped fin-on / fin-off pair on a tube below Mach 0.8 at flight chord Reynolds numbers other than the Arcas models and Test 2 above. None of the free-flight reports found (RM L7A08 on the number of fins, TR 1160 RM-10, RM L55H09) has a fins-off body in the same run except those already registered.

## 3. The new folder, and how its numbers were read

`crates/bowshock-sim/tests/data/validation/aedc-tr-75-125-grm-tests-1-body-b4-tail-fins/` (split `training`: the report, AEDC-TR-75-125, was already assigned to training by the rule of `docs/validation.md` and its other configurations are in `aedc-tr-75-125-grm-tests-3-4`; the rule keeps a report on one side). 91 rows of `CA_nobase`, 81 scored (7 for B4 alone, 74 for the fins), Mach 0.80, 0.85, 0.92, 0.98, 1.10, 1.20, 1.30. Each tabulated page of Vol II Appendix A is one run: alpha from 0 up through 30 degrees and back to 0. The registered value is the mean of the first and the last row at alpha = 0, its uncertainty `sqrt(0.010^2 + (difference/2)^2)`; the first row is higher than the last in 68 of 74 fin pairs (mean +0.024, rms 0.032) and in the body alone (+0.027), so the offset cancels in a fin increment. Ten fin rows whose sweep has no return to alpha 0 are `use=reference`. Reading: page images at 150-170 dpi, every row checked by CAF = CA - CAB; `raw.csv` has the rows as read, with part numbers and PDF pages.

**Transition.** The report states that the details of fixing transition in Test 1 are unknown ("natural" is the working assumption: no grit is mentioned; Tests 3-5 used sand strips on the nose and 0.4 in behind each fin's leading edge, Test 2 grit on the body only). Bowshock charges the fins fully turbulent. This is the same issue the Arcas rows have in the other direction (grit strips on every fin); a laminar run on a fin of chord Reynolds number below 1e6 would lower the increment, never raise it.

**Base and sting.** The report's base-pressure force is removed (CAF); the sting, the cavity and the 0.015 in fin-body gap are not modelled. A bias common to B4 and the fins cancels in the increment.

## 4. Bowshock's treatment against the data

Model = `Aero::drag(..).total - base` (the scorecard's `CA_nobase`), fin set and body as in `geometry.toml`. Increment = fin-on minus B4 alone, both from the same run of the tunnel and the same model.

| Mach | n fins | data increment (mean) | model increment (mean) | data - model (mean +- se) | rows below the model |
|---|---|---|---|---|---|
| 0.80 | 10 | +0.0195 | +0.0368 | -0.0173 +- 0.0029 | 10 of 10 |
| 0.85 | 10 | +0.0171 | +0.0365 | -0.0194 +- 0.0048 | 9 of 10 |
| 0.92 | 10 | +0.0593 | +0.0455 | +0.0137 +- 0.0095 | 6 of 10 |
| 0.98 | 11 | +0.1040 | +0.0765 | +0.0275 +- 0.0144 | 3 of 11 |
| 1.10 | 11 | +0.1135 | +0.1105 | +0.0031 +- 0.0144 | 6 of 11 |
| 1.20 | 11 | +0.0964 | +0.1140 | -0.0176 +- 0.0152 | 8 of 11 |
| 1.30 | 11 | +0.0865 | +0.1033 | -0.0168 +- 0.0112 | 8 of 11 |

The two rows of every Mach number split in halves: first rows alone, -0.0132 +- 0.0030 (n 24, 20 negative); last rows alone, -0.0254 +- 0.0038 (n 20, 19 negative) at Mach 0.80-0.85. The body alone is not the cause: B4 alone is 0.025 and 0.017 *under* the data at Mach 0.80 and 0.85 (the model is low, 0.106 and 0.115 against 0.131 and 0.132) and 0.096 over at 0.98 (a transonic body-alone residual, the same in the finned rows, so not in the increments).

At Mach 0.80 and 0.85, per fin (data / model, increment, `*` = first row only):

| fin | t/c | span / body radius | 0.80 data | 0.80 model | 0.85 data | 0.85 model |
|---|---|---|---|---|---|---|
| F11 | 0.037 | 1.00 | +0.010 | +0.024 | +0.001 | +0.024 |
| F12 | 0.033 | 1.50 | +0.025* | +0.028 | -0.010* | +0.027 |
| F13 | 0.050 | 1.50 | +0.014* | +0.030 | +0.012* | +0.030 |
| F16 | 0.050 | 1.50 | +0.000 | +0.029 | -0.009 | +0.029 |
| F21 | 0.067 | 1.00 | +0.006 | +0.015 | +0.005 | +0.014 |
| F22 | 0.033 | 1.00 | -0.012 | +0.013 | +0.004 | +0.013 |
| F23 | 0.049 | 1.00 | -0.001 | +0.015 | -0.010 | +0.015 |
| F31 | 0.025 | 1.00 | +0.017 | +0.041 | +0.023 | +0.041 |
| F32 | 0.033 | 1.00 | +0.025 | +0.041 | +0.020 | +0.041 |
| F33 | 0.057 | 2.34 | +0.058 | +0.066 | +0.073 | +0.065 |
| F34 | 0.045 | 2.34 | +0.033 | +0.063 | +0.013 | +0.063 |
| F35 | 0.029 | 2.34 | +0.059 | +0.061 | +0.050 | +0.060 |

The fins of the largest span (F33, F35) are at the model, the small fins (span of one body radius) at a quarter to a half of it. **Why the model is high on the small fins is not decided here**: the body's boundary layer at the fin station (about 0.6 in thick, `[INFERENCE: turbulent flat plate, x = 0.9 m, Reynolds number 6.8e6]`) takes about 6 % of the friction of a fin of span 1.9 in by a power-law dynamic-pressure deficit `[INFERENCE: hand arithmetic]`, a tenth of what is measured; a laminar run on a chord Reynolds number of 0.4e6-1e6 is compatible with the small chords but not with the 10 in chord of F31 (0.5 of the model). The direction is the opposite of an interference term, and it is the opposite of what the apogees ask (the flights are over-predicted, +4 to +10 %, which a lower fin drag would raise), so it is **not** acted on: the pairs of `thin-fins.md` §4 sit at the model (store 0.9-1.0, Hart 0.8-1.0, Blue Scout 0.9) and TN 1211 measured the section at 1.00. It is listed as open (section 9).

## 5. The candidate terms against the 20 subsonic rows

Increment residuals (data minus model) at Mach 0.80 and 0.85, 20 rows, each with the uncertainty of its two registry rows in quadrature:

| candidate added to the model | chi^2 per row | note |
|---|---|---|
| none (Bowshock) | 1.47 | |
| Hoerner's junction term (`0.8 (t/c)^3 - 0.0003` on `q c^2`, one per fin root) | 1.19 | -0.0031 of Cd on average: not separable from none |
| Gregorek's buried-root friction (the area `c_R x r` per fin, both sides, flat-plate Cf at the fin's mean chord, thickness factor) | **8.76** | +0.032 of Cd on average |
| Gregorek's rule with a free coefficient k | k = -0.47 +- 0.10 | not positive |

At Mach 0.92 the residual of the ten fins correlates with a thickness-squared wave-drag scale (`4 S (t/c)^2 / A_ref`: k +2.2, R^2 0.62) and not with the buried-root scale (k +0.57, R^2 0.22); at 0.98 R^2 0.47 against 0.31. Above Mach 1.1 neither is significant (k +0.24 +- 0.43 for the buried root). The size of Gregorek's term on this body: 0.02-0.06 of Cd on fins of one body radius span and 9-15 in roots (F31: 0.057), where the measured increment is 0.017-0.025.

**Pairs of `thin-fins.md` §4, with Test 1 as the seventh** (increment fin-on less fin-off, measured against Bowshock): Hart 0.102-0.135 against 0.133; store 0.020-0.025 against 0.023-0.025; L53J06 -0.006 to +0.014 against 0.021; Blue Scout 0.126-0.132 against 0.142; Arcas short and long 0.078-0.181 against 0.055-0.058; **Test 1, twelve planforms, Mach 0.80-0.85: 0.018 against 0.037**. Five of seven at or below the model, none show a root-chord-times-radius scaling; only Arcas (grit strips on the fins, anchors, a boat tail) is above.

## 6. What was not changed, and why

* No interference term. The two data that decide it (the 20 rows above, the other pairs) say none or a negative one; the measured 0.018 below the model cannot be turned into a positive charge.
* No change to the fin friction. It would raise apogees that are already high, the direction conflicts with TN 1211 (1.00 on five sharp sections) and the other pairs, and the transition of Test 1 is unknown.
* No earlier wave rise for wedge sections (`thin-fins.md` §6): the Mach 0.92-0.98 excess of the thick fins is the case for it on the training side; it was rejected on the holdout and nothing in this work reopens that.

## 7. Gates

The model code is identical to `bc6c2c8`; only the registry grew. "Before" = the registry at `bc6c2c8` (headline numbers of the committed `docs/validation.md`), "after" = with the new folder.

| gate | before | after |
|---|---|---|
| new folder, rms z: transonic band (57 rows) / supersonic band (24 rows) | n/a | 3.31 / 3.61 (all 81: 3.40; bias model - data +0.024 of Cd) |
| training headline CD (rms z) | 5.271 (779 rows) | 5.124 (860 rows); transonic band 5.250 -> 5.044, supersonic 5.208 -> 5.069, subsonic 4.321 and high 7.462 unchanged (no new row) |
| registry LOCO (`--calibrate`, physics-only CD0 rms of ln(data/model)) | 0.2106 (35 configurations) | **0.2102** (36 configurations); CNa 0.1909 and CP 0.6493 unchanged |
| fin-drag factor group (`kw_sub`, `kw_trans`, `kw_sup`) | rejected: -210.1 (-1.0 se) | rejected: -37.5 (-1.0 se); no factor accepted |
| training flights (21), mean abs apogee error / bias | 6.51 % / +4.1 % | same (model unchanged) |
| the 13 subsonic recorded-weight flights (RASAero II fixtures, `docs/accuracy.md` §7) | 5.1 % / +0.5 % | same (model unchanged) |
| holdout headline CD (377 rows), holdout flights (35: 11.5 % / +10.0 %) | 6.143 | 6.143, 11.519 % (the scorecard compare lists every flight at +0.000) |
| `cargo test -p bowshock-sim --release --test scorecard_regression` | passes | passes after re-fitting `data/aero-calibration.json` (the test requires it) and `--write-baseline` |

## 8. Holdout disclosure

The scorecard prints the holdout on every run. It was run four times at the unchanged model with the new folder (the first two were duplicates started by mistake, the third was read: the holdout headline was identical to the committed one, CD 6.14 / 35 flights 11.5 % / +10.0 %, nothing was decided from it; the fourth wrote `docs/validation.md` and `baseline.json`); `--calibrate` twice (training only, "holdout not read"); the regression test twice (it loads the registry and the holdout coverage). **No holdout row or sealed row was used to decide or to size any term.** The registry decision was made on the training rows before any model change was considered, and no model change was made. The rejected candidates of section 5 were evaluated on the 20 training rows by hand arithmetic and the scorecard's JSON, not by running a modified model on the holdout.

## 9. Still open

* **Test 2 of the same report** (Mach 0.59, Reynolds number 0.3e6-4.9e6 per foot swept, B3 alone free, F15 on B3 free and gritted; Vol II Appendix B, PDF pages 146-155 for B3 alone (parts 5-16), 192-203 for F15 free (parts 47-50) and 156-191 for F15 gritted (parts 24-41); fainter print, three sheets per part, the first row is at alpha -1.6): the Reynolds-number dependence of the fin increment at a Mach number where the wave drag is nil. It would say whether the factor of two of section 4 is a laminar run (increment rising to the model's with Reynolds number) or something else.
* The Mach 0.94, 0.96, 1.00, 1.05 rows of Test 1 and the 0.2-0.6 Mach rows of F12 (parts 1-4), not registered.
* A rocket-scale measurement: fins on and off the same airframe at flight Reynolds number with a tripped, painted fin. Nothing found; the Arcas models (grit on every fin) are the nearest and are above the model.
