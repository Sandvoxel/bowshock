# Supersonic flights: where Bowshock's drag disagrees with RASAero II and with the measurements

Kinsel A-601, Kline-Rogers L500, Proteus 6, Qu8k. The analysis was made in a scratch worktree at 9c9c4a2 with a set of environment-variable experiment hooks (scratch, not kept in the repository); the one change it proposed, section 7, is in the repository (entry 12 of `docs/aero-changelog.md`).
Local motors are flown from `BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng"`.
RASAero II was **not run** (it is a GUI program; CrossOver is installed here but I did not drive the owner's session): every statement about RASAero II rests on its manual, its `.CDX1` input files and its stored outputs
(`table_ft`, `file_ft`, peak speed, time to apogee). Statements no run backs are marked `[INFERENCE]`.

> **Status (final).** Sections 1-9 are the diagnosis at 9c9c4a2 and stay as written. Section 10 is the state after the three changes of the owner's decision were made in the main checkout (HEAD 2a6ae30): entry 12 (exact wedge fin wave drag, the patch of section 7), 13 (thrust rises with altitude) and 14 (default finish in the flight headline, RASAero II's setting as a second run, stated nozzles), with `docs/aero-changelog.md` entries 12-14.

> **Reproducibility (read first).** This note is a record of a diagnosis; the repository reproduces only part of it.
> * **Reproducible from the repository:** every apogee and error of the headline columns in sections 1 and 10.2 and the aggregates in 10.2 (`cargo run --release -p bowshock-sim --example scorecard`, with `BOWSHOCK_RASP_ENG` set; V = `docs/validation.md`); the per-flight RASAero II comparison, the apogee of each drag term, "no exhaust credit" and the energy shares of sections 3-4 *at HEAD* (`tools/flight-comparison/run.sh`, subcommand `flight_comparison rasaero`; `docs/flight-comparison.md` section 4 has them regenerated, and they differ slightly from the 9c9c4a2 numbers quoted below).
> * **Not reproducible from the repository** (they came from the scratch hooks and Python drivers, not kept): the single-term factors and band sensitivities (sections 5.1, 5.2), the hypothesis table (5.3), the roughness / atmosphere / rail-button / nozzle variants of section 4's steps and of section 7 items 4-8, the Mach-class breakdown and "+10 % of one term" table of 10.3, and the RASAero II fits (x3.5 rail buttons). Each of these is marked *(scratch)* below where it is quoted. They stand as the author's recorded results; treat them as leads, not as checks.
> * The "coast logs" (`tools/flight-comparison/coast-logs/`) and the mass hypothesis are in `docs/flight-comparison.md` sections 2.1 and 3.3.

## 1. Answer

The four gaps do not share a cause, and three of the causes are not drag terms of Bowshock's that data say are wrong.

1. **Kinsel A-601 (-16.6 %): one term, in one regime. The fin wave drag at Mach 1.2-2.** The fin has 1/8 in wedges on a 1/4 in thickness: a 45 degree bevel. Bowshock charges it Ackeret's linear theory, `2/f tau^2/beta`, which at 45 degrees
   gives 1.41 on each face where a wedge face cannot exceed the stagnation pressure (1.53 at Mach 1.5) or the aft face the vacuum's (0.63). That one term is 1.18 of a total Cd of 1.84 at Mach 1.2 and 0.71 of 1.28 at Mach 1.5 (56-64 %
   of the rocket's drag; 58 % of its ascent drag energy). The exact oblique-shock and Prandtl-Meyer pressures give 0.35 and 0.32. **The patch does that: Kinsel -16.6 % -> +3.5 %** (GPS 42 771 ft; the other instruments of the flight read 40 113-44 924 ft),
   the registry's CD rms z improves on both splits (6.290 -> 6.260 holdout, 6.728 -> 6.683 training), the holdout flights' mean |error| 8.48 -> 7.86 %.
2. **Kline-Rogers L500 (-14.0 %): not a drag term. It is the finish rule and the missing thrust-with-altitude.** RASAero II was given a smooth surface with laminar-to-turbulent transition; the scorecard flies every rocket at 20 um fully turbulent.
   With RASAero II's surface and flow and the altitude thrust Bowshock reaches 24 618 ft, **-0.6 % of the optical track**. The remaining uncertainty is the power-on base drag at moderate thrust coefficient (section 6.2).
3. **Proteus 6 (+13.2 %) and Qu8k (+10.8 %): Bowshock's drag is too low, but by more than the table says, and the excess is in the coast.**
   * RASAero II raises motor thrust with altitude (its manual: the sea-level curve plus `(p_sl - p) A_exit`); Bowshock flies the catalogue curve at every altitude. Adding it to Bowshock raises Proteus by 8.6 % and Qu8k by 11.1 % of apogee,
     so the *physical* errors are **+23 % and +22 %**, not +13 % / +11 % (and the factors on the whole Cd that close the measured apogees are 1.27 / 1.22, not 1.16 / 1.11). That is a flight-model difference, not a drag term.
   * Proteus has a measured peak speed (3201 ft/s, Mach 2.94, the same accelerometers). Bowshock **with** the altitude thrust gives 3196 ft/s (-0.2 %); without it 3095 (-3.3 %); RASAero II 3063 (-4.3 %). So the boost drag
     is right and the apogee error is in the power-off drag: the coast needs **x1.47 (Proteus) and x1.44 (Qu8k)** on the whole Cd of the coast with the altitude thrust (x1.28 / x1.21 without it).
   * RASAero II's higher drag on these two flights is reproduced, apogee, peak speed **and** time to apogee, by **x3.5 on Bowshock's rail-button drag alone** (the factor is fitted to RASAero II's apogee; the two numbers it was not fitted to come out at Proteus 3054 ft/s and 68.8 s against RASAero II's 3063 and 68.7, Qu8k at x3.6 3735 and 86.0 against 3753 and 85.9). `docs/rasaero-comparison.md` independently measured RASAero II's guide charge at 3.1-3.9 times Bowshock's on another rocket (two rail guides: 0.210 against 0.068 at Mach 2, 0.197 against 0.050 at Mach 0.3). `[INFERENCE]` its guide model is what separates the two programs here; no published data supports a guide that heavy.
   * No single physical term closes the measured gap by a factor the data allow (section 5.3: friction x1.4-1.8, pressure x1.5-2.5, fins x1.4-2.8, coast base x2.4-4, buttons x2.1-3.2). The registry's finned bodies at Mach 2.2-5 are 7-8 % low
     on average (worth +3 points of apogee), the rest has no support in tunnel data. Candidates left: guides and protuberances, angle of attack (coning), the cold-wall friction of the first seconds at Mach 3, the integrated-accelerometer
     apogee itself. None is decided by data in the repository.
4. **Dismissed by the numbers:** laminar run / low-Reynolds friction (2-3 % of the drag energy of the high flights is spent below Re_L 1e7, 0-0.8 % below 3e6, and the sign is the wrong one), the nose (8-12 % of the Cd, and the best-scored
   quantity of the registry), the transonic rise width (10 % of all drag between Mach 0.8 and 1.2 is worth 0.2-1.7 points of apogee), the power-off base correlation at Mach 2-3 (x2.4-4 would be needed), the power-on base for the two high flights
   (0.9 and 2.2 points between "as is" and "no jet effect").
