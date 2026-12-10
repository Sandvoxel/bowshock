# Why the fresh holdout flights of Knowles and Garbee read +14 to +19 %

Made at HEAD `261ceb9` (changelog 23-24 in), nothing in the model or the fixtures changed. `[INFERENCE]` marks a conclusion that is not a direct reading of a source or a run. `--sealed` was never run, nothing was committed.
The 14 flights stay **holdout**: no model change was decided by them and no fixture was corrected.

## 1. Answer

1. **Mostly boost, with a coast part the data cannot separate from the mass.** The model's burnout speed is 5-16 % above the GPS speed (peak speed +4.8, +10.6, +11.4, +15.1 % on four flights; Angelfire 2006 M1419W +18.4 %, from a track with gaps). Flying the model's own coast from the measured GPS state at burnout (`knowles_coast.md`, section 4) reproduces the GPS apogee within **-1.2 to +2.0 % on three of four tracks of one airframe at the recorded mass, and ends -7.2 % on the fourth** (2008 M2500GG, the cleanest flight: weighed, 5 Hz to the end, near vertical). A coast that ends 7 % low from a measured state means that state's speed is about 4 % low or the model's drag is too high (apogee gain goes as speed squared) `[INFERENCE]`; the track's burnout is ambiguous there (the GPS speed maximum is 50 m higher than the model's burnout), and starting at that maximum gives -4.8 %. So on the one flight that would test it best, the coast is not shown to be right.
2. **The wider record of the same test is mixed** (`coast_from_state.md`, `supersonic-gap.md`): Angelfire +2.0, +0.8, -1.2, -7.2 %; Prometheus +0.1 % (a log the base constant was checked against, changelog 20); Hyperion-II +2.1 to +6.4 % (recorded mass, and 21 % more mass); Proteus 6 +13 %. With the mass above the recorded one the coast share grows: every 10 % of mass moves the Angelfire results by about +1 point on the three that are near zero and +2 on the 2008 flight (column (d), (e)), Hyperion's by about 2 points per 10 %.
3. **Impulse or mass cannot be separated, and the two readings put different shares in the coast.** The fixed-mass thrust factor that reproduces the measured apogee is 0.82-0.93 of the catalogue curve on the nine Knowles flights (0.85 Goblin 10, 0.89 ARCAS); the launch weight that does it, with the curve as it is, is +6 to +26 % above the recorded one (Goblin 10 +31 %, ARCAS +29 %). Published delivered-versus-certified impulse is 0 to -4 % (`boost-speed.md` 5.1), so 4-10 points on the weighed flights and up to 14 on the others are not explained by the motor files' known behaviour. If the cause is impulse the whole excess is boost; if it is mass, part of it is in the coast (a heavier rocket decelerates less in the coast, and the model's coast drag would then be too high by the same share).
4. **No fixture was found to disagree with its source** (section 3); the one candidate error, the Angelfire fin, is the equal-area trapezoid of the dimensioned drawing, right to 0.2 %.
5. **The three Student Launch flights (+2.2, +4.7, -2.6 %) are fine**; the problem is in the flights that share an old-reload motor and a hand-recorded mass: nine Knowles flights and Garbee's two.
6. **Verdict per flight (section 6):** unknown, flagged, with its consequence; no model change is made.

## 2. What was looked at (disclosure)

* The 14 fixtures and their scorecard rows (`target/scorecard.json` of a `--no-docs` run at `261ceb9`: the 14 flights read 15.26 / +14.88, as changelog 23).
* The five published Knowles GPS tracks (KML: 2006 M1419W, 2006 L952W, 2007 M1419W a and b, 2008 M2500GG; `fetch-knowles.sh` downloads them, the files are not in the repository); the Angelfire flight-data page text (peak accelerations and speeds of the ARTS altimeter); the CAD drawing; the log book; Garbee's Goblin 10 page; the TMT certification letters of the M1419W and M1315W; ThrustCurve's pages of both; the compilation `hpr-lot-impulse.md`.
* Model runs of these 14 flights with `supersonic_gap fly`: as fixtured; at other launch weights (bisection to the measured apogee); with the motor's thrust column scaled (bisection to the measured apogee). Scaled files were in `/tmp`, never in the repository. None of this is a tuned change; the numbers below are diagnostic.
* The RASAero II `rasp.eng` is not on this machine: `BOWSHOCK_RASP_ENG` could not be set, so the local supersonic rows of `flights-local.json` were not re-flown (no input of theirs changed).

## 3. Fixture re-check against the sources

