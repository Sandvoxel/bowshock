# Wave drag of swept fins behind a subsonic leading edge: data, comparison, and a prototype

Open item of `docs/research/supersonic-gap.md` ("fin wave drag below the leading edge's sonic Mach number"). Prototyped in a scratch worktree at `320c7ea`, then **adopted as `docs/aero-changelog.md` entry 27** (the owner's decision: the measured data decide an aero term; compensating errors in other terms do not). Numbers in sections 3 and 4 are from the prototype work and unchanged; the gates of section 5 were re-run on the tree at `bcc65da` (Qu8k a training flight), the one place where they differ from the first run is marked.

## 1. Decision

1. **The data decide the term, and they say both programs are wrong.** On 11 triangular wings with a wedge leading edge, 8 % thick, swept 45 to 80 degrees, wing alone, measured at Mach 1.62, 1.92 and 2.40, the wave drag behind a subsonic leading edge is a smooth fraction `R(x)` of the section's exact two-dimensional wedge value, a single curve of `x = tan(eps)/tan(mu) = sqrt(M^2-1)/tan(sweep)` (0.13 at x = 0.22, 0.40 at 0.6, 0.66 at the sonic leading edge x = 1, 0.79 at 1.3, 0.92 at 1.65, 1.0 at 2.2; scatter 0.03). Bowshock charges the whole plateau from the mid-chord sonic Mach number (1.0 where the data say 0.3 to 0.8, 1.3 to 3 times too much) and nothing at all for the slenderest wings (0 where the data say 0.13 to 0.23). RASAero II's "none until the leading edge is sonic" is 0.13 to 0.66 of the plateau too low for x < 1. Linear conical-flow theory (Puckett, the report's Appendix A) is right below x = 0.7 and above x = 1.5 and peaks at 1.4 to 1.7 times the plateau between, a peak that is not in the measurements.
2. **Bowshock is therefore not right below the leading edge's sonic Mach number for the delta-like fins of FMJ and Kline-Rogers**, by the factor of section 3. For the three motivating flights the change that follows from the data moves the apogee the right way (section 5).
3. **The registry gates are neutral to slightly positive, the flights are not**, and the change was adopted anyway: three flights that are already over-predicted (Don't Debate This, Wildhorn, Kinsel) move 3 to 6 points further from the measurement, the training flights' mean error goes from 6.30 % to 6.50 % and the holdout flights' bias from +9.4 % to +9.9 %. The flights that read low because of this term and the flights that read high for other reasons are in one model; the term is real but it is not what limits the apogee error. (The prototype report recommended holding the model change; the owner ruled that measured data decide an aero term.)
4. The folder cannot land alone: with the model as it was, its 33 scored rows took the training CD headline from 5.53 to 5.73 and `no_headline_is_worse_than_the_baseline` failed. Data and fix landed together.

## 2. Data

### 2.1 Registered: NACA Report 1238 (Love 1955), `love-naca-rep1238-triangular-wings`, training

Eugene S. Love, *Investigations at Supersonic Speeds of 22 Triangular Wings Representing Two Airfoil Sections for Each of 11 Apex Angles*, NACA Report 1238 (supersedes RM L9D07), NTRS 19930090994.

* Langley 9-inch supersonic tunnel, polished steel wings on a slender sting, 3-component beam scales, Mach 1.62, 1.92, 2.40, Re 0.46e6 to 1.39e6 on the mean chord. Two series of 11 wings, the same planforms, constant 8 % thickness (wing 7: 7.8 %), maximum thickness on a line at 18 % of the local chord, apex half-angle 9.9 to 45.2 degrees: elliptical leading edge, and the same ground to a wedge ahead of the ridge line. `tan(eps)/tan(mu)` runs 0.22 to 2.19, so both subsonic and supersonic leading edges, three Mach numbers each.
* Values: Table II `CDmin` (four printed places) and Table I(a) geometry, read from the page images at 4x. 66 rows: 33 wedge-series rows scored (`CA_nobase`, converted to a 1 in^2 reference area by x wing area), 33 elliptical-series rows `use=reference` (the section is not one of Bowshock's).
* Uncertainty: the report's +-0.0004 is not what matters; own `u = 0.0015` on the wing area for the sting (10 % of the lowest `CDmin`, not subtracted), the laminar forward 18 % of the chord (the liquid-film pictures put transition at the ridge line) and the model's fully turbulent skin. Stated in the folder and in `source.md`.
* Section mapping (the one judgement that matters): Bowshock has only the symmetric double wedge, the wing is a 12.5 degree leading wedge and a 2.8 degree trailing one. The model section is the double wedge whose **exact** two-dimensional wave drag equals the real section's: 1.46 x the thickness ratio (1.474, 1.444, 1.461 at the three Mach numbers). Matching the linear value instead (1.30 x) leaves the supersonic-leading-edge wings 20 to 25 % low, because the real section's exact value is 1.24 to 1.30 times Ackeret's.
* Split: **training, by decision** (as `unswept-wing-nose-shape-rm-a54a04` was): added to decide this term and the model judged and fitted against it. Recorded in `source.md`; assigned before the model was run on it.
* Not registered: the thin flat-plate wings of Table III (bevel angle not printed; `CDmin` 0.0070 to 0.0092 at Mach 1.92 bound the friction from below, quoted in `source.md`) and every lift and moment datum.

### 2.2 Looked at and not registered

| source | what | why not |
|---|---|---|
| NACA RM L53L24a (Sandahl & Stoney 1954), NTRS 19930088058 | free-flight 60-degree delta wings on a body, 0003-xx sections, flat midsections and blunt trailing edges, Mach 0.8 to 1.9, leading edge subsonic throughout; the report's own linear theory overpredicts the wing pressure drag "as the Mach lines approach the leading edge" | scanned figures only; wing drag is total minus a separately flown body, so every point carries two subtractions; NACA 000X-63 round-nosed sections with the thickness varying 3 to 6 % over the span. A good second dataset for the same question (all x below 1), worth digitising if the owner wants it |
| NASA TN D-3634 (Kyle & Feryn 1966), NTRS 19660028010 | 67-degree wing on a body, sharp / round / blunt leading edge, Mach 1.5 to 4.63 (sonic leading edge at 2.56) | the `CD` polars of the three shapes lie within a symbol of each other at the scale of the printed figure (the report: "little effect ... other than to increase the minimum drag") |
| NACA RM L50D26, RM L50E19a, RM L50F01 | free-flight 60-degree and rectangular wings, Mach 0.6 to 1.75 | RM L50E19a and L50F01 are in the **sealed** set (the two registry folders `wing-body-rm-l50e19a`, `delta-wing-body-rm-l50f01`); not opened. RM L50D26 is 3 % thick and reaches Mach 1.5 only |
| NASA TR R-100 fin pressure drag (Fig. 5) | fin increments of helium-gun and rocket models | fin drag on the exposed area as a curve of Mach number for a handful of fins, Mach 0.6 to 2.0, not a swept-edge study |

Not found, after about forty searches of NTRS (web search; AGARD and DTIC only through what NTRS and the web search return): a measured fins-on-minus-fins-off drag of a 60 to 70 degree swept **square-edged or bevelled plate** fin on a body at Mach 1.2 to 2.2, the exact thing the supersonic-gap table asks for. Report 1238's wedge series is the nearest: a sharp wedge leading edge on the whole span, thicker than a hobby fin's tau.

## 3. Bowshock, the theory and the data

Reduction: `R = (CDmin x S - model friction) / (model plateau x exposed area)` with the model's own fully turbulent fin friction (0.0072 to 0.0096 on the wing area) and the **exact** wedge plateau of the equivalent section, so that `R` is the factor on the plateau that Bowshock charges. `x = tan(eps)/tan(mu)` of the wing's leading edge.

| x | Mach | wing | measured R | Puckett (linear theory) / exact plateau | Bowshock before | relief of the prototype |
|---|---|---|---|---|---|---|
| 0.22 | 1.62 | 1 | 0.13 | 0.11 | 0.00 | 0.11 |
| 0.29 | 1.92 | 1 | 0.15 | 0.14 | 0.00 | 0.15 |
| 0.38 | 2.40 | 1 | 0.23 | 0.18 | 0.00 | 0.23 |
| 0.41 | 1.62 | 2 | 0.24 | 0.19 | 0.23 | 0.25 |
| 0.51 | 1.62 | 3 | 0.32 | 0.26 | 0.95 | 0.33 |
| 0.53 | 1.92 | 2 | 0.33 | 0.27 | 1.00 | 0.34 |
| 0.59 | 1.62 | 4 | 0.40 | 0.33 | 1.00 | 0.39 |
| 0.66 | 1.92 | 3 | 0.43 | 0.41 | 1.00 | 0.44 |
| 0.68 | 1.62 | 5 | 0.48 | 0.43 | 1.00 | 0.45 |
| 0.71 | 2.40 | 2 | 0.43 | 0.50 | 1.00 | 0.47 |
| 0.73 | 1.62 | 6 | 0.52 | 0.56 | 1.00 | 0.49 |
| 0.76 | 1.92 | 4 | 0.53 | 0.70 | 1.00 | 0.51 |
| 0.80 | 1.62 | 7 | 0.56 | 0.98 | 1.00 | 0.54 |
| 0.87 | 1.92 | 5 | 0.59 | 1.09 | 1.00 | 0.58 |
| 0.88 | 2.40 | 3 | 0.55 | 1.10 | 1.00 | 0.59 |
| 0.90 | 1.62 | 8 | 0.62 | 1.11 | 1.00 | 0.60 |
| 0.94 | 1.92 | 6 | 0.63 | 1.17 | 1.00 | 0.63 |
| 1.00 | 1.62 | 9 | 0.66 | 1.35 | 1.00 | 0.66 |
| 1.02 | 2.40 | 4 | 0.66 | 1.39 | 1.00 | 0.67 |
| 1.03 | 1.92 | 7 | 0.66 | 1.36 | 1.00 | 0.68 |
| 1.07 | 1.62 | 10 | 0.69 | 1.28 | 1.00 | 0.70 |
| 1.16 | 2.40 | 5 | 0.74 | 1.16 | 1.00 | 0.74 |
| 1.16 | 1.92 | 8 | 0.75 | 1.16 | 1.00 | 0.74 |
| 1.25 | 2.40 | 6 | 0.78 | 1.08 | 1.00 | 0.78 |
| 1.28 | 1.92 | 9 | 0.77 | 1.06 | 1.00 | 0.79 |
| 1.28 | 1.62 | 11 | 0.79 | 1.05 | 1.00 | 0.79 |
| 1.37 | 2.40 | 7 | 0.82 | 1.01 | 1.00 | 0.82 |
| 1.37 | 1.92 | 10 | 0.81 | 1.01 | 1.00 | 0.82 |
| 1.54 | 2.40 | 8 | 0.89 | 0.95 | 1.00 | 0.87 |
| 1.65 | 1.92 | 11 | 0.92 | 0.93 | 1.00 | 0.90 |
| 1.71 | 2.40 | 9 | 0.85 | 0.91 | 1.00 | 0.91 |
| 1.83 | 2.40 | 10 | 0.97 | 0.90 | 1.00 | 0.93 |
| 2.19 | 2.40 | 11 | 1.06 | 0.86 | 1.00 | 0.97 |

Reading it:

* **The curve is a function of x alone.** The three Mach numbers lie on one curve (x = 1.16: 0.74 at Mach 2.40, 0.75 at 1.92; x = 1.28: 0.79 at 1.62, 0.77 at 1.92). Leave-one-Mach-out fits of `1 - exp(-(x/x0)^p)` predict the held-out Mach number to 0.014 to 0.041 in R; leave-one-wing-out to 0.016 to 0.056.
* **Linear theory is right at both ends and wrong in the middle.** Puckett's closed forms (Appendix A of the report, implemented and checked against its Figure 11c: 0.0045 at x = 0.4 as the figure, a peak of 0.035 at x = 1 against the figure's 0.037) agree with the data to 0.07 for x < 0.7, where the flow is the slender-wing (Jones) regime in which only the volume distribution matters, and to 0.2 for x > 1.5. Between 0.75 and 1.4 it gives 0.7 to 1.4 times the plateau against a measured 0.5 to 0.85, the peak the report calls "very doubtful ... much smoother curve appears to be the physical result". The measured curve has no feature at the sonic leading edge.
* **Leading-edge suction.** A sharp wedge of 12.5 degrees half-angle cannot keep suction, and the elliptical series (more suction) is lower than the wedge series by 0.001 to 0.0055 on the wing area while the leading edge is subsonic and higher beyond x of about 1.6, the pattern the report finds in drag-due-to-lift. The prototype takes none of this (no section dependence): the data below are for a wedge leading edge, which is also what a hobby fin has.
* **Bowshock before** has the mid-chord ramp: the plateau in full once `M cos(mid-chord sweep)` reaches 1.05, which for a delta wing is a Mach number at which its leading edge is still far behind the Mach line. The rms z of the 33 scored rows is 8.79 before, with the model high on 28 of them (by 0.003 to 0.38 body-area units, i.e. wing area times in^2) and low by 0.03 on the three x < 0.4 rows. The slender wings are the other error: the ramp is zero there (`M cos(mid)` = 0.5 to 0.8), the measurement carries 13 to 23 % of the plateau.
* **RASAero II's rule**, no wave drag until `M cos(sweep) = 1`, would be R = 0 for x < 1 where the data have 0.13 to 0.66.
* **FMJ and Kline-Rogers** (63 degrees; sonic leading edge at Mach 2.2) are at x = 0.34 (Mach 1.2), 0.58 (1.5) and 0.90 (2.0) for FMJ, which peaks at Mach 2.3 to 2.45 (x = 1.1 to 1.2), and never above 0.79 for Kline-Rogers (peak Mach 1.84); their fin wave drag is 0.13 and 0.20 in Cd at Mach 1.5 (total Cd 0.74 and 0.85). Their planform is the delta of the data with a square tail (tip chord 0.3 of the root chord for FMJ, 0 for Kline-Rogers), the same sonic Mach number and the same unswept trailing edge.

Caveat on the reduction: it uses the model's friction. If the true friction of these wings (laminar for the first 18 % of the chord) were 0.002 lower on the wing area, every R above would be 0.06 (Mach 1.62) to 0.10 (Mach 2.40) higher. That moves the curve up, not its shape; it is inside the stated `u`.

## 4. The change

`bowshock_reference::fin_wave::swept_wave_fraction(ramp, mach, cos_lead, cos_mid)`, used by `aero/fin.rs` for the wave term of every section:

* up to Mach 1.3 the fraction is the transonic ramp, as before;
* from Mach 1.6 a fin whose trailing edge is unswept carries `R(x) = 1 - exp(-(x/0.95)^1.5)`, `x = sqrt(M^2-1)/tan(sweep of the leading edge)`, which replaces the ramp; a cubic smoothstep in Mach number between (1.3 to 1.6; the data begin at 1.62);
* the weight of the relief is `1 - tan(sweep of the trailing edge)/tan(sweep of the leading edge)` (the mid-chord tangent is the mean of the two), so that a parallelogram, whose trailing edge is swept like its leading edge, keeps the ramp. **That weight is the author's interpolation**: no training dataset is a swept parallelogram at Mach 1.6 to 3 except the two-point Mach 1.62 wind-tunnel set `rm10-naca-l52j23a`;
* unswept leading edges and elliptical planforms are unchanged.

Two parameters (0.95 and 1.5) fitted to the 33 training rows (rms 0.026 in R). Docs and tests: `the_sweep_relief_follows_the_triangular_wings_of_naca_report_1238` (reference crate; seven read-off points, an unswept fin, the sonic leading edge, the ramp up to Mach 1.3, monotonicity), `a_swept_fin_behind_the_mach_cone_carries_a_fraction_of_the_wedge_plateau` (sim crate: triangle 0.66 at x = 1, a parallelogram keeps the ramp, a rectangle keeps all), and the existing `the_airfoil_has_hoerners_k_wave_drag...` test now multiplies by the fraction.

What the change does to a motivating fin (`supersonic_gap sea`, fin wave Cd, whole-rocket Cd in brackets), before / after:

| fin | Mach 1.5 | 2.0 | 2.5 | 3.0 |
|---|---|---|---|---|
| FMJ (63 deg, hexagonal) | 0.127 / 0.068 (-7.9 %) | 0.102 / 0.061 (-6.8 %) | 0.076 / 0.057 (-3.8 %) | 0.063 / 0.054 (-2.2 %) |
| Kline-Rogers (63 deg) | 0.199 / 0.115 (-9.9 %) | 0.124 / 0.083 (-6.4 %) | 0.094 / 0.076 (-3.4 %) | 0.077 / 0.069 (-1.8 %) |
| Kinsel A-601 (54 deg, 45 deg bevels) | 0.319 / 0.236 (-9.6 %) | 0.299 / 0.259 (-5.4 %) | 0.290 / 0.277 (-2.1 %) | 0.286 / 0.282 (-0.7 %) |
| Don't Debate This (69 deg) | 0.000 / 0.009 (+1.9 %) | 0.032 / 0.014 (-4.3 %) | 0.024 / 0.014 (-3.1 %) | 0.020 / 0.013 (-2.2 %) |

RASAero II's FMJ wave drag (`supersonic-gap.md`): 0.007 at Mach 1.5, 0.059 at 2, 0.062 at 3. The prototype lands on it from Mach 2 up and differs only where the leading edge is far behind the Mach line, where the data say 20 to 40 % of the plateau.

Variants tried before this one (all run through the full scorecard, all disclosed in section 7): **P2** relief of the leading edge for every planform, replacing the ramp from Mach 1.6; **P3** relief on the mid-chord tangent (`x = sqrt(M^2-1)/(2 tan(mid))`, the delta's limit and a parallelogram relieved twice as far); **P4** the version above. P2 charges a parallelogram a wave drag where the ramp had none (the RM-10 fins, two training rows, got worse: CD0 rms z 4.3 to 11.7); P3 relieves a parallelogram beyond what any training datum supports. P4 leaves both untouched.

## 5. Gates (all from `scorecard --no-docs`, `--calibrate` training only, `cargo test`)

Before = the model at `bcc65da` with the new folder in the registry; the folder is in both columns unless stated. Registry rows and CD rms z are those of the first run (the registry did not change between `320c7ea` and `bcc65da`); the flight rows are re-run at `bcc65da`, where Qu8k is a training flight (21 training and 35 holdout flights).

| gate | before | prototype (P4) | P2 / P3 (not chosen) |
|---|---|---|---|
| new folder, wedge rows, rms z (fitted) | 8.79 | **0.49** | 0.49 / 0.49 |
| new folder, elliptical rows (reference, not fitted, other section) | 6.59 | **1.00** | |
| registry, training CD0+CA_nobase below Mach 5 (the 9 hypersonic rows left out, headline 5.53 with them), **without the new folder**, n = 661, rms z | 5.566 | 5.549 | 5.633 / 5.598 |
| the same, supersonic band 1.2-2.5 (n = 180) | 5.728 | 5.658 | 5.955 / 5.833 |
| the same, high band 2.5-5 (n = 54) | 7.440 | 7.461 | 7.461 / 7.457 |
| training headline CD with the folder | 5.725 | 5.383 | 5.465 / 5.431 |
| registry LOCO (`--calibrate`, training, physics-only CD0 rms of ln(data/model)), **without** the folder (31 configurations) | 0.2091 | **0.2059** | |
| the same with the folder (32 configurations) | 0.2214 | 0.2015 | |
| fin-drag factor group in the LOCO selection (kw_sub, kw_trans, kw_sup) | rejected (-192.8, -1.0 se) | rejected (-186.2, -1.0 se) | |
| **holdout** headline CD, rms z (n = 377) | 6.185 | **6.143** | 5.830 / 6.734 |
| holdout, CD supersonic band (CD0 + CA_nobase pooled, n = 132) | 7.473 | 7.375 | 6.466 / 8.251 |
| holdout, high band (n = 62) | 4.765 | 4.757 | 5.164 / 6.304 |
| training flights (21), mean abs apogee error / bias | 6.30 % / +3.68 | **6.50 % / +4.11** | |
| holdout flights (35), evaluated with the scorecard run, mean abs error / bias | 11.44 % / +9.42 | 11.44 % / +9.91 | P2 11.32 / +9.43, P3 11.31 / +9.33 (first run, Qu8k holdout) |
| flights above Mach 1.2, training (10) / holdout (6), mean abs error / bias | 6.02 / +4.10; 9.77 / +3.22 | 6.44 / +4.99; 9.76 / +6.05 | |
| `cargo test --release -p bowshock-reference -p bowshock-sim` (incl. `scorecard_regression`, 16 tests) | data-only: `no_headline_is_worse_than_the_baseline` fails | all pass | |

Per configuration, the registry rows that move (CD rms z, before to after): `agardb-naca-tn3300` (training, 60-degree delta on a body, Mach 1.62 to 2.41, **not in the fit**) CD0 5.55 to 3.69 and CA_nobase 7.98 to 5.51, bias +0.068 to +0.046 and +0.076 to +0.053, still high; `agardb-t38-transonic` (holdout) CA_nobase 5.92 to 4.66; `allen2001-finbody-fin8-fin11` (holdout) 2.83 to 2.71; `a53d02` (training, 72 degree fins) CD0 2.51 to 2.67; `qu8k-deville-2011-coast` (training) 1.47 to 1.54 (bias +0.002 to -0.010); `allen2005-tail-rocket` (holdout) CA_nobase 4.42 to 4.51; `aedc-tr-75-125` (training) 5.48 to 5.43. Nothing else moves by 0.05; the two RM-10 configurations are exactly unchanged.

Flights (apogee error, measured against the fixture's):

| flight | split | peak Mach | before | after |
|---|---|---|---|---|
| dont-debate-this | training | 3.12 | +4.6 % | +7.5 % |
| qu8k | training | 3.03 | -9.6 % | -7.2 % |
| proteus-6 | holdout | 2.99 | +19.4 % | +19.5 % |
| bdale-arcas-airfest-2023 | holdout | 2.56 | +17.6 % | +18.2 % |
| fmj-black-rock-6 | holdout | 2.45 | -0.8 % | +1.7 % |
| fmj-balls-005 | holdout | 2.29 | -6.3 % | -2.9 % |
| kinsel-a601 | holdout | 2.09 | +1.9 % | +8.0 % |
| kline-rogers-l500 | holdout | 1.84 | -12.6 % | -8.3 % |
| wildhorn-euroc22 | training | 1.55 | +0.8 % | +4.5 % |
| hmc-e190 (5), torrent | training | 1.2-1.5 | unchanged | unchanged |

The three flights that motivated the item move by 3.4, 2.5 and 4.3 points toward zero (FMJ BALLS 005 and Kline-Rogers stay low, FMJ Black Rock 6 crosses to +1.7); the five supersonic swept-fin flights together go from 5.2 to 5.7 % mean error because Kinsel, Don't Debate This and Wildhorn were already high.

## 6. What it means

* **The registry supports the direction independently of the new folder** (training CD0+CA_nobase without it 5.566 to 5.549 and the supersonic band 5.728 to 5.658; the LOCO rms of the physics-only model 0.2091 to 0.2059; `agardb-naca-tn3300` (training) and `agardb-t38-transonic` (holdout), 60-degree deltas that were not in the fit, are 1.3 to 2.5 rms z better). The effect on the pre-existing registry is small because most swept-fin data in it are parallelogram fins (RM-10), subsonic or transonic, or have supersonic leading edges.
* **The flights do not.** The model over-predicts the apogee in 26 of 35 holdout flights (bias +9.4 %) and in 18 of 21 training flights (+3.7 %); for the 14 fresh holdout flights the excess is made in the boost (`docs/research/fresh-holdout-bias.md`, entry 25). Every bit of drag the data take out of a fin raises those apogees. The relief is a correct decrease of a too-large term inside an error budget whose other terms have the opposite sign; the flight gates should not be expected to like it before the boost bias is dealt with.

## 7. What I looked at (disclosure)

* **Holdout.** Every scorecard run prints the holdout; I ran five full scorecards: the baseline (without and with the new folder), P2, P3 and P4, so the holdout numbers of three prototypes were seen (the table above). The relief function (x0 = 0.95, p = 1.5) was fitted to the new training folder alone before any prototype was scored on the registry. The choice among P2, P3 and P4 was argued from training evidence (RM-10 L52J23a, a training parallelogram, worsened under P2 and P3; the Love fit does not describe parallel edges), but the holdout RM-10 free-flight set moved visibly in both (better under P2, worse under P3) and I cannot claim not to have seen it; P4 leaves it untouched by construction. The three motivating flights are holdout flights: their figures are reported here, not used.
* **Sealed.** `--sealed` was never run. The survey script that listed fin sweeps, sections and Mach ranges of every registry folder read the sealed folders' `geometry.toml` (fin section, sweep, count, thickness ratio) and counted their data rows and Mach range; no sealed data value and no model result on a sealed folder was printed or looked at. RM L50E19a and RM L50F01 are in that set and were not opened as papers.
* **Data and papers read:** NACA Report 1238 (all text, Tables I-III, Appendix A and B, Figures 11 and 12), RM L53L24a (text and the first figures), NASA TN D-3634 (text, Figures 1 and 2a), NASA TR R-100 (fin-drag section), the search hits listed in 2.2 by abstract only. Registry folders read: `unswept-wing-nose-shape-rm-a54a04/source.md`, `rm10-naca-tn3320/source.md`, geometry of `rm10-naca-l52j23a`.
* **Not done:** `--calibrate-holdout` (the one evaluation of the calibration on the holdout) and `--sealed`.

## 8. What landed

* `crates/bowshock-sim/tests/data/validation/love-naca-rep1238-triangular-wings/{geometry.toml,data.csv,source.md}`: the registry folder (training).
* `crates/bowshock-sim/data/aero-calibration.json`: refitted for the folder (`--calibrate`, training only); `baseline.json`, `level3.json`, `flights-local.json` and `docs/validation.md` regenerated.
* `crates/bowshock-reference/src/fin_wave.rs`: `swept_wave_fraction` and its test; `crates/bowshock-sim/src/aero/fin.rs`: the wave term uses it; `aero/tests.rs`: one new test, one test's expected value multiplied by the fraction.
* Not touched: `bowshock-core/src/fins.rs` (the facade's older fin model, marked for deletion, still has the plateau from the mid-chord ramp).

## 9. What would settle it

* One look at the sealed delta wings (RM L50F01, 60-degree delta wings on the same body, free flight to Mach 1.75): a clean out-of-sample test of `R(x)` at x = 0.5 to 1.0 on a different section, only if the owner decides to adopt a model change (the set is spent once looked at).
* RM L53L24a digitised (60-degree delta, flat-midsection sections, all x below 1, Mach 0.8 to 1.9).
* A fins-on/off tunnel run of a clipped delta with bevelled thick plates at Mach 1.4 to 2.2 (the table's own request), or a coast record with accelerometer of an FMJ-like rocket.
* The boost bias of the flights (`fresh-holdout-bias.md`): until it is explained, no drag change that lowers drag will improve the apogees in aggregate.

## 10. Reproduce

```sh
export BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng"
cargo run --release -p bowshock-sim --example scorecard                  # docs/validation.md, target/scorecard.json
BOWSHOCK_NEW_CALIBRATION_VERSION=1 cargo run --release -p bowshock-sim --example scorecard -- --calibrate   # training only
cargo test --release -p bowshock-reference -p bowshock-sim
```

The analysis scripts of the prototype (Report 1238 tables and Puckett's formulas, the reduction of `R(x)`, the exact wedge pressures, the generator of the registry folder) were scratch files and are not in the repository; the folder's `source.md` and `geometry.toml` carry every number they produced.