5. **Fixture checks (section 4):** mass, CG, site, rod, motor curve, geometry and burnout are RASAero II's own. What differs: the finish/flow RASAero II was given, its nozzle exit diameter (4-8 %), its thrust with altitude, the wedge-fraction
   convention of the fixtures (13-28 % too much thin-wedge wave drag), the thrust curve of Proteus, which starts at 0.25 s (holding its first point from t = 0 adds 5.2 % of apogee), and the atmosphere above the site (a constant +19 K offset
   to 85 km in Bowshock; RASAero II's is undocumented; fading it out by 11 km lowers the four apogees by 1.2-2.4 %).

## 2. What each number rests on

| flight | measured apogee | instrument | RASAero II apogee: table | file (v1.0.2.0) | notes |
|---|---|---|---|---|---|
| Kinsel A-601 | 42 771 ft | GPS | 41 086 (-3.9 %) | 41 098 | same flight: Adept baro 42 231, ARTS II baro 40 113, ARTS II integrated accelerometer 44 924 ft (-6 % .. +5 % of the GPS value) |
| Kline-Rogers L500 | 24 771 ft | optical track | 26 485 (+6.9 %) | 26 509 | |
| Proteus 6 | 85 067 ft; peak 3201 ft/s (Mach 2.94) | integrated accelerometer, mean of two | 86 799 (+2.0 %) | **81 499** | baro and GPS stopped above 46 000 ft; the accelerometer agreed with the baro up to there (RASAero II page, note 6) |
| Qu8k | 121 478 ft | integrated accelerometer, mean of two | 116 254 (-4.3 %) | **119 684** | very vertical flight, landed 3 miles away |

RASAero II's comparison table and its own example file differ by 6.1 % on Proteus and 3.0 % on Qu8k (another release); the stored peak speeds and times to apogee are the file's. The whole-Cd factors that reproduce RASAero II's table apogees (0.82, 0.77, 1.14, 1.17 for Kinsel, Kline-Rogers, Proteus 6, Qu8k, at 9c9c4a2) are against those table apogees;
against the files they are 1.27 / 1.15 on the two high flights with RASAero II's inputs. Two of the four measurements are second integrals of accelerometer data over 60-90 s: a bias of 0.05 g over 60 s is 880 m (3 %).

## 3. The four flights from the fixtures and a Bowshock run

Inputs (fixture | RASAero II's file):

| | Kinsel A-601 | Kline-Rogers L500 | Proteus 6 | Qu8k |
|---|---|---|---|---|
| reference diameter, A_ref | 6.50 in (fin can), 0.02141 m^2 | 2.26 in, 0.00259 | 6.00 in, 0.01824 | 8.375 in (can), 0.03554 |
| length | 169 in | 62 in | 171 in | 167 in |
| launch weight (fixture and RASAero II), dry mass | 154.46 lb, 18.1 kg | 8.5 lb, 1.24 kg | 186.7 lb, 27.3 kg | 314.5 lb, 27.0 kg |
| motor (burn time) | P4935 (11.93 s) | L500 (6.23 s) | P9381 (8.00 s; its curve starts at 0.25 s) | Q18000 (10.0 s) |
| nozzle exit diameter: Bowshock's estimate / RASAero II's input | 3.32 / 3.09 in | 1.08 / 1.00 | 4.61 / 4.80 | 5.67 / 6.00 |
| base area / A_ref (exit area / A_ref) | 1.00 (0.26), flat | 1.00 (0.23), flat | 0.69 (0.59), 1 in boat-tail 6 -> 5 in | 0.64 (0.46), 1.1 in boat-tail 8.375 -> 6.7 in (37 degrees, steeper than the 15 degrees of Stoney's equation) |
| fins | 4 x hexagonal, root 17, tip 6, span 7 in (1.08 cal), sweep 9.5; t 0.25 in; wedges 0.125 in (45 degrees); edges / A_ref 0.21 | 3 x hexagonal, root 11, tip 0, span 5 (2.21 cal), sweep 9.8; t 0.125; wedges 0.66 / 0.30 in (5 / 12 degrees); 0.47 | 3 x hexagonal, root 10.1, tip 3.05, span 9 (1.50 cal), sweep 7.05; t 0.1875; wedges 2 / 1 in (3 / 5 degrees); 0.18 | 4 x hexagonal, root 22, tip 5, span 7.5 (0.90 cal), sweep 14; t 0.25; wedges 0.75 / 0.6 in (9 / 12 degrees); 0.14 |
| rail guides (two, in the model) | 0.75 x 0.75 in | none | 1.5 x 0.7 in | 1.021 x 1.021 in |
| surface RASAero II was given (the scorecard flies 20 um turbulent for every fixture; the fixtures' `roughness_in` is RASAero II's setting, kept for reference) | Smooth Paint 6.35 um, trip (`Turbulence True`) | Smooth (0), laminar-to-turbulent | Smooth (0), laminar-to-turbulent | Smooth Paint 6.35 um, trip |
| site, rod | 3 933 ft, 80 F, 14 ft at 0 deg | 2 848 ft, 80 F, 8 ft at 0 | 3 933 ft, 80 F, 18 ft at 2 | 3 750 ft, 80 F, 16 ft at 2 |
| temperature offset from ISA (all altitudes) | +19.5 K | +17.3 K | +19.5 K | +19.1 K |

The run (Bowshock as it is):

| | Kinsel A-601 | Kline-Rogers L500 | Proteus 6 | Qu8k |
|---|---|---|---|---|
| apogee, time to apogee (RASAero II) | 35 677 ft, 46.2 s (41 098, 49.1) | 21 312 ft, 30.3 s (26 509, 34.1) | 96 316 ft, 76.4 s (81 499, 68.7) | 134 555 ft, 92.5 s (119 684, 85.9) |
| peak speed (RASAero II) | 1 923 ft/s (2 089), Mach 1.77 at burnout, 13.7 kft | 1 993 (2 229), Mach 1.78 at t = 4.4 s, 5.6 kft | 3 095 (3 063), Mach 2.84 at t = 7.4 s, 12.9 kft | 3 732 (3 753), Mach 3.45 at t = 8.8 s, 14.9 kft |
| burnout | 11.93 s, 13 757 ft, Mach 1.77 | 6.23 s, 8 959 ft, Mach 1.47 | 8.00 s, 14 823 ft, Mach 2.81 | 10.00 s, 19 332 ft, Mach 3.36 |
| time above Mach 1.2 | 9 s | 5 s | 36 s | 50 s |
| Reynolds number on the length, max (Mach > 1.2) | 1.1e8 | 4.8e7 | 1.7e8 | 1.8e8 |
| share of the ascent's drag energy spent with the motor burning | 68 % | 79 % | 42 % | 47 % |
| drag energy by term (friction / pressure / base / fins / buttons) | 17 / 6 / 16 / 58 / 3 % | 31 / 6 / 23 / 40 / 0 | 39 / 19 / 10 / 15 / 16 | 29 / 25 / 10 / 25 / 11 |
| mean Cd burning, coasting | 0.890, 0.530 | 0.777, 0.658 | 0.422, 0.565 | 0.357, 0.505 |
| drag energy spent below Re_L 1e7 / 3e6 | 0.05 / 0.00 % | 0.88 / 0.01 % | 2.04 / 0.26 % | 2.90 / 0.79 % |

Time (s) per Mach band, motor burning / coasting, with the altitude, Reynolds number (on the length, million) and the share of the ascent's drag energy; then the drag energy by term in the band (friction | pressure | base | fins | buttons, %):

**Kinsel A-601**

| Mach band | burn s | coast s | alt kft | Re_L 1e6 | cd burn | cd coast | share of ascent drag energy | fric | pres | base | fins | lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.0-0.8 | 4.4 | 23.7 | 0-36 | 0.0-62.4 | 0.427 | 0.487 | 2 % | 57 | 2 | 14 | 21 | 6 |
| 0.8-1.2 | 1.9 | 7.2 | 2-26 | 28.7-87.7 | 0.890 | 0.663 | 13 % | 25 | 7 | 19 | 45 | 4 |
| 1.2-1.5 | 2.0 | 2.0 | 4-19 | 55.2-100.3 | 1.522 | 1.492 | 30 % | 13 | 5 | 15 | 64 | 3 |
| 1.5-2.0 | 3.6 | 1.5 | 7-16 | 76.3-106.3 | 1.097 | 1.124 | 55 % | 16 | 6 | 16 | 59 | 3 |
| 0.0-9.0 | 11.9 | 34.3 | 0-36 | 0.0-106.3 | 0.886 | 0.609 | 100 % | 17 | 6 | 16 | 58 | 3 |

**Kline-Rogers L500**

| Mach band | burn s | coast s | alt kft | Re_L 1e6 | cd burn | cd coast | share of ascent drag energy | fric | pres | base | fins | lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.0-0.8 | 1.4 | 19.5 | 0-21 | 0.0-24.6 | 0.623 | 0.676 | 4 % | 56 | 0 | 10 | 34 | 0 |
| 0.8-1.2 | 0.7 | 3.5 | 1-14 | 16.5-36.2 | 0.673 | 0.682 | 12 % | 44 | 5 | 24 | 27 | 0 |
| 1.2-1.5 | 0.8 | 1.1 | 1-10 | 27.7-43.8 | 0.936 | 0.885 | 21 % | 29 | 6 | 24 | 41 | 0 |
| 1.5-2.0 | 3.3 | 0.0 | 3-9 | 36.5-48.3 | 0.826 | – | 64 % | 28 | 6 | 23 | 42 | 0 |
| 0.0-9.0 | 6.2 | 24.1 | 0-21 | 0.0-48.3 | 0.779 | 0.686 | 100 % | 31 | 6 | 23 | 40 | 0 |

**Proteus 6**

| Mach band | burn s | coast s | alt kft | Re_L 1e6 | cd burn | cd coast | share of ascent drag energy | fric | pres | base | fins | lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.0-0.8 | 2.0 | 25.2 | 0-96 | 0.0-64.1 | 0.528 | 0.802 | 0 % | 59 | 12 | 4 | 14 | 11 |
| 0.8-1.2 | 0.9 | 12.1 | 1-86 | 1.8-94.9 | 0.552 | 0.739 | 2 % | 45 | 20 | 5 | 19 | 12 |
| 1.2-1.5 | 0.6 | 8.1 | 2-74 | 4.8-114.8 | 0.519 | 0.725 | 3 % | 41 | 19 | 7 | 20 | 13 |
| 1.5-2.0 | 1.0 | 11.3 | 3-62 | 10.3-145.2 | 0.440 | 0.572 | 12 % | 41 | 18 | 10 | 17 | 14 |
| 2.0-2.5 | 1.1 | 8.1 | 5-43 | 35.8-167.3 | 0.369 | 0.448 | 31 % | 39 | 19 | 12 | 15 | 15 |
| 2.5-3.0 | 2.4 | 3.5 | 7-24 | 98.9-171.7 | 0.324 | 0.387 | 51 % | 39 | 20 | 10 | 15 | 17 |
| 0.0-9.0 | 8.0 | 68.4 | 0-96 | 0.0-171.7 | 0.434 | 0.680 | 100 % | 39 | 19 | 10 | 15 | 16 |

**Qu8k**

| Mach band | burn s | coast s | alt kft | Re_L 1e6 | cd burn | cd coast | share of ascent drag energy | fric | pres | base | fins | lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.0-0.8 | 2.7 | 26.6 | 0-135 | 0.0-63.2 | 0.375 | 0.835 | 0 % | 49 | 19 | 6 | 18 | 9 |
| 0.8-1.2 | 1.1 | 12.5 | 1-123 | 0.3-91.2 | 0.421 | 0.701 | 1 % | 39 | 32 | 3 | 16 | 10 |
| 1.2-1.5 | 0.8 | 8.8 | 2-110 | 0.8-110.3 | 0.503 | 0.756 | 2 % | 29 | 25 | 2 | 35 | 9 |
| 1.5-2.0 | 1.3 | 13.5 | 4-98 | 1.9-136.8 | 0.421 | 0.576 | 7 % | 30 | 24 | 7 | 31 | 9 |
| 2.0-2.5 | 1.1 | 10.7 | 6-73 | 7.9-157.6 | 0.344 | 0.432 | 14 % | 30 | 23 | 10 | 27 | 9 |
| 2.5-3.0 | 0.9 | 6.5 | 9-49 | 32.0-174.0 | 0.292 | 0.347 | 24 % | 29 | 24 | 12 | 25 | 10 |
| 3.0-3.5 | 2.1 | 3.9 | 12-31 | 89.6-184.4 | 0.252 | 0.296 | 51 % | 29 | 25 | 10 | 24 | 12 |
| 0.0-9.0 | 10.0 | 82.5 | 0-135 | 0.0-184.4 | 0.359 | 0.648 | 100 % | 29 | 25 | 10 | 25 | 11 |

Where the supersonic drag is, per flight: Kinsel and Kline spend their drag in 5-9 s at Mach 1.2-2 at 1-19 kft, mostly under thrust, with the fins 58 / 40 % of it; Proteus spends 82 % of its drag energy between Mach 2 and 3 (5-43 kft) and Qu8k 89 % between Mach 2 and 3.5 (6-73 kft), friction and pressure together 58 / 54 %. The altitudes where Reynolds number falls below 1e7 (above 60 kft) carry almost no drag energy. The coast's Cd is 0.55-0.68 against the burn's 0.36-0.43 on the high flights because the jet removes base drag .

## 4. RASAero II's inputs against the fixtures, and what each difference is worth

What the `.CDX1` files and the manual give, and Bowshock's side:

| | RASAero II | Bowshock |
|---|---|---|
| thrust | RASAero II's manual treats the `rasp.eng` curve as sea-level thrust; **thrust is raised with altitude by `(p_sl - p) A_exit`**, `A_exit` from the entered nozzle diameter | the catalogue curve at every altitude (`flight/dynamics.rs`: `raw * tw.thrust`); the nozzle only sets the base-drag jet |
| surface, flow | Kinsel, Qu8k: Smooth Paint (6.35 um) with a boundary-layer trip; Kline, Proteus: Smooth (0), laminar-to-turbulent (and the manual recommends Rough Camouflage Paint + All Turbulent for Mach 3+: "thermal damage roughs up the surface") | 20 um, fully turbulent (`Finish::default`, one rule for every fixture) |
| nozzle exit | 3.09 / 1.00 / 4.80 / 6.00 in | estimated from thrust: 3.32 / 1.08 / 4.61 / 5.67 in |
| rail guides | two guides charged by diameter x height (`docs/rasaero-comparison.md`); its charge measured there at 3-8 times Bowshock's | two buttons at 55 and 85 % of the length, Gowen-Perkins cylinder at the Mach number of the boundary layer x 0.85 |
| atmosphere | not documented; `[INFERENCE]` a standard atmosphere shifted at the site | ISA with the site's offset applied at every altitude up to 85 km |
| fins | hexagonal with `FX1`, `FX3` (LE and TE wedge lengths), LE radius (Kinsel 0.015, Qu8k 0.02 in) | mean of the two wedge lengths over the *root* chord (fixture README); no LE radius |
| mass, CG, site, rod, geometry, motor curve | the fixtures carry the files' geometry, launch weight, CG, site, rod and motor (transcribed; the README of the fixtures says so) | |

Apogee against the measurement as each difference is removed (the fixes cumulate to the right; step 1 is the patch of section 7; "thrust with altitude" uses Bowshock's `F = F_curve + (p_sl - p) A_exit`; peak speed ft/s):

| step | Kinsel A-601 | Kline-Rogers L500 | Proteus 6 | Qu8k |
|---|---|---|---|---|
| 0 Bowshock as it is | 35 677 (-16.6 %), 1 923 | 21 312 (-14.0 %), 1 993 | 96 316 (+13.2 %), 3 095 | 134 555 (+10.8 %), 3 732 |
| 1 + exact wedge pressures (the patch) | 44 279 (+3.5 %), 2 181 | 21 181 (-14.5 %), 1 984 | 96 280 (+13.2 %), 3 094 | 133 418 (+9.8 %), 3 728 |
| 2 + thrust rises with altitude | 46 333 (+8.3 %), 2 269 | 21 714 (-12.3 %), 2 018 | 104 584 (+22.9 %), **3 196** | 148 106 (+21.9 %), 3 843 |
| 3 + RASAero II's surface and flow | 47 278 (+10.5 %) | 24 618 (**-0.6 %**) | 106 975 (+25.8 %) | 149 293 (+22.9 %) |
| 4 + RASAero II's nozzle exit | 46 826 (+9.5 %) | 24 421 (-1.4 %) | 108 013 (+27.0 %) | 151 936 (+25.1 %) |
| 5 + the offset fades out by 11 km | 45 518 (+6.4 %), 2 261 | 24 092 (-2.7 %), 2 091 | 105 635 (+24.2 %), 3 221 | 148 164 (+22.0 %), 3 870 |
| measured (peak speed) | 42 771 | 24 771 | 85 067 (3 201) | 121 478 |
| factor on the whole Cd that gives the measured apogee: step 0 / 1 / 2 / 5 | 0.78 / 1.05 / 1.11 / 1.09 | 0.83 / 0.83 / 0.85 / 0.97 | 1.16 / 1.16 / 1.27 / 1.29 | 1.11 / 1.10 / 1.22 / 1.22 |

Single differences from the same table (Bowshock as it is, apogee change): RASAero II's surface and flow alone +2.2 % (Kinsel), **+13.3 %** (Kline), +2.3 % (Proteus), +0.8 % (Qu8k); its nozzle diameters alone -0.3 / -0.4 / +0.3 / +0.5 %; the thrust with altitude alone
+4.1 / +2.5 / **+8.6** / **+11.1** %; Proteus's curve held at its first point from t = 0 instead of ramping from zero: +5.2 % (the other three curves start at 0; this one is not run again with the patch); the atmosphere variants (constant offset, fading to 0 at 20 km, at 11 km, plain ISA):
Proteus 96 316 / 95 065 / 94 259 / 92 834 ft, Qu8k 134 555 / 132 500 / 131 288 / 129 234, Kinsel 35 677 / 35 260 / 34 877 / 33 960, Kline 21 312 / 21 171 / 21 046 / 20 374.

**What RASAero II's drag is, relative to Bowshock's, once the inputs agree** (RASAero II's surface/flow, nozzle and the altitude thrust in Bowshock; apogee 'file', peak speed and time to apogee from the `.CDX1`):

| flight | Bowshock against RASAero II's apogee | peak speed | k_burn, k_coast on the whole Cd that reproduce its apogee and peak speed | time to apogee: predicted (RASAero II) |
|---|---|---|---|---|
| Kinsel | -8.4 % (before the patch; +13.9 % after) | -3.4 % (+8.8 %) | 0.93, 0.83 (after the patch 1.25, 1.14) | 49.8 s (49.1) |
| Kline-Rogers | -7.3 % | -5.7 % | 0.84, 0.99 | 34.5 (34.1) |
| Proteus 6 | **+32.6 %** | +5.3 % | 1.43, 1.37 | 68.6 (68.7) |
| Qu8k | **+28.1 %** | +3.4 % | 1.26, 1.30 | 85.8 (85.9) |
| FMJ BALLS 005, Black Rock 6, Don't Debate This (not in the task) | -2.5, -3.0, +3.5 % | +0.8, +0.9, +0.7 % | 1.21 / 0.94, 1.13 / 0.94, 1.07 / 1.02 | 45.2 (45.1), 40.2 (40.4), 55.7 (55.5) |

Two parameters are fitted to two numbers; the time to apogee is the third and agrees to 0.1-0.7 s on all seven flights, which is the check that RASAero II's drag is a (burn, coast) multiple of Bowshock's. **A single factor on the rail buttons, x3.5 (Proteus) and x3.6 (Qu8k),
in this configuration reproduces RASAero II's apogee, peak speed and time to apogee to 0.3-0.5 % and 0.1 s.** `[INFERENCE]` that is what separates the two programs on the high flights; it is a fit, not RASAero II's term breakdown.
Kline's boost factor (0.84) is within what a 1.8 % difference in burnout mass or a 3.5 % one in impulse does to its peak speed (the burnout mass is 2.32 kg of 3.86 kg), so it is not evidence about drag.

## 5. Which terms, in which regime

### 5.1 How much apogee a term carries

Apogee change (%) for 10 % less of one term in one Mach band, motor burning | coasting (Bowshock as is; the whole-flight sum in the last column; the same table with RASAero II's inputs and altitude thrust moves every entry by under 0.3):

**kinsel-a601** (apogee 35677 ft)

| term | M 0.0-0.8 | M 0.8-1.2 | M 1.2-1.6 | M 1.6-2.2 | M 2.2-3.0 | M 3.0-+ | burn \| coast total |
|---|---|---|---|---|---|---|---|
| skin friction | +0.04 \| +0.17 | +0.09 \| +0.34 | +0.24 \| +0.14 | +0.32 \| +0.08 | – | – | +0.7 \| +0.7 |
| pressure (nose, afterbody) | +0.00 \| +0.01 | +0.03 \| +0.07 | +0.10 \| +0.06 | +0.13 \| +0.03 | – | – | +0.3 \| +0.2 |
| base | +0.01 \| +0.05 | +0.07 \| +0.24 | +0.27 \| +0.15 | +0.34 \| +0.08 | – | – | +0.7 \| +0.5 |
| fins (friction + wave + edges) | +0.01 \| +0.06 | +0.24 \| +0.30 | +1.07 \| +0.69 | +1.20 \| +0.32 | – | – | +2.5 \| +1.4 |
| rail buttons | +0.01 \| +0.02 | +0.01 \| +0.05 | +0.05 \| +0.03 | +0.06 \| +0.02 | – | – | +0.1 \| +0.1 |

**kline-rogers-l500** (apogee 21312 ft)

| term | M 0.0-0.8 | M 0.8-1.2 | M 1.2-1.6 | M 1.6-2.2 | M 2.2-3.0 | M 3.0-+ | burn \| coast total |
|---|---|---|---|---|---|---|---|
| skin friction | +0.04 \| +0.68 | +0.08 \| +0.68 | +0.37 \| +0.24 | +0.87 \| +0.00 | – | – | +1.4 \| +1.6 |
| pressure (nose, afterbody) | – | +0.01 \| +0.06 | +0.08 \| +0.05 | +0.19 \| +0.00 | – | – | +0.3 \| +0.1 |
| base | +0.00 \| +0.12 | +0.04 \| +0.34 | +0.30 \| +0.19 | +0.70 \| +0.00 | – | – | +1.1 \| +0.7 |
| fins (friction + wave + edges) | +0.02 \| +0.42 | +0.05 \| +0.41 | +0.54 \| +0.31 | +1.30 \| +0.00 | – | – | +1.9 \| +1.1 |
| rail buttons | – | – | – | – | – | – | +0.0 \| +0.0 |

**proteus-6** (apogee 96316 ft)

| term | M 0.0-0.8 | M 0.8-1.2 | M 1.2-1.6 | M 1.6-2.2 | M 2.2-3.0 | M 3.0-+ | burn \| coast total |
|---|---|---|---|---|---|---|---|
| skin friction | +0.03 \| +0.01 | +0.07 \| +0.03 | +0.10 \| +0.10 | +0.24 \| +0.46 | +0.86 \| +1.22 | – | +1.3 \| +1.8 |
| pressure (nose, afterbody) | +0.01 \| +0.00 | +0.03 \| +0.01 | +0.05 \| +0.04 | +0.12 \| +0.20 | +0.44 \| +0.58 | – | +0.6 \| +0.8 |
| base | – | +0.00 \| +0.01 | -0.01 \| +0.04 | +0.01 \| +0.19 | +0.07 \| +0.51 | – | +0.1 \| +0.8 |
| fins (friction + wave + edges) | +0.01 \| +0.00 | +0.03 \| +0.01 | +0.05 \| +0.04 | +0.10 \| +0.17 | +0.33 \| +0.45 | – | +0.5 \| +0.7 |
| rail buttons | +0.01 \| +0.00 | +0.02 \| +0.01 | +0.04 \| +0.03 | +0.09 \| +0.14 | +0.39 \| +0.49 | – | +0.6 \| +0.7 |

**qu8k** (apogee 134555 ft)

| term | M 0.0-0.8 | M 0.8-1.2 | M 1.2-1.6 | M 1.6-2.2 | M 2.2-3.0 | M 3.0-+ | burn \| coast total |
|---|---|---|---|---|---|---|---|
| skin friction | +0.03 \| +0.00 | +0.06 \| +0.01 | +0.10 \| +0.02 | +0.21 \| +0.13 | +0.30 \| +0.64 | +0.55 \| +0.64 | +1.3 \| +1.4 |
| pressure (nose, afterbody) | +0.01 \| +0.00 | +0.05 \| +0.00 | +0.09 \| +0.01 | +0.18 \| +0.08 | +0.27 \| +0.48 | +0.50 \| +0.55 | +1.1 \| +1.1 |
| base | – | – | +0.00 \| +0.01 | +0.03 \| +0.06 | +0.05 \| +0.32 | +0.09 \| +0.33 | +0.2 \| +0.7 |
| fins (friction + wave + edges) | +0.01 \| +0.00 | +0.02 \| +0.00 | +0.13 \| +0.02 | +0.22 \| +0.10 | +0.29 \| +0.52 | +0.47 \| +0.53 | +1.1 \| +1.2 |
| rail buttons | +0.01 \| +0.00 | +0.02 \| +0.00 | +0.03 \| +0.00 | +0.07 \| +0.03 | +0.12 \| +0.20 | +0.25 \| +0.25 | +0.5 \| +0.5 |


The sum over all terms and bands for 10 % less of everything is +7.2 / +8.1 / +7.8 / +9.1 % (Kinsel, Kline, Proteus, Qu8k). Reading, as it is: Kinsel's fins carry 3.9 of its 7.2 points, 2.3 of them in the burn at Mach 1.2-2.2 (before the patch); Kline's fins 3.0 and friction 3.0 (45 % of the friction in the subsonic coast); Proteus and Qu8k spread over friction (3.1 / 2.7), pressure (1.4 / 2.2), fins (1.2 / 2.3), base in coast (0.8 / 0.7) and buttons (1.3 / 1.0), most of it at Mach 1.6 and above (Proteus: 90 % of the friction points).

### 5.2 Single-term factors that would close the measured gap (Proteus and Qu8k)

| flight | world | friction | pressure | base, coast only | fins | rail buttons | all terms |
|---|---|---|---|---|---|---|---|
| Proteus 6 | as it is | 1.42 | 1.87 | 2.71 | 2.05 | 2.07 | 1.16 |
| Proteus 6 | with thrust with altitude | 1.69 | 2.45 | 3.91 | 2.75 | 2.77 | 1.27 |
| Qu8k | as it is | 1.39 | 1.46 | 2.43 | 1.44 | 2.08 | 1.11 |
| Qu8k | with thrust with altitude | 1.79 | 1.94 | 4.00 | 1.91 | 3.18 | 1.23 |

### 5.3 The hypotheses against independent data

The registry (`tests/data/validation/`; my `registry_diag` dump has 1029 CD0 / CA_nobase points of 25 configurations; TM X-2774 was not touched and `--sealed` was never run). Mean (model - data)/data of the finned bodies by Mach band, and the factor on one term that would
zero it (one term at a time, they are collinear): **1.2-1.6: -6.8 %** (friction 1.14, fins 1.18), **1.6-2.2: -7.4 %** (1.22, 1.26), **2.2-3.0: -7.9 %** (1.26, 1.27), **3.0-5.0: -6.8 %** (1.27, 1.32); transonic 0.8-1.2: +7.0 %. Unfinned bodies:
+1.5 / -8.7 / -6.9 / +2.9 %. By configuration at Mach 2.2-5 (model low): A53D02 -10 / -2 %, AEDC GRM `CA_nobase` -4 / -9 %, RM-10 TN 3320 -14 / -19 %, Basic Finner -15 / -16 %, Allen 2005 -5 / -2 %, Arcas short -12 %. At Mach 1.2-1.6 the sign
depends on the model: Violent Agreement coast Cd (Mach 1.2-1.47, a flight) +14 %, Hart +15 %, cone-finned +7 %, A53D02 +7.5 % against Arcas -24 %, RM-10 -24 %, Stoney R100 -16 % (the small, low-Reynolds models are over-predicted, the large ones under-predicted:
the changelog's transition-state confound). The registry's group biases (CD0): supersonic -0.030 holdout / -0.008 training, high (2.5-5) -0.033 / -0.020.

| hypothesis | what Bowshock does | Kinsel, Kline | Proteus, Qu8k | independent data | verdict |
|---|---|---|---|---|---|
| **fin wave drag, Mach 1.2-2.2, steep bevels** | Ackeret `S tau^2/beta` with `S = 2/f`, no bound | 56-64 % of Kinsel's Cd at Mach 1.2-1.5; Kline's 0.245 of 0.90 at Mach 1.5 (its wedges are 5 / 12 degrees: the exact pressure changes it by 0.5 point) | wedges 3-12 degrees: exact = Ackeret to 1-4 % | no registry fin has a bevel over 10 degrees; the registry's thin fins (2-10 degrees) agree with both | **Kinsel: yes, fixed (section 7).** Kline: no |
| fin wave drag, sweep relief of the amplitude | unswept amplitude, ramp in the normal Mach number | not run per flight | none | registry: the sweep-relief variants and `x 0.75` on the wave drag took holdout CD rms z 6.26 to 6.49-7.43 | rejected by the registry |
| fin drag at Mach 2.2+ | wave drag falls as `1/beta`, friction on the chord | | x1.4-2.8 would close the measured gap | finned bodies -8 % at Mach 2.2-5 (fins x1.3 if alone) = +3 points | direction supported, size not |
| **power-on base drag** (Moore & Hymer's modified Brazzel, aspiration bounded; changelog step 2) | jet raises base drag 10-15 % above power-off at Mach 1.2-1.5 for C_T about 2 (aspirating) | with the patch and thrust with altitude: base set to 0 under thrust moves Kinsel +8.3 -> +18.1 %, **Kline -12.3 -> -1.8 %**; RASAero II's credit is about 0.034 of Cd `[INFERENCE]` (a partial credit between the two) | Proteus +22.9 -> +23.8, Qu8k +21.9 -> +24.1: the jet is not the cause | TP-2005 (cold jets, C_T 5-34, Mach 1.65-2.5): model mean abs error 6 %, area rule -41 to -60 %; the changelog itself names this the first thing to check on a large motor at Mach 1.2-1.5. Nothing at C_T 1-5 and Mach 0.9-1.8 | **open for Kline / Kinsel** (about 10 points; no data); irrelevant for the high flights |
| low-Reynolds friction (laminar run, roughness cut-off at low density) | fully turbulent, `max(Cf, limit)` | 0.05 / 0.9 % of the drag energy below Re_L 1e7 | 2.0 / 2.9 % below 1e7; 0.3 / 0.8 % below 3e6 | transition at Re 5e5 (RASAero II's default) takes Kline +3.4 pts, Proteus +1.3: **the wrong sign** | no |
| supersonic base-pressure correlation, Mach 2-3 | Moore & Hymer's mean curve (0.145 at Mach 2, 0.065 at 4) | | coast base is 10-12 % of the drag: x2.4-4 would be needed; each 10 % is 0.8 / 0.7 point | the curve is Chapman/Love's (turbulent, mean); Violent Agreement coast needs base x0.65 at Mach 1.2-1.5 | no |
| nose wave drag | exact Taylor-Maccoll / shock expansion | 3-6 % of the Cd | 8-12 % | CD_nose rms z 0.49 / 1.08 (the best-scored quantity) | no |
| transonic drag-rise width | ramp from `0.92 - t/c` to 1.05 in the normal Mach number | 10 % of everything between Mach 0.8 and 1.2: +1.4 / +1.7 points | +0.2 / +0.2 | Arcas fins rise 3-4 times the model at Mach 0.95-1.1 (changelog step 10) | at most 1.7 points |
| **rail buttons and lugs at high Mach** | Gowen-Perkins cylinder in the boundary layer x 0.85: Cd 0.82 on the frontal area at Mach 2.5 | Kinsel 3 % of the drag | **15-16 % of the drag**; x2.1 (as it is) / x2.8-3.2 (with thrust with altitude) closes the measured gap; RASAero II's equivalent x3.5 | NASA TN D-7369 (cylinders at Mach 2.3-4.6: 0.2-0.9 on the frontal area, below Bowshock's); the registry has no button; the flights prefer x2-3 | **the only term with the leverage and no data**; flights-only evidence |
| roughness not faded with Mach (`1/(1 + 0.18 M^2)` removed) | roughness effect vanishes above Mach 2 | Kline -16 % | Proteus +1.8, Qu8k -3.7 (with thrust with altitude) | RASAero II's manual recommends it for Mach 3+; **Don't Debate This (Mach 3.1, two barometric altimeters within 0.2 %): +3.0 -> -15.7 %** | contradicted by DDT |
| atmosphere above the site | +19 K offset to 85 km | -1 .. -2 points if faded | -2.4 / -2.7 points | | an input to settle, small |
| angle of attack (coning) | zero apart from the rod angle | `CN_alpha alpha^2`: 3 degrees adds 5-6 % (Kinsel) .. 12-14 % (Kline) of the Cd | 8-10 % at 3 degrees; the coast's +47 % would need 7 degrees | RASAero II's manual notes 3.5 degrees of coning for the OuR flight | candidate, no data on these flights |
| cold-wall friction (wall cooler than recovery temperature) | adiabatic-wall compressibility factor | | `[INFERENCE]` the textbook trend raises friction when the wall is cold; not computed here (no wall temperatures in the repository) | changelog step 8 (not implemented) | not testable

## 6. The four flights

### 6.1 Kinsel A-601
Fixed by the patch (section 7). After it Bowshock is 3.5 % above the GPS apogee as it is and 8.3 % with the thrust rise, inside the 11 % spread of the flight's own instruments, 4-8 % above RASAero II. The result depends on the fixture's wedge definition (the fin's 45 degree bevel
is the file's FX1 = FX3 = 0.125 in; `wedge_fraction` 0.00735 is that over the root chord and clamped to 0.01).

### 6.2 Kline-Rogers L500
The fixture's 20 um fully turbulent skin against RASAero II's smooth skin with transition is worth +13.3 % of apogee here (friction and fins are 71 % of its drag energy, base 23 %). With RASAero II's surface and flow and the altitude thrust Bowshock is -0.6 % (24 618 ft against 24 771), -1.4 % with RASAero II's nozzle. What decides the rest is the power-on base: Bowshock's jet aspirates the base 10-15 % above the power-off value at Mach 1.2-1.5 (C_T about 2 at 600 N, 7 kft MSL, Mach 1.5, my arithmetic), no jet effect at all would add 10.5 points (-12.3 % -> -1.8 %). No data covers C_T 1-5; TP-2005 starts at 5. Whether the real rocket's skin was smooth is not known; "smooth" is the RASAero II setting.

### 6.3 Proteus 6 and Qu8k
Section 1 item 3 and 5.2. The burn and coast factors fitted to the measured peak speed and apogee of Proteus are 0.99-1.06 and 1.48-1.51 (altitude thrust; the range over the surface variants tried); without the altitude thrust the fit asks for 0.74 in the boost, which no
drag term can give (the unfitted peak speed is already 3.3 % below the measurement). A guide factor of x2.8 (Proteus) and x3.2 (Qu8k) alone reaches the measured apogees, leaving Proteus's peak speed 4 % below 3201 ft/s (3072); its size is inside the thrust and mass
uncertainty of that single number, so the speed does not separate "guides x1" from "x3.5" by more than about 4 %. Qu8k has no measured speed.

## 7. Proposals

| # | change | published method | effect on the four flights (apogee against measured) | scorecard `--compare` | in the patch |
|---|---|---|---|---|---|
| 1 | **fin wave drag of wedge sections from exact oblique-shock and Prandtl-Meyer pressures** (`bowshock-reference/src/fin_wave.rs`, `aero/fin.rs`) | NACA Rep. 1135 (Ames Research Staff 1953); Ackeret's formula is its small-angle limit; own interpolation between the last attached deflection and the pitot pressure (flagged) | Kinsel -16.6 -> **+3.5 %**; Kline -14.0 -> -14.5; Proteus +13.2 -> +13.2; Qu8k +10.8 -> +9.8 | CD rms z holdout 6.290 -> **6.260**, training 6.728 -> **6.683**; flights holdout 8.48 -> **7.86 %** (bias +4.1 -> +5.0), training 6.29 -> 6.29; no registry value moves more than 4.2 %; worse: Allen 2001 `CA_nobase` rms z 2.30 -> 2.83, holdout `CA_nobase` supersonic +0.06 | **yes** |
| 2 | thrust rises with altitude, `F = F_curve + (p_sl - p) A_exit`, `A_exit` from the motor (estimated, or the nozzle diameter once the model carries one) | the definition of vacuum thrust (Sutton, *Rocket Propulsion Elements*); RASAero II does it | Kinsel -16.6 -> -13.2, Kline -14.0 -> -11.8, Proteus +13.2 -> **+23.0** (peak speed 3 095 -> **3 196**, measured 3 201), Qu8k +10.8 -> **+23.0** (scorecard) | registry unchanged; flights holdout 8.5 -> **9.8 %** (bias +4.1 -> +6.4), training 6.3 -> 7.3 (+4.0 -> +5.6); with 1: 9.5 / 7.3 | **no**: it is right and worsens the aggregate until something takes the +2.3 points of bias out |
| 3 | (with the altitude thrust) the finish and flow rule: the scorecard flies every fixture at 20 um turbulent; RASAero II's files carry smooth / smooth paint with trips and transition | fixture rule, not a model term | Kline -14.5 -> -0.6 % with RASAero II's input | not a model change | no (a fixture rule decision, `flights/README.md`) |
| 4 | rail-button drag x2 (x3 with 2) | none (Gowen-Perkins, NASA TN D-7369 are the published sources and are lower) | with 1: Kinsel +0.4, Kline -14.5, Proteus **+0.7**, Qu8k **-0.1**; with 1, 2 and x3: +1.7, -12.3, -2.5, +0.9 | flights with 1: holdout **6.51 % (+2.44)**, training 6.33 (+3.46); with 1, 2, x3: 7.08 (+2.12) / 7.32 (+4.58). **The registry gets slightly worse**: training CD rms z 6.683 -> 6.698 (x2), 6.717 (x3) | no: a calibration to flights that costs the registry; needs an independent protuberance dataset first |
| 5 | the hot-day offset fades out by 11 km | the real profile; no data | with 1 and 2: Kinsel +8.3 -> +5.2, Kline -12.3 -> -13.5, Proteus +22.9 -> +20.3, Qu8k +21.9 -> +18.9 | registry unchanged; flights (with 1 and 2) holdout 9.52 -> 9.37 %, training 7.26 -> 7.56 % | no (an input to settle with RASAero II's atmosphere) |
| 6 | power-on base at C_T 1-5 (area-rule or no credit) | none at this thrust coefficient (changelog step 2 and its caveat) | Kline -12.3 -> up to -1.8; Kinsel the other way | registry has no power-on data | no (no data) |
| 7 | roughness not faded with Mach (cold-wall friction: not computed) | Goddard; Van Driest II | with 1 and 2: Kinsel +3.5, Kline -16.0, Proteus +1.8, Qu8k -3.7, Don't Debate This +7.0 -> **-15.7**, FMJ BALLS -9.4 | registry unchanged; flights holdout 7.98 (+4.29), training 7.41 (+4.09) | no (contradicted by DDT and Kline) |
| 8 | fixture `wedge_fraction` over the mean chord instead of the root chord | the cdx1 exporter's own convention | thin-wedge wave drag -13 .. -28 % on the four | fixtures only | no (touches training flights) |

### The patch

Entry 12 of `docs/aero-changelog.md` is this patch, merged: `bowshock-reference/src/fin_wave.rs` (`wedge_compression_cp`, `wedge_expansion_cp`, `exact_wedge_wave_drag`; four new tests), `bowshock-sim/src/aero/{fin.rs, drag.rs, mod.rs}` (the double wedge, the hexagonal section and the wedge of `LeWedge` take the exact plateau from a table made on first use, 218 Mach nodes 1.15-12; the transonic ramp, the sweep, the edges and the friction are untouched; biconvex and airfoil sections keep Ackeret's), `aero/tests.rs`, `docs/aero-changelog.md`, `docs/aero-references.md`. The scorecard rewrites the tracked `tests/data/validation/flights-local.json`; restore it after a run.

Scorecard (`target/release/examples/scorecard --no-docs --compare base.json`, `BOWSHOCK_RASP_ENG` set; the three fixtures without a local motor are skipped):

| headline (rms z) | holdout before -> after | training before -> after |
|---|---|---|
| CNa | 2.543 -> 2.543 | 4.536 -> 4.536 |
| Xcp_cal | 5.764 -> 5.764 | 9.503 -> 9.503 |
| **CD** | 6.290 -> **6.260** | 6.728 -> **6.683** |
| CD_nose | 1.084 -> 1.084 | 0.489 -> 0.489 |
| Cmq, Clp (training) | | 3.628 -> 3.628, 5.061 -> 5.061 |
| flights, apogee mean abs error | 8.476 -> **7.856 %** | 6.285 -> 6.287 % |

## 8. What I could not settle

* The measured apogees of Proteus and Qu8k are accelerometer integrals; the repository has no second source for them. Everything about their coast drag is conditional on them (and, for Proteus, on a single peak speed that the thrust and mass
  uncertainty moves by 3-5 %).
* RASAero II's own breakdown (guide drag, atmosphere aloft, how it handles a curve that starts at 0.25 s, mass during the burn) is inferred from three stored numbers per flight; running it on the four `.CDX1` files with the guide drag and the atmosphere varied is the one experiment that would turn
  section 4's fits into facts.
* The power-on base at moderate thrust coefficient, the real guide drag at Mach 2-3.5 and the wall temperature of a rocket in a 10 s boost have no data in the repository; each moves apogee by several percent in the runs above (section 5).
* The fixtures' finish rule: with RASAero II's smooth/transition surface Kline moves 13 points; whether the real rocket had it is unknown.

## 9. Reproduce

The experiment kit of this diagnosis (hooks `BS_SCALE`, `BS_ALT_THRUST`, `BS_NOZZLE_IN`, `BS_PERFECT`, `BS_RC`, `BS_ATM_*`, `BS_X0`; the example programs `supersonic_diag.rs`, `registry_diag.rs`; the Python drivers) was scratch work in `/tmp` and is **not kept**. What the repository offers instead:

```sh
BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng" cargo run --release -p bowshock-sim --example scorecard                   # flights, registry, aggregates (sections 1, 10.2)
SKIP_OPENROCKET=1 BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng" tools/flight-comparison/run.sh /tmp/bowshock-flights   # per-term apogee, k factors, energy shares for the 21 RASAero II fixtures
```

A number quoted below that needs the scratch kit is marked *(scratch)* or covered by the reproducibility note above.

## 10. State at `ce821bb`, with entries 12, 13 and 14 (later changes: `docs/aero-changelog.md` entries 15-19)

### 10.1 What changed in the main checkout
* **12** exact oblique-shock / Prandtl-Meyer wedge pressures for the fin wave drag (`bowshock-reference/src/fin_wave.rs`, `aero/fin.rs`; the patch of section 7).
* **13** `ThrustCurve::pressure_thrust(p_amb) = (101 325 Pa - p_amb) A_e` added to the thrust of every lit motor (`flight/dynamics.rs`); `A_e` from the stated nozzle diameter (new `ThrustCurve.nozzle_diameter`, set by fixtures with `nozzle_diameter_in`) else the estimate the base-drag jet already used, so the thrust and the jet share one nozzle. Source: Sutton and Biblarz eq. 2-14. The sea-level reference and the estimated exit area are own assumptions (the motor files record neither); the app flies the estimate.
* **14** the flight headline flies the default finish (20 um); `roughness_in` of a fixture is RASAero II's program setting (0 in 34 of 38 files) and is flown only as the extra "at RASAero's setting" run; a rocket's real skin would be stated with `skin_roughness_in` (no fixture has one). Fixture and template docs say so. RASAero II's laminar-to-turbulent transition is not modelled.
* Re-scored: `scorecard --calibrate` (`BOWSHOCK_NEW_CALIBRATION_VERSION=1`; the fit is of the registry, the flights do not enter it), `--write-baseline`, `--level3`, all with `BOWSHOCK_RASP_ENG`; `--sealed` was never run.

### 10.2 Per flight: measured, RASAero II, Bowshock before and after each change
Apogee ft (error against the measurement). Each column adds its change to the one before; `+ stated nozzle, default finish` is the headline of the scorecard now.

| flight | measured ft | RASAero II ft (table / file) | Bowshock at 2a6ae30 | + exact wedge (12) | + thrust with altitude (13) | + stated nozzle, default finish (headline, 14) | at RASAero's setting |
|---|---|---|---|---|---|---|---|
| kinsel-a601 | 42771 | 41086 (-3.9 %) / 41098 (-3.9 %) | 35677 (-16.6 %) | 44278 (+3.5 %) | 46333 (+8.3 %) | 45879 (+7.3 %) | 45879 (+7.3 %) |
| kline-rogers-l500 | 24771 | 26485 (+6.9 %) / 26509 (+7.0 %) | 21312 (-14.0 %) | 21178 (-14.5 %) | 21711 (-12.4 %) | 21540 (-13.0 %) | 23588 (-4.8 %) |
| proteus-6 | 85067 | 86799 (+2.0 %) / 81499 (-4.2 %) | 96316 (+13.2 %) | 96281 (+13.2 %) | 104585 (+22.9 %) | 105607 (+24.1 %) | 106653 (+25.4 %) |
| qu8k | 121478 | 116254 (-4.3 %) / 119684 (-1.5 %) | 134555 (+10.8 %) | 133414 (+9.8 %) | 148102 (+21.9 %) | 150728 (+24.1 %) | 150728 (+24.1 %) |
| fmj-balls-005 | 37981 | 38820 (+2.2 %) / 38772 (+2.1 %) | 35944 (-5.4 %) | 35985 (-5.3 %) | 36374 (-4.2 %) | 36241 (-4.6 %) | 37468 (-1.4 %) |
| fmj-black-rock-6 | 30038 | 32646 (+8.7 %) / 32548 (+8.4 %) | 30242 (+0.7 %) | 30237 (+0.7 %) | 30515 (+1.6 %) | 30412 (+1.2 %) | 31309 (+4.2 %) |
| dont-debate-this | 56573 | 62308 (+10.1 %) / 61982 (+9.6 %) | 58268 (+3.0 %) | 58185 (+2.9 %) | 60529 (+7.0 %) | 58753 (+3.9 %) | 58753 (+3.9 %) |
| wildhorn-euroc22 | 31323 | no table / 31160 (-0.5 %) | 28846 (-7.9 %) | 28786 (-8.1 %) | 29317 (-6.4 %) | 29889 (-4.6 %) | 29889 (-4.6 %) |

RASAero II is -4 .. +10 % of the measurements on these eight flights; Bowshock was -17 .. +13 % at 2a6ae30 and is -13 .. +24 % now: the two changes that are physics (12, 13) fix Kinsel and move Proteus 6 and Qu8k from +13 / +11 % to +24 %; the finish rule only moves Kline-Rogers (-13.0 % at the default, -4.8 % at RASAero II's setting, -1.4 % with its laminar-to-turbulent flow: the transition is worth 3.4 points on Kline-Rogers and 1.6 on Proteus 6 (+25.4 -> +27.0 %)).

Aggregates (22 holdout / 20 training flights, mean |e| and bias): 2a6ae30 7.49 % (+2.71) / 6.28 % (+4.00); entry 12 6.87 % (+3.56) / 6.29 % (+3.98); entry 13 8.35 % (+5.80) / 7.26 % (+5.62); headline now **8.48 % (+5.75) / 6.99 % (+5.51)**; at RASAero's setting 10.59 % (+9.75) / 15.36 % (+14.54). Registry CD rms z: holdout 6.290 -> 6.260, training 6.728 -> 6.683 (entry 12; 13 and 14 do not touch it). Level 3 (36 flights, `--level3`): inside the 68 % / 90 % interval 0.92 / 0.97 with the aero model form; thrust and mass alone 0.33 / 0.56.

### 10.3 The bias is a finding: +5.5 / +5.8 % at the default finish
The apogees of the flight set are too high on average by 5.5-5.8 %: Bowshock's drag is too low overall, or the 20 um default is too smooth, or something that is not drag (mass, impulse) is. Run in a scratch copy (*scratch*: 9c9c4a2 with entry 12, the altitude thrust and the experiment hooks, not kept; 42 flights: mean error +6.48 %, mean |e| 8.44 %; main's own final numbers are above, they differ in the ork flights whose roughness 2a6ae30 changed):

| | flights | mean error |
|---|---|---|
| peak Mach < 0.8 | 12 | +5.8 % |
| 0.8 - 1.2 | 15 | +7.4 % |
| >= 1.2 | 15 | +6.1 % |

The excess is in every Mach class; it is not a supersonic or a transonic term. Apogee points of mean error that +10 % of one drag term moves (negative = apogee down), by the Mach number of the flight at each instant (`BS_SCALE`, all 42 flights):

| term | all Mach | M < 0.8 | 0.8 - 1.2 | >= 1.2 | factor on that term alone that zeroes +6.48 % |
|---|---|---|---|---|---|
| skin friction | -2.87 | -1.64 | -0.72 | -0.52 | x1.23 |
| fins (friction, edges, wave) | -1.39 | -0.68 | -0.32 | -0.39 | x1.47 |
| base | -0.82 | -0.29 | -0.23 | -0.30 | x1.8 |
| pressure (nose, afterbody) | -0.35 | -0.04 | -0.05 | -0.26 | x2.9 |
| rail buttons | -0.18 | -0.08 | -0.02 | -0.07 | x4.6 |
| all terms | -5.38 | | | | x1.12 (holdout -5.24, training -5.54; subsonic flights -3.9, transonic -5.0, supersonic -7.0) |

A 60 um default (the value before the 2026-12 finish revision, and OpenRocket's regular paint) takes the bias from +6.48 % to **-0.68 %** (holdout +2.05, training -3.69) and the mean |e| from 8.44 to 8.20 %: a skin 3 times rougher than Hoerner's row for production aircraft paint does what the set wants; so does 12 % more drag everywhere. Apogee cannot separate the two. What the other data say:
* **Tunnel registry (CD0, model minus data):** +6.3 % at Mach 0.3-0.8 (24 points, 6 configurations), +7.3 % at 0.8-1.2 (374 points, 10), and -6.8 to -7.9 % for finned bodies at Mach 1.2-5 (section 5.3). At subsonic and transonic speed the clean tunnel models say the model drag is **already above** the data; only above Mach 1.2 do tunnel data and flights point the same way (flights +6.1 % at Mach >= 1.2; one term that closes the registry's -7 % there, fins x1.3 or friction x1.26, would lower the Mach-2+ flights' apogee by about 3 points).
* **Coast logs** of three subsonic flights (Hyperion, Prometheus, Itzamna; `docs/flight-comparison.md` section 3.3): the coast Cd the logs imply is 0-29 % **below** Bowshock's. Their apogee is not high for want of drag.
* **Mass** (`docs/flight-comparison.md` section 2.1): the fixtures carry unknown ballast and payload; 10 % of dry mass moves the apogee 5-9 % on the large rockets, and the mass hypothesis reproduces three apogees and comes nearer to the measured peak speeds than the drag hypothesis does.
`[INFERENCE]` The data therefore point to drag a clean tunnel model does not have (lugs and buttons, tube joints, gaps, fin-can misalignment, real paint, the 'excrescence' drag of the aircraft literature), or to the flown mass and impulse differing from the fixtures', rather than to a term of the clean-body build-up. Not tuned: no factor, roughness or mass was changed for it. What would separate the hypotheses is a coast log of a flight with a known flown mass at Mach 0.3-0.8, the fixtures' flown masses, and a drag measurement of a rail-button / lug rocket.

### 10.4 What stays open, with its evidence
| open item | evidence | what would settle it |
|---|---|---|
| Proteus 6 and Qu8k coast drag (+24 % each) | the coast needs x1.47 / x1.44 on the whole Cd (altitude thrust in); Proteus 6's measured peak speed matches the burn (3209 ft/s vs 3201 at the stated nozzle) so the deficit is power-off; no single term gets there (Proteus, as it is: friction x1.4, pressure x1.9, fins x2.0, coast base x2.7, buttons x2.1; with the altitude thrust x1.7, x2.4, x2.7, x3.9, x2.8); registry finned bodies at Mach 2.2-5 are 7-8 % low (+3 points) | an independent apogee of these two flights (both are accelerometer integrals); supersonic base and fin data above Mach 2.5 at flight Reynolds numbers |
| rail guides | RASAero II's guides cost 3.1-3.9 x Bowshock's (`docs/rasaero-comparison.md`); x3.5 on Bowshock's buttons reproduces RASAero II's apogee, peak speed and time to apogee on Proteus 6 and Qu8k; the flights alone want x2-3; the only measured cylinder data (NASA TN D-7369, 0.2-0.9 on the frontal area) are below Bowshock's 0.82; x2 costs the registry (training CD rms z 6.683 -> 6.698) | a supersonic rail-button measurement |
| power-on base at moderate C_T (Kline-Rogers, Kinsel) | no jet effect adds 10.5 points to Kline-Rogers (-12.3 -> -1.8 %) and 10 to Kinsel; TP-2005's data start at C_T 5 and the changelog already names it the first thing to check | cold-jet base pressures at C_T 1-5, Mach 0.9-1.8 |
| laminar-to-turbulent transition | not modelled (3.4 points Kline-Rogers, 1.6 Proteus 6 in the direction of more apogee) | a transition model with a measured transition Reynolds number per rocket |
| the level bias | section 10.3 | flown masses, coast logs, a lug/button drag measurement |