| item | source | fixture | result |
|---|---|---|---|
| length, diameter | CAD sheet 1: 11 ft 0.25 in, 5.15 in | 132.25 / 5.15 | agrees |
| fin | CAD sheet 4: five-sided (root 27.876, tip chord 7.625, span 6.125, forward-swept trailing edge), 0.130 in G10, 7.5 deg diamond on both edges | equal-area trapezoid 27.876 / 7.625 / 5.9687 | area 106.0 in^2 against 105.96 (shoelace of the drawing's vertices); the span is 2.6 % short, a second-order term |
| motor, M1419W | TMT letter of 31 Dec 1998: 7 755.5 N s, burn 7.1 s, propellant 4 077 g, test of the "-Plug" motor | bundled curve 7 674 N s (the 2006 RASP of the same test, 7.94 s tail), 4.032 kg | agrees to 1 %; propellant 1 % lower |
| motor, M1315W | TMT letter of 2 Nov 1999: 6 713.5 N s, 3 499 g | 6 645 N s, 3.450 kg | agrees to 1 % |
| motor, M1297W | recertified 2004 as M1297W (was L1120W) 5 416.6 N s | 5 414 N s | agrees |
| mass, Goblin 10 | page: 25.2 lb without the motor, motor about 10.25 lb | 25.2 + 10.22 = 35.42 lb | agrees |
| mass, Angelfire | flight sheets "LO weight" 2005-06; log book "51#14oz" (2007), "Weighed 52.5#" (2008) | as logged | agrees with the source; see 6 for what the source may mean |
| site elevation | GPS first fix of each KML (943.9 m, 1 380.4 m, 686.4 m) | 3 097, 4 529, 2 262 ft | agrees (the fixture's 2 262 is 10 ft above the fix) |
| apogee definition | GPS: maximum altitude less the first fix on the pad; RRC2 pairs straddle it (10 172 / 10 404 against GPS 10 326 on 13 Jul 2007) | GPS where a track exists, ARTS barometer in 2005 | agrees; the GPS datum is above-pad, not MSL |
| rail angle | not recorded | 0 | unknown; the tracks show 2-18 deg lean (section 5) |

## 4. Boost against coast

**Reproduce:** `tools/flight-comparison/coast-logs/fetch-knowles.sh <dir>`, then `KNOWLES_KML=<dir> python3 tools/flight-comparison/coast-logs/knowles_coast.py > knowles_coast.md` (numpy; it flies each fixture with `cargo run --release -p bowshock-sim --example supersonic_gap -- fly <id> --traj`, an existing example). The committed output is `tools/flight-comparison/coast-logs/knowles_coast.md`, made at `320c7ea` plus the working tree of 10 Dec 2026 (the atmosphere of changelog 23 is in; the first version of this note was made before and its numbers did not move). The tracks are Vern Knowles' and are read from his site, not copied.

Heights are above the pad; speeds are GPS positions differenced over 0.8 s (5 fixes per second, the flyer's statement); a height-matched pair of model and GPS speed does not depend on the time base. The model's coast is a point mass going straight up with the model's own Cd(Mach), density and sound speed taken from its coast samples; started from the model's own burnout state it ends 0.0-1.0 % from the model's own apogee (the check of the method, column "method check"). Excerpt (all columns, and the mass +10 / +20 % variants, in the committed file):

| flight | model / GPS speed at 100 / 250 / 500 / 1 000 / 1 500 m | coast from the GPS state at the model's burnout, against the GPS apogee | the same, mass +20 % | from the GPS speed maximum (lower bound) |
|---|---|---|---|---|
| 2006 L952W | 1.04 / 1.05 / 1.04 / 1.13 / 1.39 | +2.0 % | +3.2 % | -1.2 % |
| 2007 M1419W a | 1.00 / 1.03 / 1.06 / 1.12 / 1.18 | +0.8 % | +3.0 % | -3.3 % |
| 2007 M1419W b | 0.49* / 0.98 / 1.04 / 1.12 / 1.18 | -1.2 % | +1.0 % | -7.8 % |
| 2008 M2500GG | 1.16 / 1.19 / 1.16 / 1.13 / 1.15 | -7.2 % | -2.7 % | -4.8 % |

\* a spike of the track at the start. The 2006 M1419W track has gaps in the boost and is not used (the script prints it, flagged).

Reading, with the limits of this test: (a) three of four tracks reproduce the apogee from the measured state at the recorded mass, one is 7 % low: the coast of the model is not shown to be wrong on this airframe, nor shown right on its cleanest flight; (b) the state is a GPS state (a receiver position filter lags the true position by a fraction of a second, which shifts a height-matched pair along the flight's own curve and, taken at burnout, drops the thrust still to come; the 'speed maximum' column is the corresponding lower bound); (c) a vertical point mass against flights that lean 0.1-4.9 % of the apogee (section 5); (d) the mass is the recorded one, and 10-20 % more adds 1 to 2 points per 10 % to the coast result, which is the same quantity that the boost reading needs (section 7); (e) the coast drag of the earlier checks (`ork-gap.md`, `base-drag.md`) was for flights of known mass, which these are not.

The 2008 flight, near vertical, is 16-19 % fast at 100-250 m, before drag can matter (4 % of the thrust at 125 m/s), so that flight's speed excess is there from the first second `[INFERENCE: a lag in the receiver's position is a delay and cancels in height-matched pairs]`; the 2007 flights are within 3 % at 100-250 m and drift to +12 % at 1 000 m: a deficit that grows through the burn.

Peak acceleration of the ARTS accelerometer (the flyer's sheet; whether it is net of gravity is not stated): 6.9 g (2005 M1939W), 5.29 g (2006 M1419W), 4.0 g (L952W), 5.8 g (2007 M1419W b), against the model's net a/g of 9.3, 6.6, 4.3, 6.0: 0.74, 0.81, 0.93, 0.96 of it. Read as proper acceleration they are 0.67-0.83. Either way the heaviest motor of the set (M1939W) falls shortest. (From the model's flight, `supersonic_gap fly --traj`; the sheet figures are the flyer's page text.)

## 5. Trajectory

(The last table of `knowles_coast.md`.)

| flight | GPS apogee downrange | horizontal speed at apogee | v^2/2g as % of apogee height |
|---|---|---|---|
| 2006 M1419W | 1 011 m (33 %) | 53.9 m/s | 4.9 |
| 2006 L952W | 576 m (35 %) | 30.5 | 2.9 |
| 2007 M1419W a | 894 m (28 %) | 32.6 | 1.7 |
| 2007 M1419W b | 593 m (19 %) | 20.3 | 0.7 |
| 2008 M2500GG | 169 m (5 %) | 7.5 | 0.1 |

The energy left in the sideways speed is at most 4.9 % of the apogee, on the one flight that is +24.9 %. The 2008 flight, 0.1 %, is +10.6 % and its burn is the shortest.

## 6. Per flight

"Weight to apogee" is the launch weight at which the model (curve as it is) reaches the measured apogee, geometric height; "impulse factor" is the thrust column's factor that does. Both use the model's drag. For the barometric flights a few percent of the measured apogee is the barometer's reading of the column, so those columns are +-2 points.

| flight | error now, % | recorded lb | weight to apogee lb (%) | impulse factor | evidence | decision |
|---|---|---|---|---|---|---|
| vk-angelfire-2008-m2500gg | +10.6 | 52.5 weighed | 57.4 (+9) | 0.93 | GPS; model 16 % fast at 100 m; coast from the GPS state -7.2 % (-4.8 % from the speed maximum) | unknown (impulse per mass 7 % low); AMW curve is a 2005 certification, delivered impulse not measured |
| vk-angelfire-2007-m1419w-b | +13.9 | 51.9 | 57.3 (+10) | 0.93 | GPS; coast from the GPS state -1.2 % | unknown, as above (the weight equals the 16 Jun figure: possibly carried over) |
| vk-angelfire-2007-m1419w-a | +16.5 | 51.9 weighed (51#14oz) | 58.1 (+12) | 0.91 | GPS; coast from the GPS state +0.8 %; 1.7 % of apogee is lean | unknown |
| vk-angelfire-2006-l952w | +11.6 | 47 (sheet) | 50.0 (+6) | 0.87 | GPS; coast +2 %; 2.9 % lean; 13 deg off the rail | unknown; lean is a quarter of it |
| vk-angelfire-2006-m1419w | +24.9 | 48 (sheet) | 57.5 (+20) | 0.86 | GPS apogee only; track broken in boost; 4.9 % lean | unknown; mass entry is the RockSim-era "LO weight" |
| vk-angelfire-2005-m1939w | +8.9 | 53 (log book; sheet 52) | 63.0 (+19) | 0.89 | ARTS barometer; peak accel 0.7-0.75 of model | unknown |
| vk-angelfire-2005-m1315w | +31.0 | 44.5 | 56.0 (+26) | 0.83 | ARTS barometer, three altitudes 8 108-9 484 ft, weathercocked; flagged low | unknown (low confidence) |
| vk-angelfire-2005-l1060gg | +33.1 | 40.7 | 49.8 (+22) | 0.82 | ARTS barometer, three altitudes 13 % apart; flagged low | unknown (low confidence) |
| vk-wildfire-2002-m1315w | +21.9 | 44.8 (equals the flyer's RockSim weight) | 53.1 (+19) | 0.88 | GPS apogee, RRC2 pair 8 803 / 8 921 agree; flyer's RockSim 10 379 ft (+16 %) | unknown |
| bdale-goblin10-2008-m1297w | +14.2 | 35.42 (weighed + motor) | 46.3 (+31) | 0.85 | two barometers 4 ft apart; flyer's pre-flight RockSim "just under 7 000 ft" (Bowshock 6 853 ft); his post-flight file with user-fixed Cd gives 5 959 ft; his own max velocity reading is above his simulation | unknown; **flyer's own prediction was as high as Bowshock's** |
| bdale-arcas-airfest-2023 | +17.6 | 49.8 | 64.1 (+29) | 0.89 (flown with the derived 97.2 % file) | single stated apogee; with 0.89 the model's peak Mach is 2.25, the stated "2.2+" (as flown it is 2.56) | unknown; the motor is our estimate; Proteus 6's coast-drag deficit (changelog 24) acts the other way |
| ncsu-tacholycos-2018-vdf | +2.2 | 44.3 | 46.3 (+4.5, geometric) | - | no change | fine |
| ncsu-tacholycos-2024-reflight | +4.7 | 52.5 | 55.4 (+5.6) | - | CG inferred; flagged low | fine within its doubt |
| toledo-astraeus-2026-vdf | -2.6 | 40.9 | 39.9 (-2.4) | - | | fine |

Not a fixture correction in any row: no source contradicts a number of the fixture, and a changed mass or a scaled curve would be a fit to the measured apogee, which the rules forbid for holdout flights. **No fixture, `flights.toml` or baseline file was edited, so no scorecard regeneration, `--write-baseline` or `update_accuracy_tables.py` run is due.** `cargo test --release -p bowshock-sim --test scorecard_regression` passes (16 tests).

## 7. Evidence for and against a mass cause

For: (a) the weights that matter (2002, 2005-06 sheets) are, as far as shown, the flyer's RockSim lift-off weights (the Wildfire's 44.8 lb is; the Angelfire RockSim stand-in says 51.5 lb with the M1939W, close to the 52-53 lb of the 2005-06 sheets); a drawing-program mass omits epoxy, paint, fillets and wiring; (b) the flights are ordered by how well the weight was known: the impulse factor rises from 0.82-0.83 (2005 logs) through 0.86-0.89 (2006 sheets) to 0.91-0.93 (2007-08, weighed on a scale); (c) the flyer's own RockSim, on the same weights, is +5 to +16 % high, as is Garbee's pre-flight one. Needed: +5-6 lb on the scale-weighed 2007-08 flights, which is about the weight of a motor case (the RMS-98/7680's mass is not in the sources read).

Against: (a) Garbee's Goblin was weighed with and without the motor, and still needs 0.85; (b) the 2008 AMW motor and the 2007 AeroTech M1419W give the same factor within 2 points but have unrelated hardware; (c) a constant added mass would show at 100 m (5 % in speed on the 2007 flights); it does not (+0.5-3 %), while the speed error grows through the burn like a thrust or drag shortfall `[INFERENCE: the GPS speed at 100 m is good to about 3 %]`.

The separation is not possible from this data: the accelerometer, the GPS speed and the coast each give a ratio of thrust, drag or mass to mass.

## 8. Still unexplained

* Impulse-per-mass 7-16 % below the model on the Knowles flights and 15 % on the Goblin, with no source contradicting the inputs. The known delivered-impulse shortfall is 0 to -4 % (`boost-speed.md`), the 2001-04 TMT repeat pairs have median -2.7 %, independent static firings -3.5 to -6.8 %.
* Whether the 98 mm and 75 mm W reloads of 2002-08 delivered less than their 1998-99 certifications. A test to settle it: a static firing of a current M1419W / M1315W on a calibrated stand, or the ARTS raw accelerometer file of one Angelfire flight (the sheets are plots, not data).
* The ARCAS's motor (a derived file), peak Mach 2.56 against the stated "2.2+".
* Time to apogee: the model is 9 %, 7 % and 5 % long on three GPS flights while its apogee is high: a late, weak burn rather than a slightly lower speed `[INFERENCE]`.
* The consequence for the app: any prediction of a heavy-reload M-class rocket from the cert curve and the builder's logged weight is 10-25 % high on the evidence of these flights; the app's Monte Carlo draws the impulse 0.973 of certified (`boost-speed.md`), which is far from the 0.82-0.93 these flights need.
